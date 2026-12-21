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
    let snapshot=kutilities_system_monitor::snapshot();
    assert!(snapshot.total_memory > 0);
    let process=snapshot.processes.iter().find(|p|p.pid==std::process::id()).expect("current process missing");
    assert!(process.started_at > 0);
    #[cfg(windows)]
    { assert!(process.cpu_time_ms.is_some()); assert!(process.threads.unwrap_or(0) > 0);
      if unsafe { windows_sys::Win32::System::Threading::GetActiveProcessorGroupCount() } == 1 { assert!(process.affinity.is_some()); }
    }
    #[cfg(windows)]
    {
        let token=process.creation_time.as_deref().unwrap_or_default();
        assert!(token.parse::<u64>().is_ok());
        let path=kutilities_system_monitor::boost::executable_path(process.pid,token).unwrap();
        assert!(path.is_file());
        assert!(kutilities_system_monitor::boost::executable_path(process.pid,"1").is_err());
    }
}
