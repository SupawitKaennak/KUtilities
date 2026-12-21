use std::sync::Mutex;
use tauri::{LogicalSize, PhysicalPosition, PhysicalSize, WebviewWindow};

#[derive(Clone, Copy)]
struct NormalBounds {
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    maximized: bool,
    always_on_top: bool,
    decorated: bool,
    resizable: bool,
    maximizable: bool,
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

fn vertical_preferred_height(item_count: u32) -> f64 {
    // Each tool gets a full-size row, with room for the brand and window controls.
    188.0 + f64::from(item_count.min(100)) * 42.0
}

fn popup_position(pos: PhysicalPosition<i32>, strip: PhysicalSize<u32>, popup: PhysicalSize<u32>, origin: PhysicalPosition<i32>, area: PhysicalSize<u32>, vertical: bool, gap: i64) -> PhysicalPosition<i32> {
    let (left,top)=(origin.x as i64,origin.y as i64);
    let (right,bottom)=(left+area.width as i64,top+area.height as i64);
    let (px,py)=(pos.x as i64,pos.y as i64);
    let (w,h)=(popup.width as i64,popup.height as i64);
    let (x,y)=if vertical {
        let right_of=px+strip.width as i64+gap;
        (if right_of+w<=right {right_of} else {px-w-gap},py)
    } else {
        let below=py+strip.height as i64+gap;
        (px,if below+h<=bottom {below} else {py-h-gap})
    };
    PhysicalPosition::new(x.clamp(left,(right-w).max(left)) as i32,y.clamp(top,(bottom-h).max(top)) as i32)
}

#[tauri::command]
pub fn window_display_mode(
    window: WebviewWindow,
    state: tauri::State<'_, WindowMode>,
    mode: String,
    pinned: bool,
    item_count: Option<u32>,
    popup_wide: Option<bool>,
    anchor_mode: Option<String>,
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
                    resizable: window.is_resizable().map_err(|e| e.to_string())?,
                    maximizable: window.is_maximizable().map_err(|e| e.to_string())?,
                });
            }
            if window.is_maximized().map_err(|e| e.to_string())? {
                window.unmaximize().map_err(|e| e.to_string())?;
            }
            if window.is_decorated().map_err(|e| e.to_string())? {
                window.set_decorations(false).map_err(|e| e.to_string())?;
            }
            // Mini bars are fixed-size tools, not resizable/maximizable windows.
            window.set_maximizable(false).map_err(|e| e.to_string())?;
            window.set_resizable(false).map_err(|e| e.to_string())?;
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
                (76.0, vertical_preferred_height(item_count.unwrap_or(14)))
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
        "popup" => {
            if saved.normal.is_none() { return Err("Mini toolbar is not active".into()); }
            let pos = window.outer_position().map_err(|e| e.to_string())?;
            let strip = window.outer_size().map_err(|e| e.to_string())?;
            let monitor = window.available_monitors().map_err(|e| e.to_string())?.into_iter().find(|m| {
                let area=m.work_area();
                (pos.x as i64) >= area.position.x as i64 && (pos.y as i64) >= area.position.y as i64
                    && (pos.x as i64) < area.position.x as i64 + area.size.width as i64
                    && (pos.y as i64) < area.position.y as i64 + area.size.height as i64
            }).or(window.current_monitor().map_err(|e| e.to_string())?);
            let scale=monitor.as_ref().map(|m|m.scale_factor()).unwrap_or(window.scale_factor().map_err(|e|e.to_string())?);
            let requested_width: f64=if popup_wide.unwrap_or(false) { 1200.0 } else { 560.0 };
            let (width,height)=if let Some(ref m)=monitor {
                let area=m.work_area();
                (requested_width.min((area.size.width as f64/scale-4.0).max(72.0)),800.0_f64.min((area.size.height as f64/scale-4.0).max(56.0)))
            } else { (requested_width,800.0) };
            let popup_pos=monitor.as_ref().map(|m| {
                let area=m.work_area();
                popup_position(pos,strip,PhysicalSize::new((width*scale).ceil() as u32,(height*scale).ceil() as u32),
                    area.position,area.size,anchor_mode.as_deref()==Some("vertical"),(8.0*scale).round() as i64)
            });
            saved.mini_position=Some(pos);
            window.set_resizable(true).map_err(|e|e.to_string())?;
            window.set_maximizable(false).map_err(|e|e.to_string())?;
            window.set_min_size(Some(LogicalSize::new(width.min(360.0),height.min(260.0)))).map_err(|e|e.to_string())?;
            window.set_size(LogicalSize::new(width,height)).map_err(|e|e.to_string())?;
            if let Some(position)=popup_pos { window.set_position(position).map_err(|e|e.to_string())?; }
            window.set_always_on_top(pinned).map_err(|e|e.to_string())?;
        }
        "expanded" | "normal" => {
            if let Some(bounds) = saved.normal {
                if mode == "expanded" {
                    saved.mini_position = Some(window.outer_position().map_err(|e| e.to_string())?);
                }
                window.set_resizable(bounds.resizable).map_err(|e| e.to_string())?;
                window.set_maximizable(bounds.maximizable).map_err(|e| e.to_string())?;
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

#[cfg(test)]
mod tests {
    use super::{vertical_preferred_height,popup_position};
    use tauri::{PhysicalPosition,PhysicalSize};
    #[test]
    fn popup_is_placed_next_to_toolbar_and_stays_inside_monitor() {
        let origin=PhysicalPosition::new(-1920,0);let area=PhysicalSize::new(1920,1040);
        let strip=PhysicalSize::new(76,700);let popup=PhysicalSize::new(560,800);
        assert_eq!(popup_position(PhysicalPosition::new(-1800,100),strip,popup,origin,area,true,8),PhysicalPosition::new(-1716,100));
        assert_eq!(popup_position(PhysicalPosition::new(-100,500),strip,popup,origin,area,true,8),PhysicalPosition::new(-668,240));
        assert_eq!(popup_position(PhysicalPosition::new(-1800,950),PhysicalSize::new(800,58),popup,origin,area,false,8),PhysicalPosition::new(-1800,142));
    }
    #[test]
    fn vertical_height_accounts_for_all_tools_and_limits_untrusted_counts() {
        assert_eq!(vertical_preferred_height(14), 776.0);
        assert_eq!(vertical_preferred_height(15), 818.0);
        assert_eq!(vertical_preferred_height(u32::MAX), vertical_preferred_height(100));
    }
}
