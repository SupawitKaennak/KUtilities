use iced::{
    Background, Border, Color, Theme,
    widget::{button, container, svg},
};

pub fn dark(theme: &Theme) -> bool {
    matches!(theme, Theme::Dark)
}
pub fn background(theme: &Theme) -> Color {
    if dark(theme) {
        Color::from_rgb8(11, 11, 11)
    } else {
        Color::from_rgb8(245, 245, 245)
    }
}
pub fn foreground(theme: &Theme) -> Color {
    if dark(theme) {
        Color::from_rgb8(237, 237, 237)
    } else {
        Color::from_rgb8(34, 34, 34)
    }
}
pub fn muted(theme: &Theme) -> Color {
    if dark(theme) {
        Color::from_rgb8(138, 138, 138)
    } else {
        Color::from_rgb8(102, 102, 102)
    }
}
pub fn application(app: &crate::app::App, theme: &Theme) -> iced::theme::Style {
    let mut base = background(theme);
    if app.force_full_redraw() {
        // The difference is below one display color step but invalidates the
        // software renderer's damage cache after the Win32 shape changes.
        base.r = (base.r + 0.000_001).min(1.0);
    }
    iced::theme::Style {
        background_color: base,
        text_color: foreground(theme),
    }
}
pub fn modal_backdrop(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.68))),
        ..Default::default()
    }
}
pub fn panel(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(if dark(theme) {
            Color::from_rgb8(26, 26, 26)
        } else {
            Color::WHITE
        })),
        border: Border {
            color: if dark(theme) {
                Color::from_rgb8(58, 58, 58)
            } else {
                Color::from_rgb8(221, 221, 221)
            },
            width: 1.0,
            radius: 18.0.into(),
        },
        ..Default::default()
    }
}
pub fn icon_box(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(if dark(theme) {
            Color::from_rgb8(34, 34, 34)
        } else {
            Color::from_rgb8(239, 239, 239)
        })),
        border: Border {
            color: if dark(theme) {
                Color::from_rgb8(55, 55, 55)
            } else {
                Color::from_rgb8(221, 221, 221)
            },
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}
pub fn warning(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(if dark(theme) {
            Color::from_rgb8(64, 48, 23)
        } else {
            Color::from_rgb8(255, 243, 204)
        })),
        border: Border {
            color: Color::from_rgb8(169, 125, 49),
            width: 1.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    }
}
pub fn card(theme: &Theme, status: button::Status) -> button::Style {
    let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let color = if dark(theme) {
        if hover {
            Color::from_rgb8(29, 29, 29)
        } else {
            Color::from_rgb8(23, 23, 23)
        }
    } else if hover {
        Color::from_rgb8(244, 244, 244)
    } else {
        Color::WHITE
    };
    button::Style {
        background: Some(Background::Color(color)),
        text_color: foreground(theme),
        border: Border {
            color: if dark(theme) {
                if hover {
                    Color::from_rgb8(88, 88, 88)
                } else {
                    Color::from_rgb8(48, 48, 48)
                }
            } else {
                Color::from_rgb8(221, 221, 221)
            },
            width: 1.0,
            radius: 13.0.into(),
        },
        ..Default::default()
    }
}
pub fn control(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = card(theme, status);
    style.background = Some(Background::Color(if dark(theme) {
        Color::from_rgb8(34, 34, 34)
    } else {
        Color::from_rgb8(239, 239, 239)
    }));
    if matches!(status, button::Status::Disabled) {
        style.text_color = muted(theme);
    }
    style.border.radius = 9.0.into();
    style
}
pub fn select(
    theme: &Theme,
    status: iced::widget::pick_list::Status,
) -> iced::widget::pick_list::Style {
    let mut style = iced::widget::pick_list::default(theme, status);
    style.background = if dark(theme) {
        Color::from_rgb8(16, 16, 16)
    } else {
        Color::WHITE
    }
    .into();
    style.text_color = foreground(theme);
    style.placeholder_color = muted(theme);
    style.handle_color = foreground(theme);
    style.border.radius = 8.0.into();
    style.border.color = if matches!(status, iced::widget::pick_list::Status::Active) {
        if dark(theme) {
            Color::from_rgb8(58, 58, 58)
        } else {
            Color::from_rgb8(207, 207, 207)
        }
    } else {
        muted(theme)
    };
    style
}
pub fn select_menu(theme: &Theme) -> iced::widget::overlay::menu::Style {
    let mut style = iced::widget::overlay::menu::default(theme);
    style.background = if dark(theme) {
        Color::from_rgb8(28, 28, 28)
    } else {
        Color::WHITE
    }
    .into();
    style.text_color = foreground(theme);
    style.selected_text_color = foreground(theme);
    style.selected_background = if dark(theme) {
        Color::from_rgb8(67, 67, 67)
    } else {
        Color::from_rgb8(225, 225, 225)
    }
    .into();
    style.border.radius = 8.0.into();
    style.border.color = if dark(theme) {
        Color::from_rgb8(68, 68, 68)
    } else {
        Color::from_rgb8(200, 200, 200)
    };
    style
}
pub fn input(
    theme: &Theme,
    status: iced::widget::text_input::Status,
) -> iced::widget::text_input::Style {
    let mut style = iced::widget::text_input::default(theme, status);
    style.background = if dark(theme) {
        Color::from_rgb8(16, 16, 16)
    } else {
        Color::WHITE
    }
    .into();
    style.value = if matches!(status, iced::widget::text_input::Status::Disabled) {
        muted(theme)
    } else {
        foreground(theme)
    };
    style.placeholder = muted(theme);
    style.icon = muted(theme);
    style.selection = if dark(theme) {
        Color::from_rgb8(82, 82, 82)
    } else {
        Color::from_rgb8(200, 200, 200)
    };
    style.border.radius = 8.0.into();
    style.border.color = if matches!(
        status,
        iced::widget::text_input::Status::Active | iced::widget::text_input::Status::Disabled
    ) {
        if dark(theme) {
            Color::from_rgb8(58, 58, 58)
        } else {
            Color::from_rgb8(207, 207, 207)
        }
    } else {
        muted(theme)
    };
    style
}
pub fn editor(
    theme: &Theme,
    status: iced::widget::text_editor::Status,
) -> iced::widget::text_editor::Style {
    let mut style = iced::widget::text_editor::default(theme, status);
    style.background = if dark(theme) {
        Color::from_rgb8(16, 16, 16)
    } else {
        Color::WHITE
    }
    .into();
    style.value = foreground(theme);
    style.placeholder = muted(theme);
    style.selection = if dark(theme) {
        Color::from_rgb8(82, 82, 82)
    } else {
        Color::from_rgb8(200, 200, 200)
    };
    style.border.radius = 8.0.into();
    style.border.color = if matches!(
        status,
        iced::widget::text_editor::Status::Active | iced::widget::text_editor::Status::Disabled
    ) {
        if dark(theme) {
            Color::from_rgb8(58, 58, 58)
        } else {
            Color::from_rgb8(207, 207, 207)
        }
    } else {
        muted(theme)
    };
    style
}
pub fn icon(bytes: &'static [u8]) -> svg::Svg<'static> {
    svg(svg::Handle::from_memory(bytes))
        .width(20)
        .height(20)
        .style(|theme: &Theme, _| svg::Style {
            color: Some(foreground(theme)),
        })
}
