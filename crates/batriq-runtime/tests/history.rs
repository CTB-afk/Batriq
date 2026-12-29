//! Every version of a project: his own edits are never written over in silence, two changes come together or wait for him, and any earlier point can be gone back to. Everything is made up.
mod common;
use batriq_core::merge::{Part, Take};
use batriq_core::model::{GoalState, Op, Room, Rule, TaskState, Who};
use batriq_engine::{NewRoom, NewTask, TaskAct};
use batriq_runtime::Engine;
use common::{Members, World, away, dir};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const BEFORE: &str = "const cafe = \"مقهى\";
const coffee = \"قهوة\";
const tea = \"شاي\";
const cake = \"كعك\";
const water = \"ماء\";
const place = \"العنوان\";
";
type Hand = Arc<Mutex<Option<Box<dyn FnMut() + Send>>>>;
struct Desk {
    e: Engine,
    id: String,
    folder: PathBuf,
}
fn get(e: &Engine, id: &str) -> Room {
    e.see(|r| r.get(id).unwrap().clone())
}
/// A project whose `menu.js` one member changes the way `write` says, while `hand` does what the owner does at that moment.
async fn desk(d: &Path, m: &Members, write: String, hand: Hand) -> Desk {
    let w = World::default();
    let answer = m.answer(Duration::from_millis(3), Arc::default());
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        let (r, write, hand, full) = (answer(a), write.clone(), hand.clone(), a.full.then(|| a.cwd.clone()));
        Box::pin(async move {
            let mut r = r.await?;
            let mark = "<<<FILE menu.js>>>";
            if let Some((head, rest)) = r.text.split_once(mark) {
                if let Some(f) = &mut *hand.lock().unwrap() {
                    f();
                }
                let tail = rest.split_once("<<<END>>>").map_or("", |x| x.1);
                r.text = match &full {
                    // with commands he writes it himself, where he was put
                    Some(at) => {
                        std::fs::write(at.join("menu.js"), &write).unwrap();
                        format!("{head}{tail}")
                    }
                    None => format!("{head}{mark}\n{write}<<<END>>>{tail}"),
                };
            }
            Ok(r)
        })
    }));
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png");
    *w.picture.lock().unwrap() = std::fs::read(picture).ok();
    let e = common::engine(d, Arc::new(w), &Who::MEMBERS).await;
    e.act(|r| r.can.try_pages = false);
    let folder = d.join("project");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("menu.js"), BEFORE).unwrap();
    std::fs::write(folder.join("notes.txt"), "ملاحظاتي\n").unwrap();
    std::fs::write(folder.join(".env"), "KEY=made-up\n").unwrap();
    let new = NewRoom {
        title: "مقهى".into(),
        team: Who::MEMBERS.to_vec(),
        folder: Some(folder.display().to_string()),
        ..Default::default()
    };
    let id = e.act(|r| r.create(new)).unwrap();
    Desk { e, id, folder }
}
impl Desk {
    fn ask(&self) {
        // the plan is written here, so that only the writing itself is on trial
        let text = "صفحة لمقهى النخلة فيها صورة وقائمة".to_string();
        self.e.act(|r| r.add_task(&self.id, NewTask { text, solo: true, ..Default::default() })).unwrap();
    }
    async fn until(&self, what: &str, f: impl Fn(&Room) -> bool) -> Room {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let r = get(&self.e, &self.id);
            if f(&r) {
                return r;
            }
            let g: Vec<_> =
                r.tasks.iter().flat_map(|t| &t.goals).map(|g| (g.status, g.why.clone(), g.problems.clone())).collect();
            let said: Vec<_> = r.messages.iter().rev().take(4).map(|m| m.text.clone()).collect();
            assert!(
                Instant::now() < end,
                "never {what}: {:?} {g:?} {said:#?}",
                r.tasks.last().map(|t| (t.status, t.why.clone()))
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
    fn file(&self) -> String {
        // the last line end is not kept by those who write
        format!("{}\n", std::fs::read_to_string(self.folder.join("menu.js")).unwrap().trim_end())
    }
}
fn at_the_writing(f: impl FnMut() + Send + 'static) -> Hand {
    Arc::new(Mutex::new(Some(Box::new(f))))
}
/// Every goal is over, however it ended.
fn written(r: &Room) -> bool {
    let over = |g: &batriq_core::model::Goal| matches!(g.status, GoalState::Done | GoalState::NeedsYou);
    r.tasks.last().is_some_and(|t| t.goals.iter().any(|g| g.path() == "menu.js" && over(g)))
}

#[tokio::test(flavor = "multi_thread")]
async fn his_own_edit_elsewhere_in_the_file_stays() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("joined");
    let f = d.join("project/menu.js");
    let hand = at_the_writing(move || std::fs::write(&f, BEFORE.replace("العنوان", "حي النخيل")).unwrap());
    let theirs = BEFORE.replace("قهوة", "قهوة 18");
    let k = desk(&d, &m, theirs.clone(), hand).await;
    k.ask();
    let r = k.until("the file is written", written).await;
    assert_eq!(k.file(), BEFORE.replace("قهوة", "قهوة 18").replace("العنوان", "حي النخيل"));
    assert!(r.clashes.is_empty() && r.messages.iter().any(|m| m.text.contains("فجمعنا التعديلين")), "he is told");
    assert!(r.log.iter().any(|x| x.kind == "joined"));
    // his own version is among the earlier ones
    let l = k.e.see(|x| x.versions(&k.id, "menu.js"));
    let texts: Vec<String> = l
        .iter()
        .filter_map(|v| k.e.see(|x| x.version_path(&k.id, "menu.js", &v.copy)))
        .map(|p| std::fs::read_to_string(p).unwrap())
        .collect();
    assert!(texts.iter().any(|t| t == BEFORE), "{l:?}");
    k.e.close().await;
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_same_line_waits_for_him_and_nothing_is_written_over() {
    for take in [Take::Mine, Take::Theirs, Take::Both] {
        let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
        let d = dir("clash");
        let f = d.join("project/menu.js");
        let hand = at_the_writing(move || std::fs::write(&f, BEFORE.replace("قهوة", "قهوة 15")).unwrap());
        let theirs = BEFORE.replace("قهوة", "قهوة 18");
        let k = desk(&d, &m, theirs.clone(), hand).await;
        k.ask();
        let r = k.until("they meet", |r| !r.clashes.is_empty()).await;
        assert_eq!(k.file(), BEFORE.replace("قهوة", "قهوة 15"), "his own stays until he says");
        let c = r.clashes[0].clone();
        let parts = k.e.see(|x| x.clash_parts(&k.id, &c.id)).unwrap();
        assert_eq!(parts.iter().filter(|p| matches!(p, Part::Two { .. })).count(), 1);
        // he goes on writing while the question stands: it is not taken from him either
        std::fs::write(k.folder.join("menu.js"), BEFORE.replace("قهوة", "قهوة 16")).unwrap();
        assert!(k.e.act(|r| r.settle_clash(&k.id, &c.id, &[take])).is_err());
        assert!(k.file().contains("قهوة 16"));
        k.e.act(|r| r.look_again(&k.id, &c.id)).unwrap();
        k.e.act(|r| r.settle_clash(&k.id, &c.id, &[take])).unwrap();
        let want = match take {
            Take::Mine => BEFORE.replace("قهوة", "قهوة 16"),
            Take::Theirs => BEFORE.replace("قهوة", "قهوة 18"),
            Take::Both => BEFORE
                .replace("const coffee = \"قهوة\";\n", "const coffee = \"قهوة 16\";\nconst coffee = \"قهوة 18\";\n"),
        };
        assert_eq!(k.file(), want);
        let r = get(&k.e, &k.id);
        assert!(
            r.clashes.is_empty()
                && r.tasks[0].goals.iter().find(|g| g.path() == "menu.js").unwrap().status == GoalState::Done
        );
        k.e.close().await;
        away(&d);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_members_do_not_write_over_each_other() {
    // the second one was given the file before the first one's work went in
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("two");
    let f = d.join("project/menu.js");
    let hand = at_the_writing(move || std::fs::write(&f, BEFORE.replace("ماء", "ماء 2")).unwrap());
    let theirs = BEFORE.replace("ماء", "ماء 3");
    let k = desk(&d, &m, theirs.clone(), hand).await;
    // what stands there now is on record as a teammate's
    let first = BEFORE.replace("ماء", "ماء 2");
    k.ask();
    let r = k.until("they meet", |r| !r.clashes.is_empty()).await;
    assert_eq!(k.file(), first);
    let c = &r.clashes[0];
    assert!(c.by.is_some() && c.file == "menu.js", "{c:?}");
    k.e.close().await;
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn any_point_can_be_gone_back_to_and_that_too_can_be_undone() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("points");
    let theirs = BEFORE.replace("شاي", "شاي 9");
    let k = desk(&d, &m, theirs.clone(), Hand::default()).await;
    k.e.act(|r| r.name_point(&k.id, "قبل التغيير")).unwrap();
    assert!(k.e.act(|r| r.name_point(&k.id, "  ")).is_err());
    k.ask();
    k.until("the file is written", written).await;
    let after = k.file();
    assert_eq!(after, theirs);
    // what he adds himself afterwards is his
    std::fs::write(k.folder.join("mine.txt"), "لي\n").unwrap();
    let p = get(&k.e, &k.id).points[0].clone();
    let e = k.e.see(|r| r.effect_of(&k.id, &p.id)).unwrap();
    assert!(e.back == ["menu.js"] && e.his == ["mine.txt"] && e.same == 1, "{e:?}");
    let t = get(&k.e, &k.id).tasks[0].clone();
    if matches!(t.status, TaskState::Running | TaskState::Queued) {
        assert!(k.e.act(|r| r.go_to_point(&k.id, &p.id, None)).is_err(), "not while they work");
        k.e.act(|r| r.act(&k.id, &t.id, TaskAct::Stop)).unwrap();
        k.until("they stopped", |r| {
            r.turn.is_none() && !matches!(r.tasks[0].status, TaskState::Running | TaskState::Queued)
        })
        .await;
    }
    k.e.act(|r| r.go_to_point(&k.id, &p.id, None)).unwrap();
    assert_eq!(k.file(), BEFORE);
    assert!(k.folder.join("mine.txt").exists() && k.folder.join(".env").exists());
    // the moment before going back is a point too: one of its own, or the last one when nothing changed since it
    let last = get(&k.e, &k.id).points.last().unwrap().clone();
    assert!(last.id != p.id);
    k.e.act(|x| x.go_to_point(&k.id, &last.id, Some("menu.js"))).unwrap();
    assert_eq!(k.file(), after);
    // no secret file is ever in a point
    let named = std::fs::read_dir(k.e.see(|r| r.records_of(&k.id)).unwrap().join("points")).unwrap().flatten();
    assert!(named.map(|f| std::fs::read_to_string(f.path()).unwrap()).all(|s| !s.contains(".env")));
    // a project of its own from there
    let other = k.e.act(|r| r.branch(&k.id, &p.id)).unwrap();
    let at = k.e.see(|r| r.folder_of(&other)).unwrap();
    assert_eq!(std::fs::read_to_string(at.join("menu.js")).unwrap(), BEFORE);
    std::fs::write(at.join("menu.js"), "شيء ثاني").unwrap();
    assert_eq!(k.file(), after, "the first one is not touched");
    // two versions side by side
    let l = k.e.see(|r| r.versions(&k.id, "menu.js"));
    let old = l.iter().find(|v| v.kind == "named" && v.why == "قبل التغيير").unwrap();
    let diff = k.e.see(|r| r.between(&k.id, "menu.js", &old.copy, "")).unwrap();
    assert!(diff.contains("- const tea = \"شاي\";") && diff.contains("+ const tea = \"شاي 9\";"), "{diff}");
    // clearing takes away only what nothing speaks of
    k.e.act(|r| r.clear_old(&k.id, 0)).unwrap();
    let r = get(&k.e, &k.id);
    assert!(r.points.len() == 1 && r.points[0].kind == "named");
    k.e.act(|x| x.go_to_point(&k.id, &r.points[0].id, None)).unwrap();
    assert_eq!(k.file(), BEFORE, "the point he named still works");
    // a read-only project is not changed by going back either
    k.e.act(|r| r.set_read_only(&k.id, true)).unwrap();
    assert!(k.e.act(|x| x.go_to_point(&k.id, &last.id, None)).is_err());
    k.e.close().await;
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_copies_of_the_records_can_be_tried_and_gone_back_to() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("copies");
    let k = desk(&d, &m, BEFORE.into(), Hand::default()).await;
    k.e.act(|r| r.set_copies(true, 14)).unwrap();
    assert!(k.e.act(|r| r.set_copies(true, 9)).is_err());
    // what is written is on the disk before the copy: they go through the same line
    k.e.copy_now().await.unwrap();
    let copy = k.e.copies()[0].clone();
    assert!(copy.size > 0);
    assert_eq!(k.e.try_copy(&copy.file).await.unwrap().rooms, 1);
    k.e.act(|r| r.name_point(&k.id, "بعد النسخة")).unwrap();
    assert_eq!(get(&k.e, &k.id).points.len(), 1);
    // a file that is not one of the copies is never opened, and a damaged one is said to be so
    assert!(k.e.try_copy(&d.join("project/menu.js")).await.is_err());
    let bad = d.join("backups/2020-01-01.db");
    let at = k.e.copies()[0].file.with_file_name("2020-01-01.db");
    std::fs::write(&at, b"not a database").unwrap();
    assert!(k.e.try_copy(&at).await.is_err() && k.e.go_back_to(&at).await.is_err(), "{bad:?}");
    assert_eq!(get(&k.e, &k.id).points.len(), 1, "nothing changed");
    k.e.go_back_to(&copy.file).await.unwrap();
    assert!(get(&k.e, &k.id).points.is_empty(), "as it was then");
    assert!(k.e.see(|r| r.set.weekly && r.set.copies == 14));
    assert!(k.e.copies().iter().any(|c| c.file.file_stem().unwrap().to_string_lossy().starts_with("before-")));
    assert_eq!(k.file(), BEFORE, "the project's own files are not touched");
    k.e.close().await;
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn commands_in_a_copy_come_back_through_the_same_door() {
    for (his, meets) in [("العنوان", false), ("قهوة", true)] {
        let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
        let d = dir("apart");
        let f = d.join("project/menu.js");
        // he saves his own change while the member's commands are at work
        let hand = at_the_writing(move || std::fs::write(&f, BEFORE.replace(his, "تعديلي")).unwrap());
        let k = desk(&d, &m, BEFORE.replace("قهوة", "قهوة 18"), hand).await;
        k.e.act(|r| r.set_rule(&k.id, None, Op::Commands, Some(Rule::Allow))).unwrap();
        k.e.act(|r| r.set_apart(&k.id, true)).unwrap();
        k.ask();
        let r = k.until("he has written it", |r| !r.clashes.is_empty() || (!meets && written(r))).await;
        assert_eq!(!r.clashes.is_empty(), meets, "{:?}", r.clashes);
        let mine = BEFORE.replace(his, "تعديلي");
        assert_eq!(k.file(), if meets { mine.clone() } else { mine.replace("قهوة", "قهوة 18") });
        if meets {
            // his own whole: nothing of the other one comes in
            let c = r.clashes[0].id.clone();
            k.e.act(|r| r.settle_clash(&k.id, &c, &[])).unwrap();
            assert_eq!(k.file(), mine);
            assert!(get(&k.e, &k.id).clashes.is_empty());
        }
        k.e.close().await;
        let work = d.join("rooms").join(&k.id).join("work");
        assert!(std::fs::read_dir(work).into_iter().flatten().count() <= 1, "the copies are thrown away");
        away(&d);
    }
}
