//! Screen selection and temporary, click-through OCR translation overlays.
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tokio::sync::oneshot;

const SELECT_PREFIX: &str = "ocr-select-";
const IMAGE: &str = "ocr-overlay-image";
const CONTROLS: &str = "ocr-overlay-controls";
const MAX_PIXELS: u64 = 16_000_000;

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct ScreenRect { x: i32, y: i32, width: u32, height: u32 }

#[derive(serde::Serialize)]
pub struct CapturedRegion { image: String, rect: ScreenRect, session: u64 }

#[derive(serde::Deserialize)]
pub struct Selection { left:f64, top:f64, right:f64, bottom:f64 }

struct Pending { session:u64, monitors: Vec<ScreenRect>, sender: Option<oneshot::Sender<Option<ScreenRect>>> }
#[derive(Default)]
struct State { pending: Option<Pending>, rect: Option<ScreenRect>, image: Option<String>, status: String, session: u64 }
#[derive(Default)]
pub struct OverlayManager { state: Mutex<State> }
impl OverlayManager {
    pub(crate) fn active(&self)->bool { self.state.lock().map(|s|s.pending.is_some()||s.rect.is_some()).unwrap_or(false) }
    pub(crate) fn stop(&self,app:&tauri::AppHandle)->Result<(),String>{
        let (active,selection_session)={
            let mut state=self.state.lock().map_err(|_|"Overlay state unavailable")?;
            let active=state.pending.is_some()||state.rect.is_some();
            let selection_session=state.pending.as_ref().map(|pending|pending.session);
            if let Some(sender)=state.pending.as_mut().and_then(|pending|pending.sender.take()){let _=sender.send(None);}
            state.pending=None;state.session=state.session.wrapping_add(1);state.rect=None;state.image=None;state.status.clear();(active,selection_session)
        };
        if let Some(session)=selection_session{destroy_selectors(app,session);}
        if active {destroy_overlay(app);let _=app.emit_to("main","ocr-overlay-action","stop");}
        Ok(())
    }
}

fn require_main(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == "main" { Ok(()) } else { Err("Only the main window can manage OCR overlays".into()) }
}

fn selected_rect(monitor: ScreenRect, s: &Selection) -> Result<ScreenRect, String> {
    let values = [s.left, s.top, s.right, s.bottom];
    if values.iter().any(|v| !v.is_finite() || *v < 0.0 || *v > 1.0) || s.right <= s.left || s.bottom <= s.top {
        return Err("Invalid selection".into());
    }
    let left = (s.left * monitor.width as f64).floor() as u32;
    let top = (s.top * monitor.height as f64).floor() as u32;
    let right = ((s.right * monitor.width as f64).ceil() as u32).min(monitor.width);
    let bottom = ((s.bottom * monitor.height as f64).ceil() as u32).min(monitor.height);
    let width = right.saturating_sub(left); let height = bottom.saturating_sub(top);
    if width < 8 || height < 8 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("Select an area at least 8 × 8 pixels and no larger than 16 megapixels".into());
    }
    let x = i64::from(monitor.x) + i64::from(left);
    let y = i64::from(monitor.y) + i64::from(top);
    Ok(ScreenRect { x:i32::try_from(x).map_err(|_| "Invalid selection position")?, y:i32::try_from(y).map_err(|_| "Invalid selection position")?, width, height })
}

fn destroy_selectors(app: &tauri::AppHandle, session:u64) {
    let prefix=format!("{SELECT_PREFIX}{session}-");
    for (label, window) in app.webview_windows() {
        if label.starts_with(&prefix) { let _ = window.destroy(); }
    }
}
fn destroy_overlay(app: &tauri::AppHandle) {
    for label in [IMAGE, CONTROLS] { if let Some(window) = app.get_webview_window(label) { let _ = window.destroy(); } }
}
fn selector_cancel(manager: &OverlayManager,session:u64) {
    if let Ok(mut state) = manager.state.lock() {
        if let Some(sender) = state.pending.as_mut().filter(|pending|pending.session==session).and_then(|pending| pending.sender.take()) { let _ = sender.send(None); }
    }
}

