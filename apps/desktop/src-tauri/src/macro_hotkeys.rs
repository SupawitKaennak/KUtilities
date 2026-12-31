use kutilities_automation::{Automation, KeyPattern, RecordingOptions};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

mod mouse_hook;
pub(crate) mod raw_hid;
pub(crate) mod shortcut_capture;
pub(crate) use shortcut_capture::ShortcutCapture;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Shortcut {
    pub key: u32,
    pub modifiers: u32,
    #[serde(default, skip_serializing_if = "ChordKeys::is_empty")]
    pub keys: ChordKeys,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hid: Option<raw_hid::HidButton>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChordKeys([u64; 5]);
impl ChordKeys {
    fn is_empty(&self) -> bool { self.0 == [0; 5] }
    fn contains(&self, key: u32) -> bool { key < 258 && (self.0[key as usize / 64] & (1 << (key % 64))) != 0 }
    fn insert(&mut self, key: u32) -> bool { if key == 0 || key >= 258 || self.contains(key) { return false; } self.0[key as usize / 64] |= 1 << (key % 64); true }
    fn values(self) -> Vec<u16> { (1..=257).filter(|&k| self.contains(k)).map(|k| k as u16).collect() }
}
impl Serialize for ChordKeys {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> { self.values().serialize(serializer) }
}
impl<'de> Deserialize<'de> for ChordKeys {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let values = Vec::<u32>::deserialize(deserializer)?;
        let mut keys = Self::default();
        for value in values { if !keys.insert(value) { return Err(serde::de::Error::custom("duplicate or invalid shortcut key")); } }
        Ok(keys)
    }
}
impl Shortcut {
    pub(crate) fn is_mouse(self) -> bool { self.codes().iter().any(|k| matches!(k, 1 | 2 | 4 | 5 | 6 | 256 | 257)) }
    pub(crate) fn codes(self) -> Vec<u16> {
        if !self.keys.is_empty() { return self.keys.values(); }
        let mut keys = Vec::new();
        if self.modifiers & 2 != 0 { keys.push(17); }
        if self.modifiers & 4 != 0 { keys.push(16); }
        if self.modifiers & 1 != 0 { keys.push(18); }
        if self.key > 0 && self.key < 258 { keys.push(self.key as u16); }
        keys.sort_unstable(); keys.dedup(); keys
    }
    pub(crate) fn reserved_codes(self) -> Vec<u8> { self.codes().into_iter().filter(|k| *k < 256 && !matches!(*k, 16..=18 | 160..=165)).map(|k| k as u8).collect() }
    pub(crate) fn conflicts(self, other: Self) -> bool {
        let a = self.codes(); let b = other.codes();
        fn family(key:u16)->u16 { match key {160|161=>16,162|163=>17,164|165=>18,_=>key} }
        fn same(a:u16,b:u16)->bool { a==b || (family(a)==family(b) && (matches!(a,16..=18)||matches!(b,16..=18))) }
        let raw_vs_generic=|raw:Self,generic:Self| raw.hid.filter(|h|h.is_raw_keyboard()).and_then(|h|h.virtual_key).is_some_and(|vk|generic.hid.is_none_or(|h|!h.is_raw_keyboard()) && generic.codes().iter().any(|k|same(vk,*k)));
        self.hid.is_some_and(|button|other.hid==Some(button)) || raw_vs_generic(self,other) || raw_vs_generic(other,self) || (!a.is_empty() && !b.is_empty() && (a.iter().all(|x|b.iter().any(|y|same(*x,*y))) || b.iter().all(|x|a.iter().any(|y|same(*x,*y))) || a.iter().any(|x| !matches!(family(*x),16..=18) && b.contains(x))))
    }
    pub(crate) fn valid(self) -> bool {
        if self.hid.is_some_and(|v|v.usage==0) {return false;}
        if !self.keys.is_empty() || self.hid.is_some() { let codes = self.codes(); return self.modifiers & !7 == 0 && !codes.contains(&7) && !(codes.contains(&256) && codes.contains(&257)); }
        self.modifiers & !7 == 0 && (self.is_mouse() || self.valid_keyboard())
    }
    pub(crate) fn valid_keyboard(self) -> bool {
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
            || keys[0].conflicts(keys[1])
        {
            return Err("เลือกชุดปุ่มลัดที่ไม่ซ้ำหรือทับซ้อนกัน".into());
        }
        Ok(())
    }
    fn as_bytes(self) -> Vec<u8> { self.values().into_iter().flat_map(Shortcut::reserved_codes).collect() }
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
        if !binding.shortcut.valid() || bindings[..index].iter().any(|item| item.shortcut.conflicts(binding.shortcut)) {
            return Err("ชุดปุ่มลัด Pattern ต้องไม่ซ้ำหรือทับซ้อนกัน".into());
        }
        Automation::validate_key_pattern(&binding.pattern)?;
        if binding.shortcut.reserved_codes().iter().any(|key| reserved.contains(key)) {
            return Err("ปุ่มลัด Pattern ซ้ำกับปุ่มลัด Macro กรุณาเปลี่ยนปุ่ม".into());
        }
        if binding.pattern.keys.iter().any(|key| reserved.contains(key)) {
            return Err("Pattern มีปุ่มที่ใช้เป็นปุ่มลัด Macro กรุณาเปลี่ยนปุ่มก่อน".into());
        }
        if binding.pattern.keys.iter().any(|key| bindings.iter().any(|item| item.shortcut.reserved_codes().contains(key))) {
            return Err("Pattern มีปุ่มเดียวกับปุ่มลัด Pattern กรุณาเปลี่ยนปุ่มลัดหรือปุ่มใน Pattern".into());
        }
    }
    Ok(())
}
#[derive(Default)]
pub struct MacroHotkeys {
    shortcut_config_lock: Mutex<()>,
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
pub fn configure_macro_hotkeys(keys:MacroShortcutKeys,params:MacroShortcutParams,state:tauri::State<'_,MacroHotkeys>,clicker:tauri::State<'_,crate::clicker_hotkey::ClickerHotkey>,automation:tauri::State<'_,Arc<Automation>>)->Result<(),String>{
    keys.validate()?;params.validate()?;
    if automation.status().mode!="idle"{return Err("กรุณาหยุดการทำงานก่อนตั้งปุ่มลัด".into())}
    #[cfg(windows)]{
        let _shared_guard=state.lock_shortcut_config()?;
        let _guard=state.configure_lock.lock().map_err(|e|e.to_string())?;
        let _pattern_guard=state.pattern_configure_lock.lock().map_err(|e|e.to_string())?;
        if clicker.active_settings()?.is_some_and(|v| keys.values().iter().any(|key| key.conflicts(v.shortcut()))) {
            return Err("ปุ่มลัด Mouse Pattern ซ้ำกับ Auto Clicker กรุณาเลือกปุ่มอื่น".into());
        }
        state.validate_macro_against_patterns(keys)?;
        if state.active_keys()?==Some(keys){*state.params.lock().map_err(|e|e.to_string())?=Some(params);return Ok(())}
        state.disable_inner()?;
        match start_macro_listener(keys,&state,Arc::clone(&automation)){
            Ok(listener)=>{*state.params.lock().map_err(|e|e.to_string())?=Some(params);*state.listener.lock().map_err(|e|e.to_string())?=Some(listener);Ok(())},
            Err(error)=>Err(error)
        }
    }
    #[cfg(not(windows))]{let _=(state,clicker,automation);Err("Windows only".into())}
}
impl MacroHotkeys {
    pub(crate) fn lock_shortcut_config(&self) -> Result<std::sync::MutexGuard<'_, ()>, String> {
        self.shortcut_config_lock.lock().map_err(|e|e.to_string())
    }
    pub(crate) fn validate_clicker_shortcut(&self, shortcut: Shortcut) -> Result<(), String> {
        if self.active_keys()?.is_some_and(|keys| keys.values().iter().any(|key| key.conflicts(shortcut))) {
            return Err("ปุ่มลัด Auto Clicker ซ้ำกับ Mouse Pattern กรุณาเลือกปุ่มอื่น".into());
        }
        #[cfg(windows)] {
            let patterns = self.patterns.lock().map_err(|e|e.to_string())?;
            if patterns.as_ref().is_some_and(|listener| listener.bindings.iter().any(|item|
                item.shortcut.conflicts(shortcut) || shortcut.reserved_codes().iter().any(|k| item.pattern.keys.contains(k)))) {
                return Err("ปุ่มลัด Auto Clicker ซ้ำกับ Keyboard Pattern กรุณาเลือกปุ่มอื่น".into());
            }
        }
        Ok(())
    }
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
            exclude_mouse_shortcuts(options, keys);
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
            if listener.bindings.iter().any(|binding| keys.values().iter().any(|key| key.conflicts(binding.shortcut))) { return Err("ปุ่มลัด Pattern ซ้ำกับ Mouse Pattern".into()); }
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
pub(crate) fn start_shortcut_listener<F: FnMut(usize) + Send + 'static>(keys: Vec<Shortcut>, mut callback: F) -> Result<(u32, std::thread::JoinHandle<()>), String> {
    use windows_sys::Win32::{System::Threading::GetCurrentThreadId, UI::WindowsAndMessaging::{GetMessageW, PeekMessageW, MSG, PM_NOREMOVE, WM_HOTKEY}};
    use self::mouse_hook::{MouseHook, MOUSE_SHORTCUT_MESSAGE};
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let handle = std::thread::spawn(move || unsafe {
        let mut msg = MSG::default();
        PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
        let _hook = match MouseHook::install(&keys) { Ok(hook) => hook, Err(error) => { let _ = tx.send(Err(error)); return; } };
        let keyboard_filter:Vec<_>=keys.iter().filter_map(|key|key.hid.filter(|button|button.is_raw_keyboard())).collect();
        let subscription = if keys.iter().any(|key|key.hid.is_some()) {match raw_hid::subscribe(Some(GetCurrentThreadId()),!keyboard_filter.is_empty(),Some(keyboard_filter)) {Ok(value)=>Some(value),Err(error)=>{let _=tx.send(Err(error));return;}}} else {None};
        if tx.send(Ok(GetCurrentThreadId())).is_ok() {
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if msg.message==raw_hid::HID_EVENT_MESSAGE {if let Some(subscription)=&subscription {while let Ok(event)=subscription.receiver.try_recv(){mouse_hook::handle_hid(event);}}continue;}
                if !shortcut_capture::capture_active() && (msg.message == WM_HOTKEY || msg.message == MOUSE_SHORTCUT_MESSAGE) && (1..=keys.len()).contains(&msg.wParam) { callback(msg.wParam - 1); }
            }
        }
    });
    let id = rx.recv_timeout(std::time::Duration::from_secs(3)).map_err(|e| e.to_string())??;
    Ok((id, handle))
}
#[cfg(windows)]
fn start_listener<F: FnMut(usize) + Send + 'static>(keys: [Shortcut; 2], callback: F) -> Result<(u32, std::thread::JoinHandle<()>), String> {
    start_shortcut_listener(keys.to_vec(), callback)
}
#[cfg(windows)]
fn start_pattern_listener(bindings: Vec<PatternBinding>, repeats: u32, delay_ms: u64, automation: Arc<Automation>) -> Result<(u32, std::thread::JoinHandle<()>), String> {
    let keys = bindings.iter().map(|item| item.shortcut).collect();
    start_shortcut_listener(keys, move |index| {
        let item = &bindings[index];
        if automation.status().mode == "idle" {
            let key = item.shortcut;
            let trigger = key.codes().into_iter().filter(|key| *key < 256).map(i32::from).collect();
            if let Err(error) = automation.start_patterns_shortcut(std::slice::from_ref(&item.pattern), repeats, delay_ms, trigger) { automation.set_error(Some(error)); }
        }
    })
}
fn validate_bindings_against_active(bindings:&[PatternBinding], state:&MacroHotkeys, clicker:&crate::clicker_hotkey::ClickerHotkey)->Result<(),String>{
    let mut active=state.active_keys()?.map(|keys|keys.values().to_vec()).unwrap_or_default();
    if let Some(settings)=clicker.active_settings()? { active.push(settings.shortcut()); }
    if bindings.iter().any(|binding|active.iter().any(|key|key.conflicts(binding.shortcut))) { return Err("ปุ่มลัด Pattern ซ้ำกับปุ่มลัดเครื่องมืออื่น".into()); }
    Ok(())
}
#[tauri::command]
pub fn enable_pattern_shortcuts(
    bindings: Vec<PatternBinding>, state: tauri::State<'_, MacroHotkeys>,
    clicker: tauri::State<'_, crate::clicker_hotkey::ClickerHotkey>,
    automation: tauri::State<'_, Arc<Automation>>,
) -> Result<(), String> {
    let _shared_guard = state.lock_shortcut_config()?;
    let mut reserved = state.active_keys()?.map(|keys| keys.as_bytes().to_vec()).unwrap_or_default();
    if let Some(settings) = clicker.active_settings()? { reserved.extend(settings.shortcut().reserved_codes()); }
    validate_pattern_bindings(&bindings, &reserved)?;
    validate_bindings_against_active(&bindings, &state, &clicker)?;
    if automation.status().mode != "idle" { return Err("กรุณาหยุดการทำงานก่อนตั้งปุ่มลัด".into()); }
    #[cfg(windows)]
    {
        let mut slot = state.patterns.lock().map_err(|e| e.to_string())?;
        if slot.is_some() { return Err("กรุณาปิดปุ่มลัด Pattern ก่อนเปลี่ยน".into()); }
        let mut reserved = state.pattern_reserved.lock().map_err(|e| e.to_string())?;
        let (id,handle) = start_pattern_listener(bindings.clone(), 1, 0, Arc::clone(&automation))?;
        *reserved = bindings.iter().flat_map(|b| b.shortcut.reserved_codes()).collect();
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
pub fn configure_pattern_shortcuts(bindings:Vec<PatternBinding>,repeats:Option<u32>,delay_ms:Option<u64>,state:tauri::State<'_,MacroHotkeys>,keyboard:tauri::State<'_,crate::keyboard_hotkeys::KeyboardHotkeys>,clicker:tauri::State<'_,crate::clicker_hotkey::ClickerHotkey>,automation:tauri::State<'_,Arc<Automation>>)->Result<(),String>{
    let repeats = repeats.unwrap_or(1);
    let delay_ms = delay_ms.unwrap_or(0);
    validate_pattern_playback(repeats, delay_ms)?;
    if automation.status().mode!="idle"{return Err("กรุณาหยุดการทำงานก่อนตั้งปุ่มลัด".into())}
    #[cfg(windows)]{
      let _shared_guard=state.lock_shortcut_config()?;
      let _macro_guard=state.configure_lock.lock().map_err(|e|e.to_string())?;
      let _guard=state.pattern_configure_lock.lock().map_err(|e|e.to_string())?;
      let mut reserved=state.active_keys()?.map(|keys|keys.as_bytes().to_vec()).unwrap_or_default();reserved.extend(keyboard.active_keys()?);
      if let Some(settings)=clicker.active_settings()? { reserved.extend(settings.shortcut().reserved_codes()); }
      if !bindings.is_empty(){validate_pattern_bindings(&bindings,&reserved)?;validate_bindings_against_active(&bindings,&state,&clicker)?;}
      state.disable_patterns_inner()?;
      if bindings.is_empty(){return Ok(())}
      match start_pattern_listener(bindings.clone(),repeats,delay_ms,Arc::clone(&automation)){
       Ok((id,handle))=>{*state.pattern_reserved.lock().map_err(|e|e.to_string())?=bindings.iter().flat_map(|b|b.shortcut.reserved_codes()).collect();*state.patterns.lock().map_err(|e|e.to_string())?=Some(PatternListener{id,bindings,handle});Ok(())},
       Err(error)=>Err(error)
      }
    }
    #[cfg(not(windows))]{let _=(state,keyboard,clicker);Err("Windows only".into())}
}
fn exclude_mouse_shortcuts(options: &mut RecordingOptions, keys: MacroShortcutKeys) {
    for key in keys.values() {
        for code in key.codes() { match code { 1 => options.mouse_left = false, 2 => options.mouse_right = false, 4 => options.mouse_middle = false, _ => {} } }
    }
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
        // Do not record physical buttons that control recording or playback.
        exclude_mouse_shortcuts(&mut params.options, keys);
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
    clicker: tauri::State<'_, crate::clicker_hotkey::ClickerHotkey>,
    automation: tauri::State<'_, Arc<Automation>>,
) -> Result<(), String> {
    keys.validate()?;
    params.validate()?;
    let _shared_guard=state.lock_shortcut_config()?;
    if clicker.active_settings()?.is_some_and(|v| keys.values().iter().any(|key| key.conflicts(v.shortcut()))) { return Err("ปุ่มลัด Mouse Pattern ซ้ำกับ Auto Clicker กรุณาเลือกปุ่มอื่น".into()); }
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
mod tests;
