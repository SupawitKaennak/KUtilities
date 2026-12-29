//! Background, read-only disk traversal and paginated tree browsing.
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering},
    },
};

#[derive(Default)]
pub struct Scan {
    files: AtomicU64,
    directories: AtomicU64,
    bytes: AtomicU64,
    skipped: AtomicU64,
    cancelled: AtomicBool,
    stage: AtomicU8, // 0 = reading, 1 = aggregating, 2 = finished
    result: Mutex<Option<Result<Tree, String>>>,
}
#[derive(Serialize)]
pub struct Progress {
    pub files: u64,
    pub directories: u64,
    pub bytes: u64,
    pub skipped: u64,
    pub cancelled: bool,
    pub stage: u8,
    pub error: Option<String>,
}
struct Node {
    name: String,
    parent: Option<usize>,
    directory: bool,
    size: u64,
    files: u64,
    directories: u64,
    children: Vec<usize>,
}
struct Tree {
    nodes: Vec<Node>,
}
#[derive(Serialize, Clone)]
pub struct Entry {
    pub id: usize,
    pub name: String,
    pub directory: bool,
    pub size: u64,
    pub files: u64,
    pub directories: u64,
}
#[derive(Serialize)]
pub struct Tile {
    #[serde(flatten)]
    pub entry: Entry,
    pub children: Vec<Entry>,
}
#[derive(Serialize)]
pub struct Page {
    pub current: Entry,
    pub path: String,
    pub ancestors: Vec<Entry>,
    pub children: Vec<Entry>,
    pub total: usize,
    pub offset: usize,
    pub tiles: Vec<Tile>,
}
impl Scan {
    pub fn start(root: PathBuf) -> Arc<Self> {
        let scan = Arc::new(Self::default());
        let worker = Arc::clone(&scan);
        std::thread::spawn(move || {
            worker.run_with(|| worker.walk(&root));
        });
        scan
    }
    fn run_with(&self, walk: impl FnOnce() -> Result<Tree, String>) {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(walk))
            .unwrap_or_else(|_| Err("Disk scan worker terminated unexpectedly".into()));
        // A poisoned status lock must not leave cancellation waiting forever.
        *self
            .result
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(result);
        self.stage.store(2, Ordering::Release);
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
    pub fn progress(&self) -> Progress {
        let stage = self.stage.load(Ordering::Acquire);
        let error = if stage == 2 {
            self.result
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .as_ref()
                .and_then(|r| r.as_ref().err().cloned())
        } else {
            None
        };
        Progress {
            files: self.files.load(Ordering::Relaxed),
            directories: self.directories.load(Ordering::Relaxed),
            bytes: self.bytes.load(Ordering::Relaxed),
            skipped: self.skipped.load(Ordering::Relaxed),
            cancelled: self.cancelled.load(Ordering::Relaxed),
            stage,
            error,
        }
    }
    fn walk(&self, root: &Path) -> Result<Tree, String> {
        let meta = std::fs::metadata(root).map_err(|e| format!("Cannot access drive: {e}"))?;
        if !meta.is_dir() {
            return Err("Drive is not a directory".into());
        }
        let mut nodes = vec![Node {
            name: root.display().to_string(),
            parent: None,
            directory: true,
            size: 0,
            files: 0,
            directories: 0,
            children: Vec::new(),
        }];
        let mut stack = vec![(root.to_path_buf(), 0usize)];
        while let Some((dir, parent)) = stack.pop() {
            if self.cancelled.load(Ordering::Relaxed) {
                break;
            }
            self.directories.fetch_add(1, Ordering::Relaxed);
            let entries = match std::fs::read_dir(dir) {
                Ok(v) => v,
                Err(_) => {
                    self.skipped.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
            };
            for entry in entries {
                if self.cancelled.load(Ordering::Relaxed) {
                    break;
                }
                let entry = match entry {
                    Ok(v) => v,
                    Err(_) => {
                        self.skipped.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                };
                // On Windows this reuses directory enumeration data instead of
                // reopening each path. DirEntry::metadata does not follow symlinks.
                let meta = match entry.metadata() {
                    Ok(v) => v,
                    Err(_) => {
                        self.skipped.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                };
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if meta.file_attributes() & 0x400 != 0 {
                        self.skipped.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                }
                if meta.file_type().is_symlink() {
                    self.skipped.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                if !meta.is_dir() && !meta.is_file() {
                    self.skipped.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                let directory = meta.is_dir();
                let size = if directory { 0 } else { meta.len() };
                if !directory {
                    self.files.fetch_add(1, Ordering::Relaxed);
                    self.bytes.fetch_add(size, Ordering::Relaxed);
                }
                let id = nodes.len();
                nodes.push(Node {
                    name: entry.file_name().to_string_lossy().into_owned(),
                    parent: Some(parent),
                    directory,
                    size,
                    files: u64::from(!directory),
                    directories: 0,
                    children: Vec::new(),
                });
                nodes[parent].children.push(id);
                if directory {
                    stack.push((entry.path(), id));
                }
            }
        }
        self.stage.store(1, Ordering::Release);
        for id in (1..nodes.len()).rev() {
            let parent = nodes[id].parent.unwrap();
            nodes[parent].size = nodes[parent].size.saturating_add(nodes[id].size);
            nodes[parent].files = nodes[parent].files.saturating_add(nodes[id].files);
            nodes[parent].directories = nodes[parent]
                .directories
                .saturating_add(nodes[id].directories + u64::from(nodes[id].directory));
        }
        // Sort child IDs separately so a query never has to sort an entire drive.
        let sizes: Vec<u64> = nodes.iter().map(|n| n.size).collect();
        for node in &mut nodes {
            node.children
                .sort_unstable_by(|a, b| sizes[*b].cmp(&sizes[*a]).then_with(|| a.cmp(b)));
        }
        Ok(Tree { nodes })
    }
    pub fn page(&self, id: usize, offset: usize, limit: usize) -> Result<Page, String> {
        self.page_with_tiles(id, offset, limit, true)
    }
    /// Later table pages can omit the unchanged treemap to reduce IPC payloads.
    pub fn page_with_tiles(
        &self,
        id: usize,
        offset: usize,
        limit: usize,
        include_tiles: bool,
    ) -> Result<Page, String> {
        if self.stage.load(Ordering::Acquire) != 2 {
            return Err("Scan is still running".into());
        }
        let guard = self.result.lock().map_err(|e| e.to_string())?;
        let tree = guard
            .as_ref()
            .ok_or("Scan result unavailable")?
            .as_ref()
            .map_err(|e| e.clone())?;
        tree.page_with_tiles(id, offset, limit.min(200), include_tiles)
    }
}
impl Tree {
    fn entry(&self, id: usize) -> Entry {
        let n = &self.nodes[id];
        Entry {
            id,
            name: n.name.clone(),
            directory: n.directory,
            size: n.size,
            files: n.files,
            directories: n.directories,
        }
    }
    #[cfg(test)]
    fn page(&self, id: usize, offset: usize, limit: usize) -> Result<Page, String> {
        self.page_with_tiles(id, offset, limit, true)
    }
    fn page_with_tiles(
        &self,
        id: usize,
        offset: usize,
        limit: usize,
        include_tiles: bool,
    ) -> Result<Page, String> {
        let current = self.nodes.get(id).ok_or("Unknown directory")?;
        if !current.directory {
            return Err("Not a directory".into());
        }
        let mut ancestor_ids = Vec::new();
        let mut next = Some(id);
        while let Some(i) = next {
            ancestor_ids.push(i);
            next = self.nodes[i].parent;
        }
        ancestor_ids.reverse();
        let mut path = PathBuf::from(&self.nodes[ancestor_ids[0]].name);
        for i in ancestor_ids.iter().skip(1) {
            path.push(&self.nodes[*i].name);
        }
        let children = current
            .children
            .iter()
            .skip(offset)
            .take(limit)
            .map(|id| self.entry(*id))
            .collect();
        let tiles = if include_tiles {
            current
                .children
                .iter()
                .take(80)
                .map(|child| Tile {
                    entry: self.entry(*child),
                    children: self.nodes[*child]
                        .children
                        .iter()
                        .take(20)
                        .map(|id| self.entry(*id))
                        .collect(),
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok(Page {
            current: self.entry(id),
            path: path.display().to_string(),
            ancestors: ancestor_ids.iter().map(|i| self.entry(*i)).collect(),
            children,
            total: current.children.len(),
            offset,
            tiles,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scan_aggregates_and_pages_all_entries() {
        let root = std::env::temp_dir().join(format!(
            "kutilities-tree-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("folder")).unwrap();
        std::fs::write(root.join("small.txt"), b"abc").unwrap();
        std::fs::write(root.join("folder").join("large.txt"), b"1234567").unwrap();
        let scan = Scan::default();
        let tree = scan.walk(&root).unwrap();
        let first = tree.page(0, 0, 1).unwrap();
        assert_eq!(
            (
                first.current.size,
                first.current.files,
                first.current.directories
            ),
            (10, 2, 1)
        );
        assert_eq!(first.total, 2);
        assert_eq!(first.children[0].size, 7);
        let nested = tree.page(first.children[0].id, 0, 100).unwrap();
        assert_eq!(nested.children[0].name, "large.txt");
        let without_tiles = tree.page_with_tiles(0, 0, 1, false).unwrap();
        assert!(without_tiles.tiles.is_empty());
        assert_eq!(without_tiles.children[0].name, first.children[0].name);
        assert_eq!(without_tiles.path, first.path);
        assert!(!first.tiles.is_empty());
        assert_eq!(tree.page(0, 1, 1).unwrap().children[0].size, 3);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn cancelled_scan_is_explicit_and_does_not_traverse() {
        let scan = Scan::default();
        scan.cancel();
        let tree = scan.walk(std::env::temp_dir().as_path()).unwrap();
        assert!(scan.progress().cancelled);
        assert_eq!(tree.nodes.len(), 1);
    }
    #[test]
    fn unexpected_worker_failure_finishes_and_is_reported() {
        let scan = Scan::default();
        scan.run_with(|| panic!("simulated traversal failure"));
        let progress = scan.progress();
        assert_eq!(progress.stage, 2);
        assert_eq!(
            progress.error.as_deref(),
            Some("Disk scan worker terminated unexpectedly")
        );
        assert!(scan.page(0, 0, 10).is_err());
    }
}
