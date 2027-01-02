//! Compatible storage for the original desktop application's zone layouts.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAX_BYTES: u64 = 512 * 1024;
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Layout {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub rows: u32,
    pub columns: u32,
    pub gap: u32,
    pub priority: u32,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub gap_defaults_version: u8,
    #[serde(default)]
    pub custom: Vec<Layout>,
    #[serde(default)]
    pub selected: HashMap<String, Layout>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub settings: Settings,
    raw: Option<Vec<u8>>,
}
pub fn path() -> Result<PathBuf, String> {
    Ok(PathBuf::from(
        std::env::var_os("APPDATA").ok_or("Windows application data directory is unavailable")?,
    )
    .join("com.kutilities.desktop")
    .join("zone-layouts.json"))
}
fn validate_layout(layout: &Layout) -> bool {
    !layout.id.is_empty()
        && layout.id.len() <= 64
        && layout
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && !layout.name.trim().is_empty()
        && layout.name.chars().count() <= 40
        && [
            "none",
            "focus",
            "columns",
            "rows",
            "grid",
            "priority",
            "custom",
            "wide_left",
            "wide_right",
            "main_left",
            "main_right",
            "main_top",
            "main_bottom",
        ]
        .contains(&layout.kind.as_str())
        && (1..=6).contains(&layout.rows)
        && (1..=6).contains(&layout.columns)
        && layout.gap <= 48
        && (40..=80).contains(&layout.priority)
}
pub fn validate(settings: &Settings) -> Result<(), String> {
    if settings.custom.len() > 30 || settings.selected.len() > 16 {
        return Err("Too many layouts or displays".into());
    }
    let mut ids = HashSet::new();
    for layout in &settings.custom {
        if !validate_layout(layout)
            || layout.kind != "custom"
            || !layout.id.starts_with("custom-")
            || !ids.insert(&layout.id)
        {
            return Err("Invalid custom layout".into());
        }
    }
    if settings.selected.iter().any(|(monitor, layout)| {
        monitor.is_empty() || monitor.len() > 128 || !validate_layout(layout)
    }) {
        return Err("Invalid display layout".into());
    }
    Ok(())
}
fn read_raw(path: &Path) -> Result<Option<Vec<u8>>, String> {
    let file = match fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Cannot read layouts: {e}")),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Layout settings are too large".into());
    }
    Ok(Some(bytes))
}
pub fn load(path: &Path) -> Result<Snapshot, String> {
    let raw = read_raw(path)?;
    let mut settings = match &raw {
        Some(bytes) => serde_json::from_slice::<Settings>(bytes)
            .map_err(|e| format!("Invalid layout settings: {e}"))?,
        None => Settings {
            gap_defaults_version: 1,
            ..Settings::default()
        },
    };
    validate(&settings)?;
    // Match the legacy UI's migration of its former 8 px default.
    if settings.gap_defaults_version < 1 {
        for layout in settings
            .custom
            .iter_mut()
            .chain(settings.selected.values_mut())
        {
            if layout.gap == 8 {
                layout.gap = 0;
            }
        }
        settings.gap_defaults_version = 1;
    }
    Ok(Snapshot { settings, raw })
}
/// Reject a stale snapshot instead of replacing edits made by another instance.
pub fn save(path: &Path, original: &Snapshot, settings: Settings) -> Result<Snapshot, String> {
    validate(&settings)?;
    let bytes = serde_json::to_vec_pretty(&settings).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Layout settings are too large".into());
    }
    if read_raw(path)? != original.raw {
        return Err("Layout settings changed elsewhere; refresh before saving".into());
    }
    let parent = path.parent().ok_or("Invalid layout settings path")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    for n in 0..100u32 {
        let temp = parent.join(format!(".zone-layouts-{}-{n}.tmp", std::process::id()));
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Cannot save layouts: {e}")),
        };
        let write = file.write_all(&bytes).and_then(|_| file.sync_all());
        drop(file);
        if let Err(e) = write {
            let _ = fs::remove_file(&temp);
            return Err(format!("Cannot save layouts: {e}"));
        }
        let unchanged = read_raw(path);
        if !matches!(&unchanged, Ok(raw) if *raw == original.raw) {
            let _ = fs::remove_file(&temp);
            return Err("Layout settings changed elsewhere; refresh before saving".into());
        }
        if let Err(e) = fs::rename(&temp, path) {
            let _ = fs::remove_file(&temp);
            return Err(format!("Cannot replace layouts: {e}"));
        }
        return Ok(Snapshot {
            settings,
            raw: Some(bytes),
        });
    }
    Err("Cannot create a temporary layout file".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "kutils-layout-test-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ))
    }
    #[test]
    fn creates_and_removes_layout_without_losing_other_monitor_settings() {
        let dir = fixture();
        fs::create_dir(&dir).unwrap();
        let path = dir.join("zone-layouts.json");
        let initial = load(&path).unwrap();
        let layout = Layout {
            id: "custom-new".into(),
            name: "Desk".into(),
            kind: "custom".into(),
            rows: 3,
            columns: 2,
            gap: 7,
            priority: 60,
            extra: Default::default(),
        };
        let mut data = initial.settings.clone();
        data.custom.push(layout.clone());
        data.selected.insert("display-a".into(), layout.clone());
        data.selected.insert("display-b".into(), layout.clone());
        let mut other = layout.clone();
        other.id = "columns".into();
        other.kind = "columns".into();
        data.selected.insert("display-c".into(), other);
        let created = save(&path, &initial, data).unwrap();
        assert_eq!(load(&path).unwrap().settings.selected.len(), 3);
        let mut data = created.settings.clone();
        data.custom.clear();
        data.selected.retain(|_, v| v.id != layout.id);
        save(&path, &created, data).unwrap();
        let remaining = load(&path).unwrap().settings;
        assert!(remaining.custom.is_empty());
        assert_eq!(remaining.selected.len(), 1);
        assert_eq!(remaining.selected["display-c"].id, "columns");
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn migrates_legacy_default_gap_without_changing_other_values() {
        let path = fixture();
        fs::write(&path, r#"{"custom":[{"id":"custom-x","name":"Old","kind":"custom","rows":2,"columns":2,"gap":8,"priority":60}],"selected":{}}"#).unwrap();
        let data = load(&path).unwrap();
        assert_eq!(data.settings.gap_defaults_version, 1);
        assert_eq!(data.settings.custom[0].gap, 0);
        assert!(
            String::from_utf8(fs::read(&path).unwrap())
                .unwrap()
                .contains("\"gap\":8")
        );
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn reads_old_layout_and_preserves_other_displays_and_extra_fields() {
        let dir = fixture();
        fs::create_dir(&dir).unwrap();
        let path = dir.join("zone-layouts.json");
        fs::write(&path, r#"{"custom":[{"id":"custom-old","name":"Work","kind":"custom","rows":2,"columns":3,"gap":4,"priority":60,"future":9}],"selected":{"DISPLAY1":{"id":"custom-old","name":"Work","kind":"custom","rows":2,"columns":3,"gap":4,"priority":60}},"future_settings":true}"#).unwrap();
        let snapshot = load(&path).unwrap();
        let mut data = snapshot.settings.clone();
        data.custom[0].name = "Updated".into();
        save(&path, &snapshot, data).unwrap();
        let loaded = load(&path).unwrap();
        assert_eq!(loaded.settings.custom[0].name, "Updated");
        assert_eq!(loaded.settings.custom[0].extra["future"], 9);
        assert_eq!(loaded.settings.selected["DISPLAY1"].name, "Work");
        assert_eq!(loaded.settings.extra["future_settings"], true);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn stale_snapshot_does_not_overwrite_external_change() {
        let dir = fixture();
        fs::create_dir(&dir).unwrap();
        let path = dir.join("zone-layouts.json");
        let original = load(&path).unwrap();
        fs::write(&path, b"external change").unwrap();
        assert!(save(&path, &original, original.settings.clone()).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"external change");
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn rejects_invalid_layout_without_writing() {
        let path = fixture();
        let snapshot = load(&path).unwrap();
        let mut data = snapshot.settings.clone();
        data.custom.push(Layout {
            id: "custom-1".into(),
            name: "X".into(),
            kind: "custom".into(),
            rows: 0,
            columns: 2,
            gap: 0,
            priority: 60,
            extra: Default::default(),
        });
        assert!(save(&path, &snapshot, data).is_err());
        assert!(!path.exists());
    }
}
