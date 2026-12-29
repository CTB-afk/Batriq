//! The council while the app runs: does what the engine asks for (`Do`), brings the answers back, saves, and tells whoever listens what changed.
//! The engine is held for a moment only, never while something is waited for.
#![deny(unsafe_code)]
#[cfg(test)]
extern crate self as batriq_runtime;

mod accounts;
mod aide;
mod bridge;
mod guard;
pub mod health;
pub mod hub;
mod link;
mod models;
mod outside;
pub mod phone;
mod saver;
mod school;
pub mod sealed;
mod sense;
mod shelf;
mod sites;
#[cfg(test)]
mod tests;

pub use batriq_core::school::Brought;
pub use bridge::{Carried, Letter, Links, Proof, Step, Why, site};
pub use link::extension_version;
pub use models::Near;
pub use outside::{Asking, Computer, Drawing, Ear, Outside, Soon, Trying};
pub use saver::database;
pub use school::{Bring, Build, Gather};
pub use sites::{Place, Road, SiteState};

use batriq_core::errors::{Told, UserError};
use batriq_core::limits::{Offer, Window};
use batriq_core::model::Who;
use batriq_core::shelf::Shelf;
use batriq_core::when::now_ms;
use batriq_engine::{Can, Dirty, Do, Fail, Job, Rooms, Saved, Seen, Settings, Trouble};
pub use batriq_storage::Hurt;
use batriq_storage::brain::Brain;
use batriq_storage::{Batch, Everything, Kept, Opened, Report, Store};
use batriq_system::awake::Awake;
use batriq_system::browser::Installed;
use batriq_system::programs::{MemberError, Status};
use batriq_system::trial::NotTried;
use batriq_system::usage::NoUsage;
use batriq_system::vault::Vault;
use futures_util::FutureExt;
use indexmap::IndexMap;
use saver::Saver;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::runtime::Handle;
use tokio::sync::{broadcast, oneshot};
use tokio_util::sync::CancellationToken;

