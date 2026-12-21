use serde::Serialize;
use std::{fs, io::{Write,Read,Seek,SeekFrom}, path::{Path,PathBuf}, process::{Child,Stdio}, sync::Mutex};
const WORKER:&str=include_str!("sdxl_worker.py");
const REV:&str="115134f363124c53c7d878647567d04daf26e41e";
const WEIGHTS:[(&str,u64);4]=[("text_encoder/model.fp16.safetensors",246144867),("text_encoder_2/model.fp16.safetensors",1389382884),("unet/diffusion_pytorch_model.fp16.safetensors",5135178560),("vae/diffusion_pytorch_model.fp16.safetensors",167335338)];
#[derive(Default)] pub struct SdxlManager(Mutex<Job>);
#[derive(Default)] struct Job { child:Option<Child>, operation:String, error:String, log:PathBuf }
#[derive(Serialize)] pub struct Status { runtime_ready:bool, model_ready:bool, running:bool, operation:String, error:String, downloaded:u64, total:u64, stage:String, item_downloaded:u64, item_total:u64, path:String }
fn root(_app:&tauri::AppHandle)->Result<PathBuf,String>{ Ok(std::env::current_exe().map_err(|e|e.to_string())?.parent().ok_or("Executable directory unavailable")?.join("models").join("sdxl-inpaint")) }
fn python(dir:&Path)->PathBuf {dir.join("runtime").join("Scripts").join("python.exe")}
fn model_ready(dir:&Path)->bool {
 fs::read_to_string(dir.join("model.ready")).ok().as_deref()==Some(REV) && ["model_index.json","scheduler/scheduler_config.json","text_encoder/config.json","text_encoder_2/config.json","tokenizer/vocab.json","tokenizer/merges.txt","tokenizer_2/vocab.json","tokenizer_2/merges.txt","unet/config.json","vae/config.json"].iter().all(|name|dir.join("model").join(name).is_file()) && WEIGHTS.iter().all(|(name,size)|fs::metadata(dir.join("model").join(name)).map(|m|m.len()==*size).unwrap_or(false))
}
// Count only model weights and their active Hub partial files, not metadata or unrelated files.
fn model_downloaded(dir:&Path)->u64 {
 let model=dir.join("model");WEIGHTS.iter().map(|(name,total)|{
  let file=model.join(name);let complete=fs::metadata(&file).map(|m|m.len()).unwrap_or(0);
  if complete==*total{return *total}
  let partial_dir=model.join(".cache/huggingface/download").join(Path::new(name).parent().unwrap_or(Path::new("")));
  let partial=fs::read_dir(partial_dir).ok().into_iter().flatten().filter_map(Result::ok)
   .filter(|e|e.path().extension().is_some_and(|ext|ext=="incomplete"))
   .filter_map(|e|e.metadata().ok().map(|m|m.len())).max().unwrap_or(0);
  complete.max(partial).min(*total)
 }).sum()
}
fn log_tail(path:&Path)->String {
 let mut file=match fs::File::open(path){Ok(f)=>f,Err(_)=>return String::new()};
 let start=file.metadata().map(|m|m.len().saturating_sub(64*1024)).unwrap_or(0);
 if file.seek(SeekFrom::Start(start)).is_err(){return String::new()}
 let mut bytes=Vec::new();let _=file.read_to_end(&mut bytes);String::from_utf8_lossy(&bytes).into_owned()
}
#[derive(Default,Debug,PartialEq)]
struct Progress {stage:String,downloaded:u64,total:u64}
fn parse_progress(log:&str,operation:&str)->Progress {
 let mut result=Progress{stage:if operation=="download"{"model_download"}else if operation=="setup"{"runtime"}else{""}.into(),..Progress::default()};
 for line in log.lines(){let text=line.trim();
  if let Some(stage)=text.strip_prefix("KUTILITIES_STAGE:"){
   if ["runtime","bootstrap","torch","dependencies","checking","model_download","model_verify"].contains(&stage){result=Progress{stage:stage.into(),..Progress::default()};}
  }else if operation=="setup" && (text.starts_with("Downloading ")||text.starts_with("Resuming download ")||text.starts_with("Installing collected packages")||text.starts_with("Successfully installed")||text.starts_with("Using cached")){
   result.downloaded=0;result.total=0;
  }else if operation=="setup" {
   let words:Vec<_>=text.split_whitespace().collect();
   if words.len()==4&&words[0]=="Progress"&&words[2]=="of" {
    if let (Ok(current),Ok(total))=(words[1].parse::<u64>(),words[3].parse::<u64>()){result.downloaded=if total>0{current.min(total)}else{current};result.total=total;}
   }
  }
 }
 result
}
impl SdxlManager {
 pub fn running(&self)->Result<bool,String>{let mut job=self.0.lock().map_err(|_|"SDXL job unavailable")?;if job.operation!="inpaint" {if let Some(child)=job.child.as_mut(){if let Ok(Some(exit))=child.try_wait(){if !exit.success(){job.error=log_tail(&job.log);if job.error.is_empty(){job.error=format!("SDXL task exited: {exit}")}}job.child=None}}} Ok(job.child.is_some())}
 pub fn stop(&self)->Result<(),String>{let mut job=self.0.lock().map_err(|_|"SDXL job unavailable")?;let is_inpaint=job.operation=="inpaint";if let Some(child)=job.child.as_mut(){if child.try_wait().map_err(|e|e.to_string())?.is_none(){
  #[cfg(windows)] { let result=kutilities_core::command(Path::new("taskkill.exe")).args(["/PID",&child.id().to_string(),"/T","/F"]).output().map_err(|e|e.to_string())?;if !result.status.success(){child.kill().map_err(|e|e.to_string())?;} }
  #[cfg(not(windows))] {child.kill().map_err(|e|e.to_string())?;}
 }if !is_inpaint{let _=child.wait();job.child=None;job.error="Stopped".into();}}Ok(())}
 fn status(&self,dir:&Path)->Result<Status,String>{
  let mut job=self.0.lock().map_err(|_|"SDXL job unavailable")?;
  if job.operation!="inpaint" {if let Some(child)=job.child.as_mut(){match child.try_wait(){Ok(Some(exit))=>{if !exit.success(){job.error=log_tail(&dir.join("install.log"));if job.error.is_empty(){job.error=format!("Process exited: {exit}")}}job.child=None},Ok(None)=>(),Err(e)=>{job.error=e.to_string();job.child=None}}}}
  let progress=if job.child.is_some(){parse_progress(&log_tail(&job.log),&job.operation)}else{Progress::default()};
  Ok(Status {runtime_ready:dir.join("runtime.ready").is_file()&&python(dir).is_file(),model_ready:model_ready(dir),running:job.child.is_some(),operation:job.operation.clone(),error:job.error.clone(),downloaded:model_downloaded(dir),total:WEIGHTS.iter().map(|(_,s)|s).sum(),stage:progress.stage,item_downloaded:progress.downloaded,item_total:progress.total,path:dir.display().to_string()})
 }
 fn start(&self,dir:&Path,op:&str,mode:&str)->Result<(),String>{
  let mut job=self.0.lock().map_err(|_|"SDXL job unavailable")?;
  if job.child.is_some(){return Err("An SDXL task is already running".into())}fs::create_dir_all(dir).map_err(|e|e.to_string())?;
  let exe=if op=="setup"{std::env::var_os("KUTILITIES_SDXL_PYTHON").map(PathBuf::from).or_else(super::dependencies::find_python).ok_or("Python not found. Install Python 3.10–3.14 and add it to PATH.")?}else{let p=python(dir);if !dir.join("runtime.ready").is_file()||!p.is_file(){return Err("Install the SDXL runtime first".into())}p};
  if op=="setup"&&!matches!(mode,"cuda"|"cpu"){return Err("Unsupported runtime".into())}
  let log=fs::File::create(dir.join("install.log")).map_err(|e|e.to_string())?;let err=log.try_clone().map_err(|e|e.to_string())?;
  let child=kutilities_core::command(&exe).args(["-u","-c",WORKER,op]).arg(dir).arg(mode).env("HF_HUB_DISABLE_PROGRESS_BARS","1").stdin(Stdio::null()).stdout(log).stderr(err).spawn().map_err(|e|e.to_string())?;
  job.child=Some(child);job.operation=op.into();job.log=dir.join("install.log");job.error.clear();Ok(())
 }
}
#[tauri::command] pub fn sdxl_status(app:tauri::AppHandle,state:tauri::State<'_,std::sync::Arc<SdxlManager>>)->Result<Status,String>{state.status(&root(&app)?)}
#[tauri::command] pub fn sdxl_start(app:tauri::AppHandle,state:tauri::State<'_,std::sync::Arc<SdxlManager>>,operation:String,mode:String)->Result<(),String>{if !["setup","download"].contains(&operation.as_str()){return Err("Unsupported SDXL operation".into())}let dir=root(&app)?;let _=state.status(&dir)?;state.start(&dir,&operation,&mode)}
#[tauri::command] pub async fn sdxl_inpaint(app:tauri::AppHandle,state:tauri::State<'_,std::sync::Arc<SdxlManager>>,image:String,mask:String)->Result<String,String>{
 let dir=root(&app)?;let status=state.status(&dir)?;if status.running{return Err("Wait for the SDXL installation or download".into())}if !status.runtime_ready||!status.model_ready{return Err("Install SDXL runtime and download its model first".into())}if image.len()>34*1024*1024||mask.len()>34*1024*1024{return Err("Image or mask too large".into())}
 let manager=state.inner().clone();
 let mut child=kutilities_core::command(&python(&dir)).args(["-u","-c",WORKER,"inpaint"]).arg(&dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e|e.to_string())?;
 let mut stdin=child.stdin.take().ok_or("Cannot open SDXL input")?;let mut stdout=child.stdout.take().ok_or("Cannot open SDXL output")?;let mut stderr=child.stderr.take().ok_or("Cannot open SDXL error stream")?;
 {let mut job=manager.0.lock().map_err(|_|"SDXL job unavailable")?;if job.child.is_some(){let _=child.kill();let _=child.wait();return Err("An SDXL task is already running".into())}job.child=Some(child);job.operation="inpaint".into();job.error.clear();}
 tauri::async_runtime::spawn_blocking(move||{
  let out=std::thread::spawn(move||{let mut data=Vec::new();stdout.read_to_end(&mut data).map(|_|data)});let err=std::thread::spawn(move||{let mut data=Vec::new();stderr.read_to_end(&mut data).map(|_|data)});
  let input=serde_json::json!({"image":image,"mask":mask}).to_string();let write=stdin.write_all(input.as_bytes());drop(stdin);
  if write.is_err(){let _=manager.stop();}
  let exit=loop{{let mut job=manager.0.lock().map_err(|_|"SDXL job unavailable")?;let child=job.child.as_mut().ok_or("SDXL task was stopped")?;if let Some(exit)=child.try_wait().map_err(|e|e.to_string())?{job.child=None;break exit}}std::thread::sleep(std::time::Duration::from_millis(100));};
  let output=out.join().map_err(|_|"SDXL output failed")?.map_err(|e|e.to_string())?;let errors=err.join().map_err(|_|"SDXL error output failed")?.map_err(|e|e.to_string())?;
  if !exit.success(){let s=String::from_utf8_lossy(&errors);return Err(if s.is_empty(){format!("SDXL stopped: {exit}")}else{s.chars().rev().take(4000).collect::<String>().chars().rev().collect()})}write.map_err(|e|e.to_string())?;
  if output.len()>64*1024*1024{return Err("Inpainted image exceeds size limit".into())}String::from_utf8(output).map_err(|e|e.to_string())
 }).await.map_err(|e|e.to_string())?
}
#[cfg(all(test, windows))]
mod tests {
 use super::*;
 #[test]
 fn progress_tracks_current_download_and_resets_for_installation() {
  let data="KUTILITIES_STAGE:torch\nDownloading torch.whl\nProgress 50 of 100\nProgress 150 of 100\n";
  assert_eq!(parse_progress(data,"setup"),Progress{stage:"torch".into(),downloaded:100,total:100});
  let data=format!("{data}Installing collected packages: torch\n");
  assert_eq!(parse_progress(&data,"setup"),Progress{stage:"torch".into(),downloaded:0,total:0});
 }
 #[test]
 fn progress_uses_latest_stage_and_ignores_malformed_lines() {
  let data="KUTILITIES_STAGE:torch\nProgress 20 of 40\nKUTILITIES_STAGE:dependencies\nProgress broken of 100\n";
  assert_eq!(parse_progress(data,"setup"),Progress{stage:"dependencies".into(),downloaded:0,total:0});
  assert_eq!(parse_progress("KUTILITIES_STAGE:model_verify\nVerifying unet\n","download").stage,"model_verify");
 }
 #[test]
 fn model_progress_counts_only_expected_weights_and_active_partials() {
  use std::time::{SystemTime,UNIX_EPOCH};
  let unique=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
  let root=std::env::temp_dir().join(format!("kutilities-progress-{}-{unique}",std::process::id()));
  let model=root.join("model");let partial=model.join(".cache/huggingface/download/unet");
  fs::create_dir_all(&partial).unwrap();fs::create_dir_all(model.join("vae")).unwrap();
  let complete=model.join("vae/diffusion_pytorch_model.fp16.safetensors");fs::File::create(&complete).unwrap().set_len(167_335_338).unwrap();
  let part=partial.join("test.incomplete");fs::File::create(&part).unwrap().set_len(12_345).unwrap();
  let other=model.join("unrelated.txt");fs::write(&other,vec![1;1024]).unwrap();
  assert_eq!(model_downloaded(&root),167_335_338+12_345);
  fs::remove_file(other).unwrap();fs::remove_file(part).unwrap();fs::remove_file(complete).unwrap();
  for dir in [partial,model.join(".cache/huggingface/download"),model.join(".cache/huggingface"),model.join(".cache"),model.join("vae"),model,root]{fs::remove_dir(dir).unwrap();}
 }
 #[test]
 fn stop_terminates_owned_background_job() {
  let manager=SdxlManager::default();
  let child=kutilities_core::command(Path::new("powershell.exe")).args(["-NoProfile","-NonInteractive","-Command","Start-Sleep -Seconds 30"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
  { let mut job=manager.0.lock().unwrap();job.operation="download".into();job.child=Some(child); }
  assert!(manager.running().unwrap());manager.stop().unwrap();assert!(!manager.running().unwrap());
 }
}
