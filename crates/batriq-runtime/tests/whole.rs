//! The runtime as a whole: a project from the request to the end with made-up members, closed in the middle and opened again,
//! saved, copied, removed and brought back. No subscription is used.
mod common;
use batriq_core::model::{GoalState, Room, TaskState, Who};
use batriq_engine::{NewRoom, NewTask, TaskAct};
use batriq_runtime::{Engine, Event};
use batriq_system::usage::Usage;
use common::{Members, World, away, dir};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ALL: [Who; 3] = Who::MEMBERS;
/// Without a browser to try the pages in: that has tests of its own.
async fn engine(d: &Path, w: Arc<World>, team: &[Who]) -> Engine {
    let e = common::engine(d, w, team).await;
    e.act(|r| r.can.try_pages = false);
    e
}
type Seen = Arc<Mutex<Vec<(Who, String)>>>;
fn world(m: &Members, wait: u64, seen: &Seen) -> Arc<World> {
    let w = World::default();
    *w.answer.lock().unwrap() = Some(m.answer(Duration::from_millis(wait), seen.clone()));
    *w.picture.lock().unwrap() =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png")).ok();
    Arc::new(w)
}
fn room(e: &Engine, folder: Option<String>) -> String {
    e.act(|r| r.create(NewRoom { title: "مقهى".into(), team: ALL.to_vec(), folder, ..Default::default() })).unwrap()
}
fn task(e: &Engine, id: &str) {
    e.act(|r| {
        r.add_task(
            id,
            NewTask {
                text: "صفحة لمقهى النخلة فيها صورة وقائمة".into(), solo: true, ..Default::default()
            },
        )
    })
    .unwrap();
}
fn get(e: &Engine, id: &str) -> Room {
    e.see(|r| r.get(id).unwrap().clone())
}
async fn until(what: &str, e: &Engine, id: &str, mut f: impl FnMut(&Room) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let r = get(e, id);
        if f(&r) {
            return;
        }
        let t = r.tasks.first();
        let goals = t.map(|t| t.goals.iter().map(|g| (g.path(), g.status, g.problems.clone())).collect::<Vec<_>>());
        assert!(
            Instant::now() < end,
            "never {what}: {:?} {goals:#?} {:?}",
            t.map(|t| (t.status, &t.why, &t.gate)),
            r.waiting.iter().map(|q| (q.member, q.kind)).collect::<Vec<_>>()
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
#[tokio::test(flavor = "multi_thread")]
async fn a_project_closed_in_the_middle_goes_on_from_there_and_nothing_is_done_twice() {
    let Some(members) = Members::open() else { return eprintln!("needs node and the first version") };
    let (d, seen) = (dir("whole"), Seen::default());
    let folder = d.join("مشروع المقهى");
    std::fs::create_dir_all(&folder).unwrap();
    let w = world(&members, 30, &seen);
    let e = engine(&d, w.clone(), &ALL).await;
    let mut events = e.events();
    let id = room(&e, Some(folder.display().to_string()));
    task(&e, &id);
    let told = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
    assert!(told.contains(&Event::Room(id.clone())), "{told:?}");
    until("half of it", &e, &id, |r| {
        r.tasks[0].goals.iter().any(|g| g.path() == "menu.js" && g.status == GoalState::Done)
    })
    .await;
    assert!(e.close().await, "all of it was saved");
    let (before, asked) = (get(&e, &id), seen.lock().unwrap().len());
    drop(e);

    let e = engine(&d, w.clone(), &ALL).await;
    let back = get(&e, &id);
    let plain = |r: &Room| {
        (
            r.messages.len(),
            r.tasks[0].goals.iter().map(|g| (g.id.clone(), g.status == GoalState::Done)).collect::<Vec<_>>(),
        )
    };
    assert_eq!(plain(&back), plain(&before), "it is all there");
    if back.tasks[0].status == TaskState::Paused {
        e.act(|r| r.act(&id, &back.tasks[0].id, TaskAct::Resume)).unwrap();
    }
    until("the end", &e, &id, |r| r.tasks[0].status == TaskState::Done).await;
    let r = get(&e, &id);
    assert!(r.waiting.is_empty());
    for f in ["menu.js", "style.css", "index.html"] {
        assert!(folder.join(f).exists(), "{f} is in his own folder");
    }
    // what was finished before is not asked for again, and nobody is asked the same twice
    let l = seen.lock().unwrap().clone();
    assert!(
        asked > 0
            && l[asked..]
                .iter()
                .all(|x| !(x.1.contains("دورك الآن هذا الهدف") && x.1.contains("الناتج: الملف menu.js")))
    );
    let mut same = HashMap::new();
    l.iter().for_each(|x| *same.entry(x).or_insert(0) += 1);
    let twice: Vec<_> =
        same.iter().filter(|x| *x.1 > 1).map(|x| (x.0.0, x.0.1.chars().take(200).collect::<String>())).collect();
    assert!(twice.is_empty(), "{twice:#?}");
    e.close().await;
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn he_stops_it_and_it_stays_stopped() {
    let Some(members) = Members::open() else { return };
    let (d, seen) = (dir("stop"), Seen::default());
    let e = engine(&d, world(&members, 60_000, &seen), &ALL).await;
    let id = room(&e, None);
    task(&e, &id);
    until("he is asked", &e, &id, |_| e.see(|r| r.working())).await;
    let t = get(&e, &id).tasks[0].id.clone();
    e.act(|r| r.act(&id, &t, TaskAct::Stop)).unwrap();
    until("it stops", &e, &id, |_| !e.see(|r| r.working())).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let r = get(&e, &id);
    assert!(!e.see(|r| r.working()) && r.tasks[0].status == TaskState::Paused, "{:?}", r.tasks[0].status);
    assert!(seen.lock().unwrap().is_empty());
    e.close().await;
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_project_he_removed_comes_back_whole_and_a_copy_holds_everything() {
    let Some(members) = Members::open() else { return };
    let (d, seen) = (dir("restore"), Seen::default());
    let e = engine(&d, world(&members, 5, &seen), &ALL).await;
    let id = room(&e, None);
    e.act(|r| r.send(&id, "كيف نبدأ؟", &[Who::Claude], None)).unwrap();
    until("he answers", &e, &id, |r| r.messages.len() > 1).await;
    let was = get(&e, &id);
    e.act(|r| r.remove(&id)).unwrap();
    assert!(e.see(|r| r.get(&id).is_none() && r.removed.iter().any(|x| x.id == id)));
    e.restore(&id).await.unwrap();
    assert_eq!(serde_json::to_value(&get(&e, &id).messages).unwrap(), serde_json::to_value(&was.messages).unwrap());
    assert!(e.restore("nothing").await.unwrap_err().text.contains("غير موجود"));
    let copy = d.join("copy.db");
    e.copy_to(copy.clone()).await.unwrap();
    let (mut s, _) = batriq_storage::Store::open(&copy).unwrap();
    assert_eq!(s.everything().unwrap().rooms.len(), 1);
    drop(s);
    e.close().await;
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn what_is_left_is_read_and_remembered() {
    let (d, w) = (dir("left"), Arc::new(World::default()));
    let window = serde_json::from_value(serde_json::json!({ "name": "5h", "used": 40.0, "resetsAt": null })).unwrap();
    w.left.lock().unwrap().insert(Who::Claude, Usage { windows: vec![window], models: vec![] });
    let e = engine(&d, w.clone(), &ALL).await;
    e.read_usage(Who::Claude).await;
    e.read_usage(Who::Gemini).await;
    let l = e.left();
    assert!(l[&Who::Claude].windows.len() == 1 && l[&Who::Gemini].error, "what did not answer is said to be so");
    tokio::time::sleep(Duration::from_millis(100)).await;
    e.close().await;
    let e = engine(&d, w, &ALL).await;
    assert_eq!(e.left()[&Who::Claude].windows.len(), 1);
    e.close().await;
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_collection_from_its_link_is_read_checked_and_kept_or_left_as_it_was() {
    let (d, w) = (dir("collection"), Arc::new(World::default()));
    let e = engine(&d, w.clone(), &[]).await;
    assert!(e.add_collection("https://example.com/x").is_err());
    let put = |url: &str, t: &str| drop(w.pages.lock().unwrap().insert(url.into(), Ok(t.into())));
    let (api, raw) =
        ("https://api.github.com/repos/some/skills", "https://raw.githubusercontent.com/some/skills/abc123");
    put(api, r#"{"name":"skills","default_branch":"main","license":{"spdx_id":"MIT"}}"#);
    put(&format!("{api}/commits/main"), r#"{"sha":"abc123"}"#);
    let names = ["tidy-code", "clear-writing", "safe-forms"];
    let tree: Vec<_> = names.iter().map(|n| serde_json::json!({ "type": "blob", "path": format!("skills/{n}/SKILL.md"), "sha": format!("s-{n}"), "size": 900 })).collect();
    put(&format!("{api}/git/trees/abc123?recursive=1"), &serde_json::json!({ "tree": tree }).to_string());
    let body = "Work in small steps. Read the file first, then change one thing, then check that it still works for the person who uses it.\n".repeat(4);
    let skill = |n: &str| {
        format!("---\nname: {n}\ndescription: Use when somebody asks for {n} in a small project.\n---\n# {n}\n\n{body}")
    };
    for n in names {
        put(&format!("{raw}/skills/{n}/SKILL.md"), &skill(n));
    }
    let done = async || {
        for _ in 0..500 {
            if let Some(j) = e.see(|r| r.shelf.job.clone()).filter(|j| j.status != "running") {
                return j;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("it never ended");
    };
    e.add_collection("github.com/some/skills").unwrap();
    assert!(e.add_collection("github.com/some/other").is_err(), "one at a time");
    let j = done().await;
    assert_eq!((j.status.as_str(), j.found, j.held), ("done", Some(3), Some(0)), "{j:?}");
    // most of it does not arrive the next time: what was there stays
    let kept = e.see(|r| r.shelf.to_save());
    for n in &names[1..] {
        w.pages.lock().unwrap().remove(&format!("{raw}/skills/{n}/SKILL.md"));
    }
    e.add_collection("github.com/some/skills").unwrap();
    let j = done().await;
    assert!(j.status == "failed" && j.why.is_some(), "{j:?}");
    assert_eq!(e.see(|r| r.shelf.to_save()), kept);
    e.add_collection("github.com/some/missing").unwrap();
    assert_eq!(done().await.why.as_deref(), Some("ما لقينا هذا المستودع. تأكد من الرابط."));
    assert!(
        w.fetched
            .lock()
            .unwrap()
            .iter()
            .all(|u| u.starts_with("https://api.github.com/repos/some/") || u.starts_with(raw)),
        "at one fixed version"
    );
    e.close().await;
    away(&d);
}
