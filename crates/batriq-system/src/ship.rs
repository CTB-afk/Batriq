//! A project on its way to whoever gets it: its tests, its final build, what must not go with it, one package, and that package opened in an empty folder.
//! All of it happens on copies that are thrown away. The project is only read, and nothing leaves the computer.
use crate::dev::node;
use crate::run::{Cut, LOCAL_ONLY, Scratch, Way, exec, exec_with};
use crate::suites::{LEFT, copy, run_suites, suites_of, tool};
use crate::trial::{NotTried, Try, try_pages};
use batriq_core::ship::{self, Check, Facts, Leak, Parcel, Ship, Step, VERSIONED, Wants};
use batriq_core::text::{Find, head, tail, trim};
use batriq_core::{keep, re, secrets};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use tokio_util::sync::CancellationToken;

const BUILD: Duration = Duration::from_secs(900);
const TEXT: u64 = 4 << 20;
const MOST: u64 = 2 << 30;
/// Where the usual builders put what they made.
const MADE: [&str; 6] = ["dist", "build", "out", "public/build", "www", "lib"];

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Job {
    pub command: String,
    pub cmd: Vec<String>,
    pub missing: Option<String>,
}
/// What the project is, read from its files. Nothing of it runs for this.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    /// `site`, `node`, `rust`, `dotnet`, `go`, `python` or `files`.
    pub kind: &'static str,
    /// Its own name for itself, when it has one.
    pub name: String,
    pub was: String,
    /// The file its version is written in.
    pub versioned: String,
    pub tests: Vec<String>,
    pub build: Option<Job>,
    pub installer: Option<Job>,
    /// Papers that are there: `readme`, `changes`, `licence`, `docs`.
    pub papers: Vec<&'static str>,
    pub mark: String,
    /// There is nothing to hand over.
    pub empty: bool,
}
fn text(root: &Path, f: &str) -> String {
    let small = std::fs::metadata(root.join(f)).is_ok_and(|m| m.len() < TEXT);
    small
        .then(|| std::fs::read(root.join(f)).ok())
        .flatten()
        .map_or(String::new(), |b| String::from_utf8_lossy(&b).into_owned())
}
fn top(root: &Path) -> Vec<String> {
    let l = std::fs::read_dir(root).into_iter().flatten().flatten();
    let mut l: Vec<String> = l.map(|f| f.file_name().to_string_lossy().into_owned()).collect();
    l.sort();
    l
}
fn paper(name: &str) -> Option<&'static str> {
    [
        (re!(r"^readme(\.\w+)?$", "i"), "readme"),
        (re!(r"^(changelog|changes|history)(\.\w+)?$", "i"), "changes"),
        (re!(r"^(licen[sc]e|copying)([.-]\w+)*$", "i"), "licence"),
        (re!(r"^(docs|doc)$", "i"), "docs"),
    ]
    .into_iter()
    .find(|(r, _)| r.is(name))
    .map(|x| x.1)
}
fn inno() -> Option<String> {
    let l = ["ProgramFiles(x86)", "ProgramFiles"].iter().filter_map(std::env::var_os);
    l.map(|d| PathBuf::from(d).join("Inno Setup 6/ISCC.exe")).find(|p| p.exists()).map(|p| p.to_string_lossy().into())
}
pub fn plan_of(root: &Path) -> Plan {
    let l = top(root);
    let has = |n: &str| l.iter().any(|x| x == n);
    let ends = |e: &str| l.iter().find(|x| x.to_lowercase().ends_with(e)).cloned();
    let j: Value = serde_json::from_str(&text(root, "package.json")).unwrap_or_default();
    let script = |k: &str| j["scripts"][k].as_str().is_some_and(|s| !trim(s).is_empty());
    let deps = |k: &str| ["dependencies", "devDependencies"].iter().any(|d| !j[*d][k].is_null());
    let wants = ["dependencies", "devDependencies"].iter().any(|d| j[*d].as_object().is_some_and(|o| !o.is_empty()));
    let npm = |k: &str| {
        let missing = if node().is_none() {
            Some("Node.js غير موجود على هذا الجهاز.".to_string())
        } else {
            (wants && !has("node_modules")).then(|| "يحتاج npm install أولاً، وبطريق لا ينزّل حزماً.".to_string())
        };
        let cmd = node().map_or(vec![], |(n, npm)| {
            vec![n.to_string_lossy().into(), npm.to_string_lossy().into(), "run".into(), k.into()]
        });
        Job { command: format!("npm run {k}"), cmd, missing }
    };
    let by = |name: &str, what: &str, command: String, args: &[&str]| {
        let at = tool(name);
        let missing = at.is_none().then(|| format!("{what} غير موجود على هذا الجهاز."));
        Job { command, cmd: at.into_iter().chain(args.iter().map(|a| (*a).to_string())).collect(), missing }
    };
    let suites = suites_of(root);
    let net = ends(".sln").or_else(|| ends(".csproj")).or_else(|| ends(".fsproj"));
    let (kind, build) = if has("package.json") && script("build") {
        (
            if has("index.html") || deps("vite") || deps("react") || deps("vue") { "site" } else { "node" },
            Some(npm("build")),
        )
    } else if has("Cargo.toml") {
        ("rust", Some(by("cargo", "Rust", "cargo build --release".into(), &["build", "--release", "--offline"])))
    } else if let Some(p) = net {
        let args = ["publish", &p, "-c", "Release", "-o", "publish", "--nologo"];
        ("dotnet", Some(by("dotnet", ".NET", format!("dotnet publish {p} -c Release"), &args)))
    } else if has("go.mod") {
        ("go", Some(by("go", "Go", "go build".into(), &["build", "-o", "publish/", "."])))
    } else if has("index.html") {
        ("site", None)
    } else if has("package.json") {
        ("node", None)
    } else if ends(".py").is_some() || has("pyproject.toml") {
        ("python", None)
    } else {
        ("files", None)
    };
    // only what the project itself is set up for: an installer is not made up for it
    let packs = deps("electron-builder") || deps("@electron-forge/cli") || deps("@tauri-apps/cli");
    let installer =
        ["dist", "make", "package", "tauri"].iter().find(|k| packs && script(k)).map(|k| npm(k)).or_else(|| {
            let f = ends(".iss")?;
            let at = inno();
            let missing = at.is_none().then(|| "Inno Setup غير موجود على هذا الجهاز.".to_string());
            Some(Job {
                command: format!("ISCC {f}"),
                cmd: at.into_iter().chain(["/Qp".into(), "/Osetup".into(), f]).collect(),
                missing,
            })
        });
    let versioned = VERSIONED.iter().find(|f| ship::version_in(f, &text(root, f)).is_some());
    let was = versioned.and_then(|f| ship::version_in(f, &text(root, f))).unwrap_or_default();
    let name = j["name"].as_str().map(String::from).or_else(|| {
        let t = text(root, "Cargo.toml") + &text(root, "pyproject.toml");
        let m = re!(r#"^\s*name\s*=\s*"([^"]+)""#, "m").find_iter(&t).next()?;
        m.group(1).map(|r| t[r].to_string())
    });
    let mut papers: Vec<&'static str> = l.iter().filter_map(|n| paper(n)).collect();
    papers.dedup();
    let jobs = [&build, &installer].into_iter().flatten().map(|j| j.command.clone()).collect::<Vec<_>>().join("\0");
    let decides: String =
        ["package.json", ".npmrc", "Cargo.toml", "build.rs", "go.mod"].iter().map(|f| text(root, f)).collect();
    let configs: String =
        l.iter().filter(|f| re!(r"\.(config\.\w+|csproj|fsproj|sln|iss)$", "i").is(f)).map(|f| text(root, f)).collect();
    Plan {
        kind,
        name: name.unwrap_or_default(),
        was,
        versioned: versioned.map_or(String::new(), |f| (*f).to_string()),
        tests: suites.list.into_iter().map(|s| s.command).collect(),
        mark: keep::hex(format!("{jobs}\0{decides}\0{configs}\0{}", suites.mark).as_bytes()),
        empty: !l.iter().any(|n| !LEFT.contains(&n.as_str()) && !private(n)),
        build,
        installer,
        papers,
    }
}
/// Belongs to him or to this computer, and never to whoever gets the project.
fn private(name: &str) -> bool {
    let example = re!(r"^\.env\.(example|sample|template)$", "i").is(name);
    !example
        && re!(
            r"^\.env(\..*)?$|\.(pem|key|pfx|p12|keystore|jks|db|sqlite3?|mdb|log|tmp|bak|swp|pyc)$|\.(db|sqlite3?)-(wal|shm|journal)$|^id_(rsa|dsa|ecdsa|ed25519)|^(credentials|secrets?)\.json$|^(thumbs\.db|\.ds_store|desktop\.ini|\.npmrc|\.netrc)$",
            "i"
        )
        .is(name)
}
fn kept_from(l: &[String], rel: &str) -> bool {
    l.iter().any(|b| {
        let b = b.trim_end_matches('/');
        !b.is_empty()
            && (rel.eq_ignore_ascii_case(b) || rel.to_lowercase().starts_with(&format!("{}/", b.to_lowercase())))
    })
}
/// What goes with it, and what of his stays here.
fn sort_out(root: &Path, blind: &[String], out: &[String]) -> (Vec<String>, Vec<String>) {
    let (mut go, mut stay, mut todo) = (vec![], vec![], vec![String::new()]);
    while let Some(at) = todo.pop() {
        for f in std::fs::read_dir(root.join(&at)).into_iter().flatten().flatten() {
            let Ok(kind) = f.file_type() else { continue };
            let name = f.file_name().to_string_lossy().into_owned();
            let rel = if at.is_empty() { name.clone() } else { format!("{at}/{name}") };
            if kind.is_symlink() || LEFT.contains(&name.as_str()) {
                continue;
            }
            let his = private(&name) || kept_from(blind, &rel) || kept_from(out, &rel);
            let tools = [".vscode", ".idea", ".vs", ".claude", ".codex", ".gemini"].contains(&name.as_str());
            if his || (kind.is_dir() && tools) {
                stay.push(rel);
            } else if kind.is_dir() {
                todo.push(rel);
            } else if kind.is_file() {
                go.push(rel);
            }
        }
    }
    go.sort();
    stay.sort();
    (go, stay)
}

// ---- licences ----
fn node_licences(root: &Path) -> BTreeMap<String, String> {
    let read = |d: &Path| serde_json::from_str::<Value>(&text(d, "package.json")).unwrap_or_default();
    let names =
        |j: &Value| j["dependencies"].as_object().into_iter().flatten().map(|x| x.0.clone()).collect::<Vec<_>>();
    let (mut out, mut todo, all) = (BTreeMap::new(), names(&read(root)), root.join("node_modules"));
    let lock: Value = serde_json::from_str(&text(root, "package-lock.json")).unwrap_or_default();
    while let Some(n) = todo.pop() {
        if out.contains_key(&n) || out.len() > 3000 {
            continue;
        }
        let j = read(&all.join(&n));
        let of = |j: &Value| {
            j["license"]
                .as_str()
                .or_else(|| j["license"]["type"].as_str())
                .or_else(|| j["licenses"][0]["type"].as_str())
                .map(String::from)
        };
        let it = of(&j).or_else(|| of(&lock["packages"][format!("node_modules/{n}")]));
        todo.extend(names(&j));
        out.insert(n, it.unwrap_or_default());
    }
    out
}
fn rust_licences(root: &Path) -> BTreeMap<String, String> {
    let lock = text(root, "Cargo.lock");
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".cargo")));
    let kept: Vec<PathBuf> = home
        .and_then(|h| std::fs::read_dir(h.join("registry/src")).ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path())
        .collect();
    let mut out = BTreeMap::new();
    for part in lock.split("[[package]]").skip(1) {
        let of = |k: &str| {
            part.lines().find_map(|l| l.strip_prefix(&format!("{k} = \""))?.strip_suffix('"').map(String::from))
        };
        // one without a source is the project's own
        let (Some(n), Some(v), Some(_)) = (of("name"), of("version"), of("source")) else { continue };
        let t = kept
            .iter()
            .map(|d| text(&d.join(format!("{n}-{v}")), "Cargo.toml"))
            .find(|t| !t.is_empty())
            .unwrap_or_default();
        let m = re!(r#"^license\s*=\s*"([^"]+)""#, "m")
            .find_iter(&t)
            .next()
            .and_then(|m| m.group(1))
            .map(|r| t[r].to_string());
        out.insert(n, m.unwrap_or_default());
    }
    out
}
fn python_licences(root: &Path) -> BTreeMap<String, String> {
    let t = text(root, "requirements.txt");
    let l = t.lines().map(trim).filter(|l| !l.is_empty() && !l.starts_with(['#', '-']));
    l.map(|l| (l.split(['=', '<', '>', '~', '!', ';', '[', ' ']).next().unwrap_or(l).to_string(), String::new()))
        .collect()
}
fn licences(root: &Path, kind: &str, own: bool) -> (Check, BTreeMap<String, String>) {
    let mut all = node_licences(root);
    if kind == "rust" {
        all.extend(rust_licences(root));
    } else if kind == "python" {
        all.extend(python_licences(root));
    }
    let strict =
        |l: &str| re!(r"\b(A?GPL|SSPL|BUSL|CC-BY-NC)", "i").is(l) && !re!(r"\bOR\b").is(l) && !l.contains("LGPL");
    let odd = |l: &str| re!(r"^(UNLICENSED|SEE LICENSE.*)$", "i").is(l);
    let unknown: Vec<String> = all.iter().filter(|x| x.1.is_empty() || odd(x.1)).map(|x| x.0.clone()).collect();
    let binds: Vec<String> = all.iter().filter(|x| strict(x.1)).map(|x| format!("{}: {}", x.0, x.1)).collect();
    let mut note = match all.len() {
        0 => "ما يستخدم حزماً من غيره.".to_string(),
        n => format!("حزم من غيره: {n}."),
    };
    if !unknown.is_empty() {
        note += &format!(" رخصتها غير معروفة: {}.", unknown.len());
    }
    if !binds.is_empty() {
        note += &format!(" رخصتها تُلزمك بشروط: {}.", binds.len());
    }
    if !own {
        note += " المشروع نفسه بدون ملف رخصة.";
    }
    let step = if unknown.is_empty() && binds.is_empty() { Step::Good } else { Step::Note };
    (Check::new("licences", step, note, binds.into_iter().chain(unknown).collect()), all)
}
/// What looks like a key in these files.
pub fn keys_in(root: &Path, files: &[String]) -> Vec<Leak> {
    leaks(root, files, &[])
}
/// Whether a file may go to somebody else at all.
pub fn may_go(rel: &str, blind: &[String]) -> bool {
    !kept_from(blind, rel) && !rel.split('/').any(|n| private(n) || LEFT.contains(&n))
}
fn leaks(root: &Path, files: &[String], fine: &[String]) -> Vec<Leak> {
    let mut out = vec![];
    for f in files {
        let t = text(root, f);
        if t.is_empty() || t.contains('\0') {
            continue;
        }
        for r in secrets::find(&t) {
            let v = &t[r.clone()];
            let mark = keep::hex(format!("batriq:{v}").as_bytes());
            if fine.contains(&mark) {
                continue;
            }
            // of a key its kind is shown, of a password nothing
            let start =
                if re!(r"^(sk|pk|rk|gh|xox|AKIA|ASIA|AIza|glpat|npm_|eyJ|-----)").is(v) { head(v, 4) } else { "" };
            out.push(Leak {
                file: f.clone(),
                line: t[..r.start].matches('\n').count() + 1,
                start: start.into(),
                mark,
                ..Default::default()
            });
        }
    }
    out.truncate(100);
    out
}

