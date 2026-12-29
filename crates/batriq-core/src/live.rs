//! What a member's own program says it is doing, while it does it. Only events that really arrived: nothing here is guessed.
use crate::model::Who;
use crate::re;
use crate::text::{Find, brief, head, len, tail, trim};
use crate::when::now_ms;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use url::Url;

/// One thing the program did. `ok` is None when it never said how it ended.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    pub what: String,
    pub name: String,
    /// When it began. Only while it is watched: the record keeps how long it took.
    #[serde(skip_serializing_if = "unset")]
    pub at: i64,
    pub ms: Option<i64>,
    pub ok: Option<bool>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    Think,
    Write,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Live {
    pub state: Option<Mood>,
    pub at: i64,
    pub last: i64,
    pub n: usize,
    pub steps: Vec<Step>,
    pub text: String,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Did {
    pub n: usize,
    pub ms: i64,
    pub steps: Vec<Step>,
}

fn kind_of(tool: &str) -> &'static str {
    let is = |list: &str| list.split(' ').any(|x| x == tool);
    match tool {
        t if is("read read_file view_file notebookread view_image") && !t.is_empty() => "read",
        _ if is(
            "edit multiedit notebookedit edit_file replace_file_content multi_replace_file_content apply_patch",
        ) =>
        {
            "edit"
        }
        _ if is("write write_file write_to_file") => "write",
        _ if is("grep grep_search glob codebase_search find_by_name toolsearch") => "search",
        _ if is("ls list_dir") => "list",
        _ if is("websearch webfetch search_web web_search read_url_content") => "web",
        _ if is("generate_image") => "picture",
        _ if is("todowrite update_steps todo_list task taskcreate taskupdate tasklist taskget") => "plan",
        _ if is("bash powershell run_command command_execution") => "run",
        _ => "other",
    }
}
fn known_command(c: &str) -> Option<&'static str> {
    Some(match c {
        c if re!(r"\b(vitest|jest|node --test|npm (run )?test|npm t)\b").is(c) => "test",
        c if re!(r"\b(tsc|typecheck|eslint|npm run lint)\b").is(c) => "types",
        c if re!(r"\b(npm run build|vite build)\b").is(c) => "build",
        c if re!(r"\bnpm (i|install|ci|add)\b").is(c) => "install",
        c if re!(r"\bgit (status|diff|log|show)\b").is(c) => "git",
        _ => return None,
    })
}
/// The last part of a path, whichever way its slashes lean.
pub fn file_name(p: &str) -> &str {
    let p = if p.as_bytes().get(1) == Some(&b':') { &p[2..] } else { p };
    let p = p.trim_end_matches(['/', '\\']);
    p.rsplit(['/', '\\']).next().unwrap_or("")
}
/// Only the command's name, like "git clone": what follows it can hold a password, and says little to whoever reads.
pub fn safe_command(text: &str) -> String {
    let parts = re!(r"&&|\|\||;|\n|\|").swap(text, "\0");
    let skip = |x: &&str| x.is_empty() || re!(r"^(cd|set-location|export|set|\$|\w+=)", "i").is(x);
    let part = parts.split('\0').map(trim).find(|x| !skip(x)).unwrap_or("");
    let mut words = part.split(crate::text::space).filter(|x| !x.is_empty());
    let (first, second) = (words.next().unwrap_or("").replace(['"', '\''], ""), words.next().unwrap_or(""));
    let name = re!(r"\.(exe|cmd|ps1|bat)$", "i").swap(file_name(&first), "");
    if !re!(r"^[\w.-]{1,30}$").is(&name) {
        return String::new();
    }
    // the name of a script says what ran, and holds no secret
    let script = file_name(second);
    if re!(r"^[\w.-]{1,40}\.(?:[mc]?[jt]s|py|rb|php)$").is(script) {
        return format!("{name} {script}");
    }
    if re!("^[a-z][a-z:-]{1,19}$").is(second) { format!("{name} {second}") } else { name }
}
/// What was searched for: the words, or only the site of an address.
fn sought(s: &str) -> String {
    match Url::parse(s) {
        Ok(u) => u.host_str().unwrap_or("").to_string(),
        Err(_) => head(trim(&re!(r"[\w-]{32,}").swap(&crate::text::flat(s), "•••")), 60).to_string(),
    }
}
fn step(tool: &str, input: &Value) -> Step {
    let first = |keys: &[&str]| keys.iter().filter_map(|k| input[*k].as_str()).find(|x| !trim(x).is_empty());
    let made = |what: &str, name: String| Step { what: what.into(), name, ..Default::default() };
    let what = kind_of(&tool.to_lowercase());
    match what {
        "run" => {
            let c = if input["command"].is_null() { &input["CommandLine"] } else { &input["command"] };
            let c = match c {
                Value::Array(l) => l
                    .iter()
                    .map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_string))
                    .collect::<Vec<_>>()
                    .join(" "),
                c => c.as_str().unwrap_or("").to_string(),
            };
            known_command(&c).map_or_else(|| made("run", safe_command(&c)), |k| made(k, String::new()))
        }
        "other" => made(what, head(tool, 40).to_string()),
        "plan" | "picture" => made(what, String::new()),
        "search" | "web" => {
            made(what, sought(first(&["pattern", "query", "Query", "Pattern", "url", "Url", "glob"]).unwrap_or("")))
        }
        _ => {
            let named = first(&[
                "file_path",
                "path",
                "AbsolutePath",
                "TargetFile",
                "FilePath",
                "notebook_path",
                "DirectoryPath",
                "target_file",
            ]);
            let like = |(k, v): (&String, &Value)| {
                let v = v.as_str()?;
                (re!("path|file|dir|uri", "i").is(k) && !v.is_empty() && !v.contains('\n') && len(v) <= 300)
                    .then(|| v.to_string())
            };
            let f = named.map(str::to_string).or_else(|| input.as_object().and_then(|o| o.iter().find_map(like)));
            made(what, f.map_or(String::new(), |f| head(file_name(&f), 80).to_string()))
        }
    }
}
/// The part of an unfinished reply that is talk. A file or a plan being written is not for reading halfway, and the last line of the vote is shown as a mark.
pub fn talk_of(text: &str) -> String {
    let end = [text.find("<<<"), text.find("```")].into_iter().flatten().min().unwrap_or(text.len());
    let s = re!(r#"^[*_«"\s]*(الموقف|الحجم)[*_]*\s*[:：].*$"#, "gm").swap(&text[..end], "");
    let s = re!("<{1,2}$").swap(&s, "");
    let s = trim(&s);
    if s.starts_with(['[', '{']) { String::new() } else { s.to_string() }
}

/// Follows one turn.
pub struct Follow {
    member: Who,
    clock: fn() -> i64,
    began: i64,
    last: i64,
    at: i64,
    state: Option<Mood>,
    n: usize,
    steps: Vec<Step>,
    /// Which steps have not ended: the name the program gave each, and its place in the whole count.
    open: Vec<(String, usize)>,
    part: String,
    text: String,
    /// Something to show has changed since it was last asked for.
    fresh: bool,
}
impl Follow {
    pub fn new(member: Who) -> Follow {
        Follow::by(member, now_ms)
    }
    pub fn by(member: Who, clock: fn() -> i64) -> Follow {
        let now = clock();
        Follow {
            member,
            clock,
            began: now,
            last: now,
            at: now,
            state: None,
            n: 0,
            steps: vec![],
            open: vec![],
            part: String::new(),
            text: String::new(),
            fresh: true,
        }
    }
    /// Has anything changed since this was last asked?
    /// Something of his answer itself has come.
    pub fn spoke(&self) -> bool {
        !self.text.trim().is_empty()
    }
    pub fn changed(&mut self) -> bool {
        std::mem::take(&mut self.fresh)
    }
    fn mood(&mut self, m: Mood) {
        if self.state != Some(m) {
            self.state = Some(m);
            self.at = (self.clock)();
            self.fresh = true;
        }
    }
    fn say(&mut self, key: &str, more: &str) {
        if self.part != key {
            self.part = key.to_string();
            self.text.clear();
        }
        if len(&self.text) < 40_000 {
            self.text += more;
        }
        self.mood(Mood::Write);
        self.fresh = true;
    }
    /// Its place in `steps`, unless it is one of the old ones no longer kept.
    fn kept(&mut self, nth: usize) -> Option<&mut Step> {
        let gone = self.n - self.steps.len();
        self.steps.get_mut(nth.checked_sub(gone)?)
    }
    fn start(&mut self, key: String, s: Step) {
        if let Some(nth) = self.open.iter().find(|(k, _)| *k == key).map(|x| x.1) {
            if let Some(was) = self.kept(nth).filter(|was| was.name.is_empty() && !s.name.is_empty()) {
                (was.what, was.name) = (s.what, s.name);
            }
            return;
        }
        self.open.push((key, self.n));
        self.steps.push(Step { at: (self.clock)(), ..s });
        self.n += 1;
        if self.steps.len() > 40 {
            self.steps.remove(0);
        }
        self.state = None;
        self.fresh = true;
    }
    fn end(&mut self, key: &str, ok: Option<bool>) {
        let Some(i) = self.open.iter().position(|(k, _)| k == key) else { return };
        let (nth, now) = (self.open.remove(i).1, (self.clock)());
        if let Some(x) = self.kept(nth) {
            x.ms = Some(now - x.at);
            x.ok = ok;
        }
        self.at = now;
        self.fresh = true;
    }
    /// Takes one line of the program's output, and says whether the reply needs it kept.
    pub fn line(&mut self, text: &str) -> bool {
        let Ok(e) = serde_json::from_str::<Value>(text) else { return true };
        if !(e.is_object() || e.is_array()) {
            return true;
        }
        self.last = (self.clock)();
        match self.member {
            Who::Claude => self.claude(&e),
            Who::Chatgpt => self.chatgpt(&e),
            Who::Gemini => self.gemini(&e),
            _ => true,
        }
    }
    fn claude(&mut self, e: &Value) -> bool {
        let of = |v: &Value| v.as_array().cloned().unwrap_or_default();
        match e["type"].as_str().unwrap_or("") {
            "stream_event" => {
                match e["event"]["content_block"]["type"].as_str() {
                    Some("thinking") => self.mood(Mood::Think),
                    Some("text") => {
                        self.text.clear();
                        self.mood(Mood::Write);
                    }
                    _ => {}
                }
                let d = &e["event"]["delta"];
                if let Some(t) = d["text"].as_str().filter(|_| d["type"] == "text_delta") {
                    self.say("claude", t);
                }
                return false;
            }
            "assistant" => {
                for b in of(&e["message"]["content"]).iter().filter(|b| b["type"] == "tool_use") {
                    self.start(key(&b["id"]), step(b["name"].as_str().unwrap_or(""), &b["input"]));
                }
            }
            "user" => {
                for b in of(&e["message"]["content"]).iter().filter(|b| b["type"] == "tool_result") {
                    self.end(&key(&b["tool_use_id"]), Some(b["is_error"] != true));
                }
            }
            _ => {}
        }
        e["type"] == "result" || e["type"] == "rate_limit_event"
    }
    fn gemini(&mut self, e: &Value) -> bool {
        let s = &e["step_update"];
        if e["event"] != "step_update" || !s.is_object() {
            return e["event"] != "init";
        }
        let at = s["step_index"].as_i64();
        // It does not always say that a tool finished. Once it is answering again the tool is over, and how it went stays unknown.
        if s["step_type"] == "agent_response" {
            let before = |k: &String| k.parse::<i64>().ok().zip(at).is_some_and(|(k, at)| k < at);
            for k in self.open.iter().map(|x| x.0.clone()).filter(before).collect::<Vec<_>>() {
                self.end(&k, None);
            }
            match s["text_delta"].as_str().filter(|t| !t.is_empty()) {
                Some(t) => self.say(&key(&s["step_index"]), t),
                None => self.mood(Mood::Think),
            }
        }
        if s["step_type"] == "tool" {
            let i = &s["tool_info"];
            let p = i["parameters"].as_str().map(|p| serde_json::from_str(p).unwrap_or(Value::Object(Map::new())));
            let name = s["tool_name"].as_str().or(i["name"].as_str()).unwrap_or("");
            self.start(key(&s["step_index"]), step(name, p.as_ref().unwrap_or(&i["parameters"])));
            if s["state"].as_str().is_some_and(|x| !x.is_empty() && x != "ACTIVE") {
                self.end(&key(&s["step_index"]), Some(!truthy(&i["error"])));
            }
        }
        false
    }
    fn chatgpt(&mut self, e: &Value) -> bool {
        let i = &e["item"];
        if !i.is_object() {
            return re!(r"error|failed|turn\.completed").is(e["type"].as_str().unwrap_or(""));
        }
        let (id, what) = (key(&i["id"]), i["type"].as_str().unwrap_or(""));
        if what == "reasoning" {
            self.mood(Mood::Think);
        }
        if what == "agent_message" {
            self.mood(Mood::Write);
            if let Some(t) = i["text"].as_str().filter(|t| !t.is_empty()) {
                self.text.clear();
                self.say(&id, t);
            }
        }
        let list: Vec<(String, Step)> = match what {
            "file_change" => {
                let one = |c: &Value| {
                    let tool = if c["kind"] == "add" { "write" } else { "edit" };
                    (format!("{id}:{}", c["path"].as_str().unwrap_or("")), step(tool, c))
                };
                i["changes"].as_array().into_iter().flatten().map(one).collect()
            }
            "command_execution" | "web_search" | "todo_list" => vec![(id, step(what, i))],
            _ => vec![],
        };
        for (k, s) in list {
            self.start(k.clone(), s);
            if e["type"] == "item.completed" {
                self.end(&k, Some(i["status"] != "failed" && !truthy(&i["exit_code"])));
            }
        }
        what == "error"
    }
    pub fn view(&self) -> Live {
        let text = tail(&talk_of(&self.text), 1500).to_string();
        Live { state: self.state, at: self.at, last: self.last, n: self.n, steps: self.latest(), text }
    }
    /// What stays with the message afterwards. A step that never reported its end is not called a success.
    pub fn sum(&self) -> Did {
        let steps = self.latest().into_iter().map(|s| Step { at: 0, ..s }).collect();
        Did { n: self.n, ms: (self.clock)() - self.began, steps }
    }
    fn latest(&self) -> Vec<Step> {
        self.steps[self.steps.len().saturating_sub(8)..].to_vec()
    }
}
fn unset(n: &i64) -> bool {
    *n == 0
}
fn key(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_string)
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(false) => false,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// A program a member wrote to work out a file, or None.
pub fn program_in(text: &str) -> Option<String> {
    let m = re!(CODE).find(text)?;
    let body = &text[m.group(1)?];
    let inside = re!(r"^\s*```[\w-]*\r?\n([\s\S]*?)\r?\n```\s*$").take(body, 1);
    Some(inside.unwrap_or(body).to_string())
}
const CODE: &str = r"<<<CODE [^\n>]*>>>\r?\n([\s\S]*?)\r?\n<<<END>>>";
/// The same reply with what the program gave standing where the program was.
pub fn with_result(text: &str, file: &str, body: &str) -> String {
    match re!(CODE).find(text) {
        Some(m) => format!("{}<<<FILE {file}>>>\n{body}\n<<<END>>>{}", &text[..m.start()], &text[m.end()..]),
        None => text.to_string(),
    }
}
/// A line of what a program said, short enough to show, with no address of anyone in it.
pub fn plain_words(s: &str) -> String {
    brief(&re!(r#"[^\s@"]+@[^\s@"]+"#).swap(s, "‹بريد›"), 300)
}
