use image::{ImageFormat, ImageReader};
use pbkdf2::pbkdf2_hmac;
use sha2::Sha256;
use std::{
    fs::{self, File, OpenOptions},
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    sync::{atomic::{AtomicU64, Ordering}, Mutex},
};
use zeroize::{Zeroize, Zeroizing};
use tauri::Manager;

use crate::win_replace::replace_file_safely;

const MAX_BACKGROUND_BYTES: u64 = 12 * 1024 * 1024;
const MAX_IMAGE_SIDE: u32 = 10_000;
const MAX_IMAGE_PIXELS: u64 = 20_000_000;
const PASSWORD_ITERATIONS: u32 = 180_000;
const PASSWORD_HASH_BYTES: usize = 32;

static TEMP_ID: AtomicU64 = AtomicU64::new(1);
static PASSWORD_GATE: Mutex<()> = Mutex::new(());

fn theme_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|path| path.join("themes"))
        .map_err(|error| format!("Cannot resolve app data folder: {error}"))
}

fn background_name(format: ImageFormat) -> Option<&'static str> {
    match format {
        ImageFormat::Png => Some("background.png"),
        ImageFormat::Jpeg => Some("background.jpg"),
        ImageFormat::WebP => Some("background.webp"),
        _ => None,
    }
}

fn read_valid_background(path: &Path) -> Result<(ImageFormat, Vec<u8>), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Cannot read selected picture: {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("The selected picture must be a regular file, not a link or folder.".into());
    }
    if metadata.len() == 0 || metadata.len() > MAX_BACKGROUND_BYTES {
        return Err("Choose a picture smaller than 12 MB.".into());
    }

    let file = File::open(path).map_err(|error| error.to_string())?;
    let opened = file.metadata().map_err(|error| error.to_string())?;
    if !opened.is_file() || opened.len() != metadata.len() {
        return Err("The selected picture changed while it was being opened.".into());
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(MAX_BACKGROUND_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_BACKGROUND_BYTES {
        return Err("Choose a picture smaller than 12 MB.".into());
    }

    let reader = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|error| format!("Unsupported or invalid picture: {error}"))?;
    let format = reader
        .format()
        .ok_or_else(|| "The picture format could not be identified.".to_string())?;
    if background_name(format).is_none() {
        return Err("Only PNG, JPG/JPEG and WebP pictures are supported. SVG files are not accepted.".into());
    }
    // Inspect dimensions before decoding so a compressed image cannot allocate
    // unbounded memory. Raster-only formats avoid SVG/script payloads.
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| format!("The picture header is invalid: {error}"))?;
    let pixels = u64::from(width).saturating_mul(u64::from(height));
    if width == 0
        || height == 0
        || width > MAX_IMAGE_SIDE
        || height > MAX_IMAGE_SIDE
        || pixels > MAX_IMAGE_PIXELS
    {
        return Err("The picture dimensions are too large (maximum 10,000 px per side and 20 megapixels).".into());
    }
    let verification_reader = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|error| format!("Unsupported or invalid picture: {error}"))?;
    let decoded = verification_reader
        .decode()
        .map_err(|error| format!("The picture data is invalid: {error}"))?;
    drop(decoded);
    Ok((format, bytes))
}

