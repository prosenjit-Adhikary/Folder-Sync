#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_settings;
mod sync_engine;
mod win_replace;

use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU64, Ordering}};
use std::{thread, time::Duration};
use sync_engine::{
    SyncConfig, SyncSummary, BackupEntry, run_sync, preview_sync as build_preview, log_path,
    save_config as persist_config, load_config as read_config, validate, validate_options,
    list_profiles as read_profiles, save_profile as persist_profile, load_profile as read_profile,
    delete_profile as remove_profile, list_backups as read_backups,
    restore_backup as restore_saved_backup, export_sync_history as write_sync_history,
};
use tauri::{Emitter, Manager, State, WindowEvent};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{TrayIconBuilder, TrayIconEvent, MouseButton, MouseButtonState};

struct AppState {
    auto_running: Arc<AtomicBool>,
    auto_generation: Arc<AtomicU64>,
    auto_control: Arc<Mutex<()>>,
    sync_gate: Arc<Mutex<()>>,
    latest_config: Arc<Mutex<Option<SyncConfig>>>,
}

fn auto_worker_active(running:&AtomicBool,generation:&AtomicU64,worker_generation:u64)->bool{
    running.load(Ordering::SeqCst)&&generation.load(Ordering::SeqCst)==worker_generation
}

fn ensure_auto_sync_stopped(running:&AtomicBool)->Result<(),String>{
    if running.load(Ordering::SeqCst){
        Err("Stop auto-sync before changing settings or loading/saving a profile.".into())
    }else{
        Ok(())
    }
}

#[tauri::command]
async fn manual_sync(config: SyncConfig, state: State<'_, AppState>) -> Result<SyncSummary, String> {
    let sync_gate=Arc::clone(&state.sync_gate);
    let latest_config=Arc::clone(&state.latest_config);
    let auto_running=Arc::clone(&state.auto_running);
    tauri::async_runtime::spawn_blocking(move || {
        validate(&config)?;
        let _guard=sync_gate.try_lock().map_err(|_|"A sync operation is already running.".to_string())?;
        ensure_auto_sync_stopped(&auto_running)?;
        {
            let mut latest=latest_config.lock().map_err(|e|e.to_string())?;
            *latest=Some(config.clone());
        }
        Ok(run_sync(&config,&log_path()))
    }).await.map_err(|error|format!("Manual sync worker failed: {error}"))?
}

#[tauri::command]
fn start_auto_sync(app: tauri::AppHandle, state: State<'_, AppState>, config: SyncConfig) -> Result<String, String> {
    // Serialize start/stop transitions so a fast restart cannot leave two
    // scheduler threads alive for the same configuration.
    let _control = state.auto_control.lock().map_err(|e| e.to_string())?;
    ensure_auto_sync_stopped(&state.auto_running)?;
    validate(&config)?;
    let sync_guard=state.sync_gate.try_lock().map_err(|_|"Wait for the active sync to finish before starting auto-sync.".to_string())?;
    {
        let mut latest = state.latest_config.lock().map_err(|e| e.to_string())?;
        *latest = Some(config.clone());
    }
    if state.auto_running.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return Err("Auto-sync state changed while starting; no settings were changed.".into());
    }

    let running = Arc::clone(&state.auto_running);
    let generation = Arc::clone(&state.auto_generation);
    let worker_generation = generation.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
    let latest_config = Arc::clone(&state.latest_config);
    drop(sync_guard);
    let sync_gate = Arc::clone(&state.sync_gate);
    thread::spawn(move || {
        while auto_worker_active(&running, &generation, worker_generation) {
            let current = latest_config.lock().ok().and_then(|value| value.clone());
            let interval = current.as_ref().map(|value| value.interval_secs).unwrap_or(60).clamp(10, 86_400);
            if let Some(current_config) = current {
                match sync_gate.try_lock() {
                    Ok(_guard) => {
                        let _ = app.emit("sync-start", ());
                        let result = run_sync(&current_config, &log_path());
                        let _ = app.emit("sync-update", result);
                    }
                    Err(_) => {
                        let _ = app.emit("sync-log", "Automatic scan skipped because another sync is active.");
                    }
                }
            }

            for _ in 0..interval {
                if !auto_worker_active(&running, &generation, worker_generation) { break; }
                thread::sleep(Duration::from_secs(1));
            }
        }
        // An obsolete worker must never clear the state of a newer worker.
        if generation.load(Ordering::SeqCst) == worker_generation {
            running.store(false, Ordering::SeqCst);
            let _ = app.emit("sync-log", "Automatic sync stopped.");
        }
    });

    Ok("Auto-sync started. First scan is starting.".into())
}

