//! A long talk in two languages, branched, answered and carried on, then the app closed and opened again: the first talk is as it was.
mod common;
use batriq_core::chat::paper;
use batriq_core::model::{Rule, Who};
use batriq_core::words::Lang;
use batriq_engine::NewRoom;
use batriq_runtime::Engine;
use common::{Members, World, away, dir};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

async fn begin(d: &Path, m: &Members) -> Engine {
    let w = Arc::new(World::default());
    *w.answer.lock().unwrap() = Some(m.answer(Duration::from_millis(5), Arc::new(Mutex::default())));
    let e = common::engine(d, w, &Who::MEMBERS).await;
    e.act(|r| r.set_study(false));
    e
}
async fn quiet(e: &Engine, id: &str, n: usize) {
    let end = Instant::now() + Duration::from_secs(60);
    while e.see(|r| r.get(id).is_none_or(|x| x.messages.len() < n || x.turn.is_some() || !x.side.is_empty())) {
        assert!(Instant::now() < end, "it never became quiet");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
#[tokio::test(flavor = "multi_thread")]
async fn a_branch_leaves_the_first_talk_whole() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("chats");
    let e = begin(&d, &m).await;
    let new = NewRoom { title: "مقهى النخلة".into(), team: Who::MEMBERS.to_vec(), ..Default::default() };
    let id = e.act(|r| r.create(new)).unwrap();
    let pic = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png")).unwrap();
    for i in 0..12 {
        let image = (i == 4).then(|| e.see(|r| r.attach(&id, &pic)).unwrap());
        let text = if i % 2 == 0 {
            format!("سؤال {i}: كيف القائمة؟")
        } else {
            format!("Question {i}: is `menu.html` ready?")
        };
        let had = e.see(|r| r.get(&id).unwrap().messages.len());
        e.act(|r| r.send(&id, &text, &[Who::Claude], image)).unwrap();
        quiet(&e, &id, had + 2).await;
    }
    let first = e.see(|r| r.get(&id).unwrap().messages.clone());
    let with = first.iter().position(|m| m.image.is_some()).expect("the message with a picture");
    let at = first[with + 5].id.clone();
    e.act(|r| r.pin(&id, &at, true)).unwrap();
    e.act(|r| r.set_rule(&id, None, batriq_core::model::Op::Web, Some(Rule::Never))).unwrap();

    // from a message in the middle, and from his own words said differently
    let b = e.act(|r| r.fork(&id, &at, true)).unwrap();
    let new = e.see(|r| r.get(&b.id).unwrap().clone());
    assert_eq!(new.messages.len(), with + 6);
    assert!(new.messages.iter().zip(&first).all(|(a, b)| a.text == b.text && a.at == b.at && a.from == b.from));
    assert_eq!(new.origin.as_ref().map(|o| (o.room.as_str(), o.message.as_str())), Some((id.as_str(), at.as_str())));
    assert_eq!(new.rights.rules.get(&batriq_core::model::Op::Web), Some(&Rule::Never), "its restrictions go with it");
    let w = e.act(|r| r.fork(&id, &first[with].id, false)).unwrap();
    assert_eq!((w.text.as_str(), e.see(|r| r.get(&w.id).unwrap().messages.len())), (first[with].text.as_str(), with));
    let its = w.image.expect("its picture goes with the words");
    assert_eq!(std::fs::read(e.see(|r| r.file_of(&w.id, &its)).unwrap()).unwrap(), pic);
    let theirs = first.iter().find(|m| m.from == Some(Who::Claude)).unwrap();
    assert!(e.act(|r| r.fork(&id, &theirs.id, false)).is_err(), "only his own words are his to change");

    // an answer to one message of the branch, and nothing of it reaches the first
    let had = e.see(|r| r.get(&b.id).unwrap().messages.len());
    let of = new.messages[1].id.clone();
    e.act(|r| r.send_about(&b.id, "وضّح أكثر", &[Who::Claude], None, Some(of.clone()), "")).unwrap();
    quiet(&e, &b.id, had + 2).await;
    e.see(|r| assert_eq!(r.get(&b.id).unwrap().messages[had].reply.as_ref(), Some(&of)));
    assert_eq!(e.see(|r| r.get(&id).unwrap().messages.clone()), first);
    // and each is found where it was said
    let found = e.see(|r| r.said("سؤال 0", 9));
    assert!(!found.is_empty() && found.iter().all(|s| s.room == id), "{found:?}");
    let c = e.act(|r| r.carry(&id, "الهدف: صفحة للمقهى")).unwrap();

    // closed, and opened again
    assert!(e.close().await);
    drop(e);
    let e = begin(&d, &m).await;
    e.see(|r| {
        let x = r.get(&id).unwrap();
        assert_eq!((&x.messages, x.pins.as_slice()), (&first, std::slice::from_ref(&at)));
        let y = r.get(&b.id).unwrap();
        assert_eq!(y.messages.len(), had + 2);
        assert_eq!(r.get(&c).unwrap().messages[0].text, "الهدف: صفحة للمقهى");
        // both, as files, name the picture that is on the disk
        for x in [x, y] {
            let p = paper(Lang::Ar, x, &x.title, false, |t| r.covered(&x.id, t));
            assert_eq!(p.said.len(), x.messages.iter().filter(|m| m.from != Some(Who::App)).count());
            assert_eq!(p.files.len(), 1);
            assert_eq!(std::fs::read(r.file_of(&x.id, p.files.keys().next().unwrap()).unwrap()).unwrap(), pic);
        }
    });
    // the first one is deleted, and the branch keeps its own picture
    e.act(|r| r.remove(&id)).unwrap();
    e.see(|r| {
        let y = r.get(&b.id).unwrap();
        let f = y.messages.iter().find_map(|m| m.image.clone()).unwrap();
        assert_eq!(std::fs::read(r.file_of(&b.id, &f).unwrap()).unwrap(), pic);
    });
    assert!(e.close().await);
    away(&d);
}
/// Going back in place, with the files and without, loses nothing. A moved talk keeps its privacy, and a kept answer is a file.
#[tokio::test(flavor = "multi_thread")]
async fn a_talk_goes_back_and_comes_forward_whole() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("rewind");
    let e = begin(&d, &m).await;
    let d = std::path::absolute(d).unwrap();
    let (here, there) = (d.join("first"), d.join("second"));
    for p in [&here, &there] {
        std::fs::create_dir_all(p).unwrap();
        std::fs::write(p.join("notes.md"), "v1\n").unwrap();
    }
    let new = |t: &str, f: &Path| NewRoom {
        title: t.into(),
        team: Who::MEMBERS.to_vec(),
        folder: Some(f.to_string_lossy().into_owned()),
        ..Default::default()
    };
    let id = e.act(|r| r.create(new("الأول", &here))).unwrap();
    let other = e.act(|r| r.create(new("الثاني", &there))).unwrap();
    for i in 0..4 {
        let had = e.see(|r| r.get(&id).unwrap().messages.len());
        e.act(|r| r.send(&id, &format!("سؤال {i}"), &[Who::Claude], None)).unwrap();
        quiet(&e, &id, had + 2).await;
    }
    let first = e.see(|r| r.get(&id).unwrap().messages.clone());
    // the files as they were before what came next, then changed
    e.act(|r| r.name_point(&id, "قبل")).unwrap();
    std::fs::write(here.join("notes.md"), "v2\n").unwrap();

    // the talk alone: the files stay
    let at = first[3].id.clone();
    let what = e.see(|r| r.rewind_of(&id, &at)).unwrap();
    assert_eq!(
        (what.messages, what.files.as_ref().map(|f| f.1.back.clone())),
        (first.len() - 4, Some(vec!["notes.md".into()]))
    );
    e.act(|r| r.rewind(&id, &at, false)).unwrap();
    assert_eq!(e.see(|r| r.get(&id).unwrap().messages.clone()), first[..4]);
    assert_eq!(std::fs::read_to_string(here.join("notes.md")).unwrap(), "v2\n");
    // something new is said, then the old part comes back and the new one waits in its place
    e.act(|r| r.send(&id, "كلام جديد", &[Who::Claude], None)).unwrap();
    quiet(&e, &id, 6).await;
    let when = e.see(|r| r.get(&id).unwrap().asides[0].at.clone());
    e.act(|r| r.bring_aside(&id, &when)).unwrap();
    e.see(|r| {
        let x = r.get(&id).unwrap();
        assert_eq!(x.messages, first);
        assert!(x.asides.len() == 1 && x.asides[0].messages[0].text == "كلام جديد");
    });
    // the talk and the files, and how the files were before that is kept
    e.act(|r| r.rewind(&id, &at, true)).unwrap();
    assert_eq!(std::fs::read_to_string(here.join("notes.md")).unwrap(), "v1\n");
    e.see(|r| assert!(r.get(&id).unwrap().points.iter().any(|p| p.kind == "back")));

    // it outlives the app
    let before = e.see(|r| r.get(&id).unwrap().clone());
    assert!(e.close().await);
    drop(e);
    let e = begin(&d, &m).await;
    e.see(|r| {
        assert_eq!((&r.get(&id).unwrap().messages, &r.get(&id).unwrap().asides), (&before.messages, &before.asides))
    });

    // an answer becomes a file once, and a word of his does not
    let (his, theirs) = (before.messages[2].id.clone(), before.messages[3].id.clone());
    let file = e.act(|r| r.keep_answer(&id, &theirs)).unwrap();
    assert_eq!(e.act(|r| r.keep_answer(&id, &theirs)).unwrap(), file);
    assert!(std::fs::read_to_string(here.join(&file)).unwrap().contains(before.messages[3].text.trim()));
    assert!(e.act(|r| r.keep_answer(&id, &his)).is_err());

    // it moves with its hidden words, and the first one is archived whole
    e.act(|r| r.keep_word(&id, "سر النخلة", true)).unwrap();
    assert!(e.act(|r| r.move_talk(&id, &id)).is_err());
    let new = e.act(|r| r.move_talk(&id, &other)).unwrap();
    e.see(|r| {
        let (a, b) = (r.get(&id).unwrap(), r.get(&new).unwrap());
        assert!(a.archived && a.messages == before.messages);
        assert!(b.messages.iter().zip(&a.messages).all(|(x, y)| x.text == y.text));
        assert_eq!(b.folder.as_ref().map(|f| f.to_lowercase()), Some(there.to_string_lossy().to_lowercase()));
        assert_eq!(b.veil, ["سر النخلة"]);
    });
    assert_eq!(std::fs::read_to_string(there.join("notes.md")).unwrap(), "v1\n");

    // the second project goes to another place: closed where it was closed, and with no leave he gave here
    use batriq_core::model::Op;
    e.act(|r| r.set_rule(&new, None, Op::Web, Some(Rule::Never))).unwrap();
    e.act(|r| r.set_rule(&new, None, Op::Write, Some(Rule::Allow))).unwrap();
    let key = e.see(|r| r.notes_key(&new)).unwrap();
    e.act(|r| r.remember(Some(&key), "الألوان دافية")).unwrap();
    let (root, files, paper) = e.see(|r| r.parcel(&new)).unwrap();
    assert!(files.contains(&"notes.md".to_string()) && root.join("notes.md").exists());
    let words = serde_json::to_string(&paper).unwrap();
    assert!(!words.contains("سر النخلة") && paper.hidden == 1);
    let zip = d.join("p.zip");
    batriq_system::parcel::write(&root, &files, &words, &zip).unwrap();
    let third = d.join("third");
    batriq_system::parcel::open_into(&zip, &third).unwrap();
    let p = batriq_engine::Rooms::parcel_says(&batriq_system::parcel::paper(&zip).unwrap()).unwrap();
    let (x, n) = e.act(|r| r.parcel_in(&p, &third)).unwrap();
    assert_eq!(n, 1);
    e.see(|r| {
        let l = &r.get(&x).unwrap().rights.rules;
        assert_eq!((l.get(&Op::Web), l.get(&Op::Write)), (Some(&Rule::Never), None));
    });
    assert!(batriq_engine::Rooms::parcel_says("{}").is_err());
    e.close().await;
    away(&d);
}
