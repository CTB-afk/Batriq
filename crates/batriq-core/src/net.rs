//! The work of a project as one net: who has what, what was given to whom, what waits for what, and how all of it stood at any moment.
//! Read from what was written down as the work went. What was not written down is said to be missing, and never filled in.
use crate::model::{Clock, Gave, Goal, GoalState, Kind, Room, Task, TaskState, TestRun, Turn, TurnState, Who};
use crate::text::{brief, len};
use crate::when::ms;
use std::collections::{HashMap, HashSet};

/// Which files of the project are in this request, as it leaves. What is quoted inside them cannot look like one of these marks: `outside::fenced` sees to that.
pub fn carried(room: &Room, q: &Turn) -> Vec<Gave> {
    const OPEN: &str = "<material name=\"";
    let goals: Vec<&Goal> =
        room.tasks.iter().filter(|t| Some(&t.id) == q.task.as_ref()).flat_map(|t| &t.goals).collect();
    let version = |f: &str| {
        let g = goals.iter().rev().find(|g| !g.done() && g.path() == f && g.draft.is_some());
        let made = || room.made.iter().rev().find(|m| m.file == f).map(|m| (m.by, m.draft.clone()));
        g.map(|g| (g.by.or(g.member), g.draft.clone().unwrap_or_default())).or_else(made)
    };
    let mut l: Vec<Gave> = vec![];
    let mut put = |file: &str, size: usize, whole: bool| {
        let of = version(file);
        // not files of his: a reply that is asked again, and the code behind a worked-out file
        if of.is_none() && ["reply", "code.js"].contains(&file) || l.len() >= 60 {
            return;
        }
        let (by, v) = of.unwrap_or_default();
        match l.iter_mut().find(|x| x.file == file) {
            Some(x) if x.size >= size => {}
            Some(x) => (x.size, x.whole) = (size, whole),
            None => l.push(Gave { file: file.into(), by, v, size, whole, ..Default::default() }),
        }
    };
    let mut rest = q.prompt.as_str();
    while let Some(i) = rest.find(OPEN) {
        rest = &rest[i + OPEN.len()..];
        let Some((name, after)) = rest.split_once("\">\n") else { break };
        let Some(end) = after.find("</material>") else { break };
        let text = after[..end].trim_end_matches('\n');
        let cut = text.contains("[… حُذفت الأسطر ") || text.contains("\n[… اختُصر، الطول الكامل ");
        put(name, len(text), !cut);
        rest = &after[end..];
    }
    for i in &q.images {
        if let Some(g) = goals.iter().find(|g| g.draft.as_ref() == Some(i)) {
            put(g.path(), 0, true);
        }
    }
    l
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sort {
    File,
    /// A part of the work that is no file.
    Piece,
    Skill,
    Test,
    /// Something the owner asked for, by its number.
    Need,
    /// A decision that was taken, or one that waits for the owner.
    Ask,
    Memory,
    /// One request to a member and what came back.
    Turn,
    Word,
}
impl Sort {
    pub const ALL: [Sort; 9] =
        [Sort::File, Sort::Piece, Sort::Skill, Sort::Test, Sort::Need, Sort::Ask, Sort::Memory, Sort::Turn, Sort::Word];
    /// It has a name of its own on the map. The rest are dots, and are told in numbers.
    pub fn named(self) -> bool {
        !matches!(self, Sort::Turn | Sort::Word)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum State {
    #[default]
    Wait,
    Now,
    /// Made, and not looked at yet.
    Made,
    Check,
    /// Somebody other than its author found it right, or it was taken in.
    Done,
    /// It was sent back, or nothing useful came of it.
    Bad,
    Stuck,
    /// It happened, and there is nothing to prove.
    Known,
    Off,
}
impl State {
    pub fn proven(self) -> bool {
        matches!(self, State::Done | State::Known)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tie {
    /// It is made to meet this need.
    Meets,
    Needs,
    Made,
    Checked,
    Used,
    /// This file was in the request.
    Read,
    /// It was said in this turn.
    Said,
    /// It came after it, in the hands of the same one.
    Then,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// The same for as long as the project is.
    pub id: String,
    pub sort: Sort,
    pub name: String,
    /// Whose it is. None: it stands with Batriq.
    pub home: Option<Who>,
    /// When it first was there.
    pub at: i64,
    pub steps: Vec<(i64, State)>,
    pub ties: Vec<(usize, Tie)>,
    pub task: String,
    pub goal: Option<String>,
    pub kind: Option<Kind>,
    /// Why, when it did not go well; or more of what it says.
    pub note: String,
    /// The skill's own number, or the message's.
    pub key: String,
}
impl Item {
    pub fn state(&self, at: i64) -> State {
        self.steps.iter().rev().find(|s| s.0 <= at).map_or(State::Wait, |s| s.1)
    }
    /// How long it has stood like this.
    pub fn since(&self, at: i64) -> i64 {
        self.steps.iter().rev().find(|s| s.0 <= at).map_or(self.at, |s| s.0)
    }
    pub fn needs(&self) -> impl Iterator<Item = usize> + '_ {
        self.ties.iter().filter(|t| t.1 == Tie::Needs).map(|t| t.0)
    }
}
/// A file that went to somebody, with proof: it was in his request.
#[derive(Debug, Clone, PartialEq)]
pub struct Move {
    pub id: String,
    pub at: i64,
    pub from: Option<Who>,
    pub to: Who,
    pub item: usize,
    pub file: String,
    pub v: String,
    pub size: usize,
    pub whole: bool,
    pub kind: Option<Kind>,
    pub goal: Option<String>,
    pub task: String,
    /// When he answered, and whether anything came of it. That he was sent it does not say that he read it.
    pub back: Option<(i64, bool)>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beat {
    Began,
    Took,
    Gave,
    Lost,
    SentBack,
    Done,
    Stuck,
    /// The work went to another member.
    Over(Who, Who),
    Move,
    Asked,
    Held,
    Said,
    Ended,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub at: i64,
    pub what: Beat,
    pub who: Option<Who>,
    pub item: Option<usize>,
    /// Its place in `moves`.
    pub moved: Option<usize>,
    pub text: String,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Member {
    pub who: Option<Who>,
    /// What he is at: the kind, the item, and since when.
    pub now: Option<(Kind, Option<usize>, i64)>,
    /// What he waits for, and since when.
    pub waits: Vec<usize>,
    pub since: i64,
    pub turns: u32,
    pub lost: u32,
    pub worked: i64,
    /// Letters that were written to him.
    pub told: usize,
    pub items: usize,
}
/// One thing holds up others.
#[derive(Debug, Clone, PartialEq)]
pub struct Neck {
    pub item: usize,
    pub holds: Vec<usize>,
    pub since: i64,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Net {
    pub team: Vec<Who>,
    pub items: Vec<Item>,
    pub moves: Vec<Move>,
    pub events: Vec<Event>,
    /// Every request: who, when, how long, and the letters written to him.
    pub turns: Vec<(Who, i64, i64, usize, bool)>,
    pub from: i64,
    pub to: i64,
    pub live: bool,
    /// Some of it was done before what goes with a request was written down.
    pub gap: bool,
    /// Moments, and where they stand on the bar: long stretches in which nothing happened are short there.
    bar: Vec<(i64, i64)>,
}

fn makes(k: Option<Kind>) -> bool {
    matches!(k, Some(Kind::Work | Kind::Draw))
}
fn at_of(c: &Clock) -> Option<(i64, i64)> {
    let at = ms(&c.at)?;
    Some((at, at + c.ms.max(0)))
}
fn live(q: &Turn) -> bool {
    !q.dropped && matches!(q.status, TurnState::Running | TurnState::Browser)
}
/// How a goal went, from the turns that were spent on it.
fn steps(g: &Goal, l: &[&Clock], on: &[&Turn], planned: i64, now: i64) -> Vec<(i64, State)> {
    let mut out = vec![(planned, State::Wait)];
    for (i, c) in l.iter().enumerate() {
        let Some((a, b)) = at_of(c) else { continue };
        let last = i + 1 == l.len();
        let end = match g.status {
            _ if !c.ok => State::Bad,
            GoalState::Done if last => State::Done,
            GoalState::NeedsYou if last => State::Stuck,
            _ if makes(c.k) => State::Made,
            // it was made again after this look: it had been sent back
            _ if l[i + 1..].iter().any(|x| makes(x.k)) => State::Bad,
            GoalState::Todo if last => State::Bad,
            _ => State::Made,
        };
        out.push((a, if makes(c.k) { State::Now } else { State::Check }));
        out.push((b, end));
    }
    for q in on {
        out.push((ms(&q.since).unwrap_or(now), if makes(Some(q.kind)) { State::Now } else { State::Check }));
    }
    // it stopped, or was taken as it is, after the last of them
    if on.is_empty() {
        let was = out.last().map_or(planned, |s| s.0);
        match g.status {
            GoalState::NeedsYou if out.last().is_some_and(|s| s.1 != State::Stuck) => out.push((was, State::Stuck)),
            GoalState::Done if out.last().is_some_and(|s| s.1 != State::Done) => out.push((was, State::Done)),
            _ => {}
        }
    }
    out.sort_by_key(|s| s.0);
    out
}

#[derive(Default)]
struct Making {
    net: Net,
    at: HashMap<String, usize>,
    /// The last thing in each one's hands.
    last: HashMap<Option<Who>, usize>,
}
impl Making {
    fn put(&mut self, mut x: Item) -> usize {
        if let Some(&i) = self.at.get(&x.id) {
            let old = &mut self.net.items[i];
            old.steps.append(&mut x.steps);
            old.steps.sort_by_key(|s| s.0);
            old.at = old.at.min(x.at);
            // whoever has it now
            (old.home, old.task, old.goal) = (x.home.or(old.home), x.task, x.goal.or(old.goal.take()));
            for t in x.ties {
                if !old.ties.contains(&t) && t.0 != i {
                    old.ties.push(t);
                }
            }
            return i;
        }
        let i = self.net.items.len();
        if !x.sort.named() || x.sort == Sort::Test {
            if let Some(&p) = self.last.get(&x.home) {
                x.ties.push((p, Tie::Then));
            }
            self.last.insert(x.home, i);
        }
        self.at.insert(x.id.clone(), i);
        self.net.items.push(x);
        i
    }
    fn tell(&mut self, at: i64, what: Beat, who: Option<Who>, item: Option<usize>, text: &str) {
        self.net.events.push(Event { at, what, who, item, moved: None, text: text.into() });
    }
}
fn blank(id: String, sort: Sort, name: String, home: Option<Who>, at: i64) -> Item {
    let (task, goal, kind, note, key) = Default::default();
    Item { id, sort, name, home, at, steps: vec![(at, State::Known)], ties: vec![], task, goal, kind, note, key }
}
/// The net of one task, or of all the project has done.
pub fn net(room: &Room, only: Option<&str>, now: i64) -> Net {
    let mut m = Making::default();
    m.net.team = room.team.iter().copied().filter(|w| w.member()).collect();
    let tasks: Vec<&Task> = room.tasks.iter().filter(|t| only.is_none_or(|id| t.id == id)).collect();
    let running: Vec<&Turn> = room.turn.iter().chain(&room.side).chain(&room.waiting).filter(|q| live(q)).collect();
    for t in &tasks {
        task(&mut m, room, t, &running, now);
    }
    // files that were changed beside the goals: by him, or on the way
    for x in &room.made {
        let Some(at) = ms(&x.at) else { continue };
        let ours = tasks.iter().any(|t| ms(&t.at).is_some_and(|a| a <= at) && ended(t).is_none_or(|e| e >= at));
        if m.at.contains_key(&format!("f/{}", x.file)) || only.is_some() && !ours {
            continue;
        }
        let by = x.by.filter(|w| w.member());
        let mut i = blank(format!("f/{}", x.file), Sort::File, x.file.clone(), by, at);
        i.steps = vec![(at, State::Done)];
        m.put(i);
    }
    let mut turns: HashMap<Option<Who>, Vec<(i64, usize)>> = HashMap::new();
    for (i, x) in m.net.items.iter().enumerate().filter(|x| x.1.id.starts_with("c/")) {
        turns.entry(x.home).or_default().push((x.steps.iter().map(|s| s.0).max().unwrap_or(x.at), i));
    }
    turns.values_mut().for_each(|l| l.sort_unstable());
    for x in room.messages.iter().filter(|x| only.is_none_or(|id| x.task.as_deref() == Some(id))) {
        let (Some(at), Some(from)) = (ms(&x.at), x.from.filter(|f| f.member() || *f == Who::User)) else { continue };
        let mut i = blank(format!("m/{}", x.id), Sort::Word, brief(&x.text, 80), from.member().then_some(from), at);
        (i.key, i.task) = (x.id.clone(), x.task.clone().unwrap_or_default());
        // the last request of his that had come back by then is where these words are from
        if let Some(l) = turns.get(&i.home).filter(|_| i.home.is_some()) {
            let k = l.partition_point(|q| q.0 <= at + 2_000);
            i.ties.extend(k.checked_sub(1).map(|k| (l[k].1, Tie::Said)));
        }
        let i = m.put(i);
        if from == Who::User {
            m.tell(at, Beat::Said, Some(from), Some(i), &brief(&x.text, 120));
        }
    }
    let mut n = m.net;
    for x in &mut n.items {
        x.steps.sort_by_key(|s| s.0);
    }
    let first = n.events.iter().map(|e| e.at).chain(n.items.iter().map(|i| i.at)).min().unwrap_or(now);
    let last = n.events.iter().map(|e| e.at).chain(n.items.iter().flat_map(|i| i.steps.iter().map(|s| s.0))).max();
    n.live = !running.is_empty() || tasks.iter().any(|t| t.status == TaskState::Running);
    // the clock of the computer may have been set back since
    (n.from, n.to) = (first, if n.live { now.max(last.unwrap_or(now)) } else { last.unwrap_or(now) }.max(first));
    for h in &room.hints {
        let mut i = blank(format!("h/{}", h.id), Sort::Memory, brief(&h.text, 80), None, first);
        i.key = h.id.clone();
        n.items.push(i);
    }
    n.events.sort_by_key(|e| e.at);
    n.bar = bar(&n, now);
    n
}
fn ended(t: &Task) -> Option<i64> {
    t.ended.as_deref().and_then(ms)
}
fn task(m: &mut Making, room: &Room, t: &Task, running: &[&Turn], now: i64) {
    let clock = t.clock.as_deref().unwrap_or_default();
    let on: Vec<&&Turn> = running.iter().filter(|q| q.task.as_ref() == Some(&t.id)).collect();
    let began = t.began.as_deref().and_then(ms).or_else(|| ms(&t.at)).unwrap_or(now);
    m.tell(began, Beat::Began, None, None, &brief(&t.text, 120));
    let first = clock.iter().filter(|c| c.g.is_some()).filter_map(at_of).map(|s| s.0).min();
    let plan = clock.iter().filter(|c| c.k == Some(Kind::Plan) && c.ok).filter_map(at_of).map(|s| s.1);
    let planned = plan.filter(|p| first.is_none_or(|f| *p <= f)).max().or(first).unwrap_or(began);
    // its goals: each is its file, where it has one
    let mut of: HashMap<&str, usize> = HashMap::new();
    for g in &t.goals {
        let l: Vec<&Clock> = clock.iter().filter(|c| c.g.as_ref() == Some(&g.id)).collect();
        let q: Vec<&Turn> = on.iter().filter(|q| q.goal.as_ref() == Some(&g.id)).map(|q| **q).collect();
        let home = g.by.or(g.member).filter(|w| w.member());
        let file = g.file.clone().filter(|f| !f.is_empty());
        let (id, sort, name) = match file {
            Some(f) => (format!("f/{f}"), Sort::File, f),
            None => (format!("g/{}/{}", t.id, g.id), Sort::Piece, brief(&g.title, 80)),
        };
        let mut x = blank(id, sort, name, home, planned);
        x.steps = steps(g, &l, &q, planned, now);
        (x.task, x.goal) = (t.id.clone(), Some(g.id.clone()));
        x.note = brief(&g.title, 200);
        let i = m.put(x);
        of.insert(&g.id, i);
        let mut had: Option<Who> = None;
        for c in l.iter().filter(|c| makes(c.k)) {
            let (Some((a, _)), Some(w)) = (at_of(c), c.m) else { continue };
            if let Some(h) = had.filter(|h| *h != w) {
                m.tell(a, Beat::Over(h, w), Some(w), Some(i), "");
            }
            had = Some(w);
        }
        let s = m.net.items[i].steps.clone();
        for (at, s) in s.iter().filter(|s| s.0 >= planned) {
            let what = match s {
                State::Bad => Beat::SentBack,
                State::Stuck => Beat::Stuck,
                State::Done => Beat::Done,
                _ => continue,
            };
            if !m.net.events.iter().any(|e| e.item == Some(i) && e.at == *at && e.what == what) {
                m.tell(*at, what, home, Some(i), g.problems.first().map_or("", String::as_str));
            }
        }
        for f in g.also.iter().filter(|f| Some(*f) != g.file.as_ref()) {
            if let Some(at) = room.made.iter().rev().find(|x| x.file == *f).and_then(|x| ms(&x.at)) {
                let mut x = blank(format!("f/{f}"), Sort::File, f.clone(), home, at);
                (x.steps, x.task, x.goal) = (vec![(at, State::Done)], t.id.clone(), Some(g.id.clone()));
                x.ties.push((i, Tie::Made));
                m.put(x);
            }
        }
    }
    for g in &t.goals {
        let i = of[g.id.as_str()];
        let named = |f: &String| t.goals.iter().find(|x| x.file.as_ref() == Some(f)).map(|x| x.id.as_str());
        let l: Vec<usize> = g
            .needs
            .iter()
            .map(String::as_str)
            .chain(g.reads.iter().filter_map(named))
            .filter_map(|n| of.get(n).copied())
            .collect();
        for n in l {
            if n != i && !m.net.items[i].ties.contains(&(n, Tie::Needs)) {
                m.net.items[i].ties.push((n, Tie::Needs));
            }
        }
    }
    skills(m, t, &of, planned);
    // what he asked for, what is made for it, and what the last look at it found
    for q in t.reqs.iter().flatten() {
        let by: Vec<usize> = t
            .goals
            .iter()
            .filter(|g| g.covers.contains(&q.id))
            .filter_map(|g| of.get(g.id.as_str()).copied())
            .collect();
        let mut x = blank(format!("n/{}/{}", t.id, q.id), Sort::Need, brief(&q.text, 90), None, planned);
        x.steps = vec![(planned, State::Wait)];
        let start = by.iter().flat_map(|i| &m.net.items[*i].steps).filter(|s| s.1 == State::Now).map(|s| s.0).min();
        x.steps.extend(start.map(|a| (a.max(planned), State::Now)));
        if let Some(ok) = q.ok {
            let last = clock.iter().filter_map(at_of).map(|s| s.1).max().unwrap_or(planned);
            x.steps.push((ended(t).unwrap_or(last).max(planned), if ok { State::Done } else { State::Bad }));
        } else if ended(t).is_some() {
            // the work is over and nobody looked at this one: it is not told as done
            x.steps.push((ended(t).unwrap_or(planned).max(planned), State::Made));
        }
        (x.task, x.note) = (t.id.clone(), q.note.clone());
        x.ties = by.into_iter().map(|i| (i, Tie::Meets)).collect();
        m.put(x);
    }
    // every request, and what came of it
    let turn = |c: &Clock, i: usize| if c.turn.is_empty() { format!("{}-{i}", t.id) } else { c.turn.clone() };
    for (n, c) in clock.iter().enumerate() {
        let (Some((a, b)), Some(who)) = (at_of(c), c.m.filter(|w| w.member())) else { continue };
        let goal = c.g.as_deref().and_then(|g| of.get(g).copied());
        let test = c.k == Some(Kind::Check) && c.ok;
        let sort = if test { Sort::Test } else { Sort::Turn };
        let name = goal.map_or(String::new(), |g| m.net.items[g].name.clone());
        let mut x = blank(format!("c/{}", turn(c, n)), sort, name, Some(who), a);
        let passed = goal.map(|g| m.net.items[g].state(b)).is_none_or(|s| s != State::Bad);
        let end = if !c.ok || test && !passed {
            State::Bad
        } else if test {
            State::Done
        } else {
            State::Known
        };
        x.steps = vec![(a, State::Now), (b, end)];
        (x.task, x.goal, x.kind, x.note) = (t.id.clone(), c.g.clone(), c.k, c.why.clone());
        x.ties.extend(goal.map(|g| (g, if test { Tie::Checked } else { Tie::Made })));
        let i = m.put(x);
        m.tell(a, Beat::Took, Some(who), Some(i), "");
        m.tell(b, if c.ok { Beat::Gave } else { Beat::Lost }, Some(who), Some(i), &c.why);
        m.net.turns.push((who, a, b - a, c.size, c.ok));
        given(m, t, (&turn(c, n), who, c.k, c.g.as_ref()), c.gave.as_deref(), a, Some((b, c.ok)));
    }
    for q in on {
        let Some(who) = q.member.filter(|w| w.member()) else { continue };
        let a = ms(&q.since).unwrap_or(now);
        let goal = q.goal.as_deref().and_then(|g| of.get(g).copied());
        let sort = if q.kind == Kind::Check { Sort::Test } else { Sort::Turn };
        let name = goal.map_or(String::new(), |g| m.net.items[g].name.clone());
        let mut x = blank(format!("c/{}", q.id), sort, name, Some(who), a);
        x.steps = vec![(a, State::Now)];
        (x.task, x.goal, x.kind) = (t.id.clone(), q.goal.clone(), Some(q.kind));
        x.ties.extend(goal.map(|g| (g, if sort == Sort::Test { Tie::Checked } else { Tie::Made })));
        let i = m.put(x);
        m.tell(a, Beat::Took, Some(who), Some(i), "");
        given(m, t, (&q.id, who, Some(q.kind), q.goal.as_ref()), q.gave.as_deref(), a, None);
    }
    // the project's own tests
    for (n, r) in t.tested.iter().flat_map(|x| &x.runs).enumerate() {
        let at = t.tested.as_ref().and_then(|x| ms(&x.at)).unwrap_or(began);
        let TestRun { command, ok, .. } = r;
        let mut x = blank(format!("r/{}/{n}", t.id), Sort::Test, brief(command, 60), None, at);
        let end = ok.map_or(State::Off, |ok| if ok { State::Done } else { State::Bad });
        (x.steps, x.task) = (vec![(at, end)], t.id.clone());
        m.put(x);
    }
    asks(m, t, planned, now);
    for h in t.holds.iter().chain(&t.held_at) {
        if let Some(at) = ms(&h.at) {
            m.tell(at, Beat::Held, None, None, &h.why);
        }
    }
    if let Some(at) = ended(t) {
        m.tell(at, Beat::Ended, None, None, "");
    }
}
/// The files that went with a request.
fn given(
    m: &mut Making,
    t: &Task,
    q: (&str, Who, Option<Kind>, Option<&String>),
    l: Option<&[Gave]>,
    at: i64,
    back: Option<(i64, bool)>,
) {
    let Some(l) = l else {
        m.net.gap = true;
        return;
    };
    for (n, f) in l.iter().enumerate() {
        // his own work came back to him: nothing went from one to another
        if f.by == Some(q.1) {
            continue;
        }
        let id = format!("f/{}", f.file);
        let item = m.at.get(&id).copied().unwrap_or_else(|| {
            // it was in the project before them
            let mut x = blank(id, Sort::File, f.file.clone(), f.by.filter(|w| w.member()), at);
            x.steps = vec![(at, State::Done)];
            m.put(x)
        });
        if let Some(&turn) = m.at.get(&format!("c/{}", q.0))
            && !m.net.items[turn].ties.iter().any(|t| t.0 == item)
        {
            m.net.items[turn].ties.push((item, Tie::Read));
        }
        let i = m.net.moves.len();
        m.net.moves.push(Move {
            id: format!("mv/{}/{n}", q.0),
            at,
            from: f.by.filter(|w| w.member()),
            to: q.1,
            item,
            file: f.file.clone(),
            v: f.v.clone(),
            size: f.size,
            whole: f.whole,
            kind: q.2,
            goal: q.3.cloned(),
            task: t.id.clone(),
            back,
        });
        m.net.events.push(Event {
            at,
            what: Beat::Move,
            who: Some(q.1),
            item: Some(item),
            moved: Some(i),
            text: String::new(),
        });
    }
}
fn skills(m: &mut Making, t: &Task, of: &HashMap<&str, usize>, planned: i64) {
    for (n, s) in t.skills.iter().flatten().enumerate() {
        let label = format!("S{}", n + 1);
        let out = t.kit.iter().flat_map(|k| &k.out).any(|o| o.id == s.id);
        let mut by: Vec<(Option<Who>, Vec<usize>)> = vec![];
        for g in t.goals.iter().filter(|g| g.skills.contains(&label)) {
            let who = g.by.or(g.member).filter(|w| w.member());
            match by.iter_mut().find(|x| x.0 == who) {
                Some(x) => x.1.push(of[g.id.as_str()]),
                None => by.push((who, vec![of[g.id.as_str()]])),
            }
        }
        if by.is_empty() {
            by.push((None, vec![]));
        }
        for (who, goals) in by {
            let mut x =
                blank(format!("s/{}/{}", s.id, who.map_or("", Who::id)), Sort::Skill, s.name.clone(), who, planned);
            // it is given with the first request of a piece it was chosen for, and proven with that piece
            let when = |f: fn(State) -> bool| {
                goals
                    .iter()
                    .flat_map(|g| &m.net.items[*g].steps)
                    .filter(|s| f(s.1) && s.0 >= planned)
                    .map(|s| s.0)
                    .min()
            };
            x.steps = vec![(planned, if out { State::Off } else { State::Wait })];
            if !out {
                x.steps.extend(when(|s| s == State::Now).map(|at| (at, State::Now)));
                x.steps.extend(when(|s| s == State::Done).map(|at| (at, State::Done)));
            }
            x.steps.sort_by_key(|s| s.0);
            (x.task, x.note, x.key) = (t.id.clone(), s.why.clone(), s.id.clone());
            x.ties = goals.into_iter().map(|g| (g, Tie::Used)).collect();
            m.put(x);
        }
    }
}
fn asks(m: &mut Making, t: &Task, planned: i64, now: i64) {
    let mut one = |id: String, text: &str, at: i64, s: State| {
        let mut x = blank(id, Sort::Ask, brief(text, 80), None, at);
        (x.steps, x.task, x.note) = (vec![(at, s)], t.id.clone(), text.into());
        let i = m.put(x);
        if s == State::Stuck {
            m.tell(at, Beat::Asked, None, Some(i), &brief(text, 120));
        }
    };
    for (n, d) in t.decisions.iter().enumerate() {
        one(format!("d/{}/{n}", t.id), d, planned, State::Done);
    }
    for (n, a) in t.answered.iter().flatten().enumerate() {
        one(format!("q/{}/{n}", t.id), &a.text, planned, State::Done);
    }
    let last = t.clock.iter().flatten().filter_map(at_of).map(|s| s.1).max().unwrap_or(now);
    if t.answered.is_none() && !t.status.over() {
        for (n, q) in t.questions.iter().enumerate() {
            one(format!("q/{}/{n}", t.id), &q.text, last, State::Stuck);
        }
    }
}
/// Nothing happened for longer than this: it takes no more of the bar than a moment.
const STILL: i64 = 30_000;
fn bar(n: &Net, now: i64) -> Vec<(i64, i64)> {
    let mut l: Vec<(i64, i64)> = n.turns.iter().map(|t| (t.1, t.1 + t.2)).collect();
    l.extend(n.events.iter().map(|e| (e.at, e.at)));
    l.push((n.from, n.from));
    l.push((n.to, n.to));
    if n.live {
        let on = n.items.iter().filter(|i| !i.sort.named() && i.state(now) == State::Now);
        l.extend(on.map(|i| (i.at, now)));
    }
    l.sort_unstable();
    let (mut out, mut shown, mut end) = (vec![(n.from, 0)], 0, n.from);
    for (a, b) in l {
        if a > end {
            shown += (a - end).min(STILL);
            out.push((a, shown));
            end = a;
        }
        if b > end {
            shown += b - end;
            out.push((b, shown));
            end = b;
        }
    }
    out
}
impl Net {
    /// Where a moment stands on the bar, from 0 to 1.
    pub fn place(&self, at: i64) -> f32 {
        let whole = self.bar.last().map_or(0, |x| x.1).max(1);
        let i = self.bar.partition_point(|x| x.0 <= at);
        let Some(&(a, x)) = self.bar.get(i.wrapping_sub(1)) else { return 0.0 };
        let shown = self.bar.get(i).map_or(x, |&(b, y)| x + (at - a) * (y - x) / (b - a).max(1));
        shown as f32 / whole as f32
    }
    /// The moment at a place of the bar.
    pub fn moment(&self, place: f32) -> i64 {
        let whole = self.bar.last().map_or(0, |x| x.1);
        let want = (f64::from(place.clamp(0.0, 1.0)) * whole as f64) as i64;
        let i = self.bar.partition_point(|x| x.1 <= want);
        let Some(&(a, x)) = self.bar.get(i.wrapping_sub(1)) else { return self.from };
        self.bar.get(i).map_or(self.to.max(a), |&(b, y)| a + (want - x) * (b - a) / (y - x).max(1))
    }
    /// How much of the bar there is, in the time it takes to see it at its own speed.
    pub fn long(&self) -> i64 {
        self.bar.last().map_or(0, |x| x.1)
    }
    pub fn find(&self, id: &str) -> Option<usize> {
        self.items.iter().position(|i| i.id == id)
    }
    pub fn members(&self, at: i64) -> Vec<Member> {
        self.team.iter().map(|w| self.member(*w, at)).collect()
    }
    pub fn member(&self, who: Who, at: i64) -> Member {
        let mine = || self.items.iter().enumerate().filter(move |x| x.1.home == Some(who) && x.1.at <= at);
        let mut m = Member { who: Some(who), since: self.from, ..Default::default() };
        for t in self.turns.iter().filter(|t| t.0 == who && t.1 <= at) {
            m.turns += 1;
            m.lost += u32::from(!t.4 && t.1 + t.2 <= at);
            m.worked += t.2.min(at - t.1);
            m.told += t.3;
            m.since = m.since.max((t.1 + t.2).min(at));
        }
        m.items = mine().count();
        let on = mine().rev().find(|x| x.1.kind.is_some() && x.1.state(at) == State::Now);
        m.now = on.and_then(|(_, x)| Some((x.kind?, x.ties.iter().find(|t| t.1 != Tie::Then).map(|t| t.0), x.at)));
        if m.now.is_none() {
            let left = mine().filter(|x| x.1.goal.is_some() && x.1.sort.named() && x.1.state(at) == State::Wait);
            for (_, x) in left {
                for n in x.needs().filter(|n| self.items[*n].state(at) != State::Done) {
                    if !m.waits.contains(&n) && self.items[n].home != Some(who) {
                        m.waits.push(n);
                    }
                }
            }
        }
        m
    }
    /// What holds up the most, when it holds up more than one. Counted from what depends on it, and not guessed.
    pub fn neck(&self, at: i64) -> Option<Neck> {
        let mut then: HashMap<usize, Vec<usize>> = HashMap::new();
        for (i, x) in self.items.iter().enumerate() {
            x.needs().for_each(|n| then.entry(n).or_default().push(i));
        }
        let held = |from: usize| {
            let (mut seen, mut l) = (HashSet::from([from]), vec![from]);
            let mut out = vec![];
            while let Some(i) = l.pop() {
                for &n in then.get(&i).into_iter().flatten() {
                    if self.items[n].at <= at && self.items[n].state(at) == State::Wait && seen.insert(n) {
                        out.push(n);
                        l.push(n);
                    }
                }
            }
            out
        };
        let open = |i: &usize| !matches!(self.items[*i].state(at), State::Done | State::Off) && self.items[*i].at <= at;
        let l = then.keys().copied().filter(open).map(|i| (i, held(i))).filter(|x| x.1.len() > 1);
        let (item, mut holds) = l.max_by_key(|x| (x.1.len(), std::cmp::Reverse(x.0)))?;
        holds.sort_unstable();
        let since = holds.iter().map(|h| self.items[*h].since(at)).min().unwrap_or(at);
        Some(Neck { item, holds, since })
    }
    /// What is not finished before this one is, and what this one stands on: its whole path.
    pub fn path(&self, of: usize) -> HashSet<usize> {
        let mut out = HashSet::from([of]);
        let mut l = vec![of];
        while let Some(i) = l.pop() {
            l.extend(self.items[i].needs().filter(|n| out.insert(*n)));
        }
        l.push(of);
        while let Some(i) = l.pop() {
            let next = self.items.iter().enumerate().filter(|(_, x)| x.needs().any(|n| n == i)).map(|x| x.0);
            l.extend(next.filter(|n| out.insert(*n)));
        }
        out
    }
    /// How many of its pieces are proven, of how many.
    pub fn done(&self, at: i64) -> (usize, usize) {
        let l = || {
            self.items.iter().filter(|i| i.goal.is_some() && matches!(i.sort, Sort::File | Sort::Piece) && i.at <= at)
        };
        (l().filter(|i| i.state(at) == State::Done).count(), l().count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Made, Tool};
    use crate::when::iso;

    fn took(turn: &str, g: Option<&str>, m: Who, k: Kind, at: i64, long: i64, gave: Option<Vec<Gave>>) -> Clock {
        let g = g.map(String::from);
        Clock {
            turn: turn.into(),
            k: Some(k),
            m: Some(m),
            at: iso(at),
            ms: long,
            ok: true,
            g,
            size: 100,
            gave,
            ..Default::default()
        }
    }
    fn goal(id: &str, m: Who, needs: &[&str], status: GoalState) -> Goal {
        Goal {
            id: id.into(),
            title: format!("piece {id}"),
            file: Some(format!("{id}.js")),
            member: Some(m),
            needs: needs.iter().map(|x| x.to_string()).collect(),
            status,
            ..Default::default()
        }
    }
    fn gave(f: &str, by: Who) -> Gave {
        Gave { file: f.into(), by: Some(by), v: "d1".into(), size: 40, whole: true, ..Default::default() }
    }
    /// `a` is made, sent back and made again; `b` was given it; `c` and `d` wait for `b`, which is being made.
    fn room() -> Room {
        let mut b = goal("b", Who::Chatgpt, &["a"], GoalState::Todo);
        b.skills = vec!["S1".into()];
        let t = Task {
            id: "t".into(),
            at: iso(0),
            began: Some(iso(0)),
            status: TaskState::Running,
            goals: vec![
                goal("a", Who::Claude, &[], GoalState::Done),
                b,
                goal("c", Who::Gemini, &["b"], GoalState::Todo),
                goal("d", Who::Gemini, &["c"], GoalState::Todo),
            ],
            skills: Some(vec![Tool { id: "sk".into(), name: "Orders".into(), ..Default::default() }]),
            decisions: vec!["pay on delivery".into()],
            clock: Some(vec![
                took("1", None, Who::Claude, Kind::Plan, 1_000, 4_000, Some(vec![])),
                took("2", Some("a"), Who::Claude, Kind::Work, 10_000, 5_000, Some(vec![])),
                took("3", Some("a"), Who::Gemini, Kind::Check, 16_000, 2_000, Some(vec![gave("a.js", Who::Claude)])),
                took("4", Some("a"), Who::Claude, Kind::Work, 19_000, 3_000, Some(vec![gave("a.js", Who::Claude)])),
                took("5", Some("a"), Who::Gemini, Kind::Check, 23_000, 2_000, Some(vec![gave("a.js", Who::Claude)])),
            ]),
            ..Default::default()
        };
        let q = Turn {
            id: "6".into(),
            since: iso(600_000),
            kind: Kind::Work,
            member: Some(Who::Chatgpt),
            task: Some("t".into()),
            goal: Some("b".into()),
            gave: Some(vec![gave("a.js", Who::Claude)]),
            ..Default::default()
        };
        Room { id: "r".into(), team: Who::MEMBERS.into(), tasks: vec![t], turn: Some(q), ..Default::default() }
    }
    #[test]
    fn what_was_in_a_request_is_read_from_it() {
        let mut r = room();
        r.made.push(Made { file: "a.js".into(), draft: "v2".into(), by: Some(Who::Claude), ..Default::default() });
        let said = "look:\n<material name=\"a.js\">\nlet a;\n</material>\n<material name=\"reply\">\n{}\n</material>\n<material name=\"notes.md\">\none\n[… حُذفت الأسطر 2-9]\n</material>";
        let q = Turn { prompt: said.into(), task: Some("t".into()), ..Default::default() };
        let l = carried(&r, &q);
        let l: Vec<_> = l.iter().map(|x| (x.file.as_str(), x.by, x.v.as_str(), x.size, x.whole)).collect();
        assert_eq!(l, [("a.js", Some(Who::Claude), "v2", 6, true), ("notes.md", None, "", 24, false)]);
    }
    #[test]
    fn each_thing_stands_as_it_stood_then() {
        let n = net(&room(), None, 700_000);
        let a = &n.items[n.find("f/a.js").unwrap()];
        let at = |x: i64| a.state(x);
        assert_eq!(at(6_000), State::Wait);
        assert_eq!(at(12_000), State::Now);
        assert_eq!(at(15_500), State::Made);
        assert_eq!(at(17_000), State::Check);
        assert_eq!(at(18_500), State::Bad, "it was sent back");
        assert_eq!(at(30_000), State::Done);
        assert!(n.items.iter().all(|i| i.steps.windows(2).all(|w| w[0].0 <= w[1].0)));
        assert_eq!(n.done(700_000), (1, 4));
        // one that found a fault, and one that did not
        let looks: Vec<State> = n.items.iter().filter(|i| i.sort == Sort::Test).map(|i| i.state(700_000)).collect();
        assert_eq!(looks, [State::Bad, State::Done]);
        let skill = &n.items[n.find("s/sk/chatgpt").unwrap()];
        assert_eq!((skill.state(100_000), skill.state(650_000)), (State::Wait, State::Now));
    }
    #[test]
    fn only_what_went_from_one_to_another_is_a_move() {
        let n = net(&room(), None, 700_000);
        let l: Vec<_> = n.moves.iter().map(|m| (m.id.as_str(), m.from, m.to, m.back)).collect();
        let (c, g) = (Some(Who::Claude), Who::Gemini);
        assert_eq!(
            l,
            [
                ("mv/3/0", c, g, Some((18_000, true))),
                ("mv/5/0", c, g, Some((25_000, true))),
                ("mv/6/0", c, Who::Chatgpt, None)
            ]
        );
        assert!(!n.gap);
        let mut r = room();
        r.tasks[0].clock.as_mut().unwrap()[1].gave = None;
        assert!(net(&r, None, 700_000).gap, "what was not written down is said");
    }
    #[test]
    fn who_waits_and_what_holds_them_up() {
        let n = net(&room(), None, 700_000);
        let b = n.find("f/b.js").unwrap();
        let l = n.members(700_000);
        assert_eq!(l[1].now, Some((Kind::Work, Some(b), 600_000)));
        assert_eq!((l[2].waits.as_slice(), l[2].since), ([b].as_slice(), 25_000));
        let neck = n.neck(700_000).unwrap();
        assert_eq!((neck.item, neck.holds.len()), (b, 2));
        assert_eq!(n.path(b).len(), 4);
        assert!(net(&Room::default(), None, 5).neck(5).is_none());
    }
    #[test]
    fn long_silences_are_short_on_the_bar() {
        let n = net(&room(), None, 700_000);
        // the first piece is not lost at the side of ten minutes in which nothing happened
        assert!(n.place(25_000) > 0.15 && n.place(n.to) == 1.0 && n.place(n.from) == 0.0);
        for at in [0, 3_000, 12_000, 24_000, 300_000, 650_000, 700_000] {
            assert!((n.moment(n.place(at)) - at).abs() < 700, "{at}: {}", n.moment(n.place(at)));
        }
    }
}
