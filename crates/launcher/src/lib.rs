pub fn launch(tool: &str) -> Result<(), String> {
    kutilities_platform_windows::launch(tool)
}

pub mod calculator;

pub fn open_path(path: &std::path::Path) -> Result<(), String> {
    kutilities_platform_windows::open_path(path)
}

pub mod hotkey;
