//! The council at work: every project, its chats and tasks, and what comes next in each.
//! Nothing here waits. A step changes the saved state and leaves behind what has to be done outside (`Do`): ask a member, open a page, wait a while.
//! Whoever does it brings the answer back, and the next step is worked out from the saved state again, so stopping or losing a member never loses finished work.
#![deny(unsafe_code)]
mod aide;
mod audit;
pub mod board;
mod branch;
pub mod budget;
#[cfg(test)]
mod compare;
mod desk;
pub mod drive;
pub mod easel;
mod files;
pub mod history;
pub mod hub;
mod kit;
pub mod lab;
pub mod links;
mod looking;
pub mod parcel;
pub mod phone;
mod project;
mod recall;
pub mod rewind;
mod rights;
pub mod ship;
mod site;
pub mod staff;
pub mod steer;
mod step;
mod talk;
mod turns;
mod who;

pub use aide::{By, CodeAsk};
use batriq_core::answers::BadReply;
use batriq_core::errors::{Told, UserError};
use batriq_core::keep::Copies;
use batriq_core::limits::{Offer, Window};
use batriq_core::live::Follow;
use batriq_core::memory::Memory;
use batriq_core::model::{
    Cite, Cut, Fact, Kind, Message, Removed, Room, Spent, Task, TaskState, Trial, Turn, TurnState, Who,
};
use batriq_core::shelf::Shelf;
use batriq_core::skills::Skills;
use batriq_core::when::{now, now_ms};
pub use batriq_system::programs::{Reply, Trouble};
pub use branch::{Branch, Said};
pub use desk::{FLOORS, Mode, Now, Out, Power, Seat, Sense, Settings, Standing};
pub use files::Changed;
use indexmap::IndexMap;
pub use kit::SkillAct;
pub use links::Via;
pub use project::{NewRoom, NewTask, StartAt, TaskAct};
pub use recall::{Against, Coming, Fate, Found, From as Source, Kept, Stale};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub(crate) const MIN: i64 = 60_000;
pub(crate) const MAX_TURNS: u32 = 40;
/// Members look for the next piece of work this many times before the owner has to say something.
pub(crate) const ROUNDS: u32 = 6;

