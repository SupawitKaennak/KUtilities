#[tauri::command]
pub fn converter_engines() -> kutilities_media_converter::universal::Engines { kutilities_media_converter::universal::engines() }
#[tauri::command]
pub fn converter_start(inputs: Vec<String>, folder: String, category: String, format: String, state: tauri::State<'_, std::sync::Arc<kutilities_media_converter::universal::Manager>>) -> Result<(), String> { state.start(inputs, folder, category, format) }
#[tauri::command]
pub fn converter_status(state: tauri::State<'_, std::sync::Arc<kutilities_media_converter::universal::Manager>>) -> Result<kutilities_media_converter::universal::Snapshot, String> { state.snapshot() }
#[tauri::command]
pub fn converter_cancel(state: tauri::State<'_, std::sync::Arc<kutilities_media_converter::universal::Manager>>) -> Result<(), String> { state.cancel() }
