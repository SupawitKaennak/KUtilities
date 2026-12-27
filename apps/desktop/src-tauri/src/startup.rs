use std::sync::{Arc,atomic::{AtomicBool,Ordering}};
use tauri::{Manager,WebviewWindow};

#[derive(Default)]
pub struct StartupState { ready:Arc<AtomicBool> }

/// Reveal only after the main React tree has committed; other windows manage their own visibility.
#[tauri::command]
pub fn reveal_main_window(window:WebviewWindow,state:tauri::State<'_,StartupState>)->Result<(),String>{
    if window.label()!="main" {return Err("Only the main window can signal startup".into())}
    if state.ready.swap(true,Ordering::AcqRel) {return Ok(())}
    if let Err(error)=window.show(){state.ready.store(false,Ordering::Release);return Err(error.to_string())}
    let _=window.set_focus();
    Ok(())
}

/// Avoid leaving an invisible process behind if the frontend never starts.
pub fn start_watchdog(app:tauri::AppHandle){
    let ready=app.state::<StartupState>().ready.clone();
    std::thread::spawn(move||{
        std::thread::sleep(std::time::Duration::from_secs(30));
        if ready.load(Ordering::Acquire){return}
        #[cfg(windows)] {
            use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW,MB_OK,MB_ICONERROR,MB_SETFOREGROUND};
            let message:Vec<u16>="KUtilities could not load its interface. Please close this message and try again.\0".encode_utf16().collect();
            let title:Vec<u16>="KUtilities\0".encode_utf16().collect();
            // SAFETY: Both strings are NUL-terminated and remain alive for the duration of the call.
            unsafe {MessageBoxW(std::ptr::null_mut(),message.as_ptr(),title.as_ptr(),MB_OK|MB_ICONERROR|MB_SETFOREGROUND);}
        }
        if !ready.load(Ordering::Acquire){app.exit(1)}
    });
}
