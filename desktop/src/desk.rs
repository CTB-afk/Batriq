//! Between the window and the engine: what is asked of it, what changed in it, and when the window is drawn again.
use crate::frame::{self, Frame, Screen, box_key};
use crate::known::{self, Settings};
use crate::pages::{Ctx, Made, Over, Ui, said, steer, strs};
use crate::prefs::Prefs;
use crate::rows::Kept;
use crate::typing::{Assist, Assisting};
use crate::{keys, news};
use batriq_core::Read;
use batriq_core::model::Who;
use batriq_core::scene::{Known, current};
use batriq_core::words::{Lang, now};
use batriq_engine::{Mode, NewRoom, NewTask, StartAt};
use batriq_runtime::{Engine, Event};
use batriq_system::shell;
use batriq_system::web::Web;
use batriq_ui::{App, Beside, Choice, Data, Hand, Look, Nav, Side, Theme};
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, VecModel, Weak};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::runtime::Handle;
use tokio::sync::broadcast::error::RecvError;

/// How long he has to be away for the project to say what happened meanwhile.
const ABSENT: i64 = 15 * 60_000;
/// The last time he moved or pressed anything.
const HERE: &str = "here";
/// What is kept of a task that is not sent yet.
const AHEAD: [&str; 9] = ["pace", "accept", "due", "repeat", "after", "after-room", "frame", "mode", "limit"];
/// The biggest picture that is taken.
pub const LARGEST: u64 = 25_000_000;

pub struct Inner {
    engine: Engine,
    run: Handle,
    app: Weak<App>,
    pub code: crate::privacy::Lock,
    pub prefs: Prefs,
    kept: Kept,
    ui: Mutex<Ui>,
    made: Made,
    pub setup: Mutex<Settings>,
    pub web: Option<Web>,
    arabic: AtomicBool,
    dark: AtomicBool,
    pub focused: AtomicBool,
    /// He looks at the second window.
    near: AtomicBool,
    /// The first page is chosen: before that, where he is now is not where he was.
    placed: AtomicBool,
    /// When he last moved the mouse or pressed a key.
    active: AtomicI64,
    /// Something is written that is not kept on the disk yet.
    unkept: AtomicBool,
    /// A request is on its way: the same press twice is one request.
    sending: AtomicBool,
    draw: Sender<bool>,
    assist: Assisting,
    seen: Mutex<Seen>,
    pub window: AtomicI64,
    pub voice: crate::voice::Voice,
    pub mouth: crate::talks::Mouth,
    pub studio: crate::studio::Atelier,
    pub net: crate::net::Loom,
}
/// What was seen last, to know what is new.
#[derive(Default)]
struct Seen {
    told: String,
    passed: HashSet<String>,
    passes_of: String,
    found: HashSet<String>,
    /// How every project stood.
    rooms: HashMap<String, &'static str>,
}
#[derive(Clone)]
pub struct Desk(Arc<Inner>);
/// When the app began, and how many milliseconds its window took to come.
pub static BEGUN: LazyLock<Instant> = LazyLock::new(Instant::now);
pub static OPENED: AtomicU64 = AtomicU64::new(0);
/// Where his own keys are kept.
pub const KEYS: &str = "keys";
thread_local! {
    /// The plan in a window of its own, once he asked for it.
    pub static BESIDE: RefCell<Option<Beside>> = const { RefCell::new(None) };
    /// The icon and menu beside the clock, kept in sync when the language changes.
    pub static TRAY: RefCell<Option<batriq_ui::Tray>> = const { RefCell::new(None) };
    static SCREEN: RefCell<Option<Screen>> = const { RefCell::new(None) };
}
/// Where he was, and whether the plan had its own window.
const LAST: &str = "last";
const APART: &str = "apart";
const APART_ROOM: &str = "apart-room";
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
/// What a press came to: something to tell him, or why it did not work.
pub type Done = Result<Option<String>, String>;

