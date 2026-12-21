use crate::macro_hotkeys::MacroHotkeys;
use kutilities_automation::{Automation, RecordingOptions, Status};
use std::sync::Arc;
use tauri::State;
#[tauri::command]
pub fn automation_status(state: State<'_, Arc<Automation>>) -> Status {
    state.status()
}
#[tauri::command]
pub fn macro_mouse_path(
    state: State<'_, Arc<Automation>>,
) -> Result<Vec<kutilities_automation::MousePathPoint>, String> {
    state.mouse_path()
}
#[tauri::command]
pub fn start_clicker(
    interval_ms: u64,
    count: u64,
    button: String,
    state: State<'_, Arc<Automation>>,
) -> Result<(), String> {
    state.start_clicker(interval_ms, count, &button)
}
#[tauri::command]
pub fn start_recording(
    mut options: RecordingOptions,
    state: State<'_, Arc<Automation>>,
    hotkeys: State<'_, MacroHotkeys>,
) -> Result<(), String> {
    // Keyboard input is configured through patterns; recording captures only mouse input.
    options.keys.clear();
    hotkeys.filter_options(&mut options)?;
    state.start_recording(options)
}
#[tauri::command]
pub fn set_macro_patterns(
    patterns: Vec<kutilities_automation::KeyPattern>,
    state: State<'_, Arc<Automation>>,
    hotkeys: State<'_, MacroHotkeys>,
) -> Result<(), String> {
    if let Some(keys) = hotkeys.active_keys()? {
        let reserved = [keys.record.key as u8, keys.stop.key as u8, keys.play.key as u8];
        if patterns.iter().any(|pattern| pattern.keys.iter().any(|key| reserved.contains(key))) {
            return Err("แพตเทิร์นมีปุ่มที่ใช้เป็นปุ่มลัด กรุณาเปลี่ยนหรือปิดปุ่มลัดก่อน".into());
        }
    }
    state.set_key_patterns(&patterns)
}
#[tauri::command]
pub fn play_macro(
    repeats: u32,
    delay_ms: u64,
    state: State<'_, Arc<Automation>>,
    hotkeys: State<'_, MacroHotkeys>,
) -> Result<(), String> {
    hotkeys.ensure_compatible(&state)?;
    state.start_playback(repeats, delay_ms)
}
#[tauri::command]
pub fn stop_automation(state: State<'_, Arc<Automation>>) {
    state.stop()
}
#[tauri::command]
pub fn stop_macro_on_close(state: State<'_, Arc<Automation>>) {
    if ["recording", "playing"].contains(&state.status().mode) {
        state.stop();
    }
}
#[tauri::command]
pub fn close_macro_panel(
    state: State<'_, Arc<Automation>>,
    hotkeys: State<'_, MacroHotkeys>,
) -> Result<(), String> {
    hotkeys.disable_all()?;
    if ["recording", "playing"].contains(&state.status().mode) {
        state.stop();
    }
    Ok(())
}
#[tauri::command]
pub fn clear_macro(state: State<'_, Arc<Automation>>) -> Result<(), String> {
    state.clear()
}
#[tauri::command]
pub fn save_macro(path: String, state: State<'_, Arc<Automation>>) -> Result<(), String> {
    state.save(&path)
}
#[tauri::command]
pub fn load_macro(path: String, state: State<'_, Arc<Automation>>) -> Result<(), String> {
    state.load(&path)
}
