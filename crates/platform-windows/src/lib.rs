//! Windows integration boundary. Only explicitly listed tools can be launched.
pub mod installer;
#[cfg(target_os = "windows")]
pub fn launch(tool: &str) -> Result<(), String> {
    let (program, argument) = match tool {
        "notepad" => ("notepad.exe", None),
        "calculator" => ("calc.exe", None),
        "explorer" => ("explorer.exe", None),
        "task-manager" => ("taskmgr.exe", None),
        "screen-capture" => ("explorer.exe", Some("ms-screenclip:")),
        _ => return Err("Unknown tool".into()),
    };
    let mut command = std::process::Command::new(program);
    if let Some(argument) = argument {
        command.arg(argument);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open {tool}: {e}"))
}
#[cfg(not(target_os = "windows"))]
pub fn launch(_tool: &str) -> Result<(), String> {
    Err("This feature requires Windows".into())
}

/// Launch this executable as an additional administrator instance after Windows UAC consent.
#[cfg(windows)]
pub fn launch_elevated_current() -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let path = std::env::current_exe().map_err(|e| e.to_string())?;
    let path: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let operation: Vec<u16> = "runas".encode_utf16().chain(Some(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            path.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if result <= 32 {
        Err(format!(
            "Could not open administrator instance (Windows error {result})"
        ))
    } else {
        Ok(())
    }
}
#[cfg(not(windows))]
pub fn launch_elevated_current() -> Result<(), String> {
    Err("This feature requires Windows".into())
}

/// Open an existing directory in File Explorer without invoking a shell command line.
#[cfg(windows)]
pub fn open_directory(path: &std::path::Path) -> Result<(), String> {
    if !path.is_dir() {
        return Err("Folder is unavailable".into());
    }
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
#[cfg(not(windows))]
pub fn open_directory(_: &std::path::Path) -> Result<(), String> {
    Err("This feature requires Windows".into())
}

/// Open an existing item using its Windows file association without a shell command line.
#[cfg(windows)]
pub fn open_path(path: &std::path::Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    if !path.exists() {
        return Err("File or folder no longer exists".into());
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let operation: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if result <= 32 {
        Err(format!("Unable to open item (Windows error {result})"))
    } else {
        Ok(())
    }
}
#[cfg(not(windows))]
pub fn open_path(_: &std::path::Path) -> Result<(), String> {
    Err("This feature requires Windows".into())
}
