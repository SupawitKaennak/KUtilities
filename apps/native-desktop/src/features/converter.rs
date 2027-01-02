//! File conversion queue backed by the existing cancellable converter service.
use crate::ui;
use iced::{
    Element, Length, Task,
    widget::{button, column, pick_list, row, scrollable, text, text_input},
};
use kutilities_media_converter::universal::{Manager, Snapshot};
use kutilities_platform_windows::installer::{
    Job as InstallJob, Package, Progress as InstallProgress,
};
use std::{fmt, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Image,
    Video,
    Audio,
    Document,
}
impl Category {
    const ALL: [Category; 4] = [Self::Image, Self::Video, Self::Audio, Self::Document];
    fn key(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Document => "document",
        }
    }
    fn formats(self) -> &'static [&'static str] {
        match self {
            Self::Image => &["png", "jpg", "webp", "bmp", "tiff"],
            Self::Video => &["mp4", "mkv", "mov", "webm"],
            Self::Audio => &["mp3", "wav", "m4a", "flac", "ogg", "opus"],
            Self::Document => &[
                "pdf", "docx", "odt", "txt", "xlsx", "ods", "csv", "pptx", "odp",
            ],
        }
    }
}
impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Self::Image => "Image",
                Self::Video => "Video",
                Self::Audio => "Audio",
                Self::Document => "Document",
            }
        )
    }
}
#[derive(Debug, Clone)]
pub enum Message {
    Opened,
    EnginesLoaded(Result<(bool, bool), String>),
    Install(Package),
    InstallFinished(Package, Result<(bool, bool), String>),
    InstallTick,
    StopInstall,
    ChooseFiles,
    FilesChosen(Result<Option<Vec<String>>, String>),
    ChooseFolder,
    FolderChosen(Result<Option<String>, String>),
    Remove(usize),
    Category(Category),
    Format(&'static str),
    Folder(String),
    Start,
    Started(Result<(), String>),
    Poll,
    Stop,
}
pub struct State {
    manager: Arc<Manager>,
    category: Category,
    format: &'static str,
    inputs: Vec<String>,
    folder: String,
    snapshot: Snapshot,
    pub running: bool,
    pub starting: bool,
    dialog: bool,
    status: String,
    engines: Option<(bool, bool)>,
    checking: bool,
    install: Option<(Package, Arc<InstallJob>, Arc<InstallProgress>)>,
    install_progress: String,
}
impl Default for State {
    fn default() -> Self {
        Self {
            manager: Arc::new(Manager::default()),
            category: Category::Image,
            format: "png",
            inputs: vec![],
            folder: String::new(),
            snapshot: Snapshot::default(),
            running: false,
            starting: false,
            dialog: false,
            status: String::new(),
            engines: None,
            checking: false,
            install: None,
            install_progress: String::new(),
        }
    }
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some((_, job, _)) = &self.install {
            job.stop();
        }
    }
}
#[cfg(windows)]
fn pick_files() -> Option<Vec<String>> {
    rfd::FileDialog::new()
        .set_title("Choose files to convert")
        .pick_files()
        .map(|paths| {
            paths
                .into_iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect()
        })
}
#[cfg(not(windows))]
fn pick_files() -> Option<Vec<String>> {
    None
}
#[cfg(windows)]
fn pick_folder() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Choose output folder")
        .pick_folder()
        .map(|p| p.to_string_lossy().into_owned())
}
#[cfg(not(windows))]
fn pick_folder() -> Option<String> {
    None
}
impl State {
    pub fn installing(&self) -> bool {
        self.install.is_some()
    }
    pub fn install_stoppable(&self) -> bool {
        self.install
            .as_ref()
            .is_some_and(|(_, job, _)| !job.cancelled())
    }
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Opened if !self.checking && !self.installing() => {
                self.checking = true;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(|| {
                            let e = kutilities_media_converter::universal::engines();
                            (e.ffmpeg, e.libreoffice)
                        })
                        .await
                        .map_err(|e| e.to_string())
                    },
                    Message::EnginesLoaded,
                );
            }
            Message::EnginesLoaded(result) => {
                self.checking = false;
                match result {
                    Ok(value) => self.engines = Some(value),
                    Err(error) => {
                        self.engines = None;
                        self.status = error;
                    }
                }
            }
            Message::Install(package)
                if !self.running && !self.dialog && !self.checking && !self.installing() =>
            {
                let missing = self.engines.is_some_and(|(ffmpeg, office)| match package {
                    Package::Ffmpeg => !ffmpeg,
                    Package::LibreOffice => !office,
                });
                if !missing {
                    return Task::none();
                }
                let job = Arc::new(InstallJob::default());
                let progress = Arc::new(InstallProgress::default());
                self.install = Some((package, Arc::clone(&job), Arc::clone(&progress)));
                self.install_progress = "Starting…".into();
                self.status = format!("Installing {}…", package.name());
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            let before = kutilities_media_converter::universal::engines();
                            let already_present = match package {
                                Package::Ffmpeg => before.ffmpeg,
                                Package::LibreOffice => before.libreoffice,
                            };
                            if already_present {
                                return Ok((before.ffmpeg, before.libreoffice));
                            }
                            kutilities_platform_windows::installer::install(
                                package, job, progress,
                            )?;
                            let engines = kutilities_media_converter::universal::engines();
                            Ok((engines.ffmpeg, engines.libreoffice))
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    move |result| Message::InstallFinished(package, result),
                );
            }
            Message::InstallTick => {
                if let Some((package, _, progress)) = &self.install {
                    let value = progress.snapshot();
                    self.install_progress = if value.total > 0 {
                        format!(
                            "{} · {} · {:.1} / {:.1} MiB",
                            package.name(),
                            value.stage,
                            value.downloaded as f64 / 1048576.0,
                            value.total as f64 / 1048576.0
                        )
                    } else if value.stage.is_empty() {
                        format!("{} · Working…", package.name())
                    } else {
                        format!("{} · {}", package.name(), value.stage)
                    };
                }
            }
            Message::StopInstall => {
                if let Some((_, job, _)) = &self.install {
                    job.stop();
                    self.status = "Stopping installer…".into();
                }
            }
            Message::InstallFinished(package, result) => {
                let Some((active, job, _)) = &self.install else {
                    return Task::none();
                };
                if *active != package {
                    return Task::none();
                }
                let cancelled = job.cancelled();
                self.install = None;
                self.install_progress.clear();
                let should_refresh = cancelled || result.is_err();
                self.status = if cancelled {
                    "Stop requested. Windows Installer may finish in the background; check before retrying.".into()
                } else {
                    match result {
                        Ok(engines) => {
                            self.engines = Some(engines);
                            let found = match package {
                                Package::Ffmpeg => engines.0,
                                Package::LibreOffice => engines.1,
                            };
                            if found {
                                format!("{} is ready", package.name())
                            } else {
                                format!(
                                    "{} installed, but was not detected. Restart KUtilities or check its installation.",
                                    package.name()
                                )
                            }
                        }
                        Err(error) => error,
                    }
                };
                if should_refresh {
                    return self.update(Message::Opened);
                }
            }
            Message::ChooseFiles if !self.dialog && !self.running => {
                self.dialog = true;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(pick_files)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::FilesChosen,
                );
            }
            Message::FilesChosen(result) => {
                self.dialog = false;
                match result {
                    Ok(Some(paths)) => {
                        for path in paths {
                            if !self.inputs.contains(&path) && self.inputs.len() < 50 {
                                self.inputs.push(path)
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(e) => self.status = e,
                }
            }
            Message::ChooseFolder if !self.dialog && !self.running => {
                self.dialog = true;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(pick_folder)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::FolderChosen,
                );
            }
            Message::FolderChosen(result) => {
                self.dialog = false;
                match result {
                    Ok(Some(path)) => self.folder = path,
                    Ok(None) => {}
                    Err(e) => self.status = e,
                }
            }
            Message::Remove(index) if !self.running => {
                if index < self.inputs.len() {
                    self.inputs.remove(index);
                }
            }
            Message::Category(category) if !self.running => {
                self.category = category;
                self.format = category.formats()[0];
            }
            Message::Format(format) if !self.running => {
                if self.category.formats().contains(&format) {
                    self.format = format
                }
            }
            Message::Folder(value) if !self.running => self.folder = value,
            Message::Start if !self.running && !self.dialog && !self.installing() => {
                let manager = Arc::clone(&self.manager);
                let inputs = self.inputs.clone();
                let folder = self.folder.clone();
                let category = self.category.key().to_owned();
                let format = self.format.to_owned();
                self.running = true;
                self.starting = true;
                self.status = "Starting…".into();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            manager.start(inputs, folder, category, format)
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::Started,
                );
            }
            Message::Started(result) => {
                self.starting = false;
                if let Err(e) = result {
                    self.running = false;
                    self.status = e
                } else {
                    self.status = "Converting…".into();
                    let _ = self.update(Message::Poll);
                }
            }
            Message::Poll if !self.starting => match self.manager.snapshot() {
                Ok(snapshot) => {
                    self.running = snapshot.running;
                    self.snapshot = snapshot;
                    if !self.running && self.status == "Converting…" {
                        self.status = "Conversion finished; review each item below.".into()
                    }
                }
                Err(e) => self.status = e,
            },
            Message::Stop if self.running && !self.starting => {
                if let Err(e) = self.manager.cancel() {
                    self.status = e
                } else {
                    self.status = "Stopping…".into()
                }
            }
            _ => {}
        }
        Task::none()
    }
}
pub fn view(state: &State) -> Element<'_, Message> {
    let mut files = column![].spacing(4);
    for (i, path) in state.inputs.iter().enumerate() {
        let b = button("×").style(ui::control).padding(6);
        files = files.push(
            row![
                text(path).size(11).width(Length::Fill),
                if state.running {
                    b
                } else {
                    b.on_press(Message::Remove(i))
                }
            ]
            .spacing(5),
        );
    }
    let mut results = column![].spacing(4);
    for item in &state.snapshot.items {
        results = results.push(
            text(format!(
                "{} · {}{}{}",
                item.status,
                item.input,
                item.output
                    .as_ref()
                    .map(|s| format!(" → {s}"))
                    .unwrap_or_default(),
                item.error
                    .as_ref()
                    .map(|s| format!(" · {s}"))
                    .unwrap_or_default()
            ))
            .size(11),
        );
    }
    let add = button("Add files").style(ui::control).padding(9);
    let add = if state.running || state.dialog {
        add
    } else {
        add.on_press(Message::ChooseFiles)
    };
    let folder = button("Choose folder").style(ui::control).padding(9);
    let folder = if state.running || state.dialog {
        folder
    } else {
        folder.on_press(Message::ChooseFolder)
    };
    let start = button("Convert").style(ui::control).padding(9);
    let start = if !state.running
        && !state.dialog
        && !state.installing()
        && !state.inputs.is_empty()
        && !state.folder.is_empty()
    {
        start.on_press(Message::Start)
    } else {
        start
    };
    let ff_ready = state.engines.map(|value| value.0);
    let office_ready = state.engines.map(|value| value.1);
    let ff_active = state
        .install
        .as_ref()
        .is_some_and(|(package, _, _)| *package == Package::Ffmpeg);
    let office_active = state
        .install
        .as_ref()
        .is_some_and(|(package, _, _)| *package == Package::LibreOffice);
    let can_install = !state.running && !state.dialog && !state.checking && !state.installing();
    let ff = button(if ff_active {
        "Installing…"
    } else if ff_ready == Some(true) {
        "Installed"
    } else {
        "Install"
    })
    .style(ui::control)
    .padding(8);
    let office = button(if office_active {
        "Installing…"
    } else if office_ready == Some(true) {
        "Installed"
    } else {
        "Install"
    })
    .style(ui::control)
    .padding(8);
    let status = |ready: Option<bool>| match ready {
        Some(true) => "Ready",
        Some(false) => "Not found",
        None => "Checking…",
    };
    let mut body = column![text("Universal File Converter").size(17),text("Choose up to 50 files, an output folder, and a supported format.").size(12),
        row![add,text(format!("{} files",state.inputs.len())).size(12)].spacing(8),scrollable(files).height(100),
        row![pick_list(Category::ALL.as_slice(),Some(state.category),Message::Category).style(crate::ui::select).menu_style(crate::ui::select_menu).padding(8),pick_list(state.category.formats(),Some(state.format),Message::Format).style(crate::ui::select).menu_style(crate::ui::select_menu).padding(8)].spacing(8),
        row![text_input("Output folder",&state.folder).style(crate::ui::input).on_input(Message::Folder).padding(9).width(Length::Fill),folder].spacing(8),
        row![start,if state.running && !state.starting{button("Stop").style(ui::control).padding(9).on_press(Message::Stop)}else{button("Stop").style(ui::control).padding(9)}].spacing(8),
        text("Additional software").size(14),
        row![text(format!("FFmpeg · media · {}",status(ff_ready))).size(12).width(Length::Fill),if can_install && ff_ready == Some(false) { ff.on_press(Message::Install(Package::Ffmpeg)) } else { ff }].spacing(8),
        row![text(format!("LibreOffice · documents · {}",status(office_ready))).size(12).width(Length::Fill),if can_install && office_ready == Some(false) { office.on_press(Message::Install(Package::LibreOffice)) } else { office }].spacing(8),
        text("Installed through Windows Package Manager; Windows may request permission. FFmpeg Essentials · GPL-3.0; LibreOffice · MPL-2.0 and other licenses; WinGet · MIT.").size(11),
        text(&state.status).size(12)].spacing(10);
    if state.installing() {
        body = body.push(text(&state.install_progress).size(11));
        if state.install_stoppable() {
            body = body.push(
                button("Stop installation")
                    .style(ui::control)
                    .padding(8)
                    .on_press(Message::StopInstall),
            );
        }
    }
    body.push(scrollable(results).height(130)).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dependency_install_is_scoped_and_cancellation_does_not_claim_success() {
        let mut state = State::default();
        let _ = state.update(Message::Install(Package::Ffmpeg));
        assert!(!state.installing());
        let _ = state.update(Message::EnginesLoaded(Ok((false, true))));
        let _ = state.update(Message::Install(Package::LibreOffice));
        assert!(!state.installing());
        let _unpolled = state.update(Message::Install(Package::Ffmpeg));
        assert!(state.installing() && state.install_stoppable());
        let job = Arc::clone(&state.install.as_ref().unwrap().1);
        let _ = state.update(Message::InstallFinished(
            Package::LibreOffice,
            Ok((true, true)),
        ));
        assert!(state.installing());
        let _ = state.update(Message::StopInstall);
        assert!(job.cancelled() && !state.install_stoppable());
        let _unpolled = state.update(Message::InstallFinished(Package::Ffmpeg, Ok((true, true))));
        assert!(!state.installing() && state.checking);
        assert!(state.status.contains("Windows Installer may finish"));
        assert_eq!(state.engines, Some((false, true)));
    }
    #[test]
    fn converts_real_image_without_overwriting_existing_output() {
        if !kutilities_media_converter::universal::engines().ffmpeg {
            eprintln!("FFmpeg not installed; skipping conversion integration test");
            return;
        }
        let root = std::env::temp_dir().join(format!(
            "kutils-native-converter-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let source = root.join("fixture.bmp");
        let mut bmp = vec![0_u8; 58];
        bmp[0..2].copy_from_slice(b"BM");
        bmp[2..6].copy_from_slice(&58_u32.to_le_bytes());
        bmp[10..14].copy_from_slice(&54_u32.to_le_bytes());
        bmp[14..18].copy_from_slice(&40_u32.to_le_bytes());
        bmp[18..22].copy_from_slice(&1_i32.to_le_bytes());
        bmp[22..26].copy_from_slice(&1_i32.to_le_bytes());
        bmp[26..28].copy_from_slice(&1_u16.to_le_bytes());
        bmp[28..30].copy_from_slice(&24_u16.to_le_bytes());
        bmp[34..38].copy_from_slice(&4_u32.to_le_bytes());
        bmp[54] = 255;
        std::fs::write(&source, bmp).unwrap();
        let existing = root.join("fixture_converted.png");
        std::fs::write(&existing, b"keep").unwrap();
        let manager = Manager::default();
        manager
            .start(
                vec![source.to_string_lossy().into_owned()],
                root.to_string_lossy().into_owned(),
                "image".into(),
                "png".into(),
            )
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let result = loop {
            let snap = manager.snapshot().unwrap();
            if !snap.running {
                break snap;
            }
            assert!(std::time::Instant::now() < deadline, "conversion timed out");
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        assert_eq!(
            result.items[0].status, "done",
            "{:?}",
            result.items[0].error
        );
        assert_eq!(std::fs::read(&existing).unwrap(), b"keep");
        let output = std::path::PathBuf::from(result.items[0].output.as_ref().unwrap());
        assert!(
            std::fs::read(&output)
                .unwrap()
                .starts_with(b"\x89PNG\r\n\x1a\n")
        );
        std::fs::remove_file(output).unwrap();
        std::fs::remove_file(existing).unwrap();
        std::fs::remove_file(source).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
