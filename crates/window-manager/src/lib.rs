use serde::{Deserialize, Serialize};
#[derive(Clone, Serialize, Deserialize)]
pub struct Window {
    pub handle: u64,
    pub pid: u32,
    pub title: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Zone {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Monitor {
    pub id: String,
    pub primary: bool,
    pub screen_width: i32,
    pub screen_height: i32,
    pub work_left: i32,
    pub work_top: i32,
    pub work_width: i32,
    pub work_height: i32,
}
/// Normalized coordinates use basis points; work-area coordinates may be negative.
pub fn zone_bounds(
    monitor: &Monitor,
    zone: &Zone,
    gap: u32,
) -> Result<(i32, i32, i32, i32), String> {
    if zone.width == 0
        || zone.height == 0
        || zone.x > 10000
        || zone.y > 10000
        || zone.width > 10000
        || zone.height > 10000
        || zone.x + zone.width > 10000
        || zone.y + zone.height > 10000
        || gap > 64
        || monitor.work_width <= 0
        || monitor.work_height <= 0
    {
        return Err("Invalid zone geometry".into());
    }
    let left = monitor.work_left as i64 + (monitor.work_width as i64 * zone.x as i64) / 10000;
    let top = monitor.work_top as i64 + (monitor.work_height as i64 * zone.y as i64) / 10000;
    let right = monitor.work_left as i64
        + (monitor.work_width as i64 * (zone.x + zone.width) as i64) / 10000;
    let bottom = monitor.work_top as i64
        + (monitor.work_height as i64 * (zone.y + zone.height) as i64) / 10000;
    let before = (gap / 2) as i64;
    let after = (gap - gap / 2) as i64;
    let (x, y, w, h) = (
        left + before,
        top + before,
        right - left - before - after,
        bottom - top - before - after,
    );
    if w < 32 || h < 32 {
        return Err("Zone is too small on this display".into());
    }
    Ok((
        i32::try_from(x).map_err(|_| "Coordinate overflow")?,
        i32::try_from(y).map_err(|_| "Coordinate overflow")?,
        i32::try_from(w).map_err(|_| "Width overflow")?,
        i32::try_from(h).map_err(|_| "Height overflow")?,
    ))
}
#[cfg(windows)]
mod platform {
    use super::*;
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, RECT},
        Graphics::Gdi::{
            EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO,
            MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
            IsWindow, IsWindowVisible, IsZoomed, SetWindowPos, ShowWindow, SWP_NOACTIVATE,
            SWP_NOZORDER, SW_RESTORE,
        },
    };
    unsafe extern "system" fn callback(hwnd: HWND, data: LPARAM) -> i32 {
        // SAFETY: EnumWindows supplies hwnd and list() passes a live Vec pointer as data.
        unsafe {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return 1;
        }
        let mut text = [0u16; 512];
        let len = GetWindowTextW(hwnd, text.as_mut_ptr(), text.len() as i32);
        if len <= 0 {
            return 1;
        }
        let title = String::from_utf16_lossy(&text[..len as usize]);
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return 1;
        }
        if rect.right - rect.left <= 0 || rect.bottom - rect.top <= 0 {
            return 1;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let out = &mut *(data as *mut Vec<Window>);
        out.push(Window {
            handle: hwnd as usize as u64,
            pid,
            title,
            x: rect.left,
            y: rect.top,
            width: rect.right - rect.left,
            height: rect.bottom - rect.top,
        });
        1
        }
    }
    pub fn list() -> Vec<Window> {
        let mut out = Vec::new();
        unsafe {
            EnumWindows(Some(callback), &mut out as *mut _ as isize);
        }
        out
    }
    unsafe extern "system" fn monitor_callback(
        handle: HMONITOR,
        _dc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> i32 {
        // SAFETY: EnumDisplayMonitors supplies the handle and monitors() passes a live Vec.
        unsafe {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(handle, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO) == 0 {
            return 1;
        }
        let end = info
            .szDevice
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(info.szDevice.len());
        let id = String::from_utf16_lossy(&info.szDevice[..end]);
        let screen = info.monitorInfo.rcMonitor;
        let work = info.monitorInfo.rcWork;
        let out = &mut *(data as *mut Vec<Monitor>);
        out.push(Monitor {
            id,
            primary: info.monitorInfo.dwFlags & 1 != 0,
            screen_width: screen.right - screen.left,
            screen_height: screen.bottom - screen.top,
            work_left: work.left,
            work_top: work.top,
            work_width: work.right - work.left,
            work_height: work.bottom - work.top,
        });
        1
        }
    }
    pub fn monitors() -> Vec<Monitor> {
        let mut out: Vec<Monitor> = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                Some(monitor_callback),
                &mut out as *mut _ as isize,
            );
        }
        out.sort_by(|a, b| {
            b.primary
                .cmp(&a.primary)
                .then(a.work_left.cmp(&b.work_left))
                .then(a.work_top.cmp(&b.work_top))
        });
        out
    }
    pub fn place_zone(
        window: &Window,
        monitor_id: &str,
        zone: &Zone,
        gap: u32,
    ) -> Result<(), String> {
        let hwnd = valid(window)?;
        let monitor = monitors()
            .into_iter()
            .find(|m| m.id == monitor_id)
            .ok_or("Display is no longer available")?;
        let (x, y, width, height) = zone_bounds(&monitor, zone, gap)?;
        unsafe {
            if IsIconic(hwnd) != 0 || IsZoomed(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
        }
        if unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        } == 0
        {
            return Err("Windows could not move the window".into());
        }
        Ok(())
    }
    fn valid(window: &Window) -> Result<HWND, String> {
        let hwnd = window.handle as usize as HWND;
        let mut pid = 0;
        unsafe {
            if IsWindow(hwnd) == 0 || IsWindowVisible(hwnd) == 0 {
                return Err("Window is no longer available".into());
            }
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        if pid != window.pid {
            return Err("Window was replaced; refresh the list".into());
        }
        Ok(hwnd)
    }
    pub fn place(window: &Window, layout: &str) -> Result<(), String> {
        let hwnd = valid(window)?;
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return Err("Cannot determine monitor".into());
            }
        }
        let r = info.rcWork;
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        let (x, y, width, height) = match layout {
            "left" => (r.left, r.top, w / 2, h),
            "right" => (r.left + w / 2, r.top, w - w / 2, h),
            "top" => (r.left, r.top, w, h / 2),
            "bottom" => (r.left, r.top + h / 2, w, h - h / 2),
            "full" => (r.left, r.top, w, h),
            _ => return Err("Unknown layout".into()),
        };
        unsafe {
            if IsZoomed(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
        }
        if unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        } == 0
        {
            return Err("Windows could not move the window".into());
        }
        Ok(())
    }
    pub fn restore(window: &Window) -> Result<(), String> {
        let hwnd = valid(window)?;
        if window.width <= 0 || window.height <= 0 {
            return Err("Invalid size".into());
        }
        unsafe {
            if IsZoomed(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
        }
        if unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                window.x,
                window.y,
                window.width,
                window.height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        } == 0
        {
            return Err("Could not restore window".into());
        }
        Ok(())
    }
}
#[cfg(windows)]
pub use platform::{list, monitors, place, place_zone, restore};
#[cfg(not(windows))]
pub fn list() -> Vec<Window> {
    Vec::new()
}
#[cfg(not(windows))]
pub fn place(_: &Window, _: &str) -> Result<(), String> {
    Err("Windows only".into())
}
#[cfg(not(windows))]
pub fn restore(_: &Window) -> Result<(), String> {
    Err("Windows only".into())
}

