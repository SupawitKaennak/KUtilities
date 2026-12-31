use crate::macro_hotkeys::{MacroHotkeys,Shortcut};
use kutilities_automation::{Automation,KeyPattern};
use serde::{Deserialize,Serialize};
use std::sync::{Arc,Mutex};

#[derive(Clone,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct KeyboardSettings {run:Shortcut,stop:Shortcut,patterns:Vec<KeyPattern>,repeats:u32,delay_ms:u64}
impl KeyboardSettings {
 fn validate(&self,macros:&MacroHotkeys)->Result<(),String>{
  if !self.run.valid_keyboard()||!self.stop.valid_keyboard()||self.run==self.stop||!(1..=100).contains(&self.repeats)||self.delay_ms>60_000{return Err("ปุ่มลัดหรือจำนวนรอบไม่ถูกต้อง".into())}
  if !self.patterns.is_empty(){Automation::validate_key_patterns(&self.patterns)?;let mut reserved=vec![self.run.key as u8,self.stop.key as u8];if let Some(keys)=macros.active_keys()?{reserved.extend([keys.record.key as u8,keys.play.key as u8]);}reserved.extend(macros.pattern_keys()?);if self.patterns.iter().any(|p|p.keys.iter().any(|k|reserved.contains(k))){return Err("Pattern มีปุ่มเดียวกับปุ่มลัด กรุณาเปลี่ยนปุ่ม".into())}}
  Ok(())
 }
}
#[cfg(windows)]
struct Listener{id:u32,run:Shortcut,stop:Shortcut,handle:std::thread::JoinHandle<()>}
#[derive(Default)]
pub struct KeyboardHotkeys {
 #[cfg(windows)] listener:Mutex<Option<Listener>>,
 #[cfg(windows)] settings:Arc<Mutex<Option<KeyboardSettings>>>,
}
impl KeyboardHotkeys {
 pub(crate) fn validate_clicker_shortcut(&self,shortcut:Shortcut)->Result<(),String>{
  #[cfg(windows)] {
   let mut keys=shortcut.reserved_codes();
   if let Some(vk)=shortcut.hid.filter(|h|h.is_raw_keyboard()).and_then(|h|h.virtual_key).filter(|k|*k<256){keys.push(vk as u8);}
   if keys.iter().any(|key|self.active_keys().is_ok_and(|active|active.contains(key))) {return Err("ปุ่มลัด Auto Clicker ซ้ำกับ Keyboard Macro กรุณาเลือกปุ่มอื่น".into())}
   let settings=self.settings.lock().map_err(|e|e.to_string())?;
   if settings.as_ref().is_some_and(|cfg|cfg.patterns.iter().any(|p|keys.iter().any(|key|p.keys.contains(key)))){return Err("ปุ่มลัด Auto Clicker ซ้ำกับปุ่มใน Keyboard Macro กรุณาเลือกปุ่มอื่น".into())}
  }
  #[cfg(not(windows))] let _=shortcut;
  Ok(())
 }
 pub fn active_keys(&self)->Result<Vec<u8>,String>{#[cfg(windows)]{return self.listener.lock().map(|v|v.as_ref().map(|l|vec![l.run.key as u8,l.stop.key as u8]).unwrap_or_default()).map_err(|e|e.to_string())}#[cfg(not(windows))]{Ok(Vec::new())}}
 pub fn enabled(&self)->Result<bool,String>{#[cfg(windows)]{return self.listener.lock().map(|v|v.is_some()).map_err(|e|e.to_string())}#[cfg(not(windows))]{Ok(false)}}
 pub fn disable(&self)->Result<(),String>{
  #[cfg(windows)] {let mut slot=self.listener.lock().map_err(|e|e.to_string())?;stop_listener(&mut slot)?;*self.settings.lock().map_err(|e|e.to_string())?=None;}
  Ok(())
 }
}
#[tauri::command]
pub fn disable_keyboard_hotkeys(state:tauri::State<'_,KeyboardHotkeys>)->Result<(),String>{state.disable()}
#[cfg(windows)]
fn stop_listener(slot:&mut Option<Listener>)->Result<(),String>{
 use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW,WM_QUIT};
 if let Some(listener)=slot.as_ref(){if unsafe{PostThreadMessageW(listener.id,WM_QUIT,0,0)}==0{return Err("ปิดปุ่มลัด Keyboard ไม่สำเร็จ".into())}slot.take().unwrap().handle.join().map_err(|_|"ปิดปุ่มลัด Keyboard ไม่สำเร็จ".to_string())?;}Ok(())
}
#[cfg(windows)]
fn start(settings:&KeyboardSettings,shared:Arc<Mutex<Option<KeyboardSettings>>>,automation:Arc<Automation>)->Result<Listener,String>{
 use windows_sys::Win32::{System::Threading::GetCurrentThreadId,UI::{Input::KeyboardAndMouse::{RegisterHotKey,UnregisterHotKey,MOD_NOREPEAT},WindowsAndMessaging::{GetMessageW,MSG,WM_HOTKEY}}};
 let run=settings.run;let stop=settings.stop;let(tx,rx)=std::sync::mpsc::sync_channel(1);
 let handle=std::thread::spawn(move||unsafe{
  for (index,key) in [run,stop].iter().enumerate(){if RegisterHotKey(std::ptr::null_mut(),index as i32+1,MOD_NOREPEAT|key.modifiers,key.key)==0{for id in 1..=index{UnregisterHotKey(std::ptr::null_mut(),id as i32);}let _=tx.send(Err("ปุ่มลัด Keyboard ถูกใช้งานอยู่ หรือ Windows ไม่อนุญาต".to_string()));return}}
  if tx.send(Ok(GetCurrentThreadId())).is_err(){for id in 1..=2{UnregisterHotKey(std::ptr::null_mut(),id);}return}
  let mut msg=MSG::default();while GetMessageW(&mut msg,std::ptr::null_mut(),0,0)>0{if msg.message!=WM_HOTKEY||crate::macro_hotkeys::shortcut_capture::capture_active(){continue}if msg.wParam==2{if automation.status().mode=="playing"{automation.stop()}continue}if msg.wParam!=1||automation.status().mode!="idle"{continue}
   if let Some(cfg)=shared.lock().ok().and_then(|v|v.clone()){let mut trigger=vec![cfg.run.key as i32];if cfg.run.modifiers&1!=0{trigger.push(18)}if cfg.run.modifiers&2!=0{trigger.push(17)}if cfg.run.modifiers&4!=0{trigger.push(16)}if let Err(e)=automation.start_patterns_shortcut(&cfg.patterns,cfg.repeats,cfg.delay_ms,trigger){automation.set_error(Some(e))}}
  }for id in 1..=2{UnregisterHotKey(std::ptr::null_mut(),id);}
 });
 let id=rx.recv_timeout(std::time::Duration::from_secs(3)).map_err(|e|e.to_string())??;Ok(Listener{id,run,stop,handle})
}
#[tauri::command]
pub fn configure_keyboard_hotkeys(settings:KeyboardSettings,state:tauri::State<'_,KeyboardHotkeys>,macros:tauri::State<'_,MacroHotkeys>,clicker:tauri::State<'_,crate::clicker_hotkey::ClickerHotkey>,automation:tauri::State<'_,Arc<Automation>>)->Result<(),String>{
 let _guard=macros.lock_shortcut_config()?;
 settings.validate(&macros)?;
 if let Some(active)=clicker.active_settings()? {
  let key=active.shortcut().key;
  if settings.run.key==key||settings.stop.key==key||settings.patterns.iter().any(|p|p.keys.contains(&(key as u8))) {return Err("Keyboard Macro ซ้ำกับปุ่มลัด Auto Clicker กรุณาเลือกปุ่มอื่น".into())}
 }
 if automation.status().mode!="idle"{return Err("กรุณาหยุดการทำงานก่อนแก้ไขปุ่มลัด".into())}
 #[cfg(windows)]{
  let mut slot=state.listener.lock().map_err(|e|e.to_string())?;
  if slot.as_ref().is_some_and(|v|v.run==settings.run&&v.stop==settings.stop){*state.settings.lock().map_err(|e|e.to_string())?=Some(settings);return Ok(())}
  stop_listener(&mut slot)?;*state.settings.lock().map_err(|e|e.to_string())?=None;
  match start(&settings,Arc::clone(&state.settings),Arc::clone(&automation)){
   Ok(listener)=>{*state.settings.lock().map_err(|e|e.to_string())?=Some(settings);*slot=Some(listener);Ok(())},
   Err(error)=>Err(error)
  }
 }
 #[cfg(not(windows))]{let _=state;Err("Windows only".into())}
}

