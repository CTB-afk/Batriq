//! The map against the record: pieces made side by side, one given to somebody else in the middle, and the app closed and opened again.
mod common;
use batriq_core::map::{Map, Stand, What, map, moments};
use batriq_core::model::{Kind, Room, Task, TaskState, Who};
use batriq_engine::{NewRoom, NewTask, TaskAct};
use batriq_runtime::Engine;
use common::{Members, World, away, dir};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

async fn begin(d: &Path, m: &Members) -> Engine {
    let w = Arc::new(World::default());
    *w.answer.lock().unwrap() = Some(m.answer(Duration::from_millis(60), Arc::new(Mutex::default())));
    *w.picture.lock().unwrap() =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png")).ok();
    let e = common::engine(d, w, &Who::MEMBERS).await;
    e.act(|r| {
        r.can.try_pages = false;
        r.set_study(false);
    });
    e
}
async fn until(what: &str, e: &Engine, id: &str, f: impl Fn(&Room) -> bool) -> Room {
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let r = e.see(|r| r.get(id).unwrap().clone());
        if f(&r) {
            return r;
        }
        assert!(Instant::now() < end, "never {what}: {:?}", r.tasks.last().map(|t| (t.status, &t.why)));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
fn is(r: &Room, l: &[TaskState]) -> bool {
    r.turn.is_none() && r.side.is_empty() && l.contains(&r.tasks[0].status)
}
/// At every moment of the record, whoever the record says was at a piece is at it on the map, and nobody else.
fn told_right(r: &Room, t: &Task) -> Vec<Map> {
    let clock = t.clock.as_ref().unwrap();
    let ms = |s: &str| batriq_core::when::ms(s).unwrap();
    let all = moments(r, t);
    assert_eq!(all.iter().filter(|m| matches!(m.what, What::Took(_))).count(), clock.len());
    all.iter()
        .map(|x| {
            let m = map(t, Some(x.at), &[]);
            for n in m.nodes.iter().filter(|n| t.goals.iter().any(|g| g.id == n.id)) {
                let on = |c: &&batriq_core::model::Clock| {
                    c.g.as_deref() == Some(&n.id) && ms(&c.at) <= x.at && ms(&c.at) + c.ms > x.at
                };
                let who: Vec<Who> = clock.iter().filter(on).filter_map(|c| c.m).collect();
                assert_eq!(n.at, who, "{} at {}", n.title, x.at);
                assert_eq!(matches!(n.stand, Stand::Now | Stand::Check), !who.is_empty());
            }
            m
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_map_is_the_record_after_a_change_of_hands_and_a_restart() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("map");
    let e = begin(&d, &m).await;
    let new = NewRoom { title: "مقهى".into(), team: Who::MEMBERS.to_vec(), ..Default::default() };
    let id = e.act(|r| r.create(new)).unwrap();
    let work = NewTask {
        text: "صفحة لمقهى النخلة فيها قائمة وصور".into(), preview: true, ..Default::default()
    };
    e.act(|r| r.add_task(&id, work)).unwrap();
    let r = until("a plan", &e, &id, |r| is(r, &[TaskState::Approve])).await;
    let t = &r.tasks[0];
    assert!(map(t, None, &[]).nodes.iter().skip(1).all(|n| n.stand == Stand::Wait), "nothing has begun");
    // one piece changes hands before the work, by its owner's word
    let g = t.goals.iter().find(|g| !g.image()).unwrap().clone();
    let (task, was) = (t.id.clone(), g.member.unwrap());
    let other = Who::MEMBERS.into_iter().find(|m| *m != was).unwrap();
    let give = |m: Who| TaskAct::Give { goal: g.id.clone(), staff: Some(m.id().into()) };
    e.act(|r| r.act(&id, &task, give(other))).unwrap();
    e.act(|r| r.act(&id, &task, TaskAct::Approve)).unwrap();
    // stopped in the middle, given back, and it goes on: nothing that was finished is lost
    until("somebody at work", &e, &id, |r| r.tasks[0].goals.iter().any(|g| g.done())).await;
    e.act(|r| r.act(&id, &task, TaskAct::Stop)).unwrap();
    let r = until("it stands", &e, &id, |r| is(r, &[TaskState::Paused])).await;
    let done: Vec<String> = r.tasks[0].goals.iter().filter(|g| g.done()).map(|g| g.id.clone()).collect();
    assert!(!done.is_empty());
    if let Some(open) = r.tasks[0].goals.iter().find(|g| !g.done() && !g.image()) {
        let now = open.member.unwrap();
        let next = Who::MEMBERS.into_iter().find(|m| *m != now).unwrap();
        let to = TaskAct::Give { goal: open.id.clone(), staff: Some(next.id().into()) };
        e.act(|r| r.act(&id, &task, to)).unwrap();
        let r = e.see(|r| r.get(&id).unwrap().clone());
        let x = map(&r.tasks[0], None, &[]).nodes.into_iter().find(|n| n.id == open.id).unwrap();
        assert_eq!((x.by, x.stand == Stand::Done), (Some(next), false), "the map says it at once");
        assert!(r.messages.iter().any(|m| m.text.starts_with("أسندت «")), "and the record keeps it");
    }
    assert!(e.close().await);
    drop(e);

    let e = begin(&d, &m).await;
    let kept = e.see(|r| r.get(&id).unwrap().clone());
    assert!(done.iter().all(|x| kept.tasks[0].goals.iter().any(|g| g.id == *x && g.done())));
    told_right(&kept, &kept.tasks[0]);
    e.act(|r| r.act(&id, &task, TaskAct::Resume)).unwrap();
    let r = until("the end", &e, &id, |r| is(r, &[TaskState::Done, TaskState::Attention])).await;
    let t = &r.tasks[0];
    let l = told_right(&r, t);
    assert!(l.iter().any(|m| m.nodes.iter().filter(|n| n.stand == Stand::Now).count() > 1), "side by side");
    // whoever wrote it is on it, also the one it was given to by hand
    let page = t.goals.iter().find(|x| x.id == g.id).unwrap();
    let wrote = t.clock.iter().flatten().find(|c| c.g.as_ref() == Some(&g.id) && c.k == Some(Kind::Work)).unwrap();
    assert_eq!(wrote.m, Some(other));
    let last = l.last().unwrap();
    assert!(last.nodes.iter().find(|n| n.id == page.id).unwrap().by.is_some());
    // opened once more it tells the same story
    assert!(e.close().await);
    drop(e);
    let e = begin(&d, &m).await;
    let again = e.see(|r| r.get(&id).unwrap().clone());
    assert_eq!(told_right(&again, &again.tasks[0]), l);
    assert!(e.close().await);
    drop(e);
    away(&d);
}
