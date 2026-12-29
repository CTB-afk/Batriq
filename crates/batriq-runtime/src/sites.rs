//! The members' websites inside the app: each has a browser of its own, with its own folder and nothing of the owner's browser.
//! He signs in himself, in an ordinary window that this app cannot read. After that the same folder is opened out of his sight, and the app writes, sends and reads there.
//! A sign-in, a "not a robot" check or a limit is never worked around: it is reported, and he settles it in the window.
use crate::bridge::{Letter, Step, Why, site};
use crate::{Engine, Event, lock};
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD as STANDARD;
use batriq_core::errors::{Told, UserError, need};
use batriq_core::model::Who;
use batriq_core::when::now_ms;
use batriq_system::browser::{self, Browser, BrowserError, Installed, Page, Window};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use tokio::time::sleep;

const IDLE: i64 = 3 * 60_000;
const SILENT: i64 = 8 * 60_000;
const HALF: Duration = Duration::from_millis(500);
/// What is done inside a page. Made from `extension/src/driver.ts`, so that both ways do the same.
const DRIVER: &str = include_str!("page/site.js");
const LINE: [&str; 7] = [
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-sync",
    "--disable-extensions",
    "--disable-background-mode",
    "--disable-default-apps",
    "--mute-audio",
];
const HIDDEN: [&str; 6] = [
    "--remote-debugging-pipe",
    "--disable-backgrounding-occluded-windows",
    "--disable-renderer-backgrounding",
    "--disable-background-timer-throttling",
    "--window-size=1280,900",
    "about:blank",
];
const NO_BROWSER: &str = "يحتاج Edge أو Chrome أو Brave على جهازك.";

/// Which browser carries the messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Road {
    /// The one he already uses, with the sign-ins it has, through the extension there.
    Mine,
    /// The app's own ones, signed in once here.
    App,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// Since when he has been signed in.
    signed: IndexMap<Who, i64>,
    /// The browser each sign-in was made in.
    used: IndexMap<Who, String>,
    choice: Option<String>,
    road: Option<Road>,
}
struct Open {
    browser: Browser,
    pages: usize,
    used: i64,
}
#[derive(Default)]
struct Own {
    kept: Kept,
    windows: HashMap<Who, Window>,
    checking: HashSet<Who>,
    trouble: HashMap<Who, String>,
    /// The browser he was signed in with before he tried another.
    before: HashMap<Who, String>,
    open: HashMap<Who, Open>,
    carrying: HashSet<String>,
}
pub(crate) struct Desk {
    dir: PathBuf,
    found: Vec<Installed>,
    extra: Vec<String>,
    pace: Duration,
    own: Mutex<Own>,
    /// One browser at a time is opened.
    opening: tokio::sync::Mutex<()>,
}
impl Desk {
    pub fn new(dir: PathBuf, found: Vec<Installed>, extra: Vec<String>, pace: Duration) -> Desk {
        let kept = std::fs::read_to_string(dir.join("state.json")).ok().and_then(|t| serde_json::from_str(&t).ok());
        let own = Own { kept: kept.unwrap_or_default(), ..Default::default() };
        Desk { dir, found, extra, pace, own: Mutex::new(own), opening: Default::default() }
    }
    fn write(&self, o: &Own) {
        let done = std::fs::create_dir_all(&self.dir).and_then(|()| {
            batriq_system::files::save(&self.dir.join("state.json"), json!(o.kept).to_string().as_bytes())
        });
        if let Err(e) = done {
            tracing::error!("the sign-ins are not remembered: {e}");
        }
    }
    fn pick(&self, o: &Own) -> Option<&'static str> {
        self.found.iter().find(|b| o.kept.choice.as_deref() == Some(b.id)).or(self.found.first()).map(|b| b.id)
    }
    /// The browser of this member. A sign-in stays with the one it was made in.
    fn at(&self, o: &Own, m: Who) -> String {
        let made = o.kept.used.get(&m).cloned();
        let old = o.kept.signed.contains_key(&m).then(|| "edge".to_string());
        made.or(old).or_else(|| self.pick(o).map(Into::into)).unwrap_or_default()
    }
    /// The program and the folder. One browser never opens another one's folder.
    fn place(&self, m: Who) -> Told<(PathBuf, PathBuf)> {
        let at = self.at(&lock(&self.own), m);
        let b = self.found.iter().find(|b| b.id == at);
        let b =
            b.ok_or_else(|| UserError::new("المتصفح اللي سجّلت منه ما عاد موجوداً على جهازك. اختر غيره وسجّل من جديد."))?;
        let d = self.dir.join(if at == "edge" { m.id().to_string() } else { format!("{}-{at}", m.id()) });
        std::fs::create_dir_all(&d).map_err(|e| {
            tracing::error!("{}: {e}", d.display());
            UserError::new("ما قدرنا نجهز مجلد المتصفح على جهازك. تأكد من المساحة.")
        })?;
        Ok((b.path.clone(), d))
    }
}
/// One member's website, for the page that shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SiteState {
    pub signed: bool,
    /// Its window is open for him to sign in.
    pub window: bool,
    pub checking: bool,
    pub trouble: String,
    pub browser: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub sites: IndexMap<Who, SiteState>,
    /// The browsers on this computer, and the one the next sign-in uses.
    pub browsers: Vec<Installed>,
    pub pick: Option<&'static str>,
    pub road: Road,
}
/// Why the message did not get through.
enum Halt {
    Why(Why),
    /// Somebody else has it now, or it is not needed any more.
    Dropped,
    Said(String),
}
impl From<BrowserError> for Halt {
    fn from(e: BrowserError) -> Halt {
        match e {
            BrowserError::Gone => Halt::Why(Why::Closed),
            e => {
                tracing::warn!("a website: {e}");
                Halt::Why(Why::Page)
            }
        }
    }
}

