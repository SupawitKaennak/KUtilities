//! Native automation controls built on the shared Rust input engine.
use crate::ui;
use iced::{
    Element, Length, Task,
    widget::{button, checkbox, column, container, pick_list, row, scrollable, text, text_input},
};
use kutilities_automation::{
    Automation, RecordingOptions,
    shortcuts::{
        ChordKeys, Shortcut,
        shortcut_capture::{self, ShortcutCapture},
    },
};
use std::sync::{Arc, Mutex};
mod input_test;
mod keyboard;
const MAX_BINDINGS: usize = 103;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
}
impl std::fmt::Display for MouseButton {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Left => "Left",
            Self::Right => "Right",
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Clicker,
    Record,
    Play,
    Pattern(u8),
}
impl Slot {
    fn index(self) -> usize {
        match self {
            Self::Clicker => 0,
            Self::Record => 1,
            Self::Play => 2,
            Self::Pattern(id) => 3 + usize::from(id),
        }
    }
    fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Clicker,
            1 => Self::Record,
            2 => Self::Play,
            _ => Self::Pattern((index - 3) as u8),
        }
    }
}
type Bindings = [Option<Shortcut>; MAX_BINDINGS];

#[derive(Clone, Debug)]
struct ClickSettings {
    interval: u64,
    count: u64,
    button: MouseButton,
}
fn click_settings(
    interval: &str,
    count: &str,
    button: MouseButton,
) -> Result<ClickSettings, String> {
    let interval = interval
        .parse::<u64>()
        .ok()
        .filter(|n| (1..=60_000).contains(n))
        .ok_or("Interval must be between 1 and 60,000 ms")?;
    let count = count
        .parse::<u64>()
        .ok()
        .filter(|n| (1..=10_000).contains(n))
        .ok_or("Click count must be between 1 and 10,000")?;
    Ok(ClickSettings {
        interval,
        count,
        button,
    })
}
fn playback_settings(repeats: &str, delay: &str) -> Result<(u32, u64), String> {
    let repeats = repeats
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=100).contains(n))
        .ok_or("Repeats must be between 1 and 100")?;
    let delay = delay
        .parse::<u64>()
        .ok()
        .filter(|n| *n <= 60_000)
        .ok_or("Repeat delay must be between 0 and 60,000 ms")?;
    Ok((repeats, delay))
}
fn validate_bindings(bindings: &Bindings) -> Result<(), String> {
    let values: Vec<_> = bindings.iter().flatten().copied().collect();
    for (i, value) in values.iter().enumerate() {
        if !value.valid() || values[..i].iter().any(|old| old.conflicts(*value)) {
            return Err("Shortcuts must be valid and must not overlap".into());
        }
    }
    Ok(())
}
fn launcher_shortcut() -> Shortcut {
    Shortcut {
        key: 0x20,
        modifiers: 6,
        keys: ChordKeys::default(),
        hid: None,
    }
}
fn conflicts_with_launcher(bindings: &Bindings) -> bool {
    bindings
        .iter()
        .flatten()
        .any(|shortcut| shortcut.conflicts(launcher_shortcut()))
}
fn exclude_control_buttons(mut options: RecordingOptions, bindings: &Bindings) -> RecordingOptions {
    for shortcut in bindings.iter().flatten() {
        for code in shortcut.codes() {
            match code {
                1 => options.mouse_left = false,
                2 => options.mouse_right = false,
                4 => options.mouse_middle = false,
                _ => {}
            }
        }
    }
    options.keys.clear();
    options
}
#[derive(Clone)]
struct RuntimeSettings {
    click: Option<ClickSettings>,
    options: RecordingOptions,
    playback: Option<(u32, u64)>,
    patterns: std::collections::HashMap<u8, kutilities_automation::KeyPattern>,
    keyboard_playback: Option<(u32, u64)>,
}
impl Default for RuntimeSettings {
    fn default() -> Self {
        Self {
            click: None,
            options: RecordingOptions {
                keys: vec![],
                mouse_left: true,
                mouse_right: true,
                mouse_middle: false,
                mouse_move: true,
            },
            playback: Some((1, 1000)),
            patterns: Default::default(),
            keyboard_playback: Some((1, 1000)),
        }
    }
}
#[cfg(windows)]
struct ListenerState {
    bindings: Bindings,
    listener: Option<kutilities_automation::shortcuts::Listener>,
}
#[cfg(windows)]
impl Default for ListenerState {
    fn default() -> Self {
        Self {
            bindings: [None; MAX_BINDINGS],
            listener: None,
        }
    }
}
#[cfg(windows)]
#[derive(Default)]
struct Controller {
    engine: Arc<Automation>,
    settings: Arc<Mutex<RuntimeSettings>>,
    blocked: Arc<std::sync::atomic::AtomicBool>,
    launcher_reserved: Arc<std::sync::atomic::AtomicBool>,
    listener: Mutex<ListenerState>,
}
#[cfg(windows)]
#[derive(Clone)]
pub struct LauncherReservation(Arc<Controller>);
#[cfg(windows)]
impl LauncherReservation {
    pub fn set(&self, enabled: bool) -> Result<(), String> {
        let current = self.0.listener.lock().map_err(|e| e.to_string())?;
        if enabled && conflicts_with_launcher(&current.bindings) {
            return Err("Launcher shortcut conflicts with an active Macro shortcut".into());
        }
        self.0
            .launcher_reserved
            .store(enabled, std::sync::atomic::Ordering::Release);
        Ok(())
    }
}
#[cfg(windows)]
impl Controller {
    fn spawn(
        &self,
        bindings: Bindings,
    ) -> Result<Option<kutilities_automation::shortcuts::Listener>, String> {
        let active: Vec<_> = bindings
            .iter()
            .enumerate()
            .filter_map(|(index, key)| key.map(|key| (Slot::from_index(index), key)))
            .collect();
        if active.is_empty() {
            return Ok(None);
        }
        let keys = active.iter().map(|(_, key)| *key).collect();
        let engine = Arc::clone(&self.engine);
        let settings = Arc::clone(&self.settings);
        let blocked = Arc::clone(&self.blocked);
        let launcher_reserved = Arc::clone(&self.launcher_reserved);
        let listener = kutilities_automation::shortcuts::Listener::start(keys, move |index| {
            if blocked.load(std::sync::atomic::Ordering::Acquire) {
                return;
            }
            let Some((slot, shortcut)) = active.get(index) else {
                return;
            };
            if launcher_reserved.load(std::sync::atomic::Ordering::Acquire)
                && shortcut.conflicts(launcher_shortcut())
            {
                return;
            }
            let mode = engine.status().mode;
            if matches!(
                (slot, mode),
                (Slot::Clicker, "clicking") | (Slot::Record, "recording") | (Slot::Play, "playing")
            ) {
                engine.stop();
                return;
            }
            if mode != "idle" {
                engine.set_error(Some("Stop the active automation first".into()));
                return;
            }
            let config = match settings.lock() {
                Ok(value) => value.clone(),
                Err(_) => {
                    engine.set_error(Some("Automation settings are unavailable".into()));
                    return;
                }
            };
            let result = match slot {
                Slot::Clicker => config
                    .click
                    .ok_or("Check Auto Clicker settings".to_string())
                    .and_then(|s| {
                        engine.start_clicker_with_delay(
                            s.interval,
                            s.count,
                            match s.button {
                                MouseButton::Left => "left",
                                MouseButton::Right => "right",
                            },
                            std::time::Duration::ZERO,
                        )
                    }),
                Slot::Record => {
                    let options = exclude_control_buttons(config.options, &bindings);
                    options
                        .validate()
                        .and_then(|()| engine.start_recording(options))
                }
                Slot::Play => config
                    .playback
                    .ok_or("Check Mouse Pattern playback settings".to_string())
                    .and_then(|(repeats, delay)| engine.start_playback(repeats, delay)),
                Slot::Pattern(id) => {
                    let reserved: Vec<_> = bindings
                        .iter()
                        .flatten()
                        .flat_map(|binding| {
                            let mut keys = binding.reserved_codes();
                            if let Some(vk) = binding
                                .hid
                                .filter(|h| h.is_raw_keyboard())
                                .and_then(|h| h.virtual_key)
                                .filter(|v| *v < 256)
                            {
                                keys.push(vk as u8);
                            }
                            keys
                        })
                        .collect();
                    config
                        .patterns
                        .get(id)
                        .ok_or("Check Keyboard Pattern settings".to_string())
                        .and_then(|pattern| {
                            if pattern.keys.iter().any(|key| reserved.contains(key)) {
                                return Err("Pattern keys conflict with a shortcut".into());
                            }
                            let (repeats, delay) = config
                                .keyboard_playback
                                .ok_or("Check Keyboard playback settings")?;
                            let mut trigger: Vec<i32> = shortcut
                                .codes()
                                .into_iter()
                                .filter(|key| *key < 256)
                                .map(i32::from)
                                .collect();
                            if let Some(vk) = shortcut.hid.and_then(|h| h.virtual_key) {
                                trigger.push(i32::from(vk));
                            }
                            engine.start_patterns_shortcut(
                                std::slice::from_ref(pattern),
                                repeats,
                                delay,
                                trigger,
                            )
                        })
                }
            };
            if let Err(error) = result {
                engine.set_error(Some(error));
            }
        })?;
        Ok(Some(listener))
    }
    /// Reconfiguration is serialized and restores the previous listener if installation fails.
    fn configure(&self, next: Bindings) -> (Bindings, Result<(), String>) {
        if let Err(error) = validate_bindings(&next) {
            return (self.bindings(), Err(error));
        }
        let mut current = match self.listener.lock() {
            Ok(value) => value,
            Err(e) => return ([None; MAX_BINDINGS], Err(e.to_string())),
        };
        let previous = current.bindings;
        if self
            .launcher_reserved
            .load(std::sync::atomic::Ordering::Acquire)
            && conflicts_with_launcher(&next)
        {
            return (
                previous,
                Err("Shortcut conflicts with the active Launcher shortcut".into()),
            );
        }
        self.blocked
            .store(true, std::sync::atomic::Ordering::Release);
        struct Unblock<'a>(&'a std::sync::atomic::AtomicBool);
        impl Drop for Unblock<'_> {
            fn drop(&mut self) {
                self.0.store(false, std::sync::atomic::Ordering::Release);
            }
        }
        let _unblock = Unblock(&self.blocked);
        if self.engine.status().mode != "idle" {
            return (
                previous,
                Err("Stop the active automation before changing shortcuts".into()),
            );
        }
        if let Some(listener) = current.listener.as_mut() {
            if let Err(error) = listener.stop() {
                return (previous, Err(error));
            }
        }
        current.listener = None;
        // A callback may have started just before blocking was set. Wait for
        // the old listener to exit before checking the engine a second time.
        if self.engine.status().mode != "idle" {
            return match self.spawn(previous) {
                Ok(listener) => {
                    current.listener = listener;
                    (
                        previous,
                        Err("Stop the active automation before changing shortcuts".into()),
                    )
                }
                Err(error) => {
                    current.bindings = [None; MAX_BINDINGS];
                    (
                        [None; MAX_BINDINGS],
                        Err(format!("Could not restore shortcuts: {error}")),
                    )
                }
            };
        }
        match self.spawn(next) {
            Ok(listener) => {
                current.bindings = next;
                current.listener = listener;
                (next, Ok(()))
            }
            Err(error) => match self.spawn(previous) {
                Ok(listener) => {
                    current.bindings = previous;
                    current.listener = listener;
                    (previous, Err(error))
                }
                Err(restore) => {
                    current.bindings = [None; MAX_BINDINGS];
                    (
                        [None; MAX_BINDINGS],
                        Err(format!(
                            "{error}; restoring previous shortcuts failed: {restore}"
                        )),
                    )
                }
            },
        }
    }
    fn bindings(&self) -> Bindings {
        self.listener
            .lock()
            .map(|value| value.bindings)
            .unwrap_or([None; MAX_BINDINGS])
    }
    fn stop(&self) -> Result<(), String> {
        self.blocked
            .store(true, std::sync::atomic::Ordering::Release);
        // Clear the callback's settings, unregister and join the listener, then
        // stop the worker. A callback already in progress cannot restart it.
        if let Ok(mut value) = self.settings.lock() {
            value.click = None;
            value.playback = None;
        }
        let mut state = self.listener.lock().map_err(|e| e.to_string())?;
        let result = if let Some(listener) = state.listener.as_mut() {
            listener.stop()
        } else {
            Ok(())
        };
        self.engine.stop();
        result?;
        state.listener = None;
        state.bindings = [None; MAX_BINDINGS];
        Ok(())
    }
}
#[cfg(windows)]
impl Drop for Controller {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Keyboard(keyboard::Message),
    Interval(String),
    Count(String),
    Button(MouseButton),
    Repeats(String),
    Delay(String),
    Left(bool),
    Right(bool),
    Middle(bool),
    Move(bool),
    Detect(Slot, bool),
    DetectionStarted(Result<u64, String>),
    Tick,
    Installed(Bindings, Result<(), String>),
    Stop,
    Stopped(Result<(), String>),
    File(bool),
    FileFinished(Result<Option<String>, String>),
    KeyboardFile(bool),
    KeyboardFileFinished(Result<KeyboardFileResult, String>),
    ChoosePatternIcon(u8),
    ClearPatternIcon(u8),
    PatternIconLoaded(u8, Result<Option<IconData>, String>),
    TesterStart,
    TesterSuspended(Bindings, Bindings, Result<(), String>),
    TesterEnd,
    TesterRestored(Bindings, Result<(), String>),
    TesterEvent(InputEvent),
}
#[derive(Clone)]
pub struct InputEvent(pub iced::Event);
impl std::fmt::Debug for InputEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("InputEvent([REDACTED])")
    }
}
#[derive(Clone)]
pub struct IconData(String);
impl std::fmt::Debug for IconData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("IconData([REDACTED])")
    }
}
#[derive(Clone)]
pub enum KeyboardFileResult {
    Saved,
    Loaded(Vec<kutilities_automation::pattern_file::SavedPattern>),
    Cancelled,
}
impl std::fmt::Debug for KeyboardFileResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeyboardFileResult([REDACTED])")
    }
}
#[cfg(windows)]
pub struct State {
    keyboard: keyboard::State,
    tester: input_test::State,
    pub testing: bool,
    tester_wanted: bool,
    suspended: Option<Bindings>,
    controller: Arc<Controller>,
    capture: Arc<ShortcutCapture>,
    capture_id: Option<u64>,
    capture_slot: Option<Slot>,
    starting: bool,
    installing: bool,
    stopping: bool,
    file_busy: bool,
    pub enabled: bool,
    pub clicking: bool,
    pub running: bool,
    mode: &'static str,
    completed: u64,
    events: usize,
    interval: String,
    count: String,
    button: MouseButton,
    repeats: String,
    delay: String,
    options: RecordingOptions,
    bindings: Bindings,
    status: String,
}
#[cfg(windows)]
impl Default for State {
    fn default() -> Self {
        let config = RuntimeSettings::default();
        let state = Self {
            keyboard: keyboard::State::default(),
            tester: input_test::State::default(),
            testing: false,
            tester_wanted: false,
            suspended: None,
            controller: Arc::new(Controller::default()),
            capture: Arc::new(ShortcutCapture::default()),
            capture_id: None,
            capture_slot: None,
            starting: false,
            installing: false,
            stopping: false,
            file_busy: false,
            enabled: false,
            clicking: false,
            running: false,
            mode: "idle",
            completed: 0,
            events: 0,
            interval: "50".into(),
            count: "100".into(),
            button: MouseButton::Left,
            repeats: "1".into(),
            delay: "1000".into(),
            options: config.options,
            bindings: [None; MAX_BINDINGS],
            status: String::new(),
        };
        state.sync_settings();
        state
    }
}
#[cfg(windows)]
impl State {
    pub fn launcher_reservation(&self) -> LauncherReservation {
        LauncherReservation(Arc::clone(&self.controller))
    }
    pub fn capturing_input(&self) -> bool {
        self.testing || self.capture_id.is_some() || self.capture_slot.is_some()
    }
    fn sync_settings(&self) {
        if let Ok(mut value) = self.controller.settings.lock() {
            value.click = click_settings(&self.interval, &self.count, self.button).ok();
            value.options = self.options.clone();
            value.playback = playback_settings(&self.repeats, &self.delay).ok();
            value.patterns = self.keyboard.compiled();
            value.keyboard_playback = self.keyboard.playback();
        }
    }
    pub fn polling(&self) -> bool {
        self.enabled
            || self.capture_id.is_some()
            || self.starting
            || self.installing
            || self.stopping
            || self.running
    }
    fn busy(&self) -> bool {
        self.testing
            || self.starting
            || self.installing
            || self.stopping
            || self.file_busy
            || self.capture_id.is_some()
    }
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TesterStart if !self.busy() && !self.running && !self.testing => {
                if self.controller.engine.status().mode != "idle" {
                    self.status = "Stop the active automation before testing inputs".into();
                    return Task::none();
                }
                self.tester_wanted = true;
                if !self.enabled {
                    self.testing = true;
                    self.tester.clear();
                    return Task::none();
                }
                let saved = self.bindings;
                self.installing = true;
                self.status = "Pausing shortcuts for input test…".into();
                let controller = Arc::clone(&self.controller);
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            controller.configure([None; MAX_BINDINGS])
                        })
                        .await
                        .unwrap_or_else(|e| ([None; MAX_BINDINGS], Err(e.to_string())))
                    },
                    move |(active, result)| Message::TesterSuspended(saved, active, result),
                );
            }
            Message::TesterSuspended(saved, active, result) => {
                self.installing = false;
                self.bindings = active;
                self.enabled = active.iter().any(Option::is_some);
                match result {
                    Ok(()) => {
                        self.suspended = Some(saved);
                        if self.tester_wanted {
                            self.testing = true;
                            self.tester.clear();
                            self.status.clear();
                        } else {
                            return self.update(Message::TesterEnd);
                        }
                    }
                    Err(error) => {
                        self.tester_wanted = false;
                        self.status = error;
                    }
                }
            }
            Message::TesterEnd => {
                self.tester_wanted = false;
                self.testing = false;
                self.tester.clear();
                if let Some(saved) = self.suspended.take() {
                    self.installing = true;
                    self.status = "Restoring shortcuts…".into();
                    self.sync_settings();
                    let controller = Arc::clone(&self.controller);
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || controller.configure(saved))
                                .await
                                .unwrap_or_else(|e| ([None; MAX_BINDINGS], Err(e.to_string())))
                        },
                        |(active, result)| Message::TesterRestored(active, result),
                    );
                }
            }
            Message::TesterRestored(active, result) => {
                self.installing = false;
                self.bindings = active;
                self.enabled = active.iter().any(Option::is_some);
                self.status = match result {
                    Ok(()) => "Shortcuts restored".into(),
                    Err(error) => format!("Could not restore shortcuts: {error}"),
                };
            }
            Message::TesterEvent(event) if self.testing => self.tester.event(event.0),
            Message::Keyboard(message) if !self.busy() && !self.running => {
                if let Err(error) = self.keyboard.update(message, &self.bindings) {
                    self.status = error;
                }
                self.sync_settings();
            }
            Message::Interval(value) => {
                self.interval = value;
                self.sync_settings();
            }
            Message::Count(value) => {
                self.count = value;
                self.sync_settings();
            }
            Message::Button(value) => {
                self.button = value;
                self.sync_settings();
            }
            Message::Repeats(value) => {
                self.repeats = value;
                self.sync_settings();
            }
            Message::Delay(value) => {
                self.delay = value;
                self.sync_settings();
            }
            Message::Left(value) => {
                self.options.mouse_left = value;
                self.sync_settings();
            }
            Message::Right(value) => {
                self.options.mouse_right = value;
                self.sync_settings();
            }
            Message::Middle(value) => {
                self.options.mouse_middle = value;
                self.sync_settings();
            }
            Message::Move(value) => {
                self.options.mouse_move = value;
                self.sync_settings();
            }
            Message::Detect(slot, raw) if !self.busy() => {
                self.starting = true;
                self.capture_slot = Some(slot);
                self.status = "Press and release the desired shortcut".into();
                let capture = Arc::clone(&self.capture);
                let engine = Arc::clone(&self.controller.engine);
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            shortcut_capture::begin_shortcut_capture(&capture, &engine, Some(raw))
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::DetectionStarted,
                );
            }
            Message::DetectionStarted(result) => {
                self.starting = false;
                match result {
                    Ok(id) => self.capture_id = Some(id),
                    Err(error) => {
                        self.capture_slot = None;
                        self.status = error;
                    }
                }
            }
            Message::Tick => {
                let status = self.controller.engine.status();
                self.mode = status.mode;
                self.clicking = status.mode == "clicking";
                self.running = status.mode != "idle";
                self.completed = status.completed;
                self.events = status.events;
                if let Some(error) = status.error {
                    self.status = error;
                }
                if let Some(id) = self.capture_id {
                    match shortcut_capture::poll_shortcut_capture(&self.capture, id) {
                        Ok(snapshot) if snapshot.complete => {
                            self.capture_id = None;
                            let _ = shortcut_capture::end_shortcut_capture(&self.capture, id);
                            let Some(slot) = self.capture_slot.take() else {
                                return Task::none();
                            };
                            let mut keys = ChordKeys::default();
                            for key in snapshot.keys {
                                keys.insert(u32::from(key));
                            }
                            let shortcut = Shortcut {
                                key: 0,
                                modifiers: 0,
                                keys,
                                hid: snapshot.hid,
                            };
                            let mut next = self.bindings;
                            next[slot.index()] = Some(shortcut);
                            if let Err(error) = validate_bindings(&next) {
                                self.status = error;
                                return Task::none();
                            }
                            self.installing = true;
                            self.status = "Setting shortcuts…".into();
                            self.sync_settings();
                            let controller = Arc::clone(&self.controller);
                            return Task::perform(
                                async move {
                                    tokio::task::spawn_blocking(move || controller.configure(next))
                                        .await
                                        .unwrap_or_else(|e| {
                                            ([None; MAX_BINDINGS], Err(e.to_string()))
                                        })
                                },
                                |(bindings, result)| Message::Installed(bindings, result),
                            );
                        }
                        Ok(snapshot) if snapshot.expired => {
                            self.capture_id = None;
                            self.capture_slot = None;
                            let _ = shortcut_capture::end_shortcut_capture(&self.capture, id);
                            self.status = "Shortcut detection timed out".into();
                        }
                        Err(error) => {
                            self.capture_id = None;
                            self.capture_slot = None;
                            self.status = error;
                        }
                        _ => {}
                    }
                }
            }
            Message::Installed(bindings, result) => {
                self.installing = false;
                self.bindings = bindings;
                self.enabled = bindings.iter().any(Option::is_some);
                self.status = match result {
                    Ok(()) => "Shortcut ready".into(),
                    Err(error) => error,
                };
            }
            Message::Stop if !self.starting && !self.installing && !self.stopping => {
                if let Some(id) = self.capture_id.take() {
                    let _ = shortcut_capture::end_shortcut_capture(&self.capture, id);
                }
                self.capture_slot = None;
                self.stopping = true;
                let controller = Arc::clone(&self.controller);
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || controller.stop())
                            .await
                            .map_err(|e| e.to_string())?
                    },
                    Message::Stopped,
                );
            }
            Message::Stopped(result) => {
                self.stopping = false;
                match result {
                    Ok(()) => {
                        self.bindings = [None; MAX_BINDINGS];
                        self.enabled = false;
                        self.status = "Stopped".into()
                    }
                    Err(error) => self.status = error,
                }
            }
            Message::File(save) if !self.busy() && !self.running => {
                self.file_busy = true;
                let engine = Arc::clone(&self.controller.engine);
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            let dialog = rfd::FileDialog::new().add_filter("JSON", &["json"]);
                            let path = if save {
                                dialog.set_file_name("mouse-pattern.json").save_file()
                            } else {
                                dialog.pick_file()
                            };
                            let Some(path) = path else { return Ok(None) };
                            let path = path.to_str().ok_or("Invalid file path")?;
                            if save {
                                engine.save(path)?
                            } else {
                                engine.load(path)?
                            }
                            Ok(Some(
                                if save {
                                    "Mouse Pattern saved"
                                } else {
                                    "Mouse Pattern loaded"
                                }
                                .to_string(),
                            ))
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::FileFinished,
                );
            }
            Message::FileFinished(result) => {
                self.file_busy = false;
                self.status = match result {
                    Ok(Some(text)) => text,
                    Ok(None) => "Cancelled".into(),
                    Err(error) => error,
                };
                return self.update(Message::Tick);
            }
            Message::KeyboardFile(save)
                if !self.busy() && !self.running && (save || !self.enabled) =>
            {
                let patterns = if save {
                    match self.keyboard.saved(&self.bindings) {
                        Ok(items) => items,
                        Err(error) => {
                            self.status = error;
                            return Task::none();
                        }
                    }
                } else {
                    vec![]
                };
                self.file_busy = true;
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            let dialog = rfd::FileDialog::new().add_filter("JSON", &["json"]);
                            let path = if save {
                                dialog.set_file_name("keyboard-patterns.json").save_file()
                            } else {
                                dialog.pick_file()
                            };
                            let Some(path) = path else {
                                return Ok(KeyboardFileResult::Cancelled);
                            };
                            let path = path.to_str().ok_or("Invalid file path")?.to_string();
                            if save {
                                kutilities_automation::pattern_file::save_keyboard_patterns(
                                    path, patterns,
                                )?;
                                Ok(KeyboardFileResult::Saved)
                            } else {
                                Ok(KeyboardFileResult::Loaded(
                                    kutilities_automation::pattern_file::load_keyboard_patterns(
                                        path,
                                    )?,
                                ))
                            }
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::KeyboardFileFinished,
                );
            }
            Message::KeyboardFileFinished(result) => {
                self.file_busy = false;
                match result {
                    Ok(KeyboardFileResult::Saved) => self.status = "Keyboard patterns saved".into(),
                    Ok(KeyboardFileResult::Cancelled) => self.status = "Cancelled".into(),
                    Ok(KeyboardFileResult::Loaded(items)) => {
                        if items.is_empty() || items.len() > 100 {
                            self.status = "Invalid keyboard pattern file".into();
                            return Task::none();
                        }
                        let mut next = [None; MAX_BINDINGS];
                        for (index, item) in items.iter().enumerate() {
                            next[Slot::Pattern(index as u8).index()] = item.shortcut;
                        }
                        if let Err(error) = validate_bindings(&next) {
                            self.status = error;
                            return Task::none();
                        }
                        self.keyboard.load(items);
                        self.sync_settings();
                        self.installing = true;
                        self.status = "Loading keyboard shortcuts…".into();
                        let controller = Arc::clone(&self.controller);
                        return Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || controller.configure(next))
                                    .await
                                    .unwrap_or_else(|e| ([None; MAX_BINDINGS], Err(e.to_string())))
                            },
                            |(bindings, result)| Message::Installed(bindings, result),
                        );
                    }
                    Err(error) => self.status = error,
                }
            }
            Message::ChoosePatternIcon(id) if !self.busy() && !self.running => {
                self.file_busy = true;
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            use std::io::Read;
                            let path = rfd::FileDialog::new()
                                .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                                .pick_file();
                            let Some(path) = path else { return Ok(None) };
                            let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
                            if file.metadata().map_err(|e| e.to_string())?.len() > 4 * 1024 * 1024 {
                                return Err("Select an image up to 4 MB".into());
                            }
                            let mut data = Vec::new();
                            file.take(4 * 1024 * 1024 + 1)
                                .read_to_end(&mut data)
                                .map_err(|e| e.to_string())?;
                            kutilities_automation::pattern_file::prepare_icon(&data)
                                .map(|icon| Some(IconData(icon)))
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    move |result| Message::PatternIconLoaded(id, result),
                );
            }
            Message::ClearPatternIcon(id) if !self.busy() && !self.running => {
                self.keyboard.set_icon(id, None)
            }
            Message::PatternIconLoaded(id, result) => {
                self.file_busy = false;
                match result {
                    Ok(Some(icon)) => {
                        self.keyboard.set_icon(id, Some(icon.0));
                        self.status = "Pattern icon updated".into();
                    }
                    Ok(None) => {}
                    Err(error) => self.status = error,
                }
            }
            _ => {}
        }
        Task::none()
    }
}
fn key_name(key: u16) -> String {
    match key {
        1 => "Mouse Left".into(),
        2 => "Mouse Right".into(),
        4 => "Mouse Middle".into(),
        5 => "Mouse X1".into(),
        6 => "Mouse X2".into(),
        16 => "Shift".into(),
        17 => "Ctrl".into(),
        18 => "Alt".into(),
        8 => "Backspace".into(),
        9 => "Tab".into(),
        13 => "Enter".into(),
        19 => "Pause".into(),
        20 => "Caps Lock".into(),
        27 => "Esc".into(),
        32 => "Space".into(),
        33 => "Page Up".into(),
        34 => "Page Down".into(),
        35 => "End".into(),
        36 => "Home".into(),
        37 => "Left Arrow".into(),
        38 => "Up Arrow".into(),
        39 => "Right Arrow".into(),
        40 => "Down Arrow".into(),
        44 => "Print Screen".into(),
        45 => "Insert".into(),
        46 => "Delete".into(),
        91 => "Left Win".into(),
        92 => "Right Win".into(),
        93 => "Menu".into(),
        106 => "Numpad *".into(),
        107 => "Numpad +".into(),
        109 => "Numpad -".into(),
        110 => "Numpad .".into(),
        111 => "Numpad /".into(),
        144 => "Num Lock".into(),
        145 => "Scroll Lock".into(),
        160 => "Left Shift".into(),
        161 => "Right Shift".into(),
        162 => "Left Ctrl".into(),
        163 => "Right Ctrl".into(),
        164 => "Left Alt".into(),
        165 => "Right Alt".into(),
        256 => "Wheel Up".into(),
        257 => "Wheel Down".into(),
        112..=135 => format!("F{}", key - 111),
        96..=105 => format!("Numpad {}", key - 96),
        48..=57 | 65..=90 => char::from_u32(key.into()).unwrap_or('?').to_string(),
        _ => format!("Key 0x{key:02X}"),
    }
}
fn shortcut_name(shortcut: Option<Shortcut>) -> String {
    let Some(shortcut) = shortcut else {
        return "No shortcut".into();
    };
    let mut names: Vec<_> = shortcut.codes().into_iter().map(key_name).collect();
    if let Some(hid) = shortcut.hid {
        names.push(format!(
            "HID {:04X}:{:04X} · {:04X}:{:04X}",
            hid.vendor_id, hid.product_id, hid.usage_page, hid.usage
        ));
    }
    names.join(" + ")
}
#[cfg(windows)]
fn shortcut_view<'a>(state: &'a State, slot: Slot, label: &'static str) -> Element<'a, Message> {
    let detect = button("Detect keyboard / mouse")
        .style(ui::control)
        .padding(8);
    let hid = button("Detect HID").style(ui::control).padding(8);
    row![
        column![
            text(label).size(13),
            text(shortcut_name(state.bindings[slot.index()])).size(11)
        ]
        .spacing(5)
        .width(Length::Fill),
        if state.busy() || state.running {
            detect
        } else {
            detect.on_press(Message::Detect(slot, false))
        },
        if state.busy() || state.running {
            hid
        } else {
            hid.on_press(Message::Detect(slot, true))
        }
    ]
    .spacing(8)
    .into()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    All,
    Keyboard,
    Mouse,
    Clicker,
}

