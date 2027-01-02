//! Independent screen-overlay pipeline; only recognized text goes to the selected provider.
use super::{Language, Provider, Target};
use kutilities_screen_capture::{Cancellation, Captured, overlay::Handle};
use std::{path::PathBuf, sync::Arc};

pub(super) struct Config {
    pub directory: PathBuf,
    pub language: Language,
    pub target: Target,
    pub provider: Provider,
    pub api_key: String,
    pub model: String,
    pub base_url: String,
}
pub(super) fn process(
    capture: Arc<Captured>,
    config: Config,
    cancel: Arc<Cancellation>,
) -> Result<Option<Arc<Handle>>, String> {
    if cancel.cancelled() {
        return Ok(None);
    }
    let blocks = kutilities_ocr::paddle::recognize_with_models(
        capture.png.clone(),
        config.language.key(),
        &config.directory,
    )?;
    if cancel.cancelled() {
        return Ok(None);
    }
    if blocks.is_empty() {
        return Err("No text was found in the selected area".into());
    }
    let texts = blocks.iter().map(|b| b.text.clone()).collect();
    let translations = if let Some(provider) = config.provider.service() {
        kutilities_ai_assistant::ocr_translation::translate(
            kutilities_ai_assistant::ocr_translation::TranslationRequest {
                provider,
                api_key: config.api_key,
                model: config.model,
                base_url: config.base_url,
                target: config.target.code().into(),
                texts,
            },
        )?
    } else {
        kutilities_ocr::translation::google_translate(texts, config.target.code())?
    };
    if cancel.cancelled() {
        return Ok(None);
    }
    let rendered = kutilities_ocr::render::render(&capture.png, &blocks, &translations)?;
    if cancel.cancelled() {
        return Ok(None);
    }
    let handle = kutilities_screen_capture::overlay::start(
        capture.rect,
        rendered.overlay_png,
        Arc::clone(&cancel),
    )?;
    if cancel.cancelled() {
        handle.stop();
        return Ok(None);
    }
    Ok(Some(handle))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_prevents_model_loading_and_network() {
        let token = Arc::new(Cancellation::default());
        token.cancel();
        let capture = Arc::new(Captured {
            rect: kutilities_screen_capture::Rect {
                x: 0,
                y: 0,
                width: 10,
                height: 10,
            },
            png: vec![1],
        });
        let config = Config {
            directory: PathBuf::new(),
            language: Language::Multi,
            target: Target::Thai,
            provider: Provider::Google,
            api_key: String::new(),
            model: String::new(),
            base_url: String::new(),
        };
        assert!(process(capture, config, token).unwrap().is_none());
    }
}
