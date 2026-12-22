use chrono::Local;
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{fs::{self,File,FileTimes,OpenOptions},io::{self,Read,Write},path::{Component,Path,PathBuf},thread,time::Duration};
use walkdir::WalkDir;
use crate::win_replace::replace_file_safely;

const RETRIES:u32=3;
const RETRY_DELAY:Duration=Duration::from_secs(5);
static TEMP_ID:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);

#[derive(Debug,Clone,Serialize,Deserialize)]
pub struct SyncConfig{
    pub source:String,pub destination:String,
    #[serde(default="default_hash")] pub use_sha256:bool,
    #[serde(default="default_interval")] pub interval_secs:u64
}
fn default_hash()->bool{true}
fn default_interval()->u64{60}

#[derive(Debug,Clone,Default,Serialize)]
pub struct SyncSummary{pub copied:usize,pub skipped:usize,pub errors:usize,pub logs:Vec<String>}

pub fn log_path()->PathBuf{
    let mut p=std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    p.push("FolderSync");p.push("sync_logs.txt");p
}
pub fn config_path()->PathBuf{
    let mut p=std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    p.push("FolderSync");p.push("config.json");p
}
pub fn load_config()->Result<Option<SyncConfig>,String>{
    match fs::read_to_string(config_path()){
        Ok(s)=>serde_json::from_str(&s).map(Some).map_err(|e|format!("Invalid settings: {e}")),
        Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(None),
        Err(e)=>Err(e.to_string())
    }
}
pub fn save_config(c:&SyncConfig)->Result<(),String>{
    let p=config_path();let parent=p.parent().ok_or("Invalid settings path")?;
    fs::create_dir_all(parent).map_err(|e|e.to_string())?;
    let tmp=parent.join(format!("config-{}.tmp",std::process::id()));
    let data=serde_json::to_vec_pretty(c).map_err(|e|e.to_string())?;
    fs::write(&tmp,data).map_err(|e|e.to_string())?;
    match fs::rename(&tmp,&p){
        Ok(())=>Ok(()),
        Err(e)=>{let _=fs::remove_file(&p);fs::rename(&tmp,&p).map_err(|_|e.to_string())}
    }
}
fn log(p:&Path,s:&mut SyncSummary,msg:impl AsRef<str>){
    let line=format!("[{}] {}",Local::now().format("%Y-%m-%d %H:%M:%S"),msg.as_ref());
    s.logs.push(line.clone());if let Some(parent)=p.parent(){let _=fs::create_dir_all(parent);}
    if let Ok(mut f)=OpenOptions::new().create(true).append(true).open(p){let _=writeln!(f,"{line}");}
}
fn absolute_lexical(p:&Path)->io::Result<PathBuf>{
    let p=if p.is_absolute(){p.to_path_buf()}else{std::env::current_dir()?.join(p)};
    let mut out=PathBuf::new();for c in p.components(){match c{Component::CurDir=>{},Component::ParentDir=>{out.pop();},other=>out.push(other.as_os_str())}}Ok(out)
}
fn canonicalize_with_missing_tail(path:&Path)->io::Result<PathBuf>{
    let lexical=absolute_lexical(path)?;
    if let Ok(canonical)=fs::canonicalize(&lexical){return Ok(canonical);}
    let mut ancestor=lexical.as_path();
    let mut missing=Vec::new();
    loop{
        match fs::canonicalize(ancestor){
            Ok(mut resolved)=>{
                for component in missing.iter().rev(){resolved.push(component);}
                return Ok(resolved);
            },
            Err(e) if e.kind()==io::ErrorKind::NotFound=>{
                let Some(name)=ancestor.file_name() else{return Ok(lexical);};
                missing.push(name.to_os_string());
                let Some(parent)=ancestor.parent() else{return Ok(lexical);};
                ancestor=parent;
            },
            Err(_)=>return Ok(lexical),
        }
    }
}
fn path_key(p:&Path)->String{
    let s=p.to_string_lossy().replace('/',"\\");
    #[cfg(windows)]{
        let comparable = if let Some(rest)=s.strip_prefix(r"\\?\UNC\"){format!("\\\\{rest}")}
            else if let Some(rest)=s.strip_prefix(r"\\?\"){rest.to_string()}
            else{s};
        comparable.trim_end_matches('\\').to_lowercase()
    }
    #[cfg(not(windows))]{s}
}
fn overlaps(a:&Path,b:&Path)->bool{
    let a=path_key(a);let b=path_key(b);
    if a==b{return true;}
    for (parent,child) in [(&a,&b),(&b,&a)]{
        if let Some(rest)=child.strip_prefix(parent){if rest.starts_with('\\')||rest.starts_with('/'){return true;}}
    }false
}
pub fn validate(c:&SyncConfig)->Result<(PathBuf,PathBuf),String>{
    if c.source.trim().is_empty()||c.destination.trim().is_empty(){return Err("Select both source and destination folders.".into());}
    if !(10..=86400).contains(&c.interval_secs){return Err("Sync interval must be between 10 and 86400 seconds.".into());}
    let src=fs::canonicalize(c.source.trim()).map_err(|e|format!("Source folder unavailable: {e}"))?;
    if !src.is_dir(){return Err("Source path is not a directory.".into());}
    let input=PathBuf::from(c.destination.trim());
    let dst=canonicalize_with_missing_tail(&input).map_err(|e|e.to_string())?;
    if overlaps(&src,&dst){return Err("Source and destination cannot be the same or nested folders.".into());}
    Ok((src,dst))
}
fn ensure_dir(root:&Path,relative:&Path)->io::Result<()>{
    let mut cur=root.to_path_buf();
    match fs::symlink_metadata(&cur){
        Ok(m) if m.file_type().is_symlink()||!m.is_dir()=>return Err(io::Error::new(io::ErrorKind::InvalidInput,"Destination root is not a normal directory")),
        Err(e) if e.kind()==io::ErrorKind::NotFound=>fs::create_dir_all(&cur)?,
        Err(e)=>return Err(e),_=>{}
    }
    for part in relative.components(){if let Component::Normal(name)=part{
        cur.push(name);
        match fs::symlink_metadata(&cur){
            Ok(m) if m.file_type().is_symlink()||!m.is_dir()=>return Err(io::Error::new(io::ErrorKind::InvalidInput,format!("Unsafe destination directory: {}",cur.display()))),
            Ok(_)=>{},Err(e) if e.kind()==io::ErrorKind::NotFound=>fs::create_dir(&cur)?,Err(e)=>return Err(e)
        }
    }}Ok(())
}
pub fn run_sync(c:&SyncConfig,log_file:&Path)->SyncSummary{
    let mut s=SyncSummary::default();
    let(src,dst)=match validate(c){Ok(v)=>v,Err(e)=>{log(log_file,&mut s,format!("ERROR: {e}"));s.errors+=1;return s;}};
    let mut ready=false;
    for attempt in 1..=RETRIES{
        match fs::create_dir_all(&dst){
            Ok(())=>{ready=true;break;}
            Err(e)=>{log(log_file,&mut s,format!("WARN: destination retry {attempt}/{RETRIES}: {e}"));if attempt<RETRIES{thread::sleep(RETRY_DELAY);}}
        }
    }
    if !ready{log(log_file,&mut s,"ERROR: Destination is unavailable.");s.errors+=1;return s;}
    if let Err(e)=ensure_dir(&dst,Path::new("")){log(log_file,&mut s,format!("ERROR unsafe destination: {e}"));s.errors+=1;return s;}
    log(log_file,&mut s,"Sync started.");
    for item in WalkDir::new(&src).follow_links(false){
        let entry=match item{Ok(v)=>v,Err(e)=>{log(log_file,&mut s,format!("ERROR scanning source: {e}"));s.errors+=1;continue;}};
        let rel=match entry.path().strip_prefix(&src){Ok(v) if !v.as_os_str().is_empty()=>v,_=>continue};
        if entry.file_type().is_symlink(){log(log_file,&mut s,format!("SKIP symlink: {}",rel.display()));s.skipped+=1;continue;}
        if entry.file_type().is_dir(){if let Err(e)=ensure_dir(&dst,rel){log(log_file,&mut s,format!("ERROR DIR {}: {e}",rel.display()));s.errors+=1;}continue;}
        if !entry.file_type().is_file(){s.skipped+=1;continue;}
        if let Some(parent)=rel.parent(){if let Err(e)=ensure_dir(&dst,parent){log(log_file,&mut s,format!("ERROR DIR {}: {e}",parent.display()));s.errors+=1;continue;}}
        let target=dst.join(rel);
        match needs_sync(entry.path(),&target,c.use_sha256){
            Ok(true)=>match copy_retry(entry.path(),&target){
                Ok(())=>{log(log_file,&mut s,format!("SYNCED: {}",rel.display()));s.copied+=1;}
                Err(e)=>{log(log_file,&mut s,format!("ERROR COPY {}: {e}",rel.display()));s.errors+=1;}
            },
            Ok(false)=>s.skipped+=1,
            Err(e)=>{log(log_file,&mut s,format!("ERROR CHECK {}: {e}",rel.display()));s.errors+=1;}
        }
    }
    let done_message=format!("DONE copied={} skipped={} errors={}",s.copied,s.skipped,s.errors);
    log(log_file,&mut s,done_message);
    s
}
fn needs_sync(src:&Path,dst:&Path,hash:bool)->io::Result<bool>{
    let dm=match fs::symlink_metadata(dst){
        Ok(m) if m.file_type().is_symlink()=>return Err(io::Error::new(io::ErrorKind::InvalidInput,"Destination file is a symlink")),
        Ok(m) if !m.is_file()=>return Err(io::Error::new(io::ErrorKind::InvalidInput,"Destination is not a regular file")),
        Ok(m)=>m,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(true),Err(e)=>return Err(e)
    };
    let sm=fs::metadata(src)?;if sm.len()!=dm.len(){return Ok(true);}
    if hash{return Ok(hash_file(src)?!=hash_file(dst)?);}
    if let(Ok(st),Ok(dt))=(sm.modified(),dm.modified()){if let Ok(delta)=st.duration_since(dt){return Ok(delta.as_secs()>2);}}
    Ok(false)
}
fn hash_file(p:&Path)->io::Result<Vec<u8>>{
    let mut f=File::open(p)?;let mut h=Sha256::new();let mut buf=[0u8;65536];
    loop{let n=f.read(&mut buf)?;if n==0{break;}h.update(&buf[..n]);}Ok(h.finalize().to_vec())
}
fn copy_retry(src:&Path,dst:&Path)->io::Result<()>{
    let mut last=io::Error::new(io::ErrorKind::Other,"Copy failed");
    for attempt in 1..=RETRIES{
        let id=TEMP_ID.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        let temp=dst.parent().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"Destination has no parent"))?
            .join(format!(".folder-sync-{}-{id}.tmp",std::process::id()));
        match copy_to_temp(src,&temp){
            Ok(())=>match replace_file_safely(&temp,dst){Ok(())=>return Ok(()),Err(e)=>{let _=fs::remove_file(&temp);last=e;}},
            Err(e)=>{let _=fs::remove_file(&temp);last=e;}
        }
        if attempt<RETRIES{thread::sleep(RETRY_DELAY);}
    }Err(last)
}
fn copy_to_temp(src:&Path,temp:&Path)->io::Result<()>{
    let before=fs::metadata(src)?;let mut input=File::open(src)?;
    let mut output=OpenOptions::new().write(true).create_new(true).open(temp)?;
    io::copy(&mut input,&mut output)?;output.flush()?;
    let after=fs::metadata(src)?;
    if before.len()!=after.len()||before.modified().ok()!=after.modified().ok(){
        return Err(io::Error::new(io::ErrorKind::Other,"Source changed while copying; next scan will retry"));
    }
    if let Ok(t)=before.modified(){let times=FileTimes::new().set_modified(t);output.set_times(times)?;}
    output.sync_all()?;Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;use std::sync::atomic::{AtomicU64,Ordering};
    static ID:AtomicU64=AtomicU64::new(1);
    struct Temp(PathBuf);
    impl Temp{fn new()->Self{let p=std::env::temp_dir().join(format!("foldersync-test-{}-{}",std::process::id(),ID.fetch_add(1,Ordering::Relaxed)));fs::create_dir_all(&p).unwrap();Self(p)}}
    impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fn cfg(a:&Path,b:&Path)->SyncConfig{SyncConfig{source:a.to_string_lossy().into(),destination:b.to_string_lossy().into(),use_sha256:true,interval_secs:60}}
    #[test]fn copies_updates_and_preserves_destination_only_files(){
        let t=Temp::new();let a=t.0.join("source");let b=t.0.join("dest");fs::create_dir_all(&a).unwrap();fs::create_dir_all(&b).unwrap();
        fs::write(a.join("file.txt"),b"old").unwrap();fs::write(b.join("keep.txt"),b"keep").unwrap();
        let first=run_sync(&cfg(&a,&b),&t.0.join("log"));assert_eq!(first.copied,1);assert!(b.join("keep.txt").exists());
        fs::write(a.join("file.txt"),b"updated").unwrap();let second=run_sync(&cfg(&a,&b),&t.0.join("log"));
        assert_eq!(second.copied,1);assert_eq!(fs::read(b.join("file.txt")).unwrap(),b"updated");assert!(b.join("keep.txt").exists());
    }
    #[test]fn rejects_nested_folders(){
        let t=Temp::new();let a=t.0.join("src");fs::create_dir_all(&a).unwrap();
        let src=fs::canonicalize(&a).unwrap();let dst=canonicalize_with_missing_tail(&a.join("inside")).unwrap();
        assert!(overlaps(&src,&dst),"source={} (key={}) destination={} (key={})",src.display(),path_key(&src),dst.display(),path_key(&dst));
        assert!(validate(&cfg(&a,&a.join("inside"))).is_err());
    }
    #[test]fn equal_hash_is_skipped(){let t=Temp::new();let a=t.0.join("src");let b=t.0.join("dst");fs::create_dir_all(&a).unwrap();fs::create_dir_all(&b).unwrap();fs::write(a.join("f"),b"same").unwrap();fs::write(b.join("f"),b"same").unwrap();let r=run_sync(&cfg(&a,&b),&t.0.join("log"));assert_eq!(r.copied,0);assert_eq!(r.errors,0);}
}
