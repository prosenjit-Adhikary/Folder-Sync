use chrono::Local;
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{cell::RefCell,collections::{BTreeMap,BTreeSet},fs::{self,File,FileTimes,OpenOptions},io::{self,Read,Seek,SeekFrom,Write},path::{Component,Path,PathBuf},thread,time::{Duration,Instant,UNIX_EPOCH}};
use walkdir::WalkDir;
use crate::win_replace::{replace_file_safely,set_internal_file_hidden};

const RESUME_CHUNK_SIZE:usize=8*1024*1024;
const MAX_SUMMARY_LOG_LINES:usize=1200;
const MAX_SYNC_LOG_BYTES:u64=4*1024*1024;
const SYNC_LOG_ROTATIONS:usize=2;
const MAX_SYNC_HISTORY_BYTES:u64=8*1024*1024;
const SYNC_HISTORY_ROTATIONS:usize=3;
const MAX_BACKUP_BYTES:u64=2*1024*1024*1024;
static TEMP_ID:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
static PROFILE_STORE_GATE:std::sync::Mutex<()>=std::sync::Mutex::new(());
static PERSISTENT_FILE_GATE:std::sync::Mutex<()>=std::sync::Mutex::new(());

thread_local!{
    static ACTIVE_BACKUP_RUN_ID:RefCell<Option<String>>=RefCell::new(None);
}
struct BackupRunGuard{previous:Option<String>,run_id:String}
impl BackupRunGuard{
    fn enter()->Self{
        let sequence=TEMP_ID.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        let run_id=format!("{}-{sequence:020}",Local::now().format("%Y%m%d%H%M%S%9f"));
        let previous=ACTIVE_BACKUP_RUN_ID.with(|active|active.replace(Some(run_id.clone())));
        Self{previous,run_id}
    }
}
impl Drop for BackupRunGuard{
    fn drop(&mut self){
        let previous=self.previous.take();
        ACTIVE_BACKUP_RUN_ID.with(|active|{active.replace(previous);});
    }
}
fn active_backup_run_id()->Option<String>{
    ACTIVE_BACKUP_RUN_ID.with(|active|active.borrow().clone())
}

#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum SyncMode{OneWay,TwoWay}
impl Default for SyncMode{fn default()->Self{Self::OneWay}}

#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum ConflictPolicy{Manual,KeepSource,KeepDestination,KeepBoth}
impl Default for ConflictPolicy{fn default()->Self{Self::Manual}}

#[derive(Debug,Clone,Serialize,Deserialize)]
pub struct SyncConfig{
    #[serde(default)] pub mode:SyncMode,
    pub source:String,pub destination:String,
    #[serde(default="default_hash")] pub use_sha256:bool,
    #[serde(default="default_interval")] pub interval_secs:u64,
    #[serde(default="default_profile_name")] pub profile_name:String,
    #[serde(default)] pub conflict_policy:ConflictPolicy,
    #[serde(default)] pub exclusions:Vec<String>,
    #[serde(default="default_retries")] pub network_retries:u32,
    #[serde(default="default_retry_delay")] pub retry_delay_secs:u64,
    #[serde(default)] pub max_bandwidth_kbps:u64,
    #[serde(default="default_true")] pub delete_protection:bool,
    #[serde(default="default_true")] pub version_backup:bool
}
fn default_hash()->bool{true}
fn default_interval()->u64{60}
fn default_profile_name()->String{"Default".into()}
fn default_retries()->u32{6}
fn default_retry_delay()->u64{5}
fn default_true()->bool{true}

#[derive(Debug,Clone,Default,Serialize)]
pub struct SyncSummary{
    pub copied:usize,pub skipped:usize,pub errors:usize,pub planned:usize,
    pub conflicts:usize,pub protected:usize,pub logs:Vec<String>
}

#[derive(Debug,Clone,Serialize,Deserialize)]
pub struct BackupEntry{pub id:String,pub original_path:String,pub created_at:String,pub size:u64}
#[derive(Debug,Clone,Serialize,Deserialize)]
struct StoredBackup{
    entry:BackupEntry,
    backup_file:String,
    #[serde(default)]
    sha256:String,
    #[serde(default)]
    run_id:Option<String>,
}

pub fn log_path()->PathBuf{
    let mut p=std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    p.push("FolderSync");p.push("sync_logs.txt");p
}
pub fn config_path()->PathBuf{
    let mut p=std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    p.push("FolderSync");p.push("config.json");p
}
fn app_data_path()->PathBuf{std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("FolderSync")}
fn profiles_path()->PathBuf{app_data_path().join("profiles.json")}
fn backups_path()->PathBuf{app_data_path().join("backups")}
fn history_path()->PathBuf{app_data_path().join("sync_history.jsonl")}

pub fn list_profiles()->Result<Vec<String>,String>{
    let _guard=PROFILE_STORE_GATE.lock().map_err(|error|format!("Profile store lock failed: {error}"))?;
    let path=profiles_path();
    let data=match fs::read(&path){Ok(v)=>v,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(Vec::new()),Err(e)=>return Err(e.to_string())};
    let profiles:BTreeMap<String,SyncConfig>=serde_json::from_slice(&data).map_err(|e|format!("Invalid profile store: {e}"))?;
    Ok(profiles.keys().cloned().collect())
}
pub fn save_profile(name:&str,config:&SyncConfig)->Result<(),String>{
    let _guard=PROFILE_STORE_GATE.lock().map_err(|error|format!("Profile store lock failed: {error}"))?;
    let name=name.trim();
    if name.is_empty()||name.len()>64||name.chars().any(|c|c.is_control()){return Err("Profile name must be 1-64 printable characters.".into());}
    let path=profiles_path();
    let mut profiles:BTreeMap<String,SyncConfig>=match fs::read(&path){
        Ok(bytes)=>serde_json::from_slice(&bytes).map_err(|e|format!("Invalid profile store: {e}"))?,
        Err(e) if e.kind()==io::ErrorKind::NotFound=>BTreeMap::new(),Err(e)=>return Err(e.to_string())
    };
    let mut saved=config.clone();saved.profile_name=name.to_string();profiles.insert(name.to_string(),saved);
    let parent=path.parent().ok_or("Invalid profile path")?;fs::create_dir_all(parent).map_err(|e|e.to_string())?;
    let temporary=parent.join(format!("profiles-{}.tmp",std::process::id()));
    let bytes=serde_json::to_vec_pretty(&profiles).map_err(|e|e.to_string())?;
    let mut output=OpenOptions::new().write(true).create(true).truncate(true).open(&temporary).map_err(|e|e.to_string())?;
    output.write_all(&bytes).map_err(|e|e.to_string())?;
    output.sync_all().map_err(|e|e.to_string())?;
    drop(output);
    match replace_file_safely(&temporary,&path){Ok(())=>Ok(()),Err(e)=>{let _=remove_if_exists(&temporary);Err(e.to_string())}}
}
pub fn load_profile(name:&str)->Result<SyncConfig,String>{
    let _guard=PROFILE_STORE_GATE.lock().map_err(|error|format!("Profile store lock failed: {error}"))?;
    let bytes=fs::read(profiles_path()).map_err(|e|e.to_string())?;
    let profiles:BTreeMap<String,SyncConfig>=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
    profiles.get(name).cloned().ok_or_else(||format!("Profile not found: {name}"))
}
pub fn delete_profile(name:&str)->Result<(),String>{
    let _guard=PROFILE_STORE_GATE.lock().map_err(|error|format!("Profile store lock failed: {error}"))?;
    let path=profiles_path();let bytes=fs::read(&path).map_err(|e|e.to_string())?;
    let mut profiles:BTreeMap<String,SyncConfig>=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
    if profiles.remove(name).is_none(){return Err(format!("Profile not found: {name}"));}
    let parent=path.parent().ok_or("Invalid profile path")?;
    let temporary=parent.join(format!("profiles-delete-{}.tmp",std::process::id()));
    let result=(||{
        let mut output=OpenOptions::new().write(true).create(true).truncate(true).open(&temporary)?;
        output.write_all(&serde_json::to_vec_pretty(&profiles).map_err(|e|io::Error::new(io::ErrorKind::InvalidData,e))?)?;
        output.sync_all()?;
        drop(output);
        replace_file_safely(&temporary,&path)
    })();
    if result.is_err(){let _=remove_if_exists(&temporary);}
    result.map_err(|e|e.to_string())
}
fn validate_backup_file(stored:&StoredBackup,path:&Path,verify_hash:bool)->io::Result<()>{
    let metadata=fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink()||!metadata.is_file(){
        return Err(io::Error::new(io::ErrorKind::InvalidInput,"Backup is not a regular file"));
    }
    if metadata.len()!=stored.entry.size{
        return Err(io::Error::new(io::ErrorKind::InvalidData,"Backup size does not match its manifest"));
    }
    if verify_hash&&!stored.sha256.is_empty(){
        let actual=hex::encode(hash_file(path)?);
        if actual!=stored.sha256{
            return Err(io::Error::new(io::ErrorKind::InvalidData,"Backup SHA-256 verification failed"));
        }
    }
    Ok(())
}

