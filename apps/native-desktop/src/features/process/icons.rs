//! Bounded process-icon cache. New executable icons are read off the UI thread.
use iced::widget::image::Handle;
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
const MAX_ICONS: usize = 512;
pub const PER_REFRESH: usize = 16;
type Entry = (Option<Handle>, Instant);
static CACHE: OnceLock<Mutex<HashMap<String, Entry>>> = OnceLock::new();
const TTL: Duration = Duration::from_secs(300);
pub fn get(pid: u32, token: Option<&str>, path: &str, budget: &mut usize) -> Option<Handle> {
    if path.is_empty() {
        return None;
    }
    let key = path.to_lowercase();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut map) = cache.lock() {
        if let Some((icon, stored)) = map.get(&key) {
            if stored.elapsed() < TTL {
                return icon.clone();
            }
            map.remove(&key);
        }
        if map.len() >= MAX_ICONS {
            map.retain(|_, (_, stored)| stored.elapsed() < TTL);
        }
        if map.len() >= MAX_ICONS {
            return None;
        }
    }
    let token = token?;
    if *budget == 0 {
        return None;
    }
    *budget -= 1;
    let result = kutilities_system_monitor::process_icon::for_process(pid, token).and_then(
        |(actual, icon)| {
            if !actual.to_string_lossy().eq_ignore_ascii_case(path) {
                return None;
            }
            Some(Handle::from_rgba(icon.width, icon.height, icon.rgba))
        },
    );
    if let Ok(mut map) = cache.lock() {
        if map.len() < MAX_ICONS {
            map.insert(key, (result.clone(), Instant::now()));
        }
    }
    result
}
#[cfg(test)]
mod tests {
    #[test]
    fn skips_unidentified_processes_without_consuming_budget() {
        let mut budget = 1;
        assert!(super::get(std::process::id(), None, "C:/invalid", &mut budget).is_none());
        assert_eq!(budget, 1);
    }
}
