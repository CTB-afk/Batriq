//! The network against what truly left for each member: a whole made-up project, read at every moment of it, after a restart too.
mod common;
use batriq_core::model::{Room, TaskState, Who};
use batriq_core::net::{Sort, State, net};
use batriq_engine::{NewRoom, NewTask, TaskAct};
use batriq_runtime::Engine;
use common::{Members, World, away, dir};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Seen = Arc<Mutex<Vec<(Who, String)>>>;
async fn begin(d: &Path, m: &Members, seen: &Seen) -> Engine {
    let w = Arc::new(World::default());
    *w.answer.lock().unwrap() = Some(m.answer(Duration::from_millis(40), seen.clone()));
    *w.picture.lock().unwrap() =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png")).ok();
    let e = common::engine(d, w, &Who::MEMBERS).await;
    e.act(|r| {
        r.can.try_pages = false;
        r.set_study(false);
    });
    e
}
async fn until(e: &Engine, id: &str, l: &[TaskState]) -> Room {
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let r = e.see(|r| r.get(id).unwrap().clone());
        if r.turn.is_none() && r.side.is_empty() && l.contains(&r.tasks[0].status) {
            return r;
        }
        assert!(Instant::now() < end, "never {l:?}: {:?}", r.tasks.last().map(|t| (t.status, &t.why)));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_network_tells_only_what_was_sent_and_asks_nobody() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the made-up members") };
    let (d, seen) = (dir("net"), Seen::default());
    let e = begin(&d, &m, &seen).await;
    let id = e
        .act(|r| r.create(NewRoom { title: "مقهى".into(), team: Who::MEMBERS.to_vec(), ..Default::default() }))
        .unwrap();
    let other = e
        .act(|r| r.create(NewRoom { title: "ثاني".into(), team: Who::MEMBERS.to_vec(), ..Default::default() }))
        .unwrap();
    let work = NewTask {
        text: "صفحة لمقهى النخلة فيها قائمة وصور".into(), preview: true, ..Default::default()
    };
    e.act(|r| r.add_task(&id, work)).unwrap();
    let r = until(&e, &id, &[TaskState::Approve]).await;
    let task = r.tasks[0].id.clone();
    e.act(|r| r.act(&id, &task, TaskAct::Approve)).unwrap();
    let r = until(&e, &id, &[TaskState::Done, TaskState::Attention]).await;

    // each file it says went to somebody stands in a request that he was truly given
    let asked = seen.lock().unwrap().clone();
    let n = net(&r, None, batriq_core::words::now());
    assert!(!n.gap && !n.moves.is_empty(), "nothing was written down of what was sent");
    for x in &n.moves {
        let mark = format!("<material name=\"{}\">", x.file);
        assert!(
            x.size == 0 || asked.iter().any(|(w, text)| *w == x.to && text.contains(&mark)),
            "{} never went to {:?}",
            x.file,
            x.to
        );
        assert!(x.from != Some(x.to), "his own work is not a gift to him");
    }
    // at every moment nothing is there that had not come yet, and nobody is asked for looking
    let count = asked.len();
    for k in 0..=60 {
        let at = n.from + (n.to - n.from) * k / 60;
        for i in n.items.iter().filter(|i| i.at > at) {
            assert!(matches!(i.state(at), State::Wait | State::Known | State::Done), "{} is told early", i.id);
        }
        let (done, all) = n.done(at);
        assert!(done <= all && n.members(at).len() == 3);
    }
    assert_eq!(n.done(n.from).0, 0, "nothing is done when it begins");
    assert_eq!(seen.lock().unwrap().len(), count);
    // what he asked for is there, tied to what is made for it
    let reqs = r.tasks[0].reqs.as_ref().map_or(0, Vec::len);
    assert_eq!(n.items.iter().filter(|i| i.sort == Sort::Need).count(), reqs);
    // another project has nothing of this one
    let far = e.see(|r| net(r.get(&other).unwrap(), None, batriq_core::words::now()));
    assert!(far.items.iter().all(|i| i.sort == Sort::Memory) && far.moves.is_empty());
    assert!(e.close().await);
    drop(e);

    // closed and opened again it tells the same
    let e = begin(&d, &m, &seen).await;
    let again = e.see(|r| net(r.get(&id).unwrap(), None, batriq_core::words::now()));
    let ids = |n: &batriq_core::net::Net| n.moves.iter().map(|m| (m.id.clone(), m.at, m.to)).collect::<Vec<_>>();
    assert_eq!(ids(&again), ids(&n));
    assert_eq!(
        again.items.iter().map(|i| &i.id).collect::<Vec<_>>(),
        n.items.iter().map(|i| &i.id).collect::<Vec<_>>()
    );
    // he clears what is kept of the transfers: only that goes, and it is said that it is not there
    e.act(|r| r.forget_moves(&id)).unwrap();
    assert!(e.close().await);
    drop(e);
    let e = begin(&d, &m, &seen).await;
    let bare = e.see(|r| net(r.get(&id).unwrap(), None, batriq_core::words::now()));
    assert!(bare.moves.is_empty() && bare.gap, "gone for good, and told as gone");
    let left = |n: &batriq_core::net::Net| n.items.iter().map(|i| (i.id.clone(), i.state(n.to))).collect::<Vec<_>>();
    assert_eq!(left(&bare), left(&again), "the project is as it was");
    assert!(e.close().await);
    drop(e);
    away(&d);
}
