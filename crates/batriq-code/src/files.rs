//! The files of a project as the editor sees them. Nothing outside of its folder is opened or written.
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FileError {
    /// It is not in the project's folder.
    #[error("outside")]
    Outside,
    #[error("too large")]
    Large,
    /// A picture, a program, or an old way of writing letters.
    #[error("not text")]
    NotText,
    /// Somebody else wrote it since it was read.
    #[error("changed")]
    Changed,
    #[error("there already")]
    There,
    #[error("{0}")]
    Io(String),
}
impl From<io::Error> for FileError {
    fn from(e: io::Error) -> FileError {
        FileError::Io(e.to_string())
    }
}
pub type Got<T> = Result<T, FileError>;
pub const MOST: u64 = 50 << 20;
/// Folders that are made by programs, never by hand.
pub const LEFT: [&str; 12] = [
    ".git",
    "node_modules",
    "target",
    ".venv",
    "venv",
    "__pycache__",
    ".next",
    ".cache",
    "dist",
    "build",
    ".idea",
    ".vs",
];

/// How a file was when it was read: enough to know that somebody wrote it since.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub at: Option<SystemTime>,
    pub size: u64,
}
pub fn stamp(p: &Path) -> Option<Stamp> {
    let m = std::fs::metadata(p).ok()?;
    Some(Stamp { at: m.modified().ok(), size: m.len() })
}
/// The path of a file of the project. A name that leads out of it is refused, a link that does as well.
pub fn inside(root: &Path, rel: &str) -> Got<PathBuf> {
    let p = Path::new(rel);
    if rel.is_empty()
        || p.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
        || rel.contains(':')
    {
        return Err(FileError::Outside);
    }
    let full = root.join(p);
    let mut there = full.as_path();
    while !there.exists() {
        there = there.parent().ok_or(FileError::Outside)?;
    }
    if !there.canonicalize()?.starts_with(root.canonicalize()?) {
        return Err(FileError::Outside);
    }
    Ok(full)
}
/// As the project calls it, whatever way the slashes lean.
pub fn relative(root: &Path, full: &Path) -> Option<String> {
    let clean = |p: &Path| p.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/");
    let (r, f) = (clean(root), clean(full));
    let r = r.trim_end_matches('/');
    let same = f.get(..r.len()).is_some_and(|x| x.eq_ignore_ascii_case(r)) && f.as_bytes().get(r.len()) == Some(&b'/');
    same.then(|| f[r.len() + 1..].to_string())
}
pub fn read(root: &Path, rel: &str) -> Got<(String, Stamp)> {
    let p = inside(root, rel)?;
    let s = stamp(&p).ok_or_else(|| FileError::Io("not found".into()))?;
    if s.size > MOST {
        return Err(FileError::Large);
    }
    let b = std::fs::read(&p)?;
    let text = match b.as_slice() {
        [0xff, 0xfe, rest @ ..] => {
            let l: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
            String::from_utf16(&l).map_err(|_| FileError::NotText)?
        }
        _ if b.iter().take(8000).any(|x| *x == 0) => return Err(FileError::NotText),
        _ => String::from_utf8(b).map_err(|_| FileError::NotText)?,
    };
    Ok((text, s))
}
/// Writes it beside and then in its place, so half of it is never there. `was`: how it was when it was read.
pub fn write(root: &Path, rel: &str, text: &str, was: Option<Stamp>) -> Got<Stamp> {
    let p = inside(root, rel)?;
    if let Some(w) = was
        && stamp(&p).is_some_and(|s| s != w)
    {
        return Err(FileError::Changed);
    }
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let half = p.with_extension(format!("{}.batriq-part", std::process::id()));
    let done = std::fs::write(&half, text).and_then(|()| std::fs::rename(&half, &p));
    if let Err(e) = done {
        let _ = std::fs::remove_file(&half);
        return Err(e.into());
    }
    stamp(&p).ok_or(FileError::Changed)
}
/// A name he may give: no way out of its folder, and nothing Windows refuses.
pub fn good_name(n: &str) -> bool {
    let n = n.trim();
    let bad = |c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c);
    !n.is_empty() && n.len() < 200 && !n.contains(bad) && !n.ends_with(['.', ' ']) && n != ".."
}
pub fn make(root: &Path, rel: &str, folder: bool) -> Got<()> {
    let p = inside(root, rel)?;
    if p.exists() {
        return Err(FileError::There);
    }
    if folder {
        std::fs::create_dir_all(p)?;
    } else {
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::File::create_new(p)?;
    }
    Ok(())
}
pub fn rename(root: &Path, from: &str, to: &str) -> Got<()> {
    let (a, b) = (inside(root, from)?, inside(root, to)?);
    // only the size of its letters may change in place
    if b.exists() && !from.eq_ignore_ascii_case(to) {
        return Err(FileError::There);
    }
    Ok(std::fs::rename(a, b)?)
}
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub rel: String,
    pub name: String,
    pub folder: bool,
    pub deep: usize,
    pub open: bool,
}
/// The rows of the list of files: what is in the top folder, and in every folder that is open.
pub fn tree(root: &Path, open: &[String]) -> Vec<Item> {
    let mut out = vec![];
    fn into(root: &Path, dir: &str, deep: usize, open: &[String], out: &mut Vec<Item>) {
        let Ok(l) = std::fs::read_dir(root.join(dir)) else { return };
        let mut l: Vec<(bool, String)> = l
            .flatten()
            .filter_map(|e| Some((!e.file_type().ok()?.is_dir(), e.file_name().to_string_lossy().into_owned())))
            .filter(|(_, n)| n != ".git" && !n.ends_with(".batriq-part"))
            .collect();
        l.sort_by_cached_key(|(file, n)| (*file, n.to_lowercase()));
        for (file, name) in l {
            if out.len() >= 5000 {
                return;
            }
            let rel = if dir.is_empty() { name.clone() } else { format!("{dir}/{name}") };
            let on = !file && open.contains(&rel);
            out.push(Item { rel: rel.clone(), name, folder: !file, deep, open: on });
            if on && deep < 30 {
                into(root, &rel, deep + 1, open, out);
            }
        }
    }
    into(root, "", 0, open, &mut out);
    out
}
/// Every file he may look for by name: not what programs made, and not what git leaves out.
pub fn every(root: &Path, most: usize) -> Vec<String> {
    walk(root).filter_map(|e| relative(root, e.path())).take(most).collect()
}
pub(crate) fn walk(root: &Path) -> impl Iterator<Item = ignore::DirEntry> {
    ignore::WalkBuilder::new(root)
        .hidden(false)
        .require_git(false)
        .git_global(false)
        .filter_entry(|e| {
            e.depth() == 0 || !e.file_type().is_some_and(|t| t.is_dir() && LEFT.iter().any(|x| e.file_name() == *x))
        })
        .sort_by_file_name(std::ffi::OsStr::cmp)
        .build()
        .flatten()
        .filter(|e| e.file_type().is_some_and(|t| t.is_file()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("batriq code {n} {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn nothing_outside_is_touched() {
        let d = dir("inside");
        for bad in ["", "..", "../a", "a/../../b", "C:/x", "/x", r"\\srv\x", "a:b"] {
            assert_eq!(inside(&d, bad), Err(FileError::Outside), "{bad}");
        }
        assert!(inside(&d, "new/deep/ملف.txt").is_ok());
        assert_eq!(relative(&d, &d.join("أ/b.rs")).as_deref(), Some("أ/b.rs"));
        assert_eq!(relative(&d, Path::new("C:/elsewhere")), None);
        assert!(good_name("صفحة 1.html") && !good_name("a/b") && !good_name("..") && !good_name("x."));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn what_somebody_else_wrote_is_not_written_over() {
        let d = dir("write");
        let s = write(&d, "a/ب.txt", "one", None).unwrap();
        let s = write(&d, "a/ب.txt", "two", Some(s)).unwrap();
        assert_eq!(read(&d, "a/ب.txt").unwrap(), ("two".into(), s));
        std::fs::write(d.join("a/ب.txt"), "by another").unwrap();
        assert_eq!(write(&d, "a/ب.txt", "mine", Some(s)), Err(FileError::Changed));
        assert_eq!(read(&d, "a/ب.txt").unwrap().0, "by another");
        std::fs::write(d.join("p.png"), [0x89, b'P', 0, 0, 1]).unwrap();
        assert_eq!(read(&d, "p.png").unwrap_err(), FileError::NotText);
        std::fs::write(d.join("old.txt"), [0xff, 0xfe, 0x28, 0x06]).unwrap();
        assert_eq!(read(&d, "old.txt").unwrap().0, "ب");
        assert_eq!(make(&d, "p.png", false), Err(FileError::There));
        make(&d, "node_modules", true).unwrap();
        make(&d, "node_modules/x.js", false).unwrap();
        let t = tree(&d, &["a".into()]);
        assert_eq!(
            t.iter().map(|i| i.rel.as_str()).collect::<Vec<_>>(),
            ["a", "a/ب.txt", "node_modules", "old.txt", "p.png"]
        );
        assert_eq!(every(&d, 99), ["a/ب.txt", "old.txt", "p.png"]);
        rename(&d, "a", "b").unwrap();
        assert!(d.join("b/ب.txt").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
