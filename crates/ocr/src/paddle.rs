use image::ImageReader;
use paddleocr_rs_onnx::OcrEngine;
use serde::Serialize;
use std::{io::Cursor, path::PathBuf, sync::{Mutex, OnceLock}};

#[derive(Serialize)]
pub struct TextBlock { pub quad: [[f32; 2]; 4], pub text: String, pub confidence: f32 }

static ENGINES: OnceLock<Mutex<Vec<(String, OcrEngine)>>> = OnceLock::new();

fn model_dir() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("KUTILITIES_OCR_MODEL_DIR") { return Ok(path.into()); }
    Ok(std::env::current_exe().map_err(|e| e.to_string())?.parent().ok_or("Executable directory unavailable")?.join("models").join("paddleocr-v5"))
}

pub fn recognize(bytes: Vec<u8>, language: &str) -> Result<Vec<TextBlock>, String> {
    if bytes.is_empty() || bytes.len() > 24 * 1024 * 1024 { return Err("Image is empty or exceeds 24 MB".into()); }
    if !["thai", "multi"].contains(&language) { return Err("Unsupported OCR model".into()); }
    let reader = ImageReader::new(Cursor::new(&bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let (width, height) = reader.into_dimensions().map_err(|e| format!("Invalid image: {e}"))?;
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 16_000_000 { return Err("Image exceeds 16 megapixels".into()); }
    let image = image::load_from_memory(&bytes).map_err(|e| format!("Invalid image: {e}"))?;
    let mut engines = ENGINES.get_or_init(|| Mutex::new(Vec::new())).lock().map_err(|_| "OCR engine unavailable")?;
    if !engines.iter().any(|(name, _)| name == language) {
        let dir = model_dir()?;
        let read = |name: &str| std::fs::read(dir.join(name)).map_err(|e| format!("PaddleOCR model {} not found or unreadable: {e}", dir.join(name).display()));
        let engine = OcrEngine::new(&read("det.onnx")?, &read(&format!("rec_{language}.onnx"))?, &read(&format!("keys_{language}.txt"))?).map_err(|e| format!("PaddleOCR initialization failed: {e}"))?;
        engines.push((language.to_owned(), engine));
    }
    let engine = &engines.iter().find(|(name, _)| name == language).ok_or("OCR engine unavailable")?.1;
    let regions = engine.detect_text_regions(&image).map_err(|e| format!("Text detection failed: {e}"))?;
    if regions.len() > 200 { return Err("Too many text regions; crop the image more tightly".into()); }
    let mut blocks = Vec::new();
    for region in regions {
        let result = engine.recognize_text(&image, &region).map_err(|e| format!("Text recognition failed: {e}"))?;
        if !result.text.trim().is_empty() && region.bbox.iter().flatten().all(|v| v.is_finite()) {
            blocks.push(TextBlock { quad: region.bbox, text: result.text.trim().to_owned(), confidence: result.score });
        }
    }
    blocks.sort_by(|a, b| a.quad[0][1].total_cmp(&b.quad[0][1]).then(a.quad[0][0].total_cmp(&b.quad[0][0])));
    Ok(blocks)
}