// ---- the package ----
fn pack(
    root: &Path,
    files: &[(String, PathBuf)],
    inside: &str,
    to: &Path,
) -> Result<(Parcel, BTreeMap<String, String>), String> {
    let e = |e: &dyn std::fmt::Display| format!("ما انكتبت الحزمة: {e}");
    let half = to.with_extension("part");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&half).map_err(|x| e(&x))?);
    let how =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    let (mut sums, mut whole) = (BTreeMap::new(), 0);
    for (rel, at) in files {
        let b = std::fs::read(if at.is_absolute() { at.clone() } else { root.join(at) }).map_err(|x| e(&x))?;
        whole += b.len() as u64;
        if whole > MOST {
            return Err("المشروع أكبر من أن ينضغط هنا (الحد 2 غيغابايت).".into());
        }
        z.start_file(format!("{inside}/{rel}"), how).map_err(|x| e(&x))?;
        z.write_all(&b).map_err(|x| e(&x))?;
        sums.insert(rel.clone(), keep::hex(&b));
    }
    z.finish().map_err(|x| e(&x))?;
    std::fs::rename(&half, to).map_err(|x| e(&x))?;
    let b = std::fs::read(to).map_err(|x| e(&x))?;
    let file = to.file_name().unwrap_or_default().to_string_lossy().into_owned();
    Ok((Parcel { file, bytes: b.len() as u64, files: files.len(), sum: keep::hex(&b), ..Default::default() }, sums))
}
/// Takes a package out into an empty folder. Every file has to be the one that went in.
pub fn unpack(file: &Path, to: &Path) -> Result<BTreeMap<String, String>, String> {
    let e = |e: &dyn std::fmt::Display| format!("ما انفكت الحزمة: {e}");
    let mut z = zip::ZipArchive::new(std::fs::File::open(file).map_err(|x| e(&x))?).map_err(|x| e(&x))?;
    let mut out = BTreeMap::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|x| e(&x))?;
        // a name that leads out of the folder is not followed
        let rel = f.enclosed_name().ok_or_else(|| e(&"اسم ملف غير صحيح"))?;
        if f.is_dir() {
            continue;
        }
        let at = to.join(&rel);
        std::fs::create_dir_all(at.parent().unwrap_or(to)).map_err(|x| e(&x))?;
        let mut b = vec![];
        f.read_to_end(&mut b).map_err(|x| e(&x))?;
        std::fs::write(&at, &b).map_err(|x| e(&x))?;
        out.insert(rel.to_string_lossy().replace('\\', "/"), keep::hex(&b));
    }
    Ok(out)
}
/// A program that writes in a console, and opens no window.
fn console(exe: &Path) -> bool {
    let b = std::fs::read(exe).unwrap_or_default();
    let at = |i: usize| b.get(i..i + 4).map_or(0, |x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    let pe = at(0x3c);
    b.get(pe..pe + 4) == Some(b"PE\0\0") && b.get(pe + 24 + 68).copied() == Some(3)
}

/// Everything it needs to know beforehand.
#[derive(Debug, Clone, Default)]
pub struct Order {
    pub root: PathBuf,
    /// An empty folder of the app, where the package goes.
    pub to: PathBuf,
    pub name: String,
    pub wants: Wants,
    pub asked: String,
    /// What was done since the last time, one line each.
    pub done: Vec<String>,
    pub day: String,
    /// What he keeps from the members does not go out either.
    pub blind: Vec<String>,
    pub stop: CancellationToken,
}
/// Two are the same when the same is asked of them. Who may stop it does not count.
impl PartialEq for Order {
    fn eq(&self, o: &Order) -> bool {
        (&self.root, &self.to, &self.name, &self.wants, &self.done) == (&o.root, &o.to, &o.name, &o.wants, &o.done)
    }
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wrote {
    pub file: String,
    pub was: Option<String>,
    pub now: String,
}
#[derive(Debug, Clone, Default)]
pub struct Shipped {
    pub ship: Ship,
    /// Files for the project itself, as they were when it began and as they should be.
    pub wrote: Vec<Wrote>,
}
fn clean(s: &str, at: &Path) -> String {
    let here = at.to_string_lossy();
    let s = s.replace(&*here, "").replace(&*here.replace('\\', "/"), "");
    secrets::hide(&batriq_core::lab::plain(&s)).0
}
/// The last lines a build said, without the empty ones.
fn last_words(out: &str) -> Vec<String> {
    // where inside the tools it happened tells him nothing
    let l: Vec<&str> = out.lines().map(trim).filter(|l| !l.is_empty() && *l != "^" && !l.starts_with("at ")).collect();
    let bad = l.iter().position(|l| re!(r"\b(error|failed|cannot|unexpected)\b|خطأ", "i").is(l));
    let from = bad.unwrap_or(l.len().saturating_sub(8));
    l[from..].iter().take(12).map(|l| head(l, 220).to_string()).collect()
}
struct Work<'a> {
    o: &'a Order,
    at: Scratch,
    tell: &'a (dyn Fn(Check) + Sync),
    ship: Ship,
}
impl Work<'_> {
    fn put(&mut self, c: Check) {
        (self.tell)(c.clone());
        self.ship.put(c);
    }
    fn begin(&mut self, key: &str, note: &str) {
        self.put(Check::new(key, Step::Run, note, vec![]));
    }
    async fn run(&self, j: &Job) -> Result<String, (String, Vec<String>)> {
        let at = self.at.path();
        let way = Way { cwd: Some(at), limit: BUILD, stop: self.o.stop.clone(), ..Default::default() };
        // nothing is downloaded for a build
        let quiet = [
            ("CI", "1"),
            ("NO_COLOR", "1"),
            ("npm_config_offline", "true"),
            ("npm_config_update_notifier", "false"),
            ("CARGO_NET_OFFLINE", "true"),
            ("GOPROXY", "off"),
            ("GOFLAGS", "-mod=mod"),
            ("DOTNET_CLI_TELEMETRY_OPTOUT", "1"),
            ("NODE_ENV", "production"),
            LOCAL_ONLY,
        ];
        let target = at.join("target").to_string_lossy().into_owned();
        let env: Vec<(&str, &str)> = quiet.into_iter().chain([("CARGO_TARGET_DIR", target.as_str())]).collect();
        let r = exec_with(&j.cmd[..1], &j.cmd[1..], way, &env).await;
        let all = clean(&format!("{}\n{}", r.out, r.err), at);
        match (r.why, r.code) {
            (Some(Cut::Stopped), _) => Err((String::new(), vec![])),
            (Some(Cut::Late), _) => {
                Err((format!("ما خلص {} خلال {} دقيقة، فأوقفناه.", j.command, BUILD.as_secs() / 60), last_words(&all)))
            }
            (_, Some(0)) => Ok(all),
            (_, code) => Err((format!("فشل {} (رمز {}).", j.command, code.unwrap_or(-1)), last_words(&all))),
        }
    }
    fn stopped(&self) -> bool {
        self.o.stop.is_cancelled()
    }
}
/// The folder a build wrote in just now. An old one of the project is not taken for it.
fn fresh(at: &Path, since: SystemTime) -> Option<PathBuf> {
    fn newest(d: &Path) -> Option<SystemTime> {
        let l = std::fs::read_dir(d).ok()?.flatten();
        l.filter_map(
            |f| if f.file_type().ok()?.is_dir() { newest(&f.path()) } else { f.metadata().ok()?.modified().ok() },
        )
        .max()
    }
    MADE.iter().map(|d| at.join(d)).find(|d| d.is_dir() && newest(d).is_some_and(|t| t >= since))
}
/// Does all of it, one line after the other, and tells each as it goes. What it gives back is ready only if the last line passed.
pub async fn ship(o: &Order, tell: &(dyn Fn(Check) + Sync)) -> Result<Shipped, String> {
    let plan = plan_of(&o.root);
    if plan.empty {
        return Err("ما فيه ملفات تتسلّم بعد.".into());
    }
    if plan.mark != o.wants.mark {
        return Err("تغيّرت ملفات البناء أو الاختبارات بعد ما شفت الخطة. راجعها وابدأ من جديد.".into());
    }
    let at = Scratch::new("ship").map_err(|e| e.to_string())?;
    let (from, to) = (o.root.clone(), at.path().to_path_buf());
    match tokio::task::spawn_blocking(move || copy(&from, &to, &mut 0, &mut 0)).await.map_err(|e| e.to_string())? {
        Err(e) if e.to_string() == "too big" => {
            return Err("المشروع أكبر من أن يُنسخ هنا (الحد 400 م.ب و20 ألف ملف).".into());
        }
        r => r.map_err(|e| format!("ما قدرنا ننسخ المشروع: {e}"))?,
    }
    if plan.build.is_some() {
        let ignored = text(&o.root, ".gitignore");
        let ignored = |d: &str| ignored.lines().any(|l| trim(l).trim_matches('/') == d);
        // what an earlier build left is not taken for this one's. A folder that may be his own is left alone
        for d in MADE.iter().filter(|d| ["dist", "out"].contains(d) || ignored(d)) {
            let _ = std::fs::remove_dir_all(at.path().join(d));
        }
    }
    let (packages, link) = (o.root.join("node_modules"), at.path().join("node_modules"));
    if packages.is_dir() && (plan.build.is_some() || plan.installer.is_some()) {
        let args = ["/d", "/c", "mklink", "/J", &link.to_string_lossy(), &packages.to_string_lossy()].map(String::from);
        exec(&["cmd.exe".into()], &args, Way::default()).await;
    }
    let version = ship::next(&plan.was, if plan.was.is_empty() { "same" } else { &o.wants.bump });
    let ship = Ship { was: plan.was.clone(), version, wants: o.wants.clone(), ..Default::default() };
    let mut w = Work { o, at, tell, ship };
    let mut wrote = vec![];
    let r = steps(&mut w, &plan, &mut wrote).await;
    // the link goes first, so that what it leads to is never touched
    let _ = std::fs::remove_dir(&link);
    w.ship.stopped = w.stopped();
    if let Err(c) = r
        && !w.ship.stopped
    {
        w.put(*c);
    }
    w.ship.close();
    if !w.ship.good() {
        // nothing half made is left to be taken for a package
        for f in std::fs::read_dir(&o.to).into_iter().flatten().flatten() {
            let _ = std::fs::remove_file(f.path());
        }
        wrote.clear();
    }
    let (at, ship) = (w.at, w.ship);
    tokio::task::spawn_blocking(move || drop(at)).await.map_err(|e| e.to_string())?;
    Ok(Shipped { ship, wrote })
}
async fn steps(w: &mut Work<'_>, plan: &Plan, wrote: &mut Vec<Wrote>) -> Result<(), Box<Check>> {
    let o = w.o;
    let bad = |key: &str, note: String, list: Vec<String>| Box::new(Check::new(key, Step::Bad, note, list));
    let base = w.at.path().to_path_buf();
    // ---- its own tests ----
    if plan.tests.is_empty() {
        w.put(Check::new("tests", Step::Left, "ما فيه اختبارات في المشروع.", vec![]));
    } else if o.wants.untested {
        w.put(Check::new("tests", Step::Left, "ما انشغلت، باختيارك.", vec![]));
    } else {
        w.begin("tests", &plan.tests.join("، "));
        let began = Instant::now();
        let runs = run_suites(&o.root, &suites_of(&o.root).mark, false, &o.stop, Duration::from_secs(300))
            .await
            .map_err(|e| bad("tests", e, vec![]))?;
        let failed: Vec<String> = runs
            .iter()
            .filter(|r| r.ok == Some(false))
            .map(|r| format!("{}: {}", r.command, r.said.lines().take(4).collect::<Vec<_>>().join(" · ")))
            .collect();
        let idle: Vec<String> =
            runs.iter().filter(|r| r.ok.is_none()).map(|r| format!("{}: {}", r.command, r.said)).collect();
        let n: u32 = runs.iter().map(|r| r.passed).sum();
        let mut c = if !failed.is_empty() {
            *bad(
                "tests",
                format!(
                    "فشل منها: {}.",
                    runs.iter().map(|r| r.failed.max(u32::from(r.ok == Some(false)))).sum::<u32>()
                ),
                failed,
            )
        } else if !idle.is_empty() {
            Check::new("tests", Step::Note, "منها اللي ما انشغل.", idle)
        } else {
            Check::new(
                "tests",
                Step::Good,
                if n > 0 { format!("نجحت كلها ({n}).") } else { "نجحت كلها.".into() },
                vec![],
            )
        };
        c.secs = began.elapsed().as_secs_f64();
        if c.step == Step::Bad {
            return Err(Box::new(c));
        }
        w.put(c);
    }
    // ---- the version and the papers, on the copy: the build takes them with it ----
    let mut write = |f: &str, t: String| -> Result<(), Box<Check>> {
        let was = std::fs::read_to_string(base.join(f)).ok();
        std::fs::write(base.join(f), &t).map_err(|e| bad("docs", format!("ما انكتب {f}: {e}"), vec![]))?;
        wrote.push(Wrote { file: f.into(), was, now: t });
        Ok(())
    };
    let version = w.ship.version.clone();
    let file = if plan.versioned.is_empty() { "VERSION" } else { &plan.versioned };
    if version != plan.was
        && let Some(t) = ship::with_version(file, &text(&base, file), &version)
    {
        write(file, t)?;
    }
    let names = top(&base);
    let find = |k: &str| names.iter().find(|n| paper(n) == Some(k) && base.join(n).is_file()).cloned();
    let log = find("changes").unwrap_or_else(|| "CHANGELOG.md".into());
    let old = text(&base, &log);
    if version != plan.was || old.is_empty() {
        write(&log, ship::changes(&old, &version, &o.day, &o.done))?;
    }
    let mine = find("readme").is_none();
    if mine {
        let run = match plan.kind {
            "site" if plan.build.is_none() => vec!["افتح `index.html` في المتصفح.".to_string()],
            "site" => vec!["ارفع محتوى المجلد على استضافة صفحات، أو افتحه بخادم محلي.".into()],
            "node" => vec!["يحتاج Node.js. نزّل الحزم بـ `npm install` ثم شغّله بـ `npm start`.".into()],
            "python" => vec!["يحتاج Python. شغّل الملف الرئيسي بـ `python`.".into()],
            "files" => vec![],
            _ => vec!["شغّل ملف البرنامج داخل المجلد.".into()],
        };
        let facts = Facts {
            name: o.name.clone(),
            version: version.clone(),
            asked: secrets::hide(&o.asked).0,
            run,
            build: plan.build.iter().map(|j| j.command.clone()).collect(),
            tests: plan.tests.clone(),
            files: sort_out(&base, &o.blind, &o.wants.out).0,
        };
        write("README.md", ship::readme(&facts))?;
    }
    // ---- the final build ----
    let since = SystemTime::now() - Duration::from_secs(2);
    let mut from = base.clone();
    let mut exes: Vec<PathBuf> = vec![];
    match &plan.build {
        None => w.put(Check::new("build", Step::Good, "ما يحتاج بناء: ملفاته تُستخدم كما هي.", vec![])),
        Some(j) if j.missing.is_some() => return Err(bad("build", j.missing.clone().unwrap_or_default(), vec![])),
        Some(j) => {
            w.begin("build", &j.command);
            let began = Instant::now();
            if let Err((why, list)) = w.run(j).await {
                return Err(Box::new(Check { secs: began.elapsed().as_secs_f64(), ..*bad("build", why, list) }));
            }
            let mut c = Check::new("build", Step::Good, j.command.clone(), vec![]);
            c.secs = began.elapsed().as_secs_f64();
            if plan.kind == "rust" {
                exes = top(&base.join("target/release"))
                    .into_iter()
                    .filter(|f| f.ends_with(".exe"))
                    .map(|f| base.join("target/release").join(f))
                    .collect();
                if exes.is_empty() {
                    (c.step, c.note) = (Step::Note, format!("ما طلع برنامج من {}، فالحزمة فيها المصدر.", j.command));
                }
            } else {
                let made = if ["dotnet", "go"].contains(&plan.kind) {
                    Some(base.join("publish")).filter(|d| d.is_dir())
                } else {
                    fresh(&base, since)
                };
                match made {
                    Some(d) => from = d,
                    None => {
                        (c.step, c.note) =
                            (Step::Note, format!("ما لقينا مجلد الناتج بعد {}، فالحزمة فيها المشروع كاملاً.", j.command))
                    }
                }
            }
            w.put(c);
        }
    }
    // ---- an installer, where the project has one ----
    let mut setups: Vec<PathBuf> = vec![];
    match &plan.installer {
        None => w.put(Check::new("installer", Step::Left, "المشروع ما فيه إعداد مثبّت، فالحزمة نسخة محمولة.", vec![])),
        Some(j) if j.missing.is_some() => {
            w.put(Check::new("installer", Step::Left, j.missing.clone().unwrap_or_default(), vec![]))
        }
        Some(j) => {
            w.begin("installer", &j.command);
            let began = Instant::now();
            if let Err((why, list)) = w.run(j).await {
                return Err(Box::new(Check { secs: began.elapsed().as_secs_f64(), ..*bad("installer", why, list) }));
            }
            setups = setups_in(&base, since);
            let l: Vec<String> =
                setups.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
            let mut c = if l.is_empty() {
                Check::new("installer", Step::Note, format!("انتهى {}، وما لقينا ملف المثبّت.", j.command), vec![])
            } else {
                Check::new("installer", Step::Good, "غير موقّع رقمياً، فويندوز قد يحذّر منه.", l)
            };
            c.secs = began.elapsed().as_secs_f64();
            w.put(c);
        }
    }
    // ---- papers ----
    let said = if mine {
        "README كتبه التطبيق من بيانات المشروع، وسجل التغييرات تحدّث."
    } else {
        "README موجود، وسجل التغييرات تحدّث."
    };
    let guide = plan.papers.contains(&"docs");
    let more = if guide { "" } else { " ما فيه دليل استخدام مستقل." };
    w.put(Check::new("docs", Step::Good, format!("{said}{more}"), wrote.iter().map(|x| x.file.clone()).collect()));
    // ---- whose work is in it ----
    let (c, all) = licences(&o.root, plan.kind, plan.papers.contains(&"licence"));
    w.put(c);
    // ---- what goes in ----
    let (source, stay) = sort_out(&base, &o.blind, &o.wants.out);
    let his: BTreeSet<String> = sort_out(&o.root, &o.blind, &o.wants.out).1.into_iter().chain(stay).collect();
    let extra = |f: &String| paper(f.split('/').next().unwrap_or("")).is_some();
    let mut files: Vec<(String, PathBuf)> = if !exes.is_empty() {
        let own = exes.iter().map(|p| (p.file_name().unwrap_or_default().to_string_lossy().into_owned(), p.clone()));
        own.chain(source.iter().filter(|f| extra(f)).map(|f| (f.clone(), base.join(f)))).collect()
    } else if from == base {
        source.iter().map(|f| (f.clone(), base.join(f))).collect()
    } else {
        let l = sort_out(&from, &[], &[]).0;
        let papers: Vec<_> =
            source.iter().filter(|f| extra(f) && !l.contains(f)).map(|f| (f.clone(), base.join(f))).collect();
        l.into_iter().map(|f| (f.clone(), from.join(f))).chain(papers).collect()
    };
    if !all.is_empty() {
        let l: String =
            all.iter().map(|(n, l)| format!("- {n}: {}\n", if l.is_empty() { "غير معروفة" } else { l })).collect();
        let at = base.join("THIRD_PARTY.md");
        std::fs::write(&at, format!("# حزم من غيرنا ورخصها\n\n{l}"))
            .map_err(|e| bad("licences", e.to_string(), vec![]))?;
        files.push(("THIRD_PARTY.md".into(), at));
    }
    files.retain(|f| !kept_from(&o.wants.out, &f.0));
    w.begin("secrets", "");
    let roots: Vec<String> =
        files.iter().map(|f| f.1.strip_prefix(&base).unwrap_or(&f.1).to_string_lossy().replace('\\', "/")).collect();
    let mut found = leaks(&base, &roots, &o.wants.fine);
    if from == base {
        found.iter_mut().for_each(|x| x.whole = true);
    } else if !found.is_empty() {
        // what a build put together is mended where it was written
        for x in leaks(&base, &source, &o.wants.fine) {
            if let Some(i) = found.iter().position(|y| y.mark == x.mark && y.file != x.file && roots.contains(&y.file))
            {
                found[i] = x;
            }
        }
    }
    if !found.is_empty() {
        let l = found.iter().map(|x| format!("{}، السطر {}", x.file, x.line)).collect();
        let n = found.len();
        w.ship.leaks = found;
        return Err(bad("secrets", format!("فيه ما يشبه مفتاحاً أو كلمة سر ({n})، فما انعملت حزمة."), l));
    }
    let more = if o.wants.fine.is_empty() {
        String::new()
    } else {
        format!(" وتجاوزنا ما قلت إنه ليس سراً ({}).", o.wants.fine.len())
    };
    w.put(Check::new(
        "secrets",
        Step::Good,
        format!("فحصنا {} من الملفات وما لقينا أسراراً.{more}", files.len()),
        vec![],
    ));
    let l: Vec<String> = his.into_iter().collect();
    w.put(Check::new(
        "private",
        Step::Good,
        if l.is_empty() {
            "ما فيه ملفات خاصة في المشروع.".into()
        } else {
            format!("بقي برّا الحزمة: {}.", l.len())
        },
        l,
    ));
    if w.stopped() {
        return Ok(());
    }
    // ---- one file, and that file opened again ----
    w.begin("package", "");
    let short = ship::slug(if plan.name.is_empty() { &o.name } else { &plan.name });
    let inside = format!("{short}-{version}");
    let file = o.to.join(format!("{inside}.zip"));
    let (root, list, name) = (base.clone(), files.clone(), inside.clone());
    let place = file.clone();
    let made = tokio::task::spawn_blocking(move || pack(&root, &list, &name, &place))
        .await
        .map_err(|e| bad("package", e.to_string(), vec![]))?;
    let (parcel, sums) = made.map_err(|e| bad("package", e, vec![]))?;
    for p in &setups {
        std::fs::copy(p, o.to.join(p.file_name().unwrap_or_default()))
            .map_err(|e| bad("installer", e.to_string(), vec![]))?;
    }
    w.put(Check::new(
        "package",
        Step::Good,
        format!("{} · {} من الملفات", parcel.file, parcel.files),
        files.iter().map(|f| f.0.clone()).take(200).collect(),
    ));
    w.ship.parcel = Some(parcel);
    w.begin("opened", "");
    let open = Scratch::new("open").map_err(|e| bad("opened", e.to_string(), vec![]))?;
    let (f, to) = (file.clone(), open.path().to_path_buf());
    let got =
        tokio::task::spawn_blocking(move || unpack(&f, &to)).await.map_err(|e| bad("opened", e.to_string(), vec![]))?;
    let got = got.map_err(|e| bad("opened", e, vec![]))?;
    if got != sums.into_iter().map(|(k, v)| (format!("{inside}/{k}"), v)).collect() {
        return Err(bad("opened", "الملفات بعد الفك ليست نفسها قبل الضغط.".into(), vec![]));
    }
    let c = try_it(o, plan, &open.path().join(&inside), &exes).await;
    if c.step == Step::Bad {
        return Err(Box::new(c));
    }
    w.put(c);
    Ok(())
}
fn setups_in(base: &Path, since: SystemTime) -> Vec<PathBuf> {
    let (mut out, mut todo) = (
        vec![],
        ["dist", "release", "out", "setup", "build", "src-tauri/target/release/bundle"].map(|d| base.join(d)).to_vec(),
    );
    while let Some(d) = todo.pop() {
        for f in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let (p, name) = (f.path(), f.file_name().to_string_lossy().to_lowercase());
            let new = f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= since);
            if p.is_dir() && !name.contains("unpacked") {
                todo.push(p);
            } else if new && (name.ends_with(".msi") || (name.ends_with(".exe") && re!(r"set-?up|install").is(&name))) {
                out.push(p);
            }
        }
    }
    out
}
/// Tried from the folder it was taken out in, as whoever gets it would.
async fn try_it(o: &Order, plan: &Plan, at: &Path, exes: &[PathBuf]) -> Check {
    let say = |step, note: String, list| Check::new("opened", step, note, list);
    if at.join("index.html").is_file() {
        let pages = ["index.html".to_string()];
        let t = Try {
            root: at,
            pages: &pages,
            coming: &[],
            dev: None,
            stop: o.stop.clone(),
            limit: Duration::from_secs(60),
            lab: false,
        };
        return match try_pages(t).await {
            Ok(t) if t.trial.skipped.is_some() => say(
                Step::Note,
                format!("انفكت كاملة، وما انفتحت للتجربة: {}", t.trial.skipped.unwrap_or_default()),
                vec![],
            ),
            Ok(t) if t.trial.faults.is_empty() => {
                let page = text(at, "index.html");
                // opened with a double press, such a page stays empty
                if re!(r#"(src|href)\s*=\s*["']/[^/]|type\s*=\s*["']module["']"#, "i").is(&page) {
                    say(
                        Step::Note,
                        "انفكت في مجلد نظيف واشتغلت. تحتاج استضافة أو خادماً محلياً، وما تنفتح بضغطتين على الملف.".into(),
                        vec![],
                    )
                } else {
                    say(Step::Good, "انفكت في مجلد نظيف، وانفتحت الصفحة بدون أخطاء.".into(), vec![])
                }
            }
            Ok(t) => {
                let l = t.trial.faults.iter().map(|f| format!("{}: {}", f.page, f.text)).collect::<Vec<_>>();
                say(Step::Bad, "انفتحت الصفحة من الحزمة وفيها أخطاء.".into(), l)
            }
            Err(NotTried::Stopped) => say(Step::Left, String::new(), vec![]),
            Err(NotTried::Broken(e)) => say(Step::Note, format!("انفكت كاملة، وما انفتحت للتجربة: {e}"), vec![]),
        };
    }
    let program = exes
        .iter()
        .filter_map(|p| p.file_name())
        .map(|n| at.join(n))
        .chain(top(at).into_iter().filter(|f| f.ends_with(".exe")).map(|f| at.join(f)))
        .next();
    if let Some(p) = program {
        if !console(&p) {
            return say(Step::Note, "انفكت كاملة. البرنامج له نافذة، فما شغّلناه عنك. جرّبه بنفسك.".into(), vec![]);
        }
        let way = Way { cwd: Some(at), limit: Duration::from_secs(5), stop: o.stop.clone(), ..Default::default() };
        let r = exec(&[p.to_string_lossy().into_owned()], &["--help".into()], way).await;
        let words = clean(tail(&format!("{}\n{}", r.out, r.err), 1200), at);
        return match (r.why, r.code) {
            (Some(Cut::Late), _) | (_, Some(0)) => {
                say(Step::Good, "انفكت في مجلد نظيف، واشتغل البرنامج منها.".into(), vec![])
            }
            // many programs say no to what they do not know: they did start
            (_, Some(c @ (1 | 2))) if !words.contains("panicked") => {
                say(Step::Note, format!("انفكت، واشتغل البرنامج وانتهى برمز {c} مع --help."), last_words(&words))
            }
            (_, c) => {
                say(Step::Bad, format!("البرنامج من الحزمة ما اشتغل (رمز {}).", c.unwrap_or(-1)), last_words(&words))
            }
        };
    }
    // its own tests, where they need nothing that was left out
    let s = suites_of(at);
    if !o.wants.untested && !s.list.is_empty() && s.list.iter().all(|x| x.missing.is_none()) {
        return match run_suites(at, &s.mark, false, &o.stop, Duration::from_secs(300)).await {
            Ok(l) if l.iter().any(|r| r.ok == Some(false)) => say(
                Step::Bad,
                "اختبارات المشروع فشلت من الحزمة نفسها.".into(),
                l.iter()
                    .filter(|r| r.ok == Some(false))
                    .map(|r| format!("{}: {}", r.command, head(&r.said, 300)))
                    .collect(),
            ),
            Ok(l) if l.iter().any(|r| r.ok == Some(true)) => {
                say(Step::Good, "انفكت في مجلد نظيف، ونجحت اختباراتها منه.".into(), vec![])
            }
            _ => say(Step::Note, "انفكت كاملة، وما انشغلت اختباراتها من الحزمة.".into(), vec![]),
        };
    }
    if plan.kind == "files" {
        return say(Step::Good, "انفكت في مجلد نظيف، وكل ملف مطابق.".into(), vec![]);
    }
    say(Step::Note, "انفكت كاملة، وما جرّبنا تشغيلها هنا.".into(), vec![])
}
