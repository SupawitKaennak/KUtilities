//! Compatible keyboard-pattern JSON storage shared by desktop interfaces.
use crate::{Automation, KeyPattern, shortcuts::Shortcut};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct SavedPattern {
    #[serde(flatten)]
    pub pattern: KeyPattern,
    pub shortcut: Option<Shortcut>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
}
#[derive(Serialize, Deserialize)]
pub struct KeyboardFile {
    pub version: u8,
    pub patterns: Vec<SavedPattern>,
}
pub fn validate_file(file: &KeyboardFile) -> Result<(), String> {
    if file.version != 1 || file.patterns.is_empty() || file.patterns.len() > 100 {
        return Err("ไฟล์ Keyboard Pattern ไม่ถูกต้อง".into());
    }
    let patterns: Vec<_> = file.patterns.iter().map(|v| v.pattern.clone()).collect();
    Automation::validate_key_patterns(&patterns)?;
    if file
        .patterns
        .iter()
        .any(|v| v.shortcut.is_some_and(|s| !s.valid()))
    {
        return Err("ปุ่มลัดในไฟล์ไม่ถูกต้อง".into());
    }
    if file
        .patterns
        .iter()
        .filter_map(|p| p.icon.as_ref())
        .map(String::len)
        .sum::<usize>()
        > 1_500_000
    {
        return Err("พื้นที่เก็บไอคอนเต็ม กรุณาลบไอคอนบางชุด".into());
    }
    for item in &file.patterns {
        if item.name.chars().count() > 80 {
            return Err("ชื่อ Pattern ยาวเกิน 80 ตัวอักษร".into());
        }
        if let Some(icon) = &item.icon {
            validate_icon(icon)?
        }
    }
    Ok(())
}
pub fn validate_icon(icon: &str) -> Result<(), String> {
    use base64::Engine;
    let invalid = || "รูปไอคอน Pattern ไม่ถูกต้องหรือใหญ่เกินไป".to_string();
    if icon.len() > 32768 {
        return Err(invalid());
    }
    let encoded = icon
        .strip_prefix("data:image/png;base64,")
        .ok_or_else(invalid)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|_| invalid())?;
    let dimensions =
        image::ImageReader::with_format(std::io::Cursor::new(&bytes), image::ImageFormat::Png)
            .into_dimensions()
            .map_err(|_| invalid())?;
    if dimensions.0 == 0 || dimensions.1 == 0 || dimensions.0 > 64 || dimensions.1 > 64 {
        return Err(invalid());
    }
    image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).map_err(|_| invalid())?;
    Ok(())
}

/// Convert a bounded image into the PNG data URL used by existing pattern files.
pub fn prepare_icon(input: &[u8]) -> Result<String, String> {
    use base64::Engine;
    if input.is_empty() || input.len() > 4 * 1024 * 1024 {
        return Err("Select an image up to 4 MB".into());
    }
    let reader = image::ImageReader::new(std::io::Cursor::new(input))
        .with_guessed_format()
        .map_err(|_| "Invalid icon image")?;
    let (width, height) = reader.into_dimensions().map_err(|_| "Invalid icon image")?;
    if width == 0
        || height == 0
        || width > 4096
        || height > 4096
        || u64::from(width) * u64::from(height) > 16_777_216
    {
        return Err("Icon dimensions are too large".into());
    }
    let decoded = image::load_from_memory(input).map_err(|_| "Invalid icon image")?;
    let mut png = std::io::Cursor::new(Vec::new());
    decoded
        .thumbnail(64, 64)
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|_| "Could not create icon")?;
    let icon = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png.into_inner())
    );
    validate_icon(&icon)?;
    Ok(icon)
}

