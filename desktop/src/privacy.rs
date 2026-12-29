//! The code that hides the window, and taking everything of his away when he says so.
use batriq_core::keep::hex;
use batriq_core::words::now;
use batriq_system::files;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The name of the file the code is kept in. Taking it away while the app is closed takes the lock off: it hides the screen, and is no safe.
pub const FILE: &str = "lock.json";
/// The shortest code.
pub const LEAST: usize = 4;
const ROUNDS: u32 = 60_000;
/// After so many wrong codes one waits.
const TRIES: u32 = 5;
const WAIT: i64 = 30_000;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    salt: String,
    mark: String,
    /// Minutes without a touch until it locks by itself. 0: only on opening, or when he locks it.
    idle: u32,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Tried {
    Open,
    Wrong,
    /// Seconds until the next try.
    Wait(i64),
}
#[derive(Default)]
struct Now {
    kept: Option<Kept>,
    wrong: u32,
    until: i64,
}
pub struct Lock {
    file: PathBuf,
    now: Mutex<Now>,
}
fn mark(code: &str, salt: &str) -> String {
    (0..ROUNDS).fold(format!("{salt}:{code}"), |s, _| hex(format!("{salt}{s}").as_bytes()))
}
/// Arabic digits are the same code.
fn plain(code: &str) -> String {
    code.trim()
        .chars()
        .map(|c| "٠١٢٣٤٥٦٧٨٩".chars().position(|x| x == c).map_or(c, |n| (b'0' + n as u8) as char))
        .collect()
}
impl Lock {
    pub fn open(dir: &Path) -> Lock {
        let file = dir.join(FILE);
        // a file that is there and cannot be read keeps it shut: it is not a way in
        let kept = std::fs::read(&file).ok().map(|b| serde_json::from_slice::<Kept>(&b).unwrap_or_default());
        Lock { file, now: Mutex::new(Now { kept, ..Now::default() }) }
    }
    fn with<T>(&self, f: impl FnOnce(&mut Now) -> T) -> T {
        f(&mut self.now.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
    }
    pub fn on(&self) -> bool {
        self.with(|n| n.kept.is_some())
    }
    pub fn idle(&self) -> u32 {
        self.with(|n| n.kept.as_ref().map_or(0, |k| k.idle))
    }
    fn write(&self, k: Kept) -> std::io::Result<()> {
        files::save(&self.file, serde_json::to_string(&k)?.as_bytes())?;
        self.with(|n| *n = Now { kept: Some(k), ..Now::default() });
        Ok(())
    }
    pub fn set(&self, code: &str) -> std::io::Result<()> {
        let salt = hex(format!("{}{:?}{}", now(), std::time::Instant::now(), std::process::id()).as_bytes());
        self.write(Kept { mark: mark(&plain(code), &salt), salt, idle: 10 })
    }
    pub fn set_idle(&self, minutes: u32) -> std::io::Result<()> {
        let Some(k) = self.with(|n| n.kept.clone()) else { return Ok(()) };
        self.write(Kept { idle: minutes, ..k })
    }
    pub fn take_off(&self) -> std::io::Result<()> {
        std::fs::remove_file(&self.file)?;
        self.with(|n| *n = Now::default());
        Ok(())
    }
    pub fn try_code(&self, code: &str) -> Tried {
        let (kept, until) = self.with(|n| (n.kept.clone(), n.until));
        let left = until - now();
        if left > 0 {
            return Tried::Wait(left / 1000 + 1);
        }
        let Some(k) = kept else { return Tried::Open };
        if mark(&plain(code), &k.salt) == k.mark {
            self.with(|n| n.wrong = 0);
            return Tried::Open;
        }
        self.with(|n| {
            n.wrong += 1;
            if n.wrong >= TRIES {
                (n.wrong, n.until) = (0, now() + WAIT);
                return Tried::Wait(WAIT / 1000);
            }
            Tried::Wrong
        })
    }
}

// ---- taking everything away ----
const SAID: &str = "erase.txt";
const DB: &str = "batriq.db";
/// Everything the app itself puts in its folder. What is not on this list stays.
const FOLDERS: [&str; 16] = [
    "accounts",
    "addons",
    "library",
    "code",
    "backups",
    "rooms",
    "study",
    "sites",
    "window",
    "copies",
    "logs",
    "shelf",
    "voice",
    "extension",
    "imports",
    "versions",
];
const FILES: [&str; 13] = [
    DB,
    batriq_system::vault::FILE,
    batriq_runtime::sealed::FILE,
    "batriq.db-wal",
    "batriq.db-shm",
    "index.db",
    "index.db-wal",
    "index.db-shm",
    "window.json",
    FILE,
    "open.txt",
    "update.json",
    "settings-before.json",
];
/// He said it, in so many words. It is done when the app is closed.
pub fn ask_erase(data: &Path) -> std::io::Result<()> {
    std::fs::write(data.join(SAID), "everything")
}
/// Takes away what is his, only if he said so. What could not go is told by name; the word stays for the next time then.
pub fn erase(data: &Path) -> Option<Vec<String>> {
    let said = data.join(SAID);
    if std::fs::read_to_string(&said).ok()? != "everything" {
        return None;
    }
    let mut left = vec![];
    let mut gone = |name: &str, r: std::io::Result<()>| match r {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => left.push(name.to_string()),
        _ => {}
    };
    for f in FOLDERS {
        // a folder that only points elsewhere is taken off, and what it points to stays
        gone(f, std::fs::remove_dir_all(data.join(f)));
    }
    for f in FILES {
        gone(f, std::fs::remove_file(data.join(f)));
    }
    let old = |n: &str| n.starts_with("records-") && n.ends_with(".key");
    for f in std::fs::read_dir(data).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if old(&name) {
            gone(&name, std::fs::remove_file(f.path()));
        }
    }
    // the record of the app itself is still open: it goes the next time
    left.retain(|f| f != "logs");
    if left.is_empty() {
        let _ = std::fs::remove_file(said);
    }
    Some(left)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dir(name: &str) -> PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.test-data/run").join(format!("{name}-{}", now()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn only_his_code_opens_it() {
        let d = dir("lock");
        let l = Lock::open(&d);
        assert!(!l.on() && l.try_code("") == Tried::Open);
        l.set("4821").unwrap();
        assert!(!std::fs::read_to_string(d.join(FILE)).unwrap().contains("4821"), "the code itself is not written");
        let l = Lock::open(&d);
        assert!(l.on() && l.idle() == 10 && l.try_code("٤٨٢١") == Tried::Open);
        for _ in 0..4 {
            assert_eq!(l.try_code("0000"), Tried::Wrong);
        }
        assert!(matches!(l.try_code("0000"), Tried::Wait(_)) && matches!(l.try_code("4821"), Tried::Wait(_)));
        std::fs::write(d.join(FILE), "broken").unwrap();
        let l = Lock::open(&d);
        assert!(l.on() && l.try_code("") == Tried::Wrong, "a damaged file does not open it");
        l.take_off().unwrap();
        assert!(!Lock::open(&d).on());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn only_what_the_app_made_goes_and_only_when_he_said_it() {
        let d = dir("erase");
        let his = dir("erase-project");
        std::fs::write(his.join("index.html"), "mine").unwrap();
        for f in ["rooms/a/output", "backups", "my notes"] {
            std::fs::create_dir_all(d.join(f)).unwrap();
        }
        for f in ["batriq.db", "window.json", "rooms/a/output/x.html", "my notes/keep.txt", "keep.txt"] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        assert_eq!(erase(&d), None, "he did not say it");
        assert!(d.join("batriq.db").exists());
        ask_erase(&d).unwrap();
        assert_eq!(erase(&d), Some(vec![]));
        let mut left: Vec<String> =
            std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into()).collect();
        left.sort();
        assert_eq!(left, ["keep.txt", "my notes"]);
        assert!(his.join("index.html").exists() && erase(&d).is_none());
        std::fs::remove_dir_all(d).unwrap();
        std::fs::remove_dir_all(his).unwrap();
    }
}
