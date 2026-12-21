use serde::Serialize;
use std::{collections::HashMap,fs,io::Read,path::{Path,PathBuf},process::{Child,Stdio},sync::Mutex};
use tauri::Manager as _;

const PADDLE:&str=r#"
$ErrorActionPreference='Stop'
$models=@(
 @{Name='det.onnx';Repo='PP-OCRv5_mobile_det_onnx';Rev='e6f4fa85f00e168c862bc462aebca69eef9b3d3d';Sha='a431985659dc921974177a95adcfbb90fd9e51989a5e04d70d0b75f597b6e61d'},
 @{Name='rec_multi.onnx';Repo='PP-OCRv5_mobile_rec_onnx';Rev='ed152b8b495f84de93cda5709d768548a9127622';Sha='da72dc72ca4dc220df0dfde68c1dedc31c58d3e76a25871122e5056227d50092'},
 @{Name='rec_thai.onnx';Repo='th_PP-OCRv5_mobile_rec_onnx';Rev='1d4adbbafb1034a2fd6618498575b81ea7b69f69';Sha='27618be66018f8598ac0a526a593f9f1cebf794e7eded93428e8fb016e537f5f'}
)
foreach($m in $models){
 $file=Join-Path $env:KUTILITIES_PADDLE_DIR $m.Name
 if((Test-Path -LiteralPath $file) -and ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -eq $m.Sha)){continue}
 $temp="$file.download"
 try {
  $url="https://huggingface.co/PaddlePaddle/$($m.Repo)/resolve/$($m.Rev)/inference.onnx"
  Write-Output "Downloading $($m.Name)"
  Invoke-WebRequest -Uri $url -OutFile $temp
  if((Get-FileHash -LiteralPath $temp -Algorithm SHA256).Hash -ne $m.Sha){throw "Checksum mismatch: $($m.Name)"}
  Move-Item -LiteralPath $temp -Destination $file -Force
 } finally {if(Test-Path -LiteralPath $temp){Remove-Item -LiteralPath $temp}}
}
"#;
const NVIDIA:&str=r#"
$ErrorActionPreference='Stop'
$page=Invoke-WebRequest -Uri 'https://www.nvidia.com/en-us/software/nvidia-app/' -UseBasicParsing
$match=[regex]::Match($page.Content,'https://us\.download\.nvidia\.com/nvapp/client/[0-9.]+/x64/NVIDIA_app_v[0-9.]+_x64\.exe')
if(!$match.Success){throw 'The official NVIDIA App installer link could not be found.'}
$file=Join-Path $env:KUTILITIES_DOWNLOAD_DIR 'NVIDIA-app-installer.exe'
Write-Output 'Downloading NVIDIA App from NVIDIA...'
Invoke-WebRequest -Uri $match.Value -OutFile $file
$signature=Get-AuthenticodeSignature -LiteralPath $file
if($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch '(?i)NVIDIA'){throw 'The NVIDIA installer signature could not be verified.'}
Write-Output 'Opening NVIDIA App installer. Follow its on-screen instructions.'
$p=Start-Process -FilePath $file -PassThru -Wait
if($p.ExitCode -notin @(0,3010)){throw "NVIDIA App installer exited: $($p.ExitCode)"}
"#;
const MULTI:&[u8]=include_bytes!("../../../../../crates/ocr/models/keys_multi.txt");
const THAI:&[u8]=include_bytes!("../../../../../crates/ocr/models/keys_thai.txt");
#[derive(Default)] pub struct DependencyManager(Mutex<HashMap<String,Job>>);
struct Job { owner:String,child:Option<Child>,log:PathBuf,error:String,done:bool }
#[derive(Serialize)] pub struct DependencyStatus { id:String,installed:bool,running:bool,done:bool,error:String,downloaded:u64,total:u64 }
fn exe_dir()->Result<PathBuf,String>{Ok(std::env::current_exe().map_err(|e|e.to_string())?.parent().ok_or("Executable folder unavailable")?.to_path_buf())}
fn model_dir()->Result<PathBuf,String>{Ok(exe_dir()?.join("models").join("paddleocr-v5"))}
fn python()->Option<PathBuf>{
 use std::sync::OnceLock; use std::time::{Duration,Instant};
 static CACHE:OnceLock<Mutex<Option<(Instant,Option<PathBuf>)>>>=OnceLock::new();
 let cache=CACHE.get_or_init(||Mutex::new(None));let mut guard=cache.lock().ok()?;
 if let Some((at,value))=&*guard{if at.elapsed()<Duration::from_secs(10){return value.clone()}}
 let mut candidates=std::env::var_os("PATH").into_iter().flat_map(|p|std::env::split_paths(&p).collect::<Vec<_>>()).map(|p|p.join("python.exe")).collect::<Vec<_>>();
 if let Some(local)=std::env::var_os("LOCALAPPDATA"){let base=PathBuf::from(local).join("Programs/Python");for ver in ["Python314","Python313","Python312","Python311","Python310"]{candidates.push(base.join(ver).join("python.exe"));}}
 let result=candidates.into_iter().find(|path|{
  if !path.is_file()||path.to_string_lossy().to_ascii_lowercase().contains("windowsapps"){return false}
  let mut child=match kutilities_core::command(path).arg("--version").stdout(Stdio::piped()).stderr(Stdio::null()).spawn(){Ok(v)=>v,Err(_)=>return false};
  let deadline=Instant::now()+Duration::from_secs(2);
  loop{match child.try_wait(){Ok(Some(status)) if status.success()=>break,Ok(Some(_))|Err(_)=>return false,Ok(None) if Instant::now()>=deadline=>{let _=child.kill();let _=child.wait();return false},_=>std::thread::sleep(Duration::from_millis(20))}}
  let out=match child.wait_with_output(){Ok(v)=>v,Err(_)=>return false};let v=String::from_utf8_lossy(&out.stdout);let parts:Vec<_>=v.trim().strip_prefix("Python ").unwrap_or("").split('.').collect();parts.len()>=2&&parts[0]=="3"&&parts[1].parse::<u32>().is_ok_and(|n|(10..=14).contains(&n))
 });*guard=Some((Instant::now(),result.clone()));result
}
pub(super) fn find_python()->Option<PathBuf>{python()}
fn ready(id:&str)->bool{match id{
 "ffmpeg"=>kutilities_media_converter::universal::engines().ffmpeg,
 "libreoffice"=>kutilities_media_converter::universal::engines().libreoffice,
 "ollama"=>kutilities_ai_assistant::installed(),
 "python"=>python().is_some(),
 "winfr"=>crate::storage::winfr::availability().installed,
 "nvidia"=>kutilities_core::find_executable("nvidia-smi.exe",&[]).is_some(),
 "paddleocr"=>crate::utilities::ocr::paddle_models_status().map(|s|s.thai&&s.multi).unwrap_or(false),
 _=>false,
}}
fn package(id:&str)->Option<(&'static str,&'static str)>{match id{
 "ffmpeg"=>Some(("Gyan.FFmpeg.Essentials","winget")),
 "libreoffice"=>Some(("TheDocumentFoundation.LibreOffice","winget")),
 "ollama"=>Some(("Ollama.Ollama","winget")),
 "python"=>Some(("Python.Python.3.13","winget")),
 "winfr"=>Some(("9N26S50LN705","msstore")),_=>None}}
