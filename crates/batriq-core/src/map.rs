//! The work of a task as a map: who has what, what waits for what, and how all of it stood at any moment of it. Read from what was written down as each turn ended; nothing here is guessed.
use crate::model::{Clock, Goal, GoalState, Kind, Room, Task, TaskState, Who};
use crate::when::ms;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stand {
    #[default]
    Wait,
    /// Somebody is at it.
    Now,
    /// It is made, and somebody who did not make it has to look at it.
    Made,
    Check,
    Done,
    /// It needs the owner.
    Stuck,
}
/// What the talk, the plan and the end of a task are on the map, beside its goals.
pub const PLAN: &str = "plan";
pub const END: &str = "end";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Node {
    pub id: String,
    pub title: String,
    pub by: Option<Who>,
    /// How many wait before it: the row it stands in.
    pub row: usize,
    pub stand: Stand,
    /// Whoever is at it now.
    pub at: Vec<Who>,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Map {
    pub nodes: Vec<Node>,
    /// From the one that comes first, by their places in `nodes`.
    pub wires: Vec<(usize, usize)>,
}
/// Something that happened, by its time.
#[derive(Debug, Clone, PartialEq)]
pub enum What {
    Began,
    /// A turn began or ended: its place in the task's clock.
    Took(usize),
    Gave(usize),
    /// The owner, or the app, said something of it.
    Said(String),
    Held(String),
    Ended,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Moment {
    pub at: i64,
    pub what: What,
}

fn turns(t: &Task) -> &[Clock] {
    t.clock.as_deref().unwrap_or_default()
}
fn span(c: &Clock) -> Option<(i64, i64)> {
    let at = ms(&c.at)?;
    Some((at, at + c.ms))
}
fn makes(k: Option<Kind>) -> bool {
    matches!(k, Some(Kind::Work | Kind::Draw))
}
fn talks(k: Option<Kind>) -> bool {
    use Kind::{Debate, Kit, Opinion, Plan, Review, Spec, Study, Sum};
    matches!(k, Some(Opinion | Debate | Study | Spec | Kit | Plan | Review | Sum))
}
/// All that happened in it, in its order.
pub fn moments(room: &Room, t: &Task) -> Vec<Moment> {
    let mut l = vec![];
    let mut add = |at: Option<i64>, what: What| l.extend(at.map(|at| Moment { at, what }));
    add(t.began.as_deref().and_then(ms), What::Began);
    for (i, c) in turns(t).iter().enumerate() {
        let s = span(c);
        add(s.map(|s| s.0), What::Took(i));
        add(s.map(|s| s.1), What::Gave(i));
    }
    for h in t.holds.iter().chain(&t.held_at) {
        add(ms(&h.at), What::Held(h.why.clone()));
    }
    // what the owner did to it, and what the app told of it, are in the talk
    let told = |m: &&crate::model::Message| matches!(m.from, Some(Who::User | Who::App));
    for m in room.messages.iter().filter(|m| m.task.as_deref() == Some(&t.id)).filter(told) {
        add(ms(&m.at), What::Said(m.text.clone()));
    }
    add(t.ended.as_deref().and_then(ms), What::Ended);
    // a turn ends before the next one that waited for it begins
    let rank = |w: &What| match w {
        What::Began => 0,
        What::Gave(_) => 1,
        What::Said(_) => 2,
        What::Held(_) => 3,
        What::Took(_) => 4,
        What::Ended => 5,
    };
    l.sort_by_key(|m| (m.at, rank(&m.what)));
    l
}
/// How a goal stood then, and who had it.
fn stood(t: &Task, g: &Goal, at: i64) -> (Stand, Option<Who>, Vec<Who>) {
    let l: Vec<&Clock> = turns(t).iter().filter(|c| c.g.as_deref() == Some(&g.id)).collect();
    let begun: Vec<&&Clock> = l.iter().filter(|c| span(c).is_some_and(|s| s.0 <= at)).collect();
    let on: Vec<&&&Clock> = begun.iter().filter(|c| span(c).is_some_and(|s| s.1 > at)).collect();
    let by = begun.iter().rev().find(|c| makes(c.k)).and_then(|c| c.m);
    let by = by.or_else(|| l.iter().find(|c| makes(c.k)).and_then(|c| c.m)).or(g.member);
    if !on.is_empty() {
        let who = on.iter().filter_map(|c| c.m).collect();
        return (if on.iter().any(|c| makes(c.k)) { Stand::Now } else { Stand::Check }, by, who);
    }
    // the last thing done to it says how it was left
    let more = l.len() > begun.len();
    let stand = match begun.last() {
        None => Stand::Wait,
        Some(_) if !more => match g.status {
            GoalState::Done => Stand::Done,
            GoalState::NeedsYou => Stand::Stuck,
            GoalState::Check => Stand::Made,
            GoalState::Todo => Stand::Wait,
        },
        Some(c) if makes(c.k) && c.ok => Stand::Made,
        Some(_) => Stand::Wait,
    };
    (stand, by, vec![])
}
/// The map as it was at this time, or as it is now with whoever is at work: `(goal, who, it is a check)`.
pub fn map(t: &Task, at: Option<i64>, busy: &[(Option<String>, Who, Kind)]) -> Map {
    let goals: Vec<&Goal> = t.goals.iter().collect();
    let place = |id: &String| goals.iter().position(|g| g.id == *id);
    // a row for each that has to be done before; a circle, which cannot be, ends at the number of them
    let mut rows = vec![1usize; goals.len()];
    for _ in 0..goals.len() {
        for (i, g) in goals.iter().enumerate() {
            let above = g.needs.iter().filter_map(place).filter(|n| *n != i).map(|n| rows[n] + 1).max();
            rows[i] = rows[i].max(above.unwrap_or(1)).min(goals.len());
        }
    }
    let whole = |stage: fn(Option<Kind>) -> bool, over: bool| {
        let l = turns(t).iter().filter(|c| c.g.is_none() && stage(c.k));
        let mut begun = false;
        let mut on = vec![];
        for c in l {
            let Some((a, b)) = span(c) else { continue };
            begun |= at.is_none_or(|at| a <= at);
            if at.is_some_and(|at| a <= at && b > at) {
                on.extend(c.m);
            }
        }
        if at.is_none() {
            on.extend(busy.iter().filter(|q| q.0.is_none() && stage(Some(q.2))).map(|q| q.1));
        }
        let stand = if !on.is_empty() {
            Stand::Now
        } else if over {
            Stand::Done
        } else if begun {
            Stand::Made
        } else {
            Stand::Wait
        };
        (stand, on)
    };
    let first = |f: fn(Option<Kind>) -> bool| turns(t).iter().filter(|c| f(c.k)).filter_map(span).map(|s| s.0).min();
    let planned = match at {
        Some(at) => first(makes).is_some_and(|x| x <= at),
        None => t.goals.iter().any(|g| g.status != GoalState::Todo || g.tries > 0) || t.status.over(),
    };
    let ended = t.status.over() && at.is_none_or(|at| t.ended.as_deref().and_then(ms).is_some_and(|e| e <= at));
    let (mut stand, on) = whole(talks, planned);
    if at.is_none() && stand == Stand::Made && t.status == TaskState::Approve {
        stand = Stand::Stuck;
    }
    let mut nodes = vec![Node { id: PLAN.into(), by: t.planner, stand, at: on, ..Default::default() }];
    for (g, row) in goals.iter().zip(&rows) {
        let (stand, by, on) = match at {
            Some(at) => stood(t, g, at),
            None => {
                let on: Vec<&(Option<String>, Who, Kind)> =
                    busy.iter().filter(|q| q.0.as_deref() == Some(&g.id)).collect();
                let stand = match g.status {
                    GoalState::Done => Stand::Done,
                    _ if on.iter().any(|q| makes(Some(q.2))) => Stand::Now,
                    _ if !on.is_empty() => Stand::Check,
                    GoalState::NeedsYou => Stand::Stuck,
                    GoalState::Check => Stand::Made,
                    GoalState::Todo => Stand::Wait,
                };
                (stand, g.member, on.iter().map(|q| q.1).collect())
            }
        };
        nodes.push(Node { id: g.id.clone(), title: g.title.clone(), by, row: *row, stand, at: on });
    }
    let last = rows.iter().max().map_or(1, |r| r + 1);
    let (mut stand, on) = whole(|k| !talks(k) && !makes(k), ended && t.status == TaskState::Done);
    if ended && t.status == TaskState::Attention && on.is_empty() {
        stand = Stand::Stuck;
    }
    nodes.push(Node { id: END.into(), by: t.auditor, row: last, stand, at: on, ..Default::default() });
    let mut wires = vec![];
    let end = nodes.len() - 1;
    for (i, g) in goals.iter().enumerate() {
        let needs: Vec<usize> = g.needs.iter().filter_map(place).filter(|n| *n != i).collect();
        if needs.is_empty() {
            wires.push((0, i + 1));
        }
        wires.extend(needs.iter().map(|n| (n + 1, i + 1)));
        if !goals.iter().any(|x| x.needs.contains(&g.id)) {
            wires.push((i + 1, end));
        }
    }
    if goals.is_empty() {
        wires.push((0, end));
    }
    Map { nodes, wires }
}
/// What cannot begin before this one is done, the near ones first.
pub fn after(t: &Task, id: &str) -> Vec<String> {
    let mut l: Vec<String> = vec![];
    let mut from = vec![id.to_string()];
    while let Some(x) = from.pop() {
        for g in t.goals.iter().filter(|g| g.needs.contains(&x) && g.id != id) {
            if !l.contains(&g.id) {
                l.push(g.id.clone());
                from.insert(0, g.id.clone());
            }
        }
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::when::iso;

    fn took(g: Option<&str>, m: Who, k: Kind, at: i64, long: i64) -> Clock {
        Clock { k: Some(k), m: Some(m), at: iso(at), ms: long, ok: true, g: g.map(String::from), ..Default::default() }
    }
    fn goal(id: &str, m: Who, needs: &[&str]) -> Goal {
        Goal {
            id: id.into(),
            title: id.into(),
            member: Some(m),
            needs: needs.iter().map(|x| x.to_string()).collect(),
            status: GoalState::Done,
            ..Default::default()
        }
    }
    /// Two pieces side by side, then one that needs both; the second changed hands in the middle.
    fn task() -> Task {
        Task {
            id: "t".into(),
            status: TaskState::Done,
            began: Some(iso(0)),
            ended: Some(iso(100_000)),
            goals: vec![goal("a", Who::Claude, &[]), goal("b", Who::Gemini, &[]), goal("c", Who::Claude, &["a", "b"])],
            clock: Some(vec![
                took(None, Who::Claude, Kind::Plan, 1_000, 5_000),
                took(Some("a"), Who::Claude, Kind::Work, 10_000, 10_000),
                took(Some("b"), Who::Chatgpt, Kind::Work, 11_000, 4_000),
                took(Some("b"), Who::Gemini, Kind::Work, 16_000, 10_000),
                took(Some("a"), Who::Gemini, Kind::Check, 27_000, 3_000),
                took(Some("b"), Who::Claude, Kind::Check, 27_000, 3_000),
                took(Some("c"), Who::Claude, Kind::Work, 40_000, 5_000),
                took(Some("c"), Who::Gemini, Kind::Check, 50_000, 5_000),
                took(None, Who::Claude, Kind::Report, 60_000, 5_000),
            ]),
            ..Default::default()
        }
    }
    #[test]
    fn it_stands_as_it_stood_then() {
        let t = task();
        let at = |x: i64| map(&t, Some(x), &[]).nodes.iter().map(|n| n.stand).collect::<Vec<_>>();
        use Stand::{Check, Done, Made, Now, Wait};
        assert_eq!(at(500), [Wait, Wait, Wait, Wait, Wait]);
        assert_eq!(at(2_000), [Now, Wait, Wait, Wait, Wait]);
        assert_eq!(at(12_000), [Done, Now, Now, Wait, Wait], "side by side");
        assert_eq!(at(21_000), [Done, Made, Now, Wait, Wait]);
        assert_eq!(at(28_000), [Done, Check, Check, Wait, Wait]);
        assert_eq!(at(35_000), [Done, Done, Done, Wait, Wait]);
        assert_eq!(at(42_000), [Done, Done, Done, Now, Wait]);
        assert_eq!(at(62_000), [Done, Done, Done, Done, Now]);
        assert_eq!(at(100_000), [Done; 5]);
        assert_eq!(map(&t, None, &[]).nodes.iter().map(|n| n.stand).collect::<Vec<_>>(), [Done; 5]);
        // whoever had it then, and not who has it now
        assert_eq!(map(&t, Some(12_000), &[]).nodes[2].by, Some(Who::Chatgpt));
        assert_eq!(map(&t, Some(20_000), &[]).nodes[2].by, Some(Who::Gemini));
    }
    #[test]
    fn what_waits_for_what() {
        let t = task();
        let m = map(&t, None, &[]);
        assert_eq!(m.nodes.iter().map(|n| n.row).collect::<Vec<_>>(), [0, 1, 1, 2, 3]);
        assert_eq!(m.wires, [(0, 1), (0, 2), (1, 3), (2, 3), (3, 4)]);
        assert_eq!(after(&t, "a"), ["c"]);
        // two that wait for each other do not hang it
        let mut t = task();
        t.goals[0].needs = vec!["c".into()];
        assert!(map(&t, None, &[]).nodes.iter().all(|n| n.row < 6));
        assert_eq!(after(&t, "a"), ["c"]);
    }
    #[test]
    fn its_moments_are_its_record() {
        let t = task();
        let l = moments(&Room::default(), &t);
        assert_eq!(l.len(), 2 + 2 * 9);
        assert!(l.windows(2).all(|w| w[0].at <= w[1].at));
        assert_eq!((&l[0].what, &l.last().unwrap().what), (&What::Began, &What::Ended));
    }
}
