//! Elevated helper only for explicitly requested memory cleanup operations.
use std::{ffi::OsString, sync::Mutex};
const FLAG: &str = "--memory-cleanup-helper";
static OPERATION: Mutex<()> = Mutex::new(());
fn valid_action(action: &str) -> bool {
    matches!(action, "standby" | "working_sets")
}

/// An explicit helper flag never falls through to GUI startup, even for invalid input.
pub fn parse_helper_args(args: &[OsString]) -> Option<Result<&'static str, ()>> {
    if args.first().is_none_or(|arg| arg != FLAG) {
        return None;
    }
    match args {
        [_, value] if value == "standby" => Some(Ok("standby")),
        [_, value] if value == "working_sets" => Some(Ok("working_sets")),
        _ => Some(Err(())),
    }
}
fn run_with(
    action: &str,
    elevated: bool,
    direct: impl FnOnce(&str) -> Result<(), String>,
    request: impl FnOnce(&str) -> Result<(), String>,
) -> Result<(), String> {
    if !valid_action(action) {
        return Err("Unknown memory cleanup action".into());
    }
    if elevated {
        direct(action)
    } else {
        request(action)
    }
}
pub fn run(action: &str, owner: isize) -> Result<(), String> {
    let _lock = OPERATION
        .try_lock()
        .map_err(|_| "A memory cleanup action is already running".to_string())?;
    #[cfg(windows)]
    {
        run_with(action, elevated(), crate::memory_cleanup::clear, |a| {
            request_elevation(a, owner)
        })
    }
    #[cfg(not(windows))]
    {
        let _ = owner;
        run_with(action, true, crate::memory_cleanup::clear, |_| {
            Err("Windows only".into())
        })
    }
}
#[cfg(windows)]
fn elevated() -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE},
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    let mut token: HANDLE = std::ptr::null_mut();
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut info = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut length = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut info as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut length,
        );
        CloseHandle(token);
        ok != 0 && info.TokenIsElevated != 0
    }
}
#[cfg(windows)]
fn request_elevation(action: &str, owner: isize) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::{
            CloseHandle, ERROR_CANCELLED, GetLastError, HANDLE, RPC_E_CHANGED_MODE, WAIT_OBJECT_0,
        },
        System::{
            Com::{
                COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
            },
            Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
        },
        UI::{
            Shell::{
                SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
                ShellExecuteExW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    };
    struct Com(bool);
    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() }
            }
        }
    }
    struct Process(HANDLE);
    impl Drop for Process {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    let hr = unsafe {
        CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        )
    };
    if hr < 0 && hr != RPC_E_CHANGED_MODE {
        return Err(format!(
            "Could not initialize Windows shell (0x{:08X})",
            hr as u32
        ));
    }
    let _com = Com(hr >= 0);
    let executable =
        std::env::current_exe().map_err(|e| format!("Could not locate KUtilities: {e}"))?;
    let file: Vec<u16> = executable
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    // action has already been checked against the allowlist; no shell syntax is interpreted.
    let params: Vec<u16> = format!("{FLAG} {action}\0").encode_utf16().collect();
    let mut info = SHELLEXECUTEINFOW::default();
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    info.hwnd = owner as _;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = SW_SHOWNORMAL;
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        let error = unsafe { GetLastError() };
        return if error == ERROR_CANCELLED {
            Err("Administrator approval was cancelled".into())
        } else {
            Err(format!(
                "Could not start the administrator helper: {}",
                std::io::Error::from_raw_os_error(error as i32)
            ))
        };
    }
    if info.hProcess.is_null() {
        return Err("Windows did not return a helper process handle".into());
    }
    let process = Process(info.hProcess);
    if unsafe { WaitForSingleObject(process.0, INFINITE) } != WAIT_OBJECT_0 {
        return Err(format!(
            "Could not wait for memory cleanup: {}",
            std::io::Error::last_os_error()
        ));
    }
    let mut code = 0u32;
    if unsafe { GetExitCodeProcess(process.0, &mut code) } == 0 {
        return Err(format!(
            "Could not read memory cleanup result: {}",
            std::io::Error::last_os_error()
        ));
    }
    match code {
        0 => Ok(()),
        2 => Err("Invalid memory cleanup request".into()),
        _ => Err(
            "Windows rejected the elevated memory cleanup; check permissions and system policy"
                .into(),
        ),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn helper_accepts_only_exact_allowlisted_commands() {
        let args = |items: &[&str]| items.iter().map(OsString::from).collect::<Vec<_>>();
        assert_eq!(
            parse_helper_args(&args(&[FLAG, "standby"])),
            Some(Ok("standby"))
        );
        assert_eq!(
            parse_helper_args(&args(&[FLAG, "working_sets"])),
            Some(Ok("working_sets"))
        );
        assert_eq!(
            parse_helper_args(&args(&[FLAG, "standby", "extra"])),
            Some(Err(()))
        );
        assert_eq!(
            parse_helper_args(&args(&[FLAG, "standby & calc"])),
            Some(Err(()))
        );
        assert_eq!(parse_helper_args(&args(&[FLAG])), Some(Err(())));
        assert_eq!(parse_helper_args(&args(&["--verify-package"])), None);
    }
    #[test]
    fn dispatches_only_valid_actions_and_propagates_results() {
        use std::cell::Cell;
        let direct = Cell::new(0);
        let requested = Cell::new(0);
        let invoke = |action, elevated| {
            run_with(
                action,
                elevated,
                |_| {
                    direct.set(direct.get() + 1);
                    Ok(())
                },
                |_| {
                    requested.set(requested.get() + 1);
                    Err("cancelled".into())
                },
            )
        };
        assert_eq!(invoke("standby", true), Ok(()));
        assert_eq!(invoke("working_sets", false), Err("cancelled".into()));
        assert!(invoke("invalid", false).is_err());
        assert_eq!((direct.get(), requested.get()), (1, 1));
    }
}
