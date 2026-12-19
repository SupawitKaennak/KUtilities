#[test]
fn recognizes_fixture_when_available() {
    if let Ok(dir) = std::env::var("KUTILITIES_TEST_FIXTURES") {
        let path = std::path::Path::new(&dir).join("ocr-test.png");
        let result = kutilities_ocr::recognize(path.to_str().unwrap(), "eng").unwrap();
        assert!(result.to_uppercase().contains("HELLO"), "{result}");
    }
}

#[test]
fn recognizes_png_bytes_without_temporary_file() {
    if let Ok(dir) = std::env::var("KUTILITIES_TEST_FIXTURES") {
        let bytes = std::fs::read(std::path::Path::new(&dir).join("ocr-test.png")).unwrap();
        let result = kutilities_ocr::recognize_png(bytes, "eng").unwrap();
        assert!(result.to_uppercase().contains("HELLO"), "{result}");
    }
}
