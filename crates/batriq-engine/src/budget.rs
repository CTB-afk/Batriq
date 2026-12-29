//! What every request used, and the limits he set: checked in the engine before each one begins, with those that are still running counted.
use crate::step::of;
use crate::*;
use batriq_core::link::at_least;
use batriq_core::text::len;
use batriq_core::usage::{Budget, Cap, Guess, Pace, Sum, Use, guess_left, guess_new};
use batriq_core::when::{begins_next, day, first_day, ms};
use std::collections::BTreeMap;

/// In the database, a small record for each day.
pub const KEY: &str = "used-";
/// Tokens a reply is taken to have before it came, where a price is known.
const REPLY: f64 = 2000.0;

/// A limit was reached.
#[derive(Debug, Clone, PartialEq)]
pub struct Full {
    pub why: String,
    /// When it is counted anew. None: only he can go on.
    pub until: Option<i64>,
}
#[derive(Debug, Clone, Default)]
pub struct Ledger {
    pub days: BTreeMap<String, Vec<Use>>,
}
impl Ledger {
    pub fn read<'a>(all: impl IntoIterator<Item = (&'a String, &'a Value)>) -> Ledger {
        let one = |(k, v): (&String, &Value)| {
            Some((k.strip_prefix(KEY)?.to_string(), serde_json::from_value(v.clone()).unwrap_or_default()))
        };
        Ledger { days: all.into_iter().filter_map(one).collect() }
    }
    /// From this day on, until another one that is not counted.
    pub fn between<'a>(&'a self, from: &str, to: Option<&str>) -> impl Iterator<Item = &'a Use> + use<'a> {
        let (from, to) = (from.to_string(), to.map(String::from));
        let l = self.days.range(from..).take_while(move |x| to.as_ref().is_none_or(|t| x.0 < t));
        l.flat_map(|x| x.1)
    }
    pub fn of_room<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Use> {
        self.days.values().flatten().filter(move |u| u.room == id)
    }
    fn at(&mut self, day: &str, room: &str, by: Option<Who>, link: Option<(String, String)>) -> &mut Use {
        let l = self.days.entry(day.into()).or_default();
        let id = link.as_ref().map(|x| &x.0);
        let i = l.iter().position(|u| u.room == room && u.by == by && u.link.as_ref() == id).unwrap_or_else(|| {
            let (id, label) = link.map_or((None, String::new()), |x| (Some(x.0), x.1));
            l.push(Use { day: day.into(), room: room.into(), by, link: id, label, ..Default::default() });
            l.len() - 1
        });
        &mut l[i]
    }
}
/// How a model did with the pieces that somebody else checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    pub by: Option<Who>,
    /// An added model that is still on his list, by its id.
    pub link: Option<String>,
    pub label: String,
    pub here: bool,
    /// Dollars for a million tokens written, where its service tells.
    pub price: Option<f64>,
    pub first: u32,
    pub all: u32,
}
/// With fewer pieces than this nothing is compared.
pub const PIECES: u32 = 5;

/// What is full, in words. Each is a whole sentence, so that it reads right in both languages.
fn words(of: &str, what: &str, used: &str, cap: &str) -> String {
    match (of, what) {
        ("day", "asks") => format!("اكتملت ميزانية اليوم من الطلبات: {used} من {cap}."),
        ("day", "minutes") => format!("اكتملت ميزانية اليوم من دقائق العمل: {used} من {cap}."),
        ("day", _) => format!("ما بقي في ميزانية اليوم ما يكفي لطلب جديد: {used} من {cap} دولار."),
        ("month", "asks") => format!("اكتملت ميزانية الشهر من الطلبات: {used} من {cap}."),
        ("month", "minutes") => format!("اكتملت ميزانية الشهر من دقائق العمل: {used} من {cap}."),
        ("month", _) => format!("ما بقي في ميزانية الشهر ما يكفي لطلب جديد: {used} من {cap} دولار."),
        (_, "asks") => format!("اكتملت ميزانية المشروع من الطلبات: {used} من {cap}."),
        (_, "minutes") => format!("اكتملت ميزانية المشروع من دقائق العمل: {used} من {cap}."),
        _ => format!("ما بقي في ميزانية المشروع ما يكفي لطلب جديد: {used} من {cap} دولار."),
    }
}
/// How each of them begins.
const FULL: [&str; 3] = ["اكتملت ميزانية", "ما بقي في ميزانية", SOON];
/// The money is there only if those at work now take less than they may.
const SOON: &str = "طلب ثانٍ شغال الآن، وننتظر تكلفته حتى ما تتعدى الميزانية.";

