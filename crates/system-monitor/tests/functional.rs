#[test]
fn process_only_snapshot_keeps_process_metrics_and_omits_device_collection() {
    let sample = kutilities_system_monitor::process_only_snapshot();
    assert!(sample.total_memory > 0);
    assert!(
        sample
            .processes
            .iter()
            .any(|process| process.pid == std::process::id())
    );
    assert!(sample.disks.is_empty() && sample.networks.is_empty() && sample.gpus.is_empty());
}

#[test]
fn reads_system_and_nvidia_gpu_when_configured() {
    if std::env::var_os("KUTILITIES_TEST_NVIDIA").is_some() {
        let s = kutilities_system_monitor::snapshot();
        assert!(s.total_memory > 0);
        assert!(!s.gpus.is_empty());
        assert!(s.gpus[0].total_mb > 0);
    }
}
#[test]
fn snapshot_includes_current_process_and_exact_identity_when_accessible() {
    let snapshot = kutilities_system_monitor::snapshot();
    assert!(snapshot.total_memory > 0);
    let process = snapshot
        .processes
        .iter()
        .find(|p| p.pid == std::process::id())
        .expect("current process missing");
    assert!(process.started_at > 0);
    #[cfg(windows)]
    {
        assert!(
            process
                .io_bytes_per_second
                .is_some_and(|v| v.is_finite() && v >= 0.0)
        );
    }
    #[cfg(windows)]
    {
        assert!(process.cpu_time_ms.is_some());
        assert!(process.threads.unwrap_or(0) > 0);
        if unsafe { windows_sys::Win32::System::Threading::GetActiveProcessorGroupCount() } == 1 {
            assert!(process.affinity.is_some());
        }
    }
    #[cfg(windows)]
    {
        let token = process.creation_time.as_deref().unwrap_or_default();
        assert!(token.parse::<u64>().is_ok());
        let path = kutilities_system_monitor::boost::executable_path(process.pid, token).unwrap();
        assert!(path.is_file());
        assert!(kutilities_system_monitor::boost::executable_path(process.pid, "1").is_err());
    }
}

#[test]
fn performance_snapshot_reports_bounded_live_metrics() {
    let sample = kutilities_system_monitor::performance_snapshot();
    assert!(!sample.cpu_cores.is_empty());
    assert!(sample.cpu_percent.is_finite() && (0.0..=100.0).contains(&sample.cpu_percent));
    assert!(
        sample
            .cpu_cores
            .iter()
            .all(|v| v.is_finite() && (0.0..=100.0).contains(v))
    );
    assert!(sample.total_memory > 0 && sample.used_memory <= sample.total_memory);
    assert!(sample.available_memory <= sample.total_memory);
    assert!(sample.disks.iter().all(|d| d.available <= d.total));
    assert!(
        sample
            .networks
            .iter()
            .all(|n| n.received_per_second.is_finite()
                && n.sent_per_second.is_finite()
                && n.received_per_second >= 0.0
                && n.sent_per_second >= 0.0)
    );
}

#[test]
fn nvidia_performance_details_when_configured() {
    if std::env::var_os("KUTILITIES_TEST_NVIDIA").is_none() {
        return;
    }
    let sample = kutilities_system_monitor::performance_snapshot();
    let gpu = sample.gpus.first().expect("NVIDIA GPU missing");
    eprintln!(
        "GPU: {} temp={:?} driver={:?} encode={:?} decode={:?} 3d={:?} copy={:?}",
        gpu.name,
        gpu.temperature_c,
        gpu.driver_version,
        gpu.encoder_percent,
        gpu.decoder_percent,
        gpu.engine_3d,
        gpu.engine_copy
    );
    eprintln!(
        "shared={:?} / {:?}",
        gpu.shared_used_bytes, gpu.shared_total_bytes
    );
    assert!(gpu.total_mb > 0);
    assert!(gpu.driver_version.is_some());
    for value in [gpu.encoder_percent, gpu.decoder_percent]
        .into_iter()
        .flatten()
    {
        assert!((0.0..=100.0).contains(&value));
    }
    for value in [gpu.engine_3d, gpu.engine_copy].into_iter().flatten() {
        assert!((0.0..=100.0).contains(&value));
    }
}

#[test]
fn physical_disk_counters_when_configured() {
    if std::env::var_os("KUTILITIES_TEST_DISK").is_none() {
        return;
    }
    let sample = kutilities_system_monitor::performance_snapshot();
    eprintln!("physical disks: {:?}", sample.physical_disks);
    assert!(!sample.physical_disks.is_empty());
    assert!(
        sample
            .physical_disks
            .iter()
            .any(|d| d.active_percent.is_some()
                && d.read_bytes_per_second.is_some()
                && d.write_bytes_per_second.is_some())
    );
    for d in sample.physical_disks {
        if let Some(active) = d.active_percent {
            assert!((0.0..=100.0).contains(&active));
        }
    }
}
