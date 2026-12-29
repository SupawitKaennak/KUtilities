#![cfg(windows)]
use kutilities_window_manager::{Monitor, Window, Zone};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS},
    UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2},
    UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetWindowRect, SetLayeredWindowAttributes, LWA_ALPHA,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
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

#[test]
fn aligns_visible_frame_to_work_area_on_each_monitor() {
    if std::env::var_os("KUTILITIES_TEST_WINDOW_MOVE").is_none() { return; }
    let old_dpi = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    assert!(!old_dpi.is_null());
    let class: Vec<u16> = "STATIC".encode_utf16().chain(Some(0)).collect();
    let title: Vec<u16> = "KUtilities frame test".encode_utf16().chain(Some(0)).collect();
    let hwnd = unsafe { CreateWindowExW(
        WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, class.as_ptr(), title.as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_VISIBLE, -32000, -32000, 400, 300,
        std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null(),
    ) };
    assert!(!hwnd.is_null());
    let _guard = TestWindow(hwnd);
    assert_ne!(unsafe { SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA) }, 0);
    let window = Window { handle: hwnd as usize as u64, pid: std::process::id(), title: "KUtilities frame test".into(), x: 0, y: 0, width: 400, height: 300 };
    for screen in kutilities_window_manager::monitors() {
        for zone in [Zone { x: 0, y: 0, width: 5000, height: 10000 }, Zone { x: 5000, y: 0, width: 5000, height: 10000 }] {
            for gap in [0, 8] {
            let expected = kutilities_window_manager::zone_bounds(&screen, &zone, gap).unwrap();
            kutilities_window_manager::place_zone(&window, &screen.id, &zone, gap).unwrap();
            let mut frame = RECT::default();
            assert!(unsafe { DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut frame as *mut RECT as *mut _, std::mem::size_of::<RECT>() as u32) } >= 0);
            assert_eq!((frame.left, frame.top, frame.right - frame.left, frame.bottom - frame.top), expected, "visible bounds on {} with gap {}", screen.id, gap);
            }
        }
    }
    unsafe { SetThreadDpiAwarenessContext(old_dpi); }
}
