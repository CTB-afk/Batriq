//! The work of a task drawn: who has what, what waits for what, and how it went, step by step.
use super::*;
use batriq_core::map::{END, Map, Moment, Node, PLAN, Stand, What, after, map, moments};
use batriq_core::model::{Goal, GoalState, Kind, Room, Task, Who};
use batriq_core::scene::{Seat, current};
use batriq_core::text::brief;

/// Which moment is shown. Empty: now.
pub const AT: &str = "map-at";
/// The piece he pressed.
pub const ON: &str = "map-on";
pub const EACH: std::time::Duration = std::time::Duration::from_millis(900);
/// Side by side in one row; more of them take another.
const WIDE: usize = 3;

/// A place on the map: across from 0 to 1, and its row.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Spot {
    pub x: f32,
    pub row: i32,
    pub id: String,
    pub name: String,
    pub note: String,
    pub who: String,
    pub mood: &'static str,
    pub tone: &'static str,
    pub on: bool,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Wire {
    pub from: (f32, i32),
    pub to: (f32, i32),
    pub tone: &'static str,
}

/// The task the page is about: the one it was opened for, or the last one.
fn meant<'a>(c: &Ctx, room: &'a Room) -> Option<&'a Task> {
    let id = c.ui.path.get(1).map_or("", String::as_str);
    let now = current(c.room()).map_or("", |t| t.s("id"));
    let of = |id: &str| room.tasks.iter().find(|t| t.id == id && !id.is_empty());
    of(id).or_else(|| of(now)).or(room.tasks.last())
}
/// How many moments its record has.
pub fn count(c: &Ctx) -> usize {
    let id = &c.ui.room;
    c.e.see(|r| r.get(id).and_then(|x| Some(moments(x, meant(c, x)?).len())).unwrap_or(0))
}
fn busy(room: &Room, t: &Task) -> Vec<(Option<String>, Who, Kind)> {
    use batriq_core::model::TurnState::{Browser, Running};
    let l = room.turn.iter().chain(&room.side).chain(&room.waiting);
    let on = l.filter(|q| q.task.as_deref() == Some(&t.id) && matches!(q.status, Running | Browser) && !q.dropped);
    on.filter_map(|q| Some((q.goal.clone(), q.member?, q.kind))).collect()
}
fn stand(l: Lang, s: Stand) -> (&'static str, &'static str, &'static str) {
    match s {
        Stand::Wait => (l.t("Waits", "ينتظر"), "", "idle"),
        Stand::Now => (l.t("Being made", "ينكتب الآن"), "on", "work"),
        Stand::Made => (l.t("Waits for the review", "ينتظر المراجعة"), "on", "proud"),
        Stand::Check => (l.t("Being reviewed", "يُراجع الآن"), "on", "read"),
        Stand::Done => (l.t("Done", "اكتمل"), "good", "happy"),
        Stand::Stuck => (l.t("Needs you", "يحتاجك"), "you", "wait"),
    }
}
fn name_of(c: &Ctx, m: Who) -> String {
    if m.member() { c.name(m.id()).into() } else { c.t("Batriq", "بطريق") }
}
fn title(c: &Ctx, n: &Node) -> String {
    match n.id.as_str() {
        PLAN => c.t("The talk and the plan", "النقاش والخطة"),
        END => c.t("Audit and hand-over", "التدقيق والتسليم"),
        _ => n.title.clone(),
    }
}
/// Its two ends are not made by one member: their states have their own words.
fn state(c: &Ctx, n: &Node) -> (String, &'static str, &'static str) {
    let l = c.l;
    let (word, tone, mood) = stand(l, n.stand);
    let word = match (n.id.as_str(), n.stand) {
        (PLAN, Stand::Now) => l.t("They are at it now", "شغالين عليها الآن"),
        (PLAN, Stand::Stuck) => l.t("Waits for your approval", "تنتظر موافقتك"),
        (PLAN, Stand::Made) => l.t("Not finished", "ما انتهت"),
        (END, Stand::Now | Stand::Check) => l.t("Being checked", "يدققون الآن"),
        (END, Stand::Made) => l.t("Not finished", "ما انتهى"),
        _ => word,
    };
    let at: Vec<String> = n.at.iter().filter(|m| Some(**m) != n.by).map(|m| name_of(c, *m)).collect();
    let word = if at.is_empty() { word.to_string() } else { format!("{word} · {}", at.join(l.t(", ", "، "))) };
    (word, tone, mood)
}
fn draw(s: &mut Sheet, c: &Ctx, m: &Map, on: &str) {
    // every step of the order takes as many rows as its pieces need
    let mut spots = vec![(0.0f32, 0i32); m.nodes.len()];
    let (mut row, last) = (0, m.nodes.iter().map(|n| n.row).max().unwrap_or(0));
    for r in 0..=last {
        let mine: Vec<usize> = (0..m.nodes.len()).filter(|i| m.nodes[*i].row == r).collect();
        for part in mine.chunks(WIDE) {
            for (i, n) in part.iter().enumerate() {
                spots[*n] = ((i as f32 + 0.5) / part.len() as f32, row);
            }
            row += 1;
        }
    }
    let wires = m.wires.iter().map(|(a, b)| Wire {
        from: spots[*a],
        to: spots[*b],
        tone: match (m.nodes[*a].stand, m.nodes[*b].stand) {
            (_, Stand::Now | Stand::Check) => "on",
            (Stand::Done, Stand::Wait) => "next",
            (Stand::Done, _) => "good",
            _ => "",
        },
    });
    let wires = wires.collect();
    let nodes = m.nodes.iter().zip(&spots).map(|(n, (x, row))| {
        let (note, tone, mood) = state(c, n);
        Spot {
            x: *x,
            row: *row,
            id: cmd(&["when", ON, if on == n.id { "" } else { &n.id }]),
            name: title(c, n),
            note,
            who: n.by.filter(|m| m.member()).map_or(String::new(), |m| m.id().into()),
            mood,
            tone,
            on: on == n.id,
        }
    });
    let nodes = nodes.collect();
    let r = s.add("map").title(c.t("The map of the work", "خريطة العمل"));
    (r.spots, r.wires, r.pick) = (nodes, wires, row);
}
/// One line of the record: its sign, its words, and whose it is.
fn told(c: &Ctx, t: &Task, x: &Moment) -> (&'static str, String, String, Option<Who>) {
    let l = c.l;
    let turn = |i: &usize| t.clock.as_ref().and_then(|k| k.get(*i));
    let goal = |g: &Option<String>| t.goals.iter().find(|x| Some(&x.id) == g.as_ref()).map(|g| brief(&g.title, 60));
    match &x.what {
        What::Began => ("play", c.t("The work began", "بدأ العمل"), String::new(), None),
        What::Ended => ("ok", c.t("The task ended", "انتهت المهمة"), String::new(), None),
        What::Held(why) => ("pause", c.t("They stopped", "توقفوا"), c.said(why), None),
        What::Said(text) => ("dot", brief(&c.said(text), 160), String::new(), None),
        What::Took(i) => {
            let Some(q) = turn(i) else { return ("dot", String::new(), String::new(), None) };
            let kind = q.k.map_or("", Kind::id);
            let what = match (goal(&q.g), q.k) {
                (Some(g), Some(Kind::Check)) => say!(l, "began to check “{g}”", "بدأ يراجع «{g}»"),
                (Some(g), _) if q.redo => say!(l, "began to fix “{g}”", "بدأ يصلح «{g}»"),
                (Some(g), _) => say!(l, "began “{g}”", "بدأ «{g}»"),
                _ => c.k.doing(&serde_json::json!({ "kind": kind })),
            };
            let n = q.m.map_or(String::new(), |m| name_of(c, m));
            ("play", format!("{n} {what}"), String::new(), q.m)
        }
        What::Gave(i) => {
            let Some(q) = turn(i) else { return ("dot", String::new(), String::new(), None) };
            let n = q.m.map_or(String::new(), |m| name_of(c, m));
            let took = span(l, q.ms as f64);
            let what = goal(&q.g).map_or(String::new(), |g| l.t(" “{}”", " «{}»").replace("{}", &g));
            if q.ok {
                let head = say!(l, "{n} finished{what}", "خلّص {n}{what}");
                ("ok", head, say!(l, "in {took}", "في {took}"), q.m)
            } else {
                let head = say!(l, "{n}’s answer was of no use{what}", "رد {n} ما نفع{what}");
                ("bad", head, if q.why.is_empty() { took } else { c.said(&q.why) }, q.m)
            }
        }
    }
}
/// How long after the beginning.
fn hour(l: &[Moment], x: &Moment) -> String {
    format!("\u{2066}{}\u{2069}", crate::rows::clock(x.at - l.first().map_or(x.at, |f| f.at)))
}
pub fn page(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let id = &c.ui.room;
    let got = c.e.see(|r| {
        let x = r.get(id)?;
        let t = meant(c, x)?;
        Some((t.clone(), moments(x, t), busy(x, t)))
    });
    let Some((t, all, busy)) = got else {
        s.lead(l.t("The map of the work", "خريطة العمل"), "");
        s.row(
            "ring",
            l.t("There is no task yet", "ما فيه مهمة بعد"),
            l.t("The map is drawn from their first plan.", "تنرسم الخريطة من أول خطة لهم."),
        )
        .act(act(l.t("Back to the project", "ارجع للمشروع"), cmd(&["room", id])));
        return;
    };
    let live = !t.status.over();
    let at = s.kept.text(AT).parse::<usize>().ok().filter(|i| *i < all.len());
    let m = map(&t, at.map(|i| all[i].at), &busy);
    let done = m.nodes.iter().filter(|n| n.row > 0 && n.id != END && n.stand == Stand::Done).count();
    let of = t.goals.len();
    let how = if at.is_some() {
        c.t("How it stood at the moment below", "كيف كانت في اللحظة المكتوبة تحت")
    } else if of == 0 {
        c.t("The pieces show when they agree on a plan", "تظهر المهام لما يتفقون على خطة")
    } else {
        say!(l, "{done} of {of} pieces finished", "اكتملت {done} من {of} مهام")
    };
    s.lead(brief(&t.text, 80), how);
    let on = s.kept.text(ON);
    draw(s, c, &m, &on);
    replay(s, c, &t, &all, at, live);
    if let Some(n) = m.nodes.iter().find(|n| n.id == on) {
        one(s, c, &t, n, at.is_some());
    } else {
        s.dim(
            l.t("Press a piece to see who has it, and what waits for it.", "اضغط على مهمة وتشوف عند مين، ووش ينتظرها."),
        );
    }
    if at.is_none() && live {
        members(s, c, &t);
    }
    words(s, c, &t, &m);
    record(s, c, &t, &all, at);
    let others: Vec<(String, String)> = c.e.see(|r| {
        let l = r.get(id).map(|x| x.tasks.iter().rev().filter(|x| x.id != t.id).take(12));
        l.into_iter().flatten().map(|x| (x.id.clone(), brief(&x.text, 80))).collect()
    });
    if !others.is_empty() {
        s.fold(
            "map-others",
            l.t("Other tasks of this project", "مهام ثانية في المشروع"),
            false,
            |s| {
                for (x, text) in others {
                    s.row("dot", text, "").act(act(l.t("Its map", "خريطتها"), cmd(&["map", &x])));
                }
            },
        );
    }
}
/// The bar that goes back through it.
fn replay(s: &mut Sheet, c: &Ctx, t: &Task, all: &[Moment], at: Option<usize>, live: bool) {
    let l = c.l;
    if all.len() < 3 {
        return;
    }
    let n = all.len();
    let (head, side) = match at {
        Some(i) => {
            let (_, text, more, _) = told(c, t, &all[i]);
            let n1 = i + 1;
            (if more.is_empty() { text } else { format!("{text} · {more}") }, say!(l, "{n1} of {n}", "{n1} من {n}"))
        }
        None if live => (c.t("Now", "الآن"), String::new()),
        None => (c.t("As it ended", "كما انتهت"), String::new()),
    };
    let r = s.add("bar").title(head);
    r.share = at.map_or(1.0, |i| (i + 1) as f32 / n as f32);
    r.side = match at {
        Some(i) => format!("{} · {side}", hour(all, &all[i])),
        None => side,
    };
    let to = |i: usize| cmd(&["map-to", &i.to_string()]);
    let mut a = vec![];
    if c.ui.playing {
        a.push(act(l.t("Pause", "وقّف"), "map-play").icon("pause"));
    } else {
        a.push(act(l.t("Play it again", "أعد عرضها"), "map-play").icon("play").go());
    }
    if let Some(i) = at.or(Some(n)).filter(|i| *i > 0) {
        a.push(act(l.t("Before", "اللي قبل"), to(i - 1)));
    }
    if let Some(i) = at {
        if i + 1 < n {
            a.push(act(l.t("After", "اللي بعد"), to(i + 1)));
        }
        a.push(act(if live { l.t("Now", "الآن") } else { l.t("Its end", "نهايتها") }, cmd(&["map-to", ""])));
    }
    s.acts(a);
}
fn one(s: &mut Sheet, c: &Ctx, t: &Task, n: &Node, past: bool) {
    let l = c.l;
    let (word, tone, mood) = state(c, n);
    let Some(g) = t.goals.iter().find(|g| g.id == n.id) else {
        s.card("", |s| {
            let who = n.by.map_or(String::new(), |m| name_of(c, m));
            s.row("dot", title(c, n), who).side(word, tone);
        });
        return;
    };
    let names = |l2: &[String]| -> String {
        let of = |x: &String| t.goals.iter().find(|g| g.id == *x).map(|g| brief(&g.title, 60));
        l2.iter().filter_map(of).collect::<Vec<_>>().join(l.t(", ", "، "))
    };
    s.card("", |s| {
        let mind = n.by.map_or(String::new(), |m| name_of(c, m));
        let named = g.staff.as_ref().filter(|_| !past).and_then(|x| crate::pages::staff::name_of(c, x));
        let who = named.map_or(mind.clone(), |x| say!(l, "{x}, with {mind}’s mind", "{x} بعقل {mind}"));
        let r = s.row("dot", g.title.clone(), who);
        r.side(word, tone);
        if let Some(m) = n.by {
            r.who(m.id(), mood);
        }
        if past {
            return;
        }
        let left: Vec<String> =
            g.needs.iter().filter(|x| t.goals.iter().any(|g| g.id == **x && !g.done())).cloned().collect();
        if !g.done() && !left.is_empty() {
            s.row("clock", names(&left), l.t("It waits for this first", "تنتظر هذه أول"));
        }
        if let Some(why) = stopped(c, t, g, &n.at) {
            s.row("warn", why, l.t("Why it stands still", "سبب التوقف"));
        }
        g.problems.iter().take(3).for_each(|p| {
            s.row("bad", c.said(p), l.t("Found in the review", "ظهر في المراجعة"));
        });
        let next = after(t, &g.id);
        if !next.is_empty() {
            s.row("out", names(&next), l.t("Cannot begin before this one", "ما تبدأ قبلها"));
        }
        let files: Vec<&str> = g.file.iter().chain(&g.also).map(String::as_str).collect();
        if !files.is_empty() {
            s.row(
                "file",
                files.join(" · "),
                if g.done() {
                    l.t("Files", "الملفات")
                } else {
                    l.t("Files it will change", "الملفات اللي بتتغير")
                },
            );
        }
        let ms = c.room().at("paces").at(&t.id).at("goals").n(&g.id);
        if ms > 0.0 {
            s.row("clock", span(l, ms), l.t("Time so far", "الوقت حتى الآن"));
        }
        hands(s, c, t, g, n);
    });
}
/// Why nobody is at it, when that is not only its turn.
fn stopped(c: &Ctx, t: &Task, g: &Goal, on: &[Who]) -> Option<String> {
    if g.done() || !on.is_empty() {
        return None;
    }
    if !t.why.is_empty() && t.status == batriq_core::model::TaskState::Paused {
        return Some(c.said(&t.why));
    }
    if g.status == GoalState::NeedsYou && !g.why.is_empty() {
        return Some(c.said(&g.why));
    }
    let m = g.member?;
    let stands = c.k.stands(m.id());
    (stands != "ready" && stands != "busy" && stands != "unknown").then(|| {
        let what = seat(c, m).what;
        let n = name_of(c, m);
        format!("{n}: {what}")
    })
}
fn seat(c: &Ctx, m: Who) -> Seat {
    c.k.seat(m.id(), &c.k.scene())
}
/// What he may do with it: stop who is at it, or give it to somebody else.
fn hands(s: &mut Sheet, c: &Ctx, t: &Task, g: &Goal, n: &Node) {
    let l = c.l;
    if g.done() || t.status.over() || g.image() {
        return;
    }
    let turn = c.k.working().into_iter().find(|q| q.s("goal") == g.id && q.s("status") == "running");
    if let Some(q) = turn {
        s.acts([act(l.t("Stop this turn", "أوقف هذا الدور"), cmd(&["turn", q.s("id"), "stop"])).icon("stop")]);
        s.dim(l.t(
            "Then it can be given to somebody else. What was finished stays.",
            "بعدها تقدر تعطيها غيره. وكل اللي خلص باقٍ.",
        ));
        return;
    }
    if !n.at.is_empty() {
        return;
    }
    let mut a: Vec<Act> = vec![];
    for m in c.team().iter().filter(|m| g.staff.is_some() || g.member.map(Who::id) != Some(**m)) {
        a.push(act(c.name(m), cmd(&["give", &t.id, &g.id, m])));
    }
    for (x, name) in crate::pages::staff::writers(c).into_iter().filter(|x| g.staff.as_ref() != Some(&x.0)) {
        a.push(act(name, cmd(&["give", &t.id, &g.id, &x])).icon("people"));
    }
    if !a.is_empty() {
        s.dim(l.t("Give it to:", "أعطها:"));
        s.acts(a);
    }
}
/// Each member: what he is at, or why he is not.
fn members(s: &mut Sheet, c: &Ctx, t: &Task) {
    let l = c.l;
    s.head(l.t("The members", "الأعضاء"));
    let team = c.team();
    for m in &team {
        let Some(who) = Who::read(m) else { continue };
        let x = seat(c, who);
        let own: Vec<&Goal> = t.goals.iter().filter(|g| g.member == Some(who)).collect();
        let (done, all) = (own.iter().filter(|g| g.done()).count(), own.len());
        let left: Vec<&&Goal> = own.iter().filter(|g| !g.done() && !g.image()).collect();
        let r = s.row("dot", c.name(m), x.what.clone()).who(m, x.mood);
        if all > 0 {
            r.side(say!(l, "{done} of {all}", "{done} من {all}"), if x.you { "you" } else { "" });
        }
        if !left.is_empty() {
            for o in team.iter().filter(|o| *o != m) {
                let n = c.name(o);
                let id = cmd(&["give-all", &t.id, m, o]);
                r.menu(act(say!(l, "Give what he has left to {n}", "أعطِ الباقي عنده لـ{n}"), id).icon("people"));
            }
        }
    }
}
/// The same map in words, for whoever does not see it or wants to read it.
fn words(s: &mut Sheet, c: &Ctx, t: &Task, m: &Map) {
    let l = c.l;
    s.fold("map-words", l.t("The map in words", "الخريطة بالكلمات"), false, |s| {
        for (i, n) in m.nodes.iter().enumerate() {
            let (word, tone, _) = state(c, n);
            let from: Vec<String> = m
                .wires
                .iter()
                .filter(|w| w.1 == i && w.0 > 0 && n.id != END)
                .map(|w| brief(&title(c, &m.nodes[w.0]), 50))
                .collect();
            let from = from.join(l.t(", ", "، "));
            let who = n.by.map_or(String::new(), |m| name_of(c, m));
            let note = match (who.is_empty(), from.is_empty()) {
                (_, true) => who,
                (true, false) => say!(l, "After {from}", "بعد {from}"),
                (false, false) => say!(l, "{who}, after {from}", "{who}، بعد {from}"),
            };
            s.row("dot", title(c, n), note).side(word, tone);
        }
        if t.goals.is_empty() {
            s.dim(l.t("There are no pieces yet.", "ما فيه مهام بعد."));
        }
    });
}
fn record(s: &mut Sheet, c: &Ctx, t: &Task, all: &[Moment], at: Option<usize>) {
    let l = c.l;
    const FEW: usize = 80;
    s.fold("map-record", l.t("What happened, by its time", "وش صار، بالوقت"), false, |s| {
        // a long one shows what is around the moment he is at
        let from = at.map_or(all.len().saturating_sub(FEW), |i| i.saturating_sub(FEW / 2));
        if from > 0 {
            s.dim(&say!(l, "{from} earlier ones are left out here.", "قبلها {from} ما تظهر هنا."));
        }
        for (i, x) in all.iter().enumerate().skip(from).take(FEW) {
            let (icon, head, more, who) = told(c, t, x);
            let r = s.row(icon, head, more);
            if let Some(m) = who.filter(|m| m.member()) {
                r.who(m.id(), "idle");
            }
            r.side(hour(all, x), if at == Some(i) { "on" } else { "" });
            r.act(act(l.t("Show", "اعرضها"), cmd(&["map-to", &i.to_string()])));
        }
    });
}
