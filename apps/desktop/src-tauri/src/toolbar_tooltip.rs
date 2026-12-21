use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct TooltipManager { inner: Mutex<TooltipState> }
#[derive(Default)]
struct TooltipState { sequence:u64, #[cfg(windows)] hwnd:isize, #[cfg(windows)] owner:isize, #[cfg(windows)] text:Vec<u16> }

#[derive(serde::Deserialize)]
pub struct Rect { x:f64, y:f64, width:f64, height:f64 }

#[cfg(windows)]
fn update(manager:&TooltipManager, owner:isize, sequence:u64, content:Option<(String,i32,i32)>) -> Result<(),String> {
    use std::ptr::{null,null_mut};
    use windows_sys::Win32::{Foundation::HWND, UI::{Controls::{InitCommonControlsEx,INITCOMMONCONTROLSEX,ICC_WIN95_CLASSES,TOOLTIPS_CLASSW,TTTOOLINFOW,TTF_TRACK,TTF_ABSOLUTE,TTS_ALWAYSTIP,TTS_NOPREFIX,TTM_ADDTOOLW,TTM_UPDATETIPTEXTW,TTM_TRACKPOSITION,TTM_TRACKACTIVATE,TTM_SETMAXTIPWIDTH}, WindowsAndMessaging::{CreateWindowExW,SendMessageW,WS_EX_TOPMOST,WS_EX_NOACTIVATE,WS_EX_TOOLWINDOW,WS_POPUP}}};
    let mut state=manager.inner.lock().map_err(|e|e.to_string())?;
    if sequence<=state.sequence {return Ok(())} state.sequence=sequence;
    if content.is_none() {
        if state.hwnd!=0 {
            let mut info=TTTOOLINFOW::default();info.cbSize=std::mem::size_of::<TTTOOLINFOW>() as u32;info.hwnd=state.owner as HWND;info.uId=1;
            unsafe {SendMessageW(state.hwnd as HWND,TTM_TRACKACTIVATE,0,&info as *const _ as isize);}
        }
        return Ok(())
    }
    let (content,x,y)=content.unwrap();
    if state.hwnd==0 {
        let config=INITCOMMONCONTROLSEX{dwSize:std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,dwICC:ICC_WIN95_CLASSES};
        if unsafe {InitCommonControlsEx(&config)}==0 {return Err("Cannot initialize Windows tooltips".into())}
        let hwnd=unsafe {CreateWindowExW(WS_EX_TOPMOST|WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW,TOOLTIPS_CLASSW,null(),WS_POPUP|TTS_ALWAYSTIP|TTS_NOPREFIX,0,0,0,0,owner as HWND,null_mut(),null_mut(),null())};
        if hwnd.is_null() {return Err("Cannot create Windows tooltip".into())}
        state.hwnd=hwnd as isize;state.owner=owner;state.text=vec![0];
        let mut info=TTTOOLINFOW::default();info.cbSize=std::mem::size_of::<TTTOOLINFOW>() as u32;info.uFlags=TTF_TRACK|TTF_ABSOLUTE;info.hwnd=owner as HWND;info.uId=1;info.lpszText=state.text.as_mut_ptr();
        if unsafe {SendMessageW(hwnd,TTM_ADDTOOLW,0,&info as *const _ as isize)}==0 {state.hwnd=0;unsafe{windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);};return Err("Cannot register Windows tooltip".into())}
        unsafe {SendMessageW(hwnd,TTM_SETMAXTIPWIDTH,0,400);}
    }
    let mut previous=TTTOOLINFOW::default();previous.cbSize=std::mem::size_of::<TTTOOLINFOW>() as u32;previous.hwnd=state.owner as HWND;previous.uId=1;
    unsafe {SendMessageW(state.hwnd as HWND,TTM_TRACKACTIVATE,0,&previous as *const _ as isize);}
    state.text=content.encode_utf16().chain(std::iter::once(0)).collect();
    let mut info=TTTOOLINFOW::default();info.cbSize=std::mem::size_of::<TTTOOLINFOW>() as u32;info.uFlags=TTF_TRACK|TTF_ABSOLUTE;info.hwnd=state.owner as HWND;info.uId=1;info.lpszText=state.text.as_mut_ptr();
    let packed=(x as i16 as u16 as u32)|((y as i16 as u16 as u32)<<16);
    unsafe {SendMessageW(state.hwnd as HWND,TTM_UPDATETIPTEXTW,0,&info as *const _ as isize);SendMessageW(state.hwnd as HWND,TTM_TRACKPOSITION,0,packed as isize);SendMessageW(state.hwnd as HWND,TTM_TRACKACTIVATE,1,&info as *const _ as isize);}
    Ok(())
}

