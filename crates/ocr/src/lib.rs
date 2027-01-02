use std::path::{Path, PathBuf};
fn executable() -> Result<PathBuf, String> {
    let mut extras = vec![
        PathBuf::from(r"D:\Tesseract-OCR\tesseract.exe"),
        PathBuf::from(r"C:\Program Files\Tesseract-OCR\tesseract.exe"),
    ];
    if let Some(p) = std::env::var_os("TESSERACT_EXE") {
        extras.insert(0, p.into());
    }
    kutilities_core::find_executable("tesseract.exe", &extras)
        .ok_or("Tesseract OCR not found; install it or set TESSERACT_EXE".into())
}
pub fn recognize(path: &str, language: &str) -> Result<String, String> {
    if !["tha", "eng", "tha+eng"].contains(&language) {
        return Err("Unsupported OCR language".into());
    }
    if !Path::new(path).is_file() {
        return Err("Image file not found".into());
    }
    let out = kutilities_core::command(&executable()?)
        .args([path, "stdout", "-l", language])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(kutilities_core::output_error(&out));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Tesseract receives PNG over stdin; no temporary image file is created.
pub fn recognize_png(png: Vec<u8>, language: &str) -> Result<String, String> {
    use std::io::Write;
    use std::process::Stdio;
    if !["tha", "eng", "tha+eng"].contains(&language) {
        return Err("Unsupported OCR language".into());
    }
    if png.is_empty() || png.len() > 40 * 1024 * 1024 {
        return Err("Invalid or oversized PNG".into());
    }
    let mut child = kutilities_core::command(&executable()?)
        .args(["stdin", "stdout", "-l", language])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let write_result = child
        .stdin
        .take()
        .ok_or("Unable to send image")?
        .write_all(&png);
    if let Err(error) = write_result {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error.to_string());
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(kutilities_core::output_error(&output));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub mod paddle;

pub mod translation;

pub mod models;

/// Render translated text at its recognized position.
pub mod render;

/// Build the monochrome text-region mask used by image inpainting engines.
pub mod inpaint_mask;

/// Run the optional locally installed SDXL inpainting engine.
pub mod sdxl;
