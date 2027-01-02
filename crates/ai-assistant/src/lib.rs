use std::{io::Write, path::PathBuf, process::Stdio};
fn exe() -> Result<PathBuf, String> {
    let mut extras = Vec::new();
    if let Some(p) = std::env::var_os("LOCALAPPDATA") {
        extras.push(PathBuf::from(p).join(r"Programs\Ollama\ollama.exe"));
    }
    kutilities_core::find_executable("ollama.exe", &extras)
        .ok_or("Ollama not found; install it and a local model".into())
}
pub fn installed() -> bool {
    exe().is_ok()
}
fn local_command() -> Result<std::process::Command, String> {
    let mut cmd = kutilities_core::command(&exe()?);
    cmd.env("OLLAMA_HOST", "127.0.0.1:11434")
        .env("OLLAMA_NO_CLOUD", "1")
        .env("OLLAMA_NOPRUNE", "1");
    Ok(cmd)
}
pub fn models() -> Result<Vec<String>, String> {
    let out = local_command()?
        .arg("list")
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(kutilities_core::output_error(&out));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .skip(1)
        .filter_map(|line| line.split_whitespace().next().map(str::to_owned))
        .filter(|name| !name.to_ascii_lowercase().contains("cloud"))
        .collect())
}
pub fn ask(model: &str, prompt: &str) -> Result<String, String> {
    if prompt.trim().is_empty() || prompt.len() > 20_000 {
        return Err("Prompt is empty or too long".into());
    }
    if !models()?.iter().any(|item| item == model) {
        return Err("Model is not installed locally; select an installed model".into());
    }
    let mut child = local_command()?
        .args(["run", model])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    child
        .stdin
        .take()
        .ok_or("Unable to write prompt")?
        .write_all(prompt.as_bytes())
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(kutilities_core::output_error(&out));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

#[derive(serde::Serialize)]
pub struct ServerStatus {
    pub online: bool,
    pub managed: bool,
}
/// A job owns the server and any subprocesses it creates, so closing the page
/// cannot leave an application-started model runner behind on Windows.
#[cfg(windows)]
struct ServerJob {
    _handle: std::os::windows::io::OwnedHandle,
}
#[cfg(windows)]
impl ServerJob {
    fn attach(child: &std::process::Child) -> Result<Self, String> {
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        use windows_sys::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
            SetInformationJobObject,
        };
        let raw = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if raw.is_null() {
            return Err(format!(
                "สร้างกลุ่มบริการ AI ไม่สำเร็จ: {}",
                std::io::Error::last_os_error()
            ));
        }
        let job = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if unsafe {
            SetInformationJobObject(
                raw,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                std::mem::size_of_val(&info) as u32,
            )
        } == 0
        {
            return Err(format!(
                "ตั้งค่ากลุ่มบริการ AI ไม่สำเร็จ: {}",
                std::io::Error::last_os_error()
            ));
        }
        if unsafe { AssignProcessToJobObject(raw, child.as_raw_handle() as _) } == 0 {
            return Err(format!(
                "ผูกบริการ AI กับโปรแกรมไม่สำเร็จ: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(Self { _handle: job })
    }
}
struct ManagedServer {
    child: std::process::Child,
    #[cfg(windows)]
    _job: ServerJob,
}
impl ManagedServer {
    fn new(mut child: std::process::Child) -> Result<Self, String> {
        #[cfg(windows)]
        let job = match ServerJob::attach(&child) {
            Ok(job) => job,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        Ok(Self {
            child,
            #[cfg(windows)]
            _job: job,
        })
    }
}
impl std::ops::Deref for ManagedServer {
    type Target = std::process::Child;
    fn deref(&self) -> &Self::Target {
        &self.child
    }
}
impl std::ops::DerefMut for ManagedServer {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.child
    }
}
#[derive(Default)]
pub struct LocalServer {
    child: std::sync::Mutex<Option<ManagedServer>>,
}
fn online() -> bool {
    std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], 11434)),
        std::time::Duration::from_millis(350),
    )
    .is_ok()
}
impl LocalServer {
    pub fn managed(&self) -> bool {
        let mut child = self.child.lock().unwrap_or_else(|e| e.into_inner());
        if child
            .as_mut()
            .is_some_and(|p| matches!(p.try_wait(), Ok(Some(_))))
        {
            child.take();
        }
        child.is_some()
    }
    pub fn status(&self) -> ServerStatus {
        let mut child = self.child.lock().unwrap_or_else(|e| e.into_inner());
        if child
            .as_mut()
            .is_some_and(|p| matches!(p.try_wait(), Ok(Some(_))))
        {
            child.take();
        }
        ServerStatus {
            online: online(),
            managed: child.is_some(),
        }
    }
    pub fn start(&self) -> Result<(), String> {
        let mut slot = self.child.lock().map_err(|e| e.to_string())?;
        if online() {
            return Ok(());
        }
        if let Some(old) = slot.as_mut() {
            if matches!(old.try_wait(), Ok(None)) {
                return Err("Ollama is starting; try again".into());
            }
            slot.take();
        }
        let child = local_command()?
            .arg("serve")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut child = ManagedServer::new(child)?;
        let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while std::time::Instant::now() < until {
            if online() {
                *slot = Some(child);
                return Ok(());
            }
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                return Err(format!("Ollama server stopped: {status}"));
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        let _ = child.kill();
        let _ = child.wait();
        Err("Ollama server did not start within 15 seconds".into())
    }
    /// Stop only a server started by this application; externally managed services are untouched.
    pub fn stop_if_managed(&self) -> Result<(), String> {
        let mut slot = self.child.lock().map_err(|e| e.to_string())?;
        if let Some(mut child) = slot.take() {
            if child.try_wait().map_err(|e| e.to_string())?.is_none() {
                child.kill().map_err(|e| e.to_string())?;
            }
            let _ = child.wait();
        }
        Ok(())
    }
    pub fn stop(&self) -> Result<(), String> {
        let mut slot = self.child.lock().map_err(|e| e.to_string())?;
        if let Some(mut child) = slot.take() {
            child.kill().map_err(|e| e.to_string())?;
            let _ = child.wait();
            Ok(())
        } else {
            Err("Ollama was started outside KUtilities and will not be stopped here".into())
        }
    }
}
impl Drop for LocalServer {
    fn drop(&mut self) {
        if let Ok(slot) = self.child.get_mut() {
            if let Some(mut child) = slot.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}
#[cfg(all(test, windows))]
mod lifecycle_tests {
    use super::*;
    #[test]
    fn closing_managed_server_stops_its_descendant() {
        if std::env::var_os("KUTILITIES_TEST_PROCESS_TREE").is_none() {
            return;
        }
        use std::io::BufRead;
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        use windows_sys::Win32::{
            Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT},
            System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
        };
        let script = r#"$ErrorActionPreference='Stop'; $p=Start-Process -FilePath powershell.exe -ArgumentList '-NoProfile','-Command','Start-Sleep -Seconds 30' -PassThru -WindowStyle Hidden; [Console]::Out.WriteLine($p.Id); [Console]::Out.Flush(); Start-Sleep -Seconds 30"#;
        let child = kutilities_core::command(std::path::Path::new("powershell.exe"))
            .args(["-NoProfile", "-Command", script])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut managed = ManagedServer::new(child).unwrap();
        let mut line = String::new();
        std::io::BufReader::new(managed.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let pid: u32 = line.trim().parse().expect("child process did not start");
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
        assert!(!handle.is_null());
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        assert_eq!(
            unsafe { WaitForSingleObject(handle.as_raw_handle() as _, 0) },
            WAIT_TIMEOUT
        );
        let server = LocalServer::default();
        *server.child.lock().unwrap() = Some(managed);
        server.stop_if_managed().unwrap();
        assert_eq!(
            unsafe { WaitForSingleObject(handle.as_raw_handle() as _, 5000) },
            WAIT_OBJECT_0
        );
    }
    #[test]
    fn stops_only_its_managed_process_and_accepts_no_process() {
        let server = LocalServer::default();
        server.stop_if_managed().unwrap();
        let child = kutilities_core::command(std::path::Path::new("powershell.exe"))
            .args(["-NoProfile", "-Command", "Start-Sleep -Seconds 30"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        *server.child.lock().unwrap() = Some(ManagedServer::new(child).unwrap());
        server.stop_if_managed().unwrap();
        assert!(server.child.lock().unwrap().is_none());
        server.stop_if_managed().unwrap();
    }
}

pub mod catalog;
mod async_http;
pub mod local_chat;
/// Shared HTTPS providers, model catalog and OS credential storage.
pub mod cloud;
pub mod credentials;

pub mod ocr_translation;
