//! Windows File Recovery frontend. All disk writes require explicit confirmation.
use super::recycle;
use crate::ui;
use iced::{
    Element, Length, Task,
    widget::{button, column, container, pick_list, row, scrollable, text, text_input},
};
use kutilities_file_tools::winfr::{self, Manager, Snapshot};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Regular,
    Extensive,
}
impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Regular => "Regular",
            Self::Extensive => "Extensive",
        })
    }
}
impl Mode {
    fn key(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Extensive => "extensive",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Recycle(recycle::Message),
    Tab(bool),
    Source(String),
    Destination(String),
    Filter(String),
    Mode(Mode),
    ChooseDestination,
    DestinationChosen(Result<Option<String>, String>),
    Confirm,
    CancelConfirm,
    Start,
    Stop,
    Poll,
    OpenAdmin,
    AdminFinished(Result<(), String>),
    OpenOutput,
    OutputOpened(Result<(), String>),
}
pub struct State {
    recycle: recycle::State,
    recycle_tab: bool,
    manager: Arc<Manager>,
    data: Snapshot,
    source: String,
    destination: String,
    filter: String,
    mode: Mode,
    installed: bool,
    elevated: bool,
    busy: bool,
    confirm: bool,
    error: String,
}
impl Default for State {
    fn default() -> Self {
        Self {
            recycle: recycle::State::default(),
            recycle_tab: true,
            manager: Arc::new(Manager::default()),
            data: Snapshot::default(),
            source: String::new(),
            destination: String::new(),
            filter: String::new(),
            mode: Mode::Regular,
            installed: false,
            elevated: false,
            busy: false,
            confirm: false,
            error: String::new(),
        }
    }
}
impl State {
    pub fn initialize(&mut self, drives: &[String], default: &str) -> Task<Message> {
        let availability = winfr::availability();
        self.installed = availability.installed;
        self.elevated = availability.elevated;
        if self.source.is_empty() {
            self.source = drives
                .iter()
                .find(|d| d.eq_ignore_ascii_case(default))
                .or_else(|| drives.first())
                .cloned()
                .unwrap_or_default();
        }
        if self.recycle_tab {
            self.recycle.initialize().map(Message::Recycle)
        } else {
            Task::none()
        }
    }
    pub fn running(&self) -> bool {
        self.data.stage == "running"
    }
    pub fn working(&self) -> bool {
        self.running() || self.recycle.busy
    }
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Recycle(message) => return self.recycle.update(message).map(Message::Recycle),
            Message::Tab(recycle) => {
                self.recycle_tab = recycle;
                if recycle {
                    return self.recycle.initialize().map(Message::Recycle);
                }
            }
            Message::Source(v) if !self.running() => {
                self.source = v;
                self.confirm = false
            }
            Message::Destination(v) if !self.running() => {
                self.destination = v;
                self.confirm = false
            }
            Message::Filter(v) if !self.running() => {
                self.filter = v;
                self.confirm = false
            }
            Message::Mode(v) if !self.running() => {
                self.mode = v;
                self.confirm = false
            }
            Message::ChooseDestination if !self.running() && !self.busy => {
                self.busy = true;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(|| {
                            Ok(rfd::FileDialog::new()
                                .set_title("Choose recovery destination")
                                .pick_folder()
                                .map(|p| p.to_string_lossy().into_owned()))
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::DestinationChosen,
                );
            }
            Message::DestinationChosen(v) => {
                self.busy = false;
                match v {
                    Ok(Some(path)) => {
                        self.destination = path;
                        self.confirm = false
                    }
                    Ok(None) => {}
                    Err(e) => self.error = e,
                }
            }
            Message::Confirm
                if !self.running()
                    && self.installed
                    && self.elevated
                    && !self.source.is_empty()
                    && !self.destination.trim().is_empty() =>
            {
                self.confirm = true;
                self.error.clear();
            }
            Message::CancelConfirm => self.confirm = false,
            Message::Start if self.confirm && !self.running() => {
                self.confirm = false;
                match self.manager.start(
                    self.source.clone(),
                    self.destination.trim().to_owned(),
                    self.mode.key().into(),
                    self.filter.clone(),
                ) {
                    Ok(data) => {
                        self.data = data;
                        self.error.clear()
                    }
                    Err(e) => self.error = e,
                }
            }
            Message::Stop => {
                if let Err(e) = self.manager.cancel() {
                    self.error = e
                }
            }
            Message::Poll => match self.manager.status() {
                Ok(data) => self.data = data,
                Err(e) => self.error = e,
            },
            Message::OpenAdmin if !self.elevated && !self.busy => {
                self.busy = true;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(
                            kutilities_platform_windows::launch_elevated_current,
                        )
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::AdminFinished,
                );
            }
            Message::AdminFinished(result) => {
                self.busy = false;
                self.error = match result {
                    Ok(()) => "Administrator instance opened. Continue there.".into(),
                    Err(e) => e,
                }
            }
            Message::OpenOutput if !self.data.destination.is_empty() && !self.busy => {
                self.busy = true;
                let path = self.data.destination.clone();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            kutilities_platform_windows::open_directory(std::path::Path::new(&path))
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::OutputOpened,
                );
            }
            Message::OutputOpened(result) => {
                self.busy = false;
                if let Err(e) = result {
                    self.error = e
                }
            }
            _ => {}
        }
        Task::none()
    }
}
pub fn view<'a>(state: &'a State, drives: &'a [String]) -> Element<'a, Message> {
    let tabs = row![
        button("Recycle Bin")
            .style(ui::control)
            .padding(8)
            .on_press(Message::Tab(true)),
        button("Windows File Recovery")
            .style(ui::control)
            .padding(8)
            .on_press(Message::Tab(false))
    ]
    .spacing(8);
    if state.recycle_tab {
        return column![tabs, recycle::view(&state.recycle).map(Message::Recycle)]
            .spacing(10)
            .into();
    }
    let running = state.running();
    let choose = button("Choose folder").style(ui::control).padding(8);
    let start = button("Start recovery").style(ui::control).padding(9);
    let mut body=column![
        text("Windows File Recovery").size(18),
        text("Recover deleted files with Microsoft Windows File Recovery. The destination must be on a different volume; results go into a new folder.").size(12),
    ].spacing(10);
    if !state.installed {
        body=body.push(container(text("Windows File Recovery (WinFR) is not installed. Install it from Microsoft Store before recovery.").size(12)).padding(10).style(ui::icon_box));
    }
    if !state.elevated {
        let admin = button("Open KUtilities as administrator")
            .style(ui::control)
            .padding(8);
        body=body.push(container(column![text("Windows File Recovery requires administrator rights. A separate administrator instance will open after Windows approval.").size(12),
            if state.busy{admin}else{admin.on_press(Message::OpenAdmin)}].spacing(8)).padding(10).style(ui::warning));
    }
    body = body
        .push(
            row![
                column![
                    text("Source drive").size(11),
                    pick_list(
                        drives,
                        if state.source.is_empty() {
                            None
                        } else {
                            Some(state.source.clone())
                        },
                        Message::Source
                    ).style(crate::ui::select).menu_style(crate::ui::select_menu)
                    .padding(8)
                ]
                .spacing(5)
                .width(Length::Fill),
                column![
                    text("Mode").size(11),
                    pick_list(
                        [Mode::Regular, Mode::Extensive],
                        Some(state.mode),
                        Message::Mode
                    ).style(crate::ui::select).menu_style(crate::ui::select_menu)
                    .padding(8)
                ]
                .spacing(5)
            ]
            .spacing(8),
        )
        .push(
            row![
                text_input("Destination folder on another volume", &state.destination).style(crate::ui::input)
                    .on_input(Message::Destination)
                    .padding(9)
                    .width(Length::Fill),
                if running || state.busy {
                    choose
                } else {
                    choose.on_press(Message::ChooseDestination)
                }
            ]
            .spacing(8),
        )
        .push(
            text_input("Optional filter, e.g. *.jpg", &state.filter).style(crate::ui::input)
                .on_input(Message::Filter)
                .padding(9),
        )
        .push(if running {
            button("Stop recovery")
                .style(ui::control)
                .padding(9)
                .on_press(Message::Stop)
        } else if state.installed
            && state.elevated
            && !state.busy
            && !state.source.is_empty()
            && !state.destination.trim().is_empty()
        {
            start.on_press(Message::Confirm)
        } else {
            start
        })
        .push(text(format!("Status: {}", state.data.stage)).size(12));
    if state.confirm {
        body = body.push(
            container(
                column![
                    text("Start recovery and write results to a new folder?").size(13),
                    text(format!(
                        "Source: {} · Destination: {} · {}",
                        state.source, state.destination, state.mode
                    ))
                    .size(11),
                    row![
                        button("Confirm recovery")
                            .style(ui::control)
                            .padding(8)
                            .on_press(Message::Start),
                        button("Cancel")
                            .style(ui::control)
                            .padding(8)
                            .on_press(Message::CancelConfirm)
                    ]
                    .spacing(8)
                ]
                .spacing(8),
            )
            .padding(12)
            .style(ui::panel),
        );
    }
    if !state.data.destination.is_empty() {
        body = body.push(
            row![
                text(format!("Output: {}", state.data.destination))
                    .size(11)
                    .width(Length::Fill),
                button("Open output folder")
                    .style(ui::control)
                    .padding(8)
                    .on_press_maybe((!state.busy).then_some(Message::OpenOutput))
            ]
            .spacing(8),
        );
    }
    if !state.data.output.is_empty() {
        body = body.push(
            container(scrollable(text(&state.data.output).size(10)).height(160))
                .padding(8)
                .style(ui::icon_box),
        );
    }
    if let Some(error) = &state.data.error {
        body = body.push(text(error).size(11));
    }
    body = body.push(text(&state.error).size(11)).push(
        text("Microsoft Windows File Recovery is a separately installed Microsoft application.")
            .size(10),
    );
    column![tabs, scrollable(body).height(Length::Fill)]
        .spacing(10)
        .into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn confirmation_requires_installed_and_elevated() {
        let mut state = State::default();
        state.source = "C:".into();
        state.destination = "D:".into();
        let _ = state.update(Message::Confirm);
        assert!(!state.confirm);
    }
}
