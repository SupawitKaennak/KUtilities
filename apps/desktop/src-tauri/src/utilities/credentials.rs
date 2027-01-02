//! OS-backed API credentials shared with the native application.
#[tauri::command]
pub fn ai_key_load(provider: String) -> Result<Option<String>, String> {
    kutilities_ai_assistant::credentials::ai_key_load(provider)
}
#[tauri::command]
pub fn ai_key_save(provider: String, key: String) -> Result<(), String> {
    kutilities_ai_assistant::credentials::ai_key_save(provider, key)
}
