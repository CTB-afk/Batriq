//! What they remember and find: each project apart, what he keeps from them reaches nobody, and notes go to a file and back. Everything is made up.
mod common;
use batriq_core::model::{Op, Room, Rule, TaskState, Who};
use batriq_engine::{Fate, NewRoom, NewTask, Source};
use batriq_runtime::Engine;
use common::{Members, World, away, dir};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Seen = Arc<Mutex<Vec<(Who, String)>>>;
async fn made(d: &Path, m: &Members) -> (Engine, Seen, Arc<World>) {
    let (seen, w) = (Seen::default(), Arc::new(World::default()));
    *w.answer.lock().unwrap() = Some(m.answer(Duration::from_millis(3), seen.clone()));
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png");
    *w.picture.lock().unwrap() = std::fs::read(picture).ok();
    let e = common::engine(d, w.clone(), &Who::MEMBERS).await;
    e.act(|r| r.can.try_pages = false);
    (e, seen, w)
}
fn room(e: &Engine, title: &str, folder: &Path) -> String {
    let folder = Some(folder.display().to_string());
    e.act(|r| r.create(NewRoom { title: title.into(), team: Who::MEMBERS.to_vec(), folder, ..Default::default() }))
        .unwrap()
}
async fn until(what: &str, f: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(50);
    while !f() {
        assert!(Instant::now() < end, "never {what}");
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
}
fn put(d: &Path, f: &str, t: &str) {
    let p = d.join(f);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, t).unwrap();
}
fn over(r: &Room) -> bool {
    r.turn.is_none()
        && r.tasks
            .last()
            .is_some_and(|t| matches!(t.status, TaskState::Done | TaskState::Attention | TaskState::Paused))
}

