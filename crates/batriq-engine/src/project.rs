//! What the owner asks for in a project: a new one, a message, a task, and what may be done with a task.
use crate::desk::{GONE, asking, name};
use crate::kit::slip;
use crate::*;
use batriq_core::alike::{shared, words};
use batriq_core::clock::hold;
use batriq_core::errors::need;
use batriq_core::model::{Answer, Art, Chat, GateItem, Goal, GoalState, Round, Slip};
use batriq_core::project::{folder_problem, has, image_type, inside, picture, safe_picture};
use batriq_core::re;
use batriq_core::text::{Find, flat, head, len, trim};

/// Members try this many times by themselves before the owner has to say something.
const AGAIN: u32 = 5;
const AHEAD: i64 = 14 * 86_400_000;

#[derive(Debug, Clone, Default)]
pub struct NewRoom {
    pub title: String,
    pub team: Vec<Who>,
    pub folder: Option<String>,
    /// Another chat of a project that is open already.
    pub again: bool,
}
/// When a task may start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartAt {
    /// When what is used up now comes back.
    Renewal,
    At(i64),
}
#[derive(Debug, Clone, Default)]
pub struct NewTask {
    pub text: String,
    pub image: Option<String>,
    /// He wants to see the plan first.
    pub preview: bool,
    /// `talk` or `review`: what they think and find, and no file is changed. Empty: the work.
    pub mode: String,
    /// Minutes of work before he is asked. 0: as long as it needs.
    pub limit: i64,
    pub pace: batriq_core::usage::Pace,
    /// He is leaving: nothing waits for him.
    pub solo: bool,
    pub start: Option<StartAt>,
    /// Competing designs.
    pub contest: bool,
    /// Who sits in it, and how: a meeting, or answers written apart.
    pub meet: Option<batriq_core::staff::Meet>,
    /// What has to be true for him to call it done.
    pub accept: Vec<String>,
    pub due: Option<i64>,
    /// `day`, `week` or `month`, from when it starts.
    pub repeat: String,
    /// The project and the task that have to be done first.
    pub after: Option<(String, String)>,
    /// The message he answers with it.
    pub reply: Option<String>,
    /// The project is handed over whole, this way.
    pub drive: Option<batriq_core::drive::Orders>,
}
#[derive(Debug, Clone, PartialEq)]
pub enum TaskAct {
    Edit(String),
    Remove,
    Stop,
    Resume,
    /// Go on by themselves as soon as one of them can.
    Wait,
    Approve,
    Cancel,
    /// The app could not try the result, the owner did.
    Tried,
    /// He takes it without the project's own tests.
    Untested,
    Recheck,
    Solo,
    Together,
    /// His answers, in the order of the questions. An empty one follows the team's suggestion.
    Answer(Vec<String>),
    /// Another of the competing designs.
    Choose(String),
    Assign {
        goal: String,
        member: Who,
    },
    /// To one of his specialists, also while they work. None: back to a member.
    Give {
        goal: String,
        staff: Option<String>,
    },
    /// The answer he chose. None: they make one of them all.
    Pick(Option<usize>),
    /// The names of who wrote them.
    Reveal,
    /// Was it good? None takes it back.
    Like(Option<bool>),
    Accept(String),
    /// A decision that waited for him.
    Decide {
        id: String,
        pick: String,
    },
    /// More requests, minutes or dollars than he gave.
    More {
        asks: u32,
        minutes: i64,
        cost: f64,
    },
    /// The project is handed over in another way from here on.
    Orders(Box<batriq_core::drive::Orders>),
    /// He tried this line of the list himself.
    Vouch(u32),
    Retry {
        goal: String,
        note: String,
    },
    /// The step nobody could do is tried by this one first.
    Hand(Who),
}

pub(crate) fn text(v: &str, most: usize) -> Told<String> {
    let v = trim(v);
    need(!v.is_empty(), "اكتب طلبك أولاً.")?;
    need(len(v) <= most, &format!("النص طويل جداً (الحد {most} حرف)."))?;
    Ok(v.to_string())
}
/// The message he answers, if it is still there.
pub(crate) fn answered(room: &Room, reply: Option<String>) -> Told<Option<String>> {
    let Some(id) = reply.filter(|x| !x.is_empty()) else { return Ok(None) };
    need(room.messages.iter().any(|m| m.id == id), "الرسالة اللي ترد عليها ما عادت موجودة.").map(|()| Some(id))
}
fn members(l: &[Who]) -> Vec<Who> {
    Who::MEMBERS.into_iter().filter(|m| l.contains(m)).collect()
}
pub(crate) fn find_task(room: &Room, id: &str) -> Told<usize> {
    room.tasks.iter().position(|t| t.id == id).ok_or_else(|| UserError::new("هذه المهمة غير موجودة."))
}
/// The trial is over, and what it saw stays for comparison.
pub(crate) fn keep_trial(t: &mut Task) {
    if let Some(x) = t.trial.take().filter(|x| x.skipped.is_none()) {
        t.trials.push(x);
        let most = t.trials.len().saturating_sub(5);
        t.trials.drain(..most);
    }
}
/// Finished work is looked at once more: whatever the last audit said is gone.
pub(crate) fn reopen(t: &mut Task) {
    (t.gate, t.requote, t.owner_tried, t.complete, t.second, t.helper) = (None, None, None, None, None, None);
    t.untested = None;
    t.ran.clear();
    t.broken.clear();
    t.own.clear();
    t.report.clear();
    t.status = TaskState::Queued;
    t.ended = None;
    more_turns(t);
}
fn more_turns(t: &mut Task) {
    if t.turns >= t.cap {
        t.cap += MAX_TURNS;
    }
}
/// How the design of a page is written in a goal, and what may be built on it.
pub(crate) fn built_on(g: &batriq_core::model::Goal) -> bool {
    matches!(g.art, Some(Art::Asset | Art::Layout)) && g.by.is_some()
}

