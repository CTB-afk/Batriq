//! An add-on at work. It runs where the members' small programs do: a hidden browser with an empty profile, no internet, no way to this app and none to the files.
//! Whatever it wants from outside it has to ask for, one thing at a time, and the engine says yes or no at that moment.
use crate::browser::{BrowserError, Page, Throwaway};
use batriq_core::text::{head, lines, trim};
use serde_json::{Value, json};
use std::time::Duration;

/// What it came to, or what it needs before it can go on.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Said(String),
    Failed(String),
    /// `read` `{path}`, `list`, `write` `{path, text}`, `fetch` `{url}`.
    Wants(String, Value),
}
pub struct Shut {
    work: Throwaway,
    page: Page,
}
/// Everything it can see of the app. What was added in 1.1 is not there for one written by 1.0, so that it fails here as it would have there.
const ROOM: &str = r#"(sdk, code) => {
  "use strict";
  const tools = new Map(), wants = [];
  let ring = null, open = null, n = 0;
  const tell = () => { if (ring && !open && wants.length) { const r = ring; ring = null; open = wants.shift(); r({ wants: open.what, args: open.args }); } };
  const ask = (what, args) => new Promise((yes, no) => { wants.push({ what, args, yes, no }); tell(); });
  const host = { read: path => ask("read", { path: String(path) }), write: (path, text) => ask("write", { path: String(path), text: String(text) }), fetch: url => ask("fetch", { url: String(url) }) };
  if (Number(sdk.split(".")[1]) >= 1) host.list = () => ask("list", {});
  Object.freeze(host);
  const batriq = Object.freeze({ sdk, tool: (name, f) => { if (typeof f !== "function") throw new Error("batriq.tool needs a function"); tools.set(String(name), f); } });
  new Function("batriq", code)(batriq);
  const next = () => new Promise(r => { ring = r; tell(); });
  const text = v => typeof v === "string" ? v : v === undefined || v === null ? "" : JSON.stringify(v, null, 2);
  window.__shut = {
    names: [...tools.keys()],
    call(name, args) {
      const f = tools.get(name), me = ++n;
      if (!f) return { failed: "no such tool: " + name };
      const p = next();
      const end = x => { if (me === n && ring) { const r = ring; ring = null; r(x); } };
      Promise.resolve().then(() => f(args, host)).then(v => end({ said: text(v) }), e => end({ failed: String(e && e.message || e) }));
      return p;
    },
    answer(ok, v) { const o = open; open = null; const p = next(); if (o) ok ? o.yes(v) : o.no(new Error(v)); return p; }
  };
  return window.__shut.names;
}"#;

fn plain(e: &BrowserError) -> String {
    head(lines(&e.to_string()).first().map_or("", |l| trim(l)), 240).to_string()
}
impl Shut {
    /// Reads the add-on in. Gives the tools it really has.
    pub async fn open(code: &str, sdk: &str) -> Result<(Shut, Vec<String>), String> {
        let work = Throwaway::open(None).await.map_err(|e| match e {
            BrowserError::Missing => "لا يوجد متصفح على الجهاز لتشغيل الإضافة.".to_string(),
            e => e.to_string(),
        })?;
        let start = async {
            let page = work.browser.page("about:blank", Duration::from_secs(6)).await?;
            let names = page
                .eval(&format!("({ROOM})({}, {})", json!(sdk), json!(code)), json!({}), Duration::from_secs(6))
                .await?;
            Ok::<_, BrowserError>((page, names))
        };
        match start.await {
            Ok((page, names)) => {
                let names =
                    names.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
                Ok((Shut { work, page }, names))
            }
            Err(e) => {
                work.close().await;
                Err(format!("الإضافة ما اشتغلت: {}", plain(&e)))
            }
        }
    }
    async fn step(&self, what: String, limit: Duration) -> Step {
        match self.page.eval(&what, json!({}), limit).await {
            Err(BrowserError::Frozen(_)) => Step::Failed("طولت أكثر من المسموح، فأوقفناها.".into()),
            Err(e) => Step::Failed(plain(&e)),
            Ok(v) => match (v["said"].as_str(), v["wants"].as_str()) {
                (Some(s), _) => Step::Said(s.into()),
                (_, Some(w)) => Step::Wants(w.into(), v["args"].clone()),
                _ => Step::Failed(head(v["failed"].as_str().unwrap_or("رد غير مفهوم"), 400).into()),
            },
        }
    }
    pub async fn call(&self, tool: &str, args: &Value, limit: Duration) -> Step {
        self.step(format!("window.__shut.call({}, {args})", json!(tool)), limit).await
    }
    /// Gives it what it asked for, or why it does not get it, and waits for the next thing.
    pub async fn answer(&self, r: Result<Value, String>, limit: Duration) -> Step {
        let (ok, v) = match r {
            Ok(v) => (true, v),
            Err(e) => (false, json!(e)),
        };
        self.step(format!("window.__shut.answer({ok}, {v})"), limit).await
    }
    pub async fn close(self) {
        self.work.close().await;
    }
}
