//! What the owner sees and sets: the settings, the project list, the notes, and what may never be changed.
use crate::*;
use batriq_core::answers::{Ban, paths};
use batriq_core::context::{Before, Context, Decision, Open, Problem, Wrote, context_of, context_text};
use batriq_core::errors::need;
use batriq_core::memory::Note;
use batriq_core::model::{Chat, DevMark, Goal, Hint, Limit};
use batriq_core::project::{folder_problem, has, inside, list_files, picture, safe_name, safe_picture};
use batriq_core::text::{Find, brief, head};
use batriq_core::when::Hours;

use batriq_core::{clock, re};
use batriq_system::dev::{Dev, dev_of};
use serde::{Deserialize, Serialize};

pub const FLOORS: [u32; 5] = [0, 10, 20, 30, 50];

/// How a member is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// The program on this computer, with the owner's own account.
    Account,
    /// His website.
    Browser,
}
/// Another account of his for a member's program, by the name he gave it. Its sign-in is in a folder of its own, made by that program.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Seat {
    pub id: String,
    pub who: Who,
    pub name: String,
}
/// A model on this computer that finds by meaning: whose it is, and its name there.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Sense {
    pub link: String,
    pub model: String,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub v: u32,
    pub modes: IndexMap<Who, Mode>,
    /// Who works on his website by himself, through the browser extension.
    pub sites: IndexMap<Who, bool>,
    /// Pictures by the program on this computer too.
    pub paint: bool,
    /// The members' programs may do anything on this computer.
    pub full: bool,
    pub welcomed: bool,
    pub window: bool,
    /// They look things up before they plan.
    pub study: bool,
    /// Members stop when this much of a subscription is left.
    pub floor: u32,
    /// Nothing leaves this computer.
    pub local: bool,
    /// Passwords and keys are taken out of what members are sent.
    pub hide: bool,
    /// A copy of the records once a week instead of every day, and how many of them stay.
    pub weekly: bool,
    pub copies: u32,
    /// When power is saved: on the battery, always, or never.
    pub power: Power,
    /// When they may work.
    pub hours: Hours,
    pub choice: IndexMap<Who, String>,
    /// Models beside the subscriptions. Their keys are kept elsewhere.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<batriq_core::link::Link>,
    /// Who of them sits in a member's place all the time, and who is asked in turn when a member cannot go on.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub seats: IndexMap<Who, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub standby: Vec<String>,
    /// The one that does light pieces of work.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sense: Option<Sense>,
    /// His other accounts, and which one each member works with. He changes it himself: nothing goes to another account when one is used up.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub accounts: Vec<Seat>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub account: IndexMap<Who, String>,
    /// For all the projects together.
    pub budget: batriq_core::usage::Budget,
    /// Ways of working he kept.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<batriq_core::model::Frame>,
    /// Specialists he wrote, and teams of them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub staff: Vec<batriq_core::staff::Staff>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub crews: Vec<batriq_core::staff::Crew>,
    /// Tools he added, and ways to begin that he keeps.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hub: Vec<batriq_core::hub::Source>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub templates: Vec<batriq_core::hub::Template>,
    /// Ways of handing a project over that he keeps.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<batriq_core::drive::Preset>,
    /// He lets his phones reach this computer over his own network, and which ones he let in.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub phone: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub phones: Vec<batriq_core::phone::Device>,
    /// Who cannot go on for now, kept so that a restart does not forget it.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub resting: IndexMap<Who, Block>,
    /// Whose pictures are used up, and until when. He goes on with everything else.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub dry: IndexMap<Who, i64>,
}
impl Default for Settings {
    fn default() -> Settings {
        Settings {
            v: 2,
            modes: [(Who::Claude, Mode::Account), (Who::Chatgpt, Mode::Browser), (Who::Gemini, Mode::Browser)].into(),
            sites: IndexMap::new(),
            paint: false,
            full: false,
            welcomed: false,
            window: false,
            study: true,
            floor: 0,
            local: false,
            hide: true,
            weekly: false,
            copies: 7,
            power: Power::Battery,
            hours: Hours::default(),
            choice: IndexMap::new(),
            links: vec![],
            seats: IndexMap::new(),
            standby: vec![],
            light: None,
            sense: None,
            accounts: vec![],
            account: IndexMap::new(),
            budget: Default::default(),
            frames: vec![],
            staff: vec![],
            crews: vec![],
            hub: vec![],
            templates: vec![],
            presets: vec![],
            phone: false,
            phones: vec![],
            resting: IndexMap::new(),
            dry: IndexMap::new(),
        }
    }
}
impl Settings {
    /// Whatever cannot be read stays as at a first start.
    pub fn read(v: &Value) -> Settings {
        let mut s = Settings::default();
        if v["v"] != 2 {
            return s;
        }
        let on = |k: &str| v[k] == true;
        (s.paint, s.full, s.welcomed, s.window) = (on("paint"), on("full"), on("welcomed"), on("window"));
        s.study = v["study"] != false;
        s.phone = on("phone");
        s.phones = serde_json::from_value(v["phones"].clone()).unwrap_or_default();
        (s.local, s.hide) = (on("local"), v["hide"] != false);
        s.weekly = on("weekly");
        s.frames = serde_json::from_value(v["frames"].clone()).unwrap_or_default();
        s.staff = serde_json::from_value(v["staff"].clone()).unwrap_or_default();
        s.hub = serde_json::from_value(v["hub"].clone()).unwrap_or_default();
        s.templates = serde_json::from_value(v["templates"].clone()).unwrap_or_default();
        s.presets = serde_json::from_value(v["presets"].clone()).unwrap_or_default();
        s.crews = serde_json::from_value(v["crews"].clone()).unwrap_or_default();
        s.hours = serde_json::from_value(v["hours"].clone()).unwrap_or_default();
        s.links = serde_json::from_value(v["links"].clone()).unwrap_or_default();
        s.standby = serde_json::from_value(v["standby"].clone()).unwrap_or_default();
        s.seats = serde_json::from_value(v["seats"].clone()).unwrap_or_default();
        s.accounts = serde_json::from_value(v["accounts"].clone()).unwrap_or_default();
        s.account = serde_json::from_value(v["account"].clone()).unwrap_or_default();
        s.sense = serde_json::from_value(v["sense"].clone()).ok();
        s.light = v["light"].as_str().map(String::from);
        s.budget = serde_json::from_value(v["budget"].clone()).unwrap_or_default();
        s.power = serde_json::from_value(v["power"].clone()).unwrap_or_default();
        s.copies = v["copies"].as_u64().and_then(|n| COPIES.into_iter().find(|c| u64::from(*c) == n)).unwrap_or(7);
        s.floor = v["floor"].as_u64().and_then(|n| FLOORS.into_iter().find(|f| u64::from(*f) == n)).unwrap_or(0);
        for m in Who::MEMBERS {
            if v["sites"][m.id()] == true {
                s.sites.insert(m, true);
            }
            if let Some(id) = v["choice"][m.id()].as_str() {
                s.choice.insert(m, id.into());
            }
            if let Ok(b) = serde_json::from_value::<Block>(v["resting"][m.id()].clone())
                && b.until > now_ms()
            {
                s.resting.insert(m, b);
            }
            if let Some(at) = v["dry"][m.id()].as_i64().filter(|at| *at > now_ms()) {
                s.dry.insert(m, at);
            }
            if let Ok(mode) = serde_json::from_value(v["modes"][m.id()].clone()) {
                s.modes.insert(m, mode);
            }
        }
        s
    }
    pub fn account(&self, m: Who) -> bool {
        self.modes.get(&m) == Some(&Mode::Account)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Power {
    #[default]
    Battery,
    Always,
    Never,
}
/// The settings about how they work that may go to another computer.
const CARRIED: [&str; 7] = ["study", "weekly", "copies", "floor", "power", "hours", "budget"];
/// How many copies of the records may stay.
pub const COPIES: [u32; 3] = [7, 14, 30];

/// How a project stands, in one word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Standing {
    /// Something waits for the owner.
    Yours,
    Working,
    Scheduled,
    /// A subscription has to be renewed first.
    Renewal,
    Quiet,
}
/// What the project list shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Glance {
    pub id: String,
    pub title: String,
    pub folder: Option<String>,
    pub state: Standing,
    pub done: usize,
    pub total: usize,
    pub threads: Vec<(Option<Who>, bool)>,
    /// A picture the team made.
    pub cover: Option<String>,
    /// What it needs from the owner.
    pub need: String,
    /// It only stopped: nothing is asked of him but to go on.
    pub paused: bool,
    /// When it begins or goes on by itself.
    pub next: Option<i64>,
    /// To search in.
    pub words: String,
    pub created: String,
    /// When something last changed in it.
    pub updated: String,
    pub tags: Vec<String>,
    pub archived: bool,
    /// It waits for a task of his to be done.
    pub after: bool,
    /// The last thing was only a talk or a review, and it is over.
    pub spoken: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DevState {
    pub command: &'static str,
    pub on: bool,
    /// It was allowed, and what decides the command changed since.
    pub changed: bool,
    pub can: bool,
    pub full: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileCard {
    pub file: String,
    pub is_new: bool,
    pub by: Option<Who>,
    pub title: String,
}
/// The last version that worked, when there is something to go back from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GoodAt {
    pub at: String,
    pub kind: String,
    pub files: usize,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct About {
    pub limits: Vec<Limit>,
    pub decisions: Vec<Decision>,
    pub problems: Vec<Problem>,
    pub open: Vec<Open>,
    pub met: usize,
    pub files: Vec<Wrote>,
    pub tasks: Vec<Before>,
}
/// What is worked out about a room when it is opened, beside what is saved of it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub paces: IndexMap<String, Value>,
    pub good: Option<GoodAt>,
    pub files: Vec<FileCard>,
    /// The page that shows the result, if this team made one.
    pub page: Option<String>,
    pub dev: Option<DevState>,
    pub tests: Option<crate::lab::TestsState>,
    pub context: About,
    /// They have looked for more to do as often as they may.
    pub over: bool,
    /// Another chat of this project is at work.
    pub shared: bool,
    pub now: Now,
}
/// Can this team go on at this moment? The buttons and the words both come from here.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Now {
    pub can: bool,
    /// Nobody can, but somebody only said so himself: he may be asked again.
    pub again: bool,
    /// When the first of them is back or is asked again, or 0.
    pub back: i64,
    /// His program told that time.
    pub known: bool,
    /// The whole computer is without internet.
    pub cut: bool,
}
/// Why a member cannot be used now.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Out {
    pub until: i64,
    pub cause: Cause,
    pub known: bool,
    /// Asking him again would not help: his program's own count says so.
    pub sure: bool,
}
pub struct Notes {
    pub prefs: Vec<Note>,
    /// Each project's key, the newest room of it, and its notes.
    pub projects: Vec<(String, String, Vec<Note>)>,
    /// What the teams suggest remembering, with the room and its title.
    pub hints: Vec<(String, String, Hint)>,
    pub members: Vec<(Who, Vec<Note>)>,
}

