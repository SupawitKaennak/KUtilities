pub(crate) fn history_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    use tauri::Manager;
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("clipboard-history.sqlite3"))
}
#[tauri::command]
pub fn clipboard_history_capture(app: tauri::AppHandle) -> Result<bool, String> {
    kutilities_clipboard::history::capture(&history_path(&app)?)
}
#[tauri::command]
pub fn clipboard_history_save_text(app: tauri::AppHandle, text: String) -> Result<bool, String> {
    kutilities_clipboard::history::save_text(&history_path(&app)?, &text)
}
#[tauri::command]
pub fn clipboard_history_list(
    app: tauri::AppHandle,
    query: String,
) -> Result<Vec<kutilities_clipboard::history::Item>, String> {
    kutilities_clipboard::history::list(&history_path(&app)?, &query)
}
#[tauri::command]
pub async fn clipboard_history_thumbnail(app:tauri::AppHandle,id:i64)->Result<tauri::ipc::Response,String>{
    let path=history_path(&app)?;
    let bytes=tauri::async_runtime::spawn_blocking(move||kutilities_clipboard::history::thumbnail(&path,id)).await.map_err(|e|e.to_string())??;
    Ok(tauri::ipc::Response::new(bytes))
}
#[tauri::command]
pub fn clipboard_history_pin(app:tauri::AppHandle,id:i64,pinned:bool)->Result<(),String>{
    kutilities_clipboard::history::set_pinned(&history_path(&app)?,id,pinned)
}
#[tauri::command]
pub fn clipboard_history_restore(app: tauri::AppHandle, id: i64) -> Result<(), String> {
    kutilities_clipboard::history::restore(&history_path(&app)?, id)
}
#[tauri::command]
pub fn clipboard_history_delete(app: tauri::AppHandle, id: i64) -> Result<(), String> {
    kutilities_clipboard::history::delete(&history_path(&app)?, id)
}
#[tauri::command]
pub fn clipboard_history_clear(app: tauri::AppHandle) -> Result<(), String> {
    kutilities_clipboard::history::clear(&history_path(&app)?)
}

#[tauri::command]
pub fn clipboard_history_category(
    app: tauri::AppHandle,
    id: i64,
    category: String,
) -> Result<(), String> {
    kutilities_clipboard::history::set_category(&history_path(&app)?, id, &category)
}
