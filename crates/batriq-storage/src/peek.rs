//! Looks into a database of a project, and can change nothing in it: it is opened for reading, and any word that is not a question is refused.
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};
use serde_json::{Map, Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

const ROWS: usize = 200;
const CELL: usize = 400;

/// Nobody has it open: SQLite is told that it stands still, and then leaves no file of its own beside it.
fn still(file: &Path) -> Option<String> {
    let mut wal = file.as_os_str().to_owned();
    wal.push("-wal");
    if Path::new(&wal).exists() {
        return None;
    }
    let p = file.to_str()?.trim_start_matches(r"\\?\").replace('\\', "/");
    let one = |b: u8| {
        if b.is_ascii_alphanumeric() || b"/:._-".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }
    };
    Some(format!("file:///{}?immutable=1", p.bytes().map(one).collect::<String>()))
}
fn open(file: &Path) -> Result<Connection, String> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    if !file.is_file() {
        return Err("ما لقينا ملف القاعدة.".into());
    }
    let mut c = still(file)
        .map_or_else(
            || Connection::open_with_flags(file, flags),
            |u| Connection::open_with_flags(u, flags | OpenFlags::SQLITE_OPEN_URI),
        )
        .and_then(|c| c.busy_timeout(Duration::from_secs(2)).map(|()| c))
        .map_err(|_| "ما انفتح الملف كقاعدة SQLite.".to_string())?;
    let end = Instant::now() + Duration::from_secs(6);
    c.progress_handler(20_000, Some(move || Instant::now() > end)).map_err(|e| e.to_string())?;
    Ok(c)
}
/// The tables and what is in each: its columns and how many rows it has.
pub fn tables(file: &Path) -> Result<Value, String> {
    let c = open(file)?;
    let bad = |e: rusqlite::Error| format!("ما قدرنا نقرأ القاعدة: {e}");
    let mut s = c.prepare("select name, sql from sqlite_master where type in ('table','view') and name not like 'sqlite_%' order by name limit 100").map_err(bad)?;
    let l: Vec<(String, Option<String>)> =
        s.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(bad)?.collect::<Result<_, _>>().map_err(bad)?;
    let one = |(name, sql): (String, Option<String>)| {
        let n = c
            .query_row(&format!("select count(*) from \"{}\"", name.replace('"', "\"\"")), [], |r| r.get::<_, i64>(0))
            .ok();
        json!({ "name": name, "rows": n, "sql": sql })
    };
    Ok(l.into_iter().map(one).collect())
}
/// One question. `ATTACH`, `PRAGMA` and everything that writes is refused by SQLite's own word for it.
pub fn query(file: &Path, sql: &str) -> Result<Value, String> {
    let c = open(file)?;
    let first = sql.trim_start().get(..6).unwrap_or("").to_lowercase();
    if !(first.starts_with("select") || first.starts_with("with")) {
        return Err("القراءة فقط: السؤال يبدأ بـ SELECT.".into());
    }
    let mut s = c.prepare(sql).map_err(|e| format!("السؤال فيه خطأ: {e}"))?;
    if !s.readonly() {
        return Err("القراءة فقط: هذا الأمر يغيّر القاعدة.".into());
    }
    let names: Vec<String> = s.column_names().map(|n| n.to_string()).collect();
    let mut rows = s.query([]).map_err(|e| e.to_string())?;
    let (mut out, mut more) = (vec![], false);
    while let Some(r) = rows.next().map_err(|e| {
        if e.to_string().contains("interrupt") {
            "السؤال طوّل أكثر من المسموح، فأوقفناه.".to_string()
        } else {
            e.to_string()
        }
    })? {
        if out.len() == ROWS {
            more = true;
            break;
        }
        let mut m = Map::new();
        for (i, n) in names.iter().enumerate() {
            let v = match r.get_ref(i).map_err(|e| e.to_string())? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(n) => n.into(),
                ValueRef::Real(f) => json!(f),
                ValueRef::Text(t) => {
                    let t = String::from_utf8_lossy(t);
                    if t.chars().count() > CELL {
                        format!("{}…", t.chars().take(CELL).collect::<String>())
                    } else {
                        t.into_owned()
                    }
                    .into()
                }
                ValueRef::Blob(b) => format!("[{} bytes]", b.len()).into(),
            };
            m.insert(n.clone(), v);
        }
        out.push(Value::Object(m));
    }
    Ok(json!({ "rows": out, "more": more }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_is_read_and_nothing_in_it_can_be_changed() {
        let d = std::env::temp_dir().join(format!("batriq-peek-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("محل #1 100%.db");
        let c = Connection::open(&f).unwrap();
        c.pragma_update(None, "journal_mode", "wal").unwrap();
        c.execute_batch("create table \"تمور\" (id integer, name text, price real); insert into \"تمور\" values (1,'سكري',45.5),(2,'عجوة',80); create table big (n)").unwrap();
        c.execute_batch(
            "with recursive a(n) as (select 1 union all select n+1 from a where n<500) insert into big select n from a",
        )
        .unwrap();
        drop(c);
        let before = std::fs::read(&f).unwrap();
        let t = tables(&f).unwrap();
        assert_eq!((t[1]["name"].as_str(), t[1]["rows"].as_i64()), (Some("تمور"), Some(2)));
        assert_eq!(query(&f, "select name from \"تمور\" where price > 50").unwrap()["rows"][0]["name"], "عجوة");
        let big = query(&f, "SELECT n FROM big").unwrap();
        assert_eq!((big["rows"].as_array().unwrap().len(), &big["more"]), (200, &json!(true)));
        for bad in [
            "delete from big",
            "with x as (select 1) delete from big",
            "attach 'x.db' as y",
            "pragma writable_schema=1",
            "select 1; delete from big",
            "select load_extension('x')",
        ] {
            assert!(query(&f, bad).is_err(), "{bad}");
        }
        assert!(
            query(&f, "with recursive a(n) as (select 1 union all select n+1 from a) select max(n) from a")
                .unwrap_err()
                .contains("طوّل")
        );
        assert_eq!(std::fs::read(&f).unwrap(), before);
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "and nothing is left beside it");
        std::fs::write(d.join("no.db"), "not a database at all").unwrap();
        assert!(tables(&d.join("no.db")).is_err() && tables(&d.join("gone.db")).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
