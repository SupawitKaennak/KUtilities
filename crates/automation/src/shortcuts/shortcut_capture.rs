//! Short-lived shortcut capture. Input is kept only in memory until confirmed or cancelled.
use crate::Automation;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

static ACTIVE: AtomicBool = AtomicBool::new(false);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
pub fn capture_active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

#[derive(Default)]
struct Tracker {
    held: std::collections::BTreeSet<u16>,
    peak: Vec<u16>,
    hid: Option<super::raw_hid::HidButton>,
    complete: bool,
}
impl Tracker {
    fn hid_event(&mut self, event: super::raw_hid::HidEvent) {
        if self.complete {
            return;
        }
        if event.down && self.hid.is_none() {
            self.hid = Some(event.button);
        } else if !event.down && self.hid == Some(event.button) {
            self.complete = true;
        }
    }
    fn event(&mut self, key: u16, down: bool) {
        if self.complete || key == 0 || key == 7 || key > 257 {
            return;
        }
        if key >= 256 {
            if down {
                let mut keys: Vec<_> = self.held.iter().copied().collect();
                keys.push(key);
                self.peak = keys;
                self.complete = true;
            }
            return;
        }
        if down {
            self.held.insert(key);
            if self.held.len() > self.peak.len() {
                self.peak = self.held.iter().copied().collect();
            }
        } else if self.held.remove(&key) && self.held.is_empty() && !self.peak.is_empty() {
            self.complete = true;
        }
    }
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureSnapshot {
    pub keys: Vec<u16>,
    pub hid: Option<super::raw_hid::HidButton>,
    pub complete: bool,
    pub expired: bool,
}
struct Session {
    id: u64,
    stop: Arc<AtomicBool>,
    data: Arc<Mutex<Tracker>>,
    handle: std::thread::JoinHandle<()>,
}
#[derive(Default)]
pub struct ShortcutCapture {
    session: Mutex<Option<Session>>,
}
impl ShortcutCapture {
    pub fn stop(&self, id: u64) -> Result<(), String> {
        let mut state = self.session.lock().map_err(|e| e.to_string())?;
        if state.as_ref().is_some_and(|v| v.id == id) {
            let session = state.take().unwrap();
            session.stop.store(true, Ordering::Release);
            session
                .handle
                .join()
                .map_err(|_| "ปิดตัวตรวจจับไม่สำเร็จ".to_string())?;
        }
        Ok(())
    }
}
impl Drop for ShortcutCapture {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.session.lock() {
            if let Some(s) = slot.take() {
                s.stop.store(true, Ordering::Release);
                let _ = s.handle.join();
            }
        }
    }
}