#[tauri::command]
pub async fn ocr_overlay_capture(window:WebviewWindow, manager:tauri::State<'_,Arc<OverlayManager>>) -> Result<Option<CapturedRegion>,String> {
    require_main(&window)?;
    let monitors:Vec<ScreenRect>=window.available_monitors().map_err(|e|e.to_string())?.into_iter().map(|m|ScreenRect{x:m.position().x,y:m.position().y,width:m.size().width,height:m.size().height}).filter(|m|m.width>0&&m.height>0).collect();
    if monitors.is_empty() || monitors.len()>32 { return Err("No supported display available".into()); }
    let (sender,receiver)=oneshot::channel();
    let session={
        let mut state=manager.state.lock().map_err(|_|"Overlay state unavailable")?;
        if state.pending.is_some(){return Err("Screen selection is already active".into())}
        state.session=state.session.wrapping_add(1);
        state.rect=None;state.image=None;state.pending=Some(Pending{session:state.session,monitors:monitors.clone(),sender:Some(sender)});
        state.session
    };
    let app=window.app_handle().clone();
    let setup=(|| -> Result<(),String>{
        for (index,monitor) in monitors.iter().enumerate() {
            let label=format!("{SELECT_PREFIX}{session}-{index}");
            let selector=WebviewWindowBuilder::new(&app,&label,WebviewUrl::App("index.html?ocr-overlay=select".into()))
                .title("KUtilities screen selection").decorations(false).transparent(true).background_color(tauri::window::Color(0,0,0,0)).shadow(false)
                .resizable(false).skip_taskbar(true).always_on_top(true).visible(false).build().map_err(|e|e.to_string())?;
            selector.set_size(PhysicalSize::new(monitor.width,monitor.height)).map_err(|e|e.to_string())?;
            selector.set_position(PhysicalPosition::new(monitor.x,monitor.y)).map_err(|e|e.to_string())?;
            let manager=manager.inner().clone();
            selector.on_window_event(move |event| if matches!(event,tauri::WindowEvent::Destroyed) { selector_cancel(&manager,session); });
            selector.show().map_err(|e|e.to_string())?;
            if index+1==monitors.len(){let _=selector.set_focus();}
        }
        Ok(())
    })();
    if let Err(error)=setup {
        if let Ok(mut state)=manager.state.lock(){if state.pending.as_ref().is_some_and(|p|p.session==session){state.pending=None;}}
        destroy_selectors(&app,session);return Err(error)
    }
    let selected=match tokio::time::timeout(std::time::Duration::from_secs(120),receiver).await {
        Ok(value)=>value.map_err(|_|"Screen selection interrupted".to_string()),
        Err(_)=>Err("Screen selection timed out".into()),
    };
    if let Ok(mut state)=manager.state.lock(){if state.pending.as_ref().is_some_and(|p|p.session==session){state.pending=None;}}
    destroy_selectors(&app,session);
    let Some(rect)=selected? else{return Ok(None)};
    // Allow Windows to remove the selectors before reading desktop pixels.
    tokio::time::sleep(std::time::Duration::from_millis(180)).await;
    let image=tauri::async_runtime::spawn_blocking(move||capture_png(rect)).await.map_err(|e|e.to_string())??;
    {let mut state=manager.state.lock().map_err(|_|"Overlay state unavailable")?;if state.session!=session{return Err("Screen selection was cancelled".into())}state.rect=Some(rect);}
    Ok(Some(CapturedRegion{image,rect,session}))
}

#[tauri::command]
pub fn ocr_overlay_select(window:WebviewWindow, manager:tauri::State<'_,Arc<OverlayManager>>, selection:Selection)->Result<(),String>{
    let (session,index)=selector_id(window.label()).ok_or("Invalid selector")?;
    let mut state=manager.state.lock().map_err(|_|"Overlay state unavailable")?;
    let pending=state.pending.as_mut().ok_or("Selection is no longer active")?;
    if pending.session!=session{return Err("Selection is no longer active".into())}
    let rect=selected_rect(*pending.monitors.get(index).ok_or("Invalid monitor")?,&selection)?;
    pending.sender.take().ok_or("Selection already completed")?.send(Some(rect)).map_err(|_|"Selection interrupted".to_string())
}

