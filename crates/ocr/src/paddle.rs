use image::ImageReader;
use paddleocr_rs_onnx::OcrEngine;
use serde::Serialize;
use std::{
    io::Cursor,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

#[derive(Clone, Debug, Serialize)]
pub struct TextBlock {
    pub quad: [[f32; 2]; 4],
    pub text: String,
    pub confidence: f32,
}

// At most the Thai and multilingual models are kept, preventing unbounded memory
// growth when the user changes model directories. Cache keys include the directory.
static ENGINES: OnceLock<Mutex<Vec<(PathBuf, String, OcrEngine)>>> = OnceLock::new();

fn model_dir() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("KUTILITIES_OCR_MODEL_DIR") {
        return Ok(path.into());
    }
    Ok(std::env::current_exe()
        .map_err(|e| e.to_string())?
        .parent()
        .ok_or("Executable directory unavailable")?
        .join("models")
        .join("paddleocr-v5"))
}

pub fn recognize(bytes: Vec<u8>, language: &str) -> Result<Vec<TextBlock>, String> {
    recognize_with_models(bytes, language, &model_dir()?)
}

/// Run OCR using an explicitly selected model directory without changing global environment variables.
pub fn recognize_with_models(
    bytes: Vec<u8>,
    language: &str,
    directory: &Path,
) -> Result<Vec<TextBlock>, String> {
    if bytes.is_empty() || bytes.len() > 24 * 1024 * 1024 {
        return Err("Image is empty or exceeds 24 MB".into());
    }
    if !["thai", "multi"].contains(&language) {
        return Err("Unsupported OCR model".into());
    }
    let reader = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|e| format!("Invalid image: {e}"))?;
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 16_000_000 {
        return Err("Image exceeds 16 megapixels".into());
    }
    let image = image::load_from_memory(&bytes).map_err(|e| format!("Invalid image: {e}"))?;
    let dir = std::fs::canonicalize(directory)
        .map_err(|e| format!("PaddleOCR model directory unavailable: {e}"))?;
    let mut engines = ENGINES
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .map_err(|_| "OCR engine unavailable")?;
    if !engines
        .iter()
        .any(|(path, name, _)| path == &dir && name == language)
    {
        let read = |name: &str| {
            std::fs::read(dir.join(name)).map_err(|e| {
                format!(
                    "PaddleOCR model {} not found or unreadable: {e}",
                    dir.join(name).display()
                )
            })
        };
        let engine = OcrEngine::new(
            &read("det.onnx")?,
            &read(&format!("rec_{language}.onnx"))?,
            &read(&format!("keys_{language}.txt"))?,
        )
        .map_err(|e| format!("PaddleOCR initialization failed: {e}"))?;
        if engines.len() >= 2 {
            engines.remove(0);
        }
        engines.push((dir.clone(), language.to_owned(), engine));
    }
    let engine = &engines
        .iter()
        .find(|(path, name, _)| path == &dir && name == language)
        .ok_or("OCR engine unavailable")?
        .2;
    let regions = engine
        .detect_text_regions(&image)
        .map_err(|e| format!("Text detection failed: {e}"))?;
    if regions.len() > 200 {
        return Err("Too many text regions; crop the image more tightly".into());
    }
    let mut blocks = Vec::new();
    for region in regions {
        let result = engine
            .recognize_text(&image, &region)
            .map_err(|e| format!("Text recognition failed: {e}"))?;
        if !result.text.trim().is_empty() && region.bbox.iter().flatten().all(|v| v.is_finite()) {
            blocks.push(TextBlock {
                quad: region.bbox,
                text: result.text.trim().to_owned(),
                confidence: result.score,
            });
        }
    }
    blocks.sort_by(|a, b| {
        a.quad[0][1]
            .total_cmp(&b.quad[0][1])
            .then(a.quad[0][0].total_cmp(&b.quad[0][0]))
    });
    Ok(blocks)
}
