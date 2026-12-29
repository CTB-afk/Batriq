//! A browser already on this computer, spoken to through a private pipe: no port is opened for anything else to use.
use crate::win::{self, Hidden};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::{oneshot, watch};

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Installed {
    pub id: &'static str,
    pub name: &'static str,
    #[serde(skip)]
    pub path: PathBuf,
}
/// The browsers on this computer that the app can open.
pub fn installed() -> Vec<Installed> {
    const KNOWN: [(&str, &str, &str); 3] = [
        ("edge", "Edge", "Microsoft/Edge/Application/msedge.exe"),
        ("chrome", "Chrome", "Google/Chrome/Application/chrome.exe"),
        ("brave", "Brave", "BraveSoftware/Brave-Browser/Application/brave.exe"),
    ];
    let roots: Vec<PathBuf> = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    let find =
        |(id, name, at)| roots.iter().map(|r| r.join(at)).find(|p| p.exists()).map(|path| Installed { id, name, path });
    KNOWN.into_iter().filter_map(find).collect()
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BrowserError {
    #[error("لا يوجد متصفح Edge أو Chrome على هذا الجهاز للتجربة.")]
    Missing,
    #[error("أُغلق متصفح التجربة قبل أن ينتهي.")]
    Gone,
    /// It is there and does not answer: the page has it held.
    #[error("لم يرد المتصفح: {0}")]
    Frozen(String),
    #[error("{0}")]
    Said(String),
}
pub type Answer<T = Value> = Result<T, BrowserError>;

/// Nothing is ever waited for while one of these is held.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
struct Inner {
    /// None once the browser has gone.
    calls: Mutex<Option<HashMap<u64, oneshot::Sender<Answer>>>>,
    next: AtomicU64,
    say: mpsc::Sender<Vec<u8>>,
    hear: Mutex<Vec<UnboundedSender<Arc<Value>>>>,
    process: win::Process,
    gone: watch::Sender<bool>,
}
impl Drop for Inner {
    fn drop(&mut self) {
        self.process.kill();
    }
}
#[derive(Clone)]
pub struct Browser(Arc<Inner>);
impl Browser {
    pub fn over(Hidden { read, mut write, process }: Hidden) -> Browser {
        let (say, orders) = mpsc::channel::<Vec<u8>>();
        let inner = Arc::new(Inner {
            calls: Mutex::new(Some(HashMap::new())),
            next: AtomicU64::new(1),
            say,
            hear: Mutex::default(),
            process,
            gone: watch::channel(false).0,
        });
        // the pipes wait for the browser, so each has a thread that may wait
        std::thread::spawn(move || orders.into_iter().try_for_each(|o| write.write_all(&o)));
        let me = Arc::downgrade(&inner);
        std::thread::spawn(move || {
            let (mut read, mut part) = (BufReader::with_capacity(1 << 16, read), vec![]);
            while matches!(read.read_until(0, &mut part), Ok(n) if n > 0) {
                let Some(inner) = me.upgrade() else { return };
                if part.pop() == Some(0)
                    && let Ok(v) = serde_json::from_slice(&part)
                {
                    inner.take(v);
                }
                part.clear();
            }
            if let Some(inner) = me.upgrade() {
                lock(&inner.calls).take();
                lock(&inner.hear).clear();
                inner.gone.send_replace(true);
            }
        });
        Browser(inner)
    }
    pub async fn send_to(&self, method: &str, params: Value, session: Option<&str>, limit: Duration) -> Answer {
        let id = self.0.next.fetch_add(1, Ordering::Relaxed);
        let (tell, answer) = oneshot::channel();
        lock(&self.0.calls).as_mut().ok_or(BrowserError::Gone)?.insert(id, tell);
        let mut order = json!({ "id": id, "method": method, "params": params });
        if let Some(s) = session {
            order["sessionId"] = s.into();
        }
        self.0.say.send(format!("{order}\0").into_bytes()).map_err(|_| BrowserError::Gone)?;
        match tokio::time::timeout(limit, answer).await {
            Ok(a) => a.unwrap_or(Err(BrowserError::Gone)),
            Err(_) => {
                if let Some(c) = lock(&self.0.calls).as_mut() {
                    c.remove(&id);
                }
                Err(BrowserError::Frozen(method.into()))
            }
        }
    }
    pub async fn send(&self, method: &str, params: Value) -> Answer {
        self.send_to(method, params, None, SOON).await
    }
    /// Everything the browser says by itself, from now on.
    pub fn events(&self) -> UnboundedReceiver<Arc<Value>> {
        let (tell, hear) = unbounded_channel();
        lock(&self.0.hear).push(tell);
        hear
    }
    pub fn gone(&self) -> bool {
        *self.0.gone.borrow()
    }
    pub fn id(&self) -> u32 {
        self.0.process.id
    }
    /// A page of its own, and the way to speak to it.
    pub async fn page(&self, url: &str, limit: Duration) -> Answer<Page> {
        self.attach(json!({ "url": url }), limit).await
    }
    /// An empty page in a context of its own: nothing that another context kept is in it.
    pub async fn page_in(&self, context: &str, limit: Duration) -> Answer<Page> {
        self.attach(json!({ "url": "about:blank", "browserContextId": context }), limit).await
    }
    async fn attach(&self, what: Value, limit: Duration) -> Answer<Page> {
        let made = self.send_to("Target.createTarget", what, None, limit).await?;
        let target = made["targetId"].as_str().unwrap_or("").to_string();
        let s =
            self.send_to("Target.attachToTarget", json!({ "targetId": target, "flatten": true }), None, limit).await?;
        Ok(Page { browser: self.clone(), target, session: s["sessionId"].as_str().unwrap_or("").into() })
    }
    /// Asked to close first, so it can put its folder in order. `patience`: how long it may take for that.
    pub async fn close(&self, patience: Duration) {
        let mut gone = self.0.gone.subscribe();
        let _ = self.send_to("Browser.close", json!({}), None, Duration::from_millis(1500)).await;
        if tokio::time::timeout(patience, gone.wait_for(|g| *g)).await.is_err() {
            self.0.process.kill();
            let _ = tokio::time::timeout(Duration::from_secs(4), gone.wait_for(|g| *g)).await;
        }
        let me = self.clone();
        let _ = tokio::task::spawn_blocking(move || me.0.process.wait(Some(3000))).await;
    }
}
impl Inner {
    fn take(&self, mut v: Value) {
        let Some(id) = v["id"].as_u64() else {
            let v = Arc::new(v);
            return lock(&self.hear).retain(|h| h.send(v.clone()).is_ok());
        };
        let Some(call) = lock(&self.calls).as_mut().and_then(|c| c.remove(&id)) else { return };
        let answer = match v["error"]["message"].as_str() {
            Some(e) => Err(BrowserError::Said(e.into())),
            None => Ok(v["result"].take()),
        };
        // whoever asked may have stopped waiting
        let _ = call.send(answer);
    }
}
pub const SOON: Duration = Duration::from_secs(6);

#[derive(Clone)]
pub struct Page {
    pub browser: Browser,
    pub target: String,
    pub session: Arc<str>,
}
impl Page {
    pub async fn send_for(&self, method: &str, params: Value, limit: Duration) -> Answer {
        self.browser.send_to(method, params, Some(&self.session), limit).await
    }
    pub async fn send(&self, method: &str, params: Value) -> Answer {
        self.send_for(method, params, SOON).await
    }
    /// What the expression gives. `more`: where and how it is run.
    pub async fn eval(&self, expression: &str, more: Value, limit: Duration) -> Answer {
        let mut p = json!({ "expression": expression, "returnByValue": true, "awaitPromise": true });
        if let (Some(p), Value::Object(m)) = (p.as_object_mut(), more) {
            p.extend(m);
        }
        let mut r = self.send_for("Runtime.evaluate", p, limit).await?;
        let e = &r["exceptionDetails"];
        if e.is_object() {
            let said = e["exception"]["description"].as_str().or(e["text"].as_str()).unwrap_or("تعذر الفحص");
            return Err(BrowserError::Said(said.into()));
        }
        Ok(r["result"]["value"].take())
    }
    pub async fn close(&self) {
        let _ = self
            .browser
            .send_to("Target.closeTarget", json!({ "targetId": self.target }), None, Duration::from_secs(2))
            .await;
    }
}

/// The program at the other end of a pipe that somebody opened.
pub fn pipe_client(pipe: &impl std::os::windows::io::AsRawHandle) -> Option<PathBuf> {
    win::pipe_client(pipe.as_raw_handle())
}
/// An ordinary window of a browser, which this app can neither read nor steer: only its owner's hands work in it.
#[derive(Clone)]
pub struct Window {
    id: u32,
    gone: watch::Receiver<bool>,
    job: Arc<win::Job>,
}
impl Window {
    pub fn open(program: &Path, args: &[String]) -> std::io::Result<Window> {
        if crate::programs::stays_in(&format!("window {}", args.join(" "))) {
            return Err(std::io::Error::other("nothing is opened in a trial"));
        }
        let (mut child, job) = win::window(program, args)?;
        let (tell, gone) = watch::channel(false);
        let id = child.id();
        std::thread::spawn(move || {
            let _ = child.wait();
            tell.send_replace(true);
        });
        Ok(Window { id, gone, job: Arc::new(job) })
    }
    pub fn gone(&self) -> bool {
        *self.gone.borrow()
    }
    pub async fn wait(&self) {
        // an error means that its thread is gone, and so is the window
        let _ = self.gone.clone().wait_for(|g| *g).await;
    }
    /// Asked to close, as if he closed it. Says whether it did in time.
    pub async fn finish(&self, limit: Duration) -> bool {
        win::ask_to_close(self.id);
        tokio::time::timeout(limit, self.wait()).await.is_ok()
    }
    pub fn kill(&self) {
        self.job.kill();
    }
}
/// The browser he already uses, opened the way he opens it: no folder and no switches of ours.
pub fn open_his(program: &Path) -> std::io::Result<()> {
    if crate::programs::stays_in("his browser") {
        return Ok(());
    }
    std::process::Command::new(program).spawn().map(drop)
}

/// An empty browser that is thrown away afterwards. It has no internet: everything but `port` on this computer leads nowhere.
fn line(profile: &Path, port: Option<u16>) -> Vec<String> {
    let mut l: Vec<String> = [
        "--headless=new",
        "--remote-debugging-pipe",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-sync",
        "--disable-extensions",
        "--disable-background-networking",
        "--disable-component-update",
        "--disable-default-apps",
        "--deny-permission-prompts",
        "--mute-audio",
        "--disable-gpu",
        "--hide-scrollbars",
        "--proxy-server=http://127.0.0.1:9",
        "--enable-unsafe-swiftshader",
        "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
    ]
    .map(String::from)
    .to_vec();
    l.push(format!("--user-data-dir={}", profile.display()));
    l.push(format!("--proxy-bypass-list=<-loopback>{}", port.map_or(String::new(), |p| format!(";127.0.0.1:{p}"))));
    l.push("about:blank".into());
    l
}
pub fn open(program: &Path, args: &[String], quiet: bool) -> Answer<Browser> {
    // one without the internet is the kind that pages are tried in
    let cut = args.iter().any(|a| a.starts_with("--proxy-server=http://127.0.0.1:9"));
    if !cut && crate::programs::stays_in("a hidden browser on the internet") {
        return Err(BrowserError::Said("nothing is opened in a trial".into()));
    }
    win::hidden(&program.to_string_lossy(), args, quiet)
        .map(Browser::over)
        .map_err(|e| BrowserError::Said(e.to_string()))
}
/// One that really answers. When the first does not, another one is tried once, before anything was done in it.
pub async fn ready(folder: &Path, port: Option<u16>) -> Answer<Browser> {
    let all = installed();
    let first = all.first().ok_or(BrowserError::Missing)?;
    let b = open(&first.path, &line(&folder.join("first"), port), true)?;
    let Err(e) = b.send("Browser.getVersion", json!({})).await else { return Ok(b) };
    tracing::warn!("{} did not start: {e}", first.name);
    b.close(Duration::from_millis(500)).await;
    let second = all.get(1).unwrap_or(first);
    let b = open(&second.path, &line(&folder.join("second"), port), all.len() > 1)?;
    b.send("Browser.getVersion", json!({})).await?;
    Ok(b)
}
/// A folder that is gone with the browser, and the browser in it.
pub struct Throwaway {
    pub browser: Browser,
    folder: crate::run::Scratch,
}
impl Throwaway {
    pub async fn open(port: Option<u16>) -> Answer<Throwaway> {
        let folder = crate::run::Scratch::new("try").map_err(|e| BrowserError::Said(e.to_string()))?;
        Ok(Throwaway { browser: ready(folder.path(), port).await?, folder })
    }
    pub async fn close(self) {
        self.browser.close(Duration::from_secs(2)).await;
        drop(self.folder);
    }
}
