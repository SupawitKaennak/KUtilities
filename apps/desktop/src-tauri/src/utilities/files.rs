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
pub fn third_party_credits(full: bool) -> String {
    let notices=include_str!("../../../../../THIRD_PARTY_NOTICES.md");
    if full { format!("{}\n\n{}", notices, include_str!("../../../../../THIRD_PARTY_DEPENDENCIES.md")) } else { notices.to_owned() }
}
