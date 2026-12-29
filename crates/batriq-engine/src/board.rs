//! What he does with projects and tasks as things of their own: which comes first, what waits for what, when it is due, and what begins again.
use crate::desk::name;
use crate::*;
use batriq_core::alike::{alike, words};
use batriq_core::errors::need;
use batriq_core::model::{After, Frame, Req};
use batriq_core::text::{brief, head, trim};
use batriq_core::when::{again, spoken};
use batriq_core::{clock, when};
use serde::Serialize;

const TAGS: usize = 8;
const FRAMES: usize = 40;

/// What he changes about when a task is done.
#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    /// 1 before the others, 0 as it came, -1 after them.
    Rank(i32),
    Due(Option<i64>),
    /// The project and the task that have to be done first.
    After(Option<(String, String)>),
    Repeat(String),
    Accept(Vec<String>),
}
/// How long work of this size took before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Guess {
    pub low: i64,
    pub high: i64,
    /// How many tasks it is taken from.
    pub of: usize,
}
/// A task as it lies on the board.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Card {
    pub room: String,
    pub project: String,
    pub task: String,
    pub text: String,
    /// `next`, `now`, `yours` or `done`.
    pub lane: &'static str,
    pub why: String,
    pub rank: i32,
    pub due: Option<i64>,
    pub late: bool,
    pub after: Option<String>,
    pub repeat: String,
    pub start: Option<i64>,
    pub began: Option<i64>,
    pub ended: Option<i64>,
    /// Since when it stands still.
    pub held: Option<i64>,
    pub done: usize,
    pub total: usize,
    pub guess: Option<Guess>,
}
/// What became of a project while he was not here.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Came {
    pub room: String,
    pub title: String,
    pub task: String,
    /// `you`, `waits`, `works` or `done`.
    pub lane: &'static str,
    /// The engine's own words for what it waits for.
    pub why: String,
    pub plan: bool,
    pub at: Option<i64>,
    /// When it goes on by itself.
    pub next: Option<i64>,
    pub done: usize,
    pub total: usize,
    pub files: usize,
    /// Milliseconds they worked on it.
    pub worked: i64,
    pub mode: String,
}
pub(crate) enum Line {
    Now(usize),
    /// What is left waits for another task.
    Waits,
    Empty,
}
pub(crate) fn every(s: &str) -> &str {
    if ["day", "week", "month"].contains(&s) { s } else { "" }
}
pub(crate) fn lines(l: &[String]) -> Vec<String> {
    let l = l.iter().map(|x| head(trim(x), 300).to_string()).filter(|x| !x.is_empty());
    unique(l).into_iter().take(20).collect()
}
pub(crate) fn waits_for(title: &str) -> String {
    format!("تنتظر «{title}» لين تكتمل.")
}
/// His own conditions stand among the requirements in his words, unless one already says the same.
pub(crate) fn with_his(mut reqs: Vec<Req>, accept: &[String]) -> Vec<Req> {
    for a in accept {
        let w = words(a);
        let same = |r: &Req| {
            let q = words(&r.text);
            r.text == *a || (w.len() > 2 && alike(&w, &q) / w.len().max(q.len()) as f64 >= 0.85)
        };
        if let Some(i) = reqs.iter().position(same) {
            let r = &mut reqs[i];
            (r.text, r.from) = (a.clone(), Some(Who::User));
            continue;
        }
        let id = reqs.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        reqs.push(Req { id, text: a.clone(), from: Some(Who::User), ..Default::default() });
    }
    reqs
}
/// The middle half of what was seen.
fn guess_of(mut l: Vec<i64>) -> Option<Guess> {
    l.sort_unstable();
    let n = l.len();
    (n >= 3).then(|| Guess { low: l[n / 4], high: l[(n * 3 / 4).min(n - 1)], of: n })
}
fn band(goals: usize) -> usize {
    match goals {
        0 => 0,
        1..=3 => 1,
        4..=6 => 2,
        _ => 3,
    }
}