pub fn icon_png(icon: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    validate_icon(icon)?;
    base64::engine::general_purpose::STANDARD
        .decode(
            icon.strip_prefix("data:image/png;base64,")
                .ok_or("Invalid icon")?,
        )
        .map_err(|_| "Invalid icon".into())
}
pub fn save_keyboard_patterns(path: String, patterns: Vec<SavedPattern>) -> Result<(), String> {
    use std::io::Write;
    let file = KeyboardFile {
        version: 1,
        patterns,
    };
    validate_file(&file)?;
    let path = std::path::Path::new(&path);
    if !path
        .extension()
        .is_some_and(|v| v.eq_ignore_ascii_case("json"))
    {
        return Err("Use a .json filename".into());
    }
    let data = serde_json::to_vec(&file).map_err(|e| e.to_string())?;
    if data.len() > 4 * 1024 * 1024 {
        return Err("File is too large".into());
    }
    let mut out = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    out.write_all(&data).map_err(|e| e.to_string())
}
pub fn load_keyboard_patterns(path: String) -> Result<Vec<SavedPattern>, String> {
    use std::io::Read;
    let path = std::path::Path::new(&path);
    if !path
        .extension()
        .is_some_and(|v| v.eq_ignore_ascii_case("json"))
    {
        return Err("Select a .json file".into());
    }
    const MAX_SIZE: u64 = 4 * 1024 * 1024;
    let input = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if input.metadata().map_err(|e| e.to_string())?.len() > MAX_SIZE {
        return Err("File is too large".into());
    }
    let mut bytes = Vec::new();
    input
        .take(MAX_SIZE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_SIZE {
        return Err("File is too large".into());
    }
    if let Ok(file) = serde_json::from_slice::<KeyboardFile>(&bytes) {
        validate_file(&file)?;
        return Ok(file.patterns);
    }
    let patterns = Automation::patterns_from_legacy_json(&bytes)?;
    Ok(patterns
        .into_iter()
        .map(|pattern| SavedPattern {
            pattern,
            shortcut: None,
            name: String::new(),
            icon: None,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::KeyStep;
    use base64::Engine;

    fn icon() -> String {
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(2, 2)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(png.into_inner())
        )
    }

    #[test]
    fn keyboard_json_round_trip_preserves_metadata_and_never_overwrites() {
        let path = std::env::temp_dir().join(format!(
            "kutilities-keyboard-native-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let _cleanup = Cleanup(path.clone());
        let items = vec![SavedPattern {
            pattern: KeyPattern {
                keys: vec![162, 65, 65],
                delay_ms: 20,
                hold_ms: 30,
                ..Default::default()
            },
            shortcut: None,
            name: "ทดสอบ".into(),
            icon: Some(icon()),
        }];
        let filename = path.to_string_lossy().into_owned();
        save_keyboard_patterns(filename.clone(), items.clone()).unwrap();
        assert!(save_keyboard_patterns(filename.clone(), items).is_err());
        let loaded = load_keyboard_patterns(filename).unwrap();
        assert_eq!(loaded[0].pattern.keys, vec![162, 65, 65]);
        assert_eq!(loaded[0].name, "ทดสอบ");
        assert_eq!(loaded[0].icon.as_deref(), Some(icon().as_str()));
    }

    #[test]
    fn holds_steps_and_legacy_metadata_are_validated() {
        let old =
            r#"{"version":1,"patterns":[{"keys":[65],"delayMs":0,"holdMs":100,"shortcut":null}]}"#;
        let file: KeyboardFile = serde_json::from_str(old).unwrap();
        validate_file(&file).unwrap();
        assert!(file.patterns[0].icon.is_none());
        let mut invalid = file.patterns[0].clone();
        invalid.pattern.hold_first = true;
        invalid.pattern.steps = vec![KeyStep {
            delay_ms: 0,
            hold_ms: 0,
        }];
        assert!(
            validate_file(&KeyboardFile {
                version: 1,
                patterns: vec![invalid]
            })
            .is_err()
        );
        assert!(validate_icon("data:image/svg+xml;base64,PHN2Zz4=").is_err());
    }

    #[test]
    fn refuses_oversized_json_before_parsing() {
        let path = std::env::temp_dir().join(format!(
            "kutilities-keyboard-oversize-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let _cleanup = Cleanup(path.clone());
        std::fs::write(&path, vec![b' '; 4 * 1024 * 1024 + 1]).unwrap();
        assert_eq!(
            load_keyboard_patterns(path.to_string_lossy().into_owned())
                .err()
                .as_deref(),
            Some("File is too large")
        );
    }
    #[test]
    fn prepares_small_png_icon_and_rejects_invalid_data() {
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(128, 96)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let icon = prepare_icon(&png.into_inner()).unwrap();
        let dimensions = image::ImageReader::new(std::io::Cursor::new(icon_png(&icon).unwrap()))
            .with_guessed_format()
            .unwrap()
            .into_dimensions()
            .unwrap();
        assert_eq!(dimensions, (64, 48));
        assert!(prepare_icon(b"invalid").is_err());
    }
}