/// What one stop ended, and what it cannot vouch for.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Stopped {
    pub tasks: usize,
    /// Their request had left when he stopped it.
    pub sent: Vec<Who>,
    /// Asked in a website.
    pub site: Vec<Who>,
    /// Tests or a packaging were cut in the middle.
    pub run: bool,
}
impl Stopped {
    pub fn unsure(&self) -> Option<String> {
        let mut l = vec![];
        if !self.sent.is_empty() {
            l.push(format!("طلب {} كان مرسلاً، فممكن ينحسب من الحصة ورده ما يوصل.", names(&self.sent)));
        }
        if !self.site.is_empty() {
            l.push(format!("سؤال {} انكتب في موقعه، وممكن يكمل هناك.", names(&self.site)));
        }
        if self.run {
            l.push("الاختبارات أو التجهيز انقطعت في نصها، وكانت على نسخة مؤقتة، فملفات المشروع ما تغيّرت منها.".into());
        }
        (!l.is_empty()).then(|| format!("أوقفت المشروع. اللي ما نقدر نؤكده:\n- {}", l.join("\n- ")))
    }
}
impl Rooms {
    // ---- projects ----
    /// Opens a project, or the one that has this folder already. Gives its identifier.
    pub fn create(&mut self, n: NewRoom) -> Told<String> {
        let folder = n.folder.unwrap_or_default();
        let folder = trim(&folder);
        let folder = folder.strip_prefix('"').unwrap_or(folder);
        let folder = folder.strip_suffix('"').unwrap_or(folder);
        let mut place = None;
        if !folder.is_empty() {
            let full = std::path::absolute(folder).map_err(|_| UserError::new("هذا المجلد غير موجود."))?;
            let full = full.to_string_lossy().into_owned();
            if let Some(wrong) = folder_problem(&full) {
                return Err(UserError::new(wrong));
            }
            let same = |r: &&Room| r.folder.as_ref().is_some_and(|f| f.to_lowercase() == full.to_lowercase());
            if !n.again
                && let Some(r) = self.rooms.values().filter(same).max_by(|a, b| a.updated.cmp(&b.updated))
            {
                return Ok(r.id.clone());
            }
            place = Some(full);
        }
        let title = head(trim(&n.title), 80).to_string();
        let base = || place.as_ref().and_then(|f| Path::new(f).file_name()).map(|f| f.to_string_lossy().into_owned());
        let title = if title.is_empty() { base().unwrap_or_default() } else { title };
        need(!title.is_empty(), "اختر مجلداً أو اكتب اسماً للمشروع.")?;
        let team = members(&n.team);
        need(!team.is_empty(), "اختر عضواً واحداً على الأقل.")?;
        let id = fresh();
        for d in ["assets", "drafts", "output"] {
            std::fs::create_dir_all(self.home(&id, d)).map_err(|e| {
                tracing::error!("{e}");
                UserError::new("تعذّر إنشاء مجلد السجل لهذا المشروع.")
            })?;
        }
        let room = Room { v: 2, id: id.clone(), title, folder: place, team, created: now(), ..Default::default() };
        self.rooms.insert(id.clone(), room);
        self.with(&id, |s, room| s.save(room));
        self.settle();
        Ok(id)
    }
    /// A clean chat for the same project. The old one stays as it is.
    pub fn again(&mut self, id: &str) -> Told<String> {
        let old = self.get(id).ok_or_else(|| UserError::new(GONE))?;
        let at = self.at(old);
        let folders = self.rooms.values().map(|r| &r.folder).chain(self.removed.iter().map(|r| &r.folder));
        let same = folders.flatten().filter(|f| f.to_lowercase() == at).count();
        let n = same + if old.folder.is_some() { 1 } else { 2 };
        let title = format!("{} · شات {n}", head(&name(old), 70));
        let new = NewRoom {
            title,
            team: old.team.clone(),
            folder: Some(self.base(old)?.to_string_lossy().into_owned()),
            again: true,
        };
        let old = old.clone();
        let id = self.create(new)?;
        self.go(&id, |s, room| {
            Self::heir(&old, room);
            s.save(room);
            Ok(())
        })?;
        Ok(id)
    }
    pub fn set_team(&mut self, id: &str, team: &[Who]) -> Told<()> {
        self.go(id, |s, room| {
            let team = members(team);
            need(!team.is_empty(), "اترك عضواً واحداً على الأقل.")?;
            let at_work =
                live(room).chain(room.turn.iter().filter(|q| !matches!(q.kind, Kind::Try | Kind::Test | Kind::Walk)));
            if let Some(m) = at_work.filter_map(|q| q.member).find(|m| !team.contains(m)) {
                return Err(UserError::new(format!("{} يعمل الآن. أوقفه أولاً ثم أخرجه.", m.name())).into());
            }
            let stays = |m: Option<Who>| m.is_some_and(|m| team.contains(&m));
            room.chat.retain(|c| stays(c.member));
            room.waiting.retain(|q| stays(q.member));
            room.team = team;
            s.save(room);
            s.next(room);
            Ok(())
        })
    }
    /// The owner did something in this room.
    pub fn touch(&mut self, id: &str) {
        if let Some(r) = self.rooms.get_mut(id) {
            r.seen = Some(now_ms());
        }
    }
    /// Stops matching turns. What they were writing is not wanted any more.
    pub(crate) fn drop_turns(&mut self, room: &mut Room, which: impl Fn(&Turn) -> bool) {
        let l: Vec<(String, bool)> =
            turns_of(room).filter(|q| which(q)).map(|q| (q.id.clone(), q.status == TurnState::Running)).collect();
        for (id, runs) in l {
            if runs {
                if let Some(q) = room.turn.iter_mut().chain(&mut room.side).find(|q| q.id == id) {
                    q.dropped = true;
                }
                self.abort(&id);
            } else {
                self.over(room, &id);
            }
        }
    }
    pub(crate) fn abort(&mut self, id: &str) {
        if self.running.contains(id) {
            self.out.push(Do::Abort(id.to_string()));
            self.leave_tools(id);
        }
    }
    /// Everything in every project stops now: what is written, what waits in line, what has a time, and who asked for a chat.
    /// Gives how many tasks it stopped. Finished work is not touched, and what waits only for him stays with him.
    pub fn stop_all(&mut self) -> usize {
        let n = self.ids().iter().filter_map(|id| self.with(id, |s, room| s.stop_in(room))).sum();
        self.rests.clear();
        self.settle();
        n
    }
    /// The same for one project: the others go on. What cannot be known for sure is said, and stays in the talk.
    pub fn stop_room(&mut self, id: &str) -> Told<Stopped> {
        let was = self.go(id, |s, room| {
            // a request that has left is with its company: what it did there is not known here
            let sent = unique(at_once(room).filter_map(|q| q.member).filter(|m| *m != Who::App));
            let site = unique(room.waiting.iter().filter_map(|q| q.member));
            let run = at_once(room).any(|q| q.kind == Kind::Test) || crate::ship::running(room).is_some();
            let tasks = s.stop_in(room);
            s.deed(room, Some(Who::User), "rule", "stopped", &tasks.to_string(), None, None);
            let x = Stopped { tasks, sent, site, run };
            if let Some(text) = x.unsure() {
                s.say(room, Who::App, text, Value::Null);
            }
            s.save(room);
            Ok(x)
        })?;
        self.settle();
        Ok(was)
    }
    fn stop_in(&mut self, room: &mut Room) -> usize {
        let (s, mut n) = (self, 0);
        let lost = room.chat.iter().filter_map(|c| c.member);
        let asked = at_once(room).filter(|q| q.kind == Kind::Chat).filter_map(|q| q.member);
        let lost = unique(asked.chain(lost));
        let own = room.auto;
        room.auto = false;
        room.chat.clear();
        for t in &mut room.tasks {
            let on = matches!(t.status, TaskState::Running | TaskState::Queued);
            if !on && !(t.status == TaskState::Paused && t.resume_at.is_some()) {
                continue;
            }
            t.halted = Some(batriq_core::model::Halt {
                status: t.status,
                start_at: t.start_at,
                resume_at: t.resume_at,
                held: t.held,
                why: std::mem::take(&mut t.why),
                ..Default::default()
            });
            (t.start_at, t.resume_at, t.held) = (None, None, false);
            (t.cut, t.was) = (None, String::new());
            t.status = TaskState::Paused;
            t.why = HALTED.into();
            hold(t, HALTED);
            let id = t.id.clone();
            room.waiting.retain(|q| q.task.as_ref() != Some(&id));
            n += 1;
        }
        s.drop_turns(room, |q| q.kind == Kind::Chat);
        let ship = crate::ship::running(room).map(|x| x.id.clone());
        let l: Vec<String> = turns_of(room).map(|q| q.id.clone()).chain(ship).collect();
        l.iter().for_each(|id| s.abort(id));
        if !lost.is_empty() {
            s.say(room, Who::App, format!("أوقفت الكل، فما اكتمل رد {}.", names(&lost)), Value::Null);
        }
        if own {
            s.say(room, Who::App, "أوقفتهم، ورجع القرار لك.", Value::Null);
        }
        if n > 0 || own || !lost.is_empty() {
            s.save(room);
        }
        n
    }
    /// Said to be at work, with nobody at them and nothing they wait for.
    pub fn idle_tasks(&self) -> usize {
        let idle = |r: &Room| {
            let still = turns_of(r).next().is_none() && r.waiting.is_empty() && r.rights.asks.is_empty();
            let n = r.tasks.iter().filter(|t| t.status == TaskState::Running && t.resume_at.is_none()).count();
            if still { n } else { 0 }
        };
        self.rooms.values().map(idle).sum()
    }
    /// How many tasks still stand where that stop left them.
    pub fn halted(&self) -> usize {
        let l = self.rooms.values().flat_map(|r| &r.tasks);
        l.filter(|t| t.status == TaskState::Paused && t.halted.is_some()).count()
    }
    /// In how many projects.
    pub fn halted_in(&self) -> usize {
        let on = |t: &Task| t.status == TaskState::Paused && t.halted.is_some();
        self.rooms.values().filter(|r| r.tasks.iter().any(on)).count()
    }
    /// How many «stop all» would stop now: what works, what is in line, and what goes on at a time.
    pub fn going(&self) -> usize {
        use TaskState::{Paused, Queued, Running};
        let l = self.rooms.values().flat_map(|r| &r.tasks);
        l.filter(|t| matches!(t.status, Running | Queued) || (t.status == Paused && t.resume_at.is_some())).count()
    }
    /// Puts them back as they were, each with its own time. A project he had handed over stays with him.
    pub fn resume_all(&mut self) -> usize {
        let mut n = 0;
        for id in self.ids() {
            self.with(&id, |s, room| {
                let before = n;
                for t in room.tasks.iter_mut().filter(|t| t.status == TaskState::Paused) {
                    let Some(h) = t.halted.take() else { continue };
                    t.status = if h.status == TaskState::Running { TaskState::Queued } else { h.status };
                    (t.start_at, t.resume_at, t.held, t.why) = (h.start_at, h.resume_at, h.held, h.why);
                    if h.status == TaskState::Running {
                        t.why.clear();
                        t.resumed |= !t.goals.is_empty();
                        // it goes on before what stood behind it
                        t.errors = 0;
                    }
                    n += 1;
                }
                if n > before {
                    s.save(room);
                    s.next(room);
                }
            });
        }
        self.settle();
        n
    }
    /// What it said is seen: they stay stopped, each to be begun by itself.
    pub fn leave_halted(&mut self) {
        for id in self.ids() {
            self.with(&id, |s, room| {
                let mut some = false;
                for t in &mut room.tasks {
                    some |= t.halted.take().is_some();
                }
                if some {
                    s.save(room);
                }
            });
        }
        self.settle();
    }
    /// Everything in this chat stops now, and what was running does not write into it any more.
    fn halt(&mut self, room: &mut Room, why: &str) {
        for t in &mut room.tasks {
            if matches!(t.status, TaskState::Running | TaskState::Queued | TaskState::Approve) || t.resume_at.is_some()
            {
                t.status = TaskState::Paused;
                t.why = why.into();
                t.resume_at = None;
            }
        }
        room.chat.clear();
        room.waiting.clear();
        self.drop_turns(room, |_| true);
    }
    /// Out of the list, and out of the team's sight. The project's own files are not touched, and the chat can be brought back.
    pub fn remove(&mut self, id: &str) -> Told<()> {
        self.go(id, |s, room| {
            room.auto = false;
            s.halt(room, "حذفت هذا الشات أثناء العمل.");
            room.gone = true;
            s.save(room);
            let note = Removed {
                id: room.id.clone(),
                title: room.title.clone(),
                folder: room.folder.clone(),
                at: now(),
                ..Default::default()
            };
            s.removed.push(note);
            s.dirty.removed = true;
            Ok(())
        })?;
        if let Some(room) = self.rooms.shift_remove(id) {
            // nothing of a project he removed stays in the index
            let at = self.at(&room);
            if self.index.is_some() && !self.rooms.values().any(|r| self.at(r) == at) {
                let root = self.place(&room);
                self.out.push(Do::Index { project: at, room: id.into(), root, blind: vec![], on: false });
            }
            self.leaving.insert(id.into(), room);
        }
        self.nudge_all();
        self.settle();
        Ok(())
    }
    /// Brings a removed chat back, as it was saved.
    pub fn restore(&mut self, mut room: Room) -> Told<()> {
        let id = room.id.clone();
        let known = self.removed.iter().any(|r| r.id == id) && !self.rooms.contains_key(&id);
        need(known, "هذا الشات غير موجود.")?;
        let busy = self.leaving.get(&id).is_some_and(|r| turns_of(r).any(|q| self.running.contains(&q.id)));
        need(!busy, "ما زال يتوقف. جرّب بعد لحظات.")?;
        self.leaving.shift_remove(&id);
        room.turn = None;
        room.side.clear();
        room.gone = false;
        self.removed.retain(|r| r.id != id);
        self.dirty.removed = true;
        self.rooms.insert(id.clone(), room);
        self.with(&id, |s, room| s.save(room));
        self.settle();
        Ok(())
    }
    /// What the owner asked and what was answered leave the chat, so nobody reads them again. A copy stays in the records.
    pub fn forget(&mut self, id: &str, message: &str) -> Told<()> {
        self.go(id, |s, room| {
            let m = room.messages.iter().find(|m| m.id == message && m.from == Some(Who::User) && !m.to.is_empty());
            let text = m.map(|m| m.text.clone()).ok_or_else(|| UserError::new("هذه الرسالة غير موجودة."))?;
            let of = |ask: &Option<String>| ask.as_deref() == Some(message);
            let gone = |m: &Message| m.id == message || of(&m.ask);
            let out: Vec<&Message> = room.messages.iter().filter(|m| gone(m)).collect();
            let copy = serde_json::to_vec_pretty(&out).map_err(broke)?;
            // nothing leaves before its copy is there
            write(&s.dir(room, &format!("drafts/deleted-{}.json", short(message))), &copy)?;
            room.messages.retain(|m| !gone(m));
            room.chat.retain(|c| !of(&c.ask));
            room.waiting.retain(|q| !of(&q.ask));
            let note = head(&text, 2000);
            room.tasks.iter_mut().for_each(|t| t.notes.retain(|n| n != note));
            if let Some(q) = room.turn.as_ref().filter(|q| of(&q.ask)) {
                let id = q.id.clone();
                if q.status == TurnState::Running {
                    s.drop_turns(room, |q| q.id == id);
                } else {
                    room.turn = None;
                }
            }
            s.save(room);
            s.next(room);
            Ok(())
        })
    }

