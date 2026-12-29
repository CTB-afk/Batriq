//! Uses the added tools: an add-on in its shut room, a server he connected, or a connector of the app. The engine says what each may have.
use crate::{Engine, Event};
use batriq_core::errors::{Told, UserError, need};
use batriq_core::hub::{Need, Pack, Sort, Source, ToolDef};
use batriq_core::text::head;
use batriq_engine::hub::{Hand, Run};
use batriq_storage::peek;
use batriq_system::addon::{Shut, Step};
use batriq_system::mcp::{Mcp, Place};
use batriq_system::signin::{self, Signed};
use batriq_system::{connect, keyed};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// So long one step of an add-on may take, and so often it may ask for something.
const STEP: Duration = Duration::from_secs(20);
const ASKS: usize = 200;
/// So long a server may take for one tool.
const TOOL: Duration = Duration::from_secs(120);
/// So much of one answer goes on.
const MOST: usize = 60_000;
const STOPPED: &str = "أوقفته أنت.";

type Gave = Result<String, String>;

/// What an add-on did when it was tried on made-up files. Nothing of his was read or written.
#[derive(Debug, Clone, PartialEq)]
pub struct Tryout {
    pub tool: String,
    pub said: Result<String, String>,
    /// What it asked for: `read`, `write`, `list` or `fetch`, and of what.
    pub wanted: Vec<(String, String)>,
}
const SAMPLE: &str = "هذا نص تجريبي قصير. فيه جملتان!\nThis is a short sample, with a second line.\n";
const TABLE: &str = "الصنف,الكمية,السعر\nقهوة,3,12.5\nتمر,2,40\nماء,10,1\n";

/// Something to give it that fits what it says it takes.
pub fn sample_args(t: &ToolDef) -> Value {
    let text = |k: &str, d: &str| {
        let s = format!("{k} {d} {} {}", t.about.en, t.name).to_lowercase();
        let file = ["file", "path", "ملف", "مسار"].iter().any(|w| s.contains(w));
        if !file {
            "تجربة"
        } else if s.contains("csv") {
            "sample.csv"
        } else if k == "to" || k == "out" {
            "report.md"
        } else {
            "sample.md"
        }
    };
    let mut m = Map::new();
    for (k, v) in t.input.iter().filter_map(|i| i["properties"].as_object()).flatten() {
        let d = v["description"].as_str().unwrap_or("");
        let x = match v["type"].as_str() {
            Some("number" | "integer") => json!(1),
            Some("boolean") => json!(true),
            Some("array") => json!([text(k, d)]),
            Some("object") => json!({}),
            _ => json!(text(k, d)),
        };
        m.insert(k.clone(), x);
    }
    Value::Object(m)
}
/// The word it is known by in the vault.
fn safe_of(id: &str) -> String {
    format!("hub:{id}")
}
/// And what he got when he signed in there.
fn seat_of(id: &str) -> String {
    format!("hub-in:{id}")
}
/// Whatever a program says back, his secret values are not in it.
fn veiled(s: String, secrets: &[(String, String)]) -> String {
    secrets
        .iter()
        .map(|x| x.1.trim_start_matches("Bearer "))
        .filter(|v| v.len() > 5)
        .fold(s, |s, v| s.replace(v, "•••"))
}

