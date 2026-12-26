use chrono::Local;
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},fs::{self,File,FileTimes,OpenOptions},io::{self,Read,Seek,SeekFrom,Write},path::{Component,Path,PathBuf},thread,time::{Duration,UNIX_EPOCH}};
use walkdir::WalkDir;
use crate::win_replace::{replace_file_safely,set_internal_file_hidden};

const RETRIES:u32=3;
const RETRY_DELAY:Duration=Duration::from_secs(5);
const RESUME_CHUNK_SIZE:usize=8*1024*1024;
static TEMP_ID:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);

#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum SyncMode{OneWay,TwoWay}
impl Default for SyncMode{fn default()->Self{Self::OneWay}}

#[derive(Debug,Clone,Serialize,Deserialize)]
pub struct SyncConfig{
    #[serde(default)] pub mode:SyncMode,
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

#[derive(Debug,Default,Serialize,Deserialize)]
struct SyncState{#[serde(default)] files:BTreeMap<String,String>}

#[derive(Debug,Serialize,Deserialize)]
struct TransferCheckpoint{
    version:u32,
    source_path:String,
    destination_path:String,
    source_size:u64,
    source_modified_ns:Option<u128>,
    completed_bytes:u64,
    prefix_sha256:String,
}

fn state_path(src:&Path,dst:&Path)->PathBuf{
    let mut pair=[path_key(src),path_key(dst)];
    pair.sort();
    let mut digest=Sha256::new();
    digest.update(pair[0].as_bytes());
    digest.update([0]);
    digest.update(pair[1].as_bytes());
    let mut path=std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    path.push("FolderSync");
    path.push("state");
    path.push(format!("{}.json",hex::encode(digest.finalize())));
    path
}


fn is_internal_sync_artifact(path:&Path)->bool{
    let name=path.file_name().and_then(|value|value.to_str()).unwrap_or("");
    name.starts_with(".folder-sync-internal-")
        ||name.starts_with(".folder-sync-backup-")
        ||(name.starts_with(".folder-sync-")&&name.ends_with(".tmp"))
}

fn modified_ns(metadata:&fs::Metadata)->Option<u128>{
    metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|value|value.as_nanos())
}

fn stable_path_identity(path:&Path)->io::Result<String>{
    Ok(path_key(&absolute_lexical(path)?))
}

fn resume_paths(source:&Path,destination:&Path)->io::Result<(PathBuf,PathBuf,String,String)>{
    let source_identity=stable_path_identity(source)?;
    let destination_identity=stable_path_identity(destination)?;
    let mut digest=Sha256::new();
    digest.update(source_identity.as_bytes());
    digest.update([0]);
    digest.update(destination_identity.as_bytes());
    let id=hex::encode(digest.finalize());
    let parent=destination.parent().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"Destination has no parent"))?;
    Ok((
        parent.join(format!(".folder-sync-internal-{id}.part")),
        parent.join(format!(".folder-sync-internal-{id}.checkpoint")),
        source_identity,
        destination_identity,
    ))
}

fn remove_if_exists(path:&Path)->io::Result<()>{
    match fs::remove_file(path){
        Ok(())=>Ok(()),
        Err(error) if error.kind()==io::ErrorKind::NotFound=>Ok(()),
        Err(error)=>Err(error),
    }
}

fn hash_prefix(path:&Path,length:u64)->io::Result<Sha256>{
    let mut input=File::open(path)?;
    let mut hasher=Sha256::new();
    let mut remaining=length;
    let mut buffer=[0u8;65536];
    while remaining>0{
        let wanted=remaining.min(buffer.len() as u64) as usize;
        let count=input.read(&mut buffer[..wanted])?;
        if count==0{return Err(io::Error::new(io::ErrorKind::UnexpectedEof,"Resume part is shorter than its checkpoint"));}
        hasher.update(&buffer[..count]);
        remaining-=count as u64;
    }
    Ok(hasher)
}

