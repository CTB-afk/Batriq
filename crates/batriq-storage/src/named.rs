//! Until 26 December 2026 the app had another name, and so had its folder and its records. They are given the new one once: nothing is copied and nothing is taken away.
use crate::{Kept, StoreError, at};
use rusqlite::Connection;
use std::path::Path;
use std::time::Duration;

/// The records in the folder of his data.
pub const DB: &str = "batriq.db";
const WAS: &str = "majlis.db";
/// The folder of his data had this name.
pub const FOLDER_WAS: &str = "AlMajlisRust";
/// What an open one of those answers to.
pub const CALLED_WAS: &str = "AlMajlisNextRust";

/// The folder with the earlier name becomes this one, when there is none yet. True: it was there and has moved.
pub fn folder(was: &Path, now: &Path) -> Kept<bool> {
    if !was.join(WAS).is_file() && !was.join(DB).is_file() {
        return Ok(false);
    }
    // an empty one is in the way, and one with anything in it stays as it is
    let _ = std::fs::remove_dir(now);
    if now.exists() {
        return Ok(false);
    }
    std::fs::rename(was, now).map_err(at(was))?;
    Ok(true)
}
/// The records inside the folder get their name. What was written last and is still beside them goes in first.
pub fn records(data: &Path) -> Kept<bool> {
    let (was, now) = (data.join(WAS), data.join(DB));
    if now.exists() || !was.is_file() {
        return Ok(false);
    }
    let settled = || -> rusqlite::Result<bool> {
        let db = Connection::open(&was)?;
        db.busy_timeout(Duration::from_secs(5))?;
        let busy: i64 = db.query_row("pragma wal_checkpoint(truncate)", [], |r| r.get(0))?;
        let how: String = db.query_row("pragma journal_mode=delete", [], |r| r.get(0))?;
        Ok(busy == 0 && how == "delete")
    };
    match settled() {
        Ok(true) => {}
        Ok(false) => return Err(StoreError::Damaged("another program holds the records".into())),
        // a file that cannot be read keeps what is beside it, and is dealt with where every damaged one is
        Err(_) => {
            for end in ["-wal", "-shm"] {
                let f = data.join(format!("{WAS}{end}"));
                if f.exists() {
                    std::fs::rename(&f, data.join(format!("{DB}{end}"))).map_err(at(&f))?;
                }
            }
        }
    }
    std::fs::rename(&was, &now).map_err(at(&was))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("batriq-named-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn read(f: &Path) -> String {
        Connection::open(f).unwrap().query_row("select x from t order by rowid desc", [], |r| r.get(0)).unwrap()
    }
    #[test]
    fn his_folder_and_records_come_along_with_what_was_written_last() {
        let d = dir("all");
        let (was, now) = (d.join(FOLDER_WAS), d.join("Batriq"));
        std::fs::create_dir_all(was.join("rooms/a")).unwrap();
        std::fs::write(was.join("rooms/a/x.html"), "له").unwrap();
        let db = Connection::open(was.join(WAS)).unwrap();
        let _: String = db.query_row("pragma journal_mode=wal", [], |r| r.get(0)).unwrap();
        db.execute_batch("create table t(x); insert into t values('أول'); insert into t values('آخر');").unwrap();
        // the program ended without closing: its last words are in the file beside
        std::mem::forget(db);
        let beside = std::fs::read(was.join("majlis.db-wal")).unwrap();
        assert!(!beside.is_empty());
        let still = d.join("still");
        std::fs::create_dir_all(still.join("rooms/a")).unwrap();
        for f in ["majlis.db", "majlis.db-wal", "rooms/a/x.html"] {
            std::fs::copy(was.join(f), still.join(f)).unwrap();
        }
        assert!(folder(&still, &now).unwrap() && !still.exists());
        assert!(records(&now).unwrap());
        assert!(!now.join(WAS).exists() && !now.join("majlis.db-wal").exists());
        assert_eq!(read(&now.join(DB)), "آخر");
        assert_eq!(std::fs::read_to_string(now.join("rooms/a/x.html")).unwrap(), "له");
        // once is enough
        assert!(!records(&now).unwrap() && !folder(&still, &now).unwrap());
    }
    #[test]
    fn nothing_he_has_already_gives_way() {
        let d = dir("both");
        let (was, now) = (d.join(FOLDER_WAS), d.join("Batriq"));
        for (p, f) in [(&was, WAS), (&now, DB)] {
            std::fs::create_dir_all(p).unwrap();
            std::fs::write(p.join(f), f).unwrap();
        }
        assert!(!folder(&was, &now).unwrap());
        assert_eq!(std::fs::read_to_string(was.join(WAS)).unwrap(), WAS);
        assert_eq!(std::fs::read_to_string(now.join(DB)).unwrap(), DB);
        // and one that is no database is only given the name
        std::fs::remove_file(now.join(DB)).unwrap();
        std::fs::write(now.join(WAS), "not a database, but longer than its first page would have to be".repeat(20))
            .unwrap();
        assert!(records(&now).unwrap() && now.join(DB).exists());
    }
}