impl Engine {
    // ---- for a turn ----
    /// Each tool that was asked for, one after another; those of one server share its run.
    pub(crate) async fn use_tools(
        self,
        turn: String,
        room: String,
        calls: Vec<Run>,
        stop: CancellationToken,
    ) -> Vec<(usize, Gave)> {
        let mut out: Vec<(usize, Gave)> = vec![];
        /// Its id, itself or why it did not start, and its secret values.
        type Server = (String, Result<Mcp, String>, Vec<(String, String)>);
        let mut servers: Vec<Server> = vec![];
        for c in calls {
            if stop.is_cancelled() {
                out.push((c.n, Err(STOPPED.into())));
                continue;
            }
            let s = self.see(|r| r.source(&c.source).cloned()).unwrap_or_default();
            let r = match s.sort {
                Sort::Addon => {
                    let work = self.use_addon(&turn, &room, &c);
                    tokio::select! { r = work => r, () = stop.cancelled() => Err(STOPPED.into()) }
                }
                Sort::Ready => self.use_ready(&turn, &room, &s, &c, &stop).await,
                Sort::Server => {
                    if !servers.iter().any(|x| x.0 == s.id) {
                        let at = self.reach(&s, None).await;
                        let secrets = at.as_ref().map(|a| a.secrets.clone()).unwrap_or_default();
                        let open = async { Mcp::open(at?).await };
                        let m = tokio::select! { m = open => m, () = stop.cancelled() => Err(STOPPED.into()) };
                        if !stop.is_cancelled() {
                            let said = m.as_ref().map(|_| vec![]).map_err(Clone::clone);
                            self.act(|r| r.source_said(&s.id, said));
                        }
                        servers.push((s.id.clone(), m, secrets));
                    }
                    match servers.iter_mut().find(|x| x.0 == s.id) {
                        Some((_, Ok(m), secrets)) => {
                            let r = m.call(&c.tool, &c.args, TOOL, &stop).await;
                            r.map(|t| veiled(t, secrets)).map_err(|t| veiled(t, secrets))
                        }
                        Some((_, Err(e), secrets)) => Err(veiled(e.clone(), secrets)),
                        None => Err(STOPPED.into()),
                    }
                }
            };
            out.push((c.n, r.map(|t| head(&t, MOST).into())));
        }
        for (_, m, _) in servers {
            if let Ok(m) = m {
                m.close().await;
            }
        }
        out
    }
    fn ask_engine(&self, turn: &str, room: &str, c: &Run, what: &str, a: &Value) -> Result<Hand, String> {
        self.act(|r| r.for_tool(room, turn, &c.source, &c.tool, what, a))
    }
    async fn use_addon(&self, turn: &str, room: &str, c: &Run) -> Gave {
        let (code, sdk) = self.act(|r| r.code_of(&c.source)).map_err(|e| e.text)?;
        let (shut, names) = Shut::open(&code, &sdk).await?;
        if !names.contains(&c.tool) {
            shut.close().await;
            return Err("الإضافة ما عرّفت هذه الأداة في برنامجها.".into());
        }
        let mut step = shut.call(&c.tool, &c.args, STEP).await;
        let mut n = 0;
        let r = loop {
            match step {
                Step::Said(t) => break Ok(t),
                Step::Failed(e) => break Err(e),
                Step::Wants(..) if n >= ASKS => break Err("طلبت الإضافة أشياء أكثر من المسموح، فأوقفناها.".into()),
                Step::Wants(what, a) => {
                    n += 1;
                    let r = match self.ask_engine(turn, room, c, &what, &a) {
                        Ok(Hand::Now(v)) => Ok(v),
                        Ok(Hand::Fetch(u)) => self.0.outside.page(u).await.map(Value::from),
                        Err(e) => Err(e),
                    };
                    step = shut.answer(r, STEP).await;
                }
            }
        };
        shut.close().await;
        r
    }
    async fn use_ready(&self, turn: &str, room: &str, s: &Source, c: &Run, stop: &CancellationToken) -> Gave {
        let place = |what: &str, a: Value| match self.ask_engine(turn, room, c, what, &a)? {
            Hand::Now(Value::String(p)) => Ok(PathBuf::from(p)),
            _ => Err("ما لقينا الملف.".to_string()),
        };
        if s.id == "sqlite" {
            let file = place("path", json!({ "path": c.args["file"] }))?;
            let (tool, sql) = (c.tool.clone(), c.args["sql"].as_str().unwrap_or("").to_string());
            let work = move || if tool == "tables" { peek::tables(&file) } else { peek::query(&file, &sql) };
            let v = tokio::task::spawn_blocking(work).await.map_err(|_| "ما اشتغلت الأداة.".to_string())??;
            return Ok(v.to_string());
        }
        let root = place("root", Value::Null)?;
        if s.cmd.is_empty() {
            let secrets = self.place_of(s, None).secrets;
            let key = secrets.first().map(|k| k.1.as_str()).ok_or("مفتاح هذه الخدمة غير موجود. وصّلها مرة ثانية.")?;
            let r = tokio::select! {
                r = keyed::read(&s.id, &s.url, key, &c.tool, &c.args) => r,
                () = stop.cancelled() => Err(STOPPED.into()),
            };
            return r.map(|t| veiled(t, &secrets));
        }
        connect::read(&s.cmd, &s.id, &c.tool, &c.args, &root, stop.clone()).await
    }

