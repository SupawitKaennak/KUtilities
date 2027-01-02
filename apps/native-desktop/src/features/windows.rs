//! Native window organization using validated Windows handles and monitor work areas.
use iced::Task;
use kutilities_window_manager as wm;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    id: String,
    label: String,
}
impl fmt::Display for Display {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label)
    }
}
#[derive(Debug, Clone)]
pub struct Window {
    handle: u64,
    pid: u32,
    title: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}
impl From<wm::Window> for Window {
    fn from(w: wm::Window) -> Self {
        Self {
            handle: w.handle,
            pid: w.pid,
            title: w.title,
            x: w.x,
            y: w.y,
            width: w.width,
            height: w.height,
        }
    }
}
impl Window {
    fn native(&self) -> wm::Window {
        wm::Window {
            handle: self.handle,
            pid: self.pid,
            title: self.title.clone(),
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        }
    }
}
mod layouts;
mod view;
use layouts::{Layout, LegacyKind, zones};
pub use view::view;
#[derive(Debug, Clone)]
pub enum SaveTarget {
    Keep,
    Select(String),
    Clear,
}
#[derive(Debug, Clone)]
pub enum Message {
    Refresh,
    Loaded(
        Result<
            (
                Vec<Display>,
                Vec<Window>,
                Result<Vec<Window>, String>,
                Result<wm::layout_settings::Snapshot, String>,
            ),
            String,
        >,
    ),
    Display(Display),
    Layout(Layout),
    Gap(Gap),
    Zone(u8),
    Select(u64, u32, bool),
    Arrange,
    PlaceZone,
    Arranged(Result<Vec<Window>, String>),
    Undo,
    Undone(Result<String, String>),
    SaveWorkspace,
    WorkspaceSaved(Result<Vec<Window>, String>),
    RestoreWorkspace,
    WorkspaceRestored(Result<String, String>),
    CustomName(String),
    CustomRows(u8),
    CustomColumns(u8),
    SelectCustom(String),
    CreateCustom,
    UpdateCustom,
    AskDeleteCustom,
    CancelDeleteCustom,
    ConfirmDeleteCustom,
    SaveSelection,
    SettingsSaved(Result<(wm::layout_settings::Snapshot, SaveTarget), String>),
}
pub struct State {
    displays: Vec<Display>,
    display: Option<Display>,
    windows: Vec<Window>,
    selected: Vec<(u64, u32)>,
    layout: Layout,
    gap: Gap,
    zone: u8,
    undo: Vec<Window>,
    workspace: Vec<Window>,
    settings: Option<wm::layout_settings::Snapshot>,
    custom_selected: Option<String>,
    custom_name: String,
    custom_rows: u8,
    custom_columns: u8,
    delete_pending: bool,
    busy: bool,
    status: String,
}
impl Default for State {
    fn default() -> Self {
        Self {
            displays: vec![],
            display: None,
            windows: vec![],
            selected: Vec::new(),
            layout: Layout::Halves,
            gap: Gap::None,
            zone: 1,
            undo: vec![],
            workspace: vec![],
            settings: None,
            custom_selected: None,
            custom_name: String::new(),
            custom_rows: 2,
            custom_columns: 2,
            delete_pending: false,
            busy: false,
            status: String::new(),
        }
    }
}
fn load() -> (
    Vec<Display>,
    Vec<Window>,
    Result<Vec<Window>, String>,
    Result<wm::layout_settings::Snapshot, String>,
) {
    let displays = wm::monitors()
        .into_iter()
        .enumerate()
        .map(|(i, m)| Display {
            id: m.id,
            label: format!(
                "Display {} · {} × {}{}",
                i + 1,
                m.screen_width,
                m.screen_height,
                if m.primary { " · Primary" } else { "" }
            ),
        })
        .collect();
    let windows = wm::list()
        .into_iter()
        .filter(|w| w.pid != std::process::id())
        .map(Into::into)
        .collect();
    let workspace = wm::workspace::path()
        .and_then(|p| wm::workspace::load(&p))
        .map(|windows| windows.into_iter().map(Window::from).collect());
    let settings = wm::layout_settings::path().and_then(|p| wm::layout_settings::load(&p));
    (displays, windows, workspace, settings)
}
fn matching_workspace<'a>(saved: &'a [Window], current: &[wm::Window]) -> Vec<&'a Window> {
    saved
        .iter()
        .filter(|w| {
            w.pid != std::process::id()
                && current.iter().any(|live| {
                    live.handle == w.handle && live.pid == w.pid && live.title == w.title
                })
        })
        .collect()
}
fn restore_workspace(saved: Vec<Window>) -> Result<String, String> {
    let current = wm::list();
    let matches = matching_workspace(&saved, &current);
    let mut restored = 0;
    let mut failed = 0;
    for window in &matches {
        if wm::restore(&window.native()).is_ok() {
            restored += 1;
        } else {
            failed += 1;
        }
    }
    Ok(format!(
        "Restored {restored}; unavailable or changed {}; failed {failed}",
        saved.len() - matches.len()
    ))
}
fn current_positions(windows: Vec<Window>, current: &[wm::Window]) -> Result<Vec<Window>, String> {
    windows
        .into_iter()
        .map(|w| {
            current
                .iter()
                .find(|candidate| candidate.handle == w.handle && candidate.pid == w.pid)
                .cloned()
                .map(Window::from)
                .ok_or_else(|| format!("Window is no longer available: {}", w.title))
        })
        .collect()
}
fn selected_zone(layout: Layout, zone: u8) -> Option<wm::Zone> {
    zone.checked_sub(1)
        .and_then(|index| zones(layout).get(usize::from(index)).cloned())
}
fn arrange(
    display: String,
    regions: Vec<wm::Zone>,
    gap: Gap,
    windows: Vec<Window>,
) -> Result<Vec<Window>, String> {
    if windows.is_empty() {
        return Err("Select at least one window".into());
    }
    if windows.len() > regions.len() {
        return Err(format!(
            "This layout has {} zones; select no more windows than zones",
            regions.len()
        ));
    }
    // Capture fresh positions immediately before moving anything; stale handles must not
    // partially rearrange the desktop or make Undo restore an old position.
    let windows = current_positions(windows, &wm::list())?;
    let mut moved: Vec<Window> = Vec::new();
    for (window, zone) in windows.into_iter().zip(regions) {
        if let Err(error) = wm::place_zone(&window.native(), &display, &zone, gap.pixels()) {
            let failures = moved
                .iter()
                .rev()
                .filter(|w| wm::restore(&w.native()).is_err())
                .count();
            return Err(format!(
                "Could not arrange {}: {error}. Rollback failures: {failures}",
                window.title
            ));
        }
        moved.push(window)
    }
    Ok(moved)
}
fn restore(windows: Vec<Window>) -> Result<String, String> {
    let mut failures = Vec::new();
    for window in windows {
        if let Err(error) = wm::restore(&window.native()) {
            failures.push(format!("{}: {error}", window.title))
        }
    }
    if failures.is_empty() {
        Ok("Window positions restored".into())
    } else {
        Err(format!("Could not restore: {}", failures.join("; ")))
    }
}
fn from_saved(saved: &wm::layout_settings::Layout) -> Option<Layout> {
    Some(
        match (
            saved.kind.as_str(),
            saved.rows,
            saved.columns,
            saved.priority,
        ) {
            ("none", _, _, _) => Layout::None,
            ("focus", _, _, _) => Layout::Focus,
            ("columns", _, 2, _) => Layout::Halves,
            ("columns", _, 3, _) => Layout::Thirds,
            ("rows", 2, _, _) => Layout::TwoRows,
            ("rows", 3, _, _) => Layout::Rows,
            ("grid", 2, 2, _) => Layout::Grid,
            ("priority", _, _, 60) => Layout::Priority,
            ("priority", _, _, 50) => Layout::CenterHalf,
            ("wide_left", _, _, 67) => Layout::WideLeft,
            ("wide_right", _, _, 67) => Layout::WideRight,
            ("main_left", _, _, 50) => Layout::MainLeft,
            ("main_right", _, _, 50) => Layout::MainRight,
            ("main_top", _, _, 50) => Layout::MainTop,
            ("main_bottom", _, _, 50) => Layout::MainBottom,
            ("custom", rows, columns, _)
                if (1..=6).contains(&rows) && (1..=6).contains(&columns) =>
            {
                Layout::Custom {
                    rows: rows as u8,
                    columns: columns as u8,
                }
            }
            (kind, rows, columns, priority)
                if (1..=6).contains(&rows)
                    && (1..=6).contains(&columns)
                    && (40..=80).contains(&priority) =>
            {
                let kind = match kind {
                    "columns" => LegacyKind::Columns,
                    "rows" => LegacyKind::Rows,
                    "grid" => LegacyKind::Grid,
                    "priority" => LegacyKind::Priority,
                    "wide_left" => LegacyKind::WideLeft,
                    "wide_right" => LegacyKind::WideRight,
                    "main_left" => LegacyKind::MainLeft,
                    "main_right" => LegacyKind::MainRight,
                    "main_top" => LegacyKind::MainTop,
                    "main_bottom" => LegacyKind::MainBottom,
                    _ => return None,
                };
                Layout::Legacy {
                    kind,
                    rows: rows as u8,
                    columns: columns as u8,
                    priority: priority as u8,
                }
            }
            _ => return None,
        },
    )
}
fn stored_preset(layout: Layout, gap: Gap) -> Option<wm::layout_settings::Layout> {
    let (id, kind, rows, columns, priority) = match layout {
        Layout::None => ("none", "none", 1, 1, 60),
        Layout::Focus => ("focus", "focus", 1, 3, 60),
        Layout::Halves => ("snap-halves", "columns", 1, 2, 50),
        Layout::Thirds => ("columns", "columns", 1, 3, 60),
        Layout::TwoRows => ("snap-two-rows", "rows", 2, 1, 50),
        Layout::Rows => ("rows", "rows", 3, 1, 60),
        Layout::Grid => ("grid", "grid", 2, 2, 60),
        Layout::Priority => ("priority", "priority", 1, 3, 60),
        Layout::CenterHalf => ("snap-center", "priority", 1, 3, 50),
        Layout::WideLeft => ("snap-wide-left", "wide_left", 1, 2, 67),
        Layout::WideRight => ("snap-wide-right", "wide_right", 1, 2, 67),
        Layout::MainLeft => ("snap-main-left", "main_left", 2, 2, 50),
        Layout::MainRight => ("snap-main-right", "main_right", 2, 2, 50),
        Layout::MainTop => ("snap-main-top", "main_top", 2, 2, 50),
        Layout::MainBottom => ("snap-main-bottom", "main_bottom", 2, 2, 50),
        Layout::Custom { .. } | Layout::Legacy { .. } => return None,
    };
    Some(wm::layout_settings::Layout {
        id: id.into(),
        name: layout.to_string(),
        kind: kind.into(),
        rows,
        columns,
        gap: gap.pixels(),
        priority,
        extra: Default::default(),
    })
}
impl State {
    fn select_custom(&mut self, id: &str) {
        let chosen = self
            .settings
            .as_ref()
            .and_then(|s| s.settings.custom.iter().find(|l| l.id == id))
            .cloned();
        if let Some(layout) = chosen {
            self.custom_selected = Some(layout.id.clone());
            self.custom_name = layout.name;
            self.custom_rows = layout.rows as u8;
            self.custom_columns = layout.columns as u8;
            self.layout = Layout::Custom {
                rows: self.custom_rows,
                columns: self.custom_columns,
            };
            self.zone = 1;
            self.gap = Gap::from_pixels(layout.gap);
            self.delete_pending = false;
        }
    }
    fn apply_display_selection(&mut self) {
        self.custom_selected = None;
        self.delete_pending = false;
        self.layout = Layout::Halves;
        self.zone = 1;
        self.gap = Gap::None;
        let saved = self
            .display
            .as_ref()
            .and_then(|d| self.settings.as_ref()?.settings.selected.get(&d.id))
            .cloned();
        if let Some(saved) = saved {
            if let Some(layout) = from_saved(&saved) {
                if saved.kind == "custom" {
                    self.select_custom(&saved.id);
                    if self.custom_selected.is_none() {
                        self.status = "Saved custom layout is unavailable".into();
                        return;
                    }
                    self.custom_name = saved.name.clone();
                    self.custom_rows = saved.rows as u8;
                    self.custom_columns = saved.columns as u8;
                }
                self.layout = layout;
                self.gap = Gap::from_pixels(saved.gap);
            } else {
                self.status = "Saved layout is not yet supported; it was kept unchanged".into();
            }
        }
    }
    fn save_settings(
        &mut self,
        settings: wm::layout_settings::Settings,
        target: SaveTarget,
    ) -> Task<Message> {
        let Some(original) = self.settings.clone() else {
            self.status = "Layout settings are unavailable; refresh before saving".into();
            return Task::none();
        };
        if let Err(error) = wm::layout_settings::validate(&settings) {
            self.status = error;
            return Task::none();
        }
        self.busy = true;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let path = wm::layout_settings::path()?;
                    Ok((
                        wm::layout_settings::save(&path, &original, settings)?,
                        target,
                    ))
                })
                .await
                .map_err(|e| e.to_string())?
            },
            Message::SettingsSaved,
        )
    }
    fn start_arrangement(&mut self, regions: Vec<wm::Zone>) -> Task<Message> {
        let Some(display) = &self.display else {
            return Task::none();
        };
        let selected: Vec<Window> = self
            .selected
            .iter()
            .filter_map(|key| {
                self.windows
                    .iter()
                    .find(|w| (w.handle, w.pid) == *key)
                    .cloned()
            })
            .collect();
        if selected.len() != self.selected.len() {
            self.status = "Window list changed; refresh before arranging".into();
            return Task::none();
        }
        let id = display.id.clone();
        let gap = self.gap;
        self.busy = true;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || arrange(id, regions, gap, selected))
                    .await
                    .map_err(|e| e.to_string())?
            },
            Message::Arranged,
        )
    }
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Refresh if !self.busy => {
                self.busy = true;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(load)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::Loaded,
                );
            }
            Message::Loaded(result) => {
                self.busy = false;
                match result {
                    Ok((displays, windows, workspace, settings)) => {
                        self.display = self
                            .display
                            .take()
                            .and_then(|d| displays.iter().find(|x| x.id == d.id).cloned())
                            .or_else(|| displays.first().cloned());
                        self.selected.retain(|(handle, pid)| {
                            windows.iter().any(|w| w.handle == *handle && w.pid == *pid)
                        });
                        self.displays = displays;
                        self.windows = windows;
                        match workspace {
                            Ok(windows) => self.workspace = windows,
                            Err(error) => {
                                self.workspace.clear();
                                self.status = error;
                            }
                        }
                        match settings {
                            Ok(settings) => {
                                self.settings = Some(settings);
                                self.apply_display_selection();
                            }
                            Err(error) => {
                                self.settings = None;
                                self.custom_selected = None;
                                self.status = format!("Cannot load layouts: {error}");
                            }
                        }
                    }
                    Err(e) => self.status = e,
                }
            }
            Message::Display(d) if !self.busy && self.displays.contains(&d) => {
                self.display = Some(d);
                self.apply_display_selection();
            }
            Message::Layout(layout) if !self.busy => {
                self.layout = layout;
                self.zone = 1;
                self.custom_selected = None;
                self.delete_pending = false;
            }
            Message::Gap(gap) if !self.busy => self.gap = gap,
            Message::Zone(zone)
                if !self.busy && zone > 0 && usize::from(zone) <= zones(self.layout).len() =>
            {
                self.zone = zone
            }
            Message::Select(handle, pid, checked) if !self.busy => {
                let key = (handle, pid);
                if checked && !self.selected.contains(&key) {
                    self.selected.push(key);
                } else if !checked {
                    self.selected.retain(|item| *item != key);
                }
            }
            Message::Arrange if !self.busy => {
                return self.start_arrangement(zones(self.layout));
            }
            Message::PlaceZone if !self.busy && self.selected.len() == 1 => {
                if let Some(zone) = selected_zone(self.layout, self.zone) {
                    return self.start_arrangement(vec![zone]);
                }
            }
            Message::Arranged(result) => {
                self.busy = false;
                match result {
                    Ok(windows) => {
                        self.status = format!("Arranged {} windows", windows.len());
                        self.undo = windows
                    }
                    Err(e) => self.status = e,
                }
            }
            Message::Undo if !self.busy && !self.undo.is_empty() => {
                self.busy = true;
                let windows = self.undo.clone();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || restore(windows))
                            .await
                            .map_err(|e| e.to_string())?
                    },
                    Message::Undone,
                );
            }
            Message::Undone(result) => {
                self.busy = false;
                match result {
                    Ok(s) => {
                        self.status = s;
                        self.undo.clear()
                    }
                    Err(e) => self.status = e,
                }
            }
            Message::SaveWorkspace if !self.busy => {
                self.busy = true;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(|| {
                            let windows: Vec<_> = wm::list()
                                .into_iter()
                                .filter(|w| w.pid != std::process::id())
                                .collect();
                            wm::workspace::save(&wm::workspace::path()?, &windows)?;
                            Ok(windows.into_iter().map(Window::from).collect())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::WorkspaceSaved,
                );
            }
            Message::WorkspaceSaved(result) => {
                self.busy = false;
                match result {
                    Ok(windows) => {
                        self.status = format!("Saved {} windows", windows.len());
                        self.workspace = windows;
                    }
                    Err(error) => self.status = error,
                }
            }
            Message::RestoreWorkspace if !self.busy && !self.workspace.is_empty() => {
                self.busy = true;
                let saved = self.workspace.clone();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || restore_workspace(saved))
                            .await
                            .map_err(|e| e.to_string())?
                    },
                    Message::WorkspaceRestored,
                );
            }
            Message::WorkspaceRestored(result) => {
                self.busy = false;
                self.status = result.unwrap_or_else(|error| error);
            }
            Message::CustomName(name) if !self.busy => {
                self.custom_name = name.chars().take(40).collect()
            }
            Message::CustomRows(rows) if !self.busy && (1..=6).contains(&rows) => {
                self.custom_rows = rows
            }
            Message::CustomColumns(columns) if !self.busy && (1..=6).contains(&columns) => {
                self.custom_columns = columns
            }
            Message::SelectCustom(id) if !self.busy => self.select_custom(&id),
            Message::CreateCustom if !self.busy => {
                let Some(snapshot) = self.settings.as_ref() else {
                    self.status = "Refresh layouts before creating one".into();
                    return Task::none();
                };
                let Some(display) = self.display.as_ref() else {
                    self.status = "Select a display first".into();
                    return Task::none();
                };
                let name = self.custom_name.trim();
                if name.is_empty() {
                    self.status = "Enter a layout name".into();
                    return Task::none();
                }
                if snapshot.settings.custom.len() >= 30 {
                    self.status = "A maximum of 30 custom layouts is supported".into();
                    return Task::none();
                }
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos();
                let id = format!("custom-{}-{stamp:x}", std::process::id());
                let layout = wm::layout_settings::Layout {
                    id: id.clone(),
                    name: name.into(),
                    kind: "custom".into(),
                    rows: u32::from(self.custom_rows),
                    columns: u32::from(self.custom_columns),
                    gap: self.gap.pixels(),
                    priority: 60,
                    extra: Default::default(),
                };
                let mut settings = snapshot.settings.clone();
                settings.custom.push(layout.clone());
                settings.selected.insert(display.id.clone(), layout);
                return self.save_settings(settings, SaveTarget::Select(id));
            }
            Message::UpdateCustom if !self.busy => {
                let Some(snapshot) = self.settings.as_ref() else {
                    return Task::none();
                };
                let Some(id) = self.custom_selected.clone() else {
                    return Task::none();
                };
                let Some(display) = self.display.as_ref() else {
                    return Task::none();
                };
                let name = self.custom_name.trim();
                if name.is_empty() {
                    self.status = "Enter a layout name".into();
                    return Task::none();
                }
                let mut settings = snapshot.settings.clone();
                let Some(layout) = settings.custom.iter_mut().find(|layout| layout.id == id) else {
                    self.status = "Layout no longer exists; refresh".into();
                    return Task::none();
                };
                layout.name = name.into();
                layout.rows = u32::from(self.custom_rows);
                layout.columns = u32::from(self.custom_columns);
                layout.gap = self.gap.pixels();
                let layout = layout.clone();
                settings.selected.insert(display.id.clone(), layout);
                return self.save_settings(settings, SaveTarget::Select(id));
            }
            Message::AskDeleteCustom if !self.busy && self.custom_selected.is_some() => {
                self.delete_pending = true
            }
            Message::CancelDeleteCustom => self.delete_pending = false,
            Message::ConfirmDeleteCustom if !self.busy && self.delete_pending => {
                let Some(snapshot) = self.settings.as_ref() else {
                    return Task::none();
                };
                let Some(id) = self.custom_selected.clone() else {
                    return Task::none();
                };
                let mut settings = snapshot.settings.clone();
                settings.custom.retain(|layout| layout.id != id);
                settings.selected.retain(|_, layout| layout.id != id);
                return self.save_settings(settings, SaveTarget::Clear);
            }
            Message::SaveSelection if !self.busy => {
                let Some(snapshot) = self.settings.as_ref() else {
                    return Task::none();
                };
                let Some(display) = self.display.as_ref() else {
                    return Task::none();
                };
                let layout = if let Some(id) = &self.custom_selected {
                    let Some(mut layout) = snapshot
                        .settings
                        .custom
                        .iter()
                        .find(|layout| &layout.id == id)
                        .cloned()
                    else {
                        self.status = "Layout no longer exists; refresh".into();
                        return Task::none();
                    };
                    if let Layout::Custom { rows, columns } = self.layout {
                        layout.rows = rows.into();
                        layout.columns = columns.into();
                    }
                    layout.gap = self.gap.pixels();
                    Some(layout)
                } else {
                    stored_preset(self.layout, self.gap).or_else(|| {
                        let mut saved = snapshot.settings.selected.get(&display.id)?.clone();
                        if from_saved(&saved) != Some(self.layout) {
                            return None;
                        }
                        saved.gap = self.gap.pixels();
                        Some(saved)
                    })
                };
                let Some(layout) = layout else {
                    self.status = "This layout cannot be saved".into();
                    return Task::none();
                };
                let mut settings = snapshot.settings.clone();
                settings.selected.insert(display.id.clone(), layout);
                return self.save_settings(settings, SaveTarget::Keep);
            }
            Message::SettingsSaved(result) => {
                self.busy = false;
                match result {
                    Ok((snapshot, target)) => {
                        self.settings = Some(snapshot);
                        match target {
                            SaveTarget::Keep => {}
                            SaveTarget::Select(id) => self.select_custom(&id),
                            SaveTarget::Clear => {
                                self.custom_selected = None;
                                self.layout = Layout::Halves;
                                self.zone = 1;
                                self.delete_pending = false;
                            }
                        }
                        self.status = "Layout saved".into();
                    }
                    Err(error) => self.status = error,
                }
            }
            _ => {}
        }
        Task::none()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gap {
    None,
    Four,
    Eight,
    Twelve,
    Sixteen,
    TwentyFour,
    ThirtyTwo,
    FortyEight,
    Custom(u8),
}
impl Gap {
    const ALL: [Self; 8] = [
        Self::None,
        Self::Four,
        Self::Eight,
        Self::Twelve,
        Self::Sixteen,
        Self::TwentyFour,
        Self::ThirtyTwo,
        Self::FortyEight,
    ];
    fn pixels(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Four => 4,
            Self::Eight => 8,
            Self::Twelve => 12,
            Self::Sixteen => 16,
            Self::TwentyFour => 24,
            Self::ThirtyTwo => 32,
            Self::FortyEight => 48,
            Self::Custom(value) => u32::from(value.min(48)),
        }
    }
    fn from_pixels(pixels: u32) -> Self {
        Self::ALL
            .into_iter()
            .find(|gap| gap.pixels() == pixels)
            .unwrap_or(Self::Custom(pixels.min(48) as u8))
    }
}
impl fmt::Display for Gap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} px", self.pixels())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_preset_preserves_customized_priority() {
        let saved = wm::layout_settings::Layout {
            id: "priority".into(),
            name: "Wide center".into(),
            kind: "priority".into(),
            rows: 1,
            columns: 3,
            gap: 7,
            priority: 55,
            extra: Default::default(),
        };
        let layout = from_saved(&saved).unwrap();
        let parts = zones(layout);
        assert_eq!(
            (parts[0].width, parts[1].width, parts[2].width),
            (2250, 5500, 2250)
        );
    }
    #[test]
    fn placing_one_window_uses_the_selected_zone() {
        let layout = Layout::Custom {
            rows: 2,
            columns: 3,
        };
        assert_eq!(selected_zone(layout, 5), zones(layout).get(4).cloned());
        assert!(selected_zone(layout, 0).is_none());
        assert!(selected_zone(layout, 7).is_none());
        let mut state = State::default();
        let _ = state.update(Message::Layout(layout));
        let _ = state.update(Message::Zone(5));
        assert_eq!(state.zone, 5);
        let _ = state.update(Message::Zone(7));
        assert_eq!(state.zone, 5);
        let _ = state.update(Message::Layout(Layout::Halves));
        assert_eq!(state.zone, 1);
    }
    #[test]
    fn restores_legacy_custom_layout_per_display_and_confirms_deletion() {
        let file = std::env::temp_dir().join(format!(
            "kutils-ui-layout-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let old = r#"{"custom":[{"id":"custom-abc","name":"Work","kind":"custom","rows":2,"columns":3,"gap":7,"priority":60}],"selected":{"one":{"id":"custom-abc","name":"Work","kind":"custom","rows":3,"columns":2,"gap":7,"priority":60},"two":{"id":"snap-halves","name":"Halves","kind":"columns","rows":1,"columns":2,"gap":0,"priority":50}}}"#;
        std::fs::write(&file, old).unwrap();
        let snapshot = wm::layout_settings::load(&file).unwrap();
        let one = Display {
            id: "one".into(),
            label: "Display one".into(),
        };
        let two = Display {
            id: "two".into(),
            label: "Display two".into(),
        };
        let mut state = State::default();
        state.settings = Some(snapshot);
        state.displays = vec![one.clone(), two.clone()];
        let _ = state.update(Message::Display(one.clone()));
        assert_eq!(state.custom_selected.as_deref(), Some("custom-abc"));
        assert_eq!(
            state.layout,
            Layout::Custom {
                rows: 3,
                columns: 2
            }
        );
        assert_eq!(
            (state.custom_rows, state.custom_columns, state.gap.pixels()),
            (3, 2, 7)
        );
        let _ = state.update(Message::AskDeleteCustom);
        assert!(state.delete_pending);
        let _ = state.update(Message::CancelDeleteCustom);
        assert!(!state.delete_pending);
        let _ = state.update(Message::Display(two));
        assert_eq!(state.layout, Layout::Halves);
        assert!(state.custom_selected.is_none());
        let _ = state.update(Message::Display(one));
        assert_eq!(
            state.layout,
            Layout::Custom {
                rows: 3,
                columns: 2
            }
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), old);
        std::fs::remove_file(file).unwrap();
    }
    #[test]
    fn undo_uses_fresh_positions_and_refuses_replaced_windows() {
        let selected = Window {
            handle: 1,
            pid: 9,
            title: "Example".into(),
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        };
        let mut live = selected.native();
        live.x = 350;
        assert_eq!(
            current_positions(vec![selected.clone()], &[live.clone()]).unwrap()[0].x,
            350
        );
        live.pid = 10;
        assert!(current_positions(vec![selected], &[live]).is_err());
    }
    #[test]
    fn selection_cannot_change_while_arranging() {
        let mut state = State::default();
        state.busy = true;
        let _ = state.update(Message::Layout(Layout::Grid));
        let _ = state.update(Message::Gap(Gap::Eight));
        let _ = state.update(Message::Select(1, 2, true));
        assert_eq!(state.layout, Layout::Halves);
        assert_eq!(state.gap, Gap::None);
        assert!(state.selected.is_empty());
    }
    #[test]
    fn workspace_skips_changed_or_replaced_windows() {
        let saved = Window {
            handle: 1,
            pid: 999999,
            title: "Original".into(),
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        };
        let live = saved.native();
        assert_eq!(
            matching_workspace(&[saved.clone()], &[live.clone()]).len(),
            1
        );
        let mut changed_title = live.clone();
        changed_title.title = "Different".into();
        assert!(matching_workspace(&[saved.clone()], &[changed_title]).is_empty());
        let mut changed_pid = live;
        changed_pid.pid = 999998;
        assert!(matching_workspace(&[saved], &[changed_pid]).is_empty());
    }
    #[test]
    fn selected_windows_preserve_user_order_and_are_unique() {
        let mut state = State::default();
        let _ = state.update(Message::Select(2, 20, true));
        let _ = state.update(Message::Select(1, 10, true));
        let _ = state.update(Message::Select(2, 20, true));
        assert_eq!(state.selected, vec![(2, 20), (1, 10)]);
        let _ = state.update(Message::Select(2, 20, false));
        assert_eq!(state.selected, vec![(1, 10)]);
    }
    #[test]
    fn preset_zones_cover_the_screen_without_gaps() {
        for layout in Layout::ALL {
            let parts = zones(layout);
            if matches!(layout, Layout::None | Layout::Focus) {
                continue;
            }
            let sum: u64 = parts.iter().map(|z| z.width as u64 * z.height as u64).sum();
            assert_eq!(sum, 100_000_000);
            for z in parts {
                assert!(z.x + z.width <= 10000 && z.y + z.height <= 10000)
            }
        }
    }
}
