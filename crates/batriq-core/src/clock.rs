//! Where the time of a task went. Written down by the app as each turn ends; nothing here is estimated, and a task from before there was a record has none.
use crate::model::{Clock, Held, Kind, Task, Turn, TurnState, Who};
use crate::text::{head, len};
use crate::when::{iso, ms, now_ms};
use serde_json::{Map, Value, json};

fn part(k: Kind) -> Option<&'static str> {
    Some(match k {
        Kind::Opinion | Kind::Debate | Kind::Sum => "talk",
        Kind::Study => "study",
        Kind::Spec | Kind::Kit | Kind::Plan | Kind::Review => "plan",
        Kind::Work | Kind::Draw => "work",
        Kind::Check | Kind::Report | Kind::Decide => "check",
        Kind::Try | Kind::Test | Kind::Walk => "try",
        Kind::Chat | Kind::Next => return None,
    })
}
/// What was measured of one turn, by a clock that never goes back.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Took {
    pub ms: Option<i64>,
    pub first: Option<i64>,
    pub words: Option<i64>,
    pub take: Option<i64>,
}
/// One turn ended.
pub fn note(t: &mut Task, q: &Turn, ok: bool, why: &str) {
    note_as(t, q, ok, why, Took::default());
}
pub fn note_as(t: &mut Task, q: &Turn, ok: bool, why: &str, took: Took) {
    if part(q.kind).is_none() {
        return;
    }
    let l = t.clock.get_or_insert_default();
    if l.len() >= 400 {
        l.remove(0);
    }
    let n = l.iter().rev().take_while(|x| !(x.ok && x.k == Some(q.kind) && x.g == q.goal));
    let n = n.filter(|x| !x.ok && x.k == Some(q.kind) && x.g == q.goal).count() as u32 + 1;
    l.push(Clock {
        k: Some(q.kind),
        m: q.member,
        at: q.since.clone(),
        ms: took.ms.unwrap_or_else(|| ms(&q.since).map_or(0, |at| (now_ms() - at).max(0))),
        turn: q.id.clone(),
        n,
        first: took.first,
        words: took.words,
        take: took.take,
        ok,
        g: q.goal.clone(),
        redo: q.redo,
        site: q.status == TurnState::Browser,
        why: head(why, 200).to_string(),
        size: len(&q.prompt),
        gave: q.gave.clone(),
        ..Default::default()
    });
}
/// The task stopped going forward, and why. `resumed` closes it.
pub fn hold(t: &mut Task, why: &str) {
    if t.began.is_some() && t.held_at.is_none() {
        t.held_at = Some(Held { at: crate::when::now(), why: head(why, 200).to_string(), ..Default::default() });
    }
}
pub fn resumed(t: &mut Task) {
    if t.began.is_none() {
        t.began = Some(crate::when::now());
        t.held_at = None;
        return;
    }
    let last = t.clock.as_ref().and_then(|c| c.last()).and_then(|x| Some(ms(&x.at)? + x.ms));
    let from = t.held_at.take().or_else(|| last.map(|at| Held { at: iso(at), ..Default::default() }));
    if let Some(mut h) = from {
        h.ms = ms(&h.at).map_or(0, |at| (now_ms() - at).max(0));
        t.holds.push(h);
    }
}
/// Length covered by at least one of these spans: two members at once count once.
pub fn covered(spans: impl IntoIterator<Item = (i64, i64)>) -> i64 {
    let mut l: Vec<_> = spans.into_iter().filter(|(a, b)| b > a).collect();
    l.sort_by_key(|x| x.0);
    let (mut sum, mut end) = (0, i64::MIN);
    for (a, b) in l {
        if b > end {
            sum += b - a.max(end);
            end = b;
        }
    }
    sum
}
/// How long somebody was at work on it, two at once counted once.
pub fn worked(t: &Task) -> i64 {
    let l = t.clock.iter().flatten().filter(|x| x.m != Some(Who::App));
    covered(l.filter_map(|x| ms(&x.at).map(|a| (a, a + x.ms))))
}
/// Half up, as the first version rounded.
fn round(n: f64) -> i64 {
    (n + 0.5).floor() as i64
}
pub fn pace(t: &Task, now: i64) -> Option<Value> {
    let (from, clock) = (ms(t.began.as_deref()?)?, t.clock.as_ref()?);
    let to = t.ended.as_deref().and_then(ms).or_else(|| t.held_at.as_ref().and_then(|h| ms(&h.at))).unwrap_or(now);
    let span = |at: &str, long: i64| ms(at).map_or((0, 0), |a| (from.max(a), to.min(a + long)));
    let all: Vec<_> = clock.iter().map(|x| (x, x.k.and_then(part), span(&x.at, x.ms))).collect();
    let mut parts = Map::new();
    for p in ["talk", "study", "plan", "work", "check", "try"] {
        parts.insert(p.into(), covered(all.iter().filter(|x| x.1 == Some(p)).map(|x| x.2)).into());
    }
    let own: Vec<&Clock> = clock.iter().filter(|x| x.m != Some(Who::App)).collect();
    let mut members = Map::new();
    for m in Who::MEMBERS {
        let mine: Vec<_> = own.iter().filter(|x| x.m == Some(m)).collect();
        if mine.is_empty() {
            continue;
        }
        let sum: i64 = mine.iter().map(|x| x.ms).sum();
        members.insert(m.id().into(), json!({ "turns": mine.len(), "ms": sum, "longest": mine.iter().map(|x| x.ms).max(), "failed": mine.iter().filter(|x| !x.ok).count(), "mean": round(sum as f64 / mine.len() as f64) }));
    }
    let mut goals = Map::new();
    for g in &t.goals {
        let ms = covered(all.iter().filter(|x| x.0.g.as_deref() == Some(g.id.as_str())).map(|x| x.2));
        if ms > 0 {
            goals.insert(g.id.clone(), ms.into());
        }
    }
    let total = (to - from).max(0);
    let holds: Vec<_> = t.holds.iter().map(|h| span(&h.at, h.ms)).collect();
    let busy = covered(all.iter().map(|x| x.2));
    let sum: i64 = own.iter().map(|x| x.ms).sum();
    let middle = |f: fn(&Clock) -> Option<i64>| {
        let mut l: Vec<i64> = own.iter().filter_map(|x| f(x)).collect();
        l.sort_unstable();
        l.get(l.len() / 2).copied()
    };
    // a file that had everything it needs and was not begun yet
    let end =
        |g: &str| clock.iter().filter(|x| x.g.as_deref() == Some(g)).filter_map(|x| Some(ms(&x.at)? + x.ms)).max();
    let planned = all.iter().filter(|x| x.1 == Some("plan")).map(|x| x.2.1).max().unwrap_or(from);
    let waited: Vec<i64> = (t.goals.iter())
        .filter_map(|g| {
            let mine = clock.iter().filter(|x| x.g.as_deref() == Some(g.id.as_str()));
            let begun = mine.filter_map(|x| ms(&x.at)).min()?;
            let ready = g.needs.iter().filter_map(|n| end(n)).max().unwrap_or(0).max(planned);
            Some((begun - ready).max(0))
        })
        .collect();
    let mut why: Vec<(i64, Value)> = vec![];
    why.extend(
        t.holds.iter().filter(|h| h.ms > 5000).map(|h| (h.ms, json!({ "kind": "hold", "ms": h.ms, "text": h.why }))),
    );
    why.extend(
        own.iter().filter(|x| !x.ok).map(|x| (x.ms, json!({ "kind": "failed", "ms": x.ms, "m": x.m, "text": x.why }))),
    );
    why.extend(
        own.iter().filter(|x| x.redo).map(|x| (x.ms, json!({ "kind": "redo", "ms": x.ms, "m": x.m, "g": x.g }))),
    );
    why.sort_by_key(|x| std::cmp::Reverse(x.0));
    Some(json!({
        "total": total,
        "first": t.usable.as_deref().and_then(ms).map(|u| (u - from).max(0)),
        "parts": parts,
        "held": covered(holds.iter().copied()),
        "idle": (total - covered(all.iter().map(|x| x.2).chain(holds.iter().copied()))).max(0),
        "busy": busy,
        "together": if busy > 0 { round(sum as f64 / busy as f64 * 100.0) as f64 / 100.0 } else { 0.0 },
        "turns": own.len(),
        "redo": own.iter().filter(|x| x.redo).count(),
        "failed": own.iter().filter(|x| !x.ok).count(),
        "members": members,
        "goals": goals,
        "line": middle(|x| x.first),
        "words": middle(|x| x.words),
        "take": own.iter().filter_map(|x| x.take).sum::<i64>(),
        "queued": waited.iter().max(),
        "why": why.into_iter().take(6).map(|x| x.1).collect::<Vec<_>>(),
    }))
}
