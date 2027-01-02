//! Tauri adapters for the shared OCR translation provider service.
pub use kutilities_ai_assistant::ocr_translation::{Provider, TranslationRequest, ModelEntry};
use kutilities_ai_assistant::ocr_translation as service;

#[tauri::command]
pub async fn ocr_translation_models(provider: Provider, api_key: String, base_url: String) -> Result<Vec<ModelEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || service::list_models(provider, api_key, base_url)).await.map_err(|_| "Model lookup failed")?
}
#[tauri::command]
pub async fn ocr_translate_ai(request: TranslationRequest) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || service::translate(request)).await.map_err(|_| "Translation failed")?
}
