//! A project handed over whole: an app, a tool without a window and a report, each from one sentence. The members are made up; the walks are real,
//! in a hidden browser and on copies. Then what happens when he is away, when the budget ends, and when the app is closed in the middle.
mod common;
use batriq_core::drive::{Orders, verdict};
use batriq_core::model::{GoalState, Room, TaskState, Who};
use batriq_engine::{NewRoom, NewTask, TaskAct};
use batriq_runtime::{Asking, Engine, Outside, Soon, Trying};
use batriq_system::programs::{MemberError, Reply, Status};
use batriq_system::trial::{NotTried, Tried, WalkedAll, Walks};
use batriq_system::usage::{NoUsage, Usage};
use common::{Members, World, away, dir};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Seen = Arc<Mutex<Vec<(Who, String)>>>;
/// The made-up world, with the real walk.
struct Handed(World);
impl Outside for Handed {
    fn ask(&self, a: Asking) -> Soon<Result<Reply, MemberError>> {
        self.0.ask(a)
    }
    fn serve(&self, a: Asking) -> Soon<Result<Reply, MemberError>> {
        self.0.serve(a)
    }
    fn draw(&self, d: batriq_runtime::Drawing) -> Soon<Result<Vec<u8>, MemberError>> {
        self.0.draw(d)
    }
    fn finding(&self, f: batriq_core::model::Fact) -> Soon<batriq_core::model::Fact> {
        self.0.finding(f)
    }
    fn cites(&self, t: String, l: Vec<batriq_core::model::Cite>) -> Soon<Vec<batriq_core::model::Cite>> {
        self.0.cites(t, l)
    }
    fn try_pages(&self, _: Trying) -> Soon<Result<Tried, NotTried>> {
        Box::pin(async { Ok(Tried::default()) })
    }
    fn walk(&self, o: Walks) -> Soon<Result<WalkedAll, NotTried>> {
        Box::pin(batriq_system::trial::walk(o))
    }
    fn reckon(&self, c: String, i: Map<String, Value>) -> Soon<Result<String, String>> {
        self.0.reckon(c, i)
    }
    fn fit(&self, b: Vec<u8>, s: Option<(u32, u32)>) -> Soon<Result<(Vec<u8>, f64), String>> {
        self.0.fit(b, s)
    }
    fn usage(&self, m: Who) -> Soon<Result<Usage, NoUsage>> {
        self.0.usage(m)
    }
    fn status(&self, m: Who) -> Soon<Status> {
        self.0.status(m)
    }
    fn fetch(&self, u: String, j: bool) -> Soon<Result<String, String>> {
        self.0.fetch(u, j)
    }
}
struct Made {
    e: Engine,
    seen: Seen,
    id: String,
    folder: PathBuf,
}
async fn open(d: &Path, m: &Members, wait: u64) -> (Engine, Seen) {
    let (seen, w) = (Seen::default(), World::default());
    *w.answer.lock().unwrap() = Some(m.answer(Duration::from_millis(wait), seen.clone()));
    if d.display().to_string().contains("drive-ways") {
        let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icon-256.png");
        *w.picture.lock().unwrap() = std::fs::read(picture).ok();
    }
    let s = batriq_runtime::Setup { clocks: false, ..batriq_runtime::Setup::new(d.join("data"), Arc::new(Handed(w))) };
    let (e, _) = Engine::start(s).unwrap();
    e.act(|r| {
        r.waits.retry = 0;
        for m in Who::MEMBERS {
            r.set_mode(m, batriq_engine::Mode::Account, false).unwrap();
        }
    });
    (e, seen)
}
async fn made(d: &Path, m: &Members, text: &str, o: Orders) -> Made {
    slower(d, m, 3, text, o).await
}
async fn slower(d: &Path, m: &Members, wait: u64, text: &str, o: Orders) -> Made {
    let (e, seen) = open(d, m, wait).await;
    let folder = d.join("project");
    std::fs::create_dir_all(&folder).unwrap();
    let new = NewRoom {
        title: "تسليم".into(),
        team: Who::MEMBERS.to_vec(),
        folder: Some(folder.display().to_string()),
        ..Default::default()
    };
    let id = e.act(|r| r.create(new)).unwrap();
    e.act(|r| r.add_task(&id, NewTask { text: text.into(), drive: Some(o), ..Default::default() })).unwrap();
    Made { e, seen, id, folder }
}
impl Made {
    fn room(&self) -> Room {
        self.e.see(|r| r.get(&self.id).unwrap().clone())
    }
    fn act(&self, a: TaskAct) {
        let t = self.room().tasks[0].id.clone();
        self.e.act(|r| r.act(&self.id, &t, a)).unwrap();
    }
    fn asked(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
    async fn until(&self, what: &str, f: impl Fn(&Room) -> bool) -> Room {
        // it tries pages in a real browser: 25 seconds alone, and near 40 beside all the others
        let end = Instant::now() + Duration::from_secs(90);
        loop {
            let r = self.room();
            if f(&r) {
                return r;
            }
            assert!(Instant::now() < end, "never {what}: {}", brief(&r));
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
    async fn over(&self) -> Room {
        self.until("over", |r| matches!(r.tasks[0].status, TaskState::Done | TaskState::Attention)).await
    }
}
fn brief(r: &Room) -> String {
    let t = &r.tasks[0];
    let g: Vec<_> = t.goals.iter().map(|g| (g.path(), g.status, g.why.as_str(), g.tries)).collect();
    let l: Vec<_> = t.drive.iter().flat_map(|d| &d.list).map(|l| (l.id, l.state.as_str(), l.why.as_str())).collect();
    let i: Vec<_> = t
        .gate
        .iter()
        .flat_map(|g| &g.items)
        .filter(|i| i.ok != Some(true))
        .map(|i| (&i.key, i.ok, &i.note, &i.list))
        .collect();
    let q: Vec<_> = r.turn.iter().chain(&r.waiting).map(|q| (q.kind, q.member, q.status)).collect();
    let m: Vec<&str> = r.messages.iter().rev().take(8).map(|m| m.text.as_str()).collect();
    format!(
        "{:?} {} turns {}/{} round {}\n{g:?}\n{l:?}\n{i:?}\n{q:?}\n{}",
        t.status,
        t.why,
        t.turns,
        t.cap,
        t.round,
        m.join("\n~ ")
    )
}
const APP: &str = "تطبيق مواعيد عربي لصالون: حجز موعد ومنع تعارض موعدين وإلغاء موعد";
const TOOL: &str = "أداة سطر أوامر تحوّل CSV إلى JSON وترفض البيانات التالفة";
const PAPER: &str = "تقرير عن استهلاك المياه في المنزل قابل للتصدير";
fn orders(level: &str, say: &str) -> Orders {
    Orders { level: level.into(), say: say.into(), ..Orders::fresh() }
}
fn word(r: &Room) -> &'static str {
    verdict(&r.tasks[0]).unwrap().word
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_from_one_sentence_waits_only_for_what_is_his() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("drive-app");
    let w = made(&d, &m, APP, orders("whole", "gone")).await;
    let r = w.over().await;
    let t = &r.tasks[0];
    let x = t.drive.as_ref().unwrap();
    // the list came back once for what an app needs, and then held it
    assert!(x.asked && x.lacks.is_empty() && x.list.len() == 5, "{}", brief(&r));
    // the taken hour was found by the walk, and mended by whoever wrote the page
    assert!(t.round >= 1 && std::fs::read_to_string(w.folder.join("index.html")).unwrap().contains("هذا الوقت محجوز"));
    let states: Vec<&str> = x.list.iter().map(|l| l.state.as_str()).collect();
    assert_eq!(states[..4], ["ok"; 4], "{}", brief(&r));
    // the hours of the shop are his to say: nobody made them up while he was away
    let g = t.goals.iter().find(|g| g.path() == "contact.html").unwrap();
    assert!(
        g.status == GoalState::NeedsYou && g.why.contains("ساعات الدوام") && !w.folder.join("contact.html").exists()
    );
    assert!(t.status == TaskState::Attention && word(&r) != "ship" && x.best.is_some());
    // his word is all that was missing for it
    let id = x.open[0].id.clone();
    w.act(TaskAct::Decide { id, pick: "9 صباحاً إلى 9 مساءً".into() });
    let r = w.until("the page he decided on", |r| r.tasks[0].goals.iter().all(|g| g.done())).await;
    assert!(r.tasks[0].drive.as_ref().unwrap().open[1].waits());
    let r = w.over().await;
    let x = r.tasks[0].drive.as_ref().unwrap();
    assert!(x.list.iter().all(|l| l.state == "ok"), "{}", brief(&r));
    // where it is put is still open, so it is ready to try and not to hand over
    assert_eq!(word(&r), "try");
    let id = x.open[1].id.clone();
    let before = w.asked();
    w.act(TaskAct::Decide { id, pick: "لا ننشر الآن".into() });
    let r = w.over().await;
    assert!(word(&r) == "ship" && r.tasks[0].status == TaskState::Done, "{}", brief(&r));
    assert_eq!(before, w.asked(), "nobody has to be asked for that");
    assert!(w.e.close().await);
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_tool_is_run_only_with_his_yes_and_a_paper_is_printed() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("drive-tool");
    let w = made(&d, &m, TOOL, orders("whole", "gone")).await;
    let r = w.over().await;
    let x = r.tasks[0].drive.as_ref().unwrap();
    assert!(
        x.kinds == ["cli", "data"] && x.style.is_none() && x.list.iter().all(|l| l.state == "idle" && l.proof == "run"),
        "{}",
        brief(&r)
    );
    assert!(word(&r) == "short" && r.tasks[0].status == TaskState::Attention);
    // now he lets them run, and nobody is asked again for it
    let n = w.asked();
    w.act(TaskAct::Orders(Box::new(Orders { run: true, ..x.orders.clone() })));
    let r = w.until("run", |r| r.tasks[0].status == TaskState::Done).await;
    assert!(word(&r) == "ship" && w.asked() == n, "{}", brief(&r));
    let l = std::fs::read_dir(&w.folder)
        .unwrap()
        .flatten()
        .map(|f| f.file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    assert!(!l.iter().any(|f| f.ends_with(".csv") || f == "out.json"), "{l:?}");
    assert!(w.e.close().await);
    away(&d);
    let d = dir("drive-paper");
    let w = made(&d, &m, PAPER, orders("whole", "gone")).await;
    let r = w.over().await;
    let x = r.tasks[0].drive.as_ref().unwrap();
    assert!(word(&r) == "ship" && x.kinds == ["paper"], "{}", brief(&r));
    assert!(x.list[1].seen.last().is_some_and(|s| s.contains("PDF") && s.contains("ك.ب")), "{:?}", x.list[1].seen);
    assert!(w.e.close().await);
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_picture_nobody_can_draw_is_told_and_holds_only_the_hand_over() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("drive-cover");
    let w = made(&d, &m, &format!("{PAPER}، مع صورة الغلاف"), orders("whole", "gone")).await;
    let r = w.over().await;
    let x = r.tasks[0].drive.as_ref().unwrap();
    assert!(x.assets.iter().any(|a| a.missing && a.file == "cover.png"), "{:?} {}", x.assets, brief(&r));
    assert!(w.folder.join("report.html").exists() && x.list.iter().all(|l| l.state == "ok"), "{}", brief(&r));
    assert!(word(&r) == "try" && r.tasks[0].status == TaskState::Attention, "{}", brief(&r));
    assert!(r.tasks[0].goals.iter().all(|g| !g.fix), "nobody is sent to mend what nobody can draw: {}", brief(&r));
    assert_eq!(batriq_core::drive::verdict(&r.tasks[0]).unwrap().left, ["صور أو ملفات ناقصة"]);
    assert!(w.e.close().await);
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn he_sees_each_stage_first_when_he_asked_for_that() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("drive-each");
    let w = made(&d, &m, PAPER, orders("whole", "each")).await;
    for stop in ["plan", "build", "try"] {
        let r = w.until(stop, |r| r.tasks[0].status == TaskState::Approve).await;
        let t = &r.tasks[0];
        assert_eq!(t.drive.as_ref().unwrap().stop, stop);
        assert_eq!((t.goals.is_empty(), w.folder.join("report.html").exists()), (stop == "plan", stop == "try"));
        // being away is not a yes
        let n = w.asked();
        w.e.act(|r| r.wake());
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert!(w.asked() == n && w.room().tasks[0].status == TaskState::Approve);
        w.act(TaskAct::Approve);
    }
    assert_eq!(word(&w.over().await), "ship");
    assert!(w.e.close().await);
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_budget_ends_with_a_report_and_what_was_not_begun_by_name() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("drive-budget");
    let w = made(&d, &m, TOOL, Orders { asks: 8, run: true, ..orders("whole", "gone") }).await;
    let r = w
        .until("stopped", |r| matches!(r.tasks[0].status, TaskState::Done | TaskState::Attention | TaskState::Paused))
        .await;
    let t = &r.tasks[0];
    let x = t.drive.as_ref().unwrap();
    assert!(t.turns <= 8 && t.status != TaskState::Done, "{}", brief(&r));
    assert!(!x.short.is_empty() || t.why.contains("الميزانية"), "{}", brief(&r));
    let l = &x.short;
    assert!(l.iter().all(|s| t.goals.iter().any(|g| g.title == *s && g.status == GoalState::NeedsYou)));
    w.act(TaskAct::More { asks: 60, minutes: 0, cost: 0.0 });
    let r = w.until("finished", |r| r.tasks[0].status == TaskState::Done).await;
    assert!(word(&r) == "ship" && r.tasks[0].drive.as_ref().unwrap().gave == 1);
    assert!(w.e.close().await);
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn it_goes_on_from_where_it_was_when_the_app_was_closed() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("drive-cut");
    let mut w = slower(&d, &m, 80, TOOL, Orders { run: true, ..orders("whole", "gone") }).await;
    w.until("somebody writing", |r| r.turn.as_ref().is_some_and(|q| q.goal.is_some())).await;
    let before = w.room().tasks[0].reqs.clone();
    assert!(w.e.close().await);
    (w.e, w.seen) = open(&d, &m, 3).await;
    // closed in the middle, it says so and waits, or goes on by itself
    if w.room().tasks[0].status == TaskState::Paused {
        w.act(TaskAct::Resume);
    }
    let r = w.until("finished", |r| r.tasks[0].status == TaskState::Done).await;
    assert!(word(&r) == "ship" && r.tasks[0].reqs.as_ref().map(Vec::len) == before.as_ref().map(Vec::len));
    // what was understood and planned is not asked for again
    {
        let l = w.seen.lock().unwrap();
        assert!(!l.iter().any(|x| x.1.contains("استخرج المتطلبات") || x.1.contains("أنت قائد هذا الطلب")));
    }
    assert!(w.e.close().await);
    away(&d);
}
/// Three designs before the building, and the choice is his. When none can be drawn the pages do not wait for it.
#[tokio::test(flavor = "multi_thread")]
async fn he_chooses_the_look_before_it_is_built() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let refs = |r: &Room| -> Vec<(String, bool)> {
        let l = r.tasks[0].goals.iter().filter(|g| g.art == Some(batriq_core::model::Art::Reference));
        l.map(|g| (g.id.clone(), g.done())).collect()
    };
    for (name, drawn) in [("drive-ways", true), ("drive-plain", false)] {
        let d = dir(name);
        let w = made(&d, &m, APP, Orders { ways: true, ..orders("whole", "key") }).await;
        if drawn {
            let r = w.until("the designs", |r| r.tasks[0].status == TaskState::Approve).await;
            let l = refs(&r);
            assert!(l.len() == 3 && l.iter().all(|x| x.1), "{}", brief(&r));
            assert_eq!(r.tasks[0].drive.as_ref().unwrap().stop, "design");
            assert!(!w.folder.join("index.html").exists());
            // being away is not a yes
            let n = w.asked();
            w.e.act(|r| r.wake());
            tokio::time::sleep(Duration::from_millis(150)).await;
            assert!(w.asked() == n && w.room().tasks[0].status == TaskState::Approve);
            w.act(TaskAct::Choose(l[2].0.clone()));
            w.act(TaskAct::Approve);
            let r = w.until("the page", |_| w.folder.join("index.html").exists()).await;
            assert_eq!(r.tasks[0].chosen.as_ref(), Some(&l[2].0));
        } else {
            let r = w.until("the page", |_| w.folder.join("index.html").exists()).await;
            assert!(refs(&r).is_empty() && r.messages.iter().any(|m| m.text.starts_with("ما انرسم")), "{}", brief(&r));
        }
        assert!(w.e.close().await);
        away(&d);
    }
}