impl Rooms {
    // ---- projects ----
    pub fn set_tags(&mut self, id: &str, tags: &[String]) -> Told<()> {
        let tag = |x: &String| {
            let x = trim(x);
            head(x.strip_prefix('#').unwrap_or(x).trim(), 24).to_string()
        };
        let l: Vec<String> = unique(tags.iter().map(tag).filter(|x| !x.is_empty()));
        need(l.len() <= TAGS, "ثمانية وسوم تكفي للمشروع الواحد.")?;
        self.go(id, |s, room| {
            room.tags = l;
            s.save(room);
            Ok(())
        })
    }
    /// Out of the list, with everything in it, until he brings it back.
    pub fn archive(&mut self, id: &str, on: bool) -> Told<()> {
        self.go(id, |s, room| {
            let open = |t: &Task| matches!(t.status, TaskState::Running | TaskState::Queued) || t.resume_at.is_some();
            let busy = room.turn.is_some() || room.auto || room.tasks.iter().any(open);
            need(!(on && busy), "فيه شغل ماشي أو له موعد في هذا المشروع. أوقفه أولاً ثم أرشفه.")?;
            room.archived = on;
            s.save(room);
            Ok(())
        })
    }
    /// A copy of the files in a project of its own, to try things in. The first one is not touched.
    pub fn duplicate(&mut self, id: &str) -> Told<String> {
        let title = self.get(id).map(name).ok_or_else(|| UserError::new("هذا المشروع غير موجود."))?;
        let had: Vec<String> = self.get(id).into_iter().flat_map(|r| &r.points).map(|p| p.id.clone()).collect();
        self.name_point(id, "تجربة")?;
        let last = self.get(id).and_then(|r| r.points.last()).map(|p| p.id.clone()).unwrap_or_default();
        let made = self.branch(id, &last);
        if !had.contains(&last) {
            self.drop_point(id, &last)?;
        }
        let made = made?;
        let from = self.get(id).map(|r| (r.rights.clone(), r.tags.clone(), r.models.clone()));
        self.go(&made, |s, room| {
            room.title = head(&format!("{} · تجربة", brief(&title, 40)), 80).into();
            if let Some((rights, tags, models)) = from {
                // what was allowed for one task does not come along
                room.rights = batriq_core::model::Rights { grants: vec![], asks: vec![], ..rights };
                (room.tags, room.models) = (tags, models);
            }
            s.save(room);
            Ok(())
        })?;
        Ok(made)
    }