pub fn list_backups()->Result<Vec<BackupEntry>,String>{
    let root=backups_path();let mut entries=Vec::new();
    let dir=match fs::read_dir(&root){Ok(v)=>v,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(entries),Err(e)=>return Err(e.to_string())};
    for item in dir{
        let item=item.map_err(|e|e.to_string())?;let path=item.path();
        if path.extension().and_then(|v|v.to_str())!=Some("json"){continue;}
        let bytes=fs::read(path).map_err(|e|e.to_string())?;
        if let Ok(stored)=serde_json::from_slice::<StoredBackup>(&bytes){
            if stored.entry.id.is_empty()
                ||stored.entry.id.len()>80
                ||!stored.entry.id.chars().all(|c|c.is_ascii_alphanumeric()||c=='-')
                ||stored.backup_file!=format!("{}.bak",stored.entry.id)
            {continue;}
            let backup_path=root.join(&stored.backup_file);
            if validate_backup_file(&stored,&backup_path,false).is_ok(){entries.push(stored.entry);}
        }
    }
    entries.sort_by(|a,b|b.created_at.cmp(&a.created_at));Ok(entries)
}
pub fn restore_backup(id:&str)->Result<String,String>{
    if id.is_empty()||id.len()>80||!id.chars().all(|c|c.is_ascii_alphanumeric()||c=='-'){return Err("Invalid backup identifier.".into());}
    let root=backups_path();let bytes=fs::read(root.join(format!("{id}.json"))).map_err(|e|e.to_string())?;
    let stored:StoredBackup=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
    if stored.entry.id!=id||stored.backup_file!=format!("{id}.bak"){return Err("Backup metadata failed validation.".into());}
    let backup=root.join(&stored.backup_file);
    validate_backup_file(&stored,&backup,true).map_err(|e|format!("Backup integrity check failed: {e}"))?;
    let destination=PathBuf::from(&stored.entry.original_path);
    let parent=destination.parent().ok_or("Original destination has no parent")?;
    fs::create_dir_all(parent).map_err(|e|e.to_string())?;
    let temporary=parent.join(format!(".folder-sync-internal-restore-{id}.tmp"));
    let result=(||{
        let mut input=File::open(&backup).map_err(|e|e.to_string())?;
        let mut output=OpenOptions::new().write(true).create_new(true).open(&temporary).map_err(|e|e.to_string())?;
        io::copy(&mut input,&mut output).map_err(|e|e.to_string())?;output.sync_all().map_err(|e|e.to_string())?;drop(output);
        if destination.exists(){backup_existing_file(&destination).map_err(|e|e.to_string())?;}
        replace_file_safely(&temporary,&destination).map_err(|e|e.to_string())?;
        Ok(format!("Restored {} from backup {}.",destination.display(),id))
    })();
    if result.is_err(){let _=remove_if_exists(&temporary);}result
}
fn csv_field(value:Option<&serde_json::Value>)->String{
    let mut text=match value{
        Some(serde_json::Value::String(value))=>value.clone(),
        Some(serde_json::Value::Null)|None=>String::new(),
        Some(value)=>value.to_string(),
    };
    if matches!(value,Some(serde_json::Value::String(_)))
        &&matches!(text.trim_start().chars().next(),Some('='|'+'|'-'|'@'|'\t'|'\r'))
    {
        // Quoting alone does not prevent spreadsheet formula execution.
        text.insert(0,'\'');
    }
    format!("\"{}\"",text.replace('"',"\"\""))
}

fn sync_history_csv(content:&str)->String{
    let mut output=String::from("timestamp,profile,mode,copied,skipped,errors,planned,conflicts,protected\n");
    for line in content.lines(){
        let Ok(v)=serde_json::from_str::<serde_json::Value>(line) else{continue;};
        let fields=["timestamp","profile","mode","copied","skipped","errors","planned","conflicts","protected"];
        let row=fields.iter().map(|key|csv_field(v.get(*key))).collect::<Vec<_>>().join(",");
        output.push_str(&row);output.push('\n');
    }
    output
}

pub fn export_sync_history()->Result<String,String>{
    let _guard=PERSISTENT_FILE_GATE.lock().map_err(|error|format!("Sync history lock failed: {error}"))?;
    let content=read_rotated_file_series(&history_path(),SYNC_HISTORY_ROTATIONS).map_err(|error|error.to_string())?;
    let target=app_data_path().join("sync-history.csv");
    let output=sync_history_csv(&content);
    fs::create_dir_all(app_data_path()).map_err(|e|e.to_string())?;
    fs::write(&target,output).map_err(|e|e.to_string())?;Ok(target.to_string_lossy().to_string())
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
    let id=TEMP_ID.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
    let tmp=parent.join(format!("config-{}-{id}.tmp",std::process::id()));
    let data=serde_json::to_vec_pretty(c).map_err(|e|e.to_string())?;
    let result=(||{
        let mut output=OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        output.write_all(&data)?;
        output.sync_all()?;
        drop(output);
        replace_file_safely(&tmp,&p)
    })();
    if result.is_err(){let _=remove_if_exists(&tmp);}
    result.map_err(|e|e.to_string())
}
const MAX_BACKUP_ENTRIES:usize=200;

fn write_backup_manifest(root:&Path,target:&Path,stored:&StoredBackup,replace:bool)->io::Result<()>{
    // The manifest target must be the exact direct-child JSON path discovered
    // by read_dir (for an update) or constructed from a freshly generated ID.
    // Never derive a filesystem path from the untrusted stored manifest ID.
    if target.parent()!=Some(root)||target.extension().and_then(|value|value.to_str())!=Some("json"){
        return Err(io::Error::new(io::ErrorKind::InvalidInput,"Backup manifest target is outside the backup store"));
    }
    let sequence=TEMP_ID.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
    let temporary=root.join(format!(".backup-manifest-{sequence}.tmp"));
    let bytes=serde_json::to_vec(stored).map_err(|error|io::Error::new(io::ErrorKind::InvalidData,error))?;
    let result=(||{
        let mut output=OpenOptions::new().write(true).create_new(true).open(&temporary)?;
        output.write_all(&bytes)?;
        output.sync_all()?;
        drop(output);
        if replace{replace_file_safely(&temporary,target)}else{fs::rename(&temporary,target)}
    })();
    if result.is_err(){let _=remove_if_exists(&temporary);}
    result
}

fn backup_existing_file(destination:&Path)->io::Result<()>{
    backup_existing_file_in(destination,&backups_path())
}

fn backup_existing_file_in(destination:&Path,root:&Path)->io::Result<()>{
    let current_run_id=active_backup_run_id();
    let metadata=match fs::symlink_metadata(destination){
        Ok(value)=>value,Err(error) if error.kind()==io::ErrorKind::NotFound=>return Ok(()),Err(error)=>return Err(error)
    };
    if metadata.file_type().is_symlink()||!metadata.is_file(){return Err(io::Error::new(io::ErrorKind::InvalidInput,"Refusing to back up a non-regular destination file"));}
    fs::create_dir_all(root)?;
    let destination_key=path_key(destination);
    let destination_hash=hex::encode(hash_file(destination)?);

    // Retries can reach the backup step repeatedly when the final replacement
    // is blocked (for example, by a Windows file lock). Reuse a verified
    // backup of the same path and exact content instead of filling the disk.
    if let Ok(items)=fs::read_dir(root){
        for item in items.flatten(){
            let manifest_path=item.path();
            if manifest_path.extension().and_then(|value|value.to_str())!=Some("json"){continue;}
            let Ok(bytes)=fs::read(&manifest_path) else{continue;};
            let Ok(mut stored)=serde_json::from_slice::<StoredBackup>(&bytes) else{continue;};
            if path_key(Path::new(&stored.entry.original_path))!=destination_key
                ||stored.entry.size!=metadata.len()
            {continue;}
            let backup_name=Path::new(&stored.backup_file);
            if backup_name.components().count()!=1
                ||backup_name.file_name().and_then(|value|value.to_str())!=Some(stored.backup_file.as_str())
            {continue;}
            let backup_path=root.join(backup_name);
            if let Ok(existing_hash)=hash_file(&backup_path){
                if hex::encode(existing_hash)==destination_hash{
                    if let Some(run_id)=current_run_id.as_ref(){
                        if stored.run_id.as_ref()!=Some(run_id){
                            stored.run_id=Some(run_id.clone());
                            write_backup_manifest(root,&manifest_path,&stored,true)?;
                        }
                    }
                    return Ok(());
                }
            }
        }
    }

    let counter=TEMP_ID.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
    let id=format!("{}-{counter}",Local::now().format("%Y%m%d%H%M%S%3f"));
    let backup_file=format!("{id}.bak");let backup_path=root.join(&backup_file);
    let mut input=File::open(destination)?;
    let opened_metadata=input.metadata()?;
    if !opened_metadata.is_file()||opened_metadata.len()!=metadata.len(){
        return Err(io::Error::new(io::ErrorKind::InvalidData,"Destination changed before backup could start"));
    }
    let mut output=OpenOptions::new().write(true).create_new(true).open(&backup_path)?;
    let copied_hash=(||{
        let mut hasher=Sha256::new();
        let mut copied=0u64;
        let mut buffer=[0u8;65536];
        loop{
            let count=input.read(&mut buffer)?;
            if count==0{break;}
            output.write_all(&buffer[..count])?;
            hasher.update(&buffer[..count]);
            copied=copied.saturating_add(count as u64);
        }
        output.sync_all()?;
        let after=input.metadata()?;
        if copied!=metadata.len()
            ||after.len()!=metadata.len()
            ||modified_ns(&after)!=modified_ns(&metadata)
        {
            return Err(io::Error::new(io::ErrorKind::InvalidData,"Destination changed while its backup was being created"));
        }
        Ok(hex::encode(hasher.finalize()))
    })();
    drop(output);
    let sha256=match copied_hash{
        Ok(value)=>value,
        Err(error)=>{let _=remove_if_exists(&backup_path);return Err(error);}
    };
    let entry=BackupEntry{id:id.clone(),original_path:destination.to_string_lossy().to_string(),created_at:Local::now().to_rfc3339(),size:metadata.len()};
    let stored=StoredBackup{entry,backup_file,sha256,run_id:current_run_id};
    let new_manifest=root.join(format!("{id}.json"));
    if let Err(error)=write_backup_manifest(root,&new_manifest,&stored,false){
        let _=remove_if_exists(&backup_path);
        return Err(error);
    }
    // The entire current sync batch is retained until the sync has finished.
    Ok(())
}

