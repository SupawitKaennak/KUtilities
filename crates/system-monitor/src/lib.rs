pub mod boost;
use serde::Serialize;
use sysinfo::{Disks, Networks, System, Users};
#[derive(Serialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub memory: u64,
    pub cpu_percent: f32,
    pub started_at: u64,
    pub creation_time: Option<String>,
    pub priority: Option<String>,
    pub user: Option<String>,
    pub path: Option<String>,
    pub threads: Option<u32>,
    pub cpu_time_ms: Option<u64>,
    pub affinity: Option<String>,
    pub status: String,
    pub run_time: u64,
}
#[derive(Serialize)]
pub struct DiskInfo {
    pub name: String,
    pub mount: String,
    pub total: u64,
    pub available: u64,
}
#[derive(Serialize)]
pub struct NetworkInfo {
    pub name: String,
    pub received_per_second: f64,
    pub sent_per_second: f64,
}
#[derive(Serialize)]
pub struct GpuInfo {
    pub name: String,
    pub percent: f32,
    pub used_mb: u64,
    pub total_mb: u64,
}
fn nvidia_gpus() -> Vec<GpuInfo> {
    let mut command = std::process::Command::new("nvidia-smi.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = match command
        .args([
            "--query-gpu=name,utilization.gpu,memory.used,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return Vec::new(),
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1500);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return Vec::new(),
            Err(_) => { let _ = child.kill(); let _ = child.wait(); return Vec::new(); },
            Ok(None) if std::time::Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Vec::new();
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    }
    let output = match child.wait_with_output() { Ok(value) => value, Err(_) => return Vec::new() };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let parts: Vec<_> = line.split(',').map(str::trim).collect();
            if parts.len() != 4 {
                return None;
            }
            Some(GpuInfo {
                name: parts[0].into(),
                percent: parts[1].parse().ok()?,
                used_mb: parts[2].parse().ok()?,
                total_mb: parts[3].parse().ok()?,
            })
        })
        .collect()
}
#[cfg(windows)]
fn thread_counts() -> std::collections::HashMap<u32,u32> {
    use windows_sys::Win32::{Foundation::{CloseHandle,INVALID_HANDLE_VALUE},System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot,Process32FirstW,Process32NextW,PROCESSENTRY32W,TH32CS_SNAPPROCESS}};
    let mut result = std::collections::HashMap::new();
    let handle = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0) };
    if handle == INVALID_HANDLE_VALUE { return result; }
    let mut entry = PROCESSENTRY32W::default(); entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut ok = unsafe { Process32FirstW(handle,&mut entry) };
    while ok != 0 { result.insert(entry.th32ProcessID,entry.cntThreads); ok = unsafe { Process32NextW(handle,&mut entry) }; }
    unsafe { CloseHandle(handle) };
    result
}
#[cfg(not(windows))]
fn thread_counts() -> std::collections::HashMap<u32,u32> { std::collections::HashMap::new() }
#[derive(Serialize)]
pub struct Snapshot {
    pub cpu_percent: f32,
    pub cpu_cores: Vec<f32>,
    pub used_memory: u64,
    pub total_memory: u64,
    pub processes: Vec<ProcessInfo>,
    pub disks: Vec<DiskInfo>,
    pub networks: Vec<NetworkInfo>,
    pub gpus: Vec<GpuInfo>,
}
pub fn snapshot() -> Snapshot {
    let mut system = System::new_all();
    let mut networks = Networks::new_with_refreshed_list();
    let started = std::time::Instant::now();
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    system.refresh_cpu_all();
    system.refresh_memory();
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    networks.refresh(true);
    let elapsed = started.elapsed().as_secs_f64().max(0.001);
    let users = Users::new_with_refreshed_list();
    let counts = thread_counts();
    let mut processes: Vec<_> = system
        .processes()
        .iter()
        .map(|(pid, process)| {
            let info = boost::inspect_details(pid.as_u32(), process.start_time());
            ProcessInfo {
                pid: pid.as_u32(),
                name: process.name().to_string_lossy().into_owned(),
                memory: process.memory(),
                cpu_percent: process.cpu_usage(),
                started_at: process.start_time(),
                creation_time: info.creation_time,
                priority: info.priority,
                user: process.user_id().and_then(|id| users.get_user_by_id(id)).map(|user|user.name().to_owned()),
                path: process.exe().map(|path| path.to_string_lossy().into_owned()),
                threads: counts.get(&pid.as_u32()).copied(),
                cpu_time_ms: info.cpu_time_ms,
                affinity: info.affinity,
                status: format!("{:?}",process.status()),
                run_time: process.run_time(),
            }
        })
        .collect();
    processes.sort_by(|a, b| b.memory.cmp(&a.memory));
    let disks = Disks::new_with_refreshed_list()
        .iter()
        .map(|disk| DiskInfo {
            name: disk.name().to_string_lossy().into_owned(),
            mount: disk.mount_point().display().to_string(),
            total: disk.total_space(),
            available: disk.available_space(),
        })
        .collect();
    let networks = networks
        .iter()
        .map(|(name, data)| NetworkInfo {
            name: name.clone(),
            received_per_second: data.received() as f64 / elapsed,
            sent_per_second: data.transmitted() as f64 / elapsed,
        })
        .collect();
    Snapshot {
        cpu_percent: system.global_cpu_usage(),
        cpu_cores: system.cpus().iter().map(|cpu|cpu.cpu_usage()).collect(),
        used_memory: system.used_memory(),
        total_memory: system.total_memory(),
        processes,
        disks,
        networks,
        gpus: nvidia_gpus(),
    }
}

/// Enumerate mounted drives for the disk analyzer.
pub fn mounted_disks() -> Vec<DiskInfo> {
    Disks::new_with_refreshed_list()
        .iter()
        .map(|disk| DiskInfo {
            name: disk.name().to_string_lossy().into_owned(),
            mount: disk.mount_point().display().to_string(),
            total: disk.total_space(),
            available: disk.available_space(),
        })
        .collect()
}
