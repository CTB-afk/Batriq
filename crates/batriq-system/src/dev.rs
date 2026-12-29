//! The commands this app may run in a project, only where the owner allowed it, only while the page is being tried:
//! `npm run dev` of a Vite project, and the project's own Node server (`npm start`).
//! For Vite the permission is for the files that decide what runs outside the browser (package.json and the build configuration) exactly as they were.
//! When one of them changes, whoever changed it, nothing runs until the owner allows it again. The rest of the project runs in the hidden browser only.
//! A Node server is all the project's own code, so it gets walls instead: it runs on a copy, Node itself keeps it from reading or writing
//! anything outside that copy and from starting other programs, and what decides how it starts (package.json) is under the permission.
use crate::run::{Scratch, Way, command, exec, start};
use crate::suites::copy;
use crate::win::Job;
use batriq_core::keep;
use batriq_core::project::{list_files, read_text};
use batriq_core::re;
use batriq_core::text::{Find, tail, trim};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};
use tokio_util::sync::CancellationToken;

/// The owner's own Node.js, for his own project. The app itself does not need it.
pub(crate) fn node() -> Option<(PathBuf, PathBuf)> {
    let near = |dir: PathBuf| {
        let (exe, npm) = (dir.join("node.exe"), dir.join("node_modules/npm/bin/npm-cli.js"));
        (exe.exists() && npm.exists()).then_some((exe, npm))
    };
    let path = std::env::var_os("PATH").unwrap_or_default();
    let usual = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join("nodejs"));
    std::env::split_paths(&path).chain(usual).find_map(near)
}
/// Is it on this computer?
pub fn there() -> bool {
    node().is_some()
}
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Dev {
    pub command: &'static str,
    pub script: String,
    pub mark: String,
}
/// What would run here, and a mark of the files that decide it. None when it is neither a plain Vite project nor a plain Node server.
pub fn dev_of(root: &Path) -> Option<Dev> {
    vite_of(root).or_else(|| server_of(root))
}
const START: &str = "npm start";
/// What `npm start` runs when it is nothing but `node file.mjs`: the words for Node, the file last. A check of its version before it is left out.
fn starts(j: &Value) -> Option<Vec<String>> {
    let s = j["scripts"]["start"].as_str()?;
    let last = trim(s.rsplit("&&").next()?);
    let before = trim(&s[..s.rfind("&&").unwrap_or(0)]);
    let plain =
        re!(r"^node( --(experimental-[\w-]+|no-warnings|enable-source-maps))* (\./)?[\w-][\w./-]*\.[mc]?js$").is(last);
    if !plain || last.contains("..") || !(before.is_empty() || re!(r#"^node -e "[^"]*"$"#).is(before)) {
        return None;
    }
    Some(last.split(' ').skip(1).map(String::from).collect())
}
/// The version of the owner's Node.js, asked once.
pub(crate) fn version(node: &Path) -> (u32, u32) {
    static KNOWN: Mutex<Option<(PathBuf, (u32, u32))>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, v)) = known.as_ref().filter(|k| k.0 == node) {
        return *v;
    }
    use std::os::windows::process::CommandExt;
    let said = std::process::Command::new(node).arg("--version").creation_flags(0x0800_0000).output();
    let said = said.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let mut n = trim(&said).trim_start_matches('v').split('.').map(|x| x.parse().unwrap_or(0));
    let v = (n.next().unwrap_or(0), n.next().unwrap_or(0));
    *known = Some((node.to_path_buf(), v));
    v
}
/// A project with a server of its own that listens where it is told to.
fn server_of(root: &Path) -> Option<Dev> {
    let text = std::fs::read_to_string(root.join("package.json")).ok()?;
    let j: Value = serde_json::from_str(&text).ok()?;
    let words = starts(&j)?;
    if !root.join(words.last()?).is_file() {
        return None;
    }
    let needs = j["dependencies"].as_object().is_some_and(|d| !d.is_empty());
    if needs && !root.join("node_modules").is_dir() {
        return None;
    }
    let code =
        |f: &String| re!(r"\.[mc]?js$", "i").is(f) && !re!(r"(^|/)(public|dist|assets|static|tests?)/", "i").is(f);
    let listens = |f: &String| {
        let t = read_text(root, f, 1 << 20).unwrap_or_default();
        (re!(r"\.listen\s*\(").is(&t), re!(r"\bPORT\b").is(&t))
    };
    let l: Vec<(bool, bool)> = list_files(root, 600).iter().filter(|f| code(f)).take(80).map(listens).collect();
    if !l.iter().any(|x| x.0) || !l.iter().any(|x| x.1) || !walls(&node()?.0) {
        return None;
    }
    Some(Dev { command: START, script: words.join(" "), mark: keep::hex(format!("{START}\0{text}").as_bytes()) })
}
/// Can this Node.js keep a program inside a folder?
fn walls(node: &Path) -> bool {
    matches!(version(node), (22, 13..) | (23, 5..) | (24.., _))
}
fn vite_of(root: &Path) -> Option<Dev> {
    let j: Value = serde_json::from_str(&std::fs::read_to_string(root.join("package.json")).ok()?).ok()?;
    let scripts = &j["scripts"];
    let script = scripts["dev"].as_str().unwrap_or("");
    let there = |p: &str| root.join(p).exists();
    let other = |k: &str| scripts[k].as_str().is_some_and(|s| !s.is_empty());
    if !re!(r"^vite( --?[\w-]+(=[\w./-]+)?)*$").is(script)
        || other("predev")
        || other("postdev")
        || !there("index.html")
        || !there("node_modules/vite")
    {
        return None;
    }
    node()?;
    let decides = |n: &String| {
        re!(r"^(package\.json|\.npmrc|\.babelrc.*|\.postcssrc.*|\.browserslistrc|(vite|postcss|tailwind|babel)\.config\.\w+)$", "i").is(n)
    };
    let mut names: Vec<String> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|f| f.file_name().to_string_lossy().into_owned())
        .filter(decides)
        .collect();
    names.sort();
    let mut all = String::new();
    for f in names {
        let text = std::fs::read_to_string(root.join(&f)).ok()?;
        // it runs other files of the project, which this mark would not see
        if re!(r"\.config\.\w+$", "i").is(&f) && re!(r#"(from|import|require)\s*\(?\s*["'`](\.|\/|file:)"#).is(&text) {
            return None;
        }
        all += &format!("{f}\0{text}\0");
    }
    Some(Dev { command: "npm run dev", script: script.into(), mark: keep::hex(all.as_bytes()) })
}

