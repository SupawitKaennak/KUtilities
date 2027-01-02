//! Iced interface for the shared firewall service. Changes require administrator rights and confirmation.
use crate::ui;
use iced::{
    Element, Length, Task,
    widget::{button, column, container, pick_list, row, scrollable, text, text_input},
};
use kutilities_network_tools::firewall::{self, FirewallChange, Snapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Outbound,
    Inbound,
}
impl std::fmt::Display for Direction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Outbound => "Outbound",
            Self::Inbound => "Inbound",
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    Block,
    Allow,
}
impl std::fmt::Display for Policy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Block => "Block",
            Self::Allow => "Allow",
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileChoice {
    Private,
    Public,
    Domain,
    Any,
}
impl std::fmt::Display for ProfileChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Private => "Private",
            Self::Public => "Public",
            Self::Domain => "Domain",
            Self::Any => "Any",
        })
    }
}

#[derive(Clone)]
pub enum Message {
    Refresh,
    Loaded(Result<Snapshot, String>),
    Name(String),
    ChooseProgram,
    ProgramChosen(Result<Option<String>, String>),
    Direction(Direction),
    Policy(Policy),
    Profile(ProfileChoice),
    Propose(FirewallChange),
    Cancel,
    Confirm,
    Changed(Result<(), String>),
    OpenAdmin,
    AdminFinished(Result<(), String>),
}
impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FirewallMessage([redacted])")
    }
}
pub struct State {
    pub busy: bool,
    loaded: bool,
    read_ok: bool,
    elevated: bool,
    data: Snapshot,
    pending: Option<FirewallChange>,
    name: String,
    program: String,
    direction: Direction,
    policy: Policy,
    profile: ProfileChoice,
    status: String,
}
impl Default for State {
    fn default() -> Self {
        Self {
            busy: false,
            loaded: false,
            read_ok: false,
            elevated: firewall::elevated(),
            data: Snapshot::default(),
            pending: None,
            name: String::new(),
            program: String::new(),
            direction: Direction::Outbound,
            policy: Policy::Block,
            profile: ProfileChoice::Private,
            status: String::new(),
        }
    }
}
impl State {
    pub fn initialize(&mut self) -> Task<Message> {
        if self.loaded || self.busy {
            Task::none()
        } else {
            self.update(Message::Refresh)
        }
    }
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Refresh if !self.busy => {
                self.busy = true;
                self.loaded = true;
                self.pending = None;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(firewall::snapshot)
                            .await
                            .map_err(|e| e.to_string())?
                    },
                    Message::Loaded,
                );
            }
            Message::Loaded(result) => {
                self.busy = false;
                match result {
                    Ok(data) => {
                        self.data = data;
                        self.read_ok = true;
                        self.status.clear()
                    }
                    Err(e) => {
                        self.data = Snapshot::default();
                        self.pending = None;
                        self.read_ok = false;
                        self.status = e
                    }
                }
            }
            Message::Name(value) if !self.busy => {
                self.name = value;
                self.pending = None;
            }
            Message::Direction(value) if !self.busy => {
                self.direction = value;
                self.pending = None;
            }
            Message::Policy(value) if !self.busy => {
                self.policy = value;
                self.pending = None;
            }
            Message::Profile(value) if !self.busy => {
                self.profile = value;
                self.pending = None;
            }
            Message::ChooseProgram if !self.busy => {
                self.busy = true;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(|| {
                            Ok(rfd::FileDialog::new()
                                .add_filter("Windows executable", &["exe"])
                                .pick_file()
                                .map(|p| p.to_string_lossy().into_owned()))
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::ProgramChosen,
                );
            }
            Message::ProgramChosen(result) => {
                self.busy = false;
                match result {
                    Ok(Some(path)) => {
                        self.program = path;
                        self.pending = None
                    }
                    Ok(None) => {}
                    Err(e) => self.status = e,
                }
            }
            Message::Propose(change) if !self.busy && self.elevated && self.read_ok => {
                match change.validate() {
                    Ok(()) => {
                        self.pending = Some(change);
                        self.status.clear()
                    }
                    Err(e) => self.status = e,
                }
            }
            Message::Cancel => self.pending = None,
            Message::Confirm if !self.busy && self.elevated && self.read_ok => {
                if let Some(change) = self.pending.take() {
                    self.busy = true;
                    self.status = "Applying firewall change…".into();
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                firewall::perform_if_elevated(change)
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        Message::Changed,
                    );
                }
            }
            Message::Changed(result) => {
                self.busy = false;
                match result {
                    Ok(()) => {
                        self.status = "Change applied; refreshing…".into();
                        return self.update(Message::Refresh);
                    }
                    Err(e) => self.status = e,
                }
            }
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
                self.status = match result {
                    Ok(()) => "Administrator instance opened. Continue there.".into(),
                    Err(e) => e,
                }
            }
            _ => {}
        }
        Task::none()
    }
}
fn summary(change: &FirewallChange) -> String {
    match change {
        FirewallChange::SetProfile { profile, enabled } => format!(
            "{} the {} firewall profile",
            if *enabled { "Enable" } else { "Disable" },
            profile
        ),
        FirewallChange::CreateRule {
            name,
            program,
            direction,
            policy,
            profile,
        } => format!("Create rule ‘{name}’\n{program}\n{direction} · {policy} · {profile}"),
        FirewallChange::SetRule { id, enabled } => {
            format!("{} rule {id}", if *enabled { "Enable" } else { "Disable" })
        }
        FirewallChange::DeleteRule { id } => format!("Delete rule {id}"),
    }
}
pub fn view(state: &State) -> Element<'_, Message> {
    let mut profiles = column![].spacing(6);
    for profile in &state.data.profiles {
        let enabled = profile.enabled_state();
        let b = button(if enabled == Some(true) {
            "Disable"
        } else {
            "Enable"
        })
        .style(ui::control)
        .padding(7)
        .on_press_maybe(
            (!state.busy && state.elevated && state.read_ok)
                .then(|| {
                    enabled.map(|value| {
                        Message::Propose(FirewallChange::SetProfile {
                            profile: profile.name.clone(),
                            enabled: !value,
                        })
                    })
                })
                .flatten(),
        );
        profiles = profiles.push(
            container(
                row![
                    column![
                        text(&profile.name).size(13),
                        text(format!(
                            "{} · In: {} · Out: {}",
                            match enabled {
                                Some(true) => "On",
                                Some(false) => "Off",
                                None => "Unknown",
                            },
                            profile.inbound,
                            profile.outbound
                        ))
                        .size(11)
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    b
                ]
                .spacing(8),
            )
            .padding(9)
            .style(ui::panel),
        );
    }
    let mut rules = column![].spacing(5);
    for rule in &state.data.rules {
        let enabled = rule.enabled_state();
        let toggle = button(if enabled == Some(true) {
            "Disable"
        } else {
            "Enable"
        })
        .style(ui::control)
        .padding(7)
        .on_press_maybe(
            (!state.busy && state.elevated && state.read_ok)
                .then(|| {
                    enabled.map(|value| {
                        Message::Propose(FirewallChange::SetRule {
                            id: rule.id.clone(),
                            enabled: !value,
                        })
                    })
                })
                .flatten(),
        );
        let delete = button("Delete")
            .style(ui::control)
            .padding(7)
            .on_press_maybe((!state.busy && state.elevated && state.read_ok).then(|| {
                Message::Propose(FirewallChange::DeleteRule {
                    id: rule.id.clone(),
                })
            }));
        rules = rules.push(
            container(
                row![
                    column![
                        text(&rule.name).size(12),
                        text(&rule.program).size(10),
                        text(format!(
                            "{} · {} · {} · {}",
                            rule.direction, rule.action, rule.profile, rule.enabled
                        ))
                        .size(10)
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    toggle,
                    delete
                ]
                .spacing(6),
            )
            .padding(8)
            .style(ui::panel),
        );
    }
    let mut body=column![row![text("Windows Defender Firewall").size(18).width(Length::Fill),
        button("Refresh").style(ui::control).padding(8).on_press_maybe((!state.busy).then_some(Message::Refresh))].spacing(8),
        text("Effective settings may be controlled by organization policy. Only rules created by KUtilities are listed and editable.").size(11)].spacing(10);
    if !state.elevated {
        body = body.push(
            container(
                row![
                    text("Administrator rights are required to change firewall settings.")
                        .size(12)
                        .width(Length::Fill),
                    button("Open as administrator")
                        .style(ui::control)
                        .padding(8)
                        .on_press_maybe((!state.busy).then_some(Message::OpenAdmin))
                ]
                .spacing(8),
            )
            .padding(10)
            .style(ui::warning),
        );
    }
    body = body
        .push(profiles)
        .push(text("Create a program rule").size(15))
        .push(
            text_input("Rule name", &state.name).style(crate::ui::input)
                .on_input(Message::Name)
                .padding(8),
        )
        .push(
            row![
                text(if state.program.is_empty() {
                    "Choose an executable"
                } else {
                    &state.program
                })
                .size(11)
                .width(Length::Fill),
                button("Choose .exe")
                    .style(ui::control)
                    .padding(8)
                    .on_press_maybe((!state.busy).then_some(Message::ChooseProgram))
            ]
            .spacing(8),
        )
        .push(
            row![
                pick_list(
                    [Direction::Outbound, Direction::Inbound],
                    Some(state.direction),
                    Message::Direction
                ).style(crate::ui::select).menu_style(crate::ui::select_menu)
                .padding(8),
                pick_list(
                    [Policy::Block, Policy::Allow],
                    Some(state.policy),
                    Message::Policy
                ).style(crate::ui::select).menu_style(crate::ui::select_menu)
                .padding(8),
                pick_list(
                    [
                        ProfileChoice::Private,
                        ProfileChoice::Public,
                        ProfileChoice::Domain,
                        ProfileChoice::Any
                    ],
                    Some(state.profile),
                    Message::Profile
                ).style(crate::ui::select).menu_style(crate::ui::select_menu)
                .padding(8)
            ]
            .spacing(8),
        )
        .push(
            button("Create rule")
                .style(ui::control)
                .padding(8)
                .on_press_maybe(
                    (!state.busy
                        && state.elevated
                        && state.read_ok
                        && !state.name.trim().is_empty()
                        && !state.program.is_empty())
                    .then(|| {
                        Message::Propose(FirewallChange::CreateRule {
                            name: state.name.trim().into(),
                            program: state.program.clone(),
                            direction: state.direction.to_string(),
                            policy: state.policy.to_string(),
                            profile: state.profile.to_string(),
                        })
                    }),
                ),
        )
        .push(text("KUtilities rules (up to 100)").size(15))
        .push(scrollable(rules).height(180))
        .push(text(&state.status).size(11));
    let content = scrollable(body).height(Length::Fill);
    if let Some(change) = &state.pending {
        let confirm = container(
            column![
                text("Confirm firewall change").size(14),
                text(summary(change)).size(11),
                row![
                    button("Confirm")
                        .style(ui::control)
                        .padding(8)
                        .on_press(Message::Confirm),
                    button("Cancel")
                        .style(ui::control)
                        .padding(8)
                        .on_press(Message::Cancel)
                ]
                .spacing(8)
            ]
            .spacing(10),
        )
        .padding(18)
        .width(440)
        .style(ui::warning);
        let overlay = iced::widget::mouse_area(
            container(confirm)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(|_| container::Style {
                    background: Some(iced::Color::from_rgba(0.0, 0.0, 0.0, 0.55).into()),
                    ..Default::default()
                }),
        )
        .on_press(Message::Cancel);
        return iced::widget::stack![content, overlay].into();
    }
    content.into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn non_admin_cannot_stage_a_firewall_change() {
        let mut state = State::default();
        state.elevated = false;
        let _ = state.update(Message::Propose(FirewallChange::SetProfile {
            profile: "Public".into(),
            enabled: false,
        }));
        assert!(state.pending.is_none());
    }
    #[test]
    fn confirmed_mutation_requires_a_valid_explicit_proposal() {
        let mut state = State::default();
        state.elevated = true;
        state.read_ok = true;
        let _ = state.update(Message::Propose(FirewallChange::DeleteRule {
            id: "KUtilities-*".into(),
        }));
        assert!(state.pending.is_none());
        let _ = state.update(Message::Confirm);
        assert!(!state.busy);
        let _ = state.update(Message::Propose(FirewallChange::SetProfile {
            profile: "Public".into(),
            enabled: false,
        }));
        assert!(state.pending.is_some());
        let _ = state.update(Message::Cancel);
        assert!(state.pending.is_none());
    }
    #[test]
    fn failed_refresh_discards_stale_confirmation_and_blocks_changes() {
        let mut state = State::default();
        state.elevated = true;
        state.read_ok = true;
        let _ = state.update(Message::Propose(FirewallChange::SetProfile {
            profile: "Public".into(),
            enabled: false,
        }));
        assert!(state.pending.is_some());
        let _ = state.update(Message::Loaded(Err("unavailable".into())));
        assert!(state.pending.is_none());
        assert!(!state.read_ok);
        let _ = state.update(Message::Propose(FirewallChange::SetProfile {
            profile: "Public".into(),
            enabled: false,
        }));
        assert!(state.pending.is_none());
    }
}
