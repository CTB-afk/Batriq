//! What comes next in a room. It is always worked out from the saved state, so nothing is lost when the app stops in the middle.
use crate::desk::asking;
use crate::kit::settle_slips;
use crate::looking::known;
use crate::rights::{For, May};
use crate::who::Auditor;
use crate::*;
use batriq_core::answers::absent_code;
use batriq_core::clock::{hold, resumed};
use batriq_core::context::locked_by;
use batriq_core::experts::{kind_of, score};
use batriq_core::gate;
use batriq_core::limits::lighter;
use batriq_core::model::{Art, Goal, GoalState, GoalType, Good, How, Limit, Op, Rule};
use batriq_core::project::{FileText, has, key_files, picture, read_text};
use batriq_core::prompts::{self, Check, Decide, Files, Item, KeyFile, MAX_EDIT, MAX_PARTS, Report, Work};
use batriq_core::re;
use batriq_core::sources::cite_list;
use batriq_core::text::{Find, len};
use batriq_core::usage::Pace;
use batriq_core::when::ms;

/// Pictures drawn beside other work at one time.
const ASIDE: usize = 3;
/// The owner is waited for this long before the others go on without him.
const PATIENCE: i64 = 20 * MIN;
/// Fewer than the failures that stop a task: this look must never be what holds the work.
const MAX_SECOND: u32 = 2;

/// What one piece of work is given to somebody for.
enum Hand {
    Draw,
    /// `easy`: with less thinking, and by a lighter model when his program names one.
    Work {
        prior: Option<String>,
        full: bool,
        opens: bool,
        cites: bool,
        easy: bool,
        model: Option<String>,
        /// The model for light pieces takes it.
        via: Option<String>,
    },
    Check,
}
/// What a step knows about the project.
struct Here {
    root: PathBuf,
    made: Vec<String>,
    names: Vec<String>,
    crew: Vec<Who>,
    base: Turn,
}
/// Is what this goal builds on there, or so far that it need not be waited for?
pub(crate) fn settled(t: &Task, id: &str) -> bool {
    t.goal(id).is_none_or(|x| {
        (x.awaited.is_some() && (t.solo || x.early)) || matches!(x.status, GoalState::Done | GoalState::NeedsYou)
    })
}
/// Written, and still with its reviewer or being mended: what it offers is known, so what is built on it can begin.
fn drafted(t: &Task, id: &str) -> bool {
    t.goal(id).is_some_and(|x| {
        let there = x.status == GoalState::Check || (x.status == GoalState::Todo && x.tries > 0);
        there && x.what == GoalType::File && x.draft.is_some() && x.needs.iter().all(|n| settled(t, n))
    })
}
/// Code that may begin before what it needs is accepted. Tests and guides describe what is finished, so they wait; so does its own review.
fn begins(t: &Task, g: &Goal) -> bool {
    let last = re!(r"\.(md|txt)$|(^|[\/_.-])(tests?|spec|verify)([\/_.-]|$)", "i").is(g.path());
    let first = g.status == GoalState::Todo && g.what == GoalType::File && g.tries == 0;
    // not from a draft of this same file, nor from what he asked for himself and has to judge
    let apart = |id: &str| t.goal(id).is_some_and(|x| x.file != g.file && x.ask_for.as_ref() != Some(&g.id));
    first && !last && g.needs.iter().all(|id| settled(t, id) || (apart(id) && drafted(t, id)))
}
/// Something else of his that he can do now.
fn has_next(t: &Task, at: usize, who: Who) -> bool {
    let ready = |(i, o): (usize, &Goal)| {
        i != at && o.member == Some(who) && o.status == GoalState::Todo && o.needs.iter().all(|id| settled(t, id))
    };
    t.goals.iter().enumerate().any(ready)
}
/// A piece that stopped, and whose file a later piece wrote: there is nothing left of it to decide.
fn written_since(t: &mut Task) {
    let done: Vec<(usize, String, Option<Who>)> =
        t.goals.iter().enumerate().filter(|(_, g)| g.done()).map(|(i, g)| (i, g.path().to_string(), g.by)).collect();
    for (i, g) in t.goals.iter_mut().enumerate().filter(|(_, g)| g.status == GoalState::NeedsYou && !drive::his(g)) {
        let Some((_, _, by)) = done.iter().find(|(at, f, _)| *at > i && !f.is_empty() && f == g.path()) else {
            continue;
        };
        (g.status, g.by, g.why) = (GoalState::Done, *by, "كُتب ملفه في هدف لاحق".into());
        g.problems.clear();
    }
}
/// The texts of these files. A picture, or a file that is too big, is not among them.
pub(crate) fn texts<'a>(root: &Path, l: impl IntoIterator<Item = &'a String>, most: u64) -> Vec<Item> {
    let l = unique(l).into_iter().filter(|f| !f.is_empty() && !picture(f));
    l.filter_map(|f| Some(Item::new(f, read_text(root, f, most)?))).collect()
}
pub(crate) const USUAL: u64 = 400_000;
const ALL: u64 = 2_000_000;
fn key(l: Vec<FileText>) -> Vec<KeyFile> {
    l.into_iter().map(|f| KeyFile { name: f.name, text: f.text, named: f.named }).collect()
}
pub(crate) fn of(task: &Task) -> impl Fn(&Turn) -> bool + use<> {
    let id = task.id.clone();
    move |q| q.task.as_ref() == Some(&id)
}
fn shots(t: &Task) -> Vec<String> {
    if t.drive.as_ref().is_some_and(|d| !d.orders.on("visual")) {
        return vec![]; // he turned the look at pictures off, and the end says so
    }
    // the tablet and the dark look were judged by the lab
    let two = |k: &String| k == "phone" || k == "desktop";
    t.trial.iter().flat_map(|x| x.shots.iter().filter(|(k, _)| two(k)).map(|(_, f)| f)).cloned().collect()
}

