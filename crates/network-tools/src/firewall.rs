//! Windows adapter inventory and explicitly requested firewall operations.
//! User-provided values are serialized as data and validated before invoking PowerShell.
use base64::Engine;
use serde::{Deserialize, Serialize};

const PREFIX: &str = r#"[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding($false); $ErrorActionPreference='Stop'; "#;
fn powershell(script: &str) -> Result<String, String> {
    #[cfg(windows)]
    let executable = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .map(|root| root.join("System32/WindowsPowerShell/v1.0/powershell.exe"))
        .ok_or("Windows system directory is unavailable")?;
    #[cfg(not(windows))]
    let executable = std::path::PathBuf::from("powershell.exe");
    let output = kutilities_core::command(&executable)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(kutilities_core::output_error(&output));
    }
    String::from_utf8(output.stdout).map_err(|_| "Invalid Windows network response".into())
}
pub fn read_adapters() -> Result<serde_json::Value, String> {
    let script = format!(
        "{}{}",
        PREFIX,
        r#"$items=@(Get-NetAdapter -IncludeHidden | ForEach-Object {[pscustomobject]@{name=$_.Name;description=$_.InterfaceDescription;status=[string]$_.Status;mac=$_.MacAddress;speed=[string]$_.LinkSpeed}}); ConvertTo-Json -InputObject $items -Depth 4 -Compress"#
    );
    serde_json::from_str(&powershell(&script)?)
        .map_err(|_| "Unable to parse network adapters".into())
}
pub fn read_snapshot() -> Result<serde_json::Value, String> {
    let script = format!(
        "{}{}",
        PREFIX,
        r#"$profiles=@(Get-NetFirewallProfile -PolicyStore ActiveStore | ForEach-Object {[pscustomobject]@{name=$_.Name;enabled=[string]$_.Enabled;inbound=[string]$_.DefaultInboundAction;outbound=[string]$_.DefaultOutboundAction}}); $rules=@(Get-NetFirewallRule -PolicyStore PersistentStore -ErrorAction Stop | Where-Object {$_.Name -like 'KUtilities-*'} | Select-Object -First 100 | ForEach-Object {$app=Get-NetFirewallApplicationFilter -AssociatedNetFirewallRule $_; [pscustomobject]@{id=$_.Name;name=$_.DisplayName;enabled=[string]$_.Enabled;direction=[string]$_.Direction;action=[string]$_.Action;profile=[string]$_.Profile;program=$app.Program}}); ConvertTo-Json -InputObject @{profiles=$profiles;rules=$rules} -Depth 5 -Compress"#
    );
    serde_json::from_str(&powershell(&script)?)
        .map_err(|_| "Unable to parse firewall status".into())
}
fn value_string<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    fn stringify(value: serde_json::Value) -> String {
        match value {
            serde_json::Value::String(s) => s,
            serde_json::Value::Null => String::new(),
            serde_json::Value::Bool(b) => b.to_string(),
            serde_json::Value::Number(n) => n.to_string(),
            serde_json::Value::Array(a) => a
                .into_iter()
                .map(stringify)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
            _ => String::new(),
        }
    }
    Ok(stringify(value))
}
#[derive(Clone, Deserialize)]
pub struct Adapter {
    #[serde(default, deserialize_with = "value_string")]
    pub name: String,
    #[serde(default, deserialize_with = "value_string")]
    pub description: String,
    #[serde(default, deserialize_with = "value_string")]
    pub status: String,
    #[serde(default, deserialize_with = "value_string")]
    pub mac: String,
    #[serde(default, deserialize_with = "value_string")]
    pub speed: String,
}
#[derive(Clone, Deserialize)]
pub struct Profile {
    #[serde(default, deserialize_with = "value_string")]
    pub name: String,
    #[serde(default, deserialize_with = "value_string")]
    pub enabled: String,
    #[serde(default, deserialize_with = "value_string")]
    pub inbound: String,
    #[serde(default, deserialize_with = "value_string")]
    pub outbound: String,
}
impl Profile {
    pub fn enabled_state(&self) -> Option<bool> {
        if self.enabled.eq_ignore_ascii_case("true") {
            Some(true)
        } else if self.enabled.eq_ignore_ascii_case("false") {
            Some(false)
        } else {
            None
        }
    }
}
#[derive(Clone, Deserialize)]
pub struct Rule {
    #[serde(default, deserialize_with = "value_string")]
    pub id: String,
    #[serde(default, deserialize_with = "value_string")]
    pub name: String,
    #[serde(default, deserialize_with = "value_string")]
    pub enabled: String,
    #[serde(default, deserialize_with = "value_string")]
    pub direction: String,
    #[serde(default, deserialize_with = "value_string")]
    pub action: String,
    #[serde(default, deserialize_with = "value_string")]
    pub profile: String,
    #[serde(default, deserialize_with = "value_string")]
    pub program: String,
}
impl Rule {
    pub fn enabled_state(&self) -> Option<bool> {
        if self.enabled.eq_ignore_ascii_case("true") {
            Some(true)
        } else if self.enabled.eq_ignore_ascii_case("false") {
            Some(false)
        } else {
            None
        }
    }
}
#[derive(Clone, Default, Deserialize)]
pub struct Snapshot {
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub rules: Vec<Rule>,
}
pub fn adapters() -> Result<Vec<Adapter>, String> {
    serde_json::from_value(read_adapters()?)
        .map_err(|_| "Unable to parse network adapter details".into())
}
pub fn snapshot() -> Result<Snapshot, String> {
    let mut value: Snapshot =
        serde_json::from_value(read_snapshot()?).map_err(|_| "Unable to parse firewall details")?;
    value.rules.retain(|rule| valid_rule_id(&rule.id));
    Ok(value)
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum FirewallChange {
    SetProfile {
        profile: String,
        enabled: bool,
    },
    CreateRule {
        name: String,
        program: String,
        direction: String,
        policy: String,
        profile: String,
    },
    SetRule {
        id: String,
        enabled: bool,
    },
    DeleteRule {
        id: String,
    },
}
impl std::fmt::Debug for FirewallChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FirewallChange([redacted])")
    }
}
fn valid_profile(value: &str, any: bool) -> bool {
    ["Domain", "Private", "Public"].contains(&value) || (any && value == "Any")
}
fn valid_rule_id(id: &str) -> bool {
    id.strip_prefix("KUtilities-").is_some_and(|v| {
        !v.is_empty() && v.len() <= 64 && v.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
    })
}
impl FirewallChange {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::SetProfile { profile, .. } if !valid_profile(profile, false) => {
                Err("Invalid firewall profile".into())
            }
            Self::SetRule { id, .. } | Self::DeleteRule { id } if !valid_rule_id(id) => {
                Err("Only KUtilities rules can be modified".into())
            }
            Self::CreateRule {
                name,
                program,
                direction,
                policy,
                profile,
            } => {
                let path = std::path::Path::new(program);
                if name.trim().is_empty()
                    || name.len() > 120
                    || name.chars().any(char::is_control)
                    || program.len() > 32767
                    || program.chars().any(char::is_control)
                    || !path.is_absolute()
                    || !path.is_file()
                    || !path
                        .extension()
                        .is_some_and(|v| v.eq_ignore_ascii_case("exe"))
                    || !["Inbound", "Outbound"].contains(&direction.as_str())
                    || !["Allow", "Block"].contains(&policy.as_str())
                    || !valid_profile(profile, true)
                {
                    return Err(
                        "Invalid rule name, executable, direction, action or profile".into(),
                    );
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}
fn script(change: &FirewallChange) -> Result<String, String> {
    change.validate()?;
    let json = serde_json::to_vec(change).map_err(|e| e.to_string())?;
    let payload = base64::engine::general_purpose::STANDARD.encode(json);
    Ok(format!(
        r#"$ErrorActionPreference='Stop'; try {{$p=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{payload}')) | ConvertFrom-Json; switch($p.action) {{ 'set_profile' {{Set-NetFirewallProfile -PolicyStore PersistentStore -Name $p.profile -Enabled ([bool]$p.enabled)}} 'create_rule' {{$id='KUtilities-'+[guid]::NewGuid().ToString('N'); New-NetFirewallRule -PolicyStore PersistentStore -Name $id -DisplayName $p.name -Program $p.program -Direction $p.direction -Action $p.policy -Profile $p.profile | Out-Null}} 'set_rule' {{Set-NetFirewallRule -PolicyStore PersistentStore -Name $p.id -Enabled ([bool]$p.enabled)}} 'delete_rule' {{Remove-NetFirewallRule -PolicyStore PersistentStore -Name $p.id}} default {{throw 'Unsupported action'}} }}; exit 0 }} catch {{[Console]::Error.Write('Firewall action failed. Check administrator rights and Windows policy.'); exit 1}}"#
    ))
}
#[cfg(windows)]
pub fn elevated() -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE},
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    let mut token: HANDLE = std::ptr::null_mut();
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut info = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut len = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut info as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        );
        CloseHandle(token);
        ok != 0 && info.TokenIsElevated != 0
    }
}
#[cfg(not(windows))]
pub fn elevated() -> bool {
    false
}
fn run_if_elevated(
    change: &FirewallChange,
    is_elevated: bool,
    run: impl FnOnce(&str) -> Result<(), String>,
) -> Result<(), String> {
    change.validate()?;
    if !is_elevated {
        return Err("Administrator rights are required for firewall changes".into());
    }
    run(&script(change)?)
}
/// Caller must run as administrator; no elevation is requested implicitly.
pub fn perform_if_elevated(change: FirewallChange) -> Result<(), String> {
    run_if_elevated(&change, elevated(), |command| {
        powershell(command).map(|_| ())
    })
}
/// Legacy Tauri integration retains its narrowly scoped UAC prompt.
pub fn perform_with_uac(change: FirewallChange) -> Result<(), String> {
    let inner = script(&change)?;
    let utf16: Vec<u8> = inner.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);
    let outer = format!(
        r#"$ErrorActionPreference='Stop'; try {{$p=Start-Process -FilePath (Join-Path $PSHOME 'powershell.exe') -ArgumentList @('-NoProfile','-NonInteractive','-EncodedCommand','{encoded}') -Verb RunAs -WindowStyle Hidden -Wait -PassThru; if($p.ExitCode -ne 0){{throw 'Firewall action failed'}}; [Console]::Out.Write('ok')}} catch {{[Console]::Error.Write('Firewall action failed or administrator approval was cancelled. Check permissions or group policy.'); exit 1}}"#
    );
    powershell(&outer).map(|_| ())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_profiles_and_own_rules() {
        assert!(valid_profile("Private", false));
        assert!(!valid_profile("Any", false));
        assert!(valid_profile("Any", true));
        assert!(valid_rule_id("KUtilities-aBc123"));
        assert!(!valid_rule_id("KUtilities-*"));
        assert!(!valid_rule_id("Other-aabb"));
        assert!(
            script(&FirewallChange::SetProfile {
                profile: "Public;whoami".into(),
                enabled: false
            })
            .is_err()
        );
        assert!(
            script(&FirewallChange::DeleteRule {
                id: "KUtilities-*".into()
            })
            .is_err()
        );
    }
    #[test]
    fn user_values_are_data_not_powershell_code() {
        let name = "test'; Write-Output INJECTION; #";
        let change = FirewallChange::CreateRule {
            name: name.into(),
            program: std::env::current_exe()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            direction: "Inbound".into(),
            policy: "Block".into(),
            profile: "Any".into(),
        };
        let script = script(&change).unwrap();
        assert!(!script.contains(name));
        assert!(script.contains("FromBase64String"));
    }
    #[test]
    fn never_runs_a_mutation_without_admin_or_valid_input() {
        let change = FirewallChange::SetProfile {
            profile: "Private".into(),
            enabled: false,
        };
        let mut invoked = false;
        assert!(
            run_if_elevated(&change, false, |_| {
                invoked = true;
                Ok(())
            })
            .is_err()
        );
        assert!(!invoked);
        let invalid = FirewallChange::DeleteRule {
            id: "KUtilities-*".into(),
        };
        assert!(
            run_if_elevated(&invalid, true, |_| {
                invoked = true;
                Ok(())
            })
            .is_err()
        );
        assert!(!invoked);
    }
    #[test]
    fn authorized_valid_change_is_dispatched_once_and_propagates_errors() {
        let change = FirewallChange::SetProfile {
            profile: "Private".into(),
            enabled: true,
        };
        let mut calls = 0;
        let result = run_if_elevated(&change, true, |command| {
            calls += 1;
            assert!(command.contains("FromBase64String"));
            Err("simulated policy error".into())
        });
        assert_eq!(calls, 1);
        assert_eq!(result.unwrap_err(), "simulated policy error");
    }
    #[test]
    fn nullable_fields_and_unknown_profile_status_are_not_misreported() {
        let adapter: Adapter = serde_json::from_str(r#"{"name":"Local","mac":null}"#).unwrap();
        assert!(adapter.mac.is_empty());
        let snapshot: Snapshot = serde_json::from_str(
            r#"{"profiles":[{"name":"Public","enabled":"NotConfigured"}],"rules":[]}"#,
        )
        .unwrap();
        assert_eq!(snapshot.profiles[0].enabled_state(), None);
    }
    #[test]
    #[ignore = "reads local Windows adapters and firewall state without changing them"]
    fn reads_local_state_without_mutation() {
        let _ = adapters().expect("adapter query failed");
        let snapshot = snapshot().expect("firewall query failed");
        assert_eq!(snapshot.profiles.len(), 3);
    }
}
