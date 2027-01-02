//! A dedicated native selector thread; screen pixels are read only after selection.
use super::{Cancellation, MAX_PNG, Rect, selection};
use std::{
    cell::RefCell,
    io::Cursor,
    ptr::{null, null_mut},
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::{
            DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            SetThreadDpiAwarenessContext,
        },
        Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus},
        WindowsAndMessaging::*,
    },
};

pub(super) struct Dpi(DPI_AWARENESS_CONTEXT);
impl Dpi {
    pub(super) fn new() -> Result<Self, String> {
        let old =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if old.is_null() {
            Err("Cannot enable per-monitor DPI awareness for capture".into())
        } else {
            Ok(Self(old))
        }
    }
}
impl Drop for Dpi {
    fn drop(&mut self) {
        unsafe {
            SetThreadDpiAwarenessContext(self.0);
        }
    }
}

struct Picker {
    desktop: Rect,
    start: Option<(i32, i32)>,
    current: Option<(i32, i32)>,
    chosen: Option<Rect>,
    invalid: bool,
    mouse_capture: bool,
    cancel: Arc<Cancellation>,
    started: Instant,
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
fn point(value: LPARAM) -> (i32, i32) {
    let bits = value as usize;
    (
        (bits as u16 as i16) as i32,
        ((bits >> 16) as u16 as i16) as i32,
    )
}
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if msg == WM_NCCREATE {
            let create = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<Picker>;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let picker = &*ptr;
        match msg {
            WM_LBUTTONDOWN => {
                let p = point(lparam);
                let mouse_capture = {
                    let mut s = picker.borrow_mut();
                    s.start = Some(p);
                    s.current = Some(p);
                    s.invalid = false;
                    s.mouse_capture
                };
                if mouse_capture {
                    SetCapture(hwnd);
                }
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_MOUSEMOVE => {
                let changed = {
                    let mut s = picker.borrow_mut();
                    if s.start.is_some() {
                        s.current = Some(point(lparam));
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    InvalidateRect(hwnd, null(), 0);
                }
                0
            }
            WM_LBUTTONUP => {
                let (result, mouse_capture) = {
                    let mut s = picker.borrow_mut();
                    let result = s
                        .start
                        .take()
                        .map(|a| selection(s.desktop, a, point(lparam)));
                    (result, s.mouse_capture)
                };
                if mouse_capture {
                    ReleaseCapture();
                }
                match result {
                    Some(Ok(rect)) => {
                        picker.borrow_mut().chosen = Some(rect);
                        DestroyWindow(hwnd);
                    }
                    Some(Err(_)) => {
                        picker.borrow_mut().invalid = true;
                        InvalidateRect(hwnd, null(), 0);
                    }
                    None => {}
                }
                0
            }
            WM_RBUTTONDOWN | WM_CLOSE => {
                DestroyWindow(hwnd);
                0
            }
            WM_KEYDOWN if wparam == 0x1b => {
                DestroyWindow(hwnd);
                0
            }
            WM_TIMER => {
                let stop = {
                    let s = picker.borrow();
                    s.cancel.cancelled() || s.started.elapsed() >= Duration::from_secs(120)
                };
                if stop {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                let (start, current, invalid) = {
                    let s = picker.borrow();
                    (s.start, s.current, s.invalid)
                };
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut paint);
                if !dc.is_null() {
                    let mut area = RECT::default();
                    GetClientRect(hwnd, &mut area);
                    FillRect(dc, &area, GetStockObject(BLACK_BRUSH) as HBRUSH);
                    if let (Some(a), Some(b)) = (start, current) {
                        let border = RECT {
                            left: a.0.min(b.0),
                            top: a.1.min(b.1),
                            right: a.0.max(b.0),
                            bottom: a.1.max(b.1),
                        };
                        FrameRect(dc, &border, GetStockObject(WHITE_BRUSH) as HBRUSH);
                    }
                    SetBkMode(dc, TRANSPARENT as i32);
                    SetTextColor(dc, 0x00ffffff);
                    let label = if invalid {
                        "Select at least 8 × 8 pixels and at most 16 megapixels"
                    } else {
                        "Drag to select an area · Esc or right click to cancel"
                    };
                    let text = wide(label);
                    TextOutW(dc, 24, 24, text.as_ptr(), (text.len() - 1) as i32);
                }
                EndPaint(hwnd, &paint);
                0
            }
            WM_DESTROY => {
                KillTimer(hwnd, 1);
                PostQuitMessage(0);
                0
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn class() -> Result<Vec<u16>, String> {
    static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
    let name = wide(&format!("KUtilities.ScreenSelect.{}", std::process::id()));
    let result = REGISTERED.get_or_init(|| unsafe {
        let module = GetModuleHandleW(null());
        if module.is_null() {
            return Err("Cannot initialize screen selection".into());
        }
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: module,
            hCursor: LoadCursorW(null_mut(), IDC_CROSS),
            lpszClassName: name.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(format!(
                "Cannot register screen selector: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(())
    });
    result.clone()?;
    Ok(name)
}
fn choose(cancel: Arc<Cancellation>) -> Result<Option<Rect>, String> {
    if cancel.cancelled() {
        return Ok(None);
    }
    let _dpi = Dpi::new()?;
    let desktop = unsafe {
        Rect {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            width: GetSystemMetrics(SM_CXVIRTUALSCREEN).max(0) as u32,
            height: GetSystemMetrics(SM_CYVIRTUALSCREEN).max(0) as u32,
        }
    };
    // WM_MOUSE coordinates are signed 16-bit values in a window message.
    if desktop.width == 0 || desktop.height == 0 || desktop.width > 32767 || desktop.height > 32767
    {
        return Err("Virtual desktop dimensions are unsupported".into());
    }
    let name = class()?;
    let module = unsafe { GetModuleHandleW(null()) };
    let context = RefCell::new(Picker {
        desktop,
        start: None,
        current: None,
        chosen: None,
        invalid: false,
        mouse_capture: true,
        cancel,
        started: Instant::now(),
    });
    let title = wide("KUtilities screen selection");
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            desktop.x,
            desktop.y,
            desktop.width as i32,
            desktop.height as i32,
            null_mut(),
            null_mut(),
            module,
            (&context as *const RefCell<Picker>).cast(),
        )
    };
    if hwnd.is_null() {
        return Err(format!(
            "Cannot open screen selector: {}",
            std::io::Error::last_os_error()
        ));
    }
    unsafe {
        if SetLayeredWindowAttributes(hwnd, 0, 115, LWA_ALPHA) == 0
            || SetTimer(hwnd, 1, 100, None) == 0
        {
            DestroyWindow(hwnd);
            return Err("Cannot initialize screen selector".into());
        }
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        let mut message = MSG::default();
        loop {
            let code = GetMessageW(&mut message, null_mut(), 0, 0);
            if code == 0 {
                break;
            }
            if code < 0 {
                DestroyWindow(hwnd);
                return Err("Screen selection interrupted".into());
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    let chosen = context.borrow().chosen;
    Ok(chosen)
}

struct Gdi {
    screen: HDC,
    memory: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
}
impl Drop for Gdi {
    fn drop(&mut self) {
        unsafe {
            if !self.memory.is_null() && !self.previous.is_null() {
                SelectObject(self.memory, self.previous);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            if !self.memory.is_null() {
                DeleteDC(self.memory);
            }
            if !self.screen.is_null() {
                ReleaseDC(null_mut(), self.screen);
            }
        }
    }
}
fn encode_bgra(width: u32, height: u32, mut pixels: Vec<u8>) -> Result<Vec<u8>, String> {
    let count = u64::from(width) * u64::from(height);
    if count == 0 || count > super::MAX_PIXELS || count * 4 != pixels.len() as u64 {
        return Err("Invalid capture buffer".into());
    }
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
        px[3] = 255;
    }
    let image =
        image::RgbaImage::from_raw(width, height, pixels).ok_or("Invalid capture buffer")?;
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let bytes = out.into_inner();
    if bytes.len() > MAX_PNG {
        return Err("Captured image exceeds 24 MB; select a smaller area".into());
    }
    Ok(bytes)
}
fn capture(rect: Rect) -> Result<Vec<u8>, String> {
    unsafe {
        let mut gdi = Gdi {
            screen: GetDC(null_mut()),
            memory: null_mut(),
            bitmap: null_mut(),
            previous: null_mut(),
        };
        if gdi.screen.is_null() {
            return Err("Unable to access the screen".into());
        }
        gdi.memory = CreateCompatibleDC(gdi.screen);
        if gdi.memory.is_null() {
            return Err("Unable to create capture context".into());
        }
        gdi.bitmap = CreateCompatibleBitmap(gdi.screen, rect.width as i32, rect.height as i32);
        if gdi.bitmap.is_null() {
            return Err("Unable to create capture bitmap".into());
        }
        gdi.previous = SelectObject(gdi.memory, gdi.bitmap);
        if gdi.previous.is_null() || gdi.previous as isize == -1 {
            gdi.previous = null_mut();
            return Err("Unable to select capture bitmap".into());
        }
        if BitBlt(
            gdi.memory,
            0,
            0,
            rect.width as i32,
            rect.height as i32,
            gdi.screen,
            rect.x,
            rect.y,
            SRCCOPY | CAPTUREBLT,
        ) == 0
        {
            return Err("Screen capture failed".into());
        }
        let restored = SelectObject(gdi.memory, gdi.previous);
        if restored.is_null() || restored as isize == -1 {
            return Err("Unable to release capture bitmap".into());
        }
        gdi.previous = null_mut();
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = rect.width as i32;
        info.bmiHeader.biHeight = -(rect.height as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut pixels = vec![0u8; rect.width as usize * rect.height as usize * 4];
        if GetDIBits(
            gdi.memory,
            gdi.bitmap,
            0,
            rect.height,
            pixels.as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS,
        ) != rect.height as i32
        {
            return Err("Screen capture failed; protected or exclusive fullscreen content may not be capturable".into());
        }
        drop(gdi);
        encode_bgra(rect.width, rect.height, pixels)
    }
}
pub fn select_and_capture(cancel: Arc<Cancellation>) -> Result<Option<super::Captured>, String> {
    let worker = std::thread::Builder::new()
        .name("kutilities-screen-selector".into())
        .spawn(move || {
            let Some(rect) = choose(Arc::clone(&cancel))? else {
                return Ok(None);
            };
            // Allow Windows to remove the selector before reading desktop pixels.
            std::thread::sleep(Duration::from_millis(180));
            if cancel.cancelled() {
                return Ok(None);
            }
            let _dpi = Dpi::new()?;
            capture(rect).map(|png| Some(super::Captured { rect, png }))
        })
        .map_err(|e| format!("Cannot start screen selector: {e}"))?;
    worker
        .join()
        .map_err(|_| "Screen selector failed".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synthetic_bgra_encodes_correct_channels_and_alpha() {
        let png = encode_bgra(1, 1, vec![1, 2, 3, 0]).unwrap();
        let image = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(image.get_pixel(0, 0).0, [3, 2, 1, 255]);
        assert!(encode_bgra(2, 2, vec![0; 4]).is_err());
    }
    #[test]
    fn cancelled_capture_never_opens_a_selector() {
        let cancel = Arc::new(Cancellation::default());
        cancel.cancel();
        assert!(select_and_capture(cancel).unwrap().is_none());
    }
    #[test]
    fn hidden_selector_processes_drag_without_reading_the_screen() {
        let name = class().unwrap();
        let context = RefCell::new(Picker {
            desktop: Rect {
                x: -500,
                y: -100,
                width: 500,
                height: 300,
            },
            start: None,
            current: None,
            chosen: None,
            invalid: false,
            mouse_capture: false,
            cancel: Arc::new(Cancellation::default()),
            started: Instant::now(),
        });
        let title = wide("KUtilities hidden picker test");
        let instance = unsafe { GetModuleHandleW(null()) };
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                name.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                500,
                300,
                null_mut(),
                null_mut(),
                instance,
                (&context as *const RefCell<Picker>).cast(),
            )
        };
        assert!(!hwnd.is_null());
        let pos = |x: u16, y: u16| -> LPARAM { (u32::from(x) | (u32::from(y) << 16)) as LPARAM };
        unsafe {
            SendMessageW(hwnd, WM_LBUTTONDOWN, 0, pos(20, 30));
            SendMessageW(hwnd, WM_LBUTTONUP, 0, pos(140, 100));
        }
        assert_eq!(
            context.borrow().chosen,
            Some(Rect {
                x: -480,
                y: -70,
                width: 120,
                height: 70
            })
        );
        let mut message = MSG::default();
        unsafe {
            PeekMessageW(&mut message, null_mut(), WM_QUIT, WM_QUIT, PM_REMOVE);
        }
    }
}
