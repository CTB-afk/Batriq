//! Pictures: whoever has to look at one is told the file it really is in, one that is gone is said to be gone, and those who draw share the drawing.
mod common;
use batriq_core::model::{GoalType, Room, TaskState, Who};
use batriq_engine::{NewRoom, NewTask};
use batriq_runtime::Engine;
use common::{Members, World, away, dir, reply};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Bend = Arc<dyn Fn(&str, &mut Value) + Send + Sync>;
type Asked = Arc<Mutex<Vec<(Who, String, Vec<String>)>>>;

async fn begin(d: &Path, m: &Members, bend: Bend) -> (Engine, Arc<World>, Asked, String) {
    let (w, asked) = (Arc::new(World::default()), Asked::default());
    let own = m.answer(Duration::from_millis(3), Default::default());
    let l = asked.clone();
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        let (who, text, images, soon, l, bend) =
            (a.who, a.prompt.clone(), a.images.clone(), own(a), l.clone(), bend.clone());
        Box::pin(async move {
            let mut r = soon.await?.text;
            l.lock().unwrap().push((who, text.clone(), images));
            if let Ok(mut v) = serde_json::from_str::<Value>(&r) {
                bend(&text, &mut v);
                r = v.to_string();
            }
            reply(r)
        })
    }));
    *w.picture.lock().unwrap() =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png")).ok();
    let e = common::engine(d, w.clone(), &Who::MEMBERS).await;
    e.act(|r| {
        r.can.try_pages = false;
        r.set_study(false);
    });
    let id = e
        .act(|r| r.create(NewRoom { title: "مقهى".into(), team: Who::MEMBERS.to_vec(), ..Default::default() }))
        .unwrap();
    let text = "صفحة لمقهى النخلة فيها صورة وقائمة".into();
    e.act(|r| r.add_task(&id, NewTask { text, solo: true, ..Default::default() })).unwrap();
    (e, w, asked, id)
}
async fn until(e: &Engine, id: &str, f: impl Fn(&Room) -> bool) -> Room {
    let end = Instant::now() + Duration::from_secs(40);
    loop {
        let r = e.see(|r| r.get(id).unwrap().clone());
        if f(&r) {
            return r;
        }
        let g: Vec<_> = r.tasks[0].goals.iter().map(|g| (g.title.clone(), g.status, g.problems.clone())).collect();
        assert!(Instant::now() < end, "never: {:?} {} {g:#?}", r.tasks[0].status, r.tasks[0].why);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}
fn over(r: &Room) -> bool {
    r.turn.is_none() && r.side.is_empty() && matches!(r.tasks[0].status, TaskState::Done | TaskState::Attention)
}

/// Every picture that went with a request is there on the disk, and its file is named in the words of the request.
#[tokio::test(flavor = "multi_thread")]
async fn whoever_must_look_at_a_picture_is_told_where_it_is() {
    let Some(m) = Members::open() else { return };
    let d = dir("pictures-named");
    let (e, _, asked, id) = begin(&d, &m, Arc::new(|_, _| ())).await;
    until(&e, &id, over).await;
    let l = asked.lock().unwrap().clone();
    let with: Vec<_> = l.iter().filter(|x| !x.2.is_empty()).collect();
    assert!(!with.is_empty(), "somebody had to look at the picture");
    for (who, text, images) in with {
        for i in images {
            assert!(text.contains(i.as_str()), "{who:?} is not told of {i}");
        }
    }
    drop(e);
    away(&d);
}
/// Several pictures are planned for one of the two who draw: the other takes some of them.
#[tokio::test(flavor = "multi_thread")]
async fn those_who_draw_share_the_pictures() {
    let Some(m) = Members::open() else { return };
    let d = dir("pictures-shared");
    let bend: Bend = Arc::new(|q, v| {
        if let Some(l) = v["goals"].as_array_mut().filter(|_| q.contains("أنت قائد هذا الطلب")) {
            for i in ["قهوة", "تمر", "كيك"] {
                l.push(json!({ "member": "gemini", "title": format!("صورة {i}"), "type": "image", "check": ["واضحة"], "covers": [1] }));
            }
        }
    });
    let (e, w, _, id) = begin(&d, &m, bend).await;
    let r = until(&e, &id, over).await;
    let drawn = r.tasks[0].goals.iter().filter(|g| g.what == GoalType::Image).count();
    let l = w.painted.lock().unwrap().clone();
    assert!(drawn >= 2 && l.len() >= drawn, "{drawn} {l:?}");
    assert!(l.contains(&Who::Gemini) && l.contains(&Who::Chatgpt), "{l:?}");
    drop(e);
    away(&d);
}
/// Pictures are missing at the end, and the auditor orders the server changed for it, as happened in a real project three times over.
/// The pictures are drawn, and the server is left alone.
#[tokio::test(flavor = "multi_thread")]
async fn missing_pictures_are_drawn_and_no_code_is_changed_for_them() {
    let Some(m) = Members::open() else { return };
    let d = dir("pictures-missing");
    let asked = Arc::new(Mutex::new(0));
    let n = asked.clone();
    let bend: Bend = Arc::new(move |q, v| {
        if q.contains("استخرج المتطلبات") {
            v["requirements"][0]["text"] = "صورة منفصلة لكل صنف في القائمة".into();
        }
        if q.contains("قارن النواتج") && v["coverage"].is_array() {
            let mut n = n.lock().unwrap();
            *n += 1;
            if *n > 1 {
                return;
            }
            v["complete"] = false.into();
            v["coverage"][0]["ok"] = false.into();
            v["coverage"][0]["quote"] = "".into();
            v["coverage"][0]["note"] = "لا توجد صور منفصلة للأصناف".into();
            v["missing"] = json!([{ "member": "claude", "title": "تعديل الخادم ليعرض صور الأصناف", "type": "file", "file": "server.js", "covers": [1], "check": ["تظهر الصور"] }]);
        }
    });
    let (e, w, _, id) = begin(&d, &m, bend).await;
    let r = until(&e, &id, over).await;
    let t = &r.tasks[0];
    assert!(*asked.lock().unwrap() >= 2, "it was judged again after the repair");
    assert!(t.goals.iter().all(|g| g.path() != "server.js"), "no server is written for a picture");
    let new: Vec<_> = t.goals.iter().filter(|g| g.fix).collect();
    assert!(new.iter().any(|g| g.what == GoalType::Image && g.done()), "{new:#?}");
    assert!(w.painted.lock().unwrap().len() >= 2);
    drop(e);
    away(&d);
}
