//! Tries a page the team made, the way its owner will open it, in a hidden browser that is thrown away afterwards.
//! The browser is one already on the computer, with an empty temporary folder. It has no internet and no way to this app:
//! every request is answered here, and only files inside the project folder are let through. No command of the project is run,
//! except the one its owner allowed (`dev`); then the pages come from that address and from nowhere else.
use crate::browser::{Answer, Browser, BrowserError, Page, Throwaway, installed};
use crate::dev::{NoDev, Site, start_dev};
use batriq_core::model::{Fault, Trial};
use batriq_core::project::{clean_parts, has, inside, read_text, resolve, safe_name, safe_picture};
use batriq_core::re;
use batriq_core::text::{Find, short};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use url::Url;

mod easel;
mod lab;
mod pages;
mod shop;
mod walk;
pub use easel::{Easel, Fault as PartFault, Part, View};
pub use lab::item;
pub use pages::{LEFT, PAGES};
pub use shop::SHOP;
pub use walk::{WalkedAll, Walks, args, walk};

pub const MOST_PAGES: usize = 5;
const MOST_PRESS: usize = 24;
const LIST: &str = include_str!("page/list.js");
const AIM: &str = include_str!("page/aim.js");
const AFTER: &str = include_str!("page/after.js");
const LOOK: &str = include_str!("page/look.js");
const MARKS: &str = include_str!("page/marks.js");
const SCROLL: &str = include_str!("page/scroll.js");
const QUIET: &str = include_str!("page/quiet.js");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Desktop,
    Phone,
    Tablet,
}
impl Screen {
    fn id(self) -> &'static str {
        ["desktop", "phone", "tablet"][self as usize]
    }
    fn size(self) -> (i64, i64) {
        [(1366, 854), (390, 844), (768, 1024)][self as usize]
    }
}
fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}
async fn wait(n: u64) {
    tokio::time::sleep(ms(n)).await;
}
/// Why a page cannot be tried by simply opening it, or None.
pub fn cannot_try(root: &Path, page: &str) -> Option<String> {
    let j: Value =
        read_text(root, "package.json", 1 << 20).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let runs = ["dev", "start", "build"].iter().any(|k| j["scripts"][*k].as_str().is_some_and(|s| !s.is_empty()));
    let text = read_text(root, page, 1 << 24).unwrap_or_default();
    if crate::dev::dev_of(root).is_some() {
        return Some(
            "هذا المشروع يعمل بخادم، ولم تسمح بتشغيله بعد. اضغط «اسمح بتشغيله وقت التجربة» في نتيجة المهمة، ثم جرّبوها."
                .into(),
        );
    }
    if runs || re!(r#"<script[^>]+src\s*=\s*["'][^"']+\.(tsx?|jsx)["']"#, "i").is(&text) {
        return Some("هذا المشروع يحتاج تشغيل أوامر، وبطريق لا يشغّل أوامر. جرّبه بنفسك.".into());
    }
    installed().is_empty().then(|| BrowserError::Missing.to_string())
}