/// Something for the outside to do. What carries a `turn` is answered with that same name.
#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    /// Answered by `asked`.
    Ask(Box<Job>),
    /// Answered by `painted`.
    Draw(Box<Job>),
    /// Make the picture this size, or only a PNG. Answered by `sized`.
    Fit { turn: String, bytes: Vec<u8>, size: Option<(u32, u32)> },
    /// Open these pages and see whether they say it. Answered by `opened_pages`.
    Sources { turn: String, facts: Vec<Fact> },
    /// Run a member's small program that works out a file. Answered by `reckoned`.
    Reckon { turn: String, code: String, inputs: Map<String, Value> },
    /// Use these tools. None at all: there was nothing left to use. Answered by `tooled`.
    Tools { turn: String, room: String, calls: Vec<hub::Run> },
    /// Look the references of a text up in their registers. Answered by `looked_up`.
    Cites { turn: String, text: String, known: Vec<Cite> },
    /// Open the pages in a hidden browser. Answered by `tried`.
    Try { turn: String, root: PathBuf, pages: Vec<String>, coming: Vec<String>, dev: Option<String> },
    /// Run the project's own tests on a copy of it, if they are still the ones under this mark. Answered by `tested`.
    /// `shut`: only where Windows shuts them in.
    Test { turn: String, root: PathBuf, mark: String, shut: bool },
    /// Walk the list of what is handed over. Answered by `walked`.
    Walk { turn: String, walk: Box<drive::Walk> },
    /// Get the project ready to be handed over, on a copy of it. Its lines are told with `ship_step`, and the end with `shipped`.
    Ship { ship: String, order: Box<batriq_system::ship::Order> },
    /// Look at the files of this project again for the index, or take them out of it. Nobody waits for it.
    Index { project: String, room: String, root: PathBuf, blind: Vec<String>, on: bool },
    /// Whatever goes on under this name ends now.
    Abort(String),
    /// Call `tick` for this room after so many milliseconds.
    After { ms: i64, room: String },
    /// A reply the owner brought has been dealt with, or why not.
    Settled { turn: String, result: Told<()> },
    /// A member's turn ended: what is left of his subscription is worth another look. `windows`: what his program said of it.
    Ended { member: Who, windows: Vec<Window> },
    /// These records changed and have to be saved together.
    Save(Dirty),
    /// The room, or something of it, looks different now.
    Changed(String),
    /// Is anyone at work? The computer stays awake while it is so.
    Busy(bool),
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dirty {
    pub rooms: Vec<String>,
    pub settings: bool,
    pub memory: bool,
    pub skills: bool,
    pub shelf: bool,
    pub removed: bool,
    /// What today used.
    pub used: bool,
}
/// One turn of a member, ready to be run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Job {
    pub room: String,
    pub turn: String,
    pub member: Option<Who>,
    pub kind: Kind,
    pub prompt: String,
    pub cwd: PathBuf,
    /// Pictures he should look at, inside `cwd` unless they are whole paths.
    pub images: Vec<String>,
    /// He may look things up, and gets nothing else.
    pub web: bool,
    /// He works in the project itself.
    pub full: bool,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// The model beside the subscriptions that answers, by its id.
    pub via: Option<String>,
    /// His words may not leave this computer, whatever the settings say.
    pub stay: bool,
    /// A picture to start a drawing from.
    pub reference: Option<PathBuf>,
    /// The accepted pictures a drawing has to look like.
    pub style: Vec<PathBuf>,
}
/// Why a turn brought nothing.
#[derive(Debug, Clone, Default)]
pub struct Fail {
    pub text: String,
    pub kind: Trouble,
    pub windows: Vec<Window>,
    /// When he can be asked again, if his program said so.
    pub again: Option<i64>,
    /// He answered, and this is what could not be used.
    pub(crate) reply: Option<String>,
    pub(crate) bad: bool,
}
impl Fail {
    pub fn new(text: impl Into<String>, kind: Trouble) -> Fail {
        Fail { text: text.into(), kind, ..Default::default() }
    }
}
/// What came of opening the pages.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub trial: Trial,
    pub shots: Vec<(String, Vec<u8>)>,
    pub marks: Option<Value>,
}
/// What this computer can do besides asking members.
#[derive(Debug, Clone, Copy, Default)]
pub struct Can {
    /// The project's own tests, where he allows them.
    pub tests: bool,
    pub try_pages: bool,
    pub fit: bool,
    pub source: bool,
    pub reckon: bool,
    pub cites: bool,
    /// Is Node.js here? None when nobody looked.
    pub node: Option<bool>,
}
/// How long the work waits for somebody, in milliseconds.
#[derive(Debug, Clone, Copy)]
pub struct Waits {
    pub answer: i64,
    pub study: i64,
    pub look: i64,
    /// After a program failed, before it is asked again. Each time four times as long.
    pub retry: i64,
}
impl Default for Waits {
    fn default() -> Self {
        Waits { answer: 2 * MIN, study: 45_000, look: 90_000, retry: 5_000 }
    }
}
/// Everything that was saved, as it was read.
#[derive(Default)]
pub struct Saved {
    pub settings: Value,
    pub memory: Memory,
    pub skills: Skills,
    pub shelf: Shelf,
    pub rooms: Vec<Room>,
    pub removed: Vec<Removed>,
    pub used: budget::Ledger,
    /// The app was stopped by a fault and came back by itself: they carry on.
    pub back: bool,
}

/// What stopped a step.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Bad {
    #[error("{0}")]
    Say(#[from] UserError),
    /// Another program holds this file.
    #[error("held: {0}")]
    Held(PathBuf),
    #[error("{0}")]
    Broke(String),
    /// A reply that could not be used.
    #[error("{0}")]
    Reply(String),
}
impl From<BadReply> for Bad {
    fn from(e: BadReply) -> Bad {
        Bad::Reply(e.0)
    }
}
pub(crate) type Act<T = ()> = Result<T, Bad>;
pub(crate) fn broke(e: impl std::fmt::Display) -> Bad {
    Bad::Broke(format!("{e:#}"))
}
pub(crate) fn wrong<T>(text: impl Into<String>) -> Act<T> {
    Err(Bad::Reply(text.into()))
}
impl Bad {
    /// In words for the owner.
    pub(crate) fn told(&self) -> UserError {
        match self {
            Bad::Say(e) => e.clone(),
            Bad::Reply(s) => UserError::form(s),
            Bad::Held(p) => {
                let name = p.file_name().unwrap_or_default().to_string_lossy();
                UserError::new(format!("برنامج ثاني على جهازك ماسك الملف {name}، وما قدرنا نكتب فيه."))
            }
            Bad::Broke(_) => UserError::new("صار خطأ داخل التطبيق، وتفاصيله في سجل الأخطاء."),
        }
    }
    pub(crate) fn log(&self) {
        if let Bad::Broke(s) = self {
            tracing::error!("{s}");
        }
    }
}

