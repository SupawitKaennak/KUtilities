//! Explicitly allowlisted WinGet installers. No package is installed until requested.
use std::{
    io::Read,
    process::{Child, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Package {
    Ffmpeg,
    LibreOffice,
}
impl Package {
    fn id(self) -> &'static str {
        match self {
            Self::Ffmpeg => "Gyan.FFmpeg.Essentials",
            Self::LibreOffice => "TheDocumentFoundation.LibreOffice",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Ffmpeg => "FFmpeg",
            Self::LibreOffice => "LibreOffice",
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub stage: &'static str,
    pub downloaded: u64,
    pub total: u64,
}
#[derive(Default)]
pub struct Progress(Mutex<Snapshot>);
impl Progress {
    pub fn snapshot(&self) -> Snapshot {
        self.0.lock().map(|value| value.clone()).unwrap_or_default()
    }
    fn record(&self, line: &str) {
        let line = remove_ansi(line);
        let lower = line.to_ascii_lowercase();
        let Ok(mut data) = self.0.lock() else { return };
        if lower.contains("starting package install") || lower.contains("successfully installed") {
            *data = Snapshot {
                stage: "Installing",
                ..Snapshot::default()
            };
        } else if lower.contains("downloading") {
            *data = Snapshot {
                stage: "Downloading",
                ..Snapshot::default()
            };
        }
        if let Some((current, total)) = parse_bytes(&line) {
            if current < total {
                *data = Snapshot {
                    stage: "Downloading",
                    downloaded: current,
                    total,
                };
            } else {
                *data = Snapshot {
                    stage: "Installing",
                    ..Snapshot::default()
                };
            }
        }
    }
}
fn remove_ansi(line: &str) -> String {
    let mut result = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.next() == Some('[') {
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
        } else {
            result.push(c);
        }
    }
    result
}
fn parse_bytes(line: &str) -> Option<(u64, u64)> {
    fn bytes(number: &str, unit: &str) -> Option<u64> {
        let value = number.replace(',', ".").parse::<f64>().ok()?;
        let multiplier = match unit
            .trim_matches(|c: char| !c.is_ascii_alphabetic())
            .to_ascii_lowercase()
            .as_str()
        {
            "b" => 1.0,
            "kb" | "kib" => 1024.0,
            "mb" | "mib" => 1048576.0,
            "gb" | "gib" => 1073741824.0,
            _ => return None,
        };
        let result = value * multiplier;
        if result.is_finite() && result >= 0.0 && result <= u64::MAX as f64 {
            Some(result as u64)
        } else {
            None
        }
    }
    let parts: Vec<_> = line.split_whitespace().collect();
    for (i, value) in parts.iter().enumerate() {
        if *value == "/" && i >= 2 && i + 2 < parts.len() {
            let a = bytes(parts[i - 2], parts[i - 1])?;
            let b = bytes(parts[i + 1], parts[i + 2])?;
            if b > 0 {
                return Some((a.min(b), b));
            }
        }
    }
    None
}
struct OwnedChild {
    child: Child,
    #[cfg(windows)]
    tree: std::os::windows::io::OwnedHandle,
}
impl OwnedChild {
    #[cfg(windows)]
    fn new(mut child: Child) -> Result<Self, String> {
        use std::{
            os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
            ptr::null,
        };
        use windows_sys::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
            SetInformationJobObject,
        };
        let raw = unsafe { CreateJobObjectW(null(), null()) };
        if raw.is_null() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Cannot create installer process job".into());
        }
        let tree = unsafe { OwnedHandle::from_raw_handle(raw as _) };
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let configured = unsafe {
            SetInformationJobObject(
                raw,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                std::mem::size_of_val(&info) as u32,
            )
        } != 0;
        let assigned =
            configured && unsafe { AssignProcessToJobObject(raw, child.as_raw_handle() as _) } != 0;
        if !assigned {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Cannot contain installer process tree".into());
        }
        Ok(Self { child, tree })
    }
    fn terminate(&mut self) {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            unsafe {
                windows_sys::Win32::System::JobObjects::TerminateJobObject(
                    self.tree.as_raw_handle() as _,
                    1,
                );
            }
        }
        #[cfg(not(windows))]
        {
            let _ = self.child.kill();
        }
    }
}
#[derive(Default)]
pub struct Job {
    child: Mutex<Option<OwnedChild>>,
    cancelled: AtomicBool,
}
impl Job {
    pub fn stop(&self) {
        self.cancelled.store(true, Ordering::Release);
        if let Ok(mut guard) = self.child.lock() {
            if let Some(child) = guard.as_mut() {
                child.terminate();
            }
        }
    }
    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(windows)]