fn hash_hex(hasher:&Sha256)->String{
    hex::encode(hasher.clone().finalize())
}

fn save_transfer_checkpoint(path:&Path,checkpoint:&TransferCheckpoint)->io::Result<()>{
    let parent=path.parent().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"Checkpoint has no parent"))?;
    fs::create_dir_all(parent)?;
    let id=TEMP_ID.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
    let temporary=parent.join(format!(".folder-sync-internal-checkpoint-{}-{id}.tmp",std::process::id()));
    let result=(||{
        let bytes=serde_json::to_vec(checkpoint).map_err(|error|io::Error::new(io::ErrorKind::InvalidData,error))?;
        let mut file=OpenOptions::new().write(true).create_new(true).open(&temporary)?;
        let _=set_internal_file_hidden(&temporary,true);
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        replace_file_safely(&temporary,path)?;
        let _=set_internal_file_hidden(path,true);
        Ok(())
    })();
    if result.is_err(){let _=remove_if_exists(&temporary);}
    result
}

fn new_transfer_checkpoint(
    source_path:String,
    destination_path:String,
    source_size:u64,
    source_modified_ns:Option<u128>,
    completed_bytes:u64,
    prefix:&Sha256,
)->TransferCheckpoint{
    TransferCheckpoint{
        version:1,
        source_path,
        destination_path,
        source_size,
        source_modified_ns,
        completed_bytes,
        prefix_sha256:hash_hex(prefix),
    }
}

fn copy_retry(src:&Path,dst:&Path)->io::Result<()>{
    let mut last=io::Error::new(io::ErrorKind::Other,"Transfer failed");
    for attempt in 1..=RETRIES{
        match copy_with_resume(src,dst){
            Ok(())=>return Ok(()),
            Err(error)=>last=io::Error::new(error.kind(),format!("attempt {attempt}/{RETRIES}: {error}")),
        }
        if attempt<RETRIES{thread::sleep(RETRY_DELAY);}
    }
    Err(last)
}

