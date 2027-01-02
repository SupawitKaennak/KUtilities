//! Native clipboard history, category editing and local-only translation.
mod cache;
use crate::ui;
use iced::{
    Element, Length, Task,
    widget::{
        Space, button, checkbox, column, container, image, pick_list, row, scrollable, text,
        text_editor, text_input,
    },
};
use std::{
    fmt,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Category {
    #[default]
    All,
    General,
    Work,
    Personal,
}
impl Category {
    const FILTERS: &'static [Self] = &[Self::All, Self::General, Self::Work, Self::Personal];
    const ITEMS: &'static [Self] = &[Self::General, Self::Work, Self::Personal];
    fn key(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::General => Some("general"),
            Self::Work => Some("work"),
            Self::Personal => Some("personal"),
        }
    }
    fn from_key(value: &str) -> Option<Self> {
        Self::ITEMS.iter().copied().find(|c| c.key() == Some(value))
    }
}
impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::All => "All categories",
            Self::General => "General",
            Self::Work => "Work",
            Self::Personal => "Personal",
        })
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Target {
    #[default]
    Thai,
    English,
}
impl Target {
    const ALL: &'static [Self] = &[Self::Thai, Self::English];
    fn language(self) -> &'static str {
        match self {
            Self::Thai => "Thai",
            Self::English => "English",
        }
    }
}
impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.language())
    }
}

#[derive(Clone)]
pub struct Entry {
    pub id: i64,
    pub label: String,
    pub value: Option<String>,
    pub category: Option<Category>,
    pub pinned: bool,
    pub thumbnail: Option<image::Handle>,
    pub is_image: bool,
}
impl fmt::Debug for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClipboardEntry")
            .field("id", &self.id)
            .field("is_image", &self.is_image)
            .field("pinned", &self.pinned)
            .finish_non_exhaustive()
    }
}
#[derive(Debug, Clone)]
pub enum Action {
    Capture,
    Restore(i64),
    Pin(i64, bool),
    Delete(i64),
    Clear,
    Category(i64, Category),
}
#[derive(Clone)]
pub enum Message {
    Watch(bool),
    WatchTick,
    WatchFinished(u64, u32, Result<bool, String>),
    Opened,
    Closed,
    Loaded(u64, Result<Vec<Entry>, String>),
    Query(String),
    Filter(Category),
    ConfirmClear,
    CancelClear,
    Action(Action),
    ActionFinished(u64, u64, Option<String>, Result<Vec<Entry>, String>),
    EditText(text_editor::Action),
    #[cfg(test)]
    SetText(String),
    ReadText,
    ReadFinished(u64, u64, Result<String, String>),
    CopyText,
    LoadModels,
    ModelsFinished(Result<Vec<String>, String>),
    Model(String),
    Target(Target),
    Translate,
    Translated(u64, Result<String, String>),
}
impl fmt::Debug for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ClipboardMessage([REDACTED])")
    }
}
pub struct State {
    pub text: String,
    editor: text_editor::Content,
    text_version: u64,
    read_generation: u64,
    query: String,
    filter: Category,
    pub entries: Vec<Entry>,
    confirm_clear: bool,
    pub watching: bool,
    pub watch_busy: bool,
    visible: bool,
    pub watch_generation: u64,
    pub last_sequence: Option<u32>,
    cache: Arc<cache::Cache>,
    load_generation: u64,
    loading: bool,
    action_generation: Option<u64>,
    dirty: bool,
    busy: bool,
    models: Vec<String>,
    model: Option<String>,
    model_busy: bool,
    target: Target,
    translating: bool,
    status: String,
}
impl Default for State {
    fn default() -> Self {
        Self {
            text: String::new(),
            editor: text_editor::Content::new(),
            text_version: 0,
            read_generation: 0,
            query: String::new(),
            filter: Category::All,
            entries: Vec::new(),
            confirm_clear: false,
            watching: false,
            watch_busy: false,
            visible: false,
            watch_generation: 0,
            last_sequence: None,
            cache: Arc::new(cache::Cache::default()),
            load_generation: 0,
            loading: false,
            action_generation: None,
            dirty: false,
            busy: false,
            models: Vec::new(),
            model: None,
            model_busy: false,
            target: Target::Thai,
            translating: false,
            status: String::new(),
        }
    }
}
fn history_path() -> Result<PathBuf, String> {
    let root = std::env::var_os("APPDATA").ok_or("APPDATA is unavailable")?;
    Ok(PathBuf::from(root)
        .join("com.kutilities.desktop")
        .join("clipboard-history.sqlite3"))
}
fn preview(value: &str) -> String {
    let mut c = value.chars();
    let prefix: String = c.by_ref().take(280).collect();
    if c.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}