#[tauri::command]
pub fn ocr_overlay_cancel_selection(window:WebviewWindow,manager:tauri::State<'_,Arc<OverlayManager>>)->Result<(),String>{
    let (session,_)=selector_id(window.label()).ok_or("Invalid selector")?;
    selector_cancel(&manager,session);Ok(())
}

fn selector_id(label:&str)->Option<(u64,usize)>{let (session,index)=label.strip_prefix(SELECT_PREFIX)?.split_once('-')?;Some((session.parse().ok()?,index.parse().ok()?))}

fn make_overlay(app:&tauri::AppHandle,label:&str,mode:&str)->Result<WebviewWindow,String>{
    let url=WebviewUrl::App(format!("index.html?ocr-overlay={mode}").into());
    WebviewWindowBuilder::new(app,label,url).title("KUtilities OCR Overlay").decorations(false).transparent(true).background_color(tauri::window::Color(0,0,0,0)).shadow(false).resizable(false).skip_taskbar(true).always_on_top(true).focused(false).focusable(mode!="image").visible(false).build().map_err(|e|e.to_string())
}

#[tauri::command]
pub async fn ocr_overlay_controls(window:WebviewWindow,manager:tauri::State<'_,Arc<OverlayManager>>,session:u64)->Result<(),String>{
    require_main(&window)?;
    let rect={let mut state=manager.state.lock().map_err(|_|"Overlay state unavailable")?;if state.session!=session{return Err("Overlay session ended".into())}state.status="processing".into();state.rect.ok_or("No captured region")?};
    let app=window.app_handle();destroy_overlay(app);
    let controls=make_overlay(app,CONTROLS,"controls")?;
    let handle=app.clone();
    controls.on_window_event(move |event| if let tauri::WindowEvent::CloseRequested{api,..}=event {
        api.prevent_close();let _=handle.emit_to("main","ocr-overlay-action","close");
    });
    // Place controls above the selected area when possible, otherwise just below its top edge.
    let monitor=window.available_monitors().map_err(|e|e.to_string())?.into_iter().find(|m|i64::from(rect.x)>=i64::from(m.position().x)&&i64::from(rect.x)<i64::from(m.position().x)+i64::from(m.size().width)&&i64::from(rect.y)>=i64::from(m.position().y)&&i64::from(rect.y)<i64::from(m.position().y)+i64::from(m.size().height)).ok_or("Display disconnected")?;
    let scale=monitor.scale_factor();let width=(260.0*scale).round() as u32;let height=(54.0*scale).round() as u32;
    let area=monitor.work_area();let left=i64::from(area.position.x);let top=i64::from(area.position.y);let right=left+i64::from(area.size.width);let bottom=top+i64::from(area.size.height);
    let x=i64::from(rect.x).clamp(left,(right-i64::from(width)).max(left));
    let preferred=i64::from(rect.y)-i64::from(height)-8;
    let y=if preferred>=top{preferred}else{i64::from(rect.y)+8}.clamp(top,(bottom-i64::from(height)).max(top));
    controls.set_size(PhysicalSize::new(width,height)).map_err(|e|e.to_string())?;
    controls.set_position(PhysicalPosition::new(x as i32,y as i32)).map_err(|e|e.to_string())?;
    controls.show().map_err(|e|e.to_string())?;Ok(())
}