#[cfg(windows)]
fn mouse_view(state: &State) -> Element<'_, Message> {
    let stop = button("Stop automation & shortcuts")
        .style(ui::control)
        .padding(10);
    column![
        row![
            text("Mouse Pattern").size(18),
            iced::widget::Space::new().width(Length::Fill),
            if state.starting || state.installing || state.stopping {
                stop
            } else {
                stop.on_press(Message::Stop)
            }
        ]
        .spacing(8),
        text("Record mouse clicks, holds and movement. Recording starts after two seconds.")
            .size(12),
        row![
            checkbox(state.options.mouse_left)
                .label("Left")
                .on_toggle(Message::Left),
            checkbox(state.options.mouse_right)
                .label("Right")
                .on_toggle(Message::Right),
            checkbox(state.options.mouse_middle)
                .label("Middle")
                .on_toggle(Message::Middle),
            checkbox(state.options.mouse_move)
                .label("Movement")
                .on_toggle(Message::Move)
        ]
        .spacing(14),
        row![
            column![
                text("Repeat (1–100)").size(12),
                text_input("1", &state.repeats)
                    .style(crate::ui::input)
                    .on_input(Message::Repeats)
                    .padding(8)
            ]
            .spacing(5)
            .width(Length::Fill),
            column![
                text("Delay between repeats (ms)").size(12),
                text_input("1000", &state.delay)
                    .style(crate::ui::input)
                    .on_input(Message::Delay)
                    .padding(8)
            ]
            .spacing(5)
            .width(Length::Fill)
        ]
        .spacing(10),
        shortcut_view(state, Slot::Record, "Record / stop"),
        shortcut_view(state, Slot::Play, "Play / stop"),
        row![
            button("Save Mouse JSON")
                .style(ui::control)
                .padding(8)
                .on_press_maybe(
                    (!state.busy() && !state.running && state.events > 0)
                        .then_some(Message::File(true))
                ),
            button("Load Mouse JSON")
                .style(ui::control)
                .padding(8)
                .on_press_maybe((!state.busy() && !state.running).then_some(Message::File(false)))
        ]
        .spacing(8),
        text(format!(
            "{} · {} events · {} completed",
            state.mode, state.events, state.completed
        ))
        .size(12),
        text(
            playback_settings(&state.repeats, &state.delay)
                .err()
                .unwrap_or_default()
        )
        .size(11)
    ]
    .spacing(13)
    .into()
}

