pub mod boost;
pub mod process_icon;
mod disk_performance;
mod gpu_engines;
use serde::Serialize;
use sysinfo::{Disks, Networks, System, Users};
#[derive(Serialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub memory: u64,
    pub cpu_percent: f32,
    pub io_bytes_per_second: Option<f64>,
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
    pub encoder_percent: Option<f32>,
    pub decoder_percent: Option<f32>,
    pub temperature_c: Option<f32>,
    pub driver_version: Option<String>,
    pub pci_bus_id: Option<String>,
    pub engine_3d: Option<f64>,
    pub engine_copy: Option<f64>,
    pub shared_used_bytes: Option<u64>,
    pub shared_total_bytes: Option<u64>,
}
fn optional_gpu_string(s: &str) -> Option<String> {
    if s.is_empty() || s == "[N/A]" || s == "N/A" {
        None
    } else {
        Some(s.to_string())
    }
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
            "--query-gpu=name,utilization.gpu,memory.used,memory.total,utilization.encoder,utilization.decoder,temperature.gpu,driver_version,pci.bus_id",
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
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Vec::new();
            }
            Ok(None) if std::time::Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Vec::new();
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    }
    let output = match child.wait_with_output() {
        Ok(value) => value,
        Err(_) => return Vec::new(),
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let parts: Vec<_> = line.split(',').map(str::trim).collect();
            if parts.len() != 9 {
                return None;
            }
            Some(GpuInfo {
                name: parts[0].into(),
                percent: parts[1].parse().ok()?,
                used_mb: parts[2].parse().ok()?,
                total_mb: parts[3].parse().ok()?,
                encoder_percent: parts[4].parse().ok(),
                decoder_percent: parts[5].parse().ok(),
                temperature_c: parts[6].parse().ok(),
                driver_version: optional_gpu_string(parts[7]),
                pci_bus_id: optional_gpu_string(parts[8]),
                engine_3d: None,
                engine_copy: None,
                shared_used_bytes: None,
                shared_total_bytes: None,
            })
        })
        .collect()
}
#[cfg(windows)]
fn thread_counts() -> std::collections::HashMap<u32, u32> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
    };
    let mut result = std::collections::HashMap::new();
    let handle = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if handle == INVALID_HANDLE_VALUE {
        return result;
    }
    let mut entry = PROCESSENTRY32W::default();
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut ok = unsafe { Process32FirstW(handle, &mut entry) };
    while ok != 0 {
        result.insert(entry.th32ProcessID, entry.cntThreads);
        ok = unsafe { Process32NextW(handle, &mut entry) };
    }
    unsafe { CloseHandle(handle) };
    result
}
#[cfg(not(windows))]
fn thread_counts() -> std::collections::HashMap<u32, u32> {
    std::collections::HashMap::new()
}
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
    snapshot_impl(true, true)
}
pub fn process_snapshot() -> Snapshot {
    snapshot_impl(false, true)
}
/// Process table metrics without unrelated disk, network or GPU enumeration.
pub fn process_only_snapshot() -> Snapshot {
    snapshot_impl(false, false)
}
fn snapshot_impl(include_devices: bool, include_volumes_and_network: bool) -> Snapshot {
    let mut system = System::new_all();
    let mut networks = include_volumes_and_network.then(Networks::new_with_refreshed_list);
    let initial: std::collections::HashMap<_, _> = system
        .processes()
        .iter()
        .map(|(pid, p)| (*pid, p.start_time()))
        .collect();
    let started = std::time::Instant::now();
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    system.refresh_cpu_all();
    system.refresh_memory();
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    if let Some(networks) = networks.as_mut() {
        networks.refresh(true)
    }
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
                io_bytes_per_second: if info.io_available
                    && initial.get(pid) == Some(&process.start_time())
                {
                    let io = process.disk_usage();
                    Some(io.read_bytes.saturating_add(io.written_bytes) as f64 / elapsed)
                } else {
                    None
                },
                started_at: process.start_time(),
                creation_time: info.creation_time,
                priority: info.priority,
                user: process
                    .user_id()
                    .and_then(|id| users.get_user_by_id(id))
                    .map(|user| user.name().to_owned()),
                path: process
                    .exe()
                    .map(|path| path.to_string_lossy().into_owned()),
                threads: counts.get(&pid.as_u32()).copied(),
                cpu_time_ms: info.cpu_time_ms,
                affinity: info.affinity,
                status: format!("{:?}", process.status()),
                run_time: process.run_time(),
            }
        })
        .collect();
    processes.sort_by(|a, b| b.memory.cmp(&a.memory));
    let disks = if include_volumes_and_network {
        Disks::new_with_refreshed_list()
            .iter()
            .map(|disk| DiskInfo {
                name: disk.name().to_string_lossy().into_owned(),
                mount: disk.mount_point().display().to_string(),
                total: disk.total_space(),
                available: disk.available_space(),
            })
            .collect()
    } else {
        Vec::new()
    };
    let networks = networks
        .as_ref()
        .into_iter()
        .flat_map(|networks| networks.iter())
        .map(|(name, data)| NetworkInfo {
            name: name.clone(),
            received_per_second: data.received() as f64 / elapsed,
            sent_per_second: data.transmitted() as f64 / elapsed,
        })
        .collect();
    Snapshot {
        cpu_percent: system.global_cpu_usage(),
        cpu_cores: system.cpus().iter().map(|cpu| cpu.cpu_usage()).collect(),
        used_memory: system.used_memory(),
        total_memory: system.total_memory(),
        processes,
        disks,
        networks,
        gpus: if include_devices {
            nvidia_gpus()
        } else {
            Vec::new()
        },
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

/// Lightweight live metrics for the performance dashboard; no process enumeration.
#[derive(Serialize)]
pub struct PerformanceSnapshot {
    pub cpu_percent: f32,
    pub cpu_cores: Vec<f32>,
    pub cpu_name: String,
    pub cpu_speed_mhz: u64,
    pub uptime_seconds: u64,
    pub used_memory: u64,
    pub total_memory: u64,
    pub available_memory: u64,
    pub disks: Vec<DiskInfo>,
    pub physical_disks: Vec<disk_performance::DiskPerformance>,
    pub networks: Vec<NetworkInfo>,
    pub gpus: Vec<GpuInfo>,
}
pub fn performance_snapshot() -> PerformanceSnapshot {
    let mut system = System::new();
    let engine_query = gpu_engines::EngineQuery::start();
    let disk_query = disk_performance::Query::start();
    system.refresh_cpu_all();
    let mut networks = Networks::new_with_refreshed_list();
    let started = std::time::Instant::now();
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    system.refresh_cpu_all();
    system.refresh_memory();
    networks.refresh(true);
    let elapsed = started.elapsed().as_secs_f64().max(0.001);
    let mut gpus = nvidia_gpus();
    if gpus.len() == 1 {
        if let Some((three_d, copy, shared)) = engine_query.and_then(|q| q.read()) {
            gpus[0].engine_3d = three_d;
            gpus[0].engine_copy = copy;
            gpus[0].shared_used_bytes = shared;
        }
        gpus[0].shared_total_bytes = gpu_engines::shared_memory_total();
    }
    PerformanceSnapshot {
        cpu_percent: system.global_cpu_usage(),
        cpu_cores: system.cpus().iter().map(|cpu| cpu.cpu_usage()).collect(),
        cpu_name: system
            .cpus()
            .first()
            .map(|cpu| cpu.brand().to_string())
            .unwrap_or_default(),
        cpu_speed_mhz: system
            .cpus()
            .first()
            .map(|cpu| cpu.frequency())
            .unwrap_or(0),
        uptime_seconds: System::uptime(),
        used_memory: system.used_memory(),
        total_memory: system.total_memory(),
        available_memory: system.available_memory(),
        disks: mounted_disks(),
        physical_disks: disk_query.map(|q| q.read()).unwrap_or_default(),
        networks: networks
            .iter()
            .map(|(name, data)| NetworkInfo {
                name: name.clone(),
                received_per_second: data.received() as f64 / elapsed,
                sent_per_second: data.transmitted() as f64 / elapsed,
            })
            .collect(),
        gpus,
    }
}
pub mod memory_cleanup;

/// Narrow, explicitly requested elevation for memory-list operations.
pub mod memory_elevation;
