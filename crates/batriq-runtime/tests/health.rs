//! The app looks after the computer: one at a time while power is saved, only its own leftovers are cleaned, it holds no more after many projects than after a few, and what needs no connection works without one. Everything is made up.
mod common;
use batriq_core::model::{Room, TaskState, Who};
use batriq_engine::{NewRoom, NewTask, Power};
use batriq_runtime::Engine;
use batriq_system::load;
use common::{Members, World, dir};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Team {
    e: Engine,
    most: Arc<AtomicUsize>,
    all: Arc<AtomicUsize>,
    /// What the made-up members were asked. The test itself holds it, so a long one empties it.
    seen: Arc<Mutex<Vec<(Who, String)>>>,
}
/// Engine whose members take `wait` to answer. It counts how many were asked at one time.
async fn team(d: &Path, m: &Members, wait: u64) -> Team {
    let w = World::default();
    let seen = Arc::default();
    let answer = m.answer(Duration::from_millis(wait), Arc::clone(&seen));
    let (now, most, all) = <(Arc<AtomicUsize>, Arc<AtomicUsize>, Arc<AtomicUsize>)>::default();
    let (max, count) = (most.clone(), all.clone());
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        let (r, now, max, count) = (answer(a), now.clone(), max.clone(), count.clone());
        Box::pin(async move {
            count.fetch_add(1, SeqCst);
            max.fetch_max(now.fetch_add(1, SeqCst) + 1, SeqCst);
            let r = r.await;
            now.fetch_sub(1, SeqCst);
            r
        })
    }));
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png");
    *w.picture.lock().unwrap() = std::fs::read(picture).ok();
    let e = common::engine(d, Arc::new(w), &Who::MEMBERS).await;
    e.act(|r| r.can.try_pages = false);
    Team { e, most, all, seen }
}
impl Team {
    fn begin(&self) -> String {
        let new = NewRoom { title: "مقهى".into(), team: Who::MEMBERS.to_vec(), ..Default::default() };
        let id = self.e.act(|r| r.create(new)).unwrap();
        let text = "صفحة لمقهى النخلة فيها صورة وقائمة".to_string();
        self.e.act(|r| r.add_task(&id, NewTask { text, solo: true, ..Default::default() })).unwrap();
        id
    }
    async fn over(&self, id: &str) {
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            let r: Room = self.e.see(|r| r.get(id).unwrap().clone());
            let t = r.tasks.last().unwrap();
            if matches!(t.status, TaskState::Done | TaskState::Attention) {
                return;
            }
            assert!(Instant::now() < end, "never over: {:?} {}", t.status, t.why);
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn while_power_is_saved_they_work_one_at_a_time() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let t = team(&dir("power"), &m, 25).await;
    t.e.act(|r| r.set_power(Power::Never));
    t.e.save_power();
    t.over(&t.begin()).await;
    assert!(t.most.swap(0, SeqCst) > 1, "they work together otherwise");
    t.e.act(|r| r.set_power(Power::Always));
    t.e.save_power();
    let id = t.begin();
    // the plan is still a talk of all of them; what is made is made one after another
    while t.e.see(|r| r.get(&id).unwrap().tasks[0].goals.is_empty()) {
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    tokio::time::sleep(Duration::from_millis(60)).await;
    t.most.store(0, SeqCst);
    t.over(&id).await;
    assert!(t.most.load(SeqCst) <= 1, "{} at once", t.most.load(SeqCst));
    assert_eq!(t.e.see(|r| r.set.power), Power::Always);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_its_own_leftovers_are_cleaned() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("leftovers");
    let t = team(&d, &m, 1).await;
    let d = t.e.data().to_path_buf();
    let id = t.begin();
    t.over(&id).await;
    let room = d.join("rooms").join(&id);
    let before: Vec<_> = std::fs::read_dir(room.join("output")).unwrap().map(|f| f.unwrap().path()).collect();
    std::fs::create_dir_all(room.join("work/old-turn")).unwrap();
    std::fs::write(room.join("work/old-turn/a.bin"), vec![1; 300_000]).unwrap();
    std::fs::create_dir_all(d.join("logs")).unwrap();
    std::fs::write(d.join("logs/app.log"), "now").unwrap();
    std::fs::write(d.join("logs/app.1.log"), vec![b'a'; 100_000]).unwrap();
    let h = t.e.health().await;
    assert!(h.sound && h.database > 0 && h.left == 400_000, "{h:?}");
    assert_eq!(t.e.clean(), 400_000);
    assert_eq!(t.e.health().await.left, 0);
    assert!(before.iter().all(|f| f.exists()) && !before.is_empty());
    assert!(d.join("logs/app.log").exists() && !room.join("work/old-turn").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn what_needs_no_connection_works_without_one() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("offline");
    let t = team(&d, &m, 1).await;
    let d = t.e.data().to_path_buf();
    let id = t.begin();
    t.over(&id).await;
    t.e.act(|r| r.set_local(true));
    let asked = t.all.load(SeqCst);
    t.e.act(|r| r.name_point(&id, "بدون اتصال")).unwrap();
    let p = t.e.see(|r| r.get(&id).unwrap().points.last().unwrap().id.clone());
    let file = t.e.see(|r| r.get(&id).unwrap().made.last().unwrap().file.clone());
    let at = d.join("rooms").join(&id).join("output").join(&file);
    let was = std::fs::read(&at).unwrap();
    std::fs::write(&at, "غيره").unwrap();
    t.e.act(|r| r.go_to_point(&id, &p, None)).unwrap();
    assert_eq!(std::fs::read(&at).unwrap(), was);
    t.e.copy_now().await.unwrap();
    let copy = t.e.copies().first().unwrap().file.clone();
    t.e.try_copy(&copy).await.unwrap();
    assert!(t.e.health().await.sound);
    assert_eq!(t.all.load(SeqCst), asked, "nobody was asked");
}

/// For long: BATRIQ_SOAK is how many seconds. `cargo test --release --test health -- --ignored --nocapture`
#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes long; it is run by scripts/soak.ps1"]
async fn it_holds_no_more_after_many_projects() {
    let m = Members::open().expect("node and the first version");
    let d = dir("soak");
    let t = team(&d, &m, 1).await;
    let long = std::env::var("BATRIQ_SOAK").ok().and_then(|x| x.parse().ok()).unwrap_or(60);
    let (begin, mut n, mut first, mut last) = (Instant::now(), 0_u32, 0, 0);
    let mb = |b: u64| b / 1_000_000;
    while begin.elapsed() < Duration::from_secs(long) {
        let id = t.begin();
        t.over(&id).await;
        t.e.act(|r| r.remove(&id)).unwrap();
        t.seen.lock().unwrap().clear();
        n += 1;
        if n.is_multiple_of(20) {
            last = load::now().memory;
            if first == 0 {
                first = last;
            }
            println!(
                "{:>5} s  {n:>5} projects  {:>5} MB  {:.1}%",
                begin.elapsed().as_secs(),
                mb(last),
                load::now().cpu
            );
        }
    }
    let h = t.e.health().await;
    println!("{n} projects, {} answers, database {} MB, whole: {}", t.all.load(SeqCst), mb(h.database), h.sound);
    assert!(h.sound && last < first + 60_000_000, "it holds more and more");
    let each = last.saturating_sub(first) as f64 / f64::from(n.saturating_sub(20).max(1));
    println!(
        "grew {} MB, {:.0} KB for each project kept in the list of removed ones",
        mb(last.saturating_sub(first)),
        each / 1000.0
    );
}
