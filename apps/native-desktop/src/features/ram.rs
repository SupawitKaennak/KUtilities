//! Windows memory inspection and explicitly confirmed, narrowly elevated cleanup actions.
use crate::ui;
use iced::{
    Color, Element, Length, Task,
    widget::{button, column, container, row, scrollable, text},
};
use kutilities_system_monitor::{memory_cleanup, memory_elevation};
#[derive(Clone, Debug)]
pub struct Data {
    total: u64,
    available: u64,
    cache: u64,
    committed: u64,
    limit: u64,
    paged: u64,
    nonpaged: u64,
    standby: Option<u64>,
    free: Option<u64>,
    modified: Option<u64>,
    lists_error: Option<String>,
    processes: Vec<(String, u32, u64)>,
}
#[derive(Clone, Debug)]
pub enum Message {
    Refresh,
    Loaded(Result<Data, String>),
    Confirm(&'static str),
    Cancel,
    Run,
    Finished(Result<(), String>),
}
#[derive(Default)]
pub struct State {
    busy: bool,
    data: Option<Data>,
    confirm: Option<&'static str>,
    status: String,
}
fn collect() -> Result<Data, String> {
    let s = memory_cleanup::snapshot()?;
    let processes = memory_cleanup::processes()
        .into_iter()
        .map(|p| (p.name, p.pid, p.working_set.unwrap_or(0)))
        .collect();
    let (standby, free, modified) = s
        .lists
        .map(|l| {
            (
                Some(l.standby.into_iter().sum()),
                Some(l.free + l.zeroed),
                Some(l.modified),
            )
        })
        .unwrap_or((None, None, None));
    Ok(Data {
        total: s.total,
        available: s.available,
        cache: s.system_cache,
        committed: s.commit_total,
        limit: s.commit_limit,
        paged: s.kernel_paged,
        nonpaged: s.kernel_nonpaged,
        standby,
        free,
        modified,
        lists_error: s.lists_error,
        processes,
    })
}
fn fmt(n: u64) -> String {
    format!("{:.2} GB", n as f64 / 1_073_741_824.0)
}
impl State {
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Refresh if !self.busy => {
                self.busy = true;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(collect)
                            .await
                            .map_err(|e| e.to_string())?
                    },
                    Message::Loaded,
                );
            }
            Message::Loaded(result) => {
                self.busy = false;
                match result {
                    Ok(data) => self.data = Some(data),
                    Err(e) => self.status = e,
                }
            }
            Message::Confirm(action)
                if !self.busy && matches!(action, "standby" | "working_sets") =>
            {
                self.confirm = Some(action)
            }
            Message::Cancel => self.confirm = None,
            Message::Run if !self.busy => {
                if let Some(action) = self.confirm.take() {
                    self.busy = true;
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || memory_elevation::run(action, 0))
                                .await
                                .map_err(|e| e.to_string())?
                        },
                        Message::Finished,
                    );
                }
            }
            Message::Finished(result) => {
                self.busy = false;
                self.status = match result {
                    Ok(()) => "Memory cleanup completed".into(),
                    Err(e) => format!("Memory cleanup failed: {e}"),
                };
                return self.update(Message::Refresh);
            }
            _ => {}
        }
        Task::none()
    }
}
fn warning(theme: &iced::Theme) -> container::Style {
    container::Style {
        background: Some(if ui::dark(theme) {
            Color::from_rgb8(64, 48, 23).into()
        } else {
            Color::from_rgb8(255, 243, 204).into()
        }),
        border: iced::Border {
            color: Color::from_rgb8(169, 125, 49),
            width: 1.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    }
}
pub fn view(state: &State) -> Element<'_, Message> {
    let mut content=column![row![text("RAM Cleanup").size(18),iced::widget::Space::new().width(Length::Fill),button("Refresh").style(ui::control).padding(8).on_press(Message::Refresh)].spacing(8),
        container(text("These actions require administrator approval. Emptying cached memory is not normally necessary and can temporarily slow applications.").size(12)).padding(12).style(warning)].spacing(12);
    if let Some(d) = &state.data {
        content = content
            .push(
                text(format!(
                    "Physical: {} total · {} available · Cache {}",
                    fmt(d.total),
                    fmt(d.available),
                    fmt(d.cache)
                ))
                .size(13),
            )
            .push(
                text(format!(
                    "Commit: {} / {} · Kernel paged {} · nonpaged {}",
                    fmt(d.committed),
                    fmt(d.limit),
                    fmt(d.paged),
                    fmt(d.nonpaged)
                ))
                .size(12),
            )
            .push(
                text(format!(
                    "Standby {} · Free/zeroed {} · Modified {}",
                    d.standby.map(fmt).unwrap_or_else(|| "unavailable".into()),
                    d.free.map(fmt).unwrap_or_else(|| "unavailable".into()),
                    d.modified.map(fmt).unwrap_or_else(|| "unavailable".into())
                ))
                .size(12),
            );
        if let Some(error) = &d.lists_error {
            content = content.push(text(format!("Memory lists unavailable: {error}")).size(11))
        }
        let mut processes = column![].spacing(4);
        for (name, pid, mem) in &d.processes {
            processes = processes.push(
                text(format!(
                    "{name} · PID {pid} · {:.1} MB",
                    *mem as f64 / 1_048_576.0
                ))
                .size(11),
            );
        }
        content = content
            .push(text("Process working sets").size(14))
            .push(scrollable(processes).height(220));
    } else {
        content = content.push(
            text(if state.busy {
                "Loading memory information…"
            } else {
                "Memory information unavailable"
            })
            .size(12),
        )
    }
    let standby = button("Empty standby list").style(ui::control).padding(9);
    let standby = if state.busy {
        standby
    } else {
        standby.on_press(Message::Confirm("standby"))
    };
    let working = button("Trim working sets").style(ui::control).padding(9);
    let working = if state.busy {
        working
    } else {
        working.on_press(Message::Confirm("working_sets"))
    };
    content = content.push(row![standby, working].spacing(8));
    if let Some(action) = state.confirm {
        content = content
            .push(
                text(format!(
                    "Proceed with {}? Windows may ask for administrator approval.",
                    if action == "standby" {
                        "emptying the standby list"
                    } else {
                        "trimming process working sets"
                    }
                ))
                .size(12),
            )
            .push(
                row![
                    button("Confirm")
                        .style(ui::control)
                        .padding(8)
                        .on_press(Message::Run),
                    button("Cancel")
                        .style(ui::control)
                        .padding(8)
                        .on_press(Message::Cancel)
                ]
                .spacing(8),
            );
    }
    content.push(text(&state.status).size(11)).into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_real_memory_without_modifying_it() {
        let data = collect().unwrap();
        assert!(data.total > 0 && data.available <= data.total);
        assert!(
            data.processes
                .iter()
                .any(|(_, pid, _)| *pid == std::process::id())
        );
    }
}