impl Engine {
    // ---- what the pages show ----
    fn road_of(o: &Own) -> Road {
        o.kept.road.unwrap_or(if o.kept.signed.is_empty() { Road::Mine } else { Road::App })
    }
    pub(crate) fn carries(&self, m: Who) -> bool {
        let o = lock(&self.0.sites.own);
        o.kept.signed.contains_key(&m) && Self::road_of(&o) == Road::App
    }
    pub fn places(&self) -> Place {
        let (d, o) = (&self.0.sites, lock(&self.0.sites.own));
        let one = |m: Who| SiteState {
            signed: o.kept.signed.contains_key(&m),
            window: o.windows.contains_key(&m),
            checking: o.checking.contains(&m),
            trouble: o.trouble.get(&m).cloned().unwrap_or_default(),
            browser: d.at(&o, m),
        };
        let sites = Who::MEMBERS.into_iter().map(|m| (m, one(m))).collect();
        Place { sites, browsers: d.found.clone(), pick: d.pick(&o), road: Self::road_of(&o) }
    }
    fn change_own<T>(&self, f: impl FnOnce(&mut Own) -> T) -> T {
        let mut o = lock(&self.0.sites.own);
        let out = f(&mut o);
        self.0.sites.write(&o);
        drop(o);
        self.tell(Event::Sites);
        out
    }
    pub fn set_road(&self, r: Road) {
        self.change_own(|o| o.kept.road = Some(r));
    }
    /// The browser for the next sign-in.
    pub fn choose_browser(&self, id: &str) -> Told<()> {
        need(self.0.sites.found.iter().any(|b| b.id == id), "هذا المتصفح غير موجود على جهازك.")?;
        self.change_own(|o| o.kept.choice = Some(id.into()));
        Ok(())
    }
    /// Opens the browser he already uses.
    pub fn open_his_browser(&self) -> Told<()> {
        self.may_leave()?;
        let d = &self.0.sites;
        let pick = d.pick(&lock(&d.own));
        let b = d.found.iter().find(|b| Some(b.id) == pick);
        let none = || UserError::new("ما لقينا متصفحاً على جهازك.");
        browser::open_his(&b.ok_or_else(none)?.path).map_err(|e| {
            tracing::error!("his browser: {e}");
            none()
        })
    }
    fn keep_signed(&self, m: Who, on: bool) {
        self.change_own(|o| {
            if on {
                o.kept.signed.insert(m, now_ms());
            } else {
                o.kept.signed.shift_remove(&m);
            }
        });
    }

