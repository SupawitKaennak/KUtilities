use std::sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex};
use std::thread::JoinHandle;

#[cfg(windows)]
fn should_capture(last:Option<u32>,current:u32)->bool {current!=0 && last!=Some(current)}
#[derive(Default)]
pub struct ClipboardWatcher {
    enabled: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
    error: Arc<Mutex<Option<String>>>,
}
impl ClipboardWatcher {
    pub fn enabled(&self) -> bool { self.enabled.load(Ordering::Acquire) }
    fn status(&self) -> Result<WatchStatus,String> {Ok(WatchStatus{enabled:self.enabled(),error:self.error.lock().map_err(|e|e.to_string())?.clone()})}
    pub fn stop(&self) -> Result<(), String> {
        self.enabled.store(false, Ordering::Release);
        if let Some(handle) = self.worker.lock().map_err(|e| e.to_string())?.take() {
            handle.join().map_err(|_| "หยุดการติดตาม Clipboard ไม่สำเร็จ".to_string())?;
        }
        Ok(())
    }
    fn start(&self, path: std::path::PathBuf) -> Result<(), String> {
        if self.enabled() { return Ok(()); }
        let mut worker = self.worker.lock().map_err(|e| e.to_string())?;
        if let Some(old) = worker.take() { let _ = old.join(); }
        *self.error.lock().map_err(|e|e.to_string())?=None;
        self.enabled.store(true, Ordering::Release);
        let enabled = self.enabled.clone();
        let error = self.error.clone();
        *worker = Some(std::thread::spawn(move || {
            #[cfg(windows)] let mut last_sequence=None;
            while enabled.load(Ordering::Acquire) {
                #[cfg(windows)] let sequence=unsafe{windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber()};
                #[cfg(windows)] let should_capture=should_capture(last_sequence,sequence);
                #[cfg(windows)] if sequence==0 {if let Ok(mut value)=error.lock(){*value=Some("Cannot read the Windows clipboard sequence".into())}}
                #[cfg(not(windows))] let should_capture=true;
                if should_capture {
                    match kutilities_clipboard::history::capture(&path) {
                        Ok(_) => {
                            #[cfg(windows)] {last_sequence=Some(sequence);}
                            if let Ok(mut value)=error.lock(){*value=None}
                        }
                        Err(message)=>{if let Ok(mut value)=error.lock(){*value=Some(message)}}
                    }
                }
                for _ in 0..12 {
                    if !enabled.load(Ordering::Acquire) { break; }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
        }));
        Ok(())
    }
}
#[derive(serde::Serialize)]
pub struct WatchStatus {enabled:bool,error:Option<String>}
#[tauri::command]
pub fn clipboard_watch_status(watcher:tauri::State<'_, ClipboardWatcher>)->Result<WatchStatus,String>{watcher.status()}
#[tauri::command]
pub fn clipboard_watch_set(enabled: bool, app: tauri::AppHandle, watcher: tauri::State<'_, ClipboardWatcher>) -> Result<(), String> {
    if enabled { watcher.start(crate::utilities::clipboard::history_path(&app)?) } else { watcher.stop() }
}

#[cfg(all(test,windows))]
mod tests {
 use super::should_capture;
 #[test]
 fn captures_only_new_valid_clipboard_sequences(){
  assert!(!should_capture(None,0));assert!(should_capture(None,5));assert!(!should_capture(Some(5),5));assert!(should_capture(Some(5),6));
 }
}
