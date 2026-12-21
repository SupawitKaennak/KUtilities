use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
const MAX_FILES: usize = 5000;
const MAX_ENTRIES: usize = 30000;
const MIN_AGE: Duration = Duration::from_secs(24 * 60 * 60);
#[derive(Clone, Serialize)]
pub struct Item {
    pub id: usize,
    pub path: String,
    pub size: u64,
    pub modified_ms: u64,
    pub status: String,
    pub error: Option<String>,
}
#[derive(Clone, Serialize, Default)]
pub struct Snapshot {
    pub stage: String,
    pub root: String,
    pub items: Vec<Item>,
    pub skipped: u64,
    pub limited: bool,
    pub error: Option<String>,
}
#[derive(Clone)]
struct Candidate {
    path: PathBuf,
    size: u64,
    modified: SystemTime,
}
#[derive(Default)]
struct Data {
    snapshot: Snapshot,
    candidates: Vec<Candidate>,
    root: PathBuf,
}
struct Job {
    cancel: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}
#[derive(Default)]
pub struct Manager {
    data: Arc<Mutex<Data>>,
    job: Mutex<Option<Job>>,
}
fn is_link(meta: &std::fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    false
}
fn old(meta: &std::fs::Metadata) -> bool {
    meta.modified()
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age >= MIN_AGE)
}
fn temp_root() -> Result<PathBuf, String> {
    let root = std::env::var_os("TEMP")
        .map(PathBuf::from)
        .ok_or("TEMP is not configured")?;
    let meta = std::fs::symlink_metadata(&root).map_err(|e| e.to_string())?;
    if is_link(&meta) || !meta.is_dir() {
        return Err("TEMP is not a regular directory".into());
    }
    let canonical = std::fs::canonicalize(root).map_err(|e| e.to_string())?;
    if !allowed_root(&canonical) {
        return Err("TEMP must be a dedicated Temp or Tmp directory outside Downloads, Windows, and Recycle Bin".into());
    }
    Ok(canonical)
}
fn allowed_root(root: &Path) -> bool {
    if root.parent().is_none() || root.parent().is_some_and(|p| p.parent().is_none()) {
        return false;
    }
    let Some(name) = root.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    if !name.eq_ignore_ascii_case("temp") && !name.eq_ignore_ascii_case("tmp") {
        return false;
    }
    !root.components().any(|c| {
        let s = c.as_os_str().to_string_lossy();
        s.eq_ignore_ascii_case("downloads")
            || s.eq_ignore_ascii_case("$recycle.bin")
            || s.eq_ignore_ascii_case("windows")
    })
}
fn walk(root: &Path, flag: &AtomicBool, data: &Arc<Mutex<Data>>) {
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut visited = 0usize;
    while let Some((dir, depth)) = stack.pop() {
        if flag.load(Ordering::Acquire) {
            break;
        }
        let entries = match std::fs::read_dir(dir) {
            Ok(v) => v,
            Err(_) => {
                data.lock().unwrap().snapshot.skipped += 1;
                continue;
            }
        };
        for entry in entries {
            if flag.load(Ordering::Acquire) {
                break;
            }
            visited += 1;
            if visited > MAX_ENTRIES {
                data.lock().unwrap().snapshot.limited = true;
                break;
            }
            let entry = match entry {
                Ok(v) => v,
                Err(_) => {
                    data.lock().unwrap().snapshot.skipped += 1;
                    continue;
                }
            };
            let path = entry.path();
            let meta = match std::fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => {
                    data.lock().unwrap().snapshot.skipped += 1;
                    continue;
                }
            };
            if is_link(&meta) {
                data.lock().unwrap().snapshot.skipped += 1;
                continue;
            }
            if meta.is_dir() {
                if depth < 12 {
                    stack.push((path, depth + 1))
                } else {
                    data.lock().unwrap().snapshot.limited = true
                }
                continue;
            }
            if !meta.is_file() || !old(&meta) {
                continue;
            }
            let modified = match meta.modified() {
                Ok(t) => t,
                Err(_) => continue,
            };
            let size = meta.len();
            let mut d = data.lock().unwrap();
            if d.candidates.len() >= MAX_FILES {
                d.snapshot.limited = true;
                break;
            }
            let id = d.candidates.len();
            d.candidates.push(Candidate {
                path: path.clone(),
                size,
                modified,
            });
            d.snapshot.items.push(Item {
                id,
                path: path.to_string_lossy().into_owned(),
                size,
                modified_ms: modified
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis()
                    .min(u64::MAX as u128) as u64,
                status: "ready".into(),
                error: None,
            });
        }
        if visited > MAX_ENTRIES || data.lock().unwrap().candidates.len() >= MAX_FILES {
            break;
        }
    }
    let mut d = data.lock().unwrap();
    d.snapshot.stage = if flag.load(Ordering::Acquire) {
        "cancelled"
    } else {
        "ready"
    }
    .into();
}
fn safe_path(root: &Path, path: &Path) -> bool {
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    let mut current = root.to_path_buf();
    for part in relative.components() {
        current.push(part);
        let Ok(meta) = std::fs::symlink_metadata(&current) else {
            return false;
        };
        if is_link(&meta) {
            return false;
        }
    }
    std::fs::canonicalize(path)
        .ok()
        .is_some_and(|p| p.starts_with(root))
}
fn delete_candidate(root: &Path, item: &Candidate) -> Result<(), String> {
    if !safe_path(root, &item.path) {
        return Err("File or parent changed, or is a link".into());
    }
    let meta = std::fs::symlink_metadata(&item.path).map_err(|e| e.to_string())?;
    if !meta.is_file()
        || is_link(&meta)
        || meta.len() != item.size
        || meta.modified().ok() != Some(item.modified)
        || !old(&meta)
    {
        return Err("File changed since the scan".into());
    }
    std::fs::remove_file(&item.path).map_err(|e| e.to_string())
}
impl Manager {
    pub fn snapshot(&self) -> Result<Snapshot, String> {
        self.data
            .lock()
            .map(|d| d.snapshot.clone())
            .map_err(|e| e.to_string())
    }
    fn replace_job(&self) -> Result<std::sync::MutexGuard<'_, Option<Job>>, String> {
        let mut job = self.job.lock().map_err(|e| e.to_string())?;
        if job.as_ref().is_some_and(|j| !j.handle.is_finished()) {
            return Err("Another cleanup operation is running".into());
        }
        if let Some(old) = job.take() {
            old.handle
                .join()
                .map_err(|_| "Cleanup worker failed".to_string())?;
        }
        Ok(job)
    }
    pub fn scan(&self) -> Result<(), String> {
        let mut job = self.replace_job()?;
        let root = temp_root()?;
        {
            let mut d = self.data.lock().map_err(|e| e.to_string())?;
            *d = Data {
                snapshot: Snapshot {
                    stage: "scanning".into(),
                    root: root.to_string_lossy().into_owned(),
                    ..Snapshot::default()
                },
                candidates: Vec::new(),
                root: root.clone(),
            };
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let data = self.data.clone();
        let handle = thread::spawn(move || walk(&root, &flag, &data));
        *job = Some(Job { cancel, handle });
        Ok(())
    }
    pub fn delete(&self, ids: Vec<usize>) -> Result<(), String> {
        let mut job = self.replace_job()?;
        let (root, chosen) = {
            let mut d = self.data.lock().map_err(|e| e.to_string())?;
            if d.snapshot.stage != "ready" && d.snapshot.stage != "finished" {
                return Err("Scan before cleaning".into());
            }
            if ids.is_empty() || ids.len() > MAX_FILES {
                return Err("Select files to clean".into());
            }
            let mut seen = std::collections::HashSet::new();
            let mut chosen = Vec::new();
            for id in ids {
                if !seen.insert(id) {
                    continue;
                }
                let candidate = d
                    .candidates
                    .get(id)
                    .ok_or("Invalid file selection")?
                    .clone();
                if d.snapshot.items[id].status != "ready" {
                    return Err("Selection contains a file already processed".into());
                }
                chosen.push((id, candidate));
            }
            d.snapshot.stage = "deleting".into();
            (d.root.clone(), chosen)
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let data = self.data.clone();
        let handle = thread::spawn(move || {
            for (id, item) in chosen {
                if flag.load(Ordering::Acquire) {
                    break;
                }
                let result = delete_candidate(&root, &item);
                let mut d = data.lock().unwrap();
                let row = &mut d.snapshot.items[id];
                match result {
                    Ok(()) => row.status = "deleted".into(),
                    Err(e) => {
                        row.status = "skipped".into();
                        row.error = Some(e)
                    }
                }
            }
            let mut d = data.lock().unwrap();
            d.snapshot.stage = if flag.load(Ordering::Acquire) {
                "cancelled"
            } else {
                "finished"
            }
            .into();
        });
        *job = Some(Job { cancel, handle });
        Ok(())
    }
    pub fn cancel(&self) -> Result<(), String> {
        if let Some(job) = self.job.lock().map_err(|e| e.to_string())?.as_ref() {
            job.cancel.store(true, Ordering::Release)
        }
        Ok(())
    }
    pub fn cancel_and_wait(&self) -> Result<(), String> {
        if let Some(job) = self.job.lock().map_err(|e| e.to_string())?.take() {
            job.cancel.store(true, Ordering::Release);
            job.handle
                .join()
                .map_err(|_| "Cleanup worker failed".to_string())?
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roots_must_be_dedicated_temporary_directories() {
        assert!(allowed_root(Path::new(
            r"C:\Users\person\AppData\Local\Temp"
        )));
        assert!(!allowed_root(Path::new(r"C:\Users\person\Downloads\Temp")));
        assert!(!allowed_root(Path::new(r"C:\Windows\Temp")));
        assert!(!allowed_root(Path::new(r"C:\Users\person\Documents")));
    }
    #[test]
    fn rejects_changed_files_and_links() {
        let root =
            std::env::temp_dir().join(format!("kutilities-cleanup-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let root = std::fs::canonicalize(root).unwrap();
        let path = root.join("sample.tmp");
        std::fs::write(&path, b"test").unwrap();
        let meta = std::fs::metadata(&path).unwrap();
        let candidate = Candidate {
            path: path.clone(),
            size: meta.len(),
            modified: meta.modified().unwrap(),
        };
        assert!(!old(&meta));
        assert!(delete_candidate(&root, &candidate).is_err());
        std::fs::write(&path, b"changed").unwrap();
        assert!(delete_candidate(&root, &candidate).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"changed");
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn removes_only_unchanged_aged_file_in_root() {
        let root =
            std::env::temp_dir().join(format!("kutilities-cleanup-aged-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let root = std::fs::canonicalize(root).unwrap();
        let path = root.join("aged.tmp");
        std::fs::write(&path, b"fixture").unwrap();
        let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(172800))
            .unwrap();
        drop(file);
        let meta = std::fs::metadata(&path).unwrap();
        let candidate = Candidate {
            path: path.clone(),
            size: meta.len(),
            modified: meta.modified().unwrap(),
        };
        assert!(old(&meta));
        assert!(delete_candidate(&root, &candidate).is_ok());
        assert!(!path.exists());
        std::fs::remove_dir(root).unwrap();
    }
}
