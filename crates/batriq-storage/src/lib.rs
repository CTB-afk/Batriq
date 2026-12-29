//! Everything the app keeps, in one SQLite file. A change is written whole or not at all.
//! A damaged file is never written over: it is put beside, and the last good copy takes its place.
#![deny(unsafe_code)]
pub mod brain;
pub mod import;
pub mod named;
pub mod peek;
pub mod seal;

use crate::seal::{Key, MARK, SEALED, place};
use batriq_core::memory::{Memory, Note};
use batriq_core::model::{Goal, Message, Removed, Room, Task};
use batriq_core::skills::Skills;
use batriq_core::when::now_ms;
pub use import::{Report, import, looks_like_old};
use rusqlite::{Connection, OpenFlags, Transaction, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("record: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}: {1}")]
    File(PathBuf, std::io::Error),
    #[error("the database is damaged: {0}")]
    Damaged(String),
    /// Written by a later version of this app.
    #[error("the database is newer than this version ({0})")]
    Newer(u32),
    /// Locked, and the key that is known here does not open it.
    #[error("the records are locked with another key")]
    Locked,
    #[error("{0}")]
    Import(String),
}
pub type Kept<T = ()> = Result<T, StoreError>;
pub(crate) fn at(p: &Path) -> impl FnOnce(std::io::Error) -> StoreError + '_ {
    |e| StoreError::File(p.to_path_buf(), e)
}

/// Each one is run once, in this order, and never changed afterwards.
const STEPS: [&str; 1] = [include_str!("../sql/001_start.sql")];
/// The shape of the records this version writes.
pub const SCHEMA: u32 = STEPS.len() as u32;
/// How many of the copies made by themselves stay, as he may choose.
pub const COPIES: [usize; 3] = [7, 14, 30];

/// What changed, to be written together.
#[derive(Default, Clone)]
pub struct Batch {
    pub rooms: Vec<Room>,
    pub removed: Option<Vec<Removed>>,
    pub memory: Option<Memory>,
    pub skills: Option<Skills>,
    /// Settings and the other small things, by name.
    pub settings: Vec<(String, Value)>,
}
impl Batch {
    /// What came later takes the place of what came before.
    pub fn join(&mut self, b: Batch) {
        self.rooms.retain(|r| !b.rooms.iter().any(|x| x.id == r.id));
        self.rooms.extend(b.rooms);
        self.settings.retain(|s| !b.settings.iter().any(|x| x.0 == s.0));
        self.settings.extend(b.settings);
        self.removed = b.removed.or(self.removed.take());
        self.memory = b.memory.or(self.memory.take());
        self.skills = b.skills.or(self.skills.take());
    }
}
/// Everything as it was read.
#[derive(Default)]
pub struct Everything {
    pub rooms: Vec<Room>,
    pub removed: Vec<Removed>,
    pub memory: Memory,
    pub skills: Skills,
    pub settings: HashMap<String, Value>,
    /// What could not be read. It is still in the file as it was.
    pub hurt: Vec<Hurt>,
}
/// A record this version cannot read: one was damaged, or a later version wrote it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hurt {
    /// The project, or nothing when it is something else of his.
    pub room: String,
    /// The project's name when that much can be read, or the table.
    pub name: String,
    pub why: String,
}
/// What happened when the file was opened, when the owner should know.
#[derive(Debug, Clone, PartialEq)]
pub enum Opened {
    New,
    Fine,
    /// It was damaged. The copy that took its place, by its name.
    Restored(String),
}

