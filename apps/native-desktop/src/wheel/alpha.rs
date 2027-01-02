//! Antialiased visual layer for the wheel. The original Iced window retains
//! its Win32 region and handles all input; this owned window only paints.
use super::{COMPACT, EXPANDED, Group, Marker, State, view};
use std::{
    cell::RefCell,
    collections::HashMap,
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

#[derive(Clone)]
pub(crate) struct Snapshot {
    expanded: bool,
    progress: f32,
    group: Option<Group>,
    hovered: Option<&'static str>,
    light: bool,
}
impl Snapshot {
    pub(crate) fn new(state: &State, light: bool) -> Self {
        Self {
            expanded: state.expanded,
            progress: state.progress,
            group: state.selected_group,
            hovered: state.hovered,
            light,
        }
    }
}

thread_local! {
    static OVERLAYS: RefCell<HashMap<isize, HWND>> = RefCell::new(HashMap::new());
    static RENDERER: RefCell<iced_tiny_skia::Renderer> = RefCell::new(
        iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0)));
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TIMER => {
                let owner = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as HWND;
                if owner.is_null() || IsWindow(owner) == 0 {
                    DestroyWindow(hwnd);
                } else if IsWindowVisible(owner) == 0 {
                    if IsWindowVisible(hwnd) != 0 {
                        ShowWindow(hwnd, SW_HIDE);
                    }
                } else {
                    let mut rect: RECT = std::mem::zeroed();
                    if GetWindowRect(owner, &mut rect) != 0 {
                        let mut old: RECT = std::mem::zeroed();
                        GetWindowRect(hwnd, &mut old);
                        // Keep the center stable during compact/expanded resize.
                        let x = rect.left + ((rect.right - rect.left) - (old.right - old.left)) / 2;
                        let y = rect.top + ((rect.bottom - rect.top) - (old.bottom - old.top)) / 2;
                        if old.left != x || old.top != y {
                            SetWindowPos(
                                hwnd,
                                null_mut(),
                                x,
                                y,
                                0,
                                0,
                                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE,
                            );
                        }
                        if IsWindowVisible(hwnd) == 0 {
                            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                        }
                    }
                }
                0
            }
            WM_DESTROY => {
                KillTimer(hwnd, 1);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

fn create(owner: HWND) -> Result<HWND, ()> {
    static CLASS: OnceLock<Result<Vec<u16>, ()>> = OnceLock::new();
    let class = CLASS
        .get_or_init(|| unsafe {
            let name = wide(&format!("KUtilities.WheelAlpha.{}", std::process::id()));
            let instance = GetModuleHandleW(null());
            if instance.is_null() {
                return Err(());
            }
            let wc = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: name.as_ptr(),
                ..std::mem::zeroed()
            };
            if RegisterClassW(&wc) == 0 {
                return Err(());
            }
            Ok(name)
        })
        .as_ref()
        .map_err(|_| ())?;
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            wide("KUtilities wheel visual").as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            owner,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if hwnd.is_null() {
            return Err(());
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, owner as isize);
        if SetTimer(hwnd, 1, 20, None) == 0 {
            DestroyWindow(hwnd);
            return Err(());
        }
        Ok(hwnd)
    }
}

fn paint(owner: HWND, overlay: HWND, snap: &Snapshot, markers: &[Marker]) -> Result<(), ()> {
    unsafe {
        let mut rect: RECT = std::mem::zeroed();
        if GetWindowRect(owner, &mut rect) == 0 {
            return Err(());
        }
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width <= 0 || height <= 0 || width > 4096 || height > 4096 {
            return Err(());
        }
        let edge = if snap.expanded { EXPANDED } else { COMPACT };
        let scale = width as f32 / edge;
        let state = State {
            expanded: snap.expanded,
            progress: snap.progress,
            selected_group: snap.group,
            hovered: snap.hovered,
            ..State::default()
        };
        let theme = if snap.light {
            iced::Theme::Light
        } else {
            iced::Theme::Dark
        };
        let mut cursor = POINT { x: 0, y: 0 };
        let cursor = if GetCursorPos(&mut cursor) != 0 {
            iced::mouse::Cursor::Available(iced::Point::new(
                (cursor.x - rect.left) as f32 / scale,
                (cursor.y - rect.top) as f32 / scale,
            ))
        } else {
            iced::mouse::Cursor::Unavailable
        };
        let pixels = RENDERER.with(|cell| {
            let mut renderer = cell.borrow_mut();
            let mut ui = iced_runtime::user_interface::UserInterface::build(
                view(&state, markers.to_vec()),
                iced::Size::new(edge, edge),
                iced_runtime::user_interface::Cache::new(),
                &mut renderer,
            );
            ui.draw(
                &mut renderer,
                &theme,
                &iced_tiny_skia::core::renderer::Style {
                    text_color: super::ui::foreground(&theme),
                },
                cursor,
            );
            let viewport = iced_tiny_skia::graphics::Viewport::with_physical_size(
                iced::Size::new(width as u32, height as u32),
                scale,
            );
            iced_tiny_skia::window::compositor::screenshot(
                &mut renderer,
                &viewport,
                iced::Color::TRANSPARENT,
            )
        });
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return Err(());
        }
        let dc = CreateCompatibleDC(screen);
        if dc.is_null() {
            ReleaseDC(null_mut(), screen);
            return Err(());
        }
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
            return Err(());
        }
        // Tiny Skia's screenshot is premultiplied and returned in BGRA order.
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u8>(), pixels.len());
        let previous = SelectObject(dc, bitmap);
        let ok = if previous.is_null() || previous as isize == -1 {
            false
        } else {
            let position = POINT {
                x: rect.left,
                y: rect.top,
            };
            let size = SIZE {
                cx: width,
                cy: height,
            };
            let source = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let result = UpdateLayeredWindow(
                overlay, screen, &position, &size, dc, &source, 0, &blend, ULW_ALPHA,
            ) != 0;
            SelectObject(dc, previous);
            result
        };
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        if ok { Ok(()) } else { Err(()) }
    }
}

