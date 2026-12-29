//! A made-up world: nobody is asked, nothing is opened, and no subscription is used.
#![allow(dead_code)]
pub mod service;
use batriq_core::keep::hex;
use batriq_core::model::{Cite, Fact, Who};
use batriq_engine::Mode;
use batriq_runtime::{Asking, Drawing, Engine, Outside, Setup, Soon, Trying};
use batriq_system::programs::{MemberError, Reply, Status, Trouble};
use batriq_system::trial::{NotTried, Tried};
use batriq_system::usage::{NoUsage, Usage};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub type Answer = Arc<dyn Fn(&Asking) -> Soon<Result<Reply, MemberError>> + Send + Sync>;
#[derive(Default)]
pub struct World {
    /// What is still to be asked, as it was recorded.
    asked: Mutex<Vec<Value>>,
    faults: Mutex<Vec<String>>,
    /// Answers in place of a recording.
    pub answer: Mutex<Option<Answer>>,
    /// The picture everybody draws.
    pub picture: Mutex<Option<Vec<u8>>>,
    /// Whose pictures are used up, and everybody who was asked for one.
    pub dry: Mutex<Vec<Who>>,
    pub painted: Mutex<Vec<Who>>,
    pub pages: Mutex<HashMap<String, Result<String, String>>>,
    pub fetched: Mutex<Vec<String>>,
    pub left: Mutex<HashMap<Who, Usage>>,
    /// Which services outside this computer were asked, and the way they answer.
    pub sent_out: Mutex<Vec<String>>,
    /// The computer has lost the internet.
    pub cut: std::sync::atomic::AtomicBool,
}
impl World {
    pub fn expect(&self, l: &[Value]) {
        *self.asked.lock().unwrap() = l.to_vec();
    }
    pub fn end(&self) -> Vec<String> {
        let mut out = std::mem::take(&mut *self.faults.lock().unwrap());
        out.extend(self.asked.lock().unwrap().drain(..).map(|x| format!("never asked: {} {}", x["m"], x["mark"])));
        out
    }
}
pub fn reply(text: impl Into<String>) -> Result<Reply, MemberError> {
    Ok(Reply { text: text.into(), windows: vec![], spent: Default::default() })
}
impl Outside for World {
    fn ask(&self, a: Asking) -> Soon<Result<Reply, MemberError>> {
        if let Some(f) = &*self.answer.lock().unwrap() {
            return f(&a);
        }
        let mark = &hex(once(&a.prompt).as_bytes())[..24];
        let mut l = self.asked.lock().unwrap();
        // the first question to him is the one that was next
        let Some(at) = l.iter().position(|x| x["m"] == a.who.id()) else {
            self.faults.lock().unwrap().push(format!("asked {} though nobody was next: {:.200}", a.who.id(), a.prompt));
            return Box::pin(async { Err(MemberError::new("nobody was next", Trouble::Other)) });
        };
        let x = l.remove(at);
        if x["mark"] != mark || x["web"] != a.web || x["effort"] != a.effort.as_deref().unwrap_or("") {
            self.faults.lock().unwrap().push(format!("another question to {}: {:.1500}", a.who.id(), a.prompt));
        }
        Box::pin(async move {
            tokio::time::sleep(Duration::from_millis(x["ms"].as_u64().unwrap())).await;
            match x["bad"].as_str() {
                Some(b) => {
                    let kind = match b {
                        "limit" => Trouble::Limit,
                        "login" => Trouble::Login,
                        _ => Trouble::Other,
                    };
                    Err(MemberError::new(format!("توقف {b}"), kind))
                }
                None => reply(x["text"].as_str().unwrap()),
            }
        })
    }
    fn serve(&self, a: Asking) -> Soon<Result<Reply, MemberError>> {
        let s = a.served.clone().unwrap();
        if s.link.here() {
            let q = batriq_system::api::Question { prompt: a.prompt, images: vec![], stop: a.stop, ear: a.ear };
            return Box::pin(async move { batriq_system::api::ask(&s, q).await });
        }
        self.sent_out.lock().unwrap().push(s.link.host());
        self.answer.lock().unwrap().as_ref().unwrap()(&a)
    }
    fn draw(&self, d: Drawing) -> Soon<Result<Vec<u8>, MemberError>> {
        self.painted.lock().unwrap().push(d.who);
        if self.dry.lock().unwrap().contains(&d.who) {
            let e = MemberError::new("انتهت حصة الصور.", Trouble::Paint);
            let again = Some(batriq_core::when::now_ms() + 3_600_000);
            return Box::pin(async move { Err(MemberError { again, ..e }) });
        }
        let p = self.picture.lock().unwrap().clone();
        Box::pin(async { p.ok_or_else(|| MemberError::new("no pictures here", Trouble::Other)) })
    }
    fn finding(&self, mut f: Fact) -> Soon<Fact> {
        let has = |s: &str| f.url.contains(s);
        let state = if has("dead") {
            "dead"
        } else if has("shut") {
            "closed"
        } else if has("open") {
            "open"
        } else {
            "read"
        };
        f.title = format!("صفحة {}", f.url.len());
        f.state = state.into();
        Box::pin(async { f })
    }
    fn cites(&self, _: String, _: Vec<Cite>) -> Soon<Vec<Cite>> {
        Box::pin(async { vec![] })
    }
    fn try_pages(&self, _: Trying) -> Soon<Result<Tried, NotTried>> {
        Box::pin(async { Err(NotTried::Broken("no browser here".into())) })
    }
    fn reckon(&self, _: String, _: Map<String, Value>) -> Soon<Result<String, String>> {
        Box::pin(async { Err("no browser here".into()) })
    }
    fn fit(&self, bytes: Vec<u8>, _: Option<(u32, u32)>) -> Soon<Result<(Vec<u8>, f64), String>> {
        Box::pin(async { Ok((bytes, 1.0)) })
    }
    fn usage(&self, m: Who) -> Soon<Result<Usage, NoUsage>> {
        let u = self.left.lock().unwrap().get(&m).cloned();
        Box::pin(async { u.ok_or(NoUsage::Silent) })
    }
    fn status(&self, _: Who) -> Soon<Status> {
        Box::pin(async { Status::default() })
    }
    fn online(&self) -> bool {
        !self.cut.load(std::sync::atomic::Ordering::SeqCst)
    }
    fn fetch(&self, url: String, _: bool) -> Soon<Result<String, String>> {
        let r = self
            .pages
            .lock()
            .unwrap()
            .get(&url)
            .cloned()
            .unwrap_or_else(|| Err("ما لقينا هذا المستودع. تأكد من الرابط.".into()));
        self.fetched.lock().unwrap().push(url);
        Box::pin(async { r })
    }
}
type Talk = (std::process::ChildStdin, Box<dyn Iterator<Item = String> + Send>);
/// The made-up members of the first version's own tests, as they answer in `scripts/pretend/fake-members.mjs`.
pub struct Members(std::process::Child, Arc<Mutex<Talk>>);
impl Members {
    pub fn open() -> Option<Members> {
        use std::io::BufRead;
        use std::process::{Command, Stdio};
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        if !root.join("scripts/pretend/site-replies.mjs").exists() {
            return None;
        }
        let mut c = Command::new("node");
        c.arg("scripts/pretend/fake-members.mjs").current_dir(root).stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut c = c.spawn().ok()?;
        let lines = std::io::BufReader::new(c.stdout.take()?).lines().map_while(Result::ok);
        let both = (c.stdin.take()?, Box::new(lines) as Box<dyn Iterator<Item = String> + Send>);
        Some(Members(c, Arc::new(Mutex::new(both))))
    }
    /// Answers every question that way, after `wait`. Each question is added to `seen` when it is answered.
    pub fn answer(&self, wait: Duration, seen: Arc<Mutex<Vec<(Who, String)>>>) -> Answer {
        let both = self.1.clone();
        Arc::new(move |a| {
            let (both, seen, who, text, stop) = (both.clone(), seen.clone(), a.who, a.prompt.clone(), a.stop.clone());
            Box::pin(async move {
                tokio::select! {
                    () = stop.cancelled() => return Err(MemberError::new("أوقفته أنت.", Trouble::Stopped)),
                    () = tokio::time::sleep(wait) => {}
                }
                let ask = serde_json::json!({ "who": who.id(), "text": text }).to_string();
                let line = tokio::task::spawn_blocking(move || {
                    use std::io::Write;
                    let mut b = both.lock().unwrap();
                    writeln!(b.0, "{ask}").unwrap();
                    b.1.next().unwrap()
                });
                let v: Value = serde_json::from_str(&line.await.unwrap()).unwrap();
                seen.lock().unwrap().push((who, text));
                reply(v["reply"].as_str().unwrap())
            })
        })
    }
}
impl Drop for Members {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
/// See `once` in the recording.
fn once(p: &str) -> String {
    let (a, b) = ("كلامه حتى الآن:\n", "رسالته الأخيرة");
    match (p.find(a), p.find(b)) {
        (Some(i), Some(j)) if i < j => format!("{}{}", &p[..i], &p[j..]),
        _ => p.into(),
    }
}
/// An empty folder of its own, inside the project.
pub fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.test-data/run")
        .join(format!("{name}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
/// Takes the folder away. The clock of a test runs ahead of the disk, so the database may close a moment later.
pub fn away(dir: &Path) {
    for _ in 0..200 {
        if std::fs::remove_dir_all(dir).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{} is still in use", dir.display());
}
pub async fn engine(dir: &Path, world: Arc<World>, team: &[Who]) -> Engine {
    let s = Setup { clocks: false, ..Setup::new(dir.join("data"), world) };
    let (e, _) = Engine::start(s).unwrap();
    e.act(|r| {
        r.waits.retry = 0;
        for m in Who::MEMBERS {
            let mode = if team.contains(&m) { Mode::Account } else { Mode::Browser };
            r.set_mode(m, mode, false).unwrap();
        }
    });
    e
}
/// Nothing written and nothing there are the same, and what is new each time only has to be there.
fn plain(v: &Value) -> Option<Value> {
    const NEW: [&str; 7] = ["id", "at", "ms", "updated", "job", "like", "part"];
    match v {
        Value::Null | Value::Bool(false) => None,
        Value::String(s) if s.is_empty() => None,
        Value::Number(n) if n.as_f64() == Some(0.0) => None,
        Value::Array(l) if l.is_empty() => None,
        Value::Array(l) => Some(l.iter().map(|x| plain(x).unwrap_or_default()).collect::<Vec<_>>().into()),
        Value::Object(o) => {
            let one = |(k, v): (&String, &Value)| {
                if k == "ms"
                    || (k == "chat" && v.is_string())
                    || (NEW.contains(&k.as_str()) && v.is_string())
                    || (k == "at" && v.is_number())
                {
                    return v.is_string().then(|| (k.clone(), Value::from("…")));
                }
                Some((k.clone(), plain(v)?))
            };
            let m: Map<String, Value> = o.iter().filter_map(one).collect();
            (!m.is_empty()).then(|| m.into())
        }
        v => Some(v.clone()),
    }
}
pub fn same(at: &str, a: &Value, b: &Value, out: &mut Vec<String>) {
    fn walk(at: &str, a: &Value, b: &Value, out: &mut Vec<String>) {
        match (a, b) {
            (Value::Object(x), Value::Object(y)) => {
                for k in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) {
                    walk(&format!("{at}.{k}"), &a[k], &b[k], out);
                }
            }
            (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
                x.iter().zip(y).enumerate().for_each(|(i, (x, y))| walk(&format!("{at}[{i}]"), x, y, out));
            }
            _ if a == b => {}
            _ => out.push(format!("{at}: {a:.400} != {b:.400}")),
        }
    }
    walk(at, &plain(a).unwrap_or_default(), &plain(b).unwrap_or_default(), out);
}
