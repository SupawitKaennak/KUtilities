//! Tauri adapters for the shared Windows network and firewall service.
use kutilities_network_tools::firewall::{self, FirewallChange};

#[tauri::command]
pub async fn network_adapters() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(firewall::read_adapters)
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn firewall_snapshot() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(firewall::read_snapshot)
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn firewall_change(change: FirewallChange) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || firewall::perform_with_uac(change))
        .await
        .map_err(|e| e.to_string())?
}
