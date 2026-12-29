#[tauri::command]
pub(crate) fn monitor_boost_start(
    pid: u32,
    creation_time: String,
    state: tauri::State<'_, kutilities_system_monitor::boost::BoostManager>,
) -> Result<kutilities_system_monitor::boost::BoostInfo, String> {
    state.start(pid, &creation_time)
}
#[tauri::command]
pub(crate) fn monitor_set_priority(
    pid: u32,
    creation_time: String,
    level: String,
    state: tauri::State<'_, kutilities_system_monitor::boost::BoostManager>,
) -> Result<kutilities_system_monitor::boost::BoostInfo, String> {
    state.set_priority(pid, &creation_time, &level)
}
#[tauri::command]
pub(crate) fn monitor_open_location(pid: u32, creation_time: String) -> Result<(), String> {
    let path = kutilities_system_monitor::boost::executable_path(pid, &creation_time)?;
    let folder = path
        .parent()
        .ok_or_else(|| "ไม่พบโฟลเดอร์ของโปรแกรม".to_string())?;
    if !folder.is_dir() {
        return Err("ไม่พบโฟลเดอร์ของโปรแกรม".into());
    }
    kutilities_core::command(std::path::Path::new("explorer.exe"))
        .arg(folder)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub(crate) fn monitor_boost_stop(
    state: tauri::State<'_, kutilities_system_monitor::boost::BoostManager>,
) -> Result<kutilities_system_monitor::boost::StopOutcome, String> {
    state.stop()
}
#[tauri::command]
pub(crate) fn monitor_boost_status(
    state: tauri::State<'_, kutilities_system_monitor::boost::BoostManager>,
) -> Result<Option<kutilities_system_monitor::boost::BoostInfo>, String> {
    state.status()
}
#[tauri::command]
pub(crate) async fn system_snapshot(
    process_only: Option<bool>,
) -> Result<kutilities_system_monitor::Snapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if process_only.unwrap_or(false) {
            kutilities_system_monitor::process_only_snapshot()
        } else {
            kutilities_system_monitor::process_snapshot()
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) async fn performance_snapshot()
-> Result<kutilities_system_monitor::PerformanceSnapshot, String> {
    tauri::async_runtime::spawn_blocking(kutilities_system_monitor::performance_snapshot)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn process_terminate(pid: u32, creation_time: String) -> Result<(), String> {
    kutilities_system_monitor::boost::terminate_process(pid, &creation_time)
}
#[tauri::command]
pub(crate) async fn memory_cleanup_snapshot()
-> Result<kutilities_system_monitor::memory_cleanup::MemorySnapshot, String> {
    tauri::async_runtime::spawn_blocking(kutilities_system_monitor::memory_cleanup::snapshot)
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub(crate) async fn memory_cleanup_processes()
-> Result<Vec<kutilities_system_monitor::memory_cleanup::MemoryProcess>, String> {
    tauri::async_runtime::spawn_blocking(kutilities_system_monitor::memory_cleanup::processes)
        .await
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub(crate) async fn memory_cleanup_run(window: tauri::WebviewWindow, action: String) -> Result<(), String> {
    #[cfg(windows)]
    let owner = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    #[cfg(not(windows))]
    let owner = { let _ = window; 0 };
    tauri::async_runtime::spawn_blocking(move || crate::memory_helper::run(&action, owner))
    .await
    .map_err(|e| e.to_string())?
}
