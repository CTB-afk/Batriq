//! The rows locked on the disk: nothing of his can be read in the file, all of it comes back with the key, and nothing is lost on the way or without it.
use batriq_core::memory::{Memory, Note};
use batriq_core::model::{Goal, Message, Removed, Room, Task};
use batriq_storage::seal::{Key, is_plain, opens, plain_copies};
use batriq_storage::{Batch, Opened, SCHEMA, Store, StoreError, copies, try_copy};
use serde_json::json;
use std::path::{Path, PathBuf};

fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.test-data/store").join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
const SECRET: &str = "كلام-ما-ينقرأ";
fn some() -> Batch {
    let say = |i| Message { id: format!("m{i}"), text: format!("{SECRET} {i}"), ..Default::default() };
    let task = Task {
        id: "t".into(),
        text: SECRET.into(),
        goals: vec![Goal { id: "g".into(), title: SECRET.into(), ..Default::default() }],
        ..Default::default()
    };
    let room = |n: usize| Room {
        id: format!("room-{n}"),
        title: format!("{SECRET} {n}"),
        messages: (0..40).map(say).collect(),
        tasks: vec![task.clone()],
        ..Default::default()
    };
    let mut memory = Memory::default();
    memory.prefs.push(Note { id: "1".into(), text: SECRET.into() });
    memory.projects.insert(format!("f:\\{SECRET}"), vec![Note { id: "2".into(), text: "خاص".into() }]);
    Batch {
        rooms: vec![room(1), room(2)],
        removed: Some(vec![Removed { id: "room-2".into(), title: SECRET.into(), ..Default::default() }]),
        memory: Some(memory),
        settings: vec![("settings".into(), json!({ "said": SECRET }))],
        ..Default::default()
    }
}
/// Is it anywhere in the file, or in what is written beside it?
fn readable(file: &Path) -> bool {
    let all = std::fs::read_dir(file.parent().unwrap()).unwrap().flatten().map(|f| f.path()).filter(|p| p.is_file());
    all.map(|p| std::fs::read(p).unwrap()).any(|b| b.windows(SECRET.len()).any(|w| w == SECRET.as_bytes()))
}
fn same(s: &mut Store, b: &Batch) {
    let all = s.everything().unwrap();
    assert_eq!(all.rooms, b.rooms[..1]);
    assert_eq!(s.room("room-2").unwrap().as_ref(), b.rooms.get(1));
    assert_eq!((Some(all.memory), Some(all.removed)), (b.memory.clone(), b.removed.clone()));
    assert_eq!(all.settings.into_iter().collect::<Vec<_>>(), b.settings);
}
#[test]
fn nothing_is_readable_on_the_disk_and_all_of_it_comes_back() {
    let f = dir("seal").join("batriq.db");
    let (mut s, _) = Store::open(&f).unwrap();
    let mut b = some();
    s.write(&b).unwrap();
    s.daily(false, 7).unwrap();
    assert!(readable(&f));
    let key = Key::fresh();
    s.seal(true, &key).unwrap();
    assert!(!readable(&f) && s.sealed());
    same(&mut s, &b);
    // what is written later is locked too, and only what changed is written
    b.rooms[0].messages.pop();
    b.rooms[0].messages[3].text = format!("{SECRET} جديد");
    s.write(&Batch { rooms: vec![b.rooms[0].clone()], memory: b.memory.clone(), ..Default::default() }).unwrap();
    assert!(!readable(&f));
    let copy = f.with_file_name("backups").join("now-1.db");
    s.copy(&copy).unwrap();
    assert!(!is_plain(&copy) && plain_copies(&f).len() == 1 && copies(&f).len() == 2, "{:?}", copies(&f));
    drop(s);
    // without the key, or with another, it says so. Nothing is touched, and nothing is taken for damage
    let was = std::fs::read(&f).unwrap();
    for k in [None, Some(Key::fresh())] {
        assert!(matches!(Store::open_with(&f, k.as_ref()), Err(StoreError::Locked)));
        assert!(matches!(try_copy(&copy, k.as_ref()), Err(StoreError::Locked)));
    }
    assert!(std::fs::read(&f).unwrap() == was && copies(&f).len() == 2);
    // what he wrote down is enough, however he writes it
    let said = key.code().to_lowercase().replace('-', " ").replace('0', "o").replace('1', "l");
    let again = Key::from_code(&said).unwrap();
    assert!(opens(&f, &again) && !opens(&f, &Key::fresh()) && Key::from_code("abc").is_none());
    let (mut s, how) = Store::open_with(&f, Some(&again)).unwrap();
    assert_eq!(how, Opened::Fine);
    same(&mut s, &b);
    assert_eq!(try_copy(&copy, Some(&again)).unwrap().rooms, 1);
    // back to an old copy that anybody can read: it is locked as he chose
    let old = plain_copies(&f).remove(0);
    s.replace(&old).unwrap();
    assert!(s.sealed() && !readable(&f));
    same(&mut s, &some());
    // and unlocked again
    s.seal(false, &again).unwrap();
    assert!(readable(&f) && !s.sealed());
    same(&mut s, &some());
    s.replace(&copy).unwrap();
    assert!(!s.sealed());
    same(&mut s, &b);
}
#[test]
fn a_row_put_in_the_place_of_another_does_not_open() {
    let f = dir("seal-swap").join("batriq.db");
    let key = Key::fresh();
    let (mut s, _) = Store::open(&f).unwrap();
    s.write(&some()).unwrap();
    s.seal(true, &key).unwrap();
    drop(s);
    let db = rusqlite::Connection::open(&f).unwrap();
    let v: u32 = db.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
    assert!(v > SCHEMA, "an older version takes it for a newer one, and leaves it alone");
    db.execute("UPDATE message SET data = (SELECT data FROM message WHERE room = 'room-1' AND pos = 1) WHERE room = 'room-1' AND pos = 2", []).unwrap();
    drop(db);
    let (mut s, _) = Store::open_with(&f, Some(&key)).unwrap();
    assert!(matches!(s.everything(), Err(StoreError::Damaged(_))));
}