    // ---- signing in: his hands, his window ----
    pub async fn sign_in(&self, m: Who) -> Told<()> {
        self.may_leave()?;
        let home = Self::known_site(m)?.home;
        let d = &self.0.sites;
        need(!d.found.is_empty(), NO_BROWSER)?;
        {
            let o = lock(&d.own);
            if o.windows.contains_key(&m) {
                return Ok(());
            }
            need(!o.checking.contains(&m), "نتأكد من تسجيلك الآن. انتظر لحظة.")?;
        }
        self.shut(m).await;
        self.change_own(|o| {
            let (to, was) = (d.pick(o).unwrap_or_default(), d.at(o, m));
            o.before.remove(&m);
            if o.kept.signed.contains_key(&m) && was != to {
                o.before.insert(m, was);
            }
            o.kept.used.insert(m, to.into());
            o.trouble.remove(&m);
        });
        let (program, folder) = d.place(m)?;
        let mut line: Vec<String> = LINE.iter().map(|s| s.to_string()).chain(d.extra.iter().cloned()).collect();
        line.extend([
            format!("--user-data-dir={}", folder.display()),
            format!("--app={home}"),
            "--window-size=1100,820".into(),
        ]);
        let w = Window::open(&program, &line).map_err(|e| {
            tracing::error!("a sign-in window: {e}");
            UserError::new("ما قدرنا نفتح نافذة الموقع. جرّب مرة ثانية.")
        })?;
        lock(&d.own).windows.insert(m, w.clone());
        self.tell(Event::Sites);
        let me = self.clone();
        self.0.run.spawn(async move {
            w.wait().await;
            lock(&me.0.sites.own).windows.remove(&m);
            if !me.0.over.is_cancelled() {
                me.verify(m).await;
            }
        });
        Ok(())
    }
    /// He says he has finished: the window is asked to close, as if he closed it, so that the sign-in is saved.
    pub async fn signed_in(&self, m: Who) -> Told<()> {
        Self::known_site(m)?;
        need(!self.0.sites.found.is_empty(), NO_BROWSER)?;
        let w = lock(&self.0.sites.own).windows.get(&m).cloned();
        let Some(w) = w else {
            self.verify(m).await;
            return Ok(());
        };
        need(w.finish(Duration::from_secs(8)).await, "أغلق نافذة الموقع، ونتأكد بعدها.")
    }
    /// Is he really signed in? Asked of the page itself.
    pub async fn verify(&self, m: Who) {
        if self.may_leave().is_err() {
            return;
        }
        let Some(site) = site(m) else { return };
        let d = &self.0.sites;
        {
            let mut o = lock(&d.own);
            if !o.checking.insert(m) {
                return;
            }
            o.trouble.remove(&m);
        }
        self.tell(Event::Sites);
        // the page saying «sign in» is the only thing that takes a sign-in away
        let (mut ok, mut out, mut trouble) = (false, false, "الموقع تأخر وما قدرنا نتأكد. جرّب مرة ثانية.");
        match self.page_of(m, site.home).await {
            Ok(p) => {
                for i in 0..40 {
                    sleep(HALF).await;
                    let s = p.run("look", json!([m.id()])).await.unwrap_or_default();
                    if s["stop"] == true {
                        if i > 8 {
                            out = s["why"] == "login";
                            trouble = "الموقع يطلب تحققاً منك. افتح نافذته وسوّه بنفسك.";
                            break;
                        }
                    } else if i > 8 && p.offline().await {
                        trouble = "ما فيه إنترنت الآن. تسجيلك محفوظ مثل ما هو.";
                        break;
                    } else if s["ready"] == true && i > 3 {
                        ok = true;
                        break;
                    }
                }
                self.leave(m, &p).await;
            }
            Err(e) => {
                tracing::warn!("{}: {e}", m.id());
                trouble = "ما قدرنا نفتح الموقع للتأكد. تأكد إن نافذته مقفلة، ثم جرّب مرة ثانية.";
            }
        }
        let old = lock(&d.own).before.remove(&m);
        if let Some(old) = old.filter(|_| !ok) {
            // changing the browser never costs him the sign-in he had
            self.shut(m).await;
            self.change_own(|o| {
                o.kept.used.insert(m, old);
                o.trouble.insert(m, "ما اكتمل التسجيل في المتصفح الجديد، فبقى على تسجيله السابق.".into());
            });
        } else if ok {
            self.keep_signed(m, true);
            self.site_back(m);
        } else if out {
            self.keep_signed(m, false);
        } else {
            lock(&d.own).trouble.insert(m, trouble.into());
        }
        lock(&d.own).checking.remove(&m);
        self.tell(Event::Sites);
    }

