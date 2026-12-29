//! Asks each vendor's own program how much is left. No message is sent, so no turn runs and nothing is used up.
use crate::programs::command;
use crate::run::{Scratch, Way, clean_env, command as program, exec, start};
use batriq_core::limits::{self, Offer, Window};
use batriq_core::model::Who;
use batriq_core::re;
use batriq_core::text::Find;
use serde_json::{Value, json};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[derive(Debug, Clone, Default)]
pub struct Usage {
    pub windows: Vec<Window>,
    /// The models the program offers this account. Empty when it did not say.
    pub models: Vec<Offer>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NoUsage {
    #[error("not installed")]
    Missing,
    /// This version of the program cannot tell.
    #[error("too old")]
    Old,
    #[error("no answer")]
    Silent,
}
const LIMIT: Duration = Duration::from_secs(25);

/// Writes lines to a program and hears its lines until `take` has what it wanted. Then the program is ended.
async fn talk<T>(
    cmd: &[String],
    args: &[&str],
    cwd: Option<&Path>,
    first: Vec<Value>,
    mut take: impl FnMut(Value) -> (Vec<Value>, Option<Result<T, NoUsage>>),
) -> Result<T, NoUsage> {
    let mut c = program(cmd, &args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
    c.env_clear().envs(clean_env()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    if let Some(d) = cwd {
        c.current_dir(d);
    }
    let (mut child, job) = start(&mut c).map_err(|_| NoUsage::Silent)?;
    let (Some(mut w), Some(r)) = (child.stdin.take(), child.stdout.take()) else { return Err(NoUsage::Silent) };
    let work = async {
        let mut say = first;
        let mut lines = BufReader::new(r).lines();
        loop {
            for v in say.drain(..) {
                w.write_all(format!("{v}\n").as_bytes()).await.map_err(|_| NoUsage::Silent)?;
            }
            w.flush().await.map_err(|_| NoUsage::Silent)?;
            let Ok(Some(line)) = lines.next_line().await else { return Err(NoUsage::Silent) };
            let Ok(v) = serde_json::from_str(&line) else { continue };
            let (more, done) = take(v);
            if let Some(d) = done {
                return d;
            }
            say = more;
        }
    };
    let got = tokio::time::timeout(LIMIT, work).await.unwrap_or(Err(NoUsage::Silent));
    drop(w);
    // given a moment to end by itself
    if tokio::time::timeout(Duration::from_millis(1500), child.wait()).await.is_err() {
        job.kill();
        let _ = child.wait().await;
    }
    got
}
async fn claude(cmd: &[String]) -> Result<Usage, NoUsage> {
    let dir = Scratch::new("usage").map_err(|_| NoUsage::Silent)?;
    let args = [
        "-p",
        "--verbose",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--tools",
        "",
        "--setting-sources",
        "project",
        "--strict-mcp-config",
        "--mcp-config",
        r#"{"mcpServers":{}}"#,
        "--no-session-persistence",
    ];
    let ask = |id: &str, request: Value| json!({ "type": "control_request", "request_id": id, "request": request });
    let first = vec![
        ask("start", json!({ "subtype": "initialize" })),
        ask("usage", json!({ "subtype": "get_usage", "skip_behaviors": true })),
    ];
    let mut models = vec![];
    talk(cmd, &args, Some(dir.path()), first, |v| {
        let r = &v["response"];
        if r["request_id"] == "start" && r["response"]["models"].is_array() {
            models = limits::claude_models(&r["response"]);
        }
        if r["request_id"] != "usage" {
            return (vec![], None);
        }
        let done = if r["subtype"] == "success" {
            Ok(Usage { windows: limits::claude(&r["response"]), models: std::mem::take(&mut models) })
        } else if re!("unsupported", "i").is(r["error"].as_str().unwrap_or("")) {
            Err(NoUsage::Old)
        } else {
            Err(NoUsage::Silent)
        };
        (vec![], Some(done))
    })
    .await
}
async fn codex(cmd: &[String]) -> Result<Usage, NoUsage> {
    let who = json!({ "name": "batriq", "title": "Batriq", "version": crate::update::VERSION });
    let first = vec![json!({ "id": 1, "method": "initialize", "params": { "clientInfo": who } })];
    let (mut windows, mut models) = (None, None);
    talk(cmd, &["app-server", "--listen", "stdio://"], None, first, |v| {
        if v["id"] == 1 {
            let ask = |id: u32, method: &str| json!({ "id": id, "method": method, "params": {} });
            return (
                vec![json!({ "method": "initialized" }), ask(2, "account/rateLimits/read"), ask(3, "model/list")],
                None,
            );
        }
        if v["id"] == 2 {
            if !v["error"].is_null() {
                return (vec![], Some(Err(NoUsage::Silent)));
            }
            windows = Some(limits::codex(&v["result"]));
        }
        if v["id"] == 3 {
            models = Some(limits::codex_models(&v["result"]));
        }
        let done = windows.is_some() && models.is_some();
        (
            vec![],
            done.then(|| {
                Ok(Usage { windows: windows.take().unwrap_or_default(), models: models.take().unwrap_or_default() })
            }),
        )
    })
    .await
}
async fn gemini(cmd: &[String]) -> Result<Usage, NoUsage> {
    let ask = |l: &[&str]| {
        let l: Vec<String> = l.iter().map(|x| x.to_string()).collect();
        async move { exec(cmd, &l, Way { limit: LIMIT, ..Default::default() }).await }
    };
    let (left, models) = tokio::join!(ask(&["usage", "--json"]), ask(&["models"]));
    let windows = limits::gemini(&left.out).ok_or(NoUsage::Silent)?;
    Ok(Usage { windows, models: limits::gemini_models(&models.out) })
}
pub async fn read(m: Who) -> Result<Usage, NoUsage> {
    let cmd = command(m).ok_or(NoUsage::Missing)?;
    match m {
        Who::Claude => claude(&cmd).await,
        Who::Chatgpt => codex(&cmd).await,
        _ => gemini(&cmd).await,
    }
}
