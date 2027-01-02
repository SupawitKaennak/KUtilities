//! Tauri adapter for the shared shortcut capture service.
use kutilities_automation::Automation;
use std::sync::Arc;
pub use kutilities_automation::shortcuts::shortcut_capture::{ShortcutCapture, CaptureSnapshot, capture_active};
use kutilities_automation::shortcuts::shortcut_capture as service;

#[tauri::command]
pub fn begin_shortcut_capture(state: tauri::State<'_, ShortcutCapture>, automation: tauri::State<'_, Arc<Automation>>, raw: Option<bool>) -> Result<u64, String> {
    service::begin_shortcut_capture(&state, &automation, raw)
}
#[tauri::command]
pub fn poll_shortcut_capture(state: tauri::State<'_, ShortcutCapture>, id: u64) -> Result<CaptureSnapshot, String> {
    service::poll_shortcut_capture(&state, id)
}
#[tauri::command]
pub fn end_shortcut_capture(state: tauri::State<'_, ShortcutCapture>, id: u64) -> Result<(), String> {
    service::end_shortcut_capture(&state, id)
}
