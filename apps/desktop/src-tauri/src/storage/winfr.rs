//! Tauri adapter for the shared Windows File Recovery service.
pub use kutilities_file_tools::winfr::{Availability, Manager, Snapshot, availability};
use std::sync::Arc;
#[tauri::command]
pub fn winfr_availability() -> Availability {
    availability()
}
#[tauri::command]
pub fn winfr_status(state: tauri::State<'_, Arc<Manager>>) -> Result<Snapshot, String> {
    state.status()
}
#[tauri::command]
pub fn winfr_start(
    source: String,
    destination: String,
    mode: String,
    filter: String,
    state: tauri::State<'_, Arc<Manager>>,
) -> Result<Snapshot, String> {
    state.start(source, destination, mode, filter)
}
#[tauri::command]
pub fn winfr_cancel(state: tauri::State<'_, Arc<Manager>>) -> Result<(), String> {
    state.cancel()
}