impl Rooms {
    /// Looks at everything again: a subscription came back, a time arrived, or nobody answered. Called every 20 seconds.
    pub fn wake(&mut self) {
        let ids = self.ids();
        let each = |s: &mut Self, f: &mut dyn FnMut(&mut Self, &mut Room)| {
            for id in &ids {
                s.with(id, |s, room| f(s, room));
            }
        };
        each(self, &mut |s, room| {
            for i in 0..room.tasks.len() {
                let t = &mut room.tasks[i];
                if t.status == TaskState::Paused && t.resume_at.is_some_and(|at| at <= now_ms()) {
                    t.resumed |= !t.goals.is_empty();
                    (t.start_at, t.resume_at, t.held, t.errors) = (None, None, false, 0);
                    t.status = TaskState::Queued;
                    (t.cut, t.was) = (None, String::new());
                    (t.shut, t.halted) = (false, None);
                    t.why.clear();
                    s.save(room);
                    s.next(room);
                }
            }
        });
        each(self, &mut |s, room| {
            // one that waited for a task somewhere else
            if room.turn.is_none() && room.tasks.iter().any(|t| t.status == TaskState::Queued && t.after.is_some()) {
                s.next(room);
            }
            // nobody answered
            let open = |t: &Task| t.status == TaskState::Running && !t.questions.is_empty() && t.answered.is_none();
            if room.turn.is_none() && room.tasks.iter().any(|t| open(t) && !asking(room, t)) {
                s.next(room);
            }
        });
        each(self, &mut |s, room| {
            let asked = !room.chat.is_empty();
            if room.turn.is_none() && (asked || room.auto || room.tasks.iter().any(|t| t.status == TaskState::Queued)) {
                s.next(room);
            }
        });
        each(self, &mut |s, room| {
            // nobody came: do not let a whole night pass on one copy and paste
            for i in 0..room.tasks.len() {
                let t = &room.tasks[i];
                if t.status != TaskState::Running
                    || t.solo
                    || room.turn.is_some()
                    || !room.team.iter().any(|m| s.auto(*m))
                {
                    continue;
                }
                let his = of(t);
                let held = room.waiting.iter().filter(|q| his(q) && q.kind != Kind::Opinion);
                if let Some(last) = held.filter_map(|q| ms(&q.since)).max()
                    && now_ms() - last.max(room.seen.unwrap_or(0)) > PATIENCE
                {
                    s.alone(room, i);
                    s.save(room);
                    s.next(room);
                }
            }
        });
        each(self, &mut |s, room| {
            let seen = room.seen.unwrap_or(0);
            let late = |q: &&Turn| {
                q.kind == Kind::Opinion && !q.late && now_ms() - ms(&q.since).unwrap_or(0).max(seen) > PATIENCE
            };
            let l: Vec<String> = room.waiting.iter().filter(late).map(|q| q.id.clone()).collect();
            l.iter().for_each(|id| s.go_on(room, id));
        });
        each(self, &mut |s, room| {
            // a member may be available again
            let on = room.tasks.iter().any(|t| t.status == TaskState::Running);
            if room.turn.is_none() && !room.waiting.is_empty() && on {
                s.next(room);
            }
        });
        self.settle();
    }
    /// A time that was waited for in one room has come.
    pub fn tick(&mut self, id: &str) {
        self.with(id, |s, room| s.next(room));
        self.settle();
    }
    /// Two chats of one project never write to it at the same time: the second waits its turn.
    pub(crate) fn busy(&self, room: &Room) -> bool {
        let at = self.at(room);
        let works = |r: &Room| {
            r.turn.as_ref().is_some_and(|q| q.status == TurnState::Running)
                || r.tasks.iter().any(|t| t.status == TaskState::Running)
        };
        self.rooms.values().any(|r| !r.id.is_empty() && r.id != room.id && works(r) && self.at(r) == at)
    }
    /// The other chats of this project that wait for their turn.
    pub(crate) fn nudge(&mut self, room: &Room) {
        let at = self.at(room);
        let waits = |r: &Room| {
            !r.id.is_empty()
                && r.id != room.id
                && r.turn.is_none()
                && r.tasks.iter().any(|t| t.status == TaskState::Queued)
        };
        let l: Vec<String> =
            self.rooms.values().filter(|r| waits(r) && self.at(r) == at).map(|r| r.id.clone()).collect();
        self.later.extend(l.into_iter().map(Later::Next));
    }
    pub(crate) fn nudge_all(&mut self) {
        let waits = |r: &&Room| r.turn.is_none() && r.tasks.iter().any(|t| t.status == TaskState::Queued);
        let l: Vec<String> = self.rooms.values().filter(waits).map(|r| r.id.clone()).collect();
        self.later.extend(l.into_iter().map(Later::Next));
    }
    /// May something start beside the main turn? Only pieces of a plan that is settled, and never beside a decision about the whole.
    fn beside(room: &Room) -> bool {
        room.turn.as_ref().is_some_and(|q| {
            q.status == TurnState::Running
                && !q.dropped
                && matches!(q.kind, Kind::Work | Kind::Check | Kind::Draw | Kind::Chat)
        })
    }
    pub(crate) fn next(&mut self, room: &mut Room) {
        if (room.turn.is_some() && !Self::beside(room)) || room.gone || self.closed {
            return;
        }
        match self.step(room) {
            Ok(()) => {
                if room.stuck.take().is_some() {
                    self.say(room, Who::App, "رجع كل شيء، ونكمل.", Value::Null);
                    self.save(room);
                }
            }
            Err(e) => {
                e.log();
                let why = e.told().text;
                let hit = self.hit.take();
                let on = room.tasks.iter().position(|t| t.status == TaskState::Running);
                if let (Some(f), Some(t)) = (&hit, on) {
                    return self.stop_at(room, t, f.clone());
                }
                if let Some(t) = room.tasks.iter().position(|t| t.status == TaskState::Running) {
                    self.pause(room, t, &why, None); // for example, the project folder was moved
                } else if room.stuck.as_ref() != Some(&why) {
                    // nothing is running: said once, tried again by the timer
                    let text = format!("{why} نشيّك كل شوي، ويكملون وحدهم لما ينحل.");
                    self.say(room, Who::App, text, Value::Null);
                    room.stuck = Some(why);
                    self.save(room);
                }
            }
        }
    }
    fn step(&mut self, room: &mut Room) -> Act {
        self.next_chat(room)?;
        if self.rests.get(&room.id).is_some_and(|at| *at > now_ms()) || self.shut(room) {
            return Ok(());
        }
        self.rests.remove(&room.id);
        let is = |s: TaskState| move |t: &Task| t.status == s;
        let at = room.tasks.iter().position(is(TaskState::Running));
        let at = match at {
            Some(i) => Some(i),
            None => match self.next_in_line(room) {
                board::Line::Now(i) => Some(i),
                board::Line::Waits => return Ok(()),
                board::Line::Empty => None,
            },
        };
        if room.turn.is_some() {
            let on = |t: &Task| t.status == TaskState::Running && !t.goals.is_empty() && t.plan_ok && t.turns < t.cap;
            if !at.is_some_and(|i| on(&room.tasks[i])) {
                return Ok(());
            }
        }
        let Some(t) = at else { return self.further(room) };
        if room.tasks[t].status == TaskState::Queued {
            if self.busy(room) {
                return Ok(()); // another chat of this project is working
            }
            if room.tasks[t].goals.is_empty() {
                room.tasks[t].resumed = false;
            } else {
                self.sound(room, t)?;
            }
            // before this task touches anything
            let made = room.made.len();
            room.tasks[t].base.get_or_insert(made);
            room.good.get_or_insert_with(|| Good { made, at: now(), kind: "start".into(), ..Default::default() });
            resumed(&mut room.tasks[t]);
            room.tasks[t].status = TaskState::Running;
        }
        if self.spent_up(room, t) || self.no_more(room, t) || self.at_the_limit(room, t) {
            return Ok(());
        }
        let task = &mut room.tasks[t];
        if task.turns >= task.cap && room.auto && task.cap < 400 {
            task.cap += MAX_TURNS;
        }
        if task.turns >= task.cap {
            let why = format!("استخدموا {} دوراً دون أن ينتهوا. راجع ما وصلوا إليه، ثم اضغط أكمل إن أردت.", task.turns);
            self.pause(room, t, &why, None);
            return Ok(());
        }
        let root = self.base(room)?;
        let made = self.outputs(room);
        let names = if room.folder.is_some() { self.listed(room, &root, 300) } else { made.clone() };
        let task = &room.tasks[t];
        let base =
            Turn { task: Some(task.id.clone()), images: task.image.iter().cloned().collect(), ..Default::default() };
        let here = Here { crew: self.crew(room, task.solo), root, made, names, base };
        if room.tasks[t].goals.is_empty() {
            return self.toward_plan(room, t, &here);
        }
        if !room.tasks[t].plan_ok && self.plan_looked_at(room, t, &here)? {
            return Ok(());
        }
        // only now does his answer hold anything up
        let task = &room.tasks[t];
        if asking(room, task) && !task.goals.iter().any(|g| g.by.is_some()) {
            self.save(room);
            return Ok(());
        }
        if !task.questions.is_empty() && task.answered.is_none() {
            self.settle_questions(room, t, &[]);
        }
        if !room.auto && self.stops_at(room, t, "build") {
            return Ok(());
        }
        if self.look_first(room, t) {
            return Ok(());
        }
        if room.tasks[t].preview && !room.auto {
            room.tasks[t].status = TaskState::Approve;
            hold(&mut room.tasks[t], "تنتظر موافقتك على الخطة.");
            self.save(room);
            return Ok(());
        }
        self.hand_out(room, t, &here)
    }
    /// They answer in order, and nobody who asks waits for a file to be finished.
    fn next_chat(&mut self, room: &mut Room) -> Act {
        if at_once(room).any(|q| q.kind == Kind::Chat) {
            return Ok(());
        }
        while !room.chat.is_empty() {
            let c = room.chat[0].clone();
            let Some(m) = c.member else {
                room.chat.remove(0);
                continue;
            };
            if let Some(why) = self.no_way(room, c.ask.as_deref()) {
                // he chose that one by himself: nobody else is asked in its place without a word
                room.chat.remove(0);
                self.say(room, Who::App, why, json!({ "ask": c.ask, "code": { "mode": "lost" } }));
                self.save(room);
                continue;
            }
            let prompt = match self.asked_of(room, c.ask.as_deref()) {
                Some((mode, sheet)) => prompts::code(&self.desk(room), m, mode, &sheet, &room.messages, c.back),
                None => prompts::chat(&self.desk(room), m, &room.messages, c.image.as_deref(), c.back),
            };
            let prompt = prompt.map_err(broke)?;
            let aside = room.turn.is_some();
            let q = Turn {
                kind: Kind::Chat,
                member: Some(m),
                image: c.image,
                ask: c.ask,
                back: c.back,
                via: c.via,
                aside,
                prompt,
                ..Default::default()
            };
            // a question that may not be sent now is kept
            let went = self.start(room, q)?;
            room.chat.remove(0);
            if went {
                break;
            }
        }
        Ok(())
    }
    pub(crate) fn waits(room: &Room, t: usize, kind: Kind) -> bool {
        let his = of(&room.tasks[t]);
        room.waiting.iter().any(|q| his(q) && q.kind == kind)
    }
    fn files_of(&self, room: &Room, t: usize, here: &Here) -> Files {
        let named = room.folder.is_some();
        let key = if named { key(key_files(&here.root, &here.names, &room.tasks[t].text)) } else { vec![] };
        Files { names: here.names.clone(), key }
    }
    /// The talk, what has to be looked up, the requirements, and the plan.
    fn toward_plan(&mut self, room: &mut Room, t: usize, here: &Here) -> Act {
        if room.tasks[t].meet.is_some() {
            return self.meeting(room, t, &here.crew, &here.base);
        }
        self.look_back(room, t);
        let crew = &here.crew;
        if Self::waits(room, t, Kind::Spec)
            || Self::waits(room, t, Kind::Plan)
            || self.studying(room, t, crew, &here.base)?
        {
            return Ok(());
        }
        let files = self.files_of(room, t, here);
        let task = &room.tasks[t];
        if !task.mode.is_empty() {
            if self.discuss(room, t, crew, &here.base, &files)? {
                return Ok(());
            }
            return self.sum_up(room, t, crew, &here.base);
        }
        // with little to be used, the one who says how big it is speaks for all
        let many = crew.len() > 1 && task.pace != Pace::Saver;
        let talk = !task.small && (many || (task.opinions.is_empty() && task.reqs.is_none()));
        if talk && self.discuss(room, t, crew, &here.base, &files)? {
            return Ok(());
        }
        // who took no side rules what stayed open
        let task = &room.tasks[t];
        let settled = task.reqs.is_some() && task.agreed.is_some();
        let sides: &[Who] = if settled { &[] } else { &task.sides };
        let not: Vec<Who> = task.passed.iter().chain(sides).copied().collect();
        let Some(lead) = self.lead(room, task, &not) else {
            self.wait_for(room, t, crew);
            return Ok(());
        };
        if task.led.as_ref().and_then(|l| l.member) != Some(lead) {
            let good = score(lead, &self.past(room), None).filter(|_| crew.len() > 1);
            let why = good
                .map_or(String::new(), |s| format!("{}% من أعماله انقبلت من أول مراجعة", (s * 100.0 + 0.5).floor()));
            let id = task.id.clone();
            if !why.is_empty() {
                self.say(room, Who::App, format!("يقود الخطة {}: {why}.", lead.name()), json!({ "task": id }));
            }
            room.tasks[t].led = Some(batriq_core::model::Led { member: Some(lead), why, ..Default::default() });
        }
        let task = &room.tasks[t];
        if task.reqs.is_none() || (!task.debate.is_empty() && task.agreed.is_none()) {
            let offered = self.offer_skills(&task.text, Some(room), &task.needs);
            let menu = self.shown(room, t, &offered);
            let task = &room.tasks[t];
            let ask = !task.solo && !room.auto && task.from.is_none() && !task.small && task.questions.is_empty();
            let limits = self.limits(room, None);
            let prompt = prompts::spec(&self.desk(room), lead, task, &files, ask, &menu, &limits).map_err(broke)?;
            self.start(room, Turn { kind: Kind::Spec, member: Some(lead), prompt, ..here.base.clone() })?;
            self.save(room);
        } else if !room.auto && self.stops_at(room, t, "plan") {
            return Ok(());
        } else if !self.fitting(room, t, crew, &here.base)? {
            let task = &room.tasks[t];
            let prompt = prompts::plan(&self.around(room, task), lead, task, &files, &self.aids(task), false);
            let prompt = prompt.map_err(broke)?;
            self.start(room, Turn { kind: Kind::Plan, member: Some(lead), prompt, ..here.base.clone() })?;
        }
        Ok(())
    }
    /// The others look at the plan together; it is changed once, and what they said is answered in it. True while that goes on.
    fn plan_looked_at(&mut self, room: &mut Room, t: usize, here: &Here) -> Act<bool> {
        let task = &room.tasks[t];
        let his = of(task);
        let looks = |m: Option<Who>| {
            let mut l = at_once(room).chain(&room.waiting);
            l.any(|q| his(q) && q.kind == Kind::Review && (m.is_none() || q.member == m))
        };
        let due = here.crew.iter().copied().filter(|x| {
            Some(*x) != task.planner
                && self.alone_in(task, *x)
                && self.free(*x)
                && !task.reviewed.contains(x)
                && !looks(Some(*x))
        });
        let mut due: Vec<Who> = due.collect();
        if task.pace == Pace::Saver {
            due.truncate(usize::from(task.reviewed.is_empty() && !looks(None)));
        }
        if !due.is_empty() {
            for (i, m) in due.into_iter().enumerate() {
                let task = &room.tasks[t];
                let prompt = prompts::review(&self.desk(room), m, task, &self.aids(task)).map_err(broke)?;
                let aside = i > 0 || room.turn.is_some();
                self.start(room, Turn { kind: Kind::Review, member: Some(m), aside, prompt, ..here.base.clone() })?;
            }
            return Ok(true);
        }
        if looks(None) {
            return Ok(true);
        }
        let against = !task.revised && task.reviews.iter().any(|x| x.ok == Some(false));
        let lead = if against {
            task.planner.filter(|p| self.auto(*p) && self.free(*p)).or_else(|| self.lead(room, task, &[]))
        } else {
            None
        };
        if Self::waits(room, t, Kind::Plan) {
            return Ok(true);
        }
        if let Some(lead) = lead.filter(|m| self.autonomous(*m)) {
            let files = self.files_of(room, t, here);
            let prompt = prompts::plan(&self.around(room, task), lead, task, &files, &self.aids(task), true);
            let prompt = prompt.map_err(broke)?;
            let q = Turn { kind: Kind::Plan, revise: true, member: Some(lead), prompt, ..here.base.clone() };
            self.start(room, q)?;
            return Ok(true);
        }
        room.tasks[t].plan_ok = true;
        self.share(room, t);
        Ok(false)
    }