#[tauri::command]
fn stop_auto_sync(state: State<'_, AppState>) -> Result<String, String> {
    let _control = state.auto_control.lock().map_err(|e| e.to_string())?;
    // Invalidate the current worker before allowing a subsequent start.
    state.auto_generation.fetch_add(1, Ordering::SeqCst);
    state.auto_running.store(false, Ordering::SeqCst);
    Ok("Stop requested. An active file operation is allowed to finish safely.".into())
}

#[tauri::command]
fn save_config(config: SyncConfig, state: State<'_, AppState>) -> Result<(), String> {
    let _control=state.auto_control.lock().map_err(|e|e.to_string())?;
    let _sync=state.sync_gate.try_lock().map_err(|_|"Wait for the current sync to finish before saving settings.".to_string())?;
    ensure_auto_sync_stopped(&state.auto_running)?;
    validate_options(&config)?;
    persist_config(&config)?;
    let mut latest = state.latest_config.lock().map_err(|e| e.to_string())?;
    *latest = Some(config);
    Ok(())
}

#[tauri::command]
fn load_config(state: State<'_, AppState>) -> Result<Option<SyncConfig>, String> {
    let _control=state.auto_control.lock().map_err(|e|e.to_string())?;
    let _sync=state.sync_gate.try_lock().map_err(|_|"Wait for the current sync to finish before loading settings.".to_string())?;
    ensure_auto_sync_stopped(&state.auto_running)?;
    let config = read_config()?;
    let mut latest = state.latest_config.lock().map_err(|e| e.to_string())?;
    *latest = config.clone();
    Ok(config)
}


#[tauri::command]
async fn preview_sync(config: SyncConfig, state: State<'_, AppState>) -> Result<SyncSummary, String> {
    let sync_gate=Arc::clone(&state.sync_gate);
    let auto_running=Arc::clone(&state.auto_running);
    tauri::async_runtime::spawn_blocking(move || {
        validate(&config)?;
        let _guard=sync_gate.try_lock().map_err(|_|"A sync operation is already running.".to_string())?;
        ensure_auto_sync_stopped(&auto_running)?;
        Ok(build_preview(&config,&log_path()))
    }).await.map_err(|error|format!("Sync preview worker failed: {error}"))?
}

#[tauri::command]
fn list_profiles() -> Result<Vec<String>, String> { read_profiles() }

#[tauri::command]
fn save_profile(name: String, config: SyncConfig, state: State<'_, AppState>) -> Result<(), String> {
    let _control=state.auto_control.lock().map_err(|e|e.to_string())?;
    let _sync=state.sync_gate.try_lock().map_err(|_|"Wait for the current sync to finish before saving a profile.".to_string())?;
    ensure_auto_sync_stopped(&state.auto_running)?;
    validate_options(&config)?;
    persist_profile(&name, &config)?;
    let mut latest = state.latest_config.lock().map_err(|e| e.to_string())?;
    *latest = Some(config);
    Ok(())
}

#[tauri::command]
fn load_profile(name: String, state: State<'_, AppState>) -> Result<SyncConfig, String> {
    let _control=state.auto_control.lock().map_err(|e|e.to_string())?;
    let _sync=state.sync_gate.try_lock().map_err(|_|"Wait for the current sync to finish before loading a profile.".to_string())?;
    ensure_auto_sync_stopped(&state.auto_running)?;
    let config = read_profile(&name)?;
    validate_options(&config)?;
    let mut latest = state.latest_config.lock().map_err(|e| e.to_string())?;
    *latest = Some(config.clone());
    Ok(config)
}

#[tauri::command]
fn delete_profile(name: String) -> Result<(), String> { remove_profile(&name) }

#[tauri::command]
fn list_backups() -> Result<Vec<BackupEntry>, String> { read_backups() }

#[tauri::command]
async fn restore_backup(id: String, state: State<'_, AppState>) -> Result<String, String> {
    let sync_gate=Arc::clone(&state.sync_gate);
    let auto_running=Arc::clone(&state.auto_running);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard=sync_gate.try_lock().map_err(|_|"Cannot restore a backup while sync is active.".to_string())?;
        ensure_auto_sync_stopped(&auto_running)?;
        restore_saved_backup(&id)
    }).await.map_err(|error|format!("Backup restore worker failed: {error}"))?
}