    // ---- what comes first ----
    /// A task here or in another project. `room` is the one that is being worked on.
    fn task_of<'a>(&'a self, room: &'a Room, at: &str, task: &str) -> Option<&'a Task> {
        let r = if at == room.id { room } else { self.rooms.get(at)? };
        r.tasks.iter().find(|t| t.id == task)
    }
    /// The task it still waits for, and whether that one can still be done.
    pub(crate) fn waits_on(&self, room: &Room, t: &Task) -> Option<(String, bool)> {
        let a = t.after.as_ref()?;
        match self.task_of(room, &a.room, &a.task) {
            Some(x) if x.status == TaskState::Done => None,
            Some(x) => Some((a.title.clone(), x.status != TaskState::Cancelled)),
            None => Some((a.title.clone(), false)),
        }
    }
    /// May `task` wait for that one? Not when that one waits for it, however long the way.
    pub(crate) fn first_that(&self, room: &Room, task: &str, at: &str, other: &str) -> Told<After> {
        let x = self.task_of(room, at, other).ok_or_else(|| UserError::new("هذه المهمة غير موجودة."))?;
        let title = brief(&x.text, 60);
        need(x.id != task, "المهمة ما تنتظر نفسها.")?;
        need(x.status != TaskState::Cancelled, "هذه المهمة ملغاة. اختر غيرها.")?;
        let (mut next, mut seen) = (x.after.clone(), vec![other.to_string()]);
        while let Some(a) = next {
            if a.task == task {
                return Err(UserError::new(format!(
                    "ما ينفع: «{title}» تنتظر هذه المهمة من قبل، فكل وحدة بتبقى تنتظر الثانية."
                )));
            }
            if seen.contains(&a.task) {
                break;
            }
            next = self.task_of(room, &a.room, &a.task).and_then(|t| t.after.clone());
            seen.push(a.task);
        }
        Ok(After { room: at.into(), task: other.into(), title, ..Default::default() })
    }
    pub fn place_task(&mut self, id: &str, task: &str, p: Place) -> Told<()> {
        self.go(id, |s, room| {
            let t = room.tasks.iter().position(|t| t.id == task);
            let t = t.ok_or_else(|| UserError::new("هذه المهمة غير موجودة."))?;
            need(!matches!(room.tasks[t].status, TaskState::Cancelled), "هذه المهمة ملغاة. اختر غيرها.")?;
            let begun = room.tasks[t].began.is_some() || !room.tasks[t].goals.is_empty();
            match p {
                Place::Rank(n) => room.tasks[t].rank = n.clamp(-1, 1),
                Place::Due(at) => {
                    need(at.is_none_or(|at| at > now_ms()), "اختر وقتاً ما فات.")?;
                    room.tasks[t].due = at;
                }
                Place::After(None) => {
                    room.tasks[t].after = None;
                    if room.tasks[t].status == TaskState::Queued {
                        room.tasks[t].why.clear();
                    }
                }
                Place::After(Some((r, x))) => {
                    let still =
                        matches!(room.tasks[t].status, TaskState::Queued | TaskState::Paused | TaskState::Approve);
                    need(still && !begun, "هذه المهمة بدأت، فما تنتظر غيرها.")?;
                    let a = s.first_that(room, task, &r, &x)?;
                    let t = &mut room.tasks[t];
                    // it begins by itself after that one, so a time of its own is no longer needed
                    if t.status == TaskState::Paused {
                        (t.status, t.start_at, t.resume_at) = (TaskState::Queued, None, None);
                        (t.cut, t.was) = (None, String::new());
                    }
                    (t.why, t.after) = (waits_for(&a.title), Some(a));
                }
                Place::Repeat(e) => room.tasks[t].repeat = every(&e).into(),
                Place::Accept(l) => {
                    need(room.tasks[t].reqs.is_none(), "الشروط انكتبت في الخطة. اطلب التعديل منهم في المحادثة.")?;
                    room.tasks[t].accept = lines(&l);
                }
            }
            s.save(room);
            s.next(room);
            Ok(())
        })
    }
    /// The first task that may begin: the more important ones first, then as they came.
    pub(crate) fn next_in_line(&mut self, room: &mut Room) -> Line {
        let mut l: Vec<usize> = (0..room.tasks.len()).filter(|i| room.tasks[*i].status == TaskState::Queued).collect();
        if l.is_empty() {
            return Line::Empty;
        }
        l.sort_by_key(|i| std::cmp::Reverse(room.tasks[*i].rank));
        for i in l {
            match self.waits_on(room, &room.tasks[i]) {
                None => {
                    if room.tasks[i].after.is_some() {
                        room.tasks[i].why.clear();
                    }
                    return Line::Now(i);
                }
                Some((_, true)) => {}
                Some((title, false)) => {
                    let t = &mut room.tasks[i];
                    t.status = TaskState::Paused;
                    clock::hold(t, "waits");
                    t.why = format!("كانت تنتظر «{title}»، وتلك انلغت أو انشالت. اضغط أكمل لتبدأ هذه الآن.");
                    self.save(room);
                }
            }
        }
        Line::Waits
    }
    /// A task is over: what waited for it may begin, and one that repeats gets its next time.
    pub(crate) fn finished(&mut self, room: &mut Room, t: usize) {
        let x = &room.tasks[t];
        let waits = |r: &&Room| {
            r.tasks.iter().any(|y| y.status == TaskState::Queued && y.after.as_ref().is_some_and(|a| a.task == x.id))
        };
        let l: Vec<String> = self.rooms.values().filter(waits).map(|r| r.id.clone()).collect();
        self.later.extend(l.into_iter().map(Later::Next));
        let from = x.began.as_deref().and_then(when::ms).unwrap_or_else(now_ms);
        let Some(at) = again(from, &x.repeat, now_ms()) else { return };
        let new = Task {
            id: fresh(),
            text: x.text.clone(),
            image: x.image.clone(),
            preview: x.preview,
            mode: x.mode.clone(),
            limit: x.limit,
            pace: x.pace,
            contest: x.contest,
            solo: x.solo,
            rank: x.rank,
            repeat: x.repeat.clone(),
            accept: x.accept.clone(),
            at: now(),
            cap: x.cap,
            status: TaskState::Paused,
            start_at: Some(at),
            resume_at: Some(at),
            why: format!("تتكرر. تبدأ {} إن بقي الجهاز والتطبيق شغالين.", spoken(at)),
            ..Default::default()
        };
        room.tasks[t].repeat.clear();
        room.tasks.push(new);
    }

    // ---- how long ----
    fn took(&self, goals: usize) -> Option<Guess> {
        let l = self.rooms.values().flat_map(|r| &r.tasks).filter(|t| t.status == TaskState::Done);
        let l = l.filter(|t| band(t.goals.len()) == band(goals)).filter_map(|t| {
            let p = clock::pace(t, now_ms())?;
            let ms = p["total"].as_i64()? - p["held"].as_i64().unwrap_or(0);
            (ms > 0).then_some(ms)
        });
        guess_of(l.collect())
    }
    /// Taken from finished work of the same size. None when there is too little of it to say.
    pub fn guess(&self, id: &str, task: &str) -> Option<Guess> {
        let t = self.get(id)?.tasks.iter().find(|t| t.id == task)?;
        if t.goals.is_empty() { None } else { self.took(t.goals.len()) }
    }
    /// Every task of every project that is not put away, the newest last.
    pub fn board(&self) -> Vec<Card> {
        let bands: Vec<Option<Guess>> = [0, 1, 4, 7].map(|n| if n == 0 { None } else { self.took(n) }).into();
        let mut l = vec![];
        for r in self.rooms.values().filter(|r| !r.archived) {
            for t in &r.tasks {
                use TaskState::*;
                let lane = match t.status {
                    Cancelled => continue,
                    Done => "done",
                    Running => "now",
                    Attention | Approve => "yours",
                    Paused if t.resume_at.is_none() => "yours",
                    Queued | Paused => "next",
                };
                let lane = if lane == "now" && r.waiting.iter().any(|q| !q.late) { "yours" } else { lane };
                l.push(Card {
                    room: r.id.clone(),
                    project: name(r),
                    task: t.id.clone(),
                    text: brief(&t.text, 120),
                    lane,
                    why: t.why.clone(),
                    rank: t.rank,
                    due: t.due,
                    late: t.due.is_some_and(|d| d < t.ended.as_deref().and_then(when::ms).unwrap_or_else(now_ms)),
                    after: self.waits_on(r, t).map(|x| x.0),
                    repeat: t.repeat.clone(),
                    start: t.start_at,
                    began: t.began.as_deref().and_then(when::ms),
                    ended: t.ended.as_deref().and_then(when::ms),
                    held: t.held_at.as_ref().and_then(|h| when::ms(&h.at)),
                    done: t.goals.iter().filter(|g| g.done()).count(),
                    total: t.goals.len(),
                    guess: bands[band(t.goals.len())],
                });
            }
        }
        l
    }

