//! PaddleOCR image input and optional Google translation.
use crate::ui;
use iced::{
    Element, Length, Task,
    widget::{button, checkbox, column, image, pick_list, row, scrollable, text, text_input},
};
use kutilities_ocr::paddle::TextBlock;
use std::{
    fmt,
    path::{Path, PathBuf},
    sync::Arc,
};
const MAX_IMAGE: u64 = 24 * 1024 * 1024;
mod overlay;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureMode {
    Image,
    Overlay,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Google,
    Openai,
    Gemini,
    Groq,
    Openrouter,
    Custom,
    Ollama,
}
impl Provider {
    const ALL: [Self; 7] = [
        Self::Google,
        Self::Openai,
        Self::Gemini,
        Self::Groq,
        Self::Openrouter,
        Self::Custom,
        Self::Ollama,
    ];
    fn service(self) -> Option<kutilities_ai_assistant::ocr_translation::Provider> {
        use kutilities_ai_assistant::ocr_translation::Provider as P;
        match self {
            Self::Google => None,
            Self::Openai => Some(P::Openai),
            Self::Gemini => Some(P::Gemini),
            Self::Groq => Some(P::Groq),
            Self::Openrouter => Some(P::Openrouter),
            Self::Custom => Some(P::Custom),
            Self::Ollama => Some(P::Ollama),
        }
    }
    fn credential(self) -> Option<&'static str> {
        match self {
            Self::Openai => Some("ocr_openai"),
            Self::Gemini => Some("ocr_gemini"),
            Self::Groq => Some("ocr_groq"),
            Self::Openrouter => Some("ocr_openrouter"),
            Self::Custom => Some("ocr_custom"),
            _ => None,
        }
    }
}
impl fmt::Display for Provider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Google => "Google Translate",
            Self::Openai => "OpenAI",
            Self::Gemini => "Gemini",
            Self::Groq => "Groq",
            Self::Openrouter => "OpenRouter",
            Self::Custom => "Compatible API",
            Self::Ollama => "Ollama (local)",
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Multi,
    Thai,
}
impl Language {
    const ALL: [Self; 2] = [Self::Multi, Self::Thai];
    fn key(self) -> &'static str {
        match self {
            Self::Multi => "multi",
            Self::Thai => "thai",
        }
    }
}
impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Multi => "English / multilingual",
            Self::Thai => "Thai",
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Thai,
    English,
    Japanese,
    Chinese,
    Korean,
    French,
    German,
    Spanish,
}
impl Target {
    const ALL: [Self; 8] = [
        Self::Thai,
        Self::English,
        Self::Japanese,
        Self::Chinese,
        Self::Korean,
        Self::French,
        Self::German,
        Self::Spanish,
    ];
    fn code(self) -> &'static str {
        match self {
            Self::Thai => "th",
            Self::English => "en",
            Self::Japanese => "ja",
            Self::Chinese => "zh-CN",
            Self::Korean => "ko",
            Self::French => "fr",
            Self::German => "de",
            Self::Spanish => "es",
        }
    }
}
impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Thai => "ไทย",
            Self::English => "English",
            Self::Japanese => "日本語",
            Self::Chinese => "中文",
            Self::Korean => "한국어",
            Self::French => "Français",
            Self::German => "Deutsch",
            Self::Spanish => "Español",
        })
    }
}
#[derive(Clone)]
pub enum Message {
    ChooseModel,
    DownloadModels,
    DownloadTick,
    CancelDownload,
    DownloadFinished(Result<(), String>),
    ModelChosen(Result<Option<String>, String>),
    ChooseImage,
    ImagePath(Result<Option<String>, String>),
    Paste,
    CaptureScreen,
    CaptureOverlay,
    CaptureOverlayFromWheel,
    RetryOverlay,
    CancelCapture,
    StopOverlay,
    OverlayTick,
    ChooseSdxlFolder,
    SdxlFolderChosen(Result<Option<String>, String>),
    PythonChecked(bool),
    StartSdxlInstall(kutilities_ocr::sdxl::Install),
    StopSdxlInstall,
    SdxlInstallTick,
    SdxlInstallFinished(kutilities_ocr::sdxl::Install, Result<(), String>),
    StartInpaint,
    StopInpaint,
    InpaintReady(Result<Option<Arc<Vec<u8>>>, String>),
    OverlayReady(
        u64,
        Result<Option<Arc<kutilities_screen_capture::overlay::Handle>>, String>,
    ),
    ImageLoaded(Result<Arc<Vec<u8>>, String>),
    Language(Language),
    Target(Target),
    AutoTranslate(bool),
    Recognize,
    Recognized(Result<Vec<TextBlock>, String>),
    Translate,
    Translated(Result<Vec<String>, String>),
    EditTranslation(usize, String),
    RenderImage,
    ImageRendered(Result<Arc<Vec<u8>>, String>),
    ShowOriginal(bool),
    SaveImage,
    ImageSaved(Result<Option<String>, String>),
    Provider(Provider),
    ApiKey(String),
    ApiKeyLoaded(Provider, Result<Option<String>, String>),
    SaveApiKey,
    ApiKeySaved(Result<(), String>),
    BaseUrl(String),
    Model(String),
    LoadModels,
    ModelsLoaded(Provider, Result<Vec<String>, String>),
    SettingsTab(bool),
}
impl fmt::Debug for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OcrMessage([REDACTED])")
    }
}
pub struct State {
    model_dir: String,
    language: Language,
    target: Target,
    image: Option<Arc<Vec<u8>>>,
    preview: Option<image::Handle>,
    blocks: Vec<TextBlock>,
    translations: Vec<String>,
    rendered: Option<Arc<Vec<u8>>>,
    rendered_preview: Option<image::Handle>,
    show_original: bool,
    auto_translate: bool,
    provider: Provider,
    api_key: String,
    base_url: String,
    model: String,
    models: Vec<String>,
    config_busy: bool,
    settings_tab: bool,
    pub busy: bool,
    pub downloading: bool,
    download: Option<Arc<kutilities_ocr::models::Progress>>,
    capture: Option<Arc<kutilities_screen_capture::Cancellation>>,
    capture_generation: u64,
    capture_started: bool,
    capture_mode: CaptureMode,
    overlay_job: Option<(u64, Arc<kutilities_screen_capture::Cancellation>)>,
    overlay_view: Option<Arc<kutilities_screen_capture::overlay::Handle>>,
    closing_overlay: Option<Arc<kutilities_screen_capture::overlay::Handle>>,
    retry_pending: bool,
    sdxl_dir: String,
    sdxl_job: Option<Arc<kutilities_ocr::sdxl::Job>>,
    sdxl_install: Option<(
        kutilities_ocr::sdxl::Install,
        Arc<kutilities_ocr::sdxl::Job>,
        Arc<kutilities_ocr::sdxl::InstallProgress>,
    )>,
    sdxl_progress: String,
    python_available: Option<bool>,
    python_checking: bool,
    status: String,
}
impl Default for State {
    fn default() -> Self {
        let models = std::env::var_os("KUTILITIES_OCR_MODEL_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.join("models").join("paddleocr-v5")))
            })
            .unwrap_or_default();
        Self {
            model_dir: models.to_string_lossy().into_owned(),
            language: Language::Multi,
            target: Target::Thai,
            image: None,
            preview: None,
            blocks: vec![],
            translations: vec![],
            rendered: None,
            rendered_preview: None,
            show_original: false,
            auto_translate: true,
            provider: Provider::Google,
            api_key: String::new(),
            base_url: String::new(),
            model: String::new(),
            models: vec![],
            config_busy: false,
            settings_tab: false,
            busy: false,
            downloading: false,
            download: None,
            capture: None,
            capture_generation: 0,
            capture_started: false,
            capture_mode: CaptureMode::Image,
            overlay_job: None,
            overlay_view: None,
            closing_overlay: None,
            retry_pending: false,
            sdxl_dir: std::env::var_os("KUTILITIES_SDXL_DIR")
                .map(PathBuf::from)
                .or_else(|| {
                    std::env::current_exe()
                        .ok()
                        .and_then(|p| p.parent().map(|d| d.join("models").join("sdxl-inpaint")))
                })
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            sdxl_job: None,
            sdxl_install: None,
            sdxl_progress: String::new(),
            python_available: None,
            python_checking: false,
            status: String::new(),
        }
    }
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(token) = &self.capture {
            token.cancel();
        }
        if let Some((_, token)) = &self.overlay_job {
            token.cancel();
        }
        if let Some(overlay) = &self.overlay_view {
            overlay.stop();
        }
        if let Some(overlay) = &self.closing_overlay {
            overlay.stop();
        }
        if let Some(job) = &self.sdxl_job {
            job.stop();
        }
        if let Some((_, job, _)) = &self.sdxl_install {
            job.stop();
        }
    }
}
#[cfg(windows)]
fn choose_folder() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Choose PaddleOCR model folder")
        .pick_folder()
        .map(|p| p.to_string_lossy().into_owned())
}
#[cfg(windows)]
fn choose_sdxl_folder() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Choose installed SDXL folder (contains runtime and model)")
        .pick_folder()
        .map(|p| p.to_string_lossy().into_owned())
}
#[cfg(not(windows))]
fn choose_sdxl_folder() -> Option<String> {
    None
}
#[cfg(not(windows))]
fn choose_folder() -> Option<String> {
    None
}
#[cfg(windows)]
fn choose_image() -> Option<String> {
    rfd::FileDialog::new()
        .add_filter(
            "Images",
            &["png", "jpg", "jpeg", "bmp", "webp", "tif", "tiff"],
        )
        .pick_file()
        .map(|p| p.to_string_lossy().into_owned())
}
#[cfg(not(windows))]
fn choose_image() -> Option<String> {
    None
}
fn read_image(path: &Path) -> Result<Arc<Vec<u8>>, String> {
    let metadata = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_IMAGE {
        return Err("Select an image of at most 24 MB".into());
    }
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    if data.is_empty() || data.len() as u64 > MAX_IMAGE {
        return Err("Image is empty or exceeds 24 MB".into());
    }
    Ok(Arc::new(data))
}
#[cfg(windows)]
fn save_image_dialog(bytes: &[u8]) -> Result<Option<String>, String> {
    let Some(path) = rfd::FileDialog::new()
        .set_title("Save translated image")
        .add_filter("PNG image", &["png"])
        .set_file_name("translated.png")
        .save_file()
    else {
        return Ok(None);
    };
    save_image_new(&path, bytes)?;
    Ok(Some(path.to_string_lossy().into_owned()))
}
#[cfg(not(windows))]
fn save_image_dialog(_: &[u8]) -> Result<Option<String>, String> {
    Err("Saving images is currently supported on Windows".into())
}
fn save_image_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            format!("Unable to create image (existing files are not overwritten): {error}")
        })?;
    file.write_all(bytes)
        .map_err(|error| format!("Unable to write image: {error}"))
}
impl State {
    pub fn sdxl_installing(&self) -> bool {
        self.sdxl_install.is_some()
    }
    pub fn sdxl_install_stoppable(&self) -> bool {
        self.sdxl_install
            .as_ref()
            .is_some_and(|(_, job, _)| !job.cancelled())
    }
    pub fn inpaint_active(&self) -> bool {
        self.sdxl_job.is_some()
    }
    pub fn inpaint_stoppable(&self) -> bool {
        self.sdxl_job.as_ref().is_some_and(|job| !job.cancelled())
    }
    pub fn capturing(&self) -> bool {
        self.capture.is_some()
    }
    pub fn overlay_active(&self) -> bool {
        self.overlay_job.is_some()
            || self.overlay_view.is_some()
            || self.closing_overlay.is_some()
            || self.retry_pending
    }
    pub fn overlay_stoppable(&self) -> bool {
        self.overlay_job
            .as_ref()
            .is_some_and(|(_, token)| !token.cancelled())
            || self.overlay_view.is_some()
            || self.retry_pending
    }
    pub fn take_overlay_retry(&mut self) -> bool {
        if self.retry_pending && !self.busy && !self.downloading && !self.config_busy {
            self.retry_pending = false;
            true
        } else {
            false
        }
    }
    pub fn begin_capture(&mut self) -> Option<(u64, Arc<kutilities_screen_capture::Cancellation>)> {
        self.begin_capture_mode(CaptureMode::Image)
    }
    pub fn begin_overlay_capture(
        &mut self,
    ) -> Option<(u64, Arc<kutilities_screen_capture::Cancellation>)> {
        self.begin_capture_mode(CaptureMode::Overlay)
    }
    fn begin_capture_mode(
        &mut self,
        mode: CaptureMode,
    ) -> Option<(u64, Arc<kutilities_screen_capture::Cancellation>)> {
        if self.busy || self.downloading || self.config_busy {
            return None;
        }
        self.retry_pending = false;
        if let Some(old) = self.overlay_view.take() {
            old.stop();
            self.closing_overlay = Some(old);
        }
        self.busy = true;
        self.capture_generation = self.capture_generation.wrapping_add(1);
        let token = Arc::new(kutilities_screen_capture::Cancellation::default());
        self.capture = Some(Arc::clone(&token));
        self.capture_started = false;
        self.capture_mode = mode;
        self.status = "Drag to select a screen area · Esc or right click to cancel".into();
        Some((self.capture_generation, token))
    }
    pub fn capture_token(
        &self,
        generation: u64,
    ) -> Option<Arc<kutilities_screen_capture::Cancellation>> {
        (generation == self.capture_generation)
            .then(|| self.capture.clone())
            .flatten()
    }
    pub fn start_capture_worker(
        &mut self,
        generation: u64,
    ) -> Option<(
        Arc<kutilities_screen_capture::Cancellation>,
        Option<Arc<kutilities_screen_capture::overlay::Handle>>,
    )> {
        let token = self.capture_token(generation)?;
        self.capture_started = true;
        Some((token, self.closing_overlay.take()))
    }
    pub fn cancel_unstarted_capture(&mut self) {
        if !self.capture_started {
            if let Some(token) = self.capture.take() {
                token.cancel();
                self.busy = false;
                self.status = "Screen capture cancelled".into();
            }
        }
    }
    pub fn capture_error(&mut self, error: String) {
        self.status = error;
    }
    pub fn finish_capture(
        &mut self,
        generation: u64,
        result: Result<Option<Arc<kutilities_screen_capture::Captured>>, String>,
    ) -> Task<Message> {
        let Some(token) = self.capture_token(generation) else {
            return Task::none();
        };
        let result = if token.cancelled() { Ok(None) } else { result };
        self.capture = None;
        self.capture_started = false;
        self.busy = false;
        match result {
            Ok(Some(captured)) if self.capture_mode == CaptureMode::Overlay => {
                self.busy = true;
                self.overlay_job = Some((generation, Arc::clone(&token)));
                self.status = "Reading and translating the selected screen area…".into();
                let config = overlay::Config {
                    directory: PathBuf::from(&self.model_dir),
                    language: self.language,
                    target: self.target,
                    provider: self.provider,
                    api_key: self.api_key.clone(),
                    model: self.model.clone(),
                    base_url: self.base_url.clone(),
                };
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            overlay::process(captured, config, token)
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    move |result| Message::OverlayReady(generation, result),
                )
            }
            Ok(Some(captured)) => {
                self.update(Message::ImageLoaded(Ok(Arc::new(captured.png.clone()))))
            }
            Ok(None) => {
                self.status = "Screen capture cancelled".into();
                Task::none()
            }
            Err(error) => {
                self.status = error;
                Task::none()
            }
        }
    }
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::StartSdxlInstall(operation)
                if !self.busy && !self.downloading && !self.config_busy =>
            {
                let job = Arc::new(kutilities_ocr::sdxl::Job::default());
                let progress = Arc::new(kutilities_ocr::sdxl::InstallProgress::default());
                self.sdxl_install = Some((operation, Arc::clone(&job), Arc::clone(&progress)));
                self.busy = true;
                self.sdxl_progress = "Starting…".into();
                self.status = match operation {
                    kutilities_ocr::sdxl::Install::Python => "Installing Python…",
                    kutilities_ocr::sdxl::Install::Runtime => "Installing SDXL runtime…",
                    kutilities_ocr::sdxl::Install::Model => "Downloading SDXL model…",
                }
                .into();
                let root = PathBuf::from(&self.sdxl_dir);
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            kutilities_ocr::sdxl::install(&root, operation, job, progress)
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    move |result| Message::SdxlInstallFinished(operation, result),
                );
            }
            Message::StopSdxlInstall => {
                if let Some((_, job, _)) = &self.sdxl_install {
                    job.stop();
                    self.status = "Stopping SDXL setup…".into();
                }
            }
            Message::SdxlInstallTick => {
                if let Some((operation, _, progress)) = &self.sdxl_install {
                    use std::sync::atomic::Ordering;
                    let stage = progress.stage.lock().map(|s| s.clone()).unwrap_or_default();
                    let (current, total) = if *operation == kutilities_ocr::sdxl::Install::Model {
                        kutilities_ocr::sdxl::model_progress(Path::new(&self.sdxl_dir))
                    } else {
                        (
                            progress.downloaded.load(Ordering::Acquire),
                            progress.total.load(Ordering::Acquire),
                        )
                    };
                    self.sdxl_progress = if total > 0 {
                        format!(
                            "{} · {:.1} / {:.1} MiB",
                            stage,
                            current as f64 / 1048576.0,
                            total as f64 / 1048576.0
                        )
                    } else if stage.is_empty() {
                        "Working…".into()
                    } else {
                        stage
                    };
                }
            }
            Message::SdxlInstallFinished(operation, result) => {
                let Some((active, job, _)) = &self.sdxl_install else {
                    return Task::none();
                };
                if *active != operation {
                    return Task::none();
                }
                let cancelled = job.cancelled();
                self.sdxl_install = None;
                self.busy = false;
                self.sdxl_progress.clear();
                if operation == kutilities_ocr::sdxl::Install::Python
                    && !cancelled
                    && result.is_ok()
                {
                    self.python_available = Some(true);
                }
                self.status = if cancelled {
                    "SDXL setup stopped".into()
                } else {
                    match result {
                        Ok(()) => "SDXL setup completed".into(),
                        Err(error) => error,
                    }
                };
            }
            Message::ChooseSdxlFolder if !self.busy && !self.downloading && !self.config_busy => {
                self.config_busy = true;
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(|| Ok(choose_sdxl_folder()))
                            .await
                            .map_err(|e| e.to_string())?
                    },
                    Message::SdxlFolderChosen,
                );
            }
            Message::SdxlFolderChosen(result) => {
                self.config_busy = false;
                match result {
                    Ok(Some(path)) => {
                        self.sdxl_dir = path;
                        let ready = kutilities_ocr::sdxl::availability(Path::new(&self.sdxl_dir));
                        self.status = if ready.runtime && ready.model {
                            "SDXL runtime and model found"
                        } else {
                            "SDXL runtime or model is missing in this folder"
                        }
                        .into();
                    }
                    Ok(None) => {}
                    Err(error) => self.status = error,
                }
            }
            Message::StartInpaint if !self.busy && !self.downloading && !self.config_busy => {
                if let Some(source) = self.image.clone() {
                    let ready = kutilities_ocr::sdxl::availability(Path::new(&self.sdxl_dir));
                    if !ready.runtime || !ready.model {
                        self.status =
                            "Choose an installed SDXL runtime and model folder first".into();
                        return Task::none();
                    }
                    if self.blocks.len() != self.translations.len()
                        || !self.translations.iter().any(|text| !text.trim().is_empty())
                    {
                        self.status = "Translate at least one text region first".into();
                        return Task::none();
                    }
                    let job = Arc::new(kutilities_ocr::sdxl::Job::default());
                    self.sdxl_job = Some(Arc::clone(&job));
                    self.busy = true;
                    self.status =
                        "Removing text with local SDXL; this can take several minutes…".into();
                    let directory = PathBuf::from(&self.sdxl_dir);
                    let blocks = self.blocks.clone();
                    let translations = self.translations.clone();
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                let mask = kutilities_ocr::inpaint_mask::create(
                                    &source,
                                    &blocks,
                                    &translations,
                                )?;
                                let cleaned = kutilities_ocr::sdxl::inpaint(
                                    &directory,
                                    &source,
                                    &mask,
                                    Arc::clone(&job),
                                )?;
                                let Some(cleaned) = cleaned else {
                                    return Ok(None);
                                };
                                if job.cancelled() {
                                    return Ok(None);
                                }
                                let rendered = kutilities_ocr::render::render_on_inpainted(
                                    &source,
                                    &cleaned,
                                    &blocks,
                                    &translations,
                                )?;
                                if job.cancelled() {
                                    return Ok(None);
                                }
                                Ok(Some(Arc::new(rendered.image_png)))
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        Message::InpaintReady,
                    );
                }
            }
            Message::StopInpaint => {
                if let Some(job) = &self.sdxl_job {
                    job.stop();
                    self.status = "Stopping SDXL…".into();
                }
            }
            Message::InpaintReady(result) => {
                let Some(job) = self.sdxl_job.take() else {
                    return Task::none();
                };
                self.busy = false;
                match result {
                    _ if job.cancelled() => self.status = "SDXL stopped".into(),
                    Ok(Some(png)) => {
                        self.rendered_preview =
                            Some(image::Handle::from_bytes(png.as_ref().clone()));
                        self.rendered = Some(png);
                        self.show_original = false;
                        self.status = "SDXL inpainting complete".into();
                    }
                    Ok(None) => self.status = "SDXL stopped".into(),
                    Err(error) => self.status = error,
                }
            }
            Message::StopOverlay => {
                if self.retry_pending {
                    self.retry_pending = false;
                    self.status = "Overlay retry cancelled".into();
                }
                if let Some((_, token)) = &self.overlay_job {
                    token.cancel();
                    self.status = "Stopping after the current OCR or translation step…".into();
                }
                if let Some(overlay) = self.overlay_view.take() {
                    overlay.stop();
                    self.closing_overlay = Some(overlay);
                    self.status = "Closing translation overlay…".into();
                }
            }
            Message::OverlayReady(generation, result) => {
                let Some((active, token)) = &self.overlay_job else {
                    if let Ok(Some(overlay)) = result {
                        overlay.stop();
                    }
                    return Task::none();
                };
                if *active != generation {
                    if let Ok(Some(overlay)) = result {
                        overlay.stop();
                    }
                    return Task::none();
                }
                let cancelled = token.cancelled();
                self.overlay_job = None;
                self.busy = false;
                match result {
                    Ok(Some(overlay)) if !cancelled => {
                        self.overlay_view = Some(overlay);
                        self.status = "Translation overlay is visible".into();
                    }
                    Ok(Some(overlay)) => {
                        overlay.stop();
                        self.closing_overlay = Some(overlay);
                        self.status = "Overlay cancelled".into();
                    }
                    Ok(None) => self.status = "Overlay cancelled".into(),
                    Err(_) if cancelled => self.status = "Overlay cancelled".into(),
                    Err(error) => self.status = error,
                }
            }
            Message::OverlayTick => {
                if let Some(overlay) = self.overlay_view.as_ref() {
                    if let Some(event) = overlay.poll() {
                        let old = self.overlay_view.take().unwrap();
                        old.stop();
                        self.closing_overlay = Some(old);
                        match event {
                            kutilities_screen_capture::overlay::Event::Retry => {
                                self.retry_pending = true;
                                self.status = "Preparing to select another area…".into();
                            }
                            kutilities_screen_capture::overlay::Event::Close => {
                                self.status = "Translation overlay closed".into()
                            }
                        }
                    } else if !overlay.alive() {
                        self.overlay_view = None;
                        self.status = "Translation overlay closed".into();
                    }
                }
                if self
                    .closing_overlay
                    .as_ref()
                    .is_some_and(|overlay| !overlay.alive())
                {
                    self.closing_overlay = None;
                    if !self.retry_pending
                        && self.overlay_job.is_none()
                        && self.status == "Closing translation overlay…"
                    {
                        self.status = "Translation overlay closed".into();
                    }
                }
                if self.retry_pending && !self.busy && !self.downloading && !self.config_busy {
                    return Task::done(Message::RetryOverlay);
                }
            }
            Message::CancelCapture => {
                if let Some(token) = &self.capture {
                    token.cancel();
                    self.status = "Cancelling screen selection…".into();
                }
            }
            Message::SettingsTab(value) => {
                self.settings_tab = value;
                if value && !self.python_checking {
                    self.python_checking = true;
                    return Task::perform(
                        async {
                            tokio::task::spawn_blocking(kutilities_ocr::sdxl::python_available)
                                .await
                                .unwrap_or(false)
                        },
                        Message::PythonChecked,
                    );
                }
            }
            Message::PythonChecked(available) => {
                self.python_checking = false;
                self.python_available = Some(available);
            }
            Message::DownloadModels if !self.busy && !self.downloading => {
                self.downloading = true;
                self.status = "Starting model download…".into();
                let progress = Arc::new(kutilities_ocr::models::Progress::default());
                self.download = Some(Arc::clone(&progress));
                let dir = PathBuf::from(&self.model_dir);
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            kutilities_ocr::models::download(&dir, &progress)
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::DownloadFinished,
                );
            }
            Message::DownloadTick if self.downloading => {
                if let Some(progress) = &self.download {
                    let current = progress
                        .downloaded
                        .load(std::sync::atomic::Ordering::Relaxed);
                    let name = progress.file.lock().map(|s| s.clone()).unwrap_or_default();
                    self.status = if progress
                        .cancelled
                        .load(std::sync::atomic::Ordering::Acquire)
                    {
                        "Stopping model download…".into()
                    } else {
                        format!(
                            "Downloading {name}: {:.1} / {:.1} MB",
                            current as f64 / 1_000_000.0,
                            kutilities_ocr::models::Progress::total() as f64 / 1_000_000.0
                        )
                    };
                }
            }
            Message::CancelDownload if self.downloading => {
                if let Some(progress) = &self.download {
                    progress.cancel();
                }
                self.status = "Stopping model download…".into();
            }
            Message::DownloadFinished(result) => {
                self.downloading = false;
                self.download = None;
                self.status = match result {
                    Ok(()) => "PaddleOCR models installed and verified".into(),
                    Err(error) => error,
                };
            }
            Message::ChooseModel if !self.busy && !self.downloading => {
                self.busy = true;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(choose_folder)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::ModelChosen,
                );
            }
            Message::ModelChosen(result) => {
                self.busy = false;
                match result {
                    Ok(Some(path)) => {
                        self.model_dir = path;
                        self.status = "Model folder selected".into()
                    }
                    Ok(None) => {}
                    Err(e) => self.status = e,
                }
            }
            Message::ChooseImage if !self.busy && !self.downloading => {
                self.busy = true;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(choose_image)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::ImagePath,
                );
            }
            Message::ImagePath(result) => match result {
                Ok(Some(path)) => {
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || read_image(Path::new(&path)))
                                .await
                                .map_err(|e| e.to_string())?
                        },
                        Message::ImageLoaded,
                    );
                }
                Ok(None) => self.busy = false,
                Err(e) => {
                    self.busy = false;
                    self.status = e
                }
            },
            Message::Paste if !self.busy && !self.downloading => {
                self.busy = true;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(|| {
                            kutilities_clipboard::read_image_png().and_then(|v| {
                                if v.len() as u64 <= MAX_IMAGE {
                                    Ok(Arc::new(v))
                                } else {
                                    Err("Clipboard image exceeds 24 MB".into())
                                }
                            })
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::ImageLoaded,
                );
            }
            Message::ImageLoaded(result) => {
                self.busy = false;
                match result {
                    Ok(bytes) => {
                        self.preview = Some(image::Handle::from_bytes(bytes.as_ref().clone()));
                        self.image = Some(bytes);
                        self.blocks.clear();
                        self.translations.clear();
                        self.rendered = None;
                        self.rendered_preview = None;
                        self.show_original = false;
                        return self.update(Message::Recognize);
                    }
                    Err(e) => self.status = e,
                }
            }
            Message::Language(value) if !self.busy && !self.downloading => self.language = value,
            Message::Target(value) if !self.busy && !self.downloading => self.target = value,
            Message::AutoTranslate(value) if !self.busy && !self.downloading => {
                self.auto_translate = value
            }
            Message::Provider(provider) if !self.busy && !self.config_busy => {
                self.provider = provider;
                self.api_key.clear();
                self.models.clear();
                self.model.clear();
                if let Some(credential) = provider.credential() {
                    self.config_busy = true;
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                kutilities_ai_assistant::credentials::ai_key_load(credential.into())
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        move |value| Message::ApiKeyLoaded(provider, value),
                    );
                }
                if provider == Provider::Ollama {
                    return self.update(Message::LoadModels);
                }
            }
            Message::ApiKey(value) if !self.config_busy => self.api_key = value,
            Message::ApiKeyLoaded(provider, result) if provider == self.provider => {
                self.config_busy = false;
                match result {
                    Ok(Some(key)) => {
                        self.api_key = key;
                        if provider != Provider::Custom {
                            return self.update(Message::LoadModels);
                        }
                    }
                    Ok(None) => {}
                    Err(e) => self.status = e,
                }
            }
            Message::SaveApiKey if !self.config_busy => {
                if let Some(credential) = self.provider.credential() {
                    self.config_busy = true;
                    let key = self.api_key.clone();
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                kutilities_ai_assistant::credentials::ai_key_save(
                                    credential.into(),
                                    key,
                                )
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        Message::ApiKeySaved,
                    );
                }
            }
            Message::ApiKeySaved(result) => {
                self.config_busy = false;
                match result {
                    Ok(()) => {
                        self.status = "API key saved".into();
                        return self.update(Message::LoadModels);
                    }
                    Err(e) => self.status = e,
                }
            }
            Message::BaseUrl(value) if !self.config_busy => self.base_url = value,
            Message::Model(value) if !self.config_busy => self.model = value,
            Message::LoadModels if !self.config_busy && !self.busy => {
                if let Some(provider) = self.provider.service() {
                    self.config_busy = true;
                    self.status = "Loading models…".into();
                    let current = self.provider;
                    let key = self.api_key.clone();
                    let base = self.base_url.clone();
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                kutilities_ai_assistant::ocr_translation::list_models(
                                    provider, key, base,
                                )
                                .map(|items| items.into_iter().map(|item| item.id).collect())
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        move |result| Message::ModelsLoaded(current, result),
                    );
                }
            }
            Message::ModelsLoaded(provider, result) if provider == self.provider => {
                self.config_busy = false;
                match result {
                    Ok(models) => {
                        self.status = format!("{} models available", models.len());
                        self.models = models;
                        if !self.models.contains(&self.model) {
                            self.model = self.models.first().cloned().unwrap_or_default();
                        }
                    }
                    Err(e) => self.status = e,
                }
            }
            Message::Recognize if !self.busy && !self.downloading => {
                if let Some(data) = &self.image {
                    self.busy = true;
                    self.blocks.clear();
                    self.translations.clear();
                    self.rendered = None;
                    self.rendered_preview = None;
                    self.status = "Reading image with PaddleOCR…".into();
                    let data = Arc::clone(data);
                    let language = self.language.key();
                    let dir = PathBuf::from(&self.model_dir);
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                kutilities_ocr::paddle::recognize_with_models(
                                    data.as_ref().clone(),
                                    language,
                                    &dir,
                                )
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        Message::Recognized,
                    );
                }
            }
            Message::Recognized(result) => {
                self.busy = false;
                match result {
                    Ok(blocks) => {
                        self.status = format!("{} text blocks detected", blocks.len());
                        self.blocks = blocks;
                        self.translations = vec![String::new(); self.blocks.len()];
                        if self.auto_translate && !self.blocks.is_empty() {
                            return self.update(Message::Translate);
                        }
                    }
                    Err(e) => self.status = e,
                }
            }
            Message::Translate
                if !self.busy
                    && !self.downloading
                    && !self.config_busy
                    && !self.blocks.is_empty() =>
            {
                self.busy = true;
                self.status = format!("Translating with {}…", self.provider);
                let texts = self.blocks.iter().map(|b| b.text.clone()).collect();
                let target = self.target.code();
                let provider = self.provider;
                let model = self.model.clone();
                let api_key = self.api_key.clone();
                let base_url = self.base_url.clone();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            if let Some(provider) = provider.service() {
                                kutilities_ai_assistant::ocr_translation::translate(
                                    kutilities_ai_assistant::ocr_translation::TranslationRequest {
                                        provider,
                                        api_key,
                                        model,
                                        base_url,
                                        target: target.into(),
                                        texts,
                                    },
                                )
                            } else {
                                kutilities_ocr::translation::google_translate(texts, target)
                            }
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::Translated,
                );
            }
            Message::Translated(result) => {
                self.busy = false;
                match result {
                    Ok(translations) => {
                        if translations.len() != self.blocks.len() {
                            self.status = "Translation count does not match OCR results".into();
                        } else {
                            self.translations = translations;
                            return self.update(Message::RenderImage);
                        }
                    }
                    Err(e) => self.status = e,
                }
            }
            Message::EditTranslation(index, value) if !self.busy && !self.downloading => {
                if let Some(text) = self.translations.get_mut(index) {
                    *text = value;
                    self.rendered = None;
                    self.rendered_preview = None;
                    self.status =
                        "Translation changed. Select Render translation to update the image."
                            .into();
                }
            }
            Message::RenderImage if !self.busy && !self.downloading && !self.blocks.is_empty() => {
                if let Some(source) = self.image.clone() {
                    self.busy = true;
                    self.rendered = None;
                    self.rendered_preview = None;
                    self.status = "Rendering translated image…".into();
                    let blocks = self.blocks.clone();
                    let translations = self.translations.clone();
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                kutilities_ocr::render::render(
                                    source.as_ref(),
                                    &blocks,
                                    &translations,
                                )
                                .map(|result| Arc::new(result.image_png))
                            })
                            .await
                            .map_err(|error| error.to_string())?
                        },
                        Message::ImageRendered,
                    );
                }
            }
            Message::ImageRendered(result) => {
                self.busy = false;
                match result {
                    Ok(png) => {
                        self.rendered_preview =
                            Some(image::Handle::from_bytes(png.as_ref().clone()));
                        self.rendered = Some(png);
                        self.show_original = false;
                        self.status =
                            "Translation rendered. Background and text colors are estimates."
                                .into();
                    }
                    Err(error) => self.status = error,
                }
            }
            Message::ShowOriginal(value) => self.show_original = value,
            Message::SaveImage if !self.busy && !self.downloading => {
                if let Some(image) = self.rendered.clone() {
                    self.busy = true;
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || save_image_dialog(image.as_ref()))
                                .await
                                .map_err(|error| error.to_string())?
                        },
                        Message::ImageSaved,
                    );
                }
            }
            Message::ImageSaved(result) => {
                self.busy = false;
                match result {
                    Ok(Some(_)) => self.status = "Translated image saved".into(),
                    Ok(None) => self.status = "Save cancelled".into(),
                    Err(error) => self.status = error,
                }
            }
            _ => {}
        }
        Task::none()
    }
}
pub fn view(state: &State) -> Element<'_, Message> {
    let enabled = !state.busy && !state.downloading && !state.config_busy;
    let download = if state.downloading {
        button("Stop download")
            .style(ui::control)
            .padding(8)
            .on_press(Message::CancelDownload)
    } else {
        let button = button("Download models").style(ui::control).padding(8);
        if enabled {
            button.on_press(Message::DownloadModels)
        } else {
            button
        }
    };
    let model = button("Choose model folder").style(ui::control).padding(8);
    let model = if enabled {
        model.on_press(Message::ChooseModel)
    } else {
        model
    };
    if state.settings_tab {
        let mut settings = column![
            row![button("← Image translation").style(ui::control).padding(8).on_press(Message::SettingsTab(false)),
                 text("Translation settings & models").size(17)].spacing(12),
            text("PaddleOCR · local recognition").size(14),
            row![text(format!("Models: {}", state.model_dir)).size(11).width(Length::Fill), model, download].spacing(8),
            text("PaddlePaddle · Apache-2.0 · models are downloaded from Hugging Face and verified.").size(11),
            text("Translation provider").size(14),
            pick_list(Provider::ALL.as_slice(), Some(state.provider), Message::Provider).style(crate::ui::select).menu_style(crate::ui::select_menu).padding(8),
            text("Cloud providers receive recognized text; images stay on this device. Ollama runs locally.").size(11),
        ].spacing(10);
        if state.provider != Provider::Google {
            if state.provider.credential().is_some() {
                let save = button("Save key & load models")
                    .style(ui::control)
                    .padding(8);
                settings = settings.push(
                    row![
                        text_input("API key", &state.api_key)
                            .style(crate::ui::input)
                            .secure(true)
                            .on_input(Message::ApiKey)
                            .padding(8)
                            .width(Length::Fill),
                        if enabled {
                            save.on_press(Message::SaveApiKey)
                        } else {
                            save
                        }
                    ]
                    .spacing(8),
                );
                settings = settings
                    .push(text("API keys are stored in Windows Credential Manager.").size(11));
            }
            if state.provider == Provider::Custom {
                settings = settings.push(
                    text_input(
                        "HTTPS API base URL, or http://localhost:port/v1",
                        &state.base_url,
                    )
                    .style(crate::ui::input)
                    .on_input(Message::BaseUrl)
                    .padding(8),
                );
            }
            let load = button("Load models").style(ui::control).padding(8);
            settings = settings.push(
                row![
                    text_input("Model ID", &state.model)
                        .style(crate::ui::input)
                        .on_input(Message::Model)
                        .padding(8)
                        .width(Length::Fill),
                    if enabled {
                        load.on_press(Message::LoadModels)
                    } else {
                        load
                    }
                ]
                .spacing(8),
            );
            if !state.models.is_empty() {
                settings = settings.push(
                    pick_list(
                        state.models.as_slice(),
                        Some(state.model.clone()),
                        Message::Model,
                    )
                    .style(crate::ui::select)
                    .menu_style(crate::ui::select_menu)
                    .padding(8),
                );
            }
        }
        let sdxl = kutilities_ocr::sdxl::availability(Path::new(&state.sdxl_dir));
        let choose_sdxl = button("Choose installed SDXL folder")
            .style(ui::control)
            .padding(8);
        let python_active = state
            .sdxl_install
            .as_ref()
            .is_some_and(|(op, _, _)| *op == kutilities_ocr::sdxl::Install::Python);
        let python_button = button(if python_active {
            "Installing Python…"
        } else if state.python_checking || state.python_available.is_none() {
            "Checking Python…"
        } else if state.python_available == Some(true) {
            "Python installed"
        } else {
            "Install Python"
        })
        .style(ui::control)
        .padding(8);
        let runtime_active = state
            .sdxl_install
            .as_ref()
            .is_some_and(|(op, _, _)| *op == kutilities_ocr::sdxl::Install::Runtime);
        let model_active = state
            .sdxl_install
            .as_ref()
            .is_some_and(|(op, _, _)| *op == kutilities_ocr::sdxl::Install::Model);
        let runtime_button = button(if runtime_active {
            "Installing runtime…"
        } else if sdxl.runtime {
            "Repair runtime"
        } else {
            "Install runtime"
        })
        .style(ui::control)
        .padding(8);
        let model_button = button(if model_active {
            "Downloading model…"
        } else if sdxl.model {
            "Model installed"
        } else {
            "Download model"
        })
        .style(ui::control)
        .padding(8);
        settings = settings
            .push(text("SDXL Inpainting · local").size(14))
            .push(text(format!("Runtime: {} · Model: {}", if sdxl.runtime { "ready" } else { "missing" }, if sdxl.model { "ready" } else { "missing" })).size(12))
            .push(text(format!("SDXL folder: {}", state.sdxl_dir)).size(11))
            .push(if enabled { choose_sdxl.on_press(Message::ChooseSdxlFolder) } else { choose_sdxl })
            .push(row![if enabled && !state.python_checking && state.python_available == Some(false) { python_button.on_press(Message::StartSdxlInstall(kutilities_ocr::sdxl::Install::Python)) } else { python_button }, if enabled { runtime_button.on_press(Message::StartSdxlInstall(kutilities_ocr::sdxl::Install::Runtime)) } else { runtime_button }, if enabled && sdxl.runtime && !sdxl.model { model_button.on_press(Message::StartSdxlInstall(kutilities_ocr::sdxl::Install::Model)) } else { model_button }].spacing(8))
            .push(text("Python installs via Windows Package Manager and may request Windows permission. Runtime downloads PyTorch and Diffusers; the FP16 model requires about 7 GB. NVIDIA CUDA is required for inference.").size(11))
            .push(text("Python · PSF-2.0; Windows Package Manager · MIT; Stability AI / Diffusers · CreativeML Open RAIL++-M; PyTorch · BSD-3-Clause; Diffusers · Apache-2.0").size(11));
        if state.sdxl_installing() {
            settings = settings.push(text(&state.sdxl_progress).size(12));
            if state.sdxl_install_stoppable() {
                settings = settings.push(
                    button("Stop SDXL setup")
                        .style(ui::control)
                        .padding(8)
                        .on_press(Message::StopSdxlInstall),
                );
            }
        }
        return scrollable(settings.push(text(&state.status).size(12)))
            .height(620)
            .into();
    }
    let file = button("Choose image").style(ui::control).padding(8);
    let file = if enabled {
        file.on_press(Message::ChooseImage)
    } else {
        file
    };
    let paste = button("Paste image (Ctrl+V)").style(ui::control).padding(8);
    let paste = if enabled {
        paste.on_press(Message::Paste)
    } else {
        paste
    };
    let capture = button("Select screen area").style(ui::control).padding(8);
    let capture = if enabled {
        capture.on_press(Message::CaptureScreen)
    } else {
        capture
    };
    let overlay_button = button("Translate on screen").style(ui::control).padding(8);
    let overlay_button = if enabled {
        overlay_button.on_press(Message::CaptureOverlay)
    } else {
        overlay_button
    };
    let read = button("Read again").style(ui::control).padding(8);
    let read = if enabled && state.image.is_some() {
        read.on_press(Message::Recognize)
    } else {
        read
    };
    let translate = button("Translate again").style(ui::control).padding(8);
    let translate = if enabled && !state.blocks.is_empty() {
        translate.on_press(Message::Translate)
    } else {
        translate
    };
    let render = button("Render translation").style(ui::control).padding(8);
    let render =
        if enabled && !state.blocks.is_empty() && state.blocks.len() == state.translations.len() {
            render.on_press(Message::RenderImage)
        } else {
            render
        };
    let save = button("Save PNG").style(ui::control).padding(8);
    let save = if enabled && state.rendered.is_some() {
        save.on_press(Message::SaveImage)
    } else {
        save
    };
    let inpaint = button("Remove text with SDXL")
        .style(ui::control)
        .padding(8);
    let inpaint = if enabled
        && state.image.is_some()
        && state.translations.iter().any(|s| !s.trim().is_empty())
    {
        inpaint.on_press(Message::StartInpaint)
    } else {
        inpaint
    };
    let mut items = column![].spacing(8);
    for (index, block) in state.blocks.iter().enumerate() {
        let translation = state
            .translations
            .get(index)
            .map(String::as_str)
            .unwrap_or("");
        items = items.push(
            column![
                text(format!(
                    "{} · confidence {:.0}% · ({:.0}, {:.0})",
                    index + 1,
                    block.confidence * 100.0,
                    block.quad[0][0],
                    block.quad[0][1]
                ))
                .size(10),
                text(&block.text).size(13),
                if enabled {
                    text_input("Translation", translation)
                        .style(crate::ui::input)
                        .on_input(move |value| Message::EditTranslation(index, value))
                        .padding(7)
                } else {
                    text_input("Translation", translation)
                        .style(crate::ui::input)
                        .padding(7)
                }
            ]
            .spacing(3),
        );
    }
    let mut body = column![
        row![
            text("OCR & Translate").size(18),
            iced::widget::Space::new().width(Length::Fill),
            button("Translation settings & models")
                .style(ui::control)
                .padding(8)
                .on_press(Message::SettingsTab(true))
        ]
        .spacing(8),
        text(format!(
            "Provider: {} · PaddleOCR runs locally",
            state.provider
        ))
        .size(12),
        text(if state.auto_translate {
            "Automatic translation sends recognized text to the selected provider."
        } else {
            "Automatic translation is off."
        })
        .size(11),
        text("Screen overlay always translates recognized text with the selected provider.")
            .size(11),
        row![file, paste, read, render, save].spacing(8),
        inpaint,
        row![
            capture,
            overlay_button,
            text("Drag a region · Esc cancels · clipboard is unchanged").size(11)
        ]
        .spacing(8),
        row![
            pick_list(
                Language::ALL.as_slice(),
                Some(state.language),
                Message::Language
            )
            .style(crate::ui::select)
            .menu_style(crate::ui::select_menu)
            .padding(8),
            pick_list(Target::ALL.as_slice(), Some(state.target), Message::Target)
                .style(crate::ui::select)
                .menu_style(crate::ui::select_menu)
                .padding(8),
            translate
        ]
        .spacing(8),
        checkbox(state.auto_translate)
            .label("Translate automatically after reading")
            .on_toggle(Message::AutoTranslate),
        text(&state.status).size(12)
    ]
    .spacing(10);
    if state.capturing() {
        body = body.push(
            button("Cancel screen selection")
                .style(ui::control)
                .padding(8)
                .on_press(Message::CancelCapture),
        );
    }
    if state.overlay_stoppable() {
        body = body.push(
            button("Stop / close overlay")
                .style(ui::control)
                .padding(8)
                .on_press(Message::StopOverlay),
        );
    }
    if state.inpaint_stoppable() {
        body = body.push(
            button("Stop SDXL")
                .style(ui::control)
                .padding(8)
                .on_press(Message::StopInpaint),
        );
    }
    if state.rendered.is_some() {
        body = body.push(
            checkbox(state.show_original)
                .label("Show original image")
                .on_toggle(Message::ShowOriginal),
        );
    }
    let preview = if state.show_original {
        state.preview.as_ref()
    } else {
        state.rendered_preview.as_ref().or(state.preview.as_ref())
    };
    if let Some(handle) = preview {
        body = body.push(
            image(handle.clone())
                .width(Length::Fill)
                .height(190)
                .content_fit(iced::ContentFit::Contain),
        );
    }
    body = body.push(scrollable(items).height(200)).push(
        text("Text colors are estimated. SDXL runs locally when a compatible runtime and model are installed.")
            .size(11),
    );
    scrollable(body).height(620).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn installation_progress_is_scoped_and_cancelled_job_does_not_claim_success() {
        let mut state = State::default();
        let _unpolled_task = state.update(Message::StartSdxlInstall(
            kutilities_ocr::sdxl::Install::Model,
        ));
        assert!(state.busy && state.sdxl_install_stoppable());
        let (operation, job, progress) = state.sdxl_install.as_ref().unwrap();
        assert_eq!(*operation, kutilities_ocr::sdxl::Install::Model);
        let job = Arc::clone(job);
        *progress.stage.lock().unwrap() = "model_verify".into();
        let _ = state.update(Message::SdxlInstallTick);
        assert!(state.sdxl_progress.contains("model_verify"));
        let _ = state.update(Message::StopSdxlInstall);
        assert!(job.cancelled() && state.busy && !state.sdxl_install_stoppable());
        let _ = state.update(Message::SdxlInstallFinished(
            kutilities_ocr::sdxl::Install::Model,
            Ok(()),
        ));
        assert!(!state.busy && !state.sdxl_installing());
        assert_eq!(state.status, "SDXL setup stopped");
    }
    #[test]
    fn stopping_inpaint_preserves_previous_image_and_ignores_late_output() {
        let mut state = State::default();
        state.image = Some(Arc::new(vec![1, 2, 3]));
        state.rendered = Some(Arc::new(vec![4, 5]));
        state.busy = true;
        let job = Arc::new(kutilities_ocr::sdxl::Job::default());
        state.sdxl_job = Some(Arc::clone(&job));
        assert!(state.inpaint_active() && state.inpaint_stoppable());
        let _ = state.update(Message::StopInpaint);
        assert!(job.cancelled() && state.busy && !state.inpaint_stoppable());
        let _ = state.update(Message::InpaintReady(Ok(Some(Arc::new(vec![9])))));
        assert!(!state.busy && !state.inpaint_active());
        assert_eq!(state.image.as_ref().unwrap().as_slice(), &[1, 2, 3]);
        assert_eq!(state.rendered.as_ref().unwrap().as_slice(), &[4, 5]);
    }
    #[test]
    fn overlay_cancellation_waits_for_worker_and_preserves_image() {
        let mut state = State::default();
        state.image = Some(Arc::new(vec![10, 20, 30]));
        let (generation, token) = state.begin_overlay_capture().unwrap();
        state.start_capture_worker(generation).unwrap();
        let captured = kutilities_screen_capture::Captured {
            rect: kutilities_screen_capture::Rect {
                x: 0,
                y: 0,
                width: 10,
                height: 10,
            },
            png: vec![99],
        };
        let _task = state.finish_capture(generation, Ok(Some(Arc::new(captured))));
        assert!(state.busy && state.overlay_active());
        let _ = state.update(Message::OverlayReady(generation.wrapping_add(1), Ok(None)));
        assert!(state.busy);
        let _ = state.update(Message::StopOverlay);
        assert!(token.cancelled() && state.busy);
        let _ = state.update(Message::OverlayReady(generation, Err("cancelled".into())));
        assert!(!state.busy && !state.overlay_active());
        assert_eq!(state.image.as_ref().unwrap().as_slice(), &[10, 20, 30]);
    }
    #[test]
    fn pending_overlay_retry_can_wait_and_be_cancelled() {
        let mut state = State::default();
        state.retry_pending = true;
        state.busy = true;
        assert!(!state.take_overlay_retry() && state.retry_pending);
        let _ = state.update(Message::StopOverlay);
        state.busy = false;
        assert!(!state.take_overlay_retry() && !state.overlay_active());
        state.retry_pending = true;
        assert!(state.take_overlay_retry());
        assert!(!state.take_overlay_retry());
    }
    #[test]
    fn cancelled_or_stale_screen_capture_preserves_previous_image() {
        let mut state = State::default();
        state.image = Some(Arc::new(vec![10, 20, 30]));
        let (generation, token) = state.begin_capture().unwrap();
        let _ = state.finish_capture(generation.wrapping_add(1), Ok(None));
        assert!(state.capturing() && state.busy);
        let _ = state.update(Message::CancelCapture);
        assert!(token.cancelled());
        let captured = kutilities_screen_capture::Captured {
            rect: kutilities_screen_capture::Rect {
                x: 0,
                y: 0,
                width: 10,
                height: 10,
            },
            png: vec![99],
        };
        let _ = state.finish_capture(generation, Ok(Some(Arc::new(captured))));
        assert!(!state.capturing() && !state.busy);
        assert_eq!(state.image.as_ref().unwrap().as_slice(), &[10, 20, 30]);
    }
    #[test]
    fn closing_page_cancels_only_an_unstarted_capture() {
        let mut state = State::default();
        let (_, pending) = state.begin_capture().unwrap();
        state.cancel_unstarted_capture();
        assert!(pending.cancelled() && !state.capturing() && !state.busy);
        let (generation, active) = state.begin_capture().unwrap();
        assert!(state.start_capture_worker(generation).is_some());
        state.cancel_unstarted_capture();
        assert!(state.capturing() && state.busy && !active.cancelled());
        let _ = state.finish_capture(generation, Ok(None));
        assert!(!state.capturing() && !state.busy);
    }
    #[test]
    fn debug_messages_do_not_expose_images_or_ocr_text() {
        let message = Message::Recognized(Ok(vec![TextBlock {
            quad: [[0.0; 2]; 4],
            text: "private text".into(),
            confidence: 1.0,
        }]));
        assert!(!format!("{message:?}").contains("private text"));
        assert!(
            !format!("{:?}", Message::ApiKey("private-api-key".into())).contains("private-api-key")
        );
    }
    #[test]
    fn provider_selection_uses_separate_credentials_and_local_ollama() {
        assert_eq!(Provider::Openai.credential(), Some("ocr_openai"));
        assert_eq!(Provider::Groq.credential(), Some("ocr_groq"));
        assert!(Provider::Ollama.credential().is_none());
        assert!(Provider::Google.service().is_none());
        assert!(Provider::Custom.service().is_some());
    }
    #[test]
    fn editing_translation_invalidates_old_render() {
        let mut state = State::default();
        state.translations.push("before".into());
        state.rendered = Some(Arc::new(vec![1, 2, 3]));
        let _ = state.update(Message::EditTranslation(0, "after".into()));
        assert_eq!(state.translations, ["after"]);
        assert!(state.rendered.is_none());
    }
    #[test]
    fn save_new_does_not_overwrite_existing_file() {
        let path = std::env::temp_dir().join(format!(
            "kutilities-image-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        save_image_new(&path, b"original").unwrap();
        assert!(save_image_new(&path, b"replacement").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"original");
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn rejects_empty_image_files_before_loading() {
        let path = std::env::temp_dir().join(format!(
            "kutilities-empty-image-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        assert!(read_image(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
