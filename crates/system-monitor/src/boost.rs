//! Temporary, explicitly requested process-priority adjustment.
use serde::Serialize;
use std::sync::Mutex;

#[derive(Clone, Serialize)]
pub struct BoostInfo {
    pub pid: u32,
    pub creation_time: String,
    pub original_priority: String,
    pub current_priority: String,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StopOutcome { Restored, ChangedExternally, Exited, Inactive }

#[cfg(windows)]
mod windows {
    use super::*;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, FILETIME, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
        System::Threading::{
            GetCurrentProcessId, GetPriorityClass, GetProcessTimes, OpenProcess, SetPriorityClass,
            WaitForSingleObject, GetProcessAffinityMask, GetActiveProcessorGroupCount, QueryFullProcessImageNameW, GetProcessIoCounters, IO_COUNTERS, IsProcessCritical, TerminateProcess, PROCESS_TERMINATE, ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS,
            HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
            PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SYNCHRONIZE,
            REALTIME_PRIORITY_CLASS,
        },
    };

    fn label(priority: u32) -> Option<&'static str> {
        match priority {
            IDLE_PRIORITY_CLASS => Some("Idle"),
            BELOW_NORMAL_PRIORITY_CLASS => Some("Below normal"),
            NORMAL_PRIORITY_CLASS => Some("Normal"),
            ABOVE_NORMAL_PRIORITY_CLASS => Some("Above normal"),
            HIGH_PRIORITY_CLASS => Some("High"),
            REALTIME_PRIORITY_CLASS => Some("Realtime"),
            _ => None,
        }
    }
    struct OwnedHandle(HANDLE);
    // The handle is owned, remains valid until closed, and is only accessed under a mutex.
    unsafe impl Send for OwnedHandle {}
    impl Drop for OwnedHandle {
        fn drop(&mut self) { unsafe { CloseHandle(self.0); } }
    }
    fn open(pid: u32, rights: u32) -> Result<OwnedHandle, String> {
        let handle = unsafe { OpenProcess(rights, 0, pid) };
        if handle.is_null() { return Err(format!("ไม่สามารถเข้าถึงโปรเซส {pid}: {}", std::io::Error::last_os_error())); }
        Ok(OwnedHandle(handle))
    }
    fn creation(handle: HANDLE) -> Result<u64, String> {
        let mut created = FILETIME::default();
        let mut exited = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) } == 0 {
            return Err(format!("ไม่สามารถอ่านเวลาเริ่มโปรเซส: {}", std::io::Error::last_os_error()));
        }
        Ok(((created.dwHighDateTime as u64) << 32) | created.dwLowDateTime as u64)
    }
    pub fn inspect_details(pid: u32, expected_start: u64) -> super::ProcessInspection {
        let mut result = super::ProcessInspection::default();
        let Ok(handle) = open(pid, PROCESS_QUERY_LIMITED_INFORMATION) else { return result; };
        let mut created = FILETIME::default(); let mut exited = FILETIME::default();
        let mut kernel = FILETIME::default(); let mut user = FILETIME::default();
        if unsafe { GetProcessTimes(handle.0, &mut created, &mut exited, &mut kernel, &mut user) } == 0 { return result; }
        let time = ((created.dwHighDateTime as u64) << 32) | created.dwLowDateTime as u64;
        if time / 10_000_000 < 11_644_473_600 || time / 10_000_000 - 11_644_473_600 != expected_start { return result; }
        let ticks = |v: FILETIME| ((v.dwHighDateTime as u64) << 32) | v.dwLowDateTime as u64;
        result.cpu_time_ms = Some(ticks(kernel).saturating_add(ticks(user)) / 10_000);
        let mut io = IO_COUNTERS::default();
        result.io_available = unsafe { GetProcessIoCounters(handle.0, &mut io) } != 0;
        result.creation_time = Some(time.to_string());
        result.priority = label(unsafe { GetPriorityClass(handle.0) }).map(str::to_owned);
        // A process-wide affinity mask cannot represent all groups on larger systems.
        if unsafe { GetActiveProcessorGroupCount() } == 1 {
            let mut process_mask = 0usize; let mut system_mask = 0usize;
            if unsafe { GetProcessAffinityMask(handle.0, &mut process_mask, &mut system_mask) } != 0 && process_mask != 0 {
                result.affinity = Some((0..usize::BITS).filter(|bit| process_mask & (1usize << bit) != 0).map(|bit|bit.to_string()).collect::<Vec<_>>().join(","));
            }
        }
        result
    }
    pub fn inspect_process(pid: u32, expected_start: u64) -> (Option<String>, Option<String>) {
        let info = inspect_details(pid, expected_start); (info.creation_time, info.priority)
    }
    pub fn executable_path(pid: u32, token: &str) -> Result<std::path::PathBuf,String> {
        use std::os::windows::ffi::OsStringExt;
        let expected = token.parse::<u64>().map_err(|_| "ข้อมูลโปรเซสไม่ถูกต้อง")?;
        let handle = open(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
        if creation(handle.0)? != expected { return Err("โปรเซสเปลี่ยนหรือปิดไปแล้ว กรุณาเลือกใหม่".into()); }
        let mut buffer = vec![0u16; 32768]; let mut length = buffer.len() as u32;
        if unsafe { QueryFullProcessImageNameW(handle.0, 0, buffer.as_mut_ptr(), &mut length) } == 0 {
            return Err(format!("ไม่สามารถอ่านตำแหน่งโปรแกรม: {}", std::io::Error::last_os_error()));
        }
        buffer.truncate(length as usize);
        Ok(std::path::PathBuf::from(std::ffi::OsString::from_wide(&buffer)))
    }
    pub fn terminate_process(pid:u32, token:&str)->Result<(),String>{
        if pid<=4 || pid==unsafe{GetCurrentProcessId()} {return Err("ไม่สามารถปิดโปรเซสระบบหรือ KUtilities".into());}
        let expected=token.parse::<u64>().map_err(|_|"ข้อมูลโปรเซสไม่ถูกต้อง")?;
        let handle=open(pid,PROCESS_QUERY_LIMITED_INFORMATION|PROCESS_TERMINATE|PROCESS_SYNCHRONIZE)?;
        if creation(handle.0)?!=expected{return Err("โปรเซสเปลี่ยนหรือปิดไปแล้ว กรุณาเลือกใหม่".into());}
        if unsafe{WaitForSingleObject(handle.0,0)}!=WAIT_TIMEOUT{return Err("โปรเซสนี้ไม่ได้ทำงานแล้ว".into());}
        let mut critical=0;
        if unsafe{IsProcessCritical(handle.0,&mut critical)}==0 {return Err(format!("ตรวจสอบโปรเซสสำคัญไม่สำเร็จ: {}",std::io::Error::last_os_error()));}
        if critical!=0{return Err("ไม่สามารถปิดโปรเซสสำคัญของระบบ".into());}
        if unsafe{TerminateProcess(handle.0,1)}==0{return Err(format!("ปิดโปรเซสไม่สำเร็จ: {}",std::io::Error::last_os_error()));}
        Ok(())
    }
    struct ActiveBoost { handle: OwnedHandle, info: BoostInfo, original: u32, applied: u32 }
    #[derive(Default)]
    pub struct BoostManager { active: Mutex<Option<ActiveBoost>> }
    impl BoostManager {
        pub fn start(&self, pid: u32, token: &str) -> Result<BoostInfo, String> {
            self.apply(pid, token, "above_normal", true)
        }
        pub fn set_priority(&self, pid: u32, token: &str, level: &str) -> Result<BoostInfo, String> {
            self.apply(pid, token, level, false)
        }
        fn apply(&self, pid: u32, token: &str, level: &str, boost_only: bool) -> Result<BoostInfo, String> {
            let desired = match level {
                "idle" => IDLE_PRIORITY_CLASS, "below_normal" => BELOW_NORMAL_PRIORITY_CLASS,
                "normal" => NORMAL_PRIORITY_CLASS, "above_normal" => ABOVE_NORMAL_PRIORITY_CLASS,
                "high" => HIGH_PRIORITY_CLASS, _ => return Err("ระดับ priority ไม่ถูกต้อง".into()),
            };
            let mut active = self.active.lock().map_err(|e| e.to_string())?;
            if active.is_some() { return Err("กรุณาคืนค่า priority ที่ปรับไว้ก่อน".into()); }
            if pid <= 4 || pid == unsafe { GetCurrentProcessId() } { return Err("ไม่สามารถ Boost โปรเซสนี้".into()); }
            let expected = token.parse::<u64>().map_err(|_| "ข้อมูลโปรเซสไม่ถูกต้อง")?;
            let handle = open(pid, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION | PROCESS_SYNCHRONIZE)?;
            if creation(handle.0)? != expected { return Err("โปรเซสเปลี่ยนหรือปิดไปแล้ว กรุณาเลือกใหม่".into()); }
            if unsafe { WaitForSingleObject(handle.0, 0) } != WAIT_TIMEOUT { return Err("โปรเซสนี้ไม่ได้ทำงานแล้ว".into()); }
            let original = unsafe { GetPriorityClass(handle.0) };
            let original_label = label(original).ok_or_else(|| "ไม่สามารถอ่านระดับ priority ของโปรเซส".to_string())?;
            if boost_only && matches!(original, ABOVE_NORMAL_PRIORITY_CLASS | HIGH_PRIORITY_CLASS | REALTIME_PRIORITY_CLASS) {
                return Err("โปรเซสนี้มี priority ตั้งแต่ Above normal ขึ้นไปอยู่แล้ว".into());
            }
            if original == desired { return Err("โปรเซสนี้ใช้ priority ที่เลือกอยู่แล้ว".into()); }
            if unsafe { SetPriorityClass(handle.0, desired) } == 0 {
                return Err(format!("เปลี่ยน priority ไม่สำเร็จ: {}", std::io::Error::last_os_error()));
            }
            let info = BoostInfo { pid, creation_time: token.to_owned(), original_priority: original_label.to_owned(), current_priority: label(desired).unwrap().into() };
            *active = Some(ActiveBoost { handle, info: info.clone(), original, applied: desired });
            Ok(info)
        }
        pub fn status(&self) -> Result<Option<BoostInfo>, String> {
            let mut active = self.active.lock().map_err(|e| e.to_string())?;
            if let Some(current) = active.as_ref() {
                match unsafe { WaitForSingleObject(current.handle.0, 0) } {
                    WAIT_OBJECT_0 => { active.take(); },
                    WAIT_TIMEOUT => {
                        let priority = unsafe { GetPriorityClass(current.handle.0) };
                        if priority == 0 { return Err(format!("อ่าน priority ไม่สำเร็จ: {}", std::io::Error::last_os_error())); }
                        if priority != current.applied { active.take(); }
                    },
                    _ => return Err(format!("ตรวจสอบโปรเซสไม่สำเร็จ: {}", std::io::Error::last_os_error())),
                }
            }
            Ok(active.as_ref().map(|b| b.info.clone()))
        }
        pub fn stop(&self) -> Result<StopOutcome, String> {
            let mut active = self.active.lock().map_err(|e| e.to_string())?;
            let Some(current) = active.as_ref() else { return Ok(StopOutcome::Inactive); };
            let outcome = match unsafe { WaitForSingleObject(current.handle.0, 0) } {
                WAIT_OBJECT_0 => StopOutcome::Exited,
                WAIT_TIMEOUT => {
                    let priority = unsafe { GetPriorityClass(current.handle.0) };
                    if priority == 0 { return Err(format!("อ่าน priority ไม่สำเร็จ: {}", std::io::Error::last_os_error())); }
                    // Don't overwrite priority changed by the user or another application.
                    if priority != current.applied { StopOutcome::ChangedExternally }
                    else {
                        if unsafe { SetPriorityClass(current.handle.0, current.original) } == 0 {
                            return Err(format!("คืน priority เดิมไม่สำเร็จ: {}", std::io::Error::last_os_error()));
                        }
                        StopOutcome::Restored
                    }
                },
                _ => return Err(format!("ตรวจสอบโปรเซสไม่สำเร็จ: {}", std::io::Error::last_os_error())),
            };
            active.take();
            Ok(outcome)
        }
    }
    impl Drop for BoostManager { fn drop(&mut self) { let _ = self.stop(); } }
}
#[cfg(windows)]
pub use windows::{executable_path, inspect_details, inspect_process, terminate_process, BoostManager};

