use super::Shortcut;

/// Translate only genuine button-down events. Simulated playback must never trigger shortcuts.
fn mouse_shortcut_index(keys: &[Shortcut], message: u32, data: u32, flags: u32, modifiers: u32) -> Option<usize> {
    const INJECTED: u32 = 1;
    if flags & INJECTED != 0 { return None; }
    let key = match message {
        0x0201 => 1, // left
        0x0204 => 2, // right
        0x0207 => 4, // middle
        0x020b => match data >> 16 { 1 => 5, 2 => 6, _ => return None },
        _ => return None,
    };
    keys.iter().position(|shortcut| shortcut.key == key && shortcut.modifiers == modifiers)
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::cell::RefCell;
    use windows_sys::Win32::{Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM}, System::Threading::GetCurrentThreadId, UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::{CallNextHookEx, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK, HC_ACTION, MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_APP}}};
    pub const MOUSE_SHORTCUT_MESSAGE: u32 = WM_APP + 0x47;
    thread_local! { static BINDINGS: RefCell<Vec<Shortcut>> = const { RefCell::new(Vec::new()) }; }

    unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 && lparam != 0 {
            let event = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
            let down = |key| unsafe { GetAsyncKeyState(key) < 0 };
            let modifiers = u32::from(down(0x12)) | (u32::from(down(0x11)) << 1) | (u32::from(down(0x10)) << 2);
            let index = BINDINGS.with(|bindings| mouse_shortcut_index(&bindings.borrow(), wparam as u32, event.mouseData, event.flags, modifiers));
            if let Some(index) = index {
                unsafe { PostThreadMessageW(GetCurrentThreadId(), MOUSE_SHORTCUT_MESSAGE, index + 1, 0); }
            }
        }
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    }
    pub struct MouseHook(HHOOK);
    impl MouseHook {
        pub fn install(keys: &[Shortcut]) -> Result<Option<Self>, String> {
            if !keys.iter().any(|key| key.is_mouse()) { return Ok(None); }
            BINDINGS.with(|bindings| *bindings.borrow_mut() = keys.to_vec());
            let handle = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(hook), std::ptr::null_mut() as HINSTANCE, 0) };
            if handle.is_null() {
                BINDINGS.with(|bindings| bindings.borrow_mut().clear());
                return Err(format!("ไม่สามารถเปิดปุ่มลัดเมาส์: {}", std::io::Error::last_os_error()));
            }
            Ok(Some(Self(handle)))
        }
    }
    impl Drop for MouseHook {
        fn drop(&mut self) {
            unsafe { UnhookWindowsHookEx(self.0); }
            BINDINGS.with(|bindings| bindings.borrow_mut().clear());
        }
    }
}
#[cfg(windows)]
pub(super) use windows::{MouseHook, MOUSE_SHORTCUT_MESSAGE};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mouse_buttons_modifiers_and_injected_input_are_distinguished() {
        let keys = [Shortcut{key:1,modifiers:0}, Shortcut{key:5,modifiers:2}, Shortcut{key:6,modifiers:0}, Shortcut{key:4,modifiers:0}];
        assert_eq!(mouse_shortcut_index(&keys, 0x201, 0, 0, 0), Some(0));
        assert_eq!(mouse_shortcut_index(&keys, 0x20b, 1 << 16, 0, 2), Some(1));
        assert_eq!(mouse_shortcut_index(&keys, 0x20b, 2 << 16, 0, 0), Some(2));
        assert_eq!(mouse_shortcut_index(&keys, 0x207, 0, 0, 0), Some(3));
        assert_eq!(mouse_shortcut_index(&keys, 0x20b, 1 << 16, 0, 0), None);
        assert_eq!(mouse_shortcut_index(&keys, 0x201, 0, 1, 0), None);
        assert_eq!(mouse_shortcut_index(&keys, 0x202, 0, 0, 0), None);
    }
}
