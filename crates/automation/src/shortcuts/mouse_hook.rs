use super::Shortcut;

/// Returns the virtual input code, state, and whether it is a momentary wheel pulse.
pub fn accept_input(flags: u32, injected_flag: u32, extra: usize) -> bool {
    flags & injected_flag == 0 || extra != crate::SYNTHETIC_INPUT_TAG
}
pub fn decode_mouse_input(
    message: u32,
    data: u32,
    flags: u32,
    extra: usize,
) -> Option<(u16, bool, bool)> {
    if !accept_input(flags, 1, extra) {
        return None;
    }
    let (key, down, pulse) = match message {
        0x201 => (1, true, false),
        0x202 => (1, false, false),
        0x204 => (2, true, false),
        0x205 => (2, false, false),
        0x207 => (4, true, false),
        0x208 => (4, false, false),
        0x20b | 0x20c => {
            let key = match data >> 16 {
                1 => 5,
                2 => 6,
                _ => return None,
            };
            (key, message == 0x20b, false)
        }
        0x20a => {
            let delta = (data >> 16) as u16 as i16;
            if delta == 0 {
                return None;
            };
            (if delta > 0 { 256 } else { 257 }, true, true)
        }
        _ => return None,
    };
    Some((key, down, pulse))
}

// Evaluate after applying the current event, since low-level hooks run before
// GetAsyncKeyState has incorporated it. Release resets the latch.
fn chord_event(
    keys: &[u16],
    latched: &mut bool,
    key: u16,
    down: bool,
    pressed: impl Fn(u16) -> bool,
) -> bool {
    let generic = match key {
        160 | 161 => 16,
        162 | 163 => 17,
        164 | 165 => 18,
        _ => key,
    };
    if !keys.contains(&key) && !keys.contains(&generic) {
        return false;
    }
    let all = keys.iter().all(|&candidate| {
        if candidate == key || candidate == generic {
            down
        } else {
            pressed(candidate)
        }
    });
    if !all {
        *latched = false;
        return false;
    }
    if *latched {
        return false;
    }
    *latched = true;
    down
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::cell::RefCell;
    use windows_sys::Win32::{
        Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM},
        System::Threading::GetCurrentThreadId,
        UI::{
            Input::KeyboardAndMouse::GetAsyncKeyState,
            WindowsAndMessaging::{
                CallNextHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, MSLLHOOKSTRUCT,
                PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL,
                WH_MOUSE_LL, WM_APP,
            },
        },
    };
    pub const MOUSE_SHORTCUT_MESSAGE: u32 = WM_APP + 0x47;
    thread_local! {
        static BINDINGS: RefCell<Vec<(Shortcut, bool)>> = const { RefCell::new(Vec::new()) };
        static HID_HELD: RefCell<std::collections::HashSet<super::super::raw_hid::HidButton>> = RefCell::new(std::collections::HashSet::new());
    }
    fn dispatch(key: u16, down: bool) {
        if super::super::shortcut_capture::capture_active() {
            BINDINGS.with(|v| {
                for (_, latched) in v.borrow_mut().iter_mut() {
                    *latched = false;
                }
            });
            return;
        }
        BINDINGS.with(|bindings| {
            for (index, (shortcut, latched)) in bindings.borrow_mut().iter_mut().enumerate() {
                if shortcut
                    .hid
                    .is_some_and(|button| !HID_HELD.with(|v| v.borrow().contains(&button)))
                {
                    *latched = false;
                    continue;
                }
                if chord_event(&shortcut.codes(), latched, key, down, |k| {
                    k < 256 && unsafe { GetAsyncKeyState(k as i32) < 0 }
                }) {
                    unsafe {
                        PostThreadMessageW(
                            GetCurrentThreadId(),
                            MOUSE_SHORTCUT_MESSAGE,
                            index + 1,
                            0,
                        );
                    }
                }
            }
        });
    }
    pub fn handle_hid(event: super::super::raw_hid::HidEvent) {
        HID_HELD.with(|held| {
            if event.down {
                held.borrow_mut().insert(event.button);
            } else {
                held.borrow_mut().remove(&event.button);
            }
        });
        if super::super::shortcut_capture::capture_active() {
            BINDINGS.with(|v| {
                for (_, latched) in v.borrow_mut().iter_mut() {
                    *latched = false;
                }
            });
            return;
        }
        BINDINGS.with(|bindings| {
            for (index, (shortcut, latched)) in bindings.borrow_mut().iter_mut().enumerate() {
                if shortcut.hid != Some(event.button) {
                    continue;
                }
                if !event.down {
                    *latched = false;
                    continue;
                }
                let all = shortcut
                    .codes()
                    .iter()
                    .all(|&key| key < 256 && unsafe { GetAsyncKeyState(key as i32) < 0 });
                if all && !*latched {
                    *latched = true;
                    unsafe {
                        PostThreadMessageW(
                            GetCurrentThreadId(),
                            MOUSE_SHORTCUT_MESSAGE,
                            index + 1,
                            0,
                        );
                    }
                }
            }
        });
    }
    unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 && lparam != 0 {
            let event = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            if accept_input(event.flags, 0x10, event.dwExtraInfo) && event.vkCode < 256 {
                match wparam as u32 {
                    0x100 | 0x104 => dispatch(event.vkCode as u16, true),
                    0x101 | 0x105 => dispatch(event.vkCode as u16, false),
                    _ => {}
                }
            }
        }
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    }
    unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 && lparam != 0 {
            let event = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
            if let Some((key, down, pulse)) = decode_mouse_input(
                wparam as u32,
                event.mouseData,
                event.flags,
                event.dwExtraInfo,
            ) {
                dispatch(key, down);
                if pulse {
                    dispatch(key, false);
                }
            }
        }
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    }
    pub struct MouseHook {
        keyboard: HHOOK,
        mouse: HHOOK,
    }
    impl MouseHook {
        pub fn install(keys: &[Shortcut]) -> Result<Option<Self>, String> {
            BINDINGS.with(|v| *v.borrow_mut() = keys.iter().map(|s| (*s, false)).collect());
            let keyboard = unsafe {
                SetWindowsHookExW(
                    WH_KEYBOARD_LL,
                    Some(keyboard_hook),
                    std::ptr::null_mut() as HINSTANCE,
                    0,
                )
            };
            if keyboard.is_null() {
                return Err(format!(
                    "ไม่สามารถเปิดปุ่มลัดคีย์บอร์ด: {}",
                    std::io::Error::last_os_error()
                ));
            }
            let mouse = unsafe {
                SetWindowsHookExW(
                    WH_MOUSE_LL,
                    Some(mouse_hook),
                    std::ptr::null_mut() as HINSTANCE,
                    0,
                )
            };
            if mouse.is_null() {
                unsafe {
                    UnhookWindowsHookEx(keyboard);
                }
                return Err(format!(
                    "ไม่สามารถเปิดปุ่มลัดเมาส์: {}",
                    std::io::Error::last_os_error()
                ));
            }
            Ok(Some(Self { keyboard, mouse }))
        }
    }
    impl Drop for MouseHook {
        fn drop(&mut self) {
            unsafe {
                UnhookWindowsHookEx(self.keyboard);
                UnhookWindowsHookEx(self.mouse);
            }
            BINDINGS.with(|v| v.borrow_mut().clear());
            HID_HELD.with(|v| v.borrow_mut().clear());
        }
    }
}
#[cfg(windows)]
pub use windows::{MOUSE_SHORTCUT_MESSAGE, MouseHook, handle_hid};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chord_latches_until_a_key_is_released_and_supports_mouse() {
        let mut latched = false;
        let keys = [17, 65, 5];
        let pressed = |key| [17, 65].contains(&key);
        assert!(chord_event(&keys, &mut latched, 5, true, pressed));
        assert!(!chord_event(&keys, &mut latched, 5, true, pressed));
        assert!(!chord_event(&keys, &mut latched, 5, false, pressed));
        assert!(chord_event(&keys, &mut latched, 5, true, pressed));
        let mut other = false;
        assert!(chord_event(&keys, &mut other, 65, true, |key| [17, 5].contains(&key)));
        let mut generic = false;
        assert!(chord_event(&[17, 65], &mut generic, 162, true, |key| key == 65));
    }
    #[test]
    fn decodes_mouse_and_rejects_injected_or_empty_wheel_events() {
        assert_eq!(decode_mouse_input(0x201, 0, 0, 0), Some((1, true, false)));
        assert_eq!(
            decode_mouse_input(0x20b, 1 << 16, 0, 0),
            Some((5, true, false))
        );
        assert_eq!(
            decode_mouse_input(0x20c, 2 << 16, 0, 0),
            Some((6, false, false))
        );
        assert_eq!(
            decode_mouse_input(0x20a, 120 << 16, 0, 0),
            Some((256, true, true))
        );
        assert_eq!(
            decode_mouse_input(0x20a, (u16::MAX as u32) << 16, 0, 0),
            Some((257, true, true))
        );
        assert_eq!(decode_mouse_input(0x20a, 0, 0, 0), None);
        assert_eq!(
            decode_mouse_input(0x201, 0, 1, crate::SYNTHETIC_INPUT_TAG),
            None
        );
        assert_eq!(decode_mouse_input(0x201, 0, 1, 123), Some((1, true, false)));
        assert!(!accept_input(0x10, 0x10, crate::SYNTHETIC_INPUT_TAG));
        assert!(accept_input(0x10, 0x10, 123));
    }
    #[test]
    fn wheel_shortcuts_fire_for_each_scroll_tick() {
        let mut latched = false;
        let keys = [17, 256];
        let pressed = |key| key == 17;
        assert!(chord_event(&keys, &mut latched, 256, true, pressed));
        assert!(!chord_event(&keys, &mut latched, 256, false, pressed));
        assert!(chord_event(&keys, &mut latched, 256, true, pressed));
        assert!(!chord_event(&keys, &mut latched, 257, true, pressed));
    }
}
