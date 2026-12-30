//! What the network says of a project: in its names, in the panel beside the map, and in rows. All of it is read from the record.
//! What is not known is said to be so, and what is only likely is never told as a fact.
use super::*;
use crate::net::{Detail, SPEEDS, Stage, color};
use crate::rows::clock;
use batriq_core::model::{Kind, Op, Rule, Who};
use batriq_core::net::{Beat, Event, Item, Member, Move, Net, Sort, State, Tie};
use batriq_core::text::brief;
use batriq_net::{Feed, Form, Ink, IsleIn, Mark, NodeIn, Pulse};
use batriq_ui::{Found, Knot, Plate, Sorted, Strip, Told};
use std::collections::HashMap;
use std::sync::Arc;

const LIVE: usize = 1;
const MODELS: usize = 2;
const SKILLS: usize = 3;
const FILES: usize = 4;
const MEMORY: usize = 5;
const SPEED: usize = 6;
/// So many rows of one kind in the panel; the search has the rest.
const FEW: usize = 8;
/// So many files go from one to another each in a train of its own. More of them go together.
const ONE_BY_ONE: usize = 3;

/// What the thread that draws is given.
#[derive(Clone, Debug, Default)]
pub struct Fed {
    pub net: Arc<Net>,
    pub at: i64,
    pub feed: Feed,
    pub details: Vec<Detail>,
    pub wide: Vec<f32>,
    pub moods: Vec<&'static str>,
}
/// The page, away from the screen.
#[derive(Clone, Debug, Default)]
pub struct Show {
    pub title: String,
    pub note: String,
    pub tone: &'static str,
    pub banner: String,
    pub offline: bool,
    /// The kind of what the panel shows.
    pub about: String,
    pub count: String,
    pub none: Option<(String, String, Vec<Act>)>,
    pub side: Vec<Row>,
    pub talk: bool,
    pub plates: Vec<Plate>,
    pub kinds: Vec<Sorted>,
    pub found: Vec<Found>,
    pub rows: Vec<Told>,
    pub menu: Vec<Act>,
    pub knots: Vec<Knot>,
    pub strips: Vec<Strip>,
    pub clock: String,
    pub caption: String,
    pub place: f32,
    pub fresh: i32,
    pub stall: bool,
    pub stage: Stage,
    pub fed: Fed,
}