    // ---- the owner hands the project over ----
    /// On: they work in this project with full access, settle what would have waited for him, and go on to what is still missing. Only he turns it on.
    pub fn set_auto(&mut self, id: &str, on: bool, hours: i64) -> Told<()> {
        self.go(id, |s, room| {
            if on == room.auto {
                return Ok(());
            }
            need(!on || room.team.iter().any(|m| s.autonomous(*m)), ALONE)?;
            if on {
                room.away_until = None;
                room.away_since = Some(now());
                let open = |t: &&Task| matches!(t.status, TaskState::Running | TaskState::Queued | TaskState::Approve);
                room.away_task = room.tasks.iter().find(open).map(|t| t.id.clone());
            } else if room.away_since.is_some() {
                room.away_until = Some(now());
            }
            room.auto = on;
            (room.rounds, room.slips) = (0, 0);
            room.until = (on && [1, 2, 4, 8, 12].contains(&hours)).then(|| now_ms() + hours * 60 * MIN);
            if on {
                for t in &mut room.tasks {
                    if !matches!(t.status, TaskState::Done | TaskState::Attention) {
                        t.solo = true;
                    }
                    if t.status == TaskState::Approve {
                        t.status = TaskState::Queued;
                    }
                }
                s.tools_again(room);
            } else {
                // taken back means now
                let full = s.set.full;
                let l = at_once(room).filter(|q| (q.full && !full) || q.kind == Kind::Next);
                let l: Vec<String> = l.map(|q| q.id.clone()).collect();
                l.iter().for_each(|id| s.abort(id));
            }
            let text = if on {
                let until = room.until.map_or(String::new(), |t| format!(" حتى {}", batriq_core::when::spoken(t)));
                format!("استلم الفريق المشروع: يقررون ويكملون وحدهم{until}. ما أوقفته أنت يبقى متوقفاً.")
            } else {
                "رجع القرار لك. يكملون المهمة الحالية فقط، وما يحتاجك ينتظرك.".into()
            };
            s.say(room, Who::App, text, Value::Null);
            s.save(room);
            s.next(room);
            Ok(())
        })
    }