fn prune_backup_store(root:&Path,active_run_id:Option<&str>){
    let Ok(items)=fs::read_dir(root) else{return;};
    let mut entries=Vec::<(String,PathBuf,PathBuf,String,Option<String>)>::new();
    let mut referenced=BTreeSet::<String>::new();
    for item in items.flatten(){
        let manifest_path=item.path();
        if manifest_path.extension().and_then(|value|value.to_str())!=Some("json"){continue;}
        let Ok(bytes)=fs::read(&manifest_path) else{continue;};
        let Ok(stored)=serde_json::from_slice::<StoredBackup>(&bytes) else{continue;};
        let backup_name=Path::new(&stored.backup_file);
        if backup_name.components().count()!=1
            ||backup_name.file_name().and_then(|value|value.to_str())!=Some(stored.backup_file.as_str())
        {continue;}
        let backup_path=root.join(backup_name);
        if backup_path.is_file(){
            referenced.insert(stored.backup_file.clone());
            entries.push((stored.entry.created_at,manifest_path,backup_path,stored.backup_file,stored.run_id));
        }
    }
    entries.sort_by(|left,right|right.0.cmp(&left.0));

    // Preserve the complete current backup-producing run. On a no-op run,
    // keep the latest stored run rather than pruning it just because no new
    // destination files needed a backup.
    let active_present=active_run_id.filter(|run_id|{
        entries.iter().any(|entry|entry.4.as_deref()==Some(*run_id))
    }).map(str::to_string);
    let latest_stored_run=entries.iter()
        .filter_map(|entry|entry.4.as_ref())
        .max()
        .cloned();
    let protected_run_id=active_present.or(latest_stored_run);

    let mut total_bytes=entries.iter().fold(0u64,|total,(_,_,backup,_,_)|{
        total.saturating_add(fs::metadata(backup).map(|value|value.len()).unwrap_or(0))
    });
    let mut retained=entries.len();
    let mut deletions=entries.into_iter().enumerate().filter_map(|(index,item)|{
        let belongs_to_protected_run=protected_run_id.as_ref()
            .is_some_and(|run_id|item.4.as_ref()==Some(run_id));
        if index<10||belongs_to_protected_run{return None;}
        Some(item)
    }).collect::<Vec<_>>();
    deletions.reverse();
    for (_,manifest_path,backup_path,_,_) in deletions{
        if retained<=MAX_BACKUP_ENTRIES&&total_bytes<=MAX_BACKUP_BYTES{break;}
        let size=fs::metadata(&backup_path).map(|value|value.len()).unwrap_or(0);
        let _=remove_if_exists(&backup_path);
        let _=remove_if_exists(&manifest_path);
        retained=retained.saturating_sub(1);
        total_bytes=total_bytes.saturating_sub(size);
    }

    // A power loss can leave a completed .bak file without its JSON manifest.
    // Keep recent orphan files briefly for diagnosis, then remove only stale
    // unreferenced backups so they cannot accumulate forever.
    if let Ok(items)=fs::read_dir(root){
        for item in items.flatten(){
            let backup_path=item.path();
            if backup_path.extension().and_then(|value|value.to_str())!=Some("bak"){continue;}
            let Some(name)=backup_path.file_name().and_then(|value|value.to_str()) else{continue;};
            if referenced.contains(name){continue;}
            let stale=item.metadata().ok()
                .and_then(|metadata|metadata.modified().ok())
                .and_then(|modified|std::time::SystemTime::now().duration_since(modified).ok())
                .map(|age|age>Duration::from_secs(24*60*60))
                .unwrap_or(false);
            if stale{let _=remove_if_exists(&backup_path);}
        }
    }
}

fn rotated_path(path:&Path,generation:usize)->PathBuf{
    let name=path.file_name().map(|value|value.to_string_lossy().into_owned()).unwrap_or_else(||"sync-data".into());
    path.with_file_name(format!("{name}.{generation}"))
}

fn rotate_file_if_needed(path:&Path,max_bytes:u64,rotations:usize)->io::Result<()>{
    let metadata=match fs::symlink_metadata(path){
        Ok(value)=>value,Err(error) if error.kind()==io::ErrorKind::NotFound=>return Ok(()),Err(error)=>return Err(error)
    };
    if metadata.file_type().is_symlink()||!metadata.is_file(){
        return Err(io::Error::new(io::ErrorKind::InvalidInput,"Refusing to rotate a non-regular sync log"));
    }
    if metadata.len()<max_bytes{return Ok(());}
    for generation in (1..=rotations).rev(){
        let source=if generation==1{path.to_path_buf()}else{rotated_path(path,generation-1)};
        let target=rotated_path(path,generation);
        match fs::remove_file(&target){
            Ok(())=>{},Err(error) if error.kind()==io::ErrorKind::NotFound=>{},Err(error)=>return Err(error)
        }
        match fs::symlink_metadata(&source){
            Ok(source_metadata) if source_metadata.file_type().is_symlink()||!source_metadata.is_file()=>{
                return Err(io::Error::new(io::ErrorKind::InvalidInput,"Refusing to move a non-regular sync log rotation"));
            }
            Ok(_)=>fs::rename(&source,&target)?,
            Err(error) if error.kind()==io::ErrorKind::NotFound=>{},
            Err(error)=>return Err(error)
        }
    }
    Ok(())
}

fn read_rotated_file_series(path:&Path,rotations:usize)->io::Result<String>{
    let mut content=String::new();
    for generation in (1..=rotations).rev(){
        match fs::read_to_string(rotated_path(path,generation)){
            Ok(value)=>content.push_str(&value),
            Err(error) if error.kind()==io::ErrorKind::NotFound=>{},
            Err(error)=>return Err(error)
        }
    }
    match fs::read_to_string(path){
        Ok(value)=>content.push_str(&value),
        Err(error) if error.kind()==io::ErrorKind::NotFound=>{},
        Err(error)=>return Err(error)
    }
    Ok(content)
}

fn append_sync_report(config:&SyncConfig,summary:&SyncSummary)->io::Result<()>{
    let _guard=PERSISTENT_FILE_GATE.lock().map_err(|error|io::Error::new(io::ErrorKind::Other,format!("Sync history lock failed: {error}")))?;
    let path=history_path();if let Some(parent)=path.parent(){fs::create_dir_all(parent)?;}
    rotate_file_if_needed(&path,MAX_SYNC_HISTORY_BYTES,SYNC_HISTORY_ROTATIONS)?;
    let value=serde_json::json!({
        "timestamp":Local::now().to_rfc3339(),"profile":config.profile_name,
        "mode":match config.mode{SyncMode::OneWay=>"one_way",SyncMode::TwoWay=>"two_way"},
        "copied":summary.copied,"skipped":summary.skipped,"errors":summary.errors,
        "planned":summary.planned,"conflicts":summary.conflicts,"protected":summary.protected
    });
    let mut file=OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file,"{}",value)?;file.sync_data()
}
fn push_summary_log(s:&mut SyncSummary,line:String,log_path:&Path){
    if s.logs.len()<MAX_SUMMARY_LOG_LINES{
        s.logs.push(line);
    }else if s.logs.len()==MAX_SUMMARY_LOG_LINES{
        s.logs.push(format!("Additional activity lines were saved to {}.",log_path.display()));
    }
}

