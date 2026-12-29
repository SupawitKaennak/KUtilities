use kutilities_window_manager::{Monitor, Window, Zone};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use tauri::Manager;
#[derive(Clone, Serialize, Deserialize)]
pub struct Layout {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub rows: u32,
    pub columns: u32,
    pub gap: u32,
    pub priority: u32,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub gap_defaults_version: u8,
    pub custom: Vec<Layout>,
    pub selected: HashMap<String, Layout>,
}
fn valid_layout(layout: &Layout) -> bool {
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
fn validate(settings: &Settings) -> Result<(), String> {
    if settings.custom.len() > 30 || settings.selected.len() > 16 {
        return Err("Too many layouts or displays".into());
    }
    let mut ids = HashSet::new();
    for layout in &settings.custom {
        if !valid_layout(layout)
            || layout.kind != "custom"
            || !layout.id.starts_with("custom-")
            || !ids.insert(&layout.id)
        {
            return Err("Invalid custom layout".into());
        }
    }
    for (monitor, layout) in &settings.selected {
        if monitor.is_empty() || monitor.len() > 128 || !valid_layout(layout) {
            return Err("Invalid display layout".into());
        }
    }
    Ok(())
}
fn path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("zone-layouts.json"))
}
#[tauri::command]
pub fn zone_monitors() -> Vec<Monitor> {
    kutilities_window_manager::monitors()
}
#[tauri::command]
pub fn zone_place(window: Window, monitor_id: String, zone: Zone, gap: u32) -> Result<(), String> {
    kutilities_window_manager::place_zone(&window, &monitor_id, &zone, gap)
}
fn load_file(path: &std::path::Path) -> Result<Settings, String> {
    if !path.exists() {
        return Ok(Settings::default());
    }
    if path.metadata().map_err(|e| e.to_string())?.len() > 512 * 1024 {
        return Err("Layout settings too large".into());
    }
    let settings: Settings =
        serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    validate(&settings)?;
    Ok(settings)
}
fn save_file(path: &std::path::Path, settings: &Settings) -> Result<(), String> {
    validate(settings)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?
    }
    let data = serde_json::to_vec_pretty(settings).map_err(|e| e.to_string())?;
    let temp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    std::fs::write(&temp, data).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(&temp, path) {
        let _ = std::fs::remove_file(&temp);
        return Err(e.to_string());
    }
    Ok(())
}
#[tauri::command]
pub fn zone_settings_load(app: tauri::AppHandle) -> Result<Settings, String> {
    load_file(&path(&app)?)
}
#[tauri::command]
pub fn zone_settings_save(app: tauri::AppHandle, settings: Settings) -> Result<(), String> {
    save_file(&path(&app)?, &settings)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saves_and_overwrites_layout_settings() {
        let path = std::env::temp_dir().join(format!(
            "kutils-zones-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut settings = Settings::default();
        let layout = Layout {
            id: "custom-test".into(),
            name: "Test".into(),
            kind: "custom".into(),
            rows: 2,
            columns: 3,
            gap: 8,
            priority: 60,
        };
        settings.custom.push(layout.clone());
        settings.selected.insert("monitor-1".into(), layout);
        save_file(&path, &settings).unwrap();
        assert_eq!(load_file(&path).unwrap().custom[0].columns, 3);
        settings.custom[0].columns = 4;
        save_file(&path, &settings).unwrap();
        assert_eq!(load_file(&path).unwrap().custom[0].columns, 4);
        for kind in [
            "wide_left",
            "wide_right",
            "main_left",
            "main_right",
            "main_top",
            "main_bottom",
        ] {
            let selected = settings.selected.get_mut("monitor-1").unwrap();
            selected.id = format!("snap-{kind}");
            selected.kind = kind.into();
            save_file(&path, &settings).unwrap();
            assert_eq!(load_file(&path).unwrap().selected["monitor-1"].kind, kind);
        }
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn spacing_version_round_trips_and_old_files_default_to_zero() {
        let mut old: Settings = serde_json::from_str(r#"{"custom":[],"selected":{}}"#).unwrap();
        assert_eq!(old.gap_defaults_version, 0);
        old.gap_defaults_version = 1;
        let reloaded: Settings = serde_json::from_slice(&serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(reloaded.gap_defaults_version, 1);
    }
    #[test]
    fn rejects_oversized_and_unknown_layouts() {
        let mut layout = Layout {
            id: "custom-1".into(),
            name: "Test".into(),
            kind: "custom".into(),
            rows: 2,
            columns: 3,
            gap: 8,
            priority: 50,
        };
        assert!(valid_layout(&layout));
        for kind in [
            "wide_left",
            "wide_right",
            "main_left",
            "main_right",
            "main_top",
            "main_bottom",
        ] {
            layout.kind = kind.into();
            assert!(valid_layout(&layout), "{kind}");
        }
        layout.kind = "custom".into();
        layout.columns = 7;
        assert!(!valid_layout(&layout));
        layout.columns = 3;
        layout.kind = "unexpected".into();
        assert!(!valid_layout(&layout));
    }
}
