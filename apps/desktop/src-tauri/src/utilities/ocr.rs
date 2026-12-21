#[tauri::command]
pub async fn ocr_image(path: String, language: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || kutilities_ocr::recognize(&path, &language))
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