fn net_cmd(p: &[&str]) -> String {
    let mut l = vec!["net"];
    l.extend(p);
    cmd(&l)
}
fn form(w: Who) -> Form {
    match w {
        Who::Claude => Form::Claude,
        Who::Chatgpt => Form::Chatgpt,
        Who::Gemini => Form::Gemini,
        _ => Form::Team,
    }
}
fn ink_of(i: &Item) -> Ink {
    match i.sort {
        Sort::Skill => Ink::Skill,
        Sort::Ask | Sort::Memory => Ink::Gold,
        _ => i.home.map_or(Ink::Soft, |w| Ink::of(form(w))),
    }
}
fn nm(c: &Ctx, w: Option<Who>) -> String {
    match w {
        Some(m) if m.member() => c.name(m.id()).into(),
        Some(Who::User) => c.t("You", "أنت"),
        _ => c.t("Batriq", "بطريق"),
    }
}
fn sort_id(s: Sort) -> &'static str {
    match s {
        Sort::File | Sort::Piece => "file",
        Sort::Skill => "skill",
        Sort::Test => "check",
        Sort::Need => "need",
        Sort::Ask => "ask",
        Sort::Memory => "memory",
        Sort::Turn => "turn",
        Sort::Word => "word",
    }
}
fn icon(i: &Item) -> &'static str {
    match i.sort {
        Sort::File if is_picture(&i.name) => "image",
        Sort::File => "file",
        Sort::Piece => "list",
        Sort::Skill => "book",
        Sort::Test => "find",
        Sort::Need => "pin",
        Sort::Ask => "you",
        Sort::Memory => "heart",
        Sort::Turn => "clock",
        Sort::Word => "talk",
    }
}
fn kind_name(l: Lang, s: Sort) -> &'static str {
    match s {
        Sort::File => l.t("File", "ملف"),
        Sort::Piece => l.t("Piece of work", "جزء من العمل"),
        Sort::Skill => l.t("Skill", "مهارة"),
        Sort::Test => l.t("Review or test", "مراجعة أو اختبار"),
        Sort::Need => l.t("Requirement", "مطلب"),
        Sort::Ask => l.t("Decision", "قرار"),
        Sort::Memory => l.t("Memory", "معلومة محفوظة"),
        Sort::Turn => l.t("Try", "محاولة"),
        Sort::Word => l.t("Message", "رسالة"),
    }
}
/// Its state in words, with the tone and the sign that go with them.
fn stand(l: Lang, i: &Item, at: i64) -> (&'static str, &'static str, &'static str) {
    let s = i.state(at);
    match (i.sort, s) {
        (Sort::Ask, State::Stuck) => (l.t("Waits for you", "ينتظر قرارك"), "you", "you"),
        (Sort::Ask, _) => (l.t("Agreed", "معتمد"), "good", "ok"),
        (Sort::Memory, _) => (l.t("Kept", "محفوظة"), "", ""),
        (Sort::Word, _) => (l.t("Said", "انقالت"), "", ""),
        (Sort::Skill, State::Wait) => (l.t("Chosen, not used yet", "اختاروها، ولسه ما استُخدمت"), "", "clock"),
        (Sort::Skill, State::Now) => (l.t("Its instructions are in use", "تعليماتها مستخدمة الآن"), "on", "clock"),
        (Sort::Skill, State::Done) => {
            (l.t("Used, and the work was accepted", "استُخدمت، والنتيجة مقبولة"), "good", "ok")
        }
        (Sort::Skill, State::Off) => (l.t("Taken off the list", "انشالت من القائمة"), "", "no"),
        (Sort::Need, State::Wait) => (l.t("Not begun", "ما بدأ"), "", "clock"),
        (Sort::Need, State::Now) => (l.t("Being worked on", "يشتغلون عليه"), "on", "clock"),
        (Sort::Need, State::Made) => (l.t("Made, and not proven", "تنفّذ، ولسه ما تحقق"), "you", ""),
        (Sort::Need, State::Done) => (l.t("Met and proven", "تحقق"), "good", "ok"),
        (Sort::Need, State::Bad) => (l.t("Not met", "ما تحقق"), "bad", "bad"),
        (Sort::Turn, State::Known) => (l.t("Answered", "رد"), "", ""),
        (Sort::Turn, State::Bad) => (l.t("Of no use", "ما نفع"), "bad", "bad"),
        (Sort::Test, State::Done) => (l.t("Passed", "نجح"), "good", "ok"),
        (Sort::Test, State::Bad) => (l.t("Found a fault", "ظهر خطأ"), "bad", "bad"),
        (Sort::Test, State::Off) => (l.t("Not run", "ما اشتغل"), "", ""),
        (_, State::Wait) => (l.t("Waits its turn", "ينتظر دوره"), "", "clock"),
        (_, State::Now) => (l.t("Being worked on", "يشتغلون عليه"), "on", "clock"),
        (_, State::Made) => (l.t("Written, not reviewed yet", "انكتب، ولسه ما تراجع"), "on", ""),
        (_, State::Check) => (l.t("Being reviewed", "يُراجع الآن"), "on", "eye"),
        (_, State::Done) => (l.t("Done and checked", "تم وتحقق"), "good", "ok"),
        (_, State::Bad) => (l.t("Sent back to be fixed", "رجع للتصليح"), "bad", "bad"),
        (_, State::Stuck) => (l.t("Stuck", "متعثر"), "bad", "you"),
        (_, State::Known) => (l.t("Known", "معروف"), "", ""),
        (_, State::Off) => (l.t("Off", "موقف"), "", "no"),
    }
}
fn tone_ink(t: &str) -> Ink {
    match t {
        "good" => Ink::Good,
        "bad" => Ink::Bad,
        "you" => Ink::Warn,
        _ => Ink::Soft,
    }
}
/// A look at a thing, or a trial of it.
fn look(l: Lang, k: Option<Kind>, of: &str) -> String {
    match k {
        Some(Kind::Test | Kind::Try | Kind::Walk) => say!(l, "Test of {of}", "اختبار {of}"),
        _ => say!(l, "Review of {of}", "مراجعة {of}"),
    }
}
fn title(c: &Ctx, n: &Net, i: &Item) -> String {
    let of = || i.ties.iter().find(|t| t.1 != Tie::Then).map(|t| n.items[t.0].name.clone());
    match i.sort {
        Sort::Test if of().is_some_and(|f| !f.is_empty()) => look(c.l, i.kind, &of().unwrap_or_default()),
        Sort::Turn | Sort::Test if i.kind.is_some() => {
            let k = i.kind.map_or("", Kind::id);
            let what = c.k.doing(&json!({ "kind": k }));
            of().map_or(what.clone(), |f| format!("{what} · {f}"))
        }
        _ if i.name.is_empty() => kind_name(c.l, i.sort).into(),
        _ => i.name.clone(),
    }
}
fn hour(st: &Stage, at: i64) -> String {
    let n = &st.net;
    format!("\u{2066}{}\u{2069}", clock((f64::from(n.place(at)) * n.long() as f64) as i64))
}
/// The end of what still goes on: this very moment, or the one that he looks at. The record itself may have ended long ago.
fn until(c: &Ctx, st: &Stage) -> i64 {
    let t = st.time();
    if st.at.is_none() { t.max(c.k.now) } else { t }
}
fn letters(l: Lang, n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    say!(l, "{out} letters", "{out} حرف")
}
/// The mode looks at these. The rest stays in sight, paler.
fn lit(mode: usize, s: Sort) -> bool {
    match mode {
        SKILLS => s == Sort::Skill,
        FILES => matches!(s, Sort::File | Sort::Piece),
        MEMORY => matches!(s, Sort::Ask | Sort::Memory),
        SPEED => matches!(s, Sort::Turn | Sort::File | Sort::Piece),
        _ => true,
    }
}
fn seen(st: &Stage, i: &Item, t: i64) -> bool {
    i.at <= t
        && !st.left.off.iter().any(|k| k == sort_id(i.sort))
        && !(st.left.hide_done && matches!(i.state(t), State::Done | State::Known) && i.sort != Sort::Memory)
        && (st.left.who.is_empty() || i.home.map_or("app", Who::id) == st.left.who)
}
/// The place of a thing in the record: a thing itself, or the one a transfer was of.
fn picked(st: &Stage) -> (Option<usize>, Option<usize>) {
    if st.on.starts_with("mv/") {
        let m = st.net.moves.iter().position(|m| m.id == st.on);
        return (m.map(|m| st.net.moves[m].item), m);
    }
    (st.net.find(&st.on), None)
}
fn isle(n: &Net, w: Option<Who>) -> usize {
    w.and_then(|w| n.team.iter().position(|t| *t == w)).map_or(0, |i| i + 1)
}
/// The same path in every word of it: what this one stands on, what stands on it, and those they are with.
fn alone(st: &Stage) -> Option<(HashSet<usize>, Vec<usize>)> {
    if !st.lone {
        return None;
    }
    let n = &st.net;
    if let Some(m) = st.on.strip_prefix('@') {
        let w = Who::read(m)?;
        let l = n.items.iter().enumerate().filter(|x| x.1.home == Some(w)).map(|x| x.0).collect();
        return Some((l, vec![isle(n, Some(w))]));
    }
    let l = n.path(picked(st).0?);
    let mut who: Vec<usize> = l.iter().map(|i| isle(n, n.items[*i].home)).collect();
    who.sort_unstable();
    who.dedup();
    Some((l, who))
}
pub fn feed(c: &Ctx, st: &Stage, team: &[Member]) -> (Feed, Vec<Detail>) {
    let (n, t, l) = (&st.net, st.time(), c.l);
    let live = st.at.is_none();
    let (on, moved) = picked(st);
    let path = alone(st);
    let mut f = Feed { rays: n.done(t), picked: on, lone: path.as_ref().map(|p| p.1.clone()), ..Default::default() };
    f.isles.push(IsleIn { id: "app".into(), ..Default::default() });
    for m in team {
        let looks = matches!(m.now, Some((Kind::Check | Kind::Review, ..)));
        let w = m.who.unwrap_or(Who::App);
        f.isles.push(IsleIn {
            id: w.id().into(),
            form: form(w),
            busy: m.now.is_some() && (live && n.live || st.playing),
            looks,
        });
    }
    let mut details = Vec::with_capacity(n.items.len());
    // of all the looks at one thing the last one tells how it stands
    let mut looked: HashMap<usize, usize> = HashMap::new();
    for (i, x) in n.items.iter().enumerate().filter(|x| x.1.sort == Sort::Test && x.1.at <= t) {
        for (of, _) in x.ties.iter().filter(|q| q.1 == Tie::Checked) {
            let last = looked.entry(*of).or_insert(i);
            if n.items[*last].at <= x.at {
                *last = i;
            }
        }
    }
    for (i, x) in n.items.iter().enumerate() {
        let (word, tone, sign) = stand(l, x, t);
        let s = x.state(t);
        let faint = !lit(st.left.mode, x.sort) || path.as_ref().is_some_and(|p| !p.0.contains(&i));
        // a look that found something wrong is over once the thing itself was put right
        let mended = || {
            x.ties.iter().any(|q| {
                matches!(q.1, Tie::Checked | Tie::Made)
                    && (n.items[q.0].state(t).proven() || x.sort == Sort::Test && looked.get(&q.0) != Some(&i))
            })
        };
        let bad = matches!(s, State::Bad | State::Stuck)
            && x.sort != Sort::Ask
            && !(matches!(x.sort, Sort::Test | Sort::Turn) && mended());
        let asks = x.sort == Sort::Ask && s == State::Stuck;
        // what the work was divided into has a place and a name of its own; the rest are told when one comes near
        let main = match x.sort {
            Sort::File | Sort::Piece => x.goal.is_some(),
            Sort::Skill | Sort::Ask => true,
            _ => false,
        };
        let put = st.left.places.iter().find(|p| p.0 == x.id).map(|p| (p.1, p.2));
        f.nodes.push(NodeIn {
            id: x.id.clone(),
            isle: isle(n, x.home),
            mark: match x.sort {
                Sort::File | Sort::Piece => Mark::Sheet,
                Sort::Test => Mark::Box,
                Sort::Ask | Sort::Memory | Sort::Need => Mark::Gem,
                Sort::Skill | Sort::Turn => Mark::Disc,
                Sort::Word => Mark::Dot,
            },
            ink: ink_of(x),
            name: if x.sort == Sort::File {
                last(&x.name).into()
            } else if x.sort == Sort::Test && !x.name.is_empty() {
                look(l, x.kind, last(&x.name))
            } else {
                brief(&title(c, n, x), 40)
            },
            shown: seen(st, x, t),
            proven: s.proven() || matches!(x.sort, Sort::Memory | Sort::Word),
            bad,
            faint,
            rank: match () {
                () if on == Some(i) => 9,
                () if (bad && x.sort.named() || asks) && !faint => 7,
                () if main && !faint => 5,
                () => 2,
            },
            ties: x.ties.iter().map(|t| t.0).collect(),
            main,
            put,
        });
        details.push(Detail {
            id: x.id.clone(),
            icon: icon(x),
            sign,
            ink: ink_of(x),
            tone: tone_ink(tone),
            note: format!("{} · {word}", nm(c, x.home)),
            more: match n.moves.iter().filter(|m| m.item == i && m.at <= t).count() {
                0 => String::new(),
                k => say!(l, "Went out {k} times", "انرسل {k} مرات"),
            },
        });
    }
    for m in team {
        for (i, x) in n.items.iter().enumerate().filter(|x| x.1.home == m.who && x.1.goal.is_some()) {
            if x.state(t) == State::Wait && f.waits.len() < 40 {
                f.waits.extend(x.needs().filter(|q| m.waits.contains(q)).map(|q| (i, q)));
            }
        }
    }
    f.way = moved.map(|m| &n.moves[m]).filter(|m| m.at <= t).map(|m| (m.item, isle(n, m.from), isle(n, Some(m.to))));
    (f, details)
}
fn last(f: &str) -> &str {
    f.rsplit('/').next().unwrap_or(f)
}
/// What came between two moments, as it is seen to happen.
pub fn pulses(l: Lang, n: &Net, from: i64, to: i64) -> Vec<Pulse> {
    let mut out = vec![];
    let new = n.items.iter().enumerate().filter(|x| x.1.at > from && x.1.at <= to).map(|x| Pulse::New { node: x.0 });
    out.extend(new.take(40));
    for e in n.events.iter().filter(|e| e.at > from && e.at <= to) {
        match (e.what, e.item) {
            (Beat::Took, Some(i)) => {
                let x = &n.items[i];
                let about = x.ties.iter().find(|t| t.1 != Tie::Then).map(|t| t.0);
                let turn = format!("mv/{}/", x.id.trim_start_matches("c/"));
                // what truly went with it, and the skills that were written into it
                let mut with: Vec<usize> = n.moves.iter().filter(|m| m.id.starts_with(&turn)).map(|m| m.item).collect();
                let by =
                    |s: &Item| s.sort == Sort::Skill && s.home == x.home && s.ties.iter().any(|t| Some(t.0) == about);
                with.extend(n.items.iter().enumerate().filter(|s| about.is_some() && by(s.1)).map(|s| s.0));
                out.push(Pulse::Took { isle: isle(n, e.who), about, with });
            }
            (Beat::Gave | Beat::Lost, _) => out.push(Pulse::Gave { isle: isle(n, e.who) }),
            (Beat::SentBack, Some(node)) => {
                let nth =
                    n.events.iter().filter(|x| x.what == Beat::SentBack && x.item == e.item && x.at <= e.at).count();
                out.push(Pulse::Back {
                    node, says: say!(l, "Sent back, time {nth}", "رجع للتصليح، المرة {nth}")
                });
            }
            (Beat::Done | Beat::Stuck, Some(node)) => out.push(Pulse::Seen { node }),
            (Beat::Move, Some(node)) => {
                let Some(m) = e.moved.map(|m| &n.moves[m]).filter(|m| m.from.is_some()) else { continue };
                out.push(Pulse::Move {
                    node,
                    from: isle(n, m.from),
                    to: isle(n, Some(m.to)),
                    name: last(&m.file).into(),
                    id: m.id.clone(),
                });
            }
            _ => {}
        }
    }
    out.truncate(80);
    together(l, n, out)
}
/// Many files from one to the same other at once are one train with their number. Pressed, it opens what was sent to him.
fn together(l: Lang, n: &Net, all: Vec<Pulse>) -> Vec<Pulse> {
    let mut many: HashMap<(usize, usize), usize> = HashMap::new();
    for p in &all {
        if let Pulse::Move { from, to, .. } = p {
            *many.entry((*from, *to)).or_default() += 1;
        }
    }
    let mut told = HashSet::new();
    let one = |p: Pulse| match p {
        Pulse::Move { node, from, to, .. } if many[&(from, to)] > ONE_BY_ONE => {
            let count = many[&(from, to)];
            told.insert((from, to)).then(|| Pulse::Move {
                node,
                from,
                to,
                name: say!(l, "{count} files", "{count} ملفات"),
                id: format!("@{}", to.checked_sub(1).and_then(|i| n.team.get(i)).map_or("app", |w| w.id())),
            })
        }
        p => Some(p),
    };
    all.into_iter().filter_map(one).collect()
}
/// The first time that it did not go well: when, and what.
pub fn stall(n: &Net) -> Option<(i64, String)> {
    let bad = |e: &&Event| matches!(e.what, Beat::SentBack | Beat::Stuck | Beat::Lost | Beat::Over(..));
    n.events.iter().find(|e| bad(e) && e.item.is_some()).map(|e| (e.at, n.items[e.item.unwrap_or(0)].id.clone()))
}
/// The things that have a name, in the order they came.
pub fn order(st: &Stage) -> Vec<String> {
    let t = st.time();
    let l = st.net.items.iter().filter(|i| i.sort.named() && seen(st, i, t) && lit(st.left.mode, i.sort));
    st.net.team.iter().map(|w| format!("@{}", w.id())).chain(l.map(|i| i.id.clone())).collect()
}
fn told(c: &Ctx, n: &Net, e: &Event) -> String {
    let l = c.l;
    let who = nm(c, e.who);
    let what = e.item.map_or(String::new(), |i| title(c, n, &n.items[i]));
    match e.what {
        Beat::Began => say!(l, "The work began: {}", "بدأ العمل: {}", brief(&e.text, 70)),
        Beat::Took => say!(l, "{who}: {what}", "{who}: {what}"),
        Beat::Gave => say!(l, "{who} answered", "{who} رد"),
        Beat::Lost => say!(l, "{who}’s answer was of no use", "رد {who} ما نفع"),
        Beat::SentBack => say!(l, "Sent back: {what}", "رجع للتصليح: {what}"),
        Beat::Done => say!(l, "Accepted: {what}", "انقبل: {what}"),
        Beat::Stuck => say!(l, "Stuck: {what}", "تعثر: {what}"),
        Beat::Over(a, b) => {
            let (a, b) = (nm(c, Some(a)), nm(c, Some(b)));
            say!(l, "{what} went from {a} to {b}", "{what} انتقلت من {a} إلى {b}")
        }
        Beat::Move => {
            let m = e.moved.map(|m| &n.moves[m]);
            let from = nm(c, m.and_then(|m| m.from));
            let f = m.map_or("", |m| last(&m.file));
            say!(l, "{f} was sent to {who} (by {from})", "انرسل {f} إلى {who} (من {from})")
        }
        Beat::Asked => say!(l, "They ask you: {}", "يسألونك: {}", brief(&e.text, 70)),
        Beat::Held => say!(l, "They stopped: {}", "توقفوا: {}", c.said(&e.text)),
        Beat::Said => say!(l, "You: {}", "أنت: {}", brief(&e.text, 70)),
        Beat::Ended => c.t("The task ended", "انتهت المهمة"),
    }
}
fn weighs(e: &Event) -> bool {
    !matches!(e.what, Beat::Took | Beat::Gave | Beat::Said | Beat::Done)
}
fn doing(
    c: &Ctx,
    st: &Stage,
    m: &Member,
    live: bool,
    scene: &batriq_core::scene::Scene,
) -> (String, &'static str, &'static str) {
    let (l, t) = (c.l, st.time());
    let w = m.who.unwrap_or(Who::App);
    // now it is said as the council says it: the two never tell of one member differently
    if live {
        let s = c.k.seat(w.id(), scene);
        return (
            s.what,
            s.mood,
            if s.you {
                "you"
            } else if s.live {
                "on"
            } else {
                ""
            },
        );
    }
    if let Some((k, i, _)) = m.now {
        let what = c.k.doing(&json!({ "kind": k.id() }));
        let mood = match k {
            Kind::Work | Kind::Draw => "work",
            Kind::Check | Kind::Review => "review",
            _ => "think",
        };
        return (i.map_or(what.clone(), |i| format!("{what} · {}", last(&st.net.items[i].name))), mood, "on");
    }
    if let Some(q) = m.waits.first() {
        let q = &st.net.items[*q];
        return (say!(l, "Waits for {}", "ينتظر {}", last(&q.name)), "wait", "");
    }
    let free = if m.turns == 0 {
        c.t("Not begun", "ما بدأ")
    } else {
        c.t("Nothing in hand", "ما عنده شيء الآن")
    };
    let _ = t;
    (free, "idle", "")
}

