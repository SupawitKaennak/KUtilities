//! User-controlled, bounded Windows input automation.
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};

#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::POINT,
    UI::{
        Input::KeyboardAndMouse::{
            keybd_event, GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_MOUSE,
            KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
            MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN,
            MOUSEEVENTF_RIGHTUP, MOUSEINPUT,
        },
        WindowsAndMessaging::{GetCursorPos, SetCursorPos},
    },
};

#[derive(Clone, Serialize, Deserialize)]
struct Event {
    ms: u64,
    kind: EventKind,
}
#[derive(Clone, Serialize, Deserialize)]
enum EventKind {
    Move(i32, i32),
    Key(u8, bool),
    Mouse(u8, bool),
}
#[derive(Clone, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingOptions {
    pub keys: Vec<u8>,
    pub mouse_left: bool,
    pub mouse_right: bool,
    pub mouse_middle: bool,
    pub mouse_move: bool,
}
impl RecordingOptions {
    pub fn validate(&self) -> Result<(), String> {
        if self.keys.len() > 200 || self.keys.iter().any(|&key| !Self::valid_key(key)) {
            return Err("มีปุ่มคีย์บอร์ดที่ไม่รองรับหรือสงวนไว้".into());
        }
        if self.keys.is_empty()
            && !self.mouse_left
            && !self.mouse_right
            && !self.mouse_middle
            && !self.mouse_move
        {
            return Err("เลือกปุ่มคีย์บอร์ดหรือเมาส์อย่างน้อยหนึ่งรายการ".into());
        }
        Ok(())
    }
    fn valid_key(key: u8) -> bool {
        (7..=254).contains(&key) && ![16, 17, 18].contains(&key)
    }
    fn captures(&self, code: u8) -> bool {
        match code {
            1 => self.mouse_left,
            2 => self.mouse_right,
            4 => self.mouse_middle,
            key if Self::valid_key(key) => self.keys.contains(&key),
            _ => false,
        }
    }
}
/// Key chords; repeated keys start a new chord after the preceding chord.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyPattern {
    pub keys: Vec<u8>,
    pub delay_ms: u64,
    pub hold_ms: u64,
    #[serde(default)]
    pub hold_first: bool,
    #[serde(default)]
    pub steps: Vec<KeyStep>,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyStep { pub delay_ms: u64, pub hold_ms: u64 }

fn pattern_events(patterns: &[KeyPattern]) -> Result<Vec<Event>, String> {
    if patterns.is_empty() || patterns.len() > 100 {
        return Err("ต้องมีแพตเทิร์น 1–100 ชุด".into());
    }
    let mut events = Vec::new();
    let mut time = 0u64;
    for pattern in patterns {
        if pattern.keys.is_empty() || pattern.keys.len() > 20 || pattern.delay_ms > 60_000
            || !(1..=60_000).contains(&pattern.hold_ms)
            || pattern.keys.iter().any(|&key| !RecordingOptions::valid_key(key))
        {
            return Err("แพตเทิร์นต้องมี 1–20 ปุ่ม เวลาหน่วง 0–60000 และเวลากดค้าง 1–60000 ms".into());
        }
        if pattern.hold_first {
            let first = pattern.keys[0];
            if pattern.keys[1..].contains(&first) || (!pattern.steps.is_empty() && pattern.steps.len() != pattern.keys.len()) {
                return Err("ปุ่มแรกที่กดค้างต้องไม่ซ้ำ และต้องกำหนดเวลาให้ครบทุกปุ่ม".into());
            }
            if pattern.steps.iter().any(|step| step.delay_ms > 60_000 || !(1..=60_000).contains(&step.hold_ms)) {
                return Err("เวลาของแต่ละปุ่มไม่ถูกต้อง".into());
            }
            let step_at = |index: usize| pattern.steps.get(index).cloned().unwrap_or(KeyStep {delay_ms:0,hold_ms:pattern.hold_ms});
            let first_step = step_at(0);
            time = time.checked_add(pattern.delay_ms).and_then(|v|v.checked_add(first_step.delay_ms)).filter(|&v|v<=300_000).ok_or("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที")?;
            let first_down = time;
            events.push(Event { ms: time, kind: EventKind::Key(first, true) });
            for (index, &key) in pattern.keys.iter().enumerate().skip(1) {
                let step = step_at(index);
                time = time.checked_add(step.delay_ms).filter(|&v|v<=300_000).ok_or("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที")?;
                events.push(Event { ms: time, kind: EventKind::Key(key, true) });
                time = time.checked_add(step.hold_ms).filter(|&v|v<=300_000).ok_or("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที")?;
                events.push(Event { ms: time, kind: EventKind::Key(key, false) });
            }
            time = time.max(first_down.checked_add(first_step.hold_ms).filter(|&v|v<=300_000).ok_or("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที")?);
            events.push(Event { ms: time, kind: EventKind::Key(first, false) });
            continue;
        }
        // Repeating a key starts another chord, so each occurrence has a real
        // release before its next key-down. Modifiers carry to subsequent chords.
        let mut chords:Vec<Vec<u8>>=vec![Vec::new()];let mut modifiers=Vec::new();
        for &key in &pattern.keys {
            if chords.last().unwrap().contains(&key) {chords.push(modifiers.clone());}
            if matches!(key,91|92|160..=165)&&!modifiers.contains(&key){modifiers.push(key)}
            if !chords.last().unwrap().contains(&key){chords.last_mut().unwrap().push(key)}
        }
        time=time.checked_add(pattern.delay_ms).ok_or("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที")?;
        for mut keys in chords {
            keys.sort_by_key(|key| if matches!(key, 91 | 92 | 160..=165) { 0 } else { 1 });
            let start=time;
            time=time.checked_add(pattern.hold_ms).filter(|&v|v<=300_000).ok_or("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที")?;
            for &key in &keys { events.push(Event { ms: start, kind: EventKind::Key(key, true) }); }
            for &key in keys.iter().rev() { events.push(Event { ms: time, kind: EventKind::Key(key, false) }); }
        }
    }
    Ok(events)
}

