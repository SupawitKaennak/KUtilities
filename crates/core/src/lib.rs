//! Shared domain types for future utilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Available,
    Planned,
}

/// Start an external Windows tool without flashing a console window.
pub fn command(program: &std::path::Path) -> std::process::Command {
    let mut command = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}
pub fn find_executable(name: &str, extras: &[std::path::PathBuf]) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")
        .into_iter()
        .flat_map(|v| std::env::split_paths(&v).collect::<Vec<_>>())
        .map(|p| p.join(name))
        .find(|p| p.is_file());
    path.or_else(|| extras.iter().find(|p| p.is_file()).cloned())
}
pub fn output_error(output: &std::process::Output) -> String {
    let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if message.is_empty() {
        format!("Process exited with {}", output.status)
    } else {
        message.chars().take(4000).collect()
    }
}
