use serde::Serialize;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
};
#[cfg(windows)]
use windows::{
    core::{implement, Interface, PCWSTR, PWSTR},
    Win32::{
        Foundation::E_ABORT,
        System::{
            Com::{
                CLSIDFromString, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
                CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
            },
            Registry::{
                RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
                REG_VALUE_TYPE,
            },
        },
        UI::LegacyWindowsEnvironmentFeatures::{
            IEmptyVolumeCache, IEmptyVolumeCache2, IEmptyVolumeCacheCallBack,
            IEmptyVolumeCacheCallBack_Impl, EMPTY_VOLUME_CACHE_FLAGS,
        },
    },
};

#[derive(Clone, Copy)]
struct Spec {
    id: &'static str,
    key: &'static str,
    label: &'static str,
    description: &'static str,
    caution: bool,
}
const SPECS: &[Spec] = &[
    Spec {
        id: "update",
        key: "Update Cleanup",
        label: "Windows Update Cleanup",
        description: "ล้างไฟล์อัปเดตที่ Windows ระบุว่าไม่จำเป็น",
        caution: true,
    },
    Spec {
        id: "defender",
        key: "Windows Defender",
        label: "Microsoft Defender Antivirus",
        description: "ไฟล์ที่ตัวจัดการ Microsoft Defender อนุญาตให้ล้าง",
        caution: false,
    },
    Spec {
        id: "downloaded",
        key: "Downloaded Program Files",
        label: "Downloaded Program Files",
        description: "ไฟล์โปรแกรมที่ดาวน์โหลดไว้โดย Windows",
        caution: false,
    },
    Spec {
        id: "internet",
        key: "Internet Cache Files",
        label: "Temporary Internet Files",
        description: "ไฟล์อินเทอร์เน็ตชั่วคราวที่ Windows จัดการ",
        caution: false,
    },
    Spec {
        id: "reports",
        key: "Windows Error Reporting Files",
        label: "Windows error reports",
        description: "รายงานข้อผิดพลาดและข้อมูลวินิจฉัยของ Windows",
        caution: false,
    },
    Spec {
        id: "shader",
        key: "D3D Shader Cache",
        label: "DirectX Shader Cache",
        description: "แคชเชเดอร์ DirectX ซึ่งสร้างขึ้นใหม่ได้",
        caution: false,
    },
    Spec {
        id: "delivery",
        key: "Delivery Optimization Files",
        label: "Delivery Optimization Files",
        description: "ไฟล์ Delivery Optimization ที่ Windows อนุญาตให้ล้าง",
        caution: false,
    },
    Spec {
        id: "drivers",
        key: "Device Driver Packages",
        label: "Device driver packages",
        description: "แพ็กเกจไดรเวอร์ที่ Windows ระบุว่าสามารถล้างได้",
        caution: true,
    },
    Spec {
        id: "language",
        key: "Language Pack",
        label: "Language Resource Files",
        description: "ทรัพยากรภาษาที่ Windows ระบุว่าสามารถล้างได้",
        caution: true,
    },
    Spec {
        id: "bin",
        key: "Recycle Bin",
        label: "Recycle Bin",
        description: "ลบรายการใน Recycle Bin ของไดรฟ์ที่เลือกอย่างถาวร",
        caution: true,
    },
    Spec {
        id: "temp",
        key: "Temporary Files",
        label: "Temporary files",
        description: "ไฟล์ชั่วคราวตามเกณฑ์ของ Windows Disk Cleanup",
        caution: false,
    },
    Spec {
        id: "thumbs",
        key: "Thumbnail Cache",
        label: "Thumbnails",
        description: "แคชภาพตัวอย่างซึ่ง Windows สามารถสร้างขึ้นใหม่",
        caution: false,
    },
];
#[derive(Clone, Serialize)]
pub struct Category {
    pub id: String,
    pub label: String,
    pub description: String,
    pub native_label: Option<String>,
    pub native_description: Option<String>,
    pub bytes: Option<u64>,
    pub state: String,
    pub error: Option<String>,
    pub caution: bool,
}
#[derive(Clone, Serialize)]
pub struct CleanupResult {
    pub id: String,
    pub label: String,
    pub success: bool,
    pub error: Option<String>,
}
#[derive(Clone, Serialize)]
pub struct Snapshot {
    pub stage: String,
    pub drive: String,
    pub categories: Vec<Category>,
    pub current: Option<String>,
    pub error: Option<String>,
    pub last_updated_ms: Option<u64>,
    pub results: Vec<CleanupResult>,
}
impl Default for Snapshot {
    fn default() -> Self {
        Self {
            stage: "idle".into(),
            drive: String::new(),
            categories: Vec::new(),
            current: None,
            error: None,
            last_updated_ms: None,
            results: Vec::new(),
        }
    }
}
struct Job {
    cancel: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}
