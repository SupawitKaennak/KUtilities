//! Bounded, short-lived thumbnail cache; stale loads cannot repopulate after invalidation.
use iced::widget::image::Handle;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};
const MAX: usize = 50;
const TTL: Duration = Duration::from_secs(30);
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Key {
    pub path: PathBuf,
    pub id: i64,
    pub created: String,
    pub width: i64,
    pub height: i64,
}
#[derive(Default)]
struct Inner {
    generation: u64,
    entries: HashMap<Key, (Instant, Handle)>,
}
#[derive(Default)]
pub struct Cache(Mutex<Inner>);
impl Cache {
    pub fn invalidate(&self) {
        if let Ok(mut inner) = self.0.lock() {
            inner.generation = inner.generation.wrapping_add(1);
            inner.entries.clear()
        }
    }
    pub fn thumbnail(
        &self,
        path: &Path,
        id: i64,
        created: &str,
        width: i64,
        height: i64,
    ) -> Option<Handle> {
        let key = Key {
            path: path.to_path_buf(),
            id,
            created: created.into(),
            width,
            height,
        };
        self.get_or_load(key, || {
            kutilities_clipboard::history::thumbnail(path, id)
                .ok()
                .map(Handle::from_bytes)
        })
    }
    fn get_or_load(&self, key: Key, load: impl FnOnce() -> Option<Handle>) -> Option<Handle> {
        let generation = if let Ok(mut inner) = self.0.lock() {
            if let Some((at, image)) = inner.entries.get(&key) {
                if at.elapsed() < TTL {
                    return Some(image.clone());
                }
            }
            inner.entries.remove(&key);
            inner.generation
        } else {
            return None;
        };
        let handle = load()?;
        if let Ok(mut inner) = self.0.lock() {
            if inner.generation == generation {
                if inner.entries.len() >= MAX {
                    if let Some(old) = inner
                        .entries
                        .iter()
                        .min_by_key(|(_, v)| v.0)
                        .map(|(k, _)| k.clone())
                    {
                        inner.entries.remove(&old);
                    }
                }
                inner.entries.insert(key, (Instant::now(), handle.clone()));
            }
        }
        Some(handle)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn key() -> Key {
        Key {
            path: "db".into(),
            id: 1,
            created: "now".into(),
            width: 2,
            height: 2,
        }
    }
    #[test]
    fn repeated_reads_reuse_cached_handle() {
        let cache = Cache::default();
        let calls = std::cell::Cell::new(0);
        let load = || {
            calls.set(calls.get() + 1);
            Some(Handle::from_bytes(vec![1, 2]))
        };
        let first = cache.get_or_load(key(), load).unwrap();
        let second = cache.get_or_load(key(), load).unwrap();
        assert_eq!(first.id(), second.id());
        assert_eq!(calls.get(), 1);
        cache.invalidate();
        let third = cache.get_or_load(key(), load).unwrap();
        assert_ne!(first.id(), third.id());
        assert_eq!(calls.get(), 2);
    }
    #[test]
    fn in_flight_load_cannot_repopulate_after_invalidation() {
        let cache = std::sync::Arc::new(Cache::default());
        let worker = cache.clone();
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (resume_tx, resume_rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            worker.get_or_load(key(), || {
                started_tx.send(()).unwrap();
                resume_rx.recv_timeout(Duration::from_secs(3)).unwrap();
                Some(Handle::from_bytes(vec![1]))
            })
        });
        started_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        cache.invalidate();
        resume_tx.send(()).unwrap();
        thread.join().unwrap();
        assert!(cache.0.lock().unwrap().entries.is_empty());
    }
    #[test]
    fn invalidating_drops_entries_and_advances_generation() {
        let cache = Cache::default();
        {
            let mut inner = cache.0.lock().unwrap();
            inner.entries.insert(
                Key {
                    path: "one".into(),
                    id: 1,
                    created: "now".into(),
                    width: 2,
                    height: 2,
                },
                (Instant::now(), Handle::from_bytes(vec![1])),
            );
        }
        cache.invalidate();
        let inner = cache.0.lock().unwrap();
        assert!(inner.entries.is_empty());
        assert_eq!(inner.generation, 1);
    }
}
