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
