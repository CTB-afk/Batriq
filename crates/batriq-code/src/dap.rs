//! Stopping a program where he asked, and looking into it. The program is his and runs as it always does; what it stops
//! with is a debugger of others that is already on the computer, or for Node a small one that comes with the app.
use crate::files;
use crate::term::which;
use crate::wire::Wire;
use batriq_system::run;
use batriq_system::win::Job;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Child;
use tokio::sync::{mpsc, oneshot};

#[derive(Debug, Clone, PartialEq)]
pub struct Adapter {
    pub id: &'static str,
    pub cmd: Vec<String>,
    pub env: Vec<(String, String)>,
    /// It listens on this computer, and says where.
    pub listens: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum No {
    /// Nothing here can stop a program of this kind. What brings it, where that is known.
    None(&'static str),
    /// This kind of file is not run.
    NotRun,
}
const NODE: &str = include_str!("node.js");
/// What can stop this file. `keep`: a folder of the app's own, for the one that comes with it.
pub fn adapter_for(lang: &str, keep: &Path) -> Result<Adapter, No> {
    let one = |id, cmd: Vec<String>| Adapter { id, cmd, env: vec![], listens: false };
    let s = |p: PathBuf| p.to_string_lossy().into_owned();
    match lang {
        "javascript" | "typescript" => {
            let node = which("node").ok_or(No::None("winget install OpenJS.NodeJS.LTS"))?;
            let f = keep.join("debug-node.cjs");
            if std::fs::read_to_string(&f).ok().as_deref() != Some(NODE) {
                std::fs::create_dir_all(keep).and_then(|()| std::fs::write(&f, NODE)).map_err(|_| No::NotRun)?;
            }
            Ok(one("node", vec![s(node), s(f)]))
        }
        "python" => {
            let py = python().ok_or(No::None("winget install Python.Python.3.13"))?;
            let mut a = one("python", vec![s(py.clone()), "-m".into(), "debugpy.adapter".into()]);
            if !has_module(&py, "debugpy") {
                // the one VS Code keeps for itself is the same
                let near = beside_vscode().ok_or(No::None("python -m pip install debugpy"))?;
                a.env.push(("PYTHONPATH".into(), s(near)));
            }
            Ok(a)
        }
        "go" => {
            let d = which("dlv").ok_or(No::None("go install github.com/go-delve/delve/cmd/dlv@latest"))?;
            Ok(Adapter { listens: true, ..one("go", vec![s(d), "dap".into(), "--listen=127.0.0.1:0".into()]) })
        }
        "rust" | "c" | "cpp" => match (which("lldb-dap"), which("gdb")) {
            (Some(l), _) => Ok(one("native", vec![s(l)])),
            (None, Some(g)) => Ok(one("native", vec![s(g), "--interpreter=dap".into()])),
            _ => Err(No::None("winget install LLVM.LLVM")),
        },
        _ => Err(No::NotRun),
    }
}
pub fn python() -> Option<PathBuf> {
    ["python", "py"].iter().find_map(|n| which(n))
}
fn has_module(py: &Path, name: &str) -> bool {
    let mut c = std::process::Command::new(py);
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let look = format!("import importlib.util,sys;sys.exit(importlib.util.find_spec('{name}') is None)");
    c.args(["-I", "-c", &look]).output().is_ok_and(|o| o.status.success())
}
fn beside_vscode() -> Option<PathBuf> {
    let d = PathBuf::from(std::env::var_os("USERPROFILE")?).join(".vscode/extensions");
    let mut l: Vec<PathBuf> = std::fs::read_dir(d)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("ms-python.debugpy-"))
        .map(|e| e.path().join("bundled/libs"))
        .filter(|p| p.join("debugpy/adapter").is_dir())
        .collect();
    l.sort();
    l.pop()
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Frame {
    pub id: i64,
    pub name: String,
    /// Its file in the project. None when it is a file of others.
    pub rel: Option<String>,
    pub at: String,
    pub line: usize,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Var {
    pub name: String,
    pub value: String,
    pub kind: String,
    /// It has more inside.
    pub more: i64,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Stage {
    #[default]
    Starting,
    Running,
    Stopped {
        why: String,
        text: String,
    },
    Ended(Option<i64>),
}
#[derive(Debug, Clone, Default)]
pub struct Now {
    pub stage: Stage,
    pub thread: i64,
    pub frames: Vec<Frame>,
    pub scopes: Vec<(String, i64)>,
    /// What is known to be inside of each.
    pub inside: HashMap<i64, Vec<Var>>,
    /// Kind of words, and the words.
    pub said: Vec<(String, String)>,
    /// Lines of each file, and whether the debugger could take them.
    pub stops: BTreeMap<String, Vec<(usize, bool)>>,
    /// A new one for every change.
    pub mark: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Go,
    Over,
    Into,
    Out,
    Wait,
}
type Answer = Result<Value, String>;
struct Shared {
    now: Mutex<Now>,
    waiting: Mutex<HashMap<i64, oneshot::Sender<Answer>>>,
    wake: Box<dyn Fn() + Send + Sync>,
}
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
impl Shared {
    fn change(&self, f: impl FnOnce(&mut Now)) {
        {
            let mut n = lock(&self.now);
            f(&mut n);
            n.mark += 1;
        }
        (self.wake)();
    }
}
pub struct Session {
    root: PathBuf,
    wire: Wire,
    seq: AtomicI64,
    shared: Arc<Shared>,
    job: Job,
    _child: Mutex<Child>,
}
/// What is to be run.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
}
impl Session {
    pub async fn start(
        a: &Adapter,
        root: &Path,
        r: &Run,
        stops: BTreeMap<String, Vec<usize>>,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Arc<Session>, String> {
        let mut c = run::command(&a.cmd, &[]);
        c.envs(a.env.iter().map(|(a, b)| (a, b))).current_dir(root);
        c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let (mut child, job) = run::start(&mut c).map_err(|e| e.to_string())?;
        let (Some(out), Some(input)) = (child.stdout.take(), child.stdin.take()) else { return Err(String::new()) };
        let shared = Arc::new(Shared { now: Mutex::default(), waiting: Mutex::default(), wake: Box::new(wake) });
        let (tx, mut rx) = mpsc::unbounded_channel();
        let w = shared.clone();
        let hear = move |m: Option<Value>| match m {
            Some(m) if m["type"] == "response" => {
                if let Some(t) = m["request_seq"].as_i64().and_then(|i| lock(&w.waiting).remove(&i)) {
                    let ok = m["success"] == true;
                    let why =
                        || m["body"]["error"]["format"].as_str().or(m["message"].as_str()).unwrap_or("").to_string();
                    let _ = t.send(if ok { Ok(m["body"].clone()) } else { Err(why()) });
                }
            }
            m => {
                if m.is_none() {
                    lock(&w.waiting).clear();
                }
                let _ = tx.send(m);
            }
        };
        let wire = if a.listens {
            let mut l = BufReader::new(out).lines();
            let port = async {
                while let Ok(Some(l)) = l.next_line().await {
                    if let Some(p) = l.rsplit(':').next().and_then(|p| p.trim().parse::<u16>().ok()) {
                        return Some(p);
                    }
                }
                None
            };
            let port = tokio::time::timeout(Duration::from_secs(15), port).await.ok().flatten().ok_or("no answer")?;
            let s = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.map_err(|e| e.to_string())?;
            let (r, w) = s.into_split();
            Wire::open(r, w, hear)
        } else {
            Wire::open(out, input, hear)
        };
        let s = Arc::new(Session {
            root: root.to_path_buf(),
            wire,
            seq: AtomicI64::new(1),
            shared,
            job,
            _child: Mutex::new(child),
        });
        let long = Duration::from_secs(40);
        let about = json!({ "clientID": "batriq", "adapterID": a.id, "pathFormat": "path", "linesStartAt1": true, "columnsStartAt1": true });
        s.ask("initialize", about, long).await?;
        let program =
            if Path::new(&r.program).is_absolute() { PathBuf::from(&r.program) } else { root.join(&r.program) };
        let cwd = r.cwd.clone().unwrap_or_else(|| root.to_path_buf());
        let mut q = json!({ "request": "launch", "name": "Batriq", "program": clean(&program), "cwd": clean(&cwd), "args": r.args });
        match a.id {
            "python" => {
                q["console"] = "internalConsole".into();
                q["justMyCode"] = true.into();
                q["type"] = "python".into();
            }
            "go" => {
                q["mode"] = "debug".into();
                // a package and not a file
                q["program"] = clean(program.parent().unwrap_or(&program)).into();
            }
            _ => {}
        }
        // some answer this only once all is told, so it is not waited for here
        let (one, all) = (s.clone(), s.clone());
        let launch = tokio::spawn(async move { one.ask("launch", q, long).await });
        let (ready, is) = oneshot::channel();
        tokio::spawn(async move { all.listen(&mut rx, ready).await });
        let launched = async {
            match launch.await {
                Ok(Ok(_)) => std::future::pending().await,
                Ok(Err(e)) => e,
                Err(e) => e.to_string(),
            }
        };
        tokio::pin!(launched);
        tokio::select! {
            r = tokio::time::timeout(long, is) => if !matches!(r, Ok(Ok(()))) {
                s.end().await;
                return Err("no answer".into());
            },
            e = &mut launched => {
                s.end().await;
                return Err(e);
            }
        }
        for (rel, l) in stops {
            s.stops(&rel, &l).await;
        }
        s.ask("configurationDone", json!({}), long).await?;
        s.shared.change(|n| {
            if n.stage == Stage::Starting {
                n.stage = Stage::Running;
            }
        });
        Ok(s)
    }
    async fn ask(&self, command: &str, arguments: Value, limit: Duration) -> Answer {
        let seq = self.seq.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        lock(&self.shared.waiting).insert(seq, tx);
        self.wire.send(json!({ "seq": seq, "type": "request", "command": command, "arguments": arguments }));
        match tokio::time::timeout(limit, rx).await {
            Ok(Ok(r)) => r,
            Ok(Err(_)) => Err("gone".into()),
            Err(_) => Err("late".into()),
        }
    }
    async fn quick(&self, command: &str, arguments: Value) -> Answer {
        self.ask(command, arguments, Duration::from_secs(10)).await
    }
    async fn listen(&self, rx: &mut mpsc::UnboundedReceiver<Option<Value>>, ready: oneshot::Sender<()>) {
        let mut ready = Some(ready);
        while let Some(m) = rx.recv().await {
            let Some(m) = m else { break };
            let b = &m["body"];
            match m["event"].as_str().unwrap_or("") {
                "initialized" => {
                    if let Some(r) = ready.take() {
                        let _ = r.send(());
                    }
                }
                "output" if b["category"] != "telemetry" => {
                    let kind = b["category"].as_str().unwrap_or("console").to_string();
                    let text: String = b["output"].as_str().unwrap_or("").into();
                    self.shared.change(|n| {
                        match n.said.last_mut() {
                            Some((k, t)) if *k == kind && !t.ends_with('\n') => t.push_str(&text),
                            _ => n.said.push((kind, text)),
                        }
                        if n.said.len() > 3000 {
                            n.said.drain(..500);
                        }
                    });
                }
                "stopped" => {
                    let thread = b["threadId"].as_i64().unwrap_or(1);
                    let why: String = b["reason"].as_str().unwrap_or("").into();
                    let text: String = b["text"].as_str().or(b["description"].as_str()).unwrap_or("").into();
                    let frames = self.frames(thread).await;
                    self.shared.change(|n| {
                        n.thread = thread;
                        n.frames = frames;
                        n.scopes.clear();
                        n.inside.clear();
                        n.stage = Stage::Stopped { why, text };
                    });
                    let first = lock(&self.shared.now).frames.first().map(|f| f.id);
                    if let Some(f) = first {
                        self.look_in(f).await;
                    }
                }
                "continued" => self.shared.change(|n| {
                    n.stage = Stage::Running;
                    n.frames.clear();
                }),
                "exited" => {
                    let c = b["exitCode"].as_i64();
                    self.shared.change(|n| n.stage = Stage::Ended(c));
                }
                "terminated" => break,
                _ => {}
            }
        }
        self.shared.change(|n| {
            n.frames.clear();
            n.scopes.clear();
            if !matches!(n.stage, Stage::Ended(_)) {
                n.stage = Stage::Ended(None);
            }
        });
        // what is left of it is not kept running
        let _ = self.ask("disconnect", json!({ "terminateDebuggee": true }), Duration::from_secs(2)).await;
        self.job.kill();
    }
    async fn frames(&self, thread: i64) -> Vec<Frame> {
        let v = self
            .quick("stackTrace", json!({ "threadId": thread, "startFrame": 0, "levels": 60 }))
            .await
            .unwrap_or_default();
        let one = |f: &Value| {
            let at = f["source"]["path"].as_str().unwrap_or("").to_string();
            let rel = files::relative(&self.root, Path::new(&at)).filter(|r| !r.contains("node_modules/"));
            let line = (f["line"].as_u64().unwrap_or(1) as usize).saturating_sub(1);
            Frame { id: f["id"].as_i64().unwrap_or(0), name: f["name"].as_str().unwrap_or("").into(), rel, at, line }
        };
        v["stackFrames"].as_array().into_iter().flatten().map(one).collect()
    }
    /// What the names mean where this one stands.
    pub async fn look_in(&self, frame: i64) {
        let v = self.quick("scopes", json!({ "frameId": frame })).await.unwrap_or_default();
        let l: Vec<(String, i64, bool)> = v["scopes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|s| {
                (
                    s["name"].as_str().unwrap_or("").into(),
                    s["variablesReference"].as_i64().unwrap_or(0),
                    s["expensive"] == true,
                )
            })
            .collect();
        for (_, r, _) in l.iter().filter(|s| !s.2).take(4) {
            self.open(*r).await;
        }
        self.shared.change(|n| n.scopes = l.into_iter().map(|s| (s.0, s.1)).collect());
    }
    pub async fn open(&self, more: i64) {
        let v = self.quick("variables", json!({ "variablesReference": more })).await.unwrap_or_default();
        let s = |v: &Value| v.as_str().unwrap_or("").to_string();
        let one = |v: &Value| Var {
            name: s(&v["name"]),
            value: s(&v["value"]),
            kind: s(&v["type"]),
            more: v["variablesReference"].as_i64().unwrap_or(0),
        };
        let l = v["variables"].as_array().into_iter().flatten().take(300).map(one).collect();
        self.shared.change(|n| {
            n.inside.insert(more, l);
        });
    }
    pub fn now(&self) -> Now {
        lock(&self.shared.now).clone()
    }
    pub fn ended(&self) -> bool {
        matches!(lock(&self.shared.now).stage, Stage::Ended(_))
    }
    /// The lines of a file it stops at: all of them, every time.
    pub async fn stops(&self, rel: &str, lines: &[usize]) {
        let source = json!({ "path": clean(&self.root.join(rel)), "name": rel.rsplit('/').next() });
        let l: Vec<Value> = lines.iter().map(|l| json!({ "line": l + 1 })).collect();
        let v = self.quick("setBreakpoints", json!({ "source": source, "breakpoints": l })).await.unwrap_or_default();
        let took = |i: usize| v["breakpoints"][i]["verified"] == true;
        let l = lines.iter().enumerate().map(|(i, l)| (*l, took(i))).collect();
        self.shared.change(|n| {
            n.stops.insert(rel.into(), l);
        });
    }
    pub async fn step(&self, s: Step) -> Result<(), String> {
        let thread = lock(&self.shared.now).thread.max(1);
        let c = match s {
            Step::Go => "continue",
            Step::Over => "next",
            Step::Into => "stepIn",
            Step::Out => "stepOut",
            Step::Wait => "pause",
        };
        if s != Step::Wait {
            self.shared.change(|n| {
                n.stage = Stage::Running;
                n.frames.clear();
            });
        }
        self.quick(c, json!({ "threadId": thread })).await.map(|_| ())
    }
    pub async fn value(&self, words: &str, frame: Option<i64>) -> Result<String, String> {
        let mut q = json!({ "expression": words, "context": "repl" });
        if let Some(f) = frame {
            q["frameId"] = f.into();
        }
        Ok(self.quick("evaluate", q).await?["result"].as_str().unwrap_or("").into())
    }
    pub async fn end(&self) {
        if !self.ended() {
            let _ = self.ask("disconnect", json!({ "terminateDebuggee": true }), Duration::from_secs(3)).await;
        }
        self.job.kill();
        self.shared.change(|n| {
            if !matches!(n.stage, Stage::Ended(_)) {
                n.stage = Stage::Ended(None);
            }
            n.frames.clear();
        });
    }
}
fn clean(p: &Path) -> String {
    p.to_string_lossy().trim_start_matches(r"\\?\").replace('/', "\\")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tests::dir;
    async fn until(s: &Session, f: impl Fn(&Now) -> bool) -> Now {
        for _ in 0..600 {
            let n = s.now();
            if f(&n) {
                return n;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("{:?}", s.now());
    }
    fn stopped(n: &Now) -> bool {
        matches!(n.stage, Stage::Stopped { .. }) && !n.scopes.is_empty()
    }
    async fn a_run(lang: &str, name: &str, code: &str, d: &Path) {
        let Ok(a) = adapter_for(lang, &d.join("own")) else { return };
        std::fs::write(d.join(name), code).unwrap();
        let r = Run { program: name.into(), args: vec!["5".into()], cwd: None };
        let stops = BTreeMap::from([(name.to_string(), vec![2])]);
        let s = Session::start(&a, d, &r, stops, || {}).await.unwrap();
        let n = until(&s, stopped).await;
        assert_eq!((n.frames[0].line, n.frames[0].rel.as_deref()), (2, Some(name)), "{n:?}");
        assert_eq!(n.stops[name], [(2, true)]);
        let l: Vec<&Var> = n.inside.values().flatten().collect();
        assert!(l.iter().any(|v| v.name == "a" && v.value == "5"), "{l:?}");
        let list = l.iter().find(|v| v.name == "قائمة").unwrap();
        s.open(list.more).await;
        assert!(s.now().inside[&list.more].iter().any(|v| v.value == "7"));
        assert_eq!(s.value("a * 3", Some(n.frames[0].id)).await.unwrap(), "15");
        assert!(s.value("nothing_here", Some(n.frames[0].id)).await.is_err());
        s.step(Step::Over).await.unwrap();
        let n = until(&s, stopped).await;
        assert_eq!(n.frames[0].line, 3);
        s.stops(name, &[]).await;
        s.step(Step::Go).await.unwrap();
        let n = until(&s, |n| matches!(n.stage, Stage::Ended(_))).await;
        assert_eq!(n.stage, Stage::Ended(Some(0)));
        assert!(n.said.iter().any(|(k, t)| k == "stdout" && t.contains("المجموع 12")), "{:?}", n.said);
        // one that is ended in the middle leaves nothing behind it
        let s = Session::start(&a, d, &r, BTreeMap::from([(name.to_string(), vec![2])]), || {}).await.unwrap();
        until(&s, stopped).await;
        s.end().await;
        assert!(s.ended());
    }
    #[tokio::test]
    async fn a_program_of_node_stops_where_he_asked() {
        let d = dir("dap مشروع js");
        a_run("javascript", "ب.js", "function go(a) {\n  const قائمة = [7];\n  const b = a + قائمة[0];\n  console.log('المجموع ' + b);\n}\ngo(Number(process.argv[2]));\n", &d).await;
        let _ = std::fs::remove_dir_all(d);
    }
    #[tokio::test]
    async fn a_program_of_python_stops_where_he_asked() {
        let d = dir("dap مشروع py");
        a_run("python", "ب.py", "def go(a):\n    قائمة = [7]\n    b = a + قائمة[0]\n    print('المجموع', b)\nimport sys\nsys.stdout.reconfigure(encoding='utf-8')\ngo(int(sys.argv[1]))\n", &d).await;
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn what_is_not_here_is_said() {
        let d = dir("dap no");
        assert_eq!(adapter_for("markdown", &d), Err(No::NotRun));
        if which("dlv").is_none() {
            assert!(matches!(adapter_for("go", &d), Err(No::None(c)) if c.contains("dlv")));
        }
        std::fs::remove_dir_all(d).unwrap();
    }
}