#[tauri::command]
pub async fn ocr_overlay_show(window:WebviewWindow,manager:tauri::State<'_,Arc<OverlayManager>>,session:u64,image:String)->Result<(),String>{
    require_main(&window)?;
    if image.len()>48*1024*1024 || !image.starts_with("data:image/png;base64,"){return Err("Invalid overlay image".into())}
    let rect={let mut state=manager.state.lock().map_err(|_|"Overlay state unavailable")?;
        if state.session!=session{return Err("Overlay session ended".into())}
        let rect=state.rect.ok_or("No captured region")?;state.image=Some(image);rect};
    let app=window.app_handle();if let Some(old)=app.get_webview_window(IMAGE){let _=old.destroy();}
    let overlay=make_overlay(app,IMAGE,"image")?;
    if manager.state.lock().map_err(|_|"Overlay state unavailable")?.session!=session {let _=overlay.destroy();return Err("Overlay session ended".into())}
    overlay.set_size(PhysicalSize::new(rect.width,rect.height)).map_err(|e|e.to_string())?;
    overlay.set_position(PhysicalPosition::new(rect.x,rect.y)).map_err(|e|e.to_string())?;
    overlay.set_ignore_cursor_events(true).map_err(|e|e.to_string())?;
    overlay.show().map_err(|e|e.to_string())?;
    if manager.state.lock().map_err(|_|"Overlay state unavailable")?.session!=session {let _=overlay.destroy();return Err("Overlay session ended".into())}
    // Keep the controls above the click-through image.
    if let Some(controls)=app.get_webview_window(CONTROLS){let _=controls.set_always_on_top(true);}
    Ok(())
}

#[tauri::command]
pub fn ocr_overlay_image(window:WebviewWindow,manager:tauri::State<'_,Arc<OverlayManager>>)->Result<String,String>{
    if window.label()!=IMAGE{return Err("Invalid overlay window".into())}
    manager.state.lock().map_err(|_|"Overlay state unavailable")?.image.clone().ok_or("Overlay image unavailable".into())
}

#[tauri::command]
pub fn ocr_overlay_status(window:WebviewWindow,manager:tauri::State<'_,Arc<OverlayManager>>,session:u64,status:String)->Result<(),String>{
    require_main(&window)?;if status.len()>1024{return Err("Status is too long".into())}
    {let mut state=manager.state.lock().map_err(|_|"Overlay state unavailable")?;if state.session!=session{return Err("Overlay session ended".into())}state.status=status.clone();}
    if let Some(controls)=window.app_handle().get_webview_window(CONTROLS){let _=controls.emit("ocr-overlay-status",status);}
    Ok(())
}
#[tauri::command]
pub fn ocr_overlay_get_status(window:WebviewWindow,manager:tauri::State<'_,Arc<OverlayManager>>)->Result<String,String>{
    if window.label()!=CONTROLS{return Err("Invalid overlay window".into())}
    Ok(manager.state.lock().map_err(|_|"Overlay state unavailable")?.status.clone())
}
#[tauri::command]
pub fn ocr_overlay_action(window:WebviewWindow,action:String)->Result<(),String>{
    if window.label()!=CONTROLS||!matches!(action.as_str(),"close"|"retry"){return Err("Invalid overlay action".into())}
    window.app_handle().emit_to("main","ocr-overlay-action",action).map_err(|e|e.to_string())
}
#[tauri::command]
pub fn ocr_overlay_close(window:WebviewWindow,manager:tauri::State<'_,Arc<OverlayManager>>)->Result<(),String>{
    require_main(&window)?;
    {let mut state=manager.state.lock().map_err(|_|"Overlay state unavailable")?;state.session=state.session.wrapping_add(1);state.image=None;state.rect=None;state.status.clear();}
    destroy_overlay(window.app_handle());Ok(())
}

