//! The same made-up piece of work five times, with members that take time as real ones do, and what it cost in time, requests and words.
//! Nothing here asks a real service: the waits are made up, so the numbers compare one build with another and say nothing of a real task.
//!     cargo test -p batriq-runtime --test measure -- --ignored --nocapture
mod common;

use batriq_core::model::{TaskState, Who};
use batriq_core::text::len;
use batriq_engine::{NewRoom, NewTask};
use batriq_system::programs::{MemberError, Trouble};
use common::{Answer, Members, World, away, dir, reply};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TIMES: usize = 5;
type Seen = Arc<Mutex<Vec<(Who, String, usize)>>>;

/// A beginning, the reading of what was sent, and the writing of the answer. One second here stands for about half a minute.
fn long(asked: usize, wrote: usize) -> Duration {
    Duration::from_micros(120_000 + asked as u64 * 6 + wrote as u64 * 250)
}
/// What goes wrong on the way: nothing, the connection for a second and a half, a word of his that comes late, or one member who is slow.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    Smooth,
    Cut,
    Late,
    Slow,
}
/// What is asked for, and what the members say of their own there.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Scene {
    /// A new page, talked over by three.
    Page,
    /// The same page, small like RAWQ was: the first who writes the interface says it is done and sends no file, and no picture comes. It must end by asking him, and name the picture.
    Gap,
    /// One colour in a file that is there.
    Colour,
    /// A plan of 24 goals, and a mate who objects to one of them. Measured until the plan is settled.
    Objected,
}
const PARTS: [&str; 24] = [
    "العقد",
    "القائمة",
    "السلة",
    "الدفع",
    "التوصيل",
    "الفروع",
    "الطاولات",
    "المواعيد",
    "العملاء",
    "الموظفون",
    "المخزون",
    "الفواتير",
    "التقارير",
    "الإشعارات",
    "البحث",
    "الخصومات",
    "الصلاحيات",
    "السجل",
    "النسخ",
    "الترجمة",
    "الطباعة",
    "الأسئلة",
    "التقييم",
    "الإعدادات",
];
const GOALS: usize = PARTS.len();
fn piece(n: usize, check: &str) -> Value {
    let needs: Vec<usize> = if n == 1 { vec![] } else { vec![1] };
    let who = Who::MEMBERS[n % 3].id();
    json!({ "n": n, "member": who, "title": format!("{} في نظام الحجز", PARTS[n - 1]), "type": "file", "file": format!("src/part{n}.js"),
        "covers": [n % 2 + 1], "level": "full", "why": "يتقن هذا الجزء وأعماله السابقة فيه مقبولة", "needs": needs,
        "check": [format!("{check} في الجزء {n} مع كل حالات الخطأ"), "أسماء الدوال كما في العقد دون زيادة", "رسائل الخطأ بالعربية وواضحة"] })
}
fn own(scene: Scene, p: &str) -> Option<String> {
    match scene {
        Scene::Page | Scene::Gap => None,
        Scene::Colour if p.contains("«الحجم:") => Some(format!(
            "نغيّر لون الزر في ملف التنسيق وحده.\nالحجم: صغير\n<<<START>>>\n{}\n<<<END>>>",
            json!({ "requirements": [{ "text": "لون زر الطلب أخضر", "from": "user", "said": "غيّر لون زر الطلب إلى الأخضر" }], "summary": "زر الطلب أخضر",
                "goals": [{ "member": "claude", "title": "لون الزر", "type": "file", "file": "style.css", "covers": [1], "level": "light", "check": ["لون الزر أخضر"] }] })
        )),
        Scene::Colour if p.contains("دورك الآن هذا الهدف") => {
            Some("<<<FILE style.css>>>\nbutton { color: white; background: #2e6b4a; }\n<<<END>>>\nصار الزر أخضر.".into())
        }
        Scene::Colour if p.contains("قارن النواتج") => Some(
            json!({ "complete": true, "summary": "الزر صار أخضر.", "broken": [], "missing": [], "remember": [], "lessons": [],
                "coverage": [{ "id": 1, "ok": true, "file": "style.css", "quote": "background: #2e6b4a", "note": "لون الزر", "try": "افتح الصفحة" }] })
            .to_string(),
        ),
        Scene::Colour => None,
        Scene::Objected if p.contains("أنت قائد هذا الطلب") => {
            let few = p.contains("لا تعد كتابة الخطة كلها");
            let again = p.contains("اعترض عليها زملاؤك");
            let l = (1..=GOALS).filter(|n| !few || *n == 7);
            let l: Vec<Value> = l.map(|n| piece(n, if again && n == 7 { "يحفظ مرة واحدة" } else { "يعمل" })).collect();
            Some(json!({ "summary": "نظام حجز كامل", "answers": [{ "to": "chatgpt", "text": "أخذت به في الجزء السابع" }], "goals": l }).to_string())
        }
        Scene::Objected if p.contains("راجعها قبل بدء التنفيذ") => {
            let new = p.contains("اعترضت على نسختها السابقة");
            Some(format!("الجزء السابع قد يحفظ الحجز مرتين.\nالموقف: {}", if new { "موافق" } else { "معترض" }))
        }
        Scene::Objected => None,
    }
}
fn slow(m: &Members, seen: &Seen, scene: Scene, way: Way, w: Arc<World>) -> Answer {
    let (whole, seen) = (m.answer(Duration::ZERO, Default::default()), seen.clone());
    let empty = Arc::new(std::sync::atomic::AtomicBool::new(scene != Scene::Gap));
    Arc::new(move |a| {
        let (who, text, soon, seen) = (a.who, a.prompt.clone(), whole(a), seen.clone());
        let (empty, w) = (empty.clone(), w.clone());
        Box::pin(async move {
            let at = Instant::now();
            let mut r = soon.await?;
            if let Some(t) = own(scene, &text) {
                r.text = t;
            }
            if r.text.contains("<<<FILE") && !empty.swap(true, SeqCst) {
                r.text = "خلصت الصفحة، وهي جاهزة.".into();
            }
            let wait = long(len(&text), len(&r.text)) * if way == Way::Slow && who == Who::Gemini { 4 } else { 1 };
            let end = tokio::time::Instant::now() + wait.saturating_sub(at.elapsed());
            while tokio::time::Instant::now() < end {
                // whoever is out when it is cut hears nothing more
                if w.cut.load(SeqCst) {
                    return Err(MemberError::new("ENOTFOUND", Trouble::Net));
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            seen.lock().unwrap().push((who, text, len(&r.text)));
            reply(r.text)
        })
    })
}
fn middle(mut l: Vec<f64>) -> (f64, f64) {
    l.sort_by(f64::total_cmp);
    (l[l.len() / 2], *l.last().unwrap())
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "it measures, and takes a minute"]
async fn the_same_work_five_times() {
    let Some(m) = Members::open() else { return };
    let one = std::env::var("SCENE").unwrap_or_default();
    for scene in [Scene::Page, Scene::Colour, Scene::Gap, Scene::Objected] {
        if one.is_empty() || format!("{scene:?}") == one {
            five(&m, scene, Way::Smooth).await;
        }
    }
    for way in [Way::Cut, Way::Late, Way::Slow] {
        if one.is_empty() || format!("{way:?}") == one {
            five(&m, Scene::Page, way).await;
        }
    }
}
async fn five(m: &Members, scene: Scene, way: Way) {
    let mut rows = vec![];
    for n in 0..TIMES {
        let d = dir("measure");
        let (w, seen) = (Arc::new(World::default()), Seen::default());
        *w.answer.lock().unwrap() = Some(slow(m, &seen, scene, way, w.clone()));
        let picture =
            std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png")).ok();
        if scene != Scene::Gap {
            w.picture.lock().unwrap().clone_from(&picture);
        }
        let e = common::engine(&d, w.clone(), &Who::MEMBERS).await;
        e.act(|r| r.can.try_pages = false);
        let folder = (scene == Scene::Colour).then(|| {
            let f = d.join("site");
            std::fs::create_dir_all(&f).unwrap();
            std::fs::write(
                f.join("index.html"),
                "<!doctype html><link rel=\"stylesheet\" href=\"style.css\"><button>اطلب</button>",
            )
            .unwrap();
            std::fs::write(f.join("style.css"), "button { color: white; background: blue; }\n").unwrap();
            f.display().to_string()
        });
        let new = NewRoom { title: "مقهى".into(), team: Who::MEMBERS.to_vec(), folder, ..Default::default() };
        let id = e.act(|r| r.create(new)).unwrap();
        let at = Instant::now();
        let text = match scene {
            Scene::Page | Scene::Gap => "صفحة لمقهى النخلة فيها صورة وقائمة وطلب",
            Scene::Colour => "غيّر لون زر الطلب إلى الأخضر",
            Scene::Objected => "نظام حجز لمقهى النخلة فيه قائمة وطلب",
        }
        .into();
        e.act(|r| r.add_task(&id, NewTask { text, ..Default::default() })).unwrap();
        let (mut planned, mut first) = (None, None);
        let (mut cut, mut heard) = (None::<Instant>, None);
        let r = loop {
            let r = e.see(|r| r.get(&id).unwrap().clone());
            let t = &r.tasks[0];
            if planned.is_none() && !t.goals.is_empty() {
                planned = Some(at.elapsed());
            }
            if first.is_none() && !r.made.is_empty() {
                first = Some(at.elapsed());
            }
            if way == Way::Cut && cut.is_none() && planned.is_some() {
                cut = Some(Instant::now());
                w.cut.store(true, SeqCst);
                e.act(|r| r.set_online(false));
            }
            if w.cut.load(SeqCst) && cut.is_some_and(|c| c.elapsed() > Duration::from_millis(1500)) {
                w.cut.store(false, SeqCst);
                e.act(|r| r.set_online(true));
            }
            if way == Way::Late && heard.is_none() && planned.is_some() && t.status == TaskState::Running {
                let said = Instant::now();
                if e.act(|r| r.steer(&id, &t.id, "خلّ العنوان أكبر", None, false)).is_ok() {
                    heard = Some(said.elapsed());
                }
            }
            if scene == Scene::Objected && (t.plan_ok || t.status == TaskState::Approve) {
                planned = Some(at.elapsed());
                break r;
            }
            if matches!(t.status, TaskState::Done | TaskState::Attention) && r.turn.is_none() && r.side.is_empty() {
                break r;
            }
            assert!(at.elapsed() < Duration::from_secs(90), "{:?} {}", t.status, t.why);
            if t.status == TaskState::Approve {
                e.act(|r| r.act(&id, &t.id, batriq_engine::TaskAct::Approve)).unwrap();
            }
            tokio::time::sleep(Duration::from_millis(4)).await;
        };
        let l = std::mem::take(&mut *seen.lock().unwrap());
        let (asked, wrote) = (l.iter().map(|x| len(&x.1)).sum::<usize>(), l.iter().map(|x| x.2).sum::<usize>());
        let t = &r.tasks[0];
        let reqs: Vec<bool> = t.reqs.iter().flatten().map(|q| q.ok == Some(true)).collect();
        let s = |d: Option<Duration>| d.map_or(0.0, |d| d.as_secs_f64());
        let row = [
            s(planned),
            s(first),
            at.elapsed().as_secs_f64(),
            l.len() as f64,
            asked as f64,
            wrote as f64,
            l.iter().map(|x| len(&x.1)).max().unwrap_or(0) as f64,
            reqs.iter().filter(|x| **x).count() as f64,
            reqs.len() as f64,
            r.made.len() as f64,
            s(heard) * 1000.0,
        ];
        if n == 1 && std::env::var_os("STEPS").is_some() {
            if let Some(f) = std::env::var_os("KEEP") {
                std::fs::create_dir_all(&f).unwrap();
                for (i, x) in l.iter().enumerate() {
                    std::fs::write(Path::new(&f).join(format!("{scene:?}-{i:02}-{}.txt", x.0.id())), &x.1).unwrap();
                }
            }
            println!("STEP why: {}", t.why);
            for g in &t.goals {
                println!("STEP goal: {} {:?} {:?} {}", g.path(), g.what, g.status, g.title);
            }
            for m in r.messages.iter().filter(|m| m.from == Some(Who::App)) {
                println!("STEP app: {}", m.text.replace('\n', " "));
            }
            let ms = |s: &str| batriq_core::when::ms(s).unwrap_or(0);
            let from = ms(t.began.as_deref().unwrap_or(""));
            for x in t.clock.iter().flatten() {
                let (k, m) = (x.k.map(|k| format!("{k:?}")).unwrap_or_default(), x.m.map_or("", Who::id));
                println!("STEP {:>5} +{:<5} {k:<8} {m:<8} ok={} asked={}", ms(&x.at) - from, x.ms, x.ok, x.size);
            }
        }
        println!(
            "RUN {scene:?} {way:?} {n} {row:.2?} {:?} {}",
            t.status,
            t.goals.iter().find(|g| g.path() == "src/part7.js").map_or("", |g| &g.check[0])
        );
        rows.push(row);
        e.close().await;
        drop(e);
        away(&d);
    }
    let names = [
        "planned s",
        "first file s",
        "whole s",
        "requests",
        "sent letters",
        "written letters",
        "longest request",
        "proved",
        "asked for",
        "files",
        "steering taken ms",
    ];
    for (i, n) in names.iter().enumerate() {
        let (mid, worst) = middle(rows.iter().map(|r| r[i]).collect());
        println!("MEASURED {scene:?} {way:?} {n}: median {mid:.2} worst {worst:.2}");
    }
}