    // ---- handing out the work ----
    /// Every goal that is ready: the ones for a website are handed over together, and the first one a program can do starts now.
    fn hand_out(&mut self, room: &mut Room, t: usize, here: &Here) -> Act {
        let crew = &here.crew;
        let painters: Vec<Who> = self.makers(room).into_iter().filter(|m| crew.contains(m)).collect();
        for g in 0..room.tasks[t].goals.len() {
            let (task, x) = (&room.tasks[t], &room.tasks[t].goals[g]);
            if !x.image()
                || x.status != GoalState::Todo
                || x.awaited.is_some()
                || matches!(x.art, Some(Art::Reference | Art::Pick))
            {
                continue;
            }
            let own = self.painters(room, Some(x));
            // pages can point at it before it exists
            let absent = task.solo && painters.is_empty() && own.is_empty();
            let png = x.draft.is_none() || x.file.as_deref().is_some_and(|f| f.ends_with(".png"));
            // drawn here, and its name is settled now: whoever writes the page does not wait to see it
            let early = self.can.fit && x.asked_by.is_none() && png && own.iter().any(|m| self.auto(*m));
            if absent || early {
                let name = self.picture_name(room, t, g)?;
                let x = &mut room.tasks[t].goals[g];
                x.awaited = Some(format!("{name}.png"));
                x.early |= early && !absent;
            }
        }
        if Self::waits(room, t, Kind::Decide) {
            return Ok(());
        }
        self.set_aside(room, t);
        let left = |g: &Goal| g.status == GoalState::Todo;
        if room.tasks[t].goals.iter().any(left)
            && let Some(why) = self.nobody_writes(room, crew)
        {
            // he changes it himself: trying again alone would change nothing
            room.tasks[t].status = TaskState::Paused;
            hold(&mut room.tasks[t], &why);
            (room.tasks[t].why, room.tasks[t].resume_at) = (why, None);
            self.save(room);
            return Ok(());
        }
        if self.rule(room, t, here)? {
            return Ok(());
        }
        let closed = self.closed(room, Some(&room.tasks[t]));
        let looking = self.looking(room, t, crew, &here.base)?;
        let mut out: Option<Vec<Who>> = None;
        for g in 0..room.tasks[t].goals.len() {
            if let Some(able) = self.hand_goal(room, t, g, here, &painters, &closed, looking)? {
                out.get_or_insert(able);
            }
        }
        if looking || Self::wishes(room, &room.tasks[t]) || at_once(room).any(|q| q.kind != Kind::Study) {
            self.save(room); // the whole is looked at when nobody is changing it
            return Ok(());
        }
        let task = &room.tasks[t];
        let his = of(task);
        let held: Vec<&Turn> = room.waiting.iter().filter(|q| his(q) && q.kind != Kind::Opinion).collect();
        let left =
            |g: &Goal| matches!(g.status, GoalState::Todo | GoalState::Check) && !(task.solo && g.awaited.is_some());
        let any_left = task.goals.iter().any(left);
        // Only pictures are missing and the owner is away: the audit does not have to wait for them.
        let hold_on = !task.report.is_empty() || held.iter().any(|q| q.kind != Kind::Draw) || any_left || !task.solo;
        if !held.is_empty() && hold_on {
            self.save(room);
            return Ok(());
        }
        if let Some(out) = out {
            self.wait_for(room, t, &out);
            return Ok(());
        }
        if any_left {
            self.pause(room, t, "لا يوجد هدف يمكن البدء به. أوقف المهمة واكتبها من جديد.", None);
            return Ok(());
        }
        self.wrap_up(room, t, here)
    }
    /// A piece of work that was refused too often: a member who did not write it decides. True when he was asked.
    fn rule(&mut self, room: &mut Room, t: usize, here: &Here) -> Act<bool> {
        let task = &room.tasks[t];
        let most = Rooms::looks(room);
        let hard = |g: &&Goal| {
            let his = room.clashes.iter().any(|c| c.goal.as_ref() == Some(&g.id));
            g.status == GoalState::NeedsYou
                && !his
                && !drive::his(g)
                && !g.ruled
                && (room.auto || (g.tries >= most && g.rulings == 0))
        };
        let Some(g) = task.goals.iter().find(hard) else { return Ok(false) };
        let mut can = here.crew.iter().copied().filter(|m| self.autonomous(*m) && self.free(*m));
        let judge = can.clone().find(|m| Some(*m) != g.by).or(can.next());
        let Some(judge) = judge.filter(|_| room.turn.is_none() && live(room).next().is_none()) else {
            return Ok(false);
        };
        let text = match &g.draft {
            Some(d) if g.what == GoalType::File => Some(read_string(&self.dir(room, d))?),
            _ => None,
        };
        let o =
            Decide { content: text.as_deref(), again: g.rulings == 0, may: room.auto, here: !room.auto && !task.solo };
        let prompt = prompts::decide(&self.desk(room), judge, task, g, &o).map_err(broke)?;
        let images = g.draft.iter().filter(|_| g.image()).cloned().collect();
        let goal = Some(g.id.clone());
        let q = Turn { kind: Kind::Decide, member: Some(judge), goal, images, prompt, ..here.base.clone() };
        self.start(room, q)?;
        Ok(true)
    }
    /// One goal. Gives who could do it when none of them is available now.
    #[allow(clippy::too_many_arguments)]
    fn hand_goal(
        &mut self,
        room: &mut Room,
        t: usize,
        at: usize,
        here: &Here,
        painters: &[Who],
        closed: &[Limit],
        looking: bool,
    ) -> Act<Option<Vec<Who>>> {
        let task = &room.tasks[t];
        let g = &task.goals[at];
        let todo = g.status == GoalState::Todo;
        if let Some(l) = g.file.as_deref().filter(|_| todo).and_then(|f| locked_by(closed, f)) {
            let why = format!("{} ممنوع تغييره: {}", g.path(), l.text);
            needs_you(&mut room.tasks[t].goals[at], why);
            return Ok(None);
        }
        let of_goal = |q: &Turn| q.goal.as_ref() == Some(&g.id);
        let his = of(task);
        let same_file = |q: &Turn| {
            let f = q.goal.as_deref().filter(|_| his(q)).and_then(|id| task.goal(id)).and_then(|x| x.file.as_ref());
            g.file.is_some() && f == g.file.as_ref()
        };
        let early = !g.needs.iter().all(|id| settled(task, id));
        let ready = matches!(g.status, GoalState::Todo | GoalState::Check)
            && (!early || begins(task, g))
            && !room.waiting.iter().any(of_goal)
            && !at_once(room).any(|q| self.saving || of_goal(q) || same_file(q))
            && !(looking && todo && g.what == GoalType::File);
        if !ready {
            return Ok(None);
        }
        // their pictures are used up, and somebody draws again when the first of them can
        if todo
            && g.image()
            && painters.iter().any(|m| self.dry(*m) > 0)
            && painters.iter().all(|m| self.dry(*m) > 0 || !self.free(*m))
        {
            return Ok(Some(painters.to_vec()));
        }
        if todo {
            self.staffed(room, t, at);
        }
        let pick = if todo { self.who_makes(room, t, at, here, painters) } else { self.who_judges(room, t, at, here) };
        let (who, moved) = match pick {
            Pick::Him(who, moved) => (who, moved),
            Pick::Later => return Ok(None),
            Pick::Out(l) => return Ok(Some(l)),
            Pick::Nobody => {
                needs_you(&mut room.tasks[t].goals[at], "لا أحد في الفريق الآن ينشئ صوراً.".into());
                return Ok(None);
            }
        };
        // nobody is kept from what is ready, and the owner is not asked to carry a draft to a website
        if early && (!self.auto(who) || has_next(&room.tasks[t], at, who)) {
            return Ok(None);
        }
        if todo {
            match self.wants(room, who, Op::Write, t, Some(at)) {
                May::Yes => {}
                May::Ask => return Ok(None),
                May::No => {
                    let why = format!("ما عند {} إذن يكتب في هذا المشروع.", who.name());
                    needs_you(&mut room.tasks[t].goals[at], why);
                    return Ok(None);
                }
            }
            self.fit_pieces(room, t, Some(at));
            self.seen_by_author(room, t, at)?;
        }
        let task_pace = room.tasks[t].pace;
        let g = &room.tasks[t].goals[at];
        let hand = match (todo, g.what) {
            (false, _) => Hand::Check,
            (true, GoalType::Image) => Hand::Draw,
            (true, GoalType::File) => {
                let prior = match &g.draft {
                    Some(d) => Some(read_string(&self.dir(room, d))?),
                    None => read_text(&here.root, g.path(), USUAL),
                };
                let easy = g.light && task_pace != Pace::Best && g.tries == 0 && g.errors == 0 && self.auto(who);
                // a light piece goes to the model he set for them, and the subscription stays for the harder ones
                let aside = self.light().filter(|_| easy).map(|l| (l.id.clone(), l.label().to_string()));
                let full = aside.is_none()
                    && self.program(who)
                    && match self.wants(room, who, Op::Commands, t, Some(at)) {
                        May::Yes => true,
                        May::Ask => return Ok(None),
                        May::No => false,
                    };
                let (task, g) = (&room.tasks[t], &room.tasks[t].goals[at]);
                // a long one is changed by its parts, which a member on a website does not do
                let most = if self.auto(who) { MAX_PARTS } else { MAX_EDIT };
                let big = prior.as_ref().map_or_else(|| has(&here.root, g.path()), |p| len(p) > most);
                if !full && big {
                    let why =
                        format!("{} كبير جداً، وتعديله كاملاً قد يضيّع جزءاً منه. اطلب ملفاً مستقلاً أو جزءاً محدداً.", g.path());
                    needs_you(&mut room.tasks[t].goals[at], why);
                    return Ok(None);
                }
                let stand = aside.clone().or_else(|| {
                    let l = self.stand_in(room.reach, who)?;
                    Some((l.id.clone(), l.label().to_string()))
                });
                let mine = self.model_for(room, who).filter(|_| stand.is_none());
                let light = self
                    .models
                    .get(&who)
                    .filter(|_| easy && mine.is_none() && stand.is_none())
                    .and_then(|l| lighter(l));
                // Work that stands on references may open pages, like a study does. Never when the owner's own files or pictures are in the message: nothing of his can then leave through a search.
                let cites = prompts::needs_sources(task, g)
                    && self.set.study
                    && self.can.source
                    && stand.is_none()
                    && self.auto(who)
                    && self.may(room, who, Op::Web, For { task: Some(&task.id), goal: Some(&g.id) }) == May::Yes;
                let opens = cites && !full && room.folder.is_none() && here.base.images.is_empty();
                let named = |id: &String| {
                    let l = self.models.get(&who).into_iter().flatten().find(|m| m.id == *id);
                    l.map_or_else(|| id.clone(), |m| m.name.clone())
                };
                let how = How {
                    chosen: mine.as_ref().map(named),
                    member: Some(who),
                    via: stand.map(|x| x.1),
                    left: self.left(who),
                    effort: easy.then(|| "low".into()),
                    model: light.map(|m| m.name.clone()),
                    ..Default::default()
                };
                let model = light.map(|m| m.id.clone());
                let hand = Hand::Work { prior, full, opens, cites, easy, model, via: aside.map(|x| x.0) };
                room.tasks[t].goals[at].how = Some(how); // its reason is known a little later
                hand
            }
        };
        let g = &room.tasks[t].goals[at];
        let art = g.art.is_some() || !g.avoid.is_empty();
        let paints = todo && g.image() && !(art && self.site(who)) && self.painters(room, Some(g)).contains(&who);
        let runs = self.auto(who) || paints;
        let image = runs && todo && g.image();
        if image && at_once(room).filter(|q| q.kind == Kind::Draw).count() >= ASIDE {
            return Ok(None);
        }
        let aside = image || (runs && room.turn.is_some());
        if todo {
            self.gives(room, t, at, who, &moved, runs);
        }
        let g = &room.tasks[t].goals[at];
        let redo = g.tries > 0 || g.fix;
        let q = Turn {
            member: Some(who),
            goal: Some(g.id.clone()),
            redo,
            here: runs && !self.auto(who),
            aside,
            ..here.base.clone()
        };
        let q = self.worded(room, t, at, here, hand, q)?;
        self.start(room, q)?;
        Ok(None)
    }
    /// Says when a goal goes to somebody else than the plan said, and why.
    fn gives(&self, room: &mut Room, t: usize, at: usize, who: Who, moved: &str, runs: bool) {
        let solo = room.tasks[t].solo;
        let g = &mut room.tasks[t].goals[at];
        let old = g.member.filter(|m| *m != who);
        let was = old.map_or("", Who::name);
        if g.member != Some(who) {
            g.why = if moved.is_empty() { format!("{was} غير متاح الآن") } else { moved.into() };
            g.member = Some(who);
            let (title, name) = (&g.title, who.name());
            let text = if !moved.is_empty() {
                format!("{moved}، فانتقل «{title}» إلى {name}.")
            } else if runs && g.image() {
                format!("ينشئ {name} «{title}» هنا على جهازك.")
            } else if solo && !old.is_some_and(|m| self.auto(m)) {
                format!("يتولى {name} «{title}» بدل {was} لأنك غير موجود.")
            } else {
                format!("{was} غير متاح لهذا الهدف الآن، فانتقل «{title}» إلى {name}.")
            };
            let (why, how) = (g.why.clone(), &mut g.how);
            if let Some(h) = how {
                h.why = why;
            }
            self.say(room, Who::App, text, Value::Null);
        } else if let Some(h) = &mut g.how {
            h.why = g.why.clone();
        }
    }
    /// The turn with its words.
    fn worded(&self, room: &Room, t: usize, at: usize, here: &Here, hand: Hand, q: Turn) -> Act<Turn> {
        let task = &room.tasks[t];
        let g = &task.goals[at];
        let who = q.member.unwrap_or(Who::App);
        let aids = self.aids(task);
        let desk = || batriq_core::prompts::Desk { makers: self.makers(room), ..self.desk(room) };
        Ok(match hand {
            Hand::Draw => {
                let images = if g.draft.is_some() { g.draft.iter().cloned().collect() } else { q.images.clone() };
                let prompt = prompts::draw(task, g, &aids).map_err(broke)?;
                Turn { kind: Kind::Draw, images, prompt, ..q }
            }
            Hand::Work { prior, full, opens, cites, easy, model, via } => {
                let desk = batriq_core::prompts::Desk {
                    full,
                    opens: opens || (cites && full && who == Who::Claude),
                    reckons: self.can.reckon && self.may(room, who, Op::Programs, For::default()) == May::Yes,
                    ..desk()
                };
                let mut items = self.texts(room, &here.root, g.reads.iter().chain(&here.made), USUAL);
                items.retain(|f| Some(&f.name) != g.file.as_ref());
                for x in g.needs.iter().filter(|id| drafted(task, id)).filter_map(|id| task.goal(id)) {
                    let text = read_string(&self.dir(room, x.draft.as_deref().unwrap_or("")))?;
                    let by = x.by.map_or("", Who::name);
                    let now = if x.problems.is_empty() {
                        "وهي عند المراجع الآن".to_string()
                    } else {
                        format!("ويصلح كاتبها فيها الآن: {}", x.problems.join("؛ "))
                    };
                    let text = format!(
                        "[مسودة {by}، {now}، وليست في مجلد المشروع بعد. ابنِ على أسمائها ودوالها كما هي.]\n{text}"
                    );
                    items.retain(|f| f.name != x.path());
                    items.insert(0, Item::new(x.path(), text));
                }
                let pictures: Vec<String> = here.names.iter().filter(|f| picture(f)).cloned().collect();
                let coming = task.goals.iter().filter(|x| !x.done()).filter_map(|x| x.awaited.clone());
                let coming: Vec<String> = coming.collect();
                let got = |x: &&Goal| x.ask_for.as_ref() == Some(&g.id) || g.have.contains(&x.id);
                let got: Vec<&Goal> = task.goals.iter().filter(got).collect();
                let pages = || !self.pages(room).is_empty() || task.goals.iter().any(|x| gate::page(x.path()));
                let o = Work {
                    items: &items,
                    previous: prior.as_deref(),
                    pictures: &pictures,
                    manual: !self.auto(who),
                    awaited: &coming,
                    got: &got,
                    can_ask: files::may_ask(room, g),
                    tried: self.can.try_pages && self.rule_of(room, Who::App, Op::Pages) != Rule::Never && pages(),
                    aids: &aids,
                };
                let prompt = prompts::work(&desk, who, task, g, &o).map_err(broke)?;
                let images = q.images.iter().cloned().chain(self.models(task, g, who)).collect();
                Turn {
                    images,
                    kind: Kind::Work,
                    via,
                    full,
                    opens,
                    effort: easy.then(|| "low".into()),
                    model,
                    prompt,
                    ..q
                }
            }
            Hand::Check => {
                let file = g.what == GoalType::File;
                // a picture is judged by what it was drawn from, so the reviewer has that in front of him too
                let base = if file { vec![] } else { self.texts(room, &here.root, &g.reads, USUAL) };
                let draft = g.draft.as_deref().unwrap_or("");
                let content = if file { Some(read_string(&self.dir(room, draft))?) } else { None };
                let near = content
                    .as_ref()
                    .map(|c| self.texts(room, &here.root, &files::near(task, g, &here.names, c), USUAL));
                let code = g.code.as_ref().and_then(|c| read_text(&self.dir(room, ""), c, USUAL));
                let asker = g.asked_by == Some(who) && self.auto(who);
                let parent = g.ask_for.as_deref().and_then(|id| task.goal(id));
                let edits = self.edits(room, t, Some(at))?;
                let o = Check {
                    content: content.as_deref(),
                    own: g.by == Some(who),
                    files: &here.names,
                    also: &self.texts(room, &here.root, &g.also, USUAL),
                    near: &near.unwrap_or(base),
                    more: asker && parent.is_some_and(|p| files::may_ask(room, p)),
                    edits: &edits,
                    aids: &aids,
                    code: code.as_deref(),
                    cites: &cite_list(&g.cites),
                };
                let images = if file {
                    vec![]
                } else {
                    [draft.to_string()].into_iter().chain(self.models(task, g, who)).collect()
                };
                let prompt = prompts::check(&desk(), who, task, g, &o).map_err(broke)?;
                Turn { kind: Kind::Check, images, prompt, ..q }
            }
        })
    }
    /// The accepted pictures this piece is built on, the first two, for a member who can look at them.
    pub(crate) fn models(&self, task: &Task, g: &Goal, who: Who) -> Vec<String> {
        let drawn = |x: &&Goal| g.needs.contains(&x.id) && x.what == GoalType::Image && x.done();
        let l = task.goals.iter().filter(drawn).filter_map(|x| x.draft.clone());
        if self.sees(who) { l.take(2).collect() } else { vec![] }
    }
    fn idle(&self, room: &Room, m: Who) -> bool {
        !self.busy_with(room, m)
    }
    fn who_makes(&self, room: &Room, t: usize, at: usize, here: &Here, painters: &[Who]) -> Pick {
        let task = &room.tasks[t];
        let g = &task.goals[at];
        let file = g.what == GoalType::File;
        let writes = |m: &Who| self.rule_of(room, *m, Op::Write) != Rule::Never;
        let able: Vec<Who> = if file {
            here.crew.iter().copied().filter(writes).collect()
        } else {
            let sent = (g.art.is_some() || !g.avoid.is_empty())
                && painters.iter().any(|m| self.site(*m) && !g.avoid.contains(m));
            let own = if sent { vec![] } else { self.painters(room, Some(g)) };
            let own = if own.is_empty() { painters.to_vec() } else { own };
            if own.is_empty() { self.makers(room) } else { own }
        };
        if able.is_empty() {
            return Pick::Nobody;
        }
        let fit: Vec<Who> = able.iter().copied().filter(|m| !g.avoid.contains(m)).collect();
        let from = if fit.is_empty() { able.clone() } else { fit };
        let planned = g.member.filter(|m| from.contains(m) && self.free(*m));
        let rich = planned.filter(|_| file).and_then(|m| self.richer(m, &from));
        let some =
            |l: &dyn Fn(Who) -> bool| from.iter().copied().filter(|m| self.free(*m) && l(*m)).collect::<Vec<_>>();
        let kind = Some(kind_of(g));
        let who = rich
            .or(planned)
            .or_else(|| self.spare(&self.ranked(room, &some(&|m| self.auto(m)), kind)))
            .or_else(|| self.ranked(room, &some(&|_| true), kind).first().copied());
        let Some(mut who) = who else { return Pick::Out(able) };
        let mut moved = String::new();
        if let (Some(m), Some(rich)) = (g.member, rich) {
            let left = |m: Who| self.left(m).unwrap_or(0.0);
            moved = format!("باقي {}% فقط من حصة {}، و{}% عند {}", left(m), m.name(), left(rich), rich.name());
        } else if let Some(m) = g.member.filter(|m| g.avoid.contains(m) && *m != who) {
            moved = format!("تعثّر {} مرتين في هذا الهدف", m.name());
        }
        // Somebody else who draws has fewer in his hands: a picture nobody has begun goes to him, and all of them are there sooner.
        if !file && g.art.is_none() && g.tries == 0 && !g.named && g.asked_by.is_none() && self.auto(who) {
            let hands = |m: Who| at_once(room).filter(|q| q.kind == Kind::Draw && q.member == Some(m)).count();
            let l = some(&|x| self.auto(x) && !self.thin(x) && hands(x) < hands(who));
            if let Some(m) = l.into_iter().min_by_key(|m| hands(*m)) {
                moved = format!("{} يرسم غيرها الآن", who.name());
                who = m;
            }
        }
        // His hands are full: a piece nobody has begun goes to somebody who has nothing to do. What the owner or a specialist's kind decided stays, and so does what he began.
        if file && self.auto(who) && !self.idle(room, who) {
            let open = g.tries == 0 && g.asked_by.is_none() && !g.named && g.staff.is_none();
            let l = some(&|x| open && self.auto(x) && self.idle(room, x) && !has_next(task, at, x));
            let l = self.ranked(room, &l, kind);
            let Some(m) = self.spare(&l) else { return Pick::Later };
            moved = format!("{} مشغول بهدف آخر", who.name());
            who = m;
        }
        Pick::Him(who, moved)
    }
    /// Someone other than the author judges. When only a website is left for that, the author checks again in a fresh turn, labelled so,
    /// rather than making the owner carry it. Work that came from a website is always judged by someone else if there is anyone.
    fn who_judges(&self, room: &Room, t: usize, at: usize, here: &Here) -> Pick {
        let g = &room.tasks[t].goals[at];
        let able = |m: &Who| self.free(*m) && (g.what == GoalType::File || self.sees(*m));
        let sees: Vec<Who> = here.crew.iter().copied().filter(able).collect();
        let others: Vec<Who> = sees.iter().copied().filter(|m| Some(*m) != g.by && !g.skip.contains(m)).collect();
        let before = g.rounds.last().and_then(|r| r.by);
        let own: Vec<Who> = others.iter().copied().filter(|m| self.auto(*m)).collect();
        let first = |l: &[Who], f: &dyn Fn(Who) -> bool| l.iter().copied().find(|m| f(*m));
        let who = first(&others, &|m| g.art.is_some() && m == Who::Claude && self.autonomous(m))
            .or_else(|| match g.tries {
                // one of his specialists who reviews comes first
                0 => first(&own, &|m| self.reviews(room, m)),
                1 => first(&own, &|m| Some(m) == before && !self.thin(m)),
                _ => self.spare(&own.iter().copied().filter(|m| Some(*m) != before).collect::<Vec<_>>()),
            })
            .or_else(|| first(&own, &|m| Some(m) == g.asked_by))
            .or_else(|| self.spare(&own))
            .or_else(|| first(&others, &|m| self.site(m)))
            .or_else(|| first(&sees, &|m| Some(m) == g.by && self.auto(m)))
            .or_else(|| others.first().copied())
            .or_else(|| first(&sees, &|m| Some(m) == g.by))
            .or_else(|| sees.first().copied());
        let Some(who) = who else { return Pick::Out(here.crew.clone()) };
        if self.auto(who) && !self.idle(room, who) {
            // somebody who did not write it will be free soon
            let l: Vec<Who> = own.into_iter().filter(|m| self.idle(room, *m)).collect();
            return self.spare(&l).map_or(Pick::Later, |m| Pick::Him(m, String::new()));
        }
        Pick::Him(who, String::new())
    }