/// Something looks different now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The list of projects, or something every page shows.
    Home,
    Room(String),
    /// Only what a member is doing in this room right now.
    Live(String),
    Skills,
    Usage,
    Status,
    /// The websites, and the messages on their way there.
    Sites,
}
/// What is left of a member's subscription, as his program said it last.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Left {
    pub windows: Vec<Window>,
    pub at: Option<i64>,
    /// His program is too old to be asked.
    pub old: bool,
    pub error: bool,
}
pub struct Setup {
    pub data: PathBuf,
    /// The collections of skills that came with the app.
    pub seed: Option<batriq_core::pack::Files>,
    pub outside: Arc<dyn Outside>,
    pub can: Can,
    /// The app came back by itself after a fault.
    pub back: bool,
    /// Looks at the time by itself. A test does that when it wants.
    pub clocks: bool,
    /// For a test: more switches for the app's own browsers, so that they reach made-up websites and nothing else.
    pub browser: Vec<String>,
    /// How often a page of a website is looked at.
    pub pace: Duration,
    /// The browsers there are. A test says that itself.
    pub browsers: Vec<Installed>,
}
/// A copy of the records, and when it was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    pub file: PathBuf,
    pub at: i64,
    pub size: u64,
}
impl Setup {
    pub fn new(data: PathBuf, outside: Arc<dyn Outside>) -> Setup {
        let can = Can {
            tests: true,
            try_pages: true,
            fit: true,
            source: true,
            reckon: true,
            cites: true,
            node: Some(batriq_system::dev::there()),
        };
        Setup {
            data,
            seed: None,
            outside,
            can,
            back: false,
            clocks: true,
            browser: vec![],
            pace: Duration::from_millis(1500),
            browsers: batriq_system::browser::installed(),
        }
    }
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
struct Inner {
    data: PathBuf,
    rooms: Mutex<Rooms>,
    outside: Arc<dyn Outside>,
    /// Nothing may leave this computer.
    local: Arc<AtomicBool>,
    hide: Arc<AtomicBool>,
    saver: Saver,
    awake: Awake,
    tell: broadcast::Sender<Event>,
    run: Handle,
    /// What goes on now, by its turn.
    stops: Mutex<HashMap<String, CancellationToken>>,
    /// Who waits for the end of a reply he brought.
    settled: Mutex<HashMap<String, oneshot::Sender<Told<()>>>>,
    left: Mutex<IndexMap<Who, Left>>,
    reading: Mutex<HashSet<Who>>,
    status: Mutex<IndexMap<Who, Status>>,
    school: school::Desk,
    bridge: Mutex<bridge::Bridge>,
    sites: sites::Desk,
    /// How many browsers have the extension open now.
    connected: Mutex<usize>,
    over: CancellationToken,
    /// The index of the projects' own files. Without it everything else goes on as before.
    brain: Option<Arc<Brain>>,
    keys: Vault,
    /// What could not be read when the app opened. It is still in the database, as it was.
    hurt: Mutex<Vec<Hurt>>,
    /// His records are locked on the disk.
    sealed: Arc<AtomicBool>,
    /// Where he has signed in just now, by the address: a server that is not kept yet.
    seats: Mutex<HashMap<String, batriq_system::signin::Signed>>,
    signing: Mutex<Option<CancellationToken>>,
    door: Mutex<phone::Door>,
    /// Projects whose files are being read for it, and whether they have to be read once more after that.
    indexing: Mutex<HashMap<String, Option<Look>>>,
    /// Projects whose files are being read by meaning.
    sensing: Mutex<HashSet<String>>,
}
struct Look {
    room: String,
    root: PathBuf,
    blind: Vec<String>,
    on: bool,
}
#[derive(Clone)]
pub struct Engine(Arc<Inner>);

impl Engine {
    /// Reads everything and begins. Has to be called where a tokio runtime is.
    pub fn start(s: Setup) -> Kept<(Engine, Opened)> {
        let key = sealed::known(&s.data);
        let (mut store, how) = Store::open_with(&database(&s.data), key.as_ref())?;
        let locked = Arc::new(AtomicBool::new(store.sealed()));
        let mut all = store.what_opens()?;
        let hurt = std::mem::take(&mut all.hurt);
        let set = all.settings.get("settings").map(Settings::read).unwrap_or_default();
        if let Err(e) = store.daily(set.weekly, set.copies as usize) {
            tracing::error!("no copy was made today: {e}");
        }
        let left: IndexMap<Who, Left> = all.settings.get("usage").map(read_left).unwrap_or_default();
        let mut rooms = rooms_of(&s, all);
        let keys = Vault::new(&s.data);
        let brain = Brain::open(&s.data.join("index.db"));
        let brain = brain.inspect_err(|e| tracing::error!("there is no index: {e}")).ok().map(Arc::new);
        rooms.index = brain.clone().map(|b| b as _);
        let local = Arc::new(AtomicBool::new(rooms.set.local));
        let hide = Arc::new(AtomicBool::new(rooms.set.hide));
        let sites = sites::Desk::new(s.data.join("sites"), s.browsers, s.browser, s.pace);
        let engine = Engine(Arc::new(Inner {
            data: s.data,
            rooms: Mutex::new(rooms),
            outside: Arc::new(guard::Guarded { to: s.outside, local: local.clone(), hide: hide.clone() }),
            local,
            hide,
            sealed: locked,
            hurt: Mutex::new(hurt),
            saver: Saver::new(store),
            awake: Awake::new(),
            tell: broadcast::channel(1024).0,
            run: Handle::current(),
            stops: Mutex::default(),
            settled: Mutex::default(),
            left: Mutex::new(left),
            reading: Mutex::default(),
            status: Mutex::default(),
            school: Default::default(),
            bridge: Default::default(),
            sites,
            connected: Mutex::default(),
            over: CancellationToken::new(),
            brain,
            keys,
            seats: Mutex::default(),
            signing: Mutex::default(),
            door: Mutex::default(),
            indexing: Mutex::default(),
            sensing: Mutex::default(),
        }));
        engine.act(|_| ());
        engine.begin_sense();
        engine.seat_accounts();
        if s.clocks {
            engine.clocks();
        }
        Ok((engine, how))
    }
    fn clocks(&self) {
        let every = |secs: u64, f: fn(&Engine)| {
            let me = self.clone();
            let over = self.0.over.clone();
            self.0.run.spawn(async move {
                let mut t = tokio::time::interval(Duration::from_secs(secs));
                t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                t.tick().await;
                loop {
                    tokio::select! {
                        () = over.cancelled() => return,
                        _ = t.tick() => f(&me),
                    }
                }
            });
        };
        every(20, |e| {
            e.save_power();
            if !e.see(|r| r.online) && e.0.outside.online() {
                e.act(|r| r.set_online(true));
            }
            e.act(Rooms::wake);
        });
        every(1, Engine::sites_tick);
        every(2, |e| e.act(|r| r.collect(&batriq_system::inbox::downloads())));
        every(5 * 60, |e| {
            // only while somebody is looking
            if e.0.tell.receiver_count() > 0 && !e.see(|r| r.saving) {
                Who::MEMBERS.into_iter().for_each(|m| e.refresh_usage(m));
            }
        });
    }
    pub fn data(&self) -> &Path {
        &self.0.data
    }
    /// What changes from now on.
    pub fn events(&self) -> broadcast::Receiver<Event> {
        self.0.tell.subscribe()
    }
    /// Is anything allowed out of this computer?
    pub(crate) fn may_leave(&self) -> Told<()> {
        if self.0.local.load(Ordering::SeqCst) { Err(UserError::new(guard::SHUT)) } else { Ok(()) }
    }
    pub(crate) fn tell(&self, e: Event) {
        // nobody has to be listening
        let _ = self.0.tell.send(e);
    }