/// Work that goes on after everything that is being done now.
pub(crate) enum Later {
    Next(String),
    /// A turn ended: what comes next here, and in the other chats of the project.
    Ended(String),
    Nudge(String),
    Failed(String, Box<Turn>, Fail),
}
/// Where a reply came from that is still being looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    Program,
    /// The owner, or the browser extension, brought it from a website.
    Owner,
    /// He downloaded it.
    Inbox,
}
pub(crate) enum Stage {
    Study(batriq_core::answers::Studied),
    /// The sources of an opinion, and the opinion without them.
    Cited(batriq_core::answers::Studied, String),
    /// The reply, and the small program in it.
    Reckon(String, String),
    /// The reply, and the references that were looked up before.
    Cites(String, Vec<Cite>),
    /// The picture as it came.
    Picture(Vec<u8>),
    /// The reply, and the tools it asks for.
    Tools(Box<hub::Waiting>),
}
pub(crate) struct Pending {
    room: String,
    q: Turn,
    from: Way,
    /// What came, before anything was taken out of it.
    raw: String,
    stage: Stage,
}
pub(crate) struct Trace {
    follow: Follow,
    /// How many messages there were when it began.
    told: usize,
    began: std::time::Instant,
    first: Option<std::time::Duration>,
    words: Option<std::time::Duration>,
    back: Option<std::time::Instant>,
}
impl Trace {
    fn took(&self) -> batriq_core::clock::Took {
        let ms = |d: std::time::Duration| d.as_millis() as i64;
        let took = self.back.map(|b| b - self.began);
        batriq_core::clock::Took {
            ms: Some(ms(took.unwrap_or_else(|| self.began.elapsed()))),
            first: self.first.map(ms),
            words: self.words.map(ms),
            take: self.back.map(|b| ms(b.elapsed())),
        }
    }
}
/// The last answer that could not be used, as it came: kept beside the project's records until its task ends, without passwords and keys.
pub(crate) const REFUSED: &str = "refused.txt";
/// Why a member cannot be used for a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cause {
    Usage,
    /// He keeps for himself what is left.
    Floor,
    Login,
    Site,
    /// His service could not be reached.
    Net,
}
/// A member said himself that he cannot go on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub until: i64,
    pub why: String,
    pub cause: Cause,
    /// The time comes from his program. Otherwise it is only when he is asked again.
    pub known: bool,
}

