//! The way between the browser extension and the app: a browser starts `BatriqLink.exe`, which passes messages on through a private pipe of this computer.
//! Both sides speak the same frames: four bytes that say how long, then JSON.
use std::io;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// The only extension that is listened to. The number comes from the key in its manifest.
pub const EXTENSION: &str = "chrome-extension://eleocnajjipiognclkgedegiilcjmkko/";
pub const HOST: &str = "com.batriq.app";
pub const PROTOCOL: u64 = 1;
/// The longest message either side may send. A browser sends no more than this.
pub const LONGEST: usize = 64 << 20;
/// A browser takes no more than 1 MB from here at once. A part is counted before it is quoted, which can double it.
pub const PART: usize = 400 << 10;

/// The pipe of whoever is signed in to this computer.
pub fn pipe() -> String {
    if let Ok(p) = std::env::var("BATRIQ_PIPE") {
        return p;
    }
    // told apart by the folder of the user's own data (FNV-1a, so both programs get the same)
    let who = std::env::var("LOCALAPPDATA").unwrap_or_default().to_lowercase();
    let mark = who.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!(r"\\.\pipe\Batriq-{mark:016x}")
}
/// The next message, or None when the other side has closed.
pub async fn read_frame(from: &mut (impl AsyncRead + Unpin)) -> io::Result<Option<Vec<u8>>> {
    let mut size = [0; 4];
    match from.read_exact(&mut size).await {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof || e.kind() == io::ErrorKind::BrokenPipe => return Ok(None),
        r => r?,
    };
    let size = u32::from_le_bytes(size) as usize;
    if size > LONGEST {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("a message of {size} bytes")));
    }
    let mut all = vec![0; size];
    from.read_exact(&mut all).await?;
    Ok(Some(all))
}
pub async fn write_frame(to: &mut (impl AsyncWrite + Unpin), all: &[u8]) -> io::Result<()> {
    let size = u32::try_from(all.len()).ok().filter(|n| *n as usize <= LONGEST);
    let size = size.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "too long"))?;
    to.write_all(&size.to_le_bytes()).await?;
    to.write_all(all).await?;
    to.flush().await
}
/// An answer as frames a browser takes: whole when it is short, otherwise in parts that are put together there.
pub fn in_parts(id: u64, answer: &serde_json::Value) -> Vec<Vec<u8>> {
    let all = answer.to_string();
    if all.len() <= PART {
        return vec![all.into_bytes()];
    }
    let (mut parts, mut rest) = (vec![], all.as_str());
    while !rest.is_empty() {
        let (a, b) = rest.split_at(rest.floor_char_boundary(PART));
        parts.push(a);
        rest = b;
    }
    let of = parts.len();
    let one = |(at, part): (usize, &&str)| {
        serde_json::json!({ "v": PROTOCOL, "id": id, "at": at, "of": of, "part": part }).to_string().into_bytes()
    };
    parts.iter().enumerate().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    #[tokio::test]
    async fn a_long_answer_goes_in_parts_a_browser_takes_and_comes_out_the_same() {
        // quotes and backslashes are the worst: each is written twice
        let all = json!({ "v": 1, "id": 7, "text": "صورة \"\\ 🙂".repeat(120_000) });
        let parts = in_parts(7, &all);
        assert!(parts.len() > 2 && parts.iter().all(|p| p.len() < 1_000_000));
        let mut whole = String::new();
        for (at, p) in parts.iter().enumerate() {
            let mut pipe = vec![];
            write_frame(&mut pipe, p).await.unwrap();
            let p: Value = serde_json::from_slice(&read_frame(&mut pipe.as_slice()).await.unwrap().unwrap()).unwrap();
            assert_eq!((&p["id"], &p["at"], &p["of"]), (&json!(7), &json!(at), &json!(parts.len())));
            whole += p["part"].as_str().unwrap();
        }
        assert_eq!(serde_json::from_str::<Value>(&whole).unwrap(), all);
        assert_eq!(in_parts(1, &json!({ "a": 1 })), [br#"{"a":1}"#.to_vec()]);
    }
    #[tokio::test]
    async fn a_closed_or_mad_side_is_noticed() {
        assert!(read_frame(&mut [].as_slice()).await.unwrap().is_none());
        assert!(read_frame(&mut u32::MAX.to_le_bytes().as_slice()).await.is_err());
        assert!(read_frame(&mut [9, 0, 0, 0, 1].as_slice()).await.is_err(), "half a message is not a message");
    }
}