fn copy_with_resume(src:&Path,dst:&Path)->io::Result<()>{
    let source_before=fs::metadata(src)?;
    if !source_before.is_file(){
        return Err(io::Error::new(io::ErrorKind::InvalidInput,"Source is not a regular file"));
    }
    let source_size=source_before.len();
    let source_modified=modified_ns(&source_before);
    let (part,checkpoint_path,source_identity,destination_identity)=resume_paths(src,dst)?;

    // A crash can happen after the completed part replaces the destination but
    // before its checkpoint is removed. Recognize that completed state safely.
    if part.exists()||checkpoint_path.exists(){
        if let Ok(destination_metadata)=fs::symlink_metadata(dst){
            if destination_metadata.is_file()
                && !destination_metadata.file_type().is_symlink()
                && destination_metadata.len()==source_size
            {
                if let (Ok(source_hash),Ok(destination_hash))=(hash_file(src),hash_file(dst)){
                    if source_hash==destination_hash{
                        remove_if_exists(&part)?;
                        remove_if_exists(&checkpoint_path)?;
                        return Ok(());
                    }
                }
            }
        }
    }

    let mut completed=0u64;
    let mut prefix=Sha256::new();
    let mut resumed=false;
    let checkpoint_bytes=match fs::read(&checkpoint_path){
        Ok(bytes)=>Some(bytes),
        Err(error) if error.kind()==io::ErrorKind::NotFound=>None,
        Err(error)=>return Err(error),
    };

    if let Some(bytes)=checkpoint_bytes{
        if let Ok(checkpoint)=serde_json::from_slice::<TransferCheckpoint>(&bytes){
            let identity_matches=checkpoint.version==1
                &&checkpoint.source_path==source_identity
                &&checkpoint.destination_path==destination_identity
                &&checkpoint.source_size==source_size
                &&checkpoint.source_modified_ns==source_modified
                &&checkpoint.completed_bytes<=source_size;
            if identity_matches{
                if let Ok(part_metadata)=fs::symlink_metadata(&part){
                    if part_metadata.is_file()
                        && !part_metadata.file_type().is_symlink()
                        && part_metadata.len()>=checkpoint.completed_bytes
                    {
                        let recovered_prefix=hash_prefix(&part,checkpoint.completed_bytes)?;
                        if hash_hex(&recovered_prefix)==checkpoint.prefix_sha256{
                            completed=checkpoint.completed_bytes;
                            prefix=recovered_prefix;
                            resumed=true;
                        }
                    }
                }
            }
        }
    }

    if !resumed{
        // No trustworthy checkpoint: discard only our reserved partial-transfer
        // artifacts. Never touch the currently installed destination file.
        remove_if_exists(&part)?;
        remove_if_exists(&checkpoint_path)?;
        let mut file=OpenOptions::new().write(true).create_new(true).open(&part)?;
        let _=set_internal_file_hidden(&part,true);
        file.sync_all()?;
        drop(file);
        let initial=new_transfer_checkpoint(
            source_identity.clone(),
            destination_identity.clone(),
            source_size,
            source_modified,
            0,
            &prefix,
        );
        save_transfer_checkpoint(&checkpoint_path,&initial)?;
    }else{
        let _=set_internal_file_hidden(&part,true);
    }

    let mut input=File::open(src)?;
    input.seek(SeekFrom::Start(completed))?;
    let mut output=OpenOptions::new().write(true).read(true).open(&part)?;
    output.set_len(completed)?;
    output.seek(SeekFrom::Start(completed))?;

    let mut buffer=vec![0u8;RESUME_CHUNK_SIZE];
    while completed<source_size{
        let chunk_length=(source_size-completed).min(RESUME_CHUNK_SIZE as u64) as usize;
        let chunk=&mut buffer[..chunk_length];
        input.read_exact(chunk).map_err(|error|io::Error::new(
            error.kind(),
            format!("transfer interrupted at {completed}/{source_size} bytes; last durable checkpoint retained: {error}"),
        ))?;
        output.write_all(chunk).map_err(|error|io::Error::new(
            error.kind(),
            format!("destination write interrupted at {completed}/{source_size} bytes; last durable checkpoint retained: {error}"),
        ))?;
        output.flush()?;
        output.sync_data().map_err(|error|io::Error::new(
            error.kind(),
            format!("could not persist transfer chunk at {completed}/{source_size} bytes: {error}"),
        ))?;

        prefix.update(chunk);
        completed+=chunk_length as u64;
        let checkpoint=new_transfer_checkpoint(
            source_identity.clone(),
            destination_identity.clone(),
            source_size,
            source_modified,
            completed,
            &prefix,
        );
        save_transfer_checkpoint(&checkpoint_path,&checkpoint).map_err(|error|io::Error::new(
            error.kind(),
            format!("could not persist checkpoint at {completed}/{source_size} bytes: {error}"),
        ))?;
    }

    let source_after=fs::metadata(src)?;
    if source_after.len()!=source_size||modified_ns(&source_after)!=source_modified{
        drop(output);
        let _=remove_if_exists(&part);
        let _=remove_if_exists(&checkpoint_path);
        return Err(io::Error::new(io::ErrorKind::Other,"Source changed during transfer; partial data discarded and the next retry will start with a fresh checkpoint"));
    }

    // Re-read the persisted partial from disk instead of trusting only the
    // in-memory digest; this detects destination-side storage corruption too.
    let source_hash=hex::encode(hash_file(src)?);
    let part_hash=hex::encode(hash_file(&part)?);
    let source_final=fs::metadata(src)?;
    if source_final.len()!=source_size||modified_ns(&source_final)!=source_modified{
        drop(output);
        let _=remove_if_exists(&part);
        let _=remove_if_exists(&checkpoint_path);
        return Err(io::Error::new(io::ErrorKind::Other,"Source changed during final verification; partial data discarded"));
    }
    if source_hash!=part_hash{
        drop(output);
        let _=remove_if_exists(&part);
        let _=remove_if_exists(&checkpoint_path);
        return Err(io::Error::new(io::ErrorKind::InvalidData,"Completed transfer failed SHA-256 verification; partial data discarded"));
    }

    if let Ok(modified)=source_before.modified(){
        output.set_times(FileTimes::new().set_modified(modified))?;
    }
    output.sync_all()?;
    drop(output);

    set_internal_file_hidden(&part,false)?;
    if let Err(error)=replace_file_safely(&part,dst){
        let _=set_internal_file_hidden(&part,true);
        return Err(error);
    }
    remove_if_exists(&checkpoint_path)?;
    Ok(())
}

