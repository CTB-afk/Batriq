//! The connection is cut and a piece is given to somebody else meanwhile: it is kept, nothing is told as begun, and when the
//! connection is back he is asked for it once, however often it changed hands.
mod common;
use batriq_core::model::{GoalState, Kind, Room, TaskState, Who};
use batriq_engine::{NewRoom, NewTask, TaskAct};
use batriq_runtime::Engine;
use batriq_system::programs::{MemberError, Trouble};
use common::{Members, World, away, dir};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LEAD: &str = "أنت قائد هذا الطلب";
type Seen = Arc<Mutex<Vec<(Who, String)>>>;

async fn until(what: &str, e: &Engine, id: &str, f: impl Fn(&Room) -> bool) -> Room {
    let end = Instant::now() + Duration::from_secs(40);
    loop {
        let r = e.see(|r| r.get(id).unwrap().clone());
        if f(&r) {
            return r;
        }
        assert!(Instant::now() < end, "never: {what}: {:?} {}", r.tasks[0].status, r.tasks[0].why);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}
fn at_rest(r: &Room) -> bool {
    r.turn.is_none() && r.side.is_empty()
}

#[tokio::test(flavor = "multi_thread")]
async fn given_while_cut_it_is_kept_and_asked_for_once_when_it_is_back() {
    let Some(m) = Members::open() else { return };
    let d = dir("cut-give");
    let (w, seen, gone) = (Arc::new(World::default()), Seen::default(), Arc::new(AtomicBool::new(false)));
    let own = m.answer(Duration::from_millis(3), seen.clone());
    let (off, world) = (gone.clone(), Arc::downgrade(&w));
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        if off.load(Ordering::SeqCst) {
            return Box::pin(async {
                Err(MemberError::new("ما قدر يوصل لخدمته: الاتصال مقطوع.", Trouble::Net))
            });
        }
        // it is cut as soon as there is a plan
        let (lead, soon, off, world) = (a.prompt.contains(LEAD), own(a), off.clone(), world.clone());
        Box::pin(async move {
            let r = soon.await;
            if lead {
                off.store(true, Ordering::SeqCst);
                world.upgrade().unwrap().cut.store(true, Ordering::SeqCst);
            }
            r
        })
    }));
    *w.picture.lock().unwrap() =
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png")).ok();
    let e = common::engine(&d, w.clone(), &Who::MEMBERS).await;
    e.act(|r| {
        r.can.try_pages = false;
        r.set_study(false);
    });
    let new = NewRoom { title: "مقهى".into(), team: Who::MEMBERS.to_vec(), ..Default::default() };
    let id = e.act(|r| r.create(new)).unwrap();
    let text = "صفحة لمقهى النخلة فيها قائمة وطلب".into();
    e.act(|r| r.add_task(&id, NewTask { text, solo: true, ..Default::default() })).unwrap();
    let r = until("they stop", &e, &id, |r| at_rest(r) && r.tasks[0].status == TaskState::Paused).await;
    let t = &r.tasks[0];
    assert!(t.why.starts_with("انقطع الإنترنت"), "{}", t.why);
    let g = t.goals.iter().find(|g| g.status == GoalState::Todo && !g.image()).expect("a piece nobody began").clone();
    let asked = seen.lock().unwrap().len();

    // to Claude, away from him again, and back
    for to in ["claude", "gemini", "claude"] {
        let act = TaskAct::Give { goal: g.id.clone(), staff: Some(to.into()) };
        e.act(|r| r.act(&id, &t.id, act)).unwrap();
    }
    tokio::time::sleep(Duration::from_millis(120)).await;
    let r = e.see(|r| r.get(&id).unwrap().clone());
    let now = r.tasks[0].goals.iter().find(|x| x.id == g.id).unwrap();
    assert_eq!((now.member, now.status), (Some(Who::Claude), GoalState::Todo), "it is his, and not begun");
    assert!(at_rest(&r) && r.tasks[0].status == TaskState::Paused, "nobody is told to be at it");
    assert_eq!(seen.lock().unwrap().len(), asked, "nothing went out");

    // it is back
    gone.store(false, Ordering::SeqCst);
    w.cut.store(false, Ordering::SeqCst);
    e.act(|r| r.set_online(true));
    let mut begun: Vec<(String, Option<Who>)> = vec![];
    let end = Instant::now() + Duration::from_secs(40);
    loop {
        let r = e.see(|r| r.get(&id).unwrap().clone());
        for q in r.turn.iter().chain(&r.side) {
            let new = q.kind == Kind::Work && q.goal.as_deref() == Some(&g.id) && begun.iter().all(|b| b.0 != q.id);
            if new {
                begun.push((q.id.clone(), q.member));
            }
        }
        if r.tasks[0].goals.iter().any(|x| x.id == g.id && x.done()) {
            break;
        }
        assert!(Instant::now() < end, "never done: {:?} {}", r.tasks[0].status, r.tasks[0].why);
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let said: Vec<String> = e.see(|r| r.get(&id).unwrap().messages.iter().map(|m| m.text.clone()).collect());
    assert_eq!(begun.len(), 1, "{begun:?} {said:#?}");
    assert_eq!(begun[0].1, Some(Who::Claude), "{said:#?}");
    e.close().await;
    away(&d);
}
