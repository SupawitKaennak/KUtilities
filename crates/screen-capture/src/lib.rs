//! Explicit screen-region capture without changing the clipboard.
use std::sync::atomic::{AtomicBool, Ordering};

const MAX_PIXELS: u64 = 16_000_000;
const MAX_PNG: usize = 24 * 1024 * 1024;

#[derive(Default)]
pub struct Cancellation(AtomicBool);
impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}
#[derive(Clone)]
pub struct Captured {
    pub rect: Rect,
    pub png: Vec<u8>,
}
impl std::fmt::Debug for Captured {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Captured")
            .field("rect", &self.rect)
            .field("png", &"[REDACTED]")
            .finish()
    }
}

/// Convert two points relative to the virtual desktop into physical coordinates.
pub fn selection(desktop: Rect, a: (i32, i32), b: (i32, i32)) -> Result<Rect, String> {
    if desktop.width == 0
        || desktop.height == 0
        || desktop.width > i32::MAX as u32
        || desktop.height > i32::MAX as u32
    {
        return Err("Invalid desktop geometry".into());
    }
    let (w, h) = (desktop.width as i32, desktop.height as i32);
    let left = a.0.min(b.0).clamp(0, w);
    let right = a.0.max(b.0).clamp(0, w);
    let top = a.1.min(b.1).clamp(0, h);
    let bottom = a.1.max(b.1).clamp(0, h);
    let width = (right - left) as u32;
    let height = (bottom - top) as u32;
    if width < 8 || height < 8 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("Select an area from 8 × 8 pixels up to 16 megapixels".into());
    }
    let x = i32::try_from(i64::from(desktop.x) + i64::from(left))
        .map_err(|_| "Invalid screen position")?;
    let y = i32::try_from(i64::from(desktop.y) + i64::from(top))
        .map_err(|_| "Invalid screen position")?;
    Ok(Rect {
        x,
        y,
        width,
        height,
    })
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::select_and_capture;
#[cfg(windows)]
pub mod overlay;
#[cfg(not(windows))]
pub mod overlay {
    use super::Rect;
    use std::sync::Arc;
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Event {
        Close,
        Retry,
    }
    pub struct Handle;
    impl Handle {
        pub fn stop(&self) {}
        pub fn alive(&self) -> bool {
            false
        }
        pub fn poll(&self) -> Option<Event> {
            None
        }
    }
    pub fn start(_: Rect, _: Vec<u8>, _: Arc<crate::Cancellation>) -> Result<Arc<Handle>, String> {
        Err("Screen overlay is supported on Windows only".into())
    }
}
#[cfg(not(windows))]
pub fn select_and_capture(_: std::sync::Arc<Cancellation>) -> Result<Option<Captured>, String> {
    Err("Screen selection is supported on Windows only".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_handles_reverse_drag_and_negative_monitors() {
        let desktop = Rect {
            x: -1920,
            y: -200,
            width: 3840,
            height: 1280,
        };
        assert_eq!(
            selection(desktop, (2400, 900), (100, 100)).unwrap(),
            Rect {
                x: -1820,
                y: -100,
                width: 2300,
                height: 800
            }
        );
        assert_eq!(
            selection(desktop, (-50, -10), (4000, 1280)).unwrap(),
            Rect {
                x: -1920,
                y: -200,
                width: 3840,
                height: 1280
            }
        );
    }
    #[test]
    fn rejects_invalid_and_oversized_regions() {
        let desktop = Rect {
            x: 0,
            y: 0,
            width: 8000,
            height: 8000,
        };
        assert!(selection(desktop, (0, 0), (7, 50)).is_err());
        assert!(selection(desktop, (0, 0), (8000, 8000)).is_err());
        assert!(
            selection(
                Rect {
                    x: i32::MAX,
                    y: 0,
                    width: 100,
                    height: 100
                },
                (10, 0),
                (50, 20)
            )
            .is_err()
        );
    }
    #[test]
    fn cancellation_is_explicit_and_monotonic() {
        let token = Cancellation::default();
        assert!(!token.cancelled());
        token.cancel();
        assert!(token.cancelled());
    }
}