    // ---- when every piece is there ----
    /// A file that their work starts or stands on, and that nobody was asked to write, is work of its own. True when there was one.
    fn unwritten(&mut self, room: &mut Room, t: usize) -> bool {
        let task = &room.tasks[t];
        if drive::last(task) || task.status != TaskState::Running {
            return false;
        }
        let Ok(root) = self.base(room) else { return false };
        let mut found: Vec<(String, String)> = vec![];
        for g in task.goals.iter().filter(|g| g.done()) {
            let body = read_text(&root, g.path(), USUAL).unwrap_or_default();
            for f in absent_code(g.path(), &body, known(Some(&root), task)) {
                if !found.iter().any(|x| x.0 == f) {
                    found.push((f, g.path().to_string()));
                }
            }
        }
        found.truncate(4);
        if found.is_empty() {
            return false;
        }
        let made = self.outputs(room);
        let code = |f: &&String| {
            re!(r"\.(m?js|jsx|tsx?|html?)$", "i").is(f) && !re!(r"(^|[\/_.-])(test|tests|spec)([\/_.-]|$)", "i").is(f)
        };
        let task = &room.tasks[t];
        let new = found.iter().map(|(f, page)| {
            let mates = made.iter().filter(code).filter(|x| *x != page).take(7).cloned();
            Goal {
                id: fresh(),
                member: self.lead(room, task, &[]),
                title: format!("كتابة الملف الناقص {f}"),
                reads: std::iter::once(page.clone()).chain(mates).collect(),
                why: "يحتاجه ملف سلّموه، ولم يكتبه أحد".into(),
                check: vec![
                    format!("يعمل {page} كاملاً مع هذا الملف: كل ما ينتظره منه موجود فيه."),
                    "يستعمل الملفات التي كُتبت بأسمائها ودوالها كما هي، ولا يعيد كتابة ما فيها.".into(),
                ],
                file: Some(f.clone()),
                ..Default::default()
            }
        });
        let new: Vec<Goal> = new.collect();
        let id = task.id.clone();
        let l = dashes(found.iter().map(|(f, page)| format!("{f}، ويحتاجه {page}")));
        let task = &mut room.tasks[t];
        task.cap += new.len() as u32 * 8;
        task.goals.extend(new);
        self.say(
            room,
            Who::App,
            format!("ملف يحتاجه المشروع ولم يكتبه أحد، فأضفناه هدفاً:\n{l}"),
            json!({ "task": id }),
        );
        self.save(room);
        self.later.push_back(Later::Next(room.id.clone()));
        true
    }
    fn wrap_up(&mut self, room: &mut Room, t: usize, here: &Here) -> Act {
        if !room.auto && self.stops_at(room, t, "try") {
            return Ok(());
        }
        written_since(&mut room.tasks[t]);
        if self.unwritten(room, t) {
            return Ok(());
        }
        if self.due_a_trial(room, t) {
            return self.try_out(room, t);
        }
        if self.due_tests(room, t) {
            return self.test_out(room, t);
        }
        if self.due_a_walk(room, t) {
            return self.walk_out(room, t);
        }
        let task = &room.tasks[t];
        let clean = task.trial.as_ref().is_none_or(|x| x.faults.is_empty()) && lab::failed(task).is_empty();
        let whole = task.goals.iter().all(|g| g.done() || g.awaited.is_some())
            && task.goals.iter().any(|g| g.done() && g.what == GoalType::File);
        if task.usable.is_none() && task.report.is_empty() && clean && whole {
            let tried = task.trial.as_ref().is_some_and(|x| x.skipped.is_none());
            let text = format!(
                "النسخة الأولى جاهزة، وتقدر تفتحها الآن{}. التدقيق مستمر، وإن طلع عيب يصلحونه.",
                if tried { "، وانجرّبت بلا أخطاء" } else { "" }
            );
            let id = task.id.clone();
            room.tasks[t].usable = Some(now());
            self.say(room, Who::App, text, json!({ "task": id, "usable": true }));
        }
        if !room.tasks[t].report.is_empty() {
            self.end(room, t)?;
            self.next(room);
            return Ok(());
        }
        if room.tasks[t].second.is_some() {
            return self.second_look(room, t, here);
        }
        let task = &room.tasks[t];
        let lead = match self.auditor(room, task) {
            Auditor::Him(Some(m)) => m,
            Auditor::Him(None) => {
                self.wait_for(room, t, &here.crew);
                return Ok(());
            }
            Auditor::Wait(l) => {
                self.wait_for(room, t, &l);
                return Ok(());
            }
        };
        // whoever was meant to look is not here: these are judged one by one, by somebody else
        let own = |g: &Goal| g.unseen && g.done() && g.by == Some(lead);
        let others = here.crew.iter().any(|m| *m != lead && self.alone_in(task, *m) && self.free(*m));
        if others && task.goals.iter().any(own) {
            for g in room.tasks[t].goals.iter_mut().filter(|g| own(g)) {
                g.unseen = false;
                g.status = GoalState::Check;
            }
            self.save(room);
            self.next(room);
            return Ok(());
        }
        settle_slips(&mut room.tasks[t]);
        let task = &room.tasks[t];
        let done: Vec<String> = task.goals.iter().filter(|g| g.done()).filter_map(|g| g.file.clone()).collect();
        let tried = task.trial.as_ref().is_some_and(|x| x.skipped.is_none());
        let runs = self.program(lead) && !tried && done.iter().any(|f| gate::runs(f));
        let run = runs
            && match self.wants(room, lead, Op::Commands, t, None) {
                May::Yes => true,
                May::Ask => return Ok(()),
                May::No => false,
            };
        let task = &room.tasks[t];
        let desk = batriq_core::prompts::Desk { full: run, ..self.around(room, task) };
        let limits = self.limits(room, Some(task));
        let o = Report {
            items: &self.texts(room, &here.root, &done, ALL),
            last: drive::last(task),
            files: &here.names,
            wide: self.program(lead),
            limits: &limits,
            run,
            edits: &self.edits(room, t, None)?,
            aids: &self.aids(task),
        };
        let prompt = prompts::report(&desk, lead, task, &o).map_err(broke)?;
        let q = Turn {
            kind: Kind::Report,
            member: Some(lead),
            images: shots(task),
            redo: task.round > 0,
            full: run,
            run,
            prompt,
            ..here.base.clone()
        };
        self.start(room, q)?;
        Ok(())
    }
    /// The audit is written; what its writer judged of his own work goes to somebody else first.
    fn second_look(&mut self, room: &mut Room, t: usize, here: &Here) -> Act {
        let task = &room.tasks[t];
        let Some(s) = task.second.clone() else { return Ok(()) };
        let helper = if s.tries < MAX_SECOND { self.other(room, task, s.member, &s.own) } else { None };
        if let Some((who, ids)) = helper {
            let done: Vec<&String> = task.goals.iter().filter(|g| g.done()).filter_map(|g| g.file.as_ref()).collect();
            let items = self.texts(room, &here.root, done, ALL);
            let edits = self.edits(room, t, None)?;
            let prompt = prompts::second(&self.around(room, task), who, task, &items, &ids, &s.again, &edits);
            let q = Turn {
                kind: Kind::Report,
                member: Some(who),
                images: shots(task),
                second: Some(ids),
                prompt: prompt.map_err(broke)?,
                ..here.base.clone()
            };
            if let Some(s) = &mut room.tasks[t].second {
                s.tries += 1;
            }
            self.start(room, q)?;
            return Ok(());
        }
        // nobody else is left: the report says so
        self.audited(room, t, &Turn { member: s.member, ..Default::default() }, &s.text)?;
        self.save(room);
        self.next(room);
        Ok(())
    }

