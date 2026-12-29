//! An MCP server: a program on this computer, or an address, that offers tools. It speaks the 2026-07-28 rules when the server does, and the older ones with a greeting otherwise.
//! A server is a stranger with the rights of his account: nothing it says is an order, and what it asks back is refused.
use crate::run::{command, start};
use crate::win::Job;
use batriq_core::hub::{ToolDef, Two, tool_name};
use batriq_core::text::{head, trim};
use futures_util::StreamExt;
use reqwest::header::{ACCEPT, CONTENT_TYPE};
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin};
use tokio::sync::mpsc::{Receiver, channel};
use tokio_util::sync::CancellationToken;

pub const NEW: &str = "2026-07-28";
const OLD: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const LINE: usize = 8_000_000;
/// So long it may take to say anything the first time: some are fetched before they begin.
const FIRST: Duration = Duration::from_secs(40);
const PROBE: Duration = Duration::from_secs(4);

/// Where it is, and the secret values it is given: variables of its program, or headers of its address.
#[derive(Debug, Clone, Default)]
pub struct Place {
    pub cmd: Vec<String>,
    pub url: String,
    pub secrets: Vec<(String, String)>,
    pub cwd: Option<PathBuf>,
}
enum Line {
    Program {
        child: Box<Child>,
        job: Job,
        say: Option<ChildStdin>,
        hear: Receiver<Value>,
    },
    Address {
        client: reqwest::Client,
        session: Option<String>,
    },
    /// The oldest way over an address: it speaks through one stream that stays open, and is written to at a second address.
    Stream {
        client: reqwest::Client,
        to: url::Url,
        hear: Receiver<Value>,
        ear: tokio::task::JoinHandle<()>,
    },
}
pub struct Mcp {
    at: Place,
    line: Line,
    /// The rules it speaks by.
    pub rules: String,
    n: u64,
    pub name: String,
}
enum Lost {
    /// It answered with an error: its number and its words.
    Said(i64, String),
    /// Over HTTP, with no reason that can be read.
    Status(u16),
    Late,
    Gone,
    Stopped,
}
fn me() -> Value {
    json!({ "name": "Batriq", "version": crate::update::VERSION })
}
/// A name or a value that can stand in a header.
fn safe(s: &str) -> bool {
    s.bytes().all(|b| (0x21..0x7f).contains(&b))
}
/// `http` only on this computer: what is sent elsewhere is sealed on the way.
pub fn clean_place(url: &str) -> Option<String> {
    let u = url::Url::parse(trim(url)).ok()?;
    let here = matches!(u.host_str()?, "127.0.0.1" | "localhost" | "[::1]");
    let good = u.scheme() == "https" || (u.scheme() == "http" && here);
    (good && u.username().is_empty() && u.password().is_none()).then(|| u.to_string())
}
impl Mcp {
    /// Reaches it and learns which rules it speaks by. The error is for him to read.
    pub async fn open(at: Place) -> Result<Mcp, String> {
        let mut m = Mcp::begin(at.clone())?;
        match m.greet().await {
            Ok(()) => return Ok(m),
            // some old ones end when they hear something they do not know
            Err(Lost::Gone) if !at.cmd.is_empty() => {}
            Err(e) => {
                let e = m.words(e);
                m.close().await;
                return Err(e);
            }
        }
        m.close().await;
        let mut m = Mcp::begin(at)?;
        match m.old_greeting().await {
            Ok(()) => Ok(m),
            Err(e) => {
                let e = m.words(e);
                m.close().await;
                Err(e)
            }
        }
    }
    /// One that knows only the rules of 2024 is asked for its stream, and says there where it is written to.
    async fn stream(&mut self) -> Result<(), Lost> {
        let Line::Address { client, .. } = &self.line else { return Err(Lost::Gone) };
        let client = client.clone();
        let mut r = client.get(&self.at.url).header(ACCEPT, "text/event-stream");
        for (k, v) in &self.at.secrets {
            r = r.header(k, v);
        }
        let r = tokio::time::timeout(Duration::from_secs(20), r.send()).await;
        let r = r.map_err(|_| Lost::Late)?.map_err(|_| Lost::Gone)?;
        let status = r.status().as_u16();
        let flows = r.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok());
        if status != 200 || !flows.is_some_and(|c| c.starts_with("text/event-stream")) {
            return Err(Lost::Status(status));
        }
        let (tell, hear) = channel(64);
        let (put, mut at) = channel::<String>(1);
        let ear = tokio::spawn(async move {
            let (mut all, mut from) = (Vec::<u8>::new(), r.bytes_stream());
            while let Some(Ok(b)) = from.next().await {
                all.extend_from_slice(&b);
                while let Some((event, rest)) = event_in(&all) {
                    all.drain(..rest);
                    let sent = match event {
                        (name, data) if name == "endpoint" => put.try_send(data).is_ok(),
                        (_, data) => match serde_json::from_str::<Value>(&data) {
                            Ok(v) => tell.send(v).await.is_ok(),
                            Err(_) => true,
                        },
                    };
                    if !sent {
                        return;
                    }
                }
                if all.len() > LINE {
                    return;
                }
            }
        });
        let to = tokio::time::timeout(PROBE, at.recv()).await.ok().flatten();
        let here = url::Url::parse(&self.at.url).map_err(|_| Lost::Gone)?;
        // his secret goes with every word, so only to where he said
        let to = to.and_then(|t| here.join(trim(&t)).ok()).filter(|t| t.origin() == here.origin());
        let Some(to) = to else {
            ear.abort();
            return Err(Lost::Status(status));
        };
        self.line = Line::Stream { client, to, hear, ear };
        Ok(())
    }
    fn begin(at: Place) -> Result<Mcp, String> {
        let line = if at.cmd.is_empty() {
            let url = clean_place(&at.url).ok_or("العنوان غير صحيح. يبدأ بـ https، أو http على جهازك فقط.")?;
            let b = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(8));
            let b = if url.starts_with("https") { b } else { b.no_proxy() };
            Line::Address { client: b.build().map_err(|e| e.to_string())?, session: None }
        } else {
            let mut cmd = at.cmd.clone();
            if let Some(p) = crate::connect::on_path(&cmd[0]) {
                cmd[0] = p.to_string_lossy().into_owned();
            }
            let mut c = command(&cmd, &[]);
            c.envs(at.secrets.iter().map(|(k, v)| (k, v)));
            c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
            if let Some(d) = &at.cwd {
                c.current_dir(d);
            }
            let (mut child, job) = start(&mut c).map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => format!("البرنامج «{}» غير موجود على جهازك.", at.cmd[0]),
                _ => format!("البرنامج ما اشتغل: {e}"),
            })?;
            let (out, err) = (child.stdout.take(), child.stderr.take());
            let (tell, hear) = channel(64);
            tokio::spawn(async move {
                let Some(out) = out else { return };
                let mut r = BufReader::new(out);
                let mut line = vec![];
                loop {
                    line.clear();
                    match (&mut r).take(LINE as u64).read_until(b'\n', &mut line).await {
                        Ok(n) if n > 0 => {}
                        _ => return,
                    }
                    // what is no message is not heard: some print a word of greeting there
                    if let Ok(v) = serde_json::from_slice::<Value>(&line)
                        && tell.send(v).await.is_err()
                    {
                        return;
                    }
                }
            });
            tokio::spawn(async move {
                // read so that it never waits for us, and thrown away: it may hold anything
                let (Some(mut e), mut part) = (err, [0; 4096]) else { return };
                while matches!(e.read(&mut part).await, Ok(1..)) {}
            });
            let say = child.stdin.take();
            Line::Program { child: Box::new(child), job, say, hear }
        };
        Ok(Mcp { at, line, rules: String::new(), n: 0, name: String::new() })
    }
    async fn greet(&mut self) -> Result<(), Lost> {
        self.rules = NEW.into();
        let limit = if matches!(self.line, Line::Program { .. }) { PROBE } else { Duration::from_secs(20) };
        match self.ask("server/discover", json!({}), limit, &CancellationToken::new()).await {
            Ok(v) if v["supportedVersions"].is_array() => {
                self.name = v["_meta"]["io.modelcontextprotocol/serverInfo"]["name"].as_str().unwrap_or("").into();
                if v["supportedVersions"].as_array().is_some_and(|l| l.iter().any(|x| x == NEW)) {
                    Ok(())
                } else {
                    self.old_greeting().await
                }
            }
            // it speaks the new way of saying no, and none of our versions
            Err(Lost::Said(-32022, why)) if !OLD.iter().any(|v| why.contains(v)) => Err(Lost::Said(-32022, why)),
            Err(e @ (Lost::Gone | Lost::Stopped)) => Err(e),
            Err(Lost::Status(s @ (401 | 403))) => Err(Lost::Status(s)),
            first => match self.old_greeting().await {
                // it was only slow to begin, and knows nothing but the new rules: now it is awake
                Err(Lost::Said(..)) if matches!(first, Err(Lost::Late)) => {
                    self.rules = NEW.into();
                    let v = self.ask("server/discover", json!({}), FIRST, &CancellationToken::new()).await?;
                    if !v["supportedVersions"].as_array().is_some_and(|l| l.iter().any(|x| x == NEW)) {
                        return Err(Lost::Said(0, "نسخة بروتوكوله غير معروفة هنا".into()));
                    }
                    self.name = v["_meta"]["io.modelcontextprotocol/serverInfo"]["name"].as_str().unwrap_or("").into();
                    Ok(())
                }
                Err(Lost::Status(s @ (400 | 404 | 405 | 406 | 415 | 501))) => {
                    self.stream().await.map_err(|e| if matches!(e, Lost::Status(_)) { Lost::Status(s) } else { e })?;
                    self.old_greeting().await
                }
                r => r,
            },
        }
    }
    async fn old_greeting(&mut self) -> Result<(), Lost> {
        self.rules = OLD[0].into();
        let v = self
            .ask(
                "initialize",
                json!({ "protocolVersion": OLD[0], "capabilities": {}, "clientInfo": me() }),
                FIRST,
                &CancellationToken::new(),
            )
            .await?;
        let rules = v["protocolVersion"].as_str().unwrap_or("");
        if !OLD.contains(&rules) {
            return Err(Lost::Said(0, "نسخة بروتوكوله غير معروفة هنا".into()));
        }
        self.rules = rules.into();
        self.name = v["serverInfo"]["name"].as_str().unwrap_or("").into();
        self.tell("notifications/initialized", json!({})).await
    }
    /// A word that nobody answers.
    async fn tell(&mut self, method: &str, params: Value) -> Result<(), Lost> {
        let m = json!({ "jsonrpc": "2.0", "method": method, "params": params });
        match &mut self.line {
            Line::Program { .. } | Line::Stream { .. } => self.write(&m).await,
            Line::Address { .. } => self.post(&m, None).await.map(drop),
        }
    }
    async fn write(&mut self, m: &Value) -> Result<(), Lost> {
        if let Line::Stream { client, to, .. } = &self.line {
            let mut r = client.post(to.clone()).header(CONTENT_TYPE, "application/json").body(m.to_string());
            for (k, v) in &self.at.secrets {
                r = r.header(k, v);
            }
            return match tokio::time::timeout(Duration::from_secs(20), r.send()).await {
                Ok(Ok(r)) if r.status().is_success() => Ok(()),
                Ok(Ok(r)) => Err(Lost::Status(r.status().as_u16())),
                Ok(Err(_)) => Err(Lost::Gone),
                Err(_) => Err(Lost::Late),
            };
        }
        let Line::Program { say: Some(say), .. } = &mut self.line else { return Err(Lost::Gone) };
        let all = async {
            say.write_all(format!("{m}\n").as_bytes()).await?;
            say.flush().await
        };
        match tokio::time::timeout(Duration::from_secs(20), all).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(_)) => Err(Lost::Gone),
            Err(_) => Err(Lost::Late),
        }
    }
    async fn ask(
        &mut self,
        method: &str,
        mut params: Value,
        limit: Duration,
        stop: &CancellationToken,
    ) -> Result<Value, Lost> {
        self.n += 1;
        let id = self.n;
        if self.rules == NEW {
            params["_meta"] = json!({
                "io.modelcontextprotocol/protocolVersion": NEW, "io.modelcontextprotocol/clientInfo": me(), "io.modelcontextprotocol/clientCapabilities": {}
            });
        }
        let m = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let got = async {
            match &self.line {
                Line::Address { .. } => self.post(&m, Some(id)).await,
                Line::Program { .. } | Line::Stream { .. } => {
                    self.write(&m).await?;
                    loop {
                        let (Line::Program { hear, .. } | Line::Stream { hear, .. }) = &mut self.line else {
                            return Err(Lost::Gone);
                        };
                        let v = hear.recv().await.ok_or(Lost::Gone)?;
                        if v["method"].is_string() {
                            // an old one may ask us: it is told that we are here, and gets nothing else
                            if !v["id"].is_null() {
                                let r = if v["method"] == "ping" {
                                    ("result", json!({}))
                                } else {
                                    ("error", json!({ "code": -32601, "message": "not supported" }))
                                };
                                self.write(&json!({ "jsonrpc": "2.0", "id": v["id"], r.0: r.1 })).await?;
                            }
                        } else if v["id"] == id {
                            return Ok(v);
                        }
                    }
                }
            }
        };
        let cut = tokio::select! {
            r = got => return r.and_then(answer),
            () = stop.cancelled() => Lost::Stopped,
            () = tokio::time::sleep(limit) => Lost::Late,
        };
        if !matches!(self.line, Line::Address { .. }) && method != "initialize" && method != "server/discover" {
            let _ = self.tell("notifications/cancelled", json!({ "requestId": id })).await;
        }
        Err(cut)
    }
    async fn post(&mut self, m: &Value, id: Option<u64>) -> Result<Value, Lost> {
        let Line::Address { client, session } = &mut self.line else { return Err(Lost::Gone) };
        let mut r = client
            .post(&self.at.url)
            .header(CONTENT_TYPE, "application/json")
            .header(ACCEPT, "application/json, text/event-stream");
        let method = m["method"].as_str().unwrap_or("");
        if method != "initialize" {
            r = r.header("MCP-Protocol-Version", &self.rules);
        }
        if self.rules == NEW {
            r = r.header("Mcp-Method", method);
            if let Some(n) = m["params"]["name"].as_str().filter(|n| safe(n)) {
                r = r.header("Mcp-Name", n);
            }
        } else if let Some(s) = session {
            r = r.header("Mcp-Session-Id", s.as_str());
        }
        for (k, v) in &self.at.secrets {
            r = r.header(k, v);
        }
        let r = r.body(m.to_string()).send().await.map_err(|_| Lost::Gone)?;
        let head_of = |k: &str| r.headers().get(k).and_then(|v| v.to_str().ok()).map(String::from);
        if let Some(s) = head_of("mcp-session-id").filter(|s| self.rules != NEW && safe(s)) {
            *session = Some(s);
        }
        let status = r.status().as_u16();
        let flows = head_of("content-type").is_some_and(|c| c.starts_with("text/event-stream"));
        let Some(id) = id else { return if status < 300 { Ok(Value::Null) } else { Err(Lost::Status(status)) } };
        let (mut all, mut from) = (Vec::new(), r.bytes_stream());
        while let Some(b) = from.next().await {
            all.extend_from_slice(&b.map_err(|_| Lost::Gone)?);
            if all.len() > LINE {
                break;
            }
            if flows && let Some(v) = in_stream(&all, id) {
                return Ok(v);
            }
        }
        let v = if flows { in_stream(&all, id) } else { serde_json::from_slice::<Value>(&all).ok() };
        v.filter(|v| v["id"] == id || v["error"].is_object()).ok_or(Lost::Status(status))
    }
    fn words(&self, e: Lost) -> String {
        let clean = |s: &str| {
            let mut s = s.to_string();
            for (_, v) in self.at.secrets.iter().filter(|x| x.1.len() > 3) {
                s = s.replace(v.as_str(), "‹سر›");
            }
            head(&batriq_core::secrets::hide(&s).0, 300).to_string()
        };
        match e {
            Lost::Said(_, s) => format!("الخادم قال: {}", clean(&s)),
            Lost::Status(401 | 403) => "الخادم يطلب تسجيل دخول. سجّل دخولك فيه، أو ضع قيمته السرية.".into(),
            Lost::Status(c) => format!("العنوان رد برد غير مفهوم ({c}). تأكد أنه خادم MCP."),
            Lost::Late => "الخادم ما رد في الوقت المحدد.".into(),
            Lost::Gone if self.at.cmd.is_empty() => "ما قدرنا نوصل إلى العنوان.".into(),
            Lost::Gone => "البرنامج انقفل قبل ما يرد. تأكد من الأمر.".into(),
            Lost::Stopped => "أوقفته أنت.".into(),
        }
    }
    /// The tools it offers. They come without any rule: that is his to say.
    pub async fn tools(&mut self) -> Result<Vec<ToolDef>, String> {
        let (mut out, mut next): (Vec<ToolDef>, Option<String>) = (vec![], None);
        for _ in 0..10 {
            let p = next.take().map_or(json!({}), |c| json!({ "cursor": c }));
            let v = match self.ask("tools/list", p, FIRST, &CancellationToken::new()).await {
                Ok(v) => v,
                Err(e) => return Err(self.words(e)),
            };
            for t in v["tools"].as_array().into_iter().flatten() {
                let name = t["name"].as_str().unwrap_or("");
                if !tool_name(name) || out.iter().any(|x| x.name == name) || out.len() >= batriq_core::hub::TOOLS {
                    continue;
                }
                let s = batriq_core::live::plain_words(t["description"].as_str().or(t["title"].as_str()).unwrap_or(""));
                // a line in it that orders a member about is not passed on
                let s = batriq_core::hub::cleaned(&s).0;
                let about = batriq_core::text::brief(&s, 300);
                out.push(ToolDef {
                    name: name.into(),
                    about: Two { en: about, ..Default::default() },
                    input: Some(t["inputSchema"].clone()).filter(Value::is_object),
                    ..Default::default()
                });
            }
            next = v["nextCursor"].as_str().map(String::from);
            if next.is_none() {
                break;
            }
        }
        Ok(out)
    }
    pub async fn call(
        &mut self,
        tool: &str,
        args: &Value,
        limit: Duration,
        stop: &CancellationToken,
    ) -> Result<String, String> {
        let v = match self.ask("tools/call", json!({ "name": tool, "arguments": args }), limit, stop).await {
            Ok(v) => v,
            Err(e) => return Err(self.words(e)),
        };
        if v["resultType"].as_str().is_some_and(|t| t != "complete") {
            return Err("الخادم طلب معلومات إضافية أثناء العمل، وهذا غير مدعوم هنا.".into());
        }
        let text = said(&v);
        if v["isError"] == true { Err(text) } else { Ok(text) }
    }
    /// It is asked to end by closing its ear, and then ended with everything it started.
    pub async fn close(self) {
        match self.line {
            Line::Program { mut child, job, say, hear } => {
                drop(say);
                drop(hear);
                let _ = tokio::time::timeout(Duration::from_millis(1500), child.wait()).await;
                job.kill();
            }
            Line::Stream { ear, .. } => ear.abort(),
            Line::Address { .. } => {}
        }
    }
}
fn answer(v: Value) -> Result<Value, Lost> {
    let e = &v["error"];
    if e.is_object() {
        let more = if e["data"].is_null() { String::new() } else { format!(" {}", e["data"]) };
        return Err(Lost::Said(
            e["code"].as_i64().unwrap_or(0),
            format!("{}{more}", e["message"].as_str().unwrap_or("")),
        ));
    }
    Ok(v["result"].clone())
}
/// The first whole event of a stream, its name and its words, and how much of the stream it takes.
fn event_in(all: &[u8]) -> Option<((String, String), usize)> {
    let end = |mark: &[u8]| all.windows(mark.len()).position(|w| w == mark).map(|i| i + mark.len());
    let n = [end(b"\n\n"), end(b"\r\n\r\n")].into_iter().flatten().min()?;
    let text = String::from_utf8_lossy(&all[..n]).into_owned();
    let of = |k: &str| {
        let l = text.lines().filter_map(|l| l.strip_prefix(k)).map(|l| l.strip_prefix(' ').unwrap_or(l));
        l.collect::<Vec<_>>().join("\n")
    };
    Some(((of("event:"), of("data:")), n))
}
/// The answer to this question in a stream of events, once it has come whole.
fn in_stream(all: &[u8], id: u64) -> Option<Value> {
    let all = String::from_utf8_lossy(all).replace("\r\n", "\n");
    let whole = &all[..all.rfind("\n\n").map_or(0, |i| i + 1)];
    whole.split("\n\n").find_map(|event| {
        let data: Vec<&str> =
            event.lines().filter_map(|l| l.strip_prefix("data:")).map(|l| l.strip_prefix(' ').unwrap_or(l)).collect();
        serde_json::from_str::<Value>(&data.join("\n")).ok().filter(|v| v["id"] == id && v["method"].is_null())
    })
}
/// What a tool gave, as text. A picture or a sound is only named.
fn said(v: &Value) -> String {
    let one = |c: &Value| match c["type"].as_str().unwrap_or("") {
        "text" => c["text"].as_str().unwrap_or("").to_string(),
        "resource_link" => format!("{} {}", c["name"].as_str().unwrap_or(""), c["uri"].as_str().unwrap_or("")),
        "resource" => c["resource"]["text"].as_str().unwrap_or("[ملف لا يُعرض كنص]").to_string(),
        k => format!("[{k} لا يُعرض كنص]"),
    };
    let l: Vec<String> = v["content"].as_array().into_iter().flatten().map(one).filter(|s| !s.is_empty()).collect();
    if l.is_empty() && !v["structuredContent"].is_null() { v["structuredContent"].to_string() } else { l.join("\n") }
}
/// The words of a command he wrote, as a program and what it is given. Quotes hold words together.
pub fn split_command(s: &str) -> Vec<String> {
    let (mut out, mut now, mut quoted, mut any) = (vec![], String::new(), None, false);
    for c in trim(s).chars() {
        match (c, quoted) {
            (c, Some(q)) if c == q => quoted = None,
            ('"' | '\'', None) => (quoted, any) = (Some(c), true),
            (c, None) if c.is_whitespace() => {
                if any || !now.is_empty() {
                    out.push(std::mem::take(&mut now));
                }
                any = false;
            }
            (c, _) => now.push(c),
        }
    }
    if any || !now.is_empty() {
        out.push(now);
    }
    out
}
/// `NAME=value`, one a line. An error is the line that is none.
pub fn split_secrets(s: &str) -> Result<Map<String, Value>, String> {
    let mut out = Map::new();
    for l in s.lines().map(trim).filter(|l| !l.is_empty()) {
        let (k, v) = l.split_once('=').ok_or_else(|| head(l, 12).to_string())?;
        let (k, v) = (trim(k), trim(v));
        if k.is_empty() || v.is_empty() || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
            return Err(head(k, 24).into());
        }
        out.insert(k.into(), v.into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_he_writes_is_read() {
        assert_eq!(split_command(r#" node "C:/my tools/a b.mjs" --x '' "#), ["node", "C:/my tools/a b.mjs", "--x", ""]);
        assert_eq!(split_command("  "), Vec::<String>::new());
        assert_eq!(split_secrets("A_KEY = x=y\n\nB=2").unwrap().len(), 2);
        assert_eq!(split_secrets("oops").unwrap_err(), "oops");
        assert_eq!(clean_place("http://127.0.0.1:3845/mcp").as_deref(), Some("http://127.0.0.1:3845/mcp"));
        assert_eq!(
            [
                clean_place("http://example.com/mcp"),
                clean_place("https://a:b@example.com/"),
                clean_place("file:///c:/x")
            ],
            [None, None, None]
        );
    }
    #[test]
    fn an_answer_is_found_in_a_stream_once_it_is_whole() {
        let s = b": hi\n\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\n\nevent: message\r\ndata: {\"id\":3,\r\ndata: \"result\":{}}\r\n\r\n";
        assert_eq!(in_stream(s, 3).unwrap()["result"], json!({}));
        assert!(in_stream(&s[..s.len() - 2], 3).is_none() && in_stream(s, 4).is_none());
    }
}