pub struct Rooms {
    root: PathBuf,
    pub set: Settings,
    rooms: IndexMap<String, Room>,
    /// Removed while somebody was still writing in them.
    leaving: IndexMap<String, Room>,
    pub removed: Vec<Removed>,
    pub memory: Memory,
    pub skills: Skills,
    pub shelf: Shelf,
    pub usage: HashMap<Who, Vec<Window>>,
    pub models: HashMap<Who, Vec<Offer>>,
    pub(crate) blocked: HashMap<Who, Block>,
    /// Added models that did not answer, and how often in a row.
    pub(crate) tired: HashMap<String, Block>,
    pub(crate) tries: HashMap<String, usize>,
    /// The rule of the project being worked in now.
    pub(crate) reach: batriq_core::link::Reach,
    /// And whom it put in the members' places.
    pub(crate) here: IndexMap<Who, String>,
    pub used: budget::Ledger,
    /// A turn was refused just now because of a limit.
    pub(crate) hit: Option<budget::Full>,
    /// False once a member could not reach his service and Windows itself says there is no internet.
    pub online: bool,
    /// How often in a row he could not reach it.
    pub(crate) cuts: HashMap<Who, usize>,
    /// Nothing new is begun in this room before then: a program just failed.
    pub(crate) rests: HashMap<String, i64>,
    pub(crate) phone: phone::Phones,
    traces: HashMap<String, Trace>,
    running: HashSet<String>,
    /// How the project was before a turn that writes in it, by the turn.
    places: HashMap<String, Copies>,
    /// The copies of a project that turns work in, by the turn.
    works: HashMap<String, PathBuf>,
    /// One member at a time in each project: the computer is on its battery, or short of memory.
    pub saving: bool,
    pending: HashMap<String, Pending>,
    /// Downloaded pictures that were already used.
    taken: HashSet<String>,
    pub can: Can,
    /// The index of the projects' own files, where there is one.
    pub index: Option<std::sync::Arc<dyn batriq_core::mind::Index>>,
    pub waits: Waits,
    out: Vec<Do>,
    later: VecDeque<Later>,
    dirty: Dirty,
    closed: bool,
}
impl Rooms {
    pub fn new(root: PathBuf, saved: Saved, can: Can) -> Rooms {
        let mut s = Rooms {
            root,
            set: Settings::read(&saved.settings),
            rooms: IndexMap::new(),
            leaving: IndexMap::new(),
            removed: saved.removed,
            memory: saved.memory,
            skills: saved.skills.with_base(),
            shelf: saved.shelf,
            usage: HashMap::new(),
            models: HashMap::new(),
            blocked: HashMap::new(),
            tired: HashMap::new(),
            tries: HashMap::new(),
            reach: Default::default(),
            here: Default::default(),
            used: saved.used,
            hit: None,
            online: true,
            cuts: HashMap::new(),
            rests: HashMap::new(),
            phone: Default::default(),
            traces: HashMap::new(),
            running: HashSet::new(),
            places: HashMap::new(),
            works: HashMap::new(),
            saving: false,
            pending: HashMap::new(),
            taken: HashSet::new(),
            can,
            index: None,
            waits: Waits::default(),
            out: vec![],
            later: VecDeque::new(),
            dirty: Dirty::default(),
            closed: false,
        };
        // who could not go on before the app was closed still cannot
        s.blocked = s.set.resting.iter().map(|(m, b)| (*m, b.clone())).collect();
        for mut room in saved.rooms {
            wake_up(&mut room, saved.back);
            let id = room.id.clone();
            s.rooms.insert(id.clone(), room);
            s.with(&id, |s, room| s.cut_off(room));
        }
        s.dirty.skills |= s.skills.cut_off();
        // work finished before there was a record
        for id in s.ids() {
            s.with(&id, |s, room| {
                for i in 0..room.tasks.len() {
                    let t = &room.tasks[i];
                    if t.ended.is_some() && !t.goals.is_empty() && !s.skills.past.iter().any(|p| p.id == t.id) {
                        s.experience(room, i);
                    }
                }
            });
        }
        s.settle();
        s
    }
    /// What has to be done outside, in this order.
    pub fn take(&mut self) -> Vec<Do> {
        std::mem::take(&mut self.out)
    }
    pub fn close(&mut self) {
        self.closed = true;
        for id in self.running.clone() {
            self.out.push(Do::Abort(id));
        }
    }

