#[tauri::command]
pub async fn network_check(host: String, operation: String, port: u16) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || match operation.as_str() {
        "dns" => kutilities_network_tools::dns(&host),
        "ping" => kutilities_network_tools::ping(&host),
        "tcp" => kutilities_network_tools::tcp(&host, port),
        "trace" => kutilities_network_tools::traceroute(&host),
        "tls" => kutilities_network_tools::tls_certificate(&host, port),
        _ => Err("Unknown operation".into()),
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn network_ping_many(hosts:Vec<String>)->Result<Vec<kutilities_network_tools::PingResult>,String>{
    tauri::async_runtime::spawn_blocking(move||kutilities_network_tools::ping_many(hosts)).await.map_err(|e|e.to_string())?
}
