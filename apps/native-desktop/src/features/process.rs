//! Process table and guarded process actions backed by the existing Windows service.
mod icons;
use crate::ui;
use iced::{
    Element, Length, Task,
    widget::{
        Space, button, column, container, mouse_area, pick_list, row, scrollable, text, text_input,
    },
};
use kutilities_system_monitor::boost::{BoostManager, StopOutcome};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Process {
    pid: u32,
    name: String,
    cpu: f32,
    memory: u64,
    io_rate: Option<f64>,
    status: String,
    user: String,
    token: Option<String>,
    priority: String,
    path: String,
    threads: Option<u32>,
    cpu_time_ms: Option<u64>,
    affinity: Option<String>,
    run_time: u64,
    icon: Option<iced::widget::image::Handle>,
}
#[derive(Clone, Debug)]
pub struct Snapshot {
    items: Vec<Process>,
    cpu: f32,
    used: u64,
    total: u64,
    boost: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Name,
    Pid,
    Cpu,
    Memory,
    Io,
    Status,
    Priority,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Priority {
    Idle,
    BelowNormal,
    Normal,
    AboveNormal,
    High,
}
impl Priority {
    const ALL: [Self; 5] = [
        Self::Idle,
        Self::BelowNormal,
        Self::Normal,
        Self::AboveNormal,
        Self::High,
    ];
    fn key(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::BelowNormal => "below_normal",
            Self::Normal => "normal",
            Self::AboveNormal => "above_normal",
            Self::High => "high",
        }
    }
}
impl std::fmt::Display for Priority {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Idle => "Idle",
            Self::BelowNormal => "Below normal",
            Self::Normal => "Normal",
            Self::AboveNormal => "Above normal",
            Self::High => "High",
        })
    }
}
#[derive(Clone, Copy, Debug)]
pub enum PathAction {
    OpenFolder,
    CopyPath,
}
#[derive(Clone, Debug)]
pub enum Message {
    Refresh,
    Finished(Result<Snapshot, String>),
    PollBoost,
    BoostPolled(u64, Result<bool, String>),
    Search(String),
    Select(u32, Option<String>),
    Context(u32, Option<String>),
    CloseContext,
    Sort(Sort),
    ConfirmEnd,
    CancelEnd,
    End,
    StartBoost,
    SetPriority(Priority),
    PathAction(PathAction),
    OpenAdmin,
    AdminFinished(Result<(), String>),
    StopBoost,
    ActionFinished(Result<String, String>),
}
pub struct State {
    pub busy: bool,
    query: String,
    items: Vec<Process>,
    selected: Option<Process>,
    confirm: bool,
    context: bool,
    sort: Sort,
    descending: bool,
    status: String,
    permission_denied: bool,
    cpu: f32,
    used: u64,
    total: u64,
    pub boost_active: bool,
    boost: Arc<BoostManager>,
    boost_epoch: u64,
    boost_polling: bool,
}
impl Default for State {
    fn default() -> Self {
        Self {
            busy: false,
            query: String::new(),
            items: Vec::new(),
            selected: None,
            confirm: false,
            context: false,
            sort: Sort::Memory,
            descending: true,
            status: String::new(),
            permission_denied: false,
            cpu: 0.0,
            used: 0,
            total: 0,
            boost_active: false,
            boost: Arc::new(BoostManager::default()),
            boost_epoch: 0,
            boost_polling: false,
        }
    }
}
fn snapshot(boost: &BoostManager, query: &str) -> Result<Snapshot, String> {
    let data = kutilities_system_monitor::process_only_snapshot();
    let active = boost.status()?.map(|value| {
        format!(
            "PID {} · {} → {}",
            value.pid, value.original_priority, value.current_priority
        )
    });
    let cores = data.cpu_cores.len().max(1) as f32;
    let query = query.to_lowercase();
    let mut budget = icons::PER_REFRESH;
    let items = data
        .processes
        .into_iter()
        .map(|p| {
            let name = p.name;
            let path = p.path.unwrap_or_default();
            let user = p.user.unwrap_or_default();
            let matches = query.is_empty()
                || name.to_lowercase().contains(&query)
                || path.to_lowercase().contains(&query)
                || user.to_lowercase().contains(&query)
                || p.pid.to_string().contains(&query);
            let icon = if matches {
                icons::get(p.pid, p.creation_time.as_deref(), &path, &mut budget)
            } else {
                None
            };
            Process {
                pid: p.pid,
                name,
                cpu: (p.cpu_percent / cores).max(0.0),
                memory: p.memory,
                io_rate: p.io_bytes_per_second.filter(|v| v.is_finite() && *v >= 0.0),
                status: p.status,
                user,
                token: p.creation_time,
                priority: p.priority.unwrap_or_else(|| "—".into()),
                path,
                threads: p.threads,
                cpu_time_ms: p.cpu_time_ms,
                affinity: p.affinity,
                run_time: p.run_time,
                icon,
            }
        })
        .collect();
    Ok(Snapshot {
        items,
        cpu: data.cpu_percent,
        used: data.used_memory,
        total: data.total_memory,
        boost: active,
    })
}
fn path_action(pid: u32, token: &str, action: PathAction) -> Result<String, String> {
    let path = kutilities_system_monitor::boost::executable_path(pid, token)?;
    match action {
        PathAction::CopyPath => {
            let value = path
                .to_str()
                .ok_or("Executable path is not valid Unicode")?;
            kutilities_clipboard::write_text(value)?;
            Ok("Executable path copied".into())
        }
        PathAction::OpenFolder => {
            let folder = path
                .parent()
                .filter(|folder| folder.is_dir())
                .ok_or("Executable folder is unavailable")?;
            kutilities_platform_windows::open_directory(folder)?;
            Ok("Executable folder opened".into())
        }
    }
}
impl State {
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Search(value) => self.query = value,
            Message::Select(pid, token) => {
                self.selected = self
                    .items
                    .iter()
                    .find(|p| p.pid == pid && p.token == token)
                    .cloned();
                self.confirm = false;
                self.context = false;
            }
            Message::Context(pid, token) => {
                self.selected = self
                    .items
                    .iter()
                    .find(|p| p.pid == pid && p.token == token)
                    .cloned();
                self.confirm = false;
                self.context = self.selected.is_some();
            }
            Message::CloseContext => self.context = false,
            Message::Sort(field) => {
                if self.sort == field {
                    self.descending = !self.descending;
                } else {
                    self.sort = field;
                    self.descending = matches!(field, Sort::Cpu | Sort::Memory | Sort::Io);
                }
            }
            Message::Refresh if !self.busy => {
                self.busy = true;
                self.boost_epoch = self.boost_epoch.wrapping_add(1);
                let boost = Arc::clone(&self.boost);
                let query = self.query.clone();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || snapshot(&boost, &query))
                            .await
                            .map_err(|e| e.to_string())?
                    },
                    Message::Finished,
                );
            }
            Message::Refresh => {}
            Message::PollBoost if self.boost_active && !self.busy && !self.boost_polling => {
                self.boost_polling = true;
                let epoch = self.boost_epoch;
                let boost = Arc::clone(&self.boost);
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            boost.status().map(|value| value.is_some())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    move |result| Message::BoostPolled(epoch, result),
                );
            }
            Message::PollBoost => {}
            Message::BoostPolled(epoch, result) => {
                self.boost_polling = false;
                if epoch == self.boost_epoch && !self.busy {
                    match result {
                        Ok(active) => {
                            self.boost_active = active;
                            if !active {
                                self.status = "Temporary priority is no longer active".into();
                            }
                        }
                        Err(error) => {
                            self.status = format!("Cannot check temporary priority: {error}")
                        }
                    }
                }
            }
            Message::Finished(result) => {
                self.busy = false;
                match result {
                    Ok(data) => {
                        self.cpu = data.cpu;
                        self.used = data.used;
                        self.total = data.total;
                        let was_active = self.boost_active;
                        self.boost_active = data.boost.is_some();
                        if let Some(active) = data.boost {
                            self.status = format!("Temporary priority: {active}")
                        } else if was_active && self.status.starts_with("Temporary priority: ") {
                            self.status = "Temporary priority is no longer active".into();
                        };
                        if let Some(selected) = &self.selected {
                            self.selected = data
                                .items
                                .iter()
                                .find(|p| p.pid == selected.pid && p.token == selected.token)
                                .cloned();
                        }
                        if self.selected.is_none() {
                            self.confirm = false;
                            self.context = false;
                        }
                        self.items = data.items
                    }
                    Err(e) => self.status = e,
                }
            }
            Message::ConfirmEnd => {
                self.context = false;
                if self.selected.as_ref().is_some_and(|p| p.token.is_some()) {
                    self.confirm = true
                }
            }
            Message::CancelEnd => self.confirm = false,
            Message::End if self.confirm && !self.busy => {
                self.confirm = false;
                if let Some((pid, token)) = self
                    .selected
                    .as_ref()
                    .and_then(|p| p.token.clone().map(|t| (p.pid, t)))
                {
                    self.busy = true;
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                kutilities_system_monitor::boost::terminate_process(pid, &token)
                                    .map(|_| format!("Process {pid} ended"))
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        Message::ActionFinished,
                    );
                }
            }
            Message::StartBoost if !self.busy => {
                if let Some((pid, token)) = self
                    .selected
                    .as_ref()
                    .and_then(|p| p.token.clone().map(|t| (p.pid, t)))
                {
                    self.busy = true;
                    let boost = Arc::clone(&self.boost);
                    self.boost_epoch = self.boost_epoch.wrapping_add(1);
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                boost.start(pid, &token).map(|b| {
                                    format!(
                                        "Temporary priority applied to PID {} ({} → {})",
                                        b.pid, b.original_priority, b.current_priority
                                    )
                                })
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        Message::ActionFinished,
                    );
                }
            }
            Message::SetPriority(level) if !self.busy && !self.boost_active => {
                if let Some((pid, token)) = self
                    .selected
                    .as_ref()
                    .and_then(|p| p.token.clone().map(|t| (p.pid, t)))
                {
                    self.context = false;
                    self.busy = true;
                    let boost = Arc::clone(&self.boost);
                    self.boost_epoch = self.boost_epoch.wrapping_add(1);
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                boost.set_priority(pid, &token, level.key()).map(|b| {
                                    format!(
                                        "Temporary priority applied to PID {} ({} → {})",
                                        b.pid, b.original_priority, b.current_priority
                                    )
                                })
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        Message::ActionFinished,
                    );
                }
            }
            Message::PathAction(action) if !self.busy => {
                if let Some((pid, token)) = self
                    .selected
                    .as_ref()
                    .and_then(|p| p.token.clone().map(|t| (p.pid, t)))
                {
                    self.context = false;
                    self.busy = true;
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || path_action(pid, &token, action))
                                .await
                                .map_err(|e| e.to_string())?
                        },
                        Message::ActionFinished,
                    );
                }
            }
            Message::StopBoost if !self.busy => {
                self.busy = true;
                let boost = Arc::clone(&self.boost);
                self.boost_epoch = self.boost_epoch.wrapping_add(1);
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            boost.stop().map(|outcome| {
                                match outcome {
                                    StopOutcome::Restored => "Original priority restored",
                                    StopOutcome::ChangedExternally => {
                                        "Priority changed externally; left unchanged"
                                    }
                                    StopOutcome::Exited => "Process already exited",
                                    StopOutcome::Inactive => "No active boost",
                                }
                                .to_string()
                            })
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::ActionFinished,
                );
            }
            Message::End
            | Message::StartBoost
            | Message::StopBoost
            | Message::SetPriority(_)
            | Message::PathAction(_) => {}
            Message::ActionFinished(result) => {
                self.busy = false;
                self.permission_denied = result
                    .as_ref()
                    .err()
                    .is_some_and(|e| e.contains("(os error 5)"));
                self.status = match result {
                    Ok(s) => s,
                    Err(e) => format!("Error: {e}"),
                };
                return self.update(Message::Refresh);
            }
            Message::OpenAdmin if self.permission_denied && !self.busy => {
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
                    Ok(()) => "Administrator instance opened".into(),
                    Err(error) => error,
                };
            }
            Message::OpenAdmin => {}
        }
        Task::none()
    }
}
fn filtered_sorted(state: &State) -> Vec<&Process> {
    let query = state.query.to_lowercase();
    let mut items: Vec<_> = state
        .items
        .iter()
        .filter(|p| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.user.to_lowercase().contains(&query)
                || p.path.to_lowercase().contains(&query)
                || p.pid.to_string().contains(&query)
        })
        .collect();
    items.sort_by(|a, b| {
        let order = match state.sort {
            Sort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            Sort::Pid => a.pid.cmp(&b.pid),
            Sort::Cpu => a.cpu.total_cmp(&b.cpu),
            Sort::Memory => a.memory.cmp(&b.memory),
            Sort::Io => a
                .io_rate
                .unwrap_or(-1.0)
                .total_cmp(&b.io_rate.unwrap_or(-1.0)),
            Sort::Status => a.status.to_lowercase().cmp(&b.status.to_lowercase()),
            Sort::Priority => priority_rank(&a.priority).cmp(&priority_rank(&b.priority)),
        };
        (if state.descending {
            order.reverse()
        } else {
            order
        })
        .then(a.pid.cmp(&b.pid))
    });
    items
}
fn priority_rank(priority: &str) -> i8 {
    match priority {
        "Idle" => 0,
        "Below normal" => 1,
        "Normal" => 2,
        "Above normal" => 3,
        "High" => 4,
        "Realtime" => 5,
        _ => -1,
    }
}
fn header(label: &str, field: Sort, state: &State, width: Length) -> Element<'static, Message> {
    let marker = if state.sort == field {
        if state.descending { " ↓" } else { " ↑" }
    } else {
        ""
    };
    button(text(format!("{label}{marker}")).size(11))
        .width(width)
        .padding(7)
        .style(ui::control)
        .on_press(Message::Sort(field))
        .into()
}
fn format_elapsed(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds / 3_600) % 24;
    let minutes = (seconds / 60) % 60;
    let seconds = seconds % 60;
    if days > 0 {
        format!("{days}d {hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    }
}

fn process_details(process: &Process) -> Element<'_, Message> {
    fn field(label: &'static str, value: String) -> Element<'static, Message> {
        column![text(label).size(11), text(value).size(12)]
            .spacing(3)
            .width(Length::Fill)
            .into()
    }
    let cpu_time = process
        .cpu_time_ms
        .map(|ms| format!("{}.{:03}", format_elapsed(ms / 1000), ms % 1000))
        .unwrap_or_else(|| "—".into());
    let threads = process
        .threads
        .map(|value| value.to_string())
        .unwrap_or_else(|| "—".into());
    let affinity = process.affinity.clone().unwrap_or_else(|| "—".into());
    let user = if process.user.is_empty() {
        "—"
    } else {
        &process.user
    };
    let path = if process.path.is_empty() {
        "—"
    } else {
        &process.path
    };
    container(
        column![
            text(format!("{} · PID {}", process.name, process.pid)).size(13),
            row![
                field("User", user.to_string()),
                field("Priority", process.priority.clone()),
                field("Threads", threads)
            ]
            .spacing(10),
            row![
                field("CPU time", cpu_time),
                field("Running for", format_elapsed(process.run_time)),
                field("CPU affinity", affinity)
            ]
            .spacing(10),
            text(format!("Path: {path}")).size(11),
        ]
        .spacing(8),
    )
    .padding(10)
    .width(Length::Fill)
    .style(ui::icon_box)
    .into()
}
pub fn view(state: &State) -> Element<'_, Message> {
    let rows = filtered_sorted(state);
    let count = rows.len();
    let mut list = column![].spacing(2);
    for p in rows {
        let selected = state
            .selected
            .as_ref()
            .is_some_and(|s| s.pid == p.pid && s.token == p.token);
        let io = p
            .io_rate
            .map(|v| format!("{:.1} MB/s", v / 1_000_000.0))
            .unwrap_or_else(|| "—".into());
        let icon: Element<'_, Message> = if let Some(handle) = &p.icon {
            iced::widget::image(handle.clone())
                .width(16)
                .height(16)
                .into()
        } else {
            ui::icon(include_bytes!("../ui/icons/file-cog.svg"))
                .width(16)
                .height(16)
                .into()
        };
        let row = row![
            row![icon, text(&p.name).size(12)]
                .spacing(7)
                .width(Length::Fill),
            text(p.pid.to_string()).size(11).width(70),
            text(format!("{:.1}%", p.cpu)).size(11).width(68),
            text(format!("{:.1} MB", p.memory as f64 / 1_048_576.0))
                .size(11)
                .width(95),
            text(io).size(11).width(95),
            text(&p.status).size(11).width(76),
            text(&p.priority).size(11).width(85),
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center);
        let choice = button(row)
            .width(Length::Fill)
            .padding(7)
            .style(move |theme, status| {
                let mut style = ui::card(theme, status);
                style.border.radius = 5.0.into();
                if selected {
                    style.border.color = if ui::dark(theme) {
                        iced::Color::from_rgb8(170, 170, 170)
                    } else {
                        iced::Color::from_rgb8(90, 90, 90)
                    };
                }
                style
            })
            .on_press(Message::Select(p.pid, p.token.clone()));
        let actions = button(text("⋯").size(18))
            .width(36)
            .padding(5)
            .style(ui::control)
            .on_press(Message::Context(p.pid, p.token.clone()));
        list = list.push(
            mouse_area(row![choice, actions].spacing(4))
                .on_right_press(Message::Context(p.pid, p.token.clone())),
        );
    }
    let can_act = state.selected.as_ref().is_some_and(|p| p.token.is_some()) && !state.busy;
    let end = button("End task").style(ui::control).padding(8);
    let end = if can_act {
        end.on_press(Message::ConfirmEnd)
    } else {
        end
    };
    let boost = button("Temporary boost").style(ui::control).padding(8);
    let boost = if can_act && !state.boost_active {
        boost.on_press(Message::StartBoost)
    } else {
        boost
    };
    let restore = button("Restore priority").style(ui::control).padding(8);
    let restore = if state.boost_active && !state.busy {
        restore.on_press(Message::StopBoost)
    } else {
        restore
    };
    let detail: Element<'_, Message> = state
        .selected
        .as_ref()
        .map(process_details)
        .unwrap_or_else(|| text("Select a process to view its details").size(12).into());
    let memory_pct = if state.total > 0 {
        100.0 * state.used as f64 / state.total as f64
    } else {
        0.0
    };
    let mut body = column![
        row![
            text("Processes").size(18),
            Space::new().width(Length::Fill),
            text(format!("CPU {:.1}% · Memory {:.1}%", state.cpu, memory_pct)).size(12),
            button("Refresh")
                .style(ui::control)
                .padding(8)
                .on_press(Message::Refresh)
        ]
        .spacing(8),
        row![
            text_input("Search name, path, user or PID", &state.query)
                .style(ui::input)
                .on_input(Message::Search)
                .padding(9)
                .width(Length::Fill),
            text(format!("{count} / {}", state.items.len())).size(11)
        ]
        .spacing(8),
        row![
            header("Name", Sort::Name, state, Length::Fill),
            header("PID", Sort::Pid, state, 70.into()),
            header("CPU", Sort::Cpu, state, 68.into()),
            header("Memory", Sort::Memory, state, 95.into()),
            header("I/O", Sort::Io, state, 95.into()),
            header("Status", Sort::Status, state, 76.into()),
            header("Priority", Sort::Priority, state, 85.into()),
            Space::new().width(36)
        ]
        .spacing(4),
        container(scrollable(list).height(285))
            .width(Length::Fill)
            .style(ui::icon_box),
    ]
    .spacing(8);
    if state.context {
        let name = state
            .selected
            .as_ref()
            .map(|p| p.name.as_str())
            .unwrap_or("Process");
        let end = button("End task…").style(ui::control).padding(8);
        let boost = button("Temporary boost").style(ui::control).padding(8);
        let open = button("Open folder").style(ui::control).padding(8);
        let copy = button("Copy path").style(ui::control).padding(8);
        let priority: Element<'_, Message> = if can_act && !state.boost_active {
            pick_list(
                Priority::ALL.as_slice(),
                None::<Priority>,
                Message::SetPriority,
            )
            .placeholder("Set temporary CPU priority")
            .style(ui::select)
            .menu_style(ui::select_menu)
            .padding(8)
            .into()
        } else {
            text(if state.boost_active {
                "Restore the active priority before changing it"
            } else {
                "Process identity unavailable"
            })
            .size(11)
            .into()
        };
        body = body.push(
            container(
                column![
                    text(format!("Actions · {name}")).size(12),
                    row![
                        if can_act {
                            end.on_press(Message::ConfirmEnd)
                        } else {
                            end
                        },
                        if can_act && !state.boost_active {
                            boost.on_press(Message::StartBoost)
                        } else {
                            boost
                        },
                        button("Close")
                            .style(ui::control)
                            .padding(8)
                            .on_press(Message::CloseContext)
                    ]
                    .spacing(8),
                    row![
                        priority,
                        if can_act {
                            open.on_press(Message::PathAction(PathAction::OpenFolder))
                        } else {
                            open
                        },
                        if can_act {
                            copy.on_press(Message::PathAction(PathAction::CopyPath))
                        } else {
                            copy
                        }
                    ]
                    .spacing(8)
                ]
                .spacing(8),
            )
            .padding(10)
            .width(Length::Fill)
            .style(ui::icon_box),
        );
    }
    body = body
        .push(detail)
        .push(row![end, boost, restore].spacing(8))
        .push(text(&state.status).size(11));
    if state.permission_denied {
        let admin = button("Open as administrator")
            .style(ui::control)
            .padding(8);
        body = body.push(container(row![text("Access denied. Administrator rights may help; protected processes can remain inaccessible.").size(11).width(Length::Fill), if !state.busy { admin.on_press(Message::OpenAdmin) } else { admin }].spacing(8)).padding(10).width(Length::Fill).style(ui::warning));
    }
    if state.confirm {
        body = body.push(
            container(
                column![
                    text("Ending a process can cause data loss. End the selected process?")
                        .size(12),
                    row![
                        button("Confirm end task")
                            .style(ui::control)
                            .padding(8)
                            .on_press(Message::End),
                        button("Cancel")
                            .style(ui::control)
                            .padding(8)
                            .on_press(Message::CancelEnd)
                    ]
                    .spacing(8)
                ]
                .spacing(8),
            )
            .padding(10)
            .width(Length::Fill)
            .style(ui::warning),
        );
    }
    body.push(text("CPU is normalized across logical processors; I/O is process read + write. Right-click a row for actions. Icons load gradually; unavailable icons use a fallback. Advanced rules are not yet migrated.").size(11)).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn priority_controls_require_verified_identity_and_no_active_override() {
        let mut state = State::default();
        let mut selected = item(11, "alpha.exe", "a", 10);
        selected.token = None;
        state.selected = Some(selected.clone());
        let _ = state.update(Message::SetPriority(Priority::High));
        assert!(!state.busy);
        let _ = state.update(Message::PathAction(PathAction::CopyPath));
        assert!(!state.busy);
        selected.token = Some("a".into());
        state.selected = Some(selected);
        state.boost_active = true;
        let _ = state.update(Message::SetPriority(Priority::High));
        assert!(!state.busy);
        state.boost_active = false;
        let _unpolled = state.update(Message::SetPriority(Priority::BelowNormal));
        assert!(state.busy);
        assert_eq!(Priority::BelowNormal.key(), "below_normal");
        assert_eq!(Priority::ALL.len(), 5);
    }
    #[test]
    fn access_denied_offers_admin_without_launching_it_automatically() {
        let mut state = State::default();
        let _unpolled = state.update(Message::ActionFinished(Err(
            "Access denied (os error 5)".into()
        )));
        assert!(state.permission_denied);
        state.busy = false;
        let _unpolled_admin = state.update(Message::OpenAdmin);
        assert!(state.busy);
        let _ = state.update(Message::AdminFinished(Err("Cancelled".into())));
        assert!(!state.busy && state.permission_denied);
        let _unpolled = state.update(Message::ActionFinished(Ok("Done".into())));
        assert!(!state.permission_denied);
    }
    #[cfg(windows)]
    #[test]
    fn path_actions_refuse_invalid_identity_before_touching_clipboard_or_explorer() {
        let pid = std::process::id();
        assert!(path_action(pid, "invalid", PathAction::CopyPath).is_err());
        assert!(path_action(pid, "invalid", PathAction::OpenFolder).is_err());
    }
    fn item(pid: u32, name: &str, token: &str, memory: u64) -> Process {
        Process {
            pid,
            name: name.into(),
            cpu: 0.0,
            memory,
            io_rate: None,
            status: "Running".into(),
            user: "Alice".into(),
            token: Some(token.into()),
            priority: "Normal".into(),
            path: format!("C:/Apps/{name}"),
            threads: Some(3),
            cpu_time_ms: Some(1234),
            affinity: Some("0,1".into()),
            run_time: 70,
            icon: None,
        }
    }
    #[test]
    fn searches_path_and_sorts_without_losing_identity() {
        let mut state = State::default();
        state.items = vec![
            item(11, "alpha.exe", "a", 10),
            item(22, "beta.exe", "b", 30),
        ];
        assert_eq!(
            filtered_sorted(&state)
                .iter()
                .map(|p| p.pid)
                .collect::<Vec<_>>(),
            vec![22, 11]
        );
        let _ = state.update(Message::Sort(Sort::Name));
        assert_eq!(
            filtered_sorted(&state)
                .iter()
                .map(|p| p.pid)
                .collect::<Vec<_>>(),
            vec![11, 22]
        );
        let _ = state.update(Message::Search("ALICE".into()));
        assert_eq!(filtered_sorted(&state).len(), 2);
        let _ = state.update(Message::Search("/apps/beta".into()));
        assert_eq!(filtered_sorted(&state)[0].pid, 22);
    }
    #[test]
    fn priority_sort_uses_windows_priority_order() {
        let mut state = State::default();
        let mut high = item(11, "high.exe", "a", 10);
        high.priority = "High".into();
        let mut low = item(22, "low.exe", "b", 10);
        low.priority = "Below normal".into();
        state.items = vec![high, low];
        let _ = state.update(Message::Sort(Sort::Priority));
        assert_eq!(
            filtered_sorted(&state)
                .iter()
                .map(|p| p.pid)
                .collect::<Vec<_>>(),
            vec![22, 11]
        );
        let _ = state.update(Message::Sort(Sort::Priority));
        assert_eq!(
            filtered_sorted(&state)
                .iter()
                .map(|p| p.pid)
                .collect::<Vec<_>>(),
            vec![11, 22]
        );
    }
    #[test]
    fn process_actions_are_scoped_to_the_selected_identity() {
        let mut state = State::default();
        state.items = vec![
            item(11, "alpha.exe", "a", 10),
            item(22, "beta.exe", "b", 20),
        ];
        let _ = state.update(Message::Context(22, Some("wrong".into())));
        assert!(!state.context && state.selected.is_none());
        let _ = state.update(Message::Context(22, Some("b".into())));
        assert!(state.context);
        assert_eq!(state.selected.as_ref().unwrap().pid, 22);
        let _ = state.update(Message::CloseContext);
        assert!(!state.context);
    }
    #[cfg(windows)]
    #[test]
    fn process_row_opens_actions_by_button_and_right_click() {
        use iced::mouse::{Button, Cursor, Event as MouseEvent};
        use iced_runtime::core::{Event, clipboard};
        let mut state = State::default();
        state.items = vec![item(22, "beta.exe", "b", 20)];
        for (x, button) in [(980.0, Button::Left), (30.0, Button::Right)] {
            let mut renderer =
                iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
            let mut ui = iced_runtime::user_interface::UserInterface::build(
                view(&state),
                iced::Size::new(1000.0, 900.0),
                iced_runtime::user_interface::Cache::new(),
                &mut renderer,
            );
            let mut found = false;
            for y in (90..230).step_by(2) {
                let cursor = Cursor::Available(iced::Point::new(x, y as f32));
                let events = [
                    Event::Mouse(MouseEvent::ButtonPressed(button)),
                    Event::Mouse(MouseEvent::ButtonReleased(button)),
                ];
                let mut messages = Vec::new();
                let _ = ui.update(
                    &events,
                    cursor,
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                );
                if messages.iter().any(
                    |message| matches!(message, Message::Context(22, Some(token)) if token == "b"),
                ) {
                    found = true;
                    break;
                }
            }
            assert!(found, "{button:?} must open the correct process actions");
        }
    }
    #[test]
    fn background_boost_poll_ignores_stale_results_and_preserves_active_on_error() {
        let mut state = State::default();
        state.boost_active = true;
        let _poll = state.update(Message::PollBoost);
        assert!(state.boost_polling && !state.busy);
        let epoch = state.boost_epoch;
        let _stop = state.update(Message::StopBoost);
        assert!(state.busy && state.boost_epoch != epoch);
        let _ = state.update(Message::BoostPolled(epoch, Ok(false)));
        assert!(state.boost_active && !state.boost_polling);
        state.busy = false;
        let epoch = state.boost_epoch;
        let _ = state.update(Message::BoostPolled(epoch, Err("unavailable".into())));
        assert!(state.boost_active);
        let _ = state.update(Message::BoostPolled(epoch, Ok(false)));
        assert!(!state.boost_active);
    }
    #[test]
    fn full_refresh_invalidates_an_inflight_background_poll() {
        let mut state = State::default();
        state.boost_active = true;
        let _poll = state.update(Message::PollBoost);
        let old = state.boost_epoch;
        let _refresh = state.update(Message::Refresh);
        assert_ne!(old, state.boost_epoch);
        state.busy = false;
        let _ = state.update(Message::BoostPolled(old, Ok(false)));
        assert!(state.boost_active);
    }
    #[test]
    fn refresh_clears_stale_boost_status_without_overwriting_restore_result() {
        let mut state = State::default();
        state.boost_active = true;
        state.status = "Temporary priority: PID 12".into();
        let data = || Snapshot {
            items: vec![],
            cpu: 0.0,
            used: 0,
            total: 1,
            boost: None,
        };
        let _ = state.update(Message::Finished(Ok(data())));
        assert!(!state.boost_active);
        assert_eq!(state.status, "Temporary priority is no longer active");
        state.boost_active = true;
        state.status = "Original priority restored".into();
        let _ = state.update(Message::Finished(Ok(data())));
        assert_eq!(state.status, "Original priority restored");
    }
    #[test]
    fn refreshed_process_with_reused_pid_clears_action_confirmation() {
        let mut state = State::default();
        let original = item(11, "old.exe", "old", 10);
        state.items = vec![original.clone()];
        state.selected = Some(original);
        state.confirm = true;
        state.context = true;
        let _ = state.update(Message::Finished(Ok(Snapshot {
            items: vec![item(11, "new.exe", "new", 5)],
            cpu: 0.0,
            used: 0,
            total: 1,
            boost: None,
        })));
        assert!(state.selected.is_none());
        assert!(!state.confirm);
        assert!(!state.context);
    }
    #[test]
    fn selected_details_refresh_for_the_same_process_identity() {
        let mut state = State::default();
        let original = item(11, "alpha.exe", "same", 10);
        state.items = vec![original.clone()];
        state.selected = Some(original);
        let mut updated = item(11, "alpha.exe", "same", 20);
        updated.threads = Some(9);
        updated.cpu_time_ms = Some(5_432);
        updated.affinity = Some("0,2".into());
        updated.run_time = 80;
        let _ = state.update(Message::Finished(Ok(Snapshot {
            items: vec![updated],
            cpu: 0.0,
            used: 0,
            total: 1,
            boost: None,
        })));
        let selected = state.selected.as_ref().unwrap();
        assert_eq!(selected.threads, Some(9));
        assert_eq!(selected.cpu_time_ms, Some(5_432));
        assert_eq!(selected.affinity.as_deref(), Some("0,2"));
        assert_eq!(selected.run_time, 80);
    }
    #[test]
    fn snapshot_includes_current_process() {
        let snapshot = snapshot(&BoostManager::default(), "").unwrap();
        let process = snapshot
            .items
            .iter()
            .find(|p| p.pid == std::process::id())
            .expect("current process");
        assert!(
            process.cpu_time_ms.is_some(),
            "CPU time should be readable for this process"
        );
    }
    #[test]
    fn elapsed_time_formats_long_running_processes() {
        assert_eq!(format_elapsed(0), "00:00:00");
        assert_eq!(format_elapsed(3661), "01:01:01");
        assert_eq!(format_elapsed(90_061), "1d 01:01:01");
    }
}
