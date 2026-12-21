#[test]
#[ignore = "requires downloaded OCR models and a sample image"]
fn actual_paddle_models_recognize_sample() {
    let path = std::env::var("KUTILITIES_OCR_TEST_IMAGE").expect("set sample image path");
    let data = std::fs::read(path).unwrap();
    let results = kutilities_ocr::paddle::recognize(data, "multi").unwrap();
    eprintln!("OCR detected: {:?}", results.iter().map(|b| &b.text).collect::<Vec<_>>());
    assert!(results.iter().any(|b| b.text.to_lowercase().contains("hello")), "expected Hello in sample");
}
#[test]
#[ignore = "requires downloaded OCR models and a Thai sample image"]
fn actual_thai_model_recognizes_sample() {
    let path = std::env::var("KUTILITIES_OCR_TEST_THAI").expect("set Thai sample image path");
    let data = std::fs::read(path).unwrap();
    let results = kutilities_ocr::paddle::recognize(data, "thai").unwrap();
    eprintln!("Thai OCR detected: {:?}", results.iter().map(|b| &b.text).collect::<Vec<_>>());
    assert!(results.iter().any(|b| b.text.contains('ส')), "expected Thai characters in sample");
}
