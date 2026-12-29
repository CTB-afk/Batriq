//! Brings the data of the first version in, from its JSON files. They are only read.
//! Everything is first written to a copy of the database, read back and compared; only then does it take the place of the real one. A fault leaves the app as it was.
//! What is already here is never written over, so doing it twice does nothing the second time.
use crate::{Batch, Kept, Store, StoreError, at};
use batriq_core::memory::Memory;
use batriq_core::model::{Message, Removed, Room, Who};
use batriq_core::skills::Skills;
use batriq_core::when::{now, now_ms};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Report {
    pub from: String,
    pub at: String,
    pub rooms: usize,
    pub removed: usize,
    pub messages: usize,
    pub tasks: usize,
    pub goals: usize,
    pub notes: usize,
    pub skills: usize,
    pub past: usize,
    pub files: usize,
    pub bytes: u64,
    /// Rooms that were here before.
    pub already: usize,
    /// Rooms that could not be read, and why. They stay where they are.
    pub unreadable: Vec<(String, String)>,
    /// Rooms whose last save was damaged, read from the one before it.
    pub older: Vec<String>,
}

/// Is this the data of the first version?
pub fn looks_like_old(dir: &Path) -> bool {
    dir.join("settings.json").is_file() || dir.join("rooms").is_dir()
}
fn hash(b: &[u8]) -> [u8; 32] {
    Sha256::digest(b).into()
}
fn read(p: &Path) -> Kept<Option<Vec<u8>>> {
    match std::fs::read(p) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(at(p)(e)),
    }
}
/// A copy that is the same as the file, also when the first version is writing it now.
fn copy_same(from: &Path, to: &Path) -> Kept<Option<Vec<u8>>> {
    for _ in 0..5 {
        let Some(b) = read(from)? else { return Ok(None) };
        if let Some(d) = to.parent() {
            std::fs::create_dir_all(d).map_err(at(d))?;
        }
        std::fs::write(to, &b).map_err(at(to))?;
        if read(to)?.is_some_and(|x| x == b) && read(from)?.is_some_and(|x| hash(&x) == hash(&b)) {
            return Ok(Some(b));
        }
    }
    Err(StoreError::Import(format!("{} يتغير الآن. أغلق التطبيق القديم ثم جرّب.", from.display())))
}
fn value(b: Option<Vec<u8>>) -> Option<Value> {
    let b = b?;
    serde_json::from_slice(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)).ok()
}
/// Without what says nothing: those are not written.
fn lean(v: &Value) -> Value {
    match v {
        Value::Array(l) => l.iter().map(lean).collect(),
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), lean(v))).filter(|x| says(&x.1)).collect()),
        Value::Number(n) => {
            n.as_f64().filter(|x| x.fract() == 0.0 && x.abs() < 9e15).map_or(v.clone(), |x| (x as i64).into())
        }
        v => v.clone(),
    }
}
fn says(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(false) => false,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::Array(l) => !l.is_empty(),
        Value::Object(o) => !o.is_empty(),
        _ => true,
    }
}
/// The first place where two records differ, in a few words.
fn differs(a: &Value, b: &Value, at: &str) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let keys = x.keys().chain(y.keys().filter(|k| !x.contains_key(*k)));
            keys.into_iter().find_map(|k| {
                let none = Value::Null;
                differs(x.get(k).unwrap_or(&none), y.get(k).unwrap_or(&none), &format!("{at}/{k}"))
            })
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            x.iter().zip(y).enumerate().find_map(|(i, (a, b))| differs(a, b, &format!("{at}/{i}")))
        }
        _ if a == b => None,
        // an empty word at the end of a list is left out of a record, never out of a list
        _ if !says(a) && !says(b) => None,
        (Value::String(s), Value::Null) if usual(at, s) => None,
        _ => Some(at.to_string()),
    }
}
/// The usual state of a thing is understood when nothing is written.
fn usual(at: &str, s: &str) -> bool {
    let task = at.starts_with("/tasks/");
    match at.rsplit('/').next() {
        Some("type") => s == "file",
        Some("kind") => s == "chat" && !task,
        Some("status") if at.contains("/goals/") => s == "todo",
        Some("status") => s == if task { "queued" } else { "running" },
        _ => false,
    }
}
/// What the first version did when it read an old record.
fn grown(v: &mut Value) {
    for t in v["tasks"].as_array_mut().into_iter().flatten() {
        let goals = t["goals"].as_array().is_some_and(|l| !l.is_empty());
        let Some(o) = t.as_object_mut() else { continue };
        if o.contains_key("critic") {
            o.insert("criticSet".into(), true.into()); // decided, and perhaps nobody
        }
        if goals && o.get("planOk").is_none_or(Value::is_null) {
            o.insert("planOk".into(), true.into());
        }
    }
}
/// A room, and nothing of it lost.
fn room(mut v: Value) -> Result<Room, String> {
    if v["v"] != 2 {
        return Err("إصدار آخر".into());
    }
    grown(&mut v);
    let r: Room = serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
    let back = serde_json::to_value(&r).map_err(|e| e.to_string())?;
    match differs(&lean(&v), &lean(&back), "") {
        Some(at) => Err(format!("تغيّر عند القراءة: {at}")),
        None => Ok(r),
    }
}
/// A project without a folder of its own is known by its place in the app's data, which is another one now.
fn moved(key: &str, data: &Path) -> String {
    let parts: Vec<&str> = key.split('\\').collect();
    match parts.as_slice() {
        [.., "rooms", id, "output"] if id.len() == 36 => {
            data.join("rooms").join(id).join("output").to_string_lossy().to_lowercase()
        }
        _ => key.to_string(),
    }
}
struct Files {
    n: usize,
    bytes: u64,
}
/// Its pictures, drafts and results. The records members read are written again by the app itself.
fn files(from: &Path, to: &Path, top: bool, done: &mut Files) -> Kept {
    for f in std::fs::read_dir(from).map_err(at(from))? {
        let f = f.map_err(at(from))?;
        let (p, name) = (f.path(), f.file_name());
        let kind = f.file_type().map_err(at(&p))?;
        if kind.is_symlink() {
            continue; // leads somewhere else
        }
        let to = to.join(&name);
        if kind.is_dir() {
            std::fs::create_dir_all(&to).map_err(at(&to))?;
            files(&p, &to, false, done)?;
            continue;
        }
        let name = name.to_string_lossy();
        if top
            && (name.starts_with("state.")
                || ["removed.json", "team.json", "conversation.md", "tasks.md"].contains(&&*name))
        {
            continue;
        }
        let b = std::fs::read(&p).map_err(at(&p))?;
        if !read(&to)?.is_some_and(|x| x == b) {
            std::fs::write(&to, &b).map_err(at(&to))?;
            if !read(&to)?.is_some_and(|x| x == b) {
                return Err(StoreError::Import(format!("ما انتقل الملف كما هو: {}", p.display())));
            }
        }
        done.n += 1;
        done.bytes += b.len() as u64;
    }
    Ok(())
}

