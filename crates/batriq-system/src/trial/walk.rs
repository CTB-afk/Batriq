//! What is handed over, tried line by line by the app itself. A page is walked in the hidden browser, each line as somebody new; a program
//! is run on a copy of the project, with the account of its owner and no walls around it, so only when he allowed that; a paper is opened
//! and printed. Nothing of the project is changed, and what is written down is what was really seen.
use super::*;
use crate::office;
use crate::run::{Cut, LOCAL_ONLY, Scratch, Way, command, exec, exec_with, start};
use crate::suites::{LEFT, copy, tool};
use crate::win::Job;
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use batriq_core::drive::{Line, Move, steps};
use batriq_core::text::trim;
use batriq_core::{keep, secrets};

const WALK: &str = include_str!("../page/walk.js");
/// How long a program may take, and how long a page may take to show what is waited for.
const RUN: Duration = Duration::from_secs(30);
/// What has to be built first may take longer, and a service this long to answer its first call.
const BUILD: Duration = Duration::from_secs(180);
const QUIET_ENV: [(&str, &str); 10] = [
    LOCAL_ONLY,
    ("GOPROXY", "off"),
    ("CARGO_NET_OFFLINE", "true"),
    ("CI", "1"),
    ("NO_COLOR", "1"),
    ("PYTHONIOENCODING", "utf-8"),
    ("PYTHONUTF8", "1"),
    ("PYTHONDONTWRITEBYTECODE", "1"),
    ("DOTNET_CLI_TELEMETRY_OPTOUT", "1"),
    ("DOTNET_NOLOGO", "1"),
];
const SHOW: u64 = 4000;

pub struct Walks {
    pub root: PathBuf,
    pub list: Vec<Line>,
    /// The page it begins at when a line names none.
    pub page: Option<String>,
    pub coming: Vec<String>,
    pub dev: Option<String>,
    /// He lets what they made run on this computer.
    pub run: bool,
    pub stop: CancellationToken,
    pub limit: Duration,
}
#[derive(Debug, Clone, Default)]
pub struct WalkedAll {
    pub list: Vec<Line>,
    /// How a page looked at the end of a line.
    pub shots: Vec<(u32, Vec<u8>)>,
}
enum End {
    Good,
    /// What went wrong, in words.
    Bad(String),
    /// It could not be tried, and why.
    Idle(String),
}
type Step = Result<(), End>;
fn bad(s: impl Into<String>) -> End {
    End::Bad(s.into())
}
fn idle(s: impl Into<String>) -> End {
    End::Idle(s.into())
}
impl From<BrowserError> for End {
    fn from(e: BrowserError) -> End {
        match e {
            BrowserError::Frozen(_) => bad("الصفحة تجمّدت."),
            e => idle(e.to_string()),
        }
    }
}
/// The same words however they were typed: marks, spaces and digits do not count.
fn flat(s: &str) -> String {
    let s: String = s
        .chars()
        .filter(|c| !matches!(c, '\u{64b}'..='\u{652}' | '\u{640}' | '\u{200e}' | '\u{200f}' | '\u{2066}'..='\u{2069}'))
        .map(|c| match c {
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            c => c,
        })
        .collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}
fn put(l: &mut Line, end: End) {
    let (state, why) = match end {
        End::Good => ("ok", String::new()),
        End::Bad(w) => ("bad", w),
        End::Idle(w) => ("idle", w),
    };
    (l.state, l.why) = (state.into(), secrets::hide(&short(&why, 400)).0);
}
fn at_step(m: &Move, e: End) -> End {
    let on = steps(std::slice::from_ref(m));
    match e {
        End::Bad(w) => bad(format!("عند «{on}»: {w}")),
        e => e,
    }
}
fn there(l: &Value) -> String {
    let l: Vec<String> =
        l.as_array().into_iter().flatten().filter_map(Value::as_str).map(|s| format!("«{}»", short(s, 30))).collect();
    if l.is_empty() { String::new() } else { format!(" الموجود: {}.", l.join("، ")) }
}

