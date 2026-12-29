//! What every request used, and the limits: several at once never pass a small one, the reason is told, and they go on when he raises it.
mod common;
use batriq_core::link::{Caps, Link, Maker, Reach};
use batriq_core::model::{Kind, Room, Spent, TaskState, Who};
use batriq_core::usage::{Budget, Cap, Pace, Sum};
use batriq_core::when::{begins_next, now_ms};
use batriq_engine::{NewRoom, NewTask};
use batriq_runtime::Engine;
use common::{Members, World, away, dir};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Seen = Arc<Mutex<Vec<(Who, String)>>>;
/// The made-up members, who say what they used, and take a little time so that several are at work together.
async fn begin(d: &Path, m: &Members) -> (Engine, Arc<World>, Seen) {
    let (w, seen) = (Arc::new(World::default()), Seen::default());
    let whole = m.answer(Duration::from_millis(40), seen.clone());
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        let r = whole(a);
        Box::pin(async move {
            let spent = Spent { read: Some(1000.0), wrote: Some(100.0), again: Some(400.0), ..Default::default() };
            r.await.map(|r| batriq_engine::Reply { spent: Some(spent), ..r })
        })
    }));
    let e = common::engine(d, w.clone(), &Who::MEMBERS).await;
    e.act(|r| r.can.try_pages = false);
    (e, w, seen)
}
fn room(e: &Engine, title: &str) -> String {
    let new = NewRoom { title: title.into(), team: Who::MEMBERS.to_vec(), ..Default::default() };
    e.act(|r| r.create(new)).unwrap()
}
fn ask(e: &Engine, id: &str, pace: Pace) {
    let t = NewTask {
        text: "صفحة لمقهى النخلة فيها قائمة".into(), solo: true, pace, ..Default::default()
    };
    e.act(|r| r.add_task(id, t)).unwrap();
}
async fn until(what: &str, e: &Engine, id: &str, f: impl Fn(&Room) -> bool) -> Room {
    let end = Instant::now() + Duration::from_secs(40);
    loop {
        let r = e.see(|r| r.get(id).unwrap().clone());
        if f(&r) {
            return r;
        }
        let t = r.tasks.last().map(|t| (t.status, t.why.clone(), t.turns));
        assert!(Instant::now() < end, "never {what}: {t:?}");
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
}
fn is(r: &Room, l: &[TaskState]) -> bool {
    r.turn.is_none() && r.side.is_empty() && l.contains(&r.tasks.last().unwrap().status)
}
const OVER: [TaskState; 2] = [TaskState::Done, TaskState::Attention];
const STOPPED: [TaskState; 1] = [TaskState::Paused];
fn day(asks: u32) -> Budget {
    Budget { day: Cap { asks: Some(asks), ..Default::default() }, ..Default::default() }
}

#[tokio::test(flavor = "multi_thread")]
async fn several_at_once_do_not_pass_a_small_limit_and_he_is_told_why() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("budget");
    let (e, _w, seen) = begin(&d, &m).await;
    let n = || seen.lock().unwrap().len();
    // two projects at once, and seven requests for all of them today
    e.act(|r| r.set_budget(day(7)));
    let (a, b) = (room(&e, "أ"), room(&e, "ب"));
    ask(&e, &a, Pace::Usual);
    ask(&e, &b, Pace::Usual);
    let ra = until("a stops", &e, &a, |r| is(r, &STOPPED)).await;
    let rb = until("b stops", &e, &b, |r| is(r, &STOPPED)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(n(), 7, "not one more");
    let midnight = begins_next(now_ms(), "day");
    for t in [&ra.tasks[0], &rb.tasks[0]] {
        assert!(t.why.starts_with("اكتملت ميزانية اليوم من الطلبات: 7 من 7."), "{}", t.why);
        assert_eq!(t.resume_at, Some(midnight), "it is counted anew tomorrow");
        assert_eq!(t.errors, 0, "nobody did anything wrong");
    }
    // a question is not sent either, and it is not lost
    e.act(|r| r.send(&a, "وش رأيكم باللون؟", &[Who::Claude], None)).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(n(), 7);
    let r = e.see(|r| r.get(&a).unwrap().clone());
    assert_eq!(r.chat.len(), 1);
    assert!(r.messages.iter().any(|m| m.text.contains("اكتملت ميزانية اليوم")));

    // he raises it: they go on where they were, and the question is answered
    e.act(|r| r.set_budget(Budget::default()));
    let r = until("a is over", &e, &a, |r| is(r, &OVER) && r.chat.is_empty()).await;
    until("b is over", &e, &b, |r| is(r, &OVER)).await;
    assert!(r.tasks[0].turns > 3);

    // what was counted is what was sent
    let (sum, own) = e.see(|r| (Sum::of(r.used.between("", None)), Sum::of(r.used.of_room(&a))));
    let mut drawn = 0;
    for id in [&a, &b] {
        let r = e.see(|r| r.get(id).unwrap().clone());
        drawn += r.tasks[0].clock.iter().flatten().filter(|c| c.k == Some(Kind::Draw)).count() as u32;
    }
    assert_eq!(sum.asks as usize, n() + drawn as usize);
    assert!(own.asks < sum.asks && own.asks > 0);
    assert_eq!((sum.told, sum.failed), (sum.asks - drawn, drawn), "nothing draws here, and that is counted too");
    assert_eq!(sum.read, f64::from(sum.told) * 1000.0);
    assert!(sum.ms >= i64::from(sum.told) * 30 && sum.cost.is_none(), "no price is made up");

    // a limit of the project itself waits for him, not for the clock
    let c = Cap { asks: Some(own.asks + 2), ..Default::default() };
    e.act(|r| r.set_room_budget(&a, c)).unwrap();
    let (before, all) = (n(), sum.asks);
    ask(&e, &a, Pace::Usual);
    let r = until("a stops again", &e, &a, |r| r.tasks.len() == 2 && is(r, &STOPPED)).await;
    assert_eq!(n(), before + 2);
    assert!(
        r.tasks[1].why.starts_with("اكتملت ميزانية المشروع من الطلبات:") && r.tasks[1].resume_at.is_none(),
        "{}",
        r.tasks[1].why
    );
    // the study of skills, and anything outside a project, asks too
    e.act(|r| r.set_budget(day(1)));
    assert!(e.see(batriq_engine::Rooms::full_now).is_some());

    // it is all there after the app is closed
    assert!(e.close().await);
    drop(e);
    let (e, _w, _) = begin(&d, &m).await;
    assert_eq!(e.see(|r| Sum::of(r.used.between("", None))).asks, all + 2);
    assert_eq!(e.see(|r| (r.set.budget.day.asks, r.get(&a).unwrap().budget.asks)), (Some(1), Some(own.asks + 2)));
    assert!(e.close().await);
    drop(e);
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_way_of_working_changes_what_is_sent_and_the_next_one_can_be_guessed() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("pace");
    let (e, w, _) = begin(&d, &m).await;
    // how hard each was asked to think
    let hard: Arc<Mutex<Vec<Option<String>>>> = Arc::default();
    let (h, whole) = (hard.clone(), w.answer.lock().unwrap().clone().unwrap());
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        h.lock().unwrap().push(a.effort.clone());
        whole(a)
    }));
    let mut turns = vec![];
    for (i, pace) in [Pace::Usual, Pace::Saver, Pace::Best].into_iter().enumerate() {
        let id = room(&e, &format!("مشروع {i}"));
        hard.lock().unwrap().clear();
        ask(&e, &id, pace);
        let t = until("the end", &e, &id, |r| is(r, &OVER)).await.tasks[0].clone();
        assert_eq!(t.pace, pace);
        let l = std::mem::take(&mut *hard.lock().unwrap());
        let high = l.iter().filter(|x| x.as_deref() == Some("high")).count();
        let of = |k: Kind| t.clock.iter().flatten().filter(|c| c.k == Some(k)).count();
        turns.push((t.turns, high, of(Kind::Opinion), of(Kind::Review), of(Kind::Check)));
        assert!(
            t.goals.iter().filter(|g| !g.image()).all(|g| g.checked_by.is_some() && g.checked_by != g.by),
            "always checked"
        );
    }
    let [usual, saver, best] = turns[..] else { panic!() };
    assert!(saver.0 < usual.0, "{turns:?}");
    assert_eq!((saver.2, saver.3), (1, 1), "one view and one reviewer: {turns:?}");
    assert!(best.1 > usual.1 && saver.1 <= usual.1, "{turns:?}");
    assert!(saver.4 >= usual.4, "what checks the work stays: {turns:?}");
    // one of each says nothing yet
    assert_eq!(e.see(|r| r.expects(Pace::Saver, "")), None);
    for i in 0..2 {
        let id = room(&e, &format!("آخر {i}"));
        ask(&e, &id, Pace::Saver);
        until("the end", &e, &id, |r| is(r, &OVER)).await;
    }
    let g = e.see(|r| r.expects(Pace::Saver, "")).unwrap();
    assert!(g.from == 3 && g.asks.0 > 3 && g.asks.0 <= g.asks.1 && g.ms.1 > 0 && g.cost.is_none(), "{g:?}");
    // enough was checked to say who does it well, and nothing beside the subscriptions is there to offer
    let l = e.see(batriq_engine::Rooms::fits);
    assert!(
        l.iter().any(|f| f.by.is_some() && f.all > 0) && e.see(batriq_engine::Rooms::cheapest_that_fits).is_none(),
        "{l:?}"
    );
    assert!(e.close().await);
    drop(e);
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn several_that_cost_money_do_not_pass_the_amount_together() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("cost");
    let (e, w, _) = begin(&d, &m).await;
    // a service with a price: each answer takes ten cents of tokens written
    let whole = w.answer.lock().unwrap().clone().unwrap();
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        assert!(a.served.is_some(), "they all go to the service");
        let r = whole(a);
        Box::pin(async move {
            let spent = Spent {
                read: Some(1.0),
                wrote: Some(2000.0),
                cost: Some(0.10),
                models: vec!["big".into()],
                ..Default::default()
            };
            r.await.map(|r| batriq_engine::Reply { spent: Some(spent), ..r })
        })
    }));
    let caps = Caps { price_in: Some(0.0), price_out: Some(50.0), ..Default::default() };
    let url = "https://models.example.com/v1".to_string();
    let x =
        Link {
            maker: Maker::Custom, name: "حساب العمل".into(), url, model: "big".into(), caps, ..Default::default()
        };
    let x = e.act(|r| r.keep_link(x)).unwrap();
    e.act(|r| {
        r.link_said(&x, Caps { price_in: Some(0.0), price_out: Some(50.0), ok: Some(true), ..Default::default() })
    });
    for m in Who::MEMBERS {
        e.act(|r| r.set_seat(m, Some(&x))).unwrap();
    }
    let month = Cap { cost: Some(0.55), ..Default::default() };
    e.act(|r| r.set_budget(Budget { month, ..Default::default() }));
    let l = [room(&e, "أ"), room(&e, "ب"), room(&e, "ج")];
    for id in &l {
        e.act(|r| r.set_reach(id, Reach::Wide)).unwrap();
        ask(&e, id, Pace::Usual);
    }
    for id in &l {
        // one that waited for the others looks again by itself, every 20 seconds; here it is asked to
        let last = "ما بقي في ميزانية الشهر ما يكفي لطلب جديد: 0.50 من 0.55 دولار.";
        until("a stop", &e, id, |r| {
            if is(r, &STOPPED) && !r.tasks[0].why.starts_with(last) {
                assert!(r.tasks[0].why.starts_with("طلب ثانٍ شغال الآن"), "{}", r.tasks[0].why);
                let same = e.see(|r| r.set.budget.clone());
                e.act(|r| r.set_budget(same));
            }
            is(r, &STOPPED) && r.tasks[0].why.starts_with(last)
        })
        .await;
    }
    assert_eq!(w.sent_out.lock().unwrap().len(), 5, "a sixth would have passed it");
    assert!(e.close().await);
    drop(e);
    away(&d);
}