// ---- the page ----
pub fn page(c: &Ctx, kept: &Kept, x: &batriq_core::scene::Scene) -> Show {
    let st = &c.net;
    let (n, l, t, live) = (&st.net, c.l, st.time(), st.at.is_none());
    let team = n.members(t);
    let (feed, details) = feed(c, st, &team);
    let r = c.room();
    let mut o =
        Show { title: c.called(r.s("id"), r.s("title")), stage: st.clone(), talk: st.left.chat, ..Default::default() };
    let (note, tone) = match () {
        () if !live && st.playing => (c.t("The recording plays", "التسجيل يمشي"), ""),
        () if !live => (c.t("You look at a moment that passed", "تشوف لحظة مضت"), ""),
        () => (
            x.head.clone(),
            if x.you {
                "you"
            } else if x.good {
                "good"
            } else if x.off {
                "bad"
            } else {
                ""
            },
        ),
    };
    (o.note, o.tone) = (note, tone);
    if !c.k.home.b("online") {
        let at = n.events.iter().rev().find(|e| e.at <= t).map_or(String::new(), |e| batriq_core::words::when(l, e.at));
        o.offline = true;
        o.banner = if at.is_empty() {
            c.t("You are offline. This is what your computer has kept.", "ما فيه اتصال. اللي تشوفه محفوظ على جهازك.")
        } else {
            say!(
                l,
                "You are offline. This is what your computer has kept. The last event on record: {at}",
                "ما فيه اتصال. اللي تشوفه محفوظ على جهازك، وآخر حدث مسجل: {at}"
            )
        };
    } else if n.gap && !n.moves.iter().any(|m| m.at <= t) {
        o.banner = c.t(
            "This work was done before Batriq kept a record of what goes to each member. Transfers show from the next task on.",
            "هذا الشغل صار قبل ما يسجّل بطريق وش ينرسل لكل عضو. حركة الملفات تظهر من المهمة الجاية.",
        );
    }
    let real = n.items.iter().filter(|i| i.sort != Sort::Memory).count();
    if real == 0 {
        o.none = Some((
            c.t("The network begins with the first task", "الشبكة تبدأ مع أول مهمة"),
            c.t(
                "What they write or send each other appears here as it happens.",
                "اللي يكتبونه أو يرسلونه لبعض يظهر هنا أول ما يصير.",
            ),
            vec![act(c.t("Write the task", "اكتب المهمة"), net_cmd(&["talk", ""])).go()],
        ));
    }
    let count = n.items.iter().filter(|i| i.at <= t).count();
    if real > 0 {
        o.count =
            say!(l, "{count} things on record · grey is not proven yet", "{count} شيء مسجل · الرمادي لسه ما تحقق");
        // what he took away himself is not lost, and it is said that it is not there
        let shown = n.items.iter().filter(|i| seen(st, i, t)).count();
        if shown < count {
            o.count = say!(l, "You see {shown} of {count} things on record", "تشوف {shown} من {count} شيء مسجل");
        }
    }
    let dark = c.dark;
    let mv = picked(st).1.map(|m| &n.moves[m]);
    let mut wide = vec![96.0];
    o.plates.push(Plate { id: "@app".into(), name: c.t("Batriq", "بطريق").into(), ..Default::default() });
    // Batriq itself: it hands over what is looked at, and rests when there is nothing
    let mut moods = vec![if mv.is_some() {
        "give"
    } else if !c.k.home.b("online") {
        "wait"
    } else {
        "idle"
    }];
    for m in &team {
        let w = m.who.unwrap_or(Who::App);
        let (what, mood, _) = doing(c, st, m, live, x);
        let mood = match mv {
            Some(v) if v.from == Some(w) => "give",
            Some(v) if v.to == w => "take",
            _ => mood,
        };
        moods.push(mood);
        let what = brief(&what, 34);
        wide.push((what.chars().count() as f32 * 6.4 + 22.0).max(100.0));
        o.plates.push(Plate {
            id: format!("@{}", w.id()).into(),
            name: c.name(w.id()).into(),
            doing: what.into(),
            picked: st.on.strip_prefix('@') == Some(w.id()),
            off: live && c.k.seat(w.id(), x).off,
        });
    }
    let names = [
        ("file", c.t("Files", "ملفات"), "file", Ink::Ink),
        ("skill", c.t("Skills", "مهارات"), "book", Ink::Skill),
        ("check", c.t("Reviews", "مراجعات"), "find", Ink::Ink),
        ("need", c.t("Requirements", "مطالب"), "pin", Ink::Ink),
        ("ask", c.t("Decisions", "قرارات"), "you", Ink::Gold),
        ("memory", c.t("Memory", "ذاكرة"), "heart", Ink::Gold),
        ("word", c.t("Messages", "رسائل"), "talk", Ink::Ink),
        ("turn", c.t("Tries", "محاولات"), "clock", Ink::Ink),
    ];
    for (id, name, icon, ink) in names {
        let k = n.items.iter().filter(|i| i.at <= t && sort_id(i.sort) == id).count();
        if k > 0 {
            o.kinds.push(Sorted {
                id: id.into(),
                name: name.into(),
                icon: icon.into(),
                ink: color(ink, dark),
                count: k.to_string().into(),
                on: !st.left.off.iter().any(|x| x == id),
            });
        }
    }
    let q = crate::typing::plainly(&st.query);
    let says = |s: &str| crate::typing::plainly(s).contains(&q);
    let has = |i: &Item| says(&i.name) || says(&i.note) || i.id == st.query.trim();
    if !q.is_empty() && !st.left.list {
        let mut hits: Vec<(bool, &Item)> =
            n.items.iter().filter(|i| i.at <= t && has(i)).map(|i| (!says(last(&i.name)), i)).collect();
        hits.sort_by_key(|h| (h.0, !h.1.sort.named()));
        for m in team.iter().filter_map(|m| m.who).filter(|w| says(c.name(w.id())) || says(w.id())) {
            o.found.push(Found {
                id: format!("@{}", m.id()).into(),
                name: c.name(m.id()).into(),
                note: c.t("Member", "عضو").into(),
            });
        }
        o.found.extend(hits.into_iter().take(7).map(|(_, i)| Found {
            id: i.id.as_str().into(),
            name: title(c, n, i).into(),
            note: format!("{} · {} · {}", kind_name(l, i.sort), nm(c, i.home), stand(l, i, t).0).into(),
        }));
    }
    if st.left.list {
        let mut l2: Vec<(usize, &Item)> = n
            .items
            .iter()
            .enumerate()
            .filter(|x| seen(st, x.1, t) && lit(st.left.mode, x.1.sort) && (q.is_empty() || has(x.1)))
            .collect();
        l2.sort_by_key(|(i, x)| (std::cmp::Reverse(feed.nodes[*i].rank), !x.sort.named(), std::cmp::Reverse(x.at)));
        o.rows = l2
            .into_iter()
            .take(2000)
            .map(|(_, i)| {
                let (state, tone, _) = stand(l, i, t);
                Told {
                    id: i.id.as_str().into(),
                    name: title(c, n, i).into(),
                    kind: kind_name(l, i.sort).into(),
                    who: nm(c, i.home).into(),
                    state: state.into(),
                    at: hour(st, i.at).into(),
                    ink: color(i.home.map_or(Ink::Soft, |w| Ink::of(form(w))), dark),
                    tone: tone.into(),
                    picked: i.id == st.on,
                }
            })
            .collect();
    }
    if o.rows.is_empty() && st.left.list && real > 0 {
        o.none = Some((
            c.t("Nothing to list here", "ما فيه شيء بالقائمة"),
            if q.is_empty() {
                c.t("What you hid, or this view, leaves nothing.", "اللي أخفيته أو هذا العرض ما يترك شيء.")
            } else {
                say!(l, "Nothing has “{}” in it.", "ما فيه شيء باسم «{}».", st.query.trim())
            },
            vec![act(c.t("Show everything", "أظهر كل شيء"), net_cmd(&["clear"]))],
        ));
    }
    bar(c, st, &mut o);
    let modes = [
        c.t("Overview", "نظرة عامة"),
        c.t("Live", "مباشر"),
        c.t("Models", "النماذج"),
        c.t("Skills", "المهارات"),
        c.t("Files", "الملفات"),
        c.t("Memory", "الذاكرة"),
        c.t("Performance", "الأداء"),
    ];
    o.about = match picked(st) {
        (_, Some(_)) => c.t("Transfer", "نقل ملف"),
        (Some(i), _) => kind_name(l, n.items[i].sort).into(),
        _ if st.on.starts_with('@') => c.t("Member", "عضو"),
        _ => modes.into_iter().nth(st.left.mode).unwrap_or_default(),
    };
    o.side = {
        let mut s = Sheet::new(kept);
        panel(&mut s, c, st, &team, x);
        s.rows
    };
    o.menu = vec![
        act(
            if st.left.hide_done {
                l.t("Show what is finished", "أظهر المكتمل")
            } else {
                l.t("Hide what is finished", "أخفِ المكتمل")
            },
            net_cmd(&["hide"]),
        )
        .icon("eye"),
    ];
    for w in n.team.iter().filter(|_| n.team.len() > 1) {
        let name = c.name(w.id());
        let on = st.left.who == w.id();
        o.menu.push(
            act(
                if on {
                    c.t("Show all the members", "أظهر كل الأعضاء")
                } else {
                    say!(l, "Only {name}", "{name} فقط")
                },
                net_cmd(&["who", w.id()]),
            )
            .icon("people"),
        );
    }
    if let Some(i) = n.events.iter().position(|e| matches!(e.what, Beat::Over(..))) {
        o.menu.push(
            act(l.t("To the first handover", "أول تسليم لعضو ثاني"), net_cmd(&["knot", &i.to_string()])).icon("people"),
        );
    }
    let tried = |i: &&Item| {
        i.sort == Sort::Test
            && matches!(i.kind, Some(Kind::Test | Kind::Try | Kind::Walk))
            && i.state(n.to) == State::Bad
    };
    if let Some(i) = n.items.iter().filter(tried).min_by_key(|i| i.at) {
        o.menu.push(
            act(l.t("To the first test that failed", "أول اختبار ما نجح"), net_cmd(&["moment", &i.id])).icon("bad"),
        );
    }
    if st.left.shut {
        o.menu.push(act(l.t("Show the panel", "أظهر اللوحة"), net_cmd(&["panel"])).icon("list"));
    }
    o.menu.push(act(l.t("The map of one task", "خريطة مهمة وحدة"), cmd(&["map", ""])).icon("out"));
    if !n.moves.is_empty() {
        o.menu.push(act(l.t("Clear the record of transfers", "امسح سجل الحركة"), sure_risk(
            l.t("Clear the record of transfers?", "تمسح سجل الحركة؟"),
            l.t("The map forgets which files went to whom until now, and this cannot be undone. The project, its files, the talk and the decisions stay as they are.", "الخريطة تنسى أي ملفات انتقلت ولمين إلى الآن، وما فيه تراجع. المشروع وملفاته والمحادثة والقرارات تبقى كما هي."),
            l.t("Clear it", "امسحه"),
            &net_cmd(&["forget"]),
        )).icon("wipe"));
    }
    o.menu.push(
        act(
            l.t("Turn the network off", "أطفئ الشبكة"),
            sure(
                l.t("Turn the network off?", "تطفي الشبكة؟"),
                l.t(
                    "Its tab goes away. The council works as it did, and you can turn it on again in Settings.",
                    "يختفي تبويبها. المجلس يشتغل كما هو، وتقدر ترجعها من الإعدادات.",
                ),
                l.t("Turn it off", "أطفئها"),
                &net_cmd(&["off"]),
            ),
        )
        .icon("x"),
    );
    o.fed = Fed { net: n.clone(), at: t, feed, details, wide, moods };
    o
}
/// The bar of time: when each of them was at work, and what mattered on the way.
fn bar(c: &Ctx, st: &Stage, o: &mut Show) {
    let (n, t) = (&st.net, st.time());
    o.place = if st.at.is_none() { 1.0 } else { n.place(t) };
    o.clock = format!("{} / {}", clock((f64::from(o.place) * n.long() as f64) as i64), clock(n.long()));
    o.stall = stall(n).is_some();
    o.caption = n
        .events
        .iter()
        .rev()
        .find(|e| e.at <= t && (st.at.is_some() || weighs(e)))
        .map_or(String::new(), |e| format!("{} · {}", batriq_core::words::when(c.l, e.at), told(c, n, e)));
    if st.at.is_some() {
        o.fresh = n.events.iter().filter(|e| e.at > t).count() as i32;
    }
    for (row, w) in n.team.iter().enumerate() {
        // work that follows close on other work is one line
        let mut l: Vec<(f32, f32)> = vec![];
        for (_, a, ms, ..) in n.turns.iter().filter(|x| x.0 == *w) {
            let (a, b) = (n.place(*a), n.place(a + ms));
            match l.last_mut() {
                Some(q) if a - q.1 < 0.003 => q.1 = q.1.max(b),
                _ => l.push((a, b)),
            }
        }
        let ink = color(Ink::of(form(*w)), c.dark);
        o.strips.extend(l.into_iter().map(|(from, to)| Strip { from, to, row: row as i32, ink }));
    }
    // not more of them than can be told apart
    let mut taken: Vec<f32> = vec![];
    let room = |e: &Event| -> f32 {
        match e.what {
            Beat::SentBack | Beat::Lost => 0.03,
            Beat::Move => 0.045,
            _ => 0.016,
        }
    };
    let mut l: Vec<_> = n.events.iter().enumerate().filter(|e| weighs(e.1)).map(|e| (e, room(e.1))).collect();
    // what weighs most is placed first; what went from one to another is told where nothing weightier is
    l.sort_by(|a, b| a.1.total_cmp(&b.1));
    l.retain(|((_, e), room)| {
        let at = n.place(e.at);
        let free = !taken.iter().any(|q| (q - at).abs() < *room);
        if free {
            taken.push(at);
        }
        free
    });
    l.sort_by_key(|((i, _), _)| *i);
    for ((i, e), _) in l {
        let at = n.place(e.at);
        let (ink, shape) = match e.what {
            Beat::SentBack | Beat::Stuck | Beat::Lost => (Ink::Bad, "M12 3l10 18H2z"),
            Beat::Asked | Beat::Held => (Ink::Gold, "M12 3l9 9-9 9-9-9z"),
            Beat::Move | Beat::Over(..) => (Ink::of(e.who.map_or(Form::Hub, form)), "M3 8h10V3l9 9-9 9v-5H3z"),
            _ => (Ink::Ink, "M12 5a7 7 0 1 0 0 14 7 7 0 0 0 0-14z"),
        };
        let name = format!("{} · {}", batriq_core::words::when(c.l, e.at), told(c, n, e));
        o.knots.push(Knot {
            at,
            name: name.into(),
            ink: color(ink, c.dark),
            shape: shape.into(),
            id: i.to_string().into(),
        });
    }
}

