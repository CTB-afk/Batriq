//! Language servers: programs of others that know one language each. Started when a file of theirs is opened, and ended
//! when nobody has asked them for a while. Nothing here needs one: without it he writes as he did.
use crate::files;
use crate::paint::Fault;
use crate::term::which;
use crate::text::{Doc, Edit, Pos};
use crate::wire::Wire;
use batriq_system::run;
use batriq_system::win::Job;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use tokio::process::Child;
use tokio::sync::oneshot;

/// A server that knows some languages, and how he gets it.
#[derive(Debug, PartialEq)]
pub struct Kind {
    pub name: &'static str,
    pub speaks: &'static [&'static str],
    pub program: &'static str,
    pub args: &'static [&'static str],
    /// The command that brings it, as its makers write it.
    pub get: &'static str,
}
const fn kind(
    name: &'static str,
    speaks: &'static [&'static str],
    program: &'static str,
    args: &'static [&'static str],
    get: &'static str,
) -> Kind {
    Kind { name, speaks, program, args, get }
}
const SCRIPTS: &[&str] = &["javascript", "javascriptreact", "typescript", "typescriptreact"];
/// For each language the first that is on the computer is taken.
pub const KINDS: &[Kind] = &[
    kind("rust-analyzer", &["rust"], "rust-analyzer", &[], "rustup component add rust-analyzer"),
    kind(
        "TypeScript",
        SCRIPTS,
        "typescript-language-server",
        &["--stdio"],
        "npm install -g typescript typescript-language-server",
    ),
    kind("Pyright", &["python"], "pyright-langserver", &["--stdio"], "npm install -g pyright"),
    kind("BasedPyright", &["python"], "basedpyright-langserver", &["--stdio"], ""),
    kind("Python LSP", &["python"], "pylsp", &[], "pip install python-lsp-server"),
    kind("gopls", &["go"], "gopls", &[], "go install golang.org/x/tools/gopls@latest"),
    kind("clangd", &["c", "cpp"], "clangd", &[], "winget install LLVM.LLVM"),
    kind("Lua", &["lua"], "lua-language-server", &[], "winget install LuaLS.lua-language-server"),
    kind("HTML", &["html"], "vscode-html-language-server", &["--stdio"], "npm install -g vscode-langservers-extracted"),
    kind(
        "CSS",
        &["css", "scss", "less"],
        "vscode-css-language-server",
        &["--stdio"],
        "npm install -g vscode-langservers-extracted",
    ),
    kind("JSON", &["json"], "vscode-json-language-server", &["--stdio"], "npm install -g vscode-langservers-extracted"),
    kind("YAML", &["yaml"], "yaml-language-server", &["--stdio"], "npm install -g yaml-language-server"),
    kind("Vue", &["vue"], "vue-language-server", &["--stdio"], "npm install -g @vue/language-server"),
    kind("Svelte", &["svelte"], "svelteserver", &["--stdio"], "npm install -g svelte-language-server"),
    kind("PHP", &["php"], "intelephense", &["--stdio"], "npm install -g intelephense"),
    kind("C#", &["csharp"], "csharp-ls", &[], "dotnet tool install --global csharp-ls"),
    kind("Taplo", &["toml"], "taplo", &["lsp", "stdio"], "cargo install taplo-cli --features lsp"),
    kind("Slint", &["slint"], "slint-lsp", &[], "cargo install slint-lsp"),
];
/// The server for a language, and where it is if it is here.
pub fn server_for(lang: &str) -> Option<(&'static Kind, Option<PathBuf>)> {
    let mut l = KINDS.iter().filter(|k| k.speaks.contains(&lang));
    let first = l.clone().next()?;
    Some(l.find_map(|k| there(k).map(|p| (k, Some(p)))).unwrap_or((first, None)))
}
fn there(k: &Kind) -> Option<PathBuf> {
    let p = which(k.program)?;
    // rustup keeps a name for a part that may not be there
    if k.program == "rust-analyzer" && p.parent().is_some_and(|d| d.join("rustup.exe").exists()) {
        static HAS: OnceLock<bool> = OnceLock::new();
        let has = || {
            let mut c = std::process::Command::new(&p);
            std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
            c.arg("--version").output().is_ok_and(|o| o.status.success())
        };
        return HAS.get_or_init(has).then_some(p);
    }
    Some(p)
}

