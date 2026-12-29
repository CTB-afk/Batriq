//! What comes back unusable: only what is wrong is asked for again, the same request never goes out twice for the same fault,
//! somebody else takes it over, and what arrives late from before that changes nothing.
mod common;
use batriq_core::model::{Kind, Room, TaskState, Who};
use batriq_core::text::len;
use batriq_engine::{NewRoom, NewTask, TaskAct};
use batriq_runtime::Engine;
use common::{Answer, Members, World, away, dir, reply};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LEAD: &str = "أنت قائد هذا الطلب";
const MEND: &str = "أصلح هذه المواضع وحدها";
type Seen = Arc<Mutex<Vec<(Who, String)>>>;
type Bend = Arc<dyn Fn(Who, &str, String) -> String + Send + Sync>;

/// The made-up members, with some of their answers spoiled on the way.
fn bent(m: &Members, seen: &Seen, bend: Bend) -> Answer {
    let own = m.answer(Duration::from_millis(3), Seen::default());
    let seen = seen.clone();
    Arc::new(move |a| {
        let (who, text, soon, bend, seen) = (a.who, a.prompt.clone(), own(a), bend.clone(), seen.clone());
        Box::pin(async move {
            let r = soon.await?;
            seen.lock().unwrap().push((who, text.clone()));
            reply(bend(who, &text, r.text))
        })
    })
}
async fn begin(d: &Path, m: &Members, team: &[Who], bend: Bend) -> (Engine, Seen, String) {
    let (w, seen) = (Arc::new(World::default()), Seen::default());
    *w.answer.lock().unwrap() = Some(bent(m, &seen, bend));
    *w.picture.lock().unwrap() =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png")).ok();
    let e = common::engine(d, w, team).await;
    e.act(|r| {
        r.can.try_pages = false;
        r.set_study(false);
    });
    let id = e.act(|r| r.create(NewRoom { title: "مقهى".into(), team: team.to_vec(), ..Default::default() })).unwrap();
    let text = "صفحة لمقهى النخلة فيها قائمة وطلب".into();
    e.act(|r| r.add_task(&id, NewTask { text, solo: true, ..Default::default() })).unwrap();
    (e, seen, id)
}
async fn until(e: &Engine, id: &str, f: impl Fn(&Room) -> bool) -> Room {
    let end = Instant::now() + Duration::from_secs(40);
    loop {
        let r = e.see(|r| r.get(id).unwrap().clone());
        if f(&r) {
            return r;
        }
        let t = &r.tasks[0];
        let said: Vec<&str> = r.messages.iter().rev().take(8).map(|m| batriq_core::text::head(&m.text, 200)).collect();
        assert!(Instant::now() < end, "never: {:?} {} {said:#?}", t.status, t.why);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}
fn over(r: &Room) -> bool {
    r.turn.is_none() && r.side.is_empty() && matches!(r.tasks[0].status, TaskState::Done | TaskState::Attention)
}
fn stopped(r: &Room) -> bool {
    r.turn.is_none() && r.side.is_empty() && r.tasks[0].status == TaskState::Paused
}
fn plans(seen: &Seen) -> Vec<(Who, String)> {
    let l = seen.lock().unwrap();
    l.iter().filter(|x| x.1.contains(LEAD) || x.1.contains(MEND) || x.1.contains("شكله لا يُقرأ")).cloned().collect()
}
/// The plan with a second goal nobody may write, whatever else is in it.
fn spoiled(s: &str) -> String {
    let mut v: Value = serde_json::from_str(s).unwrap();
    v["goals"].as_array_mut().unwrap().push(
        json!({ "member": "claude", "title": "إعدادات الخادم", "type": "file", "file": "config/.env", "check": ["موجود"], "covers": [1] }),
    );
    v.to_string()
}

/// Without its pictures: he is alone, and draws nothing.
fn drawn_by_nobody(s: &str) -> String {
    let Ok(mut v) = serde_json::from_str::<Value>(s) else { return s.into() };
    if let Some(l) = v["goals"].as_array_mut() {
        l.retain(|g| g["type"] != "image");
        return v.to_string();
    }
    s.into()
}

/// One goal of the plan cannot be used: that goal is asked for by its number and field, the rest is kept, and nobody plans again.
#[tokio::test(flavor = "multi_thread")]
async fn one_bad_goal_costs_one_short_question() {
    let Some(m) = Members::open() else { return };
    let d = dir("stuck-one");
    let good = Arc::new(Mutex::new(String::new()));
    let kept = good.clone();
    let bend: Bend = Arc::new(move |_, q, r| {
        if q.contains(MEND) {
            return kept.lock().unwrap().clone();
        }
        if q.contains(LEAD) {
            *kept.lock().unwrap() = r.clone();
            return spoiled(&r);
        }
        r
    });
    let (e, seen, id) = begin(&d, &m, &Who::MEMBERS, bend).await;
    let r = until(&e, &id, over).await;
    let l = plans(&seen);
    assert_eq!(l.len(), 2, "one plan and one repair");
    assert_eq!(l[0].0, l[1].0, "by the same member");
    let whole: Value = serde_json::from_str(&good.lock().unwrap()).unwrap();
    let n = whole["goals"].as_array().unwrap().len();
    assert!(l[1].1.contains(&format!("الهدف {}", n + 1)) && l[1].1.contains("config/.env"), "{}", l[1].1);
    assert!(len(&l[1].1) * 2 < len(&l[0].1), "{} beside {}", len(&l[1].1), len(&l[0].1));
    // one of them says the same as another on purpose, and is left out in every plan
    let once = whole["goals"].as_array().unwrap().iter().filter(|g| g["why"] != "مكرر");
    let files: Vec<&str> = once.filter_map(|g| g["file"].as_str()).collect();
    for f in files {
        assert!(r.tasks[0].goals.iter().any(|g| g.path() == f), "{f} stays as he planned it");
    }
    let covered = |id: u32| r.tasks[0].goals.iter().any(|g| g.covers.contains(&id));
    let reqs: Vec<u32> = r.tasks[0].reqs.iter().flatten().map(|q| q.id).collect();
    assert!(reqs.iter().any(|id| covered(*id)), "what they cover was looked at again: {reqs:?}");
    drop(e);
    away(&d);
}
/// The same fault comes back: the rest of the plan is used, what was left out is told, and nothing is asked a third time.
#[tokio::test(flavor = "multi_thread")]
async fn the_same_fault_twice_is_not_asked_a_third_time() {
    let Some(m) = Members::open() else { return };
    let d = dir("stuck-same");
    let last = Arc::new(Mutex::new(String::new()));
    let kept = last.clone();
    let bend: Bend = Arc::new(move |_, q, r| {
        if q.contains(MEND) {
            return kept.lock().unwrap().clone();
        }
        if q.contains(LEAD) {
            *kept.lock().unwrap() = spoiled(&r);
            return spoiled(&r);
        }
        r
    });
    let (e, seen, id) = begin(&d, &m, &Who::MEMBERS, bend).await;
    let r = until(&e, &id, over).await;
    assert_eq!(plans(&seen).len(), 2);
    assert!(r.tasks[0].goals.iter().all(|g| g.path() != "config/.env"));
    assert!(
        r.messages.iter().any(|m| m.text.contains("config/.env") && m.from == Some(Who::App)),
        "he is told what was left out"
    );
    drop(e);
    away(&d);
}
/// The answer stops in the middle: he is told that, and asked for a shorter one, not for the same again.
#[tokio::test(flavor = "multi_thread")]
async fn an_answer_cut_short_is_asked_for_shorter() {
    let Some(m) = Members::open() else { return };
    let d = dir("stuck-cut");
    let n = Arc::new(Mutex::new(0));
    let bend: Bend = Arc::new(move |_, q, r| {
        let mut n = n.lock().unwrap();
        if q.contains(LEAD) && *n == 0 {
            *n += 1;
            return batriq_core::text::head(&r, len(&r) / 2).into();
        }
        r
    });
    let (e, seen, id) = begin(&d, &m, &Who::MEMBERS, bend).await;
    until(&e, &id, over).await;
    let l = plans(&seen);
    assert_eq!(l.len(), 2);
    assert!(!l[0].1.contains("انقطع ردك") && l[1].1.contains("انقطع ردك"));
    drop(e);
    away(&d);
}
/// He cannot do it: a mate takes over with what the first one learned to avoid, and what the first one had finished stays.
#[tokio::test(flavor = "multi_thread")]
async fn after_two_tries_a_mate_takes_over() {
    let Some(m) = Members::open() else { return };
    let d = dir("stuck-mate");
    let first: Arc<Mutex<Option<Who>>> = Arc::default();
    let bend: Bend = Arc::new(move |who, q, r| {
        let mut f = first.lock().unwrap();
        if q.contains(LEAD) && *f.get_or_insert(who) == who { "ما عندي خطة الآن.".into() } else { r }
    });
    let (e, seen, id) = begin(&d, &m, &Who::MEMBERS, bend).await;
    let r = until(&e, &id, over).await;
    let l = plans(&seen);
    assert_eq!(l.len(), 3, "{:?}", l.iter().map(|x| x.0).collect::<Vec<_>>());
    assert!(l[0].0 == l[1].0 && l[2].0 != l[0].0);
    assert!(r.messages.iter().any(|m| m.text.contains("فيكمل")), "why it changed hands is told");
    assert_eq!(r.messages.iter().filter(|m| m.text.starts_with("تعثّر دور") && m.text.contains("الخطة")).count(), 2);
    drop(e);
    away(&d);
}
/// Alone, with the same fault again and again: it stops after the second time instead of paying for a third, and he can go on from there.
#[tokio::test(flavor = "multi_thread")]
async fn alone_it_stops_at_the_second_same_fault() {
    let Some(m) = Members::open() else { return };
    let d = dir("stuck-alone");
    let heals = Arc::new(Mutex::new(false));
    let on = heals.clone();
    let bend: Bend = Arc::new(move |_, q, r| {
        if (q.contains(LEAD) || q.contains("شكله لا يُقرأ")) && !*on.lock().unwrap() {
            "ما عندي خطة الآن.".into()
        } else {
            drawn_by_nobody(&r)
        }
    });
    let (e, seen, id) = begin(&d, &m, &[Who::Claude], bend).await;
    let r = until(&e, &id, stopped).await;
    assert_eq!(plans(&seen).len(), 2, "the third would have been the second again");
    let t = &r.tasks[0];
    assert!(t.why.contains("مرتين"), "{}", t.why);
    // a reply that comes in now for a turn that is over is not taken
    let n = r.messages.len();
    assert!(e.reply(&id, "gone", "{}").await.is_err());
    assert_eq!(e.see(|r| r.get(&id).unwrap().messages.len()), n);
    *heals.lock().unwrap() = true;
    e.act(|r| r.act(&id, &t.id, TaskAct::Resume)).unwrap();
    until(&e, &id, over).await;
    drop(e);
    away(&d);
}
/// Who was relieved answers after all: his words change nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_late_answer_from_before_changes_nothing() {
    let Some(m) = Members::open() else { return };
    let d = dir("stuck-late");
    let (e, _, id) = begin(&d, &m, &Who::MEMBERS, Arc::new(|_, _, r| r)).await;
    let r = until(&e, &id, |r| r.turn.as_ref().is_some_and(|q| q.kind == Kind::Plan)).await;
    let old = r.turn.unwrap();
    let r = until(&e, &id, over).await;
    let (n, files) = (r.messages.len(), r.made.len());
    e.act(|r| {
        let text = r#"{"summary":"قديم","goals":[{"title":"قديم","file":"old.html","check":["قديم"]}]}"#;
        r.asked(&old.id, Ok(batriq_engine::Reply { text: text.into(), windows: vec![], spent: Default::default() }));
    });
    let r = e.see(|r| r.get(&id).unwrap().clone());
    assert_eq!((r.messages.len(), r.made.len()), (n, files));
    assert!(r.tasks[0].goals.iter().all(|g| g.path() != "old.html"));
    drop(e);
    away(&d);
}
