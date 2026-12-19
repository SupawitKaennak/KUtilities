use serde::Serialize;
use sysinfo::{Disks, Networks, System};
#[derive(Serialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub memory: u64,
    pub cpu_percent: f32,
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
    let output = match command
        .args([
            "--query-gpu=name,utilization.gpu,memory.used,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .output()
    {
        Ok(v) if v.status.success() => v,
        _ => return Vec::new(),
    };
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
#[derive(Serialize)]
pub struct Snapshot {
    pub cpu_percent: f32,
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
    let mut processes: Vec<_> = system
        .processes()
        .iter()
        .map(|(pid, process)| ProcessInfo {
            pid: pid.as_u32(),
            name: process.name().to_string_lossy().into_owned(),
            memory: process.memory(),
            cpu_percent: process.cpu_usage(),
        })
        .collect();
    processes.sort_by(|a, b| b.memory.cmp(&a.memory));
    processes.truncate(10);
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
