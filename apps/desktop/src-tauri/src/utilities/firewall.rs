//! Windows network inventory and explicitly requested firewall changes.
use serde::{Deserialize, Serialize};
use base64::Engine;

const PS_PREFIX:&str=r#"[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding($false); $ErrorActionPreference='Stop'; "#;
fn powershell(script:&str)->Result<String,String>{
    let out=kutilities_core::command(std::path::Path::new("powershell.exe"))
        .args(["-NoProfile","-NonInteractive","-Command",script]).output().map_err(|e|e.to_string())?;
    if !out.status.success(){return Err(kutilities_core::output_error(&out))}
    String::from_utf8(out.stdout).map_err(|_|"Invalid Windows network response".into())
}
#[tauri::command]
pub async fn network_adapters()->Result<serde_json::Value,String>{
    tauri::async_runtime::spawn_blocking(read_adapters).await.map_err(|e|e.to_string())?
}
fn read_adapters()->Result<serde_json::Value,String>{
    let script=format!("{}{}",PS_PREFIX,r#"$items=@(Get-NetAdapter -IncludeHidden | ForEach-Object {[pscustomobject]@{name=$_.Name;description=$_.InterfaceDescription;status=[string]$_.Status;mac=$_.MacAddress;speed=[string]$_.LinkSpeed}}); ConvertTo-Json -InputObject $items -Depth 4 -Compress"#);
    serde_json::from_str(&powershell(&script)?).map_err(|_|"Unable to parse network adapters".into())
}
#[tauri::command]
pub async fn firewall_snapshot()->Result<serde_json::Value,String>{
    tauri::async_runtime::spawn_blocking(read_snapshot).await.map_err(|e|e.to_string())?
}
fn read_snapshot()->Result<serde_json::Value,String>{
    let script=format!("{}{}",PS_PREFIX,r#"$profiles=@(Get-NetFirewallProfile -PolicyStore ActiveStore | ForEach-Object {[pscustomobject]@{name=$_.Name;enabled=[string]$_.Enabled;inbound=[string]$_.DefaultInboundAction;outbound=[string]$_.DefaultOutboundAction}}); $rules=@(Get-NetFirewallRule -PolicyStore PersistentStore -Name 'KUtilities-*' -ErrorAction SilentlyContinue | Select-Object -First 100 | ForEach-Object {$app=Get-NetFirewallApplicationFilter -AssociatedNetFirewallRule $_; [pscustomobject]@{id=$_.Name;name=$_.DisplayName;enabled=[string]$_.Enabled;direction=[string]$_.Direction;action=[string]$_.Action;profile=[string]$_.Profile;program=$app.Program}}); ConvertTo-Json -InputObject @{profiles=$profiles;rules=$rules} -Depth 5 -Compress"#);
    serde_json::from_str(&powershell(&script)?).map_err(|_|"Unable to parse firewall status".into())
}
#[derive(Deserialize,Serialize)]
#[serde(tag="action",rename_all="snake_case")]
pub enum FirewallChange {
    SetProfile{profile:String,enabled:bool},
    CreateRule{name:String,program:String,direction:String,policy:String,profile:String},
    SetRule{id:String,enabled:bool},
    DeleteRule{id:String},
}
fn valid_profile(value:&str,any:bool)->bool{["Domain","Private","Public"].contains(&value)||(any&&value=="Any")}
fn valid_rule_id(id:&str)->bool{id.strip_prefix("KUtilities-").is_some_and(|v|!v.is_empty()&&v.len()<=64&&v.bytes().all(|b|b.is_ascii_hexdigit()||b==b'-'))}
impl FirewallChange {
    fn validate(&self)->Result<(),String>{
        match self {
            Self::SetProfile{profile,..} if !valid_profile(profile,false)=>Err("Invalid firewall profile".into()),
            Self::SetRule{id,..}|Self::DeleteRule{id} if !valid_rule_id(id)=>Err("Only KUtilities rules can be modified".into()),
            Self::CreateRule{name,program,direction,policy,profile}=>{
                let path=std::path::Path::new(program);
                if name.trim().is_empty()||name.len()>120||name.chars().any(char::is_control)||program.len()>32767||program.chars().any(char::is_control)||!path.is_absolute()||!path.is_file()||!path.extension().is_some_and(|v|v.eq_ignore_ascii_case("exe"))||!["Inbound","Outbound"].contains(&direction.as_str())||!["Allow","Block"].contains(&policy.as_str())||!valid_profile(profile,true){return Err("Invalid rule name, executable, direction, action or profile".into())}Ok(())
            }
            _=>Ok(())
        }
    }
}
fn elevated_script(change:&FirewallChange)->Result<String,String>{
    change.validate()?;
    let json=serde_json::to_vec(change).map_err(|e|e.to_string())?;
    let payload=base64::engine::general_purpose::STANDARD.encode(json);
    // User-controlled values are base64 JSON data, never PowerShell source.
    Ok(format!(r#"$ErrorActionPreference='Stop'; try {{$p=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{payload}')) | ConvertFrom-Json; switch($p.action) {{ 'set_profile' {{Set-NetFirewallProfile -PolicyStore PersistentStore -Name $p.profile -Enabled ([bool]$p.enabled)}} 'create_rule' {{$id='KUtilities-'+[guid]::NewGuid().ToString('N'); New-NetFirewallRule -PolicyStore PersistentStore -Name $id -DisplayName $p.name -Program $p.program -Direction $p.direction -Action $p.policy -Profile $p.profile | Out-Null}} 'set_rule' {{Set-NetFirewallRule -PolicyStore PersistentStore -Name $p.id -Enabled ([bool]$p.enabled)}} 'delete_rule' {{Remove-NetFirewallRule -PolicyStore PersistentStore -Name $p.id}} default {{throw 'Unsupported action'}} }}; exit 0 }} catch {{exit 1}}"#))
}
fn perform(change:FirewallChange)->Result<(),String>{
    let inner=elevated_script(&change)?;
    let utf16:Vec<u8>=inner.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let encoded=base64::engine::general_purpose::STANDARD.encode(utf16);
    let outer=format!(r#"$ErrorActionPreference='Stop'; try {{$p=Start-Process -FilePath (Join-Path $PSHOME 'powershell.exe') -ArgumentList @('-NoProfile','-NonInteractive','-EncodedCommand','{encoded}') -Verb RunAs -WindowStyle Hidden -Wait -PassThru; if($p.ExitCode -ne 0){{throw 'Firewall action failed'}}; [Console]::Out.Write('ok')}} catch {{[Console]::Error.Write('Firewall action failed or administrator approval was cancelled. Check permissions or group policy.'); exit 1}}"#);
    powershell(&outer).map(|_|())
}
#[tauri::command]
pub async fn firewall_change(change:FirewallChange)->Result<(),String>{
    tauri::async_runtime::spawn_blocking(move||perform(change)).await.map_err(|e|e.to_string())?
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn accepts_only_fixed_profiles_and_own_rule_identifiers(){
        assert!(valid_profile("Private",false));assert!(!valid_profile("Any",false));assert!(valid_profile("Any",true));
        assert!(valid_rule_id("KUtilities-aBc123"));assert!(!valid_rule_id("KUtilities-*"));assert!(!valid_rule_id("Other-aabb"));
    }
    #[test]fn rejects_injected_values_before_elevation(){
        assert!(elevated_script(&FirewallChange::SetProfile{profile:"Public;whoami".into(),enabled:false}).is_err());
        assert!(elevated_script(&FirewallChange::DeleteRule{id:"KUtilities-*".into()}).is_err());
        assert!(elevated_script(&FirewallChange::CreateRule{name:"unsafe".into(),program:"C:\\missing.exe".into(),direction:"Inbound".into(),policy:"Allow".into(),profile:"Any".into()}).is_err());
        assert!(elevated_script(&FirewallChange::SetProfile{profile:"Private".into(),enabled:true}).unwrap().contains("FromBase64String"));
    }
    #[test]fn reads_network_state_without_changing_it(){
        if std::env::var_os("KUTILITIES_TEST_NETWORK_READ").is_none(){return}
        let adapters=read_adapters().unwrap();assert!(adapters.is_array());
        let snapshot=read_snapshot().unwrap();assert!(snapshot["profiles"].as_array().is_some_and(|v|v.len()==3));assert!(snapshot["rules"].is_array());
    }
    #[test]fn rule_names_are_data_not_powershell_source(){
        let name="test'; Write-Output INJECTION; #";
        let change=FirewallChange::CreateRule{name:name.into(),program:std::env::current_exe().unwrap().to_string_lossy().into_owned(),direction:"Inbound".into(),policy:"Block".into(),profile:"Any".into()};
        let script=elevated_script(&change).unwrap();
        assert!(!script.contains(name));
        assert!(script.contains("FromBase64String"));
    }
}
