//! Optional local SDXL worker, isolated from the native interface.
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    process::{Child, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

const WORKER: &str = include_str!("sdxl_worker.py");
const SETUP_WORKER: &str = include_str!("sdxl_setup.py");
const REVISION: &str = "115134f363124c53c7d878647567d04daf26e41e";
const MAX_BYTES: usize = 24 * 1024 * 1024;
const WEIGHTS: [(&str, u64); 4] = [
    ("text_encoder/model.fp16.safetensors", 246_144_867),
    ("text_encoder_2/model.fp16.safetensors", 1_389_382_884),
    (
        "unet/diffusion_pytorch_model.fp16.safetensors",
        5_135_178_560,
    ),
    ("vae/diffusion_pytorch_model.fp16.safetensors", 167_335_338),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Availability {
    pub runtime: bool,
    pub model: bool,
}

/// Check the installed files without starting Python or loading the model.
pub fn availability(root: &Path) -> Availability {
    let runtime =
        root.join("runtime.ready").is_file() && root.join("runtime/Scripts/python.exe").is_file();
    let metadata = [
        "model_index.json",
        "scheduler/scheduler_config.json",
        "text_encoder/config.json",
        "text_encoder_2/config.json",
        "tokenizer/vocab.json",
        "tokenizer/merges.txt",
        "tokenizer_2/vocab.json",
        "tokenizer_2/merges.txt",
        "unet/config.json",
        "vae/config.json",
    ];
    let model = fs::read_to_string(root.join("model.ready")).ok().as_deref() == Some(REVISION)
        && metadata
            .iter()
            .all(|file| root.join("model").join(file).is_file())
        && WEIGHTS.iter().all(|(file, size)| {
            fs::metadata(root.join("model").join(file))
                .is_ok_and(|m| m.is_file() && m.len() == *size)
        });
    Availability { runtime, model }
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

struct OwnedChild {
    child: Child,
    #[cfg(windows)]
    tree: std::os::windows::io::OwnedHandle,
}
impl OwnedChild {
    fn new(mut child: Child) -> Result<Self, String> {
        #[cfg(windows)]
        {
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
                return Err("Cannot create a process job for SDXL".into());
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
            let assigned = configured
                && unsafe { AssignProcessToJobObject(raw, child.as_raw_handle() as _) } != 0;
            if !assigned {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Cannot contain the SDXL process tree".into());
            }
            Ok(Self { child, tree })
        }
        #[cfg(not(windows))]
        {
            Ok(Self { child })
        }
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
impl Drop for Job {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Install {
    Python,
    Runtime,
    Model,
}

#[derive(Default)]
pub struct InstallProgress {
    pub stage: Mutex<String>,
    pub downloaded: std::sync::atomic::AtomicU64,
    pub total: std::sync::atomic::AtomicU64,
}
impl InstallProgress {
    fn record(&self, line: &str) {
        let line = line.trim();
        if let Some(stage) = line.strip_prefix("KUTILITIES_STAGE:") {
            if [
                "runtime",
                "bootstrap",
                "torch",
                "dependencies",
                "checking",
                "model_download",
                "model_verify",
            ]
            .contains(&stage)
            {
                if let Ok(mut current) = self.stage.lock() {
                    *current = stage.into();
                }
                self.downloaded.store(0, Ordering::Release);
                self.total.store(0, Ordering::Release);
            }
        } else if line.starts_with("Installing collected packages")
            || line.starts_with("Downloading ")
            || line.starts_with("Resuming download ")
            || line.starts_with("Successfully installed")
        {
            self.downloaded.store(0, Ordering::Release);
            self.total.store(0, Ordering::Release);
        } else {
            let words: Vec<_> = line.split_whitespace().collect();
            if let ["Progress", current, "of", total] = words.as_slice() {
                if let (Ok(current), Ok(total)) = (current.parse::<u64>(), total.parse::<u64>()) {
                    self.downloaded.store(
                        if total > 0 {
                            current.min(total)
                        } else {
                            current
                        },
                        Ordering::Release,
                    );
                    self.total.store(total, Ordering::Release);
                }
            }
        }
    }
}

/// Model progress is based only on known pinned weights and their active partial files.
pub fn model_progress(root: &Path) -> (u64, u64) {
    let model = root.join("model");
    let downloaded = WEIGHTS
        .iter()
        .map(|(name, total)| {
            let complete = fs::metadata(model.join(name)).map(|m| m.len()).unwrap_or(0);
            if complete == *total {
                return *total;
            }
            let parent = Path::new(name).parent().unwrap_or(Path::new(""));
            let partial_dir = model.join(".cache/huggingface/download").join(parent);
            let partial = fs::read_dir(partial_dir)
                .ok()
                .into_iter()
                .flatten()
                .filter_map(Result::ok)
                .filter(|e| e.path().extension().is_some_and(|ext| ext == "incomplete"))
                .filter_map(|e| e.metadata().ok().map(|m| m.len()))
                .max()
                .unwrap_or(0);
            complete.max(partial).min(*total)
        })
        .sum();
    (downloaded, WEIGHTS.iter().map(|(_, size)| size).sum())
}

fn compatible_python(path: &Path, job: &Job) -> bool {
    if !path.is_file()
        || path
            .to_string_lossy()
            .to_ascii_lowercase()
            .contains("windowsapps")
        || job.cancelled()
    {
        return false;
    }
    let Ok(mut child) = kutilities_core::command(path)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) | Err(_) => return false,
            Ok(None) if job.cancelled() || std::time::Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
    let Ok(output) = child.wait_with_output() else {
        return false;
    };
    let version = String::from_utf8_lossy(&output.stdout);
    let mut parts = version
        .trim()
        .strip_prefix("Python ")
        .unwrap_or("")
        .split('.');
    parts.next() == Some("3")
        && parts
            .next()
            .and_then(|minor| minor.parse::<u32>().ok())
            .is_some_and(|minor| (10..=14).contains(&minor))
}
fn find_python(job: &Job) -> Result<std::path::PathBuf, String> {
    if let Some(path) = std::env::var_os("KUTILITIES_SDXL_PYTHON").map(std::path::PathBuf::from) {
        if compatible_python(&path, job) {
            return Ok(path);
        }
        return Err("KUTILITIES_SDXL_PYTHON must point to Python 3.10–3.14".into());
    }
    let mut candidates: Vec<_> = std::env::var_os("PATH")
        .into_iter()
        .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .map(|p| p.join("python.exe"))
        .collect();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let base = std::path::PathBuf::from(local).join("Programs/Python");
        candidates.extend(
            [
                "Python314",
                "Python313",
                "Python312",
                "Python311",
                "Python310",
            ]
            .into_iter()
            .map(|version| base.join(version).join("python.exe")),
        );
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        let base = std::path::PathBuf::from(program_files);
        candidates.extend(
            [
                "Python314",
                "Python313",
                "Python312",
                "Python311",
                "Python310",
            ]
            .into_iter()
            .map(|version| base.join(version).join("python.exe")),
        );
    }
    candidates
        .into_iter()
        .find(|p| compatible_python(p, job))
        .ok_or_else(|| {
            "Python 3.10–3.14 was not found. Install Python before setting up the SDXL runtime."
                .into()
        })
}

/// Probe supported Python installations without downloading or changing files.
pub fn python_available() -> bool {
    find_python(&Job::default()).is_ok()
}

fn follow_output(
    mut stream: impl Read,
    progress: &InstallProgress,
    keep_tail: bool,
) -> Result<Vec<u8>, String> {
    let mut tail = Vec::new();
    let mut pending = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let count = stream.read(&mut buf).map_err(|e| e.to_string())?;
        if count == 0 {
            break;
        }
        if keep_tail {
            tail.extend_from_slice(&buf[..count]);
            if tail.len() > 8192 {
                tail.drain(..tail.len() - 8192);
            }
        }
        for &byte in &buf[..count] {
            if byte == b'\n' || byte == b'\r' {
                progress.record(&String::from_utf8_lossy(&pending));
                pending.clear();
            } else if pending.len() < 4096 {
                pending.push(byte);
            }
        }
    }
    if !pending.is_empty() {
        progress.record(&String::from_utf8_lossy(&pending));
    }
    Ok(tail)
}

/// Set up an isolated runtime or download and verify the pinned SDXL model.
/// This performs network access only after an explicit user action.
pub fn install(
    root: &Path,
    operation: Install,
    job: Arc<Job>,
    progress: Arc<InstallProgress>,
) -> Result<(), String> {
    if job.cancelled() {
        return Err("SDXL setup cancelled".into());
    }
    let executable = match operation {
        Install::Python => {
            if find_python(&job).is_ok() {
                return Err("A compatible Python is already installed".into());
            }
            if job.cancelled() {
                return Err("SDXL setup cancelled".into());
            }
            kutilities_core::find_executable("winget.exe", &[])
                .ok_or("Windows Package Manager (winget) was not found")?
        }
        Install::Runtime => find_python(&job)?,
        Install::Model => {
            let ready = availability(root);
            if !ready.runtime {
                return Err("Install the SDXL runtime first".into());
            }
            if ready.model {
                return Err("SDXL model is already installed".into());
            }
            root.join("runtime/Scripts/python.exe")
        }
    };
    if operation != Install::Python && root.as_os_str().is_empty() {
        return Err("Choose an SDXL folder".into());
    }
    if operation != Install::Python {
        fs::create_dir_all(root).map_err(|e| format!("Cannot create SDXL folder: {e}"))?;
    }
    let mut guard = job.child.lock().map_err(|_| "SDXL job unavailable")?;
    if job.cancelled() {
        return Err("SDXL setup cancelled".into());
    }
    if guard.is_some() {
        return Err("SDXL is already running".into());
    }
    let mut command = kutilities_core::command(&executable);
    match operation {
        Install::Python => {
            command.args([
                "install",
                "--id",
                "Python.Python.3.13",
                "--source",
                "winget",
                "--exact",
                "--silent",
                "--accept-source-agreements",
                "--accept-package-agreements",
                "--disable-interactivity",
            ]);
            if let Ok(mut stage) = progress.stage.lock() {
                *stage = "Installing Python via Windows Package Manager".into();
            }
        }
        Install::Runtime | Install::Model => {
            let op = if operation == Install::Runtime {
                "setup"
            } else {
                "download"
            };
            command
                .args(["-u", "-c", SETUP_WORKER, op])
                .arg(root)
                .arg("cuda")
                .env("HF_HUB_DISABLE_PROGRESS_BARS", "1");
        }
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot start SDXL setup: {e}"))?;
    let out = child.stdout.take().ok_or("Cannot open SDXL setup output")?;
    let err = child.stderr.take().ok_or("Cannot open SDXL setup errors")?;
    *guard = Some(OwnedChild::new(child)?);
    drop(guard);
    let out_progress = Arc::clone(&progress);
    let err_progress = Arc::clone(&progress);
    let output = std::thread::spawn(move || follow_output(out, &out_progress, true));
    let errors = std::thread::spawn(move || follow_output(err, &err_progress, true));
    let exit = loop {
        let mut guard = job.child.lock().map_err(|_| "SDXL job unavailable")?;
        let child = guard.as_mut().ok_or("SDXL setup process unavailable")?;
        match child.child.try_wait() {
            Ok(Some(status)) => {
                *guard = None;
                break status;
            }
            Ok(None) => {}
            Err(error) => {
                child.terminate();
                let _ = child.child.wait();
                *guard = None;
                return Err(format!("SDXL setup failed: {error}"));
            }
        }
        drop(guard);
        std::thread::sleep(Duration::from_millis(100));
    };
    let output = output
        .join()
        .map_err(|_| "Cannot read SDXL setup output")??;
    let errors = errors
        .join()
        .map_err(|_| "Cannot read SDXL setup errors")??;
    if job.cancelled() {
        return Err("SDXL setup cancelled".into());
    }
    if !exit.success() {
        let detail = String::from_utf8_lossy(if errors.is_empty() { &output } else { &errors });
        return Err(if detail.trim().is_empty() {
            format!("SDXL setup exited: {exit}")
        } else {
            format!("SDXL setup failed: {}", detail.trim())
        });
    }
    let ready = availability(root);
    if match operation {
        Install::Python => find_python(&job).is_err(),
        Install::Runtime => !ready.runtime,
        Install::Model => !ready.model,
    } {
        return Err("SDXL setup ended without verified ready files".into());
    }
    Ok(())
}

fn error_tail(mut source: impl Read) -> Result<Vec<u8>, std::io::Error> {
    let mut tail = Vec::new();
    let mut buffer = [0; 4096];
    loop {
        let n = source.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        tail.extend_from_slice(&buffer[..n]);
        if tail.len() > 8192 {
            tail.drain(..tail.len() - 8192);
        }
    }
    Ok(tail)
}

/// Process image and mask in an owned subprocess. Call `Job::stop` to cancel.
/// The caller validates decoded image dimensions before using the result.
pub fn inpaint(
    root: &Path,
    image: &[u8],
    mask: &[u8],
    job: Arc<Job>,
) -> Result<Option<Vec<u8>>, String> {
    if job.cancelled() {
        return Ok(None);
    }
    if image.is_empty() || image.len() > MAX_BYTES || mask.is_empty() || mask.len() > MAX_BYTES {
        return Err("Image or mask is empty or exceeds 24 MB".into());
    }
    let ready = availability(root);
    if !ready.runtime || !ready.model {
        return Err("SDXL runtime or model not ready; choose its installed folder".into());
    }
    let mut child_guard = job.child.lock().map_err(|_| "SDXL job unavailable")?;
    if job.cancelled() {
        return Ok(None);
    }
    if child_guard.is_some() {
        return Err("SDXL is already running".into());
    }
    let mut child = kutilities_core::command(&root.join("runtime/Scripts/python.exe"))
        .args(["-u", "-c", WORKER])
        .arg(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot start SDXL: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("Cannot open SDXL input")?;
    let stdout = child.stdout.take().ok_or("Cannot open SDXL output")?;
    let stderr = child.stderr.take().ok_or("Cannot open SDXL error stream")?;
    *child_guard = Some(OwnedChild::new(child)?);
    drop(child_guard);
    let output = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let errors = std::thread::spawn(move || error_tail(stderr));
    let written = (|| -> std::io::Result<()> {
        stdin.write_all(&(image.len() as u32).to_le_bytes())?;
        stdin.write_all(&(mask.len() as u32).to_le_bytes())?;
        stdin.write_all(image)?;
        stdin.write_all(mask)
    })();
    drop(stdin);
    if written.is_err() {
        if let Ok(mut guard) = job.child.lock() {
            if let Some(child) = guard.as_mut() {
                child.terminate();
            }
        }
    }
    let exit = loop {
        let mut guard = job.child.lock().map_err(|_| "SDXL job unavailable")?;
        let child = guard.as_mut().ok_or("SDXL worker unavailable")?;
        match child.child.try_wait() {
            Ok(Some(status)) => {
                *guard = None;
                break status;
            }
            Ok(None) => {}
            Err(e) => {
                child.terminate();
                let _ = child.child.wait();
                *guard = None;
                return Err(format!("SDXL worker failed: {e}"));
            }
        }
        drop(guard);
        std::thread::sleep(Duration::from_millis(100));
    };
    let output = output
        .join()
        .map_err(|_| "Cannot read SDXL output")?
        .map_err(|e| e.to_string())?;
    let errors = errors
        .join()
        .map_err(|_| "Cannot read SDXL errors")?
        .map_err(|e| e.to_string())?;
    if job.cancelled() {
        return Ok(None);
    }
    if !exit.success() {
        let detail = String::from_utf8_lossy(&errors);
        return Err(if detail.trim().is_empty() {
            format!("SDXL exited: {exit}")
        } else {
            format!("SDXL failed: {}", detail.trim())
        });
    }
    written.map_err(|e| format!("Cannot send SDXL image: {e}"))?;
    if output.is_empty() || output.len() > MAX_BYTES {
        return Err("SDXL output is empty or exceeds 24 MB".into());
    }
    Ok(Some(output))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_runtime_and_cancelled_job_never_launch_worker() {
        let path = std::env::temp_dir().join("kutilities-nonexistent-sdxl-test");
        assert_eq!(
            availability(&path),
            Availability {
                runtime: false,
                model: false
            }
        );
        let job = Arc::new(Job::default());
        assert!(inpaint(&path, &[1], &[2], Arc::clone(&job)).is_err());
        job.stop();
        assert!(inpaint(&path, &[1], &[2], job).unwrap().is_none());
    }
    #[test]
    fn error_tail_is_bounded() {
        let data = vec![b'x'; 100_000];
        assert_eq!(error_tail(data.as_slice()).unwrap().len(), 8192);
    }
    #[test]
    fn progress_tracks_stages_and_bounds_reported_bytes() {
        let progress = InstallProgress::default();
        progress.record("KUTILITIES_STAGE:torch");
        progress.record("Progress 150 of 100");
        assert_eq!(progress.downloaded.load(Ordering::Acquire), 100);
        assert_eq!(progress.total.load(Ordering::Acquire), 100);
        progress.record("Installing collected packages: torch");
        assert_eq!(progress.total.load(Ordering::Acquire), 0);
        progress.record("KUTILITIES_STAGE:model_verify");
        assert_eq!(&*progress.stage.lock().unwrap(), "model_verify");
    }
    #[test]
    fn cancelled_install_does_not_create_directory_or_start_worker() {
        let path =
            std::env::temp_dir().join(format!("kutilities-cancelled-sdxl-{}", std::process::id()));
        assert!(!path.exists());
        let job = Arc::new(Job::default());
        job.stop();
        assert!(
            install(
                &path,
                Install::Model,
                job,
                Arc::new(InstallProgress::default())
            )
            .is_err()
        );
        assert!(!path.exists());
    }
    #[cfg(windows)]
    #[test]
    fn owned_process_tree_is_stopped_without_showing_a_window() {
        let child = kutilities_core::command(std::path::Path::new("powershell.exe"))
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Start-Sleep -Seconds 30",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut child = OwnedChild::new(child).unwrap();
        child.terminate();
        let exit = child.child.wait().unwrap();
        assert!(!exit.success());
    }
}
