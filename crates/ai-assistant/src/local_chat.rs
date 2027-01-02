//! Chat with a locally running Ollama service, without a long-lived CLI process.
use crate::cloud::Message;
use serde_json::{Value, json};
const URL: &str = "http://127.0.0.1:11434/api/chat";

fn request(model: &str, messages: &[Message]) -> Result<Value, String> {
    if model.trim().is_empty()
        || model.len() > 200
        || model.chars().any(char::is_control)
        || model.to_lowercase().contains("cloud")
    {
        return Err("Select an installed local model".into());
    }
    if messages.is_empty()
        || messages.len() > 16
        || messages.last().is_none_or(|m| m.role != "user")
        || messages.iter().any(|m| {
            !["user", "assistant"].contains(&m.role.as_str()) || m.content.trim().is_empty()
        })
        || messages.iter().map(|m| m.content.len()).sum::<usize>() > 20_000
    {
        return Err("Invalid conversation or message too long".into());
    }
    let messages: Vec<_> = messages
        .iter()
        .map(|m| json!({"role":m.role,"content":m.content}))
        .collect();
    Ok(json!({"model":model,"messages":messages,"stream":false}))
}
fn parse(value: &Value) -> Result<String, String> {
    let text = value
        .pointer("/message/content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if text.is_empty() {
        Err("Ollama returned no text".into())
    } else {
        Ok(text.to_owned())
    }
}
pub async fn ask(model: String, messages: Vec<Message>) -> Result<String, String> {
    ask_at(URL, model, messages).await
}
async fn ask_at(url: &str, model: String, messages: Vec<Message>) -> Result<String, String> {
    let body = request(&model, &messages)?;
    let value = crate::async_http::post(url, None, &body, true).await?;
    parse(&value)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constructs_local_chat_and_rejects_invalid_inputs() {
        let messages = vec![Message {
            role: "user".into(),
            content: "Hello".into(),
        }];
        let body = request("small:latest", &messages).unwrap();
        assert_eq!(body["stream"], false);
        assert_eq!(body["messages"][0]["content"], "Hello");
        assert!(request("example:cloud", &messages).is_err());
        assert!(request("small", &[]).is_err());
        assert_eq!(
            parse(&json!({"message":{"content":" answer "}})).unwrap(),
            "answer"
        );
        assert!(parse(&json!({})).is_err());
    }
    #[test]
    fn local_chat_sends_history_and_reads_a_mock_response() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
            thread,
            time::Duration,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/api/chat", listener.local_addr().unwrap());
        let worker = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut input = Vec::new();
            let mut chunk = [0u8; 1024];
            let (start, length) = loop {
                let n = socket.read(&mut chunk).unwrap();
                assert!(n > 0);
                input.extend_from_slice(&chunk[..n]);
                if let Some(p) = input.windows(4).position(|w| w == b"\r\n\r\n") {
                    let header = String::from_utf8_lossy(&input[..p]);
                    let length = header
                        .lines()
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|n| n.trim().parse::<usize>().unwrap())
                        })
                        .unwrap();
                    break (p + 4, length);
                }
                assert!(input.len() < 16384);
            };
            while input.len() < start + length {
                let n = socket.read(&mut chunk).unwrap();
                assert!(n > 0);
                input.extend_from_slice(&chunk[..n]);
            }
            let body: Value = serde_json::from_slice(&input[start..start + length]).unwrap();
            assert_eq!(body["model"], "test-local");
            assert_eq!(body["messages"].as_array().unwrap().len(), 3);
            assert_eq!(body["stream"], false);
            let reply = br#"{"message":{"content":"local answer"}}"#;
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                reply.len()
            )
            .unwrap();
            socket.write_all(reply).unwrap();
        });
        let messages = vec![
            Message {
                role: "user".into(),
                content: "one".into(),
            },
            Message {
                role: "assistant".into(),
                content: "two".into(),
            },
            Message {
                role: "user".into(),
                content: "three".into(),
            },
        ];
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        assert_eq!(
            runtime
                .block_on(ask_at(&url, "test-local".into(), messages))
                .unwrap(),
            "local answer"
        );
        worker.join().unwrap();
    }
}
