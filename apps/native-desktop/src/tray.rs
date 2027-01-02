//! Native Windows notification-area integration, isolated from Iced views.
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};
use tray_icon::{
    MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};
use windows_sys::Win32::{
    System::Threading::GetCurrentThreadId,
    UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, MSG, PostThreadMessageW, TranslateMessage, WM_QUIT,
    },
};

const TRAY_ID: &str = "kutilities-native-tray";
const OPEN_ID: &str = "kutilities-native-open";
const QUIT_ID: &str = "kutilities-native-quit";
const ICON: &[u8] = include_bytes!("../../desktop/src-tauri/icons/icon.png");

pub fn window_icon() -> Option<iced::window::Icon> {
    let image = image::load_from_memory(ICON).ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    iced::window::icon::from_rgba(image.into_raw(), width, height).ok()
}

#[derive(Debug)]
pub struct Handle {
    thread: u32,
    alive: Arc<AtomicBool>,
}
impl Handle {
    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // The tray's message loop owns and drops the tray icon and menu.
        unsafe {
            PostThreadMessageW(self.thread, WM_QUIT, 0, 0);
        }
    }
}

pub fn start() -> Result<Arc<Handle>, String> {
    let (sender, receiver) = mpsc::sync_channel(1);
    let alive = Arc::new(AtomicBool::new(false));
    let thread_alive = alive.clone();
    std::thread::Builder::new()
        .name("kutilities-tray".into())
        .spawn(move || {
            struct AliveGuard(Arc<AtomicBool>);
            impl Drop for AliveGuard {
                fn drop(&mut self) {
                    self.0.store(false, Ordering::Release);
                }
            }
            let _guard = AliveGuard(thread_alive.clone());
            let result = build_tray();
            match result {
                Ok(icon) => {
                    let thread = unsafe { GetCurrentThreadId() };
                    thread_alive.store(true, Ordering::Release);
                    if sender.send(Ok(thread)).is_err() {
                        return;
                    }
                    let mut message: MSG = unsafe { std::mem::zeroed() };
                    while unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) } > 0 {
                        unsafe {
                            TranslateMessage(&message);
                            DispatchMessageW(&message);
                        }
                    }
                    drop(icon);
                }
                Err(error) => {
                    let _ = sender.send(Err(error));
                }
            }
        })
        .map_err(|error| format!("Cannot start tray thread: {error}"))?;
    let thread = receiver
        .recv_timeout(Duration::from_secs(10))
        .map_err(|error| format!("Cannot start system tray: {error}"))??;
    Ok(Arc::new(Handle { thread, alive }))
}

fn build_tray() -> Result<tray_icon::TrayIcon, String> {
    let pixels = image::load_from_memory(ICON)
        .map_err(|e| e.to_string())?
        .into_rgba8();
    let (width, height) = pixels.dimensions();
    let icon =
        tray_icon::Icon::from_rgba(pixels.into_raw(), width, height).map_err(|e| e.to_string())?;
    let menu = Menu::new();
    let open = MenuItem::with_id(OPEN_ID, "Open KUtilities", true, None);
    let quit = MenuItem::with_id(QUIT_ID, "Quit KUtilities", true, None);
    menu.append_items(&[&open, &quit])
        .map_err(|e| e.to_string())?;
    TrayIconBuilder::new()
        .with_id(TRAY_ID)
        .with_icon(icon)
        .with_tooltip("KUtilities")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Open,
    Quit,
}
pub fn can_hide(ready: bool, hidden: bool, pending: bool, observed: u64, current: u64) -> bool {
    ready && !hidden && !pending && observed == current
}
fn menu_action(id: &str) -> Option<Action> {
    match id {
        OPEN_ID => Some(Action::Open),
        QUIT_ID => Some(Action::Quit),
        _ => None,
    }
}
pub fn poll() -> Option<Action> {
    let mut action = None;
    while let Ok(event) = TrayIconEvent::receiver().try_recv() {
        if matches!(event, TrayIconEvent::Click { id, button: MouseButton::Left,
            button_state: MouseButtonState::Up, .. } if id.as_ref() == TRAY_ID)
        {
            action = Some(Action::Open);
        }
    }
    while let Ok(event) = MenuEvent::receiver().try_recv() {
        if let Some(next) = menu_action(event.id.as_ref()) {
            action = Some(next);
        }
    }
    action
}

