//! The records written so that only he can read them: every row is locked by itself with AES-256-GCM. The key comes from a code that Windows keeps
//! for his account, and that he can write down: with it the records open on another computer too. Without the code nobody can open them, this app included.
use crate::{Kept, SCHEMA, Store, StoreError, beside, folder};
use aes_gcm::aead::array::Array;
use aes_gcm::aead::{Aead, Generate, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use base64::prelude::BASE64_STANDARD as B64;
use batriq_core::when::now_ms;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Added to the shape's number while the rows are locked, so a version that knows nothing of it takes the file for a newer one, and leaves it alone.
pub(crate) const SEALED: u32 = 1000;
/// Where the file says which key it was locked with.
pub(crate) const MARK: &str = "sealed";
/// No letter that is taken for another.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// 160 bits.
const LONG: usize = 32;

#[derive(Clone)]
pub struct Key {
    code: String,
    lock: Aes256Gcm,
    mark: String,
    name: [u8; 32],
}
impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Key")
    }
}
fn from(what: &str, code: &str) -> [u8; 32] {
    Sha256::digest(format!("batriq records, {what}: {code}")).into()
}
impl Key {
    pub fn fresh() -> Key {
        let some = <[u8; LONG]>::generate();
        Key::of(some.iter().map(|b| LETTERS[usize::from(b % 32)] as char).collect())
    }
    fn of(code: String) -> Key {
        let lock = Aes256Gcm::new(&Array::from(from("lock", &code)));
        Key { lock, mark: hex(&from("mark", &code)[..12]), name: from("name", &code), code }
    }
    /// From what he wrote down, however he spaced it.
    pub fn from_code(said: &str) -> Option<Key> {
        let digit = |c: char| "٠١٢٣٤٥٦٧٨٩".chars().position(|x| x == c).map_or(c, |n| (b'0' + n as u8) as char);
        let code: String = said
            .chars()
            .filter(|c| c.is_alphanumeric())
            .map(|c| match digit(c).to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                c => c,
            })
            .collect();
        (code.len() == LONG && code.bytes().all(|b| LETTERS.contains(&b))).then(|| Key::of(code))
    }
    /// In fours, to be written down.
    pub fn code(&self) -> String {
        self.code.as_bytes().chunks(4).map(String::from_utf8_lossy).collect::<Vec<_>>().join("-")
    }
    /// The row's own place goes in too: a row put in another's place does not open.
    pub(crate) fn shut(&self, place: &str, plain: &str) -> Kept<String> {
        let nonce = Nonce::generate();
        let p = Payload { msg: plain.as_bytes(), aad: place.as_bytes() };
        let c = self.lock.encrypt(&nonce, p).map_err(|_| StoreError::Import("a record could not be locked".into()))?;
        Ok(json!({ "~": B64.encode([&nonce[..], &c].concat()) }).to_string())
    }
    pub(crate) fn open(&self, place: &str, shut: &str) -> Kept<String> {
        let bad = || StoreError::Damaged(format!("a locked record does not open: {place}"));
        let v: Value = serde_json::from_str(shut)?;
        let b = v["~"].as_str().and_then(|s| B64.decode(s).ok()).filter(|b| b.len() > 12).ok_or_else(bad)?;
        let nonce = Nonce::try_from(&b[..12]).map_err(|_| bad())?;
        let p = Payload { msg: &b[12..], aad: place.as_bytes() };
        String::from_utf8(self.lock.decrypt(&nonce, p).map_err(|_| bad())?).map_err(|_| bad())
    }
    /// The name of a folder of his, as it stands in the file.
    pub(crate) fn hidden(&self, name: &str) -> String {
        let mut h = Sha256::new();
        h.update(self.name);
        h.update(name);
        hex(&h.finalize()[..16])
    }
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
pub(crate) fn place(table: &str, of: &str, under: i64, pos: i64) -> String {
    format!("{table}/{of}/{under}/{pos}")
}
/// The mark of the key it was locked with, when it is locked.
pub(crate) fn mark_in(db: &Connection) -> rusqlite::Result<Option<String>> {
    let v: u32 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if v < SEALED {
        return Ok(None);
    }
    let sql = "SELECT value ->> '$.mark' FROM setting WHERE key = ?";
    Ok(Some(db.query_row(sql, [MARK], |r| r.get::<_, Option<String>>(0)).optional()?.flatten().unwrap_or_default()))
}
/// Does this key open it? Whatever is not locked needs none.
pub(crate) fn fits(db: &Connection, key: Option<&Key>) -> Kept<bool> {
    match mark_in(db)? {
        None => Ok(false),
        Some(m) if key.is_some_and(|k| k.mark == m) => Ok(true),
        Some(_) => Err(StoreError::Locked),
    }
}
fn look(file: &Path) -> Kept<Connection> {
    Ok(Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_WRITE)?)
}
/// Before the app opens it: is this the code of that file?
pub fn opens(file: &Path, key: &Key) -> bool {
    look(file).is_ok_and(|db| fits(&db, Some(key)).is_ok())
}
/// Can anybody read this copy?
pub fn is_plain(file: &Path) -> bool {
    use std::io::Read;
    // the shape's number stands in the first page, where it is
    let mut b = [0; 64];
    let whole = std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut b)).is_ok();
    whole && u32::from_be_bytes([b[60], b[61], b[62], b[63]]) < SEALED
}

