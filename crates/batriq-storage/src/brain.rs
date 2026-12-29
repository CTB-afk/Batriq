//! The index of each project's own files, for looking things up. It is made from the files and can be thrown away: nothing is kept only here.
//! It stays on this computer. Files he keeps from the team never get into it, and secrets are taken out before anything is written.
use crate::Kept;
use batriq_core::mind::{self, Hit, Index, Map, Size, kept_from};
use batriq_core::project::{list_files, read_text};
use batriq_core::when::now_ms;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

/// More than these would cost more than they give.
const MOST_FILES: usize = 5000;
const MOST_SIZE: u64 = 400_000;
const SHAPE: &str = "2";

/// What one look at the files changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct News {
    pub read: usize,
    pub gone: usize,
    pub size: Size,
}
/// The name of a model that turns words into numbers, and a way to ask it about what is looked for. Nothing: it does not answer now.
pub type Sense = (String, Box<dyn Fn(&str) -> Option<Vec<f32>> + Send + Sync>);
/// How much nearer than the rest of the project a piece has to be.
const NEARER: f64 = 0.25;
pub struct Brain {
    sense: Mutex<Option<Sense>>,
    /// What was looked for lately, by the model: typing goes on while it is asked.
    asked: Mutex<HashMap<(String, String), Vec<i8>>>,
    db: Mutex<Connection>,
    /// Looks things up while the files are being read.
    look: Mutex<Connection>,
}
fn mark(p: &Path) -> Option<(String, i64)> {
    let m = p.metadata().ok()?;
    let at = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some((format!("{}-{}", m.len(), at.as_nanos()), i64::try_from(at.as_millis()).unwrap_or(0)))
}
/// One byte for each number is enough to tell which is nearer.
fn small(v: &[f32]) -> Vec<i8> {
    let long = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
    v.iter().map(|x| (x / long * 127.0).round().clamp(-127.0, 127.0) as i8).collect()
}
fn nearness(a: &[i8], b: &[u8]) -> f64 {
    if a.len() != b.len() {
        return 0.0;
    }
    let n: i32 = a.iter().zip(b).map(|(x, y)| i32::from(*x) * i32::from(*y as i8)).sum();
    f64::from(n) / (127.0 * 127.0)
}
fn drop_file(t: &Transaction, id: i64) -> Kept {
    t.execute("DELETE FROM sense WHERE part IN (SELECT id FROM part WHERE file = ?)", [id])?;
    t.execute("DELETE FROM find WHERE rowid IN (SELECT id FROM part WHERE file = ?)", [id])?;
    t.execute("DELETE FROM part WHERE file = ?", [id])?;
    t.execute("DELETE FROM call WHERE file = ?", [id])?;
    t.execute("DELETE FROM file WHERE id = ?", [id])?;
    Ok(())
}
fn words(l: &[String]) -> String {
    l.iter().map(|w| format!("\"{}\"", w.replace('"', ""))).collect::<Vec<_>>().join(" OR ")
}
impl Brain {
    /// One that cannot be opened is made again: it holds nothing of its own.
    pub fn open(file: &Path) -> Kept<Brain> {
        Brain::at(file).or_else(|_| {
            let _ = std::fs::remove_file(file);
            Brain::at(file)
        })
    }
    fn at(file: &Path) -> Kept<Brain> {
        let db = Connection::open(file)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA cache_size = -4000; CREATE TABLE IF NOT EXISTS about(k TEXT PRIMARY KEY, v TEXT);")?;
        let shape: Option<String> =
            db.query_row("SELECT v FROM about WHERE k = 'shape'", [], |r| r.get(0)).optional()?;
        if shape.as_deref() != Some(SHAPE) {
            db.execute_batch(&format!(
                "DROP TABLE IF EXISTS file; DROP TABLE IF EXISTS part; DROP TABLE IF EXISTS call; DROP TABLE IF EXISTS find; DROP TABLE IF EXISTS seen; DROP TABLE IF EXISTS sense;
                 CREATE TABLE file(id INTEGER PRIMARY KEY, project TEXT NOT NULL, name TEXT NOT NULL, mark TEXT NOT NULL, at INTEGER NOT NULL, UNIQUE(project, name));
                 CREATE TABLE part(id INTEGER PRIMARY KEY, file INTEGER NOT NULL, a INTEGER NOT NULL, b INTEGER NOT NULL, head TEXT NOT NULL, text TEXT NOT NULL);
                 CREATE INDEX part_file ON part(file);
                 CREATE TABLE call(file INTEGER NOT NULL, name TEXT NOT NULL);
                 CREATE INDEX call_file ON call(file);
                 CREATE TABLE seen(project TEXT PRIMARY KEY, at INTEGER NOT NULL, out INTEGER NOT NULL);
                 CREATE VIRTUAL TABLE find USING fts5(words, content='', contentless_delete=1, tokenize='unicode61 remove_diacritics 0');
                 INSERT OR REPLACE INTO about VALUES ('shape', '{SHAPE}');"
            ))?;
        }
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS sense(part INTEGER PRIMARY KEY, model TEXT NOT NULL, v BLOB NOT NULL);",
        )?;
        let look = Connection::open(file)?;
        look.busy_timeout(Duration::from_secs(5))?;
        Ok(Brain { db: Mutex::new(db), look: Mutex::new(look), sense: Mutex::default(), asked: Mutex::default() })
    }
    fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
    fn reader(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.look.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
    /// Only what is new or changed is read; what is gone, or is kept from them now, leaves it.
    pub fn refresh(&self, project: &str, root: &Path, blind: &[String]) -> Kept<News> {
        let all = list_files(root, MOST_FILES);
        let (open, shut): (Vec<String>, Vec<String>) = all.into_iter().partition(|f| !kept_from(blind, f));
        let mut db = self.db();
        let old: HashMap<String, (i64, String)> = {
            let mut st = db.prepare_cached("SELECT name, id, mark FROM file WHERE project = ?")?;
            st.query_map([project], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.collect::<Result<_, _>>()?
        };
        let there: HashSet<&str> = open.iter().map(String::as_str).collect();
        let t = db.transaction()?;
        let mut news = News::default();
        for (name, (id, _)) in &old {
            if !there.contains(name.as_str()) {
                drop_file(&t, *id)?;
                news.gone += 1;
            }
        }
        for name in &open {
            let Some((mark, at)) = mark(&root.join(name)) else { continue };
            if let Some((id, was)) = old.get(name) {
                if *was == mark {
                    continue;
                }
                drop_file(&t, *id)?;
            }
            let text = read_text(root, name, MOST_SIZE).unwrap_or_default();
            put(&t, project, name, &mark, at, &text)?;
            news.read += 1;
        }
        t.execute("INSERT OR REPLACE INTO seen VALUES (?, ?, ?)", params![project, now_ms(), shut.len() as i64])?;
        t.commit()?;
        drop(db);
        news.size = self.size(project)?;
        Ok(news)
    }
    pub fn size(&self, project: &str) -> Kept<Size> {
        let db = self.reader();
        let n = |sql: &str| -> Kept<usize> { Ok(db.query_row(sql, [project], |r| r.get::<_, i64>(0))? as usize) };
        let seen: Option<(i64, i64)> = db
            .query_row("SELECT at, out FROM seen WHERE project = ?", [project], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let (at, out) = seen.unwrap_or_default();
        Ok(Size {
            files: n("SELECT count(*) FROM file WHERE project = ?")?,
            parts: n("SELECT count(*) FROM part JOIN file ON file.id = part.file WHERE project = ?")?,
            out: out as usize,
            at,
        })
    }
    // ---- by meaning ----
    /// Who is asked about the meaning of what is looked for. Nobody: only words are compared.
    pub fn sense(&self, s: Option<Sense>) {
        *self.sense.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = s;
    }
    pub fn asked(&self, model: &str, ask: &str, v: &[f32]) {
        let mut all = self.asked.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if all.len() > 200 {
            all.clear();
        }
        all.insert((model.into(), ask.into()), small(v));
    }
    /// Pieces this model has not read yet.
    pub fn bare(&self, project: &str, model: &str, most: usize) -> Kept<Vec<(i64, String)>> {
        let db = self.reader();
        let mut st = db.prepare_cached(
            "SELECT part.id, file.name, head, text FROM part JOIN file ON file.id = part.file LEFT JOIN sense ON sense.part = part.id AND sense.model = ?
             WHERE project = ? AND text <> '' AND sense.part IS NULL LIMIT ?",
        )?;
        let l = st.query_map(params![model, project, most as i64], |r| {
            let t = |i| r.get::<_, String>(i);
            let all = format!("{} {}\n{}", t(1)?, t(2)?, t(3)?);
            Ok((r.get(0)?, batriq_core::text::head(&all, 2000).to_string()))
        })?;
        Ok(l.collect::<Result<_, _>>()?)
    }
    /// A piece that went away while it was read is left out.
    pub fn know(&self, model: &str, l: &[(i64, Vec<f32>)]) -> Kept {
        let mut db = self.db();
        let t = db.transaction()?;
        for (id, v) in l {
            let v: Vec<u8> = small(v).into_iter().map(|x| x as u8).collect();
            let sql = "INSERT OR REPLACE INTO sense SELECT id, ?, ? FROM part WHERE id = ?";
            t.execute(sql, params![model, v, id])?;
        }
        t.commit()?;
        Ok(())
    }
    pub fn sensed(&self, model: &str) -> Kept<(usize, usize)> {
        let db = self.reader();
        let n = |sql: &str, p: &[&dyn rusqlite::ToSql]| db.query_row(sql, p, |r| r.get::<_, i64>(0));
        let read = n("SELECT count(*) FROM sense WHERE model = ?", &[&model])?;
        Ok((read as usize, n("SELECT count(*) FROM part WHERE text <> ''", &[])? as usize))
    }
    /// The pieces nearest to it in meaning, and how much nearer than the others they are: from 0 to 1.
    fn near(&self, project: &str, ask: &str, most: usize) -> Kept<Vec<(Hit, String)>> {
        let (model, v) = {
            let s = self.sense.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some((model, of)) = s.as_ref() else { return Ok(vec![]) };
            let key = (model.clone(), ask.to_string());
            let had = self.asked.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&key).cloned();
            let Some(v) = had.or_else(|| of(ask).map(|v| small(&v))) else { return Ok(vec![]) };
            (model.clone(), v)
        };
        let db = self.reader();
        let mut st = db.prepare_cached("SELECT sense.part, v FROM sense JOIN part ON part.id = sense.part JOIN file ON file.id = part.file WHERE project = ? AND model = ?")?;
        let mut l: Vec<(i64, f64)> = vec![];
        let mut rows = st.query(params![project, model])?;
        while let Some(r) = rows.next()? {
            l.push((r.get(0)?, nearness(&v, r.get_ref(1)?.as_blob().unwrap_or_default())));
        }
        drop(rows);
        let mean = l.iter().map(|x| x.1).sum::<f64>() / (l.len().max(1) as f64);
        l.iter_mut().for_each(|x| x.1 = (x.1 - mean) / (1.0 - mean).max(0.05));
        l.retain(|x| x.1 >= NEARER);
        l.sort_by(|a, b| b.1.total_cmp(&a.1));
        l.truncate(most);
        let mut st = db.prepare_cached(
            "SELECT file.name, a, b, head, text, file.at, mark FROM part JOIN file ON file.id = part.file WHERE part.id = ?",
        )?;
        let one = |(id, score): (i64, f64)| {
            let x = st.query_row([id], |r| {
                let n = |i| r.get::<_, i64>(i).map(|x| x as usize);
                let (file, head, text, at) = (r.get(0)?, r.get(3)?, r.get(4)?, r.get(5)?);
                Ok((Hit { file, from: n(1)?, to: n(2)?, head, text, at, score, sense: true }, r.get(6)?))
            });
            x.map_err(Into::into)
        };
        l.into_iter().map(one).collect()
    }
    /// The pieces most about it, the best first. What changed since it was read is read now, and what went or is kept from them is left out.
    pub fn find(&self, project: &str, root: &Path, blind: &[String], ask: &str, most: usize) -> Kept<Vec<Hit>> {
        let whole = batriq_core::text::head(ask.trim(), 1000).to_string();
        let ask = mind::widen(ask);
        if ask.0.is_empty() {
            return Ok(vec![]);
        }
        let (mut l, mut stale): (Vec<Hit>, Vec<String>) = (vec![], vec![]);
        for (h, m) in self.look(project, &ask, most * 6)? {
            match mark(&root.join(&h.file)) {
                _ if kept_from(blind, &h.file) => {}
                Some(x) if x.0 == m => l.push(h),
                Some(_) if !stale.contains(&h.file) => stale.push(h.file),
                _ => {}
            }
        }
        for f in stale {
            let text = read_text(root, &f, MOST_SIZE).unwrap_or_default();
            let at = mark(&root.join(&f)).map_or(0, |x| x.1);
            let text = batriq_core::secrets::hide(&text).0;
            l.extend(mind::parts(&f, &text).into_iter().map(|p| Hit {
                file: f.clone(),
                from: p.from,
                to: p.to,
                head: p.head,
                text: p.text,
                at,
                score: 1.0,
                sense: false,
            }));
        }
        for h in &mut l {
            // the name of the file and the heading say more than a word somewhere in the text
            let (name, text) = (mind::about(&ask, &format!("{} {}", h.file, h.head)), mind::about(&ask, &h.text));
            h.score = if name + text == 0.0 { 0.0 } else { h.score + name * 1.5 + text * 2.0 };
        }
        l.retain(|h| h.score > 0.0);
        for (h, m) in self.near(project, &whole, most)? {
            if kept_from(blind, &h.file) || mark(&root.join(&h.file)).is_none_or(|x| x.0 != m) {
                continue;
            }
            let more = h.score * 5.0;
            match l.iter_mut().find(|x| x.file == h.file && x.from == h.from) {
                Some(x) => (x.score, x.sense) = (x.score + more, true),
                None => l.push(Hit { score: more, ..h }),
            }
        }
        l.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut each: HashMap<String, usize> = HashMap::new();
        l.retain(|h| {
            let n = each.entry(h.file.clone()).or_default();
            *n += 1;
            *n <= 2
        });
        l.truncate(most);
        Ok(l)
    }
    fn look(&self, project: &str, ask: &(Vec<String>, Vec<String>), most: usize) -> Kept<Vec<(Hit, String)>> {
        let db = self.reader();
        let mut st = db.prepare_cached(
            "SELECT file.name, a, b, head, text, file.at, -bm25(find), mark FROM find JOIN part ON part.id = find.rowid JOIN file ON file.id = part.file
             WHERE find MATCH ? AND project = ? ORDER BY bm25(find) LIMIT ?",
        )?;
        let mut out: Vec<(Hit, String)> = vec![];
        for l in [&ask.0, &ask.1].into_iter().filter(|l| !l.is_empty()) {
            let rows = st.query_map(params![words(l), project, most as i64], |r| {
                let n = |i| r.get::<_, i64>(i).map(|x| x as usize);
                let hit = Hit {
                    file: r.get(0)?,
                    from: n(1)?,
                    to: n(2)?,
                    head: r.get(3)?,
                    text: r.get(4)?,
                    at: r.get(5)?,
                    score: r.get::<_, f64>(6)?.min(6.0),
                    sense: false,
                };
                Ok((hit, r.get(7)?))
            })?;
            for x in rows {
                let x = x?;
                if !out.iter().any(|y| y.0.file == x.0.file && y.0.from == x.0.from) {
                    out.push(x);
                }
            }
        }
        Ok(out)
    }
    /// Which file uses which, by what each of them calls for now.
    pub fn map(&self, project: &str) -> Kept<Map> {
        let db = self.reader();
        let mut st = db.prepare_cached("SELECT name FROM file WHERE project = ? ORDER BY id")?;
        let names: Vec<String> = st.query_map([project], |r| r.get(0))?.collect::<Result<_, _>>()?;
        let known: HashSet<&str> = names.iter().map(String::as_str).collect();
        let mut out: Map = names.iter().map(|n| (n.clone(), vec![])).collect();
        let mut st = db.prepare_cached(
            "SELECT file.name, call.name FROM call JOIN file ON file.id = call.file WHERE project = ? ORDER BY call.rowid",
        )?;
        for x in st.query_map([project], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (from, call) = x?;
            if let Some(to) = mind::resolve(&from, &call, &known)
                && let Some(l) = out.get_mut(&from)
                && !l.contains(&to)
            {
                l.push(to);
            }
        }
        Ok(out)
    }
    /// Lets go of its file. Whoever still asks finds nothing.
    pub fn close(&self) {
        for m in [&self.db, &self.look] {
            if let Ok(none) = Connection::open_in_memory() {
                *m.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = none;
            }
        }
    }
    /// Everything it holds of a project goes, and the file gets smaller.
    pub fn forget(&self, project: &str) -> Kept {
        let mut db = self.db();
        let t = db.transaction()?;
        let ids: Vec<i64> = t
            .prepare("SELECT id FROM file WHERE project = ?")?
            .query_map([project], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for id in ids {
            drop_file(&t, id)?;
        }
        t.execute("DELETE FROM seen WHERE project = ?", [project])?;
        t.commit()?;
        db.execute_batch("INSERT INTO find(find) VALUES ('optimize'); VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }
}
fn told<T: Default>(r: Kept<T>) -> T {
    r.unwrap_or_else(|e| {
        tracing::warn!("the index could not be asked: {e}");
        T::default()
    })
}
impl Index for Brain {
    fn find(&self, project: &str, root: &Path, blind: &[String], ask: &str, most: usize) -> Vec<Hit> {
        told(Brain::find(self, project, root, blind, ask, most))
    }
    fn map(&self, project: &str) -> Map {
        told(Brain::map(self, project))
    }
    fn size(&self, project: &str) -> Size {
        told(Brain::size(self, project))
    }
}
fn put(t: &Transaction, project: &str, name: &str, mark: &str, at: i64, text: &str) -> Kept {
    t.execute("INSERT INTO file(project, name, mark, at) VALUES (?, ?, ?, ?)", params![project, name, mark, at])?;
    let id = t.last_insert_rowid();
    let mut call = t.prepare_cached("INSERT INTO call VALUES (?, ?)")?;
    for c in mind::calls(name, text) {
        call.execute(params![id, c])?;
    }
    let text = batriq_core::secrets::hide(text).0;
    let mut part = t.prepare_cached("INSERT INTO part(file, a, b, head, text) VALUES (?, ?, ?, ?, ?)")?;
    let mut find = t.prepare_cached("INSERT INTO find(rowid, words) VALUES (?, ?)")?;
    let mut l = mind::parts(name, &text);
    if l.is_empty() {
        // a picture, or a file too large to read: its name can still be found
        l.push(mind::Part { from: 0, to: 0, head: String::new(), text: String::new() });
    }
    for p in l {
        part.execute(params![id, p.from as i64, p.to as i64, p.head, p.text])?;
        let words = mind::tokens(&format!("{name} {} {}", p.head, p.text)).join(" ");
        find.execute(params![t.last_insert_rowid(), words])?;
    }
    Ok(())
}
