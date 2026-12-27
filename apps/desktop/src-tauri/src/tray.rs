use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Manager, Window, WindowEvent,
};

/// Keep the same embedded icon for the executable, window and system tray.
pub fn setup(app: &mut App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "tray-open", "Open KUtilities", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "tray-quit", "Quit KUtilities", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let icon = app.default_window_icon().cloned().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, "Application icon is missing")
    })?;
    TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .tooltip("KUtilities")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray-open" => restore(app),
            // Dispatch the normal close event so the frontend can stop background
            // tasks and flush settings before exiting.
            "tray-quit" => if let Some(window) = app.get_webview_window("main") {
                let _ = window.close();
            },
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(event, TrayIconEvent::Click {
                button: MouseButton::Left, button_state: MouseButtonState::Up, ..
            }) {
                restore(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn restore(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        // Unminimize first so the resize handler cannot immediately hide it again.
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() == "main" && matches!(event, WindowEvent::Resized(_))
        && window.is_minimized().unwrap_or(false)
    {
        // Hiding the minimized main window removes its taskbar button. The tray
        // remains available while all background tasks continue to run.
        let _ = window.hide();
    }
}
