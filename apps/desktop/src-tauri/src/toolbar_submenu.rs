use tauri::{Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

#[derive(serde::Deserialize)]
pub struct Anchor { x:f64, y:f64, width:f64, height:f64 }

fn allowed(group:&str, section:&str)->bool {
    matches!((group,section),("files","disk"|"clean"|"recovery")|("network","diagnostics"|"firewall"))
}
fn position(anchor:(f64,f64,f64,f64), size:(f64,f64), area:(f64,f64,f64,f64), vertical:bool, gap:f64)->(f64,f64,&'static str) {
    let (x,y,w,h)=anchor; let (width,height)=size; let (left,top,right,bottom)=area;
    let (px,py,direction)=if vertical {
        let space_right=right-(x+w)-gap; let space_left=x-left-gap;
        if space_right>=width || space_right>=space_left {(x+w+gap,y+h/2.0-height/2.0,"right")} else {(x-width-gap,y+h/2.0-height/2.0,"left")}
    } else {
        let space_above=y-top-gap;let space_below=bottom-(y+h)-gap;
        if space_above>=height || space_above>=space_below {(x+w/2.0-width/2.0,y-height-gap,"up")} else {(x+w/2.0-width/2.0,y+h+gap,"down")}
    };
    (px.clamp(left,(right-width).max(left)),py.clamp(top,(bottom-height).max(top)),direction)
}

#[tauri::command]
pub async fn show_toolbar_submenu(window:WebviewWindow, group:String, rect:Anchor, vertical:bool)->Result<(),String> {
    if window.label()!="main" || !matches!(group.as_str(),"files"|"network") || [rect.x,rect.y,rect.width,rect.height].iter().any(|v|!v.is_finite()) || rect.width<=0.0 || rect.height<=0.0 {return Err("Invalid submenu request".into())}
    let origin=window.outer_position().map_err(|e|e.to_string())?;
    let scale=window.scale_factor().map_err(|e|e.to_string())?;
    let monitor=window.current_monitor().map_err(|e|e.to_string())?.ok_or("No monitor")?;
    let area=monitor.work_area(); let left=area.position.x as f64;let top=area.position.y as f64;let right=left+area.size.width as f64;let bottom=top+area.size.height as f64;
    let width=(if vertical {142.0_f64} else {250.0_f64}).min((right-left)/scale); let height=(if vertical {250.0_f64} else {142.0_f64}).min((bottom-top)/scale);
    let anchor=(origin.x as f64+rect.x*scale,origin.y as f64+rect.y*scale,rect.width*scale,rect.height*scale);
    let (x,y,direction)=position(anchor,(width*scale,height*scale),(left,top,right,bottom),vertical,8.0*scale);
    let app=window.app_handle();
    let label=format!("toolbar-submenu-{group}");
    for other in ["toolbar-submenu-files","toolbar-submenu-network"] { if let Some(w)=app.get_webview_window(other) { w.hide().map_err(|e|e.to_string())?; } }
    let popup=if let Some(w)=app.get_webview_window(&label){w}else{
        let url=WebviewUrl::App(format!("index.html?toolbar-submenu={group}&direction={direction}").into());
        let w=WebviewWindowBuilder::new(app,&label,url).title("KUtilities").decorations(false).transparent(true).background_color(tauri::window::Color(0,0,0,0)).shadow(false).resizable(false).skip_taskbar(true).always_on_top(true).visible(false).build().map_err(|e|e.to_string())?;
        let watched=w.clone();
        w.on_window_event(move|event|if matches!(event,WindowEvent::Focused(false)){let _=watched.hide();});
        w
    };
    popup.set_size(tauri::LogicalSize::new(width,height)).map_err(|e|e.to_string())?;
    popup.set_position(PhysicalPosition::new(x.round() as i32,y.round() as i32)).map_err(|e|e.to_string())?;
    popup.emit("toolbar-submenu-layout",direction).map_err(|e|e.to_string())?;
    popup.show().map_err(|e|e.to_string())?;popup.set_focus().map_err(|e|e.to_string())?;
    Ok(())
}
#[tauri::command]
pub fn toolbar_submenu_select(window:WebviewWindow, group:String, section:String)->Result<(),String>{
    if window.label()!=format!("toolbar-submenu-{group}")||!allowed(&group,&section){return Err("Invalid submenu selection".into())}
    window.app_handle().emit_to("main","toolbar-submenu-select",serde_json::json!({"group":group,"section":section})).map_err(|e|e.to_string())?;
    window.hide().map_err(|e|e.to_string())
}
#[tauri::command]
pub fn toolbar_submenu_dismiss(window:WebviewWindow)->Result<(),String>{
    if !matches!(window.label(),"toolbar-submenu-files"|"toolbar-submenu-network"){return Err("Invalid submenu".into())}
    window.hide().map_err(|e|e.to_string())
}

#[cfg(test)] mod tests {
 use super::*;
 #[test] fn submenu_flips_and_stays_on_screen(){let area=(0.,0.,1920.,1080.);assert_eq!(position((100.,10.,38.,38.),(250.,142.),area,false,8.),(0.,56.,"down"));assert_eq!(position((1880.,100.,38.,38.),(142.,250.),area,true,8.),(1730.,0.,"left"));assert_eq!(position((-1900.,950.,38.,38.),(250.,142.),(-1920.,0.,0.,1040.),false,8.),(-1920.,800.,"up"));assert_eq!(position((50.,400.,38.,38.),(142.,250.),area,true,8.),(96.,294.,"right"));}
 #[test] fn accepts_only_real_group_sections(){assert!(allowed("files","clean"));assert!(!allowed("files","firewall"));assert!(!allowed("other","disk"));}
}
