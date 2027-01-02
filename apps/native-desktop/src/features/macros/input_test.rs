//! Focused-window keyboard and mouse tester; no input is stored or sent.
use super::{Message, keyboard};
use crate::ui;
use iced::{
    Color, Element, Length,
    widget::{column, container, row, scrollable, text},
};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct State {
    keys: BTreeSet<String>,
    mouse: BTreeSet<String>,
    last: String,
}
impl State {
    pub fn clear(&mut self) {
        self.keys.clear();
        self.mouse.clear();
        self.last.clear();
    }
    pub fn event(&mut self, event: iced::Event) {
        use iced::{
            keyboard::Event as K,
            mouse::{Event as M, ScrollDelta},
            window::Event as W,
        };
        match event {
            iced::Event::Keyboard(K::KeyPressed { physical_key, .. }) => {
                let key = format!("{physical_key:?}");
                self.keys.insert(key.clone());
                self.last = key;
            }
            iced::Event::Keyboard(K::KeyReleased { physical_key, .. }) => {
                self.keys.remove(&format!("{physical_key:?}"));
            }
            iced::Event::Mouse(M::ButtonPressed(button)) => {
                let name = format!("{button:?}");
                self.mouse.insert(name.clone());
                self.last = format!("Mouse {name}");
            }
            iced::Event::Mouse(M::ButtonReleased(button)) => {
                self.mouse.remove(&format!("{button:?}"));
            }
            iced::Event::Mouse(M::WheelScrolled { delta }) => {
                let y = match delta {
                    ScrollDelta::Lines { y, .. } | ScrollDelta::Pixels { y, .. } => y,
                };
                if y != 0.0 {
                    self.last = if y > 0.0 { "Wheel up" } else { "Wheel down" }.into();
                }
            }
            iced::Event::Window(W::Unfocused) => self.clear(),
            _ => {}
        }
    }
}
fn physical(code: u8, numpad: bool) -> String {
    if numpad && code == 13 {
        return "NumpadEnter".into();
    }
    match code {
        65..=90 => format!("Key{}", char::from(code)),
        48..=57 => format!("Digit{}", char::from(code)),
        112..=123 => format!("F{}", code - 111),
        96..=105 => format!("Numpad{}", code - 96),
        8 => "Backspace".into(),
        9 => "Tab".into(),
        13 => "Enter".into(),
        19 => "Pause".into(),
        20 => "CapsLock".into(),
        27 => "Escape".into(),
        32 => "Space".into(),
        33 => "PageUp".into(),
        34 => "PageDown".into(),
        35 => "End".into(),
        36 => "Home".into(),
        37 => "ArrowLeft".into(),
        38 => "ArrowUp".into(),
        39 => "ArrowRight".into(),
        40 => "ArrowDown".into(),
        44 => "PrintScreen".into(),
        45 => "Insert".into(),
        46 => "Delete".into(),
        91 => "SuperLeft".into(),
        92 => "SuperRight".into(),
        93 => "ContextMenu".into(),
        106 => "NumpadMultiply".into(),
        107 => "NumpadAdd".into(),
        109 => "NumpadSubtract".into(),
        110 => "NumpadDecimal".into(),
        111 => "NumpadDivide".into(),
        144 => "NumLock".into(),
        145 => "ScrollLock".into(),
        160 => "ShiftLeft".into(),
        161 => "ShiftRight".into(),
        162 => "ControlLeft".into(),
        163 => "ControlRight".into(),
        164 => "AltLeft".into(),
        165 => "AltRight".into(),
        186 => "Semicolon".into(),
        187 => "Equal".into(),
        188 => "Comma".into(),
        189 => "Minus".into(),
        190 => "Period".into(),
        191 => "Slash".into(),
        192 => "Backquote".into(),
        219 => "BracketLeft".into(),
        220 => "Backslash".into(),
        221 => "BracketRight".into(),
        222 => "Quote".into(),
        _ => String::new(),
    }
}
fn key_row(
    line: &'static [(&'static str, u8)],
    pressed: &BTreeSet<String>,
    numpad: bool,
) -> iced::widget::Row<'static, Message> {
    let mut out = row![].spacing(3);
    for &(label, code) in line {
        if code == 0 {
            out = out.push(iced::widget::Space::new().width(Length::Fill));
            continue;
        }
        let name = format!("Code({})", physical(code, numpad));
        let active = pressed.contains(&name);
        out = out.push(
            container(text(label).size(9))
                .padding(5)
                .width(Length::Fill)
                .center_x(Length::Fill)
                .style(move |theme| {
                    let mut style = ui::icon_box(theme);
                    if active {
                        style.background = Some(Color::from_rgb8(59, 130, 196).into());
                    }
                    style
                }),
        );
    }
    out
}
pub(super) fn view(state: &State) -> Element<'_, Message> {
    let mut main = column![].spacing(3);
    for (index, line) in keyboard::ROWS.iter().take(6).enumerate() {
        let line = match index {
            0 => &line[..13],
            4 => &line[..12],
            5 => &line[..8],
            _ => *line,
        };
        main = main.push(key_row(line, &state.keys, false));
    }
    let mut nav = column![].spacing(3);
    for line in keyboard::NAV {
        nav = nav.push(key_row(line, &state.keys, false));
    }
    let mut num = column![].spacing(3);
    for line in keyboard::NUMPAD {
        num = num.push(key_row(line, &state.keys, true));
    }
    let mouse_button = |label: &'static str, name: &'static str, width: f32, height: f32| {
        let active = state.mouse.contains(name);
        container(text(label).size(11))
            .center_x(width)
            .center_y(height)
            .style(move |theme| {
                let mut style = ui::icon_box(theme);
                style.border.radius = 28.0.into();
                if active {
                    style.background = Some(Color::from_rgb8(59, 130, 196).into());
                }
                style
            })
    };
    let mouse_body = container(
        column![
            row![
                mouse_button("Left", "Left", 68.0, 76.0),
                mouse_button("●", "Middle", 26.0, 50.0),
                mouse_button("Right", "Right", 68.0, 76.0)
            ]
            .spacing(3),
            iced::widget::Space::new().height(52),
            text("MOUSE").size(10)
        ]
        .align_x(iced::Alignment::Center)
        .spacing(3),
    )
    .padding(8)
    .style(|theme| {
        let mut style = ui::panel(theme);
        style.border.radius = 75.0.into();
        style
    });
    let mouse = row![
        column![
            mouse_button("X1", "Back", 42.0, 38.0),
            mouse_button("X2", "Forward", 42.0, 38.0)
        ]
        .spacing(4),
        mouse_body
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    scrollable(column![
        text("Keyboard & mouse input test").size(18),
        text("Shortcuts are paused while testing. Inputs are shown only while this window is focused.").size(12),
        row![main.width(Length::FillPortion(15)),nav.width(Length::FillPortion(3)),num.width(Length::FillPortion(4))].spacing(7),
        mouse,
        text(format!("Last input: {}",if state.last.is_empty(){"—"}else{&state.last})).size(12),
        iced::widget::button("Close input tester").style(ui::control).padding(10).on_press(Message::TesterEnd)
    ].spacing(14)).height(Length::Fill).into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_numpad_enter_and_modifiers() {
        assert_eq!(physical(13, true), "NumpadEnter");
        assert_eq!(physical(13, false), "Enter");
        assert_eq!(physical(162, false), "ControlLeft");
        assert_eq!(physical(96, true), "Numpad0");
        assert_eq!(
            format!(
                "{:?}",
                iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::KeyA)
            ),
            format!("Code({})", physical(65, false))
        );
    }
    #[test]
    fn tracks_mouse_buttons_and_clears_on_lost_focus() {
        let mut state = State::default();
        state.event(iced::Event::Mouse(iced::mouse::Event::ButtonPressed(
            iced::mouse::Button::Back,
        )));
        assert!(state.mouse.contains("Back"));
        state.event(iced::Event::Window(iced::window::Event::Unfocused));
        assert!(state.mouse.is_empty());
    }
}
