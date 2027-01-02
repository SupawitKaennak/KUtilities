//! Disk analysis and temporary-file cleanup; all work is delegated to the existing Rust managers.
use crate::ui;
use iced::{
    Color, Element, Length, Point, Rectangle, Renderer, Task, Theme, mouse,
    widget::{button, canvas, checkbox, column, row, scrollable, text, text_input},
};
use kutilities_file_tools::{disk, temp_clean};
use std::{collections::HashSet, path::PathBuf, sync::Arc};
pub(crate) mod recovery;
pub(crate) mod recycle;
pub(crate) mod windows_cleanup;

const PAGE: usize = 100;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Analyzer,
    Temp,
    Windows,
    Recovery,
}
#[derive(Clone, Debug)]
pub enum Message {
    Windows(windows_cleanup::Message),
    Recovery(recovery::Message),
    Tab(Tab),
    Root(String),
    Scan,
    StopScan,
    Poll(bool),
    Open(usize),
    Previous,
    Next,
    TempScan,
    TempStop,
    TempPagePrevious,
    TempPageNext,
    SelectFile(usize, bool),
    SelectFolder(usize, bool),
    ConfirmSelected,
    ConfirmAll,
    CancelConfirm,
    DeleteSelected,
    DeleteAll,
}
#[derive(Clone)]
struct Entry {
    id: usize,
    name: String,
    directory: bool,
    size: u64,
}
struct ViewPage {
    path: String,
    ancestors: Vec<Entry>,
    children: Vec<Entry>,
    total: usize,
    offset: usize,
    total_bytes: u64,
    tiles: Vec<Entry>,
}
impl From<disk::Entry> for Entry {
    fn from(v: disk::Entry) -> Self {
        Self {
            id: v.id,
            name: v.name,
            directory: v.directory,
            size: v.size,
        }
    }
}
impl From<disk::Page> for ViewPage {
    fn from(v: disk::Page) -> Self {
        Self {
            path: v.path,
            ancestors: v.ancestors.into_iter().map(Into::into).collect(),
            children: v.children.into_iter().map(Into::into).collect(),
            total: v.total,
            offset: v.offset,
            total_bytes: v.current.size,
            tiles: v.tiles.into_iter().map(|t| t.entry.into()).collect(),
        }
    }
}
pub struct State {
    windows: windows_cleanup::State,
    recovery: recovery::State,
    tab: Tab,
    root: String,
    drives: Vec<String>,
    scan: Option<Arc<disk::Scan>>,
    page: Option<ViewPage>,
    current: usize,
    scan_running: bool,
    scan_status: String,
    error: String,
    cleanup: Arc<temp_clean::Manager>,
    temp: temp_clean::Snapshot,
    temp_offset: usize,
    selected_files: HashSet<usize>,
    selected_folders: HashSet<usize>,
    confirm: Option<bool>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            windows: windows_cleanup::State::default(),
            recovery: recovery::State::default(),
            tab: Tab::Analyzer,
            root: format!(
                "{}\\",
                std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())
            ),
            drives: vec![],
            scan: None,
            page: None,
            current: 0,
            scan_running: false,
            scan_status: String::new(),
            error: String::new(),
            cleanup: Arc::new(temp_clean::Manager::default()),
            temp: temp_clean::Snapshot::default(),
            temp_offset: 0,
            selected_files: HashSet::new(),
            selected_folders: HashSet::new(),
            confirm: None,
        }
    }
}
fn size(n: u64) -> String {
    let (value, unit) = if n >= 1_073_741_824 {
        (n as f64 / 1_073_741_824.0, "GB")
    } else if n >= 1_048_576 {
        (n as f64 / 1_048_576.0, "MB")
    } else if n >= 1024 {
        (n as f64 / 1024.0, "KB")
    } else {
        (n as f64, "B")
    };
    format!("{value:.1} {unit}")
}
impl State {
    pub fn init(&mut self) {
        self.drives = kutilities_system_monitor::mounted_disks()
            .into_iter()
            .map(|disk| disk.mount)
            .collect();
    }
    pub fn scanning(&self) -> bool {
        self.scan_running
    }
    pub fn cleaning(&self) -> bool {
        matches!(self.temp.stage.as_str(), "scanning" | "deleting")
    }
    pub fn running(&self) -> bool {
        self.scanning() || self.cleaning() || self.windows.running() || self.recovery.working()
    }
    pub fn windows_running(&self) -> bool {
        self.windows.running()
    }
    pub fn recovery_running(&self) -> bool {
        self.recovery.running()
    }
    pub fn auto_poll(&self) -> bool {
        self.tab == Tab::Windows && self.windows.needs_auto_poll()
    }
    fn page(&mut self, id: usize, offset: usize) {
        if let Some(scan) = &self.scan {
            match scan.page(id, offset, PAGE) {
                Ok(page) => {
                    self.current = id;
                    self.page = Some(page.into());
                }
                Err(error) => self.error = error,
            }
        }
    }
    fn poll(&mut self) {
        let _ = self.windows.update(windows_cleanup::Message::Poll);
        let _ = self.recovery.update(recovery::Message::Poll);
        if let Some(scan) = &self.scan {
            let progress = scan.progress();
            self.scan_status = format!(
                "{} files · {} folders · {} · {} skipped{}",
                progress.files,
                progress.directories,
                size(progress.bytes),
                progress.skipped,
                if progress.cancelled {
                    " · cancelled"
                } else if progress.stage < 2 {
                    " · scanning"
                } else {
                    " · completed"
                }
            );
            self.scan_running = progress.stage < 2;
            if let Some(error) = progress.error {
                self.error = error;
            } else if progress.stage == 2 && self.page.is_none() {
                self.page(0, 0);
            }
        }
        match self.cleanup.snapshot_page(self.temp_offset) {
            Ok(snapshot) => self.temp = snapshot,
            Err(error) => self.error = error,
        }
    }
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Windows(message) => return self.windows.update(message).map(Message::Windows),
            Message::Recovery(message) => {
                return self.recovery.update(message).map(Message::Recovery);
            }
            Message::Tab(tab) => {
                self.tab = tab;
                self.confirm = None;
                if tab == Tab::Windows {
                    self.windows.initialize(&self.drives, &self.root);
                }
                if tab == Tab::Recovery {
                    return self
                        .recovery
                        .initialize(&self.drives, &self.root)
                        .map(Message::Recovery);
                }
            }
            Message::Root(value) => self.root = value,
            Message::Scan => {
                if self.scan_running {
                    return Task::none();
                }
                let path = PathBuf::from(self.root.trim());
                if !path.is_dir() {
                    self.error = "Choose an existing drive or directory".into();
                    return Task::none();
                }
                self.error.clear();
                self.page = None;
                self.current = 0;
                self.scan = Some(disk::Scan::start(path));
                self.scan_running = true;
                self.poll();
            }
            Message::StopScan => {
                if let Some(scan) = &self.scan {
                    scan.cancel()
                }
            }
            Message::Poll(active) => {
                self.poll();
                if active && self.tab == Tab::Windows {
                    let _ = self.windows.update(windows_cleanup::Message::AutoTick);
                }
            }
            Message::Open(id) => self.page(id, 0),
            Message::Previous => {
                if let Some(page) = &self.page {
                    let offset = page.offset.saturating_sub(PAGE);
                    self.page(self.current, offset)
                }
            }
            Message::Next => {
                if let Some(page) = &self.page {
                    if page.offset + PAGE < page.total {
                        self.page(self.current, page.offset + PAGE)
                    }
                }
            }
            Message::TempScan => {
                self.confirm = None;
                self.selected_files.clear();
                self.selected_folders.clear();
                self.temp_offset = 0;
                match self.cleanup.scan() {
                    Ok(()) => {
                        self.error.clear();
                        self.poll()
                    }
                    Err(e) => self.error = e,
                }
            }
            Message::TempStop => {
                if let Err(e) = self.cleanup.cancel() {
                    self.error = e
                }
            }
            Message::TempPagePrevious => {
                self.temp_offset = self.temp_offset.saturating_sub(200);
                self.poll()
            }
            Message::TempPageNext => {
                if self.temp_offset + 200 < self.temp.entry_count {
                    self.temp_offset += 200;
                    self.poll()
                }
            }
            Message::SelectFile(id, selected) => {
                if selected {
                    self.selected_files.insert(id);
                } else {
                    self.selected_files.remove(&id);
                }
                self.confirm = None
            }
            Message::SelectFolder(id, selected) => {
                if selected {
                    self.selected_folders.insert(id);
                } else {
                    self.selected_folders.remove(&id);
                }
                self.confirm = None
            }
            Message::ConfirmSelected => self.confirm = Some(false),
            Message::ConfirmAll => self.confirm = Some(true),
            Message::CancelConfirm => self.confirm = None,
            Message::DeleteSelected | Message::DeleteAll => {
                let all = matches!(msg, Message::DeleteAll);
                if self.confirm != Some(all) {
                    return Task::none();
                }
                let (files, folders) =
                    delete_selection(all, &self.selected_files, &self.selected_folders);
                let result = self
                    .cleanup
                    .delete_mixed(files, folders, all, self.temp.generation);
                self.confirm = None;
                match result {
                    Ok(()) => {
                        self.error.clear();
                        self.selected_files.clear();
                        self.selected_folders.clear();
                        self.poll()
                    }
                    Err(e) => self.error = e,
                }
            }
        }
        Task::none()
    }
}
// In the backend, IDs in an all=true request are exclusions, so "delete all" must pass empty sets.
fn delete_selection(
    all: bool,
    files: &HashSet<usize>,
    folders: &HashSet<usize>,
) -> (Vec<usize>, Vec<usize>) {
    if all {
        (Vec::new(), Vec::new())
    } else {
        (
            files.iter().copied().collect(),
            folders.iter().copied().collect(),
        )
    }
}
struct Treemap {
    parts: Vec<(u64, Color)>,
}
impl<M> canvas::Program<M> for Treemap {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let total: u64 = self.parts.iter().map(|v| v.0).sum();
        let mut x = 0.0;
        if total > 0 {
            for (n, color) in &self.parts {
                let width = bounds.width * (*n as f32 / total as f32);
                frame.fill_rectangle(
                    Point::new(x, 0.0),
                    iced::Size::new((width - 1.0).max(0.0), bounds.height),
                    *color,
                );
                x += width;
            }
        }
        vec![frame.into_geometry()]
    }
}
fn analyzer(state: &State) -> Element<'_, Message> {
    let mut drives = row![].spacing(5);
    for drive in &state.drives {
        drives = drives.push(
            button(drive.as_str())
                .style(ui::control)
                .padding(7)
                .on_press(Message::Root(drive.clone())),
        )
    }
    let mut table = column![].spacing(4);
    if let Some(page) = &state.page {
        for entry in &page.children {
            let label = format!(
                "{}  {}",
                if entry.directory { "▸" } else { "·" },
                entry.name
            );
            let b = button(row![
                text(label).size(12),
                iced::widget::Space::new().width(Length::Fill),
                text(size(entry.size)).size(12)
            ])
            .style(ui::card)
            .padding(8)
            .width(Length::Fill);
            table = table.push(if entry.directory {
                b.on_press(Message::Open(entry.id))
            } else {
                b
            });
        }
    }
    let mut content = column![
        row![
            text_input("Drive or folder", &state.root).style(crate::ui::input)
                .on_input(Message::Root)
                .padding(9)
                .width(Length::Fill),
            if state.scan_running {
                button("Stop scan").on_press(Message::StopScan)
            } else {
                button("Scan").on_press(Message::Scan)
            }
            .style(ui::control)
            .padding(9)
        ]
        .spacing(8),
        drives,
        text(&state.scan_status).size(11)
    ]
    .spacing(10);
    if let Some(page) = &state.page {
        let palette = [
            Color::from_rgb8(84, 139, 201),
            Color::from_rgb8(194, 130, 50),
            Color::from_rgb8(136, 102, 189),
            Color::from_rgb8(87, 164, 123),
            Color::from_rgb8(180, 151, 54),
        ];
        let mut parts: Vec<(u64, Color)> = page
            .tiles
            .iter()
            .enumerate()
            .map(|(i, e)| (e.size, palette[i % palette.len()]))
            .collect();
        let shown = parts
            .iter()
            .fold(0_u64, |sum, (n, _)| sum.saturating_add(*n));
        let remainder = page.total_bytes.saturating_sub(shown);
        if remainder > 0 {
            parts.push((remainder, Color::from_rgb8(76, 76, 76)));
        }
        let mut crumbs = row![].spacing(3);
        for entry in &page.ancestors {
            crumbs = crumbs.push(
                button(text(&entry.name).size(10))
                    .style(ui::control)
                    .padding(5)
                    .on_press(Message::Open(entry.id)),
            );
        }
        content = content
            .push(crumbs)
            .push(text(&page.path).size(11))
            .push(text("Size overview: largest 80 entries; grey is all remaining data").size(10))
            .push(canvas(Treemap { parts }).height(70).width(Length::Fill))
            .push(scrollable(table).height(300))
            .push(
                row![
                    button("Previous")
                        .style(ui::control)
                        .padding(7)
                        .on_press(Message::Previous),
                    text(format!(
                        "{}–{} of {}",
                        if page.total == 0 { 0 } else { page.offset + 1 },
                        (page.offset + page.children.len()).min(page.total),
                        page.total
                    ))
                    .size(11),
                    button("Next")
                        .style(ui::control)
                        .padding(7)
                        .on_press(Message::Next)
                ]
                .spacing(8),
            );
    }
    content.into()
}
fn cleanup(state: &State) -> Element<'_, Message> {
    let mut entries = column![].spacing(4);
    for entry in &state.temp.entries {
        match entry {
            temp_clean::CleanupEntry::File { item } => {
                entries = entries.push(
                    row![
                        checkbox(state.selected_files.contains(&item.id)).on_toggle({
                            let id = item.id;
                            move |v| Message::SelectFile(id, v)
                        }),
                        text(format!(
                            "File · {} · {} · {}",
                            item.path,
                            size(item.size),
                            item.status
                        ))
                        .size(11)
                    ]
                    .spacing(7),
                );
            }
            temp_clean::CleanupEntry::Folder { item } => {
                entries = entries.push(
                    row![
                        checkbox(state.selected_folders.contains(&item.id)).on_toggle({
                            let id = item.id;
                            move |v| Message::SelectFolder(id, v)
                        }),
                        text(format!(
                            "Folder · {} · {} · {}",
                            item.path,
                            size(item.size),
                            item.status
                        ))
                        .size(11)
                    ]
                    .spacing(7),
                );
            }
        }
    }
    let can_delete = matches!(state.temp.stage.as_str(), "ready" | "finished") && !state.cleaning();
    let selected = !state.selected_files.is_empty() || !state.selected_folders.is_empty();
    let selected_button = button("Delete selected").style(ui::control).padding(9);
    let selected_button = if can_delete && selected {
        selected_button.on_press(Message::ConfirmSelected)
    } else {
        selected_button
    };
    let all_button = button("Delete all scanned").style(ui::control).padding(9);
    let all_button = if can_delete && state.temp.entry_count > 0 {
        all_button.on_press(Message::ConfirmAll)
    } else {
        all_button
    };
    let mut body = column![
        text("Temporary files and folders").size(16),
        text("Scans the current user's Temp folder. Locked or changed entries are skipped.")
            .size(12),
        row![
            if state.cleaning() {
                button("Stop").on_press(Message::TempStop)
            } else {
                button("Scan Temp").on_press(Message::TempScan)
            }
            .style(ui::control)
            .padding(9),
            text(format!(
                "{} · {} files · {} folders · {}",
                state.temp.stage,
                state.temp.ready_count,
                state.temp.ready_folders,
                size(state.temp.ready_bytes)
            ))
            .size(11)
        ]
        .spacing(10),
        text(format!(
            "{} · skipped {} · deleted {} files / {} folders",
            state.temp.root,
            state.temp.skipped,
            state.temp.deleted_count,
            state.temp.folders_deleted
        ))
        .size(11),
        scrollable(entries).height(300),
        row![
            button("Previous")
                .style(ui::control)
                .padding(7)
                .on_press(Message::TempPagePrevious),
            text(format!(
                "{} / {}",
                state.temp_offset.min(state.temp.entry_count),
                state.temp.entry_count
            ))
            .size(11),
            button("Next")
                .style(ui::control)
                .padding(7)
                .on_press(Message::TempPageNext)
        ]
        .spacing(8),
        row![selected_button, all_button].spacing(8)
    ]
    .spacing(10);
    if let Some(all) = state.confirm {
        body = body
            .push(text(format!("Selected: {} files, {} folders. Folder selections include scanned descendants.", state.selected_files.len(), state.selected_folders.len())).size(11))
            .push(
                text(if all {
                    "Permanently delete all scanned files and folders?"
                } else {
                    "Permanently delete the selected files and folders?"
                })
                .size(13),
            )
            .push(
                row![
                    button("Confirm permanent deletion")
                        .style(ui::control)
                        .padding(8)
                        .on_press(if all {
                            Message::DeleteAll
                        } else {
                            Message::DeleteSelected
                        }),
                    button("Cancel")
                        .style(ui::control)
                        .padding(8)
                        .on_press(Message::CancelConfirm)
                ]
                .spacing(8),
            );
    }
    body.into()
}
pub fn view(state: &State) -> Element<'_, Message> {
    column![
        row![
            button("Disk Analyzer")
                .style(ui::control)
                .padding(9)
                .on_press(Message::Tab(Tab::Analyzer)),
            button("Temp Cleanup")
                .style(ui::control)
                .padding(9)
                .on_press(Message::Tab(Tab::Temp)),
            button("Windows Cleanup")
                .style(ui::control)
                .padding(9)
                .on_press(Message::Tab(Tab::Windows)),
            button("File Recovery")
                .style(ui::control)
                .padding(9)
                .on_press(Message::Tab(Tab::Recovery))
        ]
        .spacing(8),
        match state.tab {
            Tab::Analyzer => analyzer(state),
            Tab::Temp => cleanup(state),
            Tab::Windows =>
                windows_cleanup::view(&state.windows, &state.drives).map(Message::Windows),
            Tab::Recovery => recovery::view(&state.recovery, &state.drives).map(Message::Recovery),
        },
        text(&state.error).size(12)
    ]
    .spacing(12)
    .into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delete_all_does_not_accidentally_exclude_selected_entries() {
        let files = [1, 2].into_iter().collect();
        let folders = [3].into_iter().collect();
        assert_eq!(delete_selection(true, &files, &folders), (vec![], vec![]));
        let (selected_files, selected_folders) = delete_selection(false, &files, &folders);
        assert_eq!(selected_files.len(), 2);
        assert_eq!(selected_folders, vec![3]);
    }

    #[test]
    fn scans_fixture_and_reads_entries() {
        let root = std::env::temp_dir().join(format!("kutils-native-scan-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("fixture.txt"), b"abc").unwrap();
        let scan = disk::Scan::start(root.clone());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while scan.progress().stage < 2 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let page = scan.page(0, 0, 100).unwrap();
        assert!(
            page.children
                .iter()
                .any(|e| e.name == "fixture.txt" && e.size == 3)
        );
        std::fs::remove_file(root.join("fixture.txt")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
