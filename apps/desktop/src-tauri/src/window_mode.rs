use std::sync::Mutex;
use tauri::{LogicalSize, PhysicalPosition, PhysicalSize, WebviewWindow, window::Color};

const NORMAL_BACKGROUND:Color=Color(11,11,11,255);
const WHEEL_BACKGROUND:Color=Color(0,0,0,0);

fn set_window_background(window:&WebviewWindow,color:Color)->Result<(),String>{
    window.set_background_color(Some(color)).map_err(|e|e.to_string())
}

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
    wheel_open: bool,
    wheel_anchor: Option<WheelAnchor>,
}
#[derive(Clone,Copy)]
struct WheelAnchor { collapsed:PhysicalPosition<i32>, expanded:PhysicalPosition<i32> }
fn moved_anchor(anchor:WheelAnchor,current:PhysicalPosition<i32>)->PhysicalPosition<i32>{
    let x=anchor.collapsed.x as i64+current.x as i64-anchor.expanded.x as i64;
    let y=anchor.collapsed.y as i64+current.y as i64-anchor.expanded.y as i64;
    PhysicalPosition::new(x.clamp(i32::MIN as i64,i32::MAX as i64) as i32,y.clamp(i32::MIN as i64,i32::MAX as i64) as i32)
}
fn set_wheel_shadow(window:&WebviewWindow,enabled:bool){
    #[cfg(target_os="windows")] let _=window.set_shadow(enabled);
    #[cfg(not(target_os="windows"))] let _=(window,enabled);
}

// Move and resize together so the compact icon is never painted in the
// enlarged window at the old position between two separate operations.
fn set_wheel_bounds(window:&WebviewWindow,position:PhysicalPosition<i32>,size:PhysicalSize<u32>)->Result<(),String>{
    #[cfg(windows)] {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos,SWP_NOACTIVATE,SWP_NOZORDER};
        let hwnd=window.hwnd().map_err(|e|e.to_string())?.0 as _;
        let width=i32::try_from(size.width).map_err(|_|"Window width is too large")?;
        let height=i32::try_from(size.height).map_err(|_|"Window height is too large")?;
        let result=unsafe{SetWindowPos(hwnd,std::ptr::null_mut(),position.x,position.y,width,height,SWP_NOACTIVATE|SWP_NOZORDER)};
        if result==0{return Err(format!("Could not update wheel bounds: {}",std::io::Error::last_os_error()))}
        Ok(())
    }
    #[cfg(not(windows))] {
        window.set_size(size).map_err(|e|e.to_string())?;
        window.set_position(position).map_err(|e|e.to_string())
    }
}
fn wheel_position(pos:PhysicalPosition<i32>,old_size:PhysicalSize<u32>,area:PhysicalPosition<i32>,bounds:PhysicalSize<u32>,size:i64)->PhysicalPosition<i32>{
    let left=area.x as i64;let top=area.y as i64;
    let x=(pos.x as i64+old_size.width as i64/2-size/2).clamp(left,(left+bounds.width as i64-size).max(left));
    let y=(pos.y as i64+old_size.height as i64/2-size/2).clamp(top,(top+bounds.height as i64-size).max(top));
    PhysicalPosition::new(x as i32,y as i32)
}