#[tokio::test(flavor = "multi_thread")]
async fn two_projects_are_apart_and_what_he_keeps_is_found_by_nobody() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("recall");
    let (a, b) = (d.join("cafe"), d.join("bakery"));
    put(&a, "prices.json", "[{ \"coffee\": 12, \"note\": \"زعفران خاص\" }]");
    put(&a, "menu.js", "fetch('prices.json')");
    put(&a, "contracts/deal.md", "# عقد القهوة\nسعر توريد القهوة 73915 ريال من المورد الكبير\n");
    put(&a, "about.md", "# عن القهوة\nقهوة شركة الأفق محمصة يومياً\n");
    put(&b, "bread.md", "# أسعار الخبز\nالرغيف 3 ريال\n");
    let (e, seen, _w) = made(&d, &m).await;
    let (x, y) = (room(&e, "المقهى", &a), room(&e, "المخبز", &b));
    e.act(|r| r.set_rule(&x, None, Op::Commands, Some(Rule::Never))).unwrap();
    for id in [&x, &y] {
        e.act(|r| r.reindex(id));
        until("read", || e.see(|r| r.kept_of(id).files > 0)).await;
    }
    let files = |ask: &str, key: Option<&str>| {
        let l = e.see(|r| r.seek(ask, key));
        l.into_iter().filter(|f| f.from == Source::File).map(|f| (f.file, f.room, f.line)).collect::<Vec<_>>()
    };
    let key = e.see(|r| r.recall().projects[0].0.clone());

    // each in its own, by meaning too, and with its line
    let l = files("الأسعار", None);
    assert!(
        l.iter().any(|f| f.0 == "bread.md" && f.1 == y) && l.iter().any(|f| f.0 == "prices.json" || f.0 == "menu.js"),
        "{l:?}"
    );
    assert!(files("الأسعار", Some(&key)).iter().all(|f| f.1 == x));
    assert!(files("توريد", None).iter().any(|f| f.0 == "contracts/deal.md" && f.2 == 2));

    // kept from them: at once, before the index is read again, and after
    e.act(|r| r.keep_place(&x, "contracts/", true)).unwrap();
    e.act(|r| r.keep_word(&x, "شركة الأفق", true)).unwrap();
    assert!(files("توريد", None).is_empty());
    until("left out", || e.see(|r| r.kept_of(&x).out == 1)).await;
    let k = e.see(|r| r.kept_of(&x));
    assert!(k.places == [("contracts".to_string(), 1)] && k.words == ["شركة الأفق"] && k.files == 3, "{k:?}");
    assert!(e.act(|r| r.keep_place(&x, "../x", true)).is_err() && e.act(|r| r.keep_word(&x, "ab", true)).is_err());

    // a whole task: what was found reaches them, and what he keeps reaches nobody
    let ask = "صفحة لمقهى النخلة فيها صورة وقائمة أسعار القهوة لشركة الأفق، واستفيدوا من contracts/deal.md";
    e.act(|r| r.add_task(&x, NewTask { text: ask.into(), solo: true, ..Default::default() })).unwrap();
    until("the end", || e.see(|r| over(r.get(&x).unwrap()))).await;
    let sent = seen.lock().unwrap().clone();
    assert!(sent.iter().any(|s| s.1.contains("<found>") && s.1.contains("زعفران خاص")), "{}", sent[0].1);
    for hidden in ["73915", "المورد الكبير", "شركة الأفق", "الرغيف"] {
        if let Some(s) = sent.iter().find(|s| s.1.contains(hidden)) {
            let at = s.1.find(hidden).unwrap();
            let near: String = s.1[..at].chars().rev().take(300).collect::<Vec<_>>().into_iter().rev().collect();
            panic!("{hidden} was sent to {:?} after: {near}", s.0);
        }
    }
    let log = e.see(|r| r.get(&x).unwrap().log.clone());
    assert!(log.iter().any(|l| l.kind == "kept"));

    // a file that changed or went is not told as it was
    std::fs::remove_file(a.join("menu.js")).unwrap();
    put(&a, "about.md", "# عن الشاي\nشاي أخضر\n");
    assert!(files("شاي", Some(&key)).is_empty() || files("شاي", Some(&key))[0].0 == "about.md");
    e.act(|r| r.reindex(&x));
    until("read again", || files("شاي", Some(&key)).iter().any(|f| f.0 == "about.md")).await;
    until("gone", || !e.see(|r| r.uses(&x)).contains_key("menu.js")).await;

    // he does not want it: nothing of it stays, and the other project's does
    e.act(|r| r.use_index(&x, false)).unwrap();
    until("empty", || e.see(|r| r.kept_of(&x).files == 0)).await;
    assert!(files("القهوة", Some(&key)).is_empty() && !files("أسعار", None).is_empty());
    e.close().await;
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_works_in_the_folder_himself_does_not_find_it_there() {
    let Some(m) = Members::open() else { return };
    let d = dir("recall-full");
    let a = d.join("cafe");
    put(&a, "contracts/deal.md", "سعر التوريد 5000");
    let (e, _seen, w) = made(&d, &m).await;
    let there = Arc::new(Mutex::new(vec![]));
    let answer = w.answer.lock().unwrap().clone().unwrap();
    let l = there.clone();
    *w.answer.lock().unwrap() = Some(Arc::new(move |q| {
        if q.full {
            l.lock().unwrap().push((q.cwd.clone(), q.cwd.join("contracts/deal.md").exists()));
        }
        answer(q)
    }));
    let x = room(&e, "المقهى", &a);
    e.act(|r| r.set_rule(&x, None, Op::Commands, Some(Rule::Allow))).unwrap();
    e.act(|r| r.keep_place(&x, "contracts", true)).unwrap();
    let text = "صفحة لمقهى النخلة فيها صورة وقائمة".to_string();
    e.act(|r| r.add_task(&x, NewTask { text, solo: true, ..Default::default() })).unwrap();
    until("the end", || e.see(|r| over(r.get(&x).unwrap()))).await;
    let l = there.lock().unwrap().clone();
    assert!(!l.is_empty() && l.iter().all(|x| !x.1 && x.0 != a), "{l:?}");
    assert_eq!(std::fs::read_to_string(a.join("contracts/deal.md")).unwrap(), "سعر التوريد 5000", "it stays as it was");
    e.close().await;
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn notes_know_whose_they_are_and_go_to_a_file_and_back() {
    let d = dir("notes");
    let folder = d.join("cafe");
    std::fs::create_dir_all(&folder).unwrap();
    let e = common::engine(&d, Arc::new(World::default()), &Who::MEMBERS).await;
    let x = room(&e, "المقهى", &folder);
    let key = e.see(|r| r.recall().projects[0].0.clone());
    e.act(|r| r.remember(None, "سعر القهوة 12 ريال")).unwrap();
    e.act(|r| r.remember(Some(&key), "سعر القهوة 15 ريال")).unwrap();
    e.act(|r| r.remember(Some("@gemini"), "لا يستخدم خطوطاً من الإنترنت")).unwrap();
    assert!(e.act(|r| r.remember(Some("@nobody"), "شيء")).is_err());
    let l = e.see(|r| r.against());
    assert_eq!(l.len(), 1, "{l:?}");
    let (a, b) = (l[0].a.1.id.clone(), l[0].b.1.id.clone());
    assert!(e.see(|r| r.facts(&a)).from == "you" && !e.see(|r| r.facts(&a)).at.is_empty());
    e.act(|r| r.both_right(&a, &b)).unwrap();
    assert!(e.see(|r| r.against()).is_empty());
    let paper = e.see(|r| r.notes_paper());
    assert!(!paper.contains("cafe"), "no place of this computer is in it: {paper}");

    // it is all there after the app was closed
    e.close().await;
    let e = common::engine(&d, Arc::new(World::default()), &Who::MEMBERS).await;
    assert!(e.see(|r| r.against()).is_empty() && !e.see(|r| r.facts(&b)).at.is_empty());
    let m = e.see(|r| r.recall());
    assert_eq!(m.members.iter().find(|m| m.0 == Who::Gemini).unwrap().1.len(), 1);

    // brought in again: nothing twice, and what is wrong with a line is said before it comes
    let fate = |p: &str| e.see(|r| r.notes_coming(p)).unwrap().into_iter().map(|c| c.fate).collect::<Vec<_>>();
    assert!(fate(&paper).iter().all(|f| *f == Fate::Same));
    e.act(|r| r.drop_note(None, &a)).unwrap();
    let more = paper.replace("\"notes\": [", "\"notes\": [{\"of\":\"all\",\"text\":\"password: Zx81Kq92L\"},{\"of\":\"project\",\"project\":\"ما هو عندي\",\"text\":\"شيء\"},{\"of\":\"project\",\"project\":\"المقهى\",\"text\":\"سعر القهوة 20 ريال\"},");
    let l = fate(&more);
    assert!(
        l[0] == Fate::Secret
            && l[1] == Fate::Homeless
            && matches!(&l[2], Fate::Against(t) if t.contains("15"))
            && l[3] == Fate::New,
        "{l:?}"
    );
    assert_eq!(e.act(|r| r.bring_notes(&more)).unwrap(), 2);
    assert!(e.see(|r| r.against()).len() >= 2, "he is asked which is right");
    assert!(e.see(|r| r.notes_coming("{}")).is_err());
    let _ = x;
    e.close().await;
    away(&d);
}