    // ---- the browser nobody sees ----
    async fn browser_of(&self, m: Who) -> Result<Browser, BrowserError> {
        let d = &self.0.sites;
        let _one = d.opening.lock().await;
        {
            let mut o = lock(&d.own);
            if let Some(b) = o.open.get_mut(&m).filter(|b| !b.browser.gone()) {
                b.used = now_ms();
                return Ok(b.browser.clone());
            }
            o.open.remove(&m);
            if o.windows.contains_key(&m) {
                return Err(BrowserError::Said("its window is open".into()));
            }
        }
        let (program, folder) = d.place(m).map_err(|e| BrowserError::Said(e.text))?;
        let mut line = vec![format!("--user-data-dir={}", folder.display())];
        line.extend(
            LINE.iter()
                .map(|s| s.to_string())
                .chain(d.extra.iter().cloned())
                .chain(HIDDEN.iter().map(|s| s.to_string())),
        );
        let b = browser::open(&program, &line, true)?;
        b.send_to("Browser.getVersion", json!({}), None, Duration::from_secs(20)).await?;
        lock(&d.own).open.insert(m, Open { browser: b.clone(), pages: 0, used: now_ms() });
        Ok(b)
    }
    async fn page_of(&self, m: Who, url: &str) -> Result<SitePage, BrowserError> {
        let page = self.browser_of(m).await?.page(url, Duration::from_secs(20)).await?;
        let _ = page.send("Emulation.setFocusEmulationEnabled", json!({ "enabled": true })).await;
        if let Some(o) = lock(&self.0.sites.own).open.get_mut(&m) {
            o.pages += 1;
        }
        Ok(SitePage(page))
    }
    async fn leave(&self, m: Who, p: &SitePage) {
        p.0.close().await;
        if let Some(o) = lock(&self.0.sites.own).open.get_mut(&m) {
            (o.pages, o.used) = (o.pages.saturating_sub(1), now_ms());
        }
    }
    /// It is given time to save the sign-in.
    async fn shut(&self, m: Who) {
        let b = lock(&self.0.sites.own).open.remove(&m);
        if let Some(b) = b {
            b.browser.close(Duration::from_secs(4)).await;
        }
    }
    /// Every second: lets browsers go that nobody needs, and takes the next messages.
    pub fn sites_tick(&self) {
        let rest: Vec<Who> = {
            let o = lock(&self.0.sites.own);
            o.open
                .iter()
                .filter(|(_, b)| b.browser.gone() || (b.pages == 0 && now_ms() - b.used > IDLE))
                .map(|(m, _)| *m)
                .collect()
        };
        for m in rest {
            let me = self.clone();
            self.0.run.spawn(async move { me.shut(m).await });
        }
        let busy: Vec<Who> = {
            let o = lock(&self.0.sites.own);
            Who::MEMBERS.into_iter().filter(|m| o.windows.contains_key(m) || o.checking.contains(m)).collect()
        };
        for l in self.letters(|m| self.carries(m) && !busy.contains(&m)) {
            if !lock(&self.0.sites.own).carrying.insert(l.id.clone()) {
                continue;
            }
            let me = self.clone();
            self.0.run.spawn(async move {
                me.carry(&l).await;
                lock(&me.0.sites.own).carrying.remove(&l.id);
            });
        }
    }

