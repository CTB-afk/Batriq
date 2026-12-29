//! When members cannot go on: what is kept over a restart, what the owner is told he can do, and that one press does it once. Everything is made up.
mod common;
use batriq_core::limits::Window;
use batriq_core::model::{Cut, Room, Task, TaskState, Who};
use batriq_engine::{Cause, NewRoom, NewTask, Now, TaskAct};
use batriq_runtime::Engine;
use batriq_system::programs::{MemberError, Trouble};
use batriq_system::usage::Usage;
use common::{World, away, dir, reply};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const HOUR: i64 = 3_600_000;
/// Who refuses and why. Everybody else never ends his answer.
type Out = Arc<Mutex<HashMap<Who, Trouble>>>;
type Asked = Arc<Mutex<Vec<Who>>>;
struct Case {
    dir: std::path::PathBuf,
    out: Out,
    asked: Asked,
    usage: HashMap<Who, Usage>,
}
impl Case {
    fn new(name: &str, out: &[(Who, Trouble)]) -> Case {
        let out = Arc::new(Mutex::new(out.iter().copied().collect()));
        Case { dir: dir(name), out, asked: Asked::default(), usage: HashMap::new() }
    }
    async fn open(&self) -> Engine {
        let (out, asked, w) = (self.out.clone(), self.asked.clone(), World::default());
        *w.left.lock().unwrap() = self.usage.clone();
        *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
            asked.lock().unwrap().push(a.who);
            let bad = out.lock().unwrap().get(&a.who).copied();
            Box::pin(async move {
                match bad {
                    Some(kind) => Err(MemberError::new("وصل إلى حد الاستخدام في اشتراكك.", kind)),
                    None => {
                        tokio::time::sleep(Duration::from_secs(600)).await;
                        reply("")
                    }
                }
            })
        }));
        let e = common::engine(&self.dir, Arc::new(w), &Who::MEMBERS).await;
        e.act(|r| r.can.try_pages = false);
        for m in self.usage.keys() {
            e.read_usage(*m).await;
        }
        until("the usage is read", || self.usage.keys().all(|m| e.see(|r| r.left(*m)).is_some())).await;
        e
    }
    fn asks(&self) -> usize {
        self.asked.lock().unwrap().len()
    }
}
fn begin(e: &Engine, folder: &Path) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let new = NewRoom {
        title: "تجربة".into(),
        team: Who::MEMBERS.to_vec(),
        folder: Some(folder.display().to_string()),
        ..Default::default()
    };
    let id = e.act(|r| r.create(new)).unwrap();
    e.act(|r| r.add_task(&id, NewTask { text: "صفحة فيها قائمة".into(), ..Default::default() })).unwrap();
    id
}
fn get(e: &Engine, id: &str) -> Room {
    e.see(|r| r.get(id).unwrap().clone())
}
fn task(e: &Engine, id: &str) -> Task {
    get(e, id).tasks[0].clone()
}
fn now(e: &Engine, id: &str) -> Now {
    e.see(|r| r.view(id).unwrap().now)
}
async fn until(what: &str, f: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !f() {
        assert!(Instant::now() < end, "never {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
fn full(left: f64, resets: i64) -> Usage {
    let w = Window { name: "5 ساعات".into(), left: Some(left), resets: Some(resets), ..Default::default() };
    Usage { windows: vec![w], models: vec![] }
}
fn ms() -> i64 {
    batriq_core::when::now_ms()
}
const LIMIT: [(Who, Trouble); 3] =
    [(Who::Claude, Trouble::Limit), (Who::Chatgpt, Trouble::Limit), (Who::Gemini, Trouble::Limit)];

#[tokio::test(flavor = "multi_thread")]
async fn closing_while_they_wait_for_usage_is_not_told_as_closing_while_they_worked() {
    let c = Case::new("out-wait", &LIMIT);
    let e = c.open().await;
    let id = begin(&e, &c.dir.join("p"));
    until("they stop", || task(&e, &id).status == TaskState::Paused).await;
    let t = task(&e, &id);
    assert!(t.resume_at.is_some() && t.held && t.cut.is_none(), "they go on by themselves: {t:?}");
    let n = now(&e, &id);
    assert!(!n.can && n.again && !n.known && n.back > ms(), "nobody can, and the time is only a guess: {n:?}");
    let before = c.asks();
    e.close().await;

    let e = c.open().await;
    let t = task(&e, &id);
    assert_eq!(t.cut, Some(Cut::Wait));
    assert!(t.resume_at.is_none(), "it does not spend his usage without him");
    assert!(t.was.contains("حد الاستخدام") && !t.was.contains("يكملون وحدهم"), "what stopped it is kept: {}", t.was);
    let n = now(&e, &id);
    assert!(!n.can && n.again, "a restart does not make them ready: {n:?}");
    assert!(Who::MEMBERS.iter().all(|m| e.see(|r| r.out_of(*m)).is_some_and(|o| o.cause == Cause::Usage)));
    assert_eq!(c.asks(), before, "nobody was asked again");

    // the button that only waits asks nobody, and a second press changes nothing
    e.act(|r| r.act(&id, &t.id, TaskAct::Wait)).unwrap();
    let w = task(&e, &id);
    assert!(w.status == TaskState::Paused && w.resume_at.is_some() && w.cut.is_none());
    assert!(e.act(|r| r.act(&id, &t.id, TaskAct::Wait)).is_err());
    assert_eq!(task(&e, &id).resume_at, w.resume_at);
    assert_eq!(c.asks(), before, "waiting costs nothing");

    // the usage is back: asking them again starts it once, however often it is pressed
    c.out.lock().unwrap().clear();
    e.act(|r| r.act(&id, &t.id, TaskAct::Resume)).unwrap();
    let second = e.act(|r| r.act(&id, &t.id, TaskAct::Resume));
    until("somebody is asked", || c.asks() > before).await;
    let first = c.asks();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(second.is_err(), "the second press is refused");
    assert_eq!(c.asks(), first, "and it asks nobody twice");
    let mut who = c.asked.lock().unwrap()[before..].to_vec();
    who.sort();
    who.dedup();
    assert_eq!(who.len(), first - before, "each member once");
    assert!(task(&e, &id).was.is_empty(), "the old reason is not shown over work that goes on");
    assert!(now(&e, &id).can);
    e.close().await;
    away(&c.dir);
}
#[tokio::test(flavor = "multi_thread")]
async fn closing_while_they_work_says_so_and_the_usage_is_told_apart_from_it() {
    let mut c = Case::new("out-work", &[]);
    let e = c.open().await;
    let id = begin(&e, &c.dir.join("p"));
    until("they begin", || c.asks() > 0).await;
    e.close().await;
    // opened again with usage left
    let e = c.open().await;
    let t = task(&e, &id);
    assert!(t.status == TaskState::Paused && t.cut == Some(Cut::Work) && t.was.is_empty(), "{t:?}");
    assert!(now(&e, &id).can);
    e.close().await;
    // and again after all of them used it up elsewhere
    let at = ms() + 2 * HOUR;
    c.usage = Who::MEMBERS.map(|m| (m, full(0.0, at))).into_iter().collect();
    let e = c.open().await;
    let n = now(&e, &id);
    assert_eq!(task(&e, &id).cut, Some(Cut::Work), "what happened then stays");
    assert_eq!(
        n,
        Now { can: false, again: false, back: at, known: true, cut: false },
        "and what stops it now is its own thing"
    );
    e.close().await;
    away(&c.dir);
}
#[tokio::test(flavor = "multi_thread")]
async fn one_member_out_does_not_stop_the_others() {
    let c = Case::new("out-one", &[(Who::Claude, Trouble::Limit)]);
    let e = c.open().await;
    let id = begin(&e, &c.dir.join("p"));
    until("he says so", || e.see(|r| r.out_of(Who::Claude)).is_some()).await;
    until("the others are at work", || c.asks() >= 2).await;
    assert!(now(&e, &id).can);
    assert_eq!(task(&e, &id).status, TaskState::Running);
    e.close().await;
    let e = c.open().await;
    assert!(e.see(|r| r.out_of(Who::Claude)).is_some(), "he is still out after a restart");
    assert!(e.see(|r| r.out_of(Who::Chatgpt)).is_none());
    assert!(now(&e, &id).can);
    e.close().await;
    away(&c.dir);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_sign_in_that_is_missing_is_not_told_as_usage_and_its_return_goes_on() {
    let c = Case::new("out-login", &Who::MEMBERS.map(|m| (m, Trouble::Login)));
    let e = c.open().await;
    let id = begin(&e, &c.dir.join("p"));
    until("they stop", || task(&e, &id).status == TaskState::Paused).await;
    assert!(Who::MEMBERS.iter().any(|m| e.see(|r| r.out_of(*m)).is_some_and(|o| o.cause == Cause::Login)));
    let before = c.asks();
    c.out.lock().unwrap().clear();
    e.act(|r| r.back_to_work(Who::Chatgpt));
    until("it goes on by itself", || c.asks() > before).await;
    assert_eq!(task(&e, &id).status, TaskState::Running);
    e.close().await;
    away(&c.dir);
}
#[tokio::test(flavor = "multi_thread")]
async fn what_he_keeps_for_himself_is_its_own_reason() {
    let mut c = Case::new("out-floor", &[]);
    c.usage = Who::MEMBERS.map(|m| (m, full(20.0, ms() + HOUR))).into_iter().collect();
    let e = c.open().await;
    assert!(e.see(|r| r.out_of(Who::Claude)).is_none());
    e.act(|r| r.set_floor(20)).unwrap();
    let o = e.see(|r| r.out_of(Who::Claude)).unwrap();
    assert!(o.cause == Cause::Floor && o.known && o.sure, "{o:?}");
    e.close().await;
    away(&c.dir);
}
