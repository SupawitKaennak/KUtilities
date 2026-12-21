use kutilities_window_manager::Window;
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