/// If layered presentation is unavailable, leave the existing region-based
/// wheel visible and usable. Never leave an invisible input window behind.
pub(super) fn present(owner: HWND, snap: &Snapshot, markers: &[Marker]) {
    OVERLAYS.with(|cell| unsafe {
        let mut overlays = cell.borrow_mut();
        overlays.retain(|_, window| IsWindow(*window) != 0);
        let overlay = match overlays.get(&(owner as isize)).copied() {
            Some(window) => window,
            None => match create(owner) {
                Ok(window) => {
                    overlays.insert(owner as isize, window);
                    window
                }
                Err(()) => {
                    SetLayeredWindowAttributes(owner, 0, 255, LWA_ALPHA);
                    return;
                }
            },
        };
        if paint(owner, overlay, snap, markers).is_err() {
            SetLayeredWindowAttributes(owner, 0, 255, LWA_ALPHA);
            DestroyWindow(overlay);
            overlays.remove(&(owner as isize));
            return;
        }
        let style = GetWindowLongPtrW(owner, GWL_EXSTYLE);
        SetWindowLongPtrW(owner, GWL_EXSTYLE, style | WS_EX_LAYERED as isize);
        if SetLayeredWindowAttributes(owner, 0, 1, LWA_ALPHA) == 0 {
            SetLayeredWindowAttributes(owner, 0, 255, LWA_ALPHA);
            SetWindowLongPtrW(owner, GWL_EXSTYLE, style);
            DestroyWindow(overlay);
            overlays.remove(&(owner as isize));
            return;
        }
        if IsWindowVisible(owner) != 0 {
            ShowWindow(overlay, SW_SHOWNOACTIVATE);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_layered_wheel_is_click_through_and_owner_remains_input_target() {
        unsafe {
            let owner = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("test").as_ptr(),
                WS_POPUP,
                0,
                0,
                COMPACT as i32,
                COMPACT as i32,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!owner.is_null());
            present(owner, &Snapshot::new(&State::default(), true), &[]);
            OVERLAYS.with(|cell| {
                let overlay = *cell
                    .borrow()
                    .get(&(owner as isize))
                    .expect("visual layer created");
                let style = GetWindowLongPtrW(overlay, GWL_EXSTYLE) as u32;
                assert_ne!(style & WS_EX_LAYERED, 0);
                assert_ne!(style & WS_EX_TRANSPARENT, 0);
                assert_eq!(IsWindowVisible(overlay), 0);
                let mut alpha = 0u8;
                let mut flags = 0;
                assert_ne!(
                    GetLayeredWindowAttributes(owner, null_mut(), &mut alpha, &mut flags),
                    0
                );
                assert_eq!(alpha, 1);
                assert_ne!(flags & LWA_ALPHA, 0);
            });
            SetWindowPos(
                owner,
                null_mut(),
                120,
                90,
                EXPANDED as i32,
                EXPANDED as i32,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
            let expanded = State {
                expanded: true,
                progress: 1.0,
                ..State::default()
            };
            present(owner, &Snapshot::new(&expanded, false), &[]);
            OVERLAYS.with(|cell| {
                let overlay = *cell.borrow().get(&(owner as isize)).unwrap();
                let mut rect: RECT = std::mem::zeroed();
                assert_ne!(GetWindowRect(overlay, &mut rect), 0);
                assert_eq!(
                    (
                        rect.left,
                        rect.top,
                        rect.right - rect.left,
                        rect.bottom - rect.top
                    ),
                    (120, 90, EXPANDED as i32, EXPANDED as i32)
                );
            });
            SetWindowPos(
                owner,
                null_mut(),
                200,
                180,
                COMPACT as i32,
                COMPACT as i32,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
            present(owner, &Snapshot::new(&State::default(), true), &[]);
            OVERLAYS.with(|cell| {
                let overlay = *cell.borrow().get(&(owner as isize)).unwrap();
                let mut rect: RECT = std::mem::zeroed();
                assert_ne!(GetWindowRect(overlay, &mut rect), 0);
                assert_eq!(
                    (
                        rect.left,
                        rect.top,
                        rect.right - rect.left,
                        rect.bottom - rect.top
                    ),
                    (200, 180, COMPACT as i32, COMPACT as i32)
                );
            });
            // A failed frame must restore the original visible input window.
            SetWindowPos(
                owner,
                null_mut(),
                200,
                180,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
            present(owner, &Snapshot::new(&State::default(), true), &[]);
            OVERLAYS.with(|cell| assert!(!cell.borrow().contains_key(&(owner as isize))));
            let mut fallback_alpha = 0;
            let mut flags = 0;
            assert_ne!(
                GetLayeredWindowAttributes(owner, null_mut(), &mut fallback_alpha, &mut flags),
                0
            );
            assert_eq!(fallback_alpha, 255);
            DestroyWindow(owner);
        }
    }
}
