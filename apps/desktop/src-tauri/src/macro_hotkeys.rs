use kutilities_automation::{Automation, RecordingOptions};
use serde::Deserialize;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub struct Shortcut {
    pub key: u32,
    pub modifiers: u32,
}
impl Shortcut {
    fn valid(self) -> bool {
        self.modifiers & !7 == 0
            && ((112..=122).contains(&self.key)
                || (((48..=57).contains(&self.key) || (65..=90).contains(&self.key))
                    && self.modifiers != 0))
    }
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub struct MacroShortcutKeys {
    pub record: Shortcut,
    pub stop: Shortcut,
    pub play: Shortcut,
}
impl MacroShortcutKeys {
    fn values(self) -> [Shortcut; 3] {
        [self.record, self.stop, self.play]
    }
    fn validate(self) -> Result<(), String> {
        let keys = self.values();
        if keys.iter().any(|key| !key.valid())
            || keys[0] == keys[1]
            || keys[0] == keys[2]
            || keys[1] == keys[2]
        {
            return Err("เลือกปุ่มลัดที่ไม่ซ้ำกัน และใช้ Ctrl, Shift หรือ Alt ร่วมกับตัวอักษรและตัวเลข".into());
        }
        Ok(())
    }
    fn as_bytes(self) -> [u8; 3] {
        [
            self.record.key as u8,
            self.stop.key as u8,
            self.play.key as u8,
        ]
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroShortcutParams {
    pub options: RecordingOptions,
    pub repeats: u32,
    pub delay_ms: u64,
}
impl MacroShortcutParams {
    fn validate(&self) -> Result<(), String> {
        self.options.validate()?;
        if !(1..=100).contains(&self.repeats) || self.delay_ms > 60_000 {
            return Err("จำนวนรอบหรือช่วงพักไม่ถูกต้อง".into());
        }
        Ok(())
    }
}
#[cfg(windows)]
struct Listener {
    id: u32,
    keys: MacroShortcutKeys,
    handle: std::thread::JoinHandle<()>,
}
#[derive(Default)]
pub struct MacroHotkeys {
    #[cfg(windows)]
    listener: Mutex<Option<Listener>>,
    #[cfg(windows)]
    params: Arc<Mutex<Option<MacroShortcutParams>>>,
}
impl MacroHotkeys {
    pub fn active_keys(&self) -> Result<Option<MacroShortcutKeys>, String> {
        #[cfg(windows)]
        {
            Ok(self
                .listener
                .lock()
                .map_err(|e| e.to_string())?
                .as_ref()
                .map(|l| l.keys))
        }
        #[cfg(not(windows))]
        {
            Ok(None)
        }
    }
    pub fn filter_options(&self, options: &mut RecordingOptions) -> Result<(), String> {
        if let Some(keys) = self.active_keys()? {
            options.keys.retain(|key| !keys.as_bytes().contains(key));
        }
        Ok(())
    }
    pub fn ensure_compatible(&self, automation: &Automation) -> Result<(), String> {
        if let Some(keys) = self.active_keys()? {
            if automation.contains_any_key(&keys.as_bytes())? {
                return Err("Macro นี้มีปุ่มที่ใช้เป็นปุ่มลัด กรุณาเปลี่ยนหรือปิดปุ่มลัดก่อนเล่น".into());
            }
        }
        Ok(())
    }
    pub fn disable(&self) -> Result<(), String> {
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
            let mut slot = self.listener.lock().map_err(|e| e.to_string())?;
            if let Some(listener) = slot.as_ref() {
                if unsafe { PostThreadMessageW(listener.id, WM_QUIT, 0, 0) } == 0 {
                    return Err("ไม่สามารถปิดปุ่มลัด Macro".into());
                }
                let old = slot.take().unwrap();
                old.handle
                    .join()
                    .map_err(|_| "ปิดปุ่มลัด Macro ไม่สำเร็จ".to_string())?;
            }
            *self.params.lock().map_err(|e| e.to_string())? = None;
        }
        Ok(())
    }
}
#[cfg(windows)]
fn start_listener<F: FnMut(usize) + Send + 'static>(
    keys: [Shortcut; 3],
    mut callback: F,
) -> Result<(u32, std::thread::JoinHandle<()>), String> {
    use windows_sys::Win32::{
        System::Threading::GetCurrentThreadId,
        UI::{
            Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT},
            WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY},
        },
    };
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let handle = std::thread::spawn(move || unsafe {
        let mut registered = 0;
        for (index, key) in keys.iter().enumerate() {
            if RegisterHotKey(
                std::ptr::null_mut(),
                (index + 1) as i32,
                MOD_NOREPEAT | key.modifiers,
                key.key,
            ) == 0
            {
                for id in 1..=registered {
                    UnregisterHotKey(std::ptr::null_mut(), id);
                }
                let _ = tx.send(Err(format!(
                    "ปุ่มลัดหมายเลข {} ถูกใช้โดยโปรแกรมอื่น หรือ Windows ไม่อนุญาต",
                    index + 1
                )));
                return;
            }
            registered += 1;
        }
        if tx.send(Ok(GetCurrentThreadId())).is_err() {
            for id in 1..=registered {
                UnregisterHotKey(std::ptr::null_mut(), id);
            }
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_HOTKEY && (1..=3).contains(&msg.wParam) {
                callback(msg.wParam - 1);
            }
        }
        for id in 1..=registered {
            UnregisterHotKey(std::ptr::null_mut(), id);
        }
    });
    let id = rx
        .recv_timeout(std::time::Duration::from_secs(3))
        .map_err(|e| e.to_string())??;
    Ok((id, handle))
}
fn dispatch_macro_hotkey(
    action: usize,
    keys: MacroShortcutKeys,
    shared: &Arc<Mutex<Option<MacroShortcutParams>>>,
    automation: &Arc<Automation>,
) {
    if action == 1 {
        if ["recording", "playing"].contains(&automation.status().mode) {
            automation.stop()
        }
        return;
    }
    if automation.status().mode != "idle" {
        return;
    }
    let params = shared.lock().ok().and_then(|v| v.clone());
    let Some(mut params) = params else {
        automation.set_error(Some("กรุณาตรวจสอบค่าการบันทึกและเล่นซ้ำ".into()));
        return;
    };
    let result = if action == 0 {
        params
            .options
            .keys
            .retain(|key| !keys.as_bytes().contains(key));
        automation.start_recording(params.options)
    } else {
        match automation.contains_any_key(&keys.as_bytes()) {
            Ok(false) => automation.start_playback(params.repeats, params.delay_ms),
            Ok(true) => Err("Macro นี้มีปุ่มที่ใช้เป็นปุ่มลัด กรุณาเปลี่ยนหรือปิดปุ่มลัดก่อนเล่น".into()),
            Err(e) => Err(e),
        }
    };
    if let Err(error) = result {
        automation.set_error(Some(error));
    }
}
#[cfg(windows)]
#[tauri::command]
pub fn enable_macro_hotkeys(
    keys: MacroShortcutKeys,
    params: MacroShortcutParams,
    state: tauri::State<'_, MacroHotkeys>,
    automation: tauri::State<'_, Arc<Automation>>,
) -> Result<(), String> {
    keys.validate()?;
    params.validate()?;
    if automation.status().mode != "idle" {
        return Err("กรุณาหยุดการทำงานก่อนตั้งปุ่มลัด".into());
    }
    let mut slot = state.listener.lock().map_err(|e| e.to_string())?;
    if slot.is_some() {
        return Err("กรุณาปิดปุ่มลัดเดิมก่อนเปลี่ยน".into());
    }
    *state.params.lock().map_err(|e| e.to_string())? = Some(params);
    let shared = Arc::clone(&state.params);
    let automation = Arc::clone(&automation);
    let (id, handle) = start_listener(keys.values(), move |action| {
        dispatch_macro_hotkey(action, keys, &shared, &automation);
    })?;
    *slot = Some(Listener { id, keys, handle });
    Ok(())
}
#[cfg(not(windows))]
#[tauri::command]
pub fn enable_macro_hotkeys(
    keys: MacroShortcutKeys,
    params: MacroShortcutParams,
    _state: tauri::State<'_, MacroHotkeys>,
    _automation: tauri::State<'_, Arc<Automation>>,
) -> Result<(), String> {
    keys.validate()?;
    params.validate()?;
    Err("Windows only".into())
}
#[tauri::command]
pub fn update_macro_hotkey_params(
    params: Option<MacroShortcutParams>,
    state: tauri::State<'_, MacroHotkeys>,
) -> Result<(), String> {
    if let Some(value) = &params {
        value.validate()?;
    }
    #[cfg(windows)]
    {
        *state.params.lock().map_err(|e| e.to_string())? = params;
    }
    Ok(())
}
#[tauri::command]
pub fn disable_macro_hotkeys(state: tauri::State<'_, MacroHotkeys>) -> Result<(), String> {
    state.disable()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_keys() {
        let mut keys = MacroShortcutKeys {
            record: Shortcut {
                key: 120,
                modifiers: 0,
            },
            stop: Shortcut {
                key: 121,
                modifiers: 0,
            },
            play: Shortcut {
                key: 122,
                modifiers: 0,
            },
        };
        assert!(keys.validate().is_ok());
        keys.play = Shortcut {
            key: 121,
            modifiers: 0,
        };
        assert!(keys.validate().is_err());
        keys.play = Shortcut {
            key: 119,
            modifiers: 0,
        };
        assert!(keys.validate().is_ok());
        keys.play = Shortcut {
            key: 123,
            modifiers: 0,
        };
        assert!(keys.validate().is_err());
        keys.record = Shortcut {
            key: 65,
            modifiers: 2,
        };
        keys.stop = Shortcut {
            key: 65,
            modifiers: 4,
        };
        keys.play = Shortcut {
            key: 66,
            modifiers: 1,
        };
        assert!(keys.validate().is_ok());
        keys.play.modifiers = 0;
        assert!(keys.validate().is_err());
        keys.play.modifiers = 8;
        assert!(keys.validate().is_err());
        keys.play = keys.record;
        assert!(keys.validate().is_err());
    }
    #[test]
    fn shortcuts_start_and_stop_recording_and_playback_without_sending_input() {
        let keys = MacroShortcutKeys {
            record: Shortcut {
                key: 120,
                modifiers: 0,
            },
            stop: Shortcut {
                key: 121,
                modifiers: 0,
            },
            play: Shortcut {
                key: 122,
                modifiers: 0,
            },
        };
        let options = RecordingOptions {
            keys: vec![65, 120, 121, 122],
            mouse_left: false,
            mouse_right: false,
            mouse_middle: false,
            mouse_move: false,
        };
        let shared = Arc::new(Mutex::new(Some(MacroShortcutParams {
            options,
            repeats: 1,
            delay_ms: 0,
        })));
        let automation = Arc::new(Automation::default());
        let wait_idle = |state: &Automation| {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while state.status().mode != "idle" && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert_eq!(state.status().mode, "idle");
        };
        dispatch_macro_hotkey(0, keys, &shared, &automation);
        assert_eq!(automation.status().mode, "recording");
        dispatch_macro_hotkey(1, keys, &shared, &automation);
        wait_idle(&automation);
        let file =
            std::env::temp_dir().join(format!("kutilities-shortcuts-{}.json", std::process::id()));
        std::fs::write(&file, br#"[{"ms":10000,"kind":{"Key":[65,false]}}]"#).unwrap();
        automation.load(file.to_str().unwrap()).unwrap();
        dispatch_macro_hotkey(2, keys, &shared, &automation);
        assert_eq!(automation.status().mode, "playing");
        dispatch_macro_hotkey(1, keys, &shared, &automation);
        wait_idle(&automation);
        std::fs::write(&file, br#"[{"ms":0,"kind":{"Key":[121,true]}}]"#).unwrap();
        automation.load(file.to_str().unwrap()).unwrap();
        dispatch_macro_hotkey(2, keys, &shared, &automation);
        assert_eq!(automation.status().mode, "idle");
        assert!(automation.status().error.is_some());
        std::fs::remove_file(file).unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn listener_receives_messages_and_releases() {
        if std::env::var_os("KUTILITIES_TEST_GLOBAL_HOTKEY").is_none() {
            return;
        }
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_HOTKEY, WM_QUIT};
        let (tx, rx) = std::sync::mpsc::channel();
        let (id, handle) = start_listener(
            [
                Shortcut {
                    key: 0x83,
                    modifiers: 2,
                },
                Shortcut {
                    key: 0x84,
                    modifiers: 4,
                },
                Shortcut {
                    key: 0x85,
                    modifiers: 1,
                },
            ],
            move |index| {
                let _ = tx.send(index);
            },
        )
        .unwrap();
        for index in 1..=3 {
            assert_ne!(unsafe { PostThreadMessageW(id, WM_HOTKEY, index, 0) }, 0);
        }
        let actions: Vec<_> = (0..3)
            .map(|_| rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap())
            .collect();
        let state = MacroHotkeys::default();
        *state.listener.lock().unwrap() = Some(Listener {
            id,
            keys: MacroShortcutKeys {
                record: Shortcut {
                    key: 0x83,
                    modifiers: 2,
                },
                stop: Shortcut {
                    key: 0x84,
                    modifiers: 4,
                },
                play: Shortcut {
                    key: 0x85,
                    modifiers: 1,
                },
            },
            handle,
        });
        state.disable().unwrap();
        let (id, handle) = start_listener(
            [
                Shortcut {
                    key: 0x83,
                    modifiers: 2,
                },
                Shortcut {
                    key: 0x84,
                    modifiers: 4,
                },
                Shortcut {
                    key: 0x85,
                    modifiers: 1,
                },
            ],
            |_| {},
        )
        .unwrap();
        assert_ne!(unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) }, 0);
        handle.join().unwrap();
        assert_eq!(actions, vec![0, 1, 2]);
    }
}