#[cfg(windows)]
fn capture_png(rect:ScreenRect)->Result<String,String>{
    use base64::Engine;
    use windows_sys::Win32::Graphics::Gdi::*;
    use std::{mem::size_of,ptr::null_mut};
    unsafe {
        let screen=GetDC(null_mut());if screen.is_null(){return Err("Unable to access the screen".into())}
        let dc=CreateCompatibleDC(screen);if dc.is_null(){ReleaseDC(null_mut(),screen);return Err("Unable to create capture context".into())}
        let bitmap=CreateCompatibleBitmap(screen,rect.width as i32,rect.height as i32);
        if bitmap.is_null(){DeleteDC(dc);ReleaseDC(null_mut(),screen);return Err("Unable to create capture bitmap".into())}
        let previous=SelectObject(dc,bitmap);
        let copied=BitBlt(dc,0,0,rect.width as i32,rect.height as i32,screen,rect.x,rect.y,SRCCOPY|CAPTUREBLT);
        SelectObject(dc,previous);
        let mut info:BITMAPINFO=std::mem::zeroed();info.bmiHeader.biSize=size_of::<BITMAPINFOHEADER>() as u32;info.bmiHeader.biWidth=rect.width as i32;info.bmiHeader.biHeight=-(rect.height as i32);info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;
        let mut pixels=vec![0u8;(rect.width as usize)*(rect.height as usize)*4];
        let rows=if copied!=0{GetDIBits(dc,bitmap,0,rect.height,pixels.as_mut_ptr().cast(),&mut info,DIB_RGB_COLORS)}else{0};
        DeleteObject(bitmap);DeleteDC(dc);ReleaseDC(null_mut(),screen);
        if rows!=rect.height as i32{return Err("Screen capture failed; protected or exclusive fullscreen content may not be capturable".into())}
        for px in pixels.chunks_exact_mut(4){px.swap(0,2);px[3]=255;}
        let image=image::RgbaImage::from_raw(rect.width,rect.height,pixels).ok_or("Invalid capture buffer")?;
        let mut out=std::io::Cursor::new(Vec::new());image::DynamicImage::ImageRgba8(image).write_to(&mut out,image::ImageFormat::Png).map_err(|e|e.to_string())?;
        let bytes=out.into_inner();if bytes.len()>24*1024*1024{return Err("Captured image exceeds 24 MB; select a smaller area".into())}
        Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
    }
}
#[cfg(not(windows))] fn capture_png(_:ScreenRect)->Result<String,String>{Err("Screen overlay is supported on Windows only".into())}

#[cfg(test)] mod tests {
 use super::*;
 #[test] fn selection_maps_negative_monitor_coordinates_and_clamps_edges(){let monitor=ScreenRect{x:-1920,y:-200,width:1920,height:1080};let rect=selected_rect(monitor,&Selection{left:0.25,top:0.1,right:0.75,bottom:0.6}).unwrap();assert_eq!((rect.x,rect.y,rect.width,rect.height),(-1440,-92,960,540));}
 #[test] fn rejects_invalid_small_or_oversized_regions(){let monitor=ScreenRect{x:0,y:0,width:8000,height:8000};assert!(selected_rect(monitor,&Selection{left:0.,top:0.,right:1.,bottom:1.}).is_err());assert!(selected_rect(monitor,&Selection{left:0.,top:0.,right:0.0001,bottom:0.0001}).is_err());assert!(selected_rect(monitor,&Selection{left:f64::NAN,top:0.,right:1.,bottom:1.}).is_err());assert!(selected_rect(monitor,&Selection{left:0.,top:0.,right:1.1,bottom:1.}).is_err());}
 #[test] fn stale_selector_does_not_cancel_a_new_session(){let manager=OverlayManager::default();let (sender,mut receiver)=oneshot::channel();manager.state.lock().unwrap().pending=Some(Pending{session:2,monitors:vec![],sender:Some(sender)});selector_cancel(&manager,1);assert!(matches!(receiver.try_recv(),Err(oneshot::error::TryRecvError::Empty)));selector_cancel(&manager,2);assert!(matches!(receiver.try_recv(),Ok(None)));assert_eq!(selector_id("ocr-select-23-2"),Some((23,2)));assert!(selector_id("ocr-select-2-other").is_none());}
 #[cfg(windows)] #[test] #[ignore = "requires an interactive Windows desktop"]
 fn captures_a_screen_region_as_png_without_using_clipboard(){use base64::Engine;let encoded=capture_png(ScreenRect{x:0,y:0,width:16,height:16}).expect("screen capture failed");let bytes=base64::engine::general_purpose::STANDARD.decode(encoded).unwrap();let image=image::load_from_memory(&bytes).expect("invalid PNG");assert_eq!((image.width(),image.height()),(16,16));}
}