    // ---- reaching a room ----
    pub(crate) fn ids(&self) -> Vec<String> {
        self.rooms.keys().cloned().collect()
    }
    /// Takes the room out while it is worked on. The rest of the council stays within reach, and `all` still counts this one.
    pub(crate) fn with<T>(&mut self, id: &str, f: impl FnOnce(&mut Self, &mut Room) -> T) -> Option<T> {
        let slot = match self.rooms.get_mut(id) {
            Some(r) => r,
            None => self.leaving.get_mut(id)?,
        };
        let mut room = std::mem::take(slot);
        debug_assert_eq!(room.id, id, "a room is taken out once at a time");
        let before = std::mem::replace(&mut self.reach, room.reach);
        let seats = std::mem::replace(&mut self.here, room.seats.clone());
        let out = f(self, &mut room);
        (self.reach, self.here) = (before, seats);
        if let Some(slot) = self.rooms.get_mut(id) {
            *slot = room;
        } else if let Some(slot) = self.leaving.get_mut(id) {
            *slot = room;
        }
        Some(out)
    }
    /// Something the owner does in a room, and everything that follows from it.
    pub(crate) fn go<T>(&mut self, id: &str, f: impl FnOnce(&mut Self, &mut Room) -> Act<T>) -> Told<T> {
        if !self.rooms.contains_key(id) {
            return Err(UserError::new("هذا المجلس غير موجود."));
        }
        let out = self.with(id, f);
        self.settle();
        out.unwrap_or_else(|| Err(broke("no room"))).map_err(|e| {
            e.log();
            e.told()
        })
    }
    pub fn get(&self, id: &str) -> Option<&Room> {
        self.rooms.get(id)
    }
    /// Every room, this one as it is now.
    pub(crate) fn all<'a>(&'a self, room: &'a Room) -> impl Iterator<Item = &'a Room> {
        self.rooms.iter().map(move |(id, r)| if *id == room.id { room } else { r })
    }
    /// Every task of every project: what the members learn from.
    pub(crate) fn past<'a>(&'a self, room: &'a Room) -> Vec<&'a Task> {
        self.all(room).flat_map(|r| &r.tasks).collect()
    }
    pub(crate) fn dir(&self, room: &Room, rest: &str) -> PathBuf {
        self.home(&room.id, rest)
    }
    pub(crate) fn home(&self, id: &str, rest: &str) -> PathBuf {
        // piece by piece: Windows shows one kind of slash
        self.root.join("rooms").join(id).components().chain(Path::new(rest).components()).collect()
    }
    /// Where a turn that reads the internet works: a folder with nothing in it.
    pub(crate) fn empty(&self) -> PathBuf {
        let d = self.root.join("study");
        let _ = std::fs::create_dir_all(&d);
        d
    }