fn popup_position(popup:PhysicalSize<u32>,origin:PhysicalPosition<i32>,area:PhysicalSize<u32>)->PhysicalPosition<i32> {
    // Center inside the monitor's work area, even for negative monitor coordinates.
    let x=origin.x as i64+i64::from(area.width.saturating_sub(popup.width))/2;
    let y=origin.y as i64+i64::from(area.height.saturating_sub(popup.height))/2;
    PhysicalPosition::new(x as i32,y as i32)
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
    let _ = (item_count,anchor_mode);
    let mut saved = state.saved.lock().map_err(|e| e.to_string())?;
    match mode.as_str() {
        "vertical" | "horizontal" => {
            // Startup and ordinary windows have an opaque backing; only the wheel needs alpha.
            set_window_background(&window,WHEEL_BACKGROUND)?;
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
            // On Windows an undecorated window with shadow has a visible 1px frame.
            set_wheel_shadow(&window,false);
            // Mini bars are fixed-size tools, not resizable/maximizable windows.
            window.set_maximizable(false).map_err(|e| e.to_string())?;
            window.set_resizable(false).map_err(|e| e.to_string())?;
            window
                .set_min_size(Some(LogicalSize::new(72.0, 56.0)))
                .map_err(|e| e.to_string())?;
            // Keep the compact strip inside the monitor work area.
            let collapsed_position = if saved.wheel_open {
                let p=window.outer_position().map_err(|e|e.to_string())?;
                saved.wheel_anchor.take().map(|anchor|moved_anchor(anchor,p))
            } else {None};
            saved.wheel_open=false;
            let pos = match saved.mini_position.take().or(collapsed_position) {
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
            let (width, height): (f64, f64) = (72.0, 72.0);
            let (width, height) = if let Some(ref monitor) = monitor {
                let area = monitor.work_area();
                (
                    width.min((area.size.width as f64 / scale - 4.0).max(72.0)),
                    height.min((area.size.height as f64 / scale - 4.0).max(56.0)),
                )
            } else {
                (width, height)
            };
            let destination = if let Some(monitor) = monitor {
                let area = monitor.work_area();
                let max_x = (area.position.x as i64 + area.size.width as i64
                    - (width * scale).ceil() as i64)
                    .max(area.position.x as i64);
                let max_y = (area.position.y as i64 + area.size.height as i64
                    - (height * scale).ceil() as i64)
                    .max(area.position.y as i64);
                let x = (pos.x as i64).clamp(area.position.x as i64, max_x) as i32;
                let y = (pos.y as i64).clamp(area.position.y as i64, max_y) as i32;
                PhysicalPosition::new(x, y)
            } else { pos };
            set_wheel_bounds(&window,destination,PhysicalSize::new((width*scale).ceil() as u32,(height*scale).ceil() as u32))?;
            window
                .set_always_on_top(pinned)
                .map_err(|e| e.to_string())?;
        }
        "wheel_open" => {
            if saved.normal.is_none() || saved.wheel_open {return Err("Wheel is not collapsed".into())}
            let pos=window.outer_position().map_err(|e|e.to_string())?;
            let old_size=window.outer_size().map_err(|e|e.to_string())?;
            let monitor=window.current_monitor().map_err(|e|e.to_string())?.ok_or("No monitor")?;
            let area=monitor.work_area();let scale=monitor.scale_factor();
            let size=600.0_f64.min((area.size.width as f64/scale-4.0).max(72.0)).min((area.size.height as f64/scale-4.0).max(72.0));
            let physical=(size*scale).round() as i64;
            let destination=wheel_position(pos,old_size,area.position,area.size,physical);
            set_wheel_bounds(&window,destination,PhysicalSize::new(physical as u32,physical as u32))?;
            let expanded=window.outer_position().map_err(|e|e.to_string())?;
            saved.wheel_anchor=Some(WheelAnchor{collapsed:pos,expanded});
            saved.wheel_open=true;
        }
        "popup" => {
            if saved.normal.is_none() { return Err("Mini toolbar is not active".into()); }
            set_window_background(&window,NORMAL_BACKGROUND)?;
            let pos = window.outer_position().map_err(|e| e.to_string())?;
            let anchor_pos=if saved.wheel_open {saved.wheel_anchor.take().map(|anchor|moved_anchor(anchor,pos)).unwrap_or(pos)}else{pos};
            let offset=(36.0*window.scale_factor().map_err(|e|e.to_string())?).round() as i64;
            let anchor_center=(anchor_pos.x as i64+offset,anchor_pos.y as i64+offset);
            let monitor = window.available_monitors().map_err(|e| e.to_string())?.into_iter().find(|m| {
                let area=m.work_area();
                anchor_center.0 >= area.position.x as i64 && anchor_center.1 >= area.position.y as i64
                    && anchor_center.0 < area.position.x as i64 + area.size.width as i64
                    && anchor_center.1 < area.position.y as i64 + area.size.height as i64
            }).or(window.current_monitor().map_err(|e| e.to_string())?);
            let scale=monitor.as_ref().map(|m|m.scale_factor()).unwrap_or(window.scale_factor().map_err(|e|e.to_string())?);
            let requested_width: f64=if popup_wide.unwrap_or(false) { 1200.0 } else { 560.0 };
            let (width,height)=if let Some(ref m)=monitor {
                let area=m.work_area();
                (requested_width.min((area.size.width as f64/scale-4.0).max(72.0)),800.0_f64.min((area.size.height as f64/scale-4.0).max(56.0)))
            } else { (requested_width,800.0) };
            let popup_pos=monitor.as_ref().map(|m| {
                let area=m.work_area();
                popup_position(PhysicalSize::new((width*scale).ceil() as u32,(height*scale).ceil() as u32),area.position,area.size)
            });
            saved.mini_position=Some(anchor_pos);
            saved.wheel_open=false;
            set_wheel_shadow(&window,true);
            window.set_resizable(true).map_err(|e|e.to_string())?;
            window.set_maximizable(false).map_err(|e|e.to_string())?;
            window.set_min_size(Some(LogicalSize::new(width.min(360.0),height.min(260.0)))).map_err(|e|e.to_string())?;
            window.set_size(LogicalSize::new(width,height)).map_err(|e|e.to_string())?;
            if let Some(position)=popup_pos { window.set_position(position).map_err(|e|e.to_string())?; }
            window.set_always_on_top(pinned).map_err(|e|e.to_string())?;
        }
        "expanded" | "normal" => {
            if let Some(bounds) = saved.normal {
                set_window_background(&window,NORMAL_BACKGROUND)?;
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
                set_wheel_shadow(&window,true);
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
                    saved.wheel_open=false;
                    saved.wheel_anchor=None;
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
    use super::{popup_position,wheel_position,moved_anchor,WheelAnchor};
    use tauri::{PhysicalPosition,PhysicalSize};
    #[test]
    fn popup_is_centered_in_work_area_on_any_monitor() {
        let origin=PhysicalPosition::new(-1920,0);let area=PhysicalSize::new(1920,1040);
        assert_eq!(popup_position(PhysicalSize::new(560,800),origin,area),PhysicalPosition::new(-1240,120));
        assert_eq!(popup_position(PhysicalSize::new(1200,800),origin,area),PhysicalPosition::new(-1560,120));
        assert_eq!(popup_position(PhysicalSize::new(2000,1200),origin,area),origin);
        assert_eq!(popup_position(PhysicalSize::new(700,500),PhysicalPosition::new(0,-1080),PhysicalSize::new(1920,1080)),PhysicalPosition::new(610,-790));
    }
    #[test]
    fn wheel_stays_inside_monitor_and_tracks_icon_centre(){
        let origin=PhysicalPosition::new(-1920,0);let area=PhysicalSize::new(1920,1040);let icon=PhysicalSize::new(72,72);
        assert_eq!(wheel_position(PhysicalPosition::new(-1000,400),icon,origin,area,600),PhysicalPosition::new(-1264,136));
        assert_eq!(wheel_position(PhysicalPosition::new(-1900,10),icon,origin,area,600),PhysicalPosition::new(-1920,0));
        assert_eq!(wheel_position(PhysicalPosition::new(-80,950),icon,origin,area,600),PhysicalPosition::new(-600,440));
    }
    #[test]
    fn repeated_open_close_preserves_anchor_and_follows_drag(){
        let original=PhysicalPosition::new(-1234,380);let expanded=PhysicalPosition::new(-1500,120);
        let anchor=WheelAnchor{collapsed:original,expanded};
        for _ in 0..100 {assert_eq!(moved_anchor(anchor,expanded),original)}
        assert_eq!(moved_anchor(anchor,PhysicalPosition::new(-1460,103)),PhysicalPosition::new(-1194,363));
    }
}
