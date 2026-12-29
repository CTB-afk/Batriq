//! A fault planted in a sample is caught by the project's own tests, keeps it from being called ready, and lets it through once it is mended.
mod common;
use batriq_core::model::{GateItem, Room, TaskState, Who};
use batriq_engine::{NewRoom, NewTask, TaskAct};
use batriq_runtime::Engine;
use batriq_system::suites::suites_of;
use common::{Members, World, away, dir};
use std::sync::Arc;
use std::time::{Duration, Instant};

const TEST: &str = "const t=require('node:test'),a=require('node:assert'),fs=require('fs');t('the tax is counted',()=>a.equal(fs.readFileSync('price.txt','utf8').trim(),'11.5'));";
async fn until(what: &str, e: &Engine, id: &str, f: impl Fn(&Room) -> bool) -> Room {
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let r = e.see(|r| r.get(id).unwrap().clone());
        if f(&r) {
            return r;
        }
        let t = r.tasks.last();
        assert!(Instant::now() < end, "never {what}: {:?}", t.map(|t| (t.status, &t.why, &t.gate, &t.tested)));
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
}
fn at_the_door(r: &Room) -> GateItem {
    let g = r.tasks.last().unwrap().gate.as_ref().unwrap();
    g.items.iter().find(|i| i.key == "tests").unwrap().clone()
}
#[tokio::test(flavor = "multi_thread")]
async fn a_failing_test_keeps_the_project_and_its_repair_lets_it_go() {
    let Some(members) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("lab");
    let folder = d.join("مشروع المقهى");
    std::fs::create_dir_all(&folder).unwrap();
    let put = |f: &str, t: &str| std::fs::write(folder.join(f), t).unwrap();
    put("package.json", r#"{"scripts":{"test":"node --test"}}"#);
    put("price.test.js", TEST);
    put("price.txt", "10");
    if suites_of(&folder).list[0].missing.is_some() {
        return;
    }
    let w = World::default();
    *w.answer.lock().unwrap() = Some(members.answer(Duration::from_millis(5), Default::default()));
    *w.picture.lock().unwrap() =
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png")).ok();
    let e = common::engine(&d, Arc::new(w), &Who::MEMBERS).await;
    e.act(|r| r.can.try_pages = false);
    let new = NewRoom {
        title: "مقهى".into(),
        team: Who::MEMBERS.to_vec(),
        folder: Some(folder.display().to_string()),
        ..Default::default()
    };
    let id = e.act(|r| r.create(new)).unwrap();
    let ask = || NewTask {
        text: "صفحة لمقهى النخلة فيها صورة وقائمة".into(), solo: true, ..Default::default()
    };
    let over =
        |r: &Room| r.turn.is_none() && matches!(r.tasks.last().unwrap().status, TaskState::Done | TaskState::Attention);

    // not allowed: nothing of the project runs, and it is not called ready
    e.act(|r| r.add_task(&id, ask())).unwrap();
    let r = until("the end", &e, &id, over).await;
    let i = at_the_door(&r);
    assert!(r.tasks[0].status == TaskState::Attention && i.ok == Some(false) && i.note.contains("إذنك"), "{i:?}");
    assert!(r.tasks[0].tested.is_none());
    assert!(e.act(|r| r.test_now(&id)).is_err(), "nobody runs them before he allows it");

    // allowed: they run at once, and the fault is caught
    e.act(|r| r.allow_tests(&id, true)).unwrap();
    let r = until("a test that failed", &e, &id, |r| over(r) && r.tasks[0].tested.is_some()).await;
    let i = at_the_door(&r);
    assert!(r.tasks[0].status == TaskState::Attention && i.ok == Some(false), "{i:?}");
    assert!(i.list[0].contains("npm test: فشل 1 من 1") && i.list[0].contains("11.5"), "{i:?}");

    // mended: the same test passes and only then it is ready
    put("price.txt", "11.5");
    e.act(|r| r.test_now(&id)).unwrap();
    let r = until("ready", &e, &id, |r| over(r) && r.tasks[0].status == TaskState::Done).await;
    assert_eq!(at_the_door(&r).ok, Some(true));

    // the fault again, now allowed from the start: they are sent to mend it, and it stays with him when they cannot
    put("price.txt", "10");
    e.act(|r| r.add_task(&id, ask())).unwrap();
    let r = until("the end of the second", &e, &id, |r| r.tasks.len() == 2 && over(r)).await;
    let t = r.tasks.last().unwrap();
    assert!(
        t.goals.iter().any(|g| g.title.contains("إصلاح ما كشفته اختبارات المشروع")),
        "{:?}",
        t.goals.iter().map(|g| &g.title).collect::<Vec<_>>()
    );
    assert!(t.goals.iter().all(|g| g.path() != "price.test.js"), "the test itself is not what is mended");
    assert!(t.status == TaskState::Attention && t.round > 0 && at_the_door(&r).ok == Some(false));
    assert!(t.slips.iter().any(|s| s.kind == "tests" && !s.solved), "{:?}", t.slips);

    // another command is another yes
    put("package.json", r#"{"scripts":{"test":"node --test && node other.js"}}"#);
    let s = e.see(|r| r.view(&id)).unwrap().tests.unwrap();
    assert!(!s.on && s.changed && s.can, "{s:?}");
    let task = t.id.clone();
    e.act(|r| r.act(&id, &task, TaskAct::Untested)).unwrap();
    let r = until("taken without it", &e, &id, over).await;
    assert!(r.tasks[1].status == TaskState::Done && at_the_door(&r).ok.is_none(), "{:?}", at_the_door(&r));
    assert!(e.close().await);
    drop(e);
    away(&d);
}