    // ---- the engine ----
    /// Looks at it. Nothing may be changed here: use `act` for that.
    pub fn see<T>(&self, f: impl FnOnce(&Rooms) -> T) -> T {
        f(&lock(&self.0.rooms))
    }
    /// Does something, and everything that follows from it.
    pub fn act<T>(&self, f: impl FnOnce(&mut Rooms) -> T) -> T {
        let mut rooms = lock(&self.0.rooms);
        let out = f(&mut rooms);
        self.0.local.store(rooms.set.local, Ordering::SeqCst);
        self.0.hide.store(rooms.set.hide, Ordering::SeqCst);
        for x in rooms.take() {
            self.perform(&rooms, x);
        }
        out
    }
    /// A reply he brought from a website. Ends when it was accepted, or with the reason why not.
    pub async fn reply(&self, room: &str, turn: &str, text: &str) -> Told<()> {
        self.brought(turn, |r| r.reply(room, turn, text)).await
    }
    pub async fn image(&self, room: &str, turn: &str, bytes: Vec<u8>) -> Told<()> {
        self.brought(turn, |r| r.image(room, turn, bytes)).await
    }
    async fn brought(&self, turn: &str, f: impl FnOnce(&mut Rooms) -> Told<()>) -> Told<()> {
        let (tell, hear) = oneshot::channel();
        let before = lock(&self.0.settled).insert(turn.into(), tell);
        if let Err(e) = self.act(f) {
            // the one who came first still waits for his own
            match before {
                Some(b) => lock(&self.0.settled).insert(turn.into(), b),
                None => lock(&self.0.settled).remove(turn),
            };
            return Err(e);
        }
        hear.await.unwrap_or_else(|_| Err(UserError::new("تغيّر هذا الدور. حدّث الصفحة.")))
    }
    fn stop_of(&self, turn: &str) -> CancellationToken {
        let t = self.0.over.child_token();
        lock(&self.0.stops).insert(turn.into(), t.clone());
        t
    }
    /// Runs something outside, and gives its answer back to the engine, also when it broke.
    fn outside<T: Send + 'static>(
        &self,
        turn: &str,
        work: Soon<T>,
        broke: impl FnOnce() -> T + Send + 'static,
        back: impl FnOnce(&mut Rooms, &str, T) + Send + 'static,
    ) {
        let (me, turn) = (self.clone(), turn.to_string());
        self.0.run.spawn(async move {
            let r = AssertUnwindSafe(work).catch_unwind().await.unwrap_or_else(|_| {
                tracing::error!("a piece of work broke: {turn}");
                broke()
            });
            lock(&me.0.stops).remove(&turn);
            me.act(|rooms| back(rooms, &turn, r));
        });
    }
    /// Hands each line of a program to the engine, and tells of it now and then.
    fn ear(&self, room: &str, turn: &str) -> Ear {
        let (me, room, turn, last) = (self.clone(), room.to_string(), turn.to_string(), Mutex::new((0, false)));
        let last = Arc::new(last);
        Arc::new(move |l| {
            if !lock(&me.0.rooms).line(&turn, l) {
                return;
            }
            let mut at = lock(&last);
            let rest = 500 - (now_ms() - at.0);
            if at.1 {
                return; // it will be told of soon
            }
            if rest <= 0 {
                at.0 = now_ms();
                return me.tell(Event::Live(room.clone()));
            }
            at.1 = true;
            let (me, room, last) = (me.clone(), room.clone(), last.clone());
            let run = me.0.run.clone();
            run.spawn(async move {
                tokio::time::sleep(Duration::from_millis(rest.unsigned_abs())).await;
                *lock(&last) = (now_ms(), false);
                me.tell(Event::Live(room));
            });
        })
    }
    fn perform(&self, rooms: &Rooms, x: Do) {
        let o = &self.0.outside;
        let broke = || Fail::new("صار خطأ داخل التطبيق، وتفاصيله في سجل الأخطاء.", Trouble::Other);
        match x {
            Do::Ask(j) => {
                let served = j.via.as_ref().map(|id| self.served(rooms, id));
                let ((mut a, turn), out) = (self.asking(*j), o.clone());
                a.served = served;
                let near = a.served.as_ref().is_some_and(|s| s.link.maker.own());
                let work = if a.served.is_some() { o.serve(a) } else { o.ask(a) };
                self.outside(
                    &turn,
                    work,
                    move || Err(MemberError::new(broke().text, Trouble::Other)),
                    move |r, t, x| {
                        if !near && matches!(&x, Err(e) if e.kind == Trouble::Net) && !out.online() {
                            r.set_online(false);
                        }
                        r.asked(t, x.map_err(fail));
                    },
                );
            }
            Do::Draw(j) => {
                let (stop, ear) = (self.stop_of(&j.turn), Some(self.ear(&j.room, &j.turn)));
                let who = j.member.unwrap_or(Who::Gemini);
                let d = Drawing { who, prompt: j.prompt, reference: j.reference, style: j.style, stop, ear };
                self.outside(
                    &j.turn,
                    o.draw(d),
                    move || Err(MemberError::new(broke().text, Trouble::Other)),
                    |r, t, x| r.painted(t, x.map_err(fail)),
                );
            }
            Do::Fit { turn, bytes, size } => {
                self.outside(
                    &turn,
                    o.fit(bytes, size),
                    || Err("broke".into()),
                    |r, t, x| {
                        if let Err(e) = &x {
                            tracing::warn!("the picture stays as it came: {e}");
                        }
                        r.sized(t, x);
                    },
                );
            }
            Do::Sources { turn, facts } => {
                let work = futures_util::future::join_all(facts.into_iter().map(|f| o.finding(f)));
                self.outside(&turn, Box::pin(work), Vec::new, |r, t, x| r.opened_pages(t, x));
            }
            Do::Reckon { turn, code, inputs } => {
                self.outside(&turn, o.reckon(code, inputs), || Err("توقف".into()), |r, t, x| r.reckoned(t, x));
            }
            Do::Cites { turn, text, known } => {
                self.outside(&turn, o.cites(text, known), Vec::new, |r, t, x| r.looked_up(t, x));
            }
            Do::Tools { turn, room, calls } => {
                let n: Vec<usize> = calls.iter().map(|c| c.n).collect();
                let work = self.clone().use_tools(turn.clone(), room, calls, self.stop_of(&turn));
                let broke = move || n.into_iter().map(|n| (n, Err("توقفت الأداة قبل أن ترد.".to_string()))).collect();
                self.outside(&turn, Box::pin(work), broke, |r, t, x| r.tooled(t, x));
            }
            Do::Try { turn, root, pages, coming, dev } => {
                let t = Trying { root, pages, coming, dev, stop: self.stop_of(&turn) };
                let broke = || Err(NotTried::Broken("توقفت التجربة".into()));
                self.outside(&turn, o.try_pages(t), broke, |r, t, x| {
                    r.tried(
                        t,
                        match x {
                            Ok(x) => Ok(Seen {
                                trial: x.trial,
                                shots: x.shots.into_iter().map(|(k, b)| (k.to_string(), b)).collect(),
                                marks: x.marks.as_object().is_some_and(|m| !m.is_empty()).then_some(x.marks),
                            }),
                            Err(NotTried::Stopped) => Err(Fail::new("أوقفته أنت.", Trouble::Stopped)),
                            Err(NotTried::Broken(s)) => Err(Fail::new(s, Trouble::Other)),
                        },
                    );
                });
            }
            Do::Test { turn, root, mark, shut } => {
                let stop = self.stop_of(&turn);
                let broke = || Err("توقفت الاختبارات".into());
                self.outside(&turn, o.run_tests(root, mark, shut, stop), broke, |r, t, x| {
                    r.tested(
                        t,
                        x.map_err(|e| {
                            if e.is_empty() {
                                Fail::new("أوقفته أنت.", Trouble::Stopped)
                            } else {
                                Fail::new(e, Trouble::Other)
                            }
                        }),
                    );
                });
            }
            Do::Walk { turn, walk } => {
                let stop = self.stop_of(&turn);
                let broke = || Err(NotTried::Broken("توقفت التجربة".into()));
                self.outside(&turn, o.walk(batriq_system::trial::Walks { stop, ..walk.whole() }), broke, |r, t, x| {
                    r.walked(
                        t,
                        x.map_err(|e| match e {
                            NotTried::Stopped => Fail::new("أوقفته أنت.", Trouble::Stopped),
                            NotTried::Broken(s) => Fail::new(s, Trouble::Other),
                        }),
                    );
                });
            }
            Do::Ship { ship, mut order } => {
                order.stop = self.stop_of(&ship);
                let (me, id) = (self.clone(), ship.clone());
                let tell: outside::Teller = Arc::new(move |c| me.act(|r| r.ship_step(&id, c)));
                self.outside(&ship, o.ship(*order, tell), || Err("توقف التجهيز".into()), |r, s, x| r.shipped(s, x));
            }
            Do::Abort(turn) => {
                if let Some(t) = lock(&self.0.stops).get(&turn) {
                    t.cancel();
                }
            }
            Do::After { ms, room } => {
                let me = self.clone();
                self.0.run.spawn(async move {
                    tokio::time::sleep(Duration::from_millis(ms.max(0).unsigned_abs())).await;
                    me.act(|r| r.tick(&room));
                });
            }
            Do::Settled { turn, result } => {
                if let Some(t) = lock(&self.0.settled).remove(&turn) {
                    let _ = t.send(result);
                }
            }
            Do::Ended { member, windows } => self.turn_ended(member, windows),
            Do::Index { project, room, root, blind, on } => {
                let soft = rooms.saving;
                self.index(project, Look { room, root, blind, on }, soft)
            }
            Do::Save(d) => self.save(rooms, &d),
            Do::Changed(what) => self.tell(if what == "home" { Event::Home } else { Event::Room(what) }),
            Do::Busy(on) => self.0.awake.keep(on),
        }
    }
    /// Reads what changed in a project's files, beside everything else. One reading of a project at a time, and never a queue of them.
    fn index(&self, project: String, look: Look, soft: bool) {
        let Some(brain) = self.0.brain.clone() else { return };
        if let Some(next) = lock(&self.0.indexing).get_mut(&project) {
            *next = Some(look);
            return;
        }
        lock(&self.0.indexing).insert(project.clone(), None);
        let me = self.clone();
        // while power is saved the reading gives way to everything else. It is told so: the council is held while this is called
        self.0.run.spawn_blocking(move || {
            let _soft = soft.then(batriq_system::win::Soft::begin);
            let mut now = Some(look);
            while let Some(l) = now {
                let r = if l.on {
                    brain.refresh(&project, &l.root, &l.blind).map(|n| n.read + n.gone > 0)
                } else if brain.size(&project).is_ok_and(|s| s.files > 0) {
                    brain.forget(&project).map(|()| true)
                } else {
                    Ok(false)
                };
                match r {
                    Ok(true) => {
                        me.enrich(project.clone(), l.room.clone());
                        me.tell(Event::Room(l.room));
                    }
                    Ok(false) => {}
                    Err(e) => tracing::warn!("the index of a project could not be made: {e}"),
                }
                let mut all = lock(&me.0.indexing);
                now = all.get_mut(&project).and_then(Option::take);
                if now.is_none() {
                    all.remove(&project);
                }
            }
        });
    }
    fn asking(&self, j: Job) -> (Asking, String) {
        let a = Asking {
            who: j.member.unwrap_or(Who::Claude),
            prompt: j.prompt,
            cwd: j.cwd,
            images: j.images,
            stop: self.stop_of(&j.turn),
            full: j.full,
            web: j.web,
            effort: j.effort,
            model: j.model,
            ear: Some(self.ear(&j.room, &j.turn)),
            served: None,
            stay: j.stay,
        };
        (a, j.turn)
    }