fn html(f: &str) -> bool {
    re!(r"\.html?$", "i").is(f)
}
/// The title without the number of the chat.
pub(crate) fn name(room: &Room) -> String {
    re!(r" · (شات|فرع) \d+$").swap(&room.title, "")
}
pub(crate) fn asking(room: &Room, t: &Task) -> bool {
    t.status == TaskState::Running
        && !t.questions.is_empty()
        && t.answered.is_none()
        && !t.solo
        && !room.auto
        && t.ask_until.is_some_and(|at| at > now_ms())
}
fn late<T: Clone>(l: &[T], n: usize) -> Vec<T> {
    l.iter().rev().take(n).cloned().collect()
}

impl Rooms {
    // ---- where things are ----
    /// Which project a room belongs to.
    pub(crate) fn at(&self, room: &Room) -> String {
        self.place(room).to_string_lossy().to_lowercase()
    }
    pub(crate) fn place(&self, room: &Room) -> PathBuf {
        room.folder.as_ref().map_or_else(|| self.dir(room, "output"), PathBuf::from)
    }
    /// Where accepted work goes.
    pub(crate) fn base(&self, room: &Room) -> Told<PathBuf> {
        if let Some(f) = &room.folder {
            need(folder_problem(f).is_none(), &format!("مجلد المشروع غير متاح: {f}"))?;
        }
        Ok(self.place(room))
    }
    /// What this team wrote and is still there.
    pub(crate) fn outputs(&self, room: &Room) -> Vec<String> {
        let at = self.place(room);
        if !at.exists() {
            return vec![];
        }
        unique(room.made.iter().map(|m| &m.file)).into_iter().filter(|f| has(&at, f)).cloned().collect()
    }
    fn page(&self, room: &Room) -> Option<String> {
        if self.dev_state(room).is_some_and(|d| d.on) {
            return None;
        }
        let key = |f: &String| (!re!(r"(^|\/)index\.html?$", "i").is(f), f.matches('/').count());
        self.outputs(room).into_iter().filter(|f| html(f)).min_by_key(key)
    }
    /// Every page this team made, the main one first.
    pub(crate) fn pages(&self, room: &Room) -> Vec<String> {
        if self.dev_state(room).is_some_and(|d| d.on) {
            return vec!["index.html".into()];
        }
        let first = self.page(room);
        let rest = self.outputs(room).into_iter().filter(|f| html(f) && Some(f) != first.as_ref());
        first.iter().cloned().chain(rest).collect()
    }
    pub fn page_path(&self, id: &str) -> Told<PathBuf> {
        let room = self.get(id).ok_or_else(|| UserError::new(GONE))?;
        let page = self.page(room).ok_or_else(|| UserError::new("لا توجد صفحة لمعاينتها بعد."))?;
        inside(&self.base(room)?, &page).ok_or_else(|| UserError::new("لا توجد صفحة لمعاينتها بعد."))
    }
    /// The folder his project is written in.
    pub fn folder_of(&self, id: &str) -> Told<PathBuf> {
        self.base(self.get(id).ok_or_else(|| UserError::new(GONE))?)
    }
    /// Where drafts and earlier copies are kept.
    pub fn records_of(&self, id: &str) -> Told<PathBuf> {
        Ok(self.dir(self.get(id).ok_or_else(|| UserError::new(GONE))?, "drafts"))
    }
    /// A file of a room by the name its records use: `output/`, `assets/` or `drafts/` first. None for anything else.
    pub fn file_of(&self, id: &str, name: &str) -> Option<PathBuf> {
        let room = self.get(id)?;
        let (kind, rest) = name.split_once('/')?;
        let root = match kind {
            "output" => self.base(room).ok()?,
            "assets" | "drafts" => self.dir(room, kind),
            _ => return None,
        };
        let clean = safe_name(rest).or_else(|| safe_picture(rest)).filter(|n| n == rest)?;
        inside(&root, &clean).filter(|f| f.is_file())
    }
    /// The names of the project's files, for «@».
    pub fn names_of(&self, id: &str) -> Vec<String> {
        self.folder_of(id).map(|f| list_files(&f, 2000)).unwrap_or_default()
    }
    fn dev(&self, room: &Room) -> Option<Dev> {
        room.folder.as_ref().map(Path::new).filter(|f| f.exists()).and_then(dev_of)
    }
    /// A project that needs a command to be seen: may it be run? None when it is not such a project.
    pub(crate) fn dev_state(&self, room: &Room) -> Option<DevState> {
        let d = self.dev(room);
        if d.is_none() && room.dev.is_none() {
            return None;
        }
        let full = self.rule_of(room, Who::App, batriq_core::model::Op::Commands) == batriq_core::model::Rule::Allow;
        let same = d.is_some() && room.dev.as_ref().map(|x| &x.mark) == d.as_ref().map(|d| &d.mark);
        Some(DevState {
            command: d.as_ref().map_or("npm run dev", |d| d.command),
            on: d.is_some() && !room.rights.shut && (full || same),
            changed: !full && room.dev.is_some() && !same,
            // a server has to be reached from outside, and nothing reaches what is shut in
            can: d.is_some() && !room.rights.shut,
            full,
        })
    }
    pub fn allow_dev(&mut self, id: &str, on: bool) -> Told<()> {
        self.go(id, |s, room| {
            need(!on || !room.rights.shut, "المشروع في الوضع المعزول، وخادمه ما يشتغل داخل العزل. صفحاته تنفتح كملفات فقط.")?;
            let d = if on { dev_of(&s.base(room)?) } else { None };
            need(!on || d.is_some(), "هذا المشروع لا يعمل بأمر بسيط مثل npm run dev أو npm start، فلا أستطيع تشغيله.")?;
            let text = match &d {
                Some(d) if d.command == "npm start" => "سمحت بتشغيل خادم المشروع وقت التجربة فقط، على نسخة مؤقتة لا يقرأ ولا يكتب خارجها. إن تغيّر package.json أطلب إذنك من جديد.",
                Some(_) => "سمحت بتشغيل npm run dev لهذا المشروع، وقت التجربة فقط. إن تغيّر package.json أو إعدادات vite أطلب إذنك من جديد.",
                None => "ألغيت السماح بتشغيل هذا المشروع.",
            };
            room.dev = d.map(|d| DevMark { mark: d.mark, at: now(), ..Default::default() });
            s.say(room, Who::App, text, Value::Null);
            s.save(room);
            Ok(())
        })
    }

