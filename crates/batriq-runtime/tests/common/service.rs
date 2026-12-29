//! A made-up model service on this computer. It speaks as Ollama, OpenAI's kin and Anthropic do, and nothing leaves the computer.
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub type Say = Arc<dyn Fn(String) -> futures_util::future::BoxFuture<'static, String> + Send + Sync>;
#[derive(Clone)]
pub struct Service(Arc<Inner>);
pub struct Inner {
    pub port: u16,
    say: Say,
    /// Every request: its line, its head and its body.
    pub heard: Mutex<Vec<(String, String, Value)>>,
    /// Answers every question with this instead.
    pub code: AtomicU16,
    /// Hangs up in the middle of a reply.
    pub cut: AtomicBool,
    pub off: AtomicBool,
}
impl std::ops::Deref for Service {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}
impl Service {
    pub async fn open(say: Say) -> Service {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        let me = Service(Arc::new(Inner {
            port,
            say,
            heard: Mutex::default(),
            code: AtomicU16::new(0),
            cut: AtomicBool::new(false),
            off: AtomicBool::new(false),
        }));
        let s = me.clone();
        tokio::spawn(async move {
            while let Ok((c, _)) = l.accept().await {
                if s.off.load(Ordering::SeqCst) {
                    continue; // hung up on
                }
                let s = s.clone();
                tokio::spawn(async move { s.one(c).await });
            }
        });
        me
    }
    pub fn saying(text: &'static str) -> Say {
        Arc::new(move |_| Box::pin(async move { text.to_string() }))
    }
    pub fn questions(&self) -> usize {
        self.heard.lock().unwrap().iter().filter(|h| h.0.starts_with("POST") && !h.0.contains("/api/show")).count()
    }
    async fn one(&self, mut c: TcpStream) -> Option<()> {
        let mut b = Vec::new();
        let (head, body) = loop {
            let mut x = [0; 16384];
            let n = c.read(&mut x).await.ok().filter(|n| *n > 0)?;
            b.extend_from_slice(&x[..n]);
            let Some(at) = b.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
            let head = String::from_utf8_lossy(&b[..at]).to_string();
            let long = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:")?.trim().parse().ok());
            if b.len() >= at + 4 + long.unwrap_or(0) {
                break (head, b[at + 4..].to_vec());
            }
        };
        let line = head.lines().next()?.to_string();
        let j: Value = serde_json::from_slice(&body).unwrap_or_default();
        self.heard.lock().unwrap().push((line.clone(), head, j.clone()));
        let path = line.split(' ').nth(1)?.to_string();
        let code = self.code.load(Ordering::SeqCst);
        if code != 0 {
            let more = if code == 302 { "location: http://127.0.0.1:9/stolen\r\n" } else { "" };
            let t = json!({ "error": { "message": "no: secret-made-up-key" } }).to_string();
            let r = format!("HTTP/1.1 {code} X\r\n{more}content-length: {}\r\nconnection: close\r\n\r\n{t}", t.len());
            return c.write_all(r.as_bytes()).await.ok();
        }
        let list = json!({ "data": [
            { "id": "m1", "type": "vlm", "max_context_length": 4096, "context_length": 4096, "max_input_tokens": 200000, "max_tokens": 8000,
              "display_name": "Model one", "capabilities": { "image_input": { "supported": true } },
              "architecture": { "input_modalities": ["text", "image"] }, "pricing": { "prompt": "0.000001", "completion": "0.000002" } },
            { "id": "models/m2" }, { "id": "e", "type": "embeddings" } ] });
        let plain = match path.split('?').next()? {
            "/api/tags" => Some(json!({ "models": [{ "name": "m1:latest" }, { "name": "m2" }] })),
            "/api/show" => Some(
                json!({ "capabilities": ["completion", "vision"], "model_info": { "general.architecture": "llama", "llama.context_length": 131072 } }),
            ),
            "/props" => {
                Some(json!({ "default_generation_settings": { "n_ctx": 8192 }, "modalities": { "vision": false } }))
            }
            "/v1/key" => Some(json!({ "data": {} })),
            "/v1/models" | "/api/v0/models" => Some(list),
            // it knows two words for a lion
            "/v1/embeddings" => {
                let of = |t: &Value| {
                    let t = t.as_str().unwrap_or("");
                    let mut v = vec![0.2; 8];
                    v[0] += ["ليث", "أسد"].iter().filter(|w| t.contains(*w)).count() as f64;
                    v
                };
                let l = j["input"].as_array().cloned().unwrap_or_default();
                let l: Vec<Value> =
                    l.iter().enumerate().map(|(i, t)| json!({ "index": i, "embedding": of(t) })).collect();
                Some(json!({ "data": l }))
            }
            _ => None,
        };
        if let Some(v) = plain {
            let t = v.to_string();
            let r = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{t}",
                t.len()
            );
            return c.write_all(r.as_bytes()).await.ok();
        }
        let m = &j["messages"][0]["content"];
        let ask = m
            .as_str()
            .map(String::from)
            .or_else(|| m.as_array()?.iter().find_map(|x| x["text"].as_str()).map(String::from))?;
        let text = (self.say)(ask).await;
        c.write_all(b"HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n").await.ok()?;
        // in three pieces, one of them cut in the middle of a letter
        let l: Vec<char> = text.chars().collect();
        let parts: Vec<String> = l.chunks(l.len() / 3 + 1).map(|c| c.iter().collect()).collect();
        let cut = self.cut.load(Ordering::SeqCst);
        for (i, p) in parts.iter().enumerate() {
            if cut && i == 1 {
                return None;
            }
            let v = match path.as_str() {
                "/api/chat" => {
                    json!({ "message": { "role": "assistant", "content": p }, "done": false }).to_string() + "\n"
                }
                "/v1/messages" => format!(
                    "event: x\ndata: {}\n\n",
                    json!({ "type": "content_block_delta", "delta": { "type": "text_delta", "text": p } })
                ),
                _ => format!("data: {}\n\n", json!({ "choices": [{ "delta": { "content": p } }] })),
            };
            let (a, b) = v.as_bytes().split_at(v.len() / 2);
            c.write_all(a).await.ok()?;
            c.flush().await.ok()?;
            tokio::time::sleep(Duration::from_millis(2)).await;
            c.write_all(b).await.ok()?;
        }
        let end = match path.as_str() {
            "/api/chat" => json!({ "message": { "content": "" }, "done": true, "done_reason": "stop", "prompt_eval_count": 100, "eval_count": 50 }).to_string(),
            "/v1/messages" => format!(
                "data: {}\n\ndata: {}\n\n",
                json!({ "type": "message_start", "message": { "usage": { "input_tokens": 90, "cache_read_input_tokens": 10, "output_tokens": 1 } } }),
                json!({ "type": "message_delta", "delta": { "stop_reason": "end_turn" }, "usage": { "output_tokens": 50 } })
            ) + "data: {\"type\":\"message_stop\"}\n\n",
            _ => format!(
                "data: {}\n\ndata: {}\n\ndata: [DONE]\n\n",
                json!({ "choices": [{ "delta": {}, "finish_reason": "stop" }] }),
                json!({ "choices": [], "usage": { "prompt_tokens": 100, "completion_tokens": 50 } })
            ),
        };
        c.write_all(end.as_bytes()).await.ok()
    }
}