#[cfg(not(windows))]
pub fn monitors() -> Vec<Monitor> {
    Vec::new()
}
#[cfg(not(windows))]
pub fn place_zone(_: &Window, _: &str, _: &Zone, _: u32) -> Result<(), String> {
    Err("Windows only".into())
}
#[cfg(test)]
mod zone_tests {
    use super::*;
    fn screen() -> Monitor {
        Monitor {
            id: "test".into(),
            primary: false,
            screen_width: 1920,
            screen_height: 1080,
            work_left: -1920,
            work_top: 40,
            work_width: 1920,
            work_height: 1040,
        }
    }
    #[test]
    fn maps_zones_on_negative_coordinates_and_gaps() {
        let m = screen();
        let left = Zone {
            x: 0,
            y: 0,
            width: 5000,
            height: 10000,
        };
        let right = Zone {
            x: 5000,
            y: 0,
            width: 5000,
            height: 10000,
        };
        assert_eq!(zone_bounds(&m, &left, 0).unwrap(), (-1920, 40, 960, 1040));
        assert_eq!(zone_bounds(&m, &right, 10).unwrap(), (-955, 45, 950, 1030));
    }
    #[test]
    fn rejects_invalid_or_too_small_zones() {
        let m = screen();
        assert!(zone_bounds(
            &m,
            &Zone {
                x: 9000,
                y: 0,
                width: 2000,
                height: 10000
            },
            0
        )
        .is_err());
        assert!(zone_bounds(
            &m,
            &Zone {
                x: 0,
                y: 0,
                width: 1,
                height: 10000
            },
            0
        )
        .is_err());
        assert!(zone_bounds(
            &m,
            &Zone {
                x: 0,
                y: 0,
                width: 10000,
                height: 10000
            },
            65
        )
        .is_err());
    }
}
