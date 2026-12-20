use std::sync::Mutex;
use tauri::{LogicalSize, PhysicalPosition, PhysicalSize, WebviewWindow};

#[derive(Clone, Copy)]
struct NormalBounds {
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    maximized: bool,
    always_on_top: bool,
    decorated: bool,
}
#[derive(Default)]
pub struct WindowMode {
    saved: Mutex<SavedWindow>,
}
#[derive(Default)]
struct SavedWindow {
    normal: Option<NormalBounds>,
    mini_position: Option<PhysicalPosition<i32>>,
}

#[tauri::command]
pub fn window_display_mode(
    window: WebviewWindow,
    state: tauri::State<'_, WindowMode>,
    mode: String,
    pinned: bool,
) -> Result<(), String> {
    let mut saved = state.saved.lock().map_err(|e| e.to_string())?;
    match mode.as_str() {
        "vertical" | "horizontal" => {
            if saved.normal.is_none() {
                saved.normal = Some(NormalBounds {
                    position: window.outer_position().map_err(|e| e.to_string())?,
                    size: window.inner_size().map_err(|e| e.to_string())?,
                    maximized: window.is_maximized().map_err(|e| e.to_string())?,
                    always_on_top: window.is_always_on_top().map_err(|e| e.to_string())?,
                    decorated: window.is_decorated().map_err(|e| e.to_string())?,
                });
            }
            if window.is_maximized().map_err(|e| e.to_string())? {
                window.unmaximize().map_err(|e| e.to_string())?;
            }
            if window.is_decorated().map_err(|e| e.to_string())? {
                window.set_decorations(false).map_err(|e| e.to_string())?;
            }
            window
                .set_min_size(Some(LogicalSize::new(72.0, 56.0)))
                .map_err(|e| e.to_string())?;
            // Keep the compact strip inside the monitor work area.
            let pos = match saved.mini_position.take() {
                Some(pos) => pos,
                None => window.outer_position().map_err(|e| e.to_string())?,
            };
            let monitor = window
                .available_monitors()
                .map_err(|e| e.to_string())?
                .into_iter()
                .find(|monitor| {
                    let area = monitor.work_area();
                    (pos.x as i64) >= area.position.x as i64
                        && (pos.y as i64) >= area.position.y as i64
                        && (pos.x as i64) < area.position.x as i64 + area.size.width as i64
                        && (pos.y as i64) < area.position.y as i64 + area.size.height as i64
                })
                .or(window.current_monitor().map_err(|e| e.to_string())?);
            let scale = monitor
                .as_ref()
                .map(|m| m.scale_factor())
                .unwrap_or(window.scale_factor().map_err(|e| e.to_string())?);
            let (width, height): (f64, f64) = if mode == "vertical" {
                (76.0, 650.0)
            } else {
                (890.0, 58.0)
            };
            let (width, height) = if let Some(ref monitor) = monitor {
                let area = monitor.work_area();
                (
                    width.min((area.size.width as f64 / scale - 4.0).max(72.0)),
                    height.min((area.size.height as f64 / scale - 4.0).max(56.0)),
                )
            } else {
                (width, height)
            };
            window
                .set_size(LogicalSize::new(width, height))
                .map_err(|e| e.to_string())?;
            if let Some(monitor) = monitor {
                let area = monitor.work_area();
                let max_x = (area.position.x as i64 + area.size.width as i64
                    - (width * scale).ceil() as i64)
                    .max(area.position.x as i64);
                let max_y = (area.position.y as i64 + area.size.height as i64
                    - (height * scale).ceil() as i64)
                    .max(area.position.y as i64);
                let x = (pos.x as i64).clamp(area.position.x as i64, max_x) as i32;
                let y = (pos.y as i64).clamp(area.position.y as i64, max_y) as i32;
                window
                    .set_position(PhysicalPosition::new(x, y))
                    .map_err(|e| e.to_string())?;
            }
            window
                .set_always_on_top(pinned)
                .map_err(|e| e.to_string())?;
        }
        "expanded" | "normal" => {
            if let Some(bounds) = saved.normal {
                if mode == "expanded" {
                    saved.mini_position = Some(window.outer_position().map_err(|e| e.to_string())?);
                }
                window
                    .set_always_on_top(bounds.always_on_top)
                    .map_err(|e| e.to_string())?;
                window
                    .set_decorations(bounds.decorated)
                    .map_err(|e| e.to_string())?;
                window
                    .set_min_size(Some(LogicalSize::new(720.0, 600.0)))
                    .map_err(|e| e.to_string())?;
                window.set_size(bounds.size).map_err(|e| e.to_string())?;
                window
                    .set_position(bounds.position)
                    .map_err(|e| e.to_string())?;
                if bounds.maximized {
                    window.maximize().map_err(|e| e.to_string())?;
                }
                if mode == "normal" {
                    saved.normal = None;
                    saved.mini_position = None;
                }
            }
        }
        _ => return Err("Unknown window mode".into()),
    }
    Ok(())
}

#[tauri::command]
pub fn window_set_pin(window: WebviewWindow, pinned: bool) -> Result<(), String> {
    window.set_always_on_top(pinned).map_err(|e| e.to_string())
}