fn log(p:&Path,s:&mut SyncSummary,msg:impl AsRef<str>){
    let line=format!("[{}] {}",Local::now().format("%Y-%m-%d %H:%M:%S"),msg.as_ref());
    push_summary_log(s,line.clone(),p);
    if let Some(parent)=p.parent(){let _=fs::create_dir_all(parent);}
    let Ok(_guard)=PERSISTENT_FILE_GATE.lock() else{return;};
    if rotate_file_if_needed(p,MAX_SYNC_LOG_BYTES,SYNC_LOG_ROTATIONS).is_err(){return;}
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
pub fn validate_options(c:&SyncConfig)->Result<(),String>{
    if !(10..=86400).contains(&c.interval_secs){return Err("Sync interval must be between 10 and 86400 seconds.".into());}
    if !(1..=10).contains(&c.network_retries){return Err("Network retry attempts must be between 1 and 10.".into());}
    if !(1..=60).contains(&c.retry_delay_secs){return Err("Network retry delay must be between 1 and 60 seconds.".into());}
    if c.max_bandwidth_kbps>10_000_000{return Err("Bandwidth limit is too large.".into());}
    if c.exclusions.len()>100||c.exclusions.iter().any(|rule|rule.len()>256||rule.chars().any(|ch|ch.is_control())){return Err("Use at most 100 exclusion rules, each up to 256 printable characters.".into());}
    if c.profile_name.trim().is_empty()||c.profile_name.len()>64||c.profile_name.chars().any(|ch|ch.is_control()){return Err("Invalid profile name.".into());}
    Ok(())
}

pub fn validate(c:&SyncConfig)->Result<(PathBuf,PathBuf),String>{
    if c.source.trim().is_empty()||c.destination.trim().is_empty(){return Err("Select both source and destination folders.".into());}
    validate_options(c)?;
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

#[cfg(windows)]
fn normalize_windows_state_keys(state:&mut SyncState)->Result<(),String>{
    let mut normalized=BTreeMap::<String,String>::new();
    for (key,hash) in std::mem::take(&mut state.files){
        let key=key.to_lowercase();
        if let Some(previous)=normalized.get(&key){
            if previous!=&hash{
                return Err(format!("Existing two-way history contains case-colliding entries for {key}; refusing to guess which baseline is valid."));
            }
        }else{
            normalized.insert(key,hash);
        }
    }
    state.files=normalized;
    Ok(())
}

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

fn wildcard_match(pattern:&str,text:&str)->bool{
    // Match Unicode scalar values rather than UTF-8 bytes so '?' means one
    // visible character for both ASCII and non-ASCII Windows filenames.
    let p=pattern.to_lowercase().replace('\\',"/");
    let t=text.to_lowercase().replace('\\',"/");
    let pattern_chars=p.chars().collect::<Vec<_>>();
    let text_chars=t.chars().collect::<Vec<_>>();
    let (mut pi,mut ti,mut star,mut retry)=(0usize,0usize,None,0usize);
    while ti<text_chars.len(){
        let current=text_chars[ti];
        if pi<pattern_chars.len()
            &&((pattern_chars[pi]=='?'&&current!='/')||pattern_chars[pi]==current)
        {pi+=1;ti+=1;}
        else if pi<pattern_chars.len()&&pattern_chars[pi]=='*'{star=Some(pi);pi+=1;retry=ti;}
        else if let Some(star_index)=star{
            // A single '*' never consumes a path separator. Directory
            // recursion is expressed by matching each directory prefix.
            if retry>=text_chars.len()||text_chars[retry]=='/'{return false;}
            pi=star_index+1;retry+=1;ti=retry;
        }
        else{return false;}
    }
    while pi<pattern_chars.len()&&pattern_chars[pi]=='*'{pi+=1;}
    pi==pattern_chars.len()
}
fn is_excluded_relative(relative:&Path,rules:&[String])->bool{
    let normalized=relative.to_string_lossy().replace('\\',"/");
    let parts=normalized.split('/').collect::<Vec<_>>();
    for raw in rules{
        let rule=raw.trim();
        if rule.is_empty(){continue;}
        let rule=rule.replace('\\',"/");
        if wildcard_match(&rule,&normalized)
            ||parts.iter().any(|part|wildcard_match(&rule,part))
        {return true;}
        let mut prefix=String::new();
        for part in &parts{
            if !prefix.is_empty(){prefix.push('/');}
            prefix.push_str(part);
            if wildcard_match(&rule,&prefix){return true;}
        }
    }
    false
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

fn copy_retry_with_config(src:&Path,dst:&Path,config:&SyncConfig)->io::Result<()>{
    retry_transfer(src,dst,config.network_retries,Duration::from_secs(config.retry_delay_secs),config.max_bandwidth_kbps,config.version_backup)
}
fn retry_transfer(src:&Path,dst:&Path,retries:u32,delay:Duration,bandwidth_kbps:u64,backup_enabled:bool)->io::Result<()>{
    let mut last=io::Error::new(io::ErrorKind::Other,"Transfer failed");
    let attempts=retries.clamp(1,10);
    for attempt in 1..=attempts{
        match copy_with_resume_options(src,dst,bandwidth_kbps,backup_enabled){
            Ok(())=>return Ok(()),
            Err(error)=>last=io::Error::new(error.kind(),format!("attempt {attempt}/{attempts}: {error}")),
        }
        if attempt<attempts{thread::sleep(delay.min(Duration::from_secs(60)));}
    }
    Err(last)
}
fn copy_with_resume_options(src:&Path,dst:&Path,bandwidth_kbps:u64,backup_enabled:bool)->io::Result<()>{
    copy_with_resume_options_using_backup_root(src,dst,bandwidth_kbps,backup_enabled,&backups_path())
}
fn copy_with_resume_options_using_backup_root(src:&Path,dst:&Path,bandwidth_kbps:u64,backup_enabled:bool,backup_root:&Path)->io::Result<()>{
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
        let file=OpenOptions::new().write(true).create_new(true).open(&part)?;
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
    let transfer_started=Instant::now();
    let mut transferred_this_attempt=0u64;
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
        transferred_this_attempt=transferred_this_attempt.saturating_add(chunk_length as u64);
        if bandwidth_kbps>0{
            let bytes_per_second=bandwidth_kbps.saturating_mul(1024).max(1);
            let target=Duration::from_secs_f64(transferred_this_attempt as f64/bytes_per_second as f64);
            let elapsed=transfer_started.elapsed();
            if target>elapsed{thread::sleep(target-elapsed);}
        }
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
    if backup_enabled{backup_existing_file_in(dst,backup_root)?;}
    if let Err(error)=replace_file_safely(&part,dst){
        let _=set_internal_file_hidden(&part,true);
        return Err(error);
    }
    remove_if_exists(&checkpoint_path)?;
    Ok(())
}

fn collect_files(root:&Path,log_file:&Path,summary:&mut SyncSummary,rules:&[String],case_insensitive:bool)->(BTreeMap<String,PathBuf>,bool){
    let mut files=BTreeMap::<String,PathBuf>::new();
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
        let relative=match entry.path().strip_prefix(root){Ok(value)=>value,Err(error)=>{log(log_file,summary,format!("ERROR resolving relative path: {error}"));summary.errors+=1;complete=false;continue;}};
        if is_excluded_relative(relative,rules){summary.skipped+=1;continue;}
        if entry.file_type().is_symlink(){
            log(log_file,summary,format!("SKIP symlink: {}",entry.path().display()));
            summary.skipped+=1;
            continue;
        }
        if entry.file_type().is_file()&&is_internal_sync_artifact(entry.path()){continue;}
        if entry.file_type().is_file(){
            let Some(key)=relative.to_str() else{
                log(log_file,summary,format!("ERROR unsupported non-Unicode path: {}",entry.path().display()));
                summary.errors+=1;
                complete=false;
                continue;
            };
            let raw_key=key.replace('\\',"/");
            #[cfg(windows)]
            let normalized_key=if case_insensitive{raw_key.to_lowercase()}else{raw_key};
            #[cfg(not(windows))]
            let normalized_key=raw_key;
            if let Some(existing)=files.get(&normalized_key){
                if existing!=entry.path(){
                    log(log_file,summary,format!("ERROR case-insensitive path collision in {}: {} conflicts with {}",root.display(),existing.display(),entry.path().display()));
                    summary.errors+=1;
                    complete=false;
                }
                continue;
            }
            files.insert(normalized_key,entry.path().to_path_buf());
        }
    }
    (files,complete)
}


fn collect_preview_files(root:&Path,log_file:&Path,summary:&mut SyncSummary,rules:&[String],case_insensitive:bool)->(BTreeMap<String,PathBuf>,bool){
    match fs::symlink_metadata(root){
        Err(error) if error.kind()==io::ErrorKind::NotFound=>(BTreeMap::new(),true),
        Err(error)=>{
            log(log_file,summary,format!("PREVIEW ERROR scanning {}: {error}",root.display()));
            summary.errors+=1;
            (BTreeMap::new(),false)
        }
        Ok(_)=>collect_files(root,log_file,summary,rules,case_insensitive)
    }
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

fn copy_and_verify(source:&Path,destination_root:&Path,relative_key:&str,config:&SyncConfig)->io::Result<String>{
    let relative=Path::new(relative_key);
    if let Some(parent)=relative.parent(){
        ensure_dir(destination_root,parent)?;
    }
    let destination=destination_root.join(relative);
    copy_retry_with_config(source,&destination,config)?;
    let source_hash=hex::encode(hash_file(source)?);
    let destination_hash=hex::encode(hash_file(&destination)?);
    if source_hash!=destination_hash{
        return Err(io::Error::new(io::ErrorKind::InvalidData,"Copied content failed SHA-256 verification"));
    }
    Ok(source_hash)
}

fn conflict_alternate_key(src:&Path,dst:&Path,key:&str)->String{
    let relative=Path::new(key);let parent=relative.parent().unwrap_or_else(||Path::new(""));
    let name=relative.file_name().and_then(|v|v.to_str()).unwrap_or("file");
    let stem=relative.file_stem().and_then(|v|v.to_str()).unwrap_or(name);
    let extension=relative.extension().and_then(|v|v.to_str());
    let timestamp=Local::now().format("%Y%m%d-%H%M%S");
    for index in 1..1000{
        let suffix=if index==1{String::new()}else{format!(" ({index})")};
        let filename=match extension{Some(ext)=>format!("{stem} (conflict from destination {timestamp}){suffix}.{ext}"),None=>format!("{stem} (conflict from destination {timestamp}){suffix}")};
        let candidate=parent.join(filename);
        if !src.join(&candidate).exists()&&!dst.join(&candidate).exists(){return candidate.to_string_lossy().replace('\\',"/");}
    }
    format!("{key}.destination-conflict")
}
fn resolve_conflict(
    source_path:&Path,destination_path:&Path,src:&Path,dst:&Path,key:&str,
    config:&SyncConfig,state:&mut SyncState,log_file:&Path,summary:&mut SyncSummary
){
    summary.conflicts+=1;
    match config.conflict_policy{
        ConflictPolicy::Manual=>{
            log(log_file,summary,format!("CONFLICT: {key}; neither side was overwritten (manual resolution policy)."));
            summary.errors+=1;
        }
        ConflictPolicy::KeepSource=>{
            match copy_and_verify(source_path,dst,key,config){
                Ok(hash)=>{state.files.insert(key.to_string(),hash);summary.copied+=1;log(log_file,summary,format!("CONFLICT RESOLVED (keep source): {key}"));}
                Err(error)=>{summary.errors+=1;log(log_file,summary,format!("ERROR resolving conflict (keep source) {key}: {error}"));}
            }
        }
        ConflictPolicy::KeepDestination=>{
            match copy_and_verify(destination_path,src,key,config){
                Ok(hash)=>{state.files.insert(key.to_string(),hash);summary.copied+=1;log(log_file,summary,format!("CONFLICT RESOLVED (keep destination): {key}"));}
                Err(error)=>{summary.errors+=1;log(log_file,summary,format!("ERROR resolving conflict (keep destination) {key}: {error}"));}
            }
        }
        ConflictPolicy::KeepBoth=>{
            let alternate=conflict_alternate_key(src,dst,key);
            match copy_and_verify(destination_path,src,&alternate,config){
                Ok(alternate_hash)=>{
                    let alternate_source=src.join(Path::new(&alternate));
                    match copy_and_verify(&alternate_source,dst,&alternate,config){
                        Ok(_)=>match copy_and_verify(source_path,dst,key,config){
                            Ok(source_hash)=>{
                                state.files.insert(key.to_string(),source_hash);state.files.insert(alternate,alternate_hash);
                                summary.copied+=2;log(log_file,summary,format!("CONFLICT RESOLVED (keep both): {key}; destination version preserved as a conflict copy."));
                            }
                            Err(error)=>{summary.errors+=1;log(log_file,summary,format!("ERROR installing source version during keep-both for {key}: {error}"));}
                        },
                        Err(error)=>{summary.errors+=1;log(log_file,summary,format!("ERROR copying conflict copy to destination for {key}: {error}"));}
                    }
                }
                Err(error)=>{summary.errors+=1;log(log_file,summary,format!("ERROR preserving destination version for {key}: {error}"));}
            }
        }
    }
}

fn run_two_way(src:&Path,dst:&Path,log_file:&Path,mut summary:SyncSummary,config:&SyncConfig)->SyncSummary{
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

    #[cfg(windows)]
    if let Err(error)=normalize_windows_state_keys(&mut state){
        log(log_file,&mut summary,format!("ERROR normalizing Windows two-way history: {error}"));
        summary.errors+=1;
        return summary;
    }

    let (source_files,source_complete)=collect_files(src,log_file,&mut summary,&config.exclusions,true);
    let (destination_files,destination_complete)=collect_files(dst,log_file,&mut summary,&config.exclusions,true);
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
                        resolve_conflict(source_path,destination_path,src,dst,&key,config,&mut state,log_file,&mut summary);
                    }
                    Some(previous)=>{
                        let source_changed=source_hash!=previous;
                        let destination_changed=destination_hash!=previous;
                        if source_changed&&destination_changed&&source_hash!=destination_hash{
                            resolve_conflict(source_path,destination_path,src,dst,&key,config,&mut state,log_file,&mut summary);
                        }else if source_changed&&!destination_changed{
                            match copy_and_verify(source_path,dst,&key,config){
                                Ok(new_hash)=>{
                                    state.files.insert(key.clone(),new_hash);
                                    log(log_file,&mut summary,format!("SYNCED source -> destination: {key}"));
                                    summary.copied+=1;
                                }
                                Err(error)=>{log(log_file,&mut summary,format!("ERROR COPY source -> destination {key}: {error}"));summary.errors+=1;}
                            }
                        }else if destination_changed&&!source_changed{
                            match copy_and_verify(destination_path,src,&key,config){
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
                    log(log_file,&mut summary,format!("PROTECTED (destination file missing): {key}; possible deletion detected. The remaining copy was preserved."));
                    summary.protected+=1;summary.conflicts+=1;summary.errors+=1;
                }else{
                    let source_relative=source_path.strip_prefix(src).unwrap_or(Path::new(&key)).to_string_lossy().replace('\\',"/");
                    match copy_and_verify(source_path,dst,&source_relative,config){
                        Ok(new_hash)=>{state.files.insert(key.clone(),new_hash);log(log_file,&mut summary,format!("SYNCED new source file -> destination: {key}"));summary.copied+=1;}
                        Err(error)=>{log(log_file,&mut summary,format!("ERROR COPY source -> destination {key}: {error}"));summary.errors+=1;}
                    }
                }
            }
            (None,Some(destination_path))=>{
                if baseline.is_some(){
                    log(log_file,&mut summary,format!("PROTECTED (source file missing): {key}; possible deletion detected. The remaining copy was preserved."));
                    summary.protected+=1;summary.conflicts+=1;summary.errors+=1;
                }else{
                    let destination_relative=destination_path.strip_prefix(dst).unwrap_or(Path::new(&key)).to_string_lossy().replace('\\',"/");
                    match copy_and_verify(destination_path,src,&destination_relative,config){
                        Ok(new_hash)=>{state.files.insert(key.clone(),new_hash);log(log_file,&mut summary,format!("SYNCED new destination file -> source: {key}"));summary.copied+=1;}
                        Err(error)=>{log(log_file,&mut summary,format!("ERROR COPY destination -> source {key}: {error}"));summary.errors+=1;}
                    }
                }
            }
            (None,None)=>{
                if is_excluded_relative(Path::new(&key),&config.exclusions){
                    summary.skipped+=1;
                    log(log_file,&mut summary,format!("SKIP excluded two-way history key: {key}; the previous baseline was retained."));
                    continue;
                }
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
    let backup_run=BackupRunGuard::enter();
    let summary=run_sync_inner(c,log_file);
    let run_id=backup_run.run_id.clone();
    drop(backup_run);
    prune_backup_store(&backups_path(),Some(&run_id));
    let _=append_sync_report(c,&summary);
    summary
}
fn run_sync_inner(c:&SyncConfig,log_file:&Path)->SyncSummary{
    let mut s=SyncSummary::default();
    let(src,dst)=match validate(c){Ok(v)=>v,Err(e)=>{log(log_file,&mut s,format!("ERROR: {e}"));s.errors+=1;return s;}};
    let mut ready=false;
    let retry_attempts=c.network_retries.clamp(1,10);
    let retry_delay=Duration::from_secs(c.retry_delay_secs.clamp(1,60));
    for attempt in 1..=retry_attempts{
        match fs::create_dir_all(&dst){
            Ok(())=>{ready=true;break;}
            Err(e)=>{log(log_file,&mut s,format!("WARN: destination retry {attempt}/{retry_attempts}: {e}"));if attempt<retry_attempts{thread::sleep(retry_delay);}}
        }
    }
    if !ready{log(log_file,&mut s,"ERROR: Destination is unavailable.");s.errors+=1;return s;}
    if let Err(e)=ensure_dir(&dst,Path::new("")){log(log_file,&mut s,format!("ERROR unsafe destination: {e}"));s.errors+=1;return s;}
    if c.mode==SyncMode::TwoWay{return run_two_way(&src,&dst,log_file,s,c);}
    log(log_file,&mut s,"One-way sync started (source to destination).");
    for item in WalkDir::new(&src).follow_links(false){
        let entry=match item{Ok(v)=>v,Err(e)=>{log(log_file,&mut s,format!("ERROR scanning source: {e}"));s.errors+=1;continue;}};
        let rel=match entry.path().strip_prefix(&src){Ok(v) if !v.as_os_str().is_empty()=>v,_=>continue};
        if is_excluded_relative(rel,&c.exclusions){s.skipped+=1;continue;}
        if entry.file_type().is_symlink(){log(log_file,&mut s,format!("SKIP symlink: {}",rel.display()));s.skipped+=1;continue;}
        if entry.file_type().is_file()&&is_internal_sync_artifact(entry.path()){continue;}
        if entry.file_type().is_dir(){if let Err(e)=ensure_dir(&dst,rel){log(log_file,&mut s,format!("ERROR DIR {}: {e}",rel.display()));s.errors+=1;}continue;}
        if !entry.file_type().is_file(){s.skipped+=1;continue;}
        if let Some(parent)=rel.parent(){if let Err(e)=ensure_dir(&dst,parent){log(log_file,&mut s,format!("ERROR DIR {}: {e}",parent.display()));s.errors+=1;continue;}}
        let target=dst.join(rel);
        match needs_sync(entry.path(),&target,c.use_sha256){
            Ok(true)=>match copy_retry_with_config(entry.path(),&target,c){
                Ok(())=>{log(log_file,&mut s,format!("SYNCED: {}",rel.display()));s.copied+=1;}
                Err(e)=>{log(log_file,&mut s,format!("ERROR COPY {}: {e}",rel.display()));s.errors+=1;}
            },
            Ok(false)=>s.skipped+=1,
            Err(e)=>{log(log_file,&mut s,format!("ERROR CHECK {}: {e}",rel.display()));s.errors+=1;}
        }
    }
    if c.delete_protection{
        let mut scan_summary=SyncSummary::default();
        let (destination_files,_)=collect_files(&dst,log_file,&mut scan_summary,&c.exclusions,false);
        let (source_files,_)=collect_files(&src,log_file,&mut scan_summary,&c.exclusions,false);
        for key in destination_files.keys(){if !source_files.contains_key(key){
            s.protected+=1;log(log_file,&mut s,format!("PROTECTED destination-only file (not deleted): {key}"));
        }}
    }
    let done_message=format!("DONE copied={} skipped={} errors={} protected={}",s.copied,s.skipped,s.errors,s.protected);
    log(log_file,&mut s,done_message);
    s
}
pub fn preview_sync(c:&SyncConfig,log_file:&Path)->SyncSummary{
    let mut summary=SyncSummary::default();
    let (src,dst)=match validate(c){Ok(value)=>value,Err(error)=>{log(log_file,&mut summary,format!("PREVIEW ERROR: {error}"));summary.errors+=1;return summary;}};
    if c.mode==SyncMode::OneWay{
        let (source_files,source_complete)=collect_files(&src,log_file,&mut summary,&c.exclusions,false);
        let (destination_files,destination_complete)=collect_preview_files(&dst,log_file,&mut summary,&c.exclusions,false);
        for (key,path) in &source_files{
            match needs_sync(path,&dst.join(Path::new(key)),c.use_sha256){
                Ok(true)=>{summary.planned+=1;let action=if destination_files.contains_key(key){"UPDATE"}else{"ADD"};log(log_file,&mut summary,format!("PLAN {action}: {key}"));}
                Ok(false)=>summary.skipped+=1,
                Err(error)=>{summary.errors+=1;log(log_file,&mut summary,format!("PREVIEW ERROR CHECK {key}: {error}"));}
            }
        }
        if c.delete_protection{for key in destination_files.keys(){if !source_files.contains_key(key){summary.protected+=1;log(log_file,&mut summary,format!("PLAN PROTECT (no deletion): {key}"));}}}
        if !source_complete||!destination_complete{summary.errors+=1;log(log_file,&mut summary,"Preview is incomplete because a folder scan had errors.");}
    }else{
        let history=state_path(&src,&dst);
        let mut state=match fs::read(&history){
            Ok(bytes)=>match serde_json::from_slice::<SyncState>(&bytes){Ok(value)=>value,Err(error)=>{summary.errors+=1;log(log_file,&mut summary,format!("PREVIEW ERROR reading history: {error}"));return summary;}},
            Err(error) if error.kind()==io::ErrorKind::NotFound=>SyncState::default(),
            Err(error)=>{summary.errors+=1;log(log_file,&mut summary,format!("PREVIEW ERROR reading history: {error}"));return summary;}
        };
        #[cfg(windows)]
        if let Err(error)=normalize_windows_state_keys(&mut state){
            summary.errors+=1;
            log(log_file,&mut summary,format!("PREVIEW ERROR normalizing Windows two-way history: {error}"));
            return summary;
        }
        let (source_files,source_complete)=collect_files(&src,log_file,&mut summary,&c.exclusions,true);
        let (destination_files,destination_complete)=collect_preview_files(&dst,log_file,&mut summary,&c.exclusions,true);
        let mut keys:BTreeSet<String>=source_files.keys().chain(destination_files.keys()).cloned().collect();keys.extend(state.files.keys().cloned());
        for key in keys{
            match (source_files.get(&key),destination_files.get(&key),state.files.get(&key)){
                (Some(source),Some(destination),baseline)=>{
                    match hash_file(source).and_then(|a|hash_file(destination).map(|b|(hex::encode(a),hex::encode(b)))){
                        Ok((a,b)) if a==b=>summary.skipped+=1,
                        Ok((a,b)) if baseline.map(|v|v!=&a).unwrap_or(true)&&baseline.map(|v|v!=&b).unwrap_or(true)=>{
                            summary.conflicts+=1;if c.conflict_policy!=ConflictPolicy::Manual{summary.planned+=1;}
                            log(log_file,&mut summary,format!("PLAN CONFLICT: {key} ({:?})",c.conflict_policy));
                        }
                        Ok(_)=>{summary.planned+=1;log(log_file,&mut summary,format!("PLAN UPDATE: {key}"));}
                        Err(error)=>{summary.errors+=1;log(log_file,&mut summary,format!("PREVIEW ERROR HASH {key}: {error}"));}
                    }
                }
                (Some(_),None,Some(_))|(None,Some(_),Some(_))=>{summary.protected+=1;summary.conflicts+=1;log(log_file,&mut summary,format!("PLAN PROTECT possible deletion: {key}"));}
                (Some(_),None,None)|(None,Some(_),None)=>{summary.planned+=1;log(log_file,&mut summary,format!("PLAN NEW FILE: {key}"));}
                _=>{}
            }
        }
        if !source_complete||!destination_complete{summary.errors+=1;log(log_file,&mut summary,"Preview is incomplete because a folder scan had errors.");}
    }
    let planned=summary.planned;
    let conflicts=summary.conflicts;
    let protected=summary.protected;
    let skipped=summary.skipped;
    let errors=summary.errors;
    log(log_file,&mut summary,format!("PREVIEW DONE planned={planned} conflicts={conflicts} protected={protected} skipped={skipped} errors={errors}"));
    summary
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
    fn cfg(a:&Path,b:&Path)->SyncConfig{SyncConfig{mode:SyncMode::OneWay,source:a.to_string_lossy().into(),destination:b.to_string_lossy().into(),use_sha256:true,interval_secs:60,profile_name:"Default".into(),conflict_policy:ConflictPolicy::Manual,exclusions:Vec::new(),network_retries:6,retry_delay_secs:5,max_bandwidth_kbps:0,delete_protection:true,version_backup:true}}
    #[test]fn profile_options_can_be_saved_while_network_folders_are_offline(){
        let config=SyncConfig{
            mode:SyncMode::OneWay,
            source:r"Z:\\offline-source".into(),
            destination:r"\\\\server\\offline-share".into(),
            use_sha256:true,
            interval_secs:60,
            profile_name:"Offline Office".into(),
            conflict_policy:ConflictPolicy::Manual,
            exclusions:Vec::new(),
            network_retries:6,
            retry_delay_secs:5,
            max_bandwidth_kbps:0,
            delete_protection:true,
            version_backup:true,
        };
        assert!(validate_options(&config).is_ok());
        let mut invalid=config;
        invalid.retry_delay_secs=0;
        assert!(validate_options(&invalid).is_err());
    }

    #[test]fn returned_log_buffer_is_bounded_and_disk_logging_remains_complete(){
        let t=Temp::new();
        let path=t.0.join("complete.log");
        let mut summary=SyncSummary::default();
        let total=MAX_SUMMARY_LOG_LINES+10;
        for index in 0..total{
            push_summary_log(&mut summary,format!("entry {index}"),&path);
        }
        assert_eq!(summary.logs.len(),MAX_SUMMARY_LOG_LINES+1);
        assert!(summary.logs.last().unwrap().contains("Additional activity lines"));

        // The production logger still persists every supplied line. Keep this
        // filesystem assertion small so Windows CI does not spend seconds
        // opening and closing the same file for every in-memory cap iteration.
        let mut disk_summary=SyncSummary::default();
        for index in 0..10{
            log(&path,&mut disk_summary,format!("persisted {index}"));
        }
        assert_eq!(fs::read_to_string(path).unwrap().lines().count(),10);
    }

    #[test]fn persistent_log_rotation_keeps_only_the_configured_recent_generations(){
        let t=Temp::new();let path=t.0.join("sync_logs.txt");
        fs::write(&path,b"active-data").unwrap();
        fs::write(rotated_path(&path,1),b"previous-data").unwrap();
        fs::write(rotated_path(&path,2),b"oldest-data").unwrap();
        rotate_file_if_needed(&path,4,2).unwrap();
        assert_eq!(fs::read(&path).unwrap_err().kind(),io::ErrorKind::NotFound);
        assert_eq!(fs::read(rotated_path(&path,1)).unwrap(),b"active-data");
        assert_eq!(fs::read(rotated_path(&path,2)).unwrap(),b"previous-data");
        assert!(!rotated_path(&path,3).exists());
    }

    #[test]fn history_export_reads_rotated_segments_oldest_to_newest(){
        let t=Temp::new();let path=t.0.join("history.jsonl");
        fs::write(rotated_path(&path,3),"{\"timestamp\":\"oldest\"}\n").unwrap();
        fs::write(rotated_path(&path,2),"{\"timestamp\":\"middle\"}\n").unwrap();
        fs::write(rotated_path(&path,1),"{\"timestamp\":\"newer\"}\n").unwrap();
        fs::write(&path,"{\"timestamp\":\"latest\"}\n").unwrap();
        let merged=read_rotated_file_series(&path,3).unwrap();
        assert!(merged.find("oldest").unwrap()<merged.find("middle").unwrap());
        assert!(merged.find("middle").unwrap()<merged.find("newer").unwrap());
        assert!(merged.find("newer").unwrap()<merged.find("latest").unwrap());
    }


    #[test]fn missing_sync_history_exports_a_header_only_csv(){
        assert_eq!(
            sync_history_csv(""),
            "timestamp,profile,mode,copied,skipped,errors,planned,conflicts,protected\n"
        );
    }

    #[test]fn csv_fields_escape_quotes_commas_and_prevent_formula_injection(){
        let value=serde_json::Value::String("office, \"north\"\nfolder".into());
        assert_eq!(csv_field(Some(&value)),"\"office, \"\"north\"\"\nfolder\"");
        assert_eq!(csv_field(None),"\"\"");
        let formula=serde_json::Value::String(" =HYPERLINK(\"https://example.invalid\")".into());
        assert!(csv_field(Some(&formula)).starts_with("\"' =HYPERLINK("));
    }

    #[test]fn backup_validation_detects_corruption_and_accepts_legacy_manifest(){
        let t=Temp::new();
        let backup=t.0.join("sample.bak");
        fs::write(&backup,b"valid bytes").unwrap();
        let stored=StoredBackup{
            entry:BackupEntry{id:"sample".into(),original_path:"unused".into(),created_at:"now".into(),size:11},
            backup_file:"sample.bak".into(),
            sha256:hex::encode(hash_file(&backup).unwrap()),
            run_id:None,
        };
        assert!(validate_backup_file(&stored,&backup,true).is_ok());
        fs::write(&backup,b"evil  bytes").unwrap();
        assert!(validate_backup_file(&stored,&backup,true).is_err());
        let legacy=StoredBackup{sha256:String::new(),..stored};
        assert!(validate_backup_file(&legacy,&backup,false).is_ok());
        fs::write(&backup,b"short").unwrap();
        assert!(validate_backup_file(&legacy,&backup,false).is_err());
    }

    #[test]fn backup_store_prunes_oldest_entries_and_keeps_the_ten_newest(){
        let t=Temp::new();
        let root=t.0.join("backups");
        fs::create_dir_all(&root).unwrap();
        for index in 0..(MAX_BACKUP_ENTRIES+5){
            let id=format!("{index:04}");
            let backup_file=format!("{id}.bak");
            fs::write(root.join(&backup_file),format!("backup {index}")).unwrap();
            let stored=StoredBackup{
                entry:BackupEntry{
                    id:id.clone(),
                    original_path:format!("C:/source/{id}.txt"),
                    created_at:format!("2026-12-28T00:{:02}:{:02}+05:30",index/60,index%60),
                    size:format!("backup {index}").len() as u64
                },
                backup_file,
                sha256:String::new(),
                run_id:None
            };
            fs::write(root.join(format!("{id}.json")),serde_json::to_vec(&stored).unwrap()).unwrap();
        }
        prune_backup_store(&root,None);
        let count=fs::read_dir(&root).unwrap().filter_map(Result::ok)
            .filter(|entry|entry.path().extension().and_then(|value|value.to_str())==Some("json")).count();
        assert_eq!(count,MAX_BACKUP_ENTRIES);
        assert!(!root.join("0000.json").exists());
        assert!(root.join(format!("{:04}.json",MAX_BACKUP_ENTRIES+4)).exists());
    }

    #[test]fn backup_retention_preserves_all_versions_from_the_latest_sync_batch(){
        let t=Temp::new();
        let root=t.0.join("backups");
        let files=t.0.join("destinations");
        fs::create_dir_all(&files).unwrap();

        let first_run=BackupRunGuard::enter();
        for index in 0..(MAX_BACKUP_ENTRIES+50){
            let destination=files.join(format!("file-{index:03}.txt"));
            fs::write(&destination,format!("old version {index}")).unwrap();
            backup_existing_file_in(&destination,&root).unwrap();
        }
        let first_run_id=first_run.run_id.clone();
        drop(first_run);

        let count_manifests=|path:&Path|{
            fs::read_dir(path).unwrap().filter_map(Result::ok)
                .filter(|entry|entry.path().extension().and_then(|value|value.to_str())==Some("json")).count()
        };
        assert_eq!(count_manifests(&root),MAX_BACKUP_ENTRIES+50,
            "no backup may be pruned while one sync run is still creating versions");
        prune_backup_store(&root,Some(&first_run_id));
        assert_eq!(count_manifests(&root),MAX_BACKUP_ENTRIES+50,
            "the complete latest sync batch remains restorable even when it exceeds the normal cap");

        prune_backup_store(&root,Some("a-later-run-with-no-backups"));
        assert_eq!(count_manifests(&root),MAX_BACKUP_ENTRIES+50,
            "a no-op run must not prune the latest backup-producing batch");

        let later_run=BackupRunGuard::enter();
        let destination=files.join("new-run-file.txt");
        fs::write(&destination,b"previous contents").unwrap();
        backup_existing_file_in(&destination,&root).unwrap();
        let later_run_id=later_run.run_id.clone();
        drop(later_run);
        prune_backup_store(&root,Some(&later_run_id));

        assert_eq!(count_manifests(&root),MAX_BACKUP_ENTRIES,
            "the new batch is protected while older batches are brought back under the configured cap");
        let latest=fs::read_dir(&root).unwrap().filter_map(Result::ok)
            .filter(|entry|entry.path().extension().and_then(|value|value.to_str())==Some("json"))
            .filter_map(|entry|fs::read(entry.path()).ok())
            .filter_map(|bytes|serde_json::from_slice::<StoredBackup>(&bytes).ok())
            .filter(|stored|stored.run_id.as_deref()==Some(later_run_id.as_str()))
            .count();
        assert_eq!(latest,1,"the current run's backup must never be pruned");
    }

    #[test]fn backup_dedupe_moves_a_reused_version_into_the_current_run(){
        let t=Temp::new();
        let root=t.0.join("backups");
        let destination=t.0.join("destination.txt");
        fs::write(&destination,b"same original contents").unwrap();

        let first=BackupRunGuard::enter();
        backup_existing_file_in(&destination,&root).unwrap();
        let first_id=first.run_id.clone();
        drop(first);

        let second=BackupRunGuard::enter();
        backup_existing_file_in(&destination,&root).unwrap();
        let second_id=second.run_id.clone();
        drop(second);

        let manifests=fs::read_dir(&root).unwrap().filter_map(Result::ok)
            .filter(|entry|entry.path().extension().and_then(|value|value.to_str())==Some("json")).collect::<Vec<_>>();
        assert_eq!(manifests.len(),1);
        let stored=serde_json::from_slice::<StoredBackup>(&fs::read(manifests[0].path()).unwrap()).unwrap();
        assert_ne!(first_id,second_id);
        assert_eq!(stored.run_id.as_deref(),Some(second_id.as_str()));
    }

    #[test]fn backup_storage_failure_keeps_the_old_destination_untouched(){
        let t=Temp::new();
        let source=t.0.join("source.txt");
        let destination=t.0.join("destination.txt");
        let backup_root=t.0.join("not-a-directory");
        fs::write(&source,b"new source bytes").unwrap();
        fs::write(&destination,b"old destination bytes").unwrap();
        fs::write(&backup_root,b"blocks backup-directory creation").unwrap();

        let result=copy_with_resume_options_using_backup_root(&source,&destination,0,true,&backup_root);
        assert!(result.is_err(),"a failed backup must abort the replace operation");
        assert_eq!(fs::read(&destination).unwrap(),b"old destination bytes");
    }

    #[test]fn backup_retries_reuse_the_same_verified_backup(){
        let t=Temp::new();
        let destination=t.0.join("destination.txt");
        let backup_root=t.0.join("backups");
        fs::write(&destination,b"original destination bytes").unwrap();
        backup_existing_file_in(&destination,&backup_root).unwrap();
        backup_existing_file_in(&destination,&backup_root).unwrap();
        let manifests=fs::read_dir(&backup_root).unwrap().filter_map(Result::ok)
            .filter(|entry|entry.path().extension().and_then(|value|value.to_str())==Some("json")).count();
        assert_eq!(manifests,1,"an unchanged destination must not create duplicate retry backups");

        fs::write(&destination,b"new destination bytes").unwrap();
        backup_existing_file_in(&destination,&backup_root).unwrap();
        let manifests=fs::read_dir(&backup_root).unwrap().filter_map(Result::ok)
            .filter(|entry|entry.path().extension().and_then(|value|value.to_str())==Some("json")).count();
        assert_eq!(manifests,2,"a genuinely different destination version must receive its own backup");
    }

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
        SyncConfig{mode:SyncMode::TwoWay,source:a.to_string_lossy().into(),destination:b.to_string_lossy().into(),use_sha256:true,interval_secs:60,profile_name:"Default".into(),conflict_policy:ConflictPolicy::Manual,exclusions:Vec::new(),network_retries:6,retry_delay_secs:5,max_bandwidth_kbps:0,delete_protection:true,version_backup:true}
    }
    #[cfg(windows)]
    #[test]fn two_way_new_files_preserve_the_originating_filename_case(){
        let t=Temp::new();let a=t.0.join("source");let b=t.0.join("dest");
        fs::create_dir_all(a.join("SourceFolder")).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(a.join("SourceFolder").join("MixedCase.TXT"),b"from source").unwrap();
        let first=run_sync(&two_way_cfg(&a,&b),&t.0.join("log"));
        assert_eq!(first.errors,0);
        let copied_dir=fs::read_dir(&b).unwrap().filter_map(Result::ok)
            .find(|entry|entry.file_type().map(|kind|kind.is_dir()).unwrap_or(false)).unwrap();
        assert_eq!(copied_dir.file_name().to_string_lossy(),"SourceFolder");
        let copied_file=fs::read_dir(copied_dir.path()).unwrap().next().unwrap().unwrap();
        assert_eq!(copied_file.file_name().to_string_lossy(),"MixedCase.TXT");

        fs::create_dir_all(b.join("DestinationFolder")).unwrap();
        fs::write(b.join("DestinationFolder").join("AnotherCase.TxT"),b"from destination").unwrap();
        let second=run_sync(&two_way_cfg(&a,&b),&t.0.join("log"));
        assert_eq!(second.errors,0);
        let source_dir=fs::read_dir(&a).unwrap().filter_map(Result::ok)
            .find(|entry|entry.file_name().to_string_lossy()=="DestinationFolder").unwrap();
        let source_file=fs::read_dir(source_dir.path()).unwrap().next().unwrap().unwrap();
        assert_eq!(source_file.file_name().to_string_lossy(),"AnotherCase.TxT");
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
    #[test]fn two_way_exclusion_keeps_the_previous_baseline_and_does_not_resurrect_a_deleted_file(){
        let t=Temp::new();let a=t.0.join("source");let b=t.0.join("dest");
        fs::create_dir_all(&a).unwrap();fs::create_dir_all(&b).unwrap();
        fs::write(a.join("audit.log"),b"shared baseline").unwrap();
        let initial=run_sync(&two_way_cfg(&a,&b),&t.0.join("log"));
        assert_eq!(initial.errors,0);
        fs::remove_file(a.join("audit.log")).unwrap();

        let mut excluded=two_way_cfg(&a,&b);
        excluded.exclusions=vec!["*.log".into()];
        let hidden=run_sync(&excluded,&t.0.join("log"));
        assert_eq!(hidden.errors,0);
        assert!(b.join("audit.log").exists());

        let visible=run_sync(&two_way_cfg(&a,&b),&t.0.join("log"));
        assert_eq!(visible.protected,1);
        assert_eq!(visible.errors,1);
        assert!(!a.join("audit.log").exists(),"the source deletion must not be undone by a lost baseline");
        assert_eq!(fs::read(b.join("audit.log")).unwrap(),b"shared baseline");
    }

    #[cfg(windows)]
    #[test]fn two_way_preview_normalizes_legacy_case_mismatched_history_like_real_sync(){
        let t=Temp::new();
        let source=t.0.join("source");
        let destination=t.0.join("destination");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("report.txt"),b"current source copy").unwrap();

        let source_path=fs::canonicalize(&source).unwrap();
        let destination_path=canonicalize_with_missing_tail(&destination).unwrap();
        let history=state_path(&source_path,&destination_path);
        fs::create_dir_all(history.parent().unwrap()).unwrap();
        let mut legacy=SyncState::default();
        legacy.files.insert("Report.txt".into(),"legacy-sha256-baseline".into());
        save_sync_state(&history,&legacy).unwrap();

        let config=two_way_cfg(&source,&destination);
        let preview=preview_sync(&config,&t.0.join("log"));
        let actual=run_sync(&config,&t.0.join("log"));

        assert_eq!(preview.planned,0);
        assert_eq!(preview.protected,1);
        assert_eq!(preview.conflicts,1);
        assert_eq!(actual.copied,0);
        assert_eq!(actual.protected,1);
        assert_eq!(actual.conflicts,1);
    }

    #[cfg(windows)]
    #[test]fn two_way_case_only_path_difference_is_a_manual_conflict_not_an_overwrite(){
        let t=Temp::new();let a=t.0.join("source");let b=t.0.join("dest");
        fs::create_dir_all(&a).unwrap();fs::create_dir_all(&b).unwrap();
        fs::write(a.join("Report.txt"),b"source contents").unwrap();
        fs::write(b.join("report.txt"),b"destination contents").unwrap();
        let result=run_sync(&two_way_cfg(&a,&b),&t.0.join("log"));
        assert_eq!(result.conflicts,1);
        assert_eq!(result.errors,1);
        assert_eq!(fs::read(a.join("Report.txt")).unwrap(),b"source contents");
        assert_eq!(fs::read(b.join("report.txt")).unwrap(),b"destination contents");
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
        copy_with_resume_options(&source,&destination,0,false).unwrap();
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

        copy_with_resume_options(&source,&destination,0,false).unwrap();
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

        copy_with_resume_options(&source,&destination,0,false).unwrap();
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

    #[test]fn preview_does_not_modify_destination(){
        let t=Temp::new();let a=t.0.join("src");let b=t.0.join("dst");
        fs::create_dir_all(&a).unwrap();fs::write(a.join("new.txt"),b"new").unwrap();
        let preview=preview_sync(&cfg(&a,&b),&t.0.join("log"));
        assert_eq!(preview.planned,1);assert!(!b.join("new.txt").exists());
    }
    #[test]fn exclusions_skip_matching_files_and_folder_contents(){
        let t=Temp::new();let a=t.0.join("src");let b=t.0.join("dst");
        fs::create_dir_all(a.join("node_modules/pkg")).unwrap();fs::create_dir_all(&b).unwrap();
        fs::write(a.join("cache.tmp"),b"temp").unwrap();fs::write(a.join("node_modules/pkg/index.js"),b"excluded").unwrap();fs::write(a.join("keep.txt"),b"keep").unwrap();
        let mut config=cfg(&a,&b);config.exclusions=vec!["*.tmp".into(),"node_modules".into()];
        let result=run_sync(&config,&t.0.join("log"));assert_eq!(result.errors,0);
        assert!(b.join("keep.txt").exists());assert!(!b.join("cache.tmp").exists());assert!(!b.join("node_modules/pkg/index.js").exists());
    }
    #[test]fn keep_both_conflict_policy_preserves_both_contents(){
        let t=Temp::new();let a=t.0.join("src");let b=t.0.join("dst");fs::create_dir_all(&a).unwrap();fs::create_dir_all(&b).unwrap();
        fs::write(a.join("file.txt"),b"base").unwrap();run_sync(&two_way_cfg(&a,&b),&t.0.join("log"));
        fs::write(a.join("file.txt"),b"source edit").unwrap();fs::write(b.join("file.txt"),b"destination edit").unwrap();
        let mut config=two_way_cfg(&a,&b);config.conflict_policy=ConflictPolicy::KeepBoth;
        let result=run_sync(&config,&t.0.join("log"));assert_eq!(result.errors,0);
        assert_eq!(fs::read(a.join("file.txt")).unwrap(),b"source edit");assert_eq!(fs::read(b.join("file.txt")).unwrap(),b"source edit");
        let alternate=fs::read_dir(&a).unwrap().filter_map(Result::ok).map(|v|v.path()).find(|p|p.file_name().unwrap().to_string_lossy().contains("conflict from destination")).unwrap();
        assert_eq!(fs::read(alternate).unwrap(),b"destination edit");
    }
    #[test]fn destination_only_files_are_reported_as_protected(){
        let t=Temp::new();let a=t.0.join("src");let b=t.0.join("dst");fs::create_dir_all(&a).unwrap();fs::create_dir_all(&b).unwrap();
        fs::write(b.join("only-destination.txt"),b"keep").unwrap();
        let result=run_sync(&cfg(&a,&b),&t.0.join("log"));assert!(b.join("only-destination.txt").exists());assert_eq!(result.protected,1);
    }
    #[test]fn wildcard_rules_match_basename_nested_paths_unicode_and_path_separators(){
        assert!(is_excluded_relative(Path::new("dir/cache.tmp"),&["*.tmp".into()]));
        assert!(is_excluded_relative(Path::new("node_modules/pkg/index.js"),&["node_modules".into()]));
        assert!(is_excluded_relative(Path::new("p/node_modules/x/i.js"),&["node_modules".into()]));
        assert!(is_excluded_relative(Path::new("p/cache/nested.tmp"),&["*.tmp".into()]));
        assert!(wildcard_match("?.txt","é.txt"));
        assert!(wildcard_match("foo*bar","fooxbar"));
        assert!(!wildcard_match("foo?bar","foo/bar"));
        assert!(!wildcard_match("foo*bar","foo/bar"));
        assert!(!is_excluded_relative(Path::new("src/main.rs"),&["*.tmp".into()]));
    }


    #[test]fn preview_handles_a_not_yet_created_destination(){
        let t=Temp::new();let a=t.0.join("src");let b=t.0.join("new-destination");
        fs::create_dir_all(&a).unwrap();fs::write(a.join("one.txt"),b"one").unwrap();
        let result=preview_sync(&cfg(&a,&b),&t.0.join("preview.log"));
        assert_eq!(result.errors,0);
        assert_eq!(result.planned,1);
        assert!(!b.exists());
    }
    #[test]fn equal_hash_is_skipped(){let t=Temp::new();let a=t.0.join("src");let b=t.0.join("dst");fs::create_dir_all(&a).unwrap();fs::create_dir_all(&b).unwrap();fs::write(a.join("f"),b"same").unwrap();fs::write(b.join("f"),b"same").unwrap();let r=run_sync(&cfg(&a,&b),&t.0.join("log"));assert_eq!(r.copied,0);assert_eq!(r.errors,0);}
}