fn read_output(mut source: impl Read, progress: &Progress) -> Result<Vec<u8>, String> {
    let mut pending = Vec::new();
    let mut tail = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = source.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        tail.extend_from_slice(&buf[..n]);
        if tail.len() > 8192 {
            tail.drain(..tail.len() - 8192);
        }
        for &b in &buf[..n] {
            if b == b'\n' || b == b'\r' {
                progress.record(&String::from_utf8_lossy(&pending));
                pending.clear();
            } else if pending.len() < 4096 {
                pending.push(b);
            }
        }
    }
    if !pending.is_empty() {
        progress.record(&String::from_utf8_lossy(&pending));
    }
    Ok(tail)
}
/// Install one explicitly allowed package using the official WinGet source.
#[cfg(windows)]
pub fn install(package: Package, job: Arc<Job>, progress: Arc<Progress>) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    if job.cancelled() {
        return Err("Installation cancelled".into());
    }
    let mut guard = job.child.lock().map_err(|_| "Installer unavailable")?;
    if job.cancelled() {
        return Err("Installation cancelled".into());
    }
    if guard.is_some() {
        return Err("Installer is already running".into());
    }
    let mut child = std::process::Command::new("winget.exe")
        .args([
            "install",
            "--id",
            package.id(),
            "--source",
            "winget",
            "--exact",
            "--silent",
            "--disable-interactivity",
            "--accept-package-agreements",
            "--accept-source-agreements",
        ])
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot start Windows Package Manager: {e}"))?;
    let out = child.stdout.take().ok_or("Cannot open installer output")?;
    let err = child.stderr.take().ok_or("Cannot open installer errors")?;
    *guard = Some(OwnedChild::new(child)?);
    drop(guard);
    let p1 = Arc::clone(&progress);
    let p2 = Arc::clone(&progress);
    let output = std::thread::spawn(move || read_output(out, &p1));
    let errors = std::thread::spawn(move || read_output(err, &p2));
    let exit = loop {
        let mut guard = job.child.lock().map_err(|_| "Installer unavailable")?;
        let child = guard.as_mut().ok_or("Installer process unavailable")?;
        match child.child.try_wait() {
            Ok(Some(exit)) => {
                *guard = None;
                break exit;
            }
            Ok(None) => {}
            Err(error) => {
                child.terminate();
                let _ = child.child.wait();
                *guard = None;
                return Err(format!("Installer failed: {error}"));
            }
        }
        drop(guard);
        std::thread::sleep(Duration::from_millis(100));
    };
    let out = output
        .join()
        .map_err(|_| "Cannot read installer output")??;
    let err = errors
        .join()
        .map_err(|_| "Cannot read installer errors")??;
    if job.cancelled() {
        return Err("Installation cancelled".into());
    }
    if !exit.success() {
        let tail = String::from_utf8_lossy(if err.is_empty() { &out } else { &err });
        return Err(if tail.trim().is_empty() {
            format!("Installer exited: {exit}")
        } else {
            format!("Installer failed: {}", tail.trim())
        });
    }
    Ok(())
}
#[cfg(not(windows))]
pub fn install(_: Package, _: Arc<Job>, _: Arc<Progress>) -> Result<(), String> {
    Err("Installation is supported on Windows only".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_pinned_package_ids_are_exposed() {
        assert_eq!(Package::Ffmpeg.id(), "Gyan.FFmpeg.Essentials");
        assert_eq!(
            Package::LibreOffice.id(),
            "TheDocumentFoundation.LibreOffice"
        );
    }
    #[test]
    fn progress_parses_bytes_and_resets_after_download() {
        let p = Progress::default();
        p.record("\u{1b}[32m 50.0 MB / 100.0 MB\u{1b}[0m");
        assert_eq!(p.snapshot().downloaded, 50 * 1048576);
        assert_eq!(p.snapshot().total, 100 * 1048576);
        p.record("Starting package install...");
        assert_eq!(p.snapshot().stage, "Installing");
        assert_eq!(p.snapshot().total, 0);
        assert!(parse_bytes("-1 GB / 5 GB").is_none());
    }
    #[test]
    fn cancelled_job_cannot_start_an_installer() {
        let job = Arc::new(Job::default());
        job.stop();
        assert!(install(Package::Ffmpeg, job, Arc::new(Progress::default())).is_err());
    }
    #[cfg(windows)]
    #[test]
    fn job_terminates_owned_process_without_a_visible_window() {
        use std::os::windows::process::CommandExt;
        let child = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Start-Sleep -Seconds 30",
            ])
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut child = OwnedChild::new(child).unwrap();
        child.terminate();
        assert!(!child.child.wait().unwrap().success());
    }
}
