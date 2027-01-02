//! Shared Windows shortcut, capture, and Raw HID services.
use serde::{Deserialize, Serialize};
#[doc(hidden)]
pub mod mouse_hook;
pub mod raw_hid;
pub mod shortcut_capture;

/// Owns a global listener and unregisters its hooks when it is dropped.
#[cfg(windows)]
pub struct Listener {
    id: u32,
    thread: Option<std::thread::JoinHandle<()>>,
}

#[cfg(windows)]
impl Listener {
    pub fn start<F: FnMut(usize) + Send + 'static>(
        keys: Vec<Shortcut>,
        callback: F,
    ) -> Result<Self, String> {
        if keys.is_empty()
            || keys.iter().enumerate().any(|(index, key)| {
                !key.valid() || keys[..index].iter().any(|other| key.conflicts(*other))
            })
        {
            return Err("Invalid shortcut".into());
        }
        let (id, thread) = start_shortcut_listener(keys, callback)?;
        Ok(Self {
            id,
            thread: Some(thread),
        })
    }

    pub fn stop(&mut self) -> Result<(), String> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
        if let Some(thread) = self.thread.as_ref() {
            if !thread.is_finished() && unsafe { PostThreadMessageW(self.id, WM_QUIT, 0, 0) } == 0 {
                return Err(format!(
                    "Could not stop shortcut listener: {}",
                    std::io::Error::last_os_error()
                ));
            }
        }
        if let Some(thread) = self.thread.take() {
            thread
                .join()
                .map_err(|_| "Shortcut listener failed".to_string())?;
        }
        Ok(())
    }
}

#[cfg(windows)]
impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[cfg(all(test, windows))]
mod listener_tests {
    use super::*;

    #[test]
    fn listener_dispatches_and_stops_without_sending_input() {
        if std::env::var_os("KUTILITIES_TEST_MOUSE_HOOK").is_none() {
            return;
        }
        use windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW;
        let (sender, receiver) = std::sync::mpsc::channel();
        let shortcut = Shortcut {
            key: 0x87,
            modifiers: 0,
            keys: ChordKeys::default(),
            hid: None,
        };
        let mut listener = Listener::start(vec![shortcut], move |index| {
            let _ = sender.send(index);
        })
        .unwrap();
        assert_ne!(
            unsafe { PostThreadMessageW(listener.id, mouse_hook::MOUSE_SHORTCUT_MESSAGE, 1, 0) },
            0
        );
        assert_eq!(
            receiver
                .recv_timeout(std::time::Duration::from_secs(2))
                .unwrap(),
            0
        );
        listener.stop().unwrap();
        assert!(listener.thread.is_none());
    }
}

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
    pub fn is_empty(&self) -> bool {
        self.0 == [0; 5]
    }
    pub fn contains(&self, key: u32) -> bool {
        key < 258 && (self.0[key as usize / 64] & (1 << (key % 64))) != 0
    }
    pub fn insert(&mut self, key: u32) -> bool {
        if key == 0 || key >= 258 || self.contains(key) {
            return false;
        }
        self.0[key as usize / 64] |= 1 << (key % 64);
        true
    }
    pub fn values(self) -> Vec<u16> {
        (1..=257)
            .filter(|&k| self.contains(k))
            .map(|k| k as u16)
            .collect()
    }
}
impl Serialize for ChordKeys {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.values().serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for ChordKeys {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let values = Vec::<u32>::deserialize(deserializer)?;
        let mut keys = Self::default();
        for value in values {
            if !keys.insert(value) {
                return Err(serde::de::Error::custom(
                    "duplicate or invalid shortcut key",
                ));
            }
        }
        Ok(keys)
    }
}
impl Shortcut {
    pub fn is_mouse(self) -> bool {
        self.codes()
            .iter()
            .any(|k| matches!(k, 1 | 2 | 4 | 5 | 6 | 256 | 257))
    }
    pub fn codes(self) -> Vec<u16> {
        if !self.keys.is_empty() {
            return self.keys.values();
        }
        let mut keys = Vec::new();
        if self.modifiers & 2 != 0 {
            keys.push(17);
        }
        if self.modifiers & 4 != 0 {
            keys.push(16);
        }
        if self.modifiers & 1 != 0 {
            keys.push(18);
        }
        if self.key > 0 && self.key < 258 {
            keys.push(self.key as u16);
        }
        keys.sort_unstable();
        keys.dedup();
        keys
    }
    pub fn reserved_codes(self) -> Vec<u8> {
        self.codes()
            .into_iter()
            .filter(|k| *k < 256 && !matches!(*k, 16..=18 | 160..=165))
            .map(|k| k as u8)
            .collect()
    }
    pub fn conflicts(self, other: Self) -> bool {
        let a = self.codes();
        let b = other.codes();
        fn family(key: u16) -> u16 {
            match key {
                160 | 161 => 16,
                162 | 163 => 17,
                164 | 165 => 18,
                _ => key,
            }
        }
        fn same(a: u16, b: u16) -> bool {
            a == b || (family(a) == family(b) && (matches!(a, 16..=18) || matches!(b, 16..=18)))
        }
        let raw_vs_generic = |raw: Self, generic: Self| {
            raw.hid
                .filter(|h| h.is_raw_keyboard())
                .and_then(|h| h.virtual_key)
                .is_some_and(|vk| {
                    generic.hid.is_none_or(|h| !h.is_raw_keyboard())
                        && generic.codes().iter().any(|k| same(vk, *k))
                })
        };
        self.hid.is_some_and(|button| other.hid == Some(button))
            || raw_vs_generic(self, other)
            || raw_vs_generic(other, self)
            || (!a.is_empty()
                && !b.is_empty()
                && (a.iter().all(|x| b.iter().any(|y| same(*x, *y)))
                    || b.iter().all(|x| a.iter().any(|y| same(*x, *y)))
                    || a.iter()
                        .any(|x| !matches!(family(*x), 16..=18) && b.contains(x))))
    }
    pub fn valid(self) -> bool {
        if self.hid.is_some_and(|v| v.usage == 0) {
            return false;
        }
        if !self.keys.is_empty() || self.hid.is_some() {
            let codes = self.codes();
            return self.modifiers & !7 == 0
                && !codes.contains(&7)
                && !(codes.contains(&256) && codes.contains(&257));
        }
        self.modifiers & !7 == 0 && (self.is_mouse() || self.valid_keyboard())
    }
    pub fn valid_keyboard(self) -> bool {
        let standalone = matches!(self.key, 33..=40 | 45..=46 | 96..=107 | 109..=122 | 124..=135);
        let with_modifier =
            matches!(self.key, 8 | 9 | 13 | 27 | 32 | 48..=57 | 65..=90 | 186..=192 | 219..=222);
        self.modifiers & !7 == 0 && (standalone || (with_modifier && self.modifiers != 0))
    }
}