    // ---- what the owner sees ----
    pub fn view(&self, id: &str) -> Option<View> {
        let room = self.get(id)?;
        let file = |file: String| {
            let mut of = room.made.iter().filter(|m| m.file == file);
            let first = of.next();
            let last = of.next_back().or(first);
            FileCard {
                is_new: first.is_none_or(|m| m.backup.is_none()),
                by: last.and_then(|m| m.by),
                title: last.map(|m| m.title.clone()).unwrap_or_default(),
                file,
            }
        };
        Some(View {
            paces: room.tasks.iter().filter_map(|t| Some((t.id.clone(), clock::pace(t, now_ms())?))).collect(),
            good: self.good_at(room),
            files: self.outputs(room).into_iter().map(file).collect(),
            page: self.page(room),
            dev: self.dev_state(room),
            tests: self.tests_state(room),
            context: self.about(room),
            over: room.auto && room.rounds >= ROUNDS,
            shared: self.busy(room),
            now: self.now_in(room),
        })
    }
    pub fn list(&self) -> Vec<Glance> {
        let mut l: Vec<&Room> = self.rooms.values().collect();
        l.sort_by(|a, b| b.updated.cmp(&a.updated));
        l.into_iter().map(|r| self.glance(r)).collect()
    }
    pub(crate) fn glance(&self, r: &Room) -> Glance {
        use TaskState::*;
        let is = |t: &&Task, l: &[TaskState]| l.contains(&t.status);
        let t = r.tasks.iter().find(|t| is(t, &[Running]));
        let t = t.or_else(|| r.tasks.iter().find(|t| is(t, &[Approve, Paused, Queued]))).or(r.tasks.last());
        let goals: &[Goal] = t.map_or(&[], |t| &t.goals);
        let q = r.waiting.iter().find(|q| !q.late);
        let failed = r.turn.as_ref().is_some_and(|q| q.status == TurnState::Failed);
        let need = if t.is_some_and(|t| asking(r, t)) {
            "عندهم سؤال لك قبل ما يبدؤون".to_string()
        } else if let Some(w) =
            r.rights.asks.first().filter(|w| !w.tool.is_empty() || r.tasks.iter().any(|t| Self::wishes(r, t)))
        {
            format!("{} ينتظر إذنك", w.member.map_or("", Who::name))
        } else if let Some(x) = r.clashes.first() {
            format!("{} تغيّر من جهتين، والقرار لك", x.file)
        } else if let Some(q) = q {
            let g = r.tasks.iter().flat_map(|t| &t.goals).find(|g| Some(&g.id) == q.goal.as_ref());
            format!("{} ({})", g.map_or("رد من الموقع", |g| &g.title), q.member.map_or("", Who::name))
        } else if failed {
            "رد ما وصل".into()
        } else {
            match t {
                Some(t) if t.status == Approve => "الخطة تنتظر موافقتك".into(),
                Some(t) if t.status == Attention => "انتهوا، وفيه شيء يحتاج نظرك".into(),
                Some(t) if t.status == Paused && t.resume_at.is_none() => t.why.clone(),
                Some(t) if t.status == Queued && t.after.is_some() => t.why.clone(),
                _ => String::new(),
            }
        };
        let mut paused = r.tasks.iter().filter(|t| t.status == Paused).peekable();
        let state = if r.waiting.iter().any(|q| !q.late || r.turn.is_none())
            || r.tasks.iter().any(|t| asking(r, t) || Self::wishes(r, t))
            || r.rights.asks.iter().any(|w| !w.tool.is_empty())
            || !r.clashes.is_empty()
        {
            Standing::Yours
        } else if r.turn.as_ref().is_some_and(|q| q.status == TurnState::Running) || live(r).next().is_some() {
            Standing::Working
        } else if failed
            || r.tasks.iter().any(|t| is(&t, &[Approve, Attention]) || (t.status == Paused && t.resume_at.is_none()))
        {
            Standing::Yours
        } else if paused.peek().is_some() {
            if paused.any(|t| t.start_at.is_some()) { Standing::Scheduled } else { Standing::Renewal }
        } else if r.tasks.iter().any(|t| t.status == Queued && t.after.is_some()) {
            Standing::Scheduled
        } else {
            Standing::Quiet
        };
        let still =
            !failed && q.is_none() && t.is_some_and(|t| t.status == Paused && t.resume_at.is_none() && !asking(r, t));
        let at = self.place(r);
        let titles =
            r.tasks.iter().flat_map(|t| [head(&t.text, 2000)].into_iter().chain(t.goals.iter().map(|g| &*g.title)));
        let words: Vec<&str> = [&*r.title, r.folder.as_deref().unwrap_or("")].into_iter().chain(titles).collect();
        Glance {
            id: r.id.clone(),
            title: r.title.clone(),
            folder: r.folder.clone(),
            state,
            done: goals.iter().filter(|g| g.done()).count(),
            total: goals.len(),
            threads: goals.iter().map(|g| (g.by.or(g.member), g.done())).collect(),
            cover: r.made.iter().rev().find(|m| picture(&m.file) && has(&at, &m.file)).map(|m| m.file.clone()),
            need,
            paused: state == Standing::Yours && still,
            next: r.tasks.iter().filter(|t| t.status == Paused).filter_map(|t| t.start_at.or(t.resume_at)).min(),
            words: head(&words.join("\n"), 20_000).into(),
            created: r.created.clone(),
            updated: r.updated.clone(),
            tags: r.tags.clone(),
            archived: r.archived,
            spoken: t.is_some_and(|t| t.status == Done && !t.mode.is_empty()),
            after: r.tasks.iter().any(|t| t.status == TaskState::Queued && t.after.is_some()),
        }
    }

