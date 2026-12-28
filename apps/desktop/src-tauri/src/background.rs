use crate::{clicker_hotkey, clipboard_watch, disk::DiskManager, hotkey, macro_hotkeys, storage::{winfr, windows_cleanup}};
#[derive(serde::Serialize)]
pub(crate) struct BackgroundStatus {
    activities: Vec<String>,
    clicker: Option<clicker_hotkey::ClickerSettings>,
    macro_keys: Option<macro_hotkeys::MacroShortcutKeys>,
    patterns: bool,
    keyboard: bool,
    launcher: bool,
    clipboard: bool,
    ai: bool,
}
#[tauri::command]
pub(crate) fn background_status(
    sdxl: tauri::State<'_, std::sync::Arc<crate::utilities::sdxl::SdxlManager>>,
    overlay: tauri::State<'_, std::sync::Arc<crate::ocr_overlay::OverlayManager>>,
    dependencies: tauri::State<'_, std::sync::Arc<crate::utilities::dependencies::DependencyManager>>,
    automation: tauri::State<'_, std::sync::Arc<kutilities_automation::Automation>>,
    clicker: tauri::State<'_, clicker_hotkey::ClickerHotkey>,
    macros: tauri::State<'_, macro_hotkeys::MacroHotkeys>,
    keyboard: tauri::State<'_, crate::keyboard_hotkeys::KeyboardHotkeys>,
    launcher: tauri::State<'_, hotkey::Hotkey>,
    boost: tauri::State<'_, kutilities_system_monitor::boost::BoostManager>,
    disks: tauri::State<'_, DiskManager>,
    converter: tauri::State<'_, std::sync::Arc<kutilities_media_converter::universal::Manager>>,
    cleaner: tauri::State<'_, std::sync::Arc<kutilities_file_tools::temp_clean::Manager>>,
    winfr: tauri::State<'_, std::sync::Arc<winfr::Manager>>,
    windows_cleaner: tauri::State<'_, std::sync::Arc<windows_cleanup::Manager>>,
    watcher: tauri::State<'_, clipboard_watch::ClipboardWatcher>,
    ai: tauri::State<'_, std::sync::Arc<kutilities_ai_assistant::LocalServer>>,
) -> Result<BackgroundStatus, String> {
    let mut activities: Vec<String> = Vec::new();
    match automation.status().mode {
        "clicking" => activities.push("Auto Clicker".into()),
        "recording" => activities.push("Mouse Recorder".into()),
        "playing" => activities.push("Macro".into()),
        _ => {}
    }
    if sdxl.running()? || overlay.active() { activities.push("OCR & Translate".into()); }
    for owner in dependencies.active() {let label=match owner.as_str(){"ocr"=>"OCR & Translate","media"=>"File Converter","clipboard"=>"Clipboard","ai"=>"AI Assistant","recovery"=>"File Recovery","monitor"=>"NVIDIA setup",_=>continue};if !activities.iter().any(|activity|activity==label){activities.push(label.into());}}
    if disks.is_running()? { activities.push("Disk Analyzer".into()); }
    if converter.snapshot()?.running { activities.push("File Converter".into()); }
    if ["scanning", "deleting"].contains(&cleaner.snapshot()?.stage.as_str()) || ["scanning", "cleaning", "refreshing"].contains(&windows_cleaner.status()?.stage.as_str()) { activities.push("Disk Cleanup".into()); }
    if winfr.status()?.stage == "running" { activities.push("File Recovery".into()); }
    if boost.status()?.is_some() { activities.push("Performance Mode".into()); }
    let clipboard = watcher.enabled();
    if clipboard { activities.push("Clipboard".into()); }
    let ai = ai.managed();
    if ai { activities.push("AI Assistant".into()); }
    Ok(BackgroundStatus { activities, clicker: clicker.active_settings()?, macro_keys: macros.active_keys()?, patterns: macros.patterns_enabled()?, keyboard: keyboard.enabled()?, launcher: launcher.enabled()?, clipboard, ai })
}
async fn cleanup_tool(
    tool: &str,
    launcher: &hotkey::Hotkey,
    clicker: &clicker_hotkey::ClickerHotkey,
    macros: &macro_hotkeys::MacroHotkeys,
    keyboard: &crate::keyboard_hotkeys::KeyboardHotkeys,
    boost: &kutilities_system_monitor::boost::BoostManager,
    automation: &std::sync::Arc<kutilities_automation::Automation>,
    disks: &DiskManager,
    ai: &std::sync::Arc<kutilities_ai_assistant::LocalServer>,
) -> Result<(), String> {
    match tool {
        "launcher" => launcher.disable()?,
        "clicker" => {
            clicker.disable()?;
            if automation.status().mode == "clicking" {
                automation.stop();
            }
            while automation.status().mode == "clicking" {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }
        "macro" => {
            keyboard.disable()?;
            macros.disable_all()?;
            if ["recording", "playing"].contains(&automation.status().mode) {
                automation.stop();
            }
            while ["recording", "playing"].contains(&automation.status().mode) {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }
        "monitor" => { boost.stop()?; },
        "disk" => {
            let scans = disks.cancel_all()?;
            while scans.iter().any(|scan| scan.progress().stage != 2) {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        }
        "ai" => {
            let server = ai.clone();
            tauri::async_runtime::spawn_blocking(move || server.stop_if_managed())
                .await
                .map_err(|e| e.to_string())??;
        }
        "clipboard" | "capture" | "files" | "windows" | "ocr" | "media" | "network" | "clean" | "recovery" | "gpu-driver" => {
        }
        _ => return Err("Unknown tool".into()),
    }
    Ok(())
}
#[tauri::command]
pub(crate) async fn deactivate_tool(
    tool: String,
    app: tauri::AppHandle,
    sdxl: tauri::State<'_, std::sync::Arc<crate::utilities::sdxl::SdxlManager>>,
    overlay: tauri::State<'_, std::sync::Arc<crate::ocr_overlay::OverlayManager>>,
    dependencies: tauri::State<'_, std::sync::Arc<crate::utilities::dependencies::DependencyManager>>,
    launcher: tauri::State<'_, hotkey::Hotkey>,
    clicker: tauri::State<'_, clicker_hotkey::ClickerHotkey>,
    macros: tauri::State<'_, macro_hotkeys::MacroHotkeys>,
    keyboard: tauri::State<'_, crate::keyboard_hotkeys::KeyboardHotkeys>,
    boost: tauri::State<'_, kutilities_system_monitor::boost::BoostManager>,
    automation: tauri::State<'_, std::sync::Arc<kutilities_automation::Automation>>,
    disks: tauri::State<'_, DiskManager>,
    ai: tauri::State<'_, std::sync::Arc<kutilities_ai_assistant::LocalServer>>,
    converter: tauri::State<'_, std::sync::Arc<kutilities_media_converter::universal::Manager>>,
    cleaner: tauri::State<'_, std::sync::Arc<kutilities_file_tools::temp_clean::Manager>>,
    winfr: tauri::State<'_, std::sync::Arc<winfr::Manager>>,
    windows_cleaner: tauri::State<'_, std::sync::Arc<windows_cleanup::Manager>>,
    watcher: tauri::State<'_, clipboard_watch::ClipboardWatcher>,
) -> Result<(), String> {
    if tool=="gpu-driver" { dependencies.stop("monitor")?; } else if tool!="monitor" { dependencies.stop(&tool)?; }
    if tool == "ocr" { sdxl.stop()?; overlay.stop(&app)?; }
    if tool == "clipboard" { watcher.stop()?; }
    if tool == "media" {
        let converter = converter.inner().clone();
        tauri::async_runtime::spawn_blocking(move || converter.cancel_and_wait()).await.map_err(|e| e.to_string())??;
    }
    if tool == "clean" {
        let windows_cleaner = windows_cleaner.inner().clone();
        tauri::async_runtime::spawn_blocking(move || windows_cleaner.cancel_and_wait()).await.map_err(|e| e.to_string())??;
        let cleaner = cleaner.inner().clone();
        tauri::async_runtime::spawn_blocking(move || cleaner.cancel_and_wait()).await.map_err(|e| e.to_string())??;
    }
    if tool == "recovery" {
        let winfr = winfr.inner().clone();
        tauri::async_runtime::spawn_blocking(move || winfr.cancel_and_wait()).await.map_err(|e| e.to_string())??;
    }
    cleanup_tool(
        &tool,
        &launcher,
        &clicker,
        &macros, &keyboard,
        &boost,
        &automation,
        &disks,
        &ai,
    )
    .await
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;
    use std::sync::Arc;
    #[cfg(windows)]
    #[test]
    fn leaving_monitor_restores_boosted_child_process() {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{OpenProcess, SetPriorityClass, NORMAL_PRIORITY_CLASS, PROCESS_SET_INFORMATION}};
        struct ChildGuard(std::process::Child);
        impl Drop for ChildGuard { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
        let child = std::process::Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command","Start-Sleep -Seconds 30"]).creation_flags(0x08000000).spawn().unwrap();
        let child = ChildGuard(child);
        let handle = unsafe { OpenProcess(PROCESS_SET_INFORMATION, 0, child.0.id()) };
        assert!(!handle.is_null());
        assert_ne!(unsafe { SetPriorityClass(handle, NORMAL_PRIORITY_CLASS) }, 0);
        unsafe { CloseHandle(handle) };
        let snapshot = kutilities_system_monitor::snapshot();
        let process = snapshot.processes.iter().find(|item| item.pid == child.0.id()).expect("test process missing");
        let token = process.creation_time.as_ref().expect("test process identity missing");
        let boost = kutilities_system_monitor::boost::BoostManager::default();
        boost.start(process.pid, token).unwrap();
        assert_eq!(kutilities_system_monitor::boost::inspect_process(process.pid,process.started_at).1.as_deref(),Some("Above normal"));
        tauri::async_runtime::block_on(async {
            let launcher=hotkey::Hotkey::default();let clicker=clicker_hotkey::ClickerHotkey::default();
            let macros=macro_hotkeys::MacroHotkeys::default();let keyboard=crate::keyboard_hotkeys::KeyboardHotkeys::default();let automation=Arc::new(kutilities_automation::Automation::default());
            let disks=DiskManager::default();let ai=Arc::new(kutilities_ai_assistant::LocalServer::default());
            cleanup_tool("monitor",&launcher,&clicker,&macros,&keyboard,&boost,&automation,&disks,&ai).await.unwrap();
        });
        assert!(boost.status().unwrap().is_none());
        assert_eq!(kutilities_system_monitor::boost::inspect_process(process.pid,process.started_at).1.as_deref(),Some("Normal"));
    }
    #[test]
    fn stops_automation_and_cancelled_disk_scans_before_leaving() {
        tauri::async_runtime::block_on(async {
            let launcher = hotkey::Hotkey::default();
            let clicker = clicker_hotkey::ClickerHotkey::default();
            let macros = macro_hotkeys::MacroHotkeys::default();
            let keyboard=crate::keyboard_hotkeys::KeyboardHotkeys::default();
            let boost = kutilities_system_monitor::boost::BoostManager::default();
            let automation = Arc::new(kutilities_automation::Automation::default());
            let disks = DiskManager::default();
            let ai = Arc::new(kutilities_ai_assistant::LocalServer::default());
            automation.start_clicker(100, 100, "left").unwrap();
            cleanup_tool(
                "macro",
                &launcher,
                &clicker,
                &macros,
                &keyboard,
                &boost,
                &automation,
                &disks,
                &ai,
            )
            .await
            .unwrap();
            assert_eq!(automation.status().mode, "clicking");
            cleanup_tool(
                "clicker",
                &launcher,
                &clicker,
                &macros,
                &keyboard,
                &boost,
                &automation,
                &disks,
                &ai,
            )
            .await
            .unwrap();
            assert_eq!(automation.status().mode, "idle");
            let options = kutilities_automation::RecordingOptions {
                keys: vec![119],
                mouse_left: false,
                mouse_right: false,
                mouse_middle: false,
                mouse_move: false,
            };
            automation.start_recording(options).unwrap();
            cleanup_tool(
                "clicker",
                &launcher,
                &clicker,
                &macros,
                &keyboard,
                &boost,
                &automation,
                &disks,
                &ai,
            )
            .await
            .unwrap();
            assert_eq!(automation.status().mode, "recording");
            cleanup_tool(
                "macro",
                &launcher,
                &clicker,
                &macros,
                &keyboard,
                &boost,
                &automation,
                &disks,
                &ai,
            )
            .await
            .unwrap();
            assert_eq!(automation.status().mode, "idle");
            let dir =
                std::env::temp_dir().join(format!("kutilities-lifecycle-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let scan = kutilities_file_tools::disk::Scan::start(dir.clone());
            disks.set_test_scan(scan.clone());
            cleanup_tool(
                "disk",
                &launcher,
                &clicker,
                &macros,
                &keyboard,
                &boost,
                &automation,
                &disks,
                &ai,
            )
            .await
            .unwrap();
            assert!(scan.progress().cancelled);
            assert_eq!(scan.progress().stage, 2);
            assert!(!disks.has_current());
            std::fs::remove_dir(dir).unwrap();
            cleanup_tool("ai", &launcher, &clicker, &macros, &keyboard, &boost, &automation, &disks, &ai)
                .await
                .unwrap();
            assert!(cleanup_tool(
                "unknown",
                &launcher,
                &clicker,
                &macros,
                &keyboard,
                &boost,
                &automation,
                &disks,
                &ai
            )
            .await
            .is_err());
        });
    }
}
