use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
#[derive(Clone, Debug, Serialize)]
pub struct SearchHit {
    pub path: String,
    pub directory: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub scanned: u64,
    pub limited: bool,
    pub skipped: u64,
    pub cancelled: bool,
}
pub fn find(root: &str, query: &str) -> Result<SearchResult, String> {
    find_cancellable(root, query, &AtomicBool::new(false))
}
/// Search in the background; cancellation is checked between filesystem entries.
pub fn find_cancellable(
    root: &str,
    query: &str,
    cancel: &AtomicBool,
) -> Result<SearchResult, String> {
    let root = Path::new(root);
    if !root.is_dir() {
        return Err("Select an existing folder".into());
    }
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Err("Enter a filename to search".into());
    }
    if needle.len() > 1024 {
        return Err("Search query is too long".into());
    }
    let mut result = SearchResult {
        hits: Vec::new(),
        scanned: 0,
        limited: false,
        skipped: 0,
        cancelled: false,
    };
    let mut stack = vec![PathBuf::from(root)];
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Acquire) {
            result.cancelled = true;
            return Ok(result);
        }
        let entries = match std::fs::read_dir(dir) {
            Ok(v) => v,
            Err(_) => {
                result.skipped += 1;
                continue;
            }
        };
        for entry in entries {
            if cancel.load(Ordering::Acquire) {
                result.cancelled = true;
                return Ok(result);
            }
            if result.scanned >= 100_000 || result.hits.len() >= 100 {
                result.limited = true;
                return Ok(result);
            }
            result.scanned += 1;
            let entry = match entry {
                Ok(v) => v,
                Err(_) => {
                    result.skipped += 1;
                    continue;
                }
            };
            let meta = match std::fs::symlink_metadata(entry.path()) {
                Ok(v) => v,
                Err(_) => {
                    result.skipped += 1;
                    continue;
                }
            };
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    result.skipped += 1;
                    continue;
                }
            }
            if meta.file_type().is_symlink() {
                result.skipped += 1;
                continue;
            }
            let is_dir = meta.is_dir();
            if entry
                .file_name()
                .to_string_lossy()
                .to_lowercase()
                .contains(&needle)
            {
                result.hits.push(SearchHit {
                    path: entry.path().display().to_string(),
                    directory: is_dir,
                });
            }
            if is_dir {
                stack.push(entry.path())
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_search_does_not_scan_a_directory() {
        let root = std::env::temp_dir();
        let cancel = AtomicBool::new(true);
        let result = find_cancellable(root.to_str().unwrap(), "example", &cancel).unwrap();
        assert!(result.cancelled);
        assert_eq!(result.scanned, 0);
        assert!(result.hits.is_empty());
    }
    #[test]
    fn finds_nested_names_and_rejects_empty_query() {
        let root = std::env::temp_dir().join(format!(
            "kutils-search-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("nested")).unwrap();
        std::fs::write(root.join("nested").join("Example.TXT"), b"test").unwrap();
        let result = find(root.to_str().unwrap(), "example").unwrap();
        assert_eq!(result.hits.len(), 1);
        assert!(result.hits[0].path.ends_with("Example.TXT"));
        assert!(find(root.to_str().unwrap(), "").is_err());
        std::fs::remove_file(root.join("nested").join("Example.TXT")).unwrap();
        std::fs::remove_dir(root.join("nested")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
