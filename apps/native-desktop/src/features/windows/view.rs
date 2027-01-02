//! Window Manager view widgets, separate from layout persistence and actions.
use super::*;
use crate::ui;
use iced::{
    Element, Length,
    widget::{
        Space, button, canvas, checkbox, column, container, pick_list, row, scrollable, text,
        text_input,
    },
};

struct Preview(Layout);
impl canvas::Program<Message> for Preview {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        theme: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let color = if ui::dark(theme) {
            iced::Color::from_rgb8(79, 79, 79)
        } else {
            iced::Color::from_rgb8(190, 190, 190)
        };
        for z in zones(self.0) {
            let x = bounds.width * z.x as f32 / 10000.0;
            let y = bounds.height * z.y as f32 / 10000.0;
            let width = (bounds.width * z.width as f32 / 10000.0 - 3.0).max(1.0);
            let height = (bounds.height * z.height as f32 / 10000.0 - 3.0).max(1.0);
            frame.fill_rectangle(
                iced::Point::new(x + 1.5, y + 1.5),
                iced::Size::new(width, height),
                color,
            );
        }
        vec![frame.into_geometry()]
    }
}
fn preview(layout: Layout) -> Element<'static, Message> {
    container(canvas(Preview(layout)).width(Length::Fill).height(62))
        .width(Length::Fill)
        .padding(5)
        .style(ui::icon_box)
        .into()
}
fn template(layout: Layout, selected: bool) -> Element<'static, Message> {
    button(
        column![
            text(layout.to_string()).size(13),
            preview(layout),
            text(format!("{} zones", zones(layout).len())).size(11)
        ]
        .spacing(6),
    )
    .padding(10)
    .width(Length::Fill)
    .style(move |theme, status| {
        let mut style = ui::card(theme, status);
        if selected {
            style.border.width = 2.0;
            style.border.color = if ui::dark(theme) {
                iced::Color::from_rgb8(210, 210, 210)
            } else {
                iced::Color::from_rgb8(70, 70, 70)
            };
        }
        style
    })
    .on_press(Message::Layout(layout))
    .into()
}
fn custom_template(
    layout: &wm::layout_settings::Layout,
    selected: bool,
) -> Element<'static, Message> {
    let shape = Layout::Custom {
        rows: layout.rows as u8,
        columns: layout.columns as u8,
    };
    let id = layout.id.clone();
    button(
        column![
            text(layout.name.clone()).size(13),
            preview(shape),
            text(format!(
                "{} × {} · {} zones",
                layout.rows,
                layout.columns,
                layout.rows * layout.columns
            ))
            .size(11)
        ]
        .spacing(6),
    )
    .padding(10)
    .width(Length::Fill)
    .style(move |theme, status| {
        let mut style = ui::card(theme, status);
        if selected {
            style.border.width = 2.0;
            style.border.color = if ui::dark(theme) {
                iced::Color::from_rgb8(210, 210, 210)
            } else {
                iced::Color::from_rgb8(70, 70, 70)
            };
        }
        style
    })
    .on_press(Message::SelectCustom(id))
    .into()
}
pub fn view(state: &State) -> Element<'_, Message> {
    let mut windows = column![].spacing(6);
    for w in &state.windows {
        let checked = state.selected.contains(&(w.handle, w.pid));
        let (handle, pid) = (w.handle, w.pid);
        let number = state
            .selected
            .iter()
            .position(|key| *key == (handle, pid))
            .map(|i| format!("{} · ", i + 1))
            .unwrap_or_default();
        windows = windows.push(
            row![
                checkbox(checked).on_toggle(move |v| Message::Select(handle, pid, v)),
                text(format!("{number}{} · PID {}", w.title, w.pid)).size(12)
            ]
            .spacing(8),
        );
    }
    let arrange = button("Organize selected windows")
        .style(ui::control)
        .padding(9);
    let arrange = if !state.busy
        && state.display.is_some()
        && !state.selected.is_empty()
        && state.selected.len() <= zones(state.layout).len()
    {
        arrange.on_press(Message::Arrange)
    } else {
        arrange
    };
    let undo = button("Undo last arrangement")
        .style(ui::control)
        .padding(9);
    let undo = if !state.busy && !state.undo.is_empty() {
        undo.on_press(Message::Undo)
    } else {
        undo
    };
    let zone_options: Vec<u8> = (1..=zones(state.layout).len() as u8).collect();
    let place_one = button("Place selected window in zone")
        .style(ui::control)
        .padding(9);
    let place_one = if !state.busy
        && state.display.is_some()
        && state.selected.len() == 1
        && zone_options.contains(&state.zone)
    {
        place_one.on_press(Message::PlaceZone)
    } else {
        place_one
    };
    let zone_selected = zone_options.contains(&state.zone).then_some(state.zone);
    let save_workspace = button("Save workspace").style(ui::control).padding(9);
    let save_workspace = if !state.busy {
        save_workspace.on_press(Message::SaveWorkspace)
    } else {
        save_workspace
    };
    let restore_workspace = button("Restore workspace").style(ui::control).padding(9);
    let restore_workspace = if !state.busy && !state.workspace.is_empty() {
        restore_workspace.on_press(Message::RestoreWorkspace)
    } else {
        restore_workspace
    };
    let mut templates = column![].spacing(8);
    for layouts in Layout::ALL.chunks(3) {
        let mut line = row![].spacing(8);
        for &layout in layouts {
            line = line.push(template(layout, state.layout == layout));
        }
        for _ in layouts.len()..3 {
            line = line.push(Space::new().width(Length::Fill));
        }
        templates = templates.push(line);
    }
    let mut custom = column![].spacing(8);
    if let Some(settings) = &state.settings {
        for chunk in settings.settings.custom.chunks(3) {
            let mut line = row![].spacing(8);
            for layout in chunk {
                line = line.push(custom_template(
                    layout,
                    state.custom_selected.as_deref() == Some(&layout.id),
                ));
            }
            for _ in chunk.len()..3 {
                line = line.push(Space::new().width(Length::Fill));
            }
            custom = custom.push(line);
        }
        if settings.settings.custom.is_empty() {
            custom = custom.push(text("No custom layouts yet").size(12));
        }
    } else {
        custom = custom.push(text("Refresh to load custom layouts").size(12));
    }
    let available = !state.busy && state.settings.is_some() && state.display.is_some();
    let create = button("Create layout").style(ui::control).padding(9);
    let create = if available {
        create.on_press(Message::CreateCustom)
    } else {
        create
    };
    let update = button("Save changes").style(ui::control).padding(9);
    let update = if available && state.custom_selected.is_some() {
        update.on_press(Message::UpdateCustom)
    } else {
        update
    };
    let delete = button("Delete layout").style(ui::control).padding(9);
    let delete = if available && state.custom_selected.is_some() && !state.delete_pending {
        delete.on_press(Message::AskDeleteCustom)
    } else {
        delete
    };
    let save_selection = button("Save layout for display")
        .style(ui::control)
        .padding(9);
    let save_selection = if available {
        save_selection.on_press(Message::SaveSelection)
    } else {
        save_selection
    };
    let mut gap_options = Gap::ALL.to_vec();
    if !gap_options.contains(&state.gap) {
        gap_options.push(state.gap);
        gap_options.sort_by_key(|gap| gap.pixels());
    }
    let mut custom_actions = column![
        text("Draft preview").size(11),
        preview(Layout::Custom {
            rows: state.custom_rows,
            columns: state.custom_columns
        }),
        row![
            text_input("Layout name (up to 40 characters)", &state.custom_name)
                .on_input(Message::CustomName)
                .padding(9)
                .width(Length::Fill),
            text("Rows").size(12),
            pick_list(
                [1u8, 2, 3, 4, 5, 6].as_slice(),
                Some(state.custom_rows),
                Message::CustomRows
            )
            .style(crate::ui::select)
            .menu_style(crate::ui::select_menu)
            .padding(8),
            text("Columns").size(12),
            pick_list(
                [1u8, 2, 3, 4, 5, 6].as_slice(),
                Some(state.custom_columns),
                Message::CustomColumns
            )
            .style(crate::ui::select)
            .menu_style(crate::ui::select_menu)
            .padding(8)
        ]
        .spacing(8),
        row![create, update, delete].spacing(8),
    ]
    .spacing(8);
    if state.delete_pending {
        custom_actions = custom_actions.push(
            row![
                text("Delete this saved layout for all displays?").size(12),
                button("Confirm delete")
                    .style(ui::control)
                    .padding(8)
                    .on_press(Message::ConfirmDeleteCustom),
                button("Cancel")
                    .style(ui::control)
                    .padding(8)
                    .on_press(Message::CancelDeleteCustom)
            ]
            .spacing(8),
        );
    }
    column![
        row![
            column![
                text("Display").size(15),
                text("Choose where to arrange windows").size(11)
            ]
            .spacing(4),
            Space::new().width(Length::Fill),
            button("Refresh")
                .style(ui::control)
                .padding(8)
                .on_press(Message::Refresh)
        ]
        .spacing(8),
        pick_list(
            state.displays.as_slice(),
            state.display.clone(),
            Message::Display
        )
        .style(crate::ui::select)
        .menu_style(crate::ui::select_menu)
        .placeholder("Select display")
        .padding(8)
        .width(Length::Fill),
        text("Templates").size(15),
        text("Choose a layout · scroll to see all templates").size(11),
        scrollable(templates).height(Length::Fixed(260.0)),
        text(format!("Current layout: {}", state.layout)).size(12),
        preview(state.layout),
        text("Custom layouts").size(15),
        text("Select a layout to edit it, or enter a name and dimensions to create one.").size(11),
        scrollable(custom).height(Length::Fixed(180.0)),
        custom_actions,
        row![
            text("Space between zones").size(12),
            Space::new().width(Length::Fill),
            pick_list(gap_options, Some(state.gap), Message::Gap)
                .style(crate::ui::select)
                .menu_style(crate::ui::select_menu)
                .padding(6)
        ]
        .spacing(8),
        save_selection,
        text(format!(
            "Select windows in placement order · {} zones · {} selected",
            zones(state.layout).len(),
            state.selected.len()
        ))
        .size(12),
        container(scrollable(windows).height(190))
            .padding(10)
            .width(Length::Fill)
            .style(ui::icon_box),
        row![
            text("Zone").size(12),
            pick_list(zone_options, zone_selected, Message::Zone)
                .style(crate::ui::select)
                .menu_style(crate::ui::select_menu)
                .padding(8),
            place_one
        ]
        .spacing(8),
        row![arrange, undo].spacing(8),
        text("Window workspace").size(15),
        text(format!(
            "Save current window positions · {} saved",
            state.workspace.len()
        ))
        .size(11),
        row![save_workspace, restore_workspace].spacing(8),
        text("Only visible windows with the same title and process can be restored.").size(11),
        text(&state.status).size(12)
    ]
    .spacing(10)
    .into()
}
