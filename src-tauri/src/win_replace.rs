use std::{fs, io, path::Path};
#[cfg(windows)]
use std::{ffi::OsStr, os::windows::ffi::OsStrExt};
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::{ReplaceFileW, REPLACEFILE_IGNORE_MERGE_ERRORS};
#[cfg(windows)]
use windows_sys::Win32::Foundation::GetLastError;

#[cfg(windows)]
fn wide(s:&OsStr)->Vec<u16>{s.encode_wide().chain(std::iter::once(0)).collect()}

fn backup_name(dst:&Path)->io::Result<std::path::PathBuf>{
    static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
    let parent=dst.parent().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"Destination has no parent"))?;
    for _ in 0..100{
        let n=NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        let p=parent.join(format!(".folder-sync-backup-{}-{n}.tmp",std::process::id()));
        if !p.exists(){return Ok(p);}
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists,"Cannot allocate backup file"))
}

/// Installs a completed temporary file. The fallback preserves the original
/// under a unique backup name and attempts rollback if installing the new file fails.
/// Some SMB servers do not support ReplaceFileW; their fallback is recoverable,
/// but is not atomic.
pub fn replace_file_safely(temp:&Path,dst:&Path)->io::Result<()>{
    match fs::symlink_metadata(dst){
        Err(e) if e.kind()==io::ErrorKind::NotFound=>return fs::rename(temp,dst),
        Err(e)=>return Err(e),
        Ok(m) if m.file_type().is_symlink()=>return Err(io::Error::new(io::ErrorKind::InvalidInput,"Destination is a symlink")),
        Ok(m) if !m.is_file()=>return Err(io::Error::new(io::ErrorKind::InvalidInput,"Destination is not a regular file")),
        Ok(_)=>{}
    }
    #[cfg(windows)]{
        let d=wide(dst.as_os_str());let t=wide(temp.as_os_str());
        let ok=unsafe{ReplaceFileW(d.as_ptr(),t.as_ptr(),std::ptr::null(),REPLACEFILE_IGNORE_MERGE_ERRORS,std::ptr::null_mut(),std::ptr::null_mut())};
        if ok!=0{return Ok(());}
        let winerr=unsafe{GetLastError()};
        let backup=backup_name(dst)?;
        fs::rename(dst,&backup).map_err(|e|io::Error::new(e.kind(),format!("ReplaceFileW error {winerr}; backup rename failed: {e}")))?;
        if let Err(install)=fs::rename(temp,dst){
            return match fs::rename(&backup,dst){
                Ok(())=>Err(install),
                Err(rollback)=>Err(io::Error::new(rollback.kind(),format!("Install failed: {install}; rollback failed: {rollback}; original remains at {}",backup.display())))
            };
        }
        let _=fs::remove_file(backup);
        Ok(())
    }
    #[cfg(not(windows))]{fs::rename(temp,dst)}
}


#[cfg(windows)]
pub fn set_internal_file_hidden(path:&Path,hidden:bool)->io::Result<()>{
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{GetFileAttributesW,SetFileAttributesW,FILE_ATTRIBUTE_HIDDEN,FILE_ATTRIBUTE_NORMAL};
    let wide:Vec<u16>=path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    unsafe{
        let attributes=GetFileAttributesW(wide.as_ptr());
        if attributes==u32::MAX{return Err(io::Error::last_os_error());}
        let updated=if hidden{
            attributes|FILE_ATTRIBUTE_HIDDEN
        }else{
            let remaining=attributes&!FILE_ATTRIBUTE_HIDDEN;
            if remaining==0{FILE_ATTRIBUTE_NORMAL}else{remaining}
        };
        if SetFileAttributesW(wide.as_ptr(),updated)==0{Err(io::Error::last_os_error())}else{Ok(())}
    }
}

#[cfg(not(windows))]
pub fn set_internal_file_hidden(_path:&Path,_hidden:bool)->io::Result<()>{Ok(())}

#[cfg(windows)]
pub fn startup_enabled()->bool{
    use winreg::{enums::HKEY_CURRENT_USER,RegKey};
    RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .and_then(|k|k.get_value::<String,_>("FolderSync")).is_ok()
}
#[cfg(not(windows))]
pub fn startup_enabled()->bool{false}

#[cfg(windows)]
pub fn set_startup(enable:bool)->Result<(),String>{
    use winreg::{enums::HKEY_CURRENT_USER,RegKey};
    let hkcu=RegKey::predef(HKEY_CURRENT_USER);
    let (key,_)=hkcu.create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run").map_err(|e|e.to_string())?;
    if enable{
        let exe=std::env::current_exe().map_err(|e|e.to_string())?;
        let cmd=format!("\"{}\" --startup",exe.display());
        key.set_value("FolderSync",&cmd).map_err(|e|e.to_string())
    }else{
        match key.delete_value("FolderSync"){Ok(())=>Ok(()),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e.to_string())}
    }
}
#[cfg(not(windows))]
pub fn set_startup(_enable:bool)->Result<(),String>{Err("Windows startup integration is only available on Windows.".into())}