// ---- pages ----
struct Tab<'a> {
    b: &'a Browser,
    place: Arc<Place>,
    coming: Arc<BTreeSet<String>>,
    /// Everything of one line is in here, so that each begins as somebody new.
    of: String,
    seen: Arc<Mutex<Seen>>,
    name: String,
    hand: Option<(Hand, tokio::task::JoinHandle<()>)>,
}
impl Tab<'_> {
    async fn shut(&mut self) {
        if let Some((h, ear)) = self.hand.take() {
            ear.abort();
            h.page.close().await;
        }
    }
    /// The page from its start, with whatever was kept in it before.
    async fn open(&mut self) -> Answer<()> {
        self.shut().await;
        let mut events = self.b.events();
        let page = self.b.page_in(&self.of, ms(6000)).await?;
        let loaded = Arc::new(Notify::new());
        let w = Watch {
            place: self.place.clone(),
            seen: self.seen.clone(),
            page: page.clone(),
            name: self.name.clone(),
            on: Screen::Desktop,
            loaded: loaded.clone(),
            coming: self.coming.clone(),
        };
        let ear = tokio::spawn(async move {
            while let Some(m) = events.recv().await {
                w.hear(&m);
            }
        });
        let first = self.place.address(&self.name);
        let h = Hand { page: page.clone(), world: Value::Null, loaded, first, site: self.place.site.is_some() };
        let (h, _) = self.hand.insert((h, ear));
        dress(&page, Screen::Desktop).await?;
        h.open().await
    }
    async fn ask(&mut self, m: (&str, &str, &str)) -> Answer {
        let Some((h, _)) = &mut self.hand else { return Err(BrowserError::Gone) };
        let _ = h.enter().await?;
        h.run(&WALK.replace("ARGS", &json!([m.0, m.1, m.2]).to_string()), ms(6000)).await
    }
    fn page(&self) -> Answer<&Page> {
        self.hand.as_ref().map(|x| &x.0.page).ok_or(BrowserError::Gone)
    }
    async fn click(&mut self, at: &Value) -> Step {
        if at["off"] == true {
            return Err(bad("موجود لكنه مقفل."));
        }
        if at["covered"] == true {
            return Err(bad("مغطى بشيء آخر، فلا يصل إليه الضغط."));
        }
        let page = self.page()?;
        for kind in ["mouseMoved", "mousePressed", "mouseReleased"] {
            let moving = kind == "mouseMoved";
            let button = if moving { "none" } else { "left" };
            let p =
                json!({ "type": kind, "x": at["x"], "y": at["y"], "button": button, "clickCount": u8::from(!moving) });
            page.send("Input.dispatchMouseEvent", p).await?;
        }
        wait(250).await;
        Ok(())
    }
    /// Is it on the page, or in what the page said in a box of its own?
    async fn holds(&mut self, words: &str) -> Answer<bool> {
        let want = flat(words);
        if self.seen.lock().unwrap_or_else(PoisonError::into_inner).said.iter().any(|s| flat(s).contains(&want)) {
            return Ok(true);
        }
        // between two pages there is nothing to ask for a moment
        Ok(self.ask(("holds", words, "")).await.is_ok_and(|v| v["yes"] == true))
    }
    async fn step(&mut self, m: &Move) -> Step {
        let value = if m.with.is_empty() { &m.on } else { &m.with };
        match m.act.as_str() {
            "open" => {
                let name =
                    safe_name(value).filter(|f| has(&self.place.root, f)).ok_or_else(|| bad("الصفحة غير موجودة."))?;
                self.name = name;
                self.open().await?;
            }
            "reopen" => self.open().await?,
            "wait" => wait(1200).await,
            "press" | "fill" | "pick" => {
                let r = self.ask((&m.act, &m.on, &m.with)).await?;
                if !r["none"].is_null() || r.is_null() {
                    return Err(bad(format!("ما لقيناه في الصفحة.{}", there(&r["none"]))));
                }
                if r["shut"] == true {
                    return Err(bad("الخيار مقفل."));
                }
                if r["pick"] == true {
                    return Box::pin(self.step(&Move { act: "pick".into(), ..m.clone() })).await;
                }
                if r["type"] == true {
                    let page = self.page()?;
                    if m.with.is_empty() {
                        for kind in ["keyDown", "keyUp"] {
                            let k = json!({ "type": kind, "key": "Backspace", "code": "Backspace", "windowsVirtualKeyCode": 8 });
                            page.send("Input.dispatchKeyEvent", k).await?;
                        }
                    } else {
                        page.send("Input.insertText", json!({ "text": m.with })).await?;
                    }
                    self.ask(("blur", "", "")).await?;
                } else if r["done"] != true {
                    self.click(&r).await?;
                }
                wait(80).await;
            }
            "key" => {
                let (key, code, n) = key_of(value).ok_or_else(|| idle(format!("مفتاح ما نعرفه: {value}")))?;
                let page = self.page()?;
                for kind in ["keyDown", "keyUp"] {
                    let mut k = json!({ "type": kind, "key": key, "code": code, "windowsVirtualKeyCode": n });
                    if kind == "keyDown" && (key.chars().count() == 1 || key == "Enter") {
                        k["text"] = json!(if key == "Enter" { "\r" } else { &key });
                    }
                    page.send("Input.dispatchKeyEvent", k).await?;
                }
                wait(150).await;
            }
            "see" => {
                let until = Instant::now() + ms(SHOW);
                while !self.holds(value).await? {
                    if Instant::now() > until {
                        let now = self.ask(("text", "", "")).await.unwrap_or_default();
                        let now = short(now["text"].as_str().unwrap_or(""), 140);
                        return Err(bad(format!("ما ظهر. الظاهر الآن: «{now}»")));
                    }
                    wait(200).await;
                }
            }
            "not" => {
                wait(300).await;
                // words of a box that was shut are gone, so only the page is asked
                if self.ask(("holds", value, "")).await?["yes"] == true {
                    return Err(bad("ظهر، والمفروض ما يظهر."));
                }
            }
            x => return Err(idle(format!("خطوة ما تصلح لصفحة: {x}"))),
        }
        Ok(())
    }
}
fn key_of(s: &str) -> Option<(String, String, u32)> {
    let named = [
        ("Enter", 13),
        ("Escape", 27),
        ("Tab", 9),
        ("Backspace", 8),
        ("Delete", 46),
        ("ArrowLeft", 37),
        ("ArrowUp", 38),
        ("ArrowRight", 39),
        ("ArrowDown", 40),
        ("Home", 36),
        ("End", 35),
        ("PageUp", 33),
        ("PageDown", 34),
    ];
    if let Some((k, n)) =
        named.iter().find(|x| x.0.eq_ignore_ascii_case(s) || x.0.trim_start_matches("Arrow").eq_ignore_ascii_case(s))
    {
        return Some(((*k).into(), (*k).into(), *n));
    }
    if s.eq_ignore_ascii_case("space") || s == " " {
        return Some((" ".into(), "Space".into(), 32));
    }
    let c = s.chars().next().filter(|_| s.chars().count() == 1)?;
    let up = c.to_ascii_uppercase();
    let code = if up.is_ascii_digit() { format!("Digit{up}") } else { format!("Key{up}") };
    Some((c.to_string(), code, up as u32))
}