    // ---- his own servers ----
    /// `typed`: secret values he just wrote. What he left empty is the one that was kept.
    fn place_of(&self, s: &Source, typed: Option<&[(String, String)]>) -> Place {
        let kept: Map<String, Value> = (!s.id.is_empty())
            .then(|| self.0.keys.get(&safe_of(&s.id)))
            .flatten()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let value = |k: &String| {
            let now = typed.and_then(|l| l.iter().find(|x| x.0 == *k && !x.1.is_empty())).map(|x| x.1.clone());
            now.or_else(|| kept.get(k).and_then(|v| v.as_str()).map(String::from)).map(|v| (k.clone(), v))
        };
        Place { cmd: s.cmd.clone(), url: s.url.clone(), secrets: s.keys.iter().filter_map(value).collect(), cwd: None }
    }
    fn seat(&self, s: &Source) -> Option<Signed> {
        let now = crate::lock(&self.0.seats).get(&s.url).cloned();
        let kept = || (!s.id.is_empty()).then(|| self.0.keys.get(&seat_of(&s.id)))?;
        // what was given for one address goes to no other
        now.or_else(|| serde_json::from_str(&kept()?).ok()).filter(|x: &Signed| x.place == s.url)
    }
    /// Is he signed in there, by the page of the service itself?
    pub fn seated(&self, s: &Source) -> bool {
        self.seat(s).is_some()
    }
    /// The place with everything that opens it. A sign-in that has ended is renewed first.
    async fn reach(&self, s: &Source, typed: Option<&[(String, String)]>) -> Result<Place, String> {
        let mut at = self.place_of(s, typed);
        if let Some(mut x) = self.seat(s) {
            if x.old() {
                x = signin::renew(&x).await?;
                self.keep_seat(s, &x)?;
            }
            at.secrets.retain(|k| !k.0.eq_ignore_ascii_case("authorization"));
            at.secrets.push(x.header());
        }
        Ok(at)
    }
    fn keep_seat(&self, s: &Source, x: &Signed) -> Result<(), String> {
        if s.id.is_empty() || crate::lock(&self.0.seats).contains_key(&s.url) {
            crate::lock(&self.0.seats).insert(s.url.clone(), x.clone());
        }
        if !s.id.is_empty() {
            let t = serde_json::to_string(x).map_err(|e| e.to_string())?;
            self.0.keys.put(&seat_of(&s.id), &t).map_err(|_| "ما قدرنا نحفظ المفتاح على جهازك.".to_string())?;
        }
        Ok(())
    }
    /// He signs in on the page of the service, in his own browser. It is kept with the server when he keeps that.
    pub async fn take_seat(&self, s: &Source) -> Told<()> {
        let stop = CancellationToken::new();
        if let Some(old) = crate::lock(&self.0.signing).replace(stop.clone()) {
            old.cancel();
        }
        let x = signin::sign_in(&s.url, signin::show, &stop).await.map_err(UserError::new)?;
        crate::lock(&self.0.seats).insert(s.url.clone(), x.clone());
        if self.see(|r| r.source(&s.id).is_some_and(|k| k.url == s.url)) {
            self.keep_seat(s, &x).map_err(UserError::new)?;
        }
        Ok(())
    }
    pub fn stop_signing(&self) {
        if let Some(x) = crate::lock(&self.0.signing).take() {
            x.cancel();
        }
    }
    /// The app forgets it. The service itself still knows it until he takes it back there.
    pub fn leave_seat(&self, s: &Source) {
        crate::lock(&self.0.seats).remove(&s.url);
        if let Err(e) = self.0.keys.drop(&seat_of(&s.id)) {
            tracing::error!("the sign-in is still there: {e}");
        }
    }
    /// A connector that goes by his own key. A key its service does not know is not kept.
    pub async fn keep_keyed(&self, id: &str, url: &str, key: &str) -> Told<()> {
        let key = batriq_core::text::trim(key);
        need(!key.is_empty(), "اكتب المفتاح.")?;
        let home = if url.trim().is_empty() { keyed::home_of(id) } else { url.into() };
        let home = batriq_system::mcp::clean_place(&home);
        let home = home.ok_or_else(|| UserError::new("العنوان غير صحيح. يبدأ بـ https، أو http على جهازك فقط."))?;
        keyed::known(id, &home, key).await.map_err(UserError::new)?;
        let kept = json!({ (batriq_core::hub::KEY): key }).to_string();
        self.0.keys.put(&safe_of(id), &kept).map_err(|_| UserError::new("ما قدرنا نحفظ المفتاح على جهازك."))?;
        self.act(|r| r.add_keyed(id, &home))?;
        self.tell(Event::Home);
        Ok(())
    }
    fn figma(&self) -> Told<(String, String)> {
        let s = self.see(|r| r.source("figma").cloned()).filter(|s| s.on).unwrap_or_default();
        let key = self.place_of(&s, None).secrets.pop().map(|k| k.1);
        key.map(|k| (s.url, k)).ok_or_else(|| UserError::new("Figma غير موصول. وصّله من المهارات، ثم الأدوات."))
    }
    /// The named colours of a design of his.
    pub async fn figma_colours(&self, link: &str) -> Told<Vec<(String, String)>> {
        let (at, key) = self.figma()?;
        keyed::figma_colours(&at, &key, link).await.map_err(UserError::new)
    }
    /// One frame of it, as a picture.
    pub async fn figma_picture(&self, link: &str) -> Told<Vec<u8>> {
        let (at, key) = self.figma()?;
        keyed::figma_picture(&at, &key, link).await.map_err(UserError::new)
    }
    /// Reaches it once, and gives the tools it has. It is not kept by this.
    pub async fn try_server(&self, s: &Source, typed: &[(String, String)]) -> Told<Vec<ToolDef>> {
        need(!s.cmd.is_empty() || !s.url.is_empty(), "اكتب أمر الخادم أو عنوانه.")?;
        let at = self.reach(s, Some(typed)).await.map_err(UserError::new)?;
        let secrets = at.secrets.clone();
        let told = |e: String| UserError::new(veiled(e, &secrets));
        let mut m = Mcp::open(at).await.map_err(told)?;
        let l = m.tools().await;
        m.close().await;
        let l = l.map_err(told)?;
        need(!l.is_empty(), "الخادم رد، لكن ما عنده أدوات.")?;
        Ok(l)
    }
    /// Reaches it, then keeps it with its secret values. A server that does not answer is not added.
    pub async fn keep_server(&self, s: Source, typed: Vec<(String, String)>) -> Told<String> {
        let tools = self.try_server(&s, &typed).await?;
        let secrets = self.place_of(&s, Some(&typed)).secrets;
        let seat = self.seat(&s);
        let url = s.url.clone();
        let id = self.act(|r| r.keep_server(Source { tools, ..s }))?;
        let _ = self.0.keys.drop(&seat_of(&id));
        if let Some(x) = seat {
            crate::lock(&self.0.seats).remove(&url);
            let kept = Source { id: id.clone(), url, ..Default::default() };
            self.keep_seat(&kept, &x).map_err(UserError::new)?;
        }
        if secrets.is_empty() {
            let _ = self.0.keys.drop(&safe_of(&id));
        } else {
            let m: Map<String, Value> = secrets.into_iter().map(|(k, v)| (k, v.into())).collect();
            if let Err(e) = self.0.keys.put(&safe_of(&id), &Value::Object(m).to_string()) {
                tracing::error!("the secret values were not kept: {e}");
                self.drop_source(&id);
                return Err(UserError::new("ما قدرنا نحفظ المفتاح على جهازك."));
            }
        }
        self.tell(Event::Home);
        Ok(id)
    }
    /// Asks it again for its tools.
    pub async fn renew_server(&self, id: &str) -> Told<usize> {
        let s = self.see(|r| r.source(id).cloned()).unwrap_or_default();
        need(s.sort == Sort::Server && !s.id.is_empty(), "هذه الأداة لم تعد موجودة.")?;
        let r = self.try_server(&s, &[]).await;
        let n = r.as_ref().map(Vec::len).map_err(Clone::clone);
        self.act(|x| x.source_said(id, r.map_err(|e| e.text)));
        self.tell(Event::Home);
        n
    }
    pub fn drop_source(&self, id: &str) {
        self.act(|r| r.drop_source(id));
        if let Err(e) = self.0.keys.drop(&safe_of(id)) {
            tracing::error!("the secret values are still there: {e}");
        }
        let _ = self.0.keys.drop(&seat_of(id));
        self.tell(Event::Home);
    }