    // ---- the settings ----
    pub(crate) fn keep_settings(&mut self) {
        self.dirty.settings = true;
    }
    pub fn set_study(&mut self, on: bool) {
        self.set.study = on;
        self.keep_settings();
        self.settle();
    }
    pub fn set_window(&mut self, on: bool) {
        self.set.window = on;
        self.keep_settings();
        self.settle();
    }
    /// The first start is over: the owner has chosen who works with them.
    pub fn welcome(&mut self) {
        self.set.welcomed = true;
        self.keep_settings();
        self.settle();
    }
    /// `alone`: on his website, and the browser extension carries the messages instead of the owner.
    pub fn set_mode(&mut self, m: Who, mode: Mode, alone: bool) -> Told<()> {
        need(m.member(), UNKNOWN)?;
        let site = mode == Mode::Browser && alone;
        let same = self.set.modes.insert(m, mode) == Some(mode) && self.set.sites.contains_key(&m) == site;
        if site {
            self.set.sites.insert(m, true);
        } else {
            self.set.sites.shift_remove(&m);
        }
        // another way to him has its own limits
        if !same {
            self.awake(m);
        }
        self.keep_settings();
        for id in self.ids() {
            self.with(&id, |s, room| {
                if !room.waiting.iter().any(|q| q.member == Some(m)) {
                    return;
                }
                let account = mode == Mode::Account;
                if account {
                    let his = room.waiting.iter().filter(|q| q.member == Some(m) && q.kind == Kind::Chat);
                    room.chat.extend(his.map(|q| Chat {
                        member: Some(m),
                        image: q.image.clone(),
                        ask: q.ask.clone(),
                        back: q.back,
                        ..Default::default()
                    }));
                }
                room.waiting.retain(|q| q.member != Some(m) || (q.kind == Kind::Chat && !account));
                s.save(room);
                s.next(room);
            });
        }
        self.settle();
        Ok(())
    }
    pub(crate) fn offered(&self, m: Who, id: &str) -> bool {
        self.models.get(&m).is_none_or(|l| l.iter().any(|x| x.id == id && x.id != "default"))
    }
    /// A model the owner chose, by its id in the list the member's own program gave.
    /// "auto" in a project means: whatever the team's setting says, this project lets the member choose.
    pub fn set_model(&mut self, m: Who, id: Option<&str>, room: Option<&str>) -> Told<()> {
        need(m.member(), UNKNOWN)?;
        let id = id.filter(|x| !x.is_empty());
        let good =
            id.is_none_or(|x| (room.is_some() && x == "auto") || (self.models.contains_key(&m) && self.offered(m, x)));
        need(good, "هذا الموديل غير موجود في قائمة برنامجه الآن.")?;
        let put = |l: &mut IndexMap<Who, String>| match id {
            Some(x) => drop(l.insert(m, x.into())),
            None => drop(l.shift_remove(&m)),
        };
        if let Some(room) = room {
            return self.go(room, |s, room| {
                put(&mut room.models);
                s.save(room);
                Ok(())
            });
        }
        put(&mut self.set.choice);
        self.keep_settings();
        self.settle();
        Ok(())
    }
    /// The model he works with when no project says otherwise.
    pub fn choice_of(&self, m: Who) -> Option<String> {
        self.model_for(&Room::default(), m)
    }
    /// His subscription ran out, or his sign-in did: the others go on meanwhile.
    pub fn rest(&mut self, m: Who, ms: i64, why: &str, cause: Cause) {
        self.out(m, Block { until: now_ms() + ms, why: why.into(), cause, known: false });
        self.settle();
    }
    pub(crate) fn out(&mut self, m: Who, b: Block) {
        self.set.resting.insert(m, b.clone());
        self.blocked.insert(m, b);
        self.dirty.settings = true;
    }
    pub(crate) fn awake(&mut self, m: Who) {
        self.blocked.remove(&m);
        self.dirty.settings |= self.set.resting.shift_remove(&m).is_some();
    }
    /// He says: ask all of them again.
    pub(crate) fn all_awake(&mut self) {
        self.blocked.clear();
        self.tired.clear();
        self.tries.clear();
        self.dirty.settings |= !self.set.resting.is_empty() || !self.set.dry.is_empty();
        self.set.resting.clear();
        self.set.dry.clear();
    }
    // ---- his accounts ----
    pub fn add_account(&mut self, who: Who, name: &str) -> Told<String> {
        let name = batriq_core::text::brief(name, 40);
        need(!name.is_empty(), "اكتب اسماً للحساب.")?;
        need(self.set.accounts.len() < 20, "عندك حسابات كثيرة. احذف منها أولاً.")?;
        need(!self.set.accounts.iter().any(|a| a.who == who && a.name == name), "عندك حساب بهذا الاسم.")?;
        let id = crate::fresh();
        self.set.accounts.push(Seat { id: id.clone(), who, name });
        self.keep_settings();
        self.settle();
        Ok(id)
    }
    /// None: the one the program itself uses.
    pub fn use_account(&mut self, who: Who, id: Option<&str>) -> Told<()> {
        match id {
            Some(id) => {
                need(self.set.accounts.iter().any(|a| a.id == id && a.who == who), "هذا الحساب غير موجود.")?;
                self.set.account.insert(who, id.into());
            }
            None => {
                self.set.account.shift_remove(&who);
            }
        }
        self.keep_settings();
        self.settle();
        Ok(())
    }
    pub fn drop_account(&mut self, id: &str) {
        self.set.accounts.retain(|a| a.id != id);
        self.set.account.retain(|_, x| x != id);
        self.keep_settings();
        self.settle();
    }
    /// He signed in again, or his website answers again: whatever waited for that goes on at once.
    pub fn back_to_work(&mut self, m: Who) {
        self.awake(m);
        for id in self.ids() {
            self.with(&id, |s, room| {
                for t in room.tasks.iter_mut().filter(|t| t.status == TaskState::Paused && t.held) {
                    t.resume_at = t.resume_at.map(|_| now_ms());
                }
                s.next(room);
            });
        }
        self.wake();
        self.settle();
    }
    /// None: the member's own default. A model that left the list is not asked for.
    pub(crate) fn model_for(&self, room: &Room, m: Who) -> Option<String> {
        let id = room.models.get(&m).or(self.set.choice.get(&m))?;
        (id != "auto" && self.offered(m, id)).then(|| id.clone())
    }
    /// Pictures by the program on this computer, or from the website.
    pub fn set_paint(&mut self, on: bool) {
        self.set.paint = on;
        self.keep_settings();
        for id in self.ids().into_iter().filter(|_| on) {
            self.with(&id, |s, room| {
                let mut moved = false;
                for q in room.waiting.clone().iter().filter(|q| q.kind == Kind::Draw) {
                    let (Some(t), Some(g)) = turns::whose(room, q) else { continue };
                    room.tasks[t].goals[g].site = false;
                    if !s.painters(room, Some(&room.tasks[t].goals[g])).is_empty() {
                        s.over(room, &q.id);
                        moved = true;
                    }
                }
                if moved {
                    s.save(room);
                    s.next(room);
                }
            });
        }
        self.settle();
    }
    /// The owner lets the members' programs do anything on this computer, or takes it back. It never turns itself on.
    pub fn set_full(&mut self, on: bool) {
        self.set.full = on;
        self.keep_settings();
        if !on {
            // taken back means now
            let l: Vec<String> = self
                .rooms
                .values()
                .filter(|r| !r.auto)
                .flat_map(at_once)
                .filter(|q| q.full)
                .map(|q| q.id.clone())
                .collect();
            l.iter().for_each(|id| self.abort(id));
        }
        self.settle();
    }
    /// Members stop when this much of a subscription is left, so the owner finds something for himself.
    pub fn set_power(&mut self, p: Power) {
        self.set.power = p;
        self.keep_settings();
        self.settle();
    }
    /// Outside of them nothing new begins, whatever he pressed before.
    pub fn set_hours(&mut self, h: Hours) -> Told<()> {
        need(h.from < 1440 && h.to < 1440, UNKNOWN)?;
        self.set.hours = h;
        self.keep_settings();
        // they look again at what stopped for the hours before
        for t in self.rooms.values_mut().flat_map(|r| &mut r.tasks) {
            if t.status == TaskState::Paused && t.shut {
                (t.start_at, t.resume_at) = (t.start_at.map(|_| now_ms()), Some(now_ms()));
            }
        }
        self.wake();
        self.settle();
        Ok(())
    }
    /// The computer is on the internet again, or lost it.
    pub fn set_online(&mut self, on: bool) {
        if on == self.online {
            return;
        }
        self.online = on;
        self.dirty.rooms.extend(self.ids());
        self.dirty.rooms.dedup();
        if on {
            let l: Vec<Who> = self.blocked.iter().filter(|(_, b)| b.cause == Cause::Net).map(|(m, _)| *m).collect();
            self.cuts.clear();
            // all of them are back before anything goes on, or the first one would be given what is another's
            l.iter().for_each(|m| self.awake(*m));
            l.into_iter().for_each(|m| self.back_to_work(m));
        }
        self.settle();
    }
    /// What a file of settings may hold of these. Whatever lets somebody do more, or holds a key or a device, is not in it.
    pub fn work_settings(&self) -> serde_json::Map<String, Value> {
        let all = serde_json::to_value(&self.set).unwrap_or_default();
        let base = serde_json::to_value(Settings::default()).unwrap_or_default();
        CARRIED.into_iter().filter(|k| all[*k] != base[*k]).map(|k| (k.to_string(), all[k].clone())).collect()
    }
    /// Takes them from a file. What is not in it goes back to how it came; what cannot be read is left out.
    pub fn use_work_settings(&mut self, v: &Value) -> Told<()> {
        let mut all = serde_json::to_value(&self.set).unwrap_or_default();
        for k in CARRIED {
            all[k] = v[k].clone();
        }
        let new = Settings::read(&all);
        (self.set.study, self.set.weekly, self.set.copies, self.set.floor) =
            (new.study, new.weekly, new.copies, new.floor);
        (self.set.power, self.set.hours, self.set.budget) = (new.power, new.hours, new.budget);
        self.keep_settings();
        self.settle();
        Ok(())
    }
    pub fn set_copies(&mut self, weekly: bool, n: u32) -> Told<()> {
        need(COPIES.contains(&n), UNKNOWN)?;
        (self.set.weekly, self.set.copies) = (weekly, n);
        self.keep_settings();
        self.settle();
        Ok(())
    }
    pub fn set_floor(&mut self, n: u32) -> Told<()> {
        need(FLOORS.contains(&n), UNKNOWN)?;
        self.set.floor = n;
        self.keep_settings();
        // they look again at what they may use
        for t in self.rooms.values_mut().flat_map(|r| &mut r.tasks) {
            if t.status == TaskState::Paused && t.held && t.resume_at.is_some() {
                t.resume_at = Some(now_ms());
            }
        }
        self.wake();
        self.settle();
        Ok(())
    }

