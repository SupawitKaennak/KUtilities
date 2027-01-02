//! Bounded asynchronous AI requests; dropping a request future stops local waiting.
use serde_json::Value;
use std::time::Duration;
const MAX_RESPONSE: usize = 2 * 1024 * 1024;

pub(crate) async fn post(
    url: &str,
    key: Option<&str>,
    body: &Value,
    direct: bool,
) -> Result<Value, String> {
    let builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::none());
    // A local model prompt must not be sent to a configured HTTP proxy.
    let client = if direct { builder.no_proxy() } else { builder }
        .build()
        .map_err(|_| "Cannot initialize HTTP client".to_string())?;
    let mut request = client
        .post(url)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(body.to_string());
    if let Some(key) = key {
        request = request.bearer_auth(key);
    }
    let mut response = request.send().await.map_err(|e| {
        if e.is_timeout() {
            "Request timed out"
        } else {
            "Unable to connect to the provider"
        }
        .to_string()
    })?;
    if !response.status().is_success() {
        return Err(format!(
            "Provider returned HTTP {}. Check model and service settings.",
            response.status().as_u16()
        ));
    }
    if response
        .content_length()
        .is_some_and(|n| n > MAX_RESPONSE as u64)
    {
        return Err("Provider response is too large".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Unable to read provider response".to_string())?
    {
        if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE {
            return Err("Provider response is too large".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| "Provider returned an invalid response".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };
    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }
    fn receive_headers(stream: &mut std::net::TcpStream) {
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut data = Vec::new();
        let mut chunk = [0u8; 1024];
        while !data.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = stream.read(&mut chunk).unwrap();
            assert!(n > 0);
            data.extend_from_slice(&chunk[..n]);
            assert!(data.len() < 16384);
        }
    }
    #[test]
    fn parses_a_local_mock_http_response() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/test", listener.local_addr().unwrap());
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            receive_headers(&mut stream);
            let body = br#"{"message":{"content":"hello"}}"#;
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).unwrap();
            stream.write_all(body).unwrap();
        });
        let result = runtime()
            .block_on(post(
                &url,
                None,
                &serde_json::json!({"prompt":"sample"}),
                true,
            ))
            .unwrap();
        assert_eq!(result["message"]["content"], "hello");
        worker.join().unwrap();
    }
    #[test]
    fn rejects_a_declared_oversized_response() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/large", listener.local_addr().unwrap());
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            receive_headers(&mut stream);
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                MAX_RESPONSE + 1
            )
            .unwrap();
        });
        let error = runtime()
            .block_on(post(&url, None, &serde_json::json!({}), true))
            .unwrap_err();
        assert!(error.contains("too large"));
        worker.join().unwrap();
    }
    #[test]
    fn dropping_the_future_closes_a_waiting_local_request() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/wait", listener.local_addr().unwrap());
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            receive_headers(&mut stream);
            let mut buf = [0u8; 1024];
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => return true,
                    Ok(_) => {}
                    Err(_) => return false,
                }
            }
        });
        runtime().block_on(async {
            assert!(
                tokio::time::timeout(
                    Duration::from_millis(250),
                    post(&url, None, &serde_json::json!({"message":"test"}), true)
                )
                .await
                .is_err()
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        });
        assert!(
            worker.join().unwrap(),
            "request connection stayed open after cancellation"
        );
    }
}
