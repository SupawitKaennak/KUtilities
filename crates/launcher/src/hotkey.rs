//! Explicitly enabled global shortcut. Drop unregisters the Windows hotkey.
#[cfg(windows)]
mod platform {
    use std::{
        sync::mpsc,
        thread::{self, JoinHandle},
        time::Duration,
    };
    use windows_sys::Win32::{
        System::Threading::GetCurrentThreadId,
        UI::{
            Input::KeyboardAndMouse::{
                MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey, VK_SPACE,
            },
            WindowsAndMessaging::{
                GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_HOTKEY, WM_QUIT,
            },
        },
    };
    pub struct Listener {
        id: u32,
        thread: Option<JoinHandle<()>>,
        events: mpsc::Receiver<()>,
    }
    impl Listener {
        pub fn start(ignore_input: impl Fn() -> bool + Send + 'static) -> Result<Self, String> {
            let (ready_tx, ready_rx) = mpsc::sync_channel(1);
            let (event_tx, event_rx) = mpsc::sync_channel(1);
            let thread = thread::Builder::new()
                .name("kutilities-launcher-hotkey".into())
                .spawn(move || unsafe {
                    let mut message = MSG::default();
                    PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
                    if RegisterHotKey(
                        std::ptr::null_mut(),
                        1,
                        MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                        VK_SPACE as u32,
                    ) == 0
                    {
                        let _ =
                            ready_tx
                                .send(Err("Ctrl + Shift + Space is already in use or unavailable"
                                    .to_string()));
                        return;
                    }
                    if ready_tx.send(Ok(GetCurrentThreadId())).is_ok() {
                        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                            if message.message == WM_HOTKEY
                                && message.wParam == 1
                                && !ignore_input()
                            {
                                let _ = event_tx.try_send(());
                            }
                        }
                    }
                    UnregisterHotKey(std::ptr::null_mut(), 1);
                })
                .map_err(|e| format!("Cannot start launcher shortcut: {e}"))?;
            match ready_rx.recv_timeout(Duration::from_secs(3)) {
                Ok(Ok(id)) => Ok(Self {
                    id,
                    thread: Some(thread),
                    events: event_rx,
                }),
                Ok(Err(error)) => {
                    let _ = thread.join();
                    Err(error)
                }
                Err(error) => Err(format!("Launcher shortcut did not start: {error}")),
            }
        }
        pub fn running(&self) -> bool {
            self.thread
                .as_ref()
                .is_some_and(|thread| !thread.is_finished())
        }
        pub fn take_event(&self) -> bool {
            let mut active = false;
            while self.events.try_recv().is_ok() {
                active = true
            }
            active
        }
        pub fn stop(&mut self) -> Result<(), String> {
            if let Some(thread) = self.thread.as_ref() {
                if !thread.is_finished()
                    && unsafe { PostThreadMessageW(self.id, WM_QUIT, 0, 0) } == 0
                {
                    return Err(format!(
                        "Cannot stop launcher shortcut: {}",
                        std::io::Error::last_os_error()
                    ));
                }
            }
            if let Some(thread) = self.thread.take() {
                thread
                    .join()
                    .map_err(|_| "Launcher shortcut listener failed".to_string())?;
            }
            Ok(())
        }
    }
    impl Drop for Listener {
        fn drop(&mut self) {
            let _ = self.stop();
        }
    }
}
#[cfg(not(windows))]
mod platform {
    pub struct Listener;
    impl Listener {
        pub fn start(_ignore_input: impl Fn() -> bool + Send + 'static) -> Result<Self, String> {
            Err("Global shortcut requires Windows".into())
        }
        pub fn running(&self) -> bool {
            false
        }
        pub fn take_event(&self) -> bool {
            false
        }
        pub fn stop(&mut self) -> Result<(), String> {
            Ok(())
        }
    }
}
pub use platform::Listener;
