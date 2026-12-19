#[test]
fn converts_audio_and_refuses_overwrite() {
    if let Ok(dir) = std::env::var("KUTILITIES_TEST_FIXTURES") {
        let root = std::path::Path::new(&dir);
        let input = root.join("input.wav");
        let output = root.join(format!("converted-{}.mp3", std::process::id()));
        kutilities_media_converter::convert(input.to_str().unwrap(), output.to_str().unwrap())
            .unwrap();
        assert!(output.metadata().unwrap().len() > 0);
        assert!(kutilities_media_converter::convert(
            input.to_str().unwrap(),
            output.to_str().unwrap()
        )
        .is_err());
        std::fs::remove_file(output).unwrap();
    }
}

#[test]
fn converts_multiple_inputs_without_overwriting() {
    if let Ok(dir) = std::env::var("KUTILITIES_TEST_FIXTURES") {
        let root = std::path::Path::new(&dir);
        let input = root.join("input.wav");
        let second = root.join(format!("input-{}.wav", std::process::id()));
        let output = root.join(format!("batch-{}", std::process::id()));
        std::fs::copy(&input, &second).unwrap();
        std::fs::create_dir(&output).unwrap();
        let inputs = vec![input.display().to_string(), second.display().to_string()];
        let results = kutilities_media_converter::convert_batch(
            inputs,
            output.display().to_string(),
            "mp3".into(),
        )
        .unwrap();
        assert_eq!(results.len(), 2);
        for item in results {
            assert!(item.error.is_none(), "{:?}", item.error);
            let file = std::path::Path::new(&item.output);
            assert!(file.metadata().unwrap().len() > 0);
            std::fs::remove_file(file).unwrap();
        }
        std::fs::remove_file(second).unwrap();
        std::fs::remove_dir(output).unwrap();
    }
}
