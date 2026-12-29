//! The app's own log: only on this computer, never large, and without anything that looks like a secret.
use batriq_core::re;
use batriq_core::text::Find;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

const MOST: u64 = 2 << 20;
const OLD: usize = 4;
/// A longer line is cut: looking through it for secrets would hold up whoever writes it.
const LINE: usize = 4000;

struct Book {
    dir: PathBuf,
    file: Option<File>,
    size: u64,
}
impl Book {
    fn open(&mut self) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let f = OpenOptions::new().create(true).append(true).open(self.dir.join("app.log"))?;
        self.size = f.metadata()?.len();
        self.file = Some(f);
        Ok(())
    }
    /// The full one steps aside, and the oldest goes.
    fn turn(&mut self) {
        self.file = None;
        let name = |i: usize| self.dir.join(format!("app.{i}.log"));
        for i in (1..OLD).rev() {
            let _ = std::fs::rename(name(i), name(i + 1));
        }
        let _ = std::fs::rename(self.dir.join("app.log"), name(1));
    }
}
#[derive(Clone)]
pub struct Log(Arc<Mutex<Book>>);
impl Write for Log {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let whole = String::from_utf8_lossy(b);
        let line = match whole.char_indices().nth(LINE) {
            Some((at, _)) => format!("{}…\n", clean(&whole[..at])),
            None => clean(&whole),
        };
        let mut book = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if book.size > MOST {
            book.turn();
        }
        if book.file.is_none() {
            book.open()?;
        }
        book.size += line.len() as u64;
        if let Some(f) = &mut book.file {
            f.write_all(line.as_bytes())?;
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
/// Without addresses, keys, tokens or the name of his account.
fn clean(s: &str) -> String {
    let s = re!(r"[\w.+-]+@[\w-]+\.[\w.-]+").swap(s, "‹mail›");
    let s =
        re!(r"(bearer|token|password|passwd|secret|api[_-]?key|cookie|session)([\s\u{22}':=]+)[^\s\u{22}',;]{6,}", "i")
            .swap(&s, "$1$2‹hidden›");
    let s = re!(r"\b(sk|ghp|gho|xox[bp]|AIza)[-_\w]{12,}").swap(&s, "‹hidden›");
    re!(r"([a-z]:[\\/]+users[\\/]+)[^\\/\s\u{22}]+", "i").swap(&s, "$1‹user›").to_string()
}
pub fn begin(dir: &Path) {
    let log = Log(Arc::new(Mutex::new(Book { dir: dir.to_path_buf(), file: None, size: 0 })));
    let level = if std::env::var_os("BATRIQ_DEBUG").is_some() { tracing::Level::DEBUG } else { tracing::Level::INFO };
    let writer = move || log.clone();
    let done = tracing_subscriber::fmt()
        .with_max_level(level)
        .with_ansi(false)
        .with_target(true)
        .with_writer(writer)
        .try_init();
    if done.is_err() {
        return;
    }
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        tracing::error!("a fault in the program: {p}");
        usual(p);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nothing_private_is_written() {
        let s = clean(r#"from someone@mail.com token: abcdef123456 at C:\Users\someone\x sk-abcdefghijklmnop "#);
        for bad in ["someone", "abcdef123456", "sk-abc"] {
            assert!(!s.contains(bad), "{s}");
        }
        assert!(s.contains("‹user›\\x"), "{s}");
    }
    #[test]
    fn a_full_log_steps_aside() {
        let dir = std::env::temp_dir().join(format!("batriq-log-{}", std::process::id()));
        let mut l = Log(Arc::new(Mutex::new(Book { dir: dir.clone(), file: None, size: 0 })));
        // one endless line does not hold anybody up, and is cut
        l.write_all(&vec![b'a'; 5 << 20]).expect("written");
        assert!(dir.join("app.log").metadata().expect("there").len() < 5000);
        l.0.lock().expect("free").size = MOST + 1;
        l.write_all(b"next\n").expect("written");
        let there = |n: &str| dir.join(n).exists();
        assert!(there("app.log") && there("app.1.log") && !there("app.2.log"));
        assert_eq!(std::fs::read_to_string(dir.join("app.log")).expect("read"), "next\n");
        drop(l);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
