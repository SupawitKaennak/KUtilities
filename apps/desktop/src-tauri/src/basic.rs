#[tauri::command]
pub(crate) fn read_clipboard() -> Result<String, String> {
    kutilities_clipboard::read_text()
}
#[tauri::command]
pub(crate) fn write_clipboard(text: String) -> Result<(), String> {
    kutilities_clipboard::write_text(&text)
}
#[tauri::command]
pub(crate) fn launch_tool(tool: String) -> Result<(), String> {
    kutilities_launcher::launch(&tool)
}
#[tauri::command]
pub(crate) fn analyze_text(text: String) -> kutilities_file_tools::TextStats {
    kutilities_file_tools::analyze_text(&text)
}
#[tauri::command]
pub(crate) fn exit_after_cleanup(app: tauri::AppHandle) {
    app.exit(0);
}