#[cfg(windows)]
pub fn start_shortcut_listener<F: FnMut(usize) + Send + 'static>(
    keys: Vec<Shortcut>,
    mut callback: F,
) -> Result<(u32, std::thread::JoinHandle<()>), String> {
    use self::mouse_hook::{MOUSE_SHORTCUT_MESSAGE, MouseHook};
    use windows_sys::Win32::{
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::{GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, WM_HOTKEY},
    };
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let handle = std::thread::spawn(move || unsafe {
        let mut msg = MSG::default();
        PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
        let _hook = match MouseHook::install(&keys) {
            Ok(hook) => hook,
            Err(error) => {
                let _ = tx.send(Err(error));
                return;
            }
        };
        let keyboard_filter: Vec<_> = keys
            .iter()
            .filter_map(|key| key.hid.filter(|button| button.is_raw_keyboard()))
            .collect();
        let subscription = if keys.iter().any(|key| key.hid.is_some()) {
            match raw_hid::subscribe(
                Some(GetCurrentThreadId()),
                !keyboard_filter.is_empty(),
                Some(keyboard_filter),
            ) {
                Ok(value) => Some(value),
                Err(error) => {
                    let _ = tx.send(Err(error));
                    return;
                }
            }
        } else {
            None
        };
        if tx.send(Ok(GetCurrentThreadId())).is_ok() {
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if msg.message == raw_hid::HID_EVENT_MESSAGE {
                    if let Some(subscription) = &subscription {
                        while let Ok(event) = subscription.receiver.try_recv() {
                            mouse_hook::handle_hid(event);
                        }
                    }
                    continue;
                }
                if !shortcut_capture::capture_active()
                    && (msg.message == WM_HOTKEY || msg.message == MOUSE_SHORTCUT_MESSAGE)
                    && (1..=keys.len()).contains(&msg.wParam)
                {
                    callback(msg.wParam - 1);
                }
            }
        }
    });
    let id = rx
        .recv_timeout(std::time::Duration::from_secs(3))
        .map_err(|e| e.to_string())??;
    Ok((id, handle))
}