pub fn uri(root: &Path, rel: &str) -> String {
    let mut s = String::from("file:///");
    let full = root.join(rel).to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/");
    for b in full.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' | b':' => s.push(b as char),
            _ => s += &format!("%{b:02X}"),
        }
    }
    s
}
fn from_uri(root: &Path, u: &str) -> Option<String> {
    let u = u.strip_prefix("file:///")?.as_bytes();
    let (mut b, mut i) = (vec![], 0);
    while i < u.len() {
        let hex = (u[i] == b'%').then(|| std::str::from_utf8(u.get(i + 1..i + 3)?).ok()).flatten();
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(x) => {
                b.push(x);
                i += 3;
            }
            None => {
                b.push(u[i]);
                i += 1;
            }
        }
    }
    files::relative(root, Path::new(&String::from_utf8(b).ok()?))
}
/// Two places as the server counts them: line and halves of UTF-16.
pub type Span = ((usize, usize), (usize, usize));
fn span(v: &Value) -> Span {
    let n = |v: &Value| v.as_u64().unwrap_or(0) as usize;
    let p = |v: &Value| (n(&v["line"]), n(&v["character"]));
    (p(&v["start"]), p(&v["end"]))
}
pub fn own(d: &Doc, s: Span) -> (Pos, Pos) {
    let (a, b) = (d.narrow(s.0.0, s.0.1), d.narrow(s.1.0, s.1.1));
    (a, b.max(a))
}
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub at: Span,
    pub weight: u8,
    pub text: String,
    pub by: String,
}
impl Told {
    pub fn fault(&self, d: &Doc) -> Fault {
        let (from, to) = own(d, self.at);
        Fault { from, to, weight: self.weight, text: self.text.clone(), by: self.by.clone() }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub label: String,
    pub detail: String,
    pub kind: &'static str,
    /// What is written, and in place of what. Without a place it takes that of the word he is in.
    pub text: String,
    pub at: Option<Span>,
    pub more: Vec<(Span, String)>,
    pub sort: String,
    pub filter: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub rel: String,
    pub at: Span,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Symbol {
    pub name: String,
    pub kind: &'static str,
    pub deep: usize,
    pub at: Span,
}
/// Changes to several files, as places the server counted.
pub type Changes = Vec<(String, Vec<(Span, String)>)>;
pub fn edits(d: &Doc, l: &[(Span, String)]) -> Vec<Edit> {
    l.iter().map(|(s, t)| (own(d, *s), t)).map(|((a, b), t)| Edit::new(a, b, t.clone())).collect()
}

type Waiting = Mutex<HashMap<i64, oneshot::Sender<Result<Value, String>>>>;
#[derive(Default)]
struct Shared {
    waiting: Waiting,
    faults: Mutex<HashMap<String, Vec<Told>>>,
    /// What it is busy with, in its own words.
    busy: Mutex<Option<String>>,
    gone: AtomicBool,
}
pub struct Server {
    pub kind: &'static Kind,
    root: PathBuf,
    wire: Wire,
    shared: Arc<Shared>,
    next: AtomicI64,
    can: Value,
    open: Mutex<HashMap<String, i64>>,
    asked: Mutex<Instant>,
    job: Job,
    _child: Mutex<Child>,
}
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
fn text_edits(v: &Value) -> Vec<(Span, String)> {
    let l = v.as_array().into_iter().flatten();
    l.map(|e| (span(&e["range"]), e["newText"].as_str().unwrap_or("").to_string())).collect()
}
impl Server {
    /// `wake` is called when it has something new to say.
    pub async fn start(
        kind: &'static Kind,
        program: &Path,
        root: &Path,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Arc<Server>, String> {
        let args: Vec<String> = kind.args.iter().map(|a| (*a).to_string()).collect();
        let mut c = run::command(&[program.to_string_lossy().into_owned()], &args);
        c.current_dir(root).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let (mut child, job) = run::start(&mut c).map_err(|e| e.to_string())?;
        let (Some(out), Some(input)) = (child.stdout.take(), child.stdin.take()) else { return Err(String::new()) };
        let shared = Arc::new(Shared::default());
        let back: Arc<OnceLock<Wire>> = Arc::default();
        let (s, b, r) = (shared.clone(), back.clone(), root.to_path_buf());
        let wire = Wire::open(out, input, move |m| {
            match m {
                Some(m) => heard(&s, b.get(), &r, &m),
                None => {
                    s.gone.store(true, Ordering::SeqCst);
                    lock(&s.waiting).clear();
                }
            }
            wake();
        });
        let _ = back.set(wire.clone());
        let mut s = Server {
            kind,
            root: root.to_path_buf(),
            wire,
            shared,
            next: AtomicI64::new(1),
            can: Value::Null,
            open: Mutex::default(),
            asked: Mutex::new(Instant::now()),
            job,
            _child: Mutex::new(child),
        };
        let at = uri(root, "");
        let at = at.trim_end_matches('/');
        let edit = json!({ "documentChanges": false, "resourceOperations": [] });
        let about = json!({
            "processId": std::process::id(),
            "clientInfo": { "name": "Batriq" },
            "rootUri": at,
            "workspaceFolders": [{ "uri": at, "name": "project" }],
            "capabilities": {
                "workspace": { "workspaceEdit": edit, "configuration": true, "workspaceFolders": true },
                "window": { "workDoneProgress": true },
                "textDocument": {
                    "synchronization": { "didSave": true },
                    "completion": { "completionItem": { "snippetSupport": false, "documentationFormat": ["plaintext"] } },
                    "hover": { "contentFormat": ["markdown", "plaintext"] },
                    "definition": { "linkSupport": true },
                    "documentSymbol": { "hierarchicalDocumentSymbolSupport": true },
                    "rename": { "prepareSupport": false },
                    "publishDiagnostics": {},
                    "formatting": {}, "references": {}
                }
            }
        });
        let v = s.ask_for("initialize", about, Duration::from_secs(40)).await?;
        s.can = v["capabilities"].clone();
        s.tell("initialized", json!({}));
        Ok(Arc::new(s))
    }
    fn tell(&self, method: &str, params: Value) {
        self.wire.send(json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }
    async fn ask(&self, method: &str, params: Value) -> Result<Value, String> {
        *lock(&self.asked) = Instant::now();
        self.ask_for(method, params, Duration::from_secs(12)).await
    }
    async fn ask_for(&self, method: &str, params: Value, limit: Duration) -> Result<Value, String> {
        if self.gone() {
            return Err("gone".into());
        }
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        lock(&self.shared.waiting).insert(id, tx);
        self.wire.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        match tokio::time::timeout(limit, rx).await {
            Ok(Ok(r)) => r,
            Ok(Err(_)) => Err("gone".into()),
            Err(_) => {
                lock(&self.shared.waiting).remove(&id);
                self.tell("$/cancelRequest", json!({ "id": id }));
                Err("late".into())
            }
        }
    }
    pub fn gone(&self) -> bool {
        self.shared.gone.load(Ordering::SeqCst)
    }
    /// How long nobody needed it.
    pub fn idle(&self) -> Duration {
        lock(&self.asked).elapsed()
    }
    pub fn busy(&self) -> Option<String> {
        lock(&self.shared.busy).clone()
    }
    pub fn faults(&self, rel: &str) -> Vec<Told> {
        lock(&self.shared.faults).get(rel).cloned().unwrap_or_default()
    }
    /// Every file it found something in.
    pub fn all_faults(&self) -> Vec<(String, Vec<Told>)> {
        let mut l: Vec<_> =
            lock(&self.shared.faults).iter().filter(|x| !x.1.is_empty()).map(|(a, b)| (a.clone(), b.clone())).collect();
        l.sort_by(|a, b| a.0.cmp(&b.0));
        l
    }
    pub fn can(&self, what: &str) -> bool {
        !matches!(self.can[what], Value::Null | Value::Bool(false))
    }
    fn doc(&self, rel: &str) -> Value {
        json!({ "uri": uri(&self.root, rel) })
    }
    fn at(&self, rel: &str, p: (usize, usize)) -> Value {
        json!({ "textDocument": self.doc(rel), "position": { "line": p.0, "character": p.1 } })
    }
    /// Tells it what is written now, the first time or again.
    pub fn show(&self, rel: &str, lang: &str, text: String) {
        *lock(&self.asked) = Instant::now();
        let mut l = lock(&self.open);
        let u = uri(&self.root, rel);
        match l.get_mut(rel) {
            Some(v) => {
                *v += 1;
                let d = json!({ "uri": u, "version": *v });
                self.tell("textDocument/didChange", json!({ "textDocument": d, "contentChanges": [{ "text": text }] }));
            }
            None => {
                l.insert(rel.into(), 1);
                let d = json!({ "uri": u, "languageId": lang, "version": 1, "text": text });
                self.tell("textDocument/didOpen", json!({ "textDocument": d }));
            }
        }
    }
    pub fn knows(&self, rel: &str) -> bool {
        lock(&self.open).contains_key(rel)
    }
    pub fn saved(&self, rel: &str) {
        if self.knows(rel) {
            self.tell("textDocument/didSave", json!({ "textDocument": self.doc(rel) }));
        }
    }
    /// It is closed. Says whether no file of its is left open.
    pub fn close(&self, rel: &str) -> bool {
        let mut l = lock(&self.open);
        if l.remove(rel).is_some() {
            self.tell("textDocument/didClose", json!({ "textDocument": self.doc(rel) }));
        }
        l.is_empty()
    }
    pub async fn complete(&self, rel: &str, p: (usize, usize)) -> Result<Vec<Offer>, String> {
        if !self.can("completionProvider") {
            return Ok(vec![]);
        }
        let v = self.ask("textDocument/completion", self.at(rel, p)).await?;
        let l = v.as_array().or_else(|| v["items"].as_array());
        let s = |v: &Value| v.as_str().unwrap_or("").to_string();
        let one = |i: &Value| {
            let label = s(&i["label"]);
            let e = &i["textEdit"];
            let range = if e["range"].is_object() { &e["range"] } else { &e["replace"] };
            let text =
                [&e["newText"], &i["insertText"]].iter().find_map(|v| v.as_str()).map_or(label.clone(), String::from);
            let or = |v: &Value| v.as_str().map_or(label.clone(), String::from);
            Offer {
                detail: s(&i["detail"]),
                kind: offer_kind(i["kind"].as_u64()),
                text: if i["insertTextFormat"] == 2 { plain(&text) } else { text },
                at: range.is_object().then(|| span(range)),
                more: text_edits(&i["additionalTextEdits"]),
                sort: or(&i["sortText"]),
                filter: or(&i["filterText"]),
                label,
            }
        };
        let mut l: Vec<Offer> = l.into_iter().flatten().take(2000).map(one).collect();
        l.sort_by(|a, b| a.sort.cmp(&b.sort));
        Ok(l)
    }
    pub async fn hover(&self, rel: &str, p: (usize, usize)) -> Result<Option<String>, String> {
        if !self.can("hoverProvider") {
            return Ok(None);
        }
        let v = self.ask("textDocument/hover", self.at(rel, p)).await?;
        fn words(v: &Value) -> String {
            match v {
                Value::String(s) => s.clone(),
                Value::Array(l) => l.iter().map(words).collect::<Vec<_>>().join("\n\n"),
                v => v["value"].as_str().unwrap_or("").to_string(),
            }
        }
        Ok(Some(words(&v["contents"]).trim().to_string()).filter(|s| !s.is_empty()))
    }
    fn places(&self, v: &Value) -> Vec<Place> {
        let one = |v: &Value| {
            let u = v["uri"].as_str().or_else(|| v["targetUri"].as_str())?;
            let r = if v["targetSelectionRange"].is_object() { &v["targetSelectionRange"] } else { &v["range"] };
            // what is outside of the project stays outside
            Some(Place { rel: from_uri(&self.root, u)?, at: span(r) })
        };
        match v {
            Value::Array(l) => l.iter().filter_map(one).collect(),
            v => one(v).into_iter().collect(),
        }
    }
    pub async fn definition(&self, rel: &str, p: (usize, usize)) -> Result<Vec<Place>, String> {
        Ok(self.places(&self.ask("textDocument/definition", self.at(rel, p)).await?))
    }
    pub async fn references(&self, rel: &str, p: (usize, usize)) -> Result<Vec<Place>, String> {
        let mut q = self.at(rel, p);
        q["context"] = json!({ "includeDeclaration": true });
        Ok(self.places(&self.ask("textDocument/references", q).await?))
    }
    pub async fn rename(&self, rel: &str, p: (usize, usize), name: &str) -> Result<Changes, String> {
        let mut q = self.at(rel, p);
        q["newName"] = name.into();
        let v = self.ask("textDocument/rename", q).await?;
        let mut out: Changes = vec![];
        let docs = v["documentChanges"].as_array().into_iter().flatten();
        let l = docs.map(|d| (d["textDocument"]["uri"].as_str().unwrap_or(""), &d["edits"]));
        let l = l.chain(v["changes"].as_object().into_iter().flatten().map(|(k, v)| (k.as_str(), v)));
        for (u, e) in l {
            // one file outside of the project and none is changed
            let rel = from_uri(&self.root, u).ok_or("outside")?;
            out.push((rel, text_edits(e)));
        }
        Ok(out)
    }
    pub async fn format(&self, rel: &str, d_indent: &str) -> Result<Vec<(Span, String)>, String> {
        let o =
            json!({ "tabSize": if d_indent == "\t" { 4 } else { d_indent.len() }, "insertSpaces": d_indent != "\t" });
        let q = json!({ "textDocument": self.doc(rel), "options": o });
        Ok(text_edits(&self.ask("textDocument/formatting", q).await?))
    }
    pub async fn symbols(&self, rel: &str) -> Result<Vec<Symbol>, String> {
        let v = self.ask("textDocument/documentSymbol", json!({ "textDocument": self.doc(rel) })).await?;
        fn into(v: &Value, deep: usize, out: &mut Vec<Symbol>) {
            for s in v.as_array().into_iter().flatten() {
                let r = if s["selectionRange"].is_object() { &s["selectionRange"] } else { &s["location"]["range"] };
                let name = s["name"].as_str().unwrap_or("").to_string();
                out.push(Symbol { name, kind: symbol_kind(s["kind"].as_u64()), deep, at: span(r) });
                into(&s["children"], deep + 1, out);
            }
        }
        let mut out = vec![];
        into(&v, 0, &mut out);
        Ok(out)
    }
    /// Asks it to end, and ends it if it does not.
    pub async fn stop(&self) {
        let _ = self.ask_for("shutdown", Value::Null, Duration::from_millis(1500)).await;
        self.tell("exit", Value::Null);
        tokio::time::sleep(Duration::from_millis(200)).await;
        self.job.kill();
        self.shared.gone.store(true, Ordering::SeqCst);
    }
}
fn heard(s: &Shared, back: Option<&Wire>, root: &Path, m: &Value) {
    let method = m["method"].as_str().unwrap_or("");
    let p = &m["params"];
    if method.is_empty() {
        let Some(tx) = m["id"].as_i64().and_then(|id| lock(&s.waiting).remove(&id)) else { return };
        let e = &m["error"];
        let _ = tx.send(if e.is_null() {
            Ok(m["result"].clone())
        } else {
            Err(e["message"].as_str().unwrap_or("").into())
        });
        return;
    }
    if !m["id"].is_null() {
        // it asks: nothing special is set here, and it does not change files by itself
        let r = match method {
            "workspace/configuration" => {
                let n = p["items"].as_array().map_or(0, Vec::len);
                json!({ "result": vec![Value::Null; n] })
            }
            "workspace/applyEdit" => json!({ "result": { "applied": false } }),
            "client/registerCapability"
            | "client/unregisterCapability"
            | "window/workDoneProgress/create"
            | "window/showMessageRequest" => json!({ "result": null }),
            "workspace/workspaceFolders" => {
                json!({ "result": [{ "uri": uri(root, "").trim_end_matches('/'), "name": "project" }] })
            }
            _ => json!({ "error": { "code": -32601, "message": "not here" } }),
        };
        let mut r = r;
        r["jsonrpc"] = "2.0".into();
        r["id"] = m["id"].clone();
        if let Some(w) = back {
            w.send(r);
        }
        return;
    }
    match method {
        "textDocument/publishDiagnostics" => {
            let Some(rel) = p["uri"].as_str().and_then(|u| from_uri(root, u)) else { return };
            let one = |d: &Value| Told {
                at: span(&d["range"]),
                weight: d["severity"].as_u64().unwrap_or(1).clamp(1, 4) as u8,
                text: d["message"].as_str().unwrap_or("").into(),
                by: d["source"].as_str().unwrap_or("").into(),
            };
            let l = p["diagnostics"].as_array().into_iter().flatten().take(500).map(one).collect();
            lock(&s.faults).insert(rel, l);
        }
        "$/progress" => {
            let v = &p["value"];
            let t = |k: &str| v[k].as_str().unwrap_or("");
            *lock(&s.busy) = match v["kind"].as_str() {
                Some("end") | None => None,
                _ => Some(format!("{} {}", t("title"), t("message")).trim().to_string()),
            };
        }
        _ => {}
    }
}
/// A form to fill in, as plain words: `$1` and `${1:name}` go.
fn plain(s: &str) -> String {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    #[expect(clippy::unwrap_used, reason = "the pattern is fixed")]
    let r = R.get_or_init(|| regex::Regex::new(r"\$(?:\d+|\{\d+(?::([^{}]*))?\})").unwrap());
    r.replace_all(s, "$1").into_owned()
}
fn offer_kind(k: Option<u64>) -> &'static str {
    match k {
        Some(2..=4) => "function",
        Some(5 | 6 | 10) => "variable",
        Some(7 | 8 | 22 | 25) => "type",
        Some(9) => "module",
        Some(14) => "keyword",
        Some(15) => "snippet",
        Some(12 | 13 | 20 | 21) => "constant",
        Some(17 | 19) => "file",
        _ => "text",
    }
}
fn symbol_kind(k: Option<u64>) -> &'static str {
    match k {
        Some(6 | 9 | 12) => "function",
        Some(7 | 8 | 13) => "variable",
        Some(5 | 10 | 11 | 23 | 26) => "type",
        Some(2..=4) => "module",
        Some(14 | 22) => "constant",
        _ => "text",
    }
}
/// The words of the file itself that begin so: what is offered where no server knows better.
pub fn near(d: &Doc, p: Pos) -> Vec<Offer> {
    let w = d.word(p);
    let begun = d.line(p.line)[w.start..p.at].to_lowercase();
    if begun.chars().count() < 2 {
        return vec![];
    }
    let own = &d.line(p.line)[w.clone()];
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let from = p.line.saturating_sub(4000);
    for (i, l) in d.lines().iter().enumerate().skip(from).take(8000) {
        for x in l.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|x| x.len() > begun.len() && x.len() < 80) {
            if x != own && x.to_lowercase().starts_with(&begun) {
                let far = i.abs_diff(p.line);
                seen.entry(x).and_modify(|n| *n = far.min(*n)).or_insert(far);
            }
        }
    }
    let mut l: Vec<(&str, usize)> = seen.into_iter().collect();
    l.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(b.0)));
    let one = |x: &str| Offer {
        label: x.into(),
        detail: String::new(),
        kind: "text",
        text: x.into(),
        at: None,
        more: vec![],
        sort: String::new(),
        filter: x.into(),
    };
    l.into_iter().take(40).map(|x| one(x.0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tests::dir;
    use crate::text::pos;
    #[test]
    fn names_of_files_there_and_back() {
        let d = Path::new(r"C:\مشروع a");
        let u = uri(d, "src/#1 ب.rs");
        assert!(u.starts_with("file:///C:/%D9%85") && u.ends_with("src/%231%20%D8%A8.rs"), "{u}");
        assert_eq!(from_uri(d, &u).as_deref(), Some("src/#1 ب.rs"));
        assert_eq!(from_uri(d, "file:///c%3A/x"), None);
        assert_eq!(plain("go(${1:name}, $2)$0"), "go(name, )");
    }
    #[test]
    fn words_of_the_file_itself() {
        let d = Doc::new("let السعر_النهائي = 1;\nsendMessage();\nsendMail();\nse");
        let l = near(&d, pos(3, 2));
        assert_eq!(l.iter().map(|o| o.label.as_str()).collect::<Vec<_>>(), ["sendMail", "sendMessage"]);
        assert!(near(&d, pos(3, 1)).is_empty());
    }
    /// A pretended server, so every answer is known: a program of Node that speaks as they do.
    pub const PRETEND: &str = r#"
let b=Buffer.alloc(0);const send=m=>{const s=JSON.stringify({jsonrpc:'2.0',...m});process.stdout.write(`Content-Length: ${Buffer.byteLength(s)}\r\n\r\n${s}`)};
const docs={};const R=(l,a,z)=>({start:{line:l,character:a},end:{line:l,character:z}});
const check=u=>{const d=[];docs[u].split('\n').forEach((l,i)=>{const a=l.indexOf('خطأ');if(a>=0)d.push({range:R(i,a,a+3),severity:1,message:'كلمة غير معروفة',source:'pretend'})});send({method:'textDocument/publishDiagnostics',params:{uri:u,diagnostics:d}})};
const find=(u,p)=>{const l=docs[u].split('\n')[p.line];let a=p.character,z=a;while(a>0&&/[\p{L}\d_]/u.test(l[a-1]))a--;while(z<l.length&&/[\p{L}\d_]/u.test(l[z]))z++;return l.slice(a,z)};
const all=(w)=>{const o=[];for(const u in docs)docs[u].split('\n').forEach((l,i)=>{let a=-1;while((a=l.indexOf(w,a+1))>=0)o.push({uri:u,range:R(i,a,a+w.length)})});return o};
const on={initialize:()=>({capabilities:{completionProvider:{},hoverProvider:true,definitionProvider:true,referencesProvider:true,renameProvider:true,documentFormattingProvider:true,documentSymbolProvider:true}}),shutdown:()=>null,
'textDocument/completion':p=>({items:[{label:'sendAll',kind:3,detail:'fn()',insertText:'sendAll(${1:x})',insertTextFormat:2,sortText:'b'},{label:'sendOne',kind:3,sortText:'a'}]}),
'textDocument/hover':p=>({contents:{kind:'markdown',value:'**'+find(p.textDocument.uri,p.position)+'**'}}),
'textDocument/definition':p=>all(find(p.textDocument.uri,p.position))[0],'textDocument/references':p=>all(find(p.textDocument.uri,p.position)),
'textDocument/rename':p=>{const c={};for(const x of all(find(p.textDocument.uri,p.position)))(c[x.uri]??=[]).push({range:x.range,newText:p.newName});return{changes:c}},
'textDocument/formatting':p=>docs[p.textDocument.uri].split('\n').flatMap((l,i)=>{const t=l.trimEnd();return t==l?[]:[{range:R(i,t.length,l.length),newText:''}]}),
'textDocument/documentSymbol':p=>docs[p.textDocument.uri].split('\n').flatMap((l,i)=>{const m=/function (\S+?)\(/.exec(l);return m?[{name:m[1],kind:12,range:R(i,0,l.length),selectionRange:R(i,9,9+m[1].length)}]:[]})};
process.stdin.on('data',d=>{b=Buffer.concat([b,d]);for(;;){const h=b.indexOf('\r\n\r\n');if(h<0)return;const n=+/length: (\d+)/i.exec(b.subarray(0,h))[1];if(b.length<h+4+n)return;const m=JSON.parse(b.subarray(h+4,h+4+n));b=b.subarray(h+4+n);
if(m.method=='textDocument/didOpen'){docs[m.params.textDocument.uri]=m.params.textDocument.text;check(m.params.textDocument.uri)}
else if(m.method=='textDocument/didChange'){docs[m.params.textDocument.uri]=m.params.contentChanges[0].text;check(m.params.textDocument.uri)}
else if(m.method=='exit')process.exit(0);
else if(m.id!==undefined&&m.method){const f=on[m.method];f?send({id:m.id,result:f(m.params)}):send({id:m.id,error:{code:-32601,message:'no'}})}}});
"#;
    #[tokio::test]
    async fn a_server_answers_and_ends() {
        let d = dir("lsp");
        std::fs::write(d.join("server.js"), PRETEND).unwrap();
        static K: Kind = kind("pretend", &["javascript"], "node", &["server.js"], "");
        let Some(node) = which("node") else { return };
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let s = Server::start(&K, &node, &d, move || {
            let _ = tx.send(());
        })
        .await
        .unwrap();
        let text = "function أرسل(x) {\n  خطأ  \n}\nأرسل(1);";
        s.show("ملف.js", "javascript", text.into());
        while s.faults("ملف.js").is_empty() {
            tokio::time::timeout(Duration::from_secs(10), rx.recv()).await.unwrap();
        }
        let doc = Doc::new(text);
        let f = s.faults("ملف.js")[0].fault(&doc);
        assert_eq!((doc.slice(f.from, f.to).as_str(), f.weight), ("خطأ", 1));
        let l = s.complete("ملف.js", (3, 1)).await.unwrap();
        assert_eq!((l[0].label.as_str(), l[1].text.as_str(), l[1].kind), ("sendOne", "sendAll(x)", "function"));
        assert_eq!(s.hover("ملف.js", (3, 2)).await.unwrap().unwrap(), "**أرسل**");
        assert_eq!(s.definition("ملف.js", (3, 2)).await.unwrap()[0].at.0, (0, 9));
        assert_eq!(s.references("ملف.js", (3, 2)).await.unwrap().len(), 2);
        let c = s.rename("ملف.js", (3, 2), "ابعث").await.unwrap();
        let mut now = Doc::new(text);
        now.apply(edits(&doc, &c[0].1));
        assert_eq!(now.text(), text.replace("أرسل", "ابعث"));
        let mut now = Doc::new(text);
        now.apply(edits(&doc, &s.format("ملف.js", "  ").await.unwrap()));
        assert_eq!(now.line(1), "  خطأ");
        assert_eq!(s.symbols("ملف.js").await.unwrap()[0].name, "أرسل");
        s.show("ملف.js", "javascript", "ok".into());
        while !s.faults("ملف.js").is_empty() {
            tokio::time::timeout(Duration::from_secs(10), rx.recv()).await.unwrap();
        }
        assert!(s.close("ملف.js"));
        s.stop().await;
        assert!(s.gone() && s.hover("ملف.js", (0, 0)).await.is_err());
        // Windows lets go of the folder of a program that has ended a moment later
        for _ in 0..40 {
            if std::fs::remove_dir_all(&d).is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(!d.exists());
    }
}
