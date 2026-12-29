//! Recording and pattern representation shared by the automation engine.
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Event {
    pub(super) ms: u64,
    pub(super) kind: EventKind,
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) enum EventKind {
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
    /// Compute once per recording instead of scanning every possible key on each sample.
    pub(super) fn captured_codes(&self) -> Vec<u8> {
        (1..=254).filter(|&code| self.captures(code)).collect()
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
pub struct KeyStep {
    pub delay_ms: u64,
    pub hold_ms: u64,
}

pub(super) fn pattern_events(patterns: &[KeyPattern]) -> Result<Vec<Event>, String> {
    if patterns.is_empty() || patterns.len() > 100 {
        return Err("ต้องมีแพตเทิร์น 1–100 ชุด".into());
    }
    let mut events = Vec::new();
    let mut time = 0u64;
    for pattern in patterns {
        if pattern.keys.is_empty()
            || pattern.keys.len() > 20
            || pattern.delay_ms > 60_000
            || !(1..=60_000).contains(&pattern.hold_ms)
            || pattern
                .keys
                .iter()
                .any(|&key| !RecordingOptions::valid_key(key))
        {
            return Err("แพตเทิร์นต้องมี 1–20 ปุ่ม เวลาหน่วง 0–60000 และเวลากดค้าง 1–60000 ms".into());
        }
        if pattern.hold_first {
            let first = pattern.keys[0];
            if pattern.keys[1..].contains(&first)
                || (!pattern.steps.is_empty() && pattern.steps.len() != pattern.keys.len())
            {
                return Err("ปุ่มแรกที่กดค้างต้องไม่ซ้ำ และต้องกำหนดเวลาให้ครบทุกปุ่ม".into());
            }
            if pattern
                .steps
                .iter()
                .any(|step| step.delay_ms > 60_000 || !(1..=60_000).contains(&step.hold_ms))
            {
                return Err("เวลาของแต่ละปุ่มไม่ถูกต้อง".into());
            }
            let step_at = |index: usize| {
                pattern.steps.get(index).cloned().unwrap_or(KeyStep {
                    delay_ms: 0,
                    hold_ms: pattern.hold_ms,
                })
            };
            let first_step = step_at(0);
            time = time
                .checked_add(pattern.delay_ms)
                .and_then(|v| v.checked_add(first_step.delay_ms))
                .filter(|&v| v <= 300_000)
                .ok_or("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที")?;
            let first_down = time;
            events.push(Event {
                ms: time,
                kind: EventKind::Key(first, true),
            });
            for (index, &key) in pattern.keys.iter().enumerate().skip(1) {
                let step = step_at(index);
                time = time
                    .checked_add(step.delay_ms)
                    .filter(|&v| v <= 300_000)
                    .ok_or("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที")?;
                events.push(Event {
                    ms: time,
                    kind: EventKind::Key(key, true),
                });
                time = time
                    .checked_add(step.hold_ms)
                    .filter(|&v| v <= 300_000)
                    .ok_or("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที")?;
                events.push(Event {
                    ms: time,
                    kind: EventKind::Key(key, false),
                });
            }
            time = time.max(
                first_down
                    .checked_add(first_step.hold_ms)
                    .filter(|&v| v <= 300_000)
                    .ok_or("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที")?,
            );
            events.push(Event {
                ms: time,
                kind: EventKind::Key(first, false),
            });
            continue;
        }
        // Repeating a key starts another chord, so each occurrence has a real
        // release before its next key-down. Modifiers carry to subsequent chords.
        let mut chords: Vec<Vec<u8>> = vec![Vec::new()];
        let mut modifiers = Vec::new();
        for &key in &pattern.keys {
            if chords.last().unwrap().contains(&key) {
                chords.push(modifiers.clone());
            }
            if matches!(key, 91 | 92 | 160..=165) && !modifiers.contains(&key) {
                modifiers.push(key)
            }
            if !chords.last().unwrap().contains(&key) {
                chords.last_mut().unwrap().push(key)
            }
        }
        time = time
            .checked_add(pattern.delay_ms)
            .ok_or("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที")?;
        for mut keys in chords {
            keys.sort_by_key(|key| {
                if matches!(key, 91 | 92 | 160..=165) {
                    0
                } else {
                    1
                }
            });
            let start = time;
            time = time
                .checked_add(pattern.hold_ms)
                .filter(|&v| v <= 300_000)
                .ok_or("เวลารวมของแพตเทิร์นต้องไม่เกิน 5 นาที")?;
            for &key in &keys {
                events.push(Event {
                    ms: start,
                    kind: EventKind::Key(key, true),
                });
            }
            for &key in keys.iter().rev() {
                events.push(Event {
                    ms: time,
                    kind: EventKind::Key(key, false),
                });
            }
        }
    }
    Ok(events)
}

pub(super) const MAX_CAPTURE_EVENTS: usize = 15_000 - 256;
pub(super) fn seed_held_mouse(
    options: &RecordingOptions,
    keys: &[bool; 256],
    captured: &mut Vec<Event>,
) {
    for button in [1u8, 2, 4] {
        if options.captures(button) && keys[button as usize] {
            captured.push(Event {
                ms: 0,
                kind: EventKind::Mouse(button, true),
            });
        }
    }
}
pub(super) fn finish_held_events(captured: &mut Vec<Event>, ms: u64) {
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
pub(super) fn capture_changes<F: FnMut(i32) -> bool>(
    codes: &[u8],
    keys: &mut [bool; 256],
    mut read: F,
    ms: u64,
    captured: &mut Vec<Event>,
) {
    let mut changes = Vec::new();
    for &code in codes {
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