pub fn begin_shortcut_capture(
    state: &ShortcutCapture,
    automation: &Arc<Automation>,
    raw: Option<bool>,
) -> Result<u64, String> {
    if automation.status().mode != "idle" {
        return Err("กรุณาหยุด Macro ก่อนตรวจจับปุ่มลัด".into());
    }
    let mut slot = state.session.lock().map_err(|e| e.to_string())?;
    if let Some(old) = slot.as_ref() {
        if !old.handle.is_finished() {
            return Err("กำลังตรวจจับปุ่มลัดอื่นอยู่".into());
        }
    }
    if let Some(old) = slot.take() {
        let _ = old.handle.join();
    }
    if ACTIVE
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("กำลังตรวจจับปุ่มลัดอื่นอยู่".into());
    }
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let stop = Arc::new(AtomicBool::new(false));
    let data = Arc::new(Mutex::new(Tracker::default()));
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let worker_stop = Arc::clone(&stop);
    let worker_data = Arc::clone(&data);
    let handle = std::thread::spawn(move || {
        struct ActiveGuard;
        impl Drop for ActiveGuard {
            fn drop(&mut self) {
                ACTIVE.store(false, Ordering::Release)
            }
        }
        let _guard = ActiveGuard;
        platform::run(worker_data, worker_stop, tx, raw.unwrap_or(false));
    });
    match rx.recv_timeout(std::time::Duration::from_secs(3)) {
        Ok(Ok(())) => {
            *slot = Some(Session {
                id,
                stop,
                data,
                handle,
            });
            Ok(id)
        }
        Ok(Err(e)) => {
            let _ = handle.join();
            Err(e)
        }
        Err(e) => {
            stop.store(true, Ordering::Release);
            let _ = handle.join();
            Err(format!("ไม่สามารถเริ่มตรวจจับ: {e}"))
        }
    }
}
pub fn poll_shortcut_capture(state: &ShortcutCapture, id: u64) -> Result<CaptureSnapshot, String> {
    let slot = state.session.lock().map_err(|e| e.to_string())?;
    let session = slot
        .as_ref()
        .filter(|s| s.id == id)
        .ok_or("ไม่พบการตรวจจับปุ่มลัด")?;
    let data = session.data.lock().map_err(|e| e.to_string())?;
    Ok(CaptureSnapshot {
        keys: data.peak.clone(),
        hid: data.hid,
        complete: data.complete,
        expired: session.handle.is_finished(),
    })
}
pub fn end_shortcut_capture(state: &ShortcutCapture, id: u64) -> Result<(), String> {
    state.stop(id)
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::cell::RefCell;
    use windows_sys::Win32::{
        Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM},
        UI::WindowsAndMessaging::{
            CallNextHookEx, DispatchMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, MSG,
            MSLLHOOKSTRUCT, PM_REMOVE, PeekMessageW, SetWindowsHookExW, TranslateMessage,
            UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL,
        },
    };
    thread_local! {static DATA:RefCell<Option<Arc<Mutex<Tracker>>>>=const{RefCell::new(None)};}
    fn event(key: u16, down: bool) {
        DATA.with(|data| {
            if let Some(v) = data.borrow().as_ref() {
                if let Ok(mut v) = v.try_lock() {
                    v.event(key, down)
                }
            }
        });
    }
    unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 && lparam != 0 {
            let value = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            if super::super::mouse_hook::accept_input(value.flags, 0x10, value.dwExtraInfo)
                && value.vkCode < 256
            {
                match wparam as u32 {
                    0x100 | 0x104 => event(value.vkCode as u16, true),
                    0x101 | 0x105 => event(value.vkCode as u16, false),
                    _ => {}
                }
            }
        }
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    }
    unsafe extern "system" fn mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 && lparam != 0 {
            let value = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
            if let Some((key, down, _)) = super::super::mouse_hook::decode_mouse_input(
                wparam as u32,
                value.mouseData,
                value.flags,
                value.dwExtraInfo,
            ) {
                event(key, down);
            }
        }
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    }
    struct Hooks(HHOOK, HHOOK);
    impl Drop for Hooks {
        fn drop(&mut self) {
            unsafe {
                UnhookWindowsHookEx(self.0);
                UnhookWindowsHookEx(self.1);
            }
            DATA.with(|v| *v.borrow_mut() = None);
        }
    }
    pub(super) fn run(
        data: Arc<Mutex<Tracker>>,
        stop: Arc<AtomicBool>,
        tx: std::sync::mpsc::SyncSender<Result<(), String>>,
        raw: bool,
    ) {
        if raw {
            let subscription = match super::super::raw_hid::subscribe(None, true, None) {
                Ok(value) => value,
                Err(error) => {
                    let _ = tx.send(Err(error));
                    return;
                }
            };
            if tx.send(Ok(())).is_err() {
                return;
            }
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while !stop.load(Ordering::Acquire) && std::time::Instant::now() < deadline {
                if let Ok(event) = subscription
                    .receiver
                    .recv_timeout(std::time::Duration::from_millis(20))
                {
                    if let Ok(mut tracker) = data.lock() {
                        tracker.hid_event(event);
                    }
                }
            }
            return;
        }
        DATA.with(|v| *v.borrow_mut() = Some(data));
        let keyboard = unsafe {
            SetWindowsHookExW(
                WH_KEYBOARD_LL,
                Some(keyboard),
                std::ptr::null_mut() as HINSTANCE,
                0,
            )
        };
        if keyboard.is_null() {
            let _ = tx.send(Err(format!(
                "ไม่สามารถตรวจจับคีย์บอร์ด: {}",
                std::io::Error::last_os_error()
            )));
            return;
        }
        let mouse = unsafe {
            SetWindowsHookExW(
                WH_MOUSE_LL,
                Some(mouse),
                std::ptr::null_mut() as HINSTANCE,
                0,
            )
        };
        if mouse.is_null() {
            unsafe {
                UnhookWindowsHookEx(keyboard);
            }
            let _ = tx.send(Err(format!(
                "ไม่สามารถตรวจจับเมาส์: {}",
                std::io::Error::last_os_error()
            )));
            return;
        }
        let _hooks = Hooks(keyboard, mouse);
        let mut msg = MSG::default();
        unsafe {
            PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE);
        }
        if tx.send(Ok(())).is_err() {
            return;
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while !stop.load(Ordering::Acquire) && std::time::Instant::now() < deadline {
            while unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
                unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
#[cfg(not(windows))]
mod platform {
    use super::*;
    pub(super) fn run(
        _: Arc<Mutex<Tracker>>,
        _: Arc<AtomicBool>,
        tx: std::sync::mpsc::SyncSender<Result<(), String>>,
        _: bool,
    ) {
        let _ = tx.send(Err("Windows only".into()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn captures_only_the_first_simultaneous_chord_and_release() {
        let mut t = Tracker::default();
        t.event(162, true);
        t.event(65, true);
        t.event(65, true);
        t.event(65, false);
        assert!(!t.complete);
        t.event(162, false);
        assert!(t.complete);
        assert_eq!(t.peak, vec![65, 162]);
        t.event(66, true);
        assert_eq!(t.peak, vec![65, 162]);
    }
    #[test]
    fn raw_hid_capture_keeps_identity_and_waits_for_release() {
        let mut t = Tracker::default();
        let button = super::super::raw_hid::HidButton {
            vendor_id: 1,
            product_id: 2,
            collection_page: 0xff00,
            collection_usage: 1,
            usage_page: 9,
            usage: 3,
            device_id: None,
            virtual_key: None,
        };
        t.hid_event(super::super::raw_hid::HidEvent { button, down: true });
        assert!(!t.complete);
        t.hid_event(super::super::raw_hid::HidEvent {
            button,
            down: false,
        });
        assert!(t.complete);
        assert_eq!(t.hid, Some(button));
    }
    #[test]
    fn wheel_is_a_pulse_and_combines_with_held_keys() {
        let mut t = Tracker::default();
        t.event(17, true);
        t.event(256, true);
        assert!(t.complete);
        assert_eq!(t.peak, vec![17, 256]);
    }
}