#[cfg(windows)]
fn clicker_view(state: &State) -> Element<'_, Message> {
    container(
        column![
            text("Auto Clicker").size(17),
            row![
                column![
                    text("Interval (1–60,000 ms)").size(12),
                    text_input("50", &state.interval)
                        .style(crate::ui::input)
                        .on_input(Message::Interval)
                        .padding(8)
                ]
                .spacing(5)
                .width(Length::Fill),
                column![
                    text("Count (1–10,000)").size(12),
                    text_input("100", &state.count)
                        .style(crate::ui::input)
                        .on_input(Message::Count)
                        .padding(8)
                ]
                .spacing(5)
                .width(Length::Fill),
                column![
                    text("Button").size(12),
                    pick_list(
                        [MouseButton::Left, MouseButton::Right],
                        Some(state.button),
                        Message::Button
                    )
                    .style(crate::ui::select)
                    .menu_style(crate::ui::select_menu)
                    .padding(8)
                ]
                .spacing(5)
            ]
            .spacing(10),
            shortcut_view(state, Slot::Clicker, "Start / stop"),
            text(
                click_settings(&state.interval, &state.count, state.button)
                    .err()
                    .unwrap_or_default()
            )
            .size(11)
        ]
        .spacing(10),
    )
    .padding(15)
    .style(ui::icon_box)
    .into()
}