    // ---- what he says and shows ----
    pub fn attach(&self, id: &str, bytes: &[u8]) -> Told<String> {
        need(self.rooms.contains_key(id), GONE)?;
        self.keep_picture(id, bytes).map_err(|e| e.told())
    }
    pub(crate) fn keep_picture(&self, id: &str, bytes: &[u8]) -> Act<String> {
        let Some(ext) = image_type(bytes) else {
            return Err(UserError::new("الملف ليس صورة PNG أو JPG أو WebP.").into());
        };
        let rel = format!("assets/{}.{ext}", short(&fresh()));
        write(&self.home(id, &rel), bytes)?;
        Ok(rel)
    }
    /// A picture of this room. One of the project is copied: members only see this room's folder.
    fn picture(&self, room: &Room, image: Option<String>) -> Act<Option<String>> {
        let Some(image) = image.filter(|x| !x.is_empty()) else { return Ok(None) };
        if re!(r"^(assets|drafts)\/[\w.-]+\.(png|jpg|webp)$").is(&image) && self.dir(room, &image).exists() {
            return Ok(Some(image));
        }
        let at = image.strip_prefix("output/").and_then(safe_picture).and_then(|rel| {
            let base = self.base(room).ok()?;
            has(&base, &rel).then(|| inside(&base, &rel)).flatten()
        });
        let at = at.ok_or_else(|| UserError::new("الصورة غير موجودة."))?;
        Ok(Some(self.keep_picture(&room.id, &read(&at)?)?))
    }
    pub fn send(&mut self, id: &str, words: &str, to: &[Who], image: Option<String>) -> Told<()> {
        self.send_about(id, words, to, image, None, "")
    }
    /// `reply`: the message he answers. `wants`: what he wants back, as it is kept with a message.
    pub fn send_about(
        &mut self,
        id: &str,
        words: &str,
        to: &[Who],
        image: Option<String>,
        reply: Option<String>,
        wants: &str,
    ) -> Told<()> {
        self.go(id, |s, room| {
            let words = text(words, 20_000)?;
            let reply = answered(room, reply)?;
            let image = s.picture(room, image)?;
            let to: Vec<Who> = room.team.iter().copied().filter(|m| to.contains(m)).collect();
            need(!to.is_empty(), "اختر من يرد.")?;
            s.say(room, Who::User, words.clone(), json!({ "to": to, "image": image, "reply": reply, "wants": wants }));
            // Said while the team works: the newest notes reach every later turn of that task.
            if let Some(t) = room.tasks.iter_mut().find(|t| t.status == TaskState::Running && wants.is_empty()) {
                t.notes.push(head(&words, 2000).to_string());
            }
            let ask = room.messages.last().map(|m| m.id.clone()); // whoever answered first gets to answer the others
            room.chat.extend(to.into_iter().map(|m| Chat {
                member: Some(m),
                image: image.clone(),
                ask: ask.clone(),
                ..Default::default()
            }));
            s.save(room);
            s.next(room);
            Ok(())
        })
    }

