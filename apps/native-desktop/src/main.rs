#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod features;
#[cfg(windows)]
mod tray;
mod ui;
mod wheel;

fn main() -> iced::Result {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let Some(action) = kutilities_system_monitor::memory_elevation::parse_helper_args(&args) {
        let code = match action {
            Ok(action) => {
                if kutilities_system_monitor::memory_cleanup::clear(action).is_ok() {
                    0
                } else {
                    1
                }
            }
            Err(()) => 2,
        };
        std::process::exit(code);
    }
    let mut window = iced::window::Settings {
        size: iced::Size::new(1040.0, 820.0),
        ..Default::default()
    };
    #[cfg(windows)]
    {
        window.icon = tray::window_icon();
    }
    iced::application(app::App::default, app::App::update, app::App::view)
        .title("KUtilities Native Preview")
        .subscription(app::App::subscription)
        .theme(app::App::theme)
        .style(ui::application)
        .window(window)
        .run()
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn executable_embeds_common_controls_manifest() {
        use windows_sys::Win32::System::LibraryLoader::{
            FindResourceW, GetModuleHandleW, LoadResource, LockResource, SizeofResource,
        };
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            assert!(!module.is_null());
            let resource = FindResourceW(module, 1usize as *const u16, 24usize as *const u16);
            assert!(!resource.is_null(), "executable manifest is missing");
            let size = SizeofResource(module, resource) as usize;
            let bytes = LockResource(LoadResource(module, resource));
            assert!(!bytes.is_null() && size > 0);
            let manifest =
                String::from_utf8_lossy(std::slice::from_raw_parts(bytes.cast::<u8>(), size));
            assert!(manifest.contains("Microsoft.Windows.Common-Controls"));
        }
    }
}
