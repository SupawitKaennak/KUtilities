//! Checks the portable package and optional OCR models.
// Windows loads native imports before this headless smoke test. OCR models are
// optional in the distribution; when present, verify both model sets as well.
pub(crate) fn verify_package() -> Result<(), String> {
    // A release binary built without Tauri's custom protocol still points at
    // the development server, even when Cargo's --release flag is present.
    if tauri::is_dev() {
        return Err("The application was built for a development server; use the Tauri release build".into());
    }
    use std::io::Cursor;
    let model_dir = match std::env::var_os("KUTILITIES_OCR_MODEL_DIR") {
        Some(path) => std::path::PathBuf::from(path),
        None => std::env::current_exe()
            .map_err(|e| e.to_string())?
            .parent()
            .ok_or("Executable directory unavailable")?
            .join("models")
            .join("paddleocr-v5"),
    };
    if !ocr_models_present(&model_dir)? {
        return Ok(());
    }
    let image = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        64,
        64,
        image::Rgb([255, 255, 255]),
    ));
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    for language in ["multi", "thai"] {
        kutilities_ocr::paddle::recognize(png.get_ref().clone(), language)?;
    }
    Ok(())
}

fn ocr_models_present(model_dir: &std::path::Path) -> Result<bool, String> {
    let files = [
        "det.onnx",
        "rec_multi.onnx",
        "rec_thai.onnx",
        "keys_multi.txt",
        "keys_thai.txt",
    ];
    if !files.iter().any(|name| model_dir.join(name).exists()) {
        return Ok(false);
    }
    if files.iter().any(|name| !model_dir.join(name).is_file()) {
        return Err("PaddleOCR model installation is incomplete".into());
    }
    Ok(true)
}

#[cfg(test)]
mod package_check_tests {
    use super::ocr_models_present;
    #[test]
    fn development_build_cannot_pass_package_verification() {
        if tauri::is_dev() {
            let error = super::verify_package().unwrap_err();
            assert!(error.contains("development server"));
        }
    }
    #[test]
    fn accepts_absent_models_but_rejects_partial_installations() {
        let path = std::env::temp_dir().join(format!(
            "kutilities-model-check-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                for name in [
                    "det.onnx",
                    "rec_multi.onnx",
                    "rec_thai.onnx",
                    "keys_multi.txt",
                    "keys_thai.txt",
                ] {
                    let _ = std::fs::remove_file(self.0.join(name));
                }
                let _ = std::fs::remove_dir(&self.0);
            }
        }
        let _cleanup = Cleanup(path.clone());
        assert!(!ocr_models_present(&path).unwrap());
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("det.onnx"), []).unwrap();
        assert!(ocr_models_present(&path).is_err());
        for name in [
            "rec_multi.onnx",
            "rec_thai.onnx",
            "keys_multi.txt",
            "keys_thai.txt",
        ] {
            std::fs::write(path.join(name), []).unwrap();
        }
        assert!(ocr_models_present(&path).unwrap());
    }
}
