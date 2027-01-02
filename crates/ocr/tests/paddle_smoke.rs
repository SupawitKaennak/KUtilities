#[test]
#[ignore = "requires downloaded OCR models and a sample image"]
fn actual_paddle_models_recognize_sample() {
    let path = std::env::var("KUTILITIES_OCR_TEST_IMAGE").expect("set sample image path");
    let data = std::fs::read(path).unwrap();
    let results = kutilities_ocr::paddle::recognize(data, "multi").unwrap();
    eprintln!(
        "OCR detected: {:?}",
        results.iter().map(|b| &b.text).collect::<Vec<_>>()
    );
    assert!(
        results
            .iter()
            .any(|b| b.text.to_lowercase().contains("hello")),
        "expected Hello in sample"
    );
}
#[test]
#[ignore = "requires downloaded OCR models and a Thai sample image"]
fn actual_thai_model_recognizes_sample() {
    let path = std::env::var("KUTILITIES_OCR_TEST_THAI").expect("set Thai sample image path");
    let data = std::fs::read(path).unwrap();
    let results = kutilities_ocr::paddle::recognize(data, "thai").unwrap();
    eprintln!(
        "Thai OCR detected: {:?}",
        results.iter().map(|b| &b.text).collect::<Vec<_>>()
    );
    assert!(
        results.iter().any(|b| b.text.contains('ส')),
        "expected Thai characters in sample"
    );
}

#[test]
#[ignore = "requires downloaded OCR models and a sample image"]
fn changing_model_directory_never_reuses_a_previous_engine() {
    let image =
        std::fs::read(std::env::var("KUTILITIES_OCR_TEST_IMAGE").expect("set sample image path"))
            .unwrap();
    let models = std::path::PathBuf::from(
        std::env::var_os("KUTILITIES_OCR_MODEL_DIR").expect("set model directory"),
    );
    let first =
        kutilities_ocr::paddle::recognize_with_models(image.clone(), "multi", &models).unwrap();
    assert!(
        first
            .iter()
            .any(|block| block.text.to_lowercase().contains("hello"))
    );
    let empty = std::env::temp_dir().join(format!(
        "kutils-empty-models-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&empty).unwrap();
    let result = kutilities_ocr::paddle::recognize_with_models(image, "multi", &empty);
    std::fs::remove_dir(empty).unwrap();
    assert!(
        result.is_err(),
        "an engine from the old model directory must not be reused"
    );
}
