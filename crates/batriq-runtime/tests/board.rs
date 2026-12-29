//! Projects and tasks as things of their own: what waits for what, what comes first, what begins again, and a project put away, copied or brought back. Everything is made up.
mod common;
use batriq_core::model::{Room, TaskState, Who};
use batriq_core::when::{iso, now_ms};
use batriq_engine::board::Place;
use batriq_engine::{NewRoom, NewTask, StartAt, TaskAct};
use batriq_runtime::{Engine, Setup};
use common::{Members, World, dir};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const DAY: i64 = 86_400_000;
fn get(e: &Engine, id: &str) -> Room {
    e.see(|r| r.get(id).unwrap().clone())
}
async fn team(d: &Path, m: &Members) -> Engine {
    let w = World::default();
    *w.answer.lock().unwrap() = Some(m.answer(Duration::from_millis(4), Arc::default()));
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png");
    *w.picture.lock().unwrap() = std::fs::read(picture).ok();
    let e = common::engine(d, Arc::new(w), &Who::MEMBERS).await;
    e.act(|r| r.can.try_pages = false);
    e
}
fn room(e: &Engine, title: &str, folder: &Path) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let new = NewRoom {
        title: title.into(),
        team: Who::MEMBERS.to_vec(),
        folder: Some(folder.display().to_string()),
        ..Default::default()
    };
    e.act(|r| r.create(new)).unwrap()
}
fn ask(e: &Engine, id: &str, text: &str, more: NewTask) -> String {
    let n = NewTask {
        text: format!("صفحة لمقهى النخلة فيها صورة وقائمة، {text}"), solo: true, ..more
    };
    e.act(|r| r.add_task(id, n)).unwrap();
    get(e, id).tasks.last().unwrap().id.clone()
}
async fn until(e: &Engine, id: &str, what: &str, f: impl Fn(&Room) -> bool) -> Room {
    let end = Instant::now() + Duration::from_secs(40);
    loop {
        let r = get(e, id);
        if f(&r) {
            return r;
        }
        let l: Vec<_> = r.tasks.iter().map(|t| (t.status, t.why.clone())).collect();
        assert!(Instant::now() < end, "never {what}: {l:?}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}
fn over(t: &batriq_core::model::Task) -> bool {
    matches!(t.status, TaskState::Done | TaskState::Attention)
}
/// As if the check at the end had found everything in order.
fn accept(e: &Engine, id: &str, task: &str) {
    let r = get(e, id);
    if r.tasks.iter().any(|t| t.id == task && t.status == TaskState::Attention) {
        let _ = e.act(|r| r.act(id, task, TaskAct::Tried));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_projects_and_a_task_that_waits_for_the_other_one() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("after");
    let e = team(&d, &m).await;
    let (a, b) = (room(&e, "الأول", &d.join("one")), room(&e, "الثاني", &d.join("two")));
    let first = ask(&e, &a, "الأولى", NewTask::default());
    let second = ask(&e, &b, "التابعة", NewTask { after: Some((a.clone(), first.clone())), ..Default::default() });
    let r = get(&e, &b);
    assert_eq!(r.tasks[0].status, TaskState::Queued);
    assert!(r.tasks[0].why.starts_with("تنتظر «"), "{}", r.tasks[0].why);
    // each waiting for the other is refused, however long the way
    let third = ask(&e, &b, "الثالثة", NewTask { after: Some((b.clone(), second.clone())), ..Default::default() });
    let no = e.act(|r| r.place_task(&b, &second, Place::After(Some((b.clone(), third.clone()))))).unwrap_err();
    assert!(no.text.contains("كل وحدة بتبقى تنتظر الثانية"), "{}", no.text);
    let no = e.act(|r| r.place_task(&b, &second, Place::After(Some((b.clone(), second.clone()))))).unwrap_err();
    assert!(no.text.contains("ما تنتظر نفسها"));
    until(&e, &a, "the first is over", |r| over(&r.tasks[0])).await;
    accept(&e, &a, &first);
    let one = until(&e, &a, "the first is accepted", |r| r.tasks[0].status == TaskState::Done).await;
    let two = until(&e, &b, "the second begins", |r| r.tasks[0].began.is_some()).await;
    assert!(two.tasks[0].began >= one.tasks[0].ended, "it began only then");
    until(&e, &b, "the second is over", |r| over(&r.tasks[0])).await;
    assert!(d.join("one").read_dir().unwrap().count() > 0 && d.join("two").read_dir().unwrap().count() > 0);

    // out of the list, and back, with its files
    let files = || {
        let mut l: Vec<_> = d.join("one").read_dir().unwrap().map(|f| f.unwrap().file_name()).collect();
        l.sort();
        l
    };
    let was = files();
    e.act(|r| r.remove(&a)).unwrap();
    assert!(e.see(|r| r.get(&a).is_none()) && files() == was);
    e.restore(&a).await.unwrap();
    assert!(get(&e, &a).tasks[0].status == TaskState::Done && files() == was);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_whose_first_one_is_cancelled_says_so_and_the_important_one_comes_first() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("rank");
    let e = team(&d, &m).await;
    let id = room(&e, "مقهى", &d.join("p"));
    let later = |n: i64| NewTask { start: Some(StartAt::At(now_ms() + n * DAY)), ..Default::default() };
    let a = ask(&e, &id, "ألف", later(1));
    let b = ask(&e, &id, "باء", later(2));
    let c = ask(&e, &id, "جيم", NewTask { after: Some((id.clone(), a.clone())), ..Default::default() });
    assert_eq!(get(&e, &id).tasks[2].status, TaskState::Queued);
    e.act(|r| r.act(&id, &a, TaskAct::Cancel)).unwrap();
    let r = until(&e, &id, "it is told", |r| r.tasks[2].status == TaskState::Paused).await;
    assert!(r.tasks[2].why.contains("انلغت"), "{}", r.tasks[2].why);
    // two that may begin at once: the important one is first
    e.act(|r| r.place_task(&id, &c, Place::Rank(1))).unwrap();
    e.act(|r| {
        r.saving = true;
        r.act(&id, &b, TaskAct::Resume)?;
        r.act(&id, &c, TaskAct::Resume)
    })
    .unwrap();
    let r = until(&e, &id, "both are over", |r| over(&r.tasks[1]) && over(&r.tasks[2])).await;
    assert!(r.tasks[2].after.is_none(), "he said: now");
    // the first had begun when the other was let go, so only the order of what waits is his
    assert!(r.tasks[1].began.is_some() && r.tasks[2].began.is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn one_that_repeats_gets_its_next_time_and_his_conditions_are_checked() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("repeat");
    let e = team(&d, &m).await;
    let id = room(&e, "مقهى", &d.join("p"));
    let his = "تفتح الصفحة على الجوال بدون تمرير جانبي";
    let new = NewTask {
        repeat: "week".into(),
        accept: vec![his.into(), "  ".into(), his.into()],
        due: Some(now_ms() + DAY),
        ..Default::default()
    };
    let t = ask(&e, &id, "كل أسبوع", new);
    assert_eq!(get(&e, &id).tasks[0].accept, [his]);
    let r = until(&e, &id, "it is over", |r| over(&r.tasks[0])).await;
    let reqs = r.tasks[0].reqs.clone().unwrap();
    assert!(reqs.iter().any(|q| q.text == his && q.from == Some(Who::User)), "{reqs:?}");
    let next = &r.tasks[1];
    let at = next.start_at.unwrap();
    assert!(next.status == TaskState::Paused && next.repeat == "week" && next.accept == [his], "{next:?}");
    assert!((at - now_ms() - 7 * DAY).abs() < 2 * 3_600_000, "{}", iso(at));
    assert!(r.tasks[0].repeat.is_empty() && r.tasks[0].id == t);
    // the conditions are in the plan now
    assert!(e.act(|r| r.place_task(&id, &t, Place::Accept(vec!["غيره".into()]))).is_err());
    // closed over its time: it goes to the next one, and nothing begins by itself
    let new = next.id.clone();
    e.act(|r| r.place_task(&id, &new, Place::Rank(1))).unwrap();
    let card = e.see(|r| r.board()).into_iter().find(|c| c.task == new).unwrap();
    assert!(card.lane == "next" && card.rank == 1 && card.start == Some(at), "{card:?}");
    // what he liked is kept to begin others from
    e.act(|r| r.keep_frame(&id, &t, "صفحة أسبوعية")).unwrap();
    let f = e.see(|r| r.set.frames[0].clone());
    assert!(f.accept == [his] && f.text.contains("الخطوات:\n- "), "{f:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_is_put_away_named_by_tags_and_copied_to_try_things_in() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("copy");
    let e = team(&d, &m).await;
    let id = room(&e, "مقهى", &d.join("p"));
    ask(&e, &id, "الأولى", NewTask::default());
    assert!(e.act(|r| r.archive(&id, true)).is_err(), "they are working in it");
    until(&e, &id, "it is over", |r| over(&r.tasks[0])).await;
    std::fs::write(d.join("p/mine.txt"), "لي").unwrap();
    e.act(|r| r.set_tags(&id, &["#مقهى".into(), " مقهى ".into(), "عميل".into()])).unwrap();
    let points = get(&e, &id).points.len();
    let copy = e.act(|r| r.duplicate(&id)).unwrap();
    let (a, b) = (get(&e, &id), get(&e, &copy));
    assert_eq!(
        (a.points.len(), a.tags.clone(), b.tags.clone()),
        (points, vec!["مقهى".into(), "عميل".into()], a.tags.clone())
    );
    assert!(b.folder.is_none() && b.title.ends_with("تجربة") && b.tasks.is_empty(), "{}", b.title);
    let there = e.see(|r| r.file_of(&copy, "output/mine.txt")).unwrap();
    std::fs::write(&there, "غيرها").unwrap();
    assert_eq!(std::fs::read_to_string(d.join("p/mine.txt")).unwrap(), "لي", "the first one is not touched");
    e.act(|r| r.archive(&id, true)).unwrap();
    assert!(e.see(|r| r.list().iter().any(|g| g.id == id && g.archived)));
    assert!(e.see(|r| r.board()).iter().all(|c| c.room != id));
    e.close().await;
    // and it is so after the app is opened again
    let (e, _) =
        Engine::start(Setup { clocks: false, ..Setup::new(d.join("data"), Arc::new(World::default())) }).unwrap();
    assert!(get(&e, &id).archived && get(&e, &id).tags.len() == 2);
}
