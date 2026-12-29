//! The project's own tests: which ones it has, and running them for its owner.
//! They are code of the project and run as any program of his does, so nothing runs before he allows it. They run on a copy that is
//! thrown away, with a time limit, and everything they started ends with them. The project itself is not touched.
use crate::dev::node;
use crate::run::{Cut, LOCAL_ONLY, Scratch, Way, exec, exec_with};
use batriq_core::model::TestRun;
use batriq_core::text::{Find, trim};
use batriq_core::{keep, lab, re, secrets};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, PartialEq)]
pub struct Suite {
    /// As he would write it himself.
    pub command: String,
    pub cmd: Vec<String>,
    /// Why it cannot run on this computer.
    pub missing: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Suites {
    pub list: Vec<Suite>,
    /// Of the files that decide what runs. Another mark needs another yes.
    pub mark: String,
}
pub(crate) const LEFT: [&str; 10] =
    [".git", "node_modules", "target", "obj", ".venv", "venv", "__pycache__", ".next", ".cache", ".pytest_cache"];
const MOST_FILES: usize = 20_000;
const MOST_BYTES: u64 = 400 << 20;

pub(crate) fn tool(name: &str) -> Option<String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    // the ones in WindowsApps only open the store
    let real = |d: &PathBuf| !d.to_string_lossy().contains("WindowsApps");
    std::env::split_paths(&path)
        .filter(real)
        .map(|d| d.join(format!("{name}.exe")))
        .find(|p| p.exists())
        .map(|p| p.to_string_lossy().into_owned())
}
fn names(root: &Path) -> Vec<String> {
    let mut l: Vec<String> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.file_name().to_string_lossy().into_owned())
        .collect();
    l.sort();
    l
}
/// What tests this project has. Reads files only.
pub fn suites_of(root: &Path) -> Suites {
    let (top, mut list) = (names(root), vec![]);
    let has = |n: &str| top.iter().any(|x| x == n);
    let text = |n: &str| std::fs::read_to_string(root.join(n)).unwrap_or_default();
    let some = |r: &batriq_core::text::Pattern, l: &[String]| l.iter().any(|f| r.is(f));
    let inner: Vec<String> = ["test", "tests", "__tests__"].iter().flat_map(|d| names(&root.join(d))).collect();
    let near: Vec<String> = top.iter().chain(&inner).cloned().collect();
    let need = |name: &str, what: &str| (tool(name), format!("{what} غير موجود على هذا الجهاز."));

    let j: Value = serde_json::from_str(&text("package.json")).unwrap_or_default();
    let script = |k: &str| j["scripts"][k].as_str().filter(|s| !trim(s).is_empty()).unwrap_or("");
    let none = "Node.js غير موجود على هذا الجهاز.";
    let mut npm = |k: &str| {
        let wants =
            ["dependencies", "devDependencies"].iter().any(|d| j[*d].as_object().is_some_and(|o| !o.is_empty()));
        let (cmd, missing) = match node() {
            None => (vec![], Some(none.to_string())),
            Some((n, npm)) => (
                vec![n.to_string_lossy().into(), npm.to_string_lossy().into(), "run".into(), k.into()],
                (wants && !has("node_modules")).then(|| "يحتاج npm install أولاً، وبطريق لا ينزّل حزماً.".to_string()),
            ),
        };
        let command = if k == "test" { "npm test".into() } else { format!("npm run {k}") };
        list.push(Suite { command, cmd, missing });
    };
    let test = script("test");
    if !test.is_empty() && !test.contains("no test specified") {
        npm("test");
    }
    for k in ["test:unit", "test:integration", "test:e2e", "e2e"] {
        // «npm test» that already runs it does not run it twice
        if !script(k).is_empty() && !test.contains(k) {
            npm(k);
        }
    }
    if list.is_empty() && some(re!(r"\.(test|spec)\.(m|c)?js$"), &near) {
        let (cmd, missing) = match node() {
            Some((n, _)) => (vec![n.to_string_lossy().into(), "--test".into()], None),
            None => (vec![], Some(none.to_string())),
        };
        list.push(Suite { command: "node --test".into(), cmd, missing });
    }
    let mut add = |command: &str, name: &str, what: &str, extra: &[&str]| {
        let (at, missing) = need(name, what);
        let args = command.split(' ').skip(1).chain(extra.iter().copied()).map(String::from);
        let missing = at.is_none().then_some(missing);
        list.push(Suite { command: command.into(), cmd: at.into_iter().chain(args).collect(), missing });
    };
    if has("Cargo.toml") {
        add("cargo test", "cargo", "Rust", &["--offline"]);
    }
    let py = re!(r"^(test_.*|.*_test)\.py$");
    if some(py, &near) {
        let all = near
            .iter()
            .filter(|f| py.is(f))
            .map(|f| ["", "test/", "tests/"].iter().map(|d| text(&format!("{d}{f}"))).collect::<String>());
        let pytest = has("pytest.ini") || has("conftest.py") || all.into_iter().any(|t| t.contains("pytest"));
        let deep = inner.iter().any(|f| py.is(f)) && !pytest;
        let folder = if has("tests") { "tests" } else { "test" };
        let command = if pytest {
            "python -m pytest -q".to_string()
        } else if deep {
            format!("python -m unittest discover -s {folder} -t .")
        } else {
            "python -m unittest".into()
        };
        add(&command, "python", "Python", &[]);
    }
    if has("go.mod") {
        add("go test ./...", "go", "Go", &[]);
    }
    if some(re!(r"\.(sln|csproj|fsproj)$", "i"), &top) {
        add("dotnet test", "dotnet", ".NET", &["--nologo"]);
    }
    let decides = |n: &&String| {
        re!(r"^(package\.json|\.npmrc|Cargo\.toml|build\.rs|pyproject\.toml|pytest\.ini|setup\.cfg|tox\.ini|conftest\.py|go\.mod|Directory\.Build\.\w+|.*\.(csproj|fsproj|sln)|[\w.-]+\.config\.\w+)$", "i").is(n)
    };
    let mut all: String = list.iter().map(|s| format!("{}\0", s.command)).collect();
    for f in top.iter().filter(decides) {
        all += &format!("{f}\0{}\0", text(f));
    }
    if has(".cargo") {
        all += &text(".cargo/config.toml");
    }
    Suites { mark: if list.is_empty() { String::new() } else { keep::hex(all.as_bytes()) }, list }
}