// ---- programs ----
/// The words of a command line. Quotes hold several together; there is no shell to read anything else in it.
pub fn args(s: &str) -> Vec<String> {
    let (mut out, mut now, mut quote, mut any): (Vec<String>, String, Option<char>, bool) =
        (vec![], String::new(), None, false);
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => (quote, any) = (Some(c), true),
            (None, c) if c.is_whitespace() => {
                if any || !now.is_empty() {
                    out.push(std::mem::take(&mut now));
                }
                any = false;
            }
            _ => now.push(c),
        }
    }
    if any || !now.is_empty() {
        out.push(now);
    }
    out
}
/// Every file and what is in it, to see that nothing changed.
fn marks(root: &Path) -> Vec<(String, String)> {
    fn go(at: &Path, name: &str, out: &mut Vec<(String, String)>) {
        for f in std::fs::read_dir(at).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            let rel = if name.is_empty() { n.clone() } else { format!("{name}/{n}") };
            match f.file_type() {
                Ok(t) if t.is_dir() && !LEFT.contains(&n.as_str()) => go(&f.path(), &rel, out),
                Ok(t) if t.is_file() => {
                    out.push((rel, std::fs::read(f.path()).map_or(String::new(), |b| keep::hex(&b))))
                }
                _ => {}
            }
        }
    }
    let mut out = vec![];
    go(root, "", &mut out);
    out.sort();
    out
}
struct Bench<'a> {
    at: &'a Path,
    stop: &'a CancellationToken,
    last: Option<(String, Vec<String>)>,
    code: Option<i32>,
    said: String,
    /// The service this line started, and the door it was given.
    up: Option<(tokio::process::Child, Job, u16)>,
}
impl Bench<'_> {
    /// How this file is run, and how long it may take.
    fn how(&self, file: &str) -> Result<(Vec<String>, Duration), End> {
        let name =
            safe_name(file).filter(|f| has(self.at, f)).ok_or_else(|| bad(format!("الملف {file} غير موجود.")))?;
        let words = |l: &[&str]| l.iter().map(|x| (*x).to_string()).collect::<Vec<_>>();
        let base = name.rsplit('/').next().unwrap_or(&name);
        let (cmd, what, more, limit) = match name.rsplit('.').next() {
            Some("py") => (tool("python"), "Python", words(&[&name]), RUN),
            Some("js" | "mjs" | "cjs") => {
                (crate::dev::node().map(|n| n.0.to_string_lossy().into_owned()), "Node.js", words(&[&name]), RUN)
            }
            // nothing is downloaded: what is not on this computer already makes the build fail, and it says so
            Some("toml") if base == "Cargo.toml" => {
                (tool("cargo"), "Rust", words(&["run", "-q", "--offline", "--manifest-path", &name, "--"]), BUILD)
            }
            Some("csproj" | "fsproj") => (tool("dotnet"), ".NET", words(&["run", "--project", &name, "--"]), BUILD),
            Some("go") => (tool("go"), "Go", words(&["run", &name]), BUILD),
            Some("java") => (tool("java"), "Java", words(&[&name]), BUILD),
            _ => {
                return Err(idle(format!("نشغّل ‎.py و‎.js و‎.go و‎.java وCargo.toml و‎.csproj فقط، وهذا {name}.")));
            }
        };
        let cmd = cmd.ok_or_else(|| idle(format!("{what} غير موجود على هذا الجهاز.")))?;
        Ok(([vec![cmd], more].concat(), limit))
    }
    fn inside(list: &[String]) -> Step {
        // its files are in the copy, and a walk has no business outside of it
        let out = |a: &&String| a.contains("..") || re!(r"^([a-z]:|[\\/])", "i").is(a);
        if let Some(a) = list.iter().find(out) {
            return Err(idle(format!("المسار {a} خارج النسخة، فما شغّلناه.")));
        }
        Ok(())
    }
    async fn go(&mut self, file: &str, list: &[String]) -> Step {
        let (cmd, limit) = self.how(file)?;
        Self::inside(list)?;
        let way = Way { cwd: Some(self.at), limit, stop: self.stop.clone(), ..Default::default() };
        let r = exec_with(&cmd, list, way, &QUIET_ENV).await;
        if r.why == Some(Cut::Late) {
            return Err(bad(format!("ما انتهى خلال {} ثانية، فأوقفناه.", limit.as_secs())));
        }
        self.code = r.code;
        self.said = format!("{}\n{}", r.out, r.err).replace(&*self.at.to_string_lossy(), "");
        Ok(())
    }
    /// Starts a service of theirs on this computer alone, at a door nobody else has. It is told which in PORT.
    async fn serve(&mut self, file: &str, list: &[String]) -> Step {
        let (cmd, limit) = self.how(file)?;
        Self::inside(list)?;
        self.shut().await;
        let free = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.and_then(|l| l.local_addr());
        let port = free.map_err(|e| idle(e.to_string()))?.port();
        let log = self.at.join(".batriq-service.log");
        let out = std::fs::File::create(&log).and_then(|f| Ok((f.try_clone()?, f))).map_err(|e| idle(e.to_string()))?;
        let list: Vec<String> = list.iter().map(|a| a.replace("PORT", &port.to_string())).collect();
        let mut c = command(&cmd, &list);
        c.current_dir(self.at).envs(QUIET_ENV).env("PORT", port.to_string()).env("HOST", "127.0.0.1");
        c.env("ASPNETCORE_URLS", format!("http://127.0.0.1:{port}"));
        c.stdin(std::process::Stdio::null()).stdout(out.0).stderr(out.1);
        let (mut child, job) = start(&mut c).map_err(|e| idle(e.to_string()))?;
        let until = Instant::now() + limit;
        loop {
            let fell = child.try_wait().ok().flatten().is_some();
            if fell || Instant::now() > until || self.stop.is_cancelled() {
                job.kill();
                let _ = child.wait().await;
                let said = String::from_utf8_lossy(&std::fs::read(&log).unwrap_or_default()).into_owned();
                let said = last(&said.replace(&*self.at.to_string_lossy(), ""));
                let why = if fell {
                    "الخدمة توقفت قبل ما ترد"
                } else {
                    "الخدمة ما فتحت المنفذ المعطى لها في PORT"
                };
                return Err(bad(format!("{why}. {said}")));
            }
            if tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
                break;
            }
            wait(120).await;
        }
        self.up = Some((child, job, port));
        Ok(())
    }
    async fn shut(&mut self) {
        if let Some((mut child, job, _)) = self.up.take() {
            job.kill();
            let _ = tokio::time::timeout(Duration::from_secs(4), child.wait()).await;
        }
    }
    /// Asks it as a client of its own would: «POST /items», lines of headers when there are any, an empty line, and what is sent.
    async fn call(&mut self, what: &str, with: &str) -> Step {
        let Some((_, _, port)) = &self.up else { return Err(idle("ما فيه خدمة شغالة قبلها.")) };
        let (how, path) = what.trim().split_once(' ').unwrap_or(("GET", what.trim()));
        let how = reqwest::Method::from_bytes(how.to_uppercase().as_bytes()).map_err(|_| idle("طلب ما نعرفه."))?;
        let path = path.trim();
        if !path.starts_with('/') || path.starts_with("//") {
            return Err(idle(format!("العنوان لازم يبدأ بـ /، وهذا {path}.")));
        }
        let http = reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none());
        let http = http.timeout(Duration::from_secs(15)).build().map_err(|e| idle(e.to_string()))?;
        let mut q = http.request(how, format!("http://127.0.0.1:{port}{path}"));
        let named = |l: &str| re!(r"^[A-Za-z][A-Za-z0-9-]*:\s?\S").is(l);
        let (heads, body) = match with.split_once("\n\n") {
            Some((h, b)) if h.lines().all(named) => (h, b),
            _ if !with.is_empty() && with.lines().all(named) => (with, ""),
            _ => ("", with),
        };
        for (k, v) in heads.lines().filter_map(|l| l.split_once(':')) {
            q = q.header(k.trim(), v.trim());
        }
        if !body.is_empty() {
            if !heads.to_lowercase().contains("content-type:") {
                let json = body.trim_start().starts_with(['{', '[', '"']);
                q = q.header("content-type", if json { "application/json" } else { "text/plain; charset=utf-8" });
            }
            q = q.body(body.to_string());
        }
        let mut r = q.send().await.map_err(|e| {
            bad(if e.is_timeout() {
                "الخدمة ما ردت خلال 15 ثانية."
            } else {
                "الخدمة قطعت الاتصال وما ردت."
            })
        })?;
        self.code = Some(r.status().as_u16().into());
        let mut b = vec![];
        while let Ok(Some(part)) = r.chunk().await {
            b.extend_from_slice(&part);
            if b.len() > 2_000_000 {
                break;
            }
        }
        self.said = String::from_utf8_lossy(&b).into_owned();
        Ok(())
    }
    async fn step(&mut self, m: &Move) -> Step {
        let value = if m.with.is_empty() { &m.on } else { &m.with };
        match m.act.as_str() {
            "serve" => self.serve(&m.on, &args(&m.with)).await?,
            "ask" => self.call(&m.on, &m.with).await?,
            "same" if m.on.is_empty() => same(&self.said, &m.with)?,
            "write" => {
                let f = safe_name(&m.on).ok_or_else(|| idle("اسم ملف التجربة ما يصلح."))?;
                let to = self.at.join(&f);
                let made =
                    to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&to, &m.with));
                made.map_err(|e| idle(e.to_string()))?;
            }
            "run" => {
                let list = args(&m.with);
                self.last = Some((m.on.clone(), list.clone()));
                self.go(&m.on, &list).await?;
            }
            "code" => {
                let code = self.code.ok_or_else(|| bad("ما رجع رمز."))?;
                let ok = match value.strip_prefix('!') {
                    Some(n) => n.trim().parse::<i32>().is_ok_and(|n| n != code),
                    None => value.trim().parse::<i32>().is_ok_and(|n| n == code),
                };
                if !ok {
                    return Err(bad(format!("رجع {code}. {}", last(&self.said))));
                }
            }
            "says" if !flat(&self.said).contains(&flat(value)) => {
                return Err(bad(format!("كتب: {}", last(&self.said))));
            }
            "quiet" if flat(&self.said).contains(&flat(value)) => return Err(bad("كتبه، والمفروض ما يكتبه.")),
            "says" | "quiet" => {}
            "twice" => {
                let (file, list) = self.last.clone().ok_or_else(|| idle("ما فيه أمر قبلها نعيده."))?;
                let (code, said, was) = (self.code, self.said.clone(), marks(self.at));
                self.go(&file, &list).await?;
                if self.code != code {
                    return Err(bad(format!(
                        "المرة الثانية رجع {}.",
                        self.code.map_or("بلا رمز".into(), |c| c.to_string())
                    )));
                }
                let now = marks(self.at);
                if let Some(x) = now.iter().find(|x| !was.contains(x)) {
                    return Err(bad(format!("تغيّر {} في المرة الثانية.", x.0)));
                }
                if said != self.said {
                    return Err(bad(format!("اختلف كلامه: {}", last(&self.said))));
                }
            }
            _ => paper(self.at, m)?,
        }
        Ok(())
    }
}
fn last(s: &str) -> String {
    let l: Vec<&str> = s.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    // a long trace ends with where it was, and what happened stands above it
    let what = l.iter().rev().take(40).find(|x| re!(r"^(\w+)?(error|exception|panicked)\b[^/]*:", "i").is(x));
    match (l.is_empty(), what) {
        (true, _) => "بلا كلام.".into(),
        (_, Some(x)) if !l[l.len().saturating_sub(3)..].contains(x) => short(x, 220),
        _ => short(&l[l.len().saturating_sub(3)..].join(" / "), 220),
    }
}

