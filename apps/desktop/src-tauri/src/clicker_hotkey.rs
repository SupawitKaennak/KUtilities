use kutilities_automation::Automation;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClickerSettings {
    key: u32,
    modifiers: u32,
    #[serde(default)]
    keys: crate::macro_hotkeys::ChordKeys,
    #[serde(default)]
    hid: Option<crate::macro_hotkeys::raw_hid::HidButton>,
    interval_ms: u64,
    count: u64,
    button: String,
}
impl ClickerSettings {
    pub(crate) fn shortcut(&self) -> crate::macro_hotkeys::Shortcut {
        crate::macro_hotkeys::Shortcut { key: self.key, modifiers: self.modifiers, keys: self.keys, hid: self.hid }
    }
    fn validate(&self) -> Result<(), String> {
        if !(crate::macro_hotkeys::Shortcut { key: self.key, modifiers: self.modifiers, keys: self.keys, hid: self.hid }).valid()
            || !(1..=60_000).contains(&self.interval_ms)
            || !(1..=10_000).contains(&self.count)
            || !["left", "right"].contains(&self.button.as_str())
        {
            return Err("ค่าปุ่มลัดหรือการคลิกไม่ถูกต้อง".into());
        }
        Ok(())
    }
}
#[derive(Default)]
pub struct ClickerHotkey {
    #[cfg(windows)]
    thread: Mutex<Option<(u32, crate::macro_hotkeys::Shortcut, std::thread::JoinHandle<()>)>>,
    #[cfg(windows)]
    settings: Arc<Mutex<Option<ClickerSettings>>>,
}
#[cfg(windows)]
fn register_listener<F: FnMut() + Send + 'static>(shortcut:crate::macro_hotkeys::Shortcut,mut on_hotkey:F) -> Result<(u32,std::thread::JoinHandle<()>),String> {
    crate::macro_hotkeys::start_shortcut_listener(vec![shortcut], move |_| on_hotkey())
}
#[cfg(windows)]
#[tauri::command]
pub fn configure_clicker_hotkey(
    settings: ClickerSettings,
    state: tauri::State<'_, ClickerHotkey>,
    macros: tauri::State<'_, crate::macro_hotkeys::MacroHotkeys>,
    keyboard: tauri::State<'_, crate::keyboard_hotkeys::KeyboardHotkeys>,
    automation: tauri::State<'_, Arc<Automation>>,
) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
    settings.validate()?;
    let _guard = macros.lock_shortcut_config()?;
    macros.validate_clicker_shortcut(settings.shortcut())?;
    keyboard.validate_clicker_shortcut(settings.shortcut())?;
    let mut current = state.thread.lock().map_err(|e| e.to_string())?;
    if current
        .as_ref()
        .is_some_and(|(_, shortcut, _)| *shortcut == settings.shortcut())
    {
        *state.settings.lock().map_err(|e| e.to_string())? = Some(settings);
        return Ok(());
    }
    let shared = Arc::clone(&state.settings);
    let automation = Arc::clone(&automation);
    let shortcut = settings.shortcut();
    let (id, handle) = register_listener(shortcut, move || {
        let settings = shared.lock().ok().and_then(|v| v.clone());
        if let Some(settings) = settings {
            match automation.status().mode {
                "clicking" => automation.stop(),
                "idle" => {
                    if let Err(error) = automation.start_clicker_with_delay(
                        settings.interval_ms,
                        settings.count,
                        &settings.button,
                        std::time::Duration::ZERO,
                    ) {
                        automation.set_error(Some(error));
                    }
                }
                _ => automation.set_error(Some("กรุณาหยุด Macro ก่อนใช้ Auto Clicker".into())),
            }
        }
    })?;
    if let Some((old, _, _)) = current.as_ref() {
        if unsafe { PostThreadMessageW(*old, WM_QUIT, 0, 0) } == 0 {
            unsafe {
                PostThreadMessageW(id, WM_QUIT, 0, 0);
            }
            let _ = handle.join();
            return Err("ไม่สามารถปิดปุ่มลัดเดิมได้".into());
        }
    }
    if let Some((_, _, old_handle)) = current.take() {
        old_handle
            .join()
            .map_err(|_| "ปิดปุ่มลัดเดิมไม่สำเร็จ".to_string())?;
    }
    *state.settings.lock().map_err(|e| e.to_string())? = Some(settings);
    *current = Some((id, shortcut, handle));
    Ok(())
}
impl ClickerHotkey {
    pub fn active_settings(&self) -> Result<Option<ClickerSettings>, String> {
        #[cfg(windows)] { return self.settings.lock().map(|v| v.clone()).map_err(|e| e.to_string()); }
        #[cfg(not(windows))] { Ok(None) }
    }
    pub fn disable(&self) -> Result<(), String> {
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
            let mut current = self.thread.lock().map_err(|e| e.to_string())?;
            if let Some((id, _, _)) = current.as_ref() {
                if unsafe { PostThreadMessageW(*id, WM_QUIT, 0, 0) } == 0 {
                    return Err("ไม่สามารถปิดปุ่มลัดได้".into());
                }
                *self.settings.lock().map_err(|e| e.to_string())? = None;
                let (_, _, handle) = current.take().unwrap();
                handle.join().map_err(|_| "ปิดปุ่มลัดไม่สำเร็จ".to_string())?;
            }
        }
        Ok(())
    }
}
#[tauri::command]
pub fn disable_clicker_hotkey(state: tauri::State<'_, ClickerHotkey>) -> Result<(), String> {
    state.disable()
}
#[cfg(not(windows))]
#[tauri::command]
pub fn configure_clicker_hotkey(
    settings: ClickerSettings,
    _state: tauri::State<'_, ClickerHotkey>,
    _macros: tauri::State<'_, crate::macro_hotkeys::MacroHotkeys>,
    _keyboard: tauri::State<'_, crate::keyboard_hotkeys::KeyboardHotkeys>,
    _automation: tauri::State<'_, Arc<Automation>>,
) -> Result<(), String> {
    settings.validate()?;
    Err("Windows only".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn settings() -> ClickerSettings {
        ClickerSettings {
            key: 117,
            modifiers: 0,
            keys: Default::default(),
            hid: None,
            interval_ms: 500,
            count: 10,
            button: "left".into(),
        }
    }
    #[cfg(windows)]
    #[test]
    fn windows_hotkey_listener_dispatches_and_releases() {
        if std::env::var_os("KUTILITIES_TEST_GLOBAL_HOTKEY").is_none() {
            return;
        }
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_HOTKEY, WM_QUIT};
        let (tx, rx) = std::sync::mpsc::channel();
        // Numpad 0 with all modifiers tests a newly supported shortcut.
        let (id, handle) = register_listener(crate::macro_hotkeys::Shortcut{key:0x60,modifiers:7,keys:Default::default(), hid: None}, move || {
            let _ = tx.send(());
        })
        .unwrap();
        assert_ne!(unsafe { PostThreadMessageW(id, WM_HOTKEY, 1, 0) }, 0);
        let result = rx.recv_timeout(std::time::Duration::from_secs(2));
        unsafe {
            PostThreadMessageW(id, WM_QUIT, 0, 0);
        }
        handle.join().unwrap();
        assert!(result.is_ok());
    }
    #[cfg(windows)]
    #[test]
    fn disabling_hotkey_releases_it_before_returning() {
        if std::env::var_os("KUTILITIES_TEST_GLOBAL_HOTKEY").is_none() {
            return;
        }
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
        let state = ClickerHotkey::default();
        let (id, handle) = register_listener(crate::macro_hotkeys::Shortcut{key:0x87,modifiers:7,keys:Default::default(), hid: None}, || {}).unwrap();
        *state.thread.lock().unwrap() = Some((id, crate::macro_hotkeys::Shortcut{key:0x87,modifiers:7,keys:Default::default(), hid: None}, handle));
        state.disable().unwrap();
        let (id, handle) = register_listener(crate::macro_hotkeys::Shortcut{key:0x87,modifiers:7,keys:Default::default(), hid: None}, || {}).unwrap();
        assert_ne!(unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) }, 0);
        handle.join().unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn mouse_clicker_listener_dispatches_without_injecting_input() {
        if std::env::var_os("KUTILITIES_TEST_MOUSE_HOOK").is_none() { return; }
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP, WM_QUIT};
        let (tx, rx) = std::sync::mpsc::channel();
        let (id, handle) = register_listener(crate::macro_hotkeys::Shortcut{key:5,modifiers:0,keys:Default::default(), hid: None}, move || { let _ = tx.send(()); }).unwrap();
        assert_ne!(unsafe { PostThreadMessageW(id, WM_APP + 0x47, 1, 0) }, 0);
        assert!(rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        assert_ne!(unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) }, 0);
        handle.join().unwrap();
    }
    #[test]
    fn validates_shortcuts_and_click_settings() {
        let mut s = settings();
        assert!(s.validate().is_ok());
        s.key = 119;
        assert!(s.validate().is_ok());
        for key in [1, 2, 4, 5, 6] { s.key = key; assert!(s.validate().is_ok()); }
        s.key = 3; assert!(s.validate().is_err());
        s.key = 96; assert!(s.validate().is_ok());
        s.key = 38; assert!(s.validate().is_ok());
        s.key = 135; assert!(s.validate().is_ok());
        s.key = 123; assert!(s.validate().is_err());
        s.key = 65;
        assert!(s.validate().is_err());
        s.modifiers = 2;
        assert!(s.validate().is_ok());
        s.interval_ms = 1;
        assert!(s.validate().is_ok());
        s.interval_ms = 0;
        assert!(s.validate().is_err());
        s.interval_ms = 1;
        s.count = 0;
        assert!(s.validate().is_err());
    }
}
