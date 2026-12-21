#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod clicker_hotkey;
mod hotkey;
mod macro_hotkeys;
mod utilities;
mod zones;
mod window_mode;
mod toolbar_tooltip;
mod storage;
mod winfr;
mod windows_cleanup;
mod clipboard_watch;

#[tauri::command]
fn read_clipboard() -> Result<String, String> {
    kutilities_clipboard::read_text()
}
#[tauri::command]
fn write_clipboard(text: String) -> Result<(), String> {
    kutilities_clipboard::write_text(&text)
}
#[tauri::command]
fn launch_tool(tool: String) -> Result<(), String> {
    kutilities_launcher::launch(&tool)
}
#[tauri::command]
fn analyze_text(text: String) -> kutilities_file_tools::TextStats {
    kutilities_file_tools::analyze_text(&text)
}
#[derive(Default)]
struct DiskManager {
    current: std::sync::Mutex<Option<(u64, std::sync::Arc<kutilities_file_tools::disk::Scan>)>>,
    path: std::sync::Mutex<Option<String>>,
    next: std::sync::atomic::AtomicU64,
    retired: std::sync::Mutex<Vec<std::sync::Arc<kutilities_file_tools::disk::Scan>>>,
}
impl DiskManager {
    fn retire(
        &self,
        scan: std::sync::Arc<kutilities_file_tools::disk::Scan>,
    ) -> Result<(), String> {
        scan.cancel();
        let mut retired = self.retired.lock().map_err(|e| e.to_string())?;
        retired.retain(|old| old.progress().stage != 2);
        retired.push(scan);
        Ok(())
    }
    fn cancel_all(&self) -> Result<Vec<std::sync::Arc<kutilities_file_tools::disk::Scan>>, String> {
        use std::sync::atomic::Ordering;
        self.next.fetch_add(1, Ordering::Relaxed);
        let mut current = self.current.lock().map_err(|e| e.to_string())?;
        let mut retired = self.retired.lock().map_err(|e| e.to_string())?;
        let mut scans = std::mem::take(&mut *retired);
        if let Some((_, scan)) = current.take() {
            scans.push(scan);
        }
        for scan in &scans {
            scan.cancel();
        }
        Ok(scans)
    }
    fn get(&self, id: u64) -> Result<std::sync::Arc<kutilities_file_tools::disk::Scan>, String> {
        let state = self.current.lock().map_err(|e| e.to_string())?;
        state
            .as_ref()
            .filter(|(current, _)| *current == id)
            .map(|(_, scan)| scan.clone())
            .ok_or_else(|| "Scan no longer active".to_string())
    }
}
#[tauri::command]
async fn list_disks() -> Result<Vec<kutilities_system_monitor::DiskInfo>, String> {
    tauri::async_runtime::spawn_blocking(kutilities_system_monitor::mounted_disks)
        .await
        .map_err(|e| e.to_string())
}
#[tauri::command]
async fn start_disk_scan(
    path: String,
    state: tauri::State<'_, DiskManager>,
) -> Result<u64, String> {
    let id = state
        .next
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        + 1;
    let requested = path.clone();
    let valid = tauri::async_runtime::spawn_blocking(move || {
        kutilities_system_monitor::mounted_disks()
            .iter()
            .any(|d| d.mount.eq_ignore_ascii_case(&requested))
    })
    .await
    .map_err(|e| e.to_string())?;
    if !valid {
        return Err("Drive is no longer available".into());
    }
    let mut current = state.current.lock().map_err(|e| e.to_string())?;
    if state.next.load(std::sync::atomic::Ordering::Relaxed) != id {
        return Err("Scan superseded".into());
    }
    if let Some((_, old)) = current.take() {
        state.retire(old)?;
    }
    *state.path.lock().map_err(|e| e.to_string())? = Some(path.clone());
    let scan = kutilities_file_tools::disk::Scan::start(std::path::PathBuf::from(path));
    *current = Some((id, scan));
    Ok(id)
}
#[derive(serde::Serialize)]
struct CurrentDiskScan { id: u64, path: String }
#[tauri::command]
fn current_disk_scan(state: tauri::State<'_, DiskManager>) -> Result<Option<CurrentDiskScan>, String> {
    let current = state.current.lock().map_err(|e| e.to_string())?;
    let path = state.path.lock().map_err(|e| e.to_string())?;
    Ok(current.as_ref().and_then(|(id, _)| path.as_ref().map(|path| CurrentDiskScan { id: *id, path: path.clone() })))
}
#[derive(serde::Serialize)]
struct BackgroundStatus {
    activities: Vec<String>,
    clicker: Option<clicker_hotkey::ClickerSettings>,
    macro_keys: Option<macro_hotkeys::MacroShortcutKeys>,
    patterns: bool,
    launcher: bool,
    clipboard: bool,
    ai: bool,
}
#[tauri::command]
fn background_status(
    automation: tauri::State<'_, std::sync::Arc<kutilities_automation::Automation>>,
    clicker: tauri::State<'_, clicker_hotkey::ClickerHotkey>,
    macros: tauri::State<'_, macro_hotkeys::MacroHotkeys>,
    launcher: tauri::State<'_, hotkey::Hotkey>,
    boost: tauri::State<'_, kutilities_system_monitor::boost::BoostManager>,
    disks: tauri::State<'_, DiskManager>,
    converter: tauri::State<'_, std::sync::Arc<kutilities_media_converter::universal::Manager>>,
    cleaner: tauri::State<'_, std::sync::Arc<kutilities_file_tools::temp_clean::Manager>>,
    winfr: tauri::State<'_, std::sync::Arc<winfr::Manager>>,
    windows_cleaner: tauri::State<'_, std::sync::Arc<windows_cleanup::Manager>>,
    watcher: tauri::State<'_, clipboard_watch::ClipboardWatcher>,
    ai: tauri::State<'_, std::sync::Arc<kutilities_ai_assistant::LocalServer>>,
) -> Result<BackgroundStatus, String> {
    let mut activities = Vec::new();
    match automation.status().mode {
        "clicking" => activities.push("Auto Clicker".into()),
        "recording" => activities.push("Mouse Recorder".into()),
        "playing" => activities.push("Macro".into()),
        _ => {}
    }
    if disks.current.lock().map_err(|e| e.to_string())?.as_ref().is_some_and(|(_, scan)| scan.progress().stage != 2) { activities.push("Disk Analyzer".into()); }
    if converter.snapshot()?.running { activities.push("File Converter".into()); }
    if ["scanning", "deleting"].contains(&cleaner.snapshot()?.stage.as_str()) || ["scanning", "cleaning", "refreshing"].contains(&windows_cleaner.status()?.stage.as_str()) { activities.push("Disk Cleanup".into()); }
    if winfr.status()?.stage == "running" { activities.push("File Recovery".into()); }
    if boost.status()?.is_some() { activities.push("Performance Mode".into()); }
    let clipboard = watcher.enabled();
    if clipboard { activities.push("Clipboard".into()); }
    let ai = ai.managed();
    if ai { activities.push("AI Assistant".into()); }
    Ok(BackgroundStatus { activities, clicker: clicker.active_settings()?, macro_keys: macros.active_keys()?, patterns: macros.patterns_enabled()?, launcher: launcher.enabled()?, clipboard, ai })
}
#[tauri::command]
fn disk_scan_progress(
    id: u64,
    state: tauri::State<'_, DiskManager>,
) -> Result<kutilities_file_tools::disk::Progress, String> {
    Ok(state.get(id)?.progress())
}
#[tauri::command]
fn disk_scan_page(
    id: u64,
    node: usize,
    offset: usize,
    state: tauri::State<'_, DiskManager>,
) -> Result<kutilities_file_tools::disk::Page, String> {
    state.get(id)?.page(node, offset, 100)
}
#[tauri::command]
fn cancel_disk_scan(id: u64, state: tauri::State<'_, DiskManager>) -> Result<(), String> {
    state.get(id)?.cancel();
    Ok(())
}
#[tauri::command]
fn release_disk_scan(id: u64, state: tauri::State<'_, DiskManager>) -> Result<(), String> {
    let mut current = state.current.lock().map_err(|e| e.to_string())?;
    if current.as_ref().is_some_and(|(active, _)| *active == id) {
        if let Some((_, scan)) = current.take() {
            state.retire(scan)?;
        }
    }
    Ok(())
}
async fn cleanup_tool(
    tool: &str,
    launcher: &hotkey::Hotkey,
    clicker: &clicker_hotkey::ClickerHotkey,
    macros: &macro_hotkeys::MacroHotkeys,
    boost: &kutilities_system_monitor::boost::BoostManager,
    automation: &std::sync::Arc<kutilities_automation::Automation>,
    disks: &DiskManager,
    ai: &std::sync::Arc<kutilities_ai_assistant::LocalServer>,
) -> Result<(), String> {
    match tool {
        "launcher" => launcher.disable()?,
        "clicker" => {
            clicker.disable()?;
            if automation.status().mode == "clicking" {
                automation.stop();
            }
            while automation.status().mode == "clicking" {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }
        "macro" => {
            macros.disable_all()?;
            if ["recording", "playing"].contains(&automation.status().mode) {
                automation.stop();
            }
            while ["recording", "playing"].contains(&automation.status().mode) {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }
        "monitor" => { boost.stop()?; },
        "disk" => {
            let scans = disks.cancel_all()?;
            while scans.iter().any(|scan| scan.progress().stage != 2) {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        }
        "ai" => {
            let server = ai.clone();
            tauri::async_runtime::spawn_blocking(move || server.stop_if_managed())
                .await
                .map_err(|e| e.to_string())??;
        }
        "clipboard" | "capture" | "files" | "windows" | "ocr" | "media" | "network" | "clean" | "recovery" => {
        }
        _ => return Err("Unknown tool".into()),
    }
    Ok(())
}
#[tauri::command]
async fn deactivate_tool(
    tool: String,
    launcher: tauri::State<'_, hotkey::Hotkey>,
    clicker: tauri::State<'_, clicker_hotkey::ClickerHotkey>,
    macros: tauri::State<'_, macro_hotkeys::MacroHotkeys>,
    boost: tauri::State<'_, kutilities_system_monitor::boost::BoostManager>,
    automation: tauri::State<'_, std::sync::Arc<kutilities_automation::Automation>>,
    disks: tauri::State<'_, DiskManager>,
    ai: tauri::State<'_, std::sync::Arc<kutilities_ai_assistant::LocalServer>>,
    converter: tauri::State<'_, std::sync::Arc<kutilities_media_converter::universal::Manager>>,
    cleaner: tauri::State<'_, std::sync::Arc<kutilities_file_tools::temp_clean::Manager>>,
    winfr: tauri::State<'_, std::sync::Arc<winfr::Manager>>,
    windows_cleaner: tauri::State<'_, std::sync::Arc<windows_cleanup::Manager>>,
    watcher: tauri::State<'_, clipboard_watch::ClipboardWatcher>,
) -> Result<(), String> {
    if tool == "clipboard" { watcher.stop()?; }
    if tool == "media" {
        let converter = converter.inner().clone();
        tauri::async_runtime::spawn_blocking(move || converter.cancel_and_wait()).await.map_err(|e| e.to_string())??;
    }
    if tool == "clean" {
        let windows_cleaner = windows_cleaner.inner().clone();
        tauri::async_runtime::spawn_blocking(move || windows_cleaner.cancel_and_wait()).await.map_err(|e| e.to_string())??;
        let cleaner = cleaner.inner().clone();
        tauri::async_runtime::spawn_blocking(move || cleaner.cancel_and_wait()).await.map_err(|e| e.to_string())??;
    }
    if tool == "recovery" {
        let winfr = winfr.inner().clone();
        tauri::async_runtime::spawn_blocking(move || winfr.cancel_and_wait()).await.map_err(|e| e.to_string())??;
    }
    cleanup_tool(
        &tool,
        &launcher,
        &clicker,
        &macros,
        &boost,
        &automation,
        &disks,
        &ai,
    )
    .await
}
#[tauri::command]
fn monitor_boost_start(pid: u32, creation_time: String, state: tauri::State<'_, kutilities_system_monitor::boost::BoostManager>) -> Result<kutilities_system_monitor::boost::BoostInfo, String> {
    state.start(pid, &creation_time)
}
#[tauri::command]
fn monitor_set_priority(pid: u32, creation_time: String, level: String, state: tauri::State<'_, kutilities_system_monitor::boost::BoostManager>) -> Result<kutilities_system_monitor::boost::BoostInfo, String> { state.set_priority(pid, &creation_time, &level) }
#[tauri::command]
fn monitor_open_location(pid: u32, creation_time: String) -> Result<(), String> {
    let path = kutilities_system_monitor::boost::executable_path(pid, &creation_time)?;
    let folder = path.parent().ok_or_else(|| "ไม่พบโฟลเดอร์ของโปรแกรม".to_string())?;
    if !folder.is_dir() { return Err("ไม่พบโฟลเดอร์ของโปรแกรม".into()); }
    kutilities_core::command(std::path::Path::new("explorer.exe")).arg(folder).spawn().map(|_|()).map_err(|e|e.to_string())
}
#[tauri::command]
fn monitor_boost_stop(state: tauri::State<'_, kutilities_system_monitor::boost::BoostManager>) -> Result<kutilities_system_monitor::boost::StopOutcome, String> { state.stop() }
#[tauri::command]
fn monitor_boost_status(state: tauri::State<'_, kutilities_system_monitor::boost::BoostManager>) -> Result<Option<kutilities_system_monitor::boost::BoostInfo>, String> { state.status() }
#[tauri::command]
fn exit_after_cleanup(app: tauri::AppHandle) {
    app.exit(0);
}
#[tauri::command]
async fn system_snapshot() -> Result<kutilities_system_monitor::Snapshot, String> {
    tauri::async_runtime::spawn_blocking(kutilities_system_monitor::snapshot)
        .await
        .map_err(|e| e.to_string())
}
fn main() {
    tauri::Builder::default()
        .manage(window_mode::WindowMode::default())
        .manage(std::sync::Arc::new(toolbar_tooltip::TooltipManager::default()))
        .manage(clipboard_watch::ClipboardWatcher::default())
        .manage(DiskManager::default())
        .manage(std::sync::Arc::new(windows_cleanup::Manager::default()))
        .manage(std::sync::Arc::new(winfr::Manager::default()))
        .manage(std::sync::Arc::new(kutilities_file_tools::temp_clean::Manager::default()))
        .manage(std::sync::Arc::new(kutilities_media_converter::universal::Manager::default()))
        .manage(kutilities_system_monitor::boost::BoostManager::default())
        .manage(hotkey::Hotkey::default())
        .manage(clicker_hotkey::ClickerHotkey::default())
        .manage(macro_hotkeys::MacroHotkeys::default())
        .manage(std::sync::Arc::new(
            kutilities_automation::Automation::default(),
        ))
        .manage(std::sync::Arc::new(
            kutilities_ai_assistant::LocalServer::default(),
        ))
        .invoke_handler(tauri::generate_handler![
            clipboard_watch::clipboard_watch_set,
            clipboard_watch::clipboard_watch_status,
            read_clipboard,
            write_clipboard,
            launch_tool,
            analyze_text,
            windows_cleanup::windows_cleanup_scan,
            windows_cleanup::windows_cleanup_status,
            windows_cleanup::windows_cleanup_refresh,
            windows_cleanup::windows_cleanup_run,
            windows_cleanup::windows_cleanup_cancel,
            storage::cleanup_scan,
            storage::cleanup_status,
            storage::cleanup_delete,
            storage::cleanup_cancel,
            storage::recycle_list,
            storage::recycle_restore,
            winfr::winfr_availability,
            winfr::winfr_status,
            winfr::winfr_start,
            winfr::winfr_cancel,
            system_snapshot,
            monitor_boost_start,
            monitor_set_priority,
            monitor_open_location,
            monitor_boost_stop,
            monitor_boost_status,
            deactivate_tool,
            toolbar_tooltip::show_toolbar_tooltip,
            toolbar_tooltip::hide_toolbar_tooltip,
            window_mode::window_display_mode,
            window_mode::window_set_pin,
            exit_after_cleanup,
            list_disks,
            start_disk_scan,
            disk_scan_progress,
            current_disk_scan,
            background_status,
            disk_scan_page,
            cancel_disk_scan,
            release_disk_scan,
            utilities::automation_status,
            utilities::macro_mouse_path,
            utilities::start_clicker,
            clicker_hotkey::configure_clicker_hotkey,
            clicker_hotkey::disable_clicker_hotkey,
            utilities::start_recording,
            macro_hotkeys::enable_macro_hotkeys,
            macro_hotkeys::update_macro_hotkey_params,
            macro_hotkeys::disable_macro_hotkeys,
            macro_hotkeys::enable_pattern_shortcuts,
            macro_hotkeys::disable_pattern_shortcuts,
            utilities::set_macro_patterns,
            utilities::play_macro,
            utilities::stop_automation,
            utilities::stop_macro_on_close,
            utilities::close_macro_panel,
            utilities::clear_macro,
            utilities::save_macro,
            utilities::load_macro,
            utilities::list_windows,
            utilities::place_window,
            zones::zone_monitors,
            zones::zone_place,
            zones::zone_settings_load,
            zones::zone_settings_save,
            utilities::restore_windows,
            utilities::workspace_save,
            utilities::workspace_load,
            utilities::ocr_image,
            utilities::ocr_clipboard,
            utilities::converter_engines,
            utilities::converter_start,
            utilities::converter_status,
            utilities::converter_cancel,
            utilities::choose_files,
            utilities::network_check,
            utilities::ai_server_status,
            utilities::ai_start_server,
            utilities::ai_stop_server,
            utilities::ai_models,
            utilities::ai_ask,
            utilities::search_files,
            utilities::inspect_files,
            utilities::open_path,
            utilities::choose_path,
            hotkey::set_launcher_hotkey,
            utilities::clipboard_history_capture,
            utilities::clipboard_history_save_text,
            utilities::clipboard_history_list,
            utilities::clipboard_history_thumbnail,
            utilities::clipboard_history_pin,
            utilities::clipboard_history_restore,
            utilities::clipboard_history_delete,
            utilities::clipboard_history_clear,
            utilities::clipboard_history_category
        ])
        .run(tauri::generate_context!())
        .expect("failed to run KUtilities");
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;
    use std::sync::Arc;
    #[cfg(windows)]
    #[test]
    fn leaving_monitor_restores_boosted_child_process() {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{OpenProcess, SetPriorityClass, NORMAL_PRIORITY_CLASS, PROCESS_SET_INFORMATION}};
        struct ChildGuard(std::process::Child);
        impl Drop for ChildGuard { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
        let child = std::process::Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command","Start-Sleep -Seconds 30"]).creation_flags(0x08000000).spawn().unwrap();
        let child = ChildGuard(child);
        let handle = unsafe { OpenProcess(PROCESS_SET_INFORMATION, 0, child.0.id()) };
        assert!(!handle.is_null());
        assert_ne!(unsafe { SetPriorityClass(handle, NORMAL_PRIORITY_CLASS) }, 0);
        unsafe { CloseHandle(handle) };
        let snapshot = kutilities_system_monitor::snapshot();
        let process = snapshot.processes.iter().find(|item| item.pid == child.0.id()).expect("test process missing");
        let token = process.creation_time.as_ref().expect("test process identity missing");
        let boost = kutilities_system_monitor::boost::BoostManager::default();
        boost.start(process.pid, token).unwrap();
        assert_eq!(kutilities_system_monitor::boost::inspect_process(process.pid,process.started_at).1.as_deref(),Some("Above normal"));
        tauri::async_runtime::block_on(async {
            let launcher=hotkey::Hotkey::default();let clicker=clicker_hotkey::ClickerHotkey::default();
            let macros=macro_hotkeys::MacroHotkeys::default();let automation=Arc::new(kutilities_automation::Automation::default());
            let disks=DiskManager::default();let ai=Arc::new(kutilities_ai_assistant::LocalServer::default());
            cleanup_tool("monitor",&launcher,&clicker,&macros,&boost,&automation,&disks,&ai).await.unwrap();
        });
        assert!(boost.status().unwrap().is_none());
        assert_eq!(kutilities_system_monitor::boost::inspect_process(process.pid,process.started_at).1.as_deref(),Some("Normal"));
    }
    #[test]
    fn stops_automation_and_cancelled_disk_scans_before_leaving() {
        tauri::async_runtime::block_on(async {
            let launcher = hotkey::Hotkey::default();
            let clicker = clicker_hotkey::ClickerHotkey::default();
            let macros = macro_hotkeys::MacroHotkeys::default();
            let boost = kutilities_system_monitor::boost::BoostManager::default();
            let automation = Arc::new(kutilities_automation::Automation::default());
            let disks = DiskManager::default();
            let ai = Arc::new(kutilities_ai_assistant::LocalServer::default());
            automation.start_clicker(100, 100, "left").unwrap();
            cleanup_tool(
                "macro",
                &launcher,
                &clicker,
                &macros,
                &boost,
                &automation,
                &disks,
                &ai,
            )
            .await
            .unwrap();
            assert_eq!(automation.status().mode, "clicking");
            cleanup_tool(
                "clicker",
                &launcher,
                &clicker,
                &macros,
                &boost,
                &automation,
                &disks,
                &ai,
            )
            .await
            .unwrap();
            assert_eq!(automation.status().mode, "idle");
            let options = kutilities_automation::RecordingOptions {
                keys: vec![119],
                mouse_left: false,
                mouse_right: false,
                mouse_middle: false,
                mouse_move: false,
            };
            automation.start_recording(options).unwrap();
            cleanup_tool(
                "clicker",
                &launcher,
                &clicker,
                &macros,
                &boost,
                &automation,
                &disks,
                &ai,
            )
            .await
            .unwrap();
            assert_eq!(automation.status().mode, "recording");
            cleanup_tool(
                "macro",
                &launcher,
                &clicker,
                &macros,
                &boost,
                &automation,
                &disks,
                &ai,
            )
            .await
            .unwrap();
            assert_eq!(automation.status().mode, "idle");
            let dir =
                std::env::temp_dir().join(format!("kutilities-lifecycle-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let scan = kutilities_file_tools::disk::Scan::start(dir.clone());
            *disks.current.lock().unwrap() = Some((1, scan.clone()));
            cleanup_tool(
                "disk",
                &launcher,
                &clicker,
                &macros,
                &boost,
                &automation,
                &disks,
                &ai,
            )
            .await
            .unwrap();
            assert!(scan.progress().cancelled);
            assert_eq!(scan.progress().stage, 2);
            assert!(disks.current.lock().unwrap().is_none());
            std::fs::remove_dir(dir).unwrap();
            cleanup_tool("ai", &launcher, &clicker, &macros, &boost, &automation, &disks, &ai)
                .await
                .unwrap();
            assert!(cleanup_tool(
                "unknown",
                &launcher,
                &clicker,
                &macros,
                &boost,
                &automation,
                &disks,
                &ai
            )
            .await
            .is_err());
        });
    }
}