/// A copy to run them in. Files that hold secrets stay where they are.
pub(crate) fn copy(from: &Path, to: &Path, files: &mut usize, bytes: &mut u64) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for f in std::fs::read_dir(from)? {
        let f = f?;
        let (name, kind) = (f.file_name().to_string_lossy().into_owned(), f.file_type()?);
        if LEFT.contains(&name.as_str()) || kind.is_symlink() || re!(r"^\.env|\.(pem|key|pfx|p12)$", "i").is(&name) {
            continue;
        }
        if kind.is_dir() {
            copy(&f.path(), &to.join(&name), files, bytes)?;
        } else {
            *files += 1;
            *bytes += f.metadata()?.len();
            if *files > MOST_FILES || *bytes > MOST_BYTES {
                return Err(std::io::Error::other("too big"));
            }
            std::fs::copy(f.path(), to.join(&name))?;
        }
    }
    Ok(())
}
/// Everything in a folder, as it is. Links are left out.
fn whole(from: &Path, to: &Path, files: &mut usize, bytes: &mut u64) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for f in std::fs::read_dir(from)? {
        let f = f?;
        let kind = f.file_type()?;
        if kind.is_dir() {
            whole(&f.path(), &to.join(f.file_name()), files, bytes)?;
        } else if kind.is_file() {
            *files += 1;
            *bytes += f.metadata()?.len();
            if *files > 3 * MOST_FILES || *bytes > 2 * MOST_BYTES {
                return Err(std::io::Error::other("too big"));
            }
            std::fs::copy(f.path(), to.join(f.file_name()))?;
        }
    }
    Ok(())
}
/// The tool itself in a folder of its own, as Windows keeps the place it is installed in from whatever is shut in. Node and Python can be carried so;
/// the others are too large or need more than their own folder, and are not run.
fn carried(cmd: &[String]) -> std::io::Result<(Scratch, Vec<String>)> {
    let no = |why: &str| std::io::Error::other(why.to_string());
    let exe = PathBuf::from(cmd.first().ok_or_else(|| no("nothing to run"))?);
    let from = exe.parent().ok_or_else(|| no("no folder"))?.to_path_buf();
    let kind = exe.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    let to = Scratch::new("tool")?;
    match kind.as_str() {
        "node" => {
            std::fs::copy(&exe, to.path().join("node.exe"))?;
            let npm = Path::new("node_modules").join("npm");
            if from.join(&npm).is_dir() {
                whole(&from.join(&npm), &to.path().join(&npm), &mut 0, &mut 0)?;
            }
            for f in ["npm.cmd", "npx.cmd"].iter().filter(|f| from.join(f).is_file()) {
                std::fs::copy(from.join(f), to.path().join(f))?;
            }
        }
        "python" if !from.join("pyvenv.cfg").exists() && !from.with_file_name("pyvenv.cfg").exists() => {
            whole(&from, to.path(), &mut 0, &mut 0)?;
        }
        _ => return Err(no("this tool cannot be carried in")),
    }
    let moved = |a: &String| match Path::new(a).strip_prefix(&from) {
        Ok(rest) => to.path().join(rest).to_string_lossy().into_owned(),
        Err(_) => a.clone(),
    };
    let cmd = cmd.iter().map(moved).collect();
    Ok((to, cmd))
}
const STUCK: &str =
    "ما خلصت داخل العزل، فأوقفناها. بعض الأدوات تحتاج تشغّل برامج فرعية والعزل يمنعها، فما نعرف هل الاختبارات ناجحة.";