#[tauri::command]
pub async fn show_toolbar_tooltip(window:tauri::WebviewWindow,state:tauri::State<'_,Arc<TooltipManager>>,sequence:u64,text:String,rect:Rect,vertical:bool)->Result<(),String>{
    if text.is_empty()||text.chars().count()>120||[rect.x,rect.y,rect.width,rect.height].iter().any(|v|!v.is_finite())||rect.width<0.0||rect.height<0.0{return Err("Invalid tooltip".into())}
    #[cfg(windows)] {
        let pos=window.outer_position().map_err(|e|e.to_string())?;let scale=window.scale_factor().map_err(|e|e.to_string())?;
        let monitor=window.current_monitor().map_err(|e|e.to_string())?;
        let (mut x,mut y)=if vertical {(pos.x as f64+(rect.x+rect.width)*scale+8.0*scale,pos.y as f64+rect.y*scale)}else{(pos.x as f64+rect.x*scale,pos.y as f64+(rect.y+rect.height)*scale+8.0*scale)};
        if let Some(m)=monitor {let area=m.work_area();let left=area.position.x as f64;let top=area.position.y as f64;let right=left+area.size.width as f64;let bottom=top+area.size.height as f64;let width=(text.chars().count() as f64*10.0+32.0).min(400.0)*scale;let height=36.0*scale;
            if vertical&&x+width>right{x=pos.x as f64+rect.x*scale-width-8.0*scale}if !vertical&&y+height>bottom{y=pos.y as f64+rect.y*scale-height-8.0*scale}
            x=x.clamp(left,(right-width).max(left));y=y.clamp(top,(bottom-height).max(top));}
        let owner=window.hwnd().map_err(|e|e.to_string())?.0 as isize;let manager=state.inner().clone();let (tx,rx)=tokio::sync::oneshot::channel();
        window.run_on_main_thread(move||{let _=tx.send(update(&manager,owner,sequence,Some((text,x.round() as i32,y.round() as i32))));}).map_err(|e|e.to_string())?;
        rx.await.map_err(|e|e.to_string())?
    }
    #[cfg(not(windows))] {let _=(window,state,sequence,text,rect,vertical);Err("Windows only".into())}
}
#[tauri::command]
pub async fn hide_toolbar_tooltip(window:tauri::WebviewWindow,state:tauri::State<'_,Arc<TooltipManager>>,sequence:u64)->Result<(),String>{
    #[cfg(windows)] {let manager=state.inner().clone();let (tx,rx)=tokio::sync::oneshot::channel();window.run_on_main_thread(move||{let _=tx.send(update(&manager,0,sequence,None));}).map_err(|e|e.to_string())?;rx.await.map_err(|e|e.to_string())?}
    #[cfg(not(windows))] {let _=(window,state,sequence);Ok(())}
}

#[cfg(all(test,windows))]
mod tests {
    use super::*;
    #[test]
    fn stale_tooltip_requests_do_not_override_newer_state() {
        let manager=TooltipManager::default();
        update(&manager,0,10,None).unwrap();
        update(&manager,0,4,None).unwrap();
        assert_eq!(manager.inner.lock().unwrap().sequence,10);
        update(&manager,0,11,None).unwrap();
        assert_eq!(manager.inner.lock().unwrap().sequence,11);
    }
}