    // ---- saving and telling ----
    pub(crate) fn save(&mut self, room: &mut Room) {
        room.updated = now();
        self.expire(room);
        if !self.dirty.rooms.contains(&room.id) {
            self.dirty.rooms.push(room.id.clone());
        }
    }
    pub(crate) fn say(&self, room: &mut Room, from: Who, text: impl Into<String>, more: Value) {
        let mut m: Message = serde_json::from_value(more).unwrap_or_default();
        m.more.retain(|_, v| !v.is_null());
        room.messages.push(Message { id: fresh(), from: Some(from), text: text.into(), at: now(), ..m });
    }
    /// Does what was left for later, then hands over what has to be saved.
    pub(crate) fn settle(&mut self) {
        // whoever was still writing in a removed room has stopped, and it was saved
        let (running, dirty) = (&self.running, &self.dirty.rooms);
        self.leaving.retain(|id, r| dirty.contains(id) || turns_of(r).any(|q| running.contains(&q.id)));
        let mut most = 10_000;
        while let Some(l) = self.later.pop_front() {
            most -= 1;
            if most == 0 {
                tracing::error!("the next step leads to itself");
                self.later.clear();
                break;
            }
            match l {
                Later::Next(id) => {
                    self.with(&id, |s, r| s.next(r));
                }
                Later::Ended(id) => {
                    self.with(&id, |s, r| {
                        s.next(r);
                        if r.turn.is_none() {
                            s.nudge(r);
                        }
                    });
                }
                Later::Nudge(id) => {
                    if self.with(&id, |s, r| s.nudge(r)).is_none() {
                        // it is gone from the list, and its folder is free for the others
                        self.nudge_all();
                    }
                }
                Later::Failed(id, q, e) => {
                    self.with(&id, |s, r| s.lost(r, &q, e));
                }
            }
        }
        if self.dirty == Dirty::default() {
            return;
        }
        let d = std::mem::take(&mut self.dirty);
        for id in &d.rooms {
            if let Some(r) = self.rooms.get(id).or(self.leaving.get(id)) {
                self.write_readable(r);
            }
        }
        self.out.push(Do::Save(d.clone()));
        if !d.rooms.is_empty() {
            let busy = self.at_work();
            self.out.push(Do::Busy(busy));
        }
        self.out.extend(d.rooms.into_iter().map(Do::Changed));
        if d.settings || d.memory || d.skills || d.shelf || d.removed {
            self.out.push(Do::Changed("home".into()));
        }
    }
    /// A removed room is saved from here once more.
    pub fn saved_room(&self, id: &str) -> Option<&Room> {
        self.rooms.get(id).or(self.leaving.get(id))
    }
    /// Is a member writing now?
    pub fn working(&self) -> bool {
        !self.running.is_empty() || !self.pending.is_empty()
    }
    fn at_work(&self) -> bool {
        self.rooms.values().any(|r| {
            let waits = |t: &Task, within: i64| {
                t.status == TaskState::Paused && t.resume_at.is_some_and(|at| at - now_ms() < within)
            };
            live(r).next().is_some()
                || r.waiting.iter().any(|q| q.member.is_some_and(|m| self.site(m)))
                || match &r.turn {
                    Some(q) => q.status == TurnState::Running,
                    None => {
                        r.waiting.is_empty()
                            && r.tasks.iter().any(|t| t.status == TaskState::Running && !Self::wishes(r, t))
                    }
                }
                || (r.auto && r.tasks.iter().any(|t| waits(t, 360 * MIN)))
                || r.tasks
                    .iter()
                    .any(|t| t.status == TaskState::Paused && t.start_at.is_some_and(|at| at - now_ms() < 720 * MIN))
        })
    }
    /// The records members read, beside the saved state.
    fn write_readable(&self, room: &Room) {
        let team: Vec<Value> = room
            .team
            .iter()
            .map(|m| json!({ "id": m.id(), "name": m.name(), "role": m.card().map_or("", |c| c.role) }))
            .collect();
        let name = |m: Option<Who>| m.map_or("", Who::name);
        let talk = room.messages.iter().map(|m| {
            let image = m.image.as_ref().map_or(String::new(), |i| format!("\n\n![]({i})"));
            format!("## {} · {}\n\n{}{image}\n", name(m.from), m.at, m.text)
        });
        let tasks = room.tasks.iter().map(|t| {
            let req = |r: &batriq_core::model::Req| {
                let file = r.file.as_ref().map_or(String::new(), |f| format!(" ({f})"));
                format!("- [{}] R{}. {}{file}", if r.ok == Some(true) { "x" } else { " " }, r.id, r.text)
            };
            let reqs =
                t.reqs.as_ref().filter(|l| !l.is_empty()).map_or(String::new(), |l| {
                    format!("\n### المتطلبات\n{}\n\n### المهام", join(l.iter().map(req), "\n"))
                });
            let goal = |g: &batriq_core::model::Goal| {
                let file = g.file.as_ref().map_or(String::new(), |f| format!(" ({f})"));
                format!("- [{}] {}: {}{file}", if g.done() { "x" } else { " " }, name(g.member), g.title)
            };
            format!("\n## {}\n{reqs}\n{}\n", t.text, join(t.goals.iter().map(goal), "\n"))
        });
        let pretty = serde_json::to_string_pretty(&json!({ "members": team })).unwrap_or_default();
        for (file, text) in [
            ("team.json", pretty),
            ("conversation.md", format!("# {}\n\n{}", room.title, join(talk, "\n"))),
            ("tasks.md", format!("# مهام {}\n{}", room.title, join(tasks, ""))),
        ] {
            // held by another program for a moment: they are written again with the next change
            if let Err(e) = write(&self.dir(room, file), text.as_bytes()) {
                tracing::warn!("{file}: {e}");
            }
        }
    }
}
/// Closing the app cut some of this off. It is not started again by itself: that would spend the subscription.
fn wake_up(room: &mut Room, back: bool) {
    room.side.clear();
    ship::cut_off(room);
    // the turn that waited for it is gone, and asks again
    room.rights.asks.retain(|w| w.tool.is_empty());
    if let Some(q) = room.turn.take_if(|q| q.status == TurnState::Running)
        && q.kind == Kind::Chat
    {
        room.turn = Some(Turn {
            status: TurnState::Failed, error: "أُغلق التطبيق قبل أن يكتمل الرد.".into(), ..q
        });
    }
    let (busy, auto, now) = (room.turn.is_some(), room.auto, now_ms());
    for t in &mut room.tasks {
        let waited = room.waiting.iter().any(|q| q.task.as_ref() == Some(&t.id) && !q.late);
        if t.status == TaskState::Running && !busy && waited {
            continue; // it was only waiting for the owner
        }
        // written before the app kept what it cut off
        if t.status == TaskState::Paused && t.cut.is_none() && t.why.starts_with("أُغلق التطبيق أثناء العمل")
        {
            t.cut = Some(Cut::Work);
        }
        if let (Some(at), TaskState::Paused) = (t.start_at, t.status) {
            // a time the owner chose still counts
            if at <= now
                && !auto
                && t.turns == 0
                && let Some(next) = batriq_core::when::again(at, &t.repeat, now)
            {
                (t.start_at, t.resume_at) = (Some(next), Some(next));
                t.why = format!("فات موعدها والتطبيق مقفول. موعدها الجاي {}.", batriq_core::when::spoken(next));
            } else if at <= now && !auto {
                t.start_at = None;
                t.why = "فات موعدها والتطبيق مقفول. اضغط أكمل ليبدؤوا الآن.".into();
                t.resume_at = None;
            }
        } else if matches!(t.status, TaskState::Running | TaskState::Queued)
            || (t.status == TaskState::Paused && t.resume_at.is_some())
        {
            let waited = t.status == TaskState::Paused;
            t.status = TaskState::Paused;
            if waited && t.was.is_empty() {
                // what it says about later is not true any more
                t.was = t.why.split(" يكملون وحدهم").next().unwrap_or_default().into();
            }
            t.cut = Some(if waited { Cut::Wait } else { Cut::Work });
            t.why = if waited {
                "أُغلق التطبيق وهم ينتظرون. اضغط أكمل ليتابعوا من حيث توقفوا."
            } else {
                "أُغلق التطبيق أثناء العمل. اضغط أكمل ليتابعوا من حيث توقفوا."
            }
            .into();
            t.resume_at = (auto || back).then_some(now); // handed over, or it came back after a fault: they carry on
        }
    }
}

