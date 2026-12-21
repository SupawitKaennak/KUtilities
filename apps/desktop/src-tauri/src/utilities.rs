use crate::macro_hotkeys::MacroHotkeys;
use kutilities_automation::{Automation, RecordingOptions, Status};
use kutilities_window_manager::Window;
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
#[tauri::command]
pub fn list_windows() -> Vec<Window> {
    kutilities_window_manager::list()
}
#[tauri::command]
pub fn place_window(window: Window, layout: String) -> Result<(), String> {
    kutilities_window_manager::place(&window, &layout)
}
#[tauri::command]
pub fn restore_windows(windows: Vec<Window>) -> Result<String, String> {
    if windows.len() > 200 {
        return Err("Too many windows".into());
    }
    let (mut ok, mut failed) = (0, 0);
    for w in windows {
        if kutilities_window_manager::restore(&w).is_ok() {
            ok += 1
        } else {
            failed += 1
        }
    }
    Ok(format!("Restored {ok}; unavailable {failed}"))
}
#[tauri::command]
pub async fn ocr_image(path: String, language: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || kutilities_ocr::recognize(&path, &language))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn network_check(host: String, operation: String, port: u16) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || match operation.as_str() {
        "dns" => kutilities_network_tools::dns(&host),
        "ping" => kutilities_network_tools::ping(&host),
        "tcp" => kutilities_network_tools::tcp(&host, port),
        _ => Err("Unknown operation".into()),
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn ai_models() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(kutilities_ai_assistant::models)
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn ai_ask(model: String, prompt: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || kutilities_ai_assistant::ask(&model, &prompt))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn search_files(
    root: String,
    query: String,
) -> Result<kutilities_file_tools::search::SearchResult, String> {
    tauri::async_runtime::spawn_blocking(move || kutilities_file_tools::search::find(&root, &query))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub fn open_path(path: String) -> Result<(), String> {
    if !std::path::Path::new(&path).exists() {
        return Err("File or folder no longer exists".into());
    }
    kutilities_core::command(std::path::Path::new("explorer.exe"))
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn choose_path(kind: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move||{
        let script=match kind.as_str(){
            "open"=>r#"Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false); $d = New-Object System.Windows.Forms.OpenFileDialog; if ($d.ShowDialog() -eq 'OK') { [Console]::Out.Write($d.FileName) }"#,
            "save"=>r#"Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false); $d = New-Object System.Windows.Forms.SaveFileDialog; $d.OverwritePrompt = $false; if ($d.ShowDialog() -eq 'OK') { [Console]::Out.Write($d.FileName) }"#,
            "folder"=>r#"Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false); $d = New-Object System.Windows.Forms.FolderBrowserDialog; if ($d.ShowDialog() -eq 'OK') { [Console]::Out.Write($d.SelectedPath) }"#,
            _=>return Err("Unknown picker".to_string())};
        let out=kutilities_core::command(std::path::Path::new("powershell.exe")).args(["-NoProfile","-STA","-Command",script]).output().map_err(|e|e.to_string())?;
        if !out.status.success(){return Err(kutilities_core::output_error(&out))}let s=String::from_utf8_lossy(&out.stdout).trim().to_string();Ok(if s.is_empty(){None}else{Some(s)})
    }).await.map_err(|e|e.to_string())?
}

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
pub async fn choose_files() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move||{
  let script=r#"Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false); $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Multiselect = $true; if ($d.ShowDialog() -eq 'OK') { [Console]::Out.Write((ConvertTo-Json -InputObject @($d.FileNames) -Compress)) }"#;
  let out=kutilities_core::command(std::path::Path::new("powershell.exe")).args(["-NoProfile","-STA","-Command",script]).output().map_err(|e|e.to_string())?;if !out.status.success(){return Err(kutilities_core::output_error(&out))}if out.stdout.is_empty(){return Ok(Vec::new())}serde_json::from_slice::<Vec<String>>(&out.stdout).map_err(|e|e.to_string())
 }).await.map_err(|e|e.to_string())?
}

#[tauri::command]
pub fn clipboard_history_category(
    app: tauri::AppHandle,
    id: i64,
    category: String,
) -> Result<(), String> {
    kutilities_clipboard::history::set_category(&history_path(&app)?, id, &category)
}

fn workspace_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    use tauri::Manager;
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("window-workspace.json"))
}
#[tauri::command]
pub fn workspace_save(app: tauri::AppHandle, windows: Vec<Window>) -> Result<(), String> {
    if windows.len() > 200 {
        return Err("Too many windows".into());
    }
    let path = workspace_path(&app)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?
    }
    let data = serde_json::to_vec(&windows).map_err(|e| e.to_string())?;
    std::fs::write(path, data).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn workspace_load(app: tauri::AppHandle) -> Result<Vec<Window>, String> {
    let path = workspace_path(&app)?;
    if !path.exists() {
        return Ok(Vec::new());
    }
    if path.metadata().map_err(|e| e.to_string())?.len() > 1024 * 1024 {
        return Err("Workspace file too large".into());
    }
    let windows: Vec<Window> =
        serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    if windows.len() > 200 {
        return Err("Too many windows".into());
    }
    Ok(windows)
}

#[tauri::command]
pub async fn inspect_files(
    root: String,
    days: u64,
) -> Result<kutilities_file_tools::cleanup::Report, String> {
    tauri::async_runtime::spawn_blocking(move || {
        kutilities_file_tools::cleanup::inspect(&root, days)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn ai_server_status(
    state: State<'_, Arc<kutilities_ai_assistant::LocalServer>>,
) -> kutilities_ai_assistant::ServerStatus {
    state.status()
}
#[tauri::command]
pub async fn ai_start_server(
    state: State<'_, Arc<kutilities_ai_assistant::LocalServer>>,
) -> Result<(), String> {
    let server = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || server.start())
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn ai_stop_server(
    state: State<'_, Arc<kutilities_ai_assistant::LocalServer>>,
) -> Result<(), String> {
    let server = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || server.stop())
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn ocr_clipboard(language: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let png = kutilities_clipboard::read_image_png()?;
        kutilities_ocr::recognize_png(png, &language)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn converter_engines() -> kutilities_media_converter::universal::Engines { kutilities_media_converter::universal::engines() }
#[tauri::command]
pub fn converter_start(inputs: Vec<String>, folder: String, category: String, format: String, state: tauri::State<'_, std::sync::Arc<kutilities_media_converter::universal::Manager>>) -> Result<(), String> { state.start(inputs, folder, category, format) }
#[tauri::command]
pub fn converter_status(state: tauri::State<'_, std::sync::Arc<kutilities_media_converter::universal::Manager>>) -> Result<kutilities_media_converter::universal::Snapshot, String> { state.snapshot() }
#[tauri::command]
pub fn converter_cancel(state: tauri::State<'_, std::sync::Arc<kutilities_media_converter::universal::Manager>>) -> Result<(), String> { state.cancel() }
