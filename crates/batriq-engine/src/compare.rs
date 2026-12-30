//! Whole pieces of work, step by step, beside how they went when they were last recorded. What the members answer comes from the first version's
//! own records of December 2026. How the team goes on was recorded again on 26 December 2026, when it began to work on purpose in another way than
//! the first one: see DECISIONS.md. A step that goes otherwise was changed, and has to have been meant.
//! `NOW="a folder"` writes how every step goes now, for `scripts/record.py`.
//! `SHOW="3 7"` writes every message and state of these to `.test-data/rooms/rust`.
use crate::*;
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD as B64;
use batriq_core::project::safe_name;
use regex::{Captures, Regex};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering};

const NAMES: [&str; 8] = [
    "index.html",
    "style.css",
    "app.js",
    "docs/report.md",
    "data.json",
    "about.html",
    "assets/hero.png",
    "icons/cart.png",
];
const TIMES: [&str; 7] = ["resumeAt", "startAt", "askUntil", "first", "opened", "until", "seen"];

fn re(s: &str) -> Regex {
    Regex::new(s).unwrap()
}
fn top(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(p)
}
fn mark(s: &str) -> String {
    Sha256::digest(s.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect()
}

// ---- the same thing said in one way ----
fn plain(s: &str) -> String {
    static WHEN: LazyLock<Regex> = LazyLock::new(|| {
        re(r"(الأحد|الاثنين|الثلاثاء|الأربعاء|الخميس|الجمعة|السبت)[^\n]{0,24}?[0-9]{1,2}:[0-9]{2}[\s\u{202f}\u{a0}]*[صم]")
    });
    static AT: LazyLock<Regex> = LazyLock::new(|| re(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:.]+Z"));
    static MS: LazyLock<Regex> = LazyLock::new(|| re(r"(?-u:\b)1[789][0-9]{11}(?-u:\b)"));
    static FAULT: LazyLock<Regex> = LazyLock::new(|| re(r#"(خطأ في كتابة الكود داخل [^:\n"]+: )(?:\\"|[^\n"\\])*"#));
    let s = WHEN.replace_all(s, "<when>");
    let s = AT.replace_all(&s, "<at>");
    let s = FAULT.replace_all(&s, "$1<fault>"); // each reads the code with its own parser, and says it in its own words
    MS.replace_all(&s, "<ms>").into_owned()
}
fn ids(s: &str) -> String {
    static ID: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?-u:\b)[0-9a-f]{8}(-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})?(?-u:\b)"));
    let mut known: HashMap<String, usize> = HashMap::new();
    ID.replace_all(s, |c: &Captures| {
        let n = known.len() + 1;
        let n = *known.entry(c[0][..8].to_string()).or_insert(n);
        format!("<{n}{}>", if c[0].len() > 8 { "" } else { "s" })
    })
    .into_owned()
}
/// Without what says nothing, and with its keys in order.
fn lean(v: &Value, k: &str) -> Value {
    match v {
        Value::Number(_) if ["ms", "v", "size", "first", "words", "take"].contains(&k) => Value::Null,
        Value::Bool(_) if k == "criticSet" => Value::Null,
        Value::Number(n) if TIMES.contains(&k) && n.as_f64().is_some_and(|n| n > 1e9) => 1.into(),
        Value::Number(n) => match n.as_f64().map(|x| (x * 1e6).round() / 1e6) {
            Some(x) if x.fract() == 0.0 => (x as i64).into(),
            Some(x) => x.into(),
            None => v.clone(),
        },
        Value::Array(l) => l.iter().map(|x| lean(x, "")).collect(),
        Value::Object(o) => {
            // the first version kept what a trial made aside, and did not keep what a task had stopped for before,
            // nor the trials before the last, nor points of a project to go back to and what was done with his permission
            let own = |k: &str| {
                k == "made" && o.get("kind").is_some_and(|k| k == "try")
                    || k == "was" && o.contains_key("status")
                    || ["points", "log"].contains(&k) && o.contains_key("team")
                    || k == "trials" && o.contains_key("goals")
                    || k == "base" && o.contains_key("file")
                    // and which models wrote a goal, that he named its author himself, and the net's carried-files trace
                    || ["models", "named"].contains(&k) && o.contains_key("title") && !o.contains_key("team")
                    || k == "gave" && o.get(k).is_some_and(Value::is_array)
            };
            let mut l: Vec<(&String, Value)> = o.iter().filter(|x| !own(x.0)).map(|(k, v)| (k, lean(v, k))).collect();
            l.sort_by(|a, b| a.0.cmp(b.0));
            let says = |v: &Value| match v {
                Value::Null | Value::Bool(false) => false,
                Value::String(s) => !s.is_empty(),
                Value::Number(n) => n.as_f64() != Some(0.0),
                Value::Array(l) => !l.is_empty(),
                Value::Object(o) => !o.is_empty(),
                _ => true,
            };
            Value::Object(l.into_iter().filter(|x| says(&x.1)).map(|(k, v)| (k.clone(), v)).collect())
        }
        v => v.clone(),
    }
}
fn flat(v: &Value, dir: &str, pretty: bool) -> String {
    let v = lean(v, "");
    let text = if pretty {
        let mut out = vec![];
        let f = serde_json::ser::PrettyFormatter::with_indent(b" ");
        v.serialize(&mut serde_json::Serializer::with_formatter(&mut out, f)).unwrap();
        String::from_utf8(out).unwrap()
    } else {
        v.to_string()
    };
    let dir = dir.replace('\\', "\\\\");
    ids(&plain(&text.replace(&dir, "<root>").replace(&dir.to_lowercase(), "<root>")))
}
fn said(s: &str, dir: &str) -> String {
    ids(&plain(&s.replace(dir, "<root>").replace(&dir.to_lowercase(), "<root>")))
}
fn tree(d: &Path, at: &str, out: &mut Vec<Value>) {
    let Ok(l) = std::fs::read_dir(d) else { return };
    let mut l: Vec<_> = l.flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect();
    l.sort();
    for (name, p) in l {
        if p.is_dir() {
            tree(&p, &format!("{at}{name}/"), out);
        } else {
            let b = B64.encode(std::fs::read(&p).unwrap());
            out.push(json!([format!("{at}{name}"), &b[..b.len().min(4000)]]));
        }
    }
}

// ---- the outside, made up the same way ----
fn png() -> Vec<u8> {
    [&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a][..], &[7; 20]].concat()
}
fn jpg() -> Vec<u8> {
    [&[0xff, 0xd8, 0xff, 0xe0][..], &[9; 21]].concat()
}
fn source(mut f: Fact) -> Fact {
    let u = f.url.clone();
    f.state = if u.contains("dead") {
        "dead"
    } else if u.contains("shut") {
        "closed"
    } else if u.contains("open") {
        "open"
    } else {
        "read"
    }
    .into();
    if !["dead", "closed"].contains(&f.state.as_str()) {
        f.title = format!("صفحة {}", u.len());
    }
    f
}
fn cites(text: &str, had: &[Cite]) -> Vec<Cite> {
    static DOI: LazyLock<Regex> = LazyLock::new(|| re(r"10\.1000/([A-Za-z0-9_]+)\.[0-9]"));
    let one = |id: &str| {
        if let Some(c) = had.iter().find(|c| c.id == id && c.state != "unknown") {
            return c.clone();
        }
        let mut c = Cite { id: id.into(), kind: "DOI".into(), state: "found".into(), ..Default::default() };
        if id.contains("good") {
            (c.title, c.who, c.year) = ("header button color price".into(), "x".into(), Some(2020));
        } else if id.contains("gone") {
            c.taken = true;
        } else {
            c.state = if id.contains("none") { "none" } else { "unknown" }.into();
        }
        c
    };
    unique(DOI.find_iter(text).map(|m| m.as_str().to_string())).iter().map(|id| one(id)).collect()
}

struct Open {
    kind: &'static str,
    turn: String,
    pages: usize,
    cwd: PathBuf,
}
struct Asked {
    kind: &'static str,
    member: Option<Who>,
    prompt: String,
    more: Value,
}
struct Play {
    s: Rooms,
    room: String,
    open: Vec<Open>,
    news: Vec<Asked>,
    settled: Option<UserError>,
    kinds: std::collections::BTreeMap<String, usize>,
}
impl Play {
    /// Everything that goes on by itself, until only members are waited for.
    fn rest(&mut self) {
        loop {
            let mut gone = vec![];
            loop {
                let l = self.s.take();
                if l.is_empty() {
                    break;
                }
                l.into_iter().for_each(|d| self.outside(d, &mut gone));
            }
            let (stopped, open) =
                std::mem::take(&mut self.open).into_iter().partition(|x: &Open| gone.contains(&x.turn));
            self.open = open;
            let stopped: Vec<Open> = stopped;
            if stopped.is_empty() {
                return;
            }
            for x in stopped {
                self.fail(&x, "أوقفته أنت.", Trouble::Stopped);
            }
        }
    }
    fn fail(&mut self, x: &Open, text: &str, kind: Trouble) {
        let e = Fail::new(text, kind);
        match x.kind {
            "ask" => self.s.asked(&x.turn, Err(e)),
            "draw" => self.s.painted(&x.turn, Err(e)),
            _ => self.s.tried(&x.turn, Err(e)),
        }
    }
    fn outside(&mut self, d: Do, gone: &mut Vec<String>) {
        match d {
            Do::Ask(j) => {
                *self.kinds.entry(format!("{:?}", j.kind)).or_default() += 1;
                let more = json!({ "images": j.images, "web": j.web, "full": j.full, "model": j.model, "effort": j.effort, "cwd": back(&j.cwd) });
                self.news.push(Asked { kind: "ask", member: j.member, prompt: j.prompt, more });
                self.open.push(Open { kind: "ask", turn: j.turn, pages: 0, cwd: j.cwd });
            }
            Do::Draw(j) => {
                let more = json!({ "reference": j.reference.as_deref().map(back) });
                self.news.push(Asked { kind: "draw", member: None, prompt: j.prompt, more });
                self.open.push(Open { kind: "draw", turn: j.turn, pages: 0, cwd: j.cwd });
            }
            Do::Try { turn, pages, coming, dev, .. } => {
                let coming: Vec<&str> = NAMES.into_iter().filter(|n| coming.iter().any(|c| c == n)).collect();
                let more = json!({ "pages": pages, "coming": coming, "dev": dev });
                self.news.push(Asked { kind: "try", member: None, prompt: String::new(), more });
                self.open.push(Open { kind: "try", turn, pages: pages.len(), cwd: PathBuf::new() });
            }
            Do::Fit { turn, bytes, size } => {
                let r = if bytes.len() % 2 == 1 {
                    Err("no".into())
                } else {
                    Ok(([png(), vec![1, 2]].concat(), if size.is_some() { 1.3 } else { 1.0 }))
                };
                self.s.sized(&turn, r);
            }
            Do::Sources { turn, facts } => self.s.opened_pages(&turn, facts.into_iter().map(source).collect()),
            Do::Reckon { turn, code, .. } => {
                let r = if code.contains("throw") {
                    Err("خطأ".into())
                } else {
                    Ok("# ناتج\nسطر محسوب كامل هنا".into())
                };
                self.s.reckoned(&turn, r);
            }
            Do::Tools { turn, .. } => self.s.tooled(&turn, vec![]),
            Do::Cites { turn, text, known } => self.s.looked_up(&turn, cites(&text, &known)),
            Do::Abort(id) => gone.push(id),
            Do::Settled { result, .. } => self.settled = result.err(),
            Do::After { .. }
            | Do::Index { .. }
            | Do::Test { .. }
            | Do::Walk { .. }
            | Do::Ship { .. }
            | Do::Ended { .. }
            | Do::Save(_)
            | Do::Changed(_)
            | Do::Busy(_) => {}
        }
    }
    fn room(&self) -> &Room {
        self.s.get(&self.room).unwrap()
    }
    /// A task that says it is running while nobody works on it, nobody is asked, and no time is waited for.
    fn stands(&self) -> Option<String> {
        self.s.rooms.values().find_map(|r| {
            let t = r.tasks.iter().find(|t| t.status == TaskState::Running)?;
            let quiet = r.turn.is_none() && r.side.is_empty() && r.waiting.is_empty() && self.open.is_empty();
            let waits = crate::desk::asking(r, t) || t.study.as_ref().is_some_and(|s| s.first.is_some());
            let goals: Vec<String> = t.goals.iter().map(|g| format!("{:?} {:?} {}", g.what, g.status, g.why)).collect();
            (quiet && !waits).then(|| format!("{} {goals:?}", t.why))
        })
    }
    fn act(&mut self, x: &Value) -> Told<()> {
        let id = self.room.clone();
        let text = x["text"].as_str().unwrap_or("").to_string();
        let on = x["on"] == true;
        let waits = |p: &Play| p.room().waiting[x["w"].as_u64().unwrap() as usize].id.clone();
        match x["do"].as_str().unwrap() {
            "task" => {
                let new = NewTask {
                    text,
                    preview: x["preview"] == true,
                    solo: x["solo"] == true,
                    contest: x["contest"] == true,
                    ..Default::default()
                };
                self.s.add_task(&id, new)
            }
            "send" => self.s.send(&id, &text, &members(&x["to"]), None),
            "team" => self.s.set_team(&id, &members(&x["team"])),
            "auto" => self.s.set_auto(&id, on, 0),
            "forget" => {
                let m = self.room().messages[x["m"].as_u64().unwrap() as usize].id.clone();
                self.s.forget(&id, &m)
            }
            "undo" => self.s.undo(&id, x["file"].as_str().unwrap()),
            "back" => self.s.back(&id),
            "try" => self.s.try_now(&id),
            "skip" => self.s.skip(&id, &waits(self)),
            "hand" => self.s.hand(&id, &waits(self)),
            "reroute" => {
                self.s.reroute(&id, &waits(self), x["why"].as_str().unwrap());
                Ok(())
            }
            "retry" => {
                let q = self.room().turn.as_ref().unwrap().id.clone();
                self.s.retry(&id, &q, x["via"] == true)
            }
            "again" => {
                self.room = self.s.again(&id)?;
                Ok(())
            }
            "limit" => self.s.limit(&id, &text, &serde_json::from_value::<Vec<String>>(x["files"].clone()).unwrap()),
            "reply" => self.s.reply(&id, &waits(self), &text),
            "image" => self.s.image(&id, &waits(self), if x["jpg"] == true { jpg() } else { png() }),
            "pass" => {
                self.s.blocked.clear();
                for r in self.s.rooms.values_mut() {
                    for t in &mut r.tasks {
                        for at in [&mut t.resume_at, &mut t.ask_until, &mut t.study.get_or_insert_default().first] {
                            if at.is_some() {
                                *at = Some(1);
                            }
                        }
                        if t.study.as_ref().is_some_and(|s| *s == Default::default()) {
                            t.study = None;
                        }
                    }
                    r.waiting.iter_mut().for_each(|q| q.since = "2026-01-01T00:00:00.000Z".into());
                }
                self.s.wake();
                Ok(())
            }
            "act" => self.task(&id, x, text),
            "answer" => {
                self.answer(x, text);
                Ok(())
            }
            other => panic!("{other}"),
        }
    }
    fn task(&mut self, id: &str, x: &Value, text: String) -> Told<()> {
        let t = &self.room().tasks[x["t"].as_u64().unwrap() as usize];
        let goal = x["g"].as_u64().map_or("x".into(), |g| t.goals[g as usize].id.clone());
        let tid = t.id.clone();
        let act = match x["action"].as_str().unwrap() {
            "edit" => TaskAct::Edit(text),
            "remove" => TaskAct::Remove,
            "stop" => TaskAct::Stop,
            "resume" => TaskAct::Resume,
            "approve" => TaskAct::Approve,
            "cancel" => TaskAct::Cancel,
            "tried" => TaskAct::Tried,
            "recheck" => TaskAct::Recheck,
            "solo" => TaskAct::Solo,
            "together" => TaskAct::Together,
            "answer" => TaskAct::Answer(serde_json::from_value(x["picks"].clone()).unwrap()),
            "choose" => TaskAct::Choose(goal),
            "assign" => TaskAct::Assign { goal, member: Who::read(x["member"].as_str().unwrap()).unwrap() },
            "accept" => TaskAct::Accept(goal),
            "retry" => TaskAct::Retry { goal, note: x["note"].as_str().unwrap().into() },
            other => panic!("{other}"),
        };
        self.s.act(id, &tid, act)
    }
    fn answer(&mut self, x: &Value, text: String) {
        let o = self.open.remove(x["at"].as_u64().unwrap() as usize);
        for w in x["writes"].as_array().into_iter().flatten() {
            assert!(o.cwd.starts_with(std::env::temp_dir()), "nothing is written outside the made-up project");
            let p = o.cwd.join(w[0].as_str().unwrap());
            match w[1].as_str() {
                Some(b) => write(&p, b.as_bytes()).unwrap(),
                None => delete(&p).unwrap(),
            }
        }
        if let Some(l) = x["line"].as_str() {
            self.s.line(&o.turn, l);
        }
        if o.kind == "try" {
            let r = &x["trial"];
            if r["fail"] == true {
                return self.fail(&o, "x", Trouble::Other);
            }
            let mut r = r.clone();
            let shot = r.as_object_mut().unwrap().shift_remove("shots").map(|_| ("phone".to_string(), vec![0, 1, 2]));
            assert!(shot.is_none() || r["pages"] == o.pages);
            let trial = serde_json::from_value(r).unwrap();
            self.s.tried(&o.turn, Ok(Seen { trial, shots: shot.into_iter().collect(), marks: None }));
        } else if let Some(why) = x["fail"][1].as_str() {
            let kind = match x["fail"][0].as_str().unwrap() {
                "limit" => Trouble::Limit,
                "slow" => Trouble::Slow,
                _ => Trouble::Other,
            };
            self.fail(&o, why, kind);
        } else if o.kind == "draw" {
            self.s.painted(&o.turn, Ok(if x["jpg"] == true { jpg() } else { png() }));
        } else {
            let spent = Some(&x["spent"]).filter(|v| v.is_object()).map(|v| serde_json::from_value(v.clone()).unwrap());
            self.s.asked(&o.turn, Ok(Reply { text, windows: vec![], spent }));
        }
    }
    fn state(&self, root: &Path) -> Value {
        let files: Vec<Value> = self
            .s
            .rooms
            .values()
            .map(|r| {
                let d = r.folder.as_ref().map_or_else(|| root.join("rooms").join(&r.id).join("output"), PathBuf::from);
                let mut l = vec![];
                tree(&d, "", &mut l);
                l.into()
            })
            .collect();
        json!({ "rooms": self.s.rooms.values().collect::<Vec<_>>(), "removed": self.s.removed, "files": files })
    }
}
fn back(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\")
}
fn members(v: &Value) -> Vec<Who> {
    serde_json::from_value(v.clone()).unwrap()
}

const CLASH: &str = "clash";
/// How many steps went the same way, and what the first difference was.
fn play(c: &Value, show: Option<&Path>) -> (usize, Option<String>, std::collections::BTreeMap<String, usize>) {
    let base = batriq_core::project::real(&std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join(format!("mjr-{}", fresh()));
    let (root, place) = (dir.join("data"), dir.join("project"));
    std::fs::create_dir_all(&root).unwrap();
    if let Some(files) = c["files"].as_object() {
        std::fs::create_dir_all(&place).unwrap();
        for (f, b) in files {
            assert!(safe_name(f).is_some());
            write(&place.join(f), b.as_str().unwrap().as_bytes()).unwrap();
        }
    }
    let shelf = if c["shelf"] == true {
        Shelf::new(root.join("shelf"), Some(top("../../seed").into()), &Value::Null)
    } else {
        Shelf::default()
    };
    let can = &c["can"];
    let can = Can {
        tests: false,
        try_pages: can["tryPages"] == true,
        fit: can["fit"] == true,
        source: can["source"] == true,
        reckon: can["reckon"] == true,
        cites: can["cites"] == true,
        node: None,
    };
    let mut s = Rooms::new(root.clone(), Saved { settings: c["set"].clone(), shelf, ..Default::default() }, can);
    s.waits.retry = 0; // the first version asked again at once
    s.models.insert(
        Who::Claude,
        serde_json::from_value(json!([{ "id": "opus", "name": "Opus" }, { "id": "haiku", "name": "Haiku" }])).unwrap(),
    );
    for (m, l) in c["usage"].as_object().unwrap() {
        let mut l = l.clone();
        for w in l.as_array_mut().unwrap() {
            w["resets"] = (now_ms() + 3_600_000 * w["resets"].as_i64().unwrap()).into();
        }
        s.usage.insert(Who::read(m).unwrap(), serde_json::from_value(l).unwrap());
    }
    let mut p = Play { s, room: String::new(), open: vec![], news: vec![], settled: None, kinds: Default::default() };
    let (at, mut same, mut wrong) = (dir.to_string_lossy().into_owned(), 0, None);
    for (n, x) in c["steps"].as_array().unwrap().iter().enumerate() {
        p.settled = None;
        let told = if x["do"] == "create" {
            let folder = (x["folder"] == true).then(|| place.to_string_lossy().into_owned());
            let title = if folder.is_some() { "مشروع" } else { "بدون مجلد" };
            p.s.create(NewRoom { title: title.into(), team: members(&x["team"]), folder, again: false })
                .map(|id| p.room = id)
        } else {
            p.act(x)
        };
        p.rest();
        // two wrote one file from the same beginning: the first version wrote over one of them without a word, this one
        // stops and asks, so from here on it goes its own way
        if show.is_none() && p.s.rooms.values().any(|r| !r.clashes.is_empty()) {
            p.kinds.insert(CLASH.into(), 1);
            break;
        }
        let err = told.err().or(p.settled.take()).map(|e| e.text);
        let state = flat(&p.state(&root), &at, show.is_some());
        let sk = &p.s.skills;
        let uses: Vec<Value> = sk.skills.iter().map(|s| json!(s.uses)).collect();
        let learned = flat(&json!({ "past": sk.past, "proposals": sk.proposals, "uses": uses }), &at, show.is_some());
        let news: Vec<(Asked, String, String)> = std::mem::take(&mut p.news)
            .into_iter()
            .map(|a| {
                let (text, more) = (said(&a.prompt, &at), flat(&a.more, &at, false));
                (a, text, more)
            })
            .collect();
        if let Some(d) = show {
            let put = |k: &str, t: &str| std::fs::write(d.join(format!("{n:03}-{k}")), t).unwrap();
            put(
                "state.txt",
                &format!(
                    "{} {} {}\n{state}",
                    x["do"].as_str().unwrap(),
                    x["action"].as_str().unwrap_or(""),
                    err.as_deref().unwrap_or("")
                ),
            );
            put("learned.txt", &learned);
            for (i, (a, text, more)) in news.iter().enumerate() {
                put(&format!("ask{i}.txt"), &format!("{} {} {more}\n{text}", a.kind, a.member.map_or("null", Who::id)));
            }
        }
        let mut bad: Vec<String> = vec![];
        if err.as_deref() != x["err"].as_str() {
            bad.push(format!("refused: ours {err:?} theirs {}", x["err"]));
        }
        let theirs = x["asked"].as_array().unwrap();
        let who = |a: &Value| format!("{}:{}", a["kind"].as_str().unwrap(), a["member"].as_str().unwrap_or("-"));
        let ours: Vec<String> =
            news.iter().map(|(a, ..)| format!("{}:{}", a.kind, a.member.map_or("-", Who::id))).collect();
        if ours != theirs.iter().map(who).collect::<Vec<_>>() {
            bad.push(format!("asked: ours {ours:?} theirs {:?}", theirs.iter().map(who).collect::<Vec<_>>()));
        } else if show.is_none() {
            for (i, (a, (_, text, more))) in theirs.iter().zip(&news).enumerate() {
                if a["prompt"] != mark(text) {
                    bad.push(format!("words {i} to {}", ours[i]));
                }
                if a["more"] != mark(more) {
                    bad.push(format!("how {i} for {}", ours[i]));
                }
            }
        }
        if show.is_none() {
            if x["state"] != mark(&state) {
                bad.push("state".into());
            }
            if x["learned"] != mark(&learned) {
                bad.push("learned".into());
            }
        }
        if let Some(why) = p.stands() {
            wrong = Some(format!("step {n} {}: nobody works and nothing is waited for: {why}", x["do"]));
            break;
        }
        if let Some(d) = std::env::var_os("NOW") {
            // everything as it is now, beside what was recorded: for a change that was meant
            let asked: Vec<Value> = news
                .iter()
                .map(|(a, text, more)| json!({ "kind": a.kind, "member": a.member.map(Who::id), "prompt": mark(text), "more": mark(more) }))
                .collect();
            let now = json!({ "n": c["n"], "step": n, "do": x["do"], "bad": bad, "err": err, "asked": asked, "state": mark(&state), "learned": mark(&learned) });
            use std::io::Write;
            let at = PathBuf::from(d).join(format!("{}.jsonl", c["n"]));
            let mut f = std::fs::File::options().create(true).append(true).open(at).unwrap();
            writeln!(f, "{now}").unwrap();
            same += 1;
            continue;
        }
        if !bad.is_empty() && wrong.is_none() {
            wrong = Some(format!("step {n} {}{}: {}", x["do"], x["action"].as_str().unwrap_or(""), bad.join(" | ")));
            if show.is_none() {
                break;
            }
        }
        same += usize::from(wrong.is_none());
    }
    let _ = std::fs::remove_dir_all(&dir);
    (same, wrong, p.kinds)
}

#[test]
fn same_as_the_first() {
    let mut text = String::new();
    let f = std::fs::File::open(top("tests/golden/rooms.json.gz")).unwrap();
    flate2::read::GzDecoder::new(f).read_to_string(&mut text).unwrap();
    let all: Vec<Value> = serde_json::from_str(&text).unwrap();
    if let Ok(l) = std::env::var("SHOW") {
        for n in l.split(' ') {
            let d = top("../../.test-data/rooms/rust").join(n);
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            play(&all[n.parse::<usize>().unwrap()], Some(&d));
        }
        return;
    }
    let next = AtomicUsize::new(0);
    let work = || {
        let mut out = vec![];
        while let Some(c) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
            let n = c["n"].as_u64().unwrap();
            let r =
                std::panic::catch_unwind(|| play(c, None)).unwrap_or((0, Some("it broke".into()), Default::default()));
            out.push((n, r));
        }
        out
    };
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).max(2);
    let mut l = std::thread::scope(|s| {
        let l: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        l.into_iter().flat_map(|t| t.join().unwrap()).collect::<Vec<_>>()
    });
    l.sort_by_key(|x| x.0);
    let steps: usize = all.iter().map(|c| c["steps"].as_array().unwrap().len()).sum();
    let same: usize = l.iter().map(|x| x.1.0).sum();
    let bad: Vec<String> = l.iter().filter_map(|(n, r)| Some(format!("{n}: {}", r.1.as_ref()?))).collect();
    let mut kinds: std::collections::BTreeMap<&str, usize> = Default::default();
    l.iter().flat_map(|x| &x.1.2).for_each(|(k, n)| *kinds.entry(k).or_default() += n);
    println!("{same} of {steps} steps in {} pieces of work, asked for {kinds:?}", all.len());
    let clashes = kinds.get(CLASH).copied().unwrap_or(0);
    assert!(clashes <= 3, "{clashes} pieces of work end with two sides of a file, and three are known");
    assert!(bad.is_empty(), "{} of {} differ\n{}", bad.len(), all.len(), bad.join("\n"));
}