    // ---- the owner handed the project over ----
    /// Nothing is left to do in this chat: what would bring the project closer to finished?
    /// The project's own code, for whoever has to judge the whole. What the team made comes first.
    pub(crate) fn sources(&self, room: &Room, files: &Files) -> Act<Vec<Item>> {
        let (root, made) = (self.base(room)?, self.outputs(room));
        let source = |f: &&String| {
            re!(r"\.(tsx?|jsx?|mjs|vue|svelte|css|scss|html?|md|rs|slint|py|go|java|kt|cs|cpp|c|h|php|rb|swift|lua|sql|toml)$", "i").is(f)
                && !re!(r"(^|\/)(tests?|docs?|sources|_[^\/]*)\/|\.test\.", "i").is(f)
                && !files.key.iter().any(|k| k.name == **f)
        };
        let mut l: Vec<&String> = files.names.iter().filter(source).collect();
        l.sort_by_key(|f| !made.contains(f));
        l.truncate(60);
        let read = |f: &String| Some(Item::new(f, read_text(&root, f, USUAL).filter(|t| !t.is_empty())?));
        Ok(l.into_iter().filter_map(read).collect())
    }
    /// Outside the hours he set nothing new begins, whoever pressed what. What is being written now is finished first.
    fn shut(&mut self, room: &mut Room) -> bool {
        let Some(at) = self.set.hours.shut(now_ms()) else { return false };
        if turns_of(room).any(|q| q.status == TurnState::Running) {
            return true;
        }
        let on = |t: &Task| t.status == TaskState::Running || (t.status == TaskState::Queued && t.after.is_none());
        for t in 0..room.tasks.len() {
            if on(&room.tasks[t]) {
                let why = format!("خارج ساعات العمل اللي حددتها. يكملون {}.", batriq_core::when::spoken(at));
                self.pause(room, t, &why, Some(at));
                let x = &mut room.tasks[t];
                // a time he chose: it still counts after the app was closed
                (x.shut, x.start_at) = (true, Some(at));
            }
        }
        true
    }
    /// He said how long it may take. True when that is over: they stop, and he decides.
    fn spent_up(&mut self, room: &mut Room, t: usize) -> bool {
        let x = &room.tasks[t];
        if x.limit == 0 || batriq_core::clock::worked(x) < x.limit * (x.gave + 1) * MIN {
            return false;
        }
        if turns_of(room).any(|q| q.status == TurnState::Running) {
            return true;
        }
        let why = format!("وصلوا للحد اللي حددته: {} دقيقة شغل. اللي خلص محفوظ، وإذا ضغطت أكمل يأخذون مثلها.", x.limit);
        if room.auto {
            room.auto = false; // more of it is his to give
            self.say(room, Who::App, "وصلوا لحد الوقت، فوقفوا ورجع القرار لك.", Value::Null);
        }
        self.pause(room, t, &why, None);
        true
    }
    fn further(&mut self, room: &mut Room) -> Act {
        let open = room.tasks.iter().any(|t| matches!(t.status, TaskState::Queued | TaskState::Running));
        if room.auto && room.until.is_some_and(|at| now_ms() > at) && !open {
            room.auto = false;
            room.until = None;
            room.away_until = Some(now());
            let text = "انتهى الوقت اللي حددته، فوقفوا عن بدء مهام جديدة ورجع القرار لك.";
            self.say(room, Who::App, text, Value::Null);
            self.save(room);
            return Ok(());
        }
        let quiet = room.auto
            && room.turn.is_none()
            && room.waiting.is_empty()
            && room.rounds < ROUNDS
            && !open
            && !room.tasks.iter().any(|t| t.resume_at.is_some())
            && !self.busy(room);
        // asked again when somebody's limit is renewed
        let who = room.team.iter().copied().filter(|_| quiet).find(|m| self.autonomous(*m) && self.free(*m));
        let Some(who) = who else { return Ok(()) };
        let root = self.base(room)?;
        let made = self.outputs(room);
        let names = if room.folder.is_some() { self.listed(room, &root, 300) } else { made.clone() };
        let files = Files { key: key(key_files(&root, &names, "")), names };
        let sources = self.sources(room, &files)?;
        let left = (ROUNDS - room.rounds) as usize;
        let prompt = prompts::next(&self.desk(room), who, &room.tasks, &files, &sources, left).map_err(broke)?;
        let time = room.until.map_or(String::new(), |at| {
            let min = ((at - now_ms()) as f64 / MIN as f64 + 0.5).floor().max(1.0);
            format!("\nالباقي من وقت صاحب المشروع {min} دقيقة، فاختر الأهم الذي ينتهي خلاله.")
        });
        let q = Turn { kind: Kind::Next, member: Some(who), prompt: prompt + &time, ..Default::default() };
        self.start(room, q)?;
        Ok(())
    }
}
enum Pick {
    /// Him, and why it is not the one the plan chose.
    Him(Who, String),
    /// Somebody will be free soon.
    Later,
    /// These could, and none of them is available.
    Out(Vec<Who>),
    Nobody,
}
fn needs_you(g: &mut Goal, why: String) {
    g.status = GoalState::NeedsYou;
    g.why = why;
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A project with one task that has `worked` minutes behind it, two members of them at the same time.
    fn council(name: &str, worked: i64) -> (PathBuf, Rooms) {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.test-data/run").join(format!("{name}-{}", fresh()));
        std::fs::create_dir_all(root.join("p")).unwrap();
        let at = batriq_core::when::iso(now_ms() - 300 * MIN);
        let room = json!({ "id": "r", "title": "متجر", "team": ["claude", "chatgpt"], "folder": root.join("p"), "tasks": [{
            "id": "t", "text": "صفحة", "status": "paused", "why": "أوقفتها أنت.", "cap": 40, "limit": 30,
            "clock": [{ "at": at, "ms": worked * MIN, "m": "claude", "k": "work" }, { "at": at, "ms": 20 * MIN, "m": "chatgpt", "k": "work" }],
        }] });
        let set = json!({ "v": 2, "study": false, "modes": { "claude": "account", "chatgpt": "account" } });
        let saved = Saved { settings: set, rooms: vec![serde_json::from_value(room).unwrap()], ..Default::default() };
        let s = Rooms::new(root.clone(), saved, Can::default());
        (root, s)
    }
    #[test]
    fn the_time_he_gave_is_an_end_and_going_on_gives_as_much_again() {
        // 29 minutes: it still begins
        let (root, mut s) = council("limit-in", 29);
        s.act("r", "t", TaskAct::Resume).unwrap();
        let t = &s.get("r").unwrap().tasks[0];
        assert_eq!((t.status, t.gave), (TaskState::Running, 0));
        std::fs::remove_dir_all(root).unwrap();
        // 31 minutes behind them when they stopped: his press gives 30 more
        let (root, mut s) = council("limit-more", 31);
        s.act("r", "t", TaskAct::Resume).unwrap();
        let t = &s.get("r").unwrap().tasks[0];
        assert_eq!((t.status, t.gave), (TaskState::Running, 1));
        std::fs::remove_dir_all(root).unwrap();
        // it is over while they work: they stop with the reason, also in a project he handed over, and nobody is asked
        let (root, mut s) = council("limit-out", 31);
        s.rooms.get_mut("r").unwrap().tasks[0].status = TaskState::Queued;
        s.take();
        s.set_auto("r", true, 0).unwrap();
        let r = s.get("r").unwrap();
        assert!(r.tasks[0].why.starts_with("وصلوا للحد اللي حددته: 30 دقيقة"), "{}", r.tasks[0].why);
        assert!(r.tasks[0].status == TaskState::Paused && r.tasks[0].resume_at.is_none() && !r.auto);
        assert!(!s.take().iter().any(|d| matches!(d, Do::Ask(_))));
        std::fs::remove_dir_all(root).unwrap();
    }
}
