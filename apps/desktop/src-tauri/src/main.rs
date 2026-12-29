#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod application;
mod clicker_hotkey;
mod clipboard_watch;
mod hotkey;
mod keyboard_hotkeys;
mod macro_hotkeys;
mod package_check;
mod startup;
mod storage;
mod toolbar_submenu;
mod toolbar_tooltip;
mod tray;
mod utilities;
mod window_mode;
mod zones;

mod background;
mod basic;
mod disk;
mod monitor;
mod ocr_overlay;
mod process_icon;

fn main() {
    if std::env::args_os().any(|arg| arg == "--verify-package") {
        if let Err(error) = package_check::verify_package() {
            eprintln!("Package verification failed: {error}");
            std::process::exit(1);
        }
        return;
    }
    application::builder()
        .run(tauri::generate_context!())
        .expect("failed to run KUtilities");
}
