//! Windows integration boundary. Only explicitly listed tools can be launched.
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
