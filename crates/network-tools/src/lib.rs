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

/// Resolve at most 16 explicitly supplied targets; use up to four workers.
#[derive(serde::Serialize)]
pub struct PingResult { pub host:String, pub success:bool, pub elapsed_ms:u128, pub output:String }
pub fn ping_many(hosts:Vec<String>)->Result<Vec<PingResult>,String>{
    if hosts.is_empty() || hosts.len()>16 { return Err("Choose 1–16 hosts".into()); }
    for host in &hosts { validate(host)?; }
    let mut results=Vec::with_capacity(hosts.len());
    for chunk in hosts.chunks(4) {
        let batch=std::thread::scope(|scope| {
            let jobs:Vec<_>=chunk.iter().map(|host|scope.spawn(move||{
                let start=std::time::Instant::now();
                let output=kutilities_core::command(std::path::Path::new("ping.exe")).args(["-n","1","-w","1500",host]).output();
                match output { Ok(out)=>PingResult{host:host.clone(),success:out.status.success(),elapsed_ms:start.elapsed().as_millis(),output:String::from_utf8_lossy(&out.stdout).chars().take(4000).collect()}, Err(e)=>PingResult{host:host.clone(),success:false,elapsed_ms:start.elapsed().as_millis(),output:e.to_string()} }
            })).collect();
            jobs.into_iter().map(|job|job.join().map_err(|_|"Ping worker failed".to_string())).collect::<Result<Vec<_>,_>>()
        })?;
        results.extend(batch);
    }
    Ok(results)
}
pub fn tls_certificate(host:&str,port:u16)->Result<String,String>{
    validate(host)?; if port==0{return Err("Invalid port".into())}
    // The OS TLS stack validates hostname, trust chain and expiry by default.
    const SCRIPT:&str=r#"[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding($false); $ErrorActionPreference='Stop'; $c=New-Object Net.Sockets.TcpClient; try { $task=$c.ConnectAsync($env:KUTILITIES_TLS_HOST,[int]$env:KUTILITIES_TLS_PORT); if(-not $task.Wait(5000)){throw 'Connection timed out'}; $c.ReceiveTimeout=5000;$c.SendTimeout=5000; $s=New-Object Net.Security.SslStream($c.GetStream(),$false); try {$s.AuthenticateAsClient($env:KUTILITIES_TLS_HOST);$cert=New-Object Security.Cryptography.X509Certificates.X509Certificate2($s.RemoteCertificate); 'TLS: '+$s.SslProtocol; 'Certificate: '+$cert.Subject; 'Issuer: '+$cert.Issuer; 'Valid from: '+$cert.NotBefore.ToString('u'); 'Valid until: '+$cert.NotAfter.ToString('u'); 'Certificate validated by Windows'} finally {$s.Dispose()} } finally {$c.Dispose()}"#;
    let out=kutilities_core::command(std::path::Path::new("powershell.exe")).args(["-NoProfile","-NonInteractive","-Command",SCRIPT]).env("KUTILITIES_TLS_HOST",host).env("KUTILITIES_TLS_PORT",port.to_string()).output().map_err(|e|e.to_string())?;
    if !out.status.success(){return Err(format!("TLS validation failed: {}",kutilities_core::output_error(&out)))}
    Ok(String::from_utf8_lossy(&out.stdout).chars().take(8000).collect())
}
pub fn traceroute(host:&str)->Result<String,String>{
    validate(host)?;
    let out=kutilities_core::command(std::path::Path::new("tracert.exe")).args(["-d","-h","16","-w","700",host]).output().map_err(|e|e.to_string())?;
    let text=String::from_utf8_lossy(&out.stdout).chars().take(24000).collect::<String>();
    if text.trim().is_empty()&&!out.status.success(){return Err(kutilities_core::output_error(&out))}Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_command_arguments() {
        assert!(validate("-n").is_err());
        assert!(validate("x & echo").is_err());
        assert!(validate("localhost").is_ok());
        assert!(ping_many(vec![]).is_err());
        assert!(ping_many(vec!["127.0.0.1".into();17]).is_err());
        assert!(ping_many(vec!["x & echo".into()]).is_err());
        assert!(traceroute("-d").is_err());
        assert!(tls_certificate("localhost",0).is_err());
        assert!(tls_certificate("x;bad",443).is_err());
    }
}