const MAX_CAPTURE_EVENTS: usize = 15_000 - 256;
fn seed_held_mouse(options: &RecordingOptions, keys: &[bool; 256], captured: &mut Vec<Event>) {
    for button in [1u8, 2, 4] {
        if options.captures(button) && keys[button as usize] {
            captured.push(Event {
                ms: 0,
                kind: EventKind::Mouse(button, true),
            });
        }
    }
}
fn finish_held_events(captured: &mut Vec<Event>, ms: u64) {
    let mut keys = [false; 256];
    let mut buttons = [false; 5];
    for event in captured.iter() {
        match event.kind {
            EventKind::Key(key, down) => keys[key as usize] = down,
            EventKind::Mouse(button, down) if (button as usize) < buttons.len() => {
                buttons[button as usize] = down
            }
            _ => {}
        }
    }
    for (button, down) in buttons.iter().enumerate() {
        if *down {
            captured.push(Event {
                ms,
                kind: EventKind::Mouse(button as u8, false),
            });
        }
    }
    for (key, down) in keys.iter().enumerate() {
        if *down {
            captured.push(Event {
                ms,
                kind: EventKind::Key(key as u8, false),
            });
        }
    }
}
fn capture_changes<F: FnMut(i32) -> bool>(
    options: &RecordingOptions,
    keys: &mut [bool; 256],
    mut read: F,
    ms: u64,
    captured: &mut Vec<Event>,
) {
    let mut changes = Vec::new();
    for code in 1..=254u8 {
        if !options.captures(code) {
            continue;
        }
        let down = read(code as i32);
        if down != keys[code as usize] {
            keys[code as usize] = down;
            changes.push((code, down));
        }
    }
    // If a modifier and another key change in one sample, preserve usable chords:
    // press modifiers first and release them last.
    changes.sort_by_key(|&(code, down)| {
        let modifier = matches!(code, 91 | 92 | 160..=165);
        if modifier && down {
            0
        } else if modifier {
            2
        } else {
            1
        }
    });
    for (code, down) in changes {
        if captured.len() >= MAX_CAPTURE_EVENTS {
            break;
        }
        let kind = if [1, 2, 4].contains(&code) {
            EventKind::Mouse(code, down)
        } else {
            EventKind::Key(code, down)
        };
        captured.push(Event { ms, kind });
    }
}
#[derive(Serialize)]
pub struct MousePathPoint {
    pub x: i32,
    pub y: i32,
    pub ms: u64,
    pub dragging: bool,
}
#[derive(Default)]
pub struct Automation {
    mode: AtomicU8,
    stop: AtomicBool,
    completed: AtomicU64,
    revision: AtomicU64,
    events: Mutex<Vec<Event>>,
    error: Mutex<Option<String>>,
}
#[derive(Serialize)]
pub struct Status {
    pub mode: &'static str,
    pub completed: u64,
    pub revision: u64,
    pub events: usize,
    pub error: Option<String>,
}
impl Automation {
    pub fn status(&self) -> Status {
        Status {
            mode: match self.mode.load(Ordering::Acquire) {
                1 => "clicking",
                2 => "recording",
                3 => "playing",
                4 => "editing",
                _ => "idle",
            },
            completed: self.completed.load(Ordering::Relaxed),
            revision: self.revision.load(Ordering::Acquire),
            events: self.events.lock().map(|v| v.len()).unwrap_or(0),
            error: self.error.lock().ok().and_then(|e| e.clone()),
        }
    }
    fn acquire(&self, mode: u8) -> Result<(), String> {
        self.mode
            .compare_exchange(0, mode, Ordering::AcqRel, Ordering::Relaxed)
            .map_err(|_| "Automation is already running".to_string())?;
        self.stop.store(false, Ordering::Release);
        self.set_error(None);
        self.completed.store(0, Ordering::Relaxed);
        Ok(())
    }
    pub fn set_error(&self, error: Option<String>) {
        if let Ok(mut value) = self.error.lock() {
            *value = error;
        }
    }
    pub fn mouse_path(&self) -> Result<Vec<MousePathPoint>, String> {
        let events = self.events.lock().map_err(|e| e.to_string())?;
        let mut held = [false; 5];
        let mut points = Vec::new();
        for event in events.iter() {
            match event.kind {
                EventKind::Move(x, y) => points.push(MousePathPoint {
                    x,
                    y,
                    ms: event.ms,
                    dragging: held.iter().any(|&down| down),
                }),
                EventKind::Mouse(button, down) if (button as usize) < held.len() => {
                    held[button as usize] = down
                }
                _ => {}
            }
        }
        Ok(points)
    }
    pub fn contains_any_key(&self, keys: &[u8]) -> Result<bool, String> {
        let events = self.events.lock().map_err(|e| e.to_string())?;
        Ok(events
            .iter()
            .any(|event| matches!(event.kind, EventKind::Key(key, _) if keys.contains(&key))))
    }
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release)
    }
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    fn wait(&self, duration: Duration) -> bool {
        let until = Instant::now() + duration;
        while Instant::now() < until {
            if self.stopped() {
                return false;
            }
            let remaining = until.saturating_duration_since(Instant::now());
            if !remaining.is_zero() {
                std::thread::sleep(remaining.min(Duration::from_millis(10)));
            }
        }
        !self.stopped()
    }
    pub fn start_clicker(
        self: &Arc<Self>,
        interval_ms: u64,
        count: u64,
        button: &str,
    ) -> Result<(), String> {
        self.start_clicker_with_delay(interval_ms, count, button, Duration::from_secs(3))
    }
    pub fn start_clicker_with_delay(
        self: &Arc<Self>,
        interval_ms: u64,
        count: u64,
        button: &str,
        delay: Duration,
    ) -> Result<(), String> {
        self.start_clicker_using(interval_ms, count, button, delay, click)
    }
    fn start_clicker_using<F>(
        self: &Arc<Self>,
        interval_ms: u64,
        count: u64,
        button: &str,
        delay: Duration,
        click_fn: F,
    ) -> Result<(), String>
    where
        F: Fn(bool) -> Result<(), String> + Send + 'static,
    {
        if !(1..=60_000).contains(&interval_ms) || !(1..=10_000).contains(&count) {
            return Err("ระยะห่างต้องอยู่ระหว่าง 1–60000 มิลลิวินาที และจำนวนครั้ง 1–10000".into());
        }
        let right = match button {
            "left" => false,
            "right" => true,
            _ => return Err("Unknown mouse button".into()),
        };
        self.acquire(1)?;
        let state = Arc::clone(self);
        std::thread::spawn(move || {
            if state.wait(delay) {
                // Request finer Windows timer resolution only while fast clicking is active.
                let _timer_resolution = TimerResolution::for_interval(interval_ms);
                for index in 0..count {
                    if state.stopped() {
                        break;
                    }
                    if let Err(error) = click_fn(right) {
                        state.set_error(Some(error));
                        break;
                    }
                    state.completed.fetch_add(1, Ordering::Relaxed);
                    if index + 1 < count && !state.wait(Duration::from_millis(interval_ms)) {
                        break;
                    }
                }
            }
            state.mode.store(0, Ordering::Release);
        });
        Ok(())
    }
    pub fn start_recording(self: &Arc<Self>, options: RecordingOptions) -> Result<(), String> {
        options.validate()?;
        self.acquire(2)?;
        self.events.lock().map_err(|e| e.to_string())?.clear();
        self.revision.fetch_add(1, Ordering::Release);
        let state = Arc::clone(self);
        std::thread::spawn(move || {
            if state.wait(Duration::from_secs(2)) {
                let _timer_resolution = TimerResolution::for_interval(5);
                let mut keys = [false; 256];
                for code in 1..=254 {
                    keys[code] = pressed(code as i32);
                }
                let mut old = cursor();
                let start = Instant::now();
                let mut captured = Vec::new();
                // Preserve the initial position so the first click replays in the right place.
                if options.mouse_move {
                    if let Some((x, y)) = old {
                        captured.push(Event {
                            ms: 0,
                            kind: EventKind::Move(x, y),
                        });
                    }
                }
                seed_held_mouse(&options, &keys, &mut captured);
                while !state.stopped()
                    && start.elapsed() < Duration::from_secs(300)
                    && captured.len() < MAX_CAPTURE_EVENTS
                {
                    let ms = start.elapsed().as_millis() as u64;
                    if options.mouse_move {
                        let position = cursor();
                        if position != old {
                            if let Some((x, y)) = position {
                                captured.push(Event {
                                    ms,
                                    kind: EventKind::Move(x, y),
                                });
                            }
                            old = position;
                        }
                    }
                    capture_changes(&options, &mut keys, pressed, ms, &mut captured);
                    state
                        .completed
                        .store(captured.len() as u64, Ordering::Relaxed);
                    std::thread::sleep(Duration::from_millis(5));
                }
                finish_held_events(
                    &mut captured,
                    start.elapsed().as_millis().min(300_000) as u64,
                );
                if let Ok(mut events) = state.events.lock() {
                    *events = captured;
                    state.revision.fetch_add(1, Ordering::Release);
                }
            }
            state.mode.store(0, Ordering::Release);
        });
        Ok(())
    }
    pub fn validate_key_pattern(pattern: &KeyPattern) -> Result<(), String> {
        pattern_events(std::slice::from_ref(pattern)).map(|_| ())
    }
    pub fn validate_key_patterns(patterns:&[KeyPattern])->Result<(),String>{pattern_events(patterns).map(|_|())}
    /// Import the keyboard-only event format written by earlier releases.
    pub fn patterns_from_legacy_json(data:&[u8])->Result<Vec<KeyPattern>,String>{
        let events:Vec<Event>=serde_json::from_slice(data).map_err(|_|"ไฟล์ Keyboard JSON ไม่ถูกต้อง")?;
        if events.is_empty()||events.len()>15_000{return Err("ไฟล์ Keyboard JSON ไม่ถูกต้อง".into())}
        let mut out=Vec::new();let mut index=0;let mut end=0u64;
        while index<events.len(){
            let start=events[index].ms;if start<end{return Err("ไฟล์นี้ไม่ใช่ Keyboard Pattern ที่รองรับ".into())}
            let mut keys=Vec::new();
            while index<events.len()&&events[index].ms==start {match &events[index].kind{EventKind::Key(k,true)=>{if keys.contains(k){return Err("ไฟล์นี้มีปุ่มกดซ้ำโดยไม่ปล่อย".into())}keys.push(*k);index+=1},_=>break}}
            if keys.is_empty()||index>=events.len(){return Err("ไฟล์นี้ไม่ใช่ Keyboard Pattern ที่รองรับ".into())}
            let release=events[index].ms;let mut released=Vec::new();
            while index<events.len()&&events[index].ms==release {match &events[index].kind{EventKind::Key(k,false)=>{if !keys.contains(k)||released.contains(k){return Err("ไฟล์นี้มีการปล่อยปุ่มไม่ถูกต้อง".into())}released.push(*k);index+=1},_=>break}}
            if release<=start||released.len()!=keys.len(){return Err("ไฟล์นี้ไม่ใช่ Keyboard Pattern ที่รองรับ".into())}
            out.push(KeyPattern{keys,delay_ms:start-end,hold_ms:release-start, ..Default::default()});end=release;
        }
        Self::validate_key_patterns(&out)?;Ok(out)
    }
    /// Run one chord independently of the currently recorded macro.
    pub fn start_pattern_shortcut(self: &Arc<Self>, pattern: &KeyPattern, trigger_keys: Vec<i32>) -> Result<(), String> {
        self.start_patterns_shortcut(std::slice::from_ref(pattern),1,0,trigger_keys)
    }
    pub fn start_patterns_shortcut(self:&Arc<Self>,patterns:&[KeyPattern],repeats:u32,delay_ms:u64,trigger_keys:Vec<i32>)->Result<(),String>{
        if !(1..=100).contains(&repeats)||delay_ms>60_000{return Err("Repeat must be 1–100 and delay 0–60000 ms".into())}
        let events = pattern_events(patterns)?;
        self.acquire(3)?;
        let state = Arc::clone(self);
        std::thread::spawn(move || {
            // Wait for the triggering keys to be released so their modifiers do not
            // accidentally change the generated chord. Closing the panel cancels this wait.
            let started = Instant::now();
            while trigger_keys.iter().any(|&key| pressed(key)) && !state.stopped() {
                if started.elapsed() >= Duration::from_secs(5) {
                    state.set_error(Some("กรุณาปล่อยปุ่มลัดก่อนเริ่ม Pattern".into()));
                    state.mode.store(0, Ordering::Release);
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            if !state.stopped() {
                let _timer_resolution = TimerResolution::for_interval(1);
                for cycle in 0..repeats {
                    if let Err(error) = state.replay_events(&events, send_key, mouse_button, move_cursor) {state.set_error(Some(error));break;}
                    if state.stopped()||(cycle+1<repeats&&!state.wait(Duration::from_millis(delay_ms))){break}
                }
            }
            state.mode.store(0, Ordering::Release);
        });
        Ok(())
    }
    pub fn start_playback(self: &Arc<Self>, repeats: u32, delay_ms: u64) -> Result<(), String> {
        if !(1..=100).contains(&repeats) || delay_ms > 60_000 {
            return Err("Repeat must be 1–100 and delay 0–60000 ms".into());
        }
        let events = self.events.lock().map_err(|e| e.to_string())?.clone();
        if events.is_empty() {
            return Err("No recorded events".into());
        }
        self.acquire(3)?;
        let state = Arc::clone(self);
        std::thread::spawn(move || {
            if state.wait(Duration::from_secs(2)) {
                // Request millisecond timer resolution during playback and release it on exit.
                let _timer_resolution = TimerResolution::for_interval(1);
                for cycle in 0..repeats {
                    if let Err(error) =
                        state.replay_events(&events, send_key, mouse_button, move_cursor)
                    {
                        state.set_error(Some(error));
                        break;
                    }
                    if state.stopped()
                        || (cycle + 1 < repeats && !state.wait(Duration::from_millis(delay_ms)))
                    {
                        break;
                    }
                }
            }
            state.mode.store(0, Ordering::Release);
        });
        Ok(())
    }
    fn replay_events<K, M, P>(
        &self,
        events: &[Event],
        mut send_key: K,
        mut send_mouse: M,
        mut move_mouse: P,
    ) -> Result<(), String>
    where
        K: FnMut(u8, bool),
        M: FnMut(u8, bool) -> Result<(), String>,
        P: FnMut(i32, i32),
    {
        let mut held = [false; 256];
        let mut buttons = [false; 5];
        let mut last = 0;
        let result = (|| {
            for event in events {
                if !self.wait(Duration::from_millis(event.ms.saturating_sub(last))) {
                    break;
                }
                last = event.ms;
                match event.kind {
                    EventKind::Move(x, y) => move_mouse(x, y),
                    EventKind::Key(key, down) => {
                        send_key(key, down);
                        held[key as usize] = down;
                    }
                    EventKind::Mouse(button, down) => {
                        send_mouse(button, down)?;
                        buttons[button as usize] = down;
                    }
                }
                self.completed.fetch_add(1, Ordering::Relaxed);
            }
            Ok(())
        })();
        for (code, down) in held.iter().enumerate() {
            if *down {
                send_key(code as u8, false);
            }
        }
        for (code, down) in buttons.iter().enumerate() {
            if *down {
                let _ = send_mouse(code as u8, false);
            }
        }
        result
    }
    /// Atomically replace the current macro with the validated pattern sequence.
    pub fn set_key_patterns(&self, patterns: &[KeyPattern]) -> Result<(), String> {
        let entries = pattern_events(patterns)?;
        self.acquire(4)?;
        let result = match self.events.lock() {
            Ok(mut events) => { *events = entries; self.revision.fetch_add(1, Ordering::Release); Ok(()) }
            Err(e) => Err(e.to_string()),
        };
        self.mode.store(0, Ordering::Release);
        result
    }
    pub fn save(&self, path: &str) -> Result<(), String> {
        use std::io::Write;
        if self.mode.load(Ordering::Acquire) != 0 {
            return Err("Stop automation first".into());
        }
        let file = std::path::Path::new(path);
        if file
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.eq_ignore_ascii_case("json"))
            != Some(true)
        {
            return Err("Use a .json filename".into());
        }
        let events = self.events.lock().map_err(|e| e.to_string())?;
        if events.is_empty() {
            return Err("No recorded events".into());
        }
        let content = serde_json::to_vec(&*events).map_err(|e| e.to_string())?;
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(file)
            .map_err(|e| e.to_string())?;
        out.write_all(&content).map_err(|e| e.to_string())
    }
    pub fn load(&self, path: &str) -> Result<(), String> {
        if self.mode.load(Ordering::Acquire) != 0 {
            return Err("Stop automation first".into());
        }
        let file = std::path::Path::new(path);
        if file
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.eq_ignore_ascii_case("json"))
            != Some(true)
        {
            return Err("Select a .json macro".into());
        }
        if file.metadata().map_err(|e| e.to_string())?.len() > 4 * 1024 * 1024 {
            return Err("Macro file too large".into());
        }
        let entries: Vec<Event> =
            serde_json::from_slice(&std::fs::read(file).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        if entries.is_empty()
            || entries.len() > 15_000
            || entries.iter().any(|e| {
                e.ms > 300_000
                    || matches!(e.kind,EventKind::Mouse(b,_) if b!=1 && b!=2 && b!=4)
                    || matches!(e.kind, EventKind::Key(0, _))
            })
            || entries.windows(2).any(|pair| pair[0].ms > pair[1].ms)
        {
            return Err("Invalid macro data".into());
        }
        *self.events.lock().map_err(|e| e.to_string())? = entries;
        self.revision.fetch_add(1, Ordering::Release);
        Ok(())
    }
    pub fn clear(&self) -> Result<(), String> {
        if self.mode.load(Ordering::Acquire) != 0 {
            return Err("Stop automation first".into());
        }
        self.events.lock().map_err(|e| e.to_string())?.clear();
        self.revision.fetch_add(1, Ordering::Release);
        Ok(())
    }
}
// Restore the previous timer request as soon as the clicker stops.
struct TimerResolution {
    #[cfg(windows)]
    active: bool,
}
impl TimerResolution {
    fn for_interval(interval_ms: u64) -> Self {
        #[cfg(windows)]
        {
            Self {
                active: interval_ms < 16
                    && unsafe { windows_sys::Win32::Media::timeBeginPeriod(1) } == 0,
            }
        }
        #[cfg(not(windows))]
        {
            let _ = interval_ms;
            Self {}
        }
    }
}
#[cfg(windows)]
impl Drop for TimerResolution {
    fn drop(&mut self) {
        if self.active {
            unsafe {
                windows_sys::Win32::Media::timeEndPeriod(1);
            }
        }
    }
}
#[cfg(windows)]
fn pressed(code: i32) -> bool {
    unsafe { GetAsyncKeyState(code) < 0 }
}
#[cfg(windows)]
fn cursor() -> Option<(i32, i32)> {
    let mut p = POINT { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut p) } != 0 {
        Some((p.x, p.y))
    } else {
        None
    }
}
#[cfg(windows)]
fn move_cursor(x: i32, y: i32) {
    unsafe {
        SetCursorPos(x, y);
    }
}
#[cfg(windows)]
fn send_key(key: u8, down: bool) {
    let extended = matches!(key, 33..=40 | 45 | 46 | 91 | 92 | 163 | 165);
    let flags =
        if down { 0 } else { KEYEVENTF_KEYUP } | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 };
    unsafe {
        keybd_event(key, 0, flags, 0);
    }
}
#[cfg(windows)]
fn mouse_button(button: u8, down: bool) -> Result<(), String> {
    let flag = match (button, down) {
        (1, true) => MOUSEEVENTF_LEFTDOWN,
        (1, false) => MOUSEEVENTF_LEFTUP,
        (2, true) => MOUSEEVENTF_RIGHTDOWN,
        (2, false) => MOUSEEVENTF_RIGHTUP,
        (4, true) => MOUSEEVENTF_MIDDLEDOWN,
        (4, false) => MOUSEEVENTF_MIDDLEUP,
        _ => return Err("Unsupported mouse button".into()),
    };
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flag,
                ..Default::default()
            },
        },
    };
    if unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) } == 1 {
        Ok(())
    } else {
        Err("Windows ไม่รับคำสั่งเมาส์ ตรวจสอบสิทธิ์ของโปรแกรมปลายทาง".into())
    }
}
#[cfg(windows)]
fn click(right: bool) -> Result<(), String> {
    let (down, up) = if right {
        (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
    } else {
        (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
    };
    let input = |flag| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flag,
                ..Default::default()
            },
        },
    };
    let pair = [input(down), input(up)];
    let sent = unsafe { SendInput(2, pair.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
    if sent == 2 {
        Ok(())
    } else {
        if sent == 1 {
            unsafe {
                SendInput(1, &pair[1], std::mem::size_of::<INPUT>() as i32);
            }
        }
        Err("Windows ไม่รับคำสั่งคลิก ตรวจสอบสิทธิ์ของโปรแกรมปลายทาง".into())
    }
}
#[cfg(not(windows))]
fn pressed(_: i32) -> bool {
    false
}
#[cfg(not(windows))]
fn cursor() -> Option<(i32, i32)> {
    None
}
#[cfg(not(windows))]
fn move_cursor(_: i32, _: i32) {}
#[cfg(not(windows))]
fn send_key(_: u8, _: bool) {}
#[cfg(not(windows))]
fn mouse_button(_: u8, _: bool) -> Result<(), String> {
    Err("Windows only".into())
}
#[cfg(not(windows))]
fn click(_: bool) -> Result<(), String> {
    Err("Windows only".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recorder_filters_keyboard_and_mouse_and_accepts_middle_button() {
        let options = RecordingOptions {
            keys: vec![65],
            mouse_left: true,
            mouse_right: false,
            mouse_middle: true,
            mouse_move: false,
        };
        assert!(options.validate().is_ok());
        let mut keys = [false; 256];
        let mut events = Vec::new();
        // A, B and all mouse buttons are down: B and right click are not selected.
        capture_changes(
            &options,
            &mut keys,
            |code| [1, 2, 4, 65, 66].contains(&code),
            10,
            &mut events,
        );
        assert_eq!(events.len(), 3);
        assert!(matches!(events[0].kind, EventKind::Mouse(1, true)));
        assert!(matches!(events[1].kind, EventKind::Mouse(4, true)));
        assert!(matches!(events[2].kind, EventKind::Key(65, true)));
        capture_changes(&options, &mut keys, |_| false, 20, &mut events);
        assert_eq!(events.len(), 6);
        assert!(matches!(events[3].kind, EventKind::Mouse(1, false)));
        assert!(matches!(events[4].kind, EventKind::Mouse(4, false)));
        assert!(matches!(events[5].kind, EventKind::Key(65, false)));
        let mut invalid = options.clone();
        invalid.keys.push(119);
        assert!(invalid.validate().is_ok());
        invalid.keys.push(16);
        assert!(invalid.validate().is_err());
        invalid.keys.clear();
        invalid.mouse_left = false;
        invalid.mouse_middle = false;
        assert!(invalid.validate().is_err());
    }
    #[test]
    fn records_mouse_already_held_and_preserves_hold_until_recording_stops() {
        let options = RecordingOptions {
            keys: vec![],
            mouse_left: true,
            mouse_right: false,
            mouse_middle: false,
            mouse_move: true,
        };
        let mut keys = [false; 256];
        keys[1] = true;
        keys[2] = true;
        let mut events = vec![Event {
            ms: 0,
            kind: EventKind::Move(10, 20),
        }];
        seed_held_mouse(&options, &keys, &mut events);
        events.push(Event {
            ms: 150,
            kind: EventKind::Move(20, 40),
        });
        finish_held_events(&mut events, 500);
        assert_eq!(events.len(), 4);
        assert!(matches!(events[1].kind, EventKind::Mouse(1, true)));
        assert!(matches!(events[3].kind, EventKind::Mouse(1, false)));
        assert_eq!(events[3].ms, 500);
    }
    #[test]
    fn replay_holds_mouse_for_recorded_duration_and_releases_on_stop() {
        let state = Arc::new(Automation::default());
        let observed = Arc::new(Mutex::new(Vec::new()));
        let output = observed.clone();
        let started = Instant::now();
        let events = vec![
            Event {
                ms: 0,
                kind: EventKind::Mouse(1, true),
            },
            Event {
                ms: 120,
                kind: EventKind::Mouse(1, false),
            },
        ];
        state
            .replay_events(
                &events,
                |_, _| {},
                move |button, down| {
                    output
                        .lock()
                        .unwrap()
                        .push((button, down, started.elapsed()));
                    Ok(())
                },
                |_, _| {},
            )
            .unwrap();
        let observed = observed.lock().unwrap();
        assert_eq!(observed.len(), 2);
        assert_eq!((observed[0].0, observed[0].1), (1, true));
        assert_eq!((observed[1].0, observed[1].1), (1, false));
        assert!(observed[1].2.saturating_sub(observed[0].2) >= Duration::from_millis(100));
        drop(observed);
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = state.clone();
        let thread = std::thread::spawn(move || {
            let events = vec![
                Event {
                    ms: 0,
                    kind: EventKind::Mouse(4, true),
                },
                Event {
                    ms: 1000,
                    kind: EventKind::Mouse(4, false),
                },
            ];
            worker
                .replay_events(
                    &events,
                    |_, _| {},
                    move |button, down| {
                        tx.send((button, down)).unwrap();
                        Ok(())
                    },
                    |_, _| {},
                )
                .unwrap();
        });
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), (4, true));
        state.stop();
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), (4, false));
        thread.join().unwrap();
    }
    #[test]
    fn failed_mouse_release_is_retried_during_cleanup() {
        let state = Automation::default();
        let mut calls = Vec::new();
        let events = vec![
            Event {
                ms: 0,
                kind: EventKind::Mouse(2, true),
            },
            Event {
                ms: 0,
                kind: EventKind::Mouse(2, false),
            },
        ];
        let result = state.replay_events(
            &events,
            |_, _| {},
            |button, down| {
                calls.push((button, down));
                if calls.len() == 2 {
                    Err("input rejected".into())
                } else {
                    Ok(())
                }
            },
            |_, _| {},
        );
        assert!(result.is_err());
        assert_eq!(calls, vec![(2, true), (2, false), (2, false)]);
    }
    #[test]
    fn mouse_path_reports_drag_state_and_changes_revision_on_load_and_clear() {
        let file =
            std::env::temp_dir().join(format!("kutilities-path-{}.json", std::process::id()));
        std::fs::write(&file,br#"[{"ms":0,"kind":{"Move":[-100,25]}},{"ms":10,"kind":{"Mouse":[1,true]}},{"ms":20,"kind":{"Move":[20,45]}},{"ms":30,"kind":{"Mouse":[1,false]}},{"ms":40,"kind":{"Move":[30,-5]}}]"#).unwrap();
        let state = Automation::default();
        let before = state.status().revision;
        state.load(file.to_str().unwrap()).unwrap();
        assert!(state.status().revision > before);
        let points = state.mouse_path().unwrap();
        assert_eq!(points.len(), 3);
        assert_eq!(
            (points[0].x, points[0].y, points[0].ms, points[0].dragging),
            (-100, 25, 0, false)
        );
        assert_eq!(
            (points[1].x, points[1].y, points[1].dragging),
            (20, 45, true)
        );
        assert_eq!(
            (points[2].x, points[2].y, points[2].dragging),
            (30, -5, false)
        );
        let revision = state.status().revision;
        state.clear().unwrap();
        assert!(state.status().revision > revision);
        assert!(state.mouse_path().unwrap().is_empty());
        std::fs::remove_file(file).unwrap();
    }
    #[test]
    fn f8_is_a_regular_recordable_key() {
        let options = RecordingOptions {
            keys: vec![119],
            mouse_left: false,
            mouse_right: false,
            mouse_middle: false,
            mouse_move: false,
        };
        assert!(options.validate().is_ok());
        let mut keys = [false; 256];
        let mut events = Vec::new();
        capture_changes(&options, &mut keys, |code| code == 119, 10, &mut events);
        capture_changes(&options, &mut keys, |_| false, 20, &mut events);
        assert_eq!(events.len(), 2);
        assert!(matches!(events[0].kind, EventKind::Key(119, true)));
        assert!(matches!(events[1].kind, EventKind::Key(119, false)));
    }
    #[test]
    fn patterns_compile_chords_with_delays_and_reject_invalid_sequences() {
        let patterns = vec![
            KeyPattern { keys: vec![65, 162, 66], delay_ms: 25, hold_ms: 50, ..Default::default()},
            KeyPattern { keys: vec![67], delay_ms: 100, hold_ms: 10, ..Default::default()},
        ];
        let events = pattern_events(&patterns).unwrap();
        let actual: Vec<_> = events.iter().map(|e| match e.kind {
            EventKind::Key(k, down) => (e.ms, k, down), _ => panic!("expected key"),
        }).collect();
        assert_eq!(actual, vec![(25,162,true),(25,65,true),(25,66,true),
            (75,66,false),(75,65,false),(75,162,false),(175,67,true),(185,67,false)]);
        let state = Automation::default();
        state.set_key_patterns(&patterns).unwrap();
        assert_eq!(state.status().events, 8);
        let repeated=pattern_events(&[KeyPattern {keys:vec![162,65,65],delay_ms:0,hold_ms:10, ..Default::default()}]).unwrap();
        let sent:Vec<_>=repeated.iter().map(|e|match e.kind{EventKind::Key(k,down)=>(e.ms,k,down),_=>panic!("expected key")}).collect();
        assert_eq!(sent,vec![(0,162,true),(0,65,true),(10,65,false),(10,162,false),(10,162,true),(10,65,true),(20,65,false),(20,162,false)]);
        assert!(state.set_key_patterns(&[KeyPattern {keys:vec![65],delay_ms:60_001,hold_ms:1, ..Default::default()}]).is_err());
        assert!(state.set_key_patterns(&[KeyPattern {keys:vec![65],delay_ms:0,hold_ms:0, ..Default::default()}]).is_err());
        assert_eq!(state.status().events, 8, "invalid edits must not overwrite the macro");
        state.mode.store(3, Ordering::Release);
        assert!(state.set_key_patterns(&patterns).is_err());
        assert_eq!(state.status().events, 8);
    }
    #[test]
    fn hold_first_key_while_playing_individually_timed_steps_and_release_on_stop() {
        let pattern = KeyPattern {keys:vec![65,66,67],delay_ms:10,hold_ms:100,hold_first:true,steps:vec![
            KeyStep{delay_ms:5,hold_ms:10},KeyStep{delay_ms:20,hold_ms:30},KeyStep{delay_ms:40,hold_ms:50},
        ]};
        let events = pattern_events(&[pattern.clone()]).unwrap();
        let actual:Vec<_>=events.iter().map(|e|match e.kind{EventKind::Key(k,down)=>(e.ms,k,down),_=>panic!("expected key")}).collect();
        assert_eq!(actual,vec![(15,65,true),(35,66,true),(65,66,false),(105,67,true),(155,67,false),(155,65,false)]);
        let encoded=serde_json::to_vec(&pattern).unwrap();let decoded:KeyPattern=serde_json::from_slice(&encoded).unwrap();assert!(decoded.hold_first);assert_eq!(decoded.steps.len(),3);
        let old:KeyPattern=serde_json::from_str(r#"{"keys":[65],"delayMs":0,"holdMs":1}"#).unwrap();assert!(!old.hold_first);assert!(old.steps.is_empty());
        let mut invalid=pattern.clone();invalid.keys.push(65);assert!(pattern_events(&[invalid]).is_err());
        let state = Arc::new(Automation::default());let worker_state=Arc::clone(&state);let sent=Arc::new(Mutex::new(Vec::new()));let worker_sent=Arc::clone(&sent);
        let worker=std::thread::spawn(move||{let mut events=pattern_events(&[pattern]).unwrap();for event in &mut events{event.ms*=100;}worker_state.replay_events(&events,|k,down|worker_sent.lock().unwrap().push((k,down)),|_,_|Ok(()),|_,_|{}).unwrap();});
        let deadline=Instant::now()+Duration::from_secs(3);while sent.lock().unwrap().is_empty()&&Instant::now()<deadline{std::thread::sleep(Duration::from_millis(2));}
        assert!(!sent.lock().unwrap().is_empty());state.stop();worker.join().unwrap();let sent=sent.lock().unwrap();assert_eq!(sent.first(),Some(&(65,true)));assert!(sent.contains(&(65,false)));
    }
    #[test]
    fn imports_legacy_keyboard_patterns_without_accepting_mouse_events(){
        let source=pattern_events(&[KeyPattern{keys:vec![162,65,65],delay_ms:10,hold_ms:20, ..Default::default()}]).unwrap();
        let data=serde_json::to_vec(&source).unwrap();let restored=Automation::patterns_from_legacy_json(&data).unwrap();
        assert_eq!(restored.len(),2);assert_eq!(restored[0].keys,vec![162,65]);assert_eq!(restored[1].keys,vec![162,65]);
        assert!(Automation::patterns_from_legacy_json(br#"[{"ms":0,"kind":{"Mouse":[1,true]}}]"#).is_err());
    }

    #[test]
    fn pattern_playback_preserves_key_overlap_delay_and_releases_on_stop() {
        let state = Automation::default();
        let sequence = pattern_events(&[
            KeyPattern { keys: vec![65, 162], delay_ms: 0, hold_ms: 25, ..Default::default()},
            KeyPattern { keys: vec![66], delay_ms: 30, hold_ms: 1, ..Default::default()},
        ]).unwrap();
        let start = Instant::now();
        let mut sent = Vec::new();
        state.replay_events(&sequence, |key, down| sent.push((key, down, start.elapsed())),
            |_, _| Ok(()), |_, _| {}).unwrap();
        assert_eq!(sent.iter().map(|&(key, down, _)| (key, down)).collect::<Vec<_>>(),
            vec![(162,true),(65,true),(65,false),(162,false),(66,true),(66,false)]);
        assert!(sent[2].2 >= Duration::from_millis(25));
        assert!(sent[4].2 >= Duration::from_millis(55));
        let state = Arc::new(Automation::default());
        let worker_state = Arc::clone(&state);
        let calls = Arc::new(Mutex::new(Vec::new()));
        let worker_calls = Arc::clone(&calls);
        let worker = std::thread::spawn(move || {
            let events = pattern_events(&[KeyPattern {keys:vec![162,65],delay_ms:0,hold_ms:60_000, ..Default::default()}]).unwrap();
            worker_state.replay_events(&events, |key, down| worker_calls.lock().unwrap().push((key,down)), |_, _| Ok(()), |_, _| {}).unwrap();
        });
        let deadline = Instant::now() + Duration::from_secs(2);
        while calls.lock().unwrap().len() < 2 && Instant::now() < deadline { std::thread::sleep(Duration::from_millis(1)); }
        state.stop();
        worker.join().unwrap();
        let calls = calls.lock().unwrap();
        assert!(calls.contains(&(162, false)) && calls.contains(&(65, false)));
    }

    #[test]
    fn pattern_shortcut_can_be_cancelled_without_replacing_the_current_macro() {
        let state = Arc::new(Automation::default());
        let original = KeyPattern {keys:vec![65],delay_ms:0,hold_ms:10, ..Default::default()};
        state.set_key_patterns(&[original]).unwrap();
        let revision = state.status().revision;
        let pattern = KeyPattern {keys:vec![66],delay_ms:60_000,hold_ms:10, ..Default::default()};
        state.start_pattern_shortcut(&pattern, vec![]).unwrap();
        assert_eq!(state.status().mode, "playing");
        assert!(state.start_pattern_shortcut(&pattern, vec![]).is_err());
        state.stop();
        let deadline = Instant::now() + Duration::from_secs(2);
        while state.status().mode != "idle" && Instant::now() < deadline { std::thread::sleep(Duration::from_millis(2)); }
        assert_eq!(state.status().mode, "idle");
        assert_eq!(state.status().revision, revision);
        assert_eq!(state.status().events, 2);
        assert!(state.contains_any_key(&[65]).unwrap());
        assert!(!state.contains_any_key(&[66]).unwrap());
    }
    #[test]
    fn recorder_orders_simultaneous_modifier_chords() {
        let options = RecordingOptions {
            keys: vec![65, 162],
            mouse_left: false,
            mouse_right: false,
            mouse_middle: false,
            mouse_move: false,
        };
        let mut keys = [false; 256];
        let mut events = Vec::new();
        capture_changes(
            &options,
            &mut keys,
            |code| code == 65 || code == 162,
            10,
            &mut events,
        );
        capture_changes(&options, &mut keys, |_| false, 20, &mut events);
        assert!(matches!(events[0].kind, EventKind::Key(162, true)));
        assert!(matches!(events[1].kind, EventKind::Key(65, true)));
        assert!(matches!(events[2].kind, EventKind::Key(65, false)));
        assert!(matches!(events[3].kind, EventKind::Key(162, false)));
    }
    #[test]
    fn macro_files_round_trip_and_reject_invalid_input() {
        let path = std::env::temp_dir().join(format!(
            "kutils-macro-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let state = Automation::default();
        state.events.lock().unwrap().push(Event {
            ms: 0,
            kind: EventKind::Key(65, true),
        });
        state.events.lock().unwrap().push(Event {
            ms: 20,
            kind: EventKind::Key(65, false),
        });
        state.save(path.to_str().unwrap()).unwrap();
        assert!(state.save(path.to_str().unwrap()).is_err());
        state.clear().unwrap();
        state.load(path.to_str().unwrap()).unwrap();
        assert_eq!(state.status().events, 2);
        std::fs::write(
            &path,
            br#"[{"ms":20,"kind":{"Key":[65,true]}},{"ms":10,"kind":{"Key":[65,false]}}]"#,
        )
        .unwrap();
        assert!(state.load(path.to_str().unwrap()).is_err());
        std::fs::write(
            &path,
            br#"[{"ms":0,"kind":{"Mouse":[4,true]}},{"ms":10,"kind":{"Mouse":[4,false]}}]"#,
        )
        .unwrap();
        state.load(path.to_str().unwrap()).unwrap();
        assert_eq!(state.status().events, 2);
        std::fs::write(
            &path,
            br#"[{"ms":0,"kind":{"Key":[119,true]}},{"ms":10,"kind":{"Key":[119,false]}}]"#,
        )
        .unwrap();
        state.load(path.to_str().unwrap()).unwrap();
        assert_eq!(state.status().events, 2);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn clicker_completes_stops_and_reports_input_errors() {
        let state = Arc::new(Automation::default());
        let clicks = Arc::new(AtomicU64::new(0));
        let called = Arc::clone(&clicks);
        state
            .start_clicker_using(50, 3, "right", Duration::ZERO, move |right| {
                assert!(right);
                called.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while state.status().mode != "idle" && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(state.status().mode, "idle");
        assert_eq!(state.status().completed, 3);
        assert_eq!(clicks.load(Ordering::SeqCst), 3);
        let called = Arc::clone(&clicks);
        state
            .start_clicker_using(50, 100, "left", Duration::ZERO, move |_| {
                called.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while state.status().completed == 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        state.stop();
        let deadline = Instant::now() + Duration::from_secs(2);
        while state.status().mode != "idle" && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(state.status().mode, "idle");
        assert!(state.status().completed < 100);
        state
            .start_clicker_using(50, 1, "left", Duration::ZERO, |_| {
                Err("input rejected".into())
            })
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while state.status().mode != "idle" && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(state.status().completed, 0);
        assert_eq!(state.status().error.as_deref(), Some("input rejected"));
    }
    #[test]
    fn shorter_intervals_run_faster_and_long_waits_can_be_stopped() {
        fn measure(interval: u64) -> Duration {
            let state = Arc::new(Automation::default());
            let start = Instant::now();
            state
                .start_clicker_using(interval, 20, "left", Duration::ZERO, |_| Ok(()))
                .unwrap();
            let deadline = start + Duration::from_secs(5);
            while state.status().mode != "idle" && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(state.status().completed, 20);
            start.elapsed()
        }
        let fast = measure(1);
        let slow = measure(50);
        eprintln!(
            "20 simulated clicks: 1 ms interval {:?}; 50 ms interval {:?}",
            fast, slow
        );
        assert!(fast < slow / 2, "shorter interval did not improve timing");
        let state = Arc::new(Automation::default());
        state
            .start_clicker_using(60_000, 2, "left", Duration::ZERO, |_| Ok(()))
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while state.status().completed == 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(state.status().completed, 1);
        let stop = Instant::now();
        state.stop();
        while state.status().mode != "idle" && stop.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(state.status().mode, "idle");
        assert!(stop.elapsed() < Duration::from_secs(1));
    }
    #[test]
    fn rejects_unbounded_clicks_and_empty_macro() {
        let a = Arc::new(Automation::default());
        assert!(a.start_clicker(0, 20, "left").is_err());
        assert!(a.start_clicker(100, 0, "left").is_err());
        assert!(a.start_playback(1, 0).is_err());
        assert!(a.start_playback(0, 0).is_err());
        assert_eq!(a.status().mode, "idle");
    }
}