impl std::ops::Deref for Desk {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}
impl Desk {
    pub fn new(
        app: &App,
        engine: Engine,
        run: Handle,
        prefs: Prefs,
        code: crate::privacy::Lock,
        web: Option<Web>,
    ) -> Desk {
        let kept = Kept::default();
        if let Value::Object(l) = prefs.get("drafts") {
            l.iter().for_each(|(k, v)| kept.typed(k, v.as_str().unwrap_or_default()));
        }
        let arabic = prefs.is_arabic();
        crate::md::ENGLISH.store(!arabic, Relaxed);
        let (draw, asked) = channel();
        let left = prefs.get(HERE).as_i64().filter(|t| now() - t > ABSENT);
        let ui = Ui { path: vec!["start".into()], area: "all".into(), locked: code.on(), since: left, ..Ui::default() };
        let desk = Desk(Arc::new(Inner {
            engine,
            run,
            app: app.as_weak(),
            prefs,
            kept,
            ui: Mutex::new(ui),
            code,
            made: Made::default(),
            setup: Mutex::default(),
            web,
            arabic: arabic.into(),
            dark: false.into(),
            focused: true.into(),
            near: false.into(),
            placed: false.into(),
            active: now().into(),
            unkept: false.into(),
            sending: false.into(),
            draw,
            assist: Assisting::default(),
            seen: Mutex::default(),
            window: 0.into(),
            voice: crate::voice::Voice::default(),
            mouth: crate::talks::Mouth::default(),
            studio: Default::default(),
            net: Default::default(),
        }));
        let screen = Screen::new(app, &desk.kept);
        SCREEN.with(|s| *s.borrow_mut() = Some(screen));
        crate::pictures::when_arrived(|| Desk::on_screen(|s| s.arrived()));
        app.global::<Data>().set_idea(desk.kept.text(crate::pages::home::IDEA).into());
        app.global::<Data>().set_hears(batriq_system::ear::listener().is_some());
        desk.speak(app);
        desk.wear(app);
        let me = desk.clone();
        let painter = std::thread::Builder::new().name("painter".into()).spawn(move || me.painter(&asked));
        if let Err(e) = painter {
            tracing::error!("nothing can be drawn: {e}");
        }
        desk.follow();
        desk
    }
    pub fn engine(&self) -> &Engine {
        &self.0.engine
    }
    pub fn run(&self) -> &Handle {
        &self.0.run
    }
    pub fn kept(&self) -> &Kept {
        &self.0.kept
    }
    pub fn ui(&self) -> MutexGuard<'_, Ui> {
        lock(&self.0.ui)
    }
    pub fn assisting(&self) -> MutexGuard<'_, Assist> {
        lock(&self.0.assist)
    }
    pub fn lang(&self) -> Lang {
        if self.arabic.load(Relaxed) { Lang::Ar } else { Lang::En }
    }
    pub fn t(&self, en: &str, ar: &str) -> String {
        self.lang().t(en, ar).into()
    }

    // ---- on the window's own thread ----
    fn on_screen(f: impl FnOnce(&mut Screen)) {
        SCREEN.with(|s| {
            // a picture may arrive in the middle of drawing: the next frame has it
            if let Ok(mut s) = s.try_borrow_mut()
                && let Some(s) = s.as_mut()
            {
                f(s);
            }
        });
    }
    /// Does something with the window, from anywhere.
    pub fn with_app(&self, f: impl FnOnce(&App) + Send + 'static) {
        let _ = self.app.upgrade_in_event_loop(move |a| f(&a));
    }
    pub fn say(&self, text: impl Into<String>, bad: bool) {
        let text = text.into();
        if bad {
            self.keep_news(vec![json!({ "at": now(), "kind": "bad", "text": text })]);
        }
        self.with_app(move |a| {
            let d = a.global::<Data>();
            d.set_toast(text.as_str().into());
            d.set_toast_bad(bad);
            let w = a.as_weak();
            let long = Duration::from_millis(if bad { 12_000 } else { 5_000 });
            slint::Timer::single_shot(long, move || {
                if let Some(d) = w.upgrade().as_ref().map(|a| a.global::<Data>())
                    && d.get_toast() == text
                {
                    d.set_toast("".into());
                }
            });
        });
    }
    /// The language of the whole app.
    pub fn speak(&self, app: &App) {
        let ar = self.arabic.load(Relaxed);
        app.global::<Theme>().set_rtl(ar);
        BESIDE.with_borrow(|b| {
            if let Some(b) = b {
                b.global::<Theme>().set_rtl(ar);
            }
        });
        self.sync_tray();
        if let Err(e) = slint::select_bundled_translation(if ar { "ar" } else { "" }) {
            tracing::error!("the language did not change: {e}");
        }
    }
    /// Updates the system tray context menu labels to match the active language.
    pub fn sync_tray(&self) {
        TRAY.with_borrow(|t| {
            if let Some(t) = t {
                t.set_open_name(self.t("Open Batriq", "افتح بطريق").into());
                t.set_stop_name(self.t("Stop everything", "أوقف الكل").into());
                t.set_quit_name(self.t("Quit", "اقفل التطبيق").into());
            }
        });
    }
    pub fn set_language(&self, arabic: bool) {
        self.prefs.set("language", json!(if arabic { "ar" } else { "en" }));
        self.arabic.store(arabic, Relaxed);
        crate::md::ENGLISH.store(!arabic, Relaxed);
        let me = self.clone();
        self.with_app(move |a| {
            me.speak(a);
            me.paint();
        });
    }
    /// Its colours, and how much moves.
    pub fn wear(&self, app: &App) {
        self.dress(&app.global::<Theme>());
        let (nav, his) = (app.global::<Nav>(), self.prefs.get(KEYS));
        let key = |id: &str| -> slint::SharedString {
            keys::by_id(id).map_or(String::new(), |w| keys::key_of(&his, w)).into()
        };
        nav.set_key_new(key("new"));
        nav.set_key_search(key("search"));
        nav.set_key_stop(key("stop"));
        nav.set_key_settings(key("settings"));
        nav.set_panel_near(self.prefs.on("panel-near", false));
        nav.set_network(self.prefs.on("network", true));
        BESIDE.with_borrow(|b| {
            if let Some(b) = b {
                self.dress(&b.global::<Theme>());
            }
        });
    }
    /// The look of one window.
    pub fn dress(&self, t: &Theme) {
        t.set_look(match self.prefs.text("look").as_str() {
            "light" => Look::Light,
            "dark" => Look::Dark,
            _ => Look::System,
        });
        let motion = self.prefs.text("motion");
        t.set_calm(motion == "none");
        t.set_still(["none", "soft"].contains(&motion.as_str()) || self.engine.see(|r| r.saving));
        t.set_scale(match self.prefs.text("size").as_str() {
            "small" => 0.92,
            "large" => 1.12,
            "largest" => 1.25,
            _ => 1.0,
        });
        t.set_dense(self.prefs.on("dense", false));
        t.set_faces(self.prefs.on("faces", true));
        t.set_hue(self.prefs.text("hue").as_str().into());
        t.set_font(crate::pages::home::font(&self.prefs.text("font")).into());
        t.set_rtl(self.arabic.load(Relaxed));
    }
    pub fn saw_dark(&self, dark: bool) {
        if self.dark.swap(dark, Relaxed) != dark {
            self.paint();
        }
    }
    pub fn choices(&self, l: Vec<Choice>) {
        self.with_app(move |a| a.global::<Data>().set_choices(ModelRc::from(Rc::new(VecModel::from(l)))));
    }

    // ---- drawing ----
    /// Draws the window again. Many of these in a moment are one.
    pub fn paint(&self) {
        let _ = self.draw.send(true);
    }
    fn painter(&self, asked: &Receiver<bool>) {
        while let Ok(soon) = asked.recv() {
            if !soon {
                // work that goes on tells of itself often
                std::thread::sleep(Duration::from_millis(40));
            }
            while asked.try_recv().is_ok() {}
            let me = self.clone();
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| me.frame()));
            match made {
                Ok(f) => self.with_app(move |a| Desk::on_screen(|s| s.show(a, &me, f))),
                Err(_) => tracing::error!("a page could not be made"),
            }
        }
    }
    /// What the pages read, at this moment.
    pub fn ctx<T>(&self, f: impl FnOnce(&Ctx) -> T) -> T {
        let ui = self.ui().clone();
        let set = lock(&self.setup).clone();
        let k = known::take(&self.engine, self.lang(), &ui.room, &set);
        f(&Ctx {
            e: &self.engine,
            k: &k,
            l: k.lang,
            ui: &ui,
            prefs: &self.prefs,
            code: &self.code,
            made: &self.made,
            dark: self.dark.load(Relaxed),
            names: Default::default(),
            stage: if ui.path.first().is_some_and(|p| p == "studio") { self.stage() } else { Default::default() },
            net: if ui.path.first().is_some_and(|p| p == "net") { self.net_stage() } else { Default::default() },
        })
    }
    fn frame(&self) -> Frame {
        self.ctx(|c| {
            let pass = self.pass(c.k);
            self.watch(c.k);
            self.watch_all(c);
            let mut f = frame::build(c, &self.kept, pass);
            if let Some(n) = &mut f.net {
                self.feed_net(std::mem::take(&mut n.fed));
            }
            f
        })
    }
    /// Work that went to another member since the last look.
    fn pass(&self, k: &Known) -> Option<(i32, i32)> {
        let l = frame::passed(k);
        let mut s = lock(&self.seen);
        let first = s.passes_of != k.room.s("id");
        s.passes_of = k.room.s("id").into();
        let new = l.iter().find(|x| !s.passed.contains(&x.0)).map(|x| (x.1, x.2));
        s.passed.extend(l.into_iter().map(|x| x.0));
        new.filter(|_| !first)
    }
    /// Tells him when something ends or needs him while he looks elsewhere, and takes a picture that came to the downloads.
    fn watch(&self, k: &Known) {
        let r = &k.room;
        let Some(t) = current(r) else { return };
        let status = t.s("status");
        let what = if ["done", "attention", "paused", "approve"].contains(&status) && !(r.b("auto") && !r.b("over")) {
            status
        } else if k.asking(Some(t)) {
            "ask"
        } else if !k.waits_for().is_empty() {
            "site"
        } else {
            ""
        };
        let (id, told) = (r.s("id"), format!("{}|{}|{what}", r.s("id"), t.s("id")));
        let (new, found) = {
            let mut s = lock(&self.seen);
            let old = std::mem::replace(&mut s.told, told.clone());
            let found: Vec<(String, String)> = r
                .l("waiting")
                .iter()
                .filter(|q| q.b("found") && !s.found.contains(q.s("found")))
                .map(|q| (q.s("id").into(), q.s("found").into()))
                .collect();
            s.found.extend(found.iter().map(|f| f.1.clone()));
            (!old.is_empty() && old != told && old.starts_with(&format!("{id}|")), found)
        };
        for (turn, file) in found {
            let Some(f) = self.engine.see(|r| r.file_of(id, &file)) else { continue };
            let (me, id) = (self.clone(), id.to_string());
            self.run.spawn(async move {
                let r = match tokio::fs::read(f).await {
                    Ok(b) => me.give_picture(&id, &turn, b).await,
                    Err(e) => Err(e.to_string()),
                };
                if let Err(e) = r {
                    tracing::warn!("a picture from the downloads was not taken: {e}");
                    me.say(
                        me.t(
                            "The picture could not be prepared. Choose it from “Other ways”.",
                            "تعذر تجهيز الصورة. اخترها من «طرق ثانية».",
                        ),
                        true,
                    );
                }
                me.paint();
            });
        }
        if !new || what.is_empty() || self.here() || !self.prefs.on("notify", true) {
            return;
        }
        let words = match what {
            "done" => self.t("The project is done.", "اكتمل المشروع."),
            "attention" => {
                self.t("They finished, and something needs a look from you.", "انتهوا، وفيه شيء يحتاج نظرك.")
            }
            "paused" => said(self.lang(), t.s("why")),
            "approve" if t.at("meet").is_object() => {
                self.t("The answers are ready for you to compare.", "الإجابات جاهزة تقارن بينها.")
            }
            "approve" => self.t("The plan waits for your approval.", "الخطة تنتظر موافقتك."),
            "ask" => self.t("They have a question for you before they begin.", "عندهم سؤال لك قبل ما يبدؤون."),
            _ => self.t("A task waits for you on a website.", "فيه مهمة بانتظارك في الموقع."),
        };
        self.knock(r.s("title"), &words);
    }
    /// He looks at one of the windows.
    fn here(&self) -> bool {
        self.focused.load(Relaxed) || self.near.load(Relaxed)
    }
    /// A notice of Windows, while he looks elsewhere.
    fn knock(&self, title: &str, words: &str) {
        shell::flash(self.window.load(Relaxed) as isize);
        let me = self.clone();
        // while it is locked Windows shows no name of his
        let locked = self.ui().locked;
        let title = if locked { "Batriq" } else { title };
        let hidden = self.t("Something needs a look from you.", "فيه شيء يحتاج نظرك.");
        if let Err(e) = shell::notify(title, if locked { &hidden } else { words }, move || me.front()) {
            tracing::info!("Windows did not show the notice: {e}");
        }
    }
    /// What ended or needs him in any project goes to the notices. The open one tells Windows itself, in more words.
    fn watch_all(&self, c: &Ctx) {
        let rooms = c.k.home.l("rooms");
        let new = {
            let mut s = lock(&self.seen);
            let old = std::mem::replace(&mut s.rooms, news::marks(rooms));
            news::since(&old, rooms)
        };
        if new.is_empty() {
            return;
        }
        let of = |id: &str| rooms.iter().find(|r| r.s("id") == id).map_or(String::new(), |r| c.named(r).0);
        let away = !self.here();
        if away && self.prefs.on("notify", true) {
            for (id, _) in new.iter().filter(|n| n.0 != c.ui.room) {
                let words = rooms.iter().find(|r| r.s("id") == id).map_or("", |r| crate::pages::standing(c.l, r).0);
                self.knock(&of(id), words);
            }
        }
        // what happens before his eyes is not new to him
        let seen = |id: &str| !away && id == c.ui.room && c.ui.path.first().is_some_and(|p| p == "room");
        let l = new.iter().filter(|n| !seen(&n.0));
        self.keep_news(l.map(|(id, k)| json!({ "at": now(), "room": id, "kind": k, "title": of(id) })).collect());
    }
    pub fn keep_news(&self, more: Vec<Value>) {
        if !more.is_empty() {
            self.prefs.set(news::NEWS, news::with(&self.prefs.get(news::NEWS), more));
        }
    }
    /// Brings the window before him.
    pub fn front(&self) {
        let me = self.clone();
        self.with_app(move |a| {
            use slint::winit_030::WinitWindowAccessor;
            let _ = a.show();
            if me.ui().apart {
                let _ = me.show_beside();
            }
            a.window().set_minimized(false);
            a.window().with_winit_window(|w| w.focus_window());
        });
    }

    // ---- what happens in the engine ----
    fn follow(&self) {
        let (me, mut events) = (self.clone(), self.engine.events());
        self.run.spawn(async move {
            loop {
                match events.recv().await {
                    Ok(Event::Room(id) | Event::Live(id)) => {
                        if me.ui().room == id {
                            let _ = me.draw.send(false);
                        }
                    }
                    Ok(Event::Home) => {
                        let desk = me.clone();
                        me.with_app(move |a| desk.wear(a));
                        let _ = me.draw.send(false);
                    }
                    Ok(_) | Err(RecvError::Lagged(_)) => drop(me.draw.send(false)),
                    Err(RecvError::Closed) => return,
                }
            }
        });
        let me = self.clone();
        self.run.spawn(async move {
            me.engine.refresh_status().await;
            me.use_what_is_ready();
            Who::MEMBERS.into_iter().for_each(|m| me.engine.refresh_usage(m));
            me.paint();
        });
        let me = self.clone();
        self.run.spawn(async move {
            let mut t = tokio::time::interval(Duration::from_secs(1));
            t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            let (mut late, mut n) = (false, 0_u32);
            loop {
                t.tick().await;
                n = n.wrapping_add(1);
                me.lock_when_idle();
                me.with_app(|_| Desk::on_screen(|s| s.tick()));
                me.keep_drafts();
                let now_late = me.engine.unsaved();
                // some words tell how long ago or how long still, and sooner while somebody is at work here
                let every = if me.at_work() { 5 } else { 30 };
                if now_late != late || n.is_multiple_of(every) {
                    let _ = me.draw.send(false);
                }
                late = now_late;
            }
        });
    }
    /// Somebody works in the open project now.
    fn at_work(&self) -> bool {
        let id = self.ui().room.clone();
        self.engine.see(|r| r.get(&id).is_some_and(|r| r.turn.is_some() || !r.side.is_empty()))
    }
    /// The first time only: a member whose program is here and signed in works through it, unless he chose the website himself.
    pub fn use_what_is_ready(&self) {
        let chosen = self.prefs.get("site");
        let ready = self.engine.status();
        self.engine.act(|r| {
            if r.set.welcomed || !r.list().is_empty() {
                return;
            }
            for m in Who::MEMBERS {
                let his = strs(chosen.as_array().map_or(&[][..], |l| l)).contains(&m.id());
                if !his && !r.set.account(m) && ready.get(&m).is_some_and(|s| s.ready) {
                    let _ = r.set_mode(m, Mode::Account, false);
                }
            }
        });
    }
    /// Nobody touched it for as long as he said.
    fn lock_when_idle(&self) {
        let idle = i64::from(self.code.idle()) * 60_000;
        if idle > 0 && !self.ui().locked && now() - self.active.load(Relaxed) > idle {
            self.lock_now();
        }
    }
    /// The window shows nothing of his until the code is written. What they do goes on.
    pub fn lock_now(&self) {
        if !self.code.on() {
            return;
        }
        self.still();
        {
            let mut ui = self.ui();
            (ui.locked, ui.over, ui.lock_says) = (true, None, String::new());
        }
        self.kept.clean(&["lock-code"]);
        // the search and its names are not left over it
        self.with_app(|a| a.global::<batriq_ui::Nav>().set_palette(false));
        self.paint();
    }
    /// Where he is, to begin from it the next time.
    fn keep_last(&self) {
        let v = {
            let ui = self.ui();
            if ui.locked || !self.placed.load(Relaxed) {
                return;
            }
            json!({ "path": ui.path.join("/"), "room": ui.room, "tab": ui.tab, "settings": ui.settings })
        };
        self.prefs.set(LAST, v);
    }
    /// The page he chose to begin with.
    pub fn first_page(&self) {
        let how = self.prefs.text(crate::pages::home::BEGIN);
        let last = self.prefs.get(LAST);
        self.placed.store(true, Relaxed);
        if how == "projects" {
            return self.goto("projects");
        }
        if how != "last" || !last.is_object() {
            return;
        }
        let (path, room) = (last.s("path").to_string(), last.s("room").to_string());
        let there = !room.is_empty() && self.engine.see(|r| r.get(&room).is_some());
        if there {
            self.open_room(&room);
            self.ui().tab = last.n("tab") as usize;
        }
        self.ui().settings = last.n("settings") as usize;
        let of_room = ["room", "rights", "meet", "map", "code", "studio", "net", "ship"]
            .contains(&path.split('/').next().unwrap_or(""));
        self.goto(if path.is_empty() || of_room && !there { "start" } else { &path });
    }

    // ---- the plan in its own window ----
    /// Opens it, or closes it when it is open.
    pub fn apart(&self, on: bool) {
        self.ui().apart = on;
        self.prefs.set(APART, json!(on));
        let me = self.clone();
        self.with_app(move |a| {
            if on {
                if let Err(e) = me.show_beside() {
                    tracing::error!("the second window did not open: {e}");
                    me.ui().apart = false;
                    return me.say(me.t("The window could not be opened.", "تعذر فتح النافذة."), true);
                }
                // it is not shown twice
                a.global::<Nav>().set_panel(false);
            } else {
                me.hide_beside();
                a.global::<Nav>().set_panel(true);
            }
            me.paint();
        });
    }
    /// The second window stays with this project, or follows the open one again.
    pub fn stay_with(&self, room: Option<String>) {
        self.prefs.set(APART_ROOM, json!(room));
        let mut ui = self.ui();
        ui.apart_tab = if room.as_ref() == Some(&ui.room) { ui.tab } else { 0 };
        ui.apart_room = room;
    }
    /// A press in the second window. When it stays with another project, whatever is done to that project is done where he can see it: it opens in the first window, and then the press goes on.
    fn act_beside(&self, id: &str) {
        let parts: Vec<&str> = id.split(crate::rows::CUT).collect();
        crate::actions::note_press(parts[0]);
        let other = {
            let ui = self.ui();
            ui.apart_room.clone().filter(|r| *r != ui.room && !ui.locked)
        };
        match (parts[0], other) {
            ("apart-stay", _) => {
                let to = {
                    let ui = self.ui();
                    if ui.apart_room.is_some() { None } else { Some(ui.room.clone()).filter(|r| !r.is_empty()) }
                };
                self.stay_with(to);
                self.paint();
            }
            ("tab-apart", Some(_)) => {
                self.ui().apart_tab = parts.get(1).and_then(|n| n.parse().ok()).unwrap_or(0);
                self.paint();
            }
            (what, Some(room)) if !["fold", "key", "web"].contains(&what) => {
                let tab = self.ui().apart_tab;
                self.open_room(&room);
                self.ui().tab = tab;
                self.act(id);
            }
            _ => self.act(id),
        }
    }
    pub fn hide_beside(&self) {
        BESIDE.with_borrow(|b| {
            let Some(b) = b else { return };
            let (p, s) = (b.window().position(), b.window().size());
            if !b.window().is_minimized() && !b.window().is_maximized() && s.width > 0 {
                self.prefs.set("apart-place", json!({ "x": p.x, "y": p.y, "w": s.width, "h": s.height }));
            }
            let _ = b.hide();
        });
        self.near.store(false, Relaxed);
    }
    fn show_beside(&self) -> Result<(), slint::PlatformError> {
        if BESIDE.with_borrow(Option::is_none) {
            let b = Beside::new()?;
            crate::hands(&b.global::<Side>(), &b.global::<Hand>(), self);
            let me = self.clone();
            b.global::<Hand>().on_act(move |id| me.act_beside(&id));
            crate::ways(&b.global::<Nav>(), self);
            Desk::on_screen(|s| s.beside(&b));
            self.dress(&b.global::<Theme>());
            use slint::winit_030::WinitWindowAccessor;
            let nav = b.global::<Nav>();
            let me = self.clone();
            nav.on_close(move || me.apart(false));
            let w = b.as_weak();
            nav.on_minimize(move || {
                if let Some(b) = w.upgrade() {
                    b.window().set_minimized(true);
                }
            });
            let w = b.as_weak();
            nav.on_zoom(move || {
                if let Some(b) = w.upgrade() {
                    let on = !b.window().is_maximized();
                    b.window().set_maximized(on);
                    b.global::<Nav>().set_full(on);
                }
            });
            let me = self.clone();
            b.window().on_close_requested(move || {
                me.apart(false);
                slint::CloseRequestResponse::KeepWindowShown
            });
            let me = self.clone();
            b.window().on_winit_window_event(move |_, e| {
                use slint::winit_030::winit::event::WindowEvent;
                match e {
                    WindowEvent::Focused(on) => {
                        me.near.store(*on, Relaxed);
                        if *on {
                            me.moved();
                        }
                    }
                    WindowEvent::CursorMoved { .. } | WindowEvent::MouseInput { .. } => me.moved(),
                    _ => {}
                }
                slint::winit_030::EventResult::Propagate
            });
            BESIDE.set(Some(b));
        }
        BESIDE.with_borrow(|b| {
            let Some(b) = b else { return Ok(()) };
            b.show()?;
            let p = self.prefs.get("apart-place");
            if p.n("w") >= 300.0 && p.n("h") >= 300.0 {
                b.window().set_size(slint::PhysicalSize::new(p.n("w") as u32, p.n("h") as u32));
                b.window().set_position(slint::PhysicalPosition::new(p.n("x") as i32, p.n("y") as i32));
            }
            b.window().set_minimized(false);
            let w = b.as_weak();
            slint::Timer::single_shot(Duration::from_millis(150), move || {
                use slint::winit_030::WinitWindowAccessor;
                if let Some(b) = w.upgrade() {
                    b.window().with_winit_window(crate::reach);
                }
            });
            Ok(())
        })
    }
    /// As he left it the last time.
    pub fn apart_again(&self) {
        let with = self.prefs.text(APART_ROOM);
        self.ui().apart_room = Some(with).filter(|id| self.engine.see(|r| r.get(id).is_some()));
        if self.prefs.on(APART, false) {
            self.apart(true);
        }
    }
    fn keep_drafts(&self) {
        self.keep_last();
        if self.unkept.swap(false, Relaxed) {
            let l: HashMap<String, String> = self
                .kept
                .drafts()
                .into_iter()
                .filter(|(k, v)| {
                    (k.starts_with("box-") || k.starts_with("aide-") || k == crate::pages::home::IDEA) && !v.is_empty()
                })
                .collect();
            self.prefs.set("drafts", json!(l));
        }
    }
    /// He writes in a box of a page, or in the one at the bottom.
    pub fn typed(&self, key: &str, text: &str) {
        self.kept.typed(key, text);
        self.unkept.store(true, Relaxed);
        let finds = [
            crate::pages::home::SEARCH,
            crate::pages::home::FIND,
            crate::pages::skills::FIND,
            crate::pages::talk::FIND,
            crate::pages::recall::FIND,
            crate::pages::models::FIND,
        ];
        if finds.contains(&key)
            || key.starts_with("own-")
            || self.ui().path.get(1).is_some_and(|p| ["new", "edit"].contains(&p.as_str()))
        {
            self.paint();
        }
    }
    /// He moved or pressed something. After a long while, the open project tells what happened.
    pub fn moved(&self) {
        let t = now();
        let before = self.active.swap(t, Relaxed);
        if t - before < 5000 {
            return;
        }
        if t - before > ABSENT {
            self.ui().came_back(before);
            self.paint();
        }
        self.prefs.set(HERE, json!(t));
        let room = self.ui().room.clone();
        if room.is_empty() {
            return;
        }
        if t - before > ABSENT {
            self.ui().back = Some((room.clone(), before));
            self.paint();
        }
        self.prefs.set(&format!("seen-{room}"), json!(t));
    }

    // ---- going somewhere ----
    pub fn goto(&self, path: &str) {
        {
            let mut ui = self.ui();
            if path == "settings" && ui.path.first().is_some_and(|p| p != "settings") {
                ui.before = ui.path.join("/");
            }
            ui.path = path.split('/').map(String::from).collect();
            ui.since_read |= path == "since";
            if path == "news" {
                ui.news_from = self.prefs.get(news::READ).as_i64().unwrap_or(0);
            }
            ui.over = None;
            ui.lock_says.clear();
        }
        self.kept.forget(leaves);
        self.leave_choices();
        if path == "news" {
            self.prefs.set(news::READ, json!(now()));
        }
        if path == "memory" {
            // what is searched there is the files as they are now
            self.engine.act(batriq_engine::Rooms::reindex_all);
        }
        if path == "code" {
            crate::code::enter(self);
        }
        if path == "studio" {
            self.enter_studio();
        }
        if path == "net" {
            self.enter_net();
        }
        self.paint();
    }
    /// The name of a project, as he gave it.
    pub fn name_of(&self, room: &str) -> String {
        self.engine.see(|r| r.get(room).map(|x| x.title.clone())).unwrap_or_default()
    }
    /// Out of the settings, to where he was.
    pub fn back(&self) {
        let to = self.ui().before.clone();
        self.goto(if to.is_empty() { "start" } else { &to });
    }
    /// The plan and what is beside it, when he asks for it from somewhere else.
    pub fn show_plan(&self) {
        self.with_app(|a| a.invoke_show_plan());
    }
    pub fn open_room(&self, id: &str) {
        let seen = self.prefs.get(&format!("seen-{id}")).as_i64();
        {
            let mut ui = self.ui();
            if ui.room != id {
                let team = self.engine.see(|r| r.get(id).map(|x| x.team.iter().map(|m| m.id().to_string()).collect()));
                (ui.room, ui.to, ui.tab) = (id.into(), team.unwrap_or_default(), 0);
                (ui.image, ui.edit, ui.paste_to, ui.back) = (None, None, None, None);
                (ui.reply, ui.at_message) = (None, None);
                ui.picks.clear();
                if let Some(t) = seen.filter(|t| now() - t > ABSENT) {
                    ui.back = Some((id.into(), t));
                }
            }
        }
        self.prefs.set(&format!("seen-{id}"), json!(now()));
        self.engine.act(|r| {
            r.touch(id);
            r.reindex(id);
        });
        self.goto("room");
    }
    /// Puts words in the box he writes in.
    pub fn write_box(&self, text: Option<String>) {
        let id = self.ui().room.clone();
        let fresh = self.ui().path.first().is_none_or(|p| p == "start");
        let key = if fresh { crate::pages::home::IDEA.into() } else { box_key(&id) };
        if let Some(t) = &text {
            self.typed(&key, t);
        }
        if !fresh && self.ui().path.first().is_some_and(|p| p != "room") {
            self.goto("room");
        }
        let now = self.kept.text(&key);
        self.with_app(move |a| {
            // after the page he is taken to is there
            let w = a.as_weak();
            slint::Timer::single_shot(Duration::from_millis(60), move || {
                if let Some(a) = w.upgrade() {
                    let end = now.len() as i32;
                    a.invoke_put(now.as_str().into(), end, end);
                }
            });
        });
    }

    // ---- sending ----
    fn start_at(&self, key: &str) -> Result<Option<StartAt>, String> {
        match self.kept.text(key).as_str() {
            "1" => {
                let at = crate::pages::home::hour_of(&self.kept.text(&format!("{key}-at")));
                at.map(|t| Some(StartAt::At(t)))
                    .ok_or_else(|| self.t("Write the hour like this: 02:00", "اكتب الساعة هكذا: 02:00"))
            }
            "2" => Ok(Some(StartAt::Renewal)),
            _ => Ok(None),
        }
    }
    /// What he said about it before he sent it: its conditions, its day, how often, and what comes before it.
    fn ahead(&self, key: &str) -> NewTask {
        let text = |x: &str| self.kept.text(&format!("{key}-{x}"));
        let n = |x: &str| text(x).parse::<usize>().unwrap_or(0);
        let (room, task) = (text("after-room"), text("after"));
        NewTask {
            accept: text("accept").lines().map(String::from).collect(),
            due: crate::pages::board::due_at(n("due")),
            repeat: crate::pages::board::EVERY.get(n("repeat")).copied().unwrap_or("").into(),
            after: (!task.is_empty()).then_some((room, task)),
            mode: text("mode"),
            pace: crate::pages::usage::pace_of(&self.kept, key),
            limit: crate::pages::away::LIMITS.get(n("limit")).copied().unwrap_or(0),
            ..NewTask::default()
        }
    }
    /// He sent what he wrote.
    pub async fn send(&self, text: String, ask: bool, fresh: bool) -> Done {
        if self.sending.swap(true, Relaxed) {
            return Ok(None);
        }
        let done = if fresh { self.begin(text).await } else { self.request(&text, ask) };
        self.sending.store(false, Relaxed);
        done
    }
    fn request(&self, text: &str, ask: bool) -> Done {
        let (id, image, reply, to) = {
            let ui = self.ui();
            (ui.room.clone(), ui.image.clone(), ui.reply.clone(), ui.to.clone())
        };
        let kept = self.kept.clone();
        let steered = (!ask)
            .then(|| self.engine.see(|r| r.get(&id).map(|x| json!(x))))
            .flatten()
            .and_then(|v| steer::goes(&kept, &self.ui(), &v))
            .filter(|x| x.2 != steer::Way::After);
        let done = if let Some((task, to, way, _)) = steered {
            let cut = way == steer::Way::Cut;
            let done = self.engine.act(|r| r.steer(&id, &task, text, Who::read(&to), cut)).map(|_| ());
            if done.is_ok() {
                steer::sent(&kept, &to);
            }
            done
        } else if ask {
            let to: Vec<Who> = to.iter().filter_map(|m| Who::read(m)).collect();
            self.engine.act(|r| r.send_about(&id, text, &to, image, reply, ""))
        } else {
            let start = self.start_at("task-when")?;
            let preview = self.prefs.on("previewFirst", true);
            self.engine.act(|r| {
                r.add_task(&id, NewTask { text: text.into(), image, reply, preview, start, ..self.ahead("task") })
            })
        };
        self.told(done)?;
        if !ask {
            self.kept.clean(&AHEAD.map(|x| format!("task-{x}")).each_ref().map(String::as_str));
        }
        self.drop_reply();
        self.ui().image = None;
        self.kept.clean(&[&box_key(&id), "task-when", "task-when-at"]);
        self.unkept.store(true, Relaxed);
        self.with_app(|a| {
            let d = a.global::<Data>();
            d.set_draft("".into());
            d.set_opened(false);
            // he looks for what he has just said, wherever he was reading
            a.invoke_talk_end();
        });
        Ok(None)
    }
    /// He answers no message now, and “only ask” asks all of them again.
    pub fn drop_reply(&self) {
        let mut ui = self.ui();
        if ui.reply.take().is_some() {
            let id = ui.room.clone();
            let team = self.engine.see(|r| r.get(&id).map(|x| x.team.iter().map(|m| m.id().to_string()).collect()));
            ui.to = team.unwrap_or_default();
        }
    }
    async fn begin(&self, text: String) -> Done {
        self.begin_with(text, None).await
    }
    /// `drive`: it is handed over whole, as he chose there.
    pub(crate) async fn begin_with(&self, text: String, drive: Option<batriq_core::drive::Orders>) -> Done {
        let idea = text.trim().to_string();
        if idea.is_empty() {
            return Err(self.t("Write the idea first, even one line.", "اكتب الفكرة أولاً، ولو بسطر واحد."));
        }
        let start = self.start_at("start-when")?;
        let x = self.ui().start.clone();
        if x.folder.is_none() && drive.is_none() && self.kept.text("start-mode") == "review" {
            return Err(self.t(
                "Choose the folder of the project they are to review first.",
                "اختر أول مجلد المشروع اللي تبيهم يراجعونه.",
            ));
        }
        let team: Vec<Who> = self.ctx(crate::pages::home::starters).iter().filter_map(|m| Who::read(m)).collect();
        let picture = match &x.file {
            Some(f) => Some(tokio::fs::read(f).await.map_err(|e| e.to_string())?),
            None => None,
        };
        let title: String = if x.folder.is_some() { String::new() } else { batriq_core::text::named(&idea, 40) };
        let folder = x.folder.as_ref().map(|f| f.display().to_string());
        let id = self.told(self.engine.act(|r| r.create(NewRoom { title, team, folder, again: false })))?;
        let more = || -> Result<(), String> {
            for (m, model) in &x.models {
                if let Some(m) = Who::read(m).filter(|_| !model.is_empty()) {
                    self.told(self.engine.act(|r| r.set_model(m, Some(model), Some(&id))))?;
                }
            }
            let image = match &picture {
                Some(b) => Some(self.told(self.engine.see(|r| r.attach(&id, b)))?),
                None => None,
            };
            let on = |k, unless| self.prefs.on(k, unless);
            let task = if drive.is_some() {
                NewTask { text: idea, image, drive, start, ..NewTask::default() }
            } else {
                NewTask {
                    text: idea,
                    image,
                    preview: on("previewFirst", true),
                    solo: on("away", false),
                    start,
                    contest: on("contest", false),
                    ..self.ahead("start")
                }
            };
            self.told(self.engine.act(|r| r.add_task(&id, task)))
        }();
        if more.is_ok() {
            self.ui().start = Default::default();
            self.prefs.set("contest", json!(false));
            self.kept.clean(&[crate::pages::home::IDEA, "start-when", "start-when-at", "path"]);
            self.kept.clean(&AHEAD.map(|x| format!("start-{x}")).each_ref().map(String::as_str));
            self.unkept.store(true, Relaxed);
            self.with_app(|a| {
                let d = a.global::<Data>();
                d.set_idea("".into());
                d.set_trouble("".into());
            });
        }
        self.open_room(&id);
        more.map(|()| None)
    }
    /// The engine's own words for what went wrong, in his language.
    pub fn told<T>(&self, r: Result<T, batriq_core::errors::UserError>) -> Result<T, String> {
        r.map_err(|e| said(self.lang(), &e.text))
    }
    /// Runs something he asked for, tells him how it ended, and draws the window again.
    pub fn perform(&self, f: impl Future<Output = Done> + Send + 'static) {
        let me = self.clone();
        self.run.spawn(async move {
            match f.await {
                Ok(Some(t)) => me.say(t, false),
                Ok(None) => {}
                Err(t) => me.say(t, true),
            }
            me.paint();
        });
    }
    pub fn ask_first(&self, title: String, text: String, yes: String, tone: &'static str, then: String) {
        self.ui().over = Some(Over::Sure { title, text: text.lines().map(String::from).collect(), yes, tone, then });
        self.paint();
    }
    /// The end: whatever is written is kept, and the engine closes. Says whether all of it was saved.
    pub async fn close(&self) -> bool {
        self.hush().await;
        self.keep_drafts();
        self.engine.close().await
    }
    pub fn quit(&self) {
        let me = self.clone();
        self.with_app(move |a| {
            me.keep_place(a);
            if me.ui().apart {
                me.hide_beside();
            }
            crate::code::keep_all();
            BESIDE.set(None);
            let _ = a.hide();
            let _ = slint::quit_event_loop();
        });
    }
    /// Where the window is, for the next time.
    pub fn keep_place(&self, a: &App) {
        let w = a.window();
        if w.is_minimized() {
            return;
        }
        let (p, s) = (w.position(), w.size());
        let nav = a.global::<Nav>();
        let mut v = json!({ "full": w.is_maximized(), "side": nav.get_side(), "panel": nav.get_panel(), "side_width": nav.get_side_width(), "panel_width": nav.get_panel_width() });
        let old = self.prefs.get("place");
        for (k, x) in [("x", p.x), ("y", p.y), ("w", s.width as i32), ("h", s.height as i32)] {
            // while it fills the screen, its own size is the one from before
            v[k] = if w.is_maximized() || w.is_fullscreen() { old.at(k).clone() } else { json!(x) };
        }
        self.prefs.set("place", v);
    }
}
/// Is this forgotten when he goes to another page? What he wrote at length is not.
fn leaves(k: &str) -> bool {
    let begins = [
        "box-",
        "ask-",
        "note-",
        "own-",
        "reply-",
        "edit-",
        "ed-",
        "limit-",
        "lock-",
        "lm-",
        "hub-",
        "ship-",
        "map-",
        crate::pages::staff::FORM,
        crate::pages::staff::TEAM,
        crate::pages::staff::MEET,
        "use-",
        "bring",
        "topic",
        "shelf-link",
        "start-",
        "task-",
    ];
    let ends = ["-name", "-area", "-when", "-steps", "-avoid"];
    k == "note-mark"
        || !(k == crate::pages::home::IDEA
            || begins.iter().any(|b| k.starts_with(b))
            || ends.iter().any(|e| k.ends_with(e)))
}
/// The key a member is known by in a press.
pub fn member(m: &str) -> Result<Who, String> {
    Who::read(m).ok_or_else(|| format!("? {m}"))
}