#[derive(Clone,Serialize,Deserialize)]
pub struct SavedPattern{#[serde(flatten)] pattern:KeyPattern,shortcut:Option<Shortcut>,#[serde(default)] name:String,#[serde(default)] icon:Option<String>}
#[derive(Serialize,Deserialize)]
struct KeyboardFile{version:u8,patterns:Vec<SavedPattern>}
fn validate_file(file:&KeyboardFile)->Result<(),String>{
 if file.version!=1||file.patterns.is_empty()||file.patterns.len()>100{return Err("ไฟล์ Keyboard Pattern ไม่ถูกต้อง".into())}
 let patterns:Vec<_>=file.patterns.iter().map(|v|v.pattern.clone()).collect();Automation::validate_key_patterns(&patterns)?;
 if file.patterns.iter().any(|v|v.shortcut.is_some_and(|s|!s.valid())){return Err("ปุ่มลัดในไฟล์ไม่ถูกต้อง".into())}
 if file.patterns.iter().filter_map(|p|p.icon.as_ref()).map(String::len).sum::<usize>()>1_500_000{return Err("พื้นที่เก็บไอคอนเต็ม กรุณาลบไอคอนบางชุด".into())}
 for item in &file.patterns {if item.name.chars().count()>80{return Err("ชื่อ Pattern ยาวเกิน 80 ตัวอักษร".into())}if let Some(icon)=&item.icon{validate_icon(icon)?}}
 Ok(())
}
fn validate_icon(icon:&str)->Result<(),String>{
 use base64::Engine;
 let invalid=||"รูปไอคอน Pattern ไม่ถูกต้องหรือใหญ่เกินไป".to_string();
 if icon.len()>32768{return Err(invalid())}
 let encoded=icon.strip_prefix("data:image/png;base64,").ok_or_else(invalid)?;
 let bytes=base64::engine::general_purpose::STANDARD.decode(encoded).map_err(|_|invalid())?;
 let dimensions=image::ImageReader::with_format(std::io::Cursor::new(&bytes),image::ImageFormat::Png).into_dimensions().map_err(|_|invalid())?;
 if dimensions.0==0||dimensions.1==0||dimensions.0>64||dimensions.1>64{return Err(invalid())}
 image::load_from_memory_with_format(&bytes,image::ImageFormat::Png).map_err(|_|invalid())?;
 Ok(())
}
#[tauri::command]
pub fn save_keyboard_patterns(path:String,patterns:Vec<SavedPattern>)->Result<(),String>{
 use std::io::Write;let file=KeyboardFile{version:1,patterns};validate_file(&file)?;let path=std::path::Path::new(&path);if !path.extension().is_some_and(|v|v.eq_ignore_ascii_case("json")){return Err("Use a .json filename".into())}
 let data=serde_json::to_vec(&file).map_err(|e|e.to_string())?;if data.len()>4*1024*1024{return Err("File is too large".into())}let mut out=std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|e.to_string())?;out.write_all(&data).map_err(|e|e.to_string())
}
#[tauri::command]
pub fn load_keyboard_patterns(path:String)->Result<Vec<SavedPattern>,String>{
 let path=std::path::Path::new(&path);if !path.extension().is_some_and(|v|v.eq_ignore_ascii_case("json")){return Err("Select a .json file".into())}if path.metadata().map_err(|e|e.to_string())?.len()>4*1024*1024{return Err("File is too large".into())}
 let bytes=std::fs::read(path).map_err(|e|e.to_string())?;if let Ok(file)=serde_json::from_slice::<KeyboardFile>(&bytes){validate_file(&file)?;return Ok(file.patterns)}
 let patterns=Automation::patterns_from_legacy_json(&bytes)?;Ok(patterns.into_iter().map(|pattern|SavedPattern{pattern,shortcut:None,name:String::new(),icon:None}).collect())
}
#[cfg(test)]
mod tests{
 use super::*;
 fn png_icon(width:u32,height:u32)->String{use base64::Engine;let mut png=std::io::Cursor::new(Vec::new());image::DynamicImage::new_rgba8(width,height).write_to(&mut png,image::ImageFormat::Png).unwrap();format!("data:image/png;base64,{}",base64::engine::general_purpose::STANDARD.encode(png.into_inner()))}
 #[test]fn keyboard_file_preserves_repeated_keys_and_validates_shortcuts(){
  let file=KeyboardFile{version:1,patterns:vec![SavedPattern{pattern:KeyPattern{keys:vec![162,65,65],delay_ms:10,hold_ms:20, ..Default::default()},shortcut:Some(Shortcut{key:112,modifiers:0, keys: Default::default(), hid: None}),name:String::new(),icon:None}]};
  validate_file(&file).unwrap();let bytes=serde_json::to_vec(&file).unwrap();let decoded:KeyboardFile=serde_json::from_slice(&bytes).unwrap();validate_file(&decoded).unwrap();assert_eq!(decoded.patterns[0].pattern.keys,vec![162,65,65]);
  let invalid=KeyboardFile{version:9,patterns:decoded.patterns};assert!(validate_file(&invalid).is_err());
 }
 #[test]fn keyboard_settings_reject_duplicate_shortcuts(){let macros=MacroHotkeys::default();let key=Shortcut{key:116,modifiers:0, keys: Default::default(), hid: None};let settings=KeyboardSettings{run:key,stop:key,patterns:vec![],repeats:1,delay_ms:0};assert!(settings.validate(&macros).is_err())}
 #[test]fn keyboard_json_file_roundtrip_does_not_overwrite_existing_files(){
  let path=std::env::temp_dir().join(format!("kutilities-keyboard-{}-{}.json",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_file(&self.0);}}let _cleanup=Cleanup(path.clone());let name=path.to_str().unwrap().to_string();
  let icon=png_icon(2,2);let items=vec![SavedPattern{pattern:KeyPattern{keys:vec![65,66],delay_ms:30,hold_ms:10,hold_first:true,steps:vec![kutilities_automation::KeyStep{delay_ms:2,hold_ms:3},kutilities_automation::KeyStep{delay_ms:4,hold_ms:5}]},shortcut:Some(Shortcut{key:112,modifiers:0, keys: Default::default(), hid: None}),name:"ทดสอบ".into(),icon:Some(icon.clone())}];
  save_keyboard_patterns(name.clone(),items.clone()).unwrap();assert!(save_keyboard_patterns(name.clone(),items).is_err());let restored=load_keyboard_patterns(name).unwrap();assert_eq!(restored[0].pattern.keys,vec![65,66]);assert!(restored[0].pattern.hold_first);assert_eq!(restored[0].pattern.steps[1].hold_ms,5);assert_eq!(restored[0].shortcut.unwrap().key,112);assert_eq!(restored[0].name,"ทดสอบ");assert_eq!(restored[0].icon.as_deref(),Some(icon.as_str()));
 }
 #[test]fn pattern_metadata_roundtrips_and_old_files_remain_compatible(){
  let icon=png_icon(2,2);
  let file=KeyboardFile{version:1,patterns:vec![SavedPattern{pattern:KeyPattern{keys:vec![65],delay_ms:0,hold_ms:100,..Default::default()},shortcut:None,name:"My pattern".into(),icon:Some(icon.clone())}]};
  validate_file(&file).unwrap();let restored:KeyboardFile=serde_json::from_slice(&serde_json::to_vec(&file).unwrap()).unwrap();assert_eq!(restored.patterns[0].name,"My pattern");assert_eq!(restored.patterns[0].icon.as_deref(),Some(icon.as_str()));
  let old=r#"{"version":1,"patterns":[{"keys":[65],"delayMs":0,"holdMs":100,"shortcut":null}]}"#;
  let restored:KeyboardFile=serde_json::from_str(old).unwrap();validate_file(&restored).unwrap();assert_eq!(restored.patterns[0].name,"");assert!(restored.patterns[0].icon.is_none());
  assert!(validate_icon("data:image/svg+xml;base64,PHN2Zz4=").is_err());assert!(validate_icon("data:image/png;base64,AAAA").is_err());assert!(validate_icon(&format!("data:image/png;base64,{}","A".repeat(32768))).is_err());assert!(validate_icon(&png_icon(65,65)).is_err());
 }
 #[cfg(windows)]
 #[test]fn keyboard_listener_starts_and_stops_without_sending_input(){
  if std::env::var_os("KUTILITIES_TEST_GLOBAL_HOTKEY").is_none(){return}
  use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW,WM_HOTKEY};
  let run=Shortcut{key:0x87,modifiers:2, keys: Default::default(), hid: None};let stop=Shortcut{key:0x86,modifiers:2, keys: Default::default(), hid: None};
  let settings=KeyboardSettings{run,stop,patterns:vec![KeyPattern{keys:vec![65,65],delay_ms:60_000,hold_ms:10, ..Default::default()}],repeats:1,delay_ms:0};
  let shared=Arc::new(Mutex::new(Some(settings.clone())));let automation=Arc::new(Automation::default());
  let listener=start(&settings,shared,Arc::clone(&automation)).unwrap();let id=listener.id;let mut slot=Some(listener);
  assert_ne!(unsafe{PostThreadMessageW(id,WM_HOTKEY,1,0)},0);
  let until=std::time::Instant::now()+std::time::Duration::from_secs(2);while automation.status().mode!="playing"&&std::time::Instant::now()<until{std::thread::sleep(std::time::Duration::from_millis(2))}assert_eq!(automation.status().mode,"playing");
  assert_ne!(unsafe{PostThreadMessageW(id,WM_HOTKEY,2,0)},0);while automation.status().mode!="idle"&&std::time::Instant::now()<until{std::thread::sleep(std::time::Duration::from_millis(2))}assert_eq!(automation.status().mode,"idle");stop_listener(&mut slot).unwrap();
 }
}
