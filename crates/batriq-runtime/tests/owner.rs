//! What the owner decides himself: when they begin, what they may use, what they remember, what they may not touch, and going back. Everything is made up.
mod common;
use batriq_core::model::{Room, TaskState, Who};
use batriq_engine::{NewRoom, NewTask, StartAt, TaskAct};
use batriq_runtime::Engine;
use common::{Members, World, away, dir};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Seen = Arc<Mutex<Vec<(Who, String)>>>;
const ALL: [Who; 3] = Who::MEMBERS;
async fn engine(d: &Path, members: Option<&Members>, seen: &Seen) -> Engine {
    let w = World::default();
    *w.answer.lock().unwrap() = members.map(|m| m.answer(Duration::from_millis(5), seen.clone()));
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png");
    *w.picture.lock().unwrap() = std::fs::read(picture).ok();
    let e = common::engine(d, Arc::new(w), &ALL).await;
    e.act(|r| r.can.try_pages = false);
    e
}
fn room(e: &Engine, folder: &Path) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let new = NewRoom {
        title: "مقهى".into(),
        team: ALL.to_vec(),
        folder: Some(folder.display().to_string()),
        ..Default::default()
    };
    e.act(|r| r.create(new)).unwrap()
}
fn get(e: &Engine, id: &str) -> Room {
    e.see(|r| r.get(id).unwrap().clone())
}
fn ask(e: &Engine, id: &str, start: Option<StartAt>) {
    let text = "صفحة لمقهى النخلة فيها صورة وقائمة".into();
    e.act(|r| r.add_task(id, NewTask { text, solo: true, start, ..Default::default() })).unwrap();
}
async fn until(what: &str, e: &Engine, id: &str, f: impl Fn(&Room) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !f(&get(e, id)) {
        assert!(Instant::now() < end, "never {what}: {:?}", get(e, id).tasks[0].status);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

#[tokio::test(flavor = "multi_thread")]
async fn work_waits_for_its_time_and_nobody_is_asked_before_it() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let (d, seen) = (dir("later"), Seen::default());
    let e = engine(&d, Some(&m), &seen).await;
    let id = room(&e, &d.join("later"));
    ask(&e, &id, Some(StartAt::At(now_ms() + 3 * 3_600_000)));
    tokio::time::sleep(Duration::from_millis(300)).await;
    let t = get(&e, &id).tasks[0].clone();
    assert!(t.status == TaskState::Paused && t.start_at.is_some(), "{:?}", t.status);
    assert!(seen.lock().unwrap().is_empty(), "nobody was asked");
    // he does not want to wait after all
    e.act(|r| r.act(&id, &t.id, TaskAct::Resume)).unwrap();
    until("they begin", &e, &id, |_| !seen.lock().unwrap().is_empty()).await;
    assert!(get(&e, &id).tasks[0].start_at.is_none());
    e.close().await;
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_change_is_shown_beside_what_was_there_and_can_be_undone() {
    let Some(m) = Members::open() else { return };
    let (d, seen) = (dir("undo"), Seen::default());
    let e = engine(&d, Some(&m), &seen).await;
    let folder = d.join("مقهى");
    let id = room(&e, &folder);
    std::fs::write(folder.join("style.css"), "body { color: red }\n").unwrap();
    ask(&e, &id, None);
    until("the end", &e, &id, |r| r.tasks[0].status == TaskState::Done).await;
    let (_, _, l) = e.see(|r| r.changes(&id)).unwrap().expect("files changed");
    let of = |n: &str| l.iter().find(|c| c.file == n).unwrap_or_else(|| panic!("{n} is not among them"));
    assert!(of("menu.js").before.is_none() && of("menu.js").here, "a new file has nothing before it");
    let before = of("style.css").before.clone().expect("the old one was kept");
    let kept = e.see(|r| r.file_of(&id, &before)).expect("the page can show it");
    assert_eq!(std::fs::read_to_string(kept).unwrap(), "body { color: red }\n");
    // what he wrote himself since then is not replaced
    let theirs = std::fs::read_to_string(folder.join("style.css")).unwrap();
    std::fs::write(folder.join("style.css"), "/* mine */").unwrap();
    assert!(e.act(|r| r.undo(&id, "style.css")).is_err());
    std::fs::write(folder.join("style.css"), theirs).unwrap();
    while e.act(|r| r.undo(&id, "style.css")).is_ok() {}
    assert_eq!(std::fs::read_to_string(folder.join("style.css")).unwrap(), "body { color: red }\n");
    e.act(|r| r.undo(&id, "menu.js")).unwrap();
    assert!(!folder.join("menu.js").exists(), "a file they made is taken out of the project");
    let drafts = e.see(|r| r.records_of(&id)).unwrap();
    let removed = std::fs::read_dir(drafts).unwrap().flatten();
    assert!(removed.map(|f| f.file_name()).any(|n| n.to_string_lossy().starts_with("removed-")), "and is kept");
    e.close().await;
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn what_he_wants_remembered_or_left_alone_stays_and_secrets_do_not() {
    let (d, seen) = (dir("notes"), Seen::default());
    let e = engine(&d, None, &seen).await;
    let id = room(&e, &d.join("notes"));
    e.act(|r| r.remember(None, "أفضّل الألوان الهادئة")).unwrap();
    for secret in ["password: Abcd1234efgh", "sk-ant-REDACTED"] {
        assert!(e.act(|r| r.remember(None, secret)).is_err(), "{secret}");
    }
    assert!(e.act(|r| r.remember(Some("no such project"), "x")).is_err());
    e.act(|r| r.limit(&id, "لا تغيّروا صفحة الدفع", &["pay.html".into()])).unwrap();
    assert!(e.act(|r| r.set_floor(33)).is_err(), "only what the page offers");
    e.act(|r| r.set_floor(20)).unwrap();
    assert!(e.act(|r| r.set_model(Who::Claude, Some("made-up"), None)).is_err(), "only what his program offers");
    e.close().await;
    // it is all there the next time
    let e = common::engine(&d, Arc::new(World::default()), &ALL).await;
    let notes = e.see(|r| r.recall()).prefs;
    assert_eq!(notes.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(), ["أفضّل الألوان الهادئة"]);
    let l = get(&e, &id).limits;
    assert!(l.len() == 1 && l[0].files == ["pay.html"], "{l:?}");
    e.act(|r| r.drop_limit(&id, &l[0].id)).unwrap();
    assert!(get(&e, &id).limits.is_empty());
    e.close().await;
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn the_leave_to_run_a_project_ends_when_what_runs_is_changed() {
    let (d, seen) = (dir("dev"), Seen::default());
    let e = engine(&d, None, &seen).await;
    let f = d.join("vite");
    let id = room(&e, &f);
    assert!(e.act(|r| r.allow_dev(&id, true)).is_err(), "there is nothing to run");
    std::fs::create_dir_all(f.join("node_modules/vite")).unwrap();
    std::fs::write(f.join("index.html"), "<p>").unwrap();
    std::fs::write(f.join("package.json"), r#"{"scripts":{"dev":"vite"}}"#).unwrap();
    let mark = || batriq_system::dev::dev_of(&f).map(|x| x.mark);
    if mark().is_none() {
        return eprintln!("needs node");
    }
    e.act(|r| r.allow_dev(&id, true)).unwrap();
    let given = get(&e, &id).dev.expect("he allowed it").mark;
    assert_eq!(Some(&given), mark().as_ref());
    std::fs::write(f.join("vite.config.js"), "export default {}").unwrap();
    assert_ne!(Some(&given), mark().as_ref(), "it is another thing that would run now");
    // a command that does more than start the page is never offered
    std::fs::write(f.join("package.json"), r#"{"scripts":{"dev":"vite && node x.js"}}"#).unwrap();
    assert!(e.act(|r| r.allow_dev(&id, true)).is_err());
    e.close().await;
    away(&d);
}