#[derive(Default)]
pub struct ProcessInspection { pub creation_time: Option<String>, pub priority: Option<String>, pub cpu_time_ms: Option<u64>, pub affinity: Option<String>, pub io_available: bool }
#[cfg(not(windows))]
pub fn terminate_process(_pid:u32,_token:&str)->Result<(),String>{Err("Windows only".into())}
#[cfg(not(windows))]
pub fn inspect_details(_pid:u32, _started:u64)->ProcessInspection { ProcessInspection::default() }
#[cfg(not(windows))]
pub fn executable_path(_pid:u32, _token:&str)->Result<std::path::PathBuf,String> { Err("Windows only".into()) }
#[cfg(not(windows))]
pub fn inspect_process(_pid: u32, _expected_start: u64) -> (Option<String>, Option<String>) { (None,None) }
#[cfg(not(windows))]
#[derive(Default)]
pub struct BoostManager { _state: Mutex<()> }
#[cfg(not(windows))]
impl BoostManager {
    pub fn start(&self, _pid:u32, _token:&str) -> Result<BoostInfo,String> { Err("Windows only".into()) }
    pub fn set_priority(&self,_pid:u32,_token:&str,_level:&str)->Result<BoostInfo,String> { Err("Windows only".into()) }
    pub fn status(&self) -> Result<Option<BoostInfo>,String> { Ok(None) }
    pub fn stop(&self) -> Result<StopOutcome,String> { Ok(StopOutcome::Inactive) }
}
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command};
    use windows_sys::Win32::{Foundation::{CloseHandle, FILETIME}, System::Threading::{GetPriorityClass, GetProcessTimes, OpenProcess, SetPriorityClass, ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION}};
    struct ChildGuard(Child);
    impl Drop for ChildGuard { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
    fn identity(pid: u32) -> (String, u32, isize) {
        let h = unsafe {OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION|PROCESS_SET_INFORMATION,0,pid)};
        assert!(!h.is_null());
        let (mut created,mut exited,mut kernel,mut user) = (FILETIME::default(),FILETIME::default(),FILETIME::default(),FILETIME::default());
        assert_ne!(unsafe {GetProcessTimes(h,&mut created,&mut exited,&mut kernel,&mut user)},0);
        let value = ((created.dwHighDateTime as u64)<<32)|created.dwLowDateTime as u64;
        (value.to_string(),unsafe {GetPriorityClass(h)},h as isize)
    }
    #[test]
    fn terminate_requires_matching_identity_and_rejects_self() {
        assert!(super::terminate_process(std::process::id(), "1").is_err());
        let child=Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command","Start-Sleep -Seconds 30"]).creation_flags(0x08000000).spawn().unwrap();
        let mut child=ChildGuard(child);let pid=child.0.id();let (token,_,raw)=identity(pid);
        unsafe { CloseHandle(raw as *mut std::ffi::c_void); }
        assert!(super::terminate_process(pid,"1").is_err());
        assert!(child.0.try_wait().unwrap().is_none());
        super::terminate_process(pid,&token).unwrap();
        assert!(!child.0.wait().unwrap().success());
    }
    #[test]
    fn boost_restores_child_and_respects_external_changes() {
        let child=Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command","Start-Sleep -Seconds 30"]).creation_flags(0x08000000).spawn().unwrap();
        let child=ChildGuard(child); let pid=child.0.id(); let (token,_,raw)=identity(pid);
        let h=raw as *mut std::ffi::c_void;
        // CI runners may start their children at Below normal (or another class).
        // Establish a known baseline on our own disposable child before testing
        // changes and restoration; otherwise setting Below normal can be a no-op.
        assert_ne!(unsafe {SetPriorityClass(h, NORMAL_PRIORITY_CLASS)}, 0, "failed to set test baseline: {}", std::io::Error::last_os_error());
        let original = unsafe {GetPriorityClass(h)};
        assert_eq!(original, NORMAL_PRIORITY_CLASS);
        let manager=BoostManager::default();
        assert!(manager.start(pid,"1").is_err());
        assert!(manager.status().unwrap().is_none());
        manager.start(pid,&token).unwrap();
        assert_eq!(unsafe {GetPriorityClass(h)}, ABOVE_NORMAL_PRIORITY_CLASS);
        assert!(manager.start(pid,&token).is_err());
        assert!(matches!(manager.stop().unwrap(), StopOutcome::Restored));
        assert_eq!(unsafe {GetPriorityClass(h)}, original);
        manager.start(pid,&token).unwrap();
        assert_ne!(unsafe {SetPriorityClass(h, BELOW_NORMAL_PRIORITY_CLASS)},0);
        assert!(matches!(manager.stop().unwrap(), StopOutcome::ChangedExternally));
        assert_eq!(unsafe {GetPriorityClass(h)}, BELOW_NORMAL_PRIORITY_CLASS);
        assert_ne!(unsafe {SetPriorityClass(h, original)},0);
        manager.start(pid,&token).unwrap();
        assert_ne!(unsafe {SetPriorityClass(h, BELOW_NORMAL_PRIORITY_CLASS)},0);
        assert!(manager.status().unwrap().is_none());
        assert_eq!(unsafe {GetPriorityClass(h)}, BELOW_NORMAL_PRIORITY_CLASS);
        assert_ne!(unsafe {SetPriorityClass(h, original)},0);
        manager.set_priority(pid,&token,"below_normal").unwrap();
        assert_eq!(unsafe {GetPriorityClass(h)}, BELOW_NORMAL_PRIORITY_CLASS);
        assert!(matches!(manager.stop().unwrap(), StopOutcome::Restored));
        assert_eq!(unsafe {GetPriorityClass(h)}, original);
        assert!(manager.set_priority(pid,&token,"realtime").is_err());
        manager.set_priority(pid,&token,"high").unwrap();
        assert!(matches!(manager.stop().unwrap(), StopOutcome::Restored));
        assert_eq!(unsafe {GetPriorityClass(h)}, original);
        manager.start(pid,&token).unwrap();
        drop(manager);
        assert_eq!(unsafe {GetPriorityClass(h)}, original);
        unsafe {CloseHandle(h)};
    }
}
