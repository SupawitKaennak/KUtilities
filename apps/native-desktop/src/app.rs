use crate::{
    features::{
        assistant, clipboard, converter, launcher, macros, monitor, network, ocr, process, ram,
        storage, windows,
    },
    ui, wheel,
};
use iced::{
    Alignment, Element, Length, Subscription, Task, Theme,
    widget::{button, column, container, row, scrollable, stack, text},
};

async fn run_blocking<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(|error| format!("Background task failed: {error}"))?
}

#[cfg(windows)]
#[derive(Clone)]
pub struct CapturedImage(
    Result<Option<std::sync::Arc<kutilities_screen_capture::Captured>>, String>,
);
#[cfg(windows)]
impl std::fmt::Debug for CapturedImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CapturedImage([REDACTED])")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Launcher,
    Clipboard,
    Capture,
    Files,
    Monitor,
    Ram,
    Process,
    Windows,
    Ocr,
    Converter,
    Macro,
    Network,
    Ai,
}
impl Tool {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Launcher => "Quick Launcher",
            Self::Clipboard => "Clipboard",
            Self::Capture => "Screen Capture",
            Self::Files => "Disk Management & File Tools",
            Self::Monitor => "System Monitor",
            Self::Ram => "RAM Cleanup",
            Self::Process => "Process Manager",
            Self::Windows => "Window Manager",
            Self::Ocr => "OCR & Translate",
            Self::Converter => "Universal File Converter",
            Self::Macro => "Macro Recorder",
            Self::Network => "Network Tools",
            Self::Ai => "AI Assistant",
        }
    }
    fn description(self) -> &'static str {
        match self {
            Self::Launcher => "Open frequently used apps",
            Self::Clipboard => "Read and copy text",
            Self::Capture => "Open Windows screen capture",
            Self::Files => "Analyze, clean up and recover files",
            Self::Monitor => "View CPU and memory usage",
            Self::Ram => "Inspect and manage memory",
            Self::Process => "View and manage processes",
            Self::Windows => "Organize windows",
            Self::Ocr => "Read and translate images",
            Self::Converter => "Convert images, video, audio and documents",
            Self::Macro => "Record and play macros",
            Self::Network => "Network tools",
            Self::Ai => "Intelligent assistant",
        }
    }
    pub(crate) fn icon(self) -> &'static [u8] {
        match self {
            Self::Launcher => include_bytes!("ui/icons/search.svg"),
            Self::Clipboard => include_bytes!("ui/icons/clipboard.svg"),
            Self::Capture => include_bytes!("ui/icons/scan.svg"),
            Self::Files => include_bytes!("ui/icons/hard-drive.svg"),
            Self::Monitor => include_bytes!("ui/icons/monitor.svg"),
            Self::Ram => include_bytes!("ui/icons/memory-stick.svg"),
            Self::Process => include_bytes!("ui/icons/list-tree.svg"),
            Self::Windows => include_bytes!("ui/icons/grid-2x2.svg"),
            Self::Ocr => include_bytes!("ui/icons/languages.svg"),
            Self::Converter => include_bytes!("ui/icons/file-cog.svg"),
            Self::Macro => include_bytes!("ui/icons/keyboard.svg"),
            Self::Network => include_bytes!("ui/icons/wifi.svg"),
            Self::Ai => include_bytes!("ui/icons/bot.svg"),
        }
    }
    fn thai_description(self) -> &'static str {
        match self {
            Self::Launcher => "เปิดแอปที่ใช้บ่อย",
            Self::Clipboard => "อ่านข้อความและคัดลอก",
            Self::Capture => "เปิดเครื่องมือจับภาพของ Windows",
            Self::Files => "วิเคราะห์ ล้าง และกู้คืนไฟล์",
            Self::Monitor => "ดูการใช้งาน CPU และหน่วยความจำ",
            Self::Ram => "ตรวจสอบและจัดการหน่วยความจำ",
            Self::Process => "ดูและจัดการโปรเซส",
            Self::Windows => "จัดการหน้าต่าง",
            Self::Ocr => "อ่านข้อความจากภาพ",
            Self::Converter => "แปลงภาพ วิดีโอ เสียง และเอกสาร",
            Self::Macro => "บันทึกและเล่นชุดคำสั่ง",
            Self::Network => "เครื่องมือเครือข่าย",
            Self::Ai => "ผู้ช่วยอัจฉริยะ",
        }
    }
}
pub(crate) const TOOLS: [Tool; 13] = [
    Tool::Launcher,
    Tool::Clipboard,
    Tool::Capture,
    Tool::Files,
    Tool::Monitor,
    Tool::Ram,
    Tool::Process,
    Tool::Windows,
    Tool::Ocr,
    Tool::Converter,
    Tool::Macro,
    Tool::Network,
    Tool::Ai,
];

