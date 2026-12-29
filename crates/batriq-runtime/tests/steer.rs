//! He speaks to them while they work: it reaches the next request, nothing else he asked for is lost, and what is told about it is true.
mod common;
use batriq_core::model::{Kind, Room, TaskState, Who};
use batriq_engine::steer::{LONGEST, Stage};
use batriq_engine::{NewRoom, NewTask};
use batriq_runtime::Engine;
use common::{Members, World, away, dir};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PICKUP: &str = "استلام من الفرع فقط، بدون توصيل";
type Seen = Arc<Mutex<Vec<(Who, String)>>>;

async fn begin(d: &Path, m: &Members, wait: u64) -> (Engine, Seen, String) {
    let (w, seen) = (Arc::new(World::default()), Seen::default());
    *w.answer.lock().unwrap() = Some(m.answer(Duration::from_millis(wait), seen.clone()));
    *w.picture.lock().unwrap() =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png")).ok();
    let e = common::engine(d, w, &Who::MEMBERS).await;
    e.act(|r| {
        r.can.try_pages = false;
        r.set_study(false);
    });
    let new = NewRoom { title: "مقهى".into(), team: Who::MEMBERS.to_vec(), ..Default::default() };
    let id = e.act(|r| r.create(new)).unwrap();
    let text = "صفحة لمقهى النخلة فيها قائمة وطلب".into();
    e.act(|r| r.add_task(&id, NewTask { text, solo: true, ..Default::default() })).unwrap();
    (e, seen, id)
}
fn room(e: &Engine, id: &str) -> Room {
    e.see(|r| r.get(id).unwrap().clone())
}
async fn until(what: &str, e: &Engine, id: &str, f: impl Fn(&Room) -> bool) -> Room {
    let end = Instant::now() + Duration::from_secs(40);
    loop {
        let r = room(e, id);
        if f(&r) {
            return r;
        }
        let t = &r.tasks[0];
        let said: Vec<&str> = r.messages.iter().rev().take(8).map(|m| batriq_core::text::head(&m.text, 160)).collect();
        assert!(Instant::now() < end, "never {what}: {:?} {} {:?} {said:#?}", t.status, t.why, t.steers);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}
fn over(r: &Room) -> bool {
    r.turn.is_none() && r.side.is_empty() && matches!(r.tasks[0].status, TaskState::Done | TaskState::Attention)
}
fn runs(r: &Room, k: Kind) -> bool {
    r.turn.iter().chain(&r.side).any(|q| q.kind == k && !q.dropped)
}
fn stage(e: &Engine, id: &str, s: &str) -> Stage {
    let t = room(e, id).tasks[0].id.clone();
    e.see(|r| r.steered(id, &t, s)).unwrap().0
}

/// Said while they plan. Every request from then on has it, it is judged at the end, and what he asked for before stays.
#[tokio::test(flavor = "multi_thread")]
async fn said_during_the_plan_it_reaches_all_that_follows_and_nothing_else_is_lost() {
    let Some(m) = Members::open() else { return };
    let d = dir("steer-plan");
    let (e, seen, id) = begin(&d, &m, 60).await;
    let r = until("planned", &e, &id, |r| runs(r, Kind::Plan)).await;
    let (tid, before) = (r.tasks[0].id.clone(), r.tasks[0].reqs.clone().unwrap());
    let at = Instant::now();
    let s = e.act(|r| r.steer(&id, &tid, PICKUP, None, false)).unwrap();
    assert!(at.elapsed() < Duration::from_millis(200), "kept at once: {:?}", at.elapsed());
    let now = room(&e, &id);
    assert_eq!(stage(&e, &id, &s), Stage::Kept, "the plan that is being written does not have it");
    assert!(runs(&now, Kind::Plan), "nothing that runs was touched");
    let reqs = now.tasks[0].reqs.clone().unwrap();
    assert_eq!(reqs.len(), before.len() + 1);
    assert!(before.iter().zip(&reqs).all(|(a, b)| a.id == b.id && a.text == b.text), "the others stay as they were");
    assert!(reqs.last().unwrap().text.starts_with(PICKUP));
    // the same words twice are one
    assert!(e.act(|r| r.steer(&id, &tid, &format!(" {PICKUP} "), None, false)).is_err());
    let n = seen.lock().unwrap().len();
    let r = until("done", &e, &id, over).await;
    assert_eq!(stage(&e, &id, &s), Stage::Answered);
    let l = seen.lock().unwrap().clone();
    // the plan that ran when he said it is the only one without it
    let without = l[n..].iter().filter(|x| !x.1.contains(PICKUP) && x.1.contains("صفحة لمقهى النخلة")).count();
    assert!(without <= 1, "{without} of {} requests went without it", l.len() - n);
    assert!(r.tasks[0].reqs.iter().flatten().any(|q| q.text.starts_with(PICKUP)), "it is judged by at the end");
    assert!(r.tasks[0].reqs.iter().flatten().count() > before.len());
    drop(e);
    away(&d);
}
/// To one member: it is in what is his, and in the judging of it, and nowhere else.
#[tokio::test(flavor = "multi_thread")]
async fn said_to_one_member_it_goes_only_into_what_is_his() {
    let Some(m) = Members::open() else { return };
    let d = dir("steer-one");
    let (e, seen, id) = begin(&d, &m, 30).await;
    let r = until("begun", &e, &id, |r| runs(r, Kind::Opinion)).await;
    let tid = r.tasks[0].id.clone();
    let words = "خلّ كل عنوان سطراً واحداً";
    let reqs = |r: &Room| r.tasks[0].reqs.iter().flatten().filter(|q| q.text.contains(words)).count();
    let s = e.act(|r| r.steer(&id, &tid, words, Some(Who::Gemini), false)).unwrap();
    let r = until("done", &e, &id, over).await;
    assert_eq!((reqs(&r), r.tasks[0].notes.len()), (0, 0));
    let l = seen.lock().unwrap().clone();
    let with: Vec<&(Who, String)> = l.iter().filter(|x| x.1.contains(words)).collect();
    assert!(with.iter().any(|x| x.0 == Who::Gemini), "he was told");
    for x in with.iter().filter(|x| x.0 != Who::Gemini) {
        let at = x.1.find(words).unwrap();
        let near = &x.1[..at];
        let near: String = near.chars().rev().take(300).collect::<Vec<_>>().into_iter().rev().collect();
        assert!(x.1.contains("(لـGemini)"), "somebody else is told whom it is for: {near}");
    }
    assert_eq!(stage(&e, &id, &s), Stage::Answered);
    drop(e);
    away(&d);
}
/// Stopped in the middle: the old answer is never used, the same piece begins again with his words, and it is not counted as his failure.
#[tokio::test(flavor = "multi_thread")]
async fn stopping_them_begins_the_same_piece_again_with_it() {
    let Some(m) = Members::open() else { return };
    let d = dir("steer-cut");
    let (e, seen, id) = begin(&d, &m, 120).await;
    let r = until("work", &e, &id, |r| runs(r, Kind::Work)).await;
    let tid = r.tasks[0].id.clone();
    let old: Vec<String> = r.turn.iter().chain(&r.side).map(|q| q.id.clone()).collect();
    let n = seen.lock().unwrap().len();
    let s = e.act(|r| r.steer(&id, &tid, PICKUP, None, true)).unwrap();
    let r = until("begun again", &e, &id, |r| {
        r.turn.iter().chain(&r.side).any(|q| q.kind == Kind::Work && !q.dropped && !old.contains(&q.id))
    })
    .await;
    let new = r.turn.iter().chain(&r.side).find(|q| q.kind == Kind::Work && !q.dropped).unwrap();
    assert!(new.prompt.contains(PICKUP));
    let went = &r.tasks[0].steers.iter().find(|x| x.id == s).unwrap().reached;
    let went = went.iter().find(|x| x.turn == new.id).expect("it is known which request has it");
    assert!(went.back.is_none() && !went.lost, "and that this one is not answered yet");
    assert!(r.tasks[0].goals.iter().all(|g| g.errors == 0), "it is no fault of his");
    let told = r.messages.iter().find(|m| m.text.contains("أوقفنا دور")).expect("he is told what stopping means");
    assert!(told.text.contains("ما عندنا تأكيد"), "and that the service itself may not have stopped");
    let r = until("done", &e, &id, over).await;
    let l = seen.lock().unwrap().clone();
    let bare = l[n..].iter().filter(|x| !x.1.contains(PICKUP) && x.1.contains("دورك الآن هذا الهدف وحده")).count();
    assert_eq!(bare, 0, "no work without his words was taken in after he stopped them");
    assert_eq!(r.messages.iter().filter(|m| m.text == PICKUP).count(), 1);
    drop(e);
    away(&d);
}
/// It can be taken back until a request has it, and what cannot be is refused with the reason.
#[tokio::test(flavor = "multi_thread")]
async fn taking_it_back_and_what_is_refused() {
    let Some(m) = Members::open() else { return };
    let d = dir("steer-back");
    let (e, seen, id) = begin(&d, &m, 60).await;
    let r = until("planned", &e, &id, |r| runs(r, Kind::Plan)).await;
    let tid = r.tasks[0].id.clone();
    let count = r.tasks[0].reqs.iter().flatten().count();
    let s = e.act(|r| r.steer(&id, &tid, PICKUP, None, false)).unwrap();
    e.act(|r| r.unsteer(&id, &tid, &s)).unwrap();
    let r = room(&e, &id);
    assert_eq!((stage(&e, &id, &s), r.tasks[0].notes.len()), (Stage::Dropped, 0));
    assert_eq!(r.tasks[0].reqs.iter().flatten().count(), count);
    for bad in ["  ", &"ط".repeat(LONGEST + 1)] {
        assert!(e.act(|r| r.steer(&id, &tid, bad, None, false)).is_err(), "never cut short without a word");
    }
    until("done", &e, &id, over).await;
    assert!(!seen.lock().unwrap().iter().any(|x| x.1.contains(PICKUP)));
    assert!(e.act(|r| r.steer(&id, &tid, "بعد النهاية", None, false)).is_err());
    assert!(e.act(|r| r.unsteer(&id, &tid, &s)).is_err());
    drop(e);
    away(&d);
}
/// The app is closed right after he said it. It is there once when it opens again, and is sent.
#[tokio::test(flavor = "multi_thread")]
async fn it_outlives_the_app_and_is_never_there_twice() {
    let Some(m) = Members::open() else { return };
    let d = dir("steer-close");
    let (e, _, id) = begin(&d, &m, 200).await;
    let r = until("planned", &e, &id, |r| runs(r, Kind::Plan)).await;
    let tid = r.tasks[0].id.clone();
    let s = e.act(|r| r.steer(&id, &tid, PICKUP, None, false)).unwrap();
    e.close().await;
    drop(e);
    let (w, seen) = (Arc::new(World::default()), Seen::default());
    *w.answer.lock().unwrap() = Some(m.answer(Duration::from_millis(5), seen.clone()));
    let e = common::engine(&d, w, &Who::MEMBERS).await;
    e.act(|r| {
        r.can.try_pages = false;
        r.set_study(false);
    });
    let r = room(&e, &id);
    assert_eq!((r.tasks[0].steers.len(), r.tasks[0].notes.len()), (1, 1));
    assert_eq!(r.messages.iter().filter(|m| m.text == PICKUP).count(), 1);
    if r.tasks[0].status == TaskState::Paused {
        let _ = e.act(|r| r.act(&id, &tid, batriq_engine::TaskAct::Resume));
    }
    until("done", &e, &id, over).await;
    assert_eq!(stage(&e, &id, &s), Stage::Answered);
    drop(e);
    away(&d);
}
/// He stops one who has just saved an order: nothing saves it a second time by itself, and he is told what ran.
#[tokio::test(flavor = "multi_thread")]
async fn a_command_that_saved_an_order_is_not_run_again_by_itself() {
    let Some(m) = Members::open() else { return };
    let d = dir("steer-order");
    let (w, seen) = (Arc::new(World::default()), Seen::default());
    let own = m.answer(Duration::from_millis(5), seen.clone());
    let orders = d.join("orders.txt");
    let (book, saved) = (orders.clone(), Arc::new(Mutex::new(0)));
    let n = saved.clone();
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        let (soon, ear, stop) = (own(a), a.ear.clone(), a.stop.clone());
        let mine = a.who == Who::Claude && a.prompt.contains("دورك الآن هذا الهدف وحده") && *n.lock().unwrap() == 0;
        let (book, n) = (book.clone(), n.clone());
        Box::pin(async move {
            if mine {
                *n.lock().unwrap() += 1;
                let old = std::fs::read_to_string(&book).unwrap_or_default();
                std::fs::write(&book, format!("{old}order 1\n")).unwrap();
                let line = serde_json::json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "c1", "name": "Bash", "input": { "command": "node save-order.mjs 1" } }] } });
                ear.expect("it is listened to")(&line.to_string());
                tokio::select! { _ = stop.cancelled() => {}, _ = tokio::time::sleep(Duration::from_secs(20)) => {} }
            }
            soon.await
        })
    }));
    *w.picture.lock().unwrap() =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png")).ok();
    let e = common::engine(&d, w, &Who::MEMBERS).await;
    e.act(|r| {
        r.can.try_pages = false;
        r.set_study(false);
    });
    let new = NewRoom { title: "مقهى".into(), team: vec![Who::Claude, Who::Gemini], ..Default::default() };
    let id = e.act(|r| r.create(new)).unwrap();
    let text = "صفحة لمقهى النخلة فيها قائمة وطلب".into();
    e.act(|r| r.add_task(&id, NewTask { text, solo: true, ..Default::default() })).unwrap();
    until("an order is saved", &e, &id, |_| orders.exists()).await;
    tokio::time::sleep(Duration::from_millis(60)).await;
    let tid = room(&e, &id).tasks[0].id.clone();
    let s = e.act(|r| r.steer(&id, &tid, PICKUP, None, true)).unwrap();
    let r = until("held", &e, &id, |r| r.tasks[0].status == TaskState::Paused && r.turn.is_none()).await;
    assert!(r.tasks[0].why.contains("save-order.mjs"), "he is told what had run: {}", r.tasks[0].why);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let r = room(&e, &id);
    assert!(r.tasks[0].status == TaskState::Paused && r.side.is_empty(), "nothing goes on without him");
    assert_eq!(std::fs::read_to_string(&orders).unwrap(), "order 1\n");
    // he looked, and lets them go on: his words are still there
    e.act(|r| r.act(&id, &tid, batriq_engine::TaskAct::Resume)).unwrap();
    until("done", &e, &id, over).await;
    assert_eq!(stage(&e, &id, &s), Stage::Answered);
    assert_eq!(std::fs::read_to_string(&orders).unwrap(), "order 1\n", "saved once");
    drop(e);
    away(&d);
}
/// Several things said at once while they work: each is kept once, in its order, and all of them reach the work.
#[tokio::test(flavor = "multi_thread")]
async fn many_words_at_once_are_all_kept_in_order() {
    let Some(m) = Members::open() else { return };
    let d = dir("steer-many");
    let (e, seen, id) = begin(&d, &m, 60).await;
    let r = until("planned", &e, &id, |r| runs(r, Kind::Plan)).await;
    let tid = r.tasks[0].id.clone();
    let said: Vec<String> = (1..=8).map(|n| format!("تعديل رقم {n} على شكل القائمة")).collect();
    for s in &said {
        e.act(|r| r.steer(&id, &tid, s, None, false)).unwrap();
    }
    let r = until("done", &e, &id, over).await;
    let kept: Vec<String> = r.messages.iter().filter(|m| said.contains(&m.text)).map(|m| m.text.clone()).collect();
    assert_eq!(kept, said);
    let l = seen.lock().unwrap().clone();
    let last = l.iter().rev().find(|x| x.1.contains("دورك الآن هذا الهدف وحده")).expect("work");
    let at: Vec<usize> =
        said.iter().map(|s| last.1.find(s.as_str()).expect("each of them is in the request")).collect();
    assert!(at.is_sorted(), "in the order he said them");
    drop(e);
    away(&d);
}