    // ---- what they remember ----
    /// What he is told every time: what all are told, what is about this project, and what is for him alone.
    pub(crate) fn notes(&self, room: &Room, who: Option<Who>) -> Vec<String> {
        let own = who.map(|w| format!("@{}", w.id()));
        let l = self.memory.list(None).iter().chain(self.memory.list(Some(&self.at(room))));
        let l = l.chain(own.iter().flat_map(|k| self.memory.list(Some(k))));
        l.map(|n| n.text.clone()).collect()
    }
    pub fn recall(&self) -> Notes {
        let mut seen: IndexMap<String, String> = IndexMap::new();
        for r in self.rooms.values() {
            seen.entry(self.at(r)).or_insert_with(|| r.id.clone());
        }
        let hint = |r: &Room, h: &Hint| (r.id.clone(), r.title.clone(), h.clone());
        Notes {
            prefs: self.memory.list(None).to_vec(),
            projects: seen.into_iter().map(|(k, t)| (k.clone(), t, self.memory.list(Some(&k)).to_vec())).collect(),
            hints: self.rooms.values().flat_map(|r| r.hints.iter().map(|h| hint(r, h))).collect(),
            members: Who::MEMBERS.map(|m| (m, self.memory.list(Some(&format!("@{}", m.id()))).to_vec())).to_vec(),
        }
    }
    pub(crate) fn noted(&mut self, r: Result<(), String>) -> Told<()> {
        r.map_err(UserError::new)?;
        self.dirty.memory = true;
        self.settle();
        Ok(())
    }
    fn known_place(&self, key: Option<&str>) -> Told<()> {
        let known = key.is_none_or(|k| {
            batriq_core::memory::of_member(k).is_some() || self.rooms.values().any(|r| self.at(r) == k)
        });
        need(known, "هذا المشروع غير موجود.")
    }
    pub fn remember(&mut self, key: Option<&str>, text: &str) -> Told<()> {
        self.known_place(key)?;
        let r = self.memory.add(key, text);
        self.noted(r)
    }
    pub fn edit_note(&mut self, key: Option<&str>, id: &str, text: &str) -> Told<()> {
        self.known_place(key)?;
        let r = self.memory.edit(key, id, text);
        self.noted(r)
    }
    pub fn drop_note(&mut self, key: Option<&str>, id: &str) -> Told<()> {
        self.known_place(key)?;
        self.memory.remove(key, id);
        self.noted(Ok(()))
    }
    /// What the team suggested remembering: only the owner's yes puts it in their notes.
    pub fn hint(&mut self, id: &str, hint: &str, yes: bool) -> Told<()> {
        self.go(id, |s, room| {
            let at = room.hints.iter().position(|h| h.id == hint);
            let at = at.ok_or_else(|| UserError::new("هذا الاقتراح غير موجود."))?;
            if yes {
                let h = &room.hints[at];
                let key = (!h.all).then(|| s.at(room));
                s.memory.add_from(key.as_deref(), &h.text, "team").map_err(UserError::new)?;
                s.dirty.memory = true;
            }
            room.hints.remove(at);
            s.save(room);
            Ok(())
        })
    }