fn allowed(id:&str,owner:&str)->bool{match id{"paddleocr"|"python"=>owner=="ocr","ffmpeg"|"libreoffice"=>owner=="media","ollama"=>["ai","clipboard"].contains(&owner),"winfr"=>owner=="recovery","nvidia"=>owner=="monitor",_=>false}}
fn tail(path:&Path)->String{let mut f=match fs::File::open(path){Ok(v)=>v,Err(_)=>return String::new()};use std::io::{Seek,SeekFrom};let _=f.seek(SeekFrom::End(-6000));let mut buf=Vec::new();let _=f.read_to_end(&mut buf);String::from_utf8_lossy(&buf).replace('\r',"\n")}
// WinGet sometimes writes byte counts to redirected output; otherwise report an unknown total.
fn winget_progress(log:&str)->(u64,u64){
 fn bytes(value:&str,unit:&str)->Option<u64>{
  let number=value.replace(',',".").parse::<f64>().ok()?;
  let multiplier=match unit.trim_matches(|c:char|!c.is_ascii_alphabetic()).to_ascii_lowercase().as_str(){"b"=>1.0,"kb"|"kib"=>1024.0,"mb"|"mib"=>1024.0*1024.0,"gb"|"gib"=>1024.0*1024.0*1024.0,_=>return None};
  let result=number*multiplier;if !result.is_finite()||result<0.0||result>u64::MAX as f64{return None}Some(result as u64)
 }
 let mut clean=String::with_capacity(log.len());let mut chars=log.chars();
 while let Some(ch)=chars.next(){if ch=='\u{1b}' {if chars.next()==Some('['){for c in chars.by_ref(){if ('@'..='~').contains(&c){break}}}}else if ch=='\r'{clean.push('\n')}else{clean.push(ch)}}
 let mut result=(0,0);
 for line in clean.lines(){let lower=line.to_ascii_lowercase();if lower.contains("starting package install")||lower.contains("successfully installed")||lower.trim_start().starts_with("downloading "){result=(0,0)}
  let parts:Vec<_>=line.split_whitespace().collect();for (i,part) in parts.iter().enumerate(){if *part=="/"&&i>=2&&i+2<parts.len(){if let (Some(current),Some(total))=(bytes(parts[i-2],parts[i-1]),bytes(parts[i+1],parts[i+2])){if total>0{result=if current>=total{(0,0)}else{(current,total)}}}}}
 }
 result
}
impl DependencyManager {
 fn poll(job:&mut Job){if let Some(child)=job.child.as_mut(){match child.try_wait(){Ok(Some(status))=>{job.child=None;job.done=status.success();if !status.success(){job.error=tail(&job.log);if job.error.trim().is_empty(){job.error=format!("Installer exited: {status}")}}},Err(e)=>{job.child=None;job.error=e.to_string()},_=>()}}}
 fn status(&self,id:&str)->Result<DependencyStatus,String>{if !["paddleocr","python","ffmpeg","libreoffice","ollama","winfr","nvidia"].contains(&id){return Err("Unsupported dependency".into())}let mut all=self.0.lock().map_err(|_|"Dependency manager unavailable")?;if let Some(job)=all.get_mut(id){Self::poll(job)}let job=all.get(id);
 let (downloaded,total)=if id=="paddleocr"{(model_dir().ok().map(|p|["det.onnx","det.onnx.download","rec_multi.onnx","rec_multi.onnx.download","rec_thai.onnx","rec_thai.onnx.download"].iter().filter_map(|n|fs::metadata(p.join(n)).ok()).map(|m|m.len()).sum()).unwrap_or(0),29_252_315)}else if id=="nvidia"{(job.and_then(|j|j.log.parent()).and_then(|p|fs::metadata(p.join("NVIDIA-app-installer.exe")).ok()).map(|m|m.len()).unwrap_or(0),0)}else{job.filter(|j|j.child.is_some()).map(|j|winget_progress(&tail(&j.log))).unwrap_or((0,0))};
 Ok(DependencyStatus{id:id.into(),installed:ready(id),running:job.is_some_and(|j|j.child.is_some()),done:job.is_some_and(|j|j.done),error:job.map(|j|j.error.clone()).unwrap_or_default(),downloaded,total})}
 fn start(&self,app:&tauri::AppHandle,id:&str,owner:&str)->Result<(),String>{
  if !allowed(id,owner){return Err("Unsupported dependency or menu".into())}
  if ready(id){return Ok(())}let mut all=self.0.lock().map_err(|_|"Dependency manager unavailable")?;if let Some(job)=all.get_mut(id){Self::poll(job);if job.child.is_some(){return Err("Installation is already running".into())}}
  let logdir=app.path().app_local_data_dir().map_err(|e|e.to_string())?.join("dependency-logs");fs::create_dir_all(&logdir).map_err(|e|e.to_string())?;let path=logdir.join(format!("{id}.log"));let log=fs::File::create(&path).map_err(|e|e.to_string())?;let err=log.try_clone().map_err(|e|e.to_string())?;
  let child=if id=="nvidia"{kutilities_core::command(Path::new("powershell.exe")).args(["-NoProfile","-NonInteractive","-Command",NVIDIA]).env("KUTILITIES_DOWNLOAD_DIR",&logdir).stdin(Stdio::null()).stdout(log).stderr(err).spawn()}else if id=="paddleocr"{let dir=model_dir()?;fs::create_dir_all(&dir).map_err(|e|e.to_string())?;fs::write(dir.join("keys_multi.txt"),MULTI).map_err(|e|e.to_string())?;fs::write(dir.join("keys_thai.txt"),THAI).map_err(|e|e.to_string())?;kutilities_core::command(Path::new("powershell.exe")).args(["-NoProfile","-NonInteractive","-Command",PADDLE]).env("KUTILITIES_PADDLE_DIR",dir).stdin(Stdio::null()).stdout(log).stderr(err).spawn()}else{let (pkg,source)=package(id).ok_or("Unsupported dependency")?;let mut c=kutilities_core::command(Path::new("winget.exe"));c.args(["install","--id",pkg,"--exact","--source",source,"--silent","--disable-interactivity","--accept-package-agreements","--accept-source-agreements"]);if id=="python"{c.args(["--scope","user"]);}c.stdin(Stdio::null()).stdout(log).stderr(err).spawn()}.map_err(|e|format!("Unable to start installer: {e}. Windows App Installer / WinGet may be required."))?;
  all.insert(id.into(),Job{owner:owner.into(),child:Some(child),log:path,error:String::new(),done:false});Ok(())
 }
 pub fn active(&self)->Vec<String>{let Ok(mut all)=self.0.lock() else{return vec![]};let mut owners=vec![];for job in all.values_mut(){Self::poll(job);if job.child.is_some()&&!owners.contains(&job.owner){owners.push(job.owner.clone())}}owners}
 pub fn stop(&self,owner:&str)->Result<(),String>{let mut all=self.0.lock().map_err(|_|"Dependency manager unavailable")?;for job in all.values_mut().filter(|j|j.owner==owner){if let Some(child)=job.child.as_mut(){if child.try_wait().map_err(|e|e.to_string())?.is_none(){#[cfg(windows)]{let output=kutilities_core::command(Path::new("taskkill.exe")).args(["/PID",&child.id().to_string(),"/T","/F"]).output().map_err(|e|e.to_string())?;if !output.status.success(){child.kill().map_err(|e|e.to_string())?;}}#[cfg(not(windows))]{child.kill().map_err(|e|e.to_string())?;}}let _=child.wait();job.child=None;job.error="Stopped".into();}}Ok(())}
}
#[tauri::command] pub fn dependency_status(id:String,state:tauri::State<'_,std::sync::Arc<DependencyManager>>)->Result<DependencyStatus,String>{state.status(&id)}
#[tauri::command] pub fn dependency_install(app:tauri::AppHandle,id:String,owner:String,state:tauri::State<'_,std::sync::Arc<DependencyManager>>)->Result<(),String>{state.start(&app,&id,&owner)}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn parses_winget_download_sizes_and_resets_on_install(){
  let line="Downloading package\r\u{1b}[32m 50.0 MB / 100.0 MB\u{1b}[0m\r";
  assert_eq!(winget_progress(line),(50*1024*1024,100*1024*1024));
  assert_eq!(winget_progress(&format!("{line}Starting package install...\n")),(0,0));
  assert_eq!(winget_progress("Downloading package\n"),(0,0));
  assert_eq!(winget_progress("100 MB / 100 MB\n"),(0,0));
 }
 #[test] fn allows_only_supported_package_and_menu_pairs(){
  assert!(allowed("paddleocr","ocr"));assert!(allowed("ffmpeg","media"));assert!(allowed("ollama","clipboard"));assert!(allowed("nvidia","monitor"));
  assert!(!allowed("python","media"));assert!(!allowed("arbitrary","ocr"));
  assert_eq!(package("ffmpeg"),Some(("Gyan.FFmpeg.Essentials","winget")));
  assert_eq!(package("winfr"),Some(("9N26S50LN705","msstore")));
 }
 #[test] fn installed_status_rejects_unknown_ids(){assert!(DependencyManager::default().status("untrusted").is_err());}
 #[test] fn embedded_paddle_dictionaries_are_present(){assert_eq!(MULTI.len(),74_014);assert_eq!(THAI.len(),1_769);}
 #[cfg(windows)]
 #[test] fn stop_only_terminates_jobs_for_the_requested_menu(){
  let manager=DependencyManager::default();let make=||kutilities_core::command(Path::new("powershell.exe")).args(["-NoProfile","-NonInteractive","-Command","Start-Sleep -Seconds 30"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
  {let mut jobs=manager.0.lock().unwrap();jobs.insert("a".into(),Job{owner:"ocr".into(),child:Some(make()),log:PathBuf::new(),error:String::new(),done:false});jobs.insert("b".into(),Job{owner:"ai".into(),child:Some(make()),log:PathBuf::new(),error:String::new(),done:false});}
  manager.stop("ocr").unwrap();let active=manager.active();assert!(!active.contains(&"ocr".to_string()));assert!(active.contains(&"ai".to_string()));manager.stop("ai").unwrap();
 }
}
