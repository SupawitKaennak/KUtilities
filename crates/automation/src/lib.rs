//! User-controlled, bounded Windows input automation.
use serde::Serialize;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

mod model;
mod platform;

use model::{
    Event, EventKind, MAX_CAPTURE_EVENTS, capture_changes, finish_held_events, pattern_events,
    seed_held_mouse,
};
pub use model::{KeyPattern, KeyStep, RecordingOptions};
use platform::{TimerResolution, click, cursor, mouse_button, move_cursor, pressed, send_key};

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
/// Release the automation mode even when a worker or edit operation exits early.
struct ModeGuard<'a>(&'a AtomicU8);
impl Drop for ModeGuard<'_> {
    fn drop(&mut self) {
        self.0.store(0, Ordering::Release);
    }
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
    fn edit_guard(&self) -> Result<ModeGuard<'_>, String> {
        self.mode
            .compare_exchange(0, 4, Ordering::AcqRel, Ordering::Relaxed)
            .map_err(|_| "Stop automation first".to_string())?;
        Ok(ModeGuard(&self.mode))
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
            let _mode = ModeGuard(&state.mode);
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
        });
        Ok(())
    }
    pub fn start_recording(self: &Arc<Self>, options: RecordingOptions) -> Result<(), String> {
        options.validate()?;
        self.acquire(2)?;
        match self.events.lock() {
            Ok(mut events) => events.clear(),
            Err(error) => {
                self.mode.store(0, Ordering::Release);
                return Err(error.to_string());
            }
        }
        self.revision.fetch_add(1, Ordering::Release);
        let state = Arc::clone(self);
        std::thread::spawn(move || {
            let _mode = ModeGuard(&state.mode);
            if state.wait(Duration::from_secs(2)) {
                let _timer_resolution = TimerResolution::for_interval(5);
                let mut keys = [false; 256];
                let codes = options.captured_codes();
                for &code in &codes {
                    keys[code as usize] = pressed(code as i32);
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
                    capture_changes(&codes, &mut keys, pressed, ms, &mut captured);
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
        });
        Ok(())
    }
    pub fn validate_key_pattern(pattern: &KeyPattern) -> Result<(), String> {
        pattern_events(std::slice::from_ref(pattern)).map(|_| ())
    }
    pub fn validate_key_patterns(patterns: &[KeyPattern]) -> Result<(), String> {
        pattern_events(patterns).map(|_| ())
    }
    /// Import the keyboard-only event format written by earlier releases.
    pub fn patterns_from_legacy_json(data: &[u8]) -> Result<Vec<KeyPattern>, String> {
        let events: Vec<Event> =
            serde_json::from_slice(data).map_err(|_| "ไฟล์ Keyboard JSON ไม่ถูกต้อง")?;
        if events.is_empty() || events.len() > 15_000 {
            return Err("ไฟล์ Keyboard JSON ไม่ถูกต้อง".into());
        }
        let mut out = Vec::new();
        let mut index = 0;
        let mut end = 0u64;
        while index < events.len() {
            let start = events[index].ms;
            if start < end {
                return Err("ไฟล์นี้ไม่ใช่ Keyboard Pattern ที่รองรับ".into());
            }
            let mut keys = Vec::new();
            while index < events.len() && events[index].ms == start {
                match &events[index].kind {
                    EventKind::Key(k, true) => {
                        if keys.contains(k) {
                            return Err("ไฟล์นี้มีปุ่มกดซ้ำโดยไม่ปล่อย".into());
                        }
                        keys.push(*k);
                        index += 1
                    }
                    _ => break,
                }
            }
            if keys.is_empty() || index >= events.len() {
                return Err("ไฟล์นี้ไม่ใช่ Keyboard Pattern ที่รองรับ".into());
            }
            let release = events[index].ms;
            let mut released = Vec::new();
            while index < events.len() && events[index].ms == release {
                match &events[index].kind {
                    EventKind::Key(k, false) => {
                        if !keys.contains(k) || released.contains(k) {
                            return Err("ไฟล์นี้มีการปล่อยปุ่มไม่ถูกต้อง".into());
                        }
                        released.push(*k);
                        index += 1
                    }
                    _ => break,
                }
            }
            if release <= start || released.len() != keys.len() {
                return Err("ไฟล์นี้ไม่ใช่ Keyboard Pattern ที่รองรับ".into());
            }
            out.push(KeyPattern {
                keys,
                delay_ms: start - end,
                hold_ms: release - start,
                ..Default::default()
            });
            end = release;
        }
        Self::validate_key_patterns(&out)?;
        Ok(out)
    }
    /// Run one chord independently of the currently recorded macro.
    pub fn start_pattern_shortcut(
        self: &Arc<Self>,
        pattern: &KeyPattern,
        trigger_keys: Vec<i32>,
    ) -> Result<(), String> {
        self.start_patterns_shortcut(std::slice::from_ref(pattern), 1, 0, trigger_keys)
    }
    pub fn start_patterns_shortcut(
        self: &Arc<Self>,
        patterns: &[KeyPattern],
        repeats: u32,
        delay_ms: u64,
        trigger_keys: Vec<i32>,
    ) -> Result<(), String> {
        if !(1..=100).contains(&repeats) || delay_ms > 60_000 {
            return Err("Repeat must be 1–100 and delay 0–60000 ms".into());
        }
        let events = pattern_events(patterns)?;
        self.acquire(3)?;
        let state = Arc::clone(self);
        std::thread::spawn(move || {
            let _mode = ModeGuard(&state.mode);
            // Wait for the triggering keys to be released so their modifiers do not
            // accidentally change the generated chord. Closing the panel cancels this wait.
            let started = Instant::now();
            while trigger_keys.iter().any(|&key| pressed(key)) && !state.stopped() {
                if started.elapsed() >= Duration::from_secs(5) {
                    state.set_error(Some("กรุณาปล่อยปุ่มลัดก่อนเริ่ม Pattern".into()));
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            if !state.stopped() {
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
        });
        Ok(())
    }
    pub fn start_playback(self: &Arc<Self>, repeats: u32, delay_ms: u64) -> Result<(), String> {
        if !(1..=100).contains(&repeats) || delay_ms > 60_000 {
            return Err("Repeat must be 1–100 and delay 0–60000 ms".into());
        }
        self.acquire(3)?;
        let events = match self.events.lock() {
            Ok(events) => events.clone(),
            Err(error) => {
                self.mode.store(0, Ordering::Release);
                return Err(error.to_string());
            }
        };
        if events.is_empty() {
            self.mode.store(0, Ordering::Release);
            return Err("No recorded events".into());
        }
        let state = Arc::clone(self);
        std::thread::spawn(move || {
            let _mode = ModeGuard(&state.mode);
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
        let _mode = ModeGuard(&self.mode);
        match self.events.lock() {
            Ok(mut events) => {
                *events = entries;
                self.revision.fetch_add(1, Ordering::Release);
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn save(&self, path: &str) -> Result<(), String> {
        use std::io::Write;
        let _mode = self.edit_guard()?;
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
        let _mode = self.edit_guard()?;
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
        let _mode = self.edit_guard()?;
        self.events.lock().map_err(|e| e.to_string())?.clear();
        self.revision.fetch_add(1, Ordering::Release);
        Ok(())
    }
}
#[cfg(test)]
mod tests;
