use serde::Serialize;
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
static NEXT: AtomicU64 = AtomicU64::new(0);
#[derive(Serialize)]
pub struct Availability {
    pub installed: bool,
    pub elevated: bool,
}
#[derive(Clone, Serialize)]
pub struct Snapshot {
    pub stage: String,
    pub source: String,
    pub destination: String,
    pub mode: String,
    pub filter: String,
    pub output: String,
    pub error: Option<String>,
    pub exit_code: Option<i32>,
}
impl Default for Snapshot {
    fn default() -> Self {
        Self {
            stage: "idle".into(),
            source: String::new(),
            destination: String::new(),
            mode: String::new(),
            filter: String::new(),
            output: String::new(),
            error: None,
            exit_code: None,
        }
    }
}
struct Job {
    cancel: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}
#[derive(Default)]
pub struct Manager {
    state: Arc<Mutex<Snapshot>>,
    job: Mutex<Option<Job>>,
}
fn winfr() -> Option<PathBuf> {
    let extra = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("Microsoft/WindowsApps/WinFR.exe"))
        .into_iter()
        .collect::<Vec<_>>();
    kutilities_core::find_executable("WinFR.exe", &extra)
}
#[cfg(windows)]
fn elevated() -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE},
        Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    let mut token: HANDLE = std::ptr::null_mut();
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut info = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut length = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut info as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut length,
        );
        CloseHandle(token);
        ok != 0 && info.TokenIsElevated != 0
    }
}
#[cfg(not(windows))]
fn elevated() -> bool {
    false
}
pub fn availability() -> Availability {
    Availability {
        installed: winfr().is_some(),
        elevated: elevated(),
    }
}
fn source_root(value: &str) -> Result<String, String> {
    let b = value.as_bytes();
    if !(b.len() == 2 || b.len() == 3)
        || !b[0].is_ascii_alphabetic()
        || b[1] != b':'
        || (b.len() == 3 && b[2] != b'\\')
    {
        return Err("Choose a local drive letter as the source".into());
    }
    Ok(format!("{}:\\", (b[0] as char).to_ascii_uppercase()))
}
#[cfg(windows)]
fn volume_id(path: &Path) -> Result<String, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        GetDriveTypeW, GetVolumeNameForVolumeMountPointW, GetVolumePathNameW,
    };
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut mount = vec![0u16; 32768];
    unsafe {
        if GetVolumePathNameW(wide.as_ptr(), mount.as_mut_ptr(), mount.len() as u32) == 0 {
            return Err("Could not identify the drive for this path".into());
        }
        let drive_type = GetDriveTypeW(mount.as_ptr());
        if drive_type != 2 && drive_type != 3 {
            return Err("Only local or removable drives are supported".into());
        }
        let mut volume = vec![0u16; 1024];
        if GetVolumeNameForVolumeMountPointW(
            mount.as_ptr(),
            volume.as_mut_ptr(),
            volume.len() as u32,
        ) == 0
        {
            return Err("Could not identify the physical volume".into());
        }
        let end = volume.iter().position(|c| *c == 0).unwrap_or(volume.len());
        Ok(String::from_utf16_lossy(&volume[..end]).to_ascii_lowercase())
    }
}
#[cfg(not(windows))]
fn volume_id(_: &Path) -> Result<String, String> {
    Err("Windows only".into())
}
fn valid_filter(filter: &str) -> bool {
    filter.len() <= 500 && !filter.chars().any(|c| c.is_control())
}
fn winfr_arguments(source: &str, dir: &Path, mode: &str, filter: &str) -> Vec<std::ffi::OsString> {
    // Volume checks use a root such as C:\, while WinFR requires C:.
    let mut args = vec![
        source.trim_end_matches('\\').into(),
        dir.as_os_str().to_owned(),
        format!("/{mode}").into(),
    ];
    if !filter.is_empty() {
        args.push("/n".into());
        args.push(filter.into());
    }
    args.push("/a".into());
    if mode == "regular" {
        args.push("/o:n".into());
    }
    args
}
fn normal_windows_path(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(s) = s.strip_prefix(r"\\?\") {
        PathBuf::from(s)
    } else {
        path.to_path_buf()
    }
}
fn destination_folder(parent: &Path) -> Result<PathBuf, String> {
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    for _ in 0..100 {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = parent.join(format!("KUtilities-Recovery-{time}-{id}"));
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Could not create a unique destination folder".into())
}
fn append_text(state: &Arc<Mutex<Snapshot>>, text: &str) {
    let mut state = state.lock().unwrap();
    state.output.push_str(text);
    if state.output.len() > 16000 {
        let cut = state.output.len() - 12000;
        let boundary = state
            .output
            .char_indices()
            .map(|(i, _)| i)
            .find(|i| *i >= cut)
            .unwrap_or(cut);
        state.output.drain(..boundary);
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum OutputEncoding {
    Unknown,
    Utf8,
    Utf16Le,
}
struct OutputDecoder {
    encoding: OutputEncoding,
    pending: Vec<u8>,
    last_was_cr: bool,
}
impl OutputDecoder {
    fn new() -> Self {
        Self {
            encoding: OutputEncoding::Unknown,
            pending: Vec::new(),
            last_was_cr: false,
        }
    }
    fn feed(&mut self, bytes: &[u8], last: bool) -> String {
        self.pending.extend_from_slice(bytes);
        if self.encoding == OutputEncoding::Unknown {
            if self.pending.starts_with(&[0xff, 0xfe]) {
                self.pending.drain(..2);
                self.encoding = OutputEncoding::Utf16Le;
            } else if self.pending.len() >= 4 || last {
                let sample = &self.pending[..self.pending.len().min(16)];
                let odd = sample
                    .iter()
                    .skip(1)
                    .step_by(2)
                    .filter(|b| **b == 0)
                    .count();
                let even = sample.iter().step_by(2).filter(|b| **b == 0).count();
                self.encoding = if odd > even && odd * 4 >= sample.len() {
                    OutputEncoding::Utf16Le
                } else {
                    OutputEncoding::Utf8
                };
            } else {
                return String::new();
            }
        }
        let mut text = String::new();
        match self.encoding {
            OutputEncoding::Utf16Le => {
                let mut len = self.pending.len() & !1;
                if !last && len >= 2 {
                    let unit = u16::from_le_bytes([self.pending[len - 2], self.pending[len - 1]]);
                    if (0xd800..=0xdbff).contains(&unit) {
                        len -= 2;
                    }
                }
                let units: Vec<u16> = self.pending[..len]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                text.push_str(&String::from_utf16_lossy(&units));
                self.pending.drain(..len);
                if last && !self.pending.is_empty() {
                    text.push('\u{fffd}');
                    self.pending.clear();
                }
            }
            OutputEncoding::Utf8 => loop {
                match std::str::from_utf8(&self.pending) {
                    Ok(s) => {
                        text.push_str(s);
                        self.pending.clear();
                        break;
                    }
                    Err(error) => {
                        let valid = error.valid_up_to();
                        text.push_str(std::str::from_utf8(&self.pending[..valid]).unwrap());
                        self.pending.drain(..valid);
                        if let Some(len) = error.error_len() {
                            text.push('\u{fffd}');
                            self.pending.drain(..len);
                        } else if last {
                            text.push('\u{fffd}');
                            self.pending.clear();
                            break;
                        } else {
                            break;
                        }
                    }
                }
            },
            OutputEncoding::Unknown => {}
        }
        let mut normalized = String::new();
        for ch in text.chars() {
            match ch {
                '\r' => {
                    if !self.last_was_cr {
                        normalized.push('\n');
                    }
                    self.last_was_cr = true;
                }
                '\n' => {
                    if !self.last_was_cr {
                        normalized.push('\n');
                    }
                    self.last_was_cr = false;
                }
                _ => {
                    normalized.push(ch);
                    self.last_was_cr = false;
                }
            }
        }
        normalized
    }
}
fn collect(mut stream: impl Read, state: Arc<Mutex<Snapshot>>) {
    let mut buf = [0u8; 2048];
    let mut decoder = OutputDecoder::new();
    loop {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => {
                append_text(&state, &decoder.feed(&[], true));
                break;
            }
            Ok(n) => append_text(&state, &decoder.feed(&buf[..n], false)),
        }
    }
}
fn run_command(mut cmd: std::process::Command, flag: Arc<AtomicBool>, state: Arc<Mutex<Snapshot>>) {
    let mut child = match cmd.spawn() {
        Ok(v) => v,
        Err(e) => {
            let mut s = state.lock().unwrap();
            s.stage = "error".into();
            s.error = Some(e.to_string());
            return;
        }
    };
    let stdout = child.stdout.take().map(|s| {
        let state = state.clone();
        thread::spawn(move || collect(s, state))
    });
    let stderr = child.stderr.take().map(|s| {
        let state = state.clone();
        thread::spawn(move || collect(s, state))
    });
    let result = loop {
        if flag.load(Ordering::Acquire) {
            #[cfg(windows)]
            {
                let _ = kutilities_core::command(Path::new("taskkill.exe"))
                    .args(["/PID", &child.id().to_string(), "/T", "/F"])
                    .output();
            }
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        match child.try_wait() {
            Ok(Some(status)) => break Some(Ok(status)),
            Ok(None) => thread::sleep(Duration::from_millis(100)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                break Some(Err(e));
            }
        }
    };
    if let Some(t) = stdout {
        let _ = t.join();
    }
    if let Some(t) = stderr {
        let _ = t.join();
    }
    let mut s = state.lock().unwrap();
    match result {
        None => s.stage = "cancelled".into(),
        Some(Ok(status)) => {
            s.exit_code = status.code();
            if status.success() {
                s.stage = "finished".into()
            } else {
                s.stage = "error".into();
                s.error = Some(format!("Windows File Recovery exited with {status}"))
            }
        }
        Some(Err(e)) => {
            s.stage = "error".into();
            s.error = Some(e.to_string())
        }
    }
}
impl Manager {
    pub fn status(&self) -> Result<Snapshot, String> {
        self.state
            .lock()
            .map(|s| s.clone())
            .map_err(|e| e.to_string())
    }
    pub fn start(
        &self,
        source: String,
        destination: String,
        mode: String,
        filter: String,
    ) -> Result<Snapshot, String> {
        let exe = winfr().ok_or("Windows File Recovery (WinFR) was not found")?;
        if !elevated() {
            return Err("Run KUtilities as administrator to use Windows File Recovery".into());
        }
        if mode != "regular" && mode != "extensive" {
            return Err("Unknown recovery mode".into());
        }
        let filter = filter.trim().to_string();
        if !valid_filter(&filter) {
            return Err("Invalid filter".into());
        }
        let source = source_root(&source)?;
        if !kutilities_system_monitor::mounted_disks()
            .iter()
            .any(|d| d.mount.eq_ignore_ascii_case(&source))
        {
            return Err("Source drive is not mounted".into());
        }
        let dest =
            std::fs::canonicalize(&destination).map_err(|_| "Destination folder is unavailable")?;
        if !dest.is_dir() {
            return Err("Destination folder is unavailable".into());
        }
        if volume_id(Path::new(&source))? == volume_id(&dest)? {
            return Err("Choose a destination on a different volume from the source".into());
        }
        let mut job = self.job.lock().map_err(|e| e.to_string())?;
        if job.as_ref().is_some_and(|j| !j.handle.is_finished()) {
            return Err("A recovery is already running".into());
        }
        if let Some(old) = job.take() {
            old.handle.join().map_err(|_| "Recovery worker failed")?;
        }
        let dir = normal_windows_path(&destination_folder(&dest)?);
        let snapshot = Snapshot {
            stage: "running".into(),
            source: source.clone(),
            destination: dir.to_string_lossy().into_owned(),
            mode: mode.clone(),
            filter: filter.clone(),
            ..Snapshot::default()
        };
        *self.state.lock().map_err(|e| e.to_string())? = snapshot.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let state = self.state.clone();
        let handle = thread::spawn(move || {
            let mut cmd = kutilities_core::command(&exe);
            cmd.args(winfr_arguments(&source, &dir, &mode, &filter));
            cmd.stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            run_command(cmd, flag, state);
        });
        *job = Some(Job { cancel, handle });
        Ok(snapshot)
    }
    pub fn cancel(&self) -> Result<(), String> {
        if let Some(job) = self.job.lock().map_err(|e| e.to_string())?.as_ref() {
            job.cancel.store(true, Ordering::Release)
        }
        Ok(())
    }
    pub fn cancel_and_wait(&self) -> Result<(), String> {
        if let Some(job) = self.job.lock().map_err(|e| e.to_string())?.take() {
            job.cancel.store(true, Ordering::Release);
            job.handle
                .join()
                .map_err(|_| "Recovery worker failed".to_string())?
        }
        Ok(())
    }
}
#[tauri::command]
pub fn winfr_availability() -> Availability {
    availability()
}
#[tauri::command]
pub fn winfr_status(state: tauri::State<'_, Arc<Manager>>) -> Result<Snapshot, String> {
    state.status()
}
#[tauri::command]
pub fn winfr_start(
    source: String,
    destination: String,
    mode: String,
    filter: String,
    state: tauri::State<'_, Arc<Manager>>,
) -> Result<Snapshot, String> {
    state.start(source, destination, mode, filter)
}
#[tauri::command]
pub fn winfr_cancel(state: tauri::State<'_, Arc<Manager>>) -> Result<(), String> {
    state.cancel()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_and_filter_are_validated() {
        assert_eq!(source_root("c:").unwrap(), "C:\\");
        assert!(source_root("C:\\Users").is_err());
        assert!(source_root("\\\\server\\share").is_err());
        assert!(valid_filter("*.jpg"));
        assert!(!valid_filter("x\ny"));
    }
    #[test]
    fn passes_filter_as_one_argument_and_disables_regular_overwrite() {
        let args = winfr_arguments(
            "C:\\",
            Path::new("E:\\Recovery folder"),
            "regular",
            "*.jpg & *.png",
        );
        assert_eq!(args[0], std::ffi::OsString::from("C:"));
        assert_eq!(args[4], std::ffi::OsString::from("*.jpg & *.png"));
        assert!(args.contains(&std::ffi::OsString::from("/o:n")));
        let extensive = winfr_arguments("C:\\", Path::new("E:\\Recovery"), "extensive", "");
        assert!(!extensive.contains(&std::ffi::OsString::from("/o:n")));
    }
    #[cfg(windows)]
    #[test]
    fn identifies_the_same_volume_for_a_drive_and_its_temp_folder() {
        let temp = std::env::temp_dir();
        let drive = source_root(&temp.to_string_lossy()[..3]).unwrap();
        assert_eq!(
            volume_id(Path::new(&drive)).unwrap(),
            volume_id(&temp).unwrap()
        );
    }
    #[cfg(windows)]
    #[test]
    fn cancellation_terminates_our_worker_process() {
        let mut cmd = kutilities_core::command(Path::new("powershell.exe"));
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Start-Sleep -Seconds 20",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        let state = Arc::new(Mutex::new(Snapshot {
            stage: "running".into(),
            ..Snapshot::default()
        }));
        let flag = Arc::new(AtomicBool::new(false));
        let state2 = state.clone();
        let flag2 = flag.clone();
        let worker = thread::spawn(move || run_command(cmd, flag2, state2));
        thread::sleep(Duration::from_millis(350));
        flag.store(true, Ordering::Release);
        let start = std::time::Instant::now();
        worker.join().unwrap();
        assert!(start.elapsed() < Duration::from_secs(10));
        assert_eq!(state.lock().unwrap().stage, "cancelled");
    }
    #[test]
    fn decodes_utf16_output_across_chunk_boundaries() {
        let text = "Copyright\r\nกำลังค้นหา 😀\r\r\nเสร็จ";
        let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        for size in [1, 2, 3, 5, 2048] {
            let mut decoder = OutputDecoder::new();
            let mut got = String::new();
            for chunk in bytes.chunks(size) {
                got.push_str(&decoder.feed(chunk, false));
            }
            got.push_str(&decoder.feed(&[], true));
            assert_eq!(got, "Copyright\nกำลังค้นหา 😀\nเสร็จ");
        }
    }
    #[test]
    fn decodes_utf8_output_across_chunk_boundaries() {
        let text = "WinFR\r\nกู้ไฟล์ 😀\r\r\nDone";
        for size in [1, 2, 3, 5, 2048] {
            let mut decoder = OutputDecoder::new();
            let mut got = String::new();
            for chunk in text.as_bytes().chunks(size) {
                got.push_str(&decoder.feed(chunk, false));
            }
            got.push_str(&decoder.feed(&[], true));
            assert_eq!(got, "WinFR\nกู้ไฟล์ 😀\nDone");
        }
    }
    #[test]
    fn private_output_folders_are_distinct() {
        let base = std::env::temp_dir();
        let a = destination_folder(&base).unwrap();
        let b = destination_folder(&base).unwrap();
        assert_ne!(a, b);
        std::fs::remove_dir(a).unwrap();
        std::fs::remove_dir(b).unwrap();
    }
}
