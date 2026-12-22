use kutilities_automation::{Automation, KeyPattern, RecordingOptions};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Shortcut {
    pub key: u32,
    pub modifiers: u32,
}
impl Shortcut {
    pub(crate) fn valid(self) -> bool {
        let standalone = matches!(self.key, 33..=40 | 45..=46 | 96..=107 | 109..=122 | 124..=135);
        let with_modifier = matches!(self.key, 8 | 9 | 13 | 27 | 32 | 48..=57 | 65..=90 | 186..=192 | 219..=222);
        self.modifiers & !7 == 0 && (standalone || (with_modifier && self.modifiers != 0))
    }
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct MacroShortcutKeys {
    pub record: Shortcut,
    pub play: Shortcut,
}
impl MacroShortcutKeys {
    fn values(self) -> [Shortcut; 2] {
        [self.record, self.play]
    }
    fn validate(self) -> Result<(), String> {
        let keys = self.values();
        if keys.iter().any(|key| !key.valid())
            || keys[0] == keys[1]
        {
            return Err("เลือกปุ่มลัดที่ไม่ซ้ำกัน และใช้ Ctrl, Shift หรือ Alt กับปุ่มที่ต้องใช้ Modifier".into());
        }
        Ok(())
    }
    fn as_bytes(self) -> [u8; 2] {
        [
            self.record.key as u8,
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
        // Playback shortcuts remain available when mouse recording is disabled.
        if !self.options.keys.is_empty() || self.options.mouse_left || self.options.mouse_right
            || self.options.mouse_middle || self.options.mouse_move {
            self.options.validate()?;
        }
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
#[derive(Clone, Deserialize)]
pub struct PatternBinding { pub shortcut: Shortcut, pub pattern: KeyPattern }
#[cfg(windows)]
struct PatternListener {
    id: u32,
    bindings: Vec<PatternBinding>,
    handle: std::thread::JoinHandle<()>,
}
fn validate_pattern_playback(repeats: u32, delay_ms: u64) -> Result<(), String> {
    if !(1..=100).contains(&repeats) || delay_ms > 60_000 { return Err("จำนวนรอบหรือช่วงพักไม่ถูกต้อง".into()); }
    Ok(())
}
fn validate_pattern_bindings(bindings: &[PatternBinding], reserved: &[u8]) -> Result<(), String> {
    if bindings.is_empty() || bindings.len() > 100 { return Err("เลือกปุ่มลัด Pattern อย่างน้อยหนึ่งชุด (สูงสุด 100 ชุด)".into()); }
    for (index, binding) in bindings.iter().enumerate() {
        if !binding.shortcut.valid() || bindings[..index].iter().any(|item| item.shortcut == binding.shortcut) {
            return Err("ปุ่มลัด Pattern ต้องไม่ซ้ำกัน และปุ่มบางชนิดต้องใช้ Ctrl, Shift หรือ Alt".into());
        }
        Automation::validate_key_pattern(&binding.pattern)?;
        if binding.pattern.keys.iter().any(|key| reserved.contains(key)) {
            return Err("Pattern มีปุ่มที่ใช้เป็นปุ่มลัด Macro กรุณาเปลี่ยนปุ่มก่อน".into());
        }
        if binding.pattern.keys.iter().any(|key| bindings.iter().any(|item| item.shortcut.key == *key as u32)) {
            return Err("Pattern มีปุ่มเดียวกับปุ่มลัด Pattern กรุณาเปลี่ยนปุ่มลัดหรือปุ่มใน Pattern".into());
        }
    }
    Ok(())
}
#[derive(Default)]
pub struct MacroHotkeys {
    #[cfg(windows)]
    configure_lock: Mutex<()>,
    #[cfg(windows)]
    pattern_configure_lock: Mutex<()>,
    #[cfg(windows)]
    listener: Mutex<Option<Listener>>,
    #[cfg(windows)]
    patterns: Mutex<Option<PatternListener>>,
    pattern_reserved: Arc<Mutex<Vec<u8>>>,
    #[cfg(windows)]
    params: Arc<Mutex<Option<MacroShortcutParams>>>,
}

#[cfg(windows)]
fn start_macro_listener(keys:MacroShortcutKeys,state:&MacroHotkeys,automation:Arc<Automation>)->Result<Listener,String>{
    let shared=Arc::clone(&state.params);let reserved=Arc::clone(&state.pattern_reserved);
    let (id,handle)=start_listener(keys.values(),move|action|dispatch_macro_hotkey(action,keys,&shared,&reserved,&automation))?;
    Ok(Listener{id,keys,handle})
}
#[tauri::command]
pub fn configure_macro_hotkeys(keys:MacroShortcutKeys,params:MacroShortcutParams,state:tauri::State<'_,MacroHotkeys>,automation:tauri::State<'_,Arc<Automation>>)->Result<(),String>{
    keys.validate()?;params.validate()?;
    #[cfg(windows)] state.validate_macro_against_patterns(keys)?;
    if automation.status().mode!="idle"{return Err("กรุณาหยุดการทำงานก่อนตั้งปุ่มลัด".into())}
    #[cfg(windows)]{
        let _guard=state.configure_lock.lock().map_err(|e|e.to_string())?;
        if state.active_keys()?==Some(keys){*state.params.lock().map_err(|e|e.to_string())?=Some(params);return Ok(())}
        state.disable_inner()?;
        match start_macro_listener(keys,&state,Arc::clone(&automation)){
            Ok(listener)=>{*state.params.lock().map_err(|e|e.to_string())?=Some(params);*state.listener.lock().map_err(|e|e.to_string())?=Some(listener);Ok(())},
            Err(error)=>Err(error)
        }
    }
    #[cfg(not(windows))]{let _=(state,automation);Err("Windows only".into())}
}
impl MacroHotkeys {
    pub fn pattern_keys(&self)->Result<Vec<u8>,String>{self.pattern_reserved.lock().map(|v|v.clone()).map_err(|e|e.to_string())}
    pub fn patterns_enabled(&self) -> Result<bool, String> {
        #[cfg(windows)] { return self.patterns.lock().map(|v| v.is_some()).map_err(|e| e.to_string()); }
        #[cfg(not(windows))] { Ok(false) }
    }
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
        let reserved = self.pattern_reserved.lock().map_err(|e| e.to_string())?;
        if automation.contains_any_key(&reserved)? {
            return Err("Macro มีปุ่มที่ใช้เป็นปุ่มลัด Pattern กรุณาปิดหรือเปลี่ยนปุ่มลัดก่อนเล่น".into());
        }
        Ok(())
    }
    pub fn disable_all(&self) -> Result<(), String> {
        self.disable_patterns()?;
        self.disable()
    }
    pub fn disable_patterns(&self) -> Result<(), String> {
        #[cfg(windows)]
        let _guard=self.pattern_configure_lock.lock().map_err(|e|e.to_string())?;
        self.disable_patterns_inner()
    }
    fn disable_patterns_inner(&self) -> Result<(), String> {
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
            let mut slot = self.patterns.lock().map_err(|e| e.to_string())?;
            if let Some(listener) = slot.as_ref() {
                if unsafe { PostThreadMessageW(listener.id, WM_QUIT, 0, 0) } == 0 {
                    return Err("ไม่สามารถปิดปุ่มลัด Pattern".into());
                }
                slot.take().unwrap().handle.join().map_err(|_| "ปิดปุ่มลัด Pattern ไม่สำเร็จ".to_string())?;
            }
        }
        self.pattern_reserved.lock().map_err(|e| e.to_string())?.clear();
        Ok(())
    }
    #[cfg(windows)]
    fn validate_macro_against_patterns(&self, keys: MacroShortcutKeys) -> Result<(), String> {
        let slot = self.patterns.lock().map_err(|e| e.to_string())?;
        if let Some(listener) = slot.as_ref() {
            validate_pattern_bindings(&listener.bindings, &keys.as_bytes())?;
        }
        Ok(())
    }
    pub fn disable(&self) -> Result<(), String> {
        #[cfg(windows)]
        let _guard=self.configure_lock.lock().map_err(|e|e.to_string())?;
        self.disable_inner()
    }
    fn disable_inner(&self) -> Result<(), String> {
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
    keys: [Shortcut; 2],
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
            if msg.message == WM_HOTKEY && (1..=2).contains(&msg.wParam) {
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
#[cfg(windows)]
fn start_pattern_listener(bindings: Vec<PatternBinding>, repeats: u32, delay_ms: u64, automation: Arc<Automation>) -> Result<(u32, std::thread::JoinHandle<()>), String> {
    use windows_sys::Win32::{System::Threading::GetCurrentThreadId, UI::{
        Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT},
        WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY},
    }};
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let handle = std::thread::spawn(move || unsafe {
        let mut registered = 0;
        for (index, item) in bindings.iter().enumerate() {
            let key = item.shortcut;
            if RegisterHotKey(std::ptr::null_mut(), (index+1) as i32, MOD_NOREPEAT | key.modifiers, key.key) == 0 {
                for id in 1..=registered { UnregisterHotKey(std::ptr::null_mut(), id); }
                let _ = tx.send(Err(format!("ปุ่มลัด Pattern หมายเลข {} ถูกใช้โดยโปรแกรมอื่น หรือ Windows ไม่อนุญาต", index+1)));
                return;
            }
            registered += 1;
        }
        if tx.send(Ok(GetCurrentThreadId())).is_err() {
            for id in 1..=registered { UnregisterHotKey(std::ptr::null_mut(), id); }
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_HOTKEY && (1..=bindings.len()).contains(&msg.wParam) {
                let item = &bindings[msg.wParam - 1];
                if automation.status().mode == "idle" {
                    let key = item.shortcut;
                    let mut trigger = vec![key.key as i32];
                    if key.modifiers & 1 != 0 { trigger.push(18); }
                    if key.modifiers & 2 != 0 { trigger.push(17); }
                    if key.modifiers & 4 != 0 { trigger.push(16); }
                    if let Err(error) = automation.start_patterns_shortcut(std::slice::from_ref(&item.pattern), repeats, delay_ms, trigger) { automation.set_error(Some(error)); }
                }
            }
        }
        for id in 1..=registered { UnregisterHotKey(std::ptr::null_mut(), id); }
    });
    let id = rx.recv_timeout(std::time::Duration::from_secs(3)).map_err(|e| e.to_string())??;
    Ok((id,handle))
}
#[tauri::command]
pub fn enable_pattern_shortcuts(
    bindings: Vec<PatternBinding>, state: tauri::State<'_, MacroHotkeys>,
    automation: tauri::State<'_, Arc<Automation>>,
) -> Result<(), String> {
    let reserved = state.active_keys()?.map(|keys| keys.as_bytes().to_vec()).unwrap_or_default();
    validate_pattern_bindings(&bindings, &reserved)?;
    if automation.status().mode != "idle" { return Err("กรุณาหยุดการทำงานก่อนตั้งปุ่มลัด".into()); }
    #[cfg(windows)]
    {
        let mut slot = state.patterns.lock().map_err(|e| e.to_string())?;
        if slot.is_some() { return Err("กรุณาปิดปุ่มลัด Pattern ก่อนเปลี่ยน".into()); }
        let mut reserved = state.pattern_reserved.lock().map_err(|e| e.to_string())?;
        let (id,handle) = start_pattern_listener(bindings.clone(), 1, 0, Arc::clone(&automation))?;
        *reserved = bindings.iter().map(|b| b.shortcut.key as u8).collect();
        *slot = Some(PatternListener {id,bindings,handle});
        Ok(())
    }
    #[cfg(not(windows))]
    { Err("Windows only".into()) }
}
#[tauri::command]
pub fn disable_pattern_shortcuts(state: tauri::State<'_, MacroHotkeys>) -> Result<(), String> {
    state.disable_patterns()
}
#[tauri::command]
pub fn configure_pattern_shortcuts(bindings:Vec<PatternBinding>,repeats:Option<u32>,delay_ms:Option<u64>,state:tauri::State<'_,MacroHotkeys>,keyboard:tauri::State<'_,crate::keyboard_hotkeys::KeyboardHotkeys>,automation:tauri::State<'_,Arc<Automation>>)->Result<(),String>{
    let repeats = repeats.unwrap_or(1);
    let delay_ms = delay_ms.unwrap_or(0);
    validate_pattern_playback(repeats, delay_ms)?;
    if automation.status().mode!="idle"{return Err("กรุณาหยุดการทำงานก่อนตั้งปุ่มลัด".into())}
    let mut reserved=state.active_keys()?.map(|keys|keys.as_bytes().to_vec()).unwrap_or_default();reserved.extend(keyboard.active_keys()?);
    if !bindings.is_empty(){validate_pattern_bindings(&bindings,&reserved)?;if bindings.iter().any(|b|reserved.contains(&(b.shortcut.key as u8))){return Err("ปุ่มลัด Pattern ซ้ำกับปุ่มลัดอื่น".into())}}
    #[cfg(windows)]{
      let _guard=state.pattern_configure_lock.lock().map_err(|e|e.to_string())?;
      state.disable_patterns_inner()?;
      if bindings.is_empty(){return Ok(())}
      match start_pattern_listener(bindings.clone(),repeats,delay_ms,Arc::clone(&automation)){
       Ok((id,handle))=>{*state.pattern_reserved.lock().map_err(|e|e.to_string())?=bindings.iter().map(|b|b.shortcut.key as u8).collect();*state.patterns.lock().map_err(|e|e.to_string())?=Some(PatternListener{id,bindings,handle});Ok(())},
       Err(error)=>Err(error)
      }
    }
    #[cfg(not(windows))]{let _=(state,keyboard);Err("Windows only".into())}
}
fn dispatch_macro_hotkey(
    action: usize,
    keys: MacroShortcutKeys,
    shared: &Arc<Mutex<Option<MacroShortcutParams>>>,
    pattern_reserved: &Arc<Mutex<Vec<u8>>>,
    automation: &Arc<Automation>,
) {
    let mode = automation.status().mode;
    if (action == 0 && mode == "recording") || (action == 1 && mode == "playing") {
        automation.stop();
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
        params.options.keys.clear();
        if !params.options.mouse_left && !params.options.mouse_right
            && !params.options.mouse_middle && !params.options.mouse_move {
            Err("เลือกปุ่มเมาส์หรือการเคลื่อนที่อย่างน้อยหนึ่งรายการ".into())
        } else {
            automation.start_recording(params.options)
        }
    } else {
        let reserved = pattern_reserved.lock().map(|v| v.clone()).map_err(|e| e.to_string());
        match reserved.and_then(|mut values| { values.extend(keys.as_bytes()); automation.contains_any_key(&values) }) {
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
    state.validate_macro_against_patterns(keys)?;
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
    let pattern_reserved = Arc::clone(&state.pattern_reserved);
    let (id, handle) = start_listener(keys.values(), move |action| {
        dispatch_macro_hotkey(action, keys, &shared, &pattern_reserved, &automation);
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
    fn pattern_shortcuts_validate_individual_bindings_and_collisions() {
        assert!(validate_pattern_playback(1, 0).is_ok());
        assert!(validate_pattern_playback(100, 60_000).is_ok());
        assert!(validate_pattern_playback(0, 0).is_err());
        assert!(validate_pattern_playback(101, 0).is_err());
        assert!(validate_pattern_playback(1, 60_001).is_err());
        let first = PatternBinding { shortcut: Shortcut {key:116, modifiers:0},
            pattern: KeyPattern {keys:vec![162,65], delay_ms:30, hold_ms:100, ..Default::default()} };
        let mut second = first.clone();
        second.shortcut.key = 117;
        second.pattern.keys = vec![66];
        assert!(validate_pattern_bindings(&[first.clone(), second.clone()], &[120,121,122]).is_ok());
        second.shortcut = first.shortcut;
        assert!(validate_pattern_bindings(&[first.clone(), second], &[]).is_err());
        assert!(validate_pattern_bindings(&[first.clone()], &[65]).is_err());
        let mut self_trigger = first.clone();
        self_trigger.pattern.keys = vec![116];
        assert!(validate_pattern_bindings(&[self_trigger], &[]).is_err());
        let mut invalid = first;
        invalid.pattern.hold_ms = 0;
        assert!(validate_pattern_bindings(&[invalid], &[]).is_err());
        assert!(validate_pattern_bindings(&[], &[]).is_err());
    }
    #[test]
    fn validates_keys() {
        for key in [33, 38, 45, 46, 96, 105, 106, 107, 109, 110, 111, 124, 135] { assert!(Shortcut {key, modifiers:0}.valid(), "key {key}"); }
        assert!(!Shortcut {key:123, modifiers:0}.valid());
        assert!(!Shortcut {key:48, modifiers:0}.valid());
        assert!(Shortcut {key:48, modifiers:2}.valid());
        assert!(!Shortcut {key:186, modifiers:0}.valid());
        assert!(Shortcut {key:186, modifiers:1}.valid());
        let mut keys = MacroShortcutKeys {record:Shortcut{key:120,modifiers:0},play:Shortcut{key:122,modifiers:0}};
        assert!(keys.validate().is_ok());
        keys.play = keys.record; assert!(keys.validate().is_err());
        keys.play = Shortcut{key:65,modifiers:0}; assert!(keys.validate().is_err());
        keys.play.modifiers=2; assert!(keys.validate().is_ok());
    }
    #[test]
    fn shortcuts_start_and_stop_recording_and_playback_without_sending_input() {
        let keys = MacroShortcutKeys {
            record: Shortcut {
                key: 120,
                modifiers: 0,
            },
            play: Shortcut {
                key: 122,
                modifiers: 0,
            },
        };
        let options = RecordingOptions {
            keys: vec![65, 120, 121, 122],
            mouse_left: true,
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
        let pattern_reserved = Arc::new(Mutex::new(Vec::new()));
        let wait_idle = |state: &Automation| {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while state.status().mode != "idle" && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert_eq!(state.status().mode, "idle");
        };
        dispatch_macro_hotkey(0, keys, &shared, &pattern_reserved, &automation);
        assert_eq!(automation.status().mode, "recording");
        dispatch_macro_hotkey(0, keys, &shared, &pattern_reserved, &automation);
        wait_idle(&automation);
        let file =
            std::env::temp_dir().join(format!("kutilities-shortcuts-{}.json", std::process::id()));
        std::fs::write(&file, br#"[{"ms":10000,"kind":{"Key":[65,false]}}]"#).unwrap();
        automation.load(file.to_str().unwrap()).unwrap();
        {
            let mut current = shared.lock().unwrap();
            let params = current.as_mut().unwrap();
            params.options.keys.clear();
            params.options.mouse_left = false;
            assert!(params.validate().is_ok());
        }
        dispatch_macro_hotkey(0, keys, &shared, &pattern_reserved, &automation);
        assert_eq!(automation.status().mode, "idle");
        assert!(automation.status().error.is_some());
        dispatch_macro_hotkey(1, keys, &shared, &pattern_reserved, &automation);
        assert_eq!(automation.status().mode, "playing");
        dispatch_macro_hotkey(1, keys, &shared, &pattern_reserved, &automation);
        wait_idle(&automation);
        std::fs::write(&file, br#"[{"ms":0,"kind":{"Key":[122,true]}}]"#).unwrap();
        automation.load(file.to_str().unwrap()).unwrap();
        dispatch_macro_hotkey(1, keys, &shared, &pattern_reserved, &automation);
        assert_eq!(automation.status().mode, "idle");
        assert!(automation.status().error.is_some());
        std::fs::remove_file(file).unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn pattern_listener_dispatches_and_releases_on_close() {
        if std::env::var_os("KUTILITIES_TEST_GLOBAL_HOTKEY").is_none() { return; }
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_HOTKEY};
        let automation = Arc::new(Automation::default());
        let bindings = vec![PatternBinding { shortcut: Shortcut {key:0x86,modifiers:2},
            pattern: KeyPattern {keys:vec![65],delay_ms:60_000,hold_ms:10, ..Default::default()}}];
        let state = MacroHotkeys::default();
        let (id,handle) = start_pattern_listener(bindings.clone(), 2, 50, Arc::clone(&automation)).unwrap();
        *state.patterns.lock().unwrap() = Some(PatternListener {id,bindings,handle});
        *state.pattern_reserved.lock().unwrap() = vec![0x86];
        assert_ne!(unsafe {PostThreadMessageW(id,WM_HOTKEY,1,0)},0);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while automation.status().mode != "playing" && std::time::Instant::now() < deadline { std::thread::sleep(std::time::Duration::from_millis(2)); }
        assert_eq!(automation.status().mode,"playing");
        state.disable_all().unwrap();
        automation.stop();
        while automation.status().mode != "idle" && std::time::Instant::now() < deadline { std::thread::sleep(std::time::Duration::from_millis(2)); }
        assert_eq!(automation.status().mode,"idle");
        assert!(state.patterns.lock().unwrap().is_none());
        assert!(state.pattern_reserved.lock().unwrap().is_empty());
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
                    key: 0x85,
                    modifiers: 1,
                },
            ],
            move |index| {
                let _ = tx.send(index);
            },
        )
        .unwrap();
        for index in 1..=2 {
            assert_ne!(unsafe { PostThreadMessageW(id, WM_HOTKEY, index, 0) }, 0);
        }
        let actions: Vec<_> = (0..2)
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
                    key: 0x85,
                    modifiers: 1,
                },
            ],
            |_| {},
        )
        .unwrap();
        assert_ne!(unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) }, 0);
        handle.join().unwrap();
        assert_eq!(actions, vec![0, 1]);
    }
}