    // ---- saving ----
    fn save(&self, rooms: &Rooms, d: &Dirty) {
        let mut b = Batch {
            rooms: d.rooms.iter().filter_map(|id| rooms.saved_room(id)).cloned().collect(),
            ..Default::default()
        };
        if d.settings {
            b.settings.push(("settings".into(), json!(rooms.set)));
        }
        if d.shelf {
            b.settings.push(("shelf".into(), rooms.shelf.to_save()));
        }
        if d.used {
            let day = batriq_core::when::day(batriq_core::when::now_ms());
            let l = rooms.used.days.get(&day).cloned().unwrap_or_default();
            b.settings.push((format!("{}{day}", batriq_engine::budget::KEY), json!(l)));
        }
        b.memory = d.memory.then(|| rooms.memory.clone());
        b.skills = d.skills.then(|| rooms.skills.clone());
        b.removed = d.removed.then(|| rooms.removed.clone());
        self.0.saver.write(b);
        if d.skills || d.shelf {
            self.tell(Event::Skills);
        }
    }
    /// He presses one thing and nothing goes on: members, their programs, trials, and the study of skills.
    pub fn stop_all(&self) -> usize {
        self.halt_quietly();
        self.act(Rooms::stop_all)
    }
    /// Something has waited too long to be saved: the owner should know.
    pub fn unsaved(&self) -> bool {
        self.0.saver.late()
    }
    /// Brings back a project he removed.
    pub async fn restore(&self, id: &str) -> Told<()> {
        let known = self.see(|r| r.removed.iter().any(|x| x.id == id));
        let want = id.to_string();
        let room = if known { self.0.saver.with(move |s| s.room(&want)).await } else { Ok(None) };
        let room = room.unwrap_or_else(|e| {
            tracing::error!("{e}");
            None
        });
        let room = room.ok_or_else(|| UserError::new("هذا الشات غير موجود."))?;
        self.act(|r| r.restore(room))
    }
    /// Everything as it was just read from the database.
    /// What could not be read, and was set apart.
    pub fn hurt(&self) -> Vec<Hurt> {
        lock(&self.0.hurt).clone()
    }
    fn begin_again(&self, all: Everything) {
        lock(&self.0.hurt).clone_from(&all.hurt);
        if let Some(l) = all.settings.get("usage").map(read_left) {
            *lock(&self.0.left) = l;
        }
        self.act(|r| {
            let seed = r.shelf.seed().cloned();
            let can = r.can;
            let index = r.index.take();
            let phones = std::mem::take(&mut r.set.phones);
            let phone = r.set.phone;
            let (usage, models) = (std::mem::take(&mut r.usage), std::mem::take(&mut r.models));
            *r = Rooms::new(self.0.data.clone(), saved(&self.0.data, seed, all, false), can);
            (r.usage, r.models, r.index) = (usage, models, index);
            // a copy from before he put a phone out does not let it in again
            (r.set.phones, r.set.phone) = (phones, phone);
        });
        for e in [Event::Home, Event::Skills, Event::Usage] {
            self.tell(e);
        }
    }
    /// The copies of the records, the newest first.
    pub fn copies(&self) -> Vec<Copy> {
        let one = |p: PathBuf| {
            let m = p.metadata().ok()?;
            let at = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
            Some(Copy { at: i64::try_from(at).ok()?, size: m.len(), file: p })
        };
        batriq_storage::copies(&database(&self.0.data)).into_iter().rev().filter_map(one).collect()
    }
    /// Another copy now, whatever today already has.
    pub async fn copy_now(&self) -> Told<()> {
        let to = self.0.data.join("backups").join(format!("now-{}.db", now_ms()));
        self.0.saver.with(move |s| s.copy(&to)).await.map_err(|e| {
            tracing::error!("{e}");
            UserError::new("ما قدرنا نحفظ نسخة. تأكد من مساحة القرص.")
        })
    }
    /// Is that copy whole, and what is in it? It is opened somewhere else, and nothing of his is touched.
    pub async fn try_copy(&self, copy: &std::path::Path) -> Told<batriq_storage::Tried> {
        let copy = self.one_of_the_copies(copy)?;
        let key = sealed::known(&self.0.data);
        let done = tokio::task::spawn_blocking(move || batriq_storage::try_copy(&copy, key.as_ref())).await;
        if matches!(done, Ok(Err(batriq_storage::StoreError::Locked))) {
            return Err(UserError::new("هذه النسخة مشفرة برمز ثاني، وما تنفتح هنا. بياناتك الحالية ما تغيّرت."));
        }
        done.map_err(|e| e.to_string()).and_then(|r| r.map_err(|e| e.to_string())).map_err(|e| {
            tracing::error!("{e}");
            UserError::new("هذه النسخة تالفة وما تنفتح. بياناتك الحالية ما تغيّرت.")
        })
    }
    fn one_of_the_copies(&self, copy: &std::path::Path) -> Told<PathBuf> {
        let l = batriq_storage::copies(&database(&self.0.data));
        l.into_iter().find(|p| p == copy).ok_or_else(|| UserError::new("هذه النسخة لم تعد موجودة."))
    }
    /// The records as they were in that copy. How they are now is kept as a copy first; the projects' own files are not touched.
    pub async fn go_back_to(&self, copy: &std::path::Path) -> Told<()> {
        if self.see(Rooms::working) || self.school_busy() {
            return Err(UserError::new("الفريق يشتغل الآن. انتظر يخلصون أو أوقفهم، ثم ارجع للنسخة."));
        }
        self.try_copy(copy).await?;
        let copy = self.one_of_the_copies(copy)?;
        let done = self.0.saver.with(move |s| {
            s.replace(&copy)?;
            s.everything()
        });
        let all = done.await.map_err(|e| {
            tracing::error!("{e}");
            UserError::new("ما قدرنا نرجع لهذه النسخة. الوضع السابق محفوظ في مجلد النسخ.")
        })?;
        self.begin_again(all);
        Ok(())
    }
    /// Brings in the data of the first version, then reads everything again. Nothing may be going on.
    pub async fn import(&self, old: PathBuf) -> Told<Report> {
        if self.see(Rooms::working) || self.school_busy() {
            return Err(UserError::new("الفريق يشتغل الآن. انتظر يخلصون أو أوقفهم، ثم انقل بياناتك."));
        }
        let data = self.0.data.clone();
        let done = self.0.saver.with(move |s| {
            let r = batriq_storage::import(s, &old, &data)?;
            Ok((r, s.everything()?))
        });
        let (report, all) = done.await.map_err(|e| {
            tracing::error!("{e}");
            UserError::new(match e {
                batriq_storage::StoreError::Import(s) => s,
                _ => "ما قدرنا ننقل بياناتك، وما تغيّر شيء. التفاصيل في سجل الأخطاء.".into(),
            })
        })?;
        self.begin_again(all);
        Ok(report)
    }
    /// A whole copy of the database, where he wants it.
    pub async fn copy_to(&self, to: PathBuf) -> Kept {
        self.0.saver.with(move |s| s.copy(&to)).await
    }

