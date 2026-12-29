//! What is kept comes back as it was, also after a fault. The old data was made up with the first version itself.
use batriq_core::memory::Note;
use batriq_core::model::{Goal, Message, Removed, Room, Task, Who};
use batriq_storage::{Batch, Opened, Store, copies, import};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn top(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(p)
}
/// A folder of its own for one test, empty at the start.
fn place(name: &str) -> PathBuf {
    let d = top(".test-data/store").join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn room(n: usize) -> Room {
    let goal =
        |i| Goal { id: format!("g{i}"), title: format!("هدف {i}"), member: Some(Who::Gemini), ..Default::default() };
    let task = |i| Task {
        id: format!("t{i}"),
        text: "اعمل صفحة".into(),
        goals: (0..3).map(goal).collect(),
        ..Default::default()
    };
    let say = |i| Message {
        id: format!("m{i}"),
        from: Some(Who::User),
        text: format!("رسالة {i} with English 😀"),
        at: "2026-01-01T00:00:00.000Z".into(),
        ..Default::default()
    };
    let mut r = Room {
        v: 2,
        id: format!("room-{n}"),
        title: format!("مشروع {n}"),
        messages: (0..20).map(say).collect(),
        tasks: (0..2).map(task).collect(),
        ..Default::default()
    };
    r.more.insert("fromTheFuture".into(), json!({ "a": [1, null, ""] }));
    r
}
fn batch(rooms: Vec<Room>) -> Batch {
    Batch { rooms, ..Default::default() }
}

#[test]
fn only_what_changed_is_written_and_all_of_it_comes_back() {
    let f = place("changes").join("batriq.db");
    let (mut s, how) = Store::open(&f).unwrap();
    assert_eq!(how, Opened::New);
    let (mut a, b) = (room(1), room(2));
    s.write(&batch(vec![a.clone(), b.clone()])).unwrap();
    a.messages.remove(3);
    a.messages.push(Message { id: "last".into(), text: "آخر".into(), ..Default::default() });
    a.tasks[0].goals.pop();
    a.tasks[1].goals[1].note = "تغيّر".into();
    s.write(&batch(vec![a.clone()])).unwrap();
    a.tasks.pop();
    s.write(&batch(vec![a.clone()])).unwrap();
    a.tasks.push(room(9).tasks.remove(1));
    s.write(&batch(vec![a.clone()])).unwrap();
    let mut other = Batch { settings: vec![("settings".into(), json!({ "v": 2 }))], ..Default::default() };
    let mut m = batriq_core::memory::Memory::default();
    m.prefs.push(Note { id: "1".into(), text: "بالعربي".into() });
    m.projects.insert("f:\\x".into(), vec![Note { id: "2".into(), text: "خاص".into() }]);
    other.memory = Some(m.clone());
    other.removed = Some(vec![Removed { id: b.id.clone(), title: b.title.clone(), ..Default::default() }]);
    s.write(&other).unwrap();
    drop(s);
    let (mut s, how) = Store::open(&f).unwrap();
    assert_eq!(how, Opened::Fine);
    let all = s.everything().unwrap();
    assert_eq!(all.rooms, vec![a]);
    assert_eq!(s.room(&b.id).unwrap(), Some(b), "a removed room can come back");
    assert_eq!((all.memory, all.removed.len(), &all.settings["settings"]["v"]), (m, 1, &json!(2)));
}

#[test]
fn a_damaged_file_gives_way_to_the_last_good_copy_and_is_kept() {
    let d = place("damaged");
    let f = d.join("batriq.db");
    let (mut s, _) = Store::open(&f).unwrap();
    s.write(&batch((0..30).map(room).collect())).unwrap();
    assert!(s.daily(false, 7).unwrap() && !s.daily(false, 7).unwrap() && !s.daily(true, 7).unwrap(), "one copy a day");
    assert_eq!(copies(&f).len(), 1);
    drop(s);
    let mut b = std::fs::read(&f).unwrap();
    for x in &mut b[8192..60_000] {
        *x = 0xaa;
    }
    std::fs::write(&f, &b).unwrap();
    let (mut s, how) = Store::open(&f).unwrap();
    assert!(matches!(how, Opened::Restored(_)), "{how:?}");
    assert_eq!(s.everything().unwrap().rooms.len(), 30);
    drop(s);
    let kept = || {
        std::fs::read_dir(&d)
            .unwrap()
            .flatten()
            .filter(|f| f.file_name().to_string_lossy().contains(".damaged-"))
            .count()
    };
    assert!(kept() > 0);
    // with nothing to go back to, he is told, and no empty one takes its place
    std::fs::remove_dir_all(d.join("backups")).unwrap();
    std::fs::write(&f, &b).unwrap();
    assert!(Store::open(&f).is_err());
    assert!(!f.exists());
}

#[test]
fn one_damaged_project_is_set_apart_and_the_others_open() {
    let f = place("apart").join("batriq.db");
    let (mut s, _) = Store::open(&f).unwrap();
    s.write(&batch((0..4).map(room).collect())).unwrap();
    drop(s);
    let row = |sql: &str| {
        let db = rusqlite::Connection::open(&f).unwrap();
        db.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap()
    };
    let bad = "UPDATE goal SET data = json_set(data, '$.member', 'nobody-known') WHERE room = 'room-2' AND task = 1 AND pos = 1 RETURNING data";
    let was = row(bad);
    let (mut s, how) = Store::open(&f).unwrap();
    assert_eq!(how, Opened::Fine);
    assert!(s.everything().is_err(), "a copy that is not whole does not pass for one that is");
    let all = s.what_opens().unwrap();
    assert_eq!(all.rooms.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["room-0", "room-1", "room-3"]);
    assert_eq!(all.hurt.len(), 1);
    assert_eq!((all.hurt[0].room.as_str(), all.hurt[0].name.as_str()), ("room-2", "مشروع 2"));
    // work goes on, and what was set apart is as it was
    let mut a = all.rooms[0].clone();
    a.title = "تغيّر".into();
    s.write(&batch(vec![a])).unwrap();
    assert!(copies(&f).is_empty(), "nothing is rewritten, so nothing has to be copied");
    drop(s);
    assert_eq!(row("SELECT data FROM goal WHERE room = 'room-2' AND task = 1 AND pos = 1"), was);
    assert_eq!(row("SELECT CAST(count(*) AS TEXT) FROM message WHERE room = 'room-2'"), "20");
    // once it can be read, it is there again
    row(
        "UPDATE goal SET data = json_remove(data, '$.member') WHERE room = 'room-2' AND task = 1 AND pos = 1 RETURNING data",
    );
    let (mut s, _) = Store::open(&f).unwrap();
    assert_eq!(s.what_opens().unwrap().rooms.len(), 4);
}
#[test]
fn the_file_is_copied_before_a_list_with_a_damaged_part_is_written_again() {
    let f = place("apart-list").join("batriq.db");
    let (mut s, _) = Store::open(&f).unwrap();
    let gone = vec![Removed { id: "room-1".into(), title: "محذوف".into(), ..Default::default() }];
    s.write(&Batch { rooms: vec![room(0), room(1)], removed: Some(gone), ..Default::default() }).unwrap();
    drop(s);
    let db = rusqlite::Connection::open(&f).unwrap();
    db.execute("UPDATE removed SET data = '[7]'", []).unwrap();
    drop(db);
    for _ in 0..2 {
        let (mut s, _) = Store::open(&f).unwrap();
        let all = s.what_opens().unwrap();
        assert_eq!((all.rooms.len(), all.removed.len(), all.hurt.len()), (1, 0, 1));
        assert_eq!(copies(&f).len(), 1, "one copy, however often it is opened");
    }
}

#[test]
fn a_newer_file_is_left_alone() {
    let f = place("newer").join("batriq.db");
    drop(Store::open(&f).unwrap());
    rusqlite::Connection::open(&f).unwrap().pragma_update(None, "user_version", 99).unwrap();
    assert!(matches!(Store::open(&f), Err(batriq_storage::StoreError::Newer(99))));
    assert!(f.exists());
}

fn every_file(d: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    for f in std::fs::read_dir(d).unwrap().flatten() {
        if f.path().is_dir() {
            out.extend(every_file(&f.path()))
        } else {
            out.insert(f.path(), std::fs::read(f.path()).unwrap());
        }
    }
    out
}
fn json_of(p: PathBuf) -> Value {
    serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
}
fn brought_in(old: &Path, name: &str) {
    let before = every_file(old);
    let data = place(name);
    let (mut s, _) = Store::open(&data.join("batriq.db")).unwrap();
    let r = import(&mut s, old, &data).unwrap();
    println!("{r:?}");
    assert!(r.unreadable.is_empty() && r.rooms > 0);
    assert_eq!(before, every_file(old), "the old data is only read");
    let all = s.everything().unwrap();
    for room in &all.rooms {
        let v = json_of(old.join("rooms").join(&room.id).join("state.json"));
        assert_eq!(v["messages"].as_array().unwrap().len(), room.messages.len());
        for (a, b) in v["messages"].as_array().unwrap().iter().zip(&room.messages) {
            assert_eq!(
                (a["id"].as_str(), a["text"].as_str(), a["at"].as_str()),
                (Some(&*b.id), Some(&*b.text), Some(&*b.at))
            );
        }
        assert_eq!(v["tasks"].as_array().unwrap().len(), room.tasks.len());
    }
    let skills = json_of(old.join("skills.json"));
    assert_eq!(skills["skills"].as_array().unwrap().len(), all.skills.skills.len());
    // the second time changes nothing
    let again = import(&mut s, old, &data).unwrap();
    assert_eq!((again.rooms, again.removed, again.notes, again.past, again.already), (0, 0, 0, 0, r.rooms + r.removed));
    let then = s.everything().unwrap();
    assert_eq!((then.rooms, then.skills, then.memory), (all.rooms, all.skills, all.memory));
}
#[test]
fn the_old_data_comes_in_whole_and_once() {
    let old = top("crates/batriq-storage/tests/old");
    assert!(old.join("skills.json").exists());
    brought_in(&old, "import");
}
/// `OLD_DATA`: a copy of real data. Never the data itself.
#[test]
fn a_copy_of_real_data_comes_in_whole() {
    let Some(old) = std::env::var_os("OLD_DATA") else { return };
    brought_in(Path::new(&old), "real");
}