#[tauri::command]
fn export_sync_history() -> Result<String, String> { write_sync_history() }

#[tauri::command]
fn set_background_image(app: tauri::AppHandle, path: String) -> Result<String, String> {
    app_settings::set_background_image(&app, &path)
}

#[tauri::command]
fn get_background_image(app: tauri::AppHandle) -> Result<Option<String>, String> {
    app_settings::get_background_image(&app)
}

#[tauri::command]
fn clear_background_image(app: tauri::AppHandle) -> Result<(), String> {
    app_settings::clear_background_image(&app)
}

#[tauri::command]
fn uninstall_password_enabled() -> Result<bool, String> {
    app_settings::uninstall_password_enabled()
}

#[tauri::command]
fn set_uninstall_password(
    current_password: Option<String>,
    new_password: String,
    confirmation: String,
) -> Result<(), String> {
    app_settings::set_uninstall_password(current_password, new_password, confirmation)
}

#[tauri::command]
fn remove_uninstall_password(current_password: String) -> Result<(), String> {
    app_settings::remove_uninstall_password(current_password)
}

#[tauri::command]
fn is_startup_launch() -> bool {
    std::env::args().any(|arg| arg == "--startup")
}

#[tauri::command]
fn hide_startup_window(app: tauri::AppHandle) {
    if is_startup_launch() {
        if let Some(window) = app.get_webview_window("main") { let _ = window.hide(); }
    }
}

#[tauri::command]
fn get_startup_enabled() -> bool {
    win_replace::startup_enabled()
}

#[tauri::command]
fn set_startup_enabled(enabled: bool) -> Result<(), String> {
    win_replace::set_startup(enabled)
}

fn adaptive_window_size(work_area_width: u32, work_area_height: u32, scale_factor: f64) -> (u32, u32) {
    let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    let available_width = (work_area_width as f64 / scale).floor() as u32;
    let available_height = (work_area_height as f64 / scale).floor() as u32;

    // These margins leave room for native window decorations and keep the
    // window clear of the work-area edges (taskbar/dock already excluded).
    let width = available_width.saturating_sub(24).clamp(400, 820);
    let height = available_height.saturating_sub(48).clamp(300, 560);
    (width, height)
}

fn fit_window_to_work_area(window: &tauri::WebviewWindow) -> Result<(), String> {
    let monitor = window
        .current_monitor()
        .map_err(|error| error.to_string())?
        .or(window.primary_monitor().map_err(|error| error.to_string())?);

    let Some(monitor) = monitor else {
        return Ok(());
    };

    let work_area = monitor.work_area();
    let (width, height) = adaptive_window_size(
        work_area.size.width,
        work_area.size.height,
        monitor.scale_factor(),
    );

    window
        .set_size(tauri::LogicalSize::new(width as f64, height as f64))
        .map_err(|error| error.to_string())?;
    window.center().map_err(|error| error.to_string())?;
    Ok(())
}

