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

#[tauri::command]
pub async fn paddle_ocr(image: String, language: String) -> Result<Vec<kutilities_ocr::paddle::TextBlock>, String> {
    use base64::Engine;
    if image.len() > 34 * 1024 * 1024 { return Err("Image exceeds 24 MB".into()); }
    let bytes = base64::engine::general_purpose::STANDARD.decode(image).map_err(|_| "Invalid image data")?;
    tauri::async_runtime::spawn_blocking(move || kutilities_ocr::paddle::recognize(bytes, &language)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn ocr_clipboard_png() -> Result<tauri::ipc::Response, String> {
    let bytes = tauri::async_runtime::spawn_blocking(kutilities_clipboard::read_image_png).await.map_err(|e| e.to_string())??;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
pub fn ocr_clipboard_sequence() -> u32 {
    #[cfg(windows)] { unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() } }
    #[cfg(not(windows))] { 0 }
}

#[tauri::command]
pub async fn translate_google(texts: Vec<String>, target: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || kutilities_ocr::translation::google_translate(texts, &target)).await.map_err(|e| e.to_string())?
}


#[tauri::command]
pub fn ocr_capture_status() -> (u32, bool) {
    #[cfg(windows)] { unsafe {
        (windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber(),
         windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x1b) < 0)
    } }
    #[cfg(not(windows))] { (0, false) }
}
#[derive(serde::Serialize)]
pub struct PaddleModels { pub thai:bool, pub multi:bool }
#[tauri::command]
pub fn paddle_models_status() -> Result<PaddleModels, String> {
 let dir=std::env::current_exe().map_err(|e|e.to_string())?.parent().ok_or("Executable directory unavailable")?.join("models").join("paddleocr-v5");
 let has=|n:&str,size:u64| std::fs::metadata(dir.join(n)).map(|m|m.len()==size).unwrap_or(false);
 let det=has("det.onnx",4_826_518); Ok(PaddleModels{thai:det&&has("rec_thai.onnx",7_891_015)&&has("keys_thai.txt",1_769),multi:det&&has("rec_multi.onnx",16_534_782)&&has("keys_multi.txt",74_014)})
}
