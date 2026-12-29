//! Messages with their length before them, as language servers and debuggers speak.
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

const MOST: usize = 64 << 20;
#[derive(Clone)]
pub struct Wire(mpsc::UnboundedSender<Value>);
impl Wire {
    /// `hear` gets every message, and None when the other side is gone.
    pub fn open<R, W>(read: R, mut write: W, hear: impl Fn(Option<Value>) + Send + 'static) -> Wire
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        let (tx, mut rx) = mpsc::unbounded_channel::<Value>();
        tokio::spawn(async move {
            while let Some(v) = rx.recv().await {
                let b = v.to_string();
                let head = format!("Content-Length: {}\r\n\r\n", b.len());
                if write.write_all(head.as_bytes()).await.is_err()
                    || write.write_all(b.as_bytes()).await.is_err()
                    || write.flush().await.is_err()
                {
                    return;
                }
            }
        });
        tokio::spawn(async move {
            let mut r = BufReader::new(read);
            while let Some(v) = one(&mut r).await {
                hear(Some(v));
            }
            hear(None);
        });
        Wire(tx)
    }
    pub fn send(&self, v: Value) {
        let _ = self.0.send(v);
    }
}
async fn one<R: AsyncRead + Unpin>(r: &mut BufReader<R>) -> Option<Value> {
    loop {
        let (mut size, mut line) = (None, String::new());
        loop {
            line.clear();
            if r.read_line(&mut line).await.ok()? == 0 {
                return None;
            }
            let l = line.trim();
            if l.is_empty() {
                if size.is_some() {
                    break;
                }
                continue;
            }
            if let Some((k, v)) = l.split_once(':')
                && k.eq_ignore_ascii_case("content-length")
            {
                size = v.trim().parse::<usize>().ok().filter(|n| *n <= MOST);
            }
        }
        let mut b = vec![0; size?];
        r.read_exact(&mut b).await.ok()?;
        match serde_json::from_slice(&b) {
            Ok(v) => return Some(v),
            Err(e) => tracing::debug!("a message that is no JSON: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[tokio::test]
    async fn there_and_back() {
        let (a, b) = tokio::io::duplex(64);
        let (ar, aw) = tokio::io::split(a);
        let (br, bw) = tokio::io::split(b);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let far = std::sync::Arc::new(std::sync::OnceLock::<Wire>::new());
        let f = far.clone();
        let _ = far.set(Wire::open(br, bw, move |v| {
            if let (Some(v), Some(w)) = (v, f.get()) {
                w.send(json!({ "again": v }));
            }
        }));
        let w = Wire::open(ar, aw, move |v| {
            let _ = tx.send(v);
        });
        let long = "نص ".repeat(500);
        w.send(json!({ "a": long }));
        assert_eq!(rx.recv().await.unwrap().unwrap()["again"]["a"], long);
    }
}
