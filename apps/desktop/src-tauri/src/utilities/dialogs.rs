#[tauri::command]
pub async fn choose_path(kind: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move||{
        let script=match kind.as_str(){
            "open"=>r#"Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false); $d = New-Object System.Windows.Forms.OpenFileDialog; if ($d.ShowDialog() -eq 'OK') { [Console]::Out.Write($d.FileName) }"#,
            "save"=>r#"Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false); $d = New-Object System.Windows.Forms.SaveFileDialog; $d.OverwritePrompt = $false; if ($d.ShowDialog() -eq 'OK') { [Console]::Out.Write($d.FileName) }"#,
            "json-open"=>r#"Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false); $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'JSON files (*.json)|*.json'; if ($d.ShowDialog() -eq 'OK') { [Console]::Out.Write($d.FileName) }"#,
            "json-save"=>r#"Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false); $d = New-Object System.Windows.Forms.SaveFileDialog; $d.Filter = 'JSON files (*.json)|*.json'; $d.DefaultExt = 'json'; $d.AddExtension = $true; $d.OverwritePrompt = $false; while ($d.ShowDialog() -eq 'OK') { if (-not [IO.File]::Exists($d.FileName)) { [Console]::Out.Write($d.FileName); break }; [void][System.Windows.Forms.MessageBox]::Show('This file already exists. Please choose a new filename.', 'KUtilities') }"#,
            "folder"=>r#"Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false); $d = New-Object System.Windows.Forms.FolderBrowserDialog; if ($d.ShowDialog() -eq 'OK') { [Console]::Out.Write($d.SelectedPath) }"#,
            _=>return Err("Unknown picker".to_string())};
        let out=kutilities_core::command(std::path::Path::new("powershell.exe")).args(["-NoProfile","-STA","-Command",script]).output().map_err(|e|e.to_string())?;
        if !out.status.success(){return Err(kutilities_core::output_error(&out))}let s=String::from_utf8_lossy(&out.stdout).trim().to_string();Ok(if s.is_empty(){None}else{Some(s)})
    }).await.map_err(|e|e.to_string())?
}

#[tauri::command]
pub async fn choose_files() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move||{
  let script=r#"Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false); $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Multiselect = $true; if ($d.ShowDialog() -eq 'OK') { [Console]::Out.Write((ConvertTo-Json -InputObject @($d.FileNames) -Compress)) }"#;
  let out=kutilities_core::command(std::path::Path::new("powershell.exe")).args(["-NoProfile","-STA","-Command",script]).output().map_err(|e|e.to_string())?;if !out.status.success(){return Err(kutilities_core::output_error(&out))}if out.stdout.is_empty(){return Ok(Vec::new())}serde_json::from_slice::<Vec<String>>(&out.stdout).map_err(|e|e.to_string())
 }).await.map_err(|e|e.to_string())?
}
