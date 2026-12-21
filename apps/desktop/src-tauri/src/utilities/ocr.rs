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
    tauri::async_runtime::spawn_blocking(move || google_translate(texts, &target)).await.map_err(|e| e.to_string())?
}

fn google_translate(texts: Vec<String>, target: &str) -> Result<Vec<String>, String> {
    if !["th", "en", "ja", "zh-CN", "ko", "fr", "de", "es"].contains(&target) { return Err("Unsupported target language".into()); }
    if texts.is_empty() || texts.len() > 200 || texts.iter().any(|s| s.contains('\n') || s.contains('\r')) { return Err("Invalid text blocks".into()); }
    let joined = texts.join("\n");
    if joined.len() > 10000 { return Err("Text is too long to translate at once; crop a smaller area".into()); }
    let encoded: String = joined.as_bytes().iter().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(b) { (*b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let url = format!("https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={target}&dt=t&q={encoded}");
    let client = reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(20)).redirect(reqwest::redirect::Policy::none()).build().map_err(|e| e.to_string())?;
    let response = client.get(url).send().map_err(|e| format!("Google Translate connection failed: {e}"))?;
    if !response.status().is_success() { return Err(format!("Google Translate returned HTTP {}. Try again later or enter translations manually.", response.status().as_u16())); }
    use std::io::Read;
    let mut body = String::new();
    response.take(1024 * 1024).read_to_string(&mut body).map_err(|e| e.to_string())?;
    let value: serde_json::Value = serde_json::from_str(&body).map_err(|_| "Unexpected Google Translate response")?;
    let parts = value.get(0).and_then(|v| v.as_array()).ok_or("Unexpected Google Translate response")?;
    let translated: String = parts.iter().filter_map(|part| part.get(0).and_then(|v| v.as_str())).collect();
    let lines: Vec<String> = translated.split('\n').map(|s| s.trim().to_owned()).collect();
    if lines.len() != texts.len() { return Err("Google Translate changed the number of text lines. Enter translations manually to keep their positions.") .map_err(String::from); }
    Ok(lines)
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
