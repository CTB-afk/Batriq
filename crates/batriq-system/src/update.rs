//! A newer version of the app from a package he chooses, and the way back. Nothing is looked for or brought from the internet.
//! A package is taken only when it is signed with the key this build knows, and every file in it is the one that was signed.
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The version of this program. A trial of an update is built with another one.
pub const VERSION: &str = match option_env!("BATRIQ_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
/// The open half of the key that packages are signed with, chosen when the app is built. Empty: this build takes none.
pub const KEY: &str = match option_env!("BATRIQ_UPDATE_KEY") {
    Some(k) => k,
    None => "",
};
pub const ENDING: &str = "batriq";
const APP: &str = "Batriq";
pub const EXE: &str = "Batriq.exe";
const SYSTEM: &str = "windows-x86_64";
const SEAL: &[u8] = b"Batriq release 1\n";
const PAPER: &str = "release.json";
const SIGN: &str = "release.sig";
/// More than this is not this app.
const MOST: u64 = 600_000_000;
const FILES: usize = 5000;
/// So long the new one has to open before the old one comes back.
const OPENS_IN: Duration = Duration::from_secs(90);
/// These belong to one way of installing, and are renewed only where they are already.
const IF_THERE: [&str; 2] = ["Uninstall.exe", "portable.txt"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    #[default]
    Stable,
    Beta,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notes {
    pub ar: Vec<String>,
    pub en: Vec<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Piece {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}
/// What a package says of itself. All of it is signed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Release {
    pub app: String,
    pub version: String,
    pub channel: Channel,
    pub system: String,
    pub at: i64,
    /// The shape of the records it writes.
    pub schema: u32,
    /// The oldest version that may go to it in one step.
    pub from: String,
    /// The version of the talk with the browser extension, and of the extension inside.
    pub link: u32,
    pub extension: String,
    pub notes: Notes,
    pub files: Vec<Piece>,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Fault {
    /// This build knows no key.
    NoKey,
    NotOne,
    /// Signed by nobody this build knows, or not at all.
    Signature,
    OtherApp,
    /// A file is not the one that was signed.
    Changed(String),
    Extra(String),
    Missing(String),
    Old(String),
    Same,
    Beta,
    /// It cannot read records as new as his.
    Records,
    Step(String),
    Room,
    Busy(String),
    File(String),
}
impl From<io::Error> for Fault {
    fn from(e: io::Error) -> Fault {
        match e.kind() {
            io::ErrorKind::StorageFull => Fault::Room,
            _ => Fault::File(e.to_string()),
        }
    }
}
type Res<T> = Result<T, Fault>;

/// `3.10.1` is newer than `3.9`. What follows a dash comes before the version itself.
pub fn order(v: &str) -> (u32, u32, u32, bool, String) {
    let (n, tail) = v.split_once('-').unwrap_or((v, ""));
    let mut n = n.split('.').map(|x| x.parse().unwrap_or(0));
    let mut next = || n.next().unwrap_or(0);
    (next(), next(), next(), tail.is_empty(), tail.into())
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    let s = s.trim();
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut out = [0; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}
fn sum(r: &mut impl Read, to: &mut impl Write) -> io::Result<(u64, String)> {
    let (mut h, mut n, mut b) = (Sha256::new(), 0, vec![0; 1 << 17]);
    loop {
        let k = r.read(&mut b)?;
        if k == 0 {
            return Ok((n, hex(&h.finalize())));
        }
        h.update(&b[..k]);
        to.write_all(&b[..k])?;
        n += k as u64;
    }
}
/// What a file comes to, in letters.
pub fn print_of(p: &Path) -> io::Result<String> {
    Ok(sum(&mut File::open(p)?, &mut io::sink())?.1)
}
/// A name that stays inside its folder.
fn safe(p: &str) -> bool {
    let odd = |x: &str| {
        x.is_empty()
            || x == "."
            || x == ".."
            || x.ends_with(['.', ' '])
            || x.contains([':', '\\', '*', '?', '"', '<', '>', '|'])
            || x.chars().any(char::is_control)
    };
    !p.is_empty() && p.len() < 200 && !p.split('/').any(odd)
}
fn paper(z: &mut zip::ZipArchive<File>, name: &str, most: u64) -> Res<Vec<u8>> {
    let f = z.by_name(name).map_err(|_| Fault::NotOne)?;
    let mut out = vec![];
    f.take(most + 1).read_to_end(&mut out).map_err(|_| Fault::NotOne)?;
    if out.len() as u64 > most { Err(Fault::NotOne) } else { Ok(out) }
}
/// Whose is it, and what does it say? Read before anything is unpacked.
pub fn read(file: &Path, key: &str) -> Res<Release> {
    let key = unhex::<32>(key).and_then(|k| VerifyingKey::from_bytes(&k).ok()).ok_or(Fault::NoKey)?;
    let mut z = zip::ZipArchive::new(File::open(file)?).map_err(|_| Fault::NotOne)?;
    let text = paper(&mut z, PAPER, 4_000_000)?;
    let sign = paper(&mut z, SIGN, 1000).map_err(|_| Fault::Signature)?;
    let sign = unhex::<64>(&String::from_utf8_lossy(&sign)).ok_or(Fault::Signature)?;
    key.verify_strict(&[SEAL, &text].concat(), &Signature::from_bytes(&sign)).map_err(|_| Fault::Signature)?;
    let r: Release = serde_json::from_slice(&text).map_err(|_| Fault::NotOne)?;
    if r.app != APP || r.system != SYSTEM {
        return Err(Fault::OtherApp);
    }
    let named: BTreeSet<String> = r.files.iter().map(|f| f.path.to_lowercase()).collect();
    if named.len() != r.files.len()
        || r.files.len() > FILES
        || r.files.iter().map(|f| f.size).sum::<u64>() > MOST
        || !named.contains(&EXE.to_lowercase())
        || !r.files.iter().all(|f| safe(&f.path))
    {
        return Err(Fault::NotOne);
    }
    Ok(r)
}
/// May the app as it is now become this one? `schema`: the shape of his records.
pub fn fits(r: &Release, now: &str, channel: Channel, schema: u32) -> Res<()> {
    if r.channel == Channel::Beta && channel != Channel::Beta {
        return Err(Fault::Beta);
    }
    if order(&r.version) == order(now) {
        return Err(Fault::Same);
    }
    if order(&r.version) < order(now) {
        return Err(Fault::Old(r.version.clone()));
    }
    if order(now) < order(&r.from) {
        return Err(Fault::Step(r.from.clone()));
    }
    if r.schema < schema { Err(Fault::Records) } else { Ok(()) }
}
/// Unpacks it into a new folder, and looks at every file on the way. What is not in the signed list is not written.
pub fn unpack(file: &Path, r: &Release, to: &Path) -> Res<()> {
    let mut z = zip::ZipArchive::new(File::open(file)?).map_err(|_| Fault::NotOne)?;
    let named: BTreeSet<String> = r.files.iter().map(|f| format!("app/{}", f.path)).collect();
    for n in z.file_names() {
        let n = n.map_err(|_| Fault::NotOne)?;
        if !n.ends_with('/') && n != PAPER && n != SIGN && !named.contains(n.as_ref()) {
            return Err(Fault::Extra(n.into()));
        }
    }
    if to.exists() {
        fs::remove_dir_all(to)?;
    }
    let done = r.files.iter().try_for_each(|f| {
        let e = z.by_name(&format!("app/{}", f.path)).map_err(|_| Fault::Missing(f.path.clone()))?;
        let at = to.join(&f.path);
        fs::create_dir_all(at.parent().unwrap_or(to))?;
        let mut out = File::create(&at)?;
        // a damaged one ends in an error of its own while it is read
        let (n, s) = sum(&mut e.take(f.size + 1), &mut out).map_err(|e| match e.kind() {
            io::ErrorKind::StorageFull => Fault::Room,
            _ => Fault::Changed(f.path.clone()),
        })?;
        out.sync_all()?;
        if n == f.size && s == f.sha256 { Ok(()) } else { Err(Fault::Changed(f.path.clone())) }
    });
    if done.is_err() {
        let _ = fs::remove_dir_all(to);
    }
    done
}
/// Makes a package. Used by whoever puts out a version, never by the app.
pub fn pack(app: &Path, mut r: Release, secret: &[u8; 32], to: &Path) -> Res<Release> {
    (r.app, r.system) = (APP.into(), SYSTEM.into());
    r.files = pieces(app)?;
    let text = serde_json::to_vec_pretty(&r).map_err(|e| Fault::File(e.to_string()))?;
    let sign = SigningKey::from_bytes(secret).sign(&[SEAL, &text].concat());
    let mut z = zip::ZipWriter::new(File::create(to)?);
    let how = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let bad = |e: zip::result::ZipError| Fault::File(e.to_string());
    for (name, b) in [(PAPER, text.as_slice()), (SIGN, hex(&sign.to_bytes()).as_bytes())] {
        z.start_file(name, how).map_err(bad)?;
        z.write_all(b)?;
    }
    for f in &r.files {
        z.start_file(format!("app/{}", f.path), how).map_err(bad)?;
        io::copy(&mut File::open(app.join(&f.path))?, &mut z)?;
    }
    z.finish().map_err(bad)?;
    Ok(r)
}
/// The open half of a key.
pub fn open_half(secret: &[u8; 32]) -> String {
    hex(&SigningKey::from_bytes(secret).verifying_key().to_bytes())
}
/// Every file in a folder, with what it is made of.
fn pieces(dir: &Path) -> Res<Vec<Piece>> {
    fn walk(top: &Path, d: &Path, out: &mut Vec<Piece>) -> io::Result<()> {
        for e in fs::read_dir(d)? {
            let e = e?;
            let kind = e.file_type()?;
            if kind.is_dir() {
                walk(top, &e.path(), out)?;
            } else if kind.is_file() {
                let (size, sha256) = sum(&mut File::open(e.path())?, &mut io::sink())?;
                let path = e.path().strip_prefix(top).unwrap_or(&e.path()).to_string_lossy().replace('\\', "/");
                out.push(Piece { path, size, sha256 });
            }
        }
        Ok(())
    }
    let mut out = vec![];
    walk(dir, dir, &mut out)?;
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

// ---- the versions that stay, and the change itself ----
/// A version that was here, whole, with the copy of the records from its last moment.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Old {
    pub version: String,
    pub schema: u32,
    pub at: i64,
    /// The name of the copy of the records among the copies.
    pub records: String,
    pub files: Vec<Piece>,
}
/// How the last change went, written for the one that opens next.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Went {
    pub from: String,
    pub to: String,
    pub back: bool,
    /// `going`, `opened`, `done` or `failed`.
    pub how: String,
    pub why: String,
    pub at: i64,
}
fn versions(data: &Path) -> PathBuf {
    data.join("versions")
}
fn note(data: &Path) -> PathBuf {
    data.join("update.json")
}
pub fn went(data: &Path) -> Option<Went> {
    serde_json::from_slice(&fs::read(note(data)).ok()?).ok()
}
pub fn say_went(data: &Path, w: &Went) -> io::Result<()> {
    crate::files::save(&note(data), &serde_json::to_vec(w).unwrap_or_default())
}
pub fn forget_went(data: &Path) {
    let _ = fs::remove_file(note(data));
}
/// The versions he can go back to, the newest first.
pub fn kept(data: &Path) -> Vec<Old> {
    let of = |e: fs::DirEntry| serde_json::from_slice::<Old>(&fs::read(e.path().join("kept.json")).ok()?).ok();
    let mut l: Vec<Old> = fs::read_dir(versions(data)).into_iter().flatten().flatten().filter_map(of).collect();
    l.sort_by_key(|o| std::cmp::Reverse(o.at));
    l
}
/// The things at the top of the app's folder that a package brings.
fn tops(files: &[Piece]) -> BTreeSet<String> {
    files.iter().map(|f| f.path.split('/').next().unwrap_or("").to_string()).collect()
}
/// Keeps the app as it is now, so that he can come back to it. Only what a new one would replace.
pub fn keep(data: &Path, app: &Path, old: Old, new: &[Piece], stay: usize) -> Res<()> {
    let to = versions(data).join(&old.version);
    if to.exists() {
        fs::remove_dir_all(&to)?;
    }
    fs::create_dir_all(to.join("app"))?;
    let done = (|| {
        for name in tops(new) {
            let (a, b) = (app.join(&name), to.join("app").join(&name));
            if a.is_dir() {
                copy_dir(&a, &b)?;
            } else if a.is_file() {
                fs::copy(&a, &b)?;
            }
        }
        let files = pieces(&to.join("app"))?;
        let text = serde_json::to_vec(&Old { files, ..old.clone() }).unwrap_or_default();
        crate::files::save(&to.join("kept.json"), &text)?;
        Ok(())
    })();
    if done.is_err() {
        let _ = fs::remove_dir_all(&to);
        return done;
    }
    for o in kept(data).into_iter().skip(stay) {
        let _ = fs::remove_dir_all(versions(data).join(o.version));
    }
    Ok(())
}
fn copy_dir(a: &Path, b: &Path) -> io::Result<()> {
    fs::create_dir_all(b)?;
    for e in fs::read_dir(a)? {
        let e = e?;
        let to = b.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &to)?;
        } else {
            fs::copy(e.path(), to)?;
        }
    }
    Ok(())
}
/// Makes a kept version ready to take its place again. Every file has to be as it was.
pub fn bring_back(data: &Path, version: &str, to: &Path) -> Res<Old> {
    let o = kept(data).into_iter().find(|o| o.version == version).ok_or_else(|| Fault::Missing(version.into()))?;
    let from = versions(data).join(&o.version).join("app");
    if to.exists() {
        fs::remove_dir_all(to)?;
    }
    let done = copy_dir(&from, to).map_err(Fault::from).and_then(|()| {
        let now = pieces(to)?;
        for f in &o.files {
            match now.iter().find(|n| n.path == f.path) {
                Some(n) if n == f => {}
                Some(_) => return Err(Fault::Changed(f.path.clone())),
                None => return Err(Fault::Missing(f.path.clone())),
            }
        }
        if now.iter().any(|f| f.path == EXE) { Ok(()) } else { Err(Fault::NotOne) }
    });
    if done.is_err() {
        let _ = fs::remove_dir_all(to);
    }
    done.map(|()| o)
}
/// A folder beside the app for what is about to come in. Fails here, before anything closes, when he may not write there.
pub fn beside(app: &Path) -> Res<PathBuf> {
    let d = app.join(format!("new-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]));
    fs::create_dir_all(&d)?;
    Ok(d)
}
/// What an earlier change left in the app's folder. The program that made it is gone by now.
pub fn sweep(app: &Path) {
    let ours = |n: &str| {
        n.strip_prefix("new-")
            .or(n.strip_prefix("old-"))
            .is_some_and(|x| x.len() == 8 && x.bytes().all(|b| b.is_ascii_hexdigit()))
    };
    for e in fs::read_dir(app).into_iter().flatten().flatten() {
        if e.file_name().to_str().is_some_and(ours) && e.file_type().is_ok_and(|t| t.is_dir()) {
            let _ = fs::remove_dir_all(e.path());
        }
    }
}
/// Puts what is in `new` in the place of what is in `app`. A program that runs may be moved aside, but not written over. All of it or nothing.
fn swap(app: &Path, new: &Path) -> Res<Swapped> {
    let old = app.join(format!("old-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]));
    fs::create_dir_all(&old)?;
    let mut s = Swapped { app: app.into(), new: new.into(), old, moved: vec![] };
    let names: Vec<String> = fs::read_dir(new)?.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    for name in names {
        let at = app.join(&name);
        if IF_THERE.contains(&name.as_str()) && !at.exists() {
            continue;
        }
        let was = at.exists();
        if was && let Err(e) = patient(|| fs::rename(&at, s.old.join(&name))) {
            s.undo();
            return Err(Fault::Busy(format!("{name}: {e}")));
        }
        s.moved.push((name.clone(), was, false));
        if let Err(e) = patient(|| fs::rename(new.join(&name), &at)) {
            s.undo();
            return Err(e.into());
        }
        if let Some(m) = s.moved.last_mut() {
            m.2 = true;
        }
    }
    Ok(s)
}
/// Something that watches files may hold one for a moment.
fn patient(f: impl Fn() -> io::Result<()>) -> io::Result<()> {
    for _ in 0..20 {
        if f().is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    f()
}
struct Swapped {
    app: PathBuf,
    new: PathBuf,
    old: PathBuf,
    /// Its name, whether there was one before, and whether the new one is there.
    moved: Vec<(String, bool, bool)>,
}
impl Swapped {
    fn undo(&mut self) {
        for (name, was, there) in self.moved.drain(..).rev() {
            let at = self.app.join(&name);
            if there {
                let _ = patient(|| fs::rename(&at, self.new.join(&name)));
            }
            if was && let Err(e) = patient(|| fs::rename(self.old.join(&name), &at)) {
                tracing::error!("{name} could not come back: {e}");
            }
        }
        let _ = fs::remove_dir_all(&self.new);
        let _ = fs::remove_dir(&self.old);
    }
}
/// What is to be done once everything is saved and closed.
#[derive(Debug, Clone)]
pub struct Plan {
    pub app: PathBuf,
    pub new: PathBuf,
    pub data: PathBuf,
    pub went: Went,
    /// The records, the copy they are as now, and the copy that has to take their place first.
    pub db: PathBuf,
    pub now: PathBuf,
    pub records: Option<PathBuf>,
}
fn put_records(db: &Path, copy: &Path) -> io::Result<()> {
    let end = |e: &str| PathBuf::from(format!("{}{e}", db.display()));
    let fresh = end(".new");
    fs::copy(copy, &fresh)?;
    for e in ["-wal", "-shm"] {
        match fs::remove_file(end(e)) {
            Err(x) if x.kind() != io::ErrorKind::NotFound => return Err(x),
            _ => {}
        }
    }
    fs::rename(fresh, db)
}
/// The old program does this as its last act: it moves aside, opens the new one, and waits to see it open. When it does not, everything is as it was, and the old one opens again.
pub fn change(p: &Plan) -> bool {
    change_in(p, OPENS_IN, &[])
}
fn change_in(p: &Plan, wait: Duration, more: &[&str]) -> bool {
    let exe = p.app.join(EXE);
    let failed = |why: String| {
        tracing::error!("the change to {} did not go: {why}", p.went.to);
        let _ = say_went(&p.data, &Went { how: "failed".into(), why, ..p.went.clone() });
        let _ = std::process::Command::new(&exe).args(more).current_dir(&p.app).spawn();
        false
    };
    let mut s = match swap(&p.app, &p.new) {
        Ok(s) => s,
        Err(e) => {
            let _ = fs::remove_dir_all(&p.new);
            return failed(format!("{e:?}"));
        }
    };
    let undo = |s: &mut Swapped, records: bool| {
        s.undo();
        if records && let Err(e) = put_records(&p.db, &p.now) {
            tracing::error!("the records could not come back: {e}");
        }
    };
    if let Some(r) = &p.records
        && let Err(e) = put_records(&p.db, r)
    {
        undo(&mut s, true);
        return failed(e.to_string());
    }
    let _ = say_went(&p.data, &Went { how: "going".into(), ..p.went.clone() });
    let mut child = match std::process::Command::new(&exe).arg("--updated").args(more).current_dir(&p.app).spawn() {
        Ok(c) => c,
        Err(e) => {
            undo(&mut s, p.records.is_some());
            return failed(e.to_string());
        }
    };
    let end = std::time::Instant::now() + wait;
    let why = loop {
        if went(&p.data).is_some_and(|w| w.how == "opened") {
            let _ = fs::remove_dir_all(&p.new);
            return true;
        }
        if let Ok(Some(c)) = child.try_wait() {
            break format!("exit {}", c.code().unwrap_or(-1));
        }
        if std::time::Instant::now() > end {
            break "timeout".into();
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    // it is this one's own child, and nothing else is ended
    let _ = child.kill();
    let _ = child.wait();
    undo(&mut s, true);
    failed(why)
}
/// Windows shows the version in its list of programs: only of the copy that is in this folder.
pub fn tell_windows(app: &Path) {
    let key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Batriq";
    let Ok(k) = windows_registry::CURRENT_USER.options().read().write().open(key) else { return };
    let here = k.get_string("InstallLocation").is_ok_and(|d| Path::new(&d) == app);
    if here && let Err(e) = k.set_string("DisplayVersion", VERSION) {
        tracing::warn!("the list of programs: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SECRET: [u8; 32] = [7; 32];

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("batriq-update-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    fn app(d: &Path, exe: &[u8], more: &str) -> PathBuf {
        fs::create_dir_all(d.join("docs")).unwrap();
        fs::write(d.join(EXE), exe).unwrap();
        fs::write(d.join("docs/A.md"), more).unwrap();
        d.into()
    }
    fn release(version: &str) -> Release {
        Release { version: version.into(), from: "3.0.0".into(), schema: 1, ..Default::default() }
    }
    fn made(d: &Path, version: &str) -> PathBuf {
        let to = d.join(format!("{version}.batriq"));
        pack(&app(&d.join(version), version.as_bytes(), version), release(version), &SECRET, &to).unwrap();
        to
    }
    /// The package again, with one of its files or papers different.
    fn forged(from: &Path, to: &Path, name: &str, b: Option<&[u8]>) {
        let mut z = zip::ZipArchive::new(File::open(from).unwrap()).unwrap();
        let mut w = zip::ZipWriter::new(File::create(to).unwrap());
        let how = zip::write::SimpleFileOptions::default();
        let mut hit = false;
        for i in 0..z.len() {
            let mut e = z.by_index(i).unwrap();
            let n = e.name().unwrap().to_string();
            let mut was = vec![];
            e.read_to_end(&mut was).unwrap();
            if n == name {
                hit = true;
            }
            let Some(b) = (if n == name { b } else { Some(was.as_slice()) }) else { continue };
            w.start_file(n, how).unwrap();
            w.write_all(b).unwrap();
        }
        if let Some(b) = b.filter(|_| !hit) {
            w.start_file(name, how).unwrap();
            w.write_all(b).unwrap();
        }
        w.finish().unwrap();
    }
    #[test]
    fn only_a_signed_and_whole_package_is_taken() {
        let d = dir("sign");
        let key = open_half(&SECRET);
        let good = made(&d, "3.0.1");
        let r = read(&good, &key).unwrap();
        assert_eq!((r.version.as_str(), r.files.len()), ("3.0.1", 2));
        unpack(&good, &r, &d.join("out")).unwrap();
        assert_eq!(fs::read(d.join("out").join(EXE)).unwrap(), b"3.0.1");
        assert_eq!(read(&good, ""), Err(Fault::NoKey));
        assert_eq!(read(&good, &open_half(&[8; 32])), Err(Fault::Signature));
        let bad = d.join("bad.batriq");
        let text = serde_json::to_vec(&Release { version: "9.0.0".into(), ..r.clone() }).unwrap();
        for (name, b, want) in [
            (PAPER, Some(text.as_slice()), Fault::Signature),
            (SIGN, Some(b"00".as_slice()), Fault::Signature),
            (SIGN, None, Fault::Signature),
            (PAPER, None, Fault::NotOne),
        ] {
            forged(&good, &bad, name, b);
            assert_eq!(read(&bad, &key), Err(want));
        }
        let exe = format!("app/{EXE}");
        for (name, b, want) in [
            (exe.as_str(), Some(b"3.0.2".as_slice()), Fault::Changed(EXE.into())),
            (&exe, Some(b"longer than it was".as_slice()), Fault::Changed(EXE.into())),
            (&exe, None, Fault::Missing(EXE.into())),
            ("app/more.dll", Some(b"x".as_slice()), Fault::Extra("app/more.dll".into())),
            ("app/../../up.txt", Some(b"x".as_slice()), Fault::Extra("app/../../up.txt".into())),
        ] {
            forged(&good, &bad, name, b);
            let r = read(&bad, &key).unwrap();
            assert_eq!(unpack(&bad, &r, &d.join("bad")), Err(want));
            assert!(!d.join("bad").exists(), "nothing of it stays");
        }
        // cut off in the middle, and something else altogether
        let b = fs::read(&good).unwrap();
        fs::write(&bad, &b[..b.len() / 2]).unwrap();
        assert_eq!(read(&bad, &key), Err(Fault::NotOne));
        fs::write(&bad, "hello").unwrap();
        assert_eq!(read(&bad, &key), Err(Fault::NotOne));
        assert!(!safe("a/../b") && !safe("C:/x") && !safe("/x") && !safe("a\\b") && safe("docs/A b.md"));
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn it_goes_only_forward_and_only_as_far_as_the_records_allow() {
        let r = release("3.1.0");
        let ok = |now, c, s| fits(&r, now, c, s);
        assert_eq!(ok("3.0.0", Channel::Stable, 1), Ok(()));
        assert_eq!(ok("3.1.0", Channel::Stable, 1), Err(Fault::Same));
        assert_eq!(ok("3.10.0", Channel::Stable, 1), Err(Fault::Old("3.1.0".into())));
        assert_eq!(ok("2.9.0", Channel::Stable, 1), Err(Fault::Step("3.0.0".into())));
        assert_eq!(ok("3.0.0", Channel::Stable, 2), Err(Fault::Records));
        let b = Release { channel: Channel::Beta, ..release("3.2.0-beta.1") };
        assert_eq!(fits(&b, "3.1.0", Channel::Stable, 1), Err(Fault::Beta));
        assert_eq!(fits(&b, "3.1.0", Channel::Beta, 1), Ok(()));
        assert!(order("3.2.0-beta.1") < order("3.2.0") && order("3.2.0-beta.1") > order("3.1.9"));
    }
    #[test]
    fn a_new_one_that_does_not_open_gives_way_to_the_old_one() {
        let d = dir("change");
        let (at, data) = (app(&d.join("here"), b"not a program", "old"), d.join("data"));
        fs::create_dir_all(&data).unwrap();
        fs::write(d.join("here/mine.txt"), "his").unwrap();
        fs::write(data.join("batriq.db"), "records").unwrap();
        fs::write(data.join("copy.db"), "records").unwrap();
        let pack = made(&d, "3.0.1");
        let r = read(&pack, &open_half(&SECRET)).unwrap();
        let old = Old { version: "3.0.0".into(), schema: 1, at: 1, records: "copy.db".into(), files: vec![] };
        keep(&data, &at, old, &r.files, 2).unwrap();
        let new = beside(&at).unwrap();
        unpack(&pack, &r, &new).unwrap();
        let went_ = Went { from: "3.0.0".into(), to: "3.0.1".into(), ..Default::default() };
        let p = Plan {
            app: at.clone(),
            new,
            data: data.clone(),
            went: went_,
            db: data.join("batriq.db"),
            now: data.join("copy.db"),
            records: None,
        };
        // these bytes are no program, so it cannot open
        assert!(!change_in(&p, Duration::from_secs(5), &[]));
        assert_eq!(went(&data).unwrap().how, "failed");
        assert_eq!(
            (fs::read(at.join(EXE)).unwrap(), fs::read_to_string(at.join("docs/A.md")).unwrap()),
            (b"not a program".to_vec(), "old".into())
        );
        assert_eq!(fs::read_to_string(at.join("mine.txt")).unwrap(), "his");
        sweep(&at);
        assert_eq!(fs::read_dir(&at).unwrap().count(), 3, "nothing is left beside it");
        // the kept one comes back only when it is whole
        assert_eq!(bring_back(&data, "3.0.0", &d.join("back")).unwrap().records, "copy.db");
        fs::write(data.join("versions/3.0.0/app/docs/A.md"), "changed").unwrap();
        assert_eq!(bring_back(&data, "3.0.0", &d.join("back")), Err(Fault::Changed("docs/A.md".into())));
        assert_eq!(bring_back(&data, "1.0.0", &d.join("back")), Err(Fault::Missing("1.0.0".into())));
        fs::remove_dir_all(d).unwrap();
    }
}