// ---- files ----
/// The same data, however its spaces and lines were written.
fn same(is: &str, want: &str) -> Step {
    let j = |s: &str| serde_json::from_str::<Value>(s).ok();
    let lines = |s: &str| {
        s.trim_start_matches('\u{feff}').lines().map(str::trim_end).collect::<Vec<_>>().join("\n").trim().to_string()
    };
    let same = match (j(is), j(want)) {
        (Some(a), Some(b)) => a == b,
        _ => lines(is) == lines(want),
    };
    if same { Ok(()) } else { Err(bad(format!("المحتوى مختلف: {}", short(&flat(is), 160)))) }
}
/// Titles in their order: level and words.
fn titles(file: &str, text: &str) -> Vec<(u32, String)> {
    if re!(r"\.html?$", "i").is(file) {
        let all = re!(r"<h([1-6])\b[^>]*>([\s\S]*?)<\/h\1>", "i");
        return all
            .find_iter(text)
            .filter_map(|m| {
                let of = |i: usize| m.group(i).map_or("", |r| &text[r]);
                Some((of(1).parse().ok()?, trim(&re!("<[^>]*>").swap(of(2), " ")).to_string()))
            })
            .collect();
    }
    let mut code = false;
    let one = |l: &str| {
        code ^= l.trim_start().starts_with("```");
        let n = l.chars().take_while(|c| *c == '#').count();
        (!code && (1..=6).contains(&n) && l[n..].starts_with(' ')).then(|| (n as u32, l[n..].trim().to_string()))
    };
    text.lines().filter_map(one).collect()
}
fn paper(root: &Path, m: &Move) -> Step {
    let office = office::is_office(&m.on);
    let name = safe_name(&m.on)
        .or_else(|| safe_picture(&m.on))
        .or_else(|| clean_parts(&m.on).filter(|_| office))
        .ok_or_else(|| idle(format!("اسم ملف ما يصلح: {}", m.on)))?;
    let body = std::fs::read(root.join(&name)).map_err(|_| bad("الملف غير موجود."))?;
    if body.is_empty() {
        return Err(bad("الملف فارغ."));
    }
    let inner = if office { Some(office::read(&name, &body).map_err(bad)?) } else { None };
    let text = match &inner {
        Some(o) => o.text.as_str().into(),
        None => String::from_utf8_lossy(&body),
    };
    match m.act.as_str() {
        "file" => {}
        "has" => {
            let shown = if re!(r"\.html?$", "i").is(&name) { re!("<[^>]*>").swap(&text, " ") } else { String::new() };
            if !flat(&text).contains(&flat(&m.with)) && !flat(&shown).contains(&flat(&m.with)) {
                return Err(bad("ما لقيناه في الملف."));
            }
        }
        "same" => same(&text, &m.with)?,
        "order" => {
            let l = inner.as_ref().map_or_else(|| titles(&name, &text), |o| o.titles.clone());
            if l.first().is_none_or(|x| x.0 != 1) {
                return Err(bad("ما يبدأ بعنوان رئيسي."));
            }
            if let Some(w) = l.windows(2).find(|w| w[1].0 > w[0].0 + 1) {
                return Err(bad(format!("قفزة في مستوى العناوين عند «{}».", short(&w[1].1, 60))));
            }
            if let Some(x) = l.iter().find(|x| x.1.is_empty()) {
                return Err(bad(format!("عنوان فارغ في المستوى {}.", x.0)));
            }
        }
        x => return Err(idle(format!("خطوة ما تصلح لملف: {x}"))),
    }
    Ok(())
}
/// Printed as he would print it. Gives its pages and its size.
async fn print(tab: &mut Tab<'_>, file: &str) -> Result<(usize, usize), End> {
    if !re!(r"\.html?$", "i").is(file) {
        return Err(idle("نصدّر صفحات HTML إلى PDF فقط."));
    }
    tab.name = safe_name(file).filter(|f| has(&tab.place.root, f)).ok_or_else(|| bad("الملف غير موجود."))?;
    tab.open().await?;
    let p = json!({ "preferCSSPageSize": true, "printBackground": true });
    let r = tab.page()?.send_for("Page.printToPDF", p, Duration::from_secs(60)).await?;
    tab.shut().await;
    let b = B64.decode(r["data"].as_str().unwrap_or("")).unwrap_or_default();
    let text = String::from_utf8_lossy(&b);
    let pages = re!(r"\/Type\s*\/Page\b(?!s)").find_iter(&text).count();
    if !b.starts_with(b"%PDF") || pages == 0 {
        Err(bad("ما طلع ملف PDF سليم."))
    } else {
        Ok((pages, b.len()))
    }
}