/// `old`: the folder of the first version. `data`: the folder of this one, where `store` is.
pub fn import(store: &mut Store, old: &Path, data: &Path) -> Kept<Report> {
    if !looks_like_old(old) {
        return Err(StoreError::Import("ما لقينا بيانات النسخة القديمة في هذا المجلد.".into()));
    }
    let same =
        |a: &Path, b: &Path| std::fs::canonicalize(a).ok().is_some_and(|a| std::fs::canonicalize(b).ok() == Some(a));
    if same(old, data) {
        return Err(StoreError::Import("هذا مجلد هذه النسخة نفسها.".into()));
    }
    let stamp = now_ms();
    let stage = data.join("imports").join(stamp.to_string());
    let have = store.everything()?;
    let known: Vec<&str> =
        have.rooms.iter().map(|r| r.id.as_str()).chain(have.removed.iter().map(|r| r.id.as_str())).collect();
    let mut report = Report { from: old.display().to_string(), at: now(), ..Default::default() };
    let mut b = Batch::default();
    let mut removed: Vec<Removed> = have.removed.clone();
    let mut found: Vec<(PathBuf, String)> = vec![];

    // ---- the rooms ----
    let mut dirs: Vec<PathBuf> =
        std::fs::read_dir(old.join("rooms")).into_iter().flatten().flatten().map(|f| f.path()).collect();
    dirs.sort();
    for d in dirs {
        let id = d.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let named = id.len() == 36 && id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-');
        if !named || (!d.join("state.json").exists() && !d.join("state.prev.json").exists()) {
            continue;
        }
        if known.contains(&id.as_str()) {
            report.already += 1;
            continue;
        }
        let keep = |name: &str| copy_same(&d.join(name), &stage.join("rooms").join(&id).join(name));
        let (last, before, note) = (keep("state.json")?, keep("state.prev.json")?, keep("removed.json")?);
        // only a save that is really damaged gives way to the one before it
        let (v, older) = match value(last) {
            Some(v) => (Some(v), false),
            None => (value(before), true),
        };
        let mut r = match v.ok_or_else(|| "تالف".to_string()).and_then(room) {
            Ok(r) => r,
            Err(why) => {
                tracing::warn!("{id}: {why}");
                report.unreadable.push((id, why));
                continue;
            }
        };
        if older {
            let text = "تلف ملف الحفظ عند آخر إغلاق، فرجعنا إلى الحفظ الذي قبله. قد تنقص آخر رسالة. النسخة التالفة باقية في مجلد السجل.";
            r.messages.push(Message {
                id: format!("{id}-older"),
                from: Some(Who::App),
                text: text.into(),
                at: now(),
                ..Default::default()
            });
            report.older.push(id.clone());
        }
        if r.id != id {
            report.unreadable.push((id, "رقمه غير رقم مجلده".into()));
            continue;
        }
        if let Some(note) = value(note) {
            let x = serde_json::from_value(note).unwrap_or_default();
            removed.push(Removed { id: id.clone(), ..x });
            r.gone = true;
            report.removed += 1;
        } else {
            report.rooms += 1;
        }
        report.messages += r.messages.len();
        report.tasks += r.tasks.len();
        report.goals += r.tasks.iter().map(|t| t.goals.len()).sum::<usize>();
        b.rooms.push(r);
        found.push((d, id));
    }
    b.removed = Some(removed);

    // ---- what he told them, and what they learned ----
    let keep = |name: &str| copy_same(&old.join(name), &stage.join(name)).map(value);
    if let Some(v) = keep("memory.json")? {
        let from: Memory =
            serde_json::from_value(v).map_err(|e| StoreError::Import(format!("الملاحظات القديمة ما انقرأت: {e}")))?;
        let mut m = have.memory.clone();
        let lists = from.projects.iter().map(|(k, l)| (Some(moved(k, data)), l));
        for (k, l) in std::iter::once((None, &from.prefs)).chain(lists) {
            for n in l {
                if m.knows(k.as_deref(), &n.text) {
                    continue;
                }
                match &k {
                    Some(k) => m.projects.entry(k.clone()).or_default().push(n.clone()),
                    None => m.prefs.push(n.clone()),
                }
                report.notes += 1;
            }
        }
        b.memory = Some(m);
    }
    if let Some(v) = keep("skills.json")? {
        let from: Skills = serde_json::from_value(v.clone())
            .map_err(|e| StoreError::Import(format!("المهارات القديمة ما انقرأت: {e}")))?;
        let back = serde_json::to_value(&from)?;
        for k in ["skills", "proposals", "past", "dropped", "refused", "chats"] {
            if let Some(at) = differs(&lean(&v[k]), &lean(&back[k]), k) {
                return Err(StoreError::Import(format!("المهارات تغيّرت عند القراءة: {at}")));
            }
        }
        let mut s = have.skills.clone();
        s.job = s.job.or(from.job.clone());
        for x in from.skills {
            match s.skills.iter_mut().find(|y| y.id == x.id) {
                // one that came with the app, and he had not touched it here
                Some(y) if y.versions.len() < 2 && y.uses.is_empty() && y.on && y.gone.is_none() => *y = x,
                Some(_) => continue,
                None => s.skills.push(x),
            }
            report.skills += 1;
        }
        for mut p in from.past {
            if !s.past.iter().any(|x| x.id == p.id) {
                p.key = p.key.map(|k| moved(&k, data));
                s.past.push(p);
                report.past += 1;
            }
        }
        for p in from.proposals {
            if !s.proposals.iter().any(|x| x.id == p.id) {
                s.proposals.push(p);
            }
        }
        for c in from.chats {
            if !s.chats.iter().any(|x| x.id == c.id) {
                s.chats.push(c);
            }
        }
        for (to, l) in [(&mut s.dropped, from.dropped), (&mut s.refused, from.refused)] {
            for x in l {
                if !to.contains(&x) {
                    to.push(x);
                }
            }
        }
        b.skills = Some(s);
    }
    // his choices, unless he has made some here
    for (name, file) in [("settings", "settings.json"), ("usage", "usage.json"), ("shelf", "shelf/index.json")] {
        if let Some(v) = keep(file)?.filter(|_| !have.settings.contains_key(name)) {
            b.settings.push((name.into(), v));
        }
    }

    // ---- their files ----
    let mut done = Files { n: 0, bytes: 0 };
    for (d, id) in &found {
        let to = data.join("rooms").join(id);
        std::fs::create_dir_all(&to).map_err(at(&to))?;
        files(d, &to, true, &mut done)?;
    }
    let shelf = old.join("shelf");
    if shelf.is_dir() && b.settings.iter().any(|s| s.0 == "shelf") {
        let to = data.join("shelf");
        std::fs::create_dir_all(&to).map_err(at(&to))?;
        files(&shelf, &to, false, &mut done)?;
        let _ = std::fs::remove_file(to.join("index.json")); // it is in the database now
    }
    (report.files, report.bytes) = (done.n, done.bytes);
    b.settings.push(("import".into(), serde_json::to_value(&report)?));

    // ---- into a copy, and back from it ----
    let copy = stage.join("batriq.db");
    store.copy(&copy)?;
    {
        let (mut s, _) = Store::open(&copy)?;
        s.everything()?;
        s.write(&b)?;
    }
    let (mut s, _) = Store::open(&copy)?;
    for r in &b.rooms {
        if s.room(&r.id)?.as_ref() != Some(r) {
            return Err(StoreError::Import(format!("ما انحفظ المشروع كما كان: {}", r.title)));
        }
    }
    let now_ = s.everything()?;
    let fine = b.memory.as_ref().is_none_or(|m| sorted(m) == sorted(&now_.memory))
        && b.skills.as_ref().is_none_or(|x| *x == now_.skills)
        && b.removed.as_ref().is_none_or(|x| x.len() == now_.removed.len())
        && now_.rooms.len() == have.rooms.len() + report.rooms
        && b.settings.iter().all(|(k, v)| now_.settings.get(k) == Some(v));
    if !fine {
        return Err(StoreError::Import("ما طابقت البيانات بعد نقلها، فما غيّرنا شيئاً.".into()));
    }
    drop(s);
    store.replace(&copy)?;
    let text = serde_json::to_vec_pretty(&json!(report))?;
    std::fs::write(stage.join("report.json"), text).map_err(at(&stage))?;
    let _ = std::fs::remove_file(&copy);
    Ok(report)
}
/// Each project's notes in one order: the database lists projects by name.
fn sorted(m: &Memory) -> (Vec<String>, Vec<(String, Vec<String>)>) {
    let ids = |l: &[batriq_core::memory::Note]| l.iter().map(|n| format!("{} {}", n.id, n.text)).collect::<Vec<_>>();
    let mut l: Vec<_> = m.projects.iter().filter(|p| !p.1.is_empty()).map(|(k, l)| (k.clone(), ids(l))).collect();
    l.sort();
    (ids(&m.prefs), l)
}