    // ---- what is left, and who is ready ----
    fn turn_ended(&self, m: Who, windows: Vec<Window>) {
        let old = m == Who::Claude && lock(&self.0.left).get(&m).is_some_and(|l| l.old);
        if !old {
            return self.refresh_usage(m);
        }
        // his program tells only while it works
        if windows.is_empty() {
            return;
        }
        {
            let mut all = lock(&self.0.left);
            let l = all.entry(m).or_default();
            let kept = l.windows.drain(..).filter(|w| !windows.iter().any(|x| x.name == w.name)).collect::<Vec<_>>();
            *l = Left {
                windows: windows.into_iter().chain(kept).collect(),
                at: Some(now_ms()),
                old: true,
                error: false,
            };
        }
        self.usage_changed(m);
    }
    /// Asks his program what is left. No message is sent for it, so nothing is used up.
    pub fn refresh_usage(&self, m: Who) {
        let me = self.clone();
        // asked for from inside the engine too, so it looks a moment later
        self.0.run.spawn(async move { me.read_usage(m).await });
    }
    pub async fn read_usage(&self, m: Who) {
        // the website has its own limits, which the program does not know
        if !m.member() || !self.see(|r| r.auto(m)) || !lock(&self.0.reading).insert(m) {
            return;
        }
        let got = self.0.outside.usage(m).await;
        let mut models: Option<Vec<Offer>> = None;
        {
            let mut all = lock(&self.0.left);
            let l = all.entry(m).or_default();
            match got {
                Ok(u) => {
                    *l = Left { windows: u.windows, at: Some(now_ms()), old: false, error: false };
                    models = Some(u.models).filter(|x| !x.is_empty());
                }
                Err(NoUsage::Old) => (l.old, l.error) = (true, false),
                Err(_) => (l.old, l.error) = (false, true),
            }
        }
        lock(&self.0.reading).remove(&m);
        if let Some(l) = models {
            lock(&self.0.rooms).models.insert(m, l);
        }
        self.usage_changed(m);
    }
    fn usage_changed(&self, m: Who) {
        // the engine may be held by whoever told of this, so it hears of it a moment later
        let me = self.clone();
        self.0.run.spawn(async move {
            let (l, all) = {
                let all = lock(&me.0.left);
                (all.get(&m).map(|l| l.windows.clone()).unwrap_or_default(), json!(*all))
            };
            lock(&me.0.rooms).usage.insert(m, l);
            me.0.saver.write(Batch { settings: vec![("usage".into(), all)], ..Default::default() });
            me.tell(Event::Usage);
        });
    }
    pub fn left(&self) -> IndexMap<Who, Left> {
        lock(&self.0.left).clone()
    }
    pub fn status(&self) -> IndexMap<Who, Status> {
        lock(&self.0.status).clone()
    }
    /// Is each program here, and signed in?
    pub async fn refresh_status(&self) {
        let l =
            futures_util::future::join_all(Who::MEMBERS.map(|m| async move { (m, self.0.outside.status(m).await) }))
                .await;
        *lock(&self.0.status) = l.into_iter().collect();
        self.tell(Event::Status);
    }

