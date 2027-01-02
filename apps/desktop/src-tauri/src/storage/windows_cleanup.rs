//! Tauri adapter for the shared Windows Disk Cleanup service.
pub use kutilities_file_tools::windows_cleanup::{Manager, Snapshot};
use std::sync::Arc;
#[tauri::command]
pub fn windows_cleanup_scan(
    drive: String,
    state: tauri::State<'_, Arc<Manager>>,
) -> Result<Snapshot, String> {
    state.scan(drive)
}
#[tauri::command]
pub fn windows_cleanup_refresh(state: tauri::State<'_, Arc<Manager>>) -> Result<Snapshot, String> {
    state.refresh()
}
#[tauri::command]
pub fn windows_cleanup_status(state: tauri::State<'_, Arc<Manager>>) -> Result<Snapshot, String> {
    state.status()
}
#[tauri::command]
pub fn windows_cleanup_run(
    ids: Vec<String>,
    state: tauri::State<'_, Arc<Manager>>,
) -> Result<Snapshot, String> {
    state.purge(ids)
}
#[tauri::command]
pub fn windows_cleanup_cancel(state: tauri::State<'_, Arc<Manager>>) -> Result<(), String> {
    state.cancel()
}
