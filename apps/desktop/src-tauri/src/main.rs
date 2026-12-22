#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod clicker_hotkey;
mod hotkey;
mod macro_hotkeys;
mod keyboard_hotkeys;
mod utilities;
mod zones;
mod window_mode;
mod toolbar_tooltip;
mod storage;
mod clipboard_watch;

mod background;
mod basic;
mod disk;
mod monitor;
mod process_icon;

fn main() {
    if std::env::args_os().any(|arg| arg == "--verify-package") {
        if let Err(error) = verify_package() {
            eprintln!("Package verification failed: {error}");
            std::process::exit(1);
        }
        return;
    }
    tauri::Builder::default()
        .manage(window_mode::WindowMode::default())
        .manage(std::sync::Arc::new(toolbar_tooltip::TooltipManager::default()))
        .manage(clipboard_watch::ClipboardWatcher::default())
        .manage(disk::DiskManager::default())
        .manage(std::sync::Arc::new(storage::windows_cleanup::Manager::default()))
        .manage(std::sync::Arc::new(storage::winfr::Manager::default()))
        .manage(std::sync::Arc::new(utilities::sdxl::SdxlManager::default()))
        .manage(std::sync::Arc::new(utilities::dependencies::DependencyManager::default()))
        .manage(std::sync::Arc::new(kutilities_file_tools::temp_clean::Manager::default()))
        .manage(std::sync::Arc::new(kutilities_media_converter::universal::Manager::default()))
        .manage(kutilities_system_monitor::boost::BoostManager::default())
        .manage(hotkey::Hotkey::default())
        .manage(clicker_hotkey::ClickerHotkey::default())
        .manage(macro_hotkeys::MacroHotkeys::default())
        .manage(keyboard_hotkeys::KeyboardHotkeys::default())
        .manage(std::sync::Arc::new(
            kutilities_automation::Automation::default(),
        ))
        .manage(std::sync::Arc::new(
            kutilities_ai_assistant::LocalServer::default(),
        ))
        .invoke_handler(tauri::generate_handler![
            clipboard_watch::clipboard_watch_set,
            clipboard_watch::clipboard_watch_status,
            basic::read_clipboard,
            basic::write_clipboard,
            basic::launch_tool,
            basic::analyze_text,
            storage::windows_cleanup::windows_cleanup_scan,
            storage::windows_cleanup::windows_cleanup_status,
            storage::windows_cleanup::windows_cleanup_refresh,
            storage::windows_cleanup::windows_cleanup_run,
            storage::windows_cleanup::windows_cleanup_cancel,
            storage::cleanup_scan,
            storage::cleanup_status,
            storage::cleanup_delete,
            storage::cleanup_cancel,
            storage::recycle_list,
            storage::recycle_restore,
            storage::winfr::winfr_availability,
            storage::winfr::winfr_status,
            storage::winfr::winfr_start,
            storage::winfr::winfr_cancel,
            monitor::system_snapshot,
            monitor::process_terminate,
            process_icon::process_icon,
            monitor::performance_snapshot,
            monitor::monitor_boost_start,
            monitor::monitor_set_priority,
            monitor::monitor_open_location,
            monitor::monitor_boost_stop,
            monitor::monitor_boost_status,
            background::deactivate_tool,
            toolbar_tooltip::show_toolbar_tooltip,
            toolbar_tooltip::hide_toolbar_tooltip,
            window_mode::window_display_mode,
            window_mode::window_set_pin,
            basic::exit_after_cleanup,
            disk::list_disks,
            disk::start_disk_scan,
            disk::disk_scan_progress,
            disk::current_disk_scan,
            background::background_status,
            disk::disk_scan_page,
            disk::cancel_disk_scan,
            disk::release_disk_scan,
            utilities::automation::automation_status,
            utilities::automation::macro_mouse_path,
            utilities::automation::start_clicker,
            clicker_hotkey::configure_clicker_hotkey,
            clicker_hotkey::disable_clicker_hotkey,
            utilities::automation::start_recording,
            keyboard_hotkeys::configure_keyboard_hotkeys,
            keyboard_hotkeys::disable_keyboard_hotkeys,
            keyboard_hotkeys::save_keyboard_patterns,
            keyboard_hotkeys::load_keyboard_patterns,
            macro_hotkeys::configure_macro_hotkeys,
            macro_hotkeys::enable_macro_hotkeys,
            macro_hotkeys::update_macro_hotkey_params,
            macro_hotkeys::disable_macro_hotkeys,
            macro_hotkeys::configure_pattern_shortcuts,
            macro_hotkeys::enable_pattern_shortcuts,
            macro_hotkeys::disable_pattern_shortcuts,
            utilities::automation::set_macro_patterns,
            utilities::automation::play_macro,
            utilities::automation::stop_automation,
            utilities::automation::stop_macro_on_close,
            utilities::automation::close_macro_panel,
            utilities::automation::clear_macro,
            utilities::automation::save_macro,
            utilities::automation::load_macro,
            utilities::windows::list_windows,
            utilities::windows::place_window,
            zones::zone_monitors,
            zones::zone_place,
            zones::zone_settings_load,
            zones::zone_settings_save,
            utilities::windows::restore_windows,
            utilities::windows::workspace_save,
            utilities::windows::workspace_load,
            utilities::ocr::ocr_image,
            utilities::ocr::ocr_clipboard,
            utilities::ocr::paddle_ocr,
            utilities::ocr::paddle_models_status,
            utilities::ocr::ocr_clipboard_png,
            utilities::ocr::ocr_clipboard_sequence,
            utilities::ocr::ocr_capture_status,
            utilities::ocr::translate_google,
            utilities::sdxl::sdxl_status,
            utilities::sdxl::sdxl_start,
            utilities::sdxl::sdxl_inpaint,
            utilities::converter::converter_engines,
            utilities::converter::converter_start,
            utilities::converter::converter_status,
            utilities::converter::converter_cancel,
            utilities::dialogs::choose_files,
            utilities::network::network_check,
            utilities::ai::ai_server_status,
            utilities::ai::ai_start_server,
            utilities::ai::ai_stop_server,
            utilities::ai::ai_models,
            utilities::ai::ai_ask,
            utilities::ai::ai_cloud_ask,
            utilities::ai::ai_cloud_models,
            utilities::credentials::ai_key_load,
            utilities::credentials::ai_key_save,
            utilities::files::search_files,
            utilities::files::inspect_files,
            utilities::files::open_path,
            utilities::files::third_party_credits,
            utilities::dependencies::dependency_install,
            utilities::dependencies::dependency_status,
            utilities::dialogs::choose_path,
            hotkey::set_launcher_hotkey,
            utilities::clipboard::clipboard_history_capture,
            utilities::clipboard::clipboard_history_save_text,
            utilities::clipboard::clipboard_history_list,
            utilities::clipboard::clipboard_history_thumbnail,
            utilities::clipboard::clipboard_history_pin,
            utilities::clipboard::clipboard_history_restore,
            utilities::clipboard::clipboard_history_delete,
            utilities::clipboard::clipboard_history_clear,
            utilities::clipboard::clipboard_history_category
        ])
        .run(tauri::generate_context!())
        .expect("failed to run KUtilities");
}

// Headless smoke test for the extracted distribution. Windows must load all
// native imports before this function can run; both OCR model sets are then
// initialized and used on a generated image without contacting any service.
fn verify_package() -> Result<(), String> {
    use std::io::Cursor;
    let image = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(64, 64, image::Rgb([255, 255, 255])));
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    for language in ["multi", "thai"] {
        kutilities_ocr::paddle::recognize(png.get_ref().clone(), language)?;
    }
    Ok(())
}
