//! Compatible, bounded storage for positions of windows that are still open.
use crate::Window;
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAX_BYTES: u64 = 1024 * 1024;
const MAX_WINDOWS: usize = 200;

pub fn path() -> Result<PathBuf, String> {
    let appdata =
        std::env::var_os("APPDATA").ok_or("Windows application data directory is unavailable")?;
    Ok(PathBuf::from(appdata)
        .join("com.kutilities.desktop")
        .join("window-workspace.json"))
}
fn validate(windows: &[Window]) -> Result<(), String> {
    if windows.len() > MAX_WINDOWS {
        return Err("Workspace contains too many windows".into());
    }
    for w in windows {
        if w.handle == 0 || w.pid == 0 || w.width <= 0 || w.height <= 0 || w.title.len() > 4096 {
            return Err("Workspace contains an invalid window".into());
        }
    }
    Ok(())
}
pub fn load(path: &Path) -> Result<Vec<Window>, String> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("Cannot read workspace: {e}")),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Workspace file is too large".into());
    }
    let windows: Vec<Window> =
        serde_json::from_slice(&bytes).map_err(|e| format!("Invalid workspace file: {e}"))?;
    validate(&windows)?;
    Ok(windows)
}
pub fn save(path: &Path, windows: &[Window]) -> Result<(), String> {
    validate(windows)?;
    if windows.is_empty() {
        return Err("No windows are available to save".into());
    }
    let bytes = serde_json::to_vec(windows).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Workspace is too large".into());
    }
    let parent = path.parent().ok_or("Invalid workspace path")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    // A unique file in the same directory permits an atomic replace and cannot
    // overwrite a previous temporary file created by another process.
    for n in 0..100u32 {
        let temp = parent.join(format!(".workspace-{}-{n}.tmp", std::process::id()));
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Cannot save workspace: {e}")),
        };
        let written = file.write_all(&bytes).and_then(|_| file.sync_all());
        drop(file);
        if let Err(e) = written {
            let _ = fs::remove_file(&temp);
            return Err(format!("Cannot save workspace: {e}"));
        }
        if let Err(e) = fs::rename(&temp, path) {
            let _ = fs::remove_file(&temp);
            return Err(format!("Cannot replace workspace: {e}"));
        }
        return Ok(());
    }
    Err("Cannot create a temporary workspace file".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_workspace_round_trips_and_replace_is_atomic() {
        let dir = std::env::temp_dir().join(format!(
            "kutilities-workspace-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("window-workspace.json");
        fs::create_dir(&dir).unwrap();
        fs::write(
            &path,
            r#"[{"handle":123,"pid":45,"title":"Old app","x":-20,"y":3,"width":400,"height":500}]"#,
        )
        .unwrap();
        let mut old = load(&path).unwrap();
        assert_eq!(old[0].x, -20);
        old[0].x = 20;
        save(&path, &old).unwrap();
        assert_eq!(load(&path).unwrap()[0].x, 20);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&dir).unwrap();
    }
    #[test]
    fn rejects_empty_and_invalid_snapshots_before_writing() {
        let file = std::env::temp_dir().join(format!(
            "kutilities-workspace-invalid-{}",
            std::process::id()
        ));
        assert!(save(&file, &[]).is_err());
        assert!(
            save(
                &file,
                &[Window {
                    handle: 0,
                    pid: 1,
                    title: String::new(),
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1
                }]
            )
            .is_err()
        );
    }
}
