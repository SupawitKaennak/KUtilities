//! Recycle Bin operations run off the UI thread and require explicit confirmation.
use crate::ui;
use iced::{
    Element, Length, Task,
    widget::{button, column, container, row, scrollable, text},
};
use kutilities_file_tools::recycle::{self, Item, Listing};

#[derive(Clone)]
pub enum Message {
    Refresh,
    Loaded(Result<Listing, String>),
    Confirm(usize),
    Cancel,
    Restore,
    Restored(Result<String, String>),
}
impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RecycleMessage([redacted])")
    }
}
#[derive(Default)]
pub struct State {
    pub busy: bool,
    initialized: bool,
    items: Vec<Item>,
    limited: bool,
    pending: Option<usize>,
    status: String,
}
impl State {
    pub fn initialize(&mut self) -> Task<Message> {
        if self.initialized {
            return Task::none();
        }
        self.initialized = true;
        self.update(Message::Refresh)
    }
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Refresh if !self.busy => {
                self.busy = true;
                self.pending = None;
                self.status = "Reading Recycle Bin…".into();
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(recycle::list)
                            .await
                            .map_err(|e| e.to_string())?
                    },
                    Message::Loaded,
                );
            }
            Message::Loaded(result) => {
                self.busy = false;
                match result {
                    Ok(list) => {
                        self.items = list.items;
                        self.limited = list.limited;
                        self.status.clear();
                    }
                    Err(error) => self.status = error,
                }
            }
            Message::Confirm(index) if !self.busy && index < self.items.len() => {
                self.pending = Some(index)
            }
            Message::Cancel => self.pending = None,
            Message::Restore if !self.busy => {
                if let Some(id) = self
                    .pending
                    .take()
                    .and_then(|index| self.items.get(index).map(|item| item.id.clone()))
                {
                    self.busy = true;
                    self.status = "Asking Windows to restore the item…".into();
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || recycle::restore(&id))
                                .await
                                .map_err(|e| e.to_string())?
                        },
                        Message::Restored,
                    );
                }
            }
            Message::Restored(result) => {
                self.busy = false;
                match result {
                    Ok(_) => return self.update(Message::Refresh),
                    Err(error) => self.status = error,
                }
            }
            _ => {}
        }
        Task::none()
    }
}
pub fn view(state: &State) -> Element<'_, Message> {
    let mut entries = column![].spacing(5);
    for (index, item) in state.items.iter().enumerate() {
        let info = column![
            text(&item.name).size(12),
            text(&item.original_folder).size(10)
        ]
        .spacing(2)
        .width(Length::Fill);
        let restore = button("Restore")
            .style(ui::control)
            .padding(7)
            .on_press_maybe((!state.busy).then_some(Message::Confirm(index)));
        entries = entries.push(
            container(row![info, restore].spacing(8))
                .padding(8)
                .style(ui::panel),
        );
    }
    let mut body = column![
        row![text("Recycle Bin").size(18).width(Length::Fill),
            button("Refresh").style(ui::control).padding(8).on_press_maybe((!state.busy).then_some(Message::Refresh))].spacing(8),
        text("Restore items to their original folders. Existing names are checked before restoring; Windows may prompt if the destination changes.").size(11),
        text(if state.limited { "Showing the first 500 items" } else { "Items in Recycle Bin" }).size(11),
        scrollable(entries).height(280),
        text(&state.status).size(11)
    ].spacing(10);
    if let Some(item) = state.pending.and_then(|index| state.items.get(index)) {
        body = body.push(
            container(
                column![
                    text("Restore this item?").size(14),
                    text(&item.name).size(12),
                    text(&item.original_folder).size(11),
                    row![
                        button("Confirm restore")
                            .style(ui::control)
                            .padding(8)
                            .on_press(Message::Restore),
                        button("Cancel")
                            .style(ui::control)
                            .padding(8)
                            .on_press(Message::Cancel)
                    ]
                    .spacing(8)
                ]
                .spacing(7),
            )
            .padding(10)
            .style(ui::panel),
        );
    }
    body.into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restore_without_selection_does_not_start() {
        let mut state = State::default();
        let _ = state.update(Message::Restore);
        assert!(!state.busy);
    }
}