#[cfg(windows)]
pub fn view_section(state: &State, section: Section) -> Element<'_, Message> {
    if state.testing {
        return input_test::view(&state.tester);
    }
    let mut content = column![
        button("Test keyboard & mouse")
            .style(ui::control)
            .padding(10)
            .on_press_maybe((!state.busy() && !state.running).then_some(Message::TesterStart))
    ]
    .spacing(13);
    if matches!(section, Section::All | Section::Keyboard) {
        content = content.push(keyboard::view(state));
    }
    if matches!(section, Section::All | Section::Mouse) {
        content = content.push(mouse_view(state));
    }
    if matches!(section, Section::All | Section::Clicker) {
        content = content.push(clicker_view(state));
    }
    if matches!(section, Section::Keyboard | Section::Clicker) {
        content = content.push(
            button("Stop automation & shortcuts")
                .style(ui::control)
                .padding(10)
                .on_press_maybe(
                    (!state.starting && !state.installing && !state.stopping)
                        .then_some(Message::Stop),
                ),
        );
    }
    content = content.push(text(&state.status).size(12));
    scrollable(content).height(Length::Fill).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bindings(
        click: Option<Shortcut>,
        record: Option<Shortcut>,
        play: Option<Shortcut>,
    ) -> Bindings {
        let mut values = [None; MAX_BINDINGS];
        values[0] = click;
        values[1] = record;
        values[2] = play;
        values
    }
    fn shortcut(key: u32) -> Shortcut {
        Shortcut {
            key,
            modifiers: 0,
            keys: ChordKeys::default(),
            hid: None,
        }
    }
    #[test]
    fn settings_validate_limits() {
        assert!(click_settings("1", "10000", MouseButton::Left).is_ok());
        assert!(click_settings("0", "100", MouseButton::Left).is_err());
        assert!(click_settings("20", "10001", MouseButton::Right).is_err());
        assert!(playback_settings("1", "60000").is_ok());
        assert!(playback_settings("101", "0").is_err());
    }
    #[test]
    fn launcher_reservation_rejects_overlapping_macro_bindings() {
        let controller = Arc::new(Controller::default());
        let reservation = LauncherReservation(Arc::clone(&controller));
        let mut active = [None; MAX_BINDINGS];
        active[0] = Some(launcher_shortcut());
        {
            let mut state = controller.listener.lock().unwrap();
            state.bindings = active;
        }
        assert!(reservation.set(true).is_err());
        {
            let mut state = controller.listener.lock().unwrap();
            state.bindings = [None; MAX_BINDINGS];
        }
        reservation.set(true).unwrap();
        let (_, result) = controller.configure(active);
        assert!(result.is_err());
        reservation.set(false).unwrap();
    }
    #[test]
    fn detects_overlapping_shortcuts_without_starting_hooks() {
        assert!(
            validate_bindings(&bindings(Some(shortcut(112)), Some(shortcut(113)), None)).is_ok()
        );
        assert!(
            validate_bindings(&bindings(Some(shortcut(112)), Some(shortcut(112)), None)).is_err()
        );
        let mut mixed = bindings(None, Some(shortcut(112)), None);
        mixed[Slot::Pattern(99).index()] = Some(shortcut(112));
        assert!(validate_bindings(&mixed).is_err());
    }
    #[test]
    fn excludes_shortcut_mouse_buttons_from_recording() {
        let opts = RuntimeSettings::default().options;
        let got =
            exclude_control_buttons(opts, &bindings(None, Some(shortcut(1)), Some(shortcut(2))));
        assert!(!got.mouse_left && !got.mouse_right && got.mouse_move);
    }
    #[test]
    fn shortcut_names_distinguish_mouse_and_numpad() {
        assert_eq!(key_name(5), "Mouse X1");
        assert_eq!(key_name(96), "Numpad 0");
        assert_eq!(key_name(112), "F1");
    }
    #[test]
    fn input_test_without_shortcuts_starts_and_ends_without_persisting_input() {
        let mut state = State::default();
        let _ = state.update(Message::TesterStart);
        assert!(state.testing);
        let event = InputEvent(iced::Event::Mouse(iced::mouse::Event::ButtonPressed(
            iced::mouse::Button::Back,
        )));
        assert!(!format!("{event:?}").contains("Back"));
        let _ = state.update(Message::TesterEvent(event));
        let _ = state.update(Message::TesterEnd);
        assert!(!state.testing);
    }
    #[cfg(windows)]
    #[test]
    fn input_test_refuses_an_active_worker_even_before_ui_poll() {
        let mut state = State::default();
        state
            .controller
            .engine
            .start_clicker_with_delay(100, 1, "left", std::time::Duration::from_secs(60))
            .unwrap();
        assert!(!state.running);
        let _ = state.update(Message::TesterStart);
        assert!(!state.testing);
        assert!(state.status.contains("Stop"));
        state.controller.engine.stop();
    }
    #[cfg(windows)]
    #[test]
    fn real_listener_preserves_configuration_when_shortcuts_conflict() {
        if std::env::var_os("KUTILITIES_TEST_MOUSE_HOOK").is_none() {
            return;
        }
        let controller = Controller::default();
        let original = bindings(Some(shortcut(0x87)), Some(shortcut(0x86)), None);
        assert!(controller.configure(original).1.is_ok());
        let mut mixed = original;
        mixed[Slot::Pattern(99).index()] = Some(shortcut(0x85));
        assert!(controller.configure(mixed).1.is_ok());
        assert!(controller.configure([None; MAX_BINDINGS]).1.is_ok());
        assert!(controller.configure(mixed).1.is_ok());
        let invalid = bindings(Some(shortcut(0x87)), Some(shortcut(0x87)), None);
        let (actual, result) = controller.configure(invalid);
        assert!(result.is_err());
        assert_eq!(actual, mixed);
        controller.stop().unwrap();
        assert_eq!(controller.bindings(), [None; MAX_BINDINGS]);
    }
}
