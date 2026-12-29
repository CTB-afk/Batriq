//! Getting a member ready: its vendor's own installer, then its vendor's own sign-in window. This app never sees a password or a token.
use crate::programs::command;
use crate::run::Scratch;
use crate::web::Web;
use batriq_core::model::Who;
use batriq_core::re;
use batriq_core::text::{Find, len, tail, trim};
use std::ffi::OsString;
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Install,
    Update,
    Login,
}
/// The published Windows installers: code.claude.com/docs/en/setup, github.com/openai/codex, antigravity.google/docs/cli
fn installer(m: Who) -> &'static str {
    match m {
        Who::Claude => "https://claude.ai/install.ps1",
        Who::Chatgpt => "https://chatgpt.com/codex/install.ps1",
        _ => "https://antigravity.google/cli/install.ps1",
    }
}
/// Installers look at the processor and the system folders, so they get the usual environment, without anything that looks like a key.
fn open_env() -> impl Iterator<Item = (OsString, OsString)> {
    let quiet = |k: &OsString| k.to_str().is_some_and(|k| !re!("key|token|secret|passw|^batriq_|^node_", "i").is(k));
    std::env::vars_os().filter(move |(k, _)| quiet(k)).chain([("CODEX_NON_INTERACTIVE".into(), "1".into())])
}
const LONG: Duration = Duration::from_secs(15 * 60);
const NO_WINDOW: u32 = 0x0800_0000;
const OWN_WINDOW: u32 = 0x0000_0010;

/// The end of what a program said, without colours and without anyone's address.
fn clean(s: &str) -> String {
    let s = re!(r"\x1b\[[0-9;?]*[a-z]", "i").swap(s, "");
    let s = re!(r#"[^\s@"]+@[^\s@"]+"#).swap(&s, "‹بريد›");
    let l: Vec<&str> = trim(&s).lines().filter(|l| !trim(l).is_empty()).collect();
    tail(&l[l.len().saturating_sub(6)..].join("\n"), 600).to_string()
}
async fn hear(r: Option<impl AsyncRead + Unpin>, said: Arc<Mutex<String>>) {
    let Some(mut r) = r else { return };
    let mut part = [0; 4096];
    while let Ok(n @ 1..) = r.read(&mut part).await {
        let mut s = said.lock().unwrap_or_else(PoisonError::into_inner);
        *s += &String::from_utf8_lossy(&part[..n]);
        if len(&s) > 8000 {
            *s = tail(&s, 4000).to_string();
        }
    }
}
/// Runs it out of sight and gives back the end of what it said. An installer may leave an updater running, so nothing it started is ended with it.
async fn quietly(mut c: Command) -> String {
    c.env_clear()
        .envs(open_env())
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match c.spawn() {
        Ok(c) => c,
        Err(e) => return e.to_string(),
    };
    let said = Arc::new(Mutex::new(String::new()));
    let ears =
        [tokio::spawn(hear(child.stdout.take(), said.clone())), tokio::spawn(hear(child.stderr.take(), said.clone()))];
    let late = tokio::time::timeout(LONG, child.wait()).await.is_err();
    if late {
        // ends itself with its owner
        let _ = child.kill().await;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    ears.iter().for_each(|e| e.abort());
    let mut s = said.lock().unwrap_or_else(PoisonError::into_inner).clone();
    if late {
        s += "\nانتهى الوقت";
    }
    s
}
async fn install(web: &Web, m: Who) -> String {
    let Some(script) = web.text(installer(m)).await else {
        return "تعذر تنزيل ملف التثبيت من موقع الشركة. تأكد من الإنترنت.".into();
    };
    let place = match Scratch::new("setup") {
        Ok(p) => p,
        Err(e) => return e.to_string(),
    };
    let file = place.path().join("install.ps1");
    // the mark at the start tells PowerShell how the text is written
    if let Err(e) = std::fs::write(&file, format!("\u{feff}{script}")) {
        return e.to_string();
    }
    let mut c = Command::new("powershell.exe");
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&file)
        .current_dir(place.path());
    quietly(c).await
}
/// One step for one member. What comes back is only what the program said: whether it worked is found out by looking again.
pub async fn run(web: &Web, m: Who, step: Step) -> String {
    if crate::programs::stays_in(&format!("{step:?} {m:?}")) {
        return String::new();
    }
    if step == Step::Install {
        return clean(&install(web, m).await);
    }
    let Some(cmd) = command(m) else { return String::new() };
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..]);
    if step == Step::Update {
        c.arg("update");
        return clean(&quietly(c).await);
    }
    // in a window of its own: the owner signs in there with his own hands
    c.args(if m == Who::Claude { vec!["auth", "login"] } else { vec!["login"] })
        .env_clear()
        .envs(open_env())
        .envs(crate::programs::home_of(&cmd))
        .creation_flags(OWN_WINDOW);
    if let Ok(mut child) = c.spawn() {
        let _ = tokio::time::timeout(LONG, child.wait()).await;
    }
    String::new()
}