/// Each table whose rows are locked: what tells one row from another, and what its place is called.
const TABLES: [(&str, &str, &str); 7] = [
    ("setting", "value", "key, 0, 0"),
    ("room", "data", "id, 0, 0"),
    ("removed", "data", "'', 0, pos"),
    ("message", "data", "room, 0, pos"),
    ("task", "data", "room, 0, pos"),
    ("goal", "data", "room, task, pos"),
    ("known", "data", "kind, 0, pos"),
];
fn change(table: &str, col: &str) -> String {
    let to = format!("UPDATE {table} SET {col} = ?1 WHERE ");
    to + match table {
        "setting" => "key = ?2 AND ?3 = 0 AND ?4 = 0",
        "room" => "id = ?2 AND ?3 = 0 AND ?4 = 0",
        "removed" => "?2 = '' AND ?3 = 0 AND pos = ?4",
        "goal" => "room = ?2 AND task = ?3 AND pos = ?4",
        "known" => "kind = ?2 AND ?3 = 0 AND pos = ?4",
        _ => "room = ?2 AND ?3 = 0 AND pos = ?4",
    }
}
impl Store {
    pub fn sealed(&self) -> bool {
        self.sealed
    }
    pub fn key(&self) -> Option<&Key> {
        self.key.as_ref()
    }
    /// Locks every row, or unlocks them, in one step: either all of it changes or none does. The key stays known afterwards, for the copies locked with it.
    pub fn seal(&mut self, on: bool, key: &Key) -> Kept {
        if self.sealed == on {
            return Ok(());
        }
        if self.sealed {
            fits(&self.db, Some(key))?;
        }
        let before = folder(&self.file).join(format!("before-seal-{}.db", now_ms()));
        self.copy(&before)?;
        self.db.pragma_update_and_check(None, "secure_delete", true, |_| Ok(()))?;
        let t = self.db.transaction()?;
        type One = (String, i64, i64, String);
        for (table, col, at) in TABLES {
            let all: Vec<One> = {
                let mut st = t.prepare(&format!("SELECT {at}, {col} FROM {table}"))?;
                st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?
            };
            let mut st = t.prepare(&change(table, col))?;
            for (of, under, pos, was) in all.into_iter().filter(|x| table != "setting" || x.0 != MARK) {
                let here = place(table, &of, under, pos);
                let new = if on { key.shut(&here, &was)? } else { key.open(&here, &was)? };
                // what was just locked has to open again, before anything is let go
                if on && key.open(&here, &new)? != was {
                    return Err(StoreError::Import("a locked record came back different".into()));
                }
                if st.execute(params![new, of, under, pos])? != 1 {
                    return Err(StoreError::Import(format!("a record was not found again: {here}")));
                }
            }
        }
        let notes: Vec<(String, i64, String, String)> = {
            let mut st = t.prepare("SELECT project, pos, id, text FROM note")?;
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?
        };
        t.execute("DELETE FROM note", [])?;
        for (project, pos, id, text) in notes {
            let (project, text) =
                if on { shut_note(key, &project, pos, &text)? } else { open_note(key, &project, pos, &text)? };
            t.execute("INSERT INTO note VALUES (?, ?, ?, ?)", params![project, pos, id, text])?;
        }
        t.execute("DELETE FROM setting WHERE key = ?", [MARK])?;
        if on {
            t.execute("INSERT INTO setting VALUES (?, ?)", params![MARK, json!({ "mark": key.mark }).to_string()])?;
        }
        t.pragma_update(None, "user_version", if on { SCHEMA + SEALED } else { SCHEMA })?;
        t.commit()?;
        self.sealed = on;
        self.key = Some(key.clone());
        // what stood there before is not left behind in the free parts of the file
        if let Err(e) = self.db.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);") {
            tracing::warn!("the file was not packed after its rows were locked: {e}");
        }
        self.everything()?;
        self.check()?;
        // it was only for a fault on the way
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(beside(&before, end));
        }
        Ok(())
    }
}
pub(crate) fn shut_note(key: &Key, project: &str, pos: i64, text: &str) -> Kept<(String, String)> {
    let name = if project.is_empty() { String::new() } else { key.hidden(project) };
    let shut = key.shut(&place("note", &name, 0, pos), &json!([project, text]).to_string())?;
    Ok((name, shut))
}
pub(crate) fn open_note(key: &Key, name: &str, pos: i64, shut: &str) -> Kept<(String, String)> {
    Ok(serde_json::from_str(&key.open(&place("note", name, 0, pos), shut)?)?)
}
/// The copies anybody can read.
pub fn plain_copies(file: &Path) -> Vec<PathBuf> {
    crate::copies(file).into_iter().filter(|p| is_plain(p)).collect()
}