impl Rooms {
    /// What a request to an added model is expected to take, so that several at once do not pass the limit together. None: its price is not known.
    fn expected(&self, link: &str, letters: &str) -> Option<f64> {
        let c = &self.link(link)?.caps;
        Some((at_least(letters) as f64 * c.price_in? + REPLY * c.price_out?) / 1e6)
    }
    /// Is there a limit that one more request would pass? `next`: the model it would go to, and its words.
    pub(crate) fn full(&self, room: &Room, next: Option<(&str, &str)>) -> Option<Full> {
        let Budget { day: a, month: b, .. } = &self.set.budget;
        if a.none() && b.none() && room.budget.none() {
            return None;
        }
        let now = now_ms();
        let mine = |q: &&Turn| q.status == TurnState::Running;
        let on = |r: &Room| -> (i64, f64) {
            let l: Vec<&Turn> = turns_of(r).filter(mine).collect();
            let took = l.iter().filter_map(|q| Some((now - ms(&q.since)?).max(0))).sum();
            (took, l.iter().filter_map(|q| self.expected(q.via.as_deref()?, &q.prompt)).sum())
        };
        let (own_ms, own_cost) = on(room);
        // the room that is worked in is out of the list
        let others = self.rooms.values().filter(|r| r.id != room.id).map(on);
        let (all_ms, all_cost) = others.fold((own_ms, own_cost), |x, y| (x.0 + y.0, x.1 + y.1));
        let this = next.and_then(|(id, words)| self.expected(id, words)).unwrap_or(0.0);
        let look = |of: &str, c: &Cap, s: Sum, running: (i64, f64), until: Option<i64>| {
            let full = |what: &str, used: String, cap: String| Some(Full { why: words(of, what, &used, &cap), until });
            if let Some(n) = c.asks.filter(|n| s.asks >= *n) {
                return full("asks", s.asks.to_string(), n.to_string());
            }
            let min = (s.ms + running.0) / MIN;
            if let Some(n) = c.minutes.filter(|n| min >= i64::from(*n)) {
                return full("minutes", min.to_string(), n.to_string());
            }
            let was = s.cost.unwrap_or(0.0);
            let cost = was + running.1;
            // only what has a price can pass it
            let next_costs = next.is_some_and(|x| self.expected(x.0, x.1).is_some());
            let n = c.cost.filter(|n| was >= *n || (next_costs && cost + this > *n))?;
            if was < n && was + this <= n {
                return Some(Full { why: SOON.into(), until: Some(now + 15_000) });
            }
            full("cost", format!("{was:.2}"), format!("{n:.2}"))
        };
        let since = |of: &str| Sum::of(self.used.between(&first_day(now, of, 0), None));
        look("room", &room.budget, Sum::of(self.used.of_room(&room.id)), (own_ms, own_cost), None)
            .filter(|_| !room.budget.none())
            .or_else(|| {
                (!b.none())
                    .then(|| look("month", b, since("month"), (all_ms, all_cost), Some(begins_next(now, "month"))))?
            })
            .or_else(|| {
                (!a.none()).then(|| look("day", a, since("day"), (all_ms, all_cost), Some(begins_next(now, "day"))))?
            })
    }
    /// For the work that is not in a project, such as the study of skills.
    pub fn full_now(&self) -> Option<Full> {
        self.full(&Room::default(), None)
    }
    fn entry(&mut self, room: &str, by: Option<Who>, link: Option<&str>) -> &mut Use {
        let link = link.map(|id| (id.to_string(), self.link(id).map_or(String::new(), |l| l.label().to_string())));
        self.dirty.used = true;
        self.used.at(&day(now_ms()), room, by, link)
    }
    /// A request goes out now. It is counted before its answer, so that others beside it see it.
    pub(crate) fn sent(&mut self, room: &str, q: &Turn, spared: usize) {
        let u = self.entry(room, q.member, q.via.as_deref());
        u.asks += 1;
        u.spared += spared as u64;
    }
    /// One outside the projects, whose time and words are known only when it is over.
    pub fn sent_alone(&mut self, by: Who) {
        self.entry("", Some(by), None).asks += 1;
        self.settle();
    }
    /// It ended, well or not.
    pub(crate) fn came(&mut self, room: &str, q: &Turn, spent: Option<&Spent>, ok: bool) {
        let took = ms(&q.since).map_or(0, |at| (now_ms() - at).max(0));
        self.note_use(room, q.member, q.via.as_deref(), took, spent, ok);
    }
    pub fn came_alone(&mut self, by: Who, took: i64, spent: Option<&Spent>, ok: bool) {
        self.note_use("", Some(by), None, took, spent, ok);
        self.settle();
    }
    /// The next words while he writes: asked of an added model, outside of every talk.
    pub fn quick_used(&mut self, room: &str, link: &str, took: i64, spent: Option<&Spent>, ok: bool) {
        self.entry(room, None, Some(link)).asks += 1;
        self.note_use(room, None, Some(link), took, spent, ok);
        self.settle();
    }
    fn note_use(&mut self, room: &str, by: Option<Who>, link: Option<&str>, took: i64, s: Option<&Spent>, ok: bool) {
        let u = self.entry(room, by, link);
        u.ms += took;
        u.failed += u32::from(!ok);
        let Some(s) = s else { return };
        u.told += u32::from(s.read.is_some() || s.wrote.is_some());
        let add = |to: &mut Option<f64>, n: Option<f64>| {
            if let Some(n) = n {
                *to = Some(to.unwrap_or(0.0) + n);
            }
        };
        add(&mut u.read, s.read);
        add(&mut u.again, s.again);
        add(&mut u.wrote, s.wrote);
        add(&mut u.cost, s.cost);
    }
    /// Nothing new is begun: what is being written is let finish, then it stops with the reason. True when that is so.
    pub(crate) fn at_the_limit(&mut self, room: &mut Room, t: usize) -> bool {
        let Some(f) = self.full(room, None) else { return false };
        self.stop_at(room, t, f);
        true
    }
    pub(crate) fn stop_at(&mut self, room: &mut Room, t: usize, f: Full) {
        let his = of(&room.tasks[t]);
        if turns_of(room).any(|q| his(q) && q.status == TurnState::Running) {
            return;
        }
        let x = &mut room.tasks[t];
        (x.held, x.was) = (f.until.is_some(), f.why.clone());
        x.why = match f.until {
            Some(_) if f.why == SOON => f.why,
            Some(at) => format!("{} يكملون وحدهم {} إن بقي التطبيق مفتوحاً.", f.why, batriq_core::when::spoken(at)),
            None => f.why,
        };
        x.status = TaskState::Paused;
        x.resume_at = f.until;
        let why = x.why.clone();
        batriq_core::clock::hold(x, &why);
        self.save(room);
    }
    /// The limits changed: whoever stopped at one looks again.
    fn limits_changed(&mut self) {
        for id in self.ids() {
            self.with(&id, |s, room| {
                let mut any = false;
                for t in room
                    .tasks
                    .iter_mut()
                    .filter(|t| t.status == TaskState::Paused && FULL.iter().any(|f| t.why.starts_with(f)))
                {
                    t.resume_at = Some(now_ms());
                    any = true;
                }
                if any {
                    s.save(room);
                }
            });
        }
        self.wake();
        self.settle();
    }
    pub fn set_budget(&mut self, b: Budget) {
        self.set.budget = b;
        self.keep_settings();
        self.limits_changed();
    }
    pub fn set_room_budget(&mut self, id: &str, c: Cap) -> Told<()> {
        self.go(id, |s, room| {
            room.budget = c;
            s.save(room);
            Ok(())
        })?;
        self.limits_changed();
        Ok(())
    }

