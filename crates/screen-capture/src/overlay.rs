//! Click-through translated layer with separate native close and retry controls.
use crate::{MAX_PIXELS, MAX_PNG, Rect};
use std::{
    cell::RefCell,
    io::Cursor,
    ptr::{null, null_mut},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Close,
    Retry,
}
pub struct Handle {
    cancel: Arc<AtomicBool>,
    alive: Arc<AtomicBool>,
    events: Mutex<mpsc::Receiver<Event>>,
}
impl Handle {
    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Release);
    }
    pub fn alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }
    pub fn poll(&self) -> Option<Event> {
        self.events.lock().ok()?.try_recv().ok()
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        self.stop();
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
struct Controls {
    events: mpsc::SyncSender<Event>,
    cancel: Arc<AtomicBool>,
    sent: bool,
}
unsafe extern "system" fn controls_proc(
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
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<Controls>;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let state = &*ptr;
        let event = match msg {
            WM_COMMAND => match (wparam as usize & 0xffff) as u16 {
                101 => Some(Event::Retry),
                102 => Some(Event::Close),
                _ => None,
            },
            WM_CLOSE => Some(Event::Close),
            _ => None,
        };
        if let Some(event) = event {
            {
                let mut state = state.borrow_mut();
                if !state.sent {
                    let _ = state.events.try_send(event);
                    state.sent = true;
                }
            }
            DestroyWindow(hwnd);
            return 0;
        }
        match msg {
            WM_TIMER => {
                let stop = state.borrow().cancel.load(Ordering::Acquire);
                if stop {
                    DestroyWindow(hwnd);
                }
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
fn classes() -> Result<(Vec<u16>, Vec<u16>), String> {
    static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
    let image = wide(&format!("KUtilities.OcrImage.{}", std::process::id()));
    let controls = wide(&format!("KUtilities.OcrControls.{}", std::process::id()));
    REGISTERED
        .get_or_init(|| unsafe {
            let instance = GetModuleHandleW(null());
            if instance.is_null() {
                return Err("Cannot initialize overlay".into());
            }
            let image_class = WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: instance,
                lpszClassName: image.as_ptr(),
                ..Default::default()
            };
            let control_class = WNDCLASSW {
                lpfnWndProc: Some(controls_proc),
                hInstance: instance,
                lpszClassName: controls.as_ptr(),
                hbrBackground: GetStockObject(LTGRAY_BRUSH) as HBRUSH,
                ..Default::default()
            };
            if RegisterClassW(&image_class) == 0 || RegisterClassW(&control_class) == 0 {
                return Err(format!(
                    "Cannot register overlay windows: {}",
                    std::io::Error::last_os_error()
                ));
            }
            Ok(())
        })
        .clone()?;
    Ok((image, controls))
}
struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() && IsWindow(self.0) != 0 {
                DestroyWindow(self.0);
            }
        }
    }
}
struct Surface {
    screen: HDC,
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            if !self.dc.is_null() && !self.previous.is_null() {
                SelectObject(self.dc, self.previous);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
            if !self.screen.is_null() {
                ReleaseDC(null_mut(), self.screen);
            }
        }
    }
}
fn premultiply(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        let a = u16::from(p[3]);
        let r = (u16::from(p[0]) * a + 127) / 255;
        let g = (u16::from(p[1]) * a + 127) / 255;
        let b = (u16::from(p[2]) * a + 127) / 255;
        p[0] = b as u8;
        p[1] = g as u8;
        p[2] = r as u8;
    }
}
fn decode(rect: Rect, png: &[u8]) -> Result<Vec<u8>, String> {
    if png.is_empty()
        || png.len() > MAX_PNG
        || rect.width == 0
        || rect.height == 0
        || u64::from(rect.width) * u64::from(rect.height) > MAX_PIXELS
        || rect.width > i32::MAX as u32
        || rect.height > i32::MAX as u32
    {
        return Err("Invalid overlay dimensions or image".into());
    }
    let reader = image::ImageReader::new(Cursor::new(png))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    if reader
        .into_dimensions()
        .map_err(|_| "Invalid overlay image")?
        != (rect.width, rect.height)
    {
        return Err("Overlay dimensions do not match the selection".into());
    }
    let mut pixels = image::load_from_memory(png)
        .map_err(|_| "Invalid overlay image")?
        .into_rgba8()
        .into_raw();
    premultiply(&mut pixels);
    Ok(pixels)
}
fn image_window(name: &[u16], rect: Rect, pixels: &[u8]) -> Result<Window, String> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
            name.as_ptr(),
            wide("KUtilities translated layer").as_ptr(),
            WS_POPUP,
            rect.x,
            rect.y,
            rect.width as i32,
            rect.height as i32,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err("Cannot create translation overlay".into());
        }
        let window = Window(hwnd);
        let mut surface = Surface {
            screen: GetDC(null_mut()),
            dc: null_mut(),
            bitmap: null_mut(),
            previous: null_mut(),
        };
        if surface.screen.is_null() {
            return Err("Cannot initialize overlay display".into());
        }
        surface.dc = CreateCompatibleDC(surface.screen);
        if surface.dc.is_null() {
            return Err("Cannot initialize overlay buffer".into());
        }
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = rect.width as i32;
        info.bmiHeader.biHeight = -(rect.height as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut bits = null_mut();
        surface.bitmap = CreateDIBSection(
            surface.screen,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            null_mut(),
            0,
        );
        if surface.bitmap.is_null() || bits.is_null() {
            return Err("Cannot allocate overlay buffer".into());
        }
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u8>(), pixels.len());
        surface.previous = SelectObject(surface.dc, surface.bitmap);
        if surface.previous.is_null() || surface.previous as isize == -1 {
            surface.previous = null_mut();
            return Err("Cannot select overlay buffer".into());
        }
        let position = POINT {
            x: rect.x,
            y: rect.y,
        };
        let size = SIZE {
            cx: rect.width as i32,
            cy: rect.height as i32,
        };
        let source = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        if UpdateLayeredWindow(
            hwnd,
            surface.screen,
            &position,
            &size,
            surface.dc,
            &source,
            0,
            &blend,
            ULW_ALPHA,
        ) == 0
        {
            return Err("Cannot display translation overlay".into());
        }
        Ok(window)
    }
}
fn control_position(rect: Rect) -> Result<(i32, i32), String> {
    unsafe {
        let monitor = MonitorFromPoint(
            POINT {
                x: rect.x,
                y: rect.y,
            },
            MONITOR_DEFAULTTONEAREST,
        );
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
            return Err("Display is unavailable".into());
        }
        let area = info.rcWork;
        let max_x = (i64::from(area.right) - 310).max(i64::from(area.left));
        let max_y = (i64::from(area.bottom) - 44).max(i64::from(area.top));
        let x = i64::from(rect.x).clamp(i64::from(area.left), max_x);
        let above = i64::from(rect.y) - 52;
        let y = if above >= i64::from(area.top) {
            above
        } else {
            i64::from(rect.y) + 8
        };
        Ok((x as i32, y.clamp(i64::from(area.top), max_y) as i32))
    }
}
fn controls_window(name: &[u16], rect: Rect, ctx: &RefCell<Controls>) -> Result<Window, String> {
    unsafe {
        let (x, y) = control_position(rect)?;
        let instance = GetModuleHandleW(null());
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            name.as_ptr(),
            wide("OCR overlay controls").as_ptr(),
            WS_POPUP | WS_BORDER,
            x,
            y,
            310,
            44,
            null_mut(),
            null_mut(),
            instance,
            (ctx as *const RefCell<Controls>).cast(),
        );
        if hwnd.is_null() {
            return Err("Cannot create overlay controls".into());
        }
        let window = Window(hwnd);
        let text_class = wide("STATIC");
        let button_class = wide("BUTTON");
        let label = CreateWindowExW(
            0,
            text_class.as_ptr(),
            wide("Translation overlay").as_ptr(),
            WS_CHILD | WS_VISIBLE,
            8,
            13,
            112,
            22,
            hwnd,
            null_mut(),
            instance,
            null(),
        );
        let retry = CreateWindowExW(
            0,
            button_class.as_ptr(),
            wide("Select again").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            121,
            6,
            112,
            30,
            hwnd,
            101usize as HMENU,
            instance,
            null(),
        );
        let close = CreateWindowExW(
            0,
            button_class.as_ptr(),
            wide("Close").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            238,
            6,
            64,
            30,
            hwnd,
            102usize as HMENU,
            instance,
            null(),
        );
        if label.is_null()
            || retry.is_null()
            || close.is_null()
            || SetTimer(hwnd, 1, 100, None) == 0
        {
            return Err("Cannot initialize overlay controls".into());
        }
        Ok(window)
    }
}
fn run(
    rect: Rect,
    png: Vec<u8>,
    cancel: Arc<AtomicBool>,
    job: Arc<crate::Cancellation>,
    events: mpsc::SyncSender<Event>,
    ready: mpsc::SyncSender<Result<(), String>>,
) {
    let setup = (|| -> Result<(), String> {
        let _dpi = super::windows::Dpi::new()?;
        if cancel.load(Ordering::Acquire) || job.cancelled() {
            return Err("Overlay cancelled".into());
        }
        let pixels = decode(rect, &png)?;
        drop(png);
        if cancel.load(Ordering::Acquire) || job.cancelled() {
            return Err("Overlay cancelled".into());
        }
        let (image_class, controls_class) = classes()?;
        let image = image_window(&image_class, rect, &pixels)?;
        drop(pixels);
        let context = RefCell::new(Controls {
            events,
            cancel: Arc::clone(&cancel),
            sent: false,
        });
        let controls = controls_window(&controls_class, rect, &context)?;
        if cancel.load(Ordering::Acquire) || job.cancelled() {
            return Err("Overlay cancelled".into());
        }
        unsafe {
            ShowWindow(image.0, SW_SHOWNOACTIVATE);
            ShowWindow(controls.0, SW_SHOWNOACTIVATE);
        }
        if ready.send(Ok(())).is_err() {
            return Ok(());
        }
        let mut msg = MSG::default();
        loop {
            let n = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
            if n == 0 {
                break;
            }
            if n < 0 {
                return Err("Overlay message loop failed".into());
            }
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        drop(controls);
        drop(image);
        Ok(())
    })();
    if let Err(error) = setup {
        let _ = ready.send(Err(error));
    }
}
pub fn start(
    rect: Rect,
    png: Vec<u8>,
    job: Arc<crate::Cancellation>,
) -> Result<Arc<Handle>, String> {
    let cancel = Arc::new(AtomicBool::new(false));
    let alive = Arc::new(AtomicBool::new(true));
    let (event_tx, event_rx) = mpsc::sync_channel(4);
    let (ready_tx, ready_rx) = mpsc::sync_channel(1);
    let stop = Arc::clone(&cancel);
    let running = Arc::clone(&alive);
    std::thread::Builder::new()
        .name("kutilities-ocr-overlay".into())
        .spawn(move || {
            struct Guard(Arc<AtomicBool>);
            impl Drop for Guard {
                fn drop(&mut self) {
                    self.0.store(false, Ordering::Release);
                }
            }
            let _guard = Guard(running);
            run(rect, png, stop, job, event_tx, ready_tx);
        })
        .map_err(|e| format!("Cannot start overlay: {e}"))?;
    match ready_rx.recv_timeout(Duration::from_secs(10)) {
        Ok(Ok(())) => Ok(Arc::new(Handle {
            cancel,
            alive,
            events: Mutex::new(event_rx),
        })),
        Ok(Err(error)) => Err(error),
        Err(_) => {
            cancel.store(true, Ordering::Release);
            Err("Overlay did not start in time".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn premultiplies_color_without_changing_alpha() {
        let mut p = vec![200, 100, 50, 128, 9, 8, 7, 0];
        premultiply(&mut p);
        assert_eq!(p, vec![25, 50, 100, 128, 0, 0, 0, 0]);
    }
    #[test]
    fn hidden_controls_emit_retry_and_close_without_user_input() {
        let (_, class) = classes().unwrap();
        for (id, expected) in [(101usize, Event::Retry), (102, Event::Close)] {
            let (tx, rx) = mpsc::sync_channel(2);
            let ctx = RefCell::new(Controls {
                events: tx,
                cancel: Arc::new(AtomicBool::new(false)),
                sent: false,
            });
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW,
                    class.as_ptr(),
                    wide("Hidden controls test").as_ptr(),
                    WS_POPUP,
                    0,
                    0,
                    100,
                    50,
                    null_mut(),
                    null_mut(),
                    GetModuleHandleW(null()),
                    (&ctx as *const RefCell<Controls>).cast(),
                )
            };
            assert!(!hwnd.is_null());
            unsafe {
                SendMessageW(hwnd, WM_COMMAND, id, 0);
            }
            assert_eq!(rx.try_recv().unwrap(), expected);
            let mut message = MSG::default();
            unsafe {
                PeekMessageW(&mut message, null_mut(), WM_QUIT, WM_QUIT, PM_REMOVE);
            }
        }
    }
    #[test]
    fn rejects_mismatched_and_invalid_images_without_opening_windows() {
        let rect = Rect {
            x: 0,
            y: 0,
            width: 2,
            height: 2,
        };
        assert!(decode(rect, b"bad").is_err());
        let image = image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 128]));
        let mut output = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut output, image::ImageFormat::Png)
            .unwrap();
        assert!(decode(rect, output.get_ref()).is_err());
        assert_eq!(
            decode(
                Rect {
                    width: 1,
                    height: 1,
                    ..rect
                },
                output.get_ref()
            )
            .unwrap(),
            vec![2, 1, 1, 128]
        );
    }
}
