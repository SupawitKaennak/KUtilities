pub(crate) mod windows_cleanup;
pub(crate) mod winfr;

use serde::Serialize;
use std::{
    io::Read,
    path::Path,
    process::Stdio,
    time::{Duration, Instant},
};
type Cleanup = std::sync::Arc<kutilities_file_tools::temp_clean::Manager>;
#[tauri::command]
pub fn cleanup_scan(state: tauri::State<'_, Cleanup>) -> Result<(), String> {
    state.scan()
}
#[tauri::command]
pub fn cleanup_status(
    state: tauri::State<'_, Cleanup>,
) -> Result<kutilities_file_tools::temp_clean::Snapshot, String> {
    state.snapshot()
}
#[tauri::command]
pub fn cleanup_delete(ids: Vec<usize>, state: tauri::State<'_, Cleanup>) -> Result<(), String> {
    state.delete(ids)
}
#[tauri::command]
pub fn cleanup_cancel(state: tauri::State<'_, Cleanup>) -> Result<(), String> {
    state.cancel()
}

#[derive(Serialize, serde::Deserialize)]
pub struct RecycleItem {
    pub id: String,
    pub name: String,
    pub original_folder: String,
    pub size: Option<u64>,
    pub deleted: String,
    pub is_folder: bool,
}
#[derive(Serialize, serde::Deserialize)]
pub struct RecycleList {
    pub items: Vec<RecycleItem>,
    pub limited: bool,
}
const LIST_SCRIPT: &str = r#"
$ErrorActionPreference='Stop'; [Console]::OutputEncoding=New-Object System.Text.UTF8Encoding($false)
$shell=New-Object -ComObject Shell.Application; $bin=$shell.NameSpace(10); if($null -eq $bin){throw 'Recycle Bin unavailable'}
$items=New-Object System.Collections.Generic.List[object]; $limited=$false
foreach($item in $bin.Items()){
 if($items.Count -ge 500){$limited=$true;break}
 $folder=[string]$item.ExtendedProperty('System.Recycle.DeletedFrom'); $filename=[string]$item.ExtendedProperty('System.FileName');
 if([string]::IsNullOrWhiteSpace($filename)){$filename=[string]$item.Name}
 $when=$item.ExtendedProperty('System.Recycle.DateDeleted');$deleted=if($null -eq $when){''}else{[string]$when}
 $size=$null;if(-not $item.IsFolder){try{$v=$item.ExtendedProperty('System.Size');if($null -ne $v){$size=[ulong]$v}}catch{}}
 $items.Add([pscustomobject]@{id=[string]$item.Path;name=$filename;original_folder=$folder;size=$size;deleted=$deleted;is_folder=[bool]$item.IsFolder})
}
[Console]::Out.Write((ConvertTo-Json -InputObject ([pscustomobject]@{items=@($items.ToArray());limited=$limited}) -Depth 4 -Compress))
"#;
const RESTORE_SCRIPT: &str = r#"
$ErrorActionPreference='Stop'; [Console]::OutputEncoding=New-Object System.Text.UTF8Encoding($false)
$shell=New-Object -ComObject Shell.Application; $bin=$shell.NameSpace(10);if($null -eq $bin){throw 'Recycle Bin unavailable'}
$found=$null;foreach($item in $bin.Items()){if([string]::Equals([string]$item.Path,$env:KUTILITIES_RECYCLE_ID,[System.StringComparison]::OrdinalIgnoreCase)){$found=$item;break}}
if($null -eq $found){throw 'Item is no longer in the Recycle Bin'}
$folder=[string]$found.ExtendedProperty('System.Recycle.DeletedFrom');$name=[string]$found.ExtendedProperty('System.FileName')
if([string]::IsNullOrWhiteSpace($folder) -or [string]::IsNullOrWhiteSpace($name)){throw 'Original path is unavailable; use Windows Recycle Bin to restore this item'}
if(-not [System.IO.Path]::IsPathRooted($folder) -or [System.IO.Path]::GetFileName($name) -ne $name){throw 'Invalid original path'}
$destination=Join-Path $folder $name
if(Test-Path -LiteralPath $destination){throw 'The original location already contains an item with that name; restore manually to avoid overwriting'}
$found.InvokeVerb('undelete')
$until=[DateTime]::UtcNow.AddSeconds(5)
do {Start-Sleep -Milliseconds 200;if(Test-Path -LiteralPath $destination){[Console]::Out.Write($destination);exit 0}} while([DateTime]::UtcNow -lt $until)
throw 'Windows did not confirm restoration. Check the Recycle Bin and original folder.'
"#;
fn run_script(script: &str, id: Option<String>) -> Result<String, String> {
    let mut cmd = kutilities_core::command(Path::new("powershell.exe"));
    cmd.args(["-NoProfile", "-NonInteractive", "-STA", "-Command", script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(id) = id {
        if id.len() > 32768 || id.contains('\0') {
            return Err("Invalid item identifier".into());
        }
        cmd.env("KUTILITIES_RECYCLE_ID", id);
    }
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let mut stdout = child.stdout.take().ok_or("No stdout")?;
    let mut stderr = child.stderr.take().ok_or("No stderr")?;
    let out = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = stdout.read_to_end(&mut b);
        b
    });
    let err = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = stderr.read_to_end(&mut b);
        b
    });
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(15) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = out.join();
            let _ = err.join();
            return Err("Recycle Bin request timed out".into());
        }
        std::thread::sleep(Duration::from_millis(40));
    };
    let output = out.join().map_err(|_| "Cannot read output")?;
    let errors = err.join().map_err(|_| "Cannot read error")?;
    if !status.success() {
        let msg = String::from_utf8_lossy(&errors)
            .trim()
            .chars()
            .take(1200)
            .collect::<String>();
        return Err(if msg.is_empty() {
            format!("Recycle Bin request failed: {status}")
        } else {
            msg
        });
    }
    String::from_utf8(output).map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn recycle_list() -> Result<RecycleList, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let s = run_script(LIST_SCRIPT, None)?;
        serde_json::from_str(&s).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn recycle_restore(id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || run_script(RESTORE_SCRIPT, Some(id)))
        .await
        .map_err(|e| e.to_string())?
}