type Place = (&'static str, String, i64, i64);
pub struct Store {
    db: Connection,
    file: PathBuf,
    /// What each row holds, so only a row that changed is written again.
    rows: HashMap<Place, u64>,
    key: Option<Key>,
    /// Every row is locked with that key.
    sealed: bool,
}
fn mark(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}
fn prepare(db: &Connection) -> rusqlite::Result<()> {
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
    db.pragma_update(None, "synchronous", "FULL")?; // on the disk before the next one, so a power cut loses nothing that was saved
    db.pragma_update(None, "foreign_keys", true)
}
fn version(db: &Connection) -> rusqlite::Result<u32> {
    db.pragma_query_value(None, "user_version", |r| r.get(0))
}
fn sound(db: &Connection) -> Kept {
    let said: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    let loose: i64 = db.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r.get(0))?;
    if said != "ok" {
        return Err(StoreError::Damaged(said));
    }
    if loose > 0 { Err(StoreError::Damaged(format!("{loose} loose rows"))) } else { Ok(()) }
}
fn beside(file: &Path, end: &str) -> PathBuf {
    let mut s = file.as_os_str().to_owned();
    s.push(end);
    s.into()
}
impl Store {
    /// Opens it, or makes it. A damaged one is put beside, never deleted.
    pub fn open(file: &Path) -> Kept<(Store, Opened)> {
        Store::open_with(file, None)
    }
    /// The same, with the key its rows may be locked with.
    pub fn open_with(file: &Path, key: Option<&Key>) -> Kept<(Store, Opened)> {
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d).map_err(at(d))?;
        }
        let new = !file.exists();
        match Store::open_as_is(file, key) {
            Ok(s) => Ok((s, if new { Opened::New } else { Opened::Fine })),
            Err(e @ (StoreError::Newer(_) | StoreError::Locked | StoreError::File(..))) => Err(e),
            Err(e) if new || !broken(&e) => Err(e),
            Err(e) => {
                tracing::error!("{e}");
                let stamp = now_ms();
                for end in ["", "-wal", "-shm"] {
                    let from = beside(file, end);
                    if from.exists() {
                        std::fs::rename(&from, beside(file, &format!(".damaged-{stamp}{end}"))).map_err(at(&from))?;
                    }
                }
                for copy in copies(file).into_iter().rev() {
                    std::fs::copy(&copy, file).map_err(at(file))?;
                    match Store::open_as_is(file, key) {
                        Ok(s) => {
                            let name = copy.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                            return Ok((s, Opened::Restored(name)));
                        }
                        Err(e) => tracing::error!("{}: {e}", copy.display()),
                    }
                    let _ = std::fs::remove_file(file);
                }
                // nothing to go back to: an empty one would look as if his work were gone, so he is told instead
                Err(e)
            }
        }
    }
    fn open_as_is(file: &Path, key: Option<&Key>) -> Kept<Store> {
        let mut db = Connection::open(file)?;
        prepare(&db)?;
        sound(&db)?;
        let whole = version(&db)?;
        let was = whole % SEALED;
        if was as usize > STEPS.len() {
            return Err(StoreError::Newer(was));
        }
        let sealed = seal::fits(&db, key)?;
        if was > 0 && (was as usize) < STEPS.len() {
            copy_to(&db, &folder(file).join(format!("before-v{}-{}.db", STEPS.len(), now_ms())))?;
        }
        for (i, sql) in STEPS.iter().enumerate().skip(was as usize) {
            let t = db.transaction()?;
            t.execute_batch(sql)?;
            t.pragma_update(None, "user_version", i as u32 + 1 + whole - was)?;
            t.commit()?;
        }
        Ok(Store { db, file: file.to_path_buf(), rows: HashMap::new(), key: key.cloned(), sealed })
    }
    pub fn file(&self) -> &Path {
        &self.file
    }

    // ---- reading ----
    fn list<T: DeserializeOwned>(&mut self, table: &'static str, sql: &str, of: &[&str]) -> Kept<Vec<(i64, T)>> {
        self.rows_of(table, sql, of)?.into_iter().map(|(under, x)| Ok((under, x?))).collect()
    }
    /// The same, with each row that does not open or is not understood left as a fault of its own.
    fn rows_of<T: DeserializeOwned>(
        &mut self,
        table: &'static str,
        sql: &str,
        of: &[&str],
    ) -> Kept<Vec<(i64, Kept<T>)>> {
        let key = self.key.as_ref().filter(|_| self.sealed);
        let first = *of.first().unwrap_or(&"");
        let mut st = self.db.prepare_cached(sql)?;
        let mut rows = st.query(rusqlite::params_from_iter(of))?;
        let mut out = vec![];
        while let Some(r) = rows.next()? {
            let (under, pos, mut data): (i64, i64, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
            if let Some(k) = key {
                match k.open(&place(table, first, under, pos), &data) {
                    Ok(s) => data = s,
                    Err(e) => {
                        out.push((under, Err(e)));
                        continue;
                    }
                }
            }
            self.rows.insert((table, first.to_string(), under, pos), mark(&data));
            out.push((under, serde_json::from_str(&data).map_err(StoreError::from)));
        }
        Ok(out)
    }
    /// One room, whole.
    pub fn room(&mut self, id: &str) -> Kept<Option<Room>> {
        let row = self.list::<Room>("room", "SELECT 0, 0, data FROM room WHERE id = ?", &[id])?.pop();
        let Some((_, mut room)) = row else { return Ok(None) };
        let sql = "SELECT 0, pos, data FROM message WHERE room = ? ORDER BY pos";
        room.messages = self.list::<Message>("message", sql, &[id])?.into_iter().map(|x| x.1).collect();
        let sql = "SELECT 0, pos, data FROM task WHERE room = ? ORDER BY pos";
        room.tasks = self.list::<Task>("task", sql, &[id])?.into_iter().map(|x| x.1).collect();
        let sql = "SELECT task, pos, data FROM goal WHERE room = ? ORDER BY task, pos";
        for (task, g) in self.list::<Goal>("goal", sql, &[id])? {
            if let Some(t) = room.tasks.get_mut(task as usize) {
                t.goals.push(g);
            }
        }
        Ok(Some(room))
    }
    /// Everything but the removed rooms: those are read when he brings one back. One record that cannot be read is a fault of the whole.
    pub fn everything(&mut self) -> Kept<Everything> {
        let all = self.all()?;
        match all.hurt.first() {
            Some(h) => Err(StoreError::Damaged(format!("{} {}: {}", h.room, h.name, h.why))),
            None => Ok(all),
        }
    }
    /// Everything that can be read. A damaged project is set apart and its rows are not touched, so one does not keep the others from opening.
    /// The small lists are written again as a whole, so the file is copied first when a part of one is missing.
    pub fn what_opens(&mut self) -> Kept<Everything> {
        let all = self.all()?;
        for h in &all.hurt {
            tracing::error!("a record cannot be read, and stays as it is: {} {}: {}", h.room, h.name, h.why);
        }
        let mut lost: Vec<String> = all.hurt.iter().filter(|h| h.room.is_empty()).map(|h| format!("{h:?}")).collect();
        if !lost.is_empty() {
            lost.sort();
            let to = folder(&self.file).join(format!("before-loss-{:x}.db", mark(&lost.join("\n"))));
            if !to.exists() {
                self.copy(&to)?;
            }
        }
        Ok(all)
    }
    /// The project's name, if nothing more of it can be read.
    fn name_of(&self, id: &str) -> String {
        let sql = "SELECT data FROM room WHERE id = ?";
        let Ok(mut s) = self.db.query_row(sql, [id], |r| r.get::<_, String>(0)) else { return String::new() };
        if let Some(k) = self.key.as_ref().filter(|_| self.sealed) {
            s = k.open(&place("room", id, 0, 0), &s).unwrap_or_default();
        }
        let v: Value = serde_json::from_str(&s).unwrap_or_default();
        v["title"].as_str().unwrap_or_default().to_string()
    }
    fn rest<T: DeserializeOwned>(
        &mut self,
        table: &'static str,
        sql: &str,
        of: &[&str],
        hurt: &mut Vec<Hurt>,
    ) -> Kept<Vec<T>> {
        let mut out = vec![];
        for (_, x) in self.rows_of(table, sql, of)? {
            match x {
                Ok(x) => out.push(x),
                Err(e) => {
                    let name = of.first().unwrap_or(&table).to_string();
                    hurt.push(Hurt { room: String::new(), name, why: e.to_string() });
                }
            }
        }
        Ok(out)
    }
    fn all(&mut self) -> Kept<Everything> {
        let ids: Vec<String> = {
            let mut st =
                self.db.prepare("SELECT id FROM room WHERE id NOT IN (SELECT room FROM removed) ORDER BY pos")?;
            st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?
        };
        let mut out = Everything::default();
        for id in ids {
            match self.room(&id) {
                Ok(r) => out.rooms.extend(r),
                Err(e @ (StoreError::Json(_) | StoreError::Damaged(_))) => {
                    out.hurt.push(Hurt { name: self.name_of(&id), room: id, why: e.to_string() });
                }
                Err(e) => return Err(e),
            }
        }
        let sql = "SELECT 0, pos, data FROM removed ORDER BY pos";
        out.removed = self.rest("removed", sql, &[], &mut out.hurt)?;
        {
            let key = self.key.as_ref().filter(|_| self.sealed);
            let mut st = self.db.prepare("SELECT project, id, text, pos FROM note ORDER BY project, pos")?;
            let mut rows = st.query([])?;
            while let Some(r) = rows.next()? {
                let (mut project, mut note): (String, _) = (r.get(0)?, Note { id: r.get(1)?, text: r.get(2)? });
                if let Some(k) = key {
                    match seal::open_note(k, &project, r.get(3)?, &note.text) {
                        Ok(x) => (project, note.text) = x,
                        Err(e) => {
                            out.hurt.push(Hurt { name: "note".into(), why: e.to_string(), ..Default::default() });
                            continue;
                        }
                    }
                }
                match project.as_str() {
                    "" => out.memory.prefs.push(note),
                    _ => out.memory.projects.entry(project).or_default().push(note),
                }
            }
            let mut st = self.db.prepare("SELECT key, value FROM setting")?;
            let mut rows = st.query([])?;
            while let Some(r) = rows.next()? {
                let (name, mut value): (String, String) = (r.get(0)?, r.get(1)?);
                if name == MARK {
                    continue;
                }
                let open = match key {
                    Some(k) => k.open(&place("setting", &name, 0, 0), &std::mem::take(&mut value)),
                    None => Ok(value),
                };
                match open.and_then(|s| Ok(serde_json::from_str(&s)?)) {
                    Ok(v) => drop(out.settings.insert(name, v)),
                    Err(e) => out.hurt.push(Hurt { name, why: e.to_string(), ..Default::default() }),
                }
            }
        }
        if let Some(v) = out.settings.remove(NOTES) {
            out.memory.facts = serde_json::from_value(v).unwrap_or_default();
        }
        const SQL: &str = "SELECT 0, pos, data FROM known WHERE kind = ? ORDER BY pos";
        out.skills.skills = self.rest("known", SQL, &["skill"], &mut out.hurt)?;
        out.skills.proposals = self.rest("known", SQL, &["proposal"], &mut out.hurt)?;
        out.skills.past = self.rest("known", SQL, &["past"], &mut out.hurt)?;
        out.skills.chats = self.rest("known", SQL, &["chat"], &mut out.hurt)?;
        if let Some(v) = out.settings.remove(SKILLS) {
            let words = |k: &str| serde_json::from_value(v[k].clone()).unwrap_or_default();
            (out.skills.dropped, out.skills.refused) = (words("dropped"), words("refused"));
            out.skills.job = serde_json::from_value(v["job"].clone()).unwrap_or_default();
        }
        Ok(out)
    }

    // ---- writing ----
    /// All of it, or nothing of it.
    pub fn write(&mut self, b: &Batch) -> Kept {
        let key = self.key.as_ref().filter(|_| self.sealed);
        let mut w = Writer { t: self.db.transaction()?, old: &self.rows, new: vec![], key };
        for r in &b.rooms {
            w.room(r)?;
        }
        if let Some(l) = &b.removed {
            w.t.execute("DELETE FROM removed", [])?;
            for (i, x) in l.iter().enumerate() {
                let sql = "INSERT INTO removed (room, pos, data) SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM room WHERE id = ?1)";
                w.t.execute(
                    sql,
                    params![x.id, i as i64, w.shut("removed", "", 0, i as i64, serde_json::to_string(x)?)?],
                )?;
            }
        }
        if let Some(m) = &b.memory {
            w.t.execute("DELETE FROM note", [])?;
            let own = m.projects.iter().flat_map(|(k, l)| l.iter().enumerate().map(move |x| (k.as_str(), x)));
            for (k, (i, n)) in m.prefs.iter().enumerate().map(|x| ("", x)).chain(own) {
                let (k, text) = match key {
                    Some(lock) => seal::shut_note(lock, k, i as i64, &n.text)?,
                    None => (k.into(), n.text.clone()),
                };
                w.t.execute("INSERT INTO note VALUES (?, ?, ?, ?)", params![k, i as i64, n.id, text])?;
            }
            w.setting(NOTES, &serde_json::to_value(&m.facts)?)?;
        }
        if let Some(s) = &b.skills {
            w.known("skill", &s.skills)?;
            w.known("proposal", &s.proposals)?;
            w.known("past", &s.past)?;
            w.known("chat", &s.chats)?;
            let v = serde_json::json!({ "dropped": s.dropped, "refused": s.refused, "job": s.job });
            w.setting(SKILLS, &v)?;
        }
        for (k, v) in &b.settings {
            w.setting(k, v)?;
        }
        let Writer { t, new, .. } = w;
        t.commit()?;
        for (k, v) in new {
            match v {
                Some(v) => self.rows.insert(k, v),
                None => self.rows.remove(&k),
            };
        }
        Ok(())
    }

    /// Is all of it whole?
    pub fn check(&self) -> Kept {
        sound(&self.db)
    }

    // ---- copies ----
    /// A whole copy, made while the app goes on.
    pub fn copy(&self, to: &Path) -> Kept {
        copy_to(&self.db, to)
    }
    /// Everything in here gives way to what is in this file, in one step. A copy of how it was stays.
    pub fn replace(&mut self, with: &Path) -> Kept {
        // a copy locked with a key nobody here knows is not put in the place of what can be read
        seal::fits(&Connection::open_with_flags(with, OpenFlags::SQLITE_OPEN_READ_WRITE)?, self.key.as_ref())?;
        self.copy(&folder(&self.file).join(format!("before-{}.db", now_ms())))?;
        self.db.restore("main", with, None::<fn(rusqlite::backup::Progress)>)?;
        prepare(&self.db)?;
        self.rows.clear();
        // his choice about the lock is of now, and not of the copy
        let on = std::mem::replace(&mut self.sealed, seal::fits(&self.db, self.key.as_ref())?);
        self.everything()?;
        if let Some(k) = self.key.clone() {
            self.seal(on, &k)?;
        }
        sound(&self.db)
    }
    /// A copy from time to time, and only the last few of these. `weekly`: one a week instead of one a day.
    pub fn daily(&self, weekly: bool, stay: usize) -> Kept<bool> {
        let day = &batriq_core::when::now()[..10];
        let to = folder(&self.file).join(format!("{day}.db"));
        let days = |l: Vec<PathBuf>| -> Vec<PathBuf> {
            l.into_iter().filter(|p| p.file_stem().is_some_and(|s| s.len() == 10)).collect()
        };
        let young = |p: &PathBuf| {
            let at = p.metadata().and_then(|m| m.modified()).ok();
            at.and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() < 7 * 86_400 - 3600)
        };
        if to.exists() || (weekly && days(copies(&self.file)).last().is_some_and(young)) {
            return Ok(false);
        }
        self.copy(&to)?;
        let days = days(copies(&self.file));
        for old in &days[..days.len().saturating_sub(stay.max(1))] {
            let _ = std::fs::remove_file(old);
        }
        Ok(true)
    }
}
/// What a copy holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tried {
    pub rooms: usize,
    pub skills: usize,
}
/// Goes back to a copy for trial: it is opened somewhere else, every part of it is read, and that is thrown away. Nothing of his is touched.
pub fn try_copy(copy: &Path, key: Option<&Key>) -> Kept<Tried> {
    let to = copy.with_file_name(format!("trial-{}.tmp", now_ms()));
    std::fs::copy(copy, &to).map_err(at(copy))?;
    let read = || {
        let mut s = Store::open_as_is(&to, key)?;
        let all = s.everything()?;
        Ok(Tried { rooms: all.rooms.len(), skills: all.skills.skills.len() })
    };
    let out = read();
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(beside(&to, end));
    }
    out
}
const SKILLS: &str = "skills";
/// Where each note comes from. The notes themselves are in their own table.
const NOTES: &str = "notes";
fn broken(e: &StoreError) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    match e {
        StoreError::Damaged(_) => true,
        StoreError::Db(e) => matches!(e.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase)),
        _ => false,
    }
}
fn folder(file: &Path) -> PathBuf {
    file.with_file_name("backups")
}
/// The copies, oldest first.
pub fn copies(file: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(folder(file)).into_iter().flatten().flatten();
    let mut l: Vec<(std::time::SystemTime, PathBuf)> = all
        .filter(|f| f.path().extension().is_some_and(|e| e == "db"))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
        .collect();
    l.sort();
    l.into_iter().map(|x| x.1).collect()
}
/// A copy of records that nobody has open.
pub fn copy_closed(file: &Path, to: &Path) -> Kept {
    let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    copy_to(&db, to)
}
fn copy_to(db: &Connection, to: &Path) -> Kept {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d).map_err(at(d))?;
    }
    let part = beside(to, ".part");
    let _ = std::fs::remove_file(&part);
    db.backup("main", &part, None::<fn(rusqlite::backup::Progress)>)?;
    // a copy that cannot be read is no copy
    let made = Connection::open_with_flags(&part, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    made.pragma_update_and_check(None, "journal_mode", "DELETE", |_| Ok(()))?;
    sound(&made)?;
    drop(made);
    std::fs::rename(&part, to).map_err(at(to))
}