#[derive(Default)]
pub struct Manager {
    state: Arc<Mutex<Snapshot>>,
    job: Mutex<Option<Job>>,
}
fn categories() -> Vec<Category> {
    SPECS
        .iter()
        .map(|s| Category {
            id: s.id.into(),
            label: s.label.into(),
            description: s.description.into(),
            native_label: None,
            native_description: None,
            bytes: None,
            state: "pending".into(),
            error: None,
            caution: s.caution,
        })
        .collect()
}
fn drive_root(input: &str) -> Result<String, String> {
    let b = input.as_bytes();
    if !(b.len() == 2 || b.len() == 3)
        || !b[0].is_ascii_alphabetic()
        || b[1] != b':'
        || (b.len() == 3 && b[2] != b'\\')
    {
        return Err("Choose a mounted drive".into());
    }
    Ok(format!("{}:\\", (b[0] as char).to_ascii_uppercase()))
}
#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}
#[cfg(windows)]
#[implement(IEmptyVolumeCacheCallBack)]
struct Callback {
    cancel: Arc<AtomicBool>,
}
#[cfg(windows)]
impl IEmptyVolumeCacheCallBack_Impl for Callback_Impl {
    fn ScanProgress(&self, _: u64, _: u32, _: &PCWSTR) -> windows::core::Result<()> {
        if self.cancel.load(Ordering::Acquire) {
            Err(windows::core::Error::from_hresult(E_ABORT))
        } else {
            Ok(())
        }
    }
    fn PurgeProgress(&self, _: u64, _: u64, _: u32, _: &PCWSTR) -> windows::core::Result<()> {
        if self.cancel.load(Ordering::Acquire) {
            Err(windows::core::Error::from_hresult(E_ABORT))
        } else {
            Ok(())
        }
    }
}
#[cfg(windows)]
struct Apartment;
#[cfg(windows)]
impl Apartment {
    fn new() -> Result<Self, String> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .map_err(|e| e.to_string())?
        };
        Ok(Self)
    }
}
#[cfg(windows)]
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
#[cfg(windows)]
struct Handler {
    cache: std::mem::ManuallyDrop<IEmptyVolumeCache>,
    key: HKEY,
    display: Option<String>,
    description: Option<String>,
}
#[cfg(windows)]
impl Drop for Handler {
    fn drop(&mut self) {
        unsafe {
            let _ = self.cache.Deactivate();
            std::mem::ManuallyDrop::drop(&mut self.cache);
            let _ = RegCloseKey(self.key);
        }
    }
}
#[cfg(windows)]
unsafe fn take_text(value: PWSTR) -> Option<String> {
    if value.is_null() {
        return None;
    }
    let s = unsafe { value.to_string().ok() };
    unsafe { CoTaskMemFree(Some(value.0.cast())) };
    s.filter(|v| !v.is_empty())
}
#[cfg(windows)]
fn open_handler(spec: Spec, drive: &str) -> Result<Handler, String> {
    unsafe {
        let name = wide(&format!(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\VolumeCaches\{}",
            spec.key
        ));
        let mut key = HKEY::default();
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(name.as_ptr()),
            None,
            KEY_READ,
            &mut key,
        )
        .ok()
        .map_err(|e| format!("Registry: {e}"))?;
        let result = (|| -> Result<Handler, String> {
            let mut data = vec![0u16; 128];
            let mut len = (data.len() * 2) as u32;
            let mut typ = REG_VALUE_TYPE(0);
            RegQueryValueExW(
                key,
                PCWSTR::null(),
                None,
                Some(&mut typ),
                Some(data.as_mut_ptr().cast()),
                Some(&mut len),
            )
            .ok()
            .map_err(|e| format!("Handler CLSID: {e}"))?;
            let clsid = CLSIDFromString(PCWSTR(data.as_ptr()))
                .map_err(|e| format!("Invalid handler CLSID: {e}"))?;
            let cache: IEmptyVolumeCache =
                CoCreateInstance(&clsid, None, CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER)
                    .map_err(|e| format!("Open handler: {e}"))?;
            let mut display = PWSTR::null();
            let mut desc = PWSTR::null();
            let mut btn = PWSTR::null();
            let mut flags = EMPTY_VOLUME_CACHE_FLAGS(0);
            let vol = wide(drive.trim_end_matches('\\'));
            let keyname = wide(spec.key);
            let initialized = if let Ok(cache2) = cache.cast::<IEmptyVolumeCache2>() {
                cache2.InitializeEx(
                    key,
                    PCWSTR(vol.as_ptr()),
                    PCWSTR(keyname.as_ptr()),
                    &mut display,
                    &mut desc,
                    &mut btn,
                    &mut flags,
                )
            } else {
                cache.Initialize(
                    key,
                    PCWSTR(vol.as_ptr()),
                    &mut display,
                    &mut desc,
                    &mut flags,
                )
            };
            let display = take_text(display);
            let description = take_text(desc);
            let _ = take_text(btn);
            initialized.map_err(|e| format!("Initialize handler: {e}"))?;
            Ok(Handler {
                cache: std::mem::ManuallyDrop::new(cache),
                key,
                display,
                description,
            })
        })();
        if result.is_err() {
            let _ = RegCloseKey(key);
        }
        result
    }
}
#[cfg(windows)]
fn scan_category(
    spec: Spec,
    drive: &str,
    cb: &IEmptyVolumeCacheCallBack,
) -> Result<(Option<u64>, Option<String>, Option<String>), String> {
    let handler = open_handler(spec, drive)?;
    let mut n = 0u64;
    unsafe {
        handler
            .cache
            .GetSpaceUsed(&mut n, cb)
            .map_err(|e| format!("Scan: {e}"))?
    };
    Ok((
        if n == u64::MAX { None } else { Some(n) },
        handler.display.clone(),
        handler.description.clone(),
    ))
}
#[cfg(windows)]
fn purge_category(
    spec: Spec,
    drive: &str,
    cb: &IEmptyVolumeCacheCallBack,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let handler = open_handler(spec, drive)?;
    purge_handler(&handler.cache, cb, cancel)
}
#[cfg(windows)]
fn purge_handler(
    cache: &IEmptyVolumeCache,
    cb: &IEmptyVolumeCacheCallBack,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let mut n = 0u64;
    unsafe {
        cache
            .GetSpaceUsed(&mut n, cb)
            .map_err(|e| format!("Rescan: {e}"))?;
        if cancel.load(Ordering::Acquire) {
            return Err("Cancelled".into());
        }
        cache
            .Purge(u64::MAX, cb)
            .map_err(|e| format!("Cleanup: {e}"))?;
    }
    Ok(())
}
impl Manager {
    pub fn status(&self) -> Result<Snapshot, String> {
        self.state
            .lock()
            .map(|s| s.clone())
            .map_err(|e| e.to_string())
    }
    fn acquire(&self) -> Result<std::sync::MutexGuard<'_, Option<Job>>, String> {
        let mut j = self.job.lock().map_err(|e| e.to_string())?;
        if j.as_ref().is_some_and(|j| !j.handle.is_finished()) {
            return Err("Cleanup is already running".into());
        }
        if let Some(old) = j.take() {
            old.handle.join().map_err(|_| "Cleanup worker failed")?;
        }
        Ok(j)
    }
    pub fn scan(&self, input: String) -> Result<Snapshot, String> {
        let mut job = self.acquire()?;
        let drive = drive_root(&input)?;
        if !kutilities_system_monitor::mounted_disks()
            .iter()
            .any(|d| d.mount.eq_ignore_ascii_case(&drive))
        {
            return Err("Drive is unavailable".into());
        }
        let snapshot = Snapshot {
            stage: "scanning".into(),
            drive: drive.clone(),
            categories: categories(),
            ..Snapshot::default()
        };
        *self.state.lock().map_err(|e| e.to_string())? = snapshot.clone();
        let state = self.state.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let handle = thread::spawn(move || scan_worker(state, flag, drive));
        *job = Some(Job { cancel, handle });
        Ok(snapshot)
    }
    pub fn refresh(&self) -> Result<Snapshot, String> {
        let mut job = self.acquire()?;
        let snapshot = {
            let mut state = self.state.lock().map_err(|e| e.to_string())?;
            if state.stage != "ready" && state.stage != "finished" {
                return Err("Scan before refreshing".into());
            }
            state.stage = "refreshing".into();
            state.error = None;
            state.clone()
        };
        let state = self.state.clone();
        let drive = snapshot.drive.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let handle = thread::spawn(move || refresh_worker(state, flag, drive));
        *job = Some(Job { cancel, handle });
        Ok(snapshot)
    }
    pub fn purge(&self, ids: Vec<String>) -> Result<Snapshot, String> {
        let mut job = self.acquire()?;
        let (drive, indexes, snapshot) = {
            let mut s = self.state.lock().map_err(|e| e.to_string())?;
            if s.stage != "ready" && s.stage != "finished" {
                return Err("Scan before cleaning".into());
            }
            if ids.is_empty() || ids.len() > SPECS.len() {
                return Err("Select one or more categories".into());
            }
            let mut indexes = Vec::new();
            for id in ids {
                let i = SPECS
                    .iter()
                    .position(|x| x.id == id)
                    .ok_or("Unknown category")?;
                if indexes.contains(&i) {
                    continue;
                }
                if s.categories[i].state != "ready" {
                    return Err("Selected category is not available".into());
                }
                indexes.push(i);
            }
            s.stage = "cleaning".into();
            s.results.clear();
            (s.drive.clone(), indexes, s.clone())
        };
        let state = self.state.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let handle = thread::spawn(move || purge_worker(state, flag, drive, indexes));
        *job = Some(Job { cancel, handle });
        Ok(snapshot)
    }
    pub fn cancel(&self) -> Result<(), String> {
        if let Some(j) = self.job.lock().map_err(|e| e.to_string())?.as_ref() {
            j.cancel.store(true, Ordering::Release)
        }
        Ok(())
    }
    pub fn cancel_and_wait(&self) -> Result<(), String> {
        if let Some(j) = self.job.lock().map_err(|e| e.to_string())?.take() {
            j.cancel.store(true, Ordering::Release);
            j.handle
                .join()
                .map_err(|_| "Cleanup worker failed".to_string())?
        }
        Ok(())
    }
}
type ScanResult = (Option<u64>, Option<String>, Option<String>);
fn refresh_with<F>(state: &Arc<Mutex<Snapshot>>, cancel: &AtomicBool, mut scan: F) -> bool
where
    F: FnMut(Spec) -> Result<ScanResult, String>,
{
    for (index, spec) in SPECS.iter().enumerate() {
        if cancel.load(Ordering::Acquire) {
            return false;
        }
        {
            let mut s = state.lock().unwrap();
            s.current = Some(spec.id.into());
            s.categories[index].state = "refreshing".into();
        }
        let result = scan(*spec);
        let mut s = state.lock().unwrap();
        let row = &mut s.categories[index];
        match result {
            Ok((bytes, name, description)) => {
                row.bytes = bytes;
                row.native_label = name;
                row.native_description = description;
                row.state = "ready".into();
                row.error = None;
            }
            Err(error) => {
                row.bytes = None;
                row.state = "unavailable".into();
                row.error = Some(error);
            }
        }
    }
    !cancel.load(Ordering::Acquire)
}
fn finish_refresh(state: &Arc<Mutex<Snapshot>>, completed: bool) {
    let mut s = state.lock().unwrap();
    s.current = None;
    if completed {
        s.last_updated_ms = Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                .min(u64::MAX as u128) as u64,
        );
        s.stage = if s.results.is_empty() {
            "ready"
        } else {
            "finished"
        }
        .into();
    } else {
        s.stage = "cancelled".into();
    }
}
fn cleanup_and_refresh<F, G>(
    state: &Arc<Mutex<Snapshot>>,
    cancel: &AtomicBool,
    indexes: Vec<usize>,
    mut purge: F,
    scan: G,
) where
    F: FnMut(Spec) -> Result<(), String>,
    G: FnMut(Spec) -> Result<ScanResult, String>,
{
    for index in indexes {
        if cancel.load(Ordering::Acquire) {
            break;
        }
        let spec = SPECS[index];
        {
            let mut s = state.lock().unwrap();
            s.current = Some(spec.id.into());
            s.categories[index].state = "cleaning".into();
        }
        let result = purge(spec);
        let mut s = state.lock().unwrap();
        let (success, error) = match result {
            Ok(()) => (true, None),
            Err(error) => (false, Some(error)),
        };
        s.categories[index].state = if success { "cleaned" } else { "failed" }.into();
        // A handler may have deleted only part of its data, even when it returns an error.
        // Do not display the pre-cleanup estimate as a current value.
        s.categories[index].bytes = None;
        s.categories[index].error = error.clone();
        s.results.push(CleanupResult {
            id: spec.id.into(),
            label: spec.label.into(),
            success,
            error,
        });
    }
    if cancel.load(Ordering::Acquire) {
        finish_refresh(state, false);
        return;
    }
    {
        let mut s = state.lock().unwrap();
        s.stage = "refreshing".into();
        s.current = None;
    }
    let complete = refresh_with(state, cancel, scan);
    finish_refresh(state, complete);
}
#[cfg(windows)]
fn scan_worker(state: Arc<Mutex<Snapshot>>, cancel: Arc<AtomicBool>, drive: String) {
    let _apartment = match Apartment::new() {
        Ok(a) => a,
        Err(error) => {
            let mut s = state.lock().unwrap();
            s.stage = "error".into();
            s.error = Some(error);
            return;
        }
    };
    let cb: IEmptyVolumeCacheCallBack = Callback {
        cancel: cancel.clone(),
    }
    .into();
    let complete = refresh_with(&state, &cancel, |spec| scan_category(spec, &drive, &cb));
    finish_refresh(&state, complete);
}
#[cfg(not(windows))]
fn scan_worker(state: Arc<Mutex<Snapshot>>, _: Arc<AtomicBool>, _: String) {
    let mut s = state.lock().unwrap();
    s.stage = "error".into();
    s.error = Some("Windows only".into());
}
#[cfg(windows)]
fn refresh_worker(state: Arc<Mutex<Snapshot>>, cancel: Arc<AtomicBool>, drive: String) {
    scan_worker(state, cancel, drive)
}
#[cfg(not(windows))]
fn refresh_worker(state: Arc<Mutex<Snapshot>>, cancel: Arc<AtomicBool>, drive: String) {
    scan_worker(state, cancel, drive)
}
#[cfg(windows)]
fn purge_worker(
    state: Arc<Mutex<Snapshot>>,
    cancel: Arc<AtomicBool>,
    drive: String,
    indexes: Vec<usize>,
) {
    let _apartment = match Apartment::new() {
        Ok(a) => a,
        Err(error) => {
            let mut s = state.lock().unwrap();
            s.stage = "error".into();
            s.error = Some(error);
            return;
        }
    };
    let cb: IEmptyVolumeCacheCallBack = Callback {
        cancel: cancel.clone(),
    }
    .into();
    cleanup_and_refresh(
        &state,
        &cancel,
        indexes,
        |spec| purge_category(spec, &drive, &cb, &cancel),
        |spec| scan_category(spec, &drive, &cb),
    );
}
#[cfg(not(windows))]
fn purge_worker(state: Arc<Mutex<Snapshot>>, _: Arc<AtomicBool>, _: String, _: Vec<usize>) {
    let mut s = state.lock().unwrap();
    s.stage = "error".into();
    s.error = Some("Windows only".into());
}
#[tauri::command]
pub fn windows_cleanup_scan(
    drive: String,
    state: tauri::State<'_, Arc<Manager>>,
) -> Result<Snapshot, String> {
    state.scan(drive)
}
#[tauri::command]
pub fn windows_cleanup_refresh(state: tauri::State<'_, Arc<Manager>>) -> Result<Snapshot, String> {
    state.refresh()
}
#[tauri::command]
pub fn windows_cleanup_status(state: tauri::State<'_, Arc<Manager>>) -> Result<Snapshot, String> {
    state.status()
}
#[tauri::command]
pub fn windows_cleanup_run(
    ids: Vec<String>,
    state: tauri::State<'_, Arc<Manager>>,
) -> Result<Snapshot, String> {
    state.purge(ids)
}
#[tauri::command]
pub fn windows_cleanup_cancel(state: tauri::State<'_, Arc<Manager>>) -> Result<(), String> {
    state.cancel()
}
#[cfg(test)]
mod tests {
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
}
