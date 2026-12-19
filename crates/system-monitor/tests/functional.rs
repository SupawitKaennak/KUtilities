#[test]
fn reads_system_and_nvidia_gpu_when_configured() {
    if std::env::var_os("KUTILITIES_TEST_NVIDIA").is_some() {
        let s = kutilities_system_monitor::snapshot();
        assert!(s.total_memory > 0);
        assert!(!s.gpus.is_empty());
        assert!(s.gpus[0].total_mb > 0);
    }
}