fn load_from(path: &Path, cache: &cache::Cache) -> Result<Vec<Entry>, String> {
    kutilities_clipboard::history::list(path, "")?
        .into_iter()
        .map(|item| {
            let is_image = item.kind == "image";
            let thumbnail = if is_image {
                cache.thumbnail(path, item.id, &item.created_at, item.width, item.height)
            } else {
                None
            };
            let label = if is_image {
                format!(
                    "Image {} × {} · {}",
                    item.width, item.height, item.created_at
                )
            } else {
                preview(&item.text)
            };
            Ok(Entry {
                id: item.id,
                label,
                value: (!is_image).then_some(item.text),
                category: Category::from_key(&item.category),
                pinned: item.pinned,
                thumbnail,
                is_image,
            })
        })
        .collect()
}
fn load(cache: &cache::Cache) -> Result<Vec<Entry>, String> {
    load_from(&history_path()?, cache)
}
fn capture_current() -> Result<bool, String> {
    kutilities_clipboard::history::capture(&history_path()?)
}
#[cfg(windows)]
fn sequence() -> u32 {
    unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}
#[cfg(not(windows))]
fn sequence() -> u32 {
    0
}
fn run(action: Action, cache: &cache::Cache) -> Result<Vec<Entry>, String> {
    let path = history_path()?;
    match action {
        Action::Capture => {
            kutilities_clipboard::history::capture(&path)?;
        }
        Action::Restore(id) => kutilities_clipboard::history::restore(&path, id)?,
        Action::Pin(id, value) => kutilities_clipboard::history::set_pinned(&path, id, value)?,
        Action::Delete(id) => kutilities_clipboard::history::delete(&path, id)?,
        Action::Clear => kutilities_clipboard::history::clear(&path)?,
        Action::Category(id, category) => kutilities_clipboard::history::set_category(
            &path,
            id,
            category.key().ok_or("Select an item category")?,
        )?,
    }
    load_from(&path, cache)
}
fn copy_text(value: &str, cache: &cache::Cache) -> Result<Vec<Entry>, String> {
    kutilities_clipboard::write_text(value)?;
    kutilities_clipboard::history::save_text(&history_path()?, value)
        .map_err(|e| format!("Text copied, but history could not be saved: {e}"))?;
    load(cache)
}
fn prompt(text: &str, target: Target) -> Result<String, String> {
    if text.trim().is_empty() {
        return Err("Enter text to translate".into());
    }
    let prompt = format!(
        "Translate the following text into {}. Return only the translation:\n\n{}",
        target.language(),
        text
    );
    if prompt.len() > 20_000 {
        return Err("Text is too long for the local translation request".into());
    }
    Ok(prompt)
}
async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(|e| format!("Background task failed: {e}"))?
}
impl State {
    pub fn working(&self) -> bool {
        self.busy || self.model_busy || self.translating
    }
    fn set_text(&mut self, value: String) {
        self.text = value;
        self.editor = text_editor::Content::with_text(&self.text);
        self.text_version = self.text_version.wrapping_add(1)
    }
    fn reload(&mut self) -> Task<Message> {
        if self.busy || self.loading {
            self.dirty = true;
            return Task::none();
        }
        self.dirty = false;
        self.loading = true;
        self.load_generation = self.load_generation.wrapping_add(1);
        let generation = self.load_generation;
        let cache = self.cache.clone();
        Task::perform(blocking(move || load(&cache)), move |result| {
            Message::Loaded(generation, result)
        })
    }
    fn begin_action(&mut self, action: Action) -> Task<Message> {
        if self.busy {
            return Task::none();
        }
        if matches!(action, Action::Category(_, Category::All)) {
            self.status = "Choose a category for this item".into();
            return Task::none();
        }
        let restored = if let Action::Restore(id) = &action {
            self.entries
                .iter()
                .find(|v| v.id == *id)
                .and_then(|v| v.value.clone())
        } else {
            None
        };
        if matches!(action, Action::Delete(_) | Action::Clear) {
            self.cache.invalidate();
        }
        self.confirm_clear = false;
        self.busy = true;
        self.loading = false;
        self.load_generation = self.load_generation.wrapping_add(1);
        let generation = self.load_generation;
        self.action_generation = Some(generation);
        let version = self.text_version;
        let cache = self.cache.clone();
        Task::perform(blocking(move || run(action, &cache)), move |result| {
            Message::ActionFinished(generation, version, restored.clone(), result)
        })
    }
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Watch(value) => {
                self.watching = value;
                self.watch_generation = self.watch_generation.wrapping_add(1);
                self.last_sequence = None;
                self.status.clear();
            }
            Message::WatchTick if self.watching && !self.watch_busy => {
                let seq = sequence();
                if seq != 0 && self.last_sequence != Some(seq) {
                    self.watch_busy = true;
                    let generation = self.watch_generation;
                    return Task::perform(blocking(capture_current), move |result| {
                        Message::WatchFinished(generation, seq, result)
                    });
                }
            }
            Message::WatchFinished(generation, seq, result) => {
                self.watch_busy = false;
                if self.watching && self.watch_generation == generation {
                    match result {
                        Ok(changed) => {
                            self.last_sequence = Some(seq);
                            if changed {
                                if self.visible {
                                    return self.reload();
                                }
                                self.dirty = true;
                            }
                        }
                        Err(error) => self.status = format!("Clipboard monitoring: {error}"),
                    }
                }
            }
            Message::Opened => {
                self.visible = true;
                return self.reload();
            }
            Message::Closed => self.visible = false,
            Message::Loaded(generation, result)
                if generation == self.load_generation && !self.busy =>
            {
                self.loading = false;
                match result {
                    Ok(entries) => self.entries = entries,
                    Err(error) => self.status = error,
                }
                if self.dirty && self.visible {
                    return self.reload();
                }
            }
            Message::Query(value) => self.query = value,
            Message::Filter(value) => self.filter = value,
            Message::ConfirmClear if !self.busy => self.confirm_clear = true,
            Message::CancelClear => self.confirm_clear = false,
            Message::Action(action) => return self.begin_action(action),
            Message::ActionFinished(generation, version, restored, result)
                if self.action_generation == Some(generation) =>
            {
                self.busy = false;
                self.action_generation = None;
                match result {
                    Ok(entries) => {
                        self.entries = entries;
                        self.status = "Clipboard updated".into();
                        if version == self.text_version {
                            if let Some(value) = restored {
                                self.set_text(value)
                            }
                        }
                    }
                    Err(e) => self.status = e,
                }
                if self.dirty && self.visible {
                    return self.reload();
                }
            }
            #[cfg(test)]
            Message::SetText(value) => self.set_text(value),
            Message::EditText(action) => {
                self.editor.perform(action);
                let value = self.editor.text();
                if value != self.text {
                    self.text = value;
                    self.text_version = self.text_version.wrapping_add(1)
                }
            }
            Message::ReadText => {
                self.read_generation = self.read_generation.wrapping_add(1);
                let generation = self.read_generation;
                let version = self.text_version;
                return Task::perform(blocking(kutilities_clipboard::read_text), move |result| {
                    Message::ReadFinished(generation, version, result)
                });
            }
            Message::ReadFinished(generation, version, result)
                if generation == self.read_generation =>
            {
                match result {
                    Ok(value) if version == self.text_version => {
                        self.set_text(value);
                        self.status = "Clipboard read".into();
                    }
                    Ok(_) => self.status = "Text changed while reading; kept your edits".into(),
                    Err(e) => self.status = e,
                }
            }
            Message::CopyText if !self.busy => {
                self.busy = true;
                self.loading = false;
                self.load_generation = self.load_generation.wrapping_add(1);
                let generation = self.load_generation;
                self.action_generation = Some(generation);
                let version = self.text_version;
                let value = self.text.clone();
                let cache = self.cache.clone();
                return Task::perform(blocking(move || copy_text(&value, &cache)), move |result| {
                    Message::ActionFinished(generation, version, None, result)
                });
            }
            Message::LoadModels if !self.model_busy && !self.translating => {
                self.model_busy = true;
                self.status = "Loading local models…".into();
                return Task::perform(
                    blocking(kutilities_ai_assistant::models),
                    Message::ModelsFinished,
                );
            }
            Message::ModelsFinished(result) => {
                self.model_busy = false;
                match result {
                    Ok(models) => {
                        self.status = if models.is_empty() {
                            "No local models found".into()
                        } else {
                            format!("{} local models available", models.len())
                        };
                        if !self.model.as_ref().is_some_and(|m| models.contains(m)) {
                            self.model = models.first().cloned()
                        }
                        self.models = models
                    }
                    Err(e) => self.status = e,
                }
            }
            Message::Model(model) if !self.model_busy && !self.translating => {
                if self.models.contains(&model) {
                    self.model = Some(model)
                }
            }
            Message::Target(target) if !self.translating => self.target = target,
            Message::Translate if !self.translating && !self.model_busy => {
                let Some(model) = self.model.clone() else {
                    self.status = "Select a local model".into();
                    return Task::none();
                };
                let prompt = match prompt(&self.text, self.target) {
                    Ok(p) => p,
                    Err(e) => {
                        self.status = e;
                        return Task::none();
                    }
                };
                self.translating = true;
                self.status = "Translating locally…".into();
                let version = self.text_version;
                return Task::perform(
                    blocking(move || kutilities_ai_assistant::ask(&model, &prompt)),
                    move |result| Message::Translated(version, result),
                );
            }
            Message::Translated(version, result) => {
                self.translating = false;
                match result {
                    Ok(value) if value.trim().is_empty() => {
                        self.status = "The model returned no translation".into()
                    }
                    Ok(value) if version == self.text_version => {
                        self.set_text(value);
                        self.status = "Translation complete".into()
                    }
                    Ok(_) => {
                        self.status = "Text changed during translation; kept your edits".into()
                    }
                    Err(e) => self.status = e,
                }
            }
            _ => {}
        }
        Task::none()
    }
}
fn visible<'a>(state: &'a State) -> impl Iterator<Item = &'a Entry> {
    let query = state.query.to_lowercase();
    state.entries.iter().filter(move |item| {
        let category = state.filter == Category::All || item.category == Some(state.filter);
        let text = query.is_empty()
            || item
                .value
                .as_ref()
                .is_some_and(|value| value.to_lowercase().contains(&query));
        category && text
    })
}
pub fn view(state: &State) -> Element<'_, Message> {
    let mut entries = column![].spacing(8);
    let mut count = 0;
    for item in visible(state) {
        count += 1;
        let content: Element<'_, Message> = if item.is_image {
            match &item.thumbnail {
                Some(handle) => column![
                    image(handle.clone())
                        .width(240)
                        .height(100)
                        .content_fit(iced::ContentFit::Contain),
                    text(&item.label).size(11)
                ]
                .spacing(5)
                .into(),
                None => text("Image preview unavailable").size(12).into(),
            }
        } else {
            text(&item.label).size(13).into()
        };
        let copy = button(content)
            .style(ui::card)
            .width(Length::Fill)
            .padding(10);
        let copy = if state.busy {
            copy
        } else {
            copy.on_press(Message::Action(Action::Restore(item.id)))
        };
        let pin = button(if item.pinned { "Unpin" } else { "Pin" })
            .style(ui::control)
            .padding(7);
        let delete = button("×").style(ui::control).padding(7);
        let options = pick_list(Category::ITEMS, item.category, move |value| {
            Message::Action(Action::Category(item.id, value))
        })
        .style(ui::select)
        .menu_style(ui::select_menu)
        .padding(7)
        .width(115);
        let controls: Element<'_, Message> = if state.busy {
            column![
                text(item.category.map(|v| v.to_string()).unwrap_or_default()).size(11),
                row![pin, delete].spacing(4)
            ]
            .spacing(4)
            .into()
        } else {
            column![
                options,
                row![
                    pin.on_press(Message::Action(Action::Pin(item.id, !item.pinned))),
                    delete.on_press(Message::Action(Action::Delete(item.id)))
                ]
                .spacing(4)
            ]
            .spacing(4)
            .into()
        };
        entries = entries.push(row![copy, controls].spacing(7));
    }
    if count == 0 {
        entries = entries.push(
            container(
                text(if state.loading {
                    "Loading clipboard history…"
                } else {
                    "No matching clipboard items"
                })
                .size(12),
            )
            .padding(16),
        );
    }
    let clear = button("Clear history").style(ui::control).padding(8);
    let capture = button("Save clipboard").style(ui::control).padding(8);
    let read = button("Read clipboard")
        .style(ui::control)
        .padding(8)
        .on_press(Message::ReadText);
    let copy = button("Copy text").style(ui::control).padding(8);
    let models = button(if state.model_busy {
        "Loading…"
    } else {
        "Load models"
    })
    .style(ui::control)
    .padding(8);
    let translate = button(if state.translating {
        "Translating…"
    } else {
        "Translate"
    })
    .style(ui::control)
    .padding(8);
    let mut body = column![
        text("History is stored locally without encryption.").size(12),
        checkbox(state.watching)
            .label("Monitor clipboard automatically")
            .on_toggle(Message::Watch),
        row![
            text("Clipboard history").size(17),
            Space::new().width(Length::Fill),
            if state.busy {
                clear
            } else {
                clear.on_press(Message::ConfirmClear)
            }
        ]
        .align_y(iced::Alignment::Center),
        row![
            text_input("Search text history", &state.query)
                .style(ui::input)
                .on_input(Message::Query)
                .padding(9)
                .width(Length::Fill),
            pick_list(Category::FILTERS, Some(state.filter), Message::Filter)
                .style(ui::select)
                .menu_style(ui::select_menu)
                .padding(9)
        ]
        .spacing(8),
        scrollable(entries).height(260),
        row![
            text("Up to 50 items · images up to 32 MB").size(11),
            Space::new().width(Length::Fill),
            if state.busy {
                capture
            } else {
                capture.on_press(Message::Action(Action::Capture))
            }
        ]
        .align_y(iced::Alignment::Center)
    ]
    .spacing(10);
    if state.confirm_clear {
        body = body.push(
            container(
                column![
                    text("Clear unpinned history? Pinned items stay.").size(12),
                    row![
                        button("Clear unpinned")
                            .style(ui::control)
                            .padding(8)
                            .on_press(Message::Action(Action::Clear)),
                        button("Cancel")
                            .style(ui::control)
                            .padding(8)
                            .on_press(Message::CancelClear)
                    ]
                    .spacing(8)
                ]
                .spacing(8),
            )
            .padding(10)
            .style(ui::warning),
        );
    }
    body = body
        .push(iced::widget::rule::horizontal(1))
        .push(text("Text and translation tools").size(15))
        .push(
            text_editor(&state.editor)
                .style(ui::editor)
                .on_action(Message::EditText)
                .placeholder("Type or paste text…")
                .height(100)
                .padding(9),
        )
        .push(
            row![
                read,
                if state.busy || state.text.is_empty() {
                    copy
                } else {
                    copy.on_press(Message::CopyText)
                }
            ]
            .spacing(8),
        )
        .push(
            text("Local translation requires Ollama and a model installed on this device.")
                .size(11),
        )
        .push(
            row![
                pick_list(state.models.as_slice(), state.model.clone(), Message::Model)
                    .placeholder("Select a local model")
                    .style(ui::select)
                    .menu_style(ui::select_menu)
                    .padding(8)
                    .width(Length::Fill),
                if state.model_busy || state.translating {
                    models
                } else {
                    models.on_press(Message::LoadModels)
                }
            ]
            .spacing(8),
        )
        .push(
            row![
                pick_list(Target::ALL, Some(state.target), Message::Target)
                    .style(ui::select)
                    .menu_style(ui::select_menu)
                    .padding(8),
                if state.translating
                    || state.model_busy
                    || state.model.is_none()
                    || state.text.trim().is_empty()
                {
                    translate
                } else {
                    translate.on_press(Message::Translate)
                }
            ]
            .spacing(8),
        )
        .push(text(&state.status).size(11));
    body.into()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn temporary_db() -> PathBuf {
        std::env::temp_dir().join(format!(
            "kutilities-native-clipboard-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }
    #[test]
    fn reads_existing_categories_and_pins() {
        let path = temporary_db();
        kutilities_clipboard::history::save_text(&path, "example").unwrap();
        let cache = cache::Cache::default();
        let entry = load_from(&path, &cache).unwrap().remove(0);
        kutilities_clipboard::history::set_category(&path, entry.id, "work").unwrap();
        kutilities_clipboard::history::set_pinned(&path, entry.id, true).unwrap();
        let entry = load_from(&path, &cache).unwrap().remove(0);
        assert_eq!(entry.value.as_deref(), Some("example"));
        assert_eq!(entry.category, Some(Category::Work));
        assert!(entry.pinned);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn filter_uses_full_text_and_category() {
        let mut s = State::default();
        s.entries.push(Entry {
            id: 1,
            label: "short".into(),
            value: Some("secret phrase in full content".into()),
            category: Some(Category::Work),
            pinned: false,
            thumbnail: None,
            is_image: false,
        });
        s.query = "PHRASE".into();
        s.filter = Category::Work;
        assert_eq!(visible(&s).count(), 1);
        s.filter = Category::Personal;
        assert_eq!(visible(&s).count(), 0);
    }
    #[test]
    fn translation_does_not_overwrite_new_edits() {
        let mut s = State::default();
        s.set_text("old".into());
        let generation = s.text_version;
        s.set_text("new".into());
        s.translating = true;
        let _ = s.update(Message::Translated(generation, Ok("translated".into())));
        assert_eq!(s.text, "new");
        assert!(!s.translating);
    }
    #[test]
    fn overlapping_reload_requests_are_coalesced() {
        let mut s = State::default();
        s.visible = true;
        let _ = s.update(Message::Opened);
        assert!(s.loading);
        assert_eq!(s.load_generation, 1);
        let _ = s.reload();
        assert_eq!(s.load_generation, 1);
        assert!(s.dirty);
        let _ = s.update(Message::Loaded(1, Ok(vec![])));
        assert_eq!(s.load_generation, 2);
        assert!(s.loading);
        assert!(!s.dirty);
        let _ = s.update(Message::Loaded(2, Ok(vec![])));
        assert!(!s.loading);
    }
    #[test]
    fn older_read_cannot_replace_a_newer_read_or_user_edit() {
        let mut s = State::default();
        s.read_generation = 2;
        let _ = s.update(Message::ReadFinished(1, 0, Ok("old".into())));
        assert_eq!(s.text, "");
        let _ = s.update(Message::ReadFinished(2, 0, Ok("new".into())));
        assert_eq!(s.text, "new");
        let version = s.text_version;
        s.set_text("user edit".into());
        s.read_generation = 3;
        let _ = s.update(Message::ReadFinished(3, version, Ok("late".into())));
        assert_eq!(s.text, "user edit");
    }
    #[test]
    fn stale_history_result_is_ignored() {
        let mut s = State::default();
        s.load_generation = 2;
        let _ = s.update(Message::Loaded(
            1,
            Ok(vec![Entry {
                id: 1,
                label: "old".into(),
                value: None,
                category: None,
                pinned: false,
                thumbnail: None,
                is_image: false,
            }]),
        ));
        assert!(s.entries.is_empty());
    }
    #[test]
    fn background_monitor_defers_thumbnail_reload_until_opened() {
        let mut s = State::default();
        let _ = s.update(Message::Watch(true));
        let generation = s.watch_generation;
        let _ = s.update(Message::WatchFinished(generation, 42, Ok(true)));
        assert!(s.dirty);
        assert_eq!(s.load_generation, 0);
        let _ = s.update(Message::Opened);
        assert!(!s.dirty);
        assert_eq!(s.load_generation, 1);
        let _ = s.update(Message::Closed);
        assert!(s.watching);
    }
    #[test]
    fn translation_requires_a_model_and_preserves_a_valid_selection() {
        let mut s = State::default();
        s.set_text("Hello".into());
        let _ = s.update(Message::Translate);
        assert!(!s.translating);
        assert!(s.status.contains("model"));
        let _ = s.update(Message::ModelsFinished(Ok(vec![
            "first".into(),
            "second".into(),
        ])));
        let _ = s.update(Message::Model("second".into()));
        let _ = s.update(Message::ModelsFinished(Ok(vec![
            "first".into(),
            "second".into(),
        ])));
        assert_eq!(s.model.as_deref(), Some("second"));
    }
    #[test]
    fn rejects_all_as_an_item_category_without_starting_work() {
        let mut s = State::default();
        let _ = s.update(Message::Action(Action::Category(1, Category::All)));
        assert!(!s.busy);
        assert!(s.status.contains("category"));
    }
    #[test]
    fn prompts_are_bounded_and_target_is_allowlisted() {
        assert!(prompt("", Target::Thai).is_err());
        assert!(prompt(&"x".repeat(20_000), Target::English).is_err());
        assert!(prompt("hello", Target::Thai).unwrap().contains("Thai"));
    }
    #[test]
    fn debug_output_hides_clipboard_text() {
        assert!(!format!("{:?}", Message::SetText("secret".into())).contains("secret"));
    }
}