fn collect_files(root:&Path,log_file:&Path,summary:&mut SyncSummary)->(BTreeMap<String,PathBuf>,bool){
    let mut files=BTreeMap::new();
    let mut complete=true;
    for item in WalkDir::new(root).follow_links(false){
        let entry=match item{
            Ok(value)=>value,
            Err(error)=>{
                log(log_file,summary,format!("ERROR scanning {}: {error}",root.display()));
                summary.errors+=1;
                complete=false;
                continue;
            }
        };
        if entry.path()==root{continue;}
        if entry.file_type().is_symlink(){
            log(log_file,summary,format!("SKIP symlink: {}",entry.path().display()));
            summary.skipped+=1;
            continue;
        }
        if entry.file_type().is_file()&&is_internal_sync_artifact(entry.path()){continue;}
        if entry.file_type().is_file(){
            let relative=match entry.path().strip_prefix(root){
                Ok(value)=>value,
                Err(error)=>{
                    log(log_file,summary,format!("ERROR resolving relative path: {error}"));
                    summary.errors+=1;
                    complete=false;
                    continue;
                }
            };
            let Some(key)=relative.to_str() else{
                log(log_file,summary,format!("ERROR unsupported non-Unicode path: {}",entry.path().display()));
                summary.errors+=1;
                complete=false;
                continue;
            };
            files.insert(key.replace('\\',"/"),entry.path().to_path_buf());
        }
    }
    (files,complete)
}

fn save_sync_state(path:&Path,state:&SyncState)->io::Result<()>{
    let parent=path.parent().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"Sync history has no parent directory"))?;
    fs::create_dir_all(parent)?;
    let id=TEMP_ID.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
    let temporary=parent.join(format!(".sync-state-{}-{id}.tmp",std::process::id()));
    let bytes=serde_json::to_vec_pretty(state).map_err(|error|io::Error::new(io::ErrorKind::InvalidData,error))?;
    let mut file=OpenOptions::new().write(true).create_new(true).open(&temporary)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    match replace_file_safely(&temporary,path){
        Ok(())=>Ok(()),
        Err(error)=>{let _=fs::remove_file(&temporary);Err(error)}
    }
}

fn copy_and_verify(source:&Path,destination_root:&Path,relative_key:&str)->io::Result<String>{
    let relative=Path::new(relative_key);
    if let Some(parent)=relative.parent(){
        ensure_dir(destination_root,parent)?;
    }
    let destination=destination_root.join(relative);
    copy_retry(source,&destination)?;
    let source_hash=hex::encode(hash_file(source)?);
    let destination_hash=hex::encode(hash_file(&destination)?);
    if source_hash!=destination_hash{
        return Err(io::Error::new(io::ErrorKind::InvalidData,"Copied content failed SHA-256 verification"));
    }
    Ok(source_hash)
}

