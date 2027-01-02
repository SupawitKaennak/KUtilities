//! Geometry and Windows window-region support for the native popup wheel.
//! The ordinary application window remains opaque and is never reshaped.
use crate::{
    app::{TOOLS, Tool},
    features::{macros, network, storage},
    ui,
};
use iced::{
    Element, Length, Theme,
    widget::{Space, Stack, button, canvas, container, mouse_area, pin, text},
};
use std::f32::consts::TAU;

#[cfg(windows)]
pub(crate) mod alpha;

pub const COMPACT: f32 = 104.0;
pub const EXPANDED: f32 = 560.0;
pub const INNER_RADIUS: f32 = 165.0;
pub const OUTER_RADIUS: f32 = 245.0;
pub const NODE_RADIUS: f32 = 22.0;
pub const CENTER_RADIUS: f32 = 29.0;
pub const CONTROL_RADIUS: f32 = 15.0;
pub const TOOL_COUNT: usize = 13;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Files,
    Macro,
    Network,
    Ocr,
}
impl Group {
    pub fn tool(self) -> Tool {
        match self {
            Self::Files => Tool::Files,
            Self::Macro => Tool::Macro,
            Self::Network => Tool::Network,
            Self::Ocr => Tool::Ocr,
        }
    }
    pub fn child_count(self) -> usize {
        match self {
            Self::Files | Self::Macro => 3,
            Self::Network | Self::Ocr => 2,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Storage(storage::Tab),
    Macro(macros::Section),
    Network(network::Tab),
    OcrImage,
    OcrOverlay,
}
impl Section {
    pub fn tool(self) -> Tool {
        match self {
            Self::Storage(_) => Tool::Files,
            Self::Macro(_) => Tool::Macro,
            Self::Network(_) => Tool::Network,
            Self::OcrImage | Self::OcrOverlay => Tool::Ocr,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Enter,
    Opened(iced::window::Id),
    Prepared(iced::window::Id, Result<(), String>),
    MainHidden(iced::window::Id, Result<bool, String>),
    ToolHidden(
        iced::window::Id,
        Tool,
        Option<Section>,
        Result<Placement, String>,
    ),
    PopupOpened(iced::window::Id, Placement, f32),
    PopupReady(iced::window::Id, Result<(), String>),
    PopupClosed(iced::window::Id),
    WheelShown(iced::window::Id, Result<(), String>),
    Toggle,
    ResizeDone(iced::window::Id, bool, Result<Anchor, String>),
    Tick,
    RefreshShape,
    ShapeDone(iced::window::Id, Result<(), String>),
    Group(Group),
    Hover(Option<&'static str>),
    OpenTool(Tool, Option<Section>),
    StartOcrOverlay,
    Stop(Stop),
    Back,
    Drag,
    CenterDown,
    CenterMove(iced::Point),
    CenterUp,
    CenterCancel,
    Pin,
    Home,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Assistant,
    Launcher,
    Clipboard,
    OcrDownload,
    OcrCapture,
    OcrOverlay,
    OcrInpaint,
    OcrInstall,
    Macro,
    Converter,
    ConverterInstall,
    Process,
    DiskScan,
    TempCleanup,
    WindowsCleanup,
    Recovery,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marker {
    pub tool: Tool,
    pub child: Option<usize>,
    pub standby: bool,
    pub stop: Option<Stop>,
}
fn marker_position(marker: Marker, progress: f32) -> Option<Point> {
    let index = TOOLS.iter().position(|tool| *tool == marker.tool)?;
    Some(if let Some(child) = marker.child {
        let count = if marker.tool == Tool::Network { 2 } else { 3 };
        child_position(index, child, count)
    } else {
        tool_position(index, progress)
    })
}

#[derive(Default)]
pub struct State {
    pub id: Option<iced::window::Id>,
    pub popup: Option<iced::window::Id>,
    pub active: bool,
    pub pending_open: bool,
    pub opening_tool: bool,
    pub expanded: bool,
    pub resizing: bool,
    pub animating: bool,
    pub opening: bool,
    pub shape_pending: bool,
    pub shape_dirty: bool,
    pub progress: f32,
    pub anchor: Option<Anchor>,
    pub selected_group: Option<Group>,
    pub popup_section: Option<Section>,
    pub pinned: bool,
    pub hovered: Option<&'static str>,
    pub shaped_markers: Vec<Marker>,
    pub redraw_epoch: bool,
    pub center_pressed: bool,
    pub center_cursor: Option<iced::Point>,
    pub center_origin: Option<iced::Point>,
    pub main_maximized: bool,
}
impl State {
    pub fn group(&self) -> Option<(usize, usize)> {
        self.selected_group.map(|group| {
            (
                TOOLS.iter().position(|tool| *tool == group.tool()).unwrap(),
                group.child_count(),
            )
        })
    }
}

fn circle_style(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = ui::card(theme, status);
    style.border.radius = 100.0.into();
    style.border.color = if ui::dark(theme) {
        iced::Color::from_rgb8(96, 96, 96)
    } else {
        iced::Color::from_rgb8(170, 170, 170)
    };
    style.border.width = 1.0;
    style
}
fn logo() -> Element<'static, Message> {
    ui::icon(include_bytes!("ui/icons/box.svg"))
        .width(24)
        .height(24)
        .into()
}
struct Guides {
    progress: f32,
    group: bool,
}
impl canvas::Program<Message> for Guides {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        theme: &Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let color = if ui::dark(theme) {
            iced::Color::from_rgb8(85, 85, 85)
        } else {
            iced::Color::from_rgb8(150, 150, 150)
        };
        for i in 0..80 {
            let p = point(
                center(true),
                TAU * i as f32 / 80.0,
                INNER_RADIUS * self.progress,
            );
            frame.fill(
                &canvas::Path::circle(iced::Point::new(p.x, p.y), 1.15),
                color,
            );
            if self.group && self.progress > 0.98 {
                let p = point(center(true), TAU * i as f32 / 80.0, OUTER_RADIUS);
                frame.fill(
                    &canvas::Path::circle(iced::Point::new(p.x, p.y), 1.0),
                    color,
                );
            }
        }
        vec![frame.into_geometry()]
    }
}
fn node<'a>(
    p: Point,
    radius: f32,
    content: impl Into<Element<'a, Message>>,
    action: Message,
    label: &'static str,
) -> Element<'a, Message> {
    let size = radius * 2.0;
    let button = button(
        container(content)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(size)
    .height(size)
    .padding(0)
    .style(circle_style)
    .on_press(action);
    pin(mouse_area(button)
        .on_enter(Message::Hover(Some(label)))
        .on_exit(Message::Hover(None)))
    .x(p.x - radius)
    .y(p.y - radius)
    .into()
}
pub fn view(state: &State, markers: Vec<Marker>) -> Element<'_, Message> {
    let edge = if state.expanded { EXPANDED } else { COMPACT };
    let mut stack = Stack::new()
        .width(edge)
        .height(edge)
        .push(mouse_area(Space::new().width(edge).height(edge)).on_press(Message::Drag));
    if state.expanded && state.progress > 0.01 {
        stack = stack.push(
            canvas(Guides {
                progress: state.progress,
                group: state.selected_group.is_some(),
            })
            .width(edge)
            .height(edge),
        );
        for (index, tool) in TOOLS.iter().copied().enumerate() {
            let action = match tool {
                Tool::Files => Message::Group(Group::Files),
                Tool::Macro => Message::Group(Group::Macro),
                Tool::Network => Message::Group(Group::Network),
                Tool::Ocr => Message::Group(Group::Ocr),
                _ => Message::OpenTool(tool, None),
            };
            stack = stack.push(node(
                tool_position(index, state.progress),
                NODE_RADIUS,
                ui::icon(tool.icon()),
                action,
                tool.title(),
            ));
        }
        if state.progress > 0.98 {
            let controls: [(&[u8], Message, &str); 3] = [
                (
                    include_bytes!("ui/icons/pin.svg"),
                    Message::Pin,
                    "Pin / unpin",
                ),
                (
                    include_bytes!("ui/icons/expand.svg"),
                    Message::Home,
                    "Return to main window",
                ),
                (
                    include_bytes!("ui/icons/power.svg"),
                    Message::Quit,
                    "Quit KUtilities",
                ),
            ];
            for (index, (icon, action, label)) in controls.into_iter().enumerate() {
                stack = stack.push(node(
                    control_position(index),
                    CONTROL_RADIUS,
                    ui::icon(icon).width(15).height(15),
                    action,
                    label,
                ));
            }
            if let Some((parent, count)) = state.group() {
                let children = match state.selected_group.unwrap() {
                    Group::Files => vec![
                        (
                            "▤",
                            "Disk Analyzer",
                            Section::Storage(storage::Tab::Analyzer),
                        ),
                        ("▧", "Disk Cleanup", Section::Storage(storage::Tab::Temp)),
                        (
                            "↶",
                            "File Recovery",
                            Section::Storage(storage::Tab::Recovery),
                        ),
                    ],
                    Group::Macro => vec![
                        (
                            "⌨",
                            "Keyboard Pattern",
                            Section::Macro(macros::Section::Keyboard),
                        ),
                        ("↖", "Mouse Pattern", Section::Macro(macros::Section::Mouse)),
                        (
                            "◉",
                            "Auto Clicker",
                            Section::Macro(macros::Section::Clicker),
                        ),
                    ],
                    Group::Network => vec![
                        (
                            "◉",
                            "Network diagnostics",
                            Section::Network(network::Tab::Diagnostics),
                        ),
                        (
                            "◇",
                            "Windows Firewall",
                            Section::Network(network::Tab::Firewall),
                        ),
                    ],
                    Group::Ocr => vec![
                        ("▧", "OCR & Translate", Section::OcrImage),
                        ("◉", "Translate screen", Section::OcrOverlay),
                    ],
                };
                for (index, (glyph, label, section)) in children.into_iter().enumerate() {
                    let graphic: Element<'_, Message> = match section {
                        Section::Storage(storage::Tab::Analyzer) => {
                            ui::icon(include_bytes!("ui/icons/hard-drive.svg")).into()
                        }
                        Section::Storage(storage::Tab::Temp) => {
                            ui::icon(include_bytes!("ui/icons/bin.svg")).into()
                        }
                        Section::Storage(storage::Tab::Recovery) => {
                            ui::icon(include_bytes!("ui/icons/restore.svg")).into()
                        }
                        Section::Macro(macros::Section::Keyboard) => {
                            ui::icon(include_bytes!("ui/icons/keyboard.svg")).into()
                        }
                        Section::Macro(macros::Section::Mouse) => {
                            ui::icon(include_bytes!("ui/icons/mouse-pointer.svg")).into()
                        }
                        Section::Macro(macros::Section::Clicker) => {
                            ui::icon(include_bytes!("ui/icons/mouse.svg")).into()
                        }
                        Section::Network(network::Tab::Diagnostics) => {
                            ui::icon(include_bytes!("ui/icons/wifi.svg")).into()
                        }
                        Section::Network(network::Tab::Firewall) => {
                            ui::icon(include_bytes!("ui/icons/shield.svg")).into()
                        }
                        Section::OcrImage => {
                            ui::icon(include_bytes!("ui/icons/languages.svg")).into()
                        }
                        Section::OcrOverlay => ui::icon(include_bytes!("ui/icons/scan.svg")).into(),
                        _ => text(glyph).size(19).into(),
                    };
                    stack = stack.push(node(
                        child_position(parent, index, count),
                        NODE_RADIUS,
                        graphic,
                        if section == Section::OcrOverlay {
                            Message::StartOcrOverlay
                        } else {
                            Message::OpenTool(section.tool(), Some(section))
                        },
                        label,
                    ));
                }
            }
            if let Some(label) = state.hovered {
                let c = center(true);
                stack = stack.push(
                    pin(container(text(label).size(12))
                        .center_x(230)
                        .center_y(27)
                        .style(ui::icon_box))
                    .x(c.x - 115.0)
                    .y(c.y + 81.0),
                );
            }
        }
    }
    // A click opens the wheel; moving more than five pixels while held begins
    // a native window drag, including when the wheel is pinned.
    let c = center(state.expanded);
    let center_button = container(container(logo()).center_x(50).center_y(50).style(|theme| {
        let mut style = circle_style(theme, button::Status::Active);
        style.background = None;
        container::Style {
            border: style.border,
            ..Default::default()
        }
    }))
    .center_x(CENTER_RADIUS * 2.0)
    .center_y(CENTER_RADIUS * 2.0)
    .style(|theme| {
        let button = circle_style(theme, button::Status::Active);
        container::Style {
            background: button.background,
            border: button.border,
            ..Default::default()
        }
    });
    stack = stack.push(
        pin(mouse_area(center_button)
            .interaction(iced::mouse::Interaction::Grab)
            .on_press(Message::CenterDown)
            .on_move(Message::CenterMove)
            .on_release(Message::CenterUp)
            .on_exit(Message::CenterCancel))
        .x(c.x - CENTER_RADIUS)
        .y(c.y - CENTER_RADIUS),
    );
    if state.expanded && state.progress > 0.98 {
        for marker in markers.iter().copied().filter(|marker| {
            marker.child.is_none()
                || state
                    .selected_group
                    .is_some_and(|group| group.tool() == marker.tool)
        }) {
            if let Some(p) = marker_position(marker, state.progress) {
                let dot = if marker.standby {
                    iced::Color::from_rgb8(84, 170, 235)
                } else {
                    iced::Color::from_rgb8(91, 204, 139)
                };
                stack = stack.push(
                    pin(container(Space::new().width(7).height(7)).style(move |_| {
                        container::Style {
                            background: Some(dot.into()),
                            border: iced::Border {
                                radius: 4.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }
                    }))
                    .x(p.x + 10.0)
                    .y(p.y - 17.0),
                );
                if let Some(stop) = marker.stop {
                    let location = Point {
                        x: p.x + 26.0,
                        y: p.y + 16.0,
                    };
                    let control = button(
                        container(text("■").size(7))
                            .center_x(Length::Fill)
                            .center_y(Length::Fill),
                    )
                    .width(16)
                    .height(16)
                    .padding(0)
                    .style(|theme, status| {
                        let mut style = circle_style(theme, status);
                        style.text_color = iced::Color::WHITE;
                        style.background = Some(iced::Color::from_rgb8(158, 57, 66).into());
                        style
                    })
                    .on_press(Message::Stop(stop));
                    stack = stack.push(
                        pin(mouse_area(control)
                            .on_enter(Message::Hover(Some("Stop this task")))
                            .on_exit(Message::Hover(None)))
                        .x(location.x - 8.0)
                        .y(location.y - 8.0),
                    );
                }
            }
        }
    } else if !state.expanded {
        if let Some(marker) = markers.iter().find(|marker| marker.child.is_none()) {
            let c = center(false);
            let dot = if marker.standby {
                iced::Color::from_rgb8(84, 170, 235)
            } else {
                iced::Color::from_rgb8(91, 204, 139)
            };
            stack = stack.push(
                pin(
                    container(Space::new().width(7).height(7)).style(move |_| container::Style {
                        background: Some(dot.into()),
                        border: iced::Border {
                            radius: 4.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                )
                .x(c.x + 13.0)
                .y(c.y - 19.0),
            );
        }
    }
    container(stack).width(edge).height(edge).into()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub center: Point,
    pub radius: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkArea {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub area: WorkArea,
    pub scale: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub compact: Position,
    pub expanded: Position,
}
pub fn popup_bounds(placement: Placement, logical_width: f32) -> Result<Bounds, String> {
    if !placement.scale.is_finite()
        || placement.scale <= 0.0
        || !logical_width.is_finite()
        || logical_width <= 0.0
    {
        return Err("Invalid popup dimensions".into());
    }
    let area = placement.area;
    let area_width = i64::from(area.right) - i64::from(area.left);
    let area_height = i64::from(area.bottom) - i64::from(area.top);
    if area_width <= 0 || area_height <= 0 {
        return Err("Invalid monitor work area".into());
    }
    let width = ((logical_width * placement.scale).round() as i64)
        .clamp(1, area_width.min(i64::from(i32::MAX)));
    let height =
        ((800.0 * placement.scale).round() as i64).clamp(1, area_height.min(i64::from(i32::MAX)));
    Ok(Bounds {
        x: (i64::from(area.left) + (area_width - width) / 2) as i32,
        y: (i64::from(area.top) + (area_height - height) / 2) as i32,
        width: width as i32,
        height: height as i32,
    })
}

pub fn expanded_origin(
    compact: Position,
    compact_size: i32,
    expanded_size: i32,
    area: WorkArea,
) -> Position {
    let calc = |old: i32, low: i32, high: i32| {
        let low = i64::from(low);
        let high = (i64::from(high) - i64::from(expanded_size)).max(low);
        (i64::from(old) + i64::from(compact_size) / 2 - i64::from(expanded_size) / 2)
            .clamp(low, high) as i32
    };
    Position {
        x: calc(compact.x, area.left, area.right),
        y: calc(compact.y, area.top, area.bottom),
    }
}
pub fn compact_origin(anchor: Anchor, current: Position) -> Position {
    let moved = |old: i32, initial: i32, now: i32| {
        (i64::from(old) + i64::from(now) - i64::from(initial))
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    };
    Position {
        x: moved(anchor.compact.x, anchor.expanded.x, current.x),
        y: moved(anchor.compact.y, anchor.expanded.y, current.y),
    }
}
pub fn center(expanded_window: bool) -> Point {
    let edge = if expanded_window { EXPANDED } else { COMPACT };
    Point {
        x: edge / 2.0,
        y: edge / 2.0,
    }
}
pub fn point(center: Point, angle: f32, radius: f32) -> Point {
    Point {
        x: center.x + angle.cos() * radius,
        y: center.y + angle.sin() * radius,
    }
}
pub fn tool_angle(index: usize) -> f32 {
    -TAU / 4.0 + TAU * index as f32 / TOOL_COUNT as f32
}
pub fn tool_position(index: usize, progress: f32) -> Point {
    point(
        center(true),
        tool_angle(index),
        INNER_RADIUS * progress.clamp(0.0, 1.0),
    )
}
pub fn child_position(parent_index: usize, index: usize, count: usize) -> Point {
    let offset = (index as f32 - (count.saturating_sub(1)) as f32 / 2.0) * (18.0_f32.to_radians());
    point(
        center(true),
        tool_angle(parent_index) + offset,
        OUTER_RADIUS,
    )
}
pub fn control_position(index: usize) -> Point {
    let c = center(true);
    Point {
        x: c.x + (index as f32 - 1.0) * 38.0,
        y: c.y + 58.0,
    }
}
pub fn circles(
    expanded_window: bool,
    progress: f32,
    group: Option<(usize, usize)>,
    markers: &[Marker],
) -> Vec<Circle> {
    let mut result = vec![Circle {
        center: center(expanded_window),
        radius: CENTER_RADIUS,
    }];
    if expanded_window {
        let progress = progress.clamp(0.0, 1.0);
        if progress > 0.01 {
            for i in 0..TOOL_COUNT {
                result.push(Circle {
                    center: tool_position(i, progress),
                    radius: NODE_RADIUS,
                });
            }
            for i in 0..80 {
                result.push(Circle {
                    center: point(center(true), TAU * i as f32 / 80.0, INNER_RADIUS * progress),
                    radius: 1.3,
                });
            }
            if progress > 0.98 {
                for i in 0..3 {
                    result.push(Circle {
                        center: control_position(i),
                        radius: CONTROL_RADIUS,
                    });
                }
                if let Some((parent, count)) = group {
                    for i in 0..count {
                        result.push(Circle {
                            center: child_position(parent, i, count),
                            radius: NODE_RADIUS,
                        });
                    }
                    for i in 0..80 {
                        result.push(Circle {
                            center: point(center(true), TAU * i as f32 / 80.0, OUTER_RADIUS),
                            radius: 1.1,
                        });
                    }
                }
                for marker in markers.iter().copied().filter(|marker| {
                    marker.stop.is_some()
                        && (marker.child.is_none()
                            || group
                                .is_some_and(|(index, _)| TOOLS.get(index) == Some(&marker.tool)))
                }) {
                    if let Some(p) = marker_position(marker, progress) {
                        result.push(Circle {
                            center: Point {
                                x: p.x + 26.0,
                                y: p.y + 16.0,
                            },
                            radius: 8.0,
                        });
                    }
                }
            }
        }
    }
    result
}

#[cfg(windows)]
pub mod platform {
    use super::*;
    use iced::window::raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::{
            CombineRgn, CreateEllipticRgn, CreateRectRgn, DeleteObject, GetMonitorInfoW,
            MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, RGN_OR, SetWindowRgn,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                GetWindowRect, SWP_NOACTIVATE, SWP_NOREDRAW, SWP_NOZORDER, SetWindowPos,
            },
        },
    };
    fn hwnd(window: &dyn iced::window::Window) -> Result<HWND, String> {
        let handle = window.window_handle().map_err(|e| e.to_string())?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err("Not a Windows window".into());
        };
        Ok(handle.hwnd.get() as HWND)
    }
    fn scale(hwnd: HWND) -> f32 {
        (unsafe { GetDpiForWindow(hwnd) }.max(96)) as f32 / 96.0
    }
    pub fn placement(window: &dyn iced::window::Window) -> Result<Placement, String> {
        let hwnd = hwnd(window)?;
        unsafe {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..std::mem::zeroed()
            };
            if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
                return Err("Cannot read monitor work area".into());
            }
            let area = info.rcWork;
            Ok(Placement {
                area: WorkArea {
                    left: area.left,
                    top: area.top,
                    right: area.right,
                    bottom: area.bottom,
                },
                scale: scale(hwnd),
            })
        }
    }
    pub fn prepare_popup(
        window: &dyn iced::window::Window,
        placement: Placement,
        logical_width: f32,
    ) -> Result<(), String> {
        let hwnd = hwnd(window)?;
        prepare_popup_hwnd(hwnd, placement, logical_width)
    }
    fn prepare_popup_hwnd(
        hwnd: HWND,
        placement: Placement,
        logical_width: f32,
    ) -> Result<(), String> {
        let bounds = popup_bounds(placement, logical_width)?;
        unsafe {
            let empty = CreateRectRgn(0, 0, 0, 0);
            if empty.is_null() {
                return Err("Cannot create popup region".into());
            }
            if SetWindowRgn(hwnd, empty, 0) == 0 {
                DeleteObject(empty);
                return Err("Cannot hide initial popup".into());
            }
            if SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                bounds.x,
                bounds.y,
                bounds.width,
                bounds.height,
                SWP_NOACTIVATE | SWP_NOREDRAW | SWP_NOZORDER,
            ) == 0
            {
                return Err(format!(
                    "Cannot center popup: {}",
                    std::io::Error::last_os_error()
                ));
            }
            if SetWindowRgn(hwnd, std::ptr::null_mut(), 1) == 0 {
                return Err("Cannot display popup".into());
            }
            Ok(())
        }
    }
    pub fn prepare(window: &dyn iced::window::Window) -> Result<(), String> {
        let hwnd = hwnd(window)?;
        unsafe {
            let empty = CreateRectRgn(0, 0, 0, 0);
            if empty.is_null() {
                return Err("Cannot create initial wheel region".into());
            }
            if SetWindowRgn(hwnd, empty, 0) == 0 {
                DeleteObject(empty);
                return Err("Cannot hide initial wheel region".into());
            }
            let mut rect: RECT = std::mem::zeroed();
            if GetWindowRect(hwnd, &mut rect) == 0 {
                return Err("Cannot read initial wheel position".into());
            }
            let size = (COMPACT * scale(hwnd)).round() as i32;
            if SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                rect.left - size / 2,
                rect.top - size / 2,
                size,
                size,
                SWP_NOACTIVATE | SWP_NOZORDER,
            ) == 0
            {
                return Err(format!(
                    "Cannot size wheel: {}",
                    std::io::Error::last_os_error()
                ));
            }
            Ok(())
        }
    }
    pub fn set_region(
        window: &dyn iced::window::Window,
        expanded: bool,
        progress: f32,
        group: Option<(usize, usize)>,
        label: bool,
        markers: &[Marker],
        visual: alpha::Snapshot,
    ) -> Result<(), String> {
        let hwnd = hwnd(window)?;
        set_region_for_hwnd(hwnd, expanded, progress, group, label, markers)?;
        // Retain the region as a reliable input shape. A separate, click-through
        // layered window provides antialiased pixels above it when available.
        alpha::present(hwnd, &visual, markers);
        Ok(())
    }
    fn set_region_for_hwnd(
        hwnd: HWND,
        expanded: bool,
        progress: f32,
        group: Option<(usize, usize)>,
        label: bool,
        markers: &[Marker],
    ) -> Result<(), String> {
        let scale = scale(hwnd);
        unsafe {
            let region = CreateRectRgn(0, 0, 0, 0);
            if region.is_null() {
                return Err("Cannot create wheel region".into());
            }
            for circle in circles(expanded, progress, group, markers) {
                let x = circle.center.x * scale;
                let y = circle.center.y * scale;
                let radius = (circle.radius * scale + 1.0).max(1.0);
                let part = CreateEllipticRgn(
                    (x - radius).floor() as i32,
                    (y - radius).floor() as i32,
                    (x + radius).ceil() as i32,
                    (y + radius).ceil() as i32,
                );
                if part.is_null() {
                    DeleteObject(region);
                    return Err("Cannot create wheel shape".into());
                }
                let result = CombineRgn(region, region, part, RGN_OR);
                DeleteObject(part);
                if result == 0 {
                    DeleteObject(region);
                    return Err("Cannot combine wheel shapes".into());
                }
            }
            if expanded && label && progress > 0.98 {
                let center = center(true);
                let part = CreateRectRgn(
                    ((center.x - 115.0) * scale) as i32,
                    ((center.y + 81.0) * scale) as i32,
                    ((center.x + 115.0) * scale) as i32,
                    ((center.y + 108.0) * scale) as i32,
                );
                if part.is_null() {
                    DeleteObject(region);
                    return Err("Cannot create wheel label shape".into());
                }
                let result = CombineRgn(region, region, part, RGN_OR);
                DeleteObject(part);
                if result == 0 {
                    DeleteObject(region);
                    return Err("Cannot combine wheel label shape".into());
                }
            }
            if SetWindowRgn(hwnd, region, 1) == 0 {
                DeleteObject(region);
                return Err("Cannot apply wheel shape".into());
            }
        }
        Ok(())
    }
    pub fn resize(
        window: &dyn iced::window::Window,
        expanding: bool,
        old_anchor: Option<Anchor>,
    ) -> Result<Anchor, String> {
        resize_hwnd(hwnd(window)?, expanding, old_anchor)
    }
    fn resize_hwnd(
        hwnd: HWND,
        expanding: bool,
        old_anchor: Option<Anchor>,
    ) -> Result<Anchor, String> {
        unsafe {
            let mut rect: RECT = std::mem::zeroed();
            if GetWindowRect(hwnd, &mut rect) == 0 {
                return Err("Cannot read wheel position".into());
            }
            let position = Position {
                x: rect.left,
                y: rect.top,
            };
            let dpi = scale(hwnd);
            let compact = (COMPACT * dpi).round() as i32;
            let expanded = (EXPANDED * dpi).round() as i32;
            let (destination, edge, anchor) = if expanding {
                let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut info = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..std::mem::zeroed()
                };
                if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
                    return Err("Cannot read monitor work area".into());
                }
                let work = info.rcWork;
                let destination = expanded_origin(
                    position,
                    compact,
                    expanded,
                    WorkArea {
                        left: work.left,
                        top: work.top,
                        right: work.right,
                        bottom: work.bottom,
                    },
                );
                (
                    destination,
                    expanded,
                    Anchor {
                        compact: position,
                        expanded: destination,
                    },
                )
            } else {
                let anchor = old_anchor.ok_or("Missing wheel anchor")?;
                (compact_origin(anchor, position), compact, anchor)
            };
            if SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                destination.x,
                destination.y,
                edge,
                edge,
                SWP_NOACTIVATE | SWP_NOZORDER,
            ) == 0
            {
                return Err(format!(
                    "Cannot resize wheel: {}",
                    std::io::Error::last_os_error()
                ));
            }
            set_region_for_hwnd(hwnd, expanding, 0.0, None, false, &[])?;
            Ok(anchor)
        }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        use windows_sys::Win32::{
            Graphics::Gdi::{GetWindowRgn, GetWindowRgnBox, PtInRegion},
            UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP},
        };
        #[test]
        fn applies_shape_and_restores_position_on_a_hidden_window() {
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            unsafe {
                let window = CreateWindowExW(
                    0,
                    class.as_ptr(),
                    std::ptr::null(),
                    WS_POPUP,
                    100,
                    100,
                    104,
                    104,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                );
                assert!(!window.is_null(), "hidden test window could not be created");
                let result = std::panic::catch_unwind(|| {
                    set_region_for_hwnd(window, false, 0.0, None, false, &[]).unwrap();
                    let mut region: RECT = std::mem::zeroed();
                    assert_ne!(GetWindowRgnBox(window, &mut region), 0);
                    let shape = CreateRectRgn(0, 0, 0, 0);
                    assert!(!shape.is_null());
                    assert_ne!(GetWindowRgn(window, shape), 0);
                    assert_eq!(
                        PtInRegion(shape, 0, 0),
                        0,
                        "window corners must remain transparent"
                    );
                    assert_ne!(
                        PtInRegion(
                            shape,
                            (52.0 * scale(window)) as i32,
                            (52.0 * scale(window)) as i32
                        ),
                        0
                    );
                    DeleteObject(shape);
                    let mut before: RECT = std::mem::zeroed();
                    assert_ne!(GetWindowRect(window, &mut before), 0);
                    let anchor = resize_hwnd(window, true, None).unwrap();
                    set_region_for_hwnd(window, true, 1.0, Some((3, 3)), true, &[]).unwrap();
                    let full = CreateRectRgn(0, 0, 0, 0);
                    assert!(!full.is_null());
                    assert_ne!(GetWindowRgn(window, full), 0);
                    let dpi = scale(window);
                    let points = (0..TOOL_COUNT)
                        .map(|index| tool_position(index, 1.0))
                        .chain((0..3).map(control_position))
                        .chain(std::iter::once(center(true)));
                    for point in points {
                        for (dx, dy) in [(-8.0, -8.0), (8.0, -8.0), (-8.0, 8.0), (8.0, 8.0)] {
                            assert_ne!(
                                PtInRegion(
                                    full,
                                    ((point.x + dx) * dpi).round() as i32,
                                    ((point.y + dy) * dpi).round() as i32
                                ),
                                0,
                                "window region clipped a wheel icon"
                            );
                        }
                    }
                    DeleteObject(full);
                    resize_hwnd(window, false, Some(anchor)).unwrap();
                    let mut after: RECT = std::mem::zeroed();
                    assert_ne!(GetWindowRect(window, &mut after), 0);
                    assert_eq!((before.left, before.top), (after.left, after.top));
                    let placement = Placement {
                        area: WorkArea {
                            left: -1920,
                            top: 0,
                            right: 0,
                            bottom: 1080,
                        },
                        scale: 1.0,
                    };
                    prepare_popup_hwnd(window, placement, 600.0).unwrap();
                    let mut placed: RECT = std::mem::zeroed();
                    assert_ne!(GetWindowRect(window, &mut placed), 0);
                    assert_eq!(
                        (
                            placed.left,
                            placed.top,
                            placed.right - placed.left,
                            placed.bottom - placed.top
                        ),
                        (-1260, 140, 600, 800)
                    );
                });
                DestroyWindow(window);
                result.unwrap();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    fn wheel_renderer_produces_translucent_edge_pixels() {
        let state = State::default();
        let mut renderer = iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
        let mut ui = iced_runtime::user_interface::UserInterface::build(
            view(&state, vec![]),
            iced::Size::new(COMPACT, COMPACT),
            iced_runtime::user_interface::Cache::new(),
            &mut renderer,
        );
        ui.draw(
            &mut renderer,
            &iced::Theme::Light,
            &iced_tiny_skia::core::renderer::Style {
                text_color: iced::Color::BLACK,
            },
            iced::mouse::Cursor::Unavailable,
        );
        let viewport = iced_tiny_skia::graphics::Viewport::with_physical_size(
            iced::Size::new(COMPACT as u32, COMPACT as u32),
            1.0,
        );
        let pixels = iced_tiny_skia::window::compositor::screenshot(
            &mut renderer,
            &viewport,
            iced::Color::TRANSPARENT,
        );
        assert!(pixels.chunks_exact(4).any(|p| p[3] > 0 && p[3] < 255));
        assert!(
            pixels
                .chunks_exact(4)
                .all(|p| p[..3].iter().all(|c| *c <= p[3].saturating_add(1))),
            "layered windows require premultiplied alpha"
        );
    }
    #[cfg(windows)]
    #[test]
    fn all_wheel_icons_render_within_their_nodes() {
        let state = State {
            expanded: true,
            progress: 1.0,
            ..State::default()
        };
        let mut renderer = iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
        let mut ui = iced_runtime::user_interface::UserInterface::build(
            view(&state, vec![]),
            iced::Size::new(EXPANDED, EXPANDED),
            iced_runtime::user_interface::Cache::new(),
            &mut renderer,
        );
        ui.draw(
            &mut renderer,
            &iced::Theme::Dark,
            &iced_tiny_skia::core::renderer::Style {
                text_color: iced::Color::WHITE,
            },
            iced::mouse::Cursor::Unavailable,
        );
        let viewport = iced_tiny_skia::graphics::Viewport::with_physical_size(
            iced::Size::new(EXPANDED as u32, EXPANDED as u32),
            1.0,
        );
        let pixels = iced_tiny_skia::window::compositor::screenshot(
            &mut renderer,
            &viewport,
            iced::Color::BLACK,
        );
        let bright = |point: Point| {
            let mut count = 0;
            for y in (point.y as i32 - 10)..(point.y as i32 + 10) {
                for x in (point.x as i32 - 10)..(point.x as i32 + 10) {
                    let i = ((y as usize * EXPANDED as usize) + x as usize) * 4;
                    if pixels[i] > 120 && pixels[i + 1] > 120 && pixels[i + 2] > 120 {
                        count += 1;
                    }
                }
            }
            count
        };
        for index in 0..TOOL_COUNT {
            let count = bright(tool_position(index, 1.0));
            assert!(
                count >= 8,
                "{} icon is missing ({count} bright pixels)",
                TOOLS[index].title()
            );
        }
        assert!(bright(center(true)) >= 8, "center icon is missing");
        for index in 0..3 {
            assert!(
                bright(control_position(index)) >= 5,
                "control {index} icon is missing"
            );
        }
    }
    #[cfg(windows)]
    #[test]
    fn wheel_nodes_and_center_receive_pointer_events_without_covering_each_other() {
        use iced::mouse::{Button, Cursor, Event as MouseEvent};
        use iced_runtime::core::{Event, clipboard};
        for hovered in [None, Some("Clipboard")] {
            for target in 0..TOOL_COUNT + 4 {
                let state = State {
                    expanded: true,
                    progress: 1.0,
                    hovered,
                    ..State::default()
                };
                let mut renderer =
                    iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
                let mut ui = iced_runtime::user_interface::UserInterface::build(
                    view(&state, vec![]),
                    iced::Size::new(EXPANDED, EXPANDED),
                    iced_runtime::user_interface::Cache::new(),
                    &mut renderer,
                );
                let point = if target < TOOL_COUNT {
                    tool_position(target, 1.0)
                } else if target < TOOL_COUNT + 3 {
                    control_position(target - TOOL_COUNT)
                } else {
                    center(true)
                };
                let cursor = Cursor::Available(iced::Point::new(point.x, point.y));
                let events = [
                    Event::Mouse(MouseEvent::ButtonPressed(Button::Left)),
                    Event::Mouse(MouseEvent::ButtonReleased(Button::Left)),
                ];
                let mut messages = Vec::new();
                let _ = ui.update(
                    &events,
                    cursor,
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                );
                let valid = if target < TOOL_COUNT {
                    let tool = TOOLS[target];
                    messages.iter().any(|message| match message {
                        Message::OpenTool(actual, _) => *actual == tool,
                        Message::Group(group) => group.tool() == tool,
                        _ => false,
                    })
                } else {
                    match target - TOOL_COUNT {
                        0 => messages.iter().any(|m| matches!(m, Message::Pin)),
                        1 => messages.iter().any(|m| matches!(m, Message::Home)),
                        2 => messages.iter().any(|m| matches!(m, Message::Quit)),
                        _ => {
                            messages.iter().any(|m| matches!(m, Message::CenterDown))
                                && messages.iter().any(|m| matches!(m, Message::CenterUp))
                        }
                    }
                };
                assert!(
                    valid,
                    "pointer target {target} was blocked with hover {hovered:?}: {messages:?}"
                );
            }
        }
    }
    #[cfg(windows)]
    #[test]
    fn compact_center_is_visible_and_clickable() {
        use iced::mouse::{Button, Cursor, Event as MouseEvent};
        use iced_runtime::core::{Event, clipboard};
        let state = State::default();
        let mut renderer = iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
        let mut ui = iced_runtime::user_interface::UserInterface::build(
            view(&state, vec![]),
            iced::Size::new(COMPACT, COMPACT),
            iced_runtime::user_interface::Cache::new(),
            &mut renderer,
        );
        ui.draw(
            &mut renderer,
            &iced::Theme::Dark,
            &iced_tiny_skia::core::renderer::Style {
                text_color: iced::Color::WHITE,
            },
            Cursor::Unavailable,
        );
        let viewport = iced_tiny_skia::graphics::Viewport::with_physical_size(
            iced::Size::new(COMPACT as u32, COMPACT as u32),
            1.0,
        );
        let pixels = iced_tiny_skia::window::compositor::screenshot(
            &mut renderer,
            &viewport,
            iced::Color::BLACK,
        );
        let center = center(false);
        let bright = ((center.y as u32 - 10)..(center.y as u32 + 10))
            .flat_map(|y| ((center.x as u32 - 10)..(center.x as u32 + 10)).map(move |x| (x, y)))
            .filter(|(x, y)| {
                let i = ((*y * COMPACT as u32 + *x) * 4) as usize;
                pixels[i] > 120 && pixels[i + 1] > 120 && pixels[i + 2] > 120
            })
            .count();
        assert!(bright >= 8, "compact center icon is missing");
        let mut messages = Vec::new();
        let cursor = Cursor::Available(iced::Point::new(center.x, center.y));
        let events = [
            Event::Mouse(MouseEvent::ButtonPressed(Button::Left)),
            Event::Mouse(MouseEvent::ButtonReleased(Button::Left)),
        ];
        let _ = ui.update(
            &events,
            cursor,
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        assert!(messages.iter().any(|m| matches!(m, Message::CenterDown)));
        assert!(messages.iter().any(|m| matches!(m, Message::CenterUp)));
    }
    #[cfg(windows)]
    #[test]
    fn submenu_and_task_stop_controls_receive_pointer_events() {
        use iced::mouse::{Button, Cursor, Event as MouseEvent};
        use iced_runtime::core::{Event, clipboard};
        for group in [Group::Files, Group::Macro, Group::Network, Group::Ocr] {
            let parent = TOOLS.iter().position(|tool| *tool == group.tool()).unwrap();
            for index in 0..group.child_count() {
                let state = State {
                    expanded: true,
                    progress: 1.0,
                    selected_group: Some(group),
                    ..State::default()
                };
                let mut renderer =
                    iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
                let mut ui = iced_runtime::user_interface::UserInterface::build(
                    view(&state, vec![]),
                    iced::Size::new(EXPANDED, EXPANDED),
                    iced_runtime::user_interface::Cache::new(),
                    &mut renderer,
                );
                let p = child_position(parent, index, group.child_count());
                let mut messages = Vec::new();
                let events = [
                    Event::Mouse(MouseEvent::ButtonPressed(Button::Left)),
                    Event::Mouse(MouseEvent::ButtonReleased(Button::Left)),
                ];
                let _ = ui.update(
                    &events,
                    Cursor::Available(iced::Point::new(p.x, p.y)),
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                );
                assert!(
                    messages.iter().any(|message| match message {
                        Message::OpenTool(tool, Some(_)) => *tool == group.tool(),
                        Message::StartOcrOverlay => group == Group::Ocr && index == 1,
                        _ => false,
                    }),
                    "submenu {group:?} {index} was blocked: {messages:?}"
                );
            }
        }
        let state = State {
            expanded: true,
            progress: 1.0,
            ..State::default()
        };
        let marker = Marker {
            tool: Tool::Converter,
            child: None,
            standby: false,
            stop: Some(Stop::Converter),
        };
        let p = marker_position(marker, 1.0).unwrap();
        let mut renderer = iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
        let mut ui = iced_runtime::user_interface::UserInterface::build(
            view(&state, vec![marker]),
            iced::Size::new(EXPANDED, EXPANDED),
            iced_runtime::user_interface::Cache::new(),
            &mut renderer,
        );
        let mut messages = Vec::new();
        let events = [
            Event::Mouse(MouseEvent::ButtonPressed(Button::Left)),
            Event::Mouse(MouseEvent::ButtonReleased(Button::Left)),
        ];
        let _ = ui.update(
            &events,
            Cursor::Available(iced::Point::new(p.x + 26.0, p.y + 16.0)),
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::Stop(Stop::Converter))),
            "stop button was blocked: {messages:?}"
        );
    }
    #[cfg(windows)]
    #[test]
    fn light_theme_keeps_all_wheel_icons_visible() {
        let state = State {
            expanded: true,
            progress: 1.0,
            ..State::default()
        };
        let mut renderer = iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
        let mut ui = iced_runtime::user_interface::UserInterface::build(
            view(&state, vec![]),
            iced::Size::new(EXPANDED, EXPANDED),
            iced_runtime::user_interface::Cache::new(),
            &mut renderer,
        );
        ui.draw(
            &mut renderer,
            &iced::Theme::Light,
            &iced_tiny_skia::core::renderer::Style {
                text_color: iced::Color::BLACK,
            },
            iced::mouse::Cursor::Unavailable,
        );
        let viewport = iced_tiny_skia::graphics::Viewport::with_physical_size(
            iced::Size::new(EXPANDED as u32, EXPANDED as u32),
            1.0,
        );
        let pixels = iced_tiny_skia::window::compositor::screenshot(
            &mut renderer,
            &viewport,
            iced::Color::WHITE,
        );
        let points = (0..TOOL_COUNT)
            .map(|i| tool_position(i, 1.0))
            .chain((0..3).map(control_position))
            .chain(std::iter::once(center(true)));
        for (index, point) in points.enumerate() {
            let dark = ((point.y as u32 - 10)..(point.y as u32 + 10))
                .flat_map(|y| ((point.x as u32 - 10)..(point.x as u32 + 10)).map(move |x| (x, y)))
                .filter(|(x, y)| {
                    let i = ((*y * EXPANDED as u32 + *x) * 4) as usize;
                    pixels[i] < 128 && pixels[i + 1] < 128 && pixels[i + 2] < 128
                })
                .count();
            assert!(dark >= 5, "light theme icon {index} is missing");
        }
    }
    #[test]
    fn expanding_clamps_to_work_area_and_return_tracks_drag() {
        let area = WorkArea {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        let compact = Position { x: -1900, y: 10 };
        let expanded = expanded_origin(compact, 104, 560, area);
        assert_eq!(expanded, Position { x: -1920, y: 0 });
        let anchor = Anchor { compact, expanded };
        assert_eq!(compact_origin(anchor, expanded), compact);
        assert_eq!(
            compact_origin(anchor, Position { x: -1880, y: 50 }),
            Position { x: -1860, y: 60 }
        );
    }
    #[test]
    fn all_nodes_and_children_fit_the_expanded_window() {
        let inside = |p: Point, r: f32| {
            p.x - r >= 0.0 && p.y - r >= 0.0 && p.x + r <= EXPANDED && p.y + r <= EXPANDED
        };
        for tool in 0..TOOL_COUNT {
            let parent = tool_position(tool, 1.0);
            assert!(inside(parent, NODE_RADIUS));
            assert!(inside(
                Point {
                    x: parent.x + 26.0,
                    y: parent.y + 16.0
                },
                8.0
            ));
            for count in [2, 3] {
                for child in 0..count {
                    let p = child_position(tool, child, count);
                    assert!(inside(p, NODE_RADIUS));
                    assert!(inside(
                        Point {
                            x: p.x + 26.0,
                            y: p.y + 16.0
                        },
                        8.0
                    ));
                }
            }
        }
        assert!(
            circles(false, 0.0, None, &[])
                .iter()
                .all(|c| inside(c.center, c.radius))
        );
    }
    #[test]
    fn popup_centers_and_clamps_to_the_selected_monitor_work_area() {
        let placement = Placement {
            area: WorkArea {
                left: -1920,
                top: 20,
                right: 0,
                bottom: 1020,
            },
            scale: 1.0,
        };
        assert_eq!(
            popup_bounds(placement, 600.0).unwrap(),
            Bounds {
                x: -1260,
                y: 120,
                width: 600,
                height: 800
            }
        );
        let tiny = Placement {
            area: WorkArea {
                left: 0,
                top: 0,
                right: 480,
                bottom: 360,
            },
            scale: 1.5,
        };
        assert_eq!(
            popup_bounds(tiny, 1000.0).unwrap(),
            Bounds {
                x: 0,
                y: 0,
                width: 480,
                height: 360
            }
        );
        assert!(
            popup_bounds(
                Placement {
                    scale: f32::NAN,
                    ..tiny
                },
                100.0
            )
            .is_err()
        );
    }
    #[test]
    fn hidden_submenu_stop_controls_do_not_add_clickable_regions() {
        let marker = Marker {
            tool: Tool::Files,
            child: Some(2),
            standby: false,
            stop: Some(Stop::Recovery),
        };
        let closed = circles(true, 1.0, None, &[marker]);
        let open = circles(true, 1.0, Some((3, 3)), &[marker]);
        let different = circles(true, 1.0, Some((10, 3)), &[marker]);
        let p = marker_position(marker, 1.0).unwrap();
        let target = Circle {
            center: Point {
                x: p.x + 26.0,
                y: p.y + 16.0,
            },
            radius: 8.0,
        };
        assert!(!closed.contains(&target));
        assert!(!different.contains(&target));
        assert!(open.contains(&target));
    }
    #[test]
    fn macro_sections_belong_only_to_macro_tool() {
        for section in [
            macros::Section::Keyboard,
            macros::Section::Mouse,
            macros::Section::Clicker,
        ] {
            assert_eq!(Section::Macro(section).tool(), Tool::Macro);
        }
        assert_eq!(Group::Macro.tool(), Tool::Macro);
        assert_eq!(Group::Files.tool(), Tool::Files);
        assert_eq!(Group::Network.tool(), Tool::Network);
        assert_eq!(Group::Network.child_count(), 2);
        assert_eq!(
            Section::Network(network::Tab::Firewall).tool(),
            Tool::Network
        );
    }
}