const NOT_SHUT: &str =
    "ويندوز ما قدر يعزل هذه الأداة، فما شغّلناها. راجع الكود بالقراءة، أو ألغ الوضع المعزول إذا وثقت بالمشروع.";
/// `shut`: inside walls Windows keeps, or not at all. Runs them one after the other. An empty error: he stopped it.
pub async fn run_suites(
    root: &Path,
    mark: &str,
    shut: bool,
    stop: &CancellationToken,
    limit: Duration,
) -> Result<Vec<TestRun>, String> {
    let s = suites_of(root);
    if s.mark != mark {
        return Err("تغيّرت ملفات الاختبارات بعد السماح.".into());
    }
    let bad = |e: String| format!("ما قدرت أنسخ المشروع للاختبار: {e}");
    let at = Scratch::new("lab").map_err(|e| bad(e.to_string()))?;
    let (from, to) = (root.to_path_buf(), at.path().to_path_buf());
    match tokio::task::spawn_blocking(move || copy(&from, &to, &mut 0, &mut 0)).await.map_err(|e| e.to_string())? {
        Err(e) if e.to_string() == "too big" => {
            return Err("المشروع أكبر من أن يُنسخ للاختبار (الحد 400 م.ب و20 ألف ملف).".into());
        }
        r => r.map_err(|e| bad(e.to_string()))?,
    }
    // its packages are not copied, only led to
    let (packages, link) = (root.join("node_modules"), at.path().join("node_modules"));
    if packages.is_dir() && shut {
        // a link would lead out of the walls: what it needs is copied in, or it does without
        let (from, to) = (packages, link.clone());
        let r = tokio::task::spawn_blocking(move || whole(&from, &to, &mut 0, &mut 0)).await;
        if !matches!(r, Ok(Ok(()))) {
            return Err("حزم المشروع أكبر من أن تنتقل داخل العزل، فما شغّلنا الاختبارات.".into());
        }
    } else if packages.is_dir() {
        let args = ["/d", "/c", "mklink", "/J", &link.to_string_lossy(), &packages.to_string_lossy()].map(String::from);
        let r = exec(&["cmd.exe".into()], &args, Way::default()).await;
        if r.code != Some(0) {
            return Err(bad(trim(&r.err).into()));
        }
    }
    let r = all_of(s.list, at.path(), shut, stop, limit).await;
    // the link goes first, so that what it leads to is never touched; a real folder is not empty, and stays for the next line
    let _ = std::fs::remove_dir(&link);
    tokio::task::spawn_blocking(move || drop(at)).await.map_err(|e| e.to_string())?;
    r
}
async fn all_of(
    list: Vec<Suite>,
    at: &Path,
    shut: bool,
    stop: &CancellationToken,
    limit: Duration,
) -> Result<Vec<TestRun>, String> {
    let mut out = vec![];
    for s in list {
        if let Some(why) = s.missing {
            out.push(TestRun { command: s.command, said: why, ..Default::default() });
            continue;
        }
        let began = Instant::now();
        let way = Way { cwd: Some(at), limit, stop: stop.clone(), ..Default::default() };
        let quiet = [
            LOCAL_ONLY,
            ("CI", "1"),
            ("NO_COLOR", "1"),
            ("npm_config_update_notifier", "false"),
            ("PYTHONIOENCODING", "utf-8"),
            ("PYTHONDONTWRITEBYTECODE", "1"),
            ("DOTNET_CLI_TELEMETRY_OPTOUT", "1"),
        ];
        let r = if shut {
            let room = crate::shut::Room { time: limit, ..Default::default() };
            let cmd = s.cmd.clone();
            let tool = tokio::task::spawn_blocking(move || carried(&cmd)).await.map_err(|e| e.to_string())?;
            let ran = match &tool {
                Ok((t, cmd)) => {
                    // Node asks about every folder above a file, and those are outside the walls
                    // and the walls let no program speak to one it started: its tests run in one program, where it can do that
                    let one = "--preserve-symlinks --preserve-symlinks-main --test-isolation=none";
                    let node = Path::new(&s.cmd[0]);
                    let alone = node.ends_with("node.exe") && crate::dev::version(node).0 >= 24;
                    let links = one.trim_end_matches(" --test-isolation=none");
                    let more = [("NODE_OPTIONS", if alone { one } else { links })];
                    let env = [&quiet[..], &more[..]].concat();
                    crate::shut::exec(cmd.clone(), at.to_path_buf(), Some(t.path()), room, &env, stop).await
                }
                Err(e) => Err(crate::shut::NotShut(e.to_string())),
            };
            match ran {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!("not shut in: {}", e.0);
                    out.push(TestRun { command: s.command, said: NOT_SHUT.into(), ..Default::default() });
                    continue;
                }
            }
        } else {
            exec_with(&s.cmd[..1], &s.cmd[1..], way, &quiet).await
        };
        if r.why == Some(Cut::Stopped) {
            return Err(String::new());
        }
        let here = at.to_string_lossy();
        let all = format!("{}\n{}", r.out, r.err).replace(&*here, "").replace(&*here.replace('\\', "/"), "");
        let n = lab::count(&all);
        let (passed, failed) = n.unwrap_or_default();
        let ok = match (r.why, r.code) {
            // shut in, a tool that needs what the walls hold back waits for ever: that says nothing about the project
            (Some(Cut::Late), _) if shut => None,
            (Some(Cut::Late), _) => Some(false),
            (_, Some(0)) if failed == 0 => (n.is_none() || passed > 0).then_some(true),
            _ => Some(false),
        };
        let said = match (r.why, ok) {
            (Some(Cut::Late), _) if shut => STUCK.into(),
            (Some(Cut::Late), _) => format!("ما خلصت خلال {} دقائق، فأوقفناها.", limit.as_secs() / 60),
            (_, None) => "ما فيه اختبار انشغل.".into(),
            (_, Some(true)) => String::new(),
            _ => secrets::hide(&lab::why(&all, 1200)).0,
        };
        out.push(TestRun {
            command: s.command,
            ok,
            passed,
            failed,
            secs: began.elapsed().as_secs_f64(),
            said,
            ..Default::default()
        });
    }
    Ok(out)
}