    // ---- what they know about the project ----
    /// Every chat of this project, oldest first.
    pub(crate) fn chats<'a>(&'a self, room: &'a Room) -> Vec<&'a Room> {
        let at = self.at(room);
        let mut l: Vec<&Room> = self.all(room).filter(|r| self.at(r) == at).collect();
        l.sort_by(|a, b| a.created.cmp(&b.created));
        l
    }
    /// The owner's limits: the lasting ones, and those he set for this task alone. Without the ones he lifted in this task's own words.
    pub(crate) fn limits(&self, room: &Room, t: Option<&Task>) -> Vec<Limit> {
        let on = |l: &&Limit| {
            l.only.as_ref().is_none_or(|only| t.is_some_and(|t| t.id == *only))
                && !t.is_some_and(|t| t.lifted.contains(&l.id))
        };
        self.chats(room).into_iter().flat_map(|r| &r.limits).filter(on).cloned().collect()
    }
    fn about(&self, room: &Room) -> About {
        let chats = self.chats(room);
        let c = context_of(&chats, None);
        let under_way = |id: &String| {
            let mut all = chats.iter().flat_map(|r| &r.tasks);
            all.any(|t| t.id == *id && !matches!(t.status, TaskState::Done | TaskState::Cancelled))
        };
        About {
            limits: c.limits.into_iter().filter(|l| l.only.as_ref().is_none_or(under_way)).collect(),
            decisions: late(&c.decisions, 12),
            problems: late(&c.problems, 10),
            open: late(&c.open, 12),
            met: c.met.len(),
            files: c.files.into_iter().take(30).collect(),
            tasks: late(&c.tasks, 12),
        }
    }
    /// Whoever plans, talks or audits gets the whole record; whoever writes or reviews one piece gets the limits, the decisions and the errors.
    pub(crate) fn brief(&self, room: &Room, q: &Turn) -> String {
        let short = match q.kind {
            Kind::Chat | Kind::Opinion | Kind::Spec | Kind::Plan | Kind::Report | Kind::Next => false,
            Kind::Review | Kind::Work | Kind::Check | Kind::Decide => true,
            _ => return String::new(),
        };
        let t = room.tasks.iter().find(|t| Some(&t.id) == q.task.as_ref());
        let c = context_of(&self.chats(room), t.map(|t| t.id.as_str()));
        context_text(&Context { limits: self.limits(room, t), ..c }, short)
    }
    /// Something nobody may touch or do, in the owner's own words.
    pub fn limit(&mut self, id: &str, text: &str, files: &[String]) -> Told<()> {
        self.go(id, |s, room| {
            let text = project::text(text, 240)?;
            need(s.limits(room, None).len() < 30, "وصلت إلى 30 منعاً. احذف ما لا تحتاجه.")?;
            s.forbid(room, vec![Ban { text, files: paths(&json!(files)), ..Default::default() }], None);
            s.save(room);
            Ok(())
        })
    }
    pub fn drop_limit(&mut self, id: &str, limit: &str) -> Told<()> {
        let room = self.get(id).ok_or_else(|| UserError::new(GONE))?;
        let holder =
            self.chats(room).into_iter().find(|r| r.limits.iter().any(|l| l.id == limit)).map(|r| r.id.clone());
        let holder = holder.ok_or_else(|| UserError::new("هذا المنع غير موجود."))?;
        self.go(&holder, |s, room| {
            room.limits.retain(|l| l.id != limit);
            s.save(room);
            Ok(())
        })
    }
    pub(crate) fn forbid(&self, room: &mut Room, l: Vec<Ban>, task: Option<&str>) -> Vec<Limit> {
        let had = self.limits(room, None);
        let fresh = l.into_iter().filter(|b| !had.iter().any(|h| h.text == b.text)).map(|b| Limit {
            id: fresh(),
            text: b.text,
            files: b.files,
            at: now(),
            task: task.map(str::to_string),
            only: task.filter(|_| b.once).map(str::to_string),
            ..Default::default()
        });
        let fresh: Vec<Limit> = fresh.collect();
        room.limits.extend(fresh.iter().cloned());
        fresh
    }

    // ---- going back to what worked ----
    /// The last time the page opened without an error, if the files changed since.
    pub(crate) fn good_at(&self, room: &Room) -> Option<GoodAt> {
        let g = room.good.as_ref()?;
        let since = room.made.get(g.made..).filter(|l| !l.is_empty())?;
        Some(GoodAt {
            at: g.at.clone(),
            kind: if g.kind.is_empty() { "page".into() } else { g.kind.clone() },
            files: unique(since.iter().map(|m| &m.file)).len(),
        })
    }
}
pub(crate) const GONE: &str = "هذا المجلس غير موجود.";
pub(crate) const UNKNOWN: &str = "اختيار غير معروف.";
pub(crate) fn cut(s: &str, n: usize) -> String {
    brief(s, n)
}