// ---- small helpers ----
pub(crate) fn fresh() -> String {
    Uuid::new_v4().to_string()
}
pub(crate) fn join(l: impl IntoIterator<Item = String>, sep: &str) -> String {
    l.into_iter().collect::<Vec<_>>().join(sep)
}
/// Each on its own line with a dash.
pub(crate) fn dashes(l: impl IntoIterator<Item = String>) -> String {
    join(l.into_iter().map(|x| format!("- {x}")), "\n")
}
/// The parts that say something.
pub(crate) fn parts(l: impl IntoIterator<Item = Option<String>>, sep: &str) -> String {
    l.into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(sep)
}
pub(crate) fn names(l: &[Who]) -> String {
    l.iter().map(|m| m.name()).collect::<Vec<_>>().join(" و")
}
pub(crate) fn unique<T: PartialEq>(l: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut out = vec![];
    for x in l {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}
/// Only the last `n` stay.
pub(crate) fn keep_last<T>(l: &mut Vec<T>, n: usize) {
    l.drain(..l.len().saturating_sub(n));
}
pub(crate) fn turns_of(room: &Room) -> impl Iterator<Item = &Turn> {
    room.turn.iter().chain(&room.side)
}
/// What runs beside the main turn.
pub(crate) fn live(room: &Room) -> impl Iterator<Item = &Turn> {
    room.side.iter().filter(|q| !q.dropped)
}
/// Everything a program is doing in this room now.
pub(crate) fn at_once(room: &Room) -> impl Iterator<Item = &Turn> {
    turns_of(room).filter(|q| q.status == TurnState::Running && !q.dropped)
}
fn io(p: &Path, e: std::io::Error) -> Bad {
    let held = e.kind() == std::io::ErrorKind::PermissionDenied || matches!(e.raw_os_error(), Some(32 | 33));
    if held { Bad::Held(p.to_path_buf()) } else { Bad::Broke(format!("{}: {e}", p.display())) }
}
pub(crate) fn read(p: &Path) -> Act<Vec<u8>> {
    std::fs::read(p).map_err(|e| io(p, e))
}
pub(crate) fn read_string(p: &Path) -> Act<String> {
    Ok(String::from_utf8_lossy(&read(p)?).into_owned())
}
pub(crate) fn write(p: &Path, b: &[u8]) -> Act {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| io(d, e))?;
    }
    std::fs::write(p, b).map_err(|e| io(p, e))
}
pub(crate) fn copy(from: &Path, to: &Path) -> Act {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d).map_err(|e| io(d, e))?;
    }
    std::fs::copy(from, to).map(|_| ()).map_err(|e| io(to, e))
}
pub(crate) fn delete(p: &Path) -> Act {
    match std::fs::remove_file(p) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(p, e)),
        _ => Ok(()),
    }
}
/// A path inside the project as part of a file name.
pub(crate) fn flat_name(file: &str) -> String {
    file.replace('/', "__")
}
/// The first letters of an identifier, for a file name.
pub(crate) fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}