fn run_two_way(src:&Path,dst:&Path,log_file:&Path,mut summary:SyncSummary)->SyncSummary{
    log(log_file,&mut summary,"Two-way update started. SHA-256 history is enabled; deletions are not propagated.");
    let history_path=state_path(src,dst);
    let mut state=match fs::read(&history_path){
        Ok(bytes)=>match serde_json::from_slice::<SyncState>(&bytes){
            Ok(value)=>value,
            Err(error)=>{
                log(log_file,&mut summary,format!("ERROR reading sync history: {error}; refusing to sync until the history is repaired."));
                summary.errors+=1;
                return summary;
            }
        },
        Err(error) if error.kind()==io::ErrorKind::NotFound=>SyncState::default(),
        Err(error)=>{
            log(log_file,&mut summary,format!("ERROR reading sync history: {error}"));
            summary.errors+=1;
            return summary;
        }
    };

    let (source_files,source_complete)=collect_files(src,log_file,&mut summary);
    let (destination_files,destination_complete)=collect_files(dst,log_file,&mut summary);
    if !source_complete||!destination_complete{
        log(log_file,&mut summary,"Two-way scan aborted because one or both folder scans were incomplete. Sync history was not changed.");
        return summary;
    }

    let mut keys:BTreeSet<String>=source_files.keys().chain(destination_files.keys()).cloned().collect();
    keys.extend(state.files.keys().cloned());

    for key in keys{
        let source=source_files.get(&key);
        let destination=destination_files.get(&key);
        let baseline=state.files.get(&key).cloned();
        match (source,destination){
            (Some(source_path),Some(destination_path))=>{
                let source_hash=match hash_file(source_path){
                    Ok(value)=>hex::encode(value),
                    Err(error)=>{log(log_file,&mut summary,format!("ERROR HASH source {key}: {error}"));summary.errors+=1;continue;}
                };
                let destination_hash=match hash_file(destination_path){
                    Ok(value)=>hex::encode(value),
                    Err(error)=>{log(log_file,&mut summary,format!("ERROR HASH destination {key}: {error}"));summary.errors+=1;continue;}
                };
                match baseline{
                    None if source_hash==destination_hash=>{
                        state.files.insert(key,source_hash);
                        summary.skipped+=1;
                    }
                    None=>{
                        log(log_file,&mut summary,format!("CONFLICT (no previous history): {key}; neither side was overwritten."));
                        summary.errors+=1;
                    }
                    Some(previous)=>{
                        let source_changed=source_hash!=previous;
                        let destination_changed=destination_hash!=previous;
                        if source_changed&&destination_changed&&source_hash!=destination_hash{
                            log(log_file,&mut summary,format!("CONFLICT (both sides changed): {key}; neither side was overwritten."));
                            summary.errors+=1;
                        }else if source_changed&&!destination_changed{
                            match copy_and_verify(source_path,dst,&key){
                                Ok(new_hash)=>{
                                    state.files.insert(key.clone(),new_hash);
                                    log(log_file,&mut summary,format!("SYNCED source -> destination: {key}"));
                                    summary.copied+=1;
                                }
                                Err(error)=>{log(log_file,&mut summary,format!("ERROR COPY source -> destination {key}: {error}"));summary.errors+=1;}
                            }
                        }else if destination_changed&&!source_changed{
                            match copy_and_verify(destination_path,src,&key){
                                Ok(new_hash)=>{
                                    state.files.insert(key.clone(),new_hash);
                                    log(log_file,&mut summary,format!("SYNCED destination -> source: {key}"));
                                    summary.copied+=1;
                                }
                                Err(error)=>{log(log_file,&mut summary,format!("ERROR COPY destination -> source {key}: {error}"));summary.errors+=1;}
                            }
                        }else{
                            if source_hash==destination_hash{state.files.insert(key,source_hash);}
                            summary.skipped+=1;
                        }
                    }
                }
            }
            (Some(source_path),None)=>{
                if baseline.is_some(){
                    log(log_file,&mut summary,format!("CONFLICT (destination file missing): {key}; possible deletion detected. The remaining copy was preserved."));
                    summary.errors+=1;
                }else{
                    match copy_and_verify(source_path,dst,&key){
                        Ok(new_hash)=>{state.files.insert(key.clone(),new_hash);log(log_file,&mut summary,format!("SYNCED new source file -> destination: {key}"));summary.copied+=1;}
                        Err(error)=>{log(log_file,&mut summary,format!("ERROR COPY source -> destination {key}: {error}"));summary.errors+=1;}
                    }
                }
            }
            (None,Some(destination_path))=>{
                if baseline.is_some(){
                    log(log_file,&mut summary,format!("CONFLICT (source file missing): {key}; possible deletion detected. The remaining copy was preserved."));
                    summary.errors+=1;
                }else{
                    match copy_and_verify(destination_path,src,&key){
                        Ok(new_hash)=>{state.files.insert(key.clone(),new_hash);log(log_file,&mut summary,format!("SYNCED new destination file -> source: {key}"));summary.copied+=1;}
                        Err(error)=>{log(log_file,&mut summary,format!("ERROR COPY destination -> source {key}: {error}"));summary.errors+=1;}
                    }
                }
            }
            (None,None)=>{
                if state.files.remove(&key).is_some(){
                    log(log_file,&mut summary,format!("Both copies are absent; cleared history for {key}. No files were deleted."));
                }
            }
        }
    }

    if let Err(error)=save_sync_state(&history_path,&state){
        log(log_file,&mut summary,format!("ERROR saving two-way sync history: {error}"));
        summary.errors+=1;
    }
    let message=format!("TWO-WAY DONE copied={} skipped={} errors={}",summary.copied,summary.skipped,summary.errors);
    log(log_file,&mut summary,message);
    summary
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
    if c.mode==SyncMode::TwoWay{return run_two_way(&src,&dst,log_file,s);}
    log(log_file,&mut s,"One-way sync started (source to destination).");
    for item in WalkDir::new(&src).follow_links(false){
        let entry=match item{Ok(v)=>v,Err(e)=>{log(log_file,&mut s,format!("ERROR scanning source: {e}"));s.errors+=1;continue;}};
        let rel=match entry.path().strip_prefix(&src){Ok(v) if !v.as_os_str().is_empty()=>v,_=>continue};
        if entry.file_type().is_symlink(){log(log_file,&mut s,format!("SKIP symlink: {}",rel.display()));s.skipped+=1;continue;}
        if entry.file_type().is_file()&&is_internal_sync_artifact(entry.path()){continue;}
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
#[cfg(test)]
mod tests{
    use super::*;use std::sync::atomic::{AtomicU64,Ordering};
    static ID:AtomicU64=AtomicU64::new(1);
    struct Temp(PathBuf);
    impl Temp{fn new()->Self{let p=std::env::temp_dir().join(format!("foldersync-test-{}-{}",std::process::id(),ID.fetch_add(1,Ordering::Relaxed)));fs::create_dir_all(&p).unwrap();Self(p)}}
    impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fn cfg(a:&Path,b:&Path)->SyncConfig{SyncConfig{mode:SyncMode::OneWay,source:a.to_string_lossy().into(),destination:b.to_string_lossy().into(),use_sha256:true,interval_secs:60}}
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

    fn two_way_cfg(a:&Path,b:&Path)->SyncConfig{
        SyncConfig{mode:SyncMode::TwoWay,source:a.to_string_lossy().into(),destination:b.to_string_lossy().into(),use_sha256:true,interval_secs:60}
    }
    #[test]fn two_way_copies_new_files_and_updates_from_either_side(){
        let t=Temp::new();let a=t.0.join("source");let b=t.0.join("dest");
        fs::create_dir_all(&a).unwrap();fs::create_dir_all(&b).unwrap();
        fs::write(a.join("from-source.txt"),b"source version").unwrap();
        let first=run_sync(&two_way_cfg(&a,&b),&t.0.join("log"));
        assert_eq!(first.errors,0);assert_eq!(fs::read(b.join("from-source.txt")).unwrap(),b"source version");
        fs::write(b.join("from-destination.txt"),b"destination version").unwrap();
        let second=run_sync(&two_way_cfg(&a,&b),&t.0.join("log"));
        assert_eq!(second.errors,0);assert_eq!(fs::read(a.join("from-destination.txt")).unwrap(),b"destination version");
        fs::write(a.join("from-source.txt"),b"changed at source").unwrap();
        let third=run_sync(&two_way_cfg(&a,&b),&t.0.join("log"));
        assert_eq!(third.errors,0);assert_eq!(fs::read(b.join("from-source.txt")).unwrap(),b"changed at source");
    }
    #[test]fn two_way_conflict_does_not_overwrite_either_side(){
        let t=Temp::new();let a=t.0.join("source");let b=t.0.join("dest");
        fs::create_dir_all(&a).unwrap();fs::create_dir_all(&b).unwrap();
        fs::write(a.join("file.txt"),b"base").unwrap();
        let first=run_sync(&two_way_cfg(&a,&b),&t.0.join("log"));assert_eq!(first.errors,0);
        fs::write(a.join("file.txt"),b"source edit").unwrap();
        fs::write(b.join("file.txt"),b"destination edit").unwrap();
        let conflict=run_sync(&two_way_cfg(&a,&b),&t.0.join("log"));
        assert_eq!(conflict.errors,1);
        assert_eq!(fs::read(a.join("file.txt")).unwrap(),b"source edit");
        assert_eq!(fs::read(b.join("file.txt")).unwrap(),b"destination edit");
    }


    fn seed_partial_transfer(source:&Path,destination:&Path,completed_bytes:u64)->(PathBuf,PathBuf){
        let (part,checkpoint_path,source_identity,destination_identity)=resume_paths(source,destination).unwrap();
        let metadata=fs::metadata(source).unwrap();
        let mut input=File::open(source).unwrap();
        let mut output=OpenOptions::new().write(true).create_new(true).open(&part).unwrap();
        let mut prefix=Sha256::new();
        let mut copied=0u64;
        let mut buffer=[0u8;65536];
        while copied<completed_bytes{
            let length=(completed_bytes-copied).min(buffer.len() as u64) as usize;
            input.read_exact(&mut buffer[..length]).unwrap();
            output.write_all(&buffer[..length]).unwrap();
            prefix.update(&buffer[..length]);
            copied+=length as u64;
        }
        output.sync_all().unwrap();
        drop(output);
        let checkpoint=new_transfer_checkpoint(
            source_identity,
            destination_identity,
            metadata.len(),
            modified_ns(&metadata),
            completed_bytes,
            &prefix,
        );
        save_transfer_checkpoint(&checkpoint_path,&checkpoint).unwrap();
        (part,checkpoint_path)
    }

    #[test]fn resumes_from_last_durable_chunk_and_keeps_old_destination_until_commit(){
        let t=Temp::new();
        let source_root=t.0.join("source");
        let destination_root=t.0.join("destination");
        fs::create_dir_all(&source_root).unwrap();
        fs::create_dir_all(&destination_root).unwrap();
        let source=source_root.join("large.bin");
        let destination=destination_root.join("large.bin");
        let payload=vec![0x5au8;RESUME_CHUNK_SIZE*2+137];
        fs::write(&source,&payload).unwrap();
        fs::write(&destination,b"previous complete destination").unwrap();

        let (part,checkpoint)=seed_partial_transfer(&source,&destination,RESUME_CHUNK_SIZE as u64);
        // Simulate data written after the last durable checkpoint but before
        // its metadata update; recovery must truncate this uncommitted tail.
        let mut partial=OpenOptions::new().append(true).open(&part).unwrap();
        partial.write_all(b"uncheckpointed tail").unwrap();
        partial.sync_all().unwrap();
        drop(partial);

        assert_eq!(fs::read(&destination).unwrap(),b"previous complete destination");
        copy_retry(&source,&destination).unwrap();
        assert_eq!(fs::read(&destination).unwrap(),payload);
        assert!(!part.exists());
        assert!(!checkpoint.exists());
    }

    #[test]fn changed_source_invalidates_old_resume_checkpoint(){
        let t=Temp::new();
        let source_root=t.0.join("source");
        let destination_root=t.0.join("destination");
        fs::create_dir_all(&source_root).unwrap();
        fs::create_dir_all(&destination_root).unwrap();
        let source=source_root.join("large.bin");
        let destination=destination_root.join("large.bin");
        fs::write(&source,vec![0x11u8;RESUME_CHUNK_SIZE+31]).unwrap();
        let (part,checkpoint)=seed_partial_transfer(&source,&destination,RESUME_CHUNK_SIZE as u64);
        let replacement=vec![0x22u8;RESUME_CHUNK_SIZE+32];
        fs::write(&source,&replacement).unwrap();

        copy_retry(&source,&destination).unwrap();
        assert_eq!(fs::read(&destination).unwrap(),replacement);
        assert!(!part.exists());
        assert!(!checkpoint.exists());
    }


    #[test]fn tampered_resume_prefix_is_rejected_and_restarted(){
        let t=Temp::new();
        let source_root=t.0.join("source");
        let destination_root=t.0.join("destination");
        fs::create_dir_all(&source_root).unwrap();
        fs::create_dir_all(&destination_root).unwrap();
        let source=source_root.join("large.bin");
        let destination=destination_root.join("large.bin");
        let payload=vec![0x37u8;RESUME_CHUNK_SIZE+73];
        fs::write(&source,&payload).unwrap();
        fs::write(&destination,b"previous good copy").unwrap();
        let (part,checkpoint)=seed_partial_transfer(&source,&destination,RESUME_CHUNK_SIZE as u64);

        let mut tampered=OpenOptions::new().write(true).open(&part).unwrap();
        tampered.seek(SeekFrom::Start(0)).unwrap();
        tampered.write_all(b"corrupt").unwrap();
        tampered.sync_all().unwrap();
        drop(tampered);

        copy_retry(&source,&destination).unwrap();
        assert_eq!(fs::read(&destination).unwrap(),payload);
        assert!(!part.exists());
        assert!(!checkpoint.exists());
    }

    #[test]fn internal_transfer_artifacts_are_not_synchronized_as_user_files(){
        let t=Temp::new();
        let source=t.0.join("source");
        let destination=t.0.join("destination");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&destination).unwrap();
        fs::write(source.join(".folder-sync-internal-fake.part"),b"partial").unwrap();
        fs::write(source.join(".folder-sync-backup-fake.tmp"),b"backup").unwrap();
        fs::write(source.join("normal.txt"),b"normal").unwrap();

        let result=run_sync(&cfg(&source,&destination),&t.0.join("log"));
        assert_eq!(result.errors,0);
        assert_eq!(fs::read(destination.join("normal.txt")).unwrap(),b"normal");
        assert!(!destination.join(".folder-sync-internal-fake.part").exists());
        assert!(!destination.join(".folder-sync-backup-fake.tmp").exists());
    }

    #[test]fn equal_hash_is_skipped(){let t=Temp::new();let a=t.0.join("src");let b=t.0.join("dst");fs::create_dir_all(&a).unwrap();fs::create_dir_all(&b).unwrap();fs::write(a.join("f"),b"same").unwrap();fs::write(b.join("f"),b"same").unwrap();let r=run_sync(&cfg(&a,&b),&t.0.join("log"));assert_eq!(r.copied,0);assert_eq!(r.errors,0);}
}