    // ---- what it may take, and who does it well ----
    fn every_task(&self) -> Vec<&Task> {
        self.rooms.values().flat_map(|r| &r.tasks).collect()
    }
    pub fn expects(&self, pace: Pace, mode: &str) -> Option<Guess> {
        guess_new(&self.every_task(), pace, mode)
    }
    pub fn expects_left(&self, room: &str, task: &str) -> Option<Guess> {
        guess_left(&self.every_task(), self.get(room)?.tasks.iter().find(|t| t.id == task)?)
    }
    /// Who did the pieces that were checked by another, the one with the best record first. Added models and members apart.
    pub fn fits(&self) -> Vec<Fit> {
        let mut l: Vec<Fit> = vec![];
        for g in self.rooms.values().flat_map(|r| &r.tasks).flat_map(|t| &t.goals) {
            if !g.done() || g.by.is_none() || g.checked_by.is_none_or(|c| Some(c) == g.by) || g.image() {
                continue;
            }
            let via = g.how.as_ref().and_then(|h| h.via.clone());
            let (by, label) = if via.is_some() { (None, via.unwrap_or_default()) } else { (g.by, String::new()) };
            let i = l.iter().position(|f| f.by == by && f.label == label).unwrap_or_else(|| {
                let x = self.set.links.iter().find(|x| by.is_none() && x.label() == label);
                l.push(Fit {
                    by,
                    link: x.map(|x| x.id.clone()),
                    here: x.is_some_and(batriq_core::link::Link::here),
                    price: x.and_then(|x| x.caps.price_out),
                    label,
                    first: 0,
                    all: 0,
                });
                l.len() - 1
            });
            l[i].all += 1;
            l[i].first += u32::from(g.tries == 0);
        }
        let rate = |f: &Fit| if f.all < PIECES { -1.0 } else { f64::from(f.first) / f64::from(f.all) };
        l.sort_by(|a, b| rate(b).total_cmp(&rate(a)).then(b.all.cmp(&a.all)));
        l
    }
    /// The added model that costs least and does nearly as well as the best: worth the light pieces. None when there is nothing to go by.
    pub fn cheapest_that_fits(&self) -> Option<Fit> {
        let l = self.fits();
        let rate = |f: &Fit| f64::from(f.first) / f64::from(f.all);
        let best = l.iter().filter(|f| f.all >= PIECES).map(rate).max_by(f64::total_cmp)?;
        let good =
            |f: &&Fit| f.all >= PIECES && f.link.is_some() && rate(f) >= best - 0.15 && (f.here || f.price.is_some());
        let costs = |f: &Fit| if f.here { 0.0 } else { f.price.unwrap_or(f64::MAX) };
        l.iter().filter(good).min_by(|a, b| costs(a).total_cmp(&costs(b))).cloned()
    }
    /// How he works in this task now: longer or shorter thought than usual.
    pub(crate) fn paced(usual: Option<&'static str>, kind: Kind, pace: Pace, checks: bool) -> Option<&'static str> {
        match (pace, usual) {
            (Pace::Saver, Some("medium")) if !checks => Some("low"),
            (Pace::Best, Some("medium")) if kind != Kind::Chat => Some("high"),
            (Pace::Best, None) if kind == Kind::Work => Some("high"),
            _ => usual,
        }
    }
    /// The same words are not sent twice in one request. Letters left out.
    pub(crate) fn said_once(q: &mut Turn) -> usize {
        let was = len(&q.prompt);
        let (text, spared) = batriq_core::usage::once(&q.prompt);
        if spared > 0 && len(&text) < was {
            q.prompt = text;
            return spared;
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use batriq_core::link::{Caps, Link};
    use batriq_core::model::{Goal, GoalState, How};

    fn council(goals: Vec<Goal>, links: Vec<Link>) -> Rooms {
        let task = Task { goals, status: TaskState::Done, ..Default::default() };
        let room = Room { id: "r".into(), tasks: vec![task], ..Default::default() };
        let mut r = Rooms::new(std::env::temp_dir(), Saved { rooms: vec![room], ..Default::default() }, Can::default());
        r.set.links = links;
        r
    }
    fn pieces(n: usize, good: usize, by: Who, via: Option<&str>) -> Vec<Goal> {
        let how = via.map(|v| How { via: Some(v.into()), ..Default::default() });
        let checked_by = Who::MEMBERS.into_iter().find(|m| *m != by);
        let one = |i| Goal {
            status: GoalState::Done,
            by: Some(by),
            checked_by,
            tries: u32::from(i >= good),
            how: how.clone(),
            ..Default::default()
        };
        (0..n).map(one).collect()
    }
    fn link(name: &str, url: &str, price: Option<f64>) -> Link {
        let caps = Caps { price_out: price, ..Default::default() };
        Link { id: name.into(), name: name.into(), url: url.into(), model: name.into(), caps, ..Default::default() }
    }
    #[test]
    fn the_cheapest_that_is_nearly_as_good_is_suggested() {
        let far = "https://models.example.com/v1";
        let links = || {
            vec![
                link("dear", far, Some(30.0)),
                link("cheap", far, Some(2.0)),
                link("weak", "http://127.0.0.1:11434", None),
                link("silent", far, None),
            ]
        };
        let mut l = pieces(10, 10, Who::Claude, None);
        l.extend(pieces(10, 9, Who::Claude, Some("dear")));
        l.extend(pieces(10, 9, Who::Claude, Some("cheap")));
        l.extend(pieces(10, 4, Who::Claude, Some("weak")));
        l.extend(pieces(10, 10, Who::Claude, Some("silent")));
        let r = council(l.clone(), links());
        // the free one fails too often, and one with no known price is not called cheap
        assert_eq!(r.cheapest_that_fits().and_then(|f| f.link).as_deref(), Some("cheap"));
        assert_eq!(r.fits().len(), 5);
        // four pieces are too few to go by
        let few = pieces(4, 4, Who::Claude, Some("cheap"));
        assert_eq!(council(few, links()).cheapest_that_fits(), None);
        // taken away since: it is still told of, and not offered
        assert_eq!(council(l, vec![]).cheapest_that_fits(), None);
        // his own review of his own work says nothing
        let own: Vec<Goal> =
            pieces(9, 9, Who::Claude, None).into_iter().map(|g| Goal { checked_by: g.by, ..g }).collect();
        assert!(council(own, vec![]).fits().is_empty());
    }
}