/// Called on Iced's window thread while the HWND is valid.
pub fn set_window_visible(window: &dyn iced::window::Window, visible: bool) -> Result<(), String> {
    use iced::window::raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsWindowVisible, SW_HIDE, SW_RESTORE, SetForegroundWindow, ShowWindow,
    };
    let handle = window.window_handle().map_err(|error| error.to_string())?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Err("Not a Windows window".into());
    };
    let hwnd = handle.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    unsafe {
        ShowWindow(hwnd, if visible { SW_RESTORE } else { SW_HIDE });
        if visible {
            SetForegroundWindow(hwnd);
        }
        if (IsWindowVisible(hwnd) != 0) != visible {
            return Err(if visible {
                "Unable to show window"
            } else {
                "Unable to hide window"
            }
            .into());
        }
    }
    Ok(())
}

/// Hide a visible window while remembering its previous visibility.
pub fn hide_for_capture(window: &dyn iced::window::Window) -> Result<bool, String> {
    use iced::window::raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible;
    let handle = window.window_handle().map_err(|error| error.to_string())?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Err("Not a Windows window".into());
    };
    let visible =
        unsafe { IsWindowVisible(handle.hwnd.get() as windows_sys::Win32::Foundation::HWND) != 0 };
    if visible {
        set_window_visible(window, false)?;
    }
    Ok(visible)
}

/// Show a hidden or minimized window without restoring an already maximized one.
pub fn raise_main_window(window: &dyn iced::window::Window) -> Result<(), String> {
    use iced::window::raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, IsWindowVisible, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
    };
    let handle = window.window_handle().map_err(|error| error.to_string())?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Err("Not a Windows window".into());
    };
    let hwnd = handle.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        } else if IsWindowVisible(hwnd) == 0 {
            ShowWindow(hwnd, SW_SHOW);
        }
        if IsWindowVisible(hwnd) == 0 {
            return Err("Unable to show window".into());
        }
        SetForegroundWindow(hwnd);
    }
    Ok(())
}

pub fn hide_main_window(window: &dyn iced::window::Window) -> Result<bool, String> {
    use iced::window::raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::UI::WindowsAndMessaging::IsZoomed;
    let handle = window.window_handle().map_err(|error| error.to_string())?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Err("Not a Windows window".into());
    };
    let was_maximized =
        unsafe { IsZoomed(handle.hwnd.get() as windows_sys::Win32::Foundation::HWND) != 0 };
    set_window_visible(window, false)?;
    Ok(was_maximized)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_our_tray_menu_ids_map_to_actions() {
        assert_eq!(menu_action(OPEN_ID), Some(Action::Open));
        assert_eq!(menu_action(QUIT_ID), Some(Action::Quit));
        assert_eq!(menu_action("other"), None);
    }
    #[test]
    fn embedded_png_decodes_as_window_icon() {
        assert!(window_icon().is_some());
    }
    #[test]
    fn hiding_requires_a_live_tray_and_a_current_minimize_result() {
        assert!(can_hide(true, false, false, 3, 3));
        assert!(!can_hide(false, false, false, 3, 3));
        assert!(!can_hide(true, false, false, 3, 4));
        assert!(!can_hide(true, true, false, 3, 3));
        assert!(!can_hide(true, false, true, 3, 3));
    }
    #[test]
    #[ignore = "creates a temporary Windows notification-area icon"]
    fn creates_and_stops_a_real_tray() {
        let tray = start().expect("the tray icon should initialize");
        std::thread::sleep(Duration::from_millis(250));
        assert!(tray.is_alive());
        drop(tray);
    }
}
