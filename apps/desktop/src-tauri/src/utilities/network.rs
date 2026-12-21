#[tauri::command]
pub async fn network_check(host: String, operation: String, port: u16) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || match operation.as_str() {
        "dns" => kutilities_network_tools::dns(&host),
        "ping" => kutilities_network_tools::ping(&host),
        "tcp" => kutilities_network_tools::tcp(&host, port),
        _ => Err("Unknown operation".into()),
    })
    .await
    .map_err(|e| e.to_string())?
}