#[derive(Debug, Clone, PartialEq)]
pub enum NoDev {
    Stopped,
    /// It is no longer what the owner allowed.
    Changed,
    /// It did not come up: the last it said.
    Fell(String),
}
/// The project as its own server shows it, on this computer only.
pub struct Site {
    pub port: u16,
    pub origin: String,
    child: Child,
    job: Job,
    /// The copy it runs in, and the way to the packages it was given there.
    copy: Option<Bed>,
}
struct Bed {
    at: Scratch,
    link: PathBuf,
}
impl Drop for Bed {
    fn drop(&mut self) {
        // the link goes first, so that what it leads to is never touched
        let _ = std::fs::remove_dir(&self.link);
    }
}
impl Bed {
    async fn made(root: &Path) -> Result<Bed, String> {
        let at = Scratch::new("site").map_err(|e| e.to_string())?;
        let (from, to) = (root.to_path_buf(), at.path().to_path_buf());
        match tokio::task::spawn_blocking(move || copy(&from, &to, &mut 0, &mut 0)).await.map_err(|e| e.to_string())? {
            Err(e) if e.to_string() == "too big" => {
                return Err("المشروع أكبر من أن يُنسخ للتجربة (الحد 400 م.ب و20 ألف ملف).".into());
            }
            r => r.map_err(|e| e.to_string())?,
        }
        let bed = Bed { link: at.path().join("node_modules"), at };
        let packages = root.join("node_modules");
        if packages.is_dir() {
            let a = ["/d", "/c", "mklink", "/J", &bed.link.to_string_lossy(), &packages.to_string_lossy()]
                .map(String::from);
            exec(&["cmd.exe".into()], &a, Way::default()).await;
        }
        Ok(bed)
    }
}
impl Site {
    pub async fn stop(mut self) {
        self.job.kill();
        let _ = tokio::time::timeout(Duration::from_secs(4), self.child.wait()).await;
        let copy = self.copy.take();
        let _ = tokio::task::spawn_blocking(move || drop(copy)).await;
    }
}
async fn hear(r: Option<impl AsyncRead + Unpin>, said: Arc<Mutex<String>>) {
    let Some(mut r) = r else { return };
    let mut part = [0; 4096];
    while let Ok(n @ 1..) = r.read(&mut part).await {
        let mut s = said.lock().unwrap_or_else(PoisonError::into_inner);
        *s += &String::from_utf8_lossy(&part[..n]);
        *s = tail(&s, 3000).to_string();
    }
}
/// Does it answer with a page?
async fn answers(port: u16) -> bool {
    let ask = async {
        let mut c = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.ok()?;
        let q = format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: text/html\r\nConnection: close\r\n\r\n");
        c.write_all(q.as_bytes()).await.ok()?;
        let mut first = [0; 12];
        c.read_exact(&mut first).await.ok()?;
        first.starts_with(b"HTTP/1.").then_some(first[9] == b'2')
    };
    tokio::time::timeout(Duration::from_secs(3), ask).await.ok().flatten() == Some(true)
}
/// `mark`: what the owner allowed.
pub async fn start_dev(root: &Path, mark: &str, stop: &CancellationToken, limit: Duration) -> Result<Site, NoDev> {
    let dev = dev_of(root).filter(|d| d.mark == mark).ok_or(NoDev::Changed)?;
    let (node, npm) = node().ok_or(NoDev::Changed)?;
    let fell = |e: std::io::Error| NoDev::Fell(e.to_string());
    let port = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.and_then(|l| l.local_addr()).map_err(fell)?.port();
    if dev.command == START {
        let bed = Bed::made(root).await.map_err(NoDev::Fell)?;
        let inside = |p: &Path| format!("{}\\*", p.to_string_lossy());
        let mut args: Vec<String> = vec!["--permission".into()];
        args.push(format!("--allow-fs-read={}", inside(bed.at.path())));
        args.push(format!("--allow-fs-write={}", inside(bed.at.path())));
        if bed.link.exists() {
            args.push(format!("--allow-fs-read={}", inside(&root.join("node_modules"))));
        }
        if version(&node).0 >= 25 {
            args.push("--allow-net".into()); // it is a server: older ones may always listen
        }
        args.extend(dev.script.split(' ').map(String::from));
        let mut c = command(&[node.to_string_lossy().into_owned()], &args);
        c.current_dir(bed.at.path()).env("PORT", port.to_string()).env("HOST", "127.0.0.1");
        return up(c, port, Some(bed), stop, limit).await;
    }
    let args = [
        &npm.to_string_lossy(),
        "run",
        "dev",
        "--",
        "--host",
        "127.0.0.1",
        "--port",
        &port.to_string(),
        "--strictPort",
    ]
    .map(String::from);
    let mut c = command(&[node.to_string_lossy().into_owned()], &args);
    c.current_dir(root).env("npm_config_update_notifier", "false");
    up(c, port, None, stop, limit).await
}
/// Starts it and waits until it answers.
async fn up(
    mut c: Command,
    port: u16,
    copy: Option<Bed>,
    stop: &CancellationToken,
    limit: Duration,
) -> Result<Site, NoDev> {
    let fell = |e: std::io::Error| NoDev::Fell(e.to_string());
    c.env("BROWSER", "none").env("NO_COLOR", "1");
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let (mut child, job) = start(&mut c).map_err(fell)?;
    let said = Arc::new(Mutex::new(String::new()));
    tokio::spawn(hear(child.stdout.take(), said.clone()));
    tokio::spawn(hear(child.stderr.take(), said.clone()));
    let mut site = Site { port, origin: format!("http://127.0.0.1:{port}"), child, job, copy };
    let began = Instant::now();
    loop {
        if stop.is_cancelled() {
            site.stop().await;
            return Err(NoDev::Stopped);
        }
        if site.child.try_wait().ok().flatten().is_some() || began.elapsed() > limit {
            let here = site.copy.as_ref().map(|b| b.at.path().to_string_lossy().into_owned());
            site.stop().await;
            let s = said.lock().unwrap_or_else(PoisonError::into_inner).clone();
            let s = here.map_or_else(|| s.clone(), |h| s.replace(&h, "").replace(&h.replace('\\', "/"), ""));
            let l: Vec<&str> = trim(&s).split('\n').collect();
            return Err(NoDev::Fell(l[l.len().saturating_sub(6)..].join("\n")));
        }
        if answers(port).await {
            return Ok(site);
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}