    // ---- before it is taken in ----
    /// Runs one tool of it on made-up files. What it would write is only told of.
    pub async fn try_addon(&self, p: &Pack, tool: &str) -> Tryout {
        let mut out = Tryout { tool: tool.into(), said: Err(String::new()), wanted: vec![] };
        let Some(def) = p.tools.iter().find(|t| t.name == tool) else { return out };
        let (shut, names) = match Shut::open(&p.code, &p.batriq).await {
            Ok(x) => x,
            Err(e) => return Tryout { said: Err(e), ..out },
        };
        if let Some(t) = p.tools.iter().find(|t| !names.contains(&t.name)) {
            shut.close().await;
            return Tryout {
                said: Err(format!("الإضافة ما عرّفت هذه الأداة في برنامجها. ({})", t.name)), ..out
            };
        }
        let mut step = shut.call(tool, &sample_args(def), STEP).await;
        out.said = loop {
            match step {
                Step::Said(t) => break Ok(head(&t, 1200).into()),
                Step::Failed(e) => break Err(e),
                Step::Wants(..) if out.wanted.len() >= 40 => {
                    break Err("طلبت الإضافة أشياء أكثر من المسموح، فأوقفناها.".into());
                }
                Step::Wants(what, a) => {
                    let of = a["path"].as_str().or(a["url"].as_str()).unwrap_or("").to_string();
                    let needs = |n: Need| def.needs.contains(&n);
                    let r = match what.as_str() {
                        "read" if needs(Need::Read) => Ok(if of.ends_with(".csv") { TABLE } else { SAMPLE }.into()),
                        "list" if needs(Need::Read) => Ok(json!(["sample.md", "sample.csv"])),
                        "write" if needs(Need::Write) => Ok(Value::Null),
                        "fetch" if needs(Need::Web) => Err("التجربة بدون إنترنت.".to_string()),
                        _ => Err("الإضافة ما أعلنت أنها تحتاج هذا.".to_string()),
                    };
                    out.wanted.push((what, head(&of, 200).into()));
                    step = shut.answer(r, STEP).await;
                }
            }
        };
        shut.close().await;
        out
    }
    /// The folder of an add-on somebody is writing, as the one file it is given out as.
    pub fn joined(folder: &Path) -> Told<String> {
        let read = |f: &Path| std::fs::read_to_string(f).map_err(|_| UserError::new("ما قدرنا نقرأ ملفات الإضافة."));
        let about = read(&folder.join("addon.json"))?;
        let main = serde_json::from_str::<Value>(&about)
            .ok()
            .and_then(|v| v["main"].as_str().map(String::from))
            .unwrap_or_else(|| "main.js".into());
        need(
            !main.contains("..") && !main.contains([':', '\\']) && !main.starts_with('/'),
            "اسم ملف البرنامج غير صحيح.",
        )?;
        batriq_core::hub::joined(&about, &read(&folder.join(main))?)
            .ok_or_else(|| UserError::new("ملف addon.json غير صحيح."))
    }
}
