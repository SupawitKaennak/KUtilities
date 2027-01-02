//! Windows cleanup handlers: scan first, select explicitly, confirm before purging.
use crate::ui;
use iced::{
    Element, Length, Task,
    widget::{button, checkbox, column, container, pick_list, row, scrollable, text},
};
use kutilities_file_tools::windows_cleanup::{Manager, Snapshot};
use std::{
    collections::HashSet,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Debug)]
pub enum Message {
    Drive(String),
    Scan,
    Refresh,
    Poll,
    AutoTick,
    Toggle(String, bool),
    Confirm,
    CancelConfirm,
    Run,
    Stop,
    Auto(bool),
    OpenAdmin,
    AdminFinished(Result<(), String>),
}
pub struct State {
    manager: Arc<Manager>,
    data: Snapshot,
    drive: String,
    selected: HashSet<String>,
    confirm: Option<Vec<String>>,
    auto: bool,
    last_refresh: Instant,
    error: String,
    elevated: bool,
    admin_busy: bool,
}
impl Default for State {
    fn default() -> Self {
        Self {
            manager: Arc::new(Manager::default()),
            data: Snapshot::default(),
            drive: String::new(),
            selected: HashSet::new(),
            confirm: None,
            auto: true,
            last_refresh: Instant::now(),
            error: String::new(),
            elevated: kutilities_file_tools::winfr::elevated(),
            admin_busy: false,
        }
    }
}
impl State {
    pub fn initialize(&mut self, drives: &[String], default: &str) {
        if !self.drive.is_empty() {
            return;
        }
        self.drive = drives
            .iter()
            .find(|d| d.eq_ignore_ascii_case(default))
            .or_else(|| drives.first())
            .cloned()
            .unwrap_or_default();
        if !self.drive.is_empty() {
            let _ = self.update(Message::Scan);
        }
    }
    pub fn running(&self) -> bool {
        matches!(
            self.data.stage.as_str(),
            "scanning" | "refreshing" | "cleaning"
        )
    }
    pub fn needs_auto_poll(&self) -> bool {
        self.auto
            && self.selected.is_empty()
            && matches!(self.data.stage.as_str(), "ready" | "finished")
    }
    fn result(&mut self, result: Result<Snapshot, String>) {
        match result {
            Ok(v) => {
                self.data = v;
                self.error.clear()
            }
            Err(e) => self.error = e,
        }
    }
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Drive(value) if !self.running() => {
                self.drive = value;
                self.selected.clear();
                self.confirm = None;
                let _ = self.update(Message::Scan);
            }
            Message::Scan if !self.running() && !self.drive.is_empty() => {
                self.confirm = None;
                self.selected.clear();
                self.last_refresh = Instant::now();
                let result = self.manager.scan(self.drive.clone());
                self.result(result);
            }
            Message::Refresh if !self.running() && self.selected.is_empty() => {
                self.last_refresh = Instant::now();
                let result = self.manager.refresh();
                self.result(result);
            }
            Message::Poll => {
                match self.manager.status() {
                    Ok(snapshot) => self.data = snapshot,
                    Err(error) => self.error = error,
                }
                if !self.running() {
                    self.selected.retain(|id| {
                        self.data
                            .categories
                            .iter()
                            .any(|c| c.id == *id && c.state == "ready")
                    });
                }
            }
            Message::AutoTick
                if self.needs_auto_poll()
                    && self.last_refresh.elapsed() >= Duration::from_secs(30) =>
            {
                let _ = self.update(Message::Refresh);
            }
            Message::Toggle(id, checked) if !self.running() => {
                if self
                    .data
                    .categories
                    .iter()
                    .any(|c| c.id == id && c.state == "ready")
                {
                    if checked {
                        self.selected.insert(id);
                    } else {
                        self.selected.remove(&id);
                    }
                    self.confirm = None;
                }
            }
            Message::Confirm if !self.running() && !self.selected.is_empty() => {
                let mut ids: Vec<_> = self.selected.iter().cloned().collect();
                ids.sort();
                self.confirm = Some(ids);
            }
            Message::CancelConfirm => self.confirm = None,
            Message::Run if !self.running() => {
                if let Some(ids) = self.confirm.take() {
                    let mut current: Vec<_> = self.selected.iter().cloned().collect();
                    current.sort();
                    if ids != current || ids.is_empty() {
                        self.error = "Selection changed; confirm again".into();
                        return Task::none();
                    }
                    self.last_refresh = Instant::now();
                    match self.manager.purge(ids) {
                        Ok(snapshot) => {
                            self.selected.clear();
                            self.data = snapshot;
                            self.error.clear()
                        }
                        Err(error) => self.error = error,
                    }
                }
            }
            Message::Stop => {
                if let Err(error) = self.manager.cancel() {
                    self.error = error;
                }
                self.auto = false;
            }
            Message::Auto(value) => {
                self.auto = value;
                self.last_refresh = Instant::now();
            }
            Message::OpenAdmin if !self.elevated && !self.admin_busy => {
                self.admin_busy = true;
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
                self.admin_busy = false;
                self.error = match result {
                    Ok(()) => "Administrator instance opened. Continue there.".into(),
                    Err(error) => error,
                };
            }
            _ => {}
        }
        Task::none()
    }
}
pub fn view<'a>(state: &'a State, drives: &'a [String]) -> Element<'a, Message> {
    let busy = state.running();
    let scan = button("Scan again").style(ui::control).padding(8);
    let stop = button("Stop").style(ui::control).padding(8);
    let mut categories = column![].spacing(3);
    for category in &state.data.categories {
        let ready = category.state == "ready"
            && !busy
            && matches!(state.data.stage.as_str(), "ready" | "finished");
        let id = category.id.clone();
        let selected = state.selected.contains(&id);
        let mark = checkbox(selected).label(format!(
            "{}{}",
            category.label,
            if category.caution { " ⚠" } else { "" }
        ));
        let mark = if ready {
            mark.on_toggle(move |checked| Message::Toggle(id.clone(), checked))
        } else {
            mark
        };
        categories = categories.push(
            container(
                row![
                    column![
                        mark,
                        text(
                            category
                                .native_description
                                .as_deref()
                                .unwrap_or(&category.description)
                        )
                        .size(10)
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    text(
                        category
                            .bytes
                            .map(super::size)
                            .unwrap_or_else(|| "—".into())
                    )
                    .size(11),
                    text(&category.state).size(10)
                ]
                .spacing(8),
            )
            .padding(8)
            .style(ui::icon_box),
        );
        if let Some(error) = &category.error {
            categories = categories.push(text(error).size(10));
        }
    }
    let selected_bytes: u64 = state
        .data
        .categories
        .iter()
        .filter(|c| state.selected.contains(&c.id))
        .filter_map(|c| c.bytes)
        .fold(0, u64::saturating_add);
    let confirm_button = button("Clean selected categories")
        .style(ui::control)
        .padding(9);
    let warning: Element<'_, Message> = if !state.elevated {
        let admin = button("Open as administrator")
            .style(ui::control)
            .padding(7);
        container(row![text("Some categories may need administrator rights. Permission failures are shown per category.").size(11).width(Length::Fill),if state.admin_busy{admin}else{admin.on_press(Message::OpenAdmin)}].spacing(8)).padding(9).style(ui::warning).into()
    } else {
        iced::widget::Space::new().height(0).into()
    };
    let mut body=column![
        row![text("Windows Disk Cleanup").size(18),iced::widget::Space::new().width(Length::Fill),
            pick_list(drives,if state.drive.is_empty(){None}else{Some(state.drive.clone())},Message::Drive).style(crate::ui::select).menu_style(crate::ui::select_menu).padding(8),
            if busy{stop.on_press(Message::Stop)}else{scan.on_press(Message::Scan)}].spacing(8),
        text("Select categories yourself. Windows estimates may change; Recycle Bin is deleted permanently.").size(11),
        warning,
        row![checkbox(state.auto).label("Refresh automatically when nothing is selected").on_toggle(Message::Auto),
            text(format!("{}{}",state.data.stage,state.data.current.as_ref().map(|s|format!(" · {s}")).unwrap_or_default())).size(11)].spacing(10),
        scrollable(categories).height(340),
        row![text(format!("{} selected · estimated {}",state.selected.len(),super::size(selected_bytes))).size(12).width(Length::Fill),
            if !busy && !state.selected.is_empty(){confirm_button.on_press(Message::Confirm)}else{confirm_button}].spacing(8),
        text(&state.error).size(11),
    ].spacing(9);
    if let Some(ids) = &state.confirm {
        let names = ids
            .iter()
            .filter_map(|id| {
                state
                    .data
                    .categories
                    .iter()
                    .find(|c| &c.id == id)
                    .map(|c| c.label.clone())
            })
            .collect::<Vec<_>>()
            .join(", ");
        body = body.push(
            container(
                column![
                    text("Permanently clean these Windows categories?").size(13),
                    text(names).size(11),
                    row![
                        button("Confirm cleanup")
                            .style(ui::control)
                            .padding(8)
                            .on_press(Message::Run),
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
    if !state.data.results.is_empty() {
        for result in &state.data.results {
            body = body.push(
                text(format!(
                    "{}: {}",
                    result.label,
                    if result.success {
                        "Done"
                    } else {
                        result.error.as_deref().unwrap_or("Failed")
                    }
                ))
                .size(11),
            );
        }
    }
    scrollable(body).height(Length::Fill).into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_does_not_preselect_or_confirm_empty_categories() {
        let mut state = State::default();
        assert!(state.selected.is_empty());
        let _ = state.update(Message::Confirm);
        assert!(state.confirm.is_none());
        let _ = state.update(Message::Toggle("bin".into(), true));
        assert!(state.selected.is_empty());
    }
}