pub fn set_background_image(app: &tauri::AppHandle, source: &str) -> Result<String, String> {
    let source = PathBuf::from(source);
    let (format, bytes) = read_valid_background(&source)?;
    let file_name = background_name(format).expect("format was validated above");
    let directory = theme_dir(app)?;
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let target = directory.join(file_name);
    let nonce = TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let temporary = directory.join(format!(".theme-{}-{nonce}.tmp", std::process::id()));

    let write_result = (|| {
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        output.write_all(&bytes).map_err(|error| error.to_string())?;
        output.sync_all().map_err(|error| error.to_string())?;
        drop(output);
        replace_file_safely(&temporary, &target).map_err(|error| error.to_string())?;
        Ok::<(), String>(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&temporary);
        return write_result.map(|_| String::new());
    }

    // Keep one background asset only. Remove stale variants after the new file
    // has been installed successfully, so a failed import preserves the old theme.
    for old_name in ["background.png", "background.jpg", "background.webp"] {
        let old = directory.join(old_name);
        if old == target {
            continue;
        }
        match fs::symlink_metadata(&old) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err("A theme asset path unexpectedly became a symbolic link.".into());
            }
            Ok(metadata) if metadata.is_file() => fs::remove_file(old).map_err(|error| error.to_string())?,
            Ok(_) => return Err("A theme asset path is not a regular file.".into()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(target.to_string_lossy().to_string())
}

pub fn get_background_image(app: &tauri::AppHandle) -> Result<Option<String>, String> {
    let directory = theme_dir(app)?;
    for file_name in ["background.png", "background.jpg", "background.webp"] {
        let path = directory.join(file_name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() || !metadata.is_file() {
                    return Err("Saved theme asset failed its file-type check.".into());
                }
                if metadata.len() == 0 || metadata.len() > MAX_BACKGROUND_BYTES {
                    return Err("Saved theme asset failed its size check.".into());
                }
                let (format, _) = read_valid_background(&path)?;
                if background_name(format) != Some(file_name) {
                    return Err("Saved theme asset format does not match its filename.".into());
                }
                return Ok(Some(path.to_string_lossy().to_string()));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(None)
}

pub fn clear_background_image(app: &tauri::AppHandle) -> Result<(), String> {
    let directory = theme_dir(app)?;
    for file_name in ["background.png", "background.jpg", "background.webp"] {
        let path = directory.join(file_name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
                return Err("Refusing to remove a non-regular theme asset.".into());
            }
            Ok(_) => fs::remove_file(path).map_err(|error| error.to_string())?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(())
}

fn password_path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("FolderSync")
        .join("uninstall-password.ini")
}

#[derive(Debug, Clone)]
struct PasswordRecord {
    salt: String,
    hash: String,
}

fn is_lower_hex(value: &str, expected_len: usize) -> bool {
    value.len() == expected_len
        && value.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn read_password_record() -> Result<Option<PasswordRecord>, String> {
    let path = password_path();
    let metadata = match fs::symlink_metadata(&path) {
        Ok(value) => value,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.len() > 512 {
        return Err("The uninstall password file failed its safety check.".into());
    }
    let file = File::open(path).map_err(|error| error.to_string())?;
    let opened = file.metadata().map_err(|error| error.to_string())?;
    if !opened.is_file() || opened.len() > 512 {
        return Err("The uninstall password file changed during validation.".into());
    }
    let mut content = String::with_capacity(opened.len() as usize);
    file.take(513)
        .read_to_string(&mut content)
        .map_err(|error| error.to_string())?;
    if content.len() > 512 {
        return Err("The uninstall password file is too large.".into());
    }
    let mut salt = None;
    let mut hash = None;
    let mut iterations = None;
    for line in content.lines() {
        if let Some(value) = line.strip_prefix("Salt=") {
            salt = Some(value.to_string());
        } else if let Some(value) = line.strip_prefix("Hash=") {
            hash = Some(value.to_string());
        } else if let Some(value) = line.strip_prefix("Iterations=") {
            iterations = Some(value.to_string());
        }
    }
    let salt = salt.ok_or_else(|| "The uninstall password file is incomplete.".to_string())?;
    let hash = hash.ok_or_else(|| "The uninstall password file is incomplete.".to_string())?;
    if !is_lower_hex(&salt, 64)
        || !is_lower_hex(&hash, PASSWORD_HASH_BYTES * 2)
        || iterations.as_deref() != Some("180000")
    {
        return Err("The uninstall password file is invalid.".into());
    }
    Ok(Some(PasswordRecord { salt, hash }))
}

fn password_bytes(value: &str) -> Vec<u8> {
    value.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn derive_password_hash(password: &str, salt: &str) -> [u8; PASSWORD_HASH_BYTES] {
    // The uninstaller's Windows PowerShell verifier uses the same UTF-16LE
    // byte representation for both strings, keeping Rust and NSIS in sync.
    let mut password = Zeroizing::new(password_bytes(password));
    let mut salt = Zeroizing::new(password_bytes(salt));
    let mut output = [0u8; PASSWORD_HASH_BYTES];
    pbkdf2_hmac::<Sha256>(&password, &salt, PASSWORD_ITERATIONS, &mut output);
    password.zeroize();
    salt.zeroize();
    output
}

fn verify_password(password: &str, record: &PasswordRecord) -> bool {
    let expected = match hex::decode(&record.hash) {
        Ok(value) if value.len() == PASSWORD_HASH_BYTES => value,
        _ => return false,
    };
    let mut actual = derive_password_hash(password, &record.salt);
    let mut difference = 0u8;
    for (left, right) in actual.iter().zip(expected.iter()) {
        difference |= left ^ right;
    }
    actual.zeroize();
    difference == 0
}

fn validate_password(password: &str) -> Result<(), String> {
    if !(8..=128).contains(&password.len())
        || !password.bytes().all(|byte| (0x20..=0x7e).contains(&byte))
    {
        return Err("Use 8-128 printable ASCII characters for the uninstall password.".into());
    }
    Ok(())
}

fn write_password_record(record: &PasswordRecord) -> Result<(), String> {
    let path = password_path();
    let parent = path.parent().ok_or("Invalid uninstall password path")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let nonce = TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let temporary = parent.join(format!(".uninstall-password-{}-{nonce}.tmp", std::process::id()));
    let contents = format!(
        "[UninstallPassword]\nSalt={}\nHash={}\nIterations={}\n",
        record.salt, record.hash, PASSWORD_ITERATIONS
    );
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        file.write_all(contents.as_bytes()).map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        drop(file);
        replace_file_safely(&temporary, &path).map_err(|error| error.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

pub fn uninstall_password_enabled() -> Result<bool, String> {
    let _guard = PASSWORD_GATE.lock().map_err(|error| error.to_string())?;
    Ok(read_password_record()?.is_some())
}

pub fn set_uninstall_password(
    current_password: Option<String>,
    new_password: String,
    confirmation: String,
) -> Result<(), String> {
    let _guard = PASSWORD_GATE.lock().map_err(|error| error.to_string())?;
    let current_password = current_password.map(Zeroizing::new);
    let mut new_password = Zeroizing::new(new_password);
    let confirmation = Zeroizing::new(confirmation);

    if *new_password != *confirmation {
        return Err("The new password and confirmation do not match.".into());
    }
    validate_password(&new_password)?;

    if let Some(existing) = read_password_record()? {
        let current = current_password
            .as_ref()
            .ok_or_else(|| "Enter the current uninstall password to change it.".to_string())?;
        if !verify_password(current, &existing) {
            return Err("The current uninstall password is incorrect.".into());
        }
    }

    let mut random_salt = [0u8; 32];
    getrandom::getrandom(&mut random_salt)
        .map_err(|error| format!("Could not generate a secure password salt: {error}"))?;
    let salt = hex::encode(random_salt);
    random_salt.zeroize();
    let mut hash = derive_password_hash(&new_password, &salt);
    let record = PasswordRecord { salt, hash: hex::encode(hash) };
    hash.zeroize();
    new_password.zeroize();
    write_password_record(&record)
}

pub fn remove_uninstall_password(current_password: String) -> Result<(), String> {
    let _guard = PASSWORD_GATE.lock().map_err(|error| error.to_string())?;
    let current_password = Zeroizing::new(current_password);
    let record = read_password_record()?
        .ok_or_else(|| "No uninstall password is currently set.".to_string())?;
    if !verify_password(&current_password, &record) {
        return Err("The current uninstall password is incorrect.".into());
    }
    let path = password_path();
    let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("Refusing to remove an unsafe uninstall password file.".into());
    }
    fs::remove_file(path).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_formats_are_restricted_to_raster_images() {
        assert_eq!(background_name(ImageFormat::Png), Some("background.png"));
        assert_eq!(background_name(ImageFormat::Jpeg), Some("background.jpg"));
        assert_eq!(background_name(ImageFormat::WebP), Some("background.webp"));
        assert_eq!(background_name(ImageFormat::Gif), None);
    }

    #[test]
    fn uninstall_password_policy_rejects_short_control_and_non_ascii_values() {
        assert!(validate_password("short7!").is_err());
        assert!(validate_password("password\n123").is_err());
        assert!(validate_password("pässword123").is_err());
        assert!(validate_password(&"a".repeat(129)).is_err());
        assert!(validate_password("CorrectHorse9!").is_ok());
    }

    #[test]
    fn uninstall_password_hash_is_salted_and_verifies_exact_password() {
        let record = PasswordRecord {
            salt: "0123456789abcdef".repeat(4),
            hash: hex::encode(derive_password_hash("CorrectHorse9!", &"0123456789abcdef".repeat(4))),
        };
        assert_eq!(record.hash, "74d30a15db4af1bf1169215b777245ffaa6eee0d5912ca49d9ce4462e4538d77");
        assert!(verify_password("CorrectHorse9!", &record));
        assert!(!verify_password("correcthorse9!", &record));
        assert!(!verify_password("WrongPassword9!", &record));
    }
}
