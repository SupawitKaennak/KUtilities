use super::*;
#[test]
fn only_mounted_drive_syntax() {
    assert_eq!(drive_root("c:").unwrap(), "C:\\");
    assert!(drive_root("C:\\Windows").is_err());
    assert!(drive_root("\\\\server\\share").is_err());
}
#[cfg(windows)]
#[test]
#[ignore = "requires the Windows DirectX cleanup handler on drive C"]
fn queries_a_windows_handler_without_deleting() {
    let _apartment = Apartment::new().unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let cb: IEmptyVolumeCacheCallBack = Callback { cancel }.into();
    let spec = *SPECS.iter().find(|s| s.id == "shader").unwrap();
    let result = scan_category(spec, "C:\\", &cb);
    assert!(result.is_ok(), "Windows handler scan failed: {result:?}");
}
#[cfg(windows)]
#[test]
#[ignore = "inspects registered Windows cleanup handlers on drive C; never purges"]
fn inspect_registered_handlers_without_deleting() {
    let _apartment = Apartment::new().unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let cb: IEmptyVolumeCacheCallBack = Callback {
        cancel: cancel.clone(),
    }
    .into();
    let mut successes = 0;
    for spec in SPECS {
        let result = scan_category(*spec, "C:\\", &cb);
        match result {
            Ok((bytes, _, _)) => {
                successes += 1;
                eprintln!("{}: available, size={bytes:?}", spec.id)
            }
            Err(error) => eprintln!("{}: unavailable ({error})", spec.id),
        }
    }
    assert!(successes > 0, "No Windows cleanup handler was available");
}
#[cfg(windows)]
#[implement(IEmptyVolumeCache)]
struct FakeHandler {
    cancel: Arc<AtomicBool>,
    purge_calls: Arc<std::sync::atomic::AtomicUsize>,
    cancel_during_scan: bool,
}
#[cfg(windows)]
impl windows::Win32::UI::LegacyWindowsEnvironmentFeatures::IEmptyVolumeCache_Impl
    for FakeHandler_Impl
{
    fn Initialize(
        &self,
        _: HKEY,
        _: &PCWSTR,
        _: *mut PWSTR,
        _: *mut PWSTR,
        _: *mut EMPTY_VOLUME_CACHE_FLAGS,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn GetSpaceUsed(
        &self,
        n: *mut u64,
        _: windows_core::Ref<IEmptyVolumeCacheCallBack>,
    ) -> windows::core::Result<()> {
        unsafe { *n = 42 };
        if self.cancel_during_scan {
            self.cancel.store(true, Ordering::Release)
        }
        Ok(())
    }
    fn Purge(
        &self,
        _: u64,
        _: windows_core::Ref<IEmptyVolumeCacheCallBack>,
    ) -> windows::core::Result<()> {
        self.purge_calls.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
    fn ShowProperties(&self, _: windows::Win32::Foundation::HWND) -> windows::core::Result<()> {
        Ok(())
    }
    fn Deactivate(&self) -> windows::core::Result<EMPTY_VOLUME_CACHE_FLAGS> {
        Ok(EMPTY_VOLUME_CACHE_FLAGS(0))
    }
}
#[cfg(windows)]
#[test]
fn cancellation_between_rescan_and_purge_never_deletes() {
    let cancel = Arc::new(AtomicBool::new(false));
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let cb: IEmptyVolumeCacheCallBack = Callback {
        cancel: cancel.clone(),
    }
    .into();
    let fake: IEmptyVolumeCache = FakeHandler {
        cancel: cancel.clone(),
        purge_calls: calls.clone(),
        cancel_during_scan: true,
    }
    .into();
    assert!(purge_handler(&fake, &cb, &cancel).is_err());
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    cancel.store(false, Ordering::Release);
    let fake: IEmptyVolumeCache = FakeHandler {
        cancel: cancel.clone(),
        purge_calls: calls.clone(),
        cancel_during_scan: false,
    }
    .into();
    assert!(purge_handler(&fake, &cb, &cancel).is_ok());
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}
#[cfg(windows)]
#[test]
fn progress_callback_requests_abort_after_cancel() {
    let cancel = Arc::new(AtomicBool::new(false));
    let cb: IEmptyVolumeCacheCallBack = Callback {
        cancel: cancel.clone(),
    }
    .into();
    assert!(unsafe { cb.ScanProgress(0, 0, PCWSTR::null()) }.is_ok());
    cancel.store(true, Ordering::Release);
    assert!(unsafe { cb.ScanProgress(0, 0, PCWSTR::null()) }.is_err());
    assert!(unsafe { cb.PurgeProgress(0, 0, 0, PCWSTR::null()) }.is_err());
}
#[test]
fn rejects_unknown_or_unavailable_category_without_starting_work() {
    let manager = Manager::default();
    {
        let mut state = manager.state.lock().unwrap();
        *state = Snapshot {
            stage: "ready".into(),
            drive: "C:\\".into(),
            categories: categories(),
            ..Snapshot::default()
        };
    }
    assert!(manager.purge(vec!["not-a-handler".into()]).is_err());
    assert!(manager.purge(vec!["bin".into()]).is_err());
    assert_eq!(manager.status().unwrap().stage, "ready");
}
#[test]
fn cleanup_refreshes_all_sizes_and_retains_individual_failures() {
    let state = Arc::new(Mutex::new(Snapshot {
        stage: "cleaning".into(),
        drive: "C:\\".into(),
        categories: categories(),
        ..Snapshot::default()
    }));
    let cancel = AtomicBool::new(false);
    cleanup_and_refresh(
        &state,
        &cancel,
        vec![0, 1],
        |spec| {
            if spec.id == "update" {
                Ok(())
            } else {
                Err("access denied".into())
            }
        },
        |spec| Ok((Some(if spec.id == "update" { 7 } else { 9 }), None, None)),
    );
    let result = state.lock().unwrap();
    assert_eq!(result.stage, "finished");
    assert!(result.last_updated_ms.is_some());
    assert_eq!(result.categories[0].bytes, Some(7));
    assert_eq!(result.categories[0].state, "ready");
    assert_eq!(result.results.len(), 2);
    assert!(result.results[0].success);
    assert_eq!(result.results[1].error.as_deref(), Some("access denied"));
}
#[test]
fn cancelled_cleanup_does_not_begin_refresh() {
    let state = Arc::new(Mutex::new(Snapshot {
        stage: "cleaning".into(),
        categories: categories(),
        ..Snapshot::default()
    }));
    let cancel = AtomicBool::new(false);
    let scans = std::cell::Cell::new(0);
    cleanup_and_refresh(
        &state,
        &cancel,
        vec![0],
        |_| {
            cancel.store(true, Ordering::Release);
            Err("cancelled".into())
        },
        |_| {
            scans.set(scans.get() + 1);
            Ok((Some(1), None, None))
        },
    );
    assert_eq!(scans.get(), 0);
    assert_eq!(state.lock().unwrap().stage, "cancelled");
}
#[test]
fn dangerous_categories_are_not_preselected() {
    let categories = categories();
    assert_eq!(categories.len(), 12);
    assert!(categories.iter().all(|c| c.state == "pending"));
    assert!(categories.iter().find(|c| c.id == "bin").unwrap().caution);
}