    // ---- one message, from the box to the reply ----
    async fn carry(&self, l: &Letter) {
        let Some(site) = site(l.member) else { return };
        let to = l.thread.as_deref().filter(|t| site.is_thread(t)).unwrap_or(site.home);
        let r = match self.page_of(l.member, to).await {
            Ok(p) => {
                let r = tokio::select! {
                    () = self.0.over.cancelled() => Err(Halt::Dropped),
                    r = self.go_through(l, &p) => r,
                };
                self.leave(l.member, &p).await;
                r
            }
            Err(e) => Err(e.into()),
        };
        let (why, said) = match r {
            Ok(()) | Err(Halt::Dropped) => return,
            Err(Halt::Why(w)) => (w, String::new()),
            Err(Halt::Said(s)) => (Why::Reply, s),
        };
        if let Why::Login = why {
            self.keep_signed(l.member, false);
        }
        self.reported(&l.id, Step::Stopped, Some((why, said)), None);
    }
    async fn go_through(&self, l: &Letter, p: &SitePage) -> Result<(), Halt> {
        let (m, site) = (l.member, Self::known_site(l.member).map_err(|_| Halt::Dropped)?);
        let say =
            |s: Step, at: Option<&str>| if self.reported(&l.id, s, None, at) { Ok(()) } else { Err(Halt::Dropped) };
        let mut ready = false;
        for i in 0..90 {
            sleep(HALF).await;
            if i % 10 == 0 {
                say(Step::Opening, None)?;
            }
            let s = p.run("look", json!([m.id()])).await.unwrap_or_default();
            if s["stop"] == true && i > 4 {
                return Err(Halt::Why(Why::read(s["why"].as_str().unwrap_or(""))));
            }
            ready = s["ready"] == true && i > 1;
            if ready {
                break;
            }
            if i > 6 && i % 4 == 0 && p.offline().await {
                return Err(Halt::Why(Why::Offline));
            }
        }
        let pictures = pictures(&l.images).await;
        let put = async |text: &str, images: &Value| {
            if p.put(m, text, images).await { Ok(()) } else { Err(Halt::Why(Why::Page)) }
        };
        if !ready {
            return Err(Halt::Why(Why::Page));
        }
        put(&l.text, &pictures).await?;
        let none = json!([]);
        let (mut size, mut moved, mut twice) = (-1, now_ms(), false);
        loop {
            sleep(self.0.sites.pace).await;
            if p.0.browser.gone() {
                return Err(Halt::Why(Why::Closed));
            }
            let at = p.0.eval("location.href", json!({}), Duration::from_secs(10)).await.unwrap_or_default();
            let at = at.as_str().unwrap_or("").split(['?', '#']).next().unwrap_or("");
            say(Step::Writing, Some(at).filter(|a| site.is_thread(a)))?;
            let r = p.run("peek", json!([m.id(), l.draw])).await.unwrap_or_default();
            if r["stop"] == true {
                return Err(Halt::Why(Why::read(r["why"].as_str().unwrap_or(""))));
            }
            if r["done"] == true && !l.draw {
                let said = self.letter_answered(&l.id, r["text"].as_str().unwrap_or("")).await;
                let Some(again) = said.map_err(|e| Halt::Said(e.text))? else { return Ok(()) };
                put(&again, &none).await?;
                (size, moved) = (-1, now_ms());
                continue;
            }
            if r["done"] == true && now_ms() - moved > 15_000 {
                // it failed to draw: asked once more
                if twice {
                    return Err(Halt::Why(Why::NoPicture));
                }
                twice = true;
                put(&l.text, &none).await?;
                (size, moved) = (-1, now_ms());
                continue;
            }
            if r["image"].is_string() || r["address"].is_string() {
                let bytes = p.picture(&r).await.ok_or(Halt::Why(Why::NoPicture))?;
                return self.letter_drawn(&l.id, bytes).await.map_err(|e| Halt::Said(e.text));
            }
            if let Some(n) = r["size"].as_i64().filter(|n| *n != size) {
                (size, moved) = (n, now_ms());
            }
            if now_ms() - moved > SILENT {
                return Err(Halt::Why(Why::Silent));
            }
        }
    }
    pub(crate) async fn close_sites(&self) {
        let (windows, open) = {
            let mut o = lock(&self.0.sites.own);
            (o.windows.values().cloned().collect::<Vec<_>>(), o.open.drain().map(|b| b.1.browser).collect::<Vec<_>>())
        };
        let windows = windows.into_iter().map(|w| async move {
            if !w.finish(Duration::from_secs(3)).await {
                w.kill();
            }
        });
        let open = open.into_iter().map(|b| async move { b.close(Duration::from_secs(4)).await });
        futures_util::future::join(futures_util::future::join_all(windows), futures_util::future::join_all(open)).await;
    }
}
/// The pictures of a message as a page takes them.
pub(crate) async fn pictures(l: &[PathBuf]) -> Value {
    let l = l.to_vec();
    let read = move || -> Vec<Value> {
        let one = |p: &PathBuf| {
            let bytes = std::fs::read(p).inspect_err(|e| tracing::warn!("{}: {e}", p.display())).ok()?;
            let name = p.file_name()?.to_string_lossy().to_string();
            let ext = p.extension()?.to_string_lossy().to_lowercase();
            let kind = if ext == "jpg" { "jpeg".into() } else { ext };
            Some(json!({ "name": name, "type": format!("image/{kind}"), "data": STANDARD.encode(bytes) }))
        };
        l.iter().filter_map(one).collect()
    };
    tokio::task::spawn_blocking(read).await.unwrap_or_default().into()
}
struct SitePage(Page);
impl SitePage {
    /// One of the driver's functions, inside the page.
    async fn run(&self, f: &str, args: Value) -> Result<Value, BrowserError> {
        self.0
            .eval(&format!("({DRIVER}).{f}(...{args})"), json!({ "userGesture": true }), Duration::from_secs(150))
            .await
    }
    /// The browser shows its own error page: the website was never reached.
    async fn offline(&self) -> bool {
        let asked = r#"location.protocol === "chrome-error:" || document.URL.startsWith("chrome-error:")"#;
        self.0.eval(asked, json!({}), Duration::from_secs(10)).await.is_ok_and(|v| v == true)
    }
    async fn key(&self, key: &str, code: &str, number: u32, more: Value) {
        for kind in ["keyDown", "keyUp"] {
            let mut p = json!({ "type": kind, "key": key, "code": code, "windowsVirtualKeyCode": number });
            if let (Some(p), Some(m)) = (p.as_object_mut(), more.as_object()) {
                p.extend(
                    m.iter()
                        .filter(|(k, _)| kind == "keyDown" || *k == "modifiers")
                        .map(|(k, v)| (k.clone(), v.clone())),
                );
            }
            let _ = self.0.send("Input.dispatchKeyEvent", p).await;
        }
    }
    async fn left(&self, m: Who) -> bool {
        self.run("left", json!([m.id()])).await.is_ok_and(|v| v.as_i64().unwrap_or(0) > 0)
    }
    /// Writes and sends. The box is ours alone here, so what an earlier try left in it is cleared.
    async fn put(&self, m: Who, text: &str, images: &Value) -> bool {
        if self.left(m).await {
            self.key("a", "KeyA", 65, json!({ "modifiers": 2 })).await;
            self.key("Backspace", "Backspace", 8, json!({})).await;
            sleep(Duration::from_millis(300)).await;
        }
        let w = self.run("write", json!([m.id(), text, images])).await.unwrap_or_default();
        if w["sent"] == true {
            return true;
        }
        if w["error"] == "send" {
            self.key("Enter", "Enter", 13, json!({ "text": "\r" })).await;
            for _ in 0..20 {
                sleep(Duration::from_millis(300)).await;
                if !self.left(m).await {
                    return true;
                }
            }
        }
        tracing::warn!("{}: could not write: {}", m.id(), w["error"]);
        false
    }
    async fn picture(&self, r: &Value) -> Option<Vec<u8>> {
        let data = match r["image"].as_str() {
            Some(d) => d.to_string(),
            None => self.elsewhere(r["address"].as_str()?).await?,
        };
        let png = self.run("png", json!([data])).await.ok()?;
        STANDARD.decode(png.as_str()?).ok()
    }
    /// A picture on another address, which the page itself may not read: the browser already has it.
    async fn elsewhere(&self, url: &str) -> Option<String> {
        const LONG: Duration = Duration::from_secs(30);
        self.0.send_for("Page.enable", json!({}), LONG).await.ok()?; // without it the browser refuses the next question
        let tree = self.0.send_for("Page.getResourceTree", json!({}), LONG).await.ok()?;
        let frame = &tree["frameTree"]["frame"]["id"];
        let as_png = |b: &str| format!("data:image/png;base64,{b}");
        let had = self.0.send_for("Page.getResourceContent", json!({ "frameId": frame, "url": url }), LONG).await;
        if let Ok(r) = &had
            && r["base64Encoded"] == true
            && let Some(c) = r["content"].as_str().filter(|c| !c.is_empty())
        {
            return Some(as_png(c));
        }
        let ask =
            json!({ "frameId": frame, "url": url, "options": { "disableCache": false, "includeCredentials": true } });
        let r = self.0.send_for("Network.loadNetworkResource", ask, LONG).await.ok()?;
        let handle = Some(&r["resource"]).filter(|r| r["success"] == true)?["stream"].clone();
        let mut bytes = vec![];
        loop {
            let x = self.0.send_for("IO.read", json!({ "handle": handle, "size": 1 << 20 }), LONG).await.ok()?;
            let part = x["data"].as_str().unwrap_or("");
            bytes.extend(if x["base64Encoded"] == true {
                STANDARD.decode(part).ok()?
            } else {
                part.as_bytes().to_vec()
            });
            if x["eof"] == true || bytes.len() > 60_000_000 {
                break;
            }
        }
        let _ = self.0.send("IO.close", json!({ "handle": handle })).await;
        Some(as_png(&STANDARD.encode(bytes)))
    }
}