fn main() {
    let auto_running = Arc::new(AtomicBool::new(false));
    let auto_generation = Arc::new(AtomicU64::new(0));
    let auto_control = Arc::new(Mutex::new(()));
    let sync_gate = Arc::new(Mutex::new(()));
    let latest_config = Arc::new(Mutex::new(None));

    let builder=tauri::Builder::default();
    #[cfg(windows)]
    let builder=builder.plugin(tauri_plugin_single_instance::init(|app,_argv,_cwd|{
        if let Some(window)=app.get_webview_window("main"){
            let _=window.show();
            let _=window.set_focus();
        }
    }));

    builder
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            auto_running: Arc::clone(&auto_running),
            auto_generation: Arc::clone(&auto_generation),
            auto_control: Arc::clone(&auto_control),
            sync_gate: Arc::clone(&sync_gate),
            latest_config: Arc::clone(&latest_config),
        })
        .setup(move |app| {
            if let Some(window) = app.get_webview_window("main") {
                if let Err(error) = fit_window_to_work_area(&window) {
                    eprintln!("Could not size Folder Sync for the current display: {error}");
                }
            }

            let show_item = MenuItem::with_id(app, "show", "Open Folder Sync", true, None::<&str>)?;
            let sync_item = MenuItem::with_id(app, "sync_now", "Sync Now", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Exit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &sync_item, &quit_item])?;

            // Generate a small in-memory tray image so the project does not rely
            // on machine-local icon files or an untracked binary asset.
            let mut pixels = Vec::with_capacity(16 * 16 * 4);
            for y in 0..16 {
                for x in 0..16 {
                    let inside = x >= 3 && x <= 12 && y >= 3 && y <= 12;
                    let (r, g, b, a) = if inside { (78, 205, 184, 255) } else { (20, 30, 45, 255) };
                    pixels.extend_from_slice(&[r, g, b, a]);
                }
            }
            let tray_image = tauri::image::Image::new_owned(pixels, 16, 16);

            let running = Arc::clone(&auto_running);
            let generation = Arc::clone(&auto_generation);
            let config = Arc::clone(&latest_config);
            let gate = Arc::clone(&sync_gate);

            TrayIconBuilder::new()
                .icon(tray_image)
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |handle, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(window) = handle.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "sync_now" => {
                        let current = config.lock().ok().and_then(|guard| guard.clone());
                        if let Some(current_config) = current {
                            let app_handle = handle.clone();
                            let gate = Arc::clone(&gate);
                            thread::spawn(move || {
                                match gate.try_lock() {
                                    Ok(_guard) => {
                                        let _ = app_handle.emit("sync-start", ());
                                        let result = run_sync(&current_config, &log_path());
                                        let _ = app_handle.emit("sync-update", result);
                                    }
                                    Err(_) => { let _ = app_handle.emit("sync-log", "A sync operation is already running."); }
                                }
                            });
                        } else {
                            let _ = handle.emit("sync-log", "Choose folders in the window before using Sync Now.");
                        }
                    }
                    "quit" => {
                        generation.fetch_add(1, Ordering::SeqCst);
                        running.store(false, Ordering::SeqCst);
                        handle.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event {
                        let app_handle = tray.app_handle();
                        if let Some(window) = app_handle.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                })
                .build(app)?;

            // Fit the window before showing it so low-resolution displays never
            // briefly render an oversized, clipped initial window. Background
            // startup remains hidden until the normal auto-sync launch flow.
            if !is_startup_launch() {
                if let Some(window) = app.get_webview_window("main") {
                    if let Err(error) = window.show() {
                        eprintln!("Could not show Folder Sync window: {error}");
                    }
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            manual_sync,
            start_auto_sync,
            stop_auto_sync,
            save_config,
            load_config,
            is_startup_launch,
            hide_startup_window,
            get_startup_enabled,
            set_startup_enabled,
            preview_sync,
            list_profiles,
            save_profile,
            load_profile,
            delete_profile,
            list_backups,
            restore_backup,
            export_sync_history,
            set_background_image,
            get_background_image,
            clear_background_image,
            uninstall_password_enabled,
            set_uninstall_password,
            remove_uninstall_password
        ])
        .run(tauri::generate_context!())
        .expect("Folder Sync failed");
}

#[cfg(test)]
mod scheduler_tests {
    use super::*;

    #[test]
    fn adaptive_window_size_respects_work_area_and_dpi_scale() {
        assert_eq!(adaptive_window_size(1920, 1080, 1.0), (820, 560));
        assert_eq!(adaptive_window_size(1366, 768, 1.5), (820, 464));
        assert_eq!(adaptive_window_size(1024, 600, 1.25), (795, 432));
    }

    #[test]
    fn adaptive_window_size_has_safe_minimums_for_small_displays() {
        assert_eq!(adaptive_window_size(640, 480, 1.5), (402, 300));
        assert_eq!(adaptive_window_size(800, 600, 0.0), (776, 552));
    }

    #[test]
    fn config_changes_are_rejected_while_auto_sync_is_running() {
        let running=AtomicBool::new(true);
        assert!(ensure_auto_sync_stopped(&running).is_err());
        running.store(false,Ordering::SeqCst);
        assert!(ensure_auto_sync_stopped(&running).is_ok());
    }

    #[test]
    fn stopped_scheduler_generation_cannot_run_after_restart() {
        let running = AtomicBool::new(false);
        let generation = AtomicU64::new(0);

        running.store(true, Ordering::SeqCst);
        let old_worker = generation.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        assert!(auto_worker_active(&running, &generation, old_worker));

        // Stop invalidates the old worker before a new start is permitted.
        generation.fetch_add(1, Ordering::SeqCst);
        running.store(false, Ordering::SeqCst);
        assert!(!auto_worker_active(&running, &generation, old_worker));

        running.store(true, Ordering::SeqCst);
        let new_worker = generation.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        assert!(auto_worker_active(&running, &generation, new_worker));
        assert!(!auto_worker_active(&running, &generation, old_worker));
    }
}