    // ---- the end ----
    /// Stops everybody and saves. Says whether all of it was saved.
    pub async fn close(&self) -> bool {
        self.halt_quietly();
        self.act(Rooms::close);
        self.close_sites().await;
        self.0.over.cancel();
        // what they had is recorded before the last save
        for _ in 0..40 {
            if lock(&self.0.stops).is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        self.0.awake.keep(false);
        if let Some(b) = self.0.brain.clone() {
            // a reading that still goes on is over in a moment
            let _ = tokio::task::spawn_blocking(move || b.close()).await;
        }
        self.0.saver.close(Duration::from_secs(5)).await
    }
}
fn fail(e: MemberError) -> Fail {
    let mut f = Fail::new(e.text, e.kind);
    f.windows = e.windows;
    f.again = e.again;
    f
}
fn read_left(v: &Value) -> IndexMap<Who, Left> {
    let one = |m: Who| Some((m, serde_json::from_value(v.get(m.id())?.clone()).ok()?));
    Who::MEMBERS.into_iter().filter_map(one).collect()
}
fn saved(data: &Path, seed: Option<batriq_core::pack::Files>, all: Everything, back: bool) -> Saved {
    let get = |k: &str| all.settings.get(k).cloned().unwrap_or_default();
    Saved {
        used: batriq_engine::budget::Ledger::read(&all.settings),
        settings: get("settings"),
        shelf: Shelf::new(data.join("shelf"), seed, &get("shelf")),
        memory: all.memory,
        skills: all.skills,
        rooms: all.rooms,
        removed: all.removed,
        back,
    }
}
fn rooms_of(s: &Setup, all: Everything) -> Rooms {
    let left: HashMap<Who, Vec<Window>> =
        all.settings.get("usage").map(read_left).unwrap_or_default().into_iter().map(|(m, l)| (m, l.windows)).collect();
    let mut r = Rooms::new(s.data.clone(), saved(&s.data, s.seed.clone(), all, s.back), s.can);
    r.usage = left;
    r
}
