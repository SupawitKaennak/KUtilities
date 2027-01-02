//! Translation of recognized text; images are not sent.
pub fn google_translate(texts: Vec<String>, target: &str) -> Result<Vec<String>, String> {
    if !["th", "en", "ja", "zh-CN", "ko", "fr", "de", "es"].contains(&target) {
        return Err("Unsupported target language".into());
    }
    if texts.is_empty()
        || texts.len() > 200
        || texts.iter().any(|s| s.contains('\n') || s.contains('\r'))
    {
        return Err("Invalid text blocks".into());
    }
    let joined = texts.join("\n");
    if joined.len() > 10000 {
        return Err("Text is too long to translate at once; crop a smaller area".into());
    }
    let encoded: String = joined
        .as_bytes()
        .iter()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(b) {
                (*b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={target}&dt=t&q={encoded}"
    );
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .get(url)
        .send()
        .map_err(|e| format!("Google Translate connection failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Google Translate returned HTTP {}. Try again later or enter translations manually.",
            response.status().as_u16()
        ));
    }
    use std::io::Read;
    let mut body = String::new();
    response
        .take(1024 * 1024)
        .read_to_string(&mut body)
        .map_err(|e| e.to_string())?;
    let value: serde_json::Value =
        serde_json::from_str(&body).map_err(|_| "Unexpected Google Translate response")?;
    let parts = value
        .get(0)
        .and_then(|v| v.as_array())
        .ok_or("Unexpected Google Translate response")?;
    let translated: String = parts
        .iter()
        .filter_map(|part| part.get(0).and_then(|v| v.as_str()))
        .collect();
    let lines: Vec<String> = translated
        .split('\n')
        .map(|s| s.trim().to_owned())
        .collect();
    if lines.len() != texts.len() {
        return Err("Google Translate changed the number of text lines. Enter translations manually to keep their positions.") .map_err(String::from);
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_language_and_multiline_blocks_without_network() {
        assert!(google_translate(vec!["hello".into()], "xx").is_err());
        assert!(google_translate(vec!["hello\nworld".into()], "th").is_err());
    }
    #[test]
    #[ignore = "requires access to Google Translate"]
    fn translates_a_synthetic_sample() {
        let result = google_translate(vec!["Hello world".into()], "th").unwrap();
        assert_eq!(result.len(), 1);
        assert!(!result[0].trim().is_empty());
    }
}
