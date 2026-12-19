#![cfg(windows)]
use kutilities_window_manager::{Monitor, Window, Zone};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetWindowRect, SetLayeredWindowAttributes, LWA_ALPHA,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
    },
};
struct TestWindow(HWND);
impl Drop for TestWindow {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
#[test]
fn moves_own_invisible_window_to_real_monitor_zone() {
    if std::env::var_os("KUTILITIES_TEST_WINDOW_MOVE").is_none() {
        return;
    }
    let screens: Vec<Monitor> = kutilities_window_manager::monitors();
    assert!(!screens.is_empty(), "No displays detected");
    let class: Vec<u16> = "STATIC".encode_utf16().chain(Some(0)).collect();
    let title: Vec<u16> = "KUtilities Test".encode_utf16().chain(Some(0)).collect();
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_VISIBLE,
            -32000,
            -32000,
            200,
            200,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        )
    };
    assert!(!hwnd.is_null(), "Unable to create isolated test window");
    let _guard = TestWindow(hwnd);
    assert_ne!(
        unsafe { SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA) },
        0
    );
    let window = Window {
        handle: hwnd as usize as u64,
        pid: std::process::id(),
        title: "KUtilities Test".into(),
        x: 0,
        y: 0,
        width: 200,
        height: 200,
    };
    let zones = [
        Zone {
            x: 0,
            y: 0,
            width: 5000,
            height: 10000,
        },
        Zone {
            x: 0,
            y: 0,
            width: 6700,
            height: 10000,
        },
        Zone {
            x: 6700,
            y: 0,
            width: 3300,
            height: 10000,
        },
        Zone {
            x: 5000,
            y: 0,
            width: 5000,
            height: 5000,
        },
        Zone {
            x: 5000,
            y: 5000,
            width: 5000,
            height: 5000,
        },
        Zone {
            x: 2500,
            y: 0,
            width: 5000,
            height: 10000,
        },
        Zone {
            x: 0,
            y: 0,
            width: 10000,
            height: 5000,
        },
        Zone {
            x: 5000,
            y: 5000,
            width: 5000,
            height: 5000,
        },
    ];
    for screen in &screens {
        for zone in &zones {
            let expected = kutilities_window_manager::zone_bounds(screen, zone, 8).unwrap();
            kutilities_window_manager::place_zone(&window, &screen.id, zone, 8).unwrap();
            let mut actual = RECT::default();
            assert_ne!(unsafe { GetWindowRect(hwnd, &mut actual) }, 0);
            assert_eq!(
                (
                    actual.left,
                    actual.top,
                    actual.right - actual.left,
                    actual.bottom - actual.top
                ),
                expected,
                "Display {}",
                screen.id
            );
        }
    }
}
