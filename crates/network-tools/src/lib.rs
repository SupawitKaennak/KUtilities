use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;
fn validate(host: &str) -> Result<(), String> {
    if host.is_empty()
        || host.len() > 253
        || host.starts_with('-')
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
    {
        return Err("Invalid host name or IP address".into());
    }
    Ok(())
}
pub fn dns(host: &str) -> Result<String, String> {
    validate(host)?;
    let mut addresses: Vec<String> = (host, 0)
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .map(|v| v.ip().to_string())
        .collect();
    addresses.sort();
    addresses.dedup();
    if addresses.is_empty() {
        return Err("No addresses found".into());
    }
    Ok(addresses.join("\n"))
}
pub fn ping(host: &str) -> Result<String, String> {
    validate(host)?;
    let out = kutilities_core::command(std::path::Path::new("ping.exe"))
        .args(["-n", "4", "-w", "1500", host])
        .output()
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if text.trim().is_empty() && !out.status.success() {
        return Err(kutilities_core::output_error(&out));
    }
    Ok(text)
}
pub fn tcp(host: &str, port: u16) -> Result<String, String> {
    validate(host)?;
    if port == 0 {
        return Err("Invalid port".into());
    }
    let mut errors = Vec::new();
    for addr in (host, port)
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .take(8)
    {
        match TcpStream::connect_timeout(&addr, Duration::from_secs(2)) {
            Ok(_) => return Ok(format!("Connected to {addr}")),
            Err(e) => errors.push(format!("{addr}: {e}")),
        }
    }
    Err(errors.join("\n"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_command_arguments() {
        assert!(validate("-n").is_err());
        assert!(validate("x & echo").is_err());
        assert!(validate("localhost").is_ok());
    }
}