// ---- all of them ----
async fn page_line(l: &mut Line, tab: &mut Tab<'_>, first: Option<&str>) -> End {
    let name = Some(l.at.as_str()).filter(|a| !a.is_empty()).or(first).and_then(safe_name);
    let Some(name) = name.filter(|n| tab.place.site.is_some() || has(&tab.place.root, n)) else {
        return bad(format!("الصفحة {} غير موجودة.", l.at));
    };
    tab.name = name;
    if let Err(e) = tab.open().await {
        return e.into();
    }
    for m in l.walk.clone() {
        if let Err(e) = tab.step(&m).await {
            return at_step(&m, e);
        }
        l.seen.push(steps(std::slice::from_ref(&m)));
    }
    let s = tab.seen.lock().unwrap_or_else(PoisonError::into_inner);
    s.faults.first().map_or(End::Good, |f| bad(f.text.clone()))
}
async fn run_line(l: &mut Line, root: &Path, stop: &CancellationToken) -> End {
    let Ok(at) = Scratch::new("walk") else { return idle("ما قدرنا نجهز نسخة للتجربة.") };
    let (from, to) = (root.to_path_buf(), at.path().to_path_buf());
    let made = tokio::task::spawn_blocking(move || copy(&from, &to, &mut 0, &mut 0)).await;
    if !matches!(made, Ok(Ok(()))) {
        return idle("المشروع أكبر من أن يُنسخ للتجربة، أو تعذّر نسخه.");
    }
    let (packages, link) = (root.join("node_modules"), at.path().join("node_modules"));
    if packages.is_dir() {
        let a = ["/d", "/c", "mklink", "/J", &link.to_string_lossy(), &packages.to_string_lossy()].map(String::from);
        exec(&["cmd.exe".into()], &a, Way::default()).await;
    }
    let mut b = Bench { at: at.path(), stop, last: None, code: None, said: String::new(), up: None };
    let mut end = End::Good;
    for m in l.walk.clone() {
        if let Err(e) = b.step(&m).await {
            end = at_step(&m, e);
            break;
        }
        let said = if ["run", "ask"].contains(&m.act.as_str()) {
            format!(" ({})", b.code.map_or("بلا رمز".into(), |c| format!("رمز {c}")))
        } else {
            String::new()
        };
        l.seen.push(steps(std::slice::from_ref(&m)) + &said);
    }
    b.shut().await;
    // the link goes first, so that what it leads to is never touched
    let _ = std::fs::remove_dir(&link);
    let _ = tokio::task::spawn_blocking(move || drop(at)).await;
    end
}
async fn file_line(l: &mut Line, root: &Path, tab: Option<&mut Tab<'_>>) -> End {
    let mut tab = tab;
    for m in l.walk.clone() {
        let mut said = String::new();
        let r = if m.act == "pdf" {
            match &mut tab {
                Some(t) => {
                    print(t, &m.on).await.map(|(n, b)| said = format!(" (عدد الصفحات {n}، {} ك.ب)", b.div_ceil(1024)))
                }
                None => Err(idle(BrowserError::Missing.to_string())),
            }
        } else {
            paper(root, &m)
        };
        if let Err(e) = r {
            return at_step(&m, e);
        }
        l.seen.push(steps(std::slice::from_ref(&m)) + &said);
    }
    End::Good
}
/// Walks all of it. An error only when he stopped it, or the browser could not be begun at all.
pub async fn walk(o: Walks) -> Result<WalkedAll, NotTried> {
    let root = std::path::absolute(&o.root).map_err(|e| NotTried::Broken(e.to_string()))?;
    let until = Instant::now() + o.limit;
    let mut out = WalkedAll { list: o.list, ..Default::default() };
    for l in &mut out.list {
        (l.state, l.why) = (String::new(), String::new());
        l.seen.clear();
    }
    let looks = |l: &Line| l.proof == "page" || l.walk.iter().any(|m| m.act == "pdf");
    let wants = out.list.iter().any(looks);
    let mut shut: Option<String> = None;
    let mut site: Option<Site> = None;
    if wants {
        let dev = o.dev.as_deref().filter(|_| out.list.iter().any(|l| l.proof == "page"));
        match (dev, o.page.as_deref()) {
            (Some(mark), _) => match start_dev(&root, mark, &o.stop, Duration::from_secs(40)).await {
                Ok(s) => site = Some(s),
                Err(NoDev::Stopped) => return Err(NotTried::Stopped),
                Err(NoDev::Changed) => shut = Some("تغيّرت ملفات التشغيل بعد السماح.".into()),
                Err(NoDev::Fell(_)) => shut = Some("لم يشتغل المشروع.".into()),
            },
            (None, Some(p)) => shut = cannot_try(&root, p),
            _ => shut = installed().is_empty().then(|| BrowserError::Missing.to_string()),
        }
    }
    let b = if wants && shut.is_none() {
        match Throwaway::open(site.as_ref().map(|s| s.port)).await {
            Ok(b) => Some(b),
            Err(e) => {
                shut = Some(e.to_string());
                None
            }
        }
    } else {
        None
    };
    let home = Url::from_directory_path(&root).map_or(String::new(), |u| u.to_string());
    let place = Arc::new(Place { root: root.clone(), home, site: site.as_ref().map(|s| (s.port, s.origin.clone())) });
    let coming: Arc<BTreeSet<String>> = Arc::new(o.coming.iter().cloned().collect());
    let work = async {
        if let Some(b) = &b {
            b.browser.send("Browser.setDownloadBehavior", json!({ "behavior": "deny", "eventsEnabled": true })).await?;
            b.browser.send("Target.setDiscoverTargets", json!({ "discover": true })).await?;
        }
        for l in &mut out.list {
            if l.walk.is_empty() || l.proof == "read" {
                let why = if l.fails.is_empty() {
                    "ما له خطوات نجرّبها.".to_string()
                } else {
                    format!("ما له خطوات نجرّبها: {}", l.fails)
                };
                put(l, idle(why));
                continue;
            }
            if Instant::now() > until {
                put(l, idle("انتهى وقت التجربة قبله."));
                continue;
            }
            let mut tab = None;
            if looks(l)
                && let Some(b) = &b
            {
                let of = b.browser.send("Target.createBrowserContext", json!({ "disposeOnDetach": false })).await?;
                let of = of["browserContextId"].as_str().unwrap_or("").to_string();
                let seen: Arc<Mutex<Seen>> = Arc::new(Mutex::new(Seen { agree: true, ..Default::default() }));
                tab = Some(Tab {
                    b: &b.browser,
                    place: place.clone(),
                    coming: coming.clone(),
                    of,
                    seen,
                    name: String::new(),
                    hand: None,
                });
            }
            let end = match (l.proof.as_str(), &mut tab, &shut) {
                ("page", Some(t), _) => page_line(l, t, o.page.as_deref()).await,
                ("page", None, why) => idle(why.clone().unwrap_or_else(|| "ما انفتح المتصفح المخفي.".into())),
                ("run", ..) if !o.run => idle("تحتاج إذنك، لأنها تشغّل برنامجاً كتبوه على جهازك."),
                ("run", ..) => run_line(l, &root, &o.stop).await,
                (_, t, _) => file_line(l, &root, t.as_mut()).await,
            };
            if let Some(mut t) = tab {
                if l.proof == "page"
                    && let Ok(p) = t.page()
                    && let Ok(r) =
                        p.send_for("Page.captureScreenshot", json!({ "format": "jpeg", "quality": 72 }), ms(8000)).await
                    && let Ok(j) = B64.decode(r["data"].as_str().unwrap_or(""))
                {
                    out.shots.push((l.id, j));
                }
                t.shut().await;
                let _ = t.b.send("Target.disposeBrowserContext", json!({ "browserContextId": t.of })).await;
            }
            put(l, end);
        }
        Ok::<_, BrowserError>(())
    };
    let done = tokio::select! {
        r = work => r.map_err(NotTried::from),
        () = o.stop.cancelled() => Err(NotTried::Stopped),
    };
    tokio::join!(
        async {
            if let Some(b) = b {
                b.close().await;
            }
        },
        async {
            if let Some(s) = site {
                s.stop().await;
            }
        }
    );
    done.map(|()| out)
}