    // ---- tasks ----
    fn start_time(&self, room: &Room, at: StartAt) -> Told<i64> {
        match at {
            StartAt::Renewal => {
                let first = |m: &Who| {
                    let l = self.usage.get(m).into_iter().flatten();
                    l.filter_map(|w| w.resets).filter(|r| *r > now_ms()).min()
                };
                let next = room.team.iter().filter(|m| self.auto(**m)).filter_map(first).max();
                next.map(|t| t + MIN).ok_or_else(|| UserError::new("لا نعرف متى تتجدد الحصة الآن. اختر ساعة بدلاً من ذلك."))
            }
            StartAt::At(at) => {
                let good = at > now_ms() && at < now_ms() + AHEAD;
                need(good, "اختر وقتاً قادماً خلال أسبوعين.").map(|()| at)
            }
        }
    }
    pub fn add_task(&mut self, id: &str, n: NewTask) -> Told<()> {
        self.go(id, |s, room| s.take_task(room, n, None))
    }
    /// `from`: a member chose it himself, while the owner is away.
    pub(crate) fn take_task(&mut self, room: &mut Room, n: NewTask, from: Option<Who>) -> Act {
        if from.is_none() {
            // what he asks for comes before what they would have chosen
            room.rounds = 0;
            self.drop_turns(room, |q| q.kind == Kind::Next);
        }
        let words = text(&n.text, 60_000)?;
        let meet = n.meet.map(|m| self.seated(room, m)).transpose()?;
        let image = self.picture(room, n.image)?;
        let reply = answered(room, n.reply)?;
        let of = reply.as_ref().and_then(|id| room.messages.iter().find(|m| m.id == *id));
        // they get the task, not the talk around it
        let whole = of.map_or_else(
            || words.clone(),
            |m| {
                let who = m.from.map_or("", Who::name);
                format!("{words}\n\nهذا رد على كلام {who}: «{}»", batriq_core::text::short(&m.text, 1500))
            },
        );
        let at = match n.start.filter(|_| from.is_none()) {
            Some(at) => Some(self.start_time(room, at)?),
            None => None,
        };
        let open = |t: &&Task| !t.status.over();
        let mut tasks = self.chats(room).into_iter().flat_map(|r| &r.tasks).filter(open);
        let there = from.is_none() && tasks.any(|t| t.image == image && flat(&t.text) == flat(&words));
        need(!there, "هذه المهمة نفسها موجودة عندهم وما خلصت. أكملها من تبويب المهام بدل تكرارها.")?;
        let mode = match &*n.mode {
            _ if meet.is_some() => "talk".into(),
            "talk" | "review" => n.mode,
            _ => String::new(),
        };
        let mut t = Task {
            id: fresh(),
            text: whole,
            image: image.clone(),
            from,
            preview: n.preview && mode.is_empty(),
            contest: n.contest && mode.is_empty(),
            limit: n.limit.clamp(0, 24 * 60),
            pace: n.pace,
            meet,
            mode,
            solo: n.solo || room.auto,
            accept: board::lines(&n.accept),
            due: n.due,
            repeat: board::every(&n.repeat).into(),
            at: now(),
            cap: MAX_TURNS,
            ..Default::default()
        };
        if let Some(o) = n.drive.filter(|_| t.mode.is_empty()) {
            crate::drive::begin(&mut t, o);
        }
        if let Some(at) = at {
            t.status = TaskState::Paused;
            (t.start_at, t.resume_at) = (Some(at), Some(at));
            t.why = format!("تبدأ {} إن بقي الجهاز والتطبيق شغالين.", batriq_core::when::spoken(at));
        }
        if let Some((r, x)) = &n.after {
            let a = self.first_that(room, &t.id, r, x)?;
            t.why = board::waits_for(&a.title);
            t.after = Some(a);
        }
        let chosen = from.map(|_| true);
        let told = json!({ "image": image, "task": t.id, "chosen": chosen, "reply": reply });
        room.tasks.push(t);
        self.say(room, from.unwrap_or(Who::User), words, told);
        self.save(room);
        self.next(room);
        Ok(())
    }
    /// Work of this project that says the same thing and was finished, cancelled or stopped by the owner.
    pub(crate) fn twin(&self, room: &Room, text: &str) -> Option<(TaskState, String)> {
        let a = words(text);
        let same = |t: &Task| {
            let b = words(&t.text);
            t.text == text || (a.len() > 2 && shared(&a, &b) as f64 / a.len().max(b.len()) as f64 >= 0.85)
        };
        let over = |t: &&Task| matches!(t.status, TaskState::Done | TaskState::Cancelled | TaskState::Paused);
        let mut l = self.chats(room).into_iter().flat_map(|r| &r.tasks).filter(over);
        l.find(|t| same(t)).map(|t| (t.status, t.text.clone()))
    }
    pub fn act(&mut self, id: &str, task: &str, a: TaskAct) -> Told<()> {
        self.go(id, |s, room| {
            let t = find_task(room, task)?;
            // somebody came back in the meantime: there is nothing to wait for
            let wait = matches!(a, TaskAct::Wait);
            let a = if wait && s.now_in(room).can { TaskAct::Resume } else { a };
            let a = if let TaskAct::Hand(m) = a {
                let team = s.crew(room, room.tasks[t].solo);
                let x = &mut room.tasks[t];
                need(x.status == TaskState::Paused && x.stuck.is_some() && team.contains(&m), MOVED)?;
                x.passed = team.into_iter().filter(|x| *x != m).collect();
                x.wrong = None;
                TaskAct::Resume
            } else {
                a
            };
            match a {
                TaskAct::Wait => {
                    let x = &room.tasks[t];
                    need(x.status == TaskState::Paused && x.resume_at.is_none(), MOVED)?;
                    let crew = s.crew(room, x.solo);
                    room.tasks[t].cut = None;
                    s.wait_for(room, t, &crew);
                }
                TaskAct::Hand(_) => {}
                TaskAct::Edit(words) => return s.rewrite(room, t, &words),
                TaskAct::Remove => {
                    s.put_aside(room, t)?;
                    let id = room.tasks.remove(t).id;
                    room.messages.retain(|m| m.task.as_ref() != Some(&id));
                    s.skills.drop_past(&id);
                    s.dirty.skills = true;
                    s.save(room);
                    s.next(room);
                    s.later.push_back(Later::Nudge(room.id.clone()));
                    return Ok(());
                }
                TaskAct::Stop => s.stop_task(room, t)?,
                TaskAct::Resume | TaskAct::Approve => {
                    let resume = a == TaskAct::Resume;
                    let free = s.waits_on(room, &room.tasks[t]).is_none();
                    let t = &mut room.tasks[t];
                    if !free {
                        t.after = None; // he says: now
                    }
                    let from = if resume { TaskState::Paused } else { TaskState::Approve };
                    need(t.status == from, MOVED)?;
                    more_turns(t);
                    if t.limit > 0 && batriq_core::clock::worked(t) >= t.limit * (t.gave + 1) * MIN {
                        t.gave = batriq_core::clock::worked(t) / (t.limit * MIN); // as much again
                    }
                    (t.halted, t.shut) = (None, false);
                    s.all_awake();
                    s.rests.remove(&room.id);
                    (t.start_at, t.held) = (None, false);
                    (t.cut, t.was) = (None, String::new());
                    if !t.questions.is_empty() && t.answered.is_none() {
                        t.ask_until = Some(now_ms() + s.waits.answer);
                    }
                    t.status = TaskState::Queued;
                    t.stuck = None;
                    t.preview &= resume;
                    if !resume {
                        Self::passed(t);
                    }
                    t.resumed |= resume;
                    t.why.clear();
                    t.resume_at = None;
                    t.errors = 0;
                }
                TaskAct::Cancel => {
                    use TaskState::*;
                    need(
                        matches!(room.tasks[t].status, Paused | Approve | Queued | Attention),
                        "أوقفها أولاً، ثم ألغها.",
                    )?;
                    let id = room.tasks[t].id.clone();
                    room.waiting.retain(|q| q.task.as_ref() != Some(&id));
                    s.drop_turns(room, |q| q.task.as_ref() == Some(&id));
                    let t = &mut room.tasks[t];
                    (t.start_at, t.held, t.resume_at) = (None, false, None);
                    (t.halted, t.shut) = (None, false);
                    t.status = Cancelled;
                    t.why = "ألغيتها أنت.".into();
                    t.ended = Some(now());
                    t.repeat.clear();
                    // what is finished stays, the rest is not done
                    let text = match t.goals.iter().filter(|g| g.done()).count() {
                        0 => "ألغيت المهمة. ما خلص منها شيء.".to_string(),
                        n => format!("ألغيت المهمة. ما خلص منها باقٍ في المشروع ({n} من {}).", t.goals.len()),
                    };
                    s.say(room, Who::App, text, json!({ "task": id }));
                }
                TaskAct::Tried => {
                    let x = &room.tasks[t];
                    let untried = |i: &GateItem| i.key == "trial" && i.ok == Some(false);
                    let good = x.status == TaskState::Attention
                        && x.gate.as_ref().is_some_and(|g| g.items.iter().any(untried))
                        && x.trial.as_ref().is_none_or(|t| t.faults.is_empty())
                        && x.ran.iter().all(|r| r.ok);
                    need(good, "لا يوجد ما يحتاج تجربتك هنا.")?;
                    let id = x.id.clone();
                    room.tasks[t].owner_tried = Some(now());
                    s.say(room, Who::User, "جرّبته بنفسي، ويعمل.", json!({ "task": id }));
                    s.end(room, t)?;
                }
                TaskAct::Untested => {
                    let x = &room.tasks[t];
                    let tests = |i: &GateItem| i.key == "tests" && i.ok == Some(false);
                    let good =
                        x.status == TaskState::Attention && x.gate.as_ref().is_some_and(|g| g.items.iter().any(tests));
                    need(good, "ما فيه اختبارات توقف التسليم.")?;
                    let id = x.id.clone();
                    room.tasks[t].untested = Some(now());
                    s.say(room, Who::User, "سلّموه بدون اختباراته.", json!({ "task": id }));
                    s.end(room, t)?;
                }
                TaskAct::Recheck => {
                    need(room.tasks[t].status == TaskState::Attention, MOVED)?;
                    reopen(&mut room.tasks[t]);
                    keep_trial(&mut room.tasks[t]);
                    room.tasks[t].tested = None;
                }
                TaskAct::Solo => {
                    let over = matches!(room.tasks[t].status, TaskState::Done | TaskState::Attention);
                    need(!over, "انتهت هذه المهمة.")?;
                    need(s.crew(room, true).iter().any(|m| s.autonomous(*m)), ALONE)?;
                    s.alone(room, t);
                }
                TaskAct::Together => room.tasks[t].solo = false,
                TaskAct::Answer(picks) => {
                    let open = asking(room, &room.tasks[t]);
                    need(open, "بدؤوا من قبل. اكتب ملاحظتك في الشات وتصلهم.")?;
                    s.settle_questions(room, t, &picks);
                    let t_ = &room.tasks[t];
                    let own = t_
                        .answered
                        .iter()
                        .flatten()
                        .zip(&t_.questions)
                        .any(|(a, q)| Some(&a.pick) != q.options.first());
                    if own {
                        s.replan(room, t); // they were planning on their own suggestion
                    }
                }
                TaskAct::Choose(goal) => {
                    let x = &mut room.tasks[t];
                    let g = x.goal(&goal).filter(|g| g.art == Some(Art::Reference) && g.done());
                    let title = g.map(|g| g.title.clone()).ok_or_else(|| UserError::new("هذا التصميم غير جاهز."))?;
                    need(!x.goals.iter().any(built_on), "بدؤوا البناء على تصميم. اطلب التغيير في مهمة جديدة.")?;
                    x.chosen = Some(goal);
                    let id = x.id.clone();
                    s.say(room, Who::User, format!("اخترت «{title}»."), json!({ "task": id }));
                }
                TaskAct::Assign { goal, member } => {
                    let team = room.team.contains(&member);
                    let x = &mut room.tasks[t];
                    let open = x.status == TaskState::Approve;
                    // before they begin, or when nobody could finish it
                    let may = |g: &&mut Goal| {
                        g.id == goal && ((open && g.status == GoalState::Todo) || g.status == GoalState::NeedsYou)
                    };
                    let g = x.goals.iter_mut().find(may);
                    let g = g.ok_or_else(|| UserError::new("تغيّرت الخطة. حدّث الصفحة."))?;
                    // pictures stay with whoever draws
                    need(team && !g.image() && !picture(g.path()), "هذه المهمة ما يقدر عليها إلا اللي اختاروه.")?;
                    (g.staff, g.named) = (None, true);
                    g.avoid.retain(|m| *m != member);
                    if g.member != Some(member) {
                        g.member = Some(member);
                        g.why = "اخترته أنت".into();
                    }
                }
                TaskAct::Give { goal, staff } => s.give(room, t, &goal, staff)?,
                TaskAct::Pick(which) => s.picked(room, t, which)?,
                TaskAct::Reveal => {
                    let m = room.tasks[t].meet.as_mut().filter(|m| m.rival);
                    m.ok_or_else(|| UserError::new(MOVED))?.shown = true;
                }
                TaskAct::Like(x) => {
                    need(room.tasks[t].status.over(), MOVED)?;
                    room.tasks[t].liked = x;
                }
                TaskAct::Accept(goal) => {
                    let g = open_goal(room, t, &goal)?;
                    need(room.tasks[t].goals[g].draft.is_some(), "لا توجد نسخة لتقبلها.")?;
                    if let Some(why) = s.promote(room, t, g)? {
                        room.tasks[t].goals[g].why = why;
                        s.save(room);
                        return Ok(());
                    }
                    let x = &mut room.tasks[t].goals[g];
                    x.status = GoalState::Done;
                    x.problems.clear();
                    x.checked_by = Some(Who::User);
                    let text = format!("قبلت «{}» كما هو.", x.title);
                    s.say(room, Who::User, text, Value::Null);
                    let x = &mut room.tasks[t];
                    if x.status == TaskState::Attention && x.goals.iter().all(|g| g.done()) {
                        reopen(x); // the auditor looks at the whole once more
                    } else if x.ended.is_some() {
                        s.experience(room, t);
                    }
                }
                TaskAct::Decide { id, pick } => s.decide_open(room, t, &id, &pick)?,
                TaskAct::More { asks, minutes, cost } => s.give_more(room, t, asks, minutes, cost)?,
                TaskAct::Orders(o) => s.new_orders(room, t, *o)?,
                TaskAct::Vouch(line) => s.vouch(room, t, line)?,
                TaskAct::Retry { goal, note } => {
                    let g = open_goal(room, t, &goal)?;
                    let note = head(trim(&note), 2000).to_string();
                    if !note.is_empty() {
                        let title = room.tasks[t].goals[g].title.clone();
                        s.say(room, Who::User, format!("أعيدوا «{title}»:\n{note}"), Value::Null);
                        let x = &mut room.tasks[t].goals[g];
                        x.problems = vec![note.clone()];
                        x.rounds.push(Round {
                            by: Some(Who::User),
                            problems: vec![note.clone()],
                            draft: x.draft.clone(),
                            ..Default::default()
                        });
                        keep_last(&mut x.rounds, 4);
                        let by = x.by;
                        slip(
                            &mut room.tasks[t],
                            Slip {
                                goal: Some(goal),
                                what: head(&note, 300).into(),
                                place: title,
                                by,
                                from: Some(Who::User),
                                kind: "owner".into(),
                                ..Default::default()
                            },
                        );
                    }
                    let x = &mut room.tasks[t].goals[g];
                    (x.status, x.tries, x.errors) = (GoalState::Todo, 0, 0);
                    let x = &mut room.tasks[t];
                    if x.status == TaskState::Attention {
                        reopen(x);
                    } else {
                        x.report.clear();
                        x.ended = None;
                    }
                    more_turns(x);
                }
            }
            s.save(room);
            s.next(room);
            Ok(())
        })
    }
    /// A copy of the task and its talk goes to the records, and nobody works on it any more.
    fn put_aside(&mut self, room: &mut Room, t: usize) -> Act {
        let task = &room.tasks[t];
        let id = task.id.clone();
        let of: Vec<&Message> = room.messages.iter().filter(|m| m.task.as_ref() == Some(&id)).collect();
        let file = format!("drafts/deleted-{}-{}.json", short(&id), now_ms());
        let copy = serde_json::to_vec_pretty(&json!({ "task": task, "messages": of })).map_err(broke)?;
        write(&self.dir(room, &file), &copy)?;
        self.drop_turns(room, |q| q.task.as_ref() == Some(&id));
        room.waiting.retain(|q| q.task.as_ref() != Some(&id));
        Ok(())
    }
    /// The same task in new words. It starts over: opinions and a plan for the old words would only confuse them.
    fn rewrite(&mut self, room: &mut Room, t: usize, words: &str) -> Act {
        let words = text(words, 60_000)?;
        need(!room.tasks[t].status.over(), "انتهت هذه المهمة. اكتب مهمة جديدة بما تريد تغييره.")?;
        self.put_aside(room, t)?;
        let id = room.tasks[t].id.clone();
        let first = room.messages.iter_mut().find(|m| m.task.as_ref() == Some(&id) && m.from != Some(Who::App));
        let kept = first.map(|m| {
            m.text = words.clone();
            m.id.clone()
        });
        room.messages.retain(|m| m.task.as_ref() != Some(&id) || Some(&m.id) == kept.as_ref());
        let old = std::mem::take(&mut room.tasks[t]);
        let go = matches!(old.status, TaskState::Running | TaskState::Queued);
        room.tasks[t] = Task {
            id,
            text: words,
            status: if go { TaskState::Queued } else { TaskState::Paused },
            why: if go {
                String::new()
            } else {
                "عدّلتها. اضغط أكمل ليبدؤوا بها من جديد.".into()
            },
            image: old.image,
            from: old.from,
            preview: old.preview,
            mode: old.mode,
            limit: old.limit,
            pace: old.pace,
            contest: old.contest,
            solo: old.solo,
            at: old.at,
            cap: MAX_TURNS,
            spent: old.spent,
            more: old.more,
            ..Default::default()
        };
        if let Some(d) = old.drive {
            crate::drive::begin(&mut room.tasks[t], d.orders);
        }
        self.save(room);
        self.next(room);
        self.later.push_back(Later::Nudge(room.id.clone()));
        Ok(())
    }
    fn stop_task(&mut self, room: &mut Room, t: usize) -> Act {
        need(!room.tasks[t].status.over(), "المهمة متوقفة من قبل.")?;
        if room.auto && room.tasks[t].status != TaskState::Queued {
            room.auto = false; // stopping means stopping, not choosing something else
            self.say(room, Who::App, "أوقفتهم، ورجع القرار لك.", Value::Null);
        }
        let x = &mut room.tasks[t];
        (x.start_at, x.held, x.resume_at) = (None, false, None);
        (x.halted, x.shut) = (None, false);
        (x.cut, x.was) = (None, String::new());
        x.status = TaskState::Paused;
        x.why = "أوقفتها أنت.".into();
        hold(x, "أوقفتها أنت.");
        let id = x.id.clone();
        let his = |q: &Turn| q.task.as_ref() == Some(&id);
        room.waiting.retain(|q| !his(q));
        let l: Vec<String> = turns_of(room).filter(|q| his(q)).map(|q| q.id.clone()).collect();
        l.iter().for_each(|id| self.abort(id));
        room.turn.take_if(|q| his(q) && q.status != TurnState::Running);
        Ok(())
    }
    /// What he left empty follows the team's own suggestion, so a question never holds the night up.
    pub(crate) fn settle_questions(&mut self, room: &mut Room, t: usize, picks: &[String]) {
        let x = &mut room.tasks[t];
        let answer = |(i, q): (usize, &batriq_core::model::Question)| {
            let own = picks.get(i).map_or("", |p| head(trim(p), 300));
            let first = q.options.first().cloned().unwrap_or_default();
            Answer {
                text: q.text.clone(),
                pick: if own.is_empty() { first } else { own.into() },
                by: if own.is_empty() { "team" } else { "user" }.into(),
                ..Default::default()
            }
        };
        let all: Vec<Answer> = x.questions.iter().enumerate().map(answer).collect();
        let line = |a: &Answer| format!("{} {}", a.text, a.pick);
        let (mine, rest): (Vec<&Answer>, Vec<&Answer>) = all.iter().partition(|a| a.by == "user");
        let (mine, rest) = (dashes(mine.into_iter().map(line)), dashes(rest.into_iter().map(line)));
        x.answered = Some(all);
        let id = x.id.clone();
        if !mine.is_empty() {
            self.say(room, Who::User, mine, json!({ "task": id, "answer": true }));
        }
        if !rest.is_empty() {
            self.say(room, Who::App, format!("أخذوا باقتراحهم:\n{rest}"), json!({ "task": id }));
        }
    }
    /// What was planned rests on something that is no longer so. Nothing was made yet.
    fn replan(&mut self, room: &mut Room, t: usize) {
        let id = room.tasks[t].id.clone();
        let his = |q: &Turn| q.task.as_ref() == Some(&id);
        let planning = at_once(room).any(|q| his(q) && q.kind == Kind::Plan);
        let had = !room.tasks[t].goals.is_empty() || planning;
        let about = |q: &Turn| his(q) && matches!(q.kind, Kind::Plan | Kind::Review);
        self.drop_turns(room, about);
        room.waiting.retain(|q| !about(q));
        let x = &mut room.tasks[t];
        (x.gaps, x.planner, x.revisions) = (None, None, None);
        (x.locked, x.revised, x.plan_ok) = (false, false, false);
        x.answers.clear();
        x.goals.clear();
        x.reviews.clear();
        x.reviewed.clear();
        x.summary.clear();
        if had {
            let text = "جوابك غيّر اقتراحهم، فيعيدون الخطة عليه قبل أن يكتبوا شيئاً.";
            self.say(room, Who::App, text, json!({ "task": id }));
        }
    }

