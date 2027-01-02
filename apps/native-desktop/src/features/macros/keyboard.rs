//! Editable keyboard patterns for the native macro panel.
use super::{Message as ParentMessage, Slot, State as ParentState, shortcut_view};
use crate::ui;
use iced::{
    Element, Length,
    widget::{button, checkbox, column, container, image, row, scrollable, text, text_input},
};
use kutilities_automation::{Automation, KeyPattern, KeyStep};
use std::collections::HashMap;

#[derive(Clone)]
struct Step {
    delay: String,
    hold: String,
}
#[derive(Clone)]
struct Pattern {
    id: u8,
    name: String,
    keys: Vec<u8>,
    delay: String,
    hold: String,
    hold_first: bool,
    steps: Vec<Step>,
    icon: Option<String>,
    icon_handle: Option<image::Handle>,
}
impl Pattern {
    fn new(id: u8) -> Self {
        Self {
            id,
            name: String::new(),
            keys: vec![],
            delay: "0".into(),
            hold: "100".into(),
            hold_first: false,
            steps: vec![],
            icon: None,
            icon_handle: None,
        }
    }
    fn compiled(&self) -> Result<KeyPattern, String> {
        let pattern = KeyPattern {
            keys: self.keys.clone(),
            delay_ms: self.delay.parse().map_err(|_| "Invalid pattern delay")?,
            hold_ms: self.hold.parse().map_err(|_| "Invalid hold duration")?,
            hold_first: self.hold_first,
            steps: if self.hold_first {
                self.steps
                    .iter()
                    .map(|step| {
                        Ok(KeyStep {
                            delay_ms: step.delay.parse().map_err(|_| "Invalid key delay")?,
                            hold_ms: step.hold.parse().map_err(|_| "Invalid key hold")?,
                        })
                    })
                    .collect::<Result<Vec<_>, &str>>()?
            } else {
                vec![]
            },
        };
        Automation::validate_key_pattern(&pattern)?;
        Ok(pattern)
    }
}
#[derive(Clone, Debug)]
pub enum Message {
    Add,
    Select(u8),
    Remove(u8),
    Name(String),
    Delay(String),
    Hold(String),
    HoldFirst(bool),
    AddKey(u8),
    ClearKeys,
    Repeats(String),
    RepeatDelay(String),
    StepDelay(usize, String),
    StepHold(usize, String),
}
pub struct State {
    patterns: Vec<Pattern>,
    selected: u8,
    repeats: String,
    repeat_delay: String,
}
impl Default for State {
    fn default() -> Self {
        Self {
            patterns: vec![Pattern::new(0)],
            selected: 0,
            repeats: "1".into(),
            repeat_delay: "1000".into(),
        }
    }
}
impl State {
    pub(super) fn saved(
        &self,
        bindings: &super::Bindings,
    ) -> Result<Vec<kutilities_automation::pattern_file::SavedPattern>, String> {
        self.patterns
            .iter()
            .map(|p| {
                Ok(kutilities_automation::pattern_file::SavedPattern {
                    pattern: p.compiled()?,
                    shortcut: bindings[Slot::Pattern(p.id).index()],
                    name: p.name.clone(),
                    icon: p.icon.clone(),
                })
            })
            .collect()
    }
    pub(super) fn load(&mut self, saved: Vec<kutilities_automation::pattern_file::SavedPattern>) {
        let patterns = saved
            .into_iter()
            .enumerate()
            .map(|(index, saved)| {
                let id = index as u8;
                let icon_handle = saved
                    .icon
                    .as_deref()
                    .and_then(|icon| kutilities_automation::pattern_file::icon_png(icon).ok())
                    .map(image::Handle::from_bytes);
                let fallback = saved.pattern.hold_ms.to_string();
                let steps = (0..saved.pattern.keys.len())
                    .map(|i| {
                        saved
                            .pattern
                            .steps
                            .get(i)
                            .map(|s| Step {
                                delay: s.delay_ms.to_string(),
                                hold: s.hold_ms.to_string(),
                            })
                            .unwrap_or_else(|| Step {
                                delay: "0".into(),
                                hold: fallback.clone(),
                            })
                    })
                    .collect();
                Pattern {
                    id,
                    name: saved.name,
                    icon: saved.icon,
                    icon_handle,
                    keys: saved.pattern.keys,
                    delay: saved.pattern.delay_ms.to_string(),
                    hold: fallback,
                    hold_first: saved.pattern.hold_first,
                    steps,
                }
            })
            .collect();
        self.patterns = patterns;
        self.selected = 0;
    }
    pub(super) fn set_icon(&mut self, id: u8, icon: Option<String>) {
        if let Some(pattern) = self.patterns.iter_mut().find(|pattern| pattern.id == id) {
            pattern.icon_handle = icon
                .as_deref()
                .and_then(|icon| kutilities_automation::pattern_file::icon_png(icon).ok())
                .map(image::Handle::from_bytes);
            pattern.icon = icon;
        }
    }
    fn current(&self) -> &Pattern {
        self.patterns
            .iter()
            .find(|p| p.id == self.selected)
            .expect("selected pattern exists")
    }
    fn current_mut(&mut self) -> &mut Pattern {
        self.patterns
            .iter_mut()
            .find(|p| p.id == self.selected)
            .expect("selected pattern exists")
    }
    pub(super) fn compiled(&self) -> HashMap<u8, KeyPattern> {
        self.patterns
            .iter()
            .filter_map(|p| p.compiled().ok().map(|v| (p.id, v)))
            .collect()
    }
    pub(super) fn playback(&self) -> Option<(u32, u64)> {
        super::playback_settings(&self.repeats, &self.repeat_delay).ok()
    }
    pub(super) fn update(
        &mut self,
        msg: Message,
        bindings: &super::Bindings,
    ) -> Result<(), String> {
        match msg {
            Message::Add => {
                if let Some(id) = (0..100u8).find(|id| !self.patterns.iter().any(|p| p.id == *id)) {
                    self.patterns.push(Pattern::new(id));
                    self.selected = id;
                } else {
                    return Err("Maximum 100 patterns".into());
                }
            }
            Message::Select(id) if self.patterns.iter().any(|p| p.id == id) => self.selected = id,
            Message::Remove(id) if self.patterns.len() > 1 => {
                if bindings[Slot::Pattern(id).index()].is_some() {
                    return Err("Stop shortcuts before deleting this pattern".into());
                }
                self.patterns.retain(|p| p.id != id);
                if !self.patterns.iter().any(|p| p.id == self.selected) {
                    self.selected = self.patterns[0].id;
                }
            }
            Message::Name(value) => self.current_mut().name = value.chars().take(80).collect(),
            Message::Delay(value) => self.current_mut().delay = value,
            Message::Hold(value) => self.current_mut().hold = value,
            Message::HoldFirst(value) => self.current_mut().hold_first = value,
            Message::AddKey(key) => {
                let current = self.current_mut();
                if current.keys.len() < 20 {
                    current.keys.push(key);
                    current.steps.push(Step {
                        delay: "0".into(),
                        hold: current.hold.clone(),
                    });
                }
            }
            Message::ClearKeys => {
                self.current_mut().keys.clear();
                self.current_mut().steps.clear();
            }
            Message::StepDelay(index, value) => {
                if let Some(step) = self.current_mut().steps.get_mut(index) {
                    step.delay = value;
                }
            }
            Message::StepHold(index, value) => {
                if let Some(step) = self.current_mut().steps.get_mut(index) {
                    step.hold = value;
                }
            }
            Message::Repeats(value) => self.repeats = value,
            Message::RepeatDelay(value) => self.repeat_delay = value,
            _ => {}
        }
        Ok(())
    }
}
pub(super) const ROWS: &[&[(&str, u8)]] = &[
    &[
        ("Esc", 27),
        ("F1", 112),
        ("F2", 113),
        ("F3", 114),
        ("F4", 115),
        ("F5", 116),
        ("F6", 117),
        ("F7", 118),
        ("F8", 119),
        ("F9", 120),
        ("F10", 121),
        ("F11", 122),
        ("F12", 123),
        ("PrtSc", 44),
        ("Scroll", 145),
        ("Pause", 19),
    ],
    &[
        ("Grave", 192),
        ("1", 49),
        ("2", 50),
        ("3", 51),
        ("4", 52),
        ("5", 53),
        ("6", 54),
        ("7", 55),
        ("8", 56),
        ("9", 57),
        ("0", 48),
        ("-", 189),
        ("=", 187),
        ("Back", 8),
    ],
    &[
        ("Tab", 9),
        ("Q", 81),
        ("W", 87),
        ("E", 69),
        ("R", 82),
        ("T", 84),
        ("Y", 89),
        ("U", 85),
        ("I", 73),
        ("O", 79),
        ("P", 80),
        ("[", 219),
        ("]", 221),
        ("Backslash", 220),
    ],
    &[
        ("Caps", 20),
        ("A", 65),
        ("S", 83),
        ("D", 68),
        ("F", 70),
        ("G", 71),
        ("H", 72),
        ("J", 74),
        ("K", 75),
        ("L", 76),
        (";", 186),
        ("Quote", 222),
        ("Enter", 13),
    ],
    &[
        ("L Shift", 160),
        ("Z", 90),
        ("X", 88),
        ("C", 67),
        ("V", 86),
        ("B", 66),
        ("N", 78),
        ("M", 77),
        (",", 188),
        (".", 190),
        ("/", 191),
        ("R Shift", 161),
        ("Up", 38),
    ],
    &[
        ("L Ctrl", 162),
        ("L Win", 91),
        ("L Alt", 164),
        ("Space", 32),
        ("R Alt", 165),
        ("R Win", 92),
        ("Menu", 93),
        ("R Ctrl", 163),
        ("Left", 37),
        ("Down", 40),
        ("Right", 39),
    ],
    &[
        ("Ins", 45),
        ("Home", 36),
        ("PgUp", 33),
        ("Del", 46),
        ("End", 35),
        ("PgDn", 34),
        ("Num", 144),
        ("Num /", 111),
        ("Num *", 106),
        ("Num -", 109),
        ("Num +", 107),
    ],
    &[
        ("Num 7", 103),
        ("Num 8", 104),
        ("Num 9", 105),
        ("Num 4", 100),
        ("Num 5", 101),
        ("Num 6", 102),
        ("Num 1", 97),
        ("Num 2", 98),
        ("Num 3", 99),
        ("Num 0", 96),
        ("Num .", 110),
        ("Num Enter", 13),
    ],
];
pub(super) const NAV: &[&[(&str, u8)]] = &[
    &[("PrtSc", 44), ("Scroll", 145), ("Pause", 19)],
    &[("Ins", 45), ("Home", 36), ("PgUp", 33)],
    &[("Del", 46), ("End", 35), ("PgDn", 34)],
    &[("", 0), ("", 0), ("", 0)],
    &[("", 0), ("Up", 38), ("", 0)],
    &[("Left", 37), ("Down", 40), ("Right", 39)],
];
pub(super) const NUMPAD: &[&[(&str, u8)]] = &[
    &[("", 0), ("", 0), ("", 0), ("", 0)],
    &[("Num", 144), ("/", 111), ("*", 106), ("-", 109)],
    &[("7", 103), ("8", 104), ("9", 105), ("+", 107)],
    &[("4", 100), ("5", 101), ("6", 102), ("", 0)],
    &[("1", 97), ("2", 98), ("3", 99), ("Enter", 13)],
    &[("0", 96), ("", 0), (".", 110), ("", 0)],
];
fn key_row(
    line: &'static [(&'static str, u8)],
    disabled: bool,
    count: usize,
    reserved: &[u8],
) -> iced::widget::Row<'static, ParentMessage> {
    let mut keys = row![].spacing(3);
    for &(label, code) in line {
        if code == 0 {
            keys = keys.push(iced::widget::Space::new().width(Length::Fill));
            continue;
        }
        let key = button(text(label).size(9))
            .style(ui::control)
            .padding(5)
            .width(Length::Fill);
        keys = keys.push(if !disabled && count < 20 && !reserved.contains(&code) {
            key.on_press(ParentMessage::Keyboard(Message::AddKey(code)))
        } else {
            key
        });
    }
    keys
}
pub(super) fn view(parent: &ParentState) -> Element<'_, ParentMessage> {
    let state = &parent.keyboard;
    let pattern = state.current();
    let disabled = parent.busy() || parent.running;
    let mut list = column![].spacing(5);
    for p in &state.patterns {
        let title = if p.name.trim().is_empty() {
            format!("Pattern {}", usize::from(p.id) + 1)
        } else {
            p.name.clone()
        };
        let avatar: Element<'_, ParentMessage> = if let Some(handle) = &p.icon_handle {
            image(handle.clone()).width(24).height(24).into()
        } else {
            crate::ui::icon(include_bytes!("../../ui/icons/keyboard.svg")).into()
        };
        let name = button(
            row![avatar, text(title).size(12)]
                .spacing(7)
                .align_y(iced::Alignment::Center),
        )
        .style(ui::control)
        .padding(8)
        .width(Length::Fill)
        .on_press(ParentMessage::Keyboard(Message::Select(p.id)));
        let remove = button("×").style(ui::control).padding(8);
        let can_remove = !disabled
            && state.patterns.len() > 1
            && parent.bindings[Slot::Pattern(p.id).index()].is_none();
        list = list.push(
            row![
                name,
                if can_remove {
                    remove.on_press(ParentMessage::Keyboard(Message::Remove(p.id)))
                } else {
                    remove
                }
            ]
            .spacing(5),
        );
    }
    let mut reserved: Vec<u8> = parent
        .bindings
        .iter()
        .flatten()
        .flat_map(|binding| binding.reserved_codes())
        .collect();
    reserved.extend(parent.bindings.iter().flatten().filter_map(|binding| {
        binding
            .hid
            .filter(|h| h.is_raw_keyboard())
            .and_then(|h| h.virtual_key)
            .filter(|key| *key < 256)
            .map(|key| key as u8)
    }));
    if pattern.hold_first {
        if let Some(first) = pattern.keys.first() {
            reserved.push(*first);
        }
    }
    let mut main = column![].spacing(3);
    for (index, line) in ROWS.iter().take(6).enumerate() {
        let line = match index {
            0 => &line[..13],
            4 => &line[..12],
            5 => &line[..8],
            _ => *line,
        };
        main = main.push(key_row(line, disabled, pattern.keys.len(), &reserved));
    }
    let mut navigation = column![].spacing(3);
    for line in NAV {
        navigation = navigation.push(key_row(line, disabled, pattern.keys.len(), &reserved));
    }
    let mut numpad = column![].spacing(3);
    for line in NUMPAD {
        numpad = numpad.push(key_row(line, disabled, pattern.keys.len(), &reserved));
    }
    let rows = row![
        main.width(Length::FillPortion(15)),
        navigation.width(Length::FillPortion(3)),
        numpad.width(Length::FillPortion(4))
    ]
    .spacing(7);
    let add = button("+ Add pattern").style(ui::control).padding(8);
    let clear = button("Clear pattern").style(ui::control).padding(8);
    let sequence = if pattern.keys.is_empty() {
        "No keys selected".into()
    } else {
        pattern
            .keys
            .iter()
            .map(|k| super::key_name(u16::from(*k)))
            .collect::<Vec<_>>()
            .join(" + ")
    };
    let mut steps = column![].spacing(5);
    for (index, (code, step)) in pattern.keys.iter().zip(&pattern.steps).enumerate() {
        steps = steps.push(
            row![
                text(format!(
                    "{}. {}",
                    index + 1,
                    super::key_name(u16::from(*code))
                ))
                .size(11)
                .width(Length::Fill),
                text_input("Delay ms", &step.delay).style(crate::ui::input)
                    .on_input(move |v| ParentMessage::Keyboard(Message::StepDelay(index, v)))
                    .padding(6)
                    .width(100),
                text_input("Hold ms", &step.hold).style(crate::ui::input)
                    .on_input(move |v| ParentMessage::Keyboard(Message::StepHold(index, v)))
                    .padding(6)
                    .width(100)
            ]
            .spacing(6),
        );
    }
    let timing: Element<'_, ParentMessage> = if pattern.hold_first && !pattern.keys.is_empty() {
        column![
            text("Per-key delay / hold (ms)").size(11),
            scrollable(steps).height(82)
        ]
        .spacing(5)
        .into()
    } else {
        iced::widget::Space::new().height(0).into()
    };
    container(
        column![
            row![
                text("Create keyboard patterns").size(17),
                iced::widget::Space::new().width(Length::Fill),
                if disabled {
                    add
                } else {
                    add.on_press(ParentMessage::Keyboard(Message::Add))
                }
            ]
            .spacing(8),
            text("Each pattern has its own shortcut. Repeated keys are preserved.").size(12),
            scrollable(list).height(90),
            text_input("Pattern name", &pattern.name).style(crate::ui::input)
                .on_input(|v| ParentMessage::Keyboard(Message::Name(v)))
                .padding(8),
            row![
                button("Choose icon")
                    .style(ui::control)
                    .padding(8)
                    .on_press_maybe(
                        (!disabled).then_some(ParentMessage::ChoosePatternIcon(pattern.id))
                    ),
                button("Remove icon")
                    .style(ui::control)
                    .padding(8)
                    .on_press_maybe(
                        (!disabled && pattern.icon.is_some())
                            .then_some(ParentMessage::ClearPatternIcon(pattern.id))
                    )
            ]
            .spacing(8),
            shortcut_view(parent, Slot::Pattern(pattern.id), "Run this pattern"),
            row![
                column![
                    text("Delay before pattern (ms)").size(11),
                    text_input("0", &pattern.delay).style(crate::ui::input)
                        .on_input(|v| ParentMessage::Keyboard(Message::Delay(v)))
                        .padding(8)
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    text("Hold duration (ms)").size(11),
                    text_input("100", &pattern.hold).style(crate::ui::input)
                        .on_input(|v| ParentMessage::Keyboard(Message::Hold(v)))
                        .padding(8)
                ]
                .spacing(4)
                .width(Length::Fill)
            ]
            .spacing(8),
            checkbox(pattern.hold_first)
                .label("Hold first key while playing the remaining keys in sequence")
                .on_toggle(|v| ParentMessage::Keyboard(Message::HoldFirst(v))),
            timing,
            text(sequence).size(11),
            if disabled {
                clear
            } else {
                clear.on_press(ParentMessage::Keyboard(Message::ClearKeys))
            },
            rows,
            row![
                column![
                    text("Repeat (1–100)").size(11),
                    text_input("1", &state.repeats).style(crate::ui::input)
                        .on_input(|v| ParentMessage::Keyboard(Message::Repeats(v)))
                        .padding(8)
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    text("Delay between repeats (ms)").size(11),
                    text_input("1000", &state.repeat_delay).style(crate::ui::input)
                        .on_input(|v| ParentMessage::Keyboard(Message::RepeatDelay(v)))
                        .padding(8)
                ]
                .spacing(4)
                .width(Length::Fill)
            ]
            .spacing(8),
            row![
                button("Save Keyboard JSON")
                    .style(ui::control)
                    .padding(8)
                    .on_press_maybe((!disabled).then_some(ParentMessage::KeyboardFile(true))),
                button("Load Keyboard JSON")
                    .style(ui::control)
                    .padding(8)
                    .on_press_maybe(
                        (!disabled && !parent.enabled)
                            .then_some(ParentMessage::KeyboardFile(false))
                    )
            ]
            .spacing(8),
            text(pattern.compiled().err().unwrap_or_default()).size(11),
            text(
                "Save JSON to keep patterns between sessions. Stop shortcuts before loading JSON."
            )
            .size(11)
        ]
        .spacing(9),
    )
    .padding(14)
    .style(ui::icon_box)
    .into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_keys_are_retained_and_compiled() {
        let mut p = Pattern::new(0);
        p.keys = vec![162, 65, 65];
        assert_eq!(p.compiled().unwrap().keys, vec![162, 65, 65]);
        p.hold_first = true;
        assert!(p.compiled().is_ok());
        p.keys.push(162);
        assert!(p.compiled().is_err());
    }
    #[test]
    fn saved_patterns_round_trip_steps_and_names() {
        let mut state = State::default();
        let bindings = [None; super::super::MAX_BINDINGS];
        state
            .update(Message::Name("Sample".into()), &bindings)
            .unwrap();
        state.update(Message::AddKey(162), &bindings).unwrap();
        state.update(Message::AddKey(65), &bindings).unwrap();
        state.update(Message::AddKey(65), &bindings).unwrap();
        state.update(Message::HoldFirst(true), &bindings).unwrap();
        state
            .update(Message::StepDelay(1, "35".into()), &bindings)
            .unwrap();
        let saved = state.saved(&bindings).unwrap();
        let mut restored = State::default();
        restored.load(saved);
        let pattern = restored.current();
        assert_eq!(pattern.name, "Sample");
        assert_eq!(pattern.keys, vec![162, 65, 65]);
        assert_eq!(pattern.steps[1].delay, "35");
        assert!(pattern.hold_first);
    }
    #[test]
    fn ansi_layout_has_104_physical_positions() {
        let main: usize = ROWS
            .iter()
            .take(6)
            .enumerate()
            .map(|(i, row)| match i {
                0 => 13,
                4 => 12,
                5 => 8,
                _ => row.len(),
            })
            .sum();
        let extra = NAV
            .iter()
            .chain(NUMPAD.iter())
            .flat_map(|row| row.iter())
            .filter(|(_, code)| *code != 0)
            .count();
        assert_eq!(main + extra, 104);
    }
}
