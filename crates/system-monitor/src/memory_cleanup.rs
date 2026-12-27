//! On-demand memory metrics and explicitly requested Windows memory-list operations.
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct MemorySnapshot {
    pub total: u64,
    pub available: u64,
    pub system_cache: u64,
    pub commit_total: u64,
    pub commit_limit: u64,
    pub kernel_paged: u64,
    pub kernel_nonpaged: u64,
    pub lists: Option<MemoryLists>,
    pub lists_error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct MemoryLists {
    pub zeroed:u64, pub free:u64, pub modified:u64, pub modified_no_write:u64,
    pub bad:u64, pub standby:[u64;8],
}

#[derive(Debug, Serialize)]
pub struct MemoryProcess { pub pid:u32, pub name:String, pub working_set:Option<u64>, pub virtual_bytes:Option<u64> }

pub fn processes()->Vec<MemoryProcess> {
    let mut system=sysinfo::System::new();
    system.refresh_processes_specifics(sysinfo::ProcessesToUpdate::All,true,sysinfo::ProcessRefreshKind::nothing().with_memory());
    let mut result:Vec<_>=system.processes().iter().map(|(pid,p)|MemoryProcess{pid:pid.as_u32(),name:p.name().to_string_lossy().into_owned(),working_set:(p.memory()>0).then_some(p.memory()),virtual_bytes:(p.virtual_memory()>0).then_some(p.virtual_memory())}).collect();
    result.sort_by(|a,b|b.working_set.cmp(&a.working_set).then(a.pid.cmp(&b.pid)));
    result
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cleanup { WorkingSets, Standby }
impl Cleanup {
    fn parse(value: &str) -> Result<Self, String> {
        match value { "working_sets" => Ok(Self::WorkingSets), "standby" => Ok(Self::Standby), _ => Err("Unknown memory cleanup action".into()) }
    }
    #[cfg(windows)]
    fn code(self) -> u32 { match self { Self::WorkingSets => 2, Self::Standby => 4 } }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{mem::size_of, ptr::{null, null_mut}, sync::Mutex};
    use windows_sys::Win32::{Foundation::{CloseHandle, GetLastError, SetLastError, ERROR_NOT_ALL_ASSIGNED, HANDLE}, Security::{AdjustTokenPrivileges, LookupPrivilegeValueW, TOKEN_ADJUST_PRIVILEGES, TOKEN_QUERY, TOKEN_PRIVILEGES, SE_PRIVILEGE_ENABLED}, System::{ProcessStatus::{K32GetPerformanceInfo, PERFORMANCE_INFORMATION}, Threading::{GetCurrentProcess, OpenProcessToken}}};

    #[link(name="ntdll")]
    unsafe extern "system" {
        fn NtSetSystemInformation(class: u32, data: *const u32, length: u32) -> i32;
        fn NtQuerySystemInformation(class:u32, data:*mut core::ffi::c_void, length:u32, returned:*mut u32)->i32;
    }
    #[repr(C)]
    #[derive(Default)]
    struct RawMemoryLists { zero:usize, free:usize, modified:usize, modified_no_write:usize, bad:usize, standby:[usize;8], repurposed:[usize;8], modified_pagefile:usize }
    static OPERATION: Mutex<()> = Mutex::new(());
    struct Token(HANDLE);
    impl Drop for Token { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }

    pub fn snapshot() -> Result<MemorySnapshot, String> {
        let mut info = PERFORMANCE_INFORMATION { cb: size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
        if unsafe { K32GetPerformanceInfo(&mut info, info.cb) } == 0 { return Err(format!("Unable to read memory information: {}", std::io::Error::last_os_error())); }
        let bytes = |pages: usize| (pages as u64).saturating_mul(info.PageSize as u64);
        let mut raw=RawMemoryLists::default();
        let mut returned=0u32;
        // SystemMemoryListInformation is an internal API and may be unavailable on future Windows versions.
        let status=unsafe { NtQuerySystemInformation(80,(&mut raw as *mut RawMemoryLists).cast(),size_of::<RawMemoryLists>() as u32,&mut returned) };
        let (lists,lists_error)=if status>=0 {
            (Some(MemoryLists{zeroed:bytes(raw.zero),free:bytes(raw.free),modified:bytes(raw.modified),modified_no_write:bytes(raw.modified_no_write),bad:bytes(raw.bad),standby:raw.standby.map(bytes)}),None)
        } else {(None,Some(format!("NTSTATUS 0x{:08X}",status as u32)))};
        Ok(MemorySnapshot { total:bytes(info.PhysicalTotal), available:bytes(info.PhysicalAvailable), system_cache:bytes(info.SystemCache), commit_total:bytes(info.CommitTotal), commit_limit:bytes(info.CommitLimit), kernel_paged:bytes(info.KernelPaged), kernel_nonpaged:bytes(info.KernelNonpaged),lists,lists_error })
    }

    pub fn clear(action: &str) -> Result<(), String> {
        let action = Cleanup::parse(action)?;
        let _lock = OPERATION.lock().map_err(|_| "Memory operation unavailable".to_string())?;
        let mut raw = null_mut();
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut raw) } == 0 { return Err(format!("Unable to access process token: {}", std::io::Error::last_os_error())); }
        let token = Token(raw);
        let privilege: Vec<u16> = "SeProfileSingleProcessPrivilege\0".encode_utf16().collect();
        let mut request = TOKEN_PRIVILEGES::default();
        request.PrivilegeCount = 1;
        if unsafe { LookupPrivilegeValueW(null(), privilege.as_ptr(), &mut request.Privileges[0].Luid) } == 0 { return Err(format!("Unable to find required privilege: {}", std::io::Error::last_os_error())); }
        request.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        let mut previous = TOKEN_PRIVILEGES::default();
        let mut returned = 0;
        unsafe { SetLastError(0); }
        let ok = unsafe { AdjustTokenPrivileges(token.0, 0, &request, size_of::<TOKEN_PRIVILEGES>() as u32, &mut previous, &mut returned) };
        if ok == 0 || unsafe { GetLastError() } == ERROR_NOT_ALL_ASSIGNED { return Err("Administrator privileges are required. Close KUtilities and run it as administrator.".into()); }
        let command = action.code();
        // Windows' memory-list operation is not a stable public API; report failures to the user.
        let status = unsafe { NtSetSystemInformation(80, &command, size_of::<u32>() as u32) };
        if previous.PrivilegeCount > 0 { unsafe { AdjustTokenPrivileges(token.0, 0, &previous, 0, null_mut(), null_mut()); } }
        if status < 0 { return Err(format!("Windows rejected the memory operation (NTSTATUS 0x{:08X}).", status as u32)); }
        Ok(())
    }
}

#[cfg(windows)]
pub use platform::{clear, snapshot};
#[cfg(not(windows))]
pub fn snapshot() -> Result<MemorySnapshot, String> { Err("Windows only".into()) }
#[cfg(not(windows))]
pub fn clear(action: &str) -> Result<(), String> { Cleanup::parse(action)?; Err("Windows only".into()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn only_known_cleanup_actions_are_accepted() {
        assert_eq!(Cleanup::parse("standby"), Ok(Cleanup::Standby));
        assert_eq!(Cleanup::parse("working_sets"), Ok(Cleanup::WorkingSets));
        assert!(Cleanup::parse("all").is_err());
    }
    #[cfg(windows)]
    #[test] fn reads_real_memory_snapshot() {
        let data = snapshot().unwrap();
        assert!(data.total > 0 && data.available <= data.total && data.commit_limit > 0);
        if let Some(lists)=data.lists { assert!(lists.standby.iter().sum::<u64>()<=data.total); assert!(lists.free<=data.total && lists.zeroed<=data.total); }
        else { eprintln!("Windows did not expose page lists: {:?}",data.lists_error); }
    }
    #[test] fn process_list_is_sorted_and_contains_this_process() {
        let list=processes();
        assert!(list.iter().any(|p|p.pid==std::process::id()));
        assert!(list.windows(2).all(|p|p[0].working_set>=p[1].working_set));
    }
    #[cfg(windows)]
    #[test] fn actions_use_distinct_windows_memory_list_commands() {
        assert_eq!(Cleanup::WorkingSets.code(), 2);
        assert_eq!(Cleanup::Standby.code(), 4);
    }
}
