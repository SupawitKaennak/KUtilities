//! Operating-system input and timer integration.
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::POINT,
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, INPUT, INPUT_0, INPUT_MOUSE, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
            MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
            MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, SendInput, keybd_event,
        },
        WindowsAndMessaging::{GetCursorPos, SetCursorPos},
    },
};

// Restore the previous timer request as soon as the clicker stops.
pub(super) struct TimerResolution {
    #[cfg(windows)]
    active: bool,
}
impl TimerResolution {
    pub(super) fn for_interval(interval_ms: u64) -> Self {
        #[cfg(windows)]
        {
            Self {
                active: interval_ms < 16
                    && unsafe { windows_sys::Win32::Media::timeBeginPeriod(1) } == 0,
            }
        }
        #[cfg(not(windows))]
        {
            let _ = interval_ms;
            Self {}
        }
    }
}
#[cfg(windows)]
impl Drop for TimerResolution {
    fn drop(&mut self) {
        if self.active {
            unsafe {
                windows_sys::Win32::Media::timeEndPeriod(1);
            }
        }
    }
}
#[cfg(windows)]
pub(super) fn pressed(code: i32) -> bool {
    unsafe { GetAsyncKeyState(code) < 0 }
}
#[cfg(windows)]
pub(super) fn cursor() -> Option<(i32, i32)> {
    let mut p = POINT { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut p) } != 0 {
        Some((p.x, p.y))
    } else {
        None
    }
}
#[cfg(windows)]
pub(super) fn move_cursor(x: i32, y: i32) {
    unsafe {
        SetCursorPos(x, y);
    }
}
#[cfg(windows)]
pub(super) fn send_key(key: u8, down: bool) {
    let extended = matches!(key, 33..=40 | 45 | 46 | 91 | 92 | 163 | 165);
    let flags =
        if down { 0 } else { KEYEVENTF_KEYUP } | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 };
    unsafe {
        keybd_event(key, 0, flags, crate::SYNTHETIC_INPUT_TAG);
    }
}
#[cfg(windows)]
pub(super) fn mouse_button(button: u8, down: bool) -> Result<(), String> {
    let flag = match (button, down) {
        (1, true) => MOUSEEVENTF_LEFTDOWN,
        (1, false) => MOUSEEVENTF_LEFTUP,
        (2, true) => MOUSEEVENTF_RIGHTDOWN,
        (2, false) => MOUSEEVENTF_RIGHTUP,
        (4, true) => MOUSEEVENTF_MIDDLEDOWN,
        (4, false) => MOUSEEVENTF_MIDDLEUP,
        _ => return Err("Unsupported mouse button".into()),
    };
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flag,
                dwExtraInfo: crate::SYNTHETIC_INPUT_TAG,
                ..Default::default()
            },
        },
    };
    if unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) } == 1 {
        Ok(())
    } else {
        Err("Windows ไม่รับคำสั่งเมาส์ ตรวจสอบสิทธิ์ของโปรแกรมปลายทาง".into())
    }
}
#[cfg(windows)]
pub(super) fn click(right: bool) -> Result<(), String> {
    let (down, up) = if right {
        (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
    } else {
        (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
    };
    let input = |flag| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flag,
                dwExtraInfo: crate::SYNTHETIC_INPUT_TAG,
                ..Default::default()
            },
        },
    };
    let pair = [input(down), input(up)];
    let sent = unsafe { SendInput(2, pair.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
    if sent == 2 {
        Ok(())
    } else {
        if sent == 1 {
            unsafe {
                SendInput(1, &pair[1], std::mem::size_of::<INPUT>() as i32);
            }
        }
        Err("Windows ไม่รับคำสั่งคลิก ตรวจสอบสิทธิ์ของโปรแกรมปลายทาง".into())
    }
}
#[cfg(not(windows))]
pub(super) fn pressed(_: i32) -> bool {
    false
}
#[cfg(not(windows))]
pub(super) fn cursor() -> Option<(i32, i32)> {
    None
}
#[cfg(not(windows))]
pub(super) fn move_cursor(_: i32, _: i32) {}
#[cfg(not(windows))]
pub(super) fn send_key(_: u8, _: bool) {}
#[cfg(not(windows))]
pub(super) fn mouse_button(_: u8, _: bool) -> Result<(), String> {
    Err("Windows only".into())
}
#[cfg(not(windows))]
pub(super) fn click(_: bool) -> Result<(), String> {
    Err("Windows only".into())
}