    /// Every project in which something happened after that moment: what needs him first, then what waits, works and is done.
    pub fn since(&self, then: i64) -> Vec<Came> {
        use TaskState::*;
        let at = |s: &str| when::ms(s);
        let mut l = vec![];
        for g in self.list().into_iter().filter(|g| !g.archived && at(&g.updated).is_some_and(|t| t > then)) {
            let Some(r) = self.rooms.get(&g.id) else { continue };
            let first = |l: &[TaskState]| r.tasks.iter().find(|t| l.contains(&t.status));
            let ended = |t: &&Task| t.status == Done && t.ended.as_deref().and_then(at).is_some_and(|e| e > then);
            let (lane, t) = match g.state {
                Standing::Yours => {
                    ("you", first(&[Approve, Attention]).or_else(|| first(&[Running, Paused])).or(r.tasks.last()))
                }
                Standing::Working => ("works", first(&[Running]).or(r.tasks.last())),
                Standing::Renewal | Standing::Scheduled => ("waits", first(&[Paused, Queued])),
                Standing::Quiet => ("done", r.tasks.iter().rev().find(ended)),
            };
            let Some(t) = t else { continue };
            let last = r.messages.iter().rev().find(|m| m.from != Some(Who::User)).and_then(|m| at(&m.at));
            l.push(Came {
                room: g.id,
                title: g.title,
                task: t.id.clone(),
                lane,
                why: if lane == "you" { g.need } else { t.why.clone() },
                plan: t.status == Approve,
                at: if lane == "done" { t.ended.as_deref().and_then(at) } else { last },
                next: g.next,
                done: t.goals.iter().filter(|g| g.done()).count(),
                total: t.goals.len(),
                files: t.goals.iter().filter(|g| g.done() && g.file.is_some()).count(),
                worked: batriq_core::clock::worked(t),
                mode: t.mode.clone(),
            });
        }
        let order = |c: &Came| ["you", "waits", "works", "done"].iter().position(|x| *x == c.lane);
        l.sort_by_key(order);
        l
    }

    // ---- ways of working he keeps ----
    /// What he asked, how it was divided, and what had to be true.
    pub fn keep_frame(&mut self, id: &str, task: &str, called: &str) -> Told<()> {
        let called = head(trim(called), 60).to_string();
        need(!called.is_empty(), "اكتب اسماً للقالب.")?;
        need(self.set.frames.len() < FRAMES, "عندك قوالب كثيرة. احذف منها أولاً.")?;
        let t = self.get(id).and_then(|r| r.tasks.iter().find(|t| t.id == task));
        let t = t.ok_or_else(|| UserError::new("هذه المهمة غير موجودة."))?;
        let steps = dashes(t.goals.iter().filter(|g| !g.fix).take(12).map(|g| g.title.clone()));
        let text =
            if steps.is_empty() { t.text.clone() } else { format!("{}\n\nالخطوات:\n{steps}", trim(&t.text)) };
        let asked = t.reqs.iter().flatten().filter(|r| r.from == Some(Who::User)).map(|r| r.text.clone());
        let accept = if t.accept.is_empty() { asked.take(8).collect() } else { t.accept.clone() };
        let f =
            Frame { id: fresh(), name: called.clone(), text, accept: lines(&accept), at: now(), ..Default::default() };
        self.set.frames.retain(|x| x.name != called);
        self.set.frames.push(f);
        self.keep_settings();
        self.settle();
        Ok(())
    }
    pub fn drop_frame(&mut self, id: &str) {
        self.set.frames.retain(|f| f.id != id);
        self.keep_settings();
        self.settle();
    }
}