    // ---- when the work stops ----
    /// The owner is not here: whatever works by itself goes on.
    pub(crate) fn alone(&mut self, room: &mut Room, t: usize) {
        room.tasks[t].solo = true;
        let id = &room.tasks[t].id;
        room.waiting
            .retain(|q| q.task.as_ref() != Some(id) || q.kind == Kind::Draw || q.member.is_some_and(|m| self.site(m)));
        let text = "صاحب المشروع غير موجود. يكمل من يعمل وحده، بما فيه المواقع المفعّلة تلقائياً.";
        self.say(room, Who::App, text, Value::Null);
    }
    pub(crate) fn pause(&mut self, room: &mut Room, t: usize, why: &str, resume_at: Option<i64>) {
        let auto = room.auto;
        let x = &mut room.tasks[t];
        let (mut why, mut at) = (why.to_string(), resume_at.filter(|at| *at > 0));
        if auto && at.is_none() {
            x.again += 1;
            if x.again <= AGAIN {
                at = Some(now_ms() + 10 * MIN);
                why = format!("{why} يعيدون المحاولة وحدهم بعد عشر دقائق.");
            }
        }
        x.status = TaskState::Paused;
        x.stuck = None;
        hold(x, &why);
        x.why = why;
        x.resume_at = at;
        self.save(room);
    }
    pub(crate) fn wait_for(&mut self, room: &mut Room, t: usize, l: &[Who]) {
        let now = now_ms();
        let at = l.iter().map(|m| self.until(*m).max(self.dry(*m))).min().unwrap_or(now);
        let blocked = l.iter().any(|m| self.blocked.get(m).is_some_and(|b| b.until > now));
        let empty = |m: &Who| {
            let l = self.usage.get(m).into_iter().flatten();
            l.filter(|w| w.resets.is_some_and(|r| r > now)).any(|w| w.left.is_some_and(|n| n <= who::LOW))
        };
        let names = names(l);
        let first = l.iter().find(|m| self.until(**m) == at).and_then(|m| self.blocked.get(m)).map(|b| b.why.clone());
        let cut = l.iter().any(|m| self.blocked.get(m).is_some_and(|b| b.cause == Cause::Net && b.until > now));
        let first = if cut && !self.online { Some(OFFLINE.into()) } else { first };
        let paint = !l.is_empty() && l.iter().all(|m| self.until(*m) == 0 && self.dry(*m) > 0);
        let first = if paint {
            Some(format!("باقي الصور فقط، وانتهت حصة الصور عند {names}."))
        } else {
            first
        };
        let why = first.filter(|w| !w.is_empty()).unwrap_or_else(|| {
            if !blocked && !l.iter().all(empty) {
                format!("بقي لك {}% أو أقل من حصة {names}، وهو الحد الذي وضعته.", self.set.floor)
            } else {
                format!("انتهى رصيد {names}.")
            }
        });
        room.tasks[t].held = true;
        room.tasks[t].was = why.clone();
        let when = batriq_core::when::spoken(at);
        self.pause(room, t, &format!("{why} يكملون وحدهم {when} إن بقي التطبيق مفتوحاً."), Some(at));
    }
}
const OFFLINE: &str = "انقطع الإنترنت عن الجهاز.";
const HALTED: &str = "أوقفت الكل.";
pub(crate) const MOVED: &str = "تغيّرت حالة المهمة. حدّث الصفحة.";
const ALONE: &str = "لا يوجد عضو يعمل وحده في الفريق. فعّل العمل التلقائي للموقع أو اختر برنامج الجهاز.";
/// A goal that waits for the owner.
fn open_goal(room: &Room, t: usize, id: &str) -> Told<usize> {
    let at = room.tasks[t].goals.iter().position(|g| g.id == id && g.status == GoalState::NeedsYou);
    at.ok_or_else(|| UserError::new("تغيّر هذا الهدف. حدّث الصفحة."))
}