struct Writer<'d, 'a> {
    t: Transaction<'d>,
    old: &'a HashMap<Place, u64>,
    new: Vec<(Place, Option<u64>)>,
    key: Option<&'a Key>,
}
impl Writer<'_, '_> {
    fn shut(&self, table: &str, of: &str, under: i64, pos: i64, data: String) -> Kept<String> {
        self.key.map_or(Ok(data.clone()), |k| k.shut(&place(table, of, under, pos), &data))
    }
    /// Writes a row when it is not what is there already.
    fn put(&mut self, table: &'static str, sql: &str, of: &str, under: i64, pos: i64, v: &impl Serialize) -> Kept {
        let data = serde_json::to_string(v)?;
        let (place, m) = ((table, of.to_string(), under, pos), mark(&data));
        if self.old.get(&place) == Some(&m) {
            return Ok(());
        }
        let data = self.shut(table, of, under, pos, data)?;
        let mut st = self.t.prepare_cached(sql)?;
        if table == "goal" {
            st.execute(params![of, under, pos, data])?;
        } else {
            st.execute(params![of, pos, data])?;
        }
        self.new.push((place, Some(m)));
        Ok(())
    }
    /// The rows after the last one are gone.
    fn end(&mut self, table: &'static str, of: &str, under: i64, n: usize) -> Kept {
        let sql = match table {
            "message" => "DELETE FROM message WHERE room = ?1 AND ?2 = 0 AND pos >= ?3",
            "task" => "DELETE FROM task WHERE room = ?1 AND ?2 = 0 AND pos >= ?3",
            "goal" => "DELETE FROM goal WHERE room = ?1 AND task = ?2 AND pos >= ?3",
            _ => "DELETE FROM known WHERE kind = ?1 AND ?2 = 0 AND pos >= ?3",
        };
        if self.t.prepare_cached(sql)?.execute(params![of, under, n as i64])? > 0 {
            let gone = |k: &&Place| {
                let same = k.0 == table && k.1 == of && k.2 == under && k.3 >= n as i64;
                same || (table == "task" && k.0 == "goal" && k.1 == of && k.2 >= n as i64)
            };
            self.new.extend(self.old.keys().filter(gone).map(|k| (k.clone(), None)));
        }
        Ok(())
    }
    fn room(&mut self, r: &Room) -> Kept {
        // its long lists have tables of their own
        let bare = Room { messages: vec![], tasks: vec![], ..r.clone() };
        let sql = "INSERT INTO room (id, pos, data) VALUES (?1, (SELECT coalesce(max(pos), 0) + 1 + ?2 FROM room), ?3)
                   ON CONFLICT (id) DO UPDATE SET data = excluded.data";
        self.put("room", sql, &r.id, 0, 0, &bare)?;
        let sql = "INSERT INTO message (room, pos, data) VALUES (?, ?, ?) ON CONFLICT (room, pos) DO UPDATE SET data = excluded.data";
        for (i, m) in r.messages.iter().enumerate() {
            self.put("message", sql, &r.id, 0, i as i64, m)?;
        }
        self.end("message", &r.id, 0, r.messages.len())?;
        for (i, t) in r.tasks.iter().enumerate() {
            let i = i as i64;
            let bare = Task { goals: vec![], ..t.clone() };
            let sql = "INSERT INTO task (room, pos, data) VALUES (?, ?, ?) ON CONFLICT (room, pos) DO UPDATE SET data = excluded.data";
            self.put("task", sql, &r.id, 0, i, &bare)?;
            let sql = "INSERT INTO goal (room, task, pos, data) VALUES (?, ?, ?, ?) ON CONFLICT (room, task, pos) DO UPDATE SET data = excluded.data";
            for (n, g) in t.goals.iter().enumerate() {
                self.put("goal", sql, &r.id, i, n as i64, g)?;
            }
            self.end("goal", &r.id, i, t.goals.len())?;
        }
        self.end("task", &r.id, 0, r.tasks.len())
    }
    fn known(&mut self, kind: &str, l: &[impl Serialize]) -> Kept {
        let sql = "INSERT INTO known (kind, pos, data) VALUES (?, ?, ?) ON CONFLICT (kind, pos) DO UPDATE SET data = excluded.data";
        for (i, x) in l.iter().enumerate() {
            self.put("known", sql, kind, 0, i as i64, x)?;
        }
        self.end("known", kind, 0, l.len())
    }
    fn setting(&mut self, k: &str, v: &Value) -> Kept {
        let sql = "INSERT INTO setting VALUES (?, ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value";
        let v = self.shut("setting", k, 0, 0, v.to_string())?;
        self.t.prepare_cached(sql)?.execute(params![k, v])?;
        Ok(())
    }
}
