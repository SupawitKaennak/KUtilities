use serde::Serialize;
use std::{
    collections::{hash_map::DefaultHasher, HashMap},
    hash::Hasher,
    io::Read,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
#[derive(Serialize)]
pub struct Duplicate {
    pub size: u64,
    pub paths: Vec<String>,
}
#[derive(Serialize)]
pub struct OldFile {
    pub path: String,
    pub size: u64,
    pub age_days: u64,
}
#[derive(Serialize)]
pub struct Report {
    pub duplicates: Vec<Duplicate>,
    pub old_files: Vec<OldFile>,
    pub scanned: u64,
    pub skipped: u64,
    pub limited: bool,
    pub old_limited: bool,
    pub excluded_large: u64,
}
fn digest(path: &Path, expected: u64) -> std::io::Result<u64> {
    let file = std::fs::File::open(path)?;
    if file.metadata()?.len() != expected {
        return Err(std::io::Error::other("File changed"));
    }
    let mut f = file.take(expected + 1);
    let mut hasher = DefaultHasher::new();
    let mut buf = [0u8; 65536];
    let mut read = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        read += n as u64;
        hasher.write(&buf[..n]);
    }
    if read != expected {
        return Err(std::io::Error::other("File changed"));
    }
    Ok(hasher.finish())
}
fn same(a: &Path, b: &Path, expected: u64) -> std::io::Result<bool> {
    let (mut a, mut b) = (std::fs::File::open(a)?, std::fs::File::open(b)?);
    if a.metadata()?.len() != expected || b.metadata()?.len() != expected {
        return Ok(false);
    }
    let (mut x, mut y) = ([0u8; 65536], [0u8; 65536]);
    let mut left = expected;
    while left > 0 {
        let n = left.min(x.len() as u64) as usize;
        a.read_exact(&mut x[..n])?;
        b.read_exact(&mut y[..n])?;
        if x[..n] != y[..n] {
            return Ok(false);
        }
        left -= n as u64
    }
    let (mut one, mut two) = ([0u8; 1], [0u8; 1]);
    Ok(a.read(&mut one)? == 0 && b.read(&mut two)? == 0)
}
pub fn inspect(root: &str, days: u64) -> Result<Report, String> {
    if !(1..=36500).contains(&days) {
        return Err("Days must be between 1 and 36500".into());
    }
    let root = Path::new(root);
    if !root.is_dir() {
        return Err("Choose an existing folder".into());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut report = Report {
        duplicates: Vec::new(),
        old_files: Vec::new(),
        scanned: 0,
        skipped: 0,
        limited: false,
        old_limited: false,
        excluded_large: 0,
    };
    let mut stack = vec![root.to_path_buf()];
    let mut sizes: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(dir) {
            Ok(v) => v,
            Err(_) => {
                report.skipped += 1;
                continue;
            }
        };
        for entry in entries {
            if report.scanned >= 100_000 {
                report.limited = true;
                break;
            }
            report.scanned += 1;
            let entry = match entry {
                Ok(v) => v,
                Err(_) => {
                    report.skipped += 1;
                    continue;
                }
            };
            let meta = match std::fs::symlink_metadata(entry.path()) {
                Ok(v) => v,
                Err(_) => {
                    report.skipped += 1;
                    continue;
                }
            };
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    report.skipped += 1;
                    continue;
                }
            }
            if meta.file_type().is_symlink() {
                report.skipped += 1;
                continue;
            }
            if meta.is_dir() {
                stack.push(entry.path());
                continue;
            }
            if !meta.is_file() {
                continue;
            }
            let size = meta.len();
            if size <= 64 * 1024 * 1024 {
                sizes.entry(size).or_default().push(entry.path())
            } else {
                report.excluded_large += 1;
            }
            if let Ok(accessed) = meta.accessed() {
                if let Ok(time) = accessed.duration_since(UNIX_EPOCH) {
                    let age = now.saturating_sub(time.as_secs()) / 86400;
                    if age >= days {
                        if report.old_files.len() < 100 {
                            report.old_files.push(OldFile {
                                path: entry.path().display().to_string(),
                                size,
                                age_days: age,
                            })
                        } else {
                            report.old_limited = true
                        }
                    }
                }
            }
        }
        if report.limited {
            break;
        }
    }
    let mut used = 0u64;
    let mut checked = 0usize;
    let mut hashes: HashMap<(u64, u64), Vec<PathBuf>> = HashMap::new();
    let mut buckets: Vec<_> = sizes.into_iter().filter(|(_, p)| p.len() > 1).collect();
    buckets.sort_unstable_by_key(|(size, _)| *size);
    let mut budget_reached = false;
    for (size, paths) in buckets {
        for path in paths {
            if checked >= 1000 || used.saturating_add(size) > 512 * 1024 * 1024 {
                report.limited = true;
                budget_reached = true;
                break;
            }
            checked += 1;
            used += size;
            match digest(&path, size) {
                Ok(hash) => hashes.entry((size, hash)).or_default().push(path),
                Err(_) => report.skipped += 1,
            }
        }
        if budget_reached {
            break;
        }
    }
    for ((size, _), paths) in hashes {
        if paths.len() < 2 {
            continue;
        }
        let mut groups: Vec<Vec<PathBuf>> = Vec::new();
        for path in paths {
            let mut found = false;
            for group in &mut groups {
                if used.saturating_add(size.saturating_mul(2)) > 512 * 1024 * 1024 {
                    report.limited = true;
                    break;
                }
                used += size * 2;
                match same(&group[0], &path, size) {
                    Ok(true) => {
                        group.push(path.clone());
                        found = true;
                        break;
                    }
                    Ok(false) => {}
                    Err(_) => {
                        report.skipped += 1;
                        break;
                    }
                }
            }
            if !found {
                groups.push(vec![path])
            }
        }
        for group in groups {
            if group.len() > 1 {
                report.duplicates.push(Duplicate {
                    size,
                    paths: group.into_iter().map(|p| p.display().to_string()).collect(),
                })
            }
        }
    }
    report.duplicates.sort_by(|a, b| b.size.cmp(&a.size));
    report.old_files.sort_by(|a, b| b.age_days.cmp(&a.age_days));
    Ok(report)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_exact_duplicates_not_just_matching_sizes() {
        let root = std::env::temp_dir().join(format!(
            "kutils-dupes-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("a"), b"same").unwrap();
        std::fs::write(root.join("b"), b"same").unwrap();
        std::fs::write(root.join("c"), b"else").unwrap();
        let report = inspect(root.to_str().unwrap(), 365).unwrap();
        assert_eq!(report.duplicates.len(), 1);
        assert_eq!(report.duplicates[0].paths.len(), 2);
        for f in ["a", "b", "c"] {
            std::fs::remove_file(root.join(f)).unwrap()
        }
        std::fs::remove_dir(root).unwrap();
    }
}