pub struct Try<'a> {
    pub root: &'a Path,
    pub pages: &'a [String],
    /// A picture that is still on its way is not a fault.
    pub coming: &'a [String],
    /// What the owner allowed to run, when he did.
    pub dev: Option<&'a str>,
    pub stop: CancellationToken,
    pub limit: Duration,
    /// The other sizes, looks and inputs too, not only opening it and pressing.
    pub lab: bool,
}
/// `faults` are certain (an error, a missing file, a page wider than the phone). `doubts` need a judge (a button that changes nothing).
#[derive(Debug, Clone, Default)]
pub struct Tried {
    pub trial: Trial,
    /// It asked for the internet and did not get it.
    pub offline: bool,
    /// A picture of the first page on each screen, as JPEG.
    pub shots: Vec<(&'static str, Vec<u8>)>,
    /// Where each thing on the page is, so its owner can point at it in the picture.
    pub marks: Value,
}
#[derive(Debug, Clone, PartialEq)]
pub enum NotTried {
    Stopped,
    Broken(String),
}
impl From<BrowserError> for NotTried {
    fn from(e: BrowserError) -> Self {
        NotTried::Broken(e.to_string())
    }
}

/// What has been seen so far. Held for a moment only, never while waiting.
#[derive(Default)]
struct Seen {
    faults: Vec<Fault>,
    doubts: Vec<Fault>,
    /// It asked for something outside the project: a script, or anything else.
    outside: BTreeSet<&'static str>,
    /// Signs that a press did something.
    acted: u32,
    pressing: String,
    /// Said instead of what was pressed.
    when: String,
    /// What goes wrong now is for a judge.
    soft: bool,
    /// He would say yes to what the page asks, and what it said in boxes of its own.
    agree: bool,
    said: Vec<String>,
    /// What the server answers and what the page writes about errors counts too.
    deep: bool,
    /// What the server gave for the page itself, or `pages::AWAY`.
    answer: Option<i64>,
    /// What was asked for and has not come yet, by the browser's number for it.
    asked: BTreeMap<String, String>,
}
fn note(list: &mut Vec<Fault>, page: &str, on: Screen, text: String) {
    let on = on.id().to_string();
    match list.iter_mut().find(|f| f.page == page && f.text == text) {
        Some(f) if !f.on.contains(&on) => f.on.push(on),
        Some(_) => {}
        None => list.push(Fault { page: page.into(), text, on: vec![on], ..Default::default() }),
    }
}
/// The one place every page is opened from.
struct Place {
    root: PathBuf,
    home: String,
    site: Option<(u16, String)>,
}
impl Place {
    /// The project file a request is for, or None when it points anywhere else.
    fn local(&self, url: &str) -> Option<String> {
        let u = Url::parse(url.split(['?', '#']).next()?).ok().filter(|u| u.scheme() == "file")?;
        let at = u.to_file_path().ok()?;
        let rel = at.strip_prefix(&self.root).ok()?.to_string_lossy().replace('\\', "/");
        (!rel.is_empty() && !rel.split('/').any(|p| p == "..")).then_some(rel)
    }
    fn ours(&self, url: &str) -> bool {
        self.site.as_ref().is_some_and(|(port, at)| {
            url.starts_with(&format!("{at}/")) || url.starts_with(&format!("ws://127.0.0.1:{port}/"))
        })
    }
    fn address(&self, page: &str) -> String {
        match &self.site {
            Some((_, at)) => format!("{at}/"),
            None => Url::from_file_path(resolve(&self.root, page)).map_or(String::new(), |u| u.to_string()),
        }
    }
    /// Where the project is on this computer is nobody else's business.
    fn plain(&self, text: &str) -> String {
        match &self.site {
            Some((_, at)) => text.replace(&format!("{at}/"), ""),
            None => text.replace(&self.home, ""),
        }
    }
}
/// One page on one screen, and everything the browser says about it.
struct Watch {
    place: Arc<Place>,
    seen: Arc<Mutex<Seen>>,
    page: Page,
    name: String,
    on: Screen,
    loaded: Arc<Notify>,
    coming: Arc<BTreeSet<String>>,
}
impl Watch {
    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn fault(&self, text: String) {
        note(&mut self.seen().faults, &self.name, self.on, text);
    }
    fn doubt(&self, text: String) {
        note(&mut self.seen().doubts, &self.name, self.on, text);
    }
    fn later(&self, method: &'static str, params: Value) {
        let p = self.page.clone();
        tokio::spawn(async move { p.send(method, params).await });
    }
    fn hear(&self, m: &Value) {
        let (p, what) = (&m["params"], m["method"].as_str().unwrap_or(""));
        match what {
            "Target.targetCreated" => {
                let t = &p["targetInfo"];
                if t["type"] == "page" && t["openerId"] == self.page.target.as_str() {
                    self.seen().acted += 1;
                    let (b, id) = (self.page.browser.clone(), t["targetId"].clone());
                    tokio::spawn(async move { b.send("Target.closeTarget", json!({ "targetId": id })).await });
                }
            }
            "Browser.downloadWillBegin" => self.seen().acted += 1,
            _ => {}
        }
        if m["sessionId"] != *self.page.session {
            return;
        }
        match what {
            "Fetch.requestPaused" => self.request(p),
            "Runtime.exceptionThrown" => self.error(&p["exceptionDetails"]),
            "Log.entryAdded" => {
                let text = p["entry"]["text"].as_str().unwrap_or("");
                if p["entry"]["level"] == "error" && re!("CORS|origin 'null'", "i").is(text) {
                    let file = re!("file:[^']+")
                        .take(text, 0)
                        .and_then(|u| self.place.local(u))
                        .unwrap_or_else(|| "ملف".into());
                    self.fault(format!("{file} لا يعمل عند فتح الصفحة مباشرة من الجهاز. ضع الكود في script عادي بدل module، والبيانات داخل الملف بدل fetch."));
                }
            }
            "Page.javascriptDialogOpening" => {
                let agree = {
                    let mut s = self.seen();
                    s.acted += 1;
                    s.said.extend(p["message"].as_str().map(String::from));
                    s.agree
                };
                self.later("Page.handleJavaScriptDialog", json!({ "accept": agree }));
            }
            "Page.fileChooserOpened" | "Page.windowOpen" => self.seen().acted += 1,
            "Runtime.consoleAPICalled" if p["type"] == "error" => self.wrote(&p["args"]),
            "Network.requestWillBeSent" => {
                let of = |v: &Value| v.as_str().unwrap_or("").to_string();
                self.seen().asked.insert(of(&p["requestId"]), of(&p["request"]["url"]));
            }
            "Network.responseReceived" => self.answered(p),
            "Network.loadingFailed" => self.broke(p),
            "Page.loadEventFired" => self.loaded.notify_one(),
            _ => {}
        }
    }
    /// What the page wrote about an error of its own.
    fn wrote(&self, args: &Value) {
        if !self.seen().deep {
            return;
        }
        let one = |a: &Value| match &a["value"] {
            Value::String(s) => s.clone(),
            Value::Null => a["description"].as_str().unwrap_or("").into(),
            v => v.to_string(),
        };
        let l: Vec<String> = args.as_array().into_iter().flatten().map(one).collect();
        let text = re!(r"%[a-zA-Z]").swap(&l.join(" "), "");
        let line = short(&self.place.plain(text.trim().split('\n').next().unwrap_or("")), 160);
        if !line.is_empty() {
            self.doubt(format!("{}: {line}", pages::CONSOLE));
        }
    }
    /// A server that answers one of its own pages with a mistake. A refusal is not one: a visitor has no account.
    fn answered(&self, p: &Value) {
        let (r, kind) = (&p["response"], p["type"].as_str().unwrap_or(""));
        let (u, n) = (r["url"].as_str().unwrap_or(""), r["status"].as_i64().unwrap_or(0));
        if !self.seen().deep || !self.place.ours(u) {
            return;
        }
        if kind == "Document" && p["frameId"] == self.page.target.as_str() {
            self.seen().answer = Some(n);
            return;
        }
        // a picture that does not show is told by the look of the page
        if n < 400 || matches!(n, 401 | 403) || kind == "Image" || u.ends_with("favicon.ico") {
            return;
        }
        let what = short(&self.place.plain(u.split('?').next().unwrap_or(u)), 100);
        let text = format!("طلب من الموقع نفسه فشل (رمز {n}): {what}");
        // asking for what is not there can be meant, a file of the page that is missing cannot
        if n >= 500 || matches!(kind, "Script" | "Stylesheet" | "Font") { self.fault(text) } else { self.doubt(text) }
    }
    fn broke(&self, p: &Value) {
        let url = self.seen().asked.remove(p["requestId"].as_str().unwrap_or(""));
        let Some(u) = url.filter(|u| self.place.ours(u) && u.starts_with("http")) else { return };
        let meant = p["canceled"] == true || !p["blockedReason"].is_null() || p["errorText"] == "net::ERR_ABORTED";
        if self.seen().deep && !meant && p["type"] != "Document" && p["type"] != "Image" {
            let what = short(&self.place.plain(u.split('?').next().unwrap_or(&u)), 100);
            self.fault(format!("طلب من الموقع نفسه انقطع بلا رد: {what}"));
        }
    }
    /// Refused without blame: the internet, or a place in the project this app never reads.
    fn request(&self, p: &Value) {
        let u = p["request"]["url"].as_str().unwrap_or("");
        let (root, rel) = (&self.place.root, self.place.local(u));
        let kind =
            |r: &str| re!(r"\.(woff2?|ttf|otf|ico|mp3|mp4|webm|ogg|wav|webmanifest|pdf|glb|gltf|wasm)$", "i").is(r);
        let known = rel.as_deref().is_some_and(|r| safe_name(r).is_some() || safe_picture(r).is_some() || kind(r));
        let there = rel.as_deref().is_some_and(|r| known && inside(root, r).is_some() && has(root, r));
        let ok = re!("^(data|blob|about):").is(u) || self.place.ours(u) || there;
        if !ok {
            let away =
                re!("^(https?|wss?):", "i").is(u) || rel.as_deref().is_some_and(|r| !known && root.join(r).exists());
            if away {
                let mut s = self.seen();
                s.acted += 1;
                if p["resourceType"] == "Document" && p["frameId"] == self.page.target.as_str() {
                    s.answer = Some(pages::AWAY);
                }
                s.outside.insert(if p["resourceType"] == "Script" { "script" } else { "other" });
            } else if !rel.as_deref().is_some_and(|r| self.coming.contains(r)) && !u.ends_with("favicon.ico") {
                self.fault(match rel {
                    Some(r) => format!("ملف غير موجود: {}", short(&r, 180)),
                    None => format!("الصفحة تطلب ملفاً خارج المشروع: {}", short(u, 100)),
                });
            }
        }
        let id = &p["requestId"];
        if ok {
            self.later("Fetch.continueRequest", json!({ "requestId": id }));
        } else {
            self.later("Fetch.failRequest", json!({ "requestId": id, "errorReason": "BlockedByClient" }));
        }
    }
    fn error(&self, e: &Value) {
        // A dev server rewrites the code, so its line numbers would mislead: only the file is named.
        let place = match &self.place.site {
            Some((_, at)) => {
                let src = format!("{at}/src/");
                let calls = e["stackTrace"]["callFrames"].as_array().into_iter().flatten().map(|c| &c["url"]);
                let file = [&e["url"]].into_iter().chain(calls).filter_map(Value::as_str).find(|u| u.starts_with(&src));
                file.map(|f| format!(" ({})", f[at.len() + 1..].split('?').next().unwrap_or("")))
            }
            None => e["lineNumber"].as_i64().filter(|n| *n >= 0).map(|n| format!(" (سطر {})", n + 1)),
        };
        let x = &e["exception"];
        let said = [&x["description"], &x["value"], &e["text"]]
            .into_iter()
            .find(|v| !v.is_null())
            .map_or(String::new(), |v| v.as_str().map_or_else(|| v.to_string(), Into::into));
        let text = short(&self.place.plain(said.split('\n').next().unwrap_or("")), 180);
        let mut s = self.seen();
        s.acted += 1;
        let when = if !s.when.is_empty() {
            s.when.clone()
        } else if s.pressing.is_empty() {
            " عند فتح الصفحة".into()
        } else {
            format!(" بعد الضغط على «{}»", s.pressing)
        };
        let unsure = s.soft
            || s.outside.contains("script")
            || (!s.outside.is_empty() && re!("fetch|network|load", "i").is(&text));
        let list = if unsure { &mut s.doubts } else { &mut s.faults };
        note(list, &self.name, self.on, format!("خطأ في الكود{when}: {text}{}", place.unwrap_or_default()));
    }
}
/// Speaks to the page from beside it: the page's own code cannot see or change what runs here.
struct Hand {
    page: Page,
    world: Value,
    loaded: Arc<Notify>,
    first: String,
    site: bool,
}
impl Hand {
    async fn run(&self, expression: &str, limit: Duration) -> Answer {
        self.page.eval(expression, json!({ "contextId": self.world }), limit).await
    }
    async fn enter(&mut self) -> Answer<String> {
        let t = self.page.send("Page.getFrameTree", json!({})).await?;
        let f = &t["frameTree"]["frame"];
        let w =
            self.page.send("Page.createIsolatedWorld", json!({ "frameId": f["id"], "worldName": "batriq" })).await?;
        self.world = w["executionContextId"].clone();
        Ok(f["url"].as_str().unwrap_or("").into())
    }
    /// A project that builds itself in the browser is ready when its text has stopped growing.
    async fn settle(&self, polls: u32) {
        let mut was = -1.0;
        for _ in 0..polls {
            let size =
                "document.body ? document.body.innerHTML.length + (document.body.innerText.trim() ? 1e7 : 0) : 0";
            let n = self.page.eval(size, json!({}), ms(6000)).await.ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
            if n > 1e7 && (n - was).abs() < 40.0 {
                return;
            }
            was = n;
            wait(300).await;
        }
    }
    async fn open(&mut self) -> Answer<()> {
        self.go(50).await
    }
    /// `polls`: how often it is asked whether it stands still.
    async fn go(&mut self, polls: u32) -> Answer<()> {
        let loaded = self.loaded.clone();
        // one left from the page before does not count
        let _ = tokio::time::timeout(ms(0), loaded.notified()).await;
        self.page.send("Page.navigate", json!({ "url": self.first })).await?;
        let _ = tokio::time::timeout(ms(8000), loaded.notified()).await;
        wait(300).await;
        if self.site {
            self.settle(polls).await;
        }
        self.enter().await?;
        Ok(())
    }
}
/// Pressed as a hand would press it.
async fn tap(page: &Page, at: &Value) -> Answer<()> {
    for kind in ["mouseMoved", "mousePressed", "mouseReleased"] {
        let moving = kind == "mouseMoved";
        let button = if moving { "none" } else { "left" };
        let p = json!({ "type": kind, "x": at["x"], "y": at["y"], "button": button, "clickCount": u8::from(!moving) });
        page.send("Input.dispatchMouseEvent", p).await?;
    }
    Ok(())
}
/// A new page as one of the screens, asked for nothing yet. Every request of it is answered by its `Watch`.
async fn dress(p: &Page, on: Screen) -> Answer<()> {
    for d in ["Page.enable", "Runtime.enable", "Log.enable"] {
        p.send(d, json!({})).await?;
    }
    p.send("Fetch.enable", json!({ "patterns": [{ "urlPattern": "*" }] })).await?;
    p.send("Page.setInterceptFileChooserDialog", json!({ "enabled": true })).await?;
    // pressing «copy» in the page must not replace what the owner has copied
    p.send("Page.addScriptToEvaluateOnNewDocument", json!({ "source": QUIET })).await?;
    let (width, height) = on.size();
    let phone = on == Screen::Phone;
    let scale = if phone { 2 } else { 1 };
    let m = json!({ "width": width, "height": height, "deviceScaleFactor": scale, "mobile": phone });
    p.send("Emulation.setDeviceMetricsOverride", m).await?;
    if phone {
        p.send("Emulation.setTouchEmulationEnabled", json!({ "enabled": true })).await?;
    }
    Ok(())
}
struct Work<'a> {
    browser: &'a Browser,
    place: Arc<Place>,
    seen: Arc<Mutex<Seen>>,
    coming: Arc<BTreeSet<String>>,
    until: Instant,
    pressed: u32,
    shots: Vec<(&'static str, Vec<u8>)>,
    marks: serde_json::Map<String, Value>,
    full: bool,
    lab: Vec<batriq_core::model::GateItem>,
    map: pages::Map,
}
impl Work<'_> {
    fn over(&self) -> bool {
        Instant::now() > self.until
    }
    /// True when there was time for all of it.
    async fn page(&mut self, name: &str, on: Screen, main: bool) -> Answer<bool> {
        let v = self.visit(name, on, self.place.address(name), None).await?;
        let pages::Visit { hand, watch: w, ear } = v;
        let page = hand.page.clone();
        let done = self.walk(hand, &w, main).await;
        ear.abort();
        page.close().await;
        w.seen().pressing.clear();
        match done {
            Err(BrowserError::Frozen(_)) => Ok(true),
            d => d,
        }
    }
    async fn walk(&mut self, mut h: Hand, w: &Watch, main: bool) -> Answer<bool> {
        let done = self.steps(&mut h, w, main).await;
        if matches!(done, Err(BrowserError::Frozen(_))) {
            let after = Some(w.seen().pressing.clone())
                .filter(|p| !p.is_empty())
                .map_or(String::new(), |p| format!(" بعد الضغط على «{p}»"));
            w.fault(format!("الصفحة تتجمد{after}."));
        }
        done
    }
    async fn steps(&mut self, h: &mut Hand, w: &Watch, main: bool) -> Answer<bool> {
        let on = w.on;
        let phone = on == Screen::Phone;
        dress(&h.page, on).await?;
        let called = self.place.name(&h.first).unwrap_or_else(|| w.name.clone());
        self.map.saw(called.clone());
        h.open().await?;
        if h.site && (!phone || self.shots.is_empty()) {
            // the first visit makes the server prepare its packages, and that reloads the page
            wait(800).await;
            h.open().await?;
        }
        h.run(SCROLL, ms(12_000)).await?;
        let look = h.run(LOOK, ms(6000)).await?;
        self.judge(&look, h, w);
        if main {
            self.shoot(&look, h, on, on.id()).await?;
        }
        match self.leads(h, &called).await {
            Err(BrowserError::Said(_)) | Ok(_) => {}
            Err(e) => return Err(e),
        }
        let all = self.press(h, w).await?;
        if main && self.full && on == Screen::Desktop {
            self.lab(h, w).await?;
        }
        Ok(all)
    }
    fn judge(&self, look: &Value, h: &Hand, w: &Watch) {
        let word = |k: &str| look[k].as_str().unwrap_or("");
        let root = self.place.root.to_string_lossy().into_owned();
        if !word("crash").is_empty() {
            w.fault(format!(
                "الكود لا يُبنى: {}",
                short(&word("crash").replace(&root.replace('\\', "/"), "").replace(&root, ""), 260)
            ));
        } else if look["blank"] == true {
            w.fault("الصفحة تفتح فارغة.".into());
        }
        let wide = look["wide"].as_i64().unwrap_or(0);
        if w.on != Screen::Desktop && wide > 0 {
            let by =
                if word("by").is_empty() { String::new() } else { format!("، بسبب {}", short(word("by"), 60)) };
            w.fault(format!(
                "الصفحة أعرض من شاشة {} بـ {wide} بكسل{by}.",
                if w.on == Screen::Phone { "الجوال" } else { "التابلت" }
            ));
        }
        for src in look["broken"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let Some(at) = Url::parse(&h.first).ok().and_then(|u| u.join(src).ok()) else { continue };
            let here =
                self.place.local(at.as_str()).is_some_and(|r| !self.coming.contains(&r) && has(&self.place.root, &r));
            if here || self.place.ours(at.as_str()) {
                w.fault(format!("صورة لا تظهر: {}", short(src, 100)));
            }
        }
    }
    /// The whole page, and all of its width when it is wider than the screen. A short right-to-left page comes out shifted if it is taken as a tall one.
    async fn shoot(&mut self, look: &Value, h: &Hand, on: Screen, name: &'static str) -> Answer<()> {
        let (vw, vh) = on.size();
        let c = &h.page.send("Page.getLayoutMetrics", json!({})).await?["cssContentSize"];
        let n = |k: &str| c[k].as_f64().unwrap_or(0.0);
        let wide = look["wide"].as_i64().unwrap_or(0) > 0 && n("width") > vw as f64;
        let (x, w) = if wide { (n("x"), n("width").min(vw as f64 * 3.0)) } else { (0.0, vw as f64) };
        let tall = look["tall"].as_f64().unwrap_or(1.0);
        let mut items = h.run(MARKS, ms(6000)).await.unwrap_or_else(|_| json!([]));
        for m in items.as_array_mut().into_iter().flatten() {
            m[0] = json!(m[0].as_i64().unwrap_or(0) - (x + 0.5).floor() as i64);
        }
        self.marks.insert(name.into(), json!({ "width": w, "items": items }));
        let clip = json!({ "x": x, "y": 0, "width": w, "height": tall.min(vh as f64 * 3.0), "scale": 1 });
        let shot =
            json!({ "format": "jpeg", "quality": 82, "captureBeyondViewport": wide || tall > vh as f64, "clip": clip });
        let r = h.page.send_for("Page.captureScreenshot", shot, ms(15_000)).await?;
        use base64::Engine;
        if let Ok(b) = base64::engine::general_purpose::STANDARD.decode(r["data"].as_str().unwrap_or("")) {
            self.shots.push((name, b));
        }
        Ok(())
    }
    async fn press(&mut self, h: &mut Hand, w: &Watch) -> Answer<bool> {
        let names: Vec<String> = serde_json::from_value(h.run(LIST, ms(6000)).await?).unwrap_or_default();
        let mut fresh = true;
        for (i, name) in names.iter().take(MOST_PRESS).enumerate() {
            if self.over() {
                return Ok(false);
            }
            let aim = AIM.replace("INDEX", &i.to_string());
            let mut at = h.run(&aim, ms(6000)).await?;
            if (at["gone"] == true || at["covered"] == true) && !fresh {
                h.open().await?;
                if h.run(LIST, ms(6000)).await?.as_array().map_or(0, Vec::len) <= i {
                    break;
                }
                at = h.run(&aim, ms(6000)).await?;
            }
            if at["gone"] == true {
                continue;
            }
            let name = short(name, 50);
            if at["covered"] == true {
                w.doubt(format!("زر «{name}» مغطى بشيء آخر، فلا يصل إليه الضغط."));
                continue;
            }
            fresh = false;
            let before = {
                let mut s = w.seen();
                s.pressing.clone_from(&name);
                s.acted
            };
            tap(&h.page, &at).await?;
            wait(160).await;
            self.pressed += 1;
            let now = h.enter().await.unwrap_or_default();
            self.meet(&now, &w.name);
            // it opened another page, or loaded itself again
            let after = if now.split('#').next() == Some(&h.first) { h.run(AFTER, ms(6000)).await.ok() } else { None };
            match after {
                None => {
                    h.open().await?;
                    h.run(LIST, ms(6000)).await?;
                    fresh = true;
                }
                Some(r) => {
                    if r["moved"] != true && w.seen().acted == before && at["here"] != true {
                        w.doubt(format!("زر «{name}» لم يتغير شيء بعد الضغط عليه."));
                    }
                }
            }
            w.seen().pressing.clear();
        }
        Ok(true)
    }
}
fn skipped(why: String) -> Tried {
    Tried { trial: Trial { skipped: Some(why), ..Default::default() }, ..Default::default() }
}
pub async fn try_pages(t: Try<'_>) -> Result<Tried, NotTried> {
    let pages = &t.pages[..t.pages.len().min(MOST_PAGES)];
    let why = match (t.dev, pages.first()) {
        (_, None) => return Ok(skipped("لا توجد صفحة للتجربة.".into())),
        (Some(_), _) => installed().is_empty().then(|| BrowserError::Missing.to_string()),
        (None, Some(p)) => cannot_try(t.root, p),
    };
    if let Some(w) = why {
        return Ok(skipped(w));
    }
    let root = std::path::absolute(t.root).map_err(|e| NotTried::Broken(e.to_string()))?;
    let mut site: Option<Site> = None;
    if let Some(mark) = t.dev {
        match start_dev(&root, mark, &t.stop, Duration::from_secs(40)).await {
            Ok(s) => site = Some(s),
            Err(NoDev::Stopped) => return Err(NotTried::Stopped),
            Err(NoDev::Changed) => {
                let mut x = skipped("تغيّرت ملفات التشغيل بعد السماح.".into());
                (x.trial.dev, x.trial.pages) = (true, 1);
                return Ok(x);
            }
            Err(NoDev::Fell(said)) => {
                let said = short(&said.replace(&*root.to_string_lossy(), ""), 500);
                let mut trial = Trial { dev: true, pages: 1, ..Default::default() };
                if said.is_empty() {
                    trial.skipped = Some("لم يشتغل المشروع.".into());
                } else {
                    let on = vec!["desktop".into(), "phone".into()];
                    trial.faults = vec![Fault {
                        page: "التشغيل".into(),
                        text: format!("المشروع لا يشتغل: {said}"),
                        on,
                        ..Default::default()
                    }];
                }
                return Ok(Tried { trial, ..Default::default() });
            }
        }
    }
    let end = |site: Option<Site>| async move {
        if let Some(s) = site {
            s.stop().await;
        }
    };
    let b = match Throwaway::open(site.as_ref().map(|s| s.port)).await {
        Ok(b) => b,
        Err(e) => {
            end(site).await;
            return Err(e.into());
        }
    };
    let home = Url::from_directory_path(&root).map_or(String::new(), |u| u.to_string());
    let place = Arc::new(Place { root, home, site: site.as_ref().map(|s| (s.port, s.origin.clone())) });
    let seen: Arc<Mutex<Seen>> = Arc::default();
    let mut w = Work {
        browser: &b.browser,
        place,
        seen: seen.clone(),
        coming: Arc::new(t.coming.iter().cloned().collect()),
        until: Instant::now() + t.limit,
        pressed: 0,
        shots: vec![],
        marks: serde_json::Map::new(),
        full: t.lab,
        lab: vec![],
        map: pages::Map::default(),
    };
    let work = async {
        b.browser.send("Browser.setDownloadBehavior", json!({ "behavior": "deny", "eventsEnabled": true })).await?;
        b.browser.send("Target.setDiscoverTargets", json!({ "discover": true })).await?;
        // the lab is part of the computer's turn, so the phone goes before it
        let order = if t.lab { [Screen::Phone, Screen::Desktop] } else { [Screen::Desktop, Screen::Phone] };
        for on in order {
            for (i, p) in pages.iter().enumerate() {
                if w.over() || !w.page(p, on, i == 0).await? {
                    return Ok::<_, BrowserError>(true);
                }
            }
            if on == Screen::Phone {
                w.tour().await?;
            }
        }
        Ok(false)
    };
    let done = tokio::select! {
        r = work => r.map_err(NotTried::from),
        () = t.stop.cancelled() => Err(NotTried::Stopped),
    };
    let mut lab = w.told(pages);
    lab.append(&mut w.lab);
    let opened = w.map.seen();
    let (pressed, shots, marks) = (w.pressed, std::mem::take(&mut w.shots), std::mem::take(&mut w.marks));
    drop(w);
    let dev = site.is_some();
    tokio::join!(b.close(), end(site));
    let unfinished = done?;
    let mut s = std::mem::take(&mut *seen.lock().unwrap_or_else(PoisonError::into_inner));
    s.faults.truncate(12);
    s.doubts.truncate(12);
    let trial = Trial {
        dev,
        faults: s.faults,
        doubts: s.doubts,
        pressed,
        pages: opened,
        unfinished,
        lab,
        ..Default::default()
    };
    Ok(Tried { trial, offline: !s.outside.is_empty(), shots, marks: marks.into() })
}