// ---- the panel ----
fn fact(s: &mut Sheet, k: &str, v: impl Into<String>) {
    let r = s.add("fact");
    r.title = k.into();
    r.side = v.into();
}
/// A member in a list: a press opens it.
fn mate(s: &mut Sheet, c: &Ctx, w: Who, note: String, mood: &'static str) {
    let r = s.add("part").title(c.name(w.id())).note(note).who(w.id(), mood);
    let (red, green, blue) = Ink::of(form(w)).rgb(c.dark);
    (r.key, r.ink) = (net_cmd(&["open", &format!("@{}", w.id())]), [red, green, blue]);
}
fn go_to(s: &mut Sheet, c: &Ctx, st: &Stage, i: usize) {
    let (n, x) = (&st.net, &st.net.items[i]);
    let (word, tone, _) = stand(c.l, x, st.time());
    let r = s.add("part").title(title(c, n, x)).note(format!("{} · {word}", nm(c, x.home)));
    (r.key, r.icon, r.tone) = (net_cmd(&["near", &x.id]), icon(x), tone);
}
fn link(s: &mut Sheet, icon: &'static str, tone: &'static str, title: String, note: String, id: &str) {
    if id.is_empty() {
        s.row(icon, title, note).tone = tone;
        return;
    }
    let r = s.add("part").title(title).note(note);
    (r.key, r.icon, r.tone) = (net_cmd(&["near", id]), icon, tone);
}
fn sign_of(b: Beat) -> (&'static str, &'static str) {
    match b {
        Beat::Lost | Beat::SentBack | Beat::Stuck => ("bad", "bad"),
        Beat::Done => ("ok", "good"),
        Beat::Move | Beat::Over(..) => ("out", ""),
        Beat::Asked => ("you", "you"),
        Beat::Said => ("talk", ""),
        _ => ("dot", ""),
    }
}
/// All that is on record of one thing, from its first moment to its last. Each line goes to its moment; what is left out in the middle is counted.
fn life(s: &mut Sheet, c: &Ctx, st: &Stage, i: usize) {
    let (l, n, t) = (c.l, &st.net, st.time());
    let of = |j: usize| j == i || n.items[j].ties.iter().any(|q| q.0 == i && q.1 != Tie::Then);
    let used: HashSet<usize> = match n.items[i].sort {
        Sort::Skill => n.items[i].ties.iter().filter(|q| q.1 == Tie::Used).map(|q| q.0).collect(),
        _ => HashSet::new(),
    };
    let all: Vec<(usize, &Event)> = (n.events.iter().enumerate())
        .filter(|(_, e)| e.at <= t && e.item.is_some_and(|j| of(j) || used.contains(&j)))
        .collect();
    if all.is_empty() {
        return;
    }
    s.head(l.t("Its life", "سجل حياته"));
    let (first, final_ones) = (3, 6);
    let out = all.len().saturating_sub(first + final_ones);
    for (k, (at, e)) in all.iter().enumerate() {
        if out > 0 && k == first {
            s.dim(&say!(l, "{out} more between these", "{out} غيرها بينهم"));
        }
        if out > 0 && (first..first + out).contains(&k) {
            continue;
        }
        let (icon, tone) = sign_of(e.what);
        let r = s.add("part").title(told(c, n, e)).note(batriq_core::words::when(l, e.at));
        (r.key, r.icon, r.tone) = (net_cmd(&["knot", &at.to_string()]), icon, tone);
    }
}
fn panel(s: &mut Sheet, c: &Ctx, st: &Stage, team: &[Member], x: &batriq_core::scene::Scene) {
    let n = &st.net;
    if let Some(m) = n.moves.iter().find(|m| m.id == st.on) {
        return transfer(s, c, st, m);
    }
    if let Some(m) = st.on.strip_prefix('@') {
        if let Some(m) = team.iter().find(|x| x.who.map(Who::id) == Some(m)) {
            return member(s, c, st, m, x);
        }
        return overview(s, c, st, team, x);
    }
    if let Some(i) = n.find(&st.on) {
        return match n.items[i].sort {
            Sort::Skill => skill(s, c, st, i),
            _ => thing(s, c, st, i),
        };
    }
    match st.left.mode {
        LIVE => now(s, c, st, team, x),
        MODELS => models(s, c, st, team, x),
        SKILLS => skills(s, c, st),
        FILES => files(s, c, st),
        MEMORY => memory(s, c, st),
        SPEED => speed(s, c, st, team),
        _ => overview(s, c, st, team, x),
    }
}
fn transfer(s: &mut Sheet, c: &Ctx, st: &Stage, m: &Move) {
    let (l, n) = (c.l, &st.net);
    let (from, to) = (nm(c, m.from), nm(c, Some(m.to)));
    s.lead(
        last(&m.file),
        if m.from.is_some() {
            say!(l, "From {from} to {to}, through Batriq", "من {from} إلى {to}، عن طريق بطريق")
        } else {
            say!(l, "From the project to {to}", "من المشروع إلى {to}")
        },
    );
    match m.back {
        None => s.row("clock", l.t("Sent, and not answered yet", "انرسل، ولسه ما رد"), ""),
        Some((_, true)) => s.row("ok", l.t("Sent, and an answer came", "انرسل، ووصل رد"), ""),
        Some((_, false)) => s.row("bad", l.t("Sent, and the answer was of no use", "انرسل، والرد ما نفع"), ""),
    };
    let goal = m.goal.as_ref().and_then(|g| n.items.iter().find(|i| i.goal.as_ref() == Some(g) && i.task == m.task));
    let why = c.k.doing(&json!({ "kind": m.kind.map_or("", Kind::id) }));
    fact(s, l.t("What for", "ليش"), goal.map_or(why.clone(), |g| format!("{why}: {}", last(&g.name))));
    fact(
        s,
        l.t("What was sent", "وش انرسل"),
        if m.whole {
            l.t("The whole file", "الملف كامل")
        } else {
            l.t("A part of the file", "جزء من الملف")
        },
    );
    fact(s, l.t("Size", "الحجم"), if m.size == 0 { c.t("Not known", "غير معروف") } else { letters(l, m.size) });
    fact(
        s,
        l.t("Version", "الإصدار"),
        if m.v.is_empty() { c.t("Not known", "غير معروف") } else { format!("\u{2066}{}\u{2069}", m.v) },
    );
    fact(s, l.t("When", "متى"), batriq_core::words::dated(l, m.at));
    // the same file to the same member: each time is a journey of its own
    let t = st.time();
    let all: Vec<&Move> = n.moves.iter().filter(|x| x.item == m.item && x.to == m.to && x.at <= t.max(m.at)).collect();
    let nth = all.iter().position(|x| x.id == m.id).map_or(1, |i| i + 1);
    fact(s, l.t("Which time", "رقم المحاولة"), {
        let of = all.len();
        say!(l, "{nth} of {of}", "{nth} من {of}")
    });
    let mut a = vec![act(l.t("Open the file", "افتح الملف"), net_cmd(&["file", &m.file, "1"])).go()];
    if let Some(i) = n.events.iter().position(|e| e.moved.is_some_and(|q| n.moves[q].id == m.id)) {
        a.push(act(l.t("To that moment", "روح للحظتها"), net_cmd(&["knot", &i.to_string()])));
    }
    a.push(act(
        if st.lone {
            l.t("Show the others", "أظهر البقية")
        } else {
            l.t("Show only its path", "اعزل مساره")
        },
        net_cmd(&["lone", &m.id]),
    ));
    a.push(act(l.t("Copy the event’s number", "انسخ رقم الحدث"), cmd(&["copy", &m.id])));
    s.acts(a);
    if all.len() > 1 {
        s.head(l.t("The other times", "المرات الثانية"));
        all.iter().rev().filter(|x| x.id != m.id).take(FEW).for_each(|x| sent(s, c, x));
    }
    s.head(l.t("The file on the map", "الملف على الخريطة"));
    go_to(s, c, st, m.item);
    s.dim(l.t(
        "It was written into the request. That does not prove that all of it was read.",
        "انكتب ضمن الطلب. وهذا ما يثبت إنه انقرأ كله.",
    ));
}
fn may(s: &mut Sheet, c: &Ctx, w: Who) {
    let l = c.l;
    s.head(l.t("What it may do here", "وش يقدر يسوي هنا"));
    let words = [
        (Op::Write, l.t("Write in the project’s files", "يكتب في ملفات المشروع")),
        (Op::Commands, l.t("Run commands and tests", "يشغّل أوامر واختبارات")),
        (Op::Web, l.t("Search the internet", "يبحث في الإنترنت")),
        (Op::Programs, l.t("Run small shut-in programs", "يشغّل برامج صغيرة معزولة")),
        (Op::Pages, l.t("Open the page to try it", "يفتح الصفحة ويجربها")),
        (Op::Tools, l.t("Use the added tools", "يستخدم الأدوات المضافة")),
    ];
    // read from the engine, which decides again at the moment of each act
    let rules: Vec<Rule> = c.e.see(|r| {
        let Some(x) = r.get(&c.ui.room) else { return vec![] };
        words.iter().map(|o| r.rule_of(x, w, o.0)).collect()
    });
    s.row("ok", l.t("Read what it is sent", "يقرأ اللي ينرسل له"), "");
    for ((_, name), rule) in words.iter().zip(rules) {
        match rule {
            Rule::Allow => s.row("ok", *name, l.t("Allowed", "مسموح")),
            Rule::Ask => s.row("you", *name, l.t("Asks you each time", "يسألك كل مرة")),
            Rule::Never => s.row("no", *name, l.t("Not allowed", "ما هو مسموح")),
        };
    }
    s.row(
        "no",
        l.t("Publish, or pay", "ينشر أو يدفع"),
        l.t("Batriq has no way for a member to do it", "بطريق ما يعطي أي عضو طريقة لهذا"),
    );
    s.acts([go(l.t("Change the permissions", "غيّر الصلاحيات"), "rights")]);
}
fn member(s: &mut Sheet, c: &Ctx, st: &Stage, m: &Member, x: &batriq_core::scene::Scene) {
    let (l, n, t) = (c.l, &st.net, st.time());
    let w = m.who.unwrap_or(Who::App);
    let (what, mood, tone) = doing(c, st, m, st.at.is_none(), x);
    let name = c.name(w.id());
    s.lead(name, "");
    let r = s.row("dot", what, "").who(w.id(), mood);
    r.tone = tone;
    if let Some((_, _, since)) = m.now {
        fact(s, l.t("At it for", "من"), span(l, (until(c, st) - since) as f64));
    }
    fact(s, l.t("Model", "الموديل"), model(c, w));
    let v = c.k.status.at(w.id());
    let program = [c.member(w.id()).s("program"), v.s("version")]
        .iter()
        .filter(|x| !x.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    fact(
        s,
        l.t("Its program", "برنامجه"),
        if program.is_empty() { c.t("Its website", "موقعه") } else { format!("\u{2066}{program}\u{2069}") },
    );
    fact(
        s,
        l.t("Usage left", "الباقي من حصته"),
        c.k.left_of(w.id()).map_or(c.t("Not known", "غير معروف"), |p| format!("{p:.0}%")),
    );
    fact(
        s,
        l.t("Requests", "الطلبات"),
        if m.lost > 0 {
            let (a, b) = (m.turns, m.lost);
            say!(l, "{a}, {b} of no use", "{a}، منها {b} ما نفعت")
        } else {
            m.turns.to_string()
        },
    );
    let live = st.at.is_none();
    let mut a = vec![act(l.t("Tell it something", "وجّهه"), cmd(&["net-to", w.id()])).go()];
    let turn = c.k.working().into_iter().find(|q| q.s("member") == w.id() && q.s("status") == "running");
    if let Some(q) = turn.filter(|_| live) {
        a.push(act(l.t("Stop its turn", "أوقف دوره"), cmd(&["turn", q.s("id"), "stop"])).icon("stop"));
    }
    s.acts(a);
    if !m.waits.is_empty() {
        s.head(l.t("It waits for", "ينتظر"));
        m.waits.iter().take(FEW).for_each(|i| go_to(s, c, st, *i));
    }
    let own: Vec<usize> = (0..n.items.len())
        .filter(|i| n.items[*i].home == Some(w) && n.items[*i].sort.named() && n.items[*i].at <= t)
        .collect();
    if !own.is_empty() {
        s.head(l.t("What it has", "وش عنده"));
        own.iter().rev().take(FEW).for_each(|i| go_to(s, c, st, *i));
    }
    let got: Vec<&Move> = n.moves.iter().filter(|x| x.to == w && x.at <= t).collect();
    if !got.is_empty() {
        s.head(l.t("What was sent to it", "وش انرسل له"));
        got.iter().rev().take(FEW).for_each(|m| sent(s, c, m));
    }
    may(s, c, w);
}
fn sent(s: &mut Sheet, c: &Ctx, m: &Move) {
    let l = c.l;
    let (from, to, when) = (nm(c, m.from), nm(c, Some(m.to)), batriq_core::words::when(l, m.at));
    let note = say!(l, "{from} to {to} · {when}", "من {from} إلى {to} · {when}");
    link(s, "out", "", last(&m.file).into(), note, &m.id);
}
/// The model he chose, or that his program chooses by itself.
fn model(c: &Ctx, w: Who) -> String {
    let id = c.e.see(|r| r.get(&c.ui.room).and_then(|x| x.models.get(&w).cloned()));
    let id = id.unwrap_or_else(|| c.k.home.at("choice").s(w.id()).into());
    if id.is_empty() || id == "auto" {
        return c.t("Its program chooses", "برنامجه يختار");
    }
    super::home::models(c, w.id()).iter().find(|x| x.s("id") == id).map_or(id, |x| x.s("name").into())
}
fn skill(s: &mut Sheet, c: &Ctx, st: &Stage, i: usize) {
    let (l, n, t) = (c.l, &st.net, st.time());
    let x = &n.items[i];
    let (word, tone, sign) = stand(l, x, t);
    s.lead(c.said(&x.name), "");
    s.row(if sign.is_empty() { "dot" } else { sign }, word, "").tone = tone;
    let kit = c.room().at("kit");
    let one = kit.l("list").iter().chain(kit.l("out")).find(|k| k.s("id") == x.key).cloned().unwrap_or_default();
    let (v, about) = c.e.see(|r| {
        let b = r.skills.skills.iter().find(|k| k.id == x.key);
        b.map_or((0, String::new()), |k| (k.versions.len(), k.now().map_or(String::new(), |v| v.when.clone())))
    });
    if !about.is_empty() {
        s.say(&brief(&c.said(&about), 260));
    }
    fact(s, l.t("Used by", "مين يستخدمها"), nm(c, x.home));
    if !one.s("by").is_empty() {
        fact(s, l.t("Chosen by", "مين اختارها"), c.name(one.s("by")));
    }
    fact(
        s,
        l.t("From", "من وين"),
        if one.s("from") == "ready" {
            l.t("The ready-made library", "المكتبة الجاهزة")
        } else {
            l.t("Your approved skills", "مهاراتك المعتمدة")
        },
    );
    fact(s, l.t("Version", "الإصدار"), if v == 0 { c.t("As it came", "كما جاءت") } else { v.to_string() });
    fact(s, l.t("Permissions", "الأذونات"), l.t("Gives none by itself", "ما تعطي أي إذن"));
    let why = [x.note.as_str(), one.s("why")].into_iter().find(|w| !w.is_empty()).unwrap_or("");
    if !why.is_empty() {
        s.head(l.t("Why this one", "ليش اختاروها"));
        s.say(why);
    }
    let used: Vec<usize> = x.ties.iter().filter(|t| t.1 == Tie::Used).map(|t| t.0).collect();
    s.head(l.t("What was made with it", "وش طلع منها"));
    if used.is_empty() {
        s.dim(l.t("Nothing yet.", "لسه ما طلع شيء."));
    }
    used.iter().take(FEW).for_each(|i| go_to(s, c, st, *i));
    life(s, c, st, i);
    let mut a = vec![];
    if v > 0 {
        a.push(go(l.t("Open the skill", "افتح المهارة"), &format!("skills/edit/{}", x.key)));
    }
    if st.at.is_none() && super::steer::task(c.room()).is_some() {
        a.push(act(l.t("Ask for another", "اطلب غيرها"), cmd(&["net-skill", &x.name])).go());
    }
    s.acts(a);
    s.dim(l.t(
        "It was written into the request with the work. That the work was accepted does not prove that it was the skill that did it.",
        "انكتبت ضمن الطلب مع العمل. وقبول النتيجة ما يثبت إنها بسبب المهارة.",
    ));
}
fn thing(s: &mut Sheet, c: &Ctx, st: &Stage, i: usize) {
    let (l, n, t) = (c.l, &st.net, st.time());
    let x = &n.items[i];
    let (word, tone, sign) = stand(l, x, t);
    let live = st.at.is_none();
    s.lead(if x.sort == Sort::File { last(&x.name).into() } else { title(c, n, x) }, "");
    let since = if matches!(x.state(t), State::Now | State::Check | State::Stuck | State::Wait) {
        span(l, (until(c, st) - x.since(t)) as f64)
    } else {
        String::new()
    };
    let r = s.row(if sign.is_empty() { "dot" } else { sign }, word, "");
    (r.tone, r.side) = (tone, since);
    let task = c.room().l("tasks").iter().find(|q| q.s("id") == x.task);
    let goal = task.zip(x.goal.as_deref()).and_then(|(q, g)| q.l("goals").iter().find(|y| y.s("id") == g));
    if !x.note.is_empty() && x.note != x.name && x.sort != Sort::Word {
        s.say(&c.said(&x.note));
    }
    if x.sort == Sort::Word {
        let text = c.room().l("messages").iter().find(|m| m.s("id") == x.key).map_or("", |m| m.s("text"));
        s.say(&brief(text, 600));
    }
    if x.sort == Sort::File {
        fact(s, l.t("Path", "المسار"), format!("\u{2066}{}\u{2069}", x.name));
    }
    fact(s, if x.goal.is_some() { l.t("Whose", "عند مين") } else { l.t("By", "من") }, nm(c, x.home));
    fact(s, l.t("When", "متى"), batriq_core::words::dated(l, x.at));
    if let Some(g) = goal.filter(|_| live) {
        let by = g.s("checkedBy");
        if !by.is_empty() {
            fact(s, l.t("Reviewed by", "راجعه"), c.name(by));
        }
        let tries = g.n("tries") as i64;
        if tries > 0 {
            fact(s, l.t("Times it was sent back", "مرات رجوعه للتصليح"), tries.to_string());
        }
        for p in g.l("problems").iter().filter_map(Value::as_str).take(4) {
            s.row("bad", c.said(p), l.t("Found in the review", "ظهر في المراجعة"));
        }
    }
    // what may be done with it, by the same ways the council has
    let stuck = x.state(t) == State::Stuck;
    let then: Vec<usize> =
        (0..n.items.len()).filter(|j| n.items[*j].needs().any(|q| q == i) && n.items[*j].at <= t).collect();
    let held = then.iter().filter(|j| n.items[**j].state(t) != State::Done).count();
    if stuck {
        fact(
            s,
            l.t("Held up behind it", "متوقف وراه"),
            if held == 0 { c.t("Nothing", "ما فيه شيء") } else { held.to_string() },
        );
    }
    let mut a: Vec<Act> = can(c, &x.id)
        .into_iter()
        .filter(|a| {
            stuck && a.id.starts_with("give\u{1f}")
                || a.id.starts_with("net\u{1f}file")
                || a.id.starts_with("net\u{1f}talk")
                || a.id.starts_with("task")
                || a.id.starts_with("turn")
                || a.id.starts_with("retry")
        })
        .collect();
    // what gets it going again comes before what only shows it
    if stuck {
        a.sort_by_key(|a| {
            if a.id.starts_with("retry") {
                0
            } else if a.id.starts_with("give") {
                1
            } else {
                2
            }
        });
    }
    if let Some(a) = a.first_mut() {
        a.tone = "go";
    }
    s.acts(a);
    let needs: Vec<usize> = x.needs().collect();
    if !needs.is_empty() {
        s.head(l.t("Depends on", "يعتمد على"));
        needs.iter().take(FEW).for_each(|i| go_to(s, c, st, *i));
    }
    if !then.is_empty() {
        s.head(l.t("Depends on it", "يعتمد عليه"));
        then.iter().take(FEW).for_each(|i| go_to(s, c, st, *i));
    }
    let went: Vec<&Move> = n.moves.iter().filter(|m| m.item == i && m.at <= t).collect();
    if x.sort == Sort::File {
        s.head(l.t("Where it went", "وين انرسل"));
        if went.is_empty() {
            s.dim(if n.gap {
                l.t(
                    "Not on record: a part of the work was done before this was kept.",
                    "غير مسجل: جزء من الشغل صار قبل ما نسجل هذا.",
                )
            } else {
                l.t("It went to nobody else.", "ما انرسل لأحد ثاني.")
            });
        }
        went.iter().rev().take(FEW).for_each(|m| sent(s, c, m));
        // the nearest fault on its path, when there is one that is known
        let near = n
            .path(i)
            .into_iter()
            .filter(|j| *j != i && matches!(n.items[*j].state(t), State::Bad | State::Stuck))
            .min();
        if let Some(j) = near {
            s.head(l.t("The nearest fault on its path", "أقرب خطأ في مساره"));
            go_to(s, c, st, j);
        }
    }
    if matches!(x.sort, Sort::File | Sort::Piece) {
        life(s, c, st, i);
    }
    let tied: Vec<(usize, Tie)> = (0..n.items.len())
        .filter(|j| n.items[*j].at <= t)
        .filter_map(|j| {
            n.items[j]
                .ties
                .iter()
                .find(|q| q.0 == i && matches!(q.1, Tie::Made | Tie::Checked | Tie::Used | Tie::Meets))
                .map(|q| (j, q.1))
        })
        .collect();
    let own = x.ties.iter().filter(|t| matches!(t.1, Tie::Made | Tie::Checked | Tie::Meets)).map(|t| t.0);
    let mut l2: Vec<usize> = own.chain(tied.iter().map(|x| x.0)).collect();
    l2.dedup();
    if !l2.is_empty() {
        s.head(l.t("Tied to it", "مرتبط به"));
        l2.iter().rev().take(FEW).for_each(|i| go_to(s, c, st, *i));
    }
}
/// What may be done with a thing: only what fits it, and only by the ways the council itself has. The engine asks again whether it is allowed.
pub fn can(c: &Ctx, id: &str) -> Vec<Act> {
    let (l, st) = (c.l, &c.net);
    let n = &st.net;
    let mut a = vec![];
    if id.is_empty() || id == "@app" {
        a.push(act(l.t("Show all", "اعرض الكل"), net_cmd(&["fit"])).icon("eye"));
        a.push(
            act(
                if st.left.hide_done {
                    l.t("Show what is finished", "أظهر المكتمل")
                } else {
                    l.t("Hide what is finished", "أخفِ المكتمل")
                },
                net_cmd(&["hide"]),
            )
            .icon("ok"),
        );
        return a;
    }
    a.push(act(l.t("Details", "التفاصيل"), net_cmd(&["open", id])).icon("list"));
    let live = st.at.is_none();
    let working = c.k.working();
    let stop = |q: &Value| act(l.t("Stop its turn", "أوقف دوره"), cmd(&["turn", q.s("id"), "stop"])).icon("stop");
    if let Some(m) = id.strip_prefix('@') {
        a.push(act(l.t("Tell it something", "وجّهه"), cmd(&["net-to", m])).icon("talk"));
        if let Some(q) = working.iter().find(|q| q.s("member") == m && q.s("status") == "running").filter(|_| live) {
            a.push(stop(q));
        }
        a.push(go(l.t("Its permissions", "صلاحياته"), "rights").icon("gear"));
    }
    if let Some(x) = n.find(id).map(|i| &n.items[i]) {
        if x.sort == Sort::File {
            a.push(act(l.t("Open in the editor", "افتحه في المحرر"), net_cmd(&["file", &x.name, "1"])).icon("pen"));
            a.push(act(l.t("Copy its path", "انسخ مساره"), cmd(&["copy", &x.name])).icon("paste"));
        }
        if x.sort == Sort::Word {
            a.push(act(l.t("Show in the talk", "شوفها في الشات"), net_cmd(&["talk", &x.key])).icon("talk"));
        }
        let task = c.room().l("tasks").iter().find(|t| t.s("id") == x.task);
        let over = task.is_none_or(|t| ["done", "cancelled"].contains(&t.s("status")));
        if let (Some(g), true, false) = (&x.goal, live && matches!(x.sort, Sort::File | Sort::Piece), over) {
            let goal = task.and_then(|t| t.l("goals").iter().find(|y| y.s("id") == g)).cloned().unwrap_or_default();
            let done = goal.s("status") == "done";
            match working.iter().find(|q| q.s("goal") == g && q.s("status") == "running") {
                Some(q) => a.push(stop(q)),
                None if !done => {
                    if goal.s("status") == "needs_you" {
                        a.push(act(l.t("Try it again", "جرّبوها مرة ثانية"), cmd(&["retry", &x.task, g])).icon("back"));
                    }
                    for m in c.team().iter().filter(|m| goal.s("member") != **m) {
                        let name = c.name(m);
                        a.push(
                            act(say!(l, "Give it to {name}", "سلّمها لـ{name}"), cmd(&["give", &x.task, g, m]))
                                .icon("people"),
                        );
                    }
                }
                None => {}
            }
        }
    }
    let on = st.lone && st.on == id;
    a.push(
        act(
            if on {
                l.t("Show the others", "أظهر البقية")
            } else {
                l.t("Show only its path", "اعزل مساره")
            },
            net_cmd(&["lone", id]),
        )
        .icon("eye"),
    );
    a.push(act(l.t("Copy its number", "انسخ رقمه"), cmd(&["copy", id])).icon("paste"));
    a
}

// ---- nothing is picked: the view itself speaks ----
fn needs_you(s: &mut Sheet, c: &Ctx, st: &Stage) -> bool {
    let (n, t) = (&st.net, st.time());
    let l: Vec<usize> =
        (0..n.items.len()).filter(|i| n.items[*i].at <= t && n.items[*i].state(t) == State::Stuck).collect();
    if l.is_empty() {
        return false;
    }
    s.head(c.t("Needs you", "يحتاج نظرك"));
    l.iter().take(FEW).for_each(|i| go_to(s, c, st, *i));
    true
}
fn overview(s: &mut Sheet, c: &Ctx, st: &Stage, team: &[Member], x: &batriq_core::scene::Scene) {
    let (l, n, t) = (c.l, &st.net, st.time());
    let live = st.at.is_none();
    s.lead(
        if live && !x.head.is_empty() {
            x.head.clone()
        } else if live {
            c.t("Overview", "نظرة عامة")
        } else {
            c.t("As it stood then", "كيف كان وقتها")
        },
        "",
    );
    let (done, of) = n.done(t);
    if of > 0 {
        fact(s, l.t("Finished and proven", "المكتمل والمثبت"), say!(l, "{done} of {of}", "{done} من {of}"));
    }
    fact(
        s,
        l.t("Files that went between them", "ملفات انتقلت بينهم"),
        if n.gap && n.moves.is_empty() {
            c.t("Not on record", "غير مسجل")
        } else {
            n.moves.iter().filter(|m| m.at <= t).count().to_string()
        },
    );
    needs_you(s, c, st);
    if let Some(k) = n.neck(t) {
        let q = &n.items[k.item];
        let (many, long) = (k.holds.len(), span(l, (until(c, st) - k.since) as f64));
        s.head(l.t("Holds up the others", "يأخر غيره"));
        link(
            s,
            "clock",
            "you",
            last(&q.name).into(),
            say!(l, "{many} pieces wait for it, for {long}", "{many} مهام تنتظرها من {long}"),
            &q.id,
        );
    }
    s.head(l.t("Who does what", "مين يسوي وش"));
    for m in team {
        let w = m.who.unwrap_or(Who::App);
        let (what, mood, _) = doing(c, st, m, live, x);
        mate(s, c, w, what, mood);
    }
    let first = n.items.iter().find(|i| i.at <= t && i.state(t) == State::Stuck);
    if let Some(i) = first.filter(|_| live) {
        s.acts([act(l.t("Clear what is stuck", "حل التعثر"), net_cmd(&["near", &i.id])).go()]);
    }
    if live && n.live {
        s.dim(l.t("Closing this page does not stop their work.", "إغلاق هذه الصفحة ما يوقف شغلهم."));
    }
}
fn now(s: &mut Sheet, c: &Ctx, st: &Stage, team: &[Member], x: &batriq_core::scene::Scene) {
    let (l, n, t) = (c.l, &st.net, st.time());
    let busy = team.iter().filter(|m| m.now.is_some()).count();
    s.lead(
        match busy {
            _ if !n.live && st.at.is_none() => c.t("Nothing goes on now", "ما فيه شيء ماشي الآن"),
            0 => c.t("None of them is writing", "ما أحد يكتب الآن"),
            1 => c.t("One of them is at work", "واحد يشتغل"),
            k => say!(l, "{k} at work together", "{k} يشتغلون مع بعض"),
        },
        "",
    );
    if let Some(e) = n.events.iter().rev().find(|e| e.at <= t && e.what != Beat::Said) {
        fact(
            s,
            l.t("Last confirmed event", "آخر حدث مؤكد"),
            if st.at.is_none() {
                say!(l, "{} ago", "قبل {}", span(l, (c.k.now - e.at) as f64))
            } else {
                hour(st, e.at)
            },
        );
    }
    for m in team.iter().filter(|m| !m.waits.is_empty()) {
        let (who, long) = (nm(c, m.who), span(l, (until(c, st) - m.since) as f64));
        let q = &n.items[m.waits[0]];
        link(
            s,
            "clock",
            "you",
            say!(l, "{who} waits for {}", "{who} ينتظر {}", last(&q.name)),
            say!(l, "For {long}, and it is with {}", "من {long}، وهي عند {}", nm(c, q.home)),
            &q.id,
        );
    }
    let _ = x;
    s.head(l.t("What happened last", "آخر ما صار"));
    for e in n.events.iter().rev().filter(|e| e.at <= t).take(14) {
        let id = e.moved.map(|m| n.moves[m].id.as_str()).or(e.item.map(|i| n.items[i].id.as_str())).unwrap_or("");
        let (icon, tone) = sign_of(e.what);
        link(s, icon, tone, told(c, n, e), batriq_core::words::when(l, e.at), id);
    }
    s.dim(l.t(
        "The map does not move by itself unless you press “Follow the work”. Pausing the view does not stop their work.",
        "الخريطة ما تتحرك من نفسها إلا إذا ضغطت «تابع الحدث». وإيقاف العرض ما يوقف شغلهم.",
    ));
}
fn models(s: &mut Sheet, c: &Ctx, st: &Stage, team: &[Member], x: &batriq_core::scene::Scene) {
    let l = c.l;
    s.lead(l.t("The members and their models", "الأعضاء ونماذجهم"), "");
    for m in team {
        let w = m.who.unwrap_or(Who::App);
        let (_, mood, _) = doing(c, st, m, st.at.is_none(), x);
        let left = c.k.left_of(w.id());
        s.card("", |s| {
            mate(s, c, w, model(c, w), mood);
            match left {
                Some(p) => {
                    let r = s.add("bar");
                    r.title = c.t("Usage left", "الباقي من حصته");
                    (r.side, r.share, r.who) = (format!("{p:.0}%"), (p / 100.0) as f32, w.id().into());
                }
                None => fact(s, l.t("Usage left", "الباقي من حصته"), l.t("Not known", "غير معروف")),
            }
            fact(s, l.t("Things it has", "الأشياء اللي عنده"), m.items.to_string());
        });
    }
    s.dim(l.t(
        "If a model changes, what was done before keeps its member’s name in the record.",
        "لو تغيّر النموذج، اللي انسوى قبل يبقى باسم صاحبه في السجل.",
    ));
}
fn skills(s: &mut Sheet, c: &Ctx, st: &Stage) {
    let (l, n, t) = (c.l, &st.net, st.time());
    let all: Vec<usize> =
        (0..n.items.len()).filter(|i| n.items[*i].sort == Sort::Skill && n.items[*i].at <= t).collect();
    let k = all.iter().filter(|i| n.items[**i].state(t) != State::Off).count();
    s.lead(
        if k == 0 {
            c.t("No skill is used here", "ما فيه مهارة مستخدمة هنا")
        } else {
            say!(l, "Skills of this project: {k}", "مهارات هذا المشروع: {k}")
        },
        "",
    );
    let parts = [
        (State::Now, l.t("In use now", "مستخدمة الآن")),
        (State::Done, l.t("Used, and the work was accepted", "استُخدمت والنتيجة مقبولة")),
        (State::Wait, l.t("Chosen, not used yet", "مختارة، ولسه ما استُخدمت")),
        (State::Off, l.t("Taken off", "انشالت")),
    ];
    for (state, name) in parts {
        let l: Vec<&usize> = all.iter().filter(|i| n.items[**i].state(t) == state).collect();
        if !l.is_empty() {
            s.head(name);
            l.iter().take(FEW).for_each(|i| go_to(s, c, st, **i));
        }
    }
    s.acts([go(l.t("Open the library", "افتح المكتبة"), "skills/ready")]);
    s.dim(l.t("Only those of this project are shown. The whole library is on its own page, and nothing is added from it without your yes.", "نعرض هنا مهارات هذا المشروع فقط. المكتبة كاملة في صفحتها، وما ينضاف منها شيء إلا بموافقتك."));
}
fn files(s: &mut Sheet, c: &Ctx, st: &Stage) {
    let (l, n, t) = (c.l, &st.net, st.time());
    let mut all: Vec<usize> =
        (0..n.items.len()).filter(|i| n.items[*i].sort == Sort::File && n.items[*i].at <= t).collect();
    let k = all.len();
    s.lead(
        say!(l, "Files: {k}", "الملفات: {k}"),
        l.t(
            "Search by a name to see where a file went and what depends on it.",
            "ابحث باسم الملف وتشوف وين انرسل ووش يعتمد عليه.",
        ),
    );
    all.sort_by_key(|i| std::cmp::Reverse(n.items[*i].since(t)));
    if !all.is_empty() {
        s.head(l.t("Changed last", "آخر ما تغيّر"));
        all.iter().take(12).for_each(|i| go_to(s, c, st, *i));
    }
    let went: Vec<&Move> = n.moves.iter().filter(|m| m.at <= t).collect();
    if !went.is_empty() {
        s.head(l.t("Sent last", "آخر ما انرسل"));
        went.iter().rev().take(FEW).for_each(|m| sent(s, c, m));
    }
}
fn memory(s: &mut Sheet, c: &Ctx, st: &Stage) {
    let (l, n, t) = (c.l, &st.net, st.time());
    s.lead(l.t("Decisions and memory", "القرارات والذاكرة"), "");
    for (sort, name) in
        [(Sort::Ask, l.t("Decisions", "القرارات")), (Sort::Memory, l.t("Kept for this project", "محفوظ لهذا المشروع"))]
    {
        let all: Vec<usize> = (0..n.items.len()).filter(|i| n.items[*i].sort == sort && n.items[*i].at <= t).collect();
        s.head(name);
        if all.is_empty() {
            s.dim(l.t("Nothing.", "ما فيه شيء."));
        }
        all.iter().rev().take(12).for_each(|i| go_to(s, c, st, *i));
    }
    s.acts([go(l.t("Open the memory", "افتح الذاكرة"), "memory")]);
}
fn speed(s: &mut Sheet, c: &Ctx, st: &Stage, team: &[Member]) {
    let (l, n, t) = (c.l, &st.net, st.time());
    let neck = n.neck(t);
    s.lead(
        neck.as_ref().map_or(c.t("Where the time went", "وين راح الوقت"), |k| {
            let (many, f) = (k.holds.len(), last(&n.items[k.item].name));
            say!(l, "{many} pieces wait for {f}", "{many} مهام تنتظر {f}")
        }),
        "",
    );
    if let Some(k) = &neck {
        let q = &n.items[k.item];
        link(
            s,
            "clock",
            "you",
            last(&q.name).into(),
            say!(l, "Waited for {}", "الانتظار {}", span(l, (until(c, st) - k.since) as f64)),
            &q.id,
        );
    }
    // the time in which somebody was at work, and in which more than one was
    let mut l2: Vec<(i64, i32)> =
        n.turns.iter().filter(|x| x.1 <= t).flat_map(|x| [(x.1, 1), ((x.1 + x.2).min(t), -1)]).collect();
    l2.sort_unstable();
    let (mut on, mut was, mut any, mut more) = (0, 0, 0i64, 0i64);
    for (at, d) in l2 {
        any += if on > 0 { at - was } else { 0 };
        more += if on > 1 { at - was } else { 0 };
        (on, was) = (on + d, at);
    }
    fact(s, l.t("Time with somebody at work", "وقت فيه أحد يشتغل"), span(l, any as f64));
    fact(
        s,
        l.t("Two or more at once", "اثنين أو أكثر مع بعض"),
        if any > 0 { format!("{}%", more * 100 / any) } else { "0%".into() },
    );
    let requests = n.turns.iter().filter(|x| x.1 <= t).count();
    let lost = n.turns.iter().filter(|x| x.1 + x.2 <= t && !x.4).count();
    fact(s, l.t("Requests", "الطلبات"), requests.to_string());
    fact(s, l.t("Of no use", "ما نفعت"), lost.to_string());
    let told: usize = n.turns.iter().filter(|x| x.1 <= t).map(|x| x.3).sum();
    fact(s, l.t("Written to them", "انكتب لهم"), letters(l, told));
    fact(s, l.t("Tokens and cost", "التوكنات والتكلفة"), l.t("Not told by their programs", "برامجهم ما تذكرها"));
    let most = team.iter().map(|m| m.worked).max().unwrap_or(1).max(1);
    s.head(l.t("Each one’s time at work", "وقت شغل كل واحد"));
    for m in team {
        let w = m.who.unwrap_or(Who::App);
        let r = s.add("bar");
        r.title = c.name(w.id()).into();
        (r.side, r.share, r.who) = (span(l, m.worked as f64), m.worked as f32 / most as f32, w.id().into());
        let (k, q) = (m.turns, letters(l, m.told));
        s.dim(&say!(l, "{k} requests · {q}", "{k} طلبات · {q}"));
    }
    s.acts([go(l.t("Usage and budgets", "الاستهلاك والميزانية"), "usage")]);
}
pub fn speed_name(st: &Stage) -> String {
    format!("{}×", SPEEDS[st.speed.min(SPEEDS.len() - 1)])
}