#[derive(Debug, Clone)]
pub enum Message {
    Wheel(wheel::Message),
    #[cfg(windows)]
    WindowOpened(iced::window::Id),
    #[cfg(windows)]
    WindowCloseRequested(iced::window::Id),
    #[cfg(windows)]
    WindowRestored(Result<(), String>),
    #[cfg(windows)]
    TrayStarted(Result<std::sync::Arc<crate::tray::Handle>, String>),
    #[cfg(windows)]
    TrayTick,
    #[cfg(windows)]
    WindowMinimized(iced::window::Id, u64, Option<bool>),
    #[cfg(windows)]
    TrayWindowDone(u64, bool, Result<(), String>),
    #[cfg(windows)]
    OcrCaptureHidden(iced::window::Id, u64, Option<Tool>, Result<bool, String>),
    #[cfg(windows)]
    OcrCaptured(iced::window::Id, u64, Option<Tool>, bool, CapturedImage),
    Open(Tool),
    Close,
    ModalBackdrop,
    ToggleTheme,
    ToggleLanguage,
    Launcher(launcher::Message),
    Launch(&'static str),
    Network(network::Message),
    Monitor(monitor::Message),
    Storage(storage::Message),
    Process(process::Message),
    Converter(converter::Message),
    Windows(windows::Message),
    Ram(ram::Message),
    Assistant(assistant::Message),
    Ocr(ocr::Message),
    Macro(macros::Message),
    Clipboard(clipboard::Message),
    ActionFinished(Result<(), String>),
}

#[derive(Default)]
pub struct App {
    wheel: wheel::State,
    #[cfg(windows)]
    main_window: Option<iced::window::Id>,
    #[cfg(windows)]
    tray: Option<std::sync::Arc<crate::tray::Handle>>,
    #[cfg(windows)]
    tray_starting: bool,
    #[cfg(windows)]
    tray_hidden: bool,
    #[cfg(windows)]
    tray_hide_pending: bool,
    #[cfg(windows)]
    tray_generation: u64,
    tool: Option<Tool>,
    modal_epoch: bool,
    light: bool,
    thai: bool,
    launcher: launcher::State,
    clipboard: clipboard::State,
    network: network::State,
    monitor: monitor::State,
    storage: storage::State,
    process: process::State,
    converter: converter::State,
    windows: windows::State,
    ram: ram::State,
    assistant: assistant::State,
    ocr: ocr::State,
    macros: macros::State,
    status: String,
}
impl App {
    #[cfg(windows)]
    fn capture_window_current(&self, id: iced::window::Id, origin: Option<Tool>) -> bool {
        self.tool == origin
            && if self.wheel.active {
                self.wheel.popup == Some(id)
                    || (self.wheel.popup.is_none() && self.wheel.id == Some(id))
            } else {
                self.main_window == Some(id) && !self.tray_hidden && !self.wheel.pending_open
            }
    }
    pub fn theme(&self) -> Theme {
        if self.light {
            Theme::Light
        } else {
            Theme::Dark
        }
    }
    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = Vec::new();
        if self.wheel.active && self.wheel.popup.is_none() && self.wheel.animating {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_millis(20))
                    .map(|_| Message::Wheel(wheel::Message::Tick)),
            );
        }
        if self.wheel.active
            && self.wheel.popup.is_none()
            && self.wheel.expanded
            && !self.wheel.animating
        {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_millis(500))
                    .map(|_| Message::Wheel(wheel::Message::RefreshShape)),
            );
        }
        if self.wheel.active && !self.macros.testing {
            subscriptions.push(iced::event::listen_with(|event, status, _| {
                if status == iced::event::Status::Captured {
                    return None;
                }
                match event {
                    iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                        physical_key:
                            iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::Escape),
                        repeat: false,
                        ..
                    }) => Some(Message::Wheel(wheel::Message::Back)),
                    _ => None,
                }
            }));
        }
        #[cfg(windows)]
        {
            subscriptions.push(iced::window::open_events().map(Message::WindowOpened));
            if self.wheel.active {
                subscriptions
                    .push(iced::window::close_requests().map(Message::WindowCloseRequested));
            }
            if self.tray.is_some() {
                subscriptions.push(
                    iced::time::every(std::time::Duration::from_millis(500))
                        .map(|_| Message::TrayTick),
                );
            }
        }
        if self.launcher.hotkey_enabled {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_millis(200))
                    .map(|_| Message::Launcher(launcher::Message::HotkeyTick)),
            );
        }
        if self.assistant.poll_server(self.tool == Some(Tool::Ai)) {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_secs(5)).map(|_| {
                    Message::Assistant(assistant::Message::Server(assistant::ServerAction::Check))
                }),
            );
        }
        if self.clipboard.watching {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_millis(1200))
                    .map(|_| Message::Clipboard(clipboard::Message::WatchTick)),
            );
        }
        if self.tool == Some(Tool::Monitor) {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_secs(2))
                    .map(|_| Message::Monitor(monitor::Message::Refresh)),
            );
        }
        if self.storage.running() || (self.tool == Some(Tool::Files) && self.storage.auto_poll()) {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_secs(1))
                    .map(|_| Message::Storage(storage::Message::Poll(false))),
            );
        }
        if self.tool == Some(Tool::Process) {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_secs(2))
                    .map(|_| Message::Process(process::Message::Refresh)),
            );
        } else if self.process.boost_active {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_secs(5))
                    .map(|_| Message::Process(process::Message::PollBoost)),
            );
        }
        if self.converter.running && !self.converter.starting {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_secs(1))
                    .map(|_| Message::Converter(converter::Message::Poll)),
            );
        }
        if self.converter.installing() {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_millis(500))
                    .map(|_| Message::Converter(converter::Message::InstallTick)),
            );
        }
        if self.ocr.downloading {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_millis(250))
                    .map(|_| Message::Ocr(ocr::Message::DownloadTick)),
            );
        }
        if self.ocr.overlay_active() {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_millis(200))
                    .map(|_| Message::Ocr(ocr::Message::OverlayTick)),
            );
        }
        if self.ocr.sdxl_installing() {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_millis(500))
                    .map(|_| Message::Ocr(ocr::Message::SdxlInstallTick)),
            );
        }
        if self.macros.polling() {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_millis(150))
                    .map(|_| Message::Macro(macros::Message::Tick)),
            );
        }
        if self.tool == Some(Tool::Macro) && self.macros.testing {
            subscriptions.push(iced::event::listen_with(|event, _, _| match &event {
                iced::Event::Keyboard(
                    iced::keyboard::Event::KeyPressed { .. }
                    | iced::keyboard::Event::KeyReleased { .. },
                )
                | iced::Event::Mouse(
                    iced::mouse::Event::ButtonPressed(_)
                    | iced::mouse::Event::ButtonReleased(_)
                    | iced::mouse::Event::WheelScrolled { .. },
                )
                | iced::Event::Window(iced::window::Event::Unfocused) => Some(Message::Macro(
                    macros::Message::TesterEvent(macros::InputEvent(event)),
                )),
                _ => None,
            }));
        }
        if self.tool == Some(Tool::Ocr) {
            subscriptions.push(iced::event::listen_with(|event, status, _| {
                if status != iced::event::Status::Ignored {
                    return None;
                }
                match event {
                    iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                        physical_key:
                            iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::KeyV),
                        modifiers,
                        repeat: false,
                        ..
                    }) if modifiers.control() && !modifiers.alt() => {
                        Some(Message::Ocr(ocr::Message::Paste))
                    }
                    _ => None,
                }
            }));
        }
        Subscription::batch(subscriptions)
    }
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Wheel(message) => return self.update_wheel(message),
            #[cfg(windows)]
            Message::WindowOpened(id) => {
                if self.main_window.is_none() {
                    self.main_window = Some(id);
                }
                if self.tray.is_none() && !self.tray_starting {
                    self.tray_starting = true;
                    return Task::perform(run_blocking(crate::tray::start), Message::TrayStarted);
                }
            }
            #[cfg(windows)]
            Message::WindowCloseRequested(id) => {
                if self.wheel.popup == Some(id) {
                    return self.update_wheel(wheel::Message::Back);
                }
                if self.wheel.id == Some(id) {
                    return self.update_wheel(wheel::Message::Home);
                }
            }
            #[cfg(windows)]
            Message::WindowRestored(result) => {
                if let Err(error) = result {
                    self.status = format!("Cannot restore main window: {error}");
                }
            }
            #[cfg(windows)]
            Message::TrayStarted(result) => {
                self.tray_starting = false;
                match result {
                    Ok(handle) => self.tray = Some(handle),
                    Err(error) => self.status = format!("System tray: {error}"),
                }
            }
            #[cfg(windows)]
            Message::TrayTick => {
                if self.tray.as_ref().is_some_and(|tray| !tray.is_alive()) {
                    self.tray = None;
                    self.status = "System tray stopped; the window remains available.".into();
                    self.tray_generation = self.tray_generation.wrapping_add(1);
                    let was_hidden = self.tray_hidden || self.tray_hide_pending;
                    self.tray_hidden = false;
                    self.tray_hide_pending = false;
                    if let Some(id) = self.main_window.filter(|_| was_hidden) {
                        let generation = self.tray_generation;
                        return iced::window::run(id, |window| {
                            crate::tray::set_window_visible(window, true)
                        })
                        .map(move |result| Message::TrayWindowDone(generation, true, result));
                    }
                    return Task::none();
                }
                if let Some(id) = self.main_window {
                    match crate::tray::poll() {
                        Some(crate::tray::Action::Quit) => return iced::exit(),
                        Some(crate::tray::Action::Open) => {
                            if self.wheel.active || self.wheel.pending_open {
                                return self.update_wheel(wheel::Message::Home);
                            }
                            self.tray_generation = self.tray_generation.wrapping_add(1);
                            self.tray_hidden = false;
                            self.tray_hide_pending = false;
                            let generation = self.tray_generation;
                            return iced::window::run(id, |window| {
                                crate::tray::set_window_visible(window, true)
                            })
                            .map(move |result| Message::TrayWindowDone(generation, true, result));
                        }
                        None if !self.tray_hidden && !self.tray_hide_pending => {
                            let generation = self.tray_generation;
                            return iced::window::is_minimized(id)
                                .map(move |value| Message::WindowMinimized(id, generation, value));
                        }
                        None => {}
                    }
                }
            }
            #[cfg(windows)]
            Message::WindowMinimized(id, generation, Some(true))
                if crate::tray::can_hide(
                    self.tray.as_ref().is_some_and(|tray| tray.is_alive()),
                    self.tray_hidden,
                    self.tray_hide_pending,
                    generation,
                    self.tray_generation,
                ) =>
            {
                self.tray_hide_pending = true;
                return iced::window::run(id, |window| {
                    crate::tray::set_window_visible(window, false)
                })
                .map(move |result| Message::TrayWindowDone(generation, false, result));
            }
            #[cfg(windows)]
            Message::WindowMinimized(_, _, _) => {}
            #[cfg(windows)]
            Message::TrayWindowDone(generation, visible, result) => {
                if generation == self.tray_generation {
                    self.tray_hide_pending = false;
                    match result {
                        Ok(()) => self.tray_hidden = !visible,
                        Err(error) => self.status = format!("System tray: {error}"),
                    }
                }
            }
            // A hidden home card must never replace the currently open tool.
            Message::Open(tool) if self.tool.is_none() => {
                self.modal_epoch = !self.modal_epoch;
                self.tool = Some(tool);
                self.status.clear();
                if tool == Tool::Ai {
                    return self
                        .assistant
                        .update(assistant::Message::Opened)
                        .map(Message::Assistant);
                }
                if tool == Tool::Ram {
                    return self.ram.update(ram::Message::Refresh).map(Message::Ram);
                }
                if tool == Tool::Windows {
                    return self
                        .windows
                        .update(windows::Message::Refresh)
                        .map(Message::Windows);
                }
                if tool == Tool::Process {
                    return self
                        .process
                        .update(process::Message::Refresh)
                        .map(Message::Process);
                }
                if tool == Tool::Converter {
                    return self
                        .converter
                        .update(converter::Message::Opened)
                        .map(Message::Converter);
                }
                if tool == Tool::Files {
                    self.storage.init();
                }
                if tool == Tool::Network {
                    return self.network.initialize().map(Message::Network);
                }
                if tool == Tool::Monitor {
                    return self
                        .monitor
                        .update(monitor::Message::Refresh)
                        .map(Message::Monitor);
                }
                if tool == Tool::Clipboard {
                    return self
                        .clipboard
                        .update(clipboard::Message::Opened)
                        .map(Message::Clipboard);
                }
            }
            Message::Close => {
                if self.tool == Some(Tool::Ocr) {
                    self.ocr.cancel_unstarted_capture();
                }
                if self.wheel.active && self.wheel.popup.is_some() {
                    return self.update_wheel(wheel::Message::Back);
                }
                let close_tester = self.tool == Some(Tool::Macro);
                if self.tool == Some(Tool::Clipboard) {
                    let _ = self.clipboard.update(clipboard::Message::Closed);
                }
                self.tool = None;
                self.modal_epoch = !self.modal_epoch;
                self.status.clear();
                if close_tester {
                    return self
                        .macros
                        .update(macros::Message::TesterEnd)
                        .map(Message::Macro);
                }
            }
            Message::Open(_) | Message::ModalBackdrop => {}
            Message::ToggleTheme => self.light = !self.light,
            Message::ToggleLanguage => self.thai = !self.thai,
            Message::Launcher(launcher::Message::HotkeyTriggered) => {
                if !self.launcher.hotkey_enabled || self.macros.capturing_input() {
                    return Task::none();
                }
                let was_wheel = self.wheel.active || self.wheel.pending_open;
                let close = if was_wheel {
                    self.update_wheel(wheel::Message::Home)
                } else if self.tool.is_some() && self.tool != Some(Tool::Launcher) {
                    self.update(Message::Close)
                } else {
                    Task::none()
                };
                let open = if self.tool.is_none() {
                    self.update(Message::Open(Tool::Launcher))
                } else {
                    Task::none()
                };
                #[cfg(windows)]
                let show = if !was_wheel {
                    self.tray_generation = self.tray_generation.wrapping_add(1);
                    self.tray_hidden = false;
                    self.tray_hide_pending = false;
                    self.main_window
                        .map(|id| {
                            iced::window::run(id, |window| crate::tray::raise_main_window(window))
                                .map(Message::WindowRestored)
                        })
                        .unwrap_or_else(Task::none)
                } else {
                    Task::none()
                };
                #[cfg(not(windows))]
                let show = Task::none();
                return Task::batch([close, open, show]);
            }
            Message::Launcher(message) => {
                let reservation = self.macros.launcher_reservation();
                return self
                    .launcher
                    .update(message, reservation)
                    .map(Message::Launcher);
            }
            Message::Network(message) => return self.network.update(message).map(Message::Network),
            Message::Storage(storage::Message::Poll(_)) => {
                return self
                    .storage
                    .update(storage::Message::Poll(self.tool == Some(Tool::Files)))
                    .map(Message::Storage);
            }
            Message::Storage(message) => return self.storage.update(message).map(Message::Storage),
            Message::Windows(message) => return self.windows.update(message).map(Message::Windows),
            Message::Ram(message) => return self.ram.update(message).map(Message::Ram),
            Message::Assistant(message) => {
                return self.assistant.update(message).map(Message::Assistant);
            }
            Message::Ocr(
                action @ (ocr::Message::CaptureScreen
                | ocr::Message::CaptureOverlay
                | ocr::Message::CaptureOverlayFromWheel
                | ocr::Message::RetryOverlay),
            ) => {
                #[cfg(windows)]
                {
                    let retry = matches!(action, ocr::Message::RetryOverlay);
                    let from_wheel = matches!(action, ocr::Message::CaptureOverlayFromWheel);
                    let overlay = !matches!(action, ocr::Message::CaptureScreen);
                    if !retry && !from_wheel && self.tool != Some(Tool::Ocr) {
                        return Task::none();
                    }
                    let target = if self.wheel.active {
                        self.wheel.popup.or(self.wheel.id)
                    } else {
                        self.main_window
                    };
                    let Some(id) = target else {
                        self.ocr.capture_error("OCR window is not ready".into());
                        return Task::none();
                    };
                    if retry && !self.ocr.take_overlay_retry() {
                        return Task::none();
                    }
                    let begin = if overlay {
                        self.ocr.begin_overlay_capture()
                    } else {
                        self.ocr.begin_capture()
                    };
                    let Some((generation, _)) = begin else {
                        return Task::none();
                    };
                    let origin = self.tool;
                    return iced::window::run(id, crate::tray::hide_for_capture).map(
                        move |result| Message::OcrCaptureHidden(id, generation, origin, result),
                    );
                }
                #[cfg(not(windows))]
                {
                    self.ocr
                        .capture_error("Screen selection is supported on Windows only".into());
                }
            }
            #[cfg(windows)]
            Message::OcrCaptureHidden(id, generation, origin, result) => {
                if self.ocr.capture_token(generation).is_none() {
                    if matches!(result, Ok(true))
                        && !self.ocr.capturing()
                        && self.capture_window_current(id, origin)
                    {
                        return iced::window::run(id, |window| {
                            crate::tray::raise_main_window(window)
                        })
                        .map(Message::WindowRestored);
                    }
                    return Task::none();
                }
                let was_visible = match result {
                    Ok(visible) => visible,
                    Err(error) => {
                        return self
                            .ocr
                            .finish_capture(generation, Err(error))
                            .map(Message::Ocr);
                    }
                };
                let Some((token, previous)) = self.ocr.start_capture_worker(generation) else {
                    return Task::none();
                };
                return Task::perform(
                    async move {
                        run_blocking(move || {
                            if let Some(previous) = previous {
                                previous.stop();
                                let deadline =
                                    std::time::Instant::now() + std::time::Duration::from_secs(3);
                                while previous.alive()
                                    && !token.cancelled()
                                    && std::time::Instant::now() < deadline
                                {
                                    std::thread::sleep(std::time::Duration::from_millis(20));
                                }
                                if token.cancelled() {
                                    return Ok(None);
                                }
                                if previous.alive() {
                                    return Err("Previous overlay did not close; try again".into());
                                }
                            }
                            kutilities_screen_capture::select_and_capture(token)
                        })
                        .await
                        .map(|image| image.map(std::sync::Arc::new))
                    },
                    move |result| {
                        Message::OcrCaptured(
                            id,
                            generation,
                            origin,
                            was_visible,
                            CapturedImage(result),
                        )
                    },
                );
            }
            #[cfg(windows)]
            Message::OcrCaptured(id, generation, origin, was_visible, result) => {
                if self.ocr.capture_token(generation).is_none() {
                    return Task::none();
                }
                let processing = self
                    .ocr
                    .finish_capture(generation, result.0)
                    .map(Message::Ocr);
                let should_restore = was_visible && self.capture_window_current(id, origin);
                let restore = if should_restore {
                    iced::window::run(id, |window| crate::tray::raise_main_window(window))
                        .map(Message::WindowRestored)
                } else {
                    Task::none()
                };
                return Task::batch([processing, restore]);
            }
            Message::Ocr(message) => return self.ocr.update(message).map(Message::Ocr),
            Message::Macro(message) => return self.macros.update(message).map(Message::Macro),
            Message::Converter(message) => {
                return self.converter.update(message).map(Message::Converter);
            }
            Message::Process(process::Message::Refresh) if self.tool != Some(Tool::Process) => {}
            Message::Process(process::Message::PollBoost)
                if self.tool == Some(Tool::Process) || !self.process.boost_active => {}
            Message::Process(message) => return self.process.update(message).map(Message::Process),
            Message::Monitor(monitor::Message::Refresh) if self.tool != Some(Tool::Monitor) => {}
            Message::Monitor(message) => return self.monitor.update(message).map(Message::Monitor),
            Message::Clipboard(message) => {
                return self.clipboard.update(message).map(Message::Clipboard);
            }
            Message::Launch(tool) => {
                return Task::perform(
                    async move { kutilities_launcher::launch(tool) },
                    Message::ActionFinished,
                );
            }
            Message::ActionFinished(result) => {
                self.status = match result {
                    Ok(()) => "Done".into(),
                    Err(error) => error,
                }
            }
        }
        Task::none()
    }
    fn wheel_markers(&self) -> Vec<wheel::Marker> {
        use wheel::{Marker, Stop};
        let mut markers = Vec::new();
        let mut push = |tool, child, standby, stop| {
            markers.push(Marker {
                tool,
                child,
                standby,
                stop,
            })
        };
        if self.launcher.active() {
            push(
                Tool::Launcher,
                None,
                !self.launcher.searching(),
                Some(Stop::Launcher),
            );
        }
        if self.clipboard.watching {
            push(Tool::Clipboard, None, false, Some(Stop::Clipboard));
        } else if self.clipboard.working() {
            push(Tool::Clipboard, None, false, None);
        }
        if self.ocr.downloading || self.ocr.busy || self.ocr.overlay_active() {
            push(
                Tool::Ocr,
                None,
                false,
                if self.ocr.capturing() {
                    Some(Stop::OcrCapture)
                } else if self.ocr.sdxl_install_stoppable() {
                    Some(Stop::OcrInstall)
                } else if self.ocr.inpaint_stoppable() {
                    Some(Stop::OcrInpaint)
                } else if self.ocr.overlay_stoppable() {
                    Some(Stop::OcrOverlay)
                } else {
                    self.ocr.downloading.then_some(Stop::OcrDownload)
                },
            );
        }
        if self.macros.running || self.macros.enabled {
            push(Tool::Macro, None, !self.macros.running, Some(Stop::Macro));
        }
        if self.converter.running || self.converter.installing() {
            push(
                Tool::Converter,
                None,
                false,
                if self.converter.install_stoppable() {
                    Some(Stop::ConverterInstall)
                } else if self.converter.running && !self.converter.starting {
                    Some(Stop::Converter)
                } else {
                    None
                },
            );
        }
        if self.process.boost_active {
            push(
                Tool::Process,
                None,
                false,
                (!self.process.busy).then_some(Stop::Process),
            );
        }
        if self.network.running() {
            push(Tool::Network, None, false, None);
        }
        if self.assistant.active() {
            push(
                Tool::Ai,
                None,
                false,
                self.assistant.can_stop().then_some(Stop::Assistant),
            );
        }
        if self.storage.running() {
            push(Tool::Files, None, false, None);
        }
        if self.storage.scanning() {
            push(Tool::Files, Some(0), false, Some(Stop::DiskScan));
        }
        if self.storage.cleaning() || self.storage.windows_running() {
            push(
                Tool::Files,
                Some(1),
                false,
                Some(if self.storage.cleaning() {
                    Stop::TempCleanup
                } else {
                    Stop::WindowsCleanup
                }),
            );
        }
        if self.storage.recovery_running() {
            push(Tool::Files, Some(2), false, Some(Stop::Recovery));
        }
        markers
    }

    #[cfg(windows)]
    fn wheel_shape(&mut self) -> Task<Message> {
        let Some(id) = self.wheel.id else {
            return Task::none();
        };
        if self.wheel.shape_pending {
            self.wheel.shape_dirty = true;
            return Task::none();
        }
        self.wheel.shape_pending = true;
        let expanded = self.wheel.expanded;
        let progress = self.wheel.progress;
        let group = self.wheel.group();
        let label = self.wheel.hovered.is_some();
        let markers = self.wheel_markers();
        let visual = wheel::alpha::Snapshot::new(&self.wheel, self.light);
        self.wheel.shaped_markers = markers.clone();
        iced::window::run(id, move |window| {
            wheel::platform::set_region(window, expanded, progress, group, label, &markers, visual)
        })
        .map(move |result| Message::Wheel(wheel::Message::ShapeDone(id, result)))
    }

    #[cfg(windows)]
    fn update_wheel(&mut self, message: wheel::Message) -> Task<Message> {
        use wheel::Message as W;
        match message {
            W::StartOcrOverlay
                if self.wheel.active
                    && self.wheel.popup.is_none()
                    && self.wheel.selected_group == Some(wheel::Group::Ocr)
                    && !self.wheel.animating
                    && !self.wheel.resizing =>
            {
                return self.update(Message::Ocr(ocr::Message::CaptureOverlayFromWheel));
            }
            W::Enter if !self.wheel.active && !self.wheel.pending_open => {
                if self.main_window.is_none() {
                    self.status = "Main window is not ready".into();
                    return Task::none();
                }
                let mut settings = iced::window::Settings {
                    size: iced::Size::new(1.0, 1.0),
                    position: iced::window::Position::Centered,
                    visible: true,
                    decorations: false,
                    resizable: false,
                    exit_on_close_request: false,
                    ..Default::default()
                };
                settings.platform_specific.skip_taskbar = true;
                let (id, task) = iced::window::open(settings);
                self.wheel.id = Some(id);
                self.wheel.pending_open = true;
                return task.map(|id| Message::Wheel(W::Opened(id)));
            }
            W::Opened(id) if self.wheel.id == Some(id) && self.wheel.pending_open => {
                return iced::window::run(id, wheel::platform::prepare)
                    .map(move |result| Message::Wheel(W::Prepared(id, result)));
            }
            W::Prepared(id, result) if self.wheel.pending_open && self.wheel.id == Some(id) => {
                if let Err(error) = result {
                    self.status = format!("Popup Toolbar: {error}");
                    return self.update_wheel(W::Home);
                }
                if let Some(main) = self.main_window {
                    return iced::window::run(main, crate::tray::hide_main_window)
                        .map(move |result| Message::Wheel(W::MainHidden(id, result)));
                }
            }
            W::MainHidden(id, result) if self.wheel.pending_open && self.wheel.id == Some(id) => {
                self.wheel.main_maximized = match result {
                    Ok(maximized) => maximized,
                    Err(error) => {
                        self.status = format!("Popup Toolbar: {error}");
                        return self.update_wheel(W::Home);
                    }
                };
                self.wheel.active = true;
                return self.wheel_shape();
            }
            W::ShapeDone(id, result) if self.wheel.id == Some(id) => {
                self.wheel.shape_pending = false;
                // The Windows region can reveal pixels that the software renderer
                // believes are unchanged. Force a fresh frame after applying it.
                self.wheel.redraw_epoch = !self.wheel.redraw_epoch;
                if let Err(error) = result {
                    self.status = format!("Popup Toolbar: {error}");
                    return self.update_wheel(W::Home);
                }
                if self.wheel.pending_open {
                    self.wheel.pending_open = false;
                }
                if self.wheel.shape_dirty {
                    self.wheel.shape_dirty = false;
                    return self.wheel_shape();
                }
            }
            W::Toggle
                if self.wheel.active
                    && self.wheel.popup.is_none()
                    && !self.wheel.opening_tool
                    && !self.wheel.resizing
                    && !self.wheel.animating =>
            {
                if self.wheel.selected_group.is_some() {
                    self.wheel.selected_group = None;
                    return self.wheel_shape();
                }
                if !self.wheel.expanded {
                    if let Some(id) = self.wheel.id {
                        self.wheel.resizing = true;
                        return iced::window::run(id, |window| {
                            wheel::platform::resize(window, true, None)
                        })
                        .map(move |result| Message::Wheel(W::ResizeDone(id, true, result)));
                    }
                } else {
                    self.wheel.hovered = None;
                    self.wheel.opening = false;
                    self.wheel.animating = true;
                }
            }
            W::ResizeDone(id, expanding, result)
                if self.wheel.active && self.wheel.resizing && self.wheel.id == Some(id) =>
            {
                self.wheel.resizing = false;
                match result {
                    Ok(anchor) if expanding => {
                        self.wheel.anchor = Some(anchor);
                        self.wheel.expanded = true;
                        self.wheel.progress = 0.0;
                        self.wheel.opening = true;
                        self.wheel.animating = true;
                    }
                    Ok(_) => {
                        self.wheel.anchor = None;
                        self.wheel.expanded = false;
                        self.wheel.progress = 0.0;
                        self.wheel.animating = false;
                    }
                    Err(error) => {
                        self.status = format!("Popup Toolbar: {error}");
                        return self.update_wheel(W::Home);
                    }
                }
                return self.wheel_shape();
            }
            W::Tick
                if self.wheel.active
                    && self.wheel.popup.is_none()
                    && self.wheel.animating
                    && !self.wheel.shape_pending =>
            {
                let step = 0.1;
                self.wheel.progress = if self.wheel.opening {
                    (self.wheel.progress + step).min(1.0)
                } else {
                    (self.wheel.progress - step).max(0.0)
                };
                if self.wheel.opening && self.wheel.progress >= 1.0 {
                    self.wheel.animating = false;
                }
                if !self.wheel.opening && self.wheel.progress <= 0.0 {
                    self.wheel.animating = false;
                    if let Some(id) = self.wheel.id {
                        self.wheel.resizing = true;
                        let anchor = self.wheel.anchor;
                        return iced::window::run(id, move |window| {
                            wheel::platform::resize(window, false, anchor)
                        })
                        .map(move |result| Message::Wheel(W::ResizeDone(id, false, result)));
                    }
                }
                return self.wheel_shape();
            }
            W::Group(group)
                if self.wheel.active
                    && self.wheel.popup.is_none()
                    && !self.wheel.opening_tool
                    && self.wheel.expanded
                    && !self.wheel.animating
                    && !self.wheel.resizing =>
            {
                self.wheel.selected_group = if self.wheel.selected_group == Some(group) {
                    None
                } else {
                    Some(group)
                };
                self.wheel.hovered = None;
                return self.wheel_shape();
            }
            W::RefreshShape
                if self.wheel.active
                    && self.wheel.popup.is_none()
                    && !self.wheel.opening_tool
                    && self.wheel.expanded
                    && !self.wheel.animating
                    && self.wheel.shaped_markers != self.wheel_markers() =>
            {
                return self.wheel_shape();
            }
            W::Hover(label)
                if self.wheel.active
                    && self.wheel.popup.is_none()
                    && !self.wheel.opening_tool
                    && self.wheel.expanded
                    && !self.wheel.animating
                    && !self.wheel.resizing =>
            {
                if self.wheel.hovered != label {
                    self.wheel.hovered = label;
                    return self.wheel_shape();
                }
            }
            W::OpenTool(tool, section)
                if self.wheel.active
                    && self.wheel.popup.is_none()
                    && !self.wheel.opening_tool
                    && !self.wheel.animating
                    && !self.wheel.resizing
                    && section.is_none_or(|section| section.tool() == tool) =>
            {
                self.wheel.hovered = None;
                if self
                    .wheel
                    .selected_group
                    .is_some_and(|group| group.tool() != tool)
                {
                    self.wheel.selected_group = None;
                }
                if let Some(id) = self.wheel.id {
                    self.wheel.opening_tool = true;
                    return iced::window::run(id, |window| {
                        let placement = wheel::platform::placement(window)?;
                        crate::tray::set_window_visible(window, false)?;
                        Ok(placement)
                    })
                    .map(move |result| Message::Wheel(W::ToolHidden(id, tool, section, result)));
                }
            }
            W::ToolHidden(id, tool, section, result)
                if self.wheel.active
                    && self.wheel.id == Some(id)
                    && self.wheel.popup.is_none()
                    && self.wheel.opening_tool
                    && section.is_none_or(|section| section.tool() == tool) =>
            {
                self.wheel.opening_tool = false;
                let placement = match result {
                    Ok(value) => value,
                    Err(error) => {
                        self.status = format!("Popup Toolbar: {error}");
                        return self.update_wheel(W::Home);
                    }
                };
                let width = if matches!(
                    tool,
                    Tool::Monitor
                        | Tool::Files
                        | Tool::Process
                        | Tool::Converter
                        | Tool::Windows
                        | Tool::Ram
                        | Tool::Ocr
                        | Tool::Macro
                ) {
                    1000.0
                } else {
                    600.0
                };
                let mut settings = iced::window::Settings {
                    size: iced::Size::new(1.0, 1.0),
                    position: iced::window::Position::Centered,
                    decorations: false,
                    exit_on_close_request: false,
                    ..Default::default()
                };
                settings.platform_specific.skip_taskbar = true;
                if self.wheel.pinned {
                    settings.level = iced::window::Level::AlwaysOnTop;
                }
                let (popup, open) = iced::window::open(settings);
                self.wheel.popup = Some(popup);
                self.wheel.popup_section = section;
                let network_select = match section {
                    Some(wheel::Section::Network(tab)) => {
                        self.update(Message::Network(network::Message::Tab(tab)))
                    }
                    _ => Task::none(),
                };
                let initialize = self.update(Message::Open(tool));
                let select = match section {
                    Some(wheel::Section::Storage(tab)) => {
                        self.update(Message::Storage(storage::Message::Tab(tab)))
                    }
                    _ => Task::none(),
                };
                let opened =
                    open.map(move |id| Message::Wheel(W::PopupOpened(id, placement, width)));
                return Task::batch([opened, network_select, initialize, select]);
            }
            W::PopupOpened(id, placement, width)
                if self.wheel.active && self.wheel.popup == Some(id) =>
            {
                return iced::window::run(id, move |window| {
                    wheel::platform::prepare_popup(window, placement, width)
                })
                .map(move |result| Message::Wheel(W::PopupReady(id, result)));
            }
            W::PopupReady(id, result) if self.wheel.active && self.wheel.popup == Some(id) => {
                if let Err(error) = result {
                    self.status = format!("Popup Toolbar: {error}");
                    return self.update_wheel(W::Home);
                }
            }
            W::Back if self.wheel.opening_tool => return Task::none(),
            W::Back if self.wheel.popup.is_some() => {
                let popup = self.wheel.popup.unwrap();
                let stop_tester = if self.tool == Some(Tool::Macro) {
                    self.macros
                        .update(macros::Message::TesterEnd)
                        .map(Message::Macro)
                } else {
                    Task::none()
                };
                return Task::batch([
                    iced::window::close(popup)
                        .chain(Task::done(Message::Wheel(W::PopupClosed(popup)))),
                    stop_tester,
                ]);
            }
            W::PopupClosed(popup) if self.wheel.active && self.wheel.popup == Some(popup) => {
                if self.tool == Some(Tool::Ocr) {
                    self.ocr.cancel_unstarted_capture();
                }
                if self.tool == Some(Tool::Clipboard) {
                    let _ = self.clipboard.update(clipboard::Message::Closed);
                }
                self.wheel.popup = None;
                self.wheel.popup_section = None;
                self.tool = None;
                self.modal_epoch = !self.modal_epoch;
                let show = self
                    .wheel
                    .id
                    .map(|id| {
                        iced::window::run(id, |window| {
                            crate::tray::set_window_visible(window, true)
                        })
                        .map(move |result| Message::Wheel(W::WheelShown(id, result)))
                    })
                    .unwrap_or_else(Task::none);
                return self.wheel_shape().chain(show);
            }
            W::WheelShown(id, Err(error)) if self.wheel.active && self.wheel.id == Some(id) => {
                self.status = format!("Cannot restore Popup Toolbar: {error}");
                return self.update_wheel(W::Home);
            }
            W::Back if self.wheel.active && !self.wheel.expanded => {
                return self.update_wheel(W::Home);
            }
            W::Back if self.wheel.active => return self.update_wheel(W::Toggle),
            W::CenterMove(position) if self.wheel.active => {
                let origin = self.wheel.center_origin;
                self.wheel.center_cursor = Some(position);
                if self.wheel.center_pressed {
                    if let Some(origin) = origin {
                        let dx = position.x - origin.x;
                        let dy = position.y - origin.y;
                        if dx * dx + dy * dy >= 25.0 {
                            self.wheel.center_pressed = false;
                            self.wheel.center_origin = None;
                            return self.update_wheel(W::Drag);
                        }
                    } else {
                        self.wheel.center_origin = Some(position);
                    }
                }
            }
            W::CenterDown if self.wheel.active && !self.wheel.resizing && !self.wheel.animating => {
                self.wheel.center_pressed = true;
                self.wheel.center_origin = self.wheel.center_cursor;
            }
            W::CenterUp if self.wheel.center_pressed => {
                self.wheel.center_pressed = false;
                self.wheel.center_origin = None;
                return self.update_wheel(W::Toggle);
            }
            W::CenterCancel => {
                self.wheel.center_pressed = false;
                self.wheel.center_origin = None;
                self.wheel.center_cursor = None;
            }
            W::Drag if self.wheel.active && !self.wheel.resizing && !self.wheel.animating => {
                if let Some(id) = self.wheel.id {
                    return iced::window::drag(id);
                }
            }
            W::Pin if self.wheel.active => {
                if let Some(id) = self.wheel.id {
                    self.wheel.pinned = !self.wheel.pinned;
                    return iced::window::set_level(
                        id,
                        if self.wheel.pinned {
                            iced::window::Level::AlwaysOnTop
                        } else {
                            iced::window::Level::Normal
                        },
                    );
                }
            }
            W::Stop(action) => {
                use wheel::Stop;
                let message = match action {
                    Stop::Assistant => Message::Assistant(assistant::Message::StopAll),
                    Stop::Launcher => Message::Launcher(launcher::Message::Stop),
                    Stop::Clipboard => Message::Clipboard(clipboard::Message::Watch(false)),
                    Stop::OcrDownload => Message::Ocr(ocr::Message::CancelDownload),
                    Stop::OcrCapture => Message::Ocr(ocr::Message::CancelCapture),
                    Stop::OcrOverlay => Message::Ocr(ocr::Message::StopOverlay),
                    Stop::OcrInpaint => Message::Ocr(ocr::Message::StopInpaint),
                    Stop::OcrInstall => Message::Ocr(ocr::Message::StopSdxlInstall),
                    Stop::Macro => Message::Macro(macros::Message::Stop),
                    Stop::Converter => Message::Converter(converter::Message::Stop),
                    Stop::ConverterInstall => Message::Converter(converter::Message::StopInstall),
                    Stop::Process => Message::Process(process::Message::StopBoost),
                    Stop::DiskScan => Message::Storage(storage::Message::StopScan),
                    Stop::TempCleanup => Message::Storage(storage::Message::TempStop),
                    Stop::WindowsCleanup => Message::Storage(storage::Message::Windows(
                        storage::windows_cleanup::Message::Stop,
                    )),
                    Stop::Recovery => Message::Storage(storage::Message::Recovery(
                        storage::recovery::Message::Stop,
                    )),
                };
                return self.update(message);
            }
            W::Home => {
                if self.tool == Some(Tool::Ocr) {
                    self.ocr.cancel_unstarted_capture();
                }
                if self.tool == Some(Tool::Clipboard) {
                    let _ = self.clipboard.update(clipboard::Message::Closed);
                }
                let popup = self.wheel.popup.take();
                let id = self.wheel.id.take();
                let maximize = self.wheel.main_maximized;
                let stop_tester = if self.tool == Some(Tool::Macro) {
                    self.macros
                        .update(macros::Message::TesterEnd)
                        .map(Message::Macro)
                } else {
                    Task::none()
                };
                self.tool = None;
                self.modal_epoch = !self.modal_epoch;
                self.wheel = wheel::State::default();
                let show = self
                    .main_window
                    .map(|id| {
                        let visible = iced::window::run(id, |window| {
                            crate::tray::set_window_visible(window, true)
                        })
                        .map(Message::WindowRestored);
                        if maximize {
                            visible.chain(iced::window::maximize(id, true))
                        } else {
                            visible
                        }
                    })
                    .unwrap_or_else(Task::none);
                return Task::batch([
                    id.map(iced::window::close).unwrap_or_else(Task::none),
                    popup.map(iced::window::close).unwrap_or_else(Task::none),
                    show,
                    stop_tester,
                ]);
            }
            W::Quit => return iced::exit(),
            _ => {}
        }
        Task::none()
    }
    #[cfg(not(windows))]
    fn update_wheel(&mut self, _: wheel::Message) -> Task<Message> {
        self.status = "Popup Toolbar currently requires Windows".into();
        Task::none()
    }

    pub(crate) fn force_full_redraw(&self) -> bool {
        if self.wheel.active && self.wheel.popup.is_none() {
            self.wheel.redraw_epoch
        } else {
            self.modal_epoch
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        if self.wheel.active && self.wheel.popup.is_none() {
            return wheel::view(&self.wheel, self.wheel_markers()).map(Message::Wheel);
        }
        let brand = container(ui::icon(include_bytes!("ui/icons/box.svg")))
            .width(43)
            .height(43)
            .center_x(43)
            .center_y(43)
            .style(ui::icon_box);
        let header = row![
            brand,
            column![
                row![text("KUtilities").size(22), text("EARLY ACCESS").size(9)].spacing(8),
                text("Rust-powered Windows productivity suite")
                    .size(13)
                    .color(ui::muted(&self.theme()))
            ]
            .spacing(4),
            iced::widget::Space::new().width(Length::Fill),
            button("Popup Toolbar")
                .on_press(Message::Wheel(wheel::Message::Enter))
                .style(ui::control)
                .padding(10),
            button(if self.thai { "TH" } else { "EN" })
                .on_press(Message::ToggleLanguage)
                .style(ui::control)
                .padding(10),
            button(if self.light { "Dark" } else { "Light" })
                .on_press(Message::ToggleTheme)
                .style(ui::control)
                .padding(10)
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let mut grid = column![].spacing(10);
        for group in TOOLS.chunks(3) {
            let mut cards = row![].spacing(10);
            for tool in group {
                let icon = container(ui::icon(tool.icon()))
                    .center_x(36)
                    .center_y(36)
                    .style(ui::icon_box);
                let top = row![
                    icon,
                    iced::widget::Space::new().width(Length::Fill),
                    text("↗").color(ui::muted(&self.theme()))
                ];
                let activity = if *tool == Tool::Launcher && self.launcher.searching() {
                    "● Searching"
                } else if *tool == Tool::Launcher && self.launcher.hotkey_enabled {
                    "● Shortcut active"
                } else if *tool == Tool::Clipboard && self.clipboard.watching {
                    "● Monitoring"
                } else if *tool == Tool::Clipboard && self.clipboard.working() {
                    "● Working"
                } else if *tool == Tool::Ocr && self.ocr.capturing() {
                    "● Selecting screen area"
                } else if *tool == Tool::Ocr && self.ocr.downloading {
                    "● Downloading OCR models"
                } else if *tool == Tool::Ocr && self.ocr.overlay_active() {
                    "● Screen translation active"
                } else if *tool == Tool::Ocr && self.ocr.sdxl_installing() {
                    "● SDXL setup"
                } else if *tool == Tool::Ocr && self.ocr.inpaint_active() {
                    "● SDXL inpainting"
                } else if *tool == Tool::Ocr && self.ocr.busy {
                    "● OCR task running"
                } else if *tool == Tool::Ai && self.assistant.requesting() {
                    "● AI request running"
                } else if *tool == Tool::Ai && self.assistant.active() {
                    "● AI service / setup active"
                } else if *tool == Tool::Macro && self.macros.clicking {
                    "● Auto Clicker running"
                } else if *tool == Tool::Macro && self.macros.running {
                    "● Mouse Pattern running"
                } else if *tool == Tool::Macro && self.macros.enabled {
                    "● Shortcut active"
                } else if *tool == Tool::Converter && self.converter.installing() {
                    "● Installing converter dependency"
                } else if *tool == Tool::Converter && self.converter.running {
                    "● Converting"
                } else if *tool == Tool::Process && self.process.boost_active {
                    "● Temporary boost active"
                } else if *tool == Tool::Files && self.storage.running() {
                    "● Running"
                } else if *tool == Tool::Network && self.network.running() {
                    "● Running"
                } else {
                    ""
                };
                let body = column![
                    top,
                    text(tool.title()).size(14),
                    text(if self.thai {
                        tool.thai_description()
                    } else {
                        tool.description()
                    })
                    .size(12)
                    .color(ui::muted(&self.theme())),
                    text(activity).size(10).color(
                        if *tool == Tool::Launcher
                            && self.launcher.hotkey_enabled
                            && !self.launcher.searching()
                        {
                            iced::Color::from_rgb8(84, 170, 235)
                        } else {
                            iced::Color::from_rgb8(87, 194, 129)
                        }
                    )
                ]
                .spacing(7);
                let card = button(container(body).width(Length::Fill).height(102))
                    .padding(17)
                    .style(ui::card)
                    .width(Length::Fill)
                    .on_press(Message::Open(*tool));
                let mut item = column![card].width(Length::Fill).spacing(5);
                if *tool == Tool::Ai && self.assistant.can_stop() {
                    item = item.push(
                        button("Stop AI activity")
                            .style(ui::control)
                            .padding(7)
                            .on_press(Message::Assistant(assistant::Message::StopAll)),
                    );
                }
                if *tool == Tool::Launcher && self.launcher.active() {
                    item = item.push(
                        button("Stop Launcher")
                            .style(ui::control)
                            .padding(7)
                            .on_press(Message::Launcher(launcher::Message::Stop)),
                    );
                }
                if *tool == Tool::Clipboard && self.clipboard.watching {
                    item = item.push(
                        button("Stop monitoring")
                            .style(ui::control)
                            .padding(7)
                            .on_press(Message::Clipboard(clipboard::Message::Watch(false))),
                    );
                }
                if *tool == Tool::Macro && (self.macros.enabled || self.macros.running) {
                    item = item.push(
                        button("Stop Macro")
                            .style(ui::control)
                            .padding(7)
                            .on_press(Message::Macro(macros::Message::Stop)),
                    );
                }
                if *tool == Tool::Ocr && self.ocr.downloading {
                    item = item.push(
                        button("Stop model download")
                            .style(ui::control)
                            .padding(7)
                            .on_press(Message::Ocr(ocr::Message::CancelDownload)),
                    );
                }
                if *tool == Tool::Ocr && self.ocr.capturing() {
                    item = item.push(
                        button("Cancel screen capture")
                            .style(ui::control)
                            .padding(7)
                            .on_press(Message::Ocr(ocr::Message::CancelCapture)),
                    );
                }
                if *tool == Tool::Ocr && self.ocr.overlay_stoppable() {
                    item = item.push(
                        button("Stop screen overlay")
                            .style(ui::control)
                            .padding(7)
                            .on_press(Message::Ocr(ocr::Message::StopOverlay)),
                    );
                }
                if *tool == Tool::Ocr && self.ocr.inpaint_stoppable() {
                    item = item.push(
                        button("Stop SDXL")
                            .style(ui::control)
                            .padding(7)
                            .on_press(Message::Ocr(ocr::Message::StopInpaint)),
                    );
                }
                if *tool == Tool::Ocr && self.ocr.sdxl_install_stoppable() {
                    item = item.push(
                        button("Stop SDXL setup")
                            .style(ui::control)
                            .padding(7)
                            .on_press(Message::Ocr(ocr::Message::StopSdxlInstall)),
                    );
                }
                if *tool == Tool::Converter && self.converter.running {
                    let stop = button("Stop conversion").style(ui::control).padding(7);
                    item = item.push(if self.converter.starting {
                        stop
                    } else {
                        stop.on_press(Message::Converter(converter::Message::Stop))
                    });
                }
                if *tool == Tool::Converter && self.converter.install_stoppable() {
                    item = item.push(
                        button("Stop installation")
                            .style(ui::control)
                            .padding(7)
                            .on_press(Message::Converter(converter::Message::StopInstall)),
                    );
                }
                if *tool == Tool::Process && self.process.boost_active {
                    let stop = button("Restore priority").style(ui::control).padding(7);
                    item = item.push(if self.process.busy {
                        stop
                    } else {
                        stop.on_press(Message::Process(process::Message::StopBoost))
                    });
                }
                if *tool == Tool::Files && self.storage.scanning() {
                    item = item.push(
                        button("Stop disk scan")
                            .style(ui::control)
                            .padding(7)
                            .on_press(Message::Storage(storage::Message::StopScan)),
                    );
                }
                if *tool == Tool::Files && self.storage.cleaning() {
                    item = item.push(
                        button("Stop temp cleanup")
                            .style(ui::control)
                            .padding(7)
                            .on_press(Message::Storage(storage::Message::TempStop)),
                    );
                }
                if *tool == Tool::Files && self.storage.windows_running() {
                    item = item.push(
                        button("Stop Windows cleanup")
                            .style(ui::control)
                            .padding(7)
                            .on_press(Message::Storage(storage::Message::Windows(
                                storage::windows_cleanup::Message::Stop,
                            ))),
                    );
                }
                if *tool == Tool::Files && self.storage.recovery_running() {
                    item = item.push(
                        button("Stop file recovery")
                            .style(ui::control)
                            .padding(7)
                            .on_press(Message::Storage(storage::Message::Recovery(
                                storage::recovery::Message::Stop,
                            ))),
                    );
                }
                cards = cards.push(item);
            }
            for _ in group.len()..3 {
                cards = cards.push(iced::widget::Space::new().width(Length::Fill));
            }
            grid = grid.push(cards);
        }
        let home = container(scrollable(column![header, text(&self.status).size(12), iced::widget::Space::new().height(20),
            text("✧  YOUR EVERYDAY TOOLKIT").size(11).color(ui::muted(&self.theme())),
            text("Everything you need,").size(42), text("one place.").size(42).color(ui::muted(&self.theme())),
            text(if self.thai { "เครื่องมือเล็ก ๆ ที่ช่วยให้ทุกวันของคุณง่ายขึ้น" } else { "Little tools to make every day easier" }).size(13).color(ui::muted(&self.theme())),
            iced::widget::Space::new().height(12), text(if self.thai { "เครื่องมือทั้งหมด" } else { "All tools" }).size(16),
            text(if self.thai { "เลือกเครื่องมือเพื่อเริ่มใช้งาน" } else { "Choose a tool to get started" }).size(12).color(ui::muted(&self.theme())), grid,
            text("Native preview — migration in progress. The existing desktop app remains available.").size(12).color(ui::muted(&self.theme()))]
            .spacing(10).padding(40))).width(Length::Fill).height(Length::Fill);
        if let Some(tool) = self.tool {
            let content: Element<'_, Message> = match tool {
                Tool::Launcher => launcher::view(&self.launcher).map(Message::Launcher),
                Tool::Clipboard => clipboard::view(&self.clipboard).map(Message::Clipboard),
                Tool::Network => network::view(&self.network).map(Message::Network),
                Tool::Monitor => monitor::view(&self.monitor).map(Message::Monitor),
                Tool::Files => storage::view(&self.storage).map(Message::Storage),
                Tool::Process => process::view(&self.process).map(Message::Process),
                Tool::Converter => converter::view(&self.converter).map(Message::Converter),
                Tool::Windows => windows::view(&self.windows).map(Message::Windows),
                Tool::Ram => ram::view(&self.ram).map(Message::Ram),
                Tool::Ai => assistant::view(&self.assistant).map(Message::Assistant),
                Tool::Ocr => ocr::view(&self.ocr).map(Message::Ocr),
                Tool::Macro => {
                    let section = match self.wheel.popup_section {
                        Some(wheel::Section::Macro(section)) if self.wheel.popup.is_some() => {
                            section
                        }
                        _ => macros::Section::All,
                    };
                    macros::view_section(&self.macros, section).map(Message::Macro)
                }
                Tool::Capture => column![
                    text("Open the Windows screen capture tool."),
                    button("Open screen capture")
                        .on_press(Message::Launch("screen-capture"))
                        .padding(12)
                ]
                .spacing(16)
                .into(),
            };
            let panel = container(
                column![
                    row![
                        container(ui::icon(tool.icon()))
                            .center_x(36)
                            .center_y(36)
                            .style(ui::icon_box),
                        column![
                            text(tool.title()).size(18),
                            text(if self.thai {
                                tool.thai_description()
                            } else {
                                tool.description()
                            })
                            .size(12)
                            .color(ui::muted(&self.theme()))
                        ]
                        .spacing(5),
                        iced::widget::Space::new().width(Length::Fill),
                        button(if self.thai { "TH" } else { "EN" })
                            .on_press(Message::ToggleLanguage)
                            .style(ui::control)
                            .padding(9),
                        button(if self.light { "Dark" } else { "Light" })
                            .on_press(Message::ToggleTheme)
                            .style(ui::control)
                            .padding(9),
                        button("×")
                            .on_press(Message::Close)
                            .style(ui::control)
                            .padding(9)
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    iced::widget::rule::horizontal(1),
                    scrollable(content).height(Length::Shrink),
                    text(&self.status).size(12)
                ]
                .spacing(16),
            )
            .padding(24)
            .max_height(780.0)
            .width(Length::Fill)
            .max_width(
                if matches!(
                    tool,
                    Tool::Monitor
                        | Tool::Files
                        | Tool::Process
                        | Tool::Converter
                        | Tool::Windows
                        | Tool::Ram
                        | Tool::Ocr
                        | Tool::Macro
                ) {
                    940.0
                } else {
                    540.0
                },
            )
            .style(ui::panel);
            if self.wheel.active && self.wheel.popup.is_some() {
                return container(panel)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .into();
            }
            // Block presses and scrolling before they reach home, even in the
            // empty space around the panel. The panel still receives events first.
            let backdrop = iced::widget::mouse_area(
                container(panel)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .padding(16)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .style(ui::modal_backdrop),
            )
            .on_press(Message::ModalBackdrop)
            .on_right_press(Message::ModalBackdrop)
            .on_middle_press(Message::ModalBackdrop)
            .on_scroll(|_| Message::ModalBackdrop);
            stack![home, iced::widget::opaque(backdrop)].into()
        } else {
            home.into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{App, Message, TOOLS, Tool};
    #[cfg(windows)]
    #[test]
    fn capture_status_stop_and_debug_do_not_expose_images() {
        use crate::wheel::{Message as W, Stop};
        let mut app = App::default();
        let (generation, token) = app.ocr.begin_capture().unwrap();
        assert!(
            app.wheel_markers()
                .iter()
                .any(|m| m.tool == Tool::Ocr && m.stop == Some(Stop::OcrCapture))
        );
        let data = super::CapturedImage(Ok(Some(std::sync::Arc::new(
            kutilities_screen_capture::Captured {
                rect: kutilities_screen_capture::Rect {
                    x: 0,
                    y: 0,
                    width: 10,
                    height: 10,
                },
                png: vec![17, 42, 99],
            },
        ))));
        assert!(!format!("{data:?}").contains("17"));
        let _ = app.update(Message::Wheel(W::Stop(Stop::OcrCapture)));
        assert!(token.cancelled());
        let _ = app.ocr.finish_capture(generation, data.0);
        assert!(!app.ocr.capturing());
    }
    #[cfg(windows)]
    #[test]
    fn converter_install_stays_visible_after_closing_and_has_its_own_stop() {
        use crate::wheel::{Message as W, Stop};
        use kutilities_platform_windows::installer::Package;
        let mut app = App::default();
        app.tool = Some(Tool::Converter);
        let _ = app.update(Message::Converter(
            crate::features::converter::Message::EnginesLoaded(Ok((false, true))),
        ));
        let _unpolled = app.update(Message::Converter(
            crate::features::converter::Message::Install(Package::Ffmpeg),
        ));
        assert!(app.converter.install_stoppable());
        let _ = app.update(Message::Close);
        assert!(app.converter.installing());
        assert!(
            app.wheel_markers()
                .iter()
                .any(|marker| marker.tool == Tool::Converter
                    && marker.stop == Some(Stop::ConverterInstall))
        );
        let _ = app.update(Message::Wheel(W::Stop(Stop::ConverterInstall)));
        assert!(!app.converter.install_stoppable() && app.converter.installing());
        let _ = app.update(Message::Converter(
            crate::features::converter::Message::InstallFinished(
                Package::Ffmpeg,
                Err("cancelled".into()),
            ),
        ));
        assert!(!app.converter.installing());
    }
    #[cfg(windows)]
    #[test]
    fn wheel_overlay_starts_capture_and_restores_only_the_current_window() {
        let mut app = App::default();
        let id = iced::window::Id::unique();
        app.wheel.active = true;
        app.wheel.id = Some(id);
        app.wheel.selected_group = Some(crate::wheel::Group::Ocr);
        let _task = app.update(Message::Wheel(crate::wheel::Message::StartOcrOverlay));
        assert!(app.ocr.capturing());
        assert!(app.capture_window_current(id, None));
        app.tool = Some(Tool::Clipboard);
        assert!(!app.capture_window_current(id, None));
        app.ocr.cancel_unstarted_capture();
        assert!(!app.ocr.capturing());
    }
    #[cfg(windows)]
    #[test]
    fn selected_image_enters_ocr_and_hide_failures_are_recoverable() {
        let mut app = App::default();
        let id = iced::window::Id::unique();
        app.main_window = Some(id);
        app.tool = Some(Tool::Ocr);
        let (generation, _) = app.ocr.begin_capture().unwrap();
        let _ = app.update(Message::OcrCaptureHidden(
            id,
            generation,
            Some(Tool::Ocr),
            Err("cannot hide".into()),
        ));
        assert!(!app.ocr.capturing() && !app.ocr.busy);
        let (generation, _) = app.ocr.begin_capture().unwrap();
        let _ = app.update(Message::OcrCaptureHidden(
            id,
            generation,
            Some(Tool::Ocr),
            Ok(true),
        ));
        let _ = app.update(Message::OcrCaptured(
            id,
            generation,
            Some(Tool::Ocr),
            true,
            super::CapturedImage(Ok(Some(std::sync::Arc::new(
                kutilities_screen_capture::Captured {
                    rect: kutilities_screen_capture::Rect {
                        x: 0,
                        y: 0,
                        width: 10,
                        height: 10,
                    },
                    png: vec![1, 2, 3],
                },
            )))),
        ));
        assert!(!app.ocr.capturing());
        assert!(app.ocr.busy, "accepted image should start OCR");
    }
    #[test]
    fn closing_ocr_cancels_pending_selection_but_preserves_started_capture() {
        let mut app = App::default();
        app.tool = Some(Tool::Ocr);
        let (_, pending) = app.ocr.begin_capture().unwrap();
        let _ = app.update(Message::Close);
        assert!(pending.cancelled() && !app.ocr.capturing());
        app.tool = Some(Tool::Ocr);
        let (generation, active) = app.ocr.begin_capture().unwrap();
        assert!(app.ocr.start_capture_worker(generation).is_some());
        let _ = app.update(Message::Close);
        assert!(app.ocr.capturing() && !active.cancelled());
        let _ = app.ocr.finish_capture(generation, Ok(None));
    }
    #[test]
    fn explicit_launcher_hotkey_switches_tool_without_changing_other_state() {
        let mut app = App::default();
        app.tool = Some(Tool::Clipboard);
        app.launcher.hotkey_enabled = true;
        let _ = app.update(Message::Launcher(
            crate::features::launcher::Message::HotkeyTriggered,
        ));
        assert_eq!(app.tool, Some(Tool::Launcher));
    }
    #[test]
    fn launcher_hotkey_is_ignored_during_input_testing() {
        let mut app = App::default();
        app.tool = Some(Tool::Macro);
        app.macros.testing = true;
        app.launcher.hotkey_enabled = true;
        let _ = app.update(Message::Launcher(
            crate::features::launcher::Message::HotkeyTriggered,
        ));
        assert_eq!(app.tool, Some(Tool::Macro));
    }
    #[test]
    fn open_tool_cannot_be_replaced_until_the_current_modal_closes() {
        let mut app = App::default();
        app.tool = Some(Tool::Windows);
        let _ = app.update(Message::Open(Tool::Ocr));
        assert_eq!(app.tool, Some(Tool::Windows));
        let _ = app.update(Message::ModalBackdrop);
        assert_eq!(app.tool, Some(Tool::Windows));
        let _ = app.update(Message::Close);
        let _ = app.update(Message::Open(Tool::Ocr));
        assert_eq!(app.tool, Some(Tool::Ocr));
    }
    #[test]
    fn closed_process_panel_does_not_start_full_snapshot_even_with_boost() {
        let mut app = App::default();
        app.process.boost_active = true;
        let _ = app.update(Message::Process(crate::features::process::Message::Refresh));
        assert!(!app.process.busy);
        app.tool = Some(Tool::Process);
        let _pending = app.update(Message::Process(crate::features::process::Message::Refresh));
        assert!(app.process.busy);
    }
    #[cfg(windows)]
    #[test]
    fn center_click_and_drag_are_distinct_even_when_pinned() {
        use crate::wheel::Message as W;
        let mut app = App::default();
        app.wheel.active = true;
        app.wheel.expanded = true;
        app.wheel.progress = 1.0;
        app.wheel.pinned = true;
        app.wheel.id = Some(iced::window::Id::unique());
        let _ = app.update(Message::Wheel(W::CenterMove(iced::Point::new(20.0, 20.0))));
        let _ = app.update(Message::Wheel(W::CenterDown));
        let _ = app.update(Message::Wheel(W::CenterMove(iced::Point::new(30.0, 20.0))));
        assert!(!app.wheel.center_pressed);
        let _ = app.update(Message::Wheel(W::CenterUp));
        assert!(!app.wheel.animating, "drag must not toggle the wheel");
        let _ = app.update(Message::Wheel(W::CenterDown));
        let _ = app.update(Message::Wheel(W::CenterUp));
        assert!(app.wheel.animating, "click should collapse the wheel");
    }
    #[cfg(windows)]
    #[test]
    fn changing_window_shape_invalidates_the_software_frame() {
        let mut app = App::default();
        let id = iced::window::Id::unique();
        app.wheel.id = Some(id);
        app.wheel.active = true;
        app.wheel.shape_pending = true;
        let before = crate::ui::application(&app, &iced::Theme::Dark).background_color;
        let _ = app.update(Message::Wheel(crate::wheel::Message::ShapeDone(id, Ok(()))));
        let after = crate::ui::application(&app, &iced::Theme::Dark).background_color;
        assert_ne!(before, after);
        assert_eq!((before.r * 255.0) as u8, (after.r * 255.0) as u8);
    }

    #[cfg(windows)]
    #[test]
    fn wheel_back_returns_to_current_group_without_replaying_previous_tools() {
        use crate::wheel::Message as W;
        let mut app = App::default();
        app.wheel.active = true;
        app.wheel.expanded = true;
        app.wheel.progress = 1.0;
        app.wheel.id = Some(iced::window::Id::unique());
        app.wheel.selected_group = Some(crate::wheel::Group::Files);
        let popup = iced::window::Id::unique();
        app.wheel.popup = Some(popup);
        app.tool = Some(Tool::Files);
        let _ = app.update(Message::Wheel(W::PopupClosed(popup)));
        assert_eq!(app.wheel.selected_group, Some(crate::wheel::Group::Files));
        assert!(app.wheel.popup.is_none());
        app.wheel.shape_pending = false;
        let _ = app.update(Message::Wheel(W::Back));
        assert!(app.wheel.selected_group.is_none());
        app.wheel.selected_group = Some(crate::wheel::Group::Files);
        app.wheel.shape_pending = false;
        let _ = app.update(Message::Wheel(W::OpenTool(Tool::Network, None)));
        assert!(
            app.wheel.selected_group.is_none(),
            "opening another tool must clear the previous group"
        );
    }

    #[cfg(windows)]
    #[test]
    fn stale_wheel_callbacks_cannot_reopen_a_closed_toolbar() {
        use crate::wheel::Message as W;
        let mut app = App::default();
        let old = iced::window::Id::unique();
        let _ = app.update(Message::Wheel(W::MainHidden(old, Ok(false))));
        let placement = crate::wheel::Placement {
            area: crate::wheel::WorkArea {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            scale: 1.0,
        };
        let _ = app.update(Message::Wheel(W::ToolHidden(
            old,
            Tool::Network,
            None,
            Ok(placement),
        )));
        assert!(!app.wheel.active);
        assert!(app.wheel.popup.is_none());
        app.wheel.active = true;
        app.wheel.pending_open = true;
        app.wheel.id = Some(iced::window::Id::unique());
        let _ = app.update(Message::Wheel(W::MainHidden(old, Ok(true))));
        let _ = app.update(Message::Wheel(W::ToolHidden(
            old,
            Tool::Network,
            None,
            Ok(placement),
        )));
        assert!(app.wheel.pending_open);
        assert!(!app.wheel.main_maximized);
        assert!(app.wheel.popup.is_none());
    }
    #[test]
    fn wheel_status_and_stop_are_scoped_to_the_selected_tool() {
        use crate::wheel::{Message as W, Stop};
        let mut app = App::default();
        app.clipboard.watching = true;
        app.network.busy = true;
        app.macros.enabled = true;
        let _ = app
            .assistant
            .update(crate::features::assistant::Message::Server(
                crate::features::assistant::ServerAction::Start,
            ));
        let markers = app.wheel_markers();
        assert!(
            markers
                .iter()
                .any(|m| m.tool == Tool::Clipboard && m.stop == Some(Stop::Clipboard))
        );
        assert!(
            markers
                .iter()
                .any(|m| m.tool == Tool::Network && m.stop.is_none())
        );
        assert!(markers.iter().any(|m| m.tool == Tool::Macro && m.standby));
        assert!(
            markers
                .iter()
                .any(|m| m.tool == Tool::Ai && m.stop == Some(Stop::Assistant))
        );
        let _ = app.update(Message::Wheel(W::Stop(Stop::Clipboard)));
        assert!(!app.clipboard.watching);
        assert!(app.network.busy);
        assert!(app.macros.enabled);
        let _ = app.update(Message::Wheel(W::Stop(Stop::Assistant)));
        assert!(!app.assistant.can_stop());
        assert!(app.macros.enabled);
    }
    #[cfg(windows)]
    #[test]
    fn macro_wheel_opens_the_chosen_section_and_back_keeps_only_its_group() {
        use crate::wheel::{Group, Message as W, Placement, Section, WorkArea};
        let mut app = App::default();
        let wheel = iced::window::Id::unique();
        app.wheel.active = true;
        app.wheel.expanded = true;
        app.wheel.progress = 1.0;
        app.wheel.id = Some(wheel);
        app.wheel.selected_group = Some(Group::Files);
        let _ = app.update(Message::Wheel(W::Group(Group::Macro)));
        assert_eq!(app.wheel.selected_group, Some(Group::Macro));
        let placement = Placement {
            area: WorkArea {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            scale: 1.0,
        };
        let selected = Section::Macro(crate::features::macros::Section::Clicker);
        let _ = app.update(Message::Wheel(W::OpenTool(Tool::Macro, Some(selected))));
        assert!(app.wheel.opening_tool);
        let _ = app.update(Message::Wheel(W::Group(Group::Files)));
        assert_eq!(app.wheel.selected_group, Some(Group::Macro));
        let _ = app.update(Message::Wheel(W::ToolHidden(
            wheel,
            Tool::Macro,
            Some(selected),
            Ok(placement),
        )));
        assert_eq!(app.wheel.popup_section, Some(selected));
        let popup = app.wheel.popup.unwrap();
        let _ = app.update(Message::Wheel(W::Group(Group::Files)));
        assert_eq!(app.wheel.selected_group, Some(Group::Macro));
        let _ = app.update(Message::Wheel(W::PopupClosed(popup)));
        assert!(app.wheel.popup_section.is_none());
        assert_eq!(app.wheel.selected_group, Some(Group::Macro));
        app.wheel.shape_pending = false;
        let _ = app.update(Message::Wheel(W::Back));
        assert!(app.wheel.selected_group.is_none());
    }
    #[cfg(windows)]
    #[test]
    fn macro_section_cannot_be_opened_under_a_different_tool() {
        use crate::wheel::{Message as W, Section};
        let mut app = App::default();
        app.wheel.active = true;
        app.wheel.id = Some(iced::window::Id::unique());
        let wrong = Section::Macro(crate::features::macros::Section::Keyboard);
        let _ = app.update(Message::Wheel(W::OpenTool(Tool::Files, Some(wrong))));
        assert!(app.wheel.popup.is_none());
    }
    #[cfg(windows)]
    #[test]
    fn network_wheel_selects_firewall_without_returning_to_old_group() {
        use crate::wheel::{Group, Message as W, Placement, Section, WorkArea};
        let mut app = App::default();
        let id = iced::window::Id::unique();
        app.wheel.active = true;
        app.wheel.expanded = true;
        app.wheel.progress = 1.0;
        app.wheel.id = Some(id);
        app.wheel.selected_group = Some(Group::Macro);
        let _ = app.update(Message::Wheel(W::Group(Group::Network)));
        assert_eq!(app.wheel.selected_group, Some(Group::Network));
        let section = Section::Network(crate::features::network::Tab::Firewall);
        let _ = app.update(Message::Wheel(W::OpenTool(Tool::Network, Some(section))));
        let placement = Placement {
            area: WorkArea {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            scale: 1.0,
        };
        let _ = app.update(Message::Wheel(W::ToolHidden(
            id,
            Tool::Network,
            Some(section),
            Ok(placement),
        )));
        assert_eq!(app.wheel.popup_section, Some(section));
        assert!(app.network.running());
        let popup = app.wheel.popup.unwrap();
        let _ = app.update(Message::Wheel(W::PopupClosed(popup)));
        assert_eq!(app.wheel.selected_group, Some(Group::Network));
        app.wheel.shape_pending = false;
        let _ = app.update(Message::Wheel(W::Back));
        assert!(app.wheel.selected_group.is_none());
    }
    #[cfg(windows)]
    #[test]
    fn closing_macro_wheel_popup_ends_input_test_without_disabling_shortcuts() {
        use crate::wheel::Message as W;
        let mut app = App::default();
        app.wheel.active = true;
        app.wheel.id = Some(iced::window::Id::unique());
        app.wheel.popup = Some(iced::window::Id::unique());
        app.tool = Some(Tool::Macro);
        app.macros.testing = true;
        app.macros.enabled = true;
        let _ = app.update(Message::Wheel(W::Back));
        assert!(!app.macros.testing);
        assert!(app.macros.enabled);
    }
    #[cfg(windows)]
    #[test]
    fn restoring_main_window_does_not_hide_a_wheel_failure() {
        let mut app = App::default();
        app.status = "Popup Toolbar: test failure".into();
        let _ = app.update(Message::WindowRestored(Ok(())));
        assert_eq!(app.status, "Popup Toolbar: test failure");
    }

    #[test]
    fn closing_and_reopening_preserves_clipboard_text() {
        let mut app = App::default();
        let _ = app.update(Message::Open(Tool::Clipboard));
        let _ = app.update(Message::Clipboard(
            crate::features::clipboard::Message::SetText("sample".into()),
        ));
        let _ = app.update(Message::Close);
        let _ = app.update(Message::Open(Tool::Clipboard));
        assert_eq!(app.clipboard.text, "sample");
    }

    #[test]
    fn model_download_remains_visible_and_can_be_cancelled_after_closing_panel() {
        let mut app = App::default();
        let _ = app.update(Message::Open(Tool::Ocr));
        let _ = app.update(Message::Ocr(crate::features::ocr::Message::DownloadModels));
        assert!(app.ocr.downloading);
        let _ = app.update(Message::Close);
        let _ = app.update(Message::Ocr(crate::features::ocr::Message::CancelDownload));
        let _ = app.update(Message::Ocr(
            crate::features::ocr::Message::DownloadFinished(Err("cancelled".into())),
        ));
        assert!(!app.ocr.downloading);
    }

    #[test]
    fn clipboard_monitoring_continues_when_the_panel_is_closed_and_can_stop() {
        let mut app = App::default();
        let _ = app.update(Message::Open(Tool::Clipboard));
        let _ = app.update(Message::Clipboard(
            crate::features::clipboard::Message::Watch(true),
        ));
        let active = app.clipboard.watch_generation;
        let _ = app.update(Message::Close);
        assert!(app.clipboard.watching);
        let _ = app.update(Message::Clipboard(
            crate::features::clipboard::Message::Watch(false),
        ));
        assert!(!app.clipboard.watching);
        let _ = app.update(Message::Clipboard(
            crate::features::clipboard::Message::WatchFinished(active, 42, Ok(true)),
        ));
        assert_eq!(app.clipboard.last_sequence, None);
    }

    #[test]
    fn every_tool_has_a_unique_title() {
        for (index, tool) in TOOLS.iter().enumerate() {
            assert!(
                !TOOLS[index + 1..]
                    .iter()
                    .any(|other| other.title() == tool.title())
            );
        }
    }
    #[test]
    fn closing_macro_panel_ends_focused_input_test() {
        let mut app = App::default();
        let _ = app.update(Message::Open(Tool::Macro));
        app.macros.testing = true;
        let _ = app.update(Message::Close);
        assert!(!app.macros.testing);
    }
}
