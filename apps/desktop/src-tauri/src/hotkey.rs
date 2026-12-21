use std::sync::Mutex;
#[derive(Default)]
pub struct Hotkey {
    #[cfg(windows)]
    thread: Mutex<Option<(u32, std::thread::JoinHandle<()>)>>,
}
impl Hotkey {
    pub fn enabled(&self) -> Result<bool, String> {
        #[cfg(windows)] { return self.thread.lock().map(|v| v.is_some()).map_err(|e| e.to_string()); }
        #[cfg(not(windows))] { Ok(false) }
    }
    pub fn disable(&self) -> Result<(), String> {
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
            let mut current = self.thread.lock().map_err(|e| e.to_string())?;
            if let Some((id, _)) = current.as_ref() {
                if unsafe { PostThreadMessageW(*id, WM_QUIT, 0, 0) } == 0 {
                    return Err("ไม่สามารถปิดปุ่มลัด Launcher".into());
                }
                let (_, handle) = current.take().unwrap();
                handle
                    .join()
                    .map_err(|_| "ปิดปุ่มลัด Launcher ไม่สำเร็จ".to_string())?;
            }
        }
        Ok(())
    }
}
#[cfg(windows)]
#[tauri::command]
pub fn set_launcher_hotkey(
    enabled: bool,
    app: tauri::AppHandle,
    state: tauri::State<'_, Hotkey>,
) -> Result<(), String> {
    use tauri::{Emitter, Manager};
    use windows_sys::Win32::{
        System::Threading::GetCurrentThreadId,
        UI::{
            Input::KeyboardAndMouse::{
                RegisterHotKey, UnregisterHotKey, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_SPACE,
            },
            WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY},
        },
    };
    if !enabled {
        return state.disable();
    }
    let mut current = state.thread.lock().map_err(|e| e.to_string())?;
    if current.is_some() {
        return Ok(());
    }
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let handle = std::thread::spawn(move || unsafe {
        if RegisterHotKey(
            std::ptr::null_mut(),
            1,
            MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
            VK_SPACE as u32,
        ) == 0
        {
            let _ = tx.send(Err("Ctrl+Shift+Space is already in use".to_string()));
            return;
        }
        if tx.send(Ok(GetCurrentThreadId())).is_err() {
            UnregisterHotKey(std::ptr::null_mut(), 1);
            return;
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            if message.message == WM_HOTKEY && message.wParam == 1 {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
                let _ = app.emit("open-launcher", ());
            }
        }
        UnregisterHotKey(std::ptr::null_mut(), 1);
    });
    let id = rx
        .recv_timeout(std::time::Duration::from_secs(3))
        .map_err(|e| e.to_string())??;
    *current = Some((id, handle));
    Ok(())
}
#[cfg(not(windows))]
#[tauri::command]
pub fn set_launcher_hotkey(
    _enabled: bool,
    _app: tauri::AppHandle,
    _state: tauri::State<'_, Hotkey>,
) -> Result<(), String> {
    Err("Windows only".into())
}
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn disabling_launcher_waits_for_hotkey_release() {
        if std::env::var_os("KUTILITIES_TEST_GLOBAL_HOTKEY").is_none() {
            return;
        }
        use windows_sys::Win32::{
            System::Threading::GetCurrentThreadId,
            UI::{
                Input::KeyboardAndMouse::{
                    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
                },
                WindowsAndMessaging::{GetMessageW, MSG},
            },
        };
        let state = Hotkey::default();
        for _ in 0..2 {
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            let handle = std::thread::spawn(move || unsafe {
                let ok = RegisterHotKey(
                    std::ptr::null_mut(),
                    1,
                    MOD_ALT | MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                    0x85,
                ) != 0;
                let _ = tx.send(if ok { Some(GetCurrentThreadId()) } else { None });
                if ok {
                    let mut msg = MSG::default();
                    while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
                    UnregisterHotKey(std::ptr::null_mut(), 1);
                }
            });
            let id = rx
                .recv_timeout(std::time::Duration::from_secs(2))
                .unwrap()
                .expect("registration failed");
            *state.thread.lock().unwrap() = Some((id, handle));
            state.disable().unwrap();
        }
    }
}
