//! Native quick launcher with bounded, cancellable file search.
use super::macros::LauncherReservation;
use crate::ui;
use iced::{
    Element, Length, Task,
    widget::{button, column, container, row, scrollable, text, text_input},
};
use kutilities_file_tools::search::SearchResult;
use std::{
    fmt,
    path::PathBuf,
    sync::{
        Arc, Mutex, TryLockError,
        atomic::{AtomicBool, Ordering},
    },
    time::SystemTime,
};

#[derive(Default)]
struct Hotkeys {
    listener: Mutex<Option<kutilities_launcher::hotkey::Listener>>,
}
impl Hotkeys {
    fn configure(&self, enabled: bool, reservation: &LauncherReservation) -> Result<bool, String> {
        if enabled {
            reservation.set(true)?;
            let result = (|| {
                let mut slot = self.listener.lock().map_err(|e| e.to_string())?;
                if slot.is_none() {
                    *slot = Some(kutilities_launcher::hotkey::Listener::start(
                        kutilities_automation::shortcuts::shortcut_capture::capture_active,
                    )?)
                }
                Ok(true)
            })();
            if result.is_err() {
                let _ = reservation.set(false);
            }
            return result;
        }
        {
            let mut slot = self.listener.lock().map_err(|e| e.to_string())?;
            if let Some(listener) = slot.as_mut() {
                listener.stop()?;
            }
            *slot = None;
        }
        reservation.set(false)?;
        Ok(false)
    }
    fn poll(&self) -> Result<bool, String> {
        match self.listener.try_lock() {
            Ok(slot) => match slot.as_ref() {
                Some(listener) if listener.running() => Ok(listener.take_event()),
                Some(_) => Err("Launcher shortcut listener stopped".into()),
                None => Err("Launcher shortcut is not active".into()),
            },
            Err(TryLockError::WouldBlock) => Ok(false),
            Err(TryLockError::Poisoned(_)) => Err("Launcher shortcut state is unavailable".into()),
        }
    }
}
#[derive(Clone)]
pub enum Message {
    Query(String),
    Root(String),
    SearchQuery(String),
    ChooseFolder,
    FolderChosen(u64, Result<Option<String>, String>),
    Search,
    SearchFinished(u64, String, String, Result<SearchResult, String>),
    StopSearch,
    OpenHit(usize),
    Launch(&'static str),
    Opened(Result<(), String>),
    ToggleHotkey,
    HotkeyConfigured(Result<bool, String>),
    HotkeyTick,
    HotkeyTriggered,
    Stop,
}
impl fmt::Debug for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LauncherMessage([REDACTED])")
    }
}
#[derive(Clone)]
struct Results {
    root: String,
    query: String,
    result: SearchResult,
    at: SystemTime,
}
pub struct State {
    query: String,
    root: String,
    search_query: String,
    root_version: u64,
    folder_busy: bool,
    open_busy: bool,
    result: Option<Results>,
    searching: bool,
    search_id: u64,
    cancel: Option<Arc<AtomicBool>>,
    hotkeys: Arc<Hotkeys>,
    pub hotkey_enabled: bool,
    configuring: bool,
    stop_after_config: bool,
    status: String,
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(cancel) = &self.cancel {
            cancel.store(true, Ordering::Release);
        }
    }
}
impl Default for State {
    fn default() -> Self {
        Self {
            query: String::new(),
            root: String::new(),
            search_query: String::new(),
            root_version: 0,
            folder_busy: false,
            open_busy: false,
            result: None,
            searching: false,
            search_id: 0,
            cancel: None,
            hotkeys: Arc::new(Hotkeys::default()),
            hotkey_enabled: false,
            configuring: false,
            stop_after_config: false,
            status: String::new(),
        }
    }
}
#[cfg(windows)]
fn choose_folder() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Choose a folder to search")
        .pick_folder()
        .map(|p| p.to_string_lossy().into_owned())
}
#[cfg(not(windows))]
fn choose_folder() -> Option<String> {
    None
}
async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(|e| format!("Background task failed: {e}"))?
}
impl State {
    pub fn searching(&self) -> bool {
        self.searching
    }
    pub fn active(&self) -> bool {
        self.searching || self.hotkey_enabled || self.configuring
    }
    fn configure_hotkey(
        &mut self,
        enabled: bool,
        reservation: LauncherReservation,
    ) -> Task<Message> {
        if self.configuring {
            return Task::none();
        }
        self.configuring = true;
        self.status = if enabled {
            "Registering shortcut…"
        } else {
            "Stopping shortcut…"
        }
        .into();
        let manager = Arc::clone(&self.hotkeys);
        Task::perform(
            blocking(move || manager.configure(enabled, &reservation)),
            Message::HotkeyConfigured,
        )
    }
    pub fn update(&mut self, msg: Message, reservation: LauncherReservation) -> Task<Message> {
        match msg {
            Message::Query(value) => self.query = value,
            Message::Root(value) if !self.searching => {
                self.root = value;
                self.root_version = self.root_version.wrapping_add(1);
                self.result = None
            }
            Message::SearchQuery(value) if !self.searching => {
                self.search_query = value;
                self.result = None
            }
            Message::ChooseFolder if !self.folder_busy && !self.searching => {
                self.folder_busy = true;
                let version = self.root_version;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(choose_folder)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    move |result| Message::FolderChosen(version, result),
                );
            }
            Message::FolderChosen(version, result) => {
                self.folder_busy = false;
                match result {
                    Ok(Some(path)) if version == self.root_version => {
                        self.root = path;
                        self.root_version = self.root_version.wrapping_add(1);
                        self.result = None
                    }
                    Ok(_) => {}
                    Err(error) => self.status = error,
                }
            }
            Message::Search if !self.searching && !self.folder_busy => {
                if self.root.is_empty() || self.search_query.trim().is_empty() {
                    self.status = "Choose a folder and enter a file name".into();
                    return Task::none();
                }
                self.searching = true;
                self.search_id = self.search_id.wrapping_add(1);
                let id = self.search_id;
                let root = self.root.clone();
                let query = self.search_query.clone();
                let worker_root = root.clone();
                let worker_query = query.clone();
                let cancel = Arc::new(AtomicBool::new(false));
                self.cancel = Some(Arc::clone(&cancel));
                self.result = None;
                self.status = "Searching…".into();
                return Task::perform(
                    blocking(move || {
                        kutilities_file_tools::search::find_cancellable(
                            &worker_root,
                            &worker_query,
                            &cancel,
                        )
                    }),
                    move |result| Message::SearchFinished(id, root.clone(), query.clone(), result),
                );
            }
            Message::StopSearch => {
                if let Some(cancel) = &self.cancel {
                    cancel.store(true, Ordering::Release);
                    self.status = "Stopping search…".into()
                }
            }
            Message::SearchFinished(id, root, query, result)
                if id == self.search_id && self.searching =>
            {
                self.searching = false;
                self.cancel = None;
                match result {
                    Ok(result) => {
                        self.status = if result.cancelled {
                            "Search stopped"
                        } else {
                            "Search complete"
                        }
                        .into();
                        self.result = Some(Results {
                            root,
                            query,
                            result,
                            at: SystemTime::now(),
                        })
                    }
                    Err(error) => self.status = error,
                }
            }
            Message::OpenHit(index) if !self.open_busy => {
                if let Some(path) = self
                    .result
                    .as_ref()
                    .and_then(|r| r.result.hits.get(index))
                    .map(|hit| PathBuf::from(&hit.path))
                {
                    self.open_busy = true;
                    return Task::perform(
                        blocking(move || kutilities_launcher::open_path(&path)),
                        Message::Opened,
                    );
                }
            }
            Message::Launch(id) if !self.open_busy => {
                self.open_busy = true;
                return Task::perform(
                    blocking(move || kutilities_launcher::launch(id)),
                    Message::Opened,
                );
            }
            Message::Opened(result) => {
                self.open_busy = false;
                self.status = match result {
                    Ok(()) => "Opened".into(),
                    Err(error) => error,
                }
            }
            Message::ToggleHotkey if !self.configuring => {
                return self.configure_hotkey(!self.hotkey_enabled, reservation);
            }
            Message::HotkeyConfigured(result) => {
                self.configuring = false;
                match result {
                    Ok(enabled) => {
                        self.hotkey_enabled = enabled;
                        self.status = if enabled {
                            "Ctrl + Shift + Space is active"
                        } else {
                            "Launcher shortcut disabled"
                        }
                        .into()
                    }
                    Err(error) => self.status = error,
                };
                if self.stop_after_config {
                    self.stop_after_config = false;
                    if self.hotkey_enabled {
                        return self.configure_hotkey(false, reservation);
                    }
                }
            }
            Message::HotkeyTick if self.hotkey_enabled && !self.configuring => {
                match self.hotkeys.poll() {
                    Ok(true) => return Task::done(Message::HotkeyTriggered),
                    Ok(false) => {}
                    Err(error) => {
                        self.status = error;
                        return self.configure_hotkey(false, reservation);
                    }
                }
            }
            Message::Stop => {
                if let Some(cancel) = &self.cancel {
                    cancel.store(true, Ordering::Release);
                    self.status = "Stopping search…".into()
                };
                if self.configuring {
                    self.stop_after_config = true
                } else if self.hotkey_enabled {
                    return self.configure_hotkey(false, reservation);
                }
            }
            _ => {}
        }
        Task::none()
    }
}
pub fn view(state: &State) -> Element<'_, Message> {
    let query = state.query.to_lowercase();
    let mut apps = column![].spacing(8);
    for group in [
        ("notepad", "Notepad"),
        ("calculator", "Calculator"),
        ("explorer", "File Explorer"),
        ("task-manager", "Task Manager"),
    ]
    .chunks(2)
    {
        let mut r = row![].spacing(8);
        for (id, label) in group {
            if label.to_lowercase().contains(&query) {
                let b = button(text(*label).size(13))
                    .style(ui::control)
                    .padding(10)
                    .width(Length::Fill);
                r = r.push(if state.open_busy {
                    b
                } else {
                    b.on_press(Message::Launch(id))
                })
            }
        }
        apps = apps.push(r)
    }
    let mut body = column![
        text("Search and open supported Windows apps").size(12),
        text_input("Search apps or enter a calculation", &state.query)
            .style(ui::input)
            .on_input(Message::Query)
            .padding(10)
    ]
    .spacing(10);
    if let Some(result) = kutilities_launcher::calculator::calculate(&state.query) {
        body = body.push(
            container(
                column![
                    text("Calculation").size(10),
                    text(result.to_string()).size(18)
                ]
                .spacing(3),
            )
            .padding(10)
            .width(Length::Fill)
            .style(ui::icon_box),
        );
    }
    let hotkey = button(if state.configuring {
        "Updating shortcut…"
    } else if state.hotkey_enabled {
        "Disable Ctrl + Shift + Space"
    } else {
        "Enable Ctrl + Shift + Space"
    })
    .style(ui::control)
    .padding(9);
    body = body
        .push(apps)
        .push(text("The shortcut can open this tool while another application is active.").size(11))
        .push(if state.configuring {
            hotkey
        } else {
            hotkey.on_press(Message::ToggleHotkey)
        })
        .push(iced::widget::rule::horizontal(1))
        .push(text("Search files and folders").size(15))
        .push(text("Choose a starting folder and search by name.").size(11));
    let folder = button("Choose folder").style(ui::control).padding(9);
    let root = text_input("Starting folder", &state.root)
        .style(ui::input)
        .padding(9)
        .width(Length::Fill);
    body = body.push(
        row![
            if state.searching {
                root
            } else {
                root.on_input(Message::Root)
            },
            if state.searching || state.folder_busy {
                folder
            } else {
                folder.on_press(Message::ChooseFolder)
            }
        ]
        .spacing(8),
    );
    let field = text_input("File or folder name", &state.search_query)
        .style(ui::input)
        .padding(9)
        .width(Length::Fill);
    let search = button("Search").style(ui::control).padding(9);
    let stop = button("Stop").style(ui::control).padding(9);
    body = body.push(
        row![
            if state.searching {
                field
            } else {
                field.on_input(Message::SearchQuery)
            },
            if state.searching
                || state.folder_busy
                || state.root.is_empty()
                || state.search_query.trim().is_empty()
            {
                search
            } else {
                search.on_press(Message::Search)
            },
            if state.searching {
                stop.on_press(Message::StopSearch)
            } else {
                stop
            }
        ]
        .spacing(8),
    );
    if let Some(results) = &state.result {
        let age = results.at.elapsed().unwrap_or_default().as_secs();
        body = body.push(
            text(format!(
                "{} results · {} scanned · {} skipped{}{} · {}s ago",
                results.result.hits.len(),
                results.result.scanned,
                results.result.skipped,
                if results.result.limited {
                    " · limit reached"
                } else {
                    ""
                },
                if results.result.cancelled {
                    " · stopped"
                } else {
                    ""
                },
                age
            ))
            .size(11),
        );
        let mut hits = column![].spacing(4);
        for (i, hit) in results.result.hits.iter().enumerate() {
            let prefix = if hit.directory { "Folder" } else { "File" };
            let b = button(text(format!("{prefix} · {}", hit.path)).size(11))
                .style(ui::card)
                .padding(8)
                .width(Length::Fill);
            hits = hits.push(if state.open_busy {
                b
            } else {
                b.on_press(Message::OpenHit(i))
            });
        }
        if results.root == state.root && results.query == state.search_query {
            body = body.push(scrollable(hits).height(180));
        }
    }
    body.push(text(&state.status).size(11)).into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manager_defaults_to_disabled() {
        let state = State::default();
        assert!(!state.hotkey_enabled);
        assert!(!state.searching());
    }
    #[test]
    fn cancelled_search_and_outdated_results_do_not_replace_active_search() {
        let mut state = State::default();
        state.searching = true;
        state.search_id = 2;
        state.cancel = Some(Arc::new(AtomicBool::new(false)));
        let reservation = super::super::macros::State::default().launcher_reservation();
        let _ = state.update(Message::StopSearch, reservation.clone());
        assert!(state.cancel.as_ref().unwrap().load(Ordering::Acquire));
        let result = SearchResult {
            hits: vec![],
            scanned: 0,
            limited: false,
            skipped: 0,
            cancelled: true,
        };
        let _ = state.update(
            Message::SearchFinished(1, "x".into(), "q".into(), Ok(result)),
            reservation,
        );
        assert!(state.searching);
        assert!(state.result.is_none());
    }
    #[test]
    fn debug_messages_do_not_expose_paths() {
        let message = Message::Root("private path".into());
        assert!(!format!("{message:?}").contains("private path"));
    }
}
