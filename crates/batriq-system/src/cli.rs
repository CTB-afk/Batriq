//! Models reached through a program of their own on this computer, by its command line: LM Studio's `lms`, and OpenCode.
//! The question goes in by its input, never among its arguments, where any program could read it. Nothing here installs, downloads or signs in.
use crate::api::{Offered, Question, Served};
use crate::programs::{MemberError, Reply, Trouble};
use crate::run::{Cut, Out, Program, Way, exec_with};
use batriq_core::link::{Caps, Link, Maker, at_least};
use batriq_core::model::Spent;
use batriq_core::re;
use batriq_core::text::{Find, tail, trim};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// A model on this computer is first read from the disk, and a big one takes its time.
const WHOLE: Duration = Duration::from_secs(20 * 60);
/// Batriq's own agent in OpenCode: it writes, and has nothing to do anything with.
const AGENT: &str = "batriq";

fn env(name: &str) -> PathBuf {
    std::env::var_os(name).unwrap_or_default().into()
}
/// Where the program is: where he said, or in the places its maker puts it. A script is not taken: Windows would hand its words to a shell.
pub fn command(l: &Link) -> Option<Program> {
    if let Some(fake) = std::env::var_os("BATRIQ_FAKE") {
        return Some(vec![
            fake.to_string_lossy().into_owned(),
            if l.maker == Maker::LmsCli { "lms" } else { "opencode" }.into(),
        ]);
    }
    let one = |p: PathBuf| {
        let exe = p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"));
        (exe && p.is_absolute() && p.is_file()).then(|| vec![p.to_string_lossy().into_owned()])
    };
    if !l.tool.is_empty() {
        return one(PathBuf::from(&l.tool));
    }
    let (home, npm) = (env("USERPROFILE"), env("APPDATA").join("npm/node_modules"));
    let places = match l.maker {
        Maker::LmsCli => vec![home.join(".lmstudio/bin/lms.exe"), home.join(".cache/lm-studio/bin/lms.exe")],
        Maker::OpenCode => {
            let own = "opencode-windows-x64/bin/opencode.exe";
            vec![
                npm.join("opencode-ai/node_modules").join(own),
                npm.join(own),
                home.join(".opencode/bin/opencode.exe"),
                env("LOCALAPPDATA").join("opencode/opencode.exe"),
            ]
        }
        _ => vec![],
    };
    places.into_iter().find_map(one)
}
fn missing(l: &Link) -> MemberError {
    let n = l.maker.name();
    let text = if l.tool.is_empty() {
        format!("{n} غير مثبت على هذا الجهاز، أو في مكان غير معتاد. تقدر تختار ملفه بنفسك.")
    } else {
        format!("ملف {n} ليس في المكان الذي اخترته.")
    };
    MemberError::new(text, Trouble::Other)
}
/// OpenCode as Batriq starts it: with no tool of any kind, no sharing, no change to itself, and nothing taken from the folder it is in.
fn settings() -> Vec<(&'static str, String)> {
    let own = json!({
        "share": "disabled",
        "autoupdate": false,
        "agent": { AGENT: {
            "mode": "primary",
            "prompt": "Answer the request with text only. You have no tools.",
            "permission": { "*": "deny" },
            "tools": { "*": false }
        } }
    });
    vec![
        ("OPENCODE_CONFIG_CONTENT", own.to_string()),
        ("OPENCODE_DISABLE_AUTOUPDATE", "1".into()),
        ("OPENCODE_DISABLE_PROJECT_CONFIG", "1".into()),
        ("OPENCODE_DISABLE_CLAUDE_CODE", "1".into()),
        ("OPENCODE_DISABLE_LSP_DOWNLOAD", "1".into()),
    ]
}
/// An empty folder that is gone afterwards. OpenCode tells its model where it stands, so the name of his account must not be in it.
struct Empty(PathBuf);
impl Empty {
    fn new() -> std::io::Result<Empty> {
        let base = std::env::var_os("PUBLIC").map_or_else(std::env::temp_dir, PathBuf::from);
        let at = base.join(format!("batriq-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir(&at)?;
        Ok(Empty(at))
    }
}
impl Drop for Empty {
    fn drop(&mut self) {
        // only when it is still empty: nothing of anybody's is deleted
        let _ = std::fs::remove_dir(&self.0);
    }
}
struct Tool<'a> {
    link: &'a Link,
    cmd: Program,
    env: Vec<(&'static str, String)>,
    at: Empty,
}
impl<'a> Tool<'a> {
    fn new(link: &'a Link) -> Result<Tool<'a>, MemberError> {
        let cmd = command(link).ok_or_else(|| missing(link))?;
        let at = Empty::new().map_err(|e| MemberError::new(format!("تعذر تجهيز مجلد للطلب: {e}"), Trouble::Other))?;
        let mut env = if link.maker == Maker::OpenCode { settings() } else { vec![] };
        // a trial gives it a home of its own, so that no account of his is near
        #[cfg(debug_assertions)]
        if let Ok(home) = std::env::var("BATRIQ_CLI_HOME") {
            for k in ["XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_STATE_HOME", "XDG_CACHE_HOME"] {
                env.push((k, format!("{home}/{}", k.to_lowercase())));
            }
        }
        env.push(("NO_COLOR", "1".into()));
        Ok(Tool { link, cmd, env, at })
    }
    async fn run(
        &self,
        args: &[&str],
        input: &str,
        limit: u64,
        stop: &CancellationToken,
        ear: Option<&crate::api::Ear>,
    ) -> Out {
        let args: Vec<String> = args.iter().map(|x| x.to_string()).collect();
        let env: Vec<(&str, &str)> = self.env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let mut hear = |line: &str| {
            if let (Some(e), Ok(j)) = (ear, serde_json::from_str::<Value>(line))
                && j["type"] == "text"
                && let Some(t) = j["part"]["text"].as_str()
            {
                let d = json!({ "type": "text_delta", "text": t });
                e(&json!({ "type": "stream_event", "event": { "delta": d } }).to_string());
            }
            true
        };
        let way = Way {
            cwd: Some(self.at.0.as_path()),
            input,
            limit: Duration::from_secs(limit),
            stop: stop.clone(),
            lines: Some(&mut hear),
        };
        exec_with(&self.cmd, &args, way, &env).await
    }
    fn wrong(&self, r: &Out) -> MemberError {
        let n = self.link.label();
        match r.why {
            Some(Cut::Stopped) => return MemberError::new("أوقفته أنت.", Trouble::Stopped),
            Some(Cut::Late) => return MemberError::new(format!("لم يرد {n} خلال الوقت المحدد."), Trouble::Slow),
            None => {}
        }
        let raw = if trim(&r.err).is_empty() { &r.out } else { &r.err };
        let raw = batriq_core::secrets::hide(&plain(raw)).0;
        let raw = re!(r#"[^\s@"]+@[^\s@"]+"#).swap(tail(trim(&raw), 400), "‹بريد›").to_string();
        let (text, kind) =
            if re!(r"out of memory|insufficient.*(memory|resources)|not enough.*memory|guardrail", "i").is(&raw) {
                (format!("ذاكرة الجهاز لا تكفي لتشغيل {n} الآن."), Trouble::Other)
            } else if re!(r"model.{0,40}not found|ProviderModelNotFound|no model|cannot find a model", "i").is(&raw) {
                (format!("النموذج «{}» غير موجود في {}.", self.link.model, self.link.maker.name()), Trouble::Other)
            } else if re!(r"quota|rate.?limit|\b429\b|insufficient.*(credit|balance)", "i").is(&raw) {
                (format!("وصل {n} إلى حد الاستخدام."), Trouble::Limit)
            } else if re!(r"unauthori[sz]ed|\b401\b|log ?in|sign in|api key", "i").is(&raw) {
                (format!("{n} يحتاج تسجيل دخول من برنامج {}.", self.link.maker.name()), Trouble::Login)
            } else if re!(r"ECONNREFUSED|not running|failed to connect|unable to connect|fetch failed", "i").is(&raw) {
                (format!("{} غير شغال الآن. افتحه، ثم جرّب.", self.link.maker.name()), Trouble::Net)
            } else {
                (format!("لم يرد {n}."), Trouble::Other)
            };
        let said = if raw.is_empty() { String::new() } else { format!(" قال: {raw}") };
        MemberError::new(text + &said, kind)
    }
}
/// Without the signs that colour a terminal.
fn plain(s: &str) -> String {
    re!(r"\x1b\[[0-9;?]*[A-Za-z]").swap(s, "").replace('\r', "")
}
fn list(s: &str) -> Vec<Value> {
    // a line of its own may come before the list
    let at = s.find('[').unwrap_or(0);
    serde_json::from_str::<Vec<Value>>(trim(&s[at..])).unwrap_or_default()
}
fn of_lms(s: &str) -> Vec<Offered> {
    let one = |m: &Value| {
        let id = ["modelKey", "path", "identifier"].iter().find_map(|k| m[*k].as_str())?.to_string();
        // through LM Link a model may be on another computer. That is not here, so it is not offered as if it were
        if m["deviceIdentifier"].as_str().is_some_and(|d| !d.is_empty())
            || m["type"].as_str().is_some_and(|t| t != "llm")
        {
            return None;
        }
        let caps = Caps {
            ok: Some(true),
            context: m["contextLength"].as_f64().or(m["maxContextLength"].as_f64()),
            images: Some(false),
            ..Default::default()
        };
        Some(Offered { name: m["displayName"].as_str().unwrap_or(&id).to_string(), id, caps })
    };
    list(s).iter().filter_map(one).collect()
}
fn of_opencode(s: &str) -> Vec<Offered> {
    let id = |l: &str| re!(r"^[\w.-]+/[\w./:@-]+$").is(l);
    let all = s.lines().map(trim).filter(|l| id(l));
    all.map(|l| Offered {
        id: l.into(),
        name: l.into(),
        caps: Caps { ok: Some(true), images: Some(false), ..Default::default() },
    })
    .collect()
}
/// The models that are on this computer already, or that his OpenCode is signed in for.
pub async fn models(s: &Served) -> Result<Vec<Offered>, MemberError> {
    let t = Tool::new(&s.link)?;
    let lms = s.link.maker == Maker::LmsCli;
    let args: &[&str] = if lms { &["ls", "--llm", "--json"] } else { &["models"] };
    let r = t.run(args, "", 60, &CancellationToken::new(), None).await;
    if r.why.is_some() || r.code != Some(0) {
        return Err(t.wrong(&r));
    }
    let out = plain(&r.out);
    Ok(if lms { of_lms(&out) } else { of_opencode(&out) })
}
/// Which of LM Studio's models are in memory now.
pub async fn loaded(s: &Served) -> Option<Vec<String>> {
    let t = Tool::new(&s.link).ok()?;
    let r = t.run(&["ps", "--json"], "", 20, &CancellationToken::new(), None).await;
    (r.code == Some(0)).then(|| of_lms(&plain(&r.out)).into_iter().map(|o| o.id).collect())
}
/// Is the program here, and does it have this model? Nothing is asked of the model itself.
pub async fn probe(s: &Served) -> Caps {
    let now = if s.link.maker == Maker::LmsCli { loaded(s).await } else { None };
    match models(s).await {
        Ok(l) => l.into_iter().find(|o| o.id == s.link.model).map_or_else(
            || Caps {
                ok: Some(false),
                why: format!("النموذج «{}» غير موجود في {}.", s.link.model, s.link.maker.name()),
                ..Default::default()
            },
            |o| Caps { loaded: now.map(|l| l.contains(&o.id)), ..o.caps },
        ),
        Err(e) => Caps { ok: Some(false), why: e.text, ..Default::default() },
    }
}
pub async fn ask(s: &Served, mut q: Question) -> Result<Reply, MemberError> {
    let l = &s.link;
    if !q.images.is_empty() {
        q.prompt += "\n\n(مع هذا الطلب صور لا تصلك، لأنك نموذج نص فقط. لا تقل إنك رأيتها.)";
    }
    if l.caps.context.is_some_and(|c| at_least(&q.prompt) as f64 > c) {
        let text = format!("الطلب أطول مما يقرأه {} مرة واحدة.", l.label());
        return Err(MemberError::new(text, Trouble::Other));
    }
    let t = Tool::new(l)?;
    let (text, spent) = if l.maker == Maker::LmsCli { by_lms(&t, &q).await? } else { by_opencode(&t, &q).await? };
    let text = crate::api::aloud(&text);
    if text.is_empty() {
        return Err(MemberError::new(format!("رد {} فاضي.", l.label()), Trouble::Other));
    }
    Ok(Reply { text, spent: Some(Spent { models: vec![l.model.clone()], ..spent }), ..Default::default() })
}
async fn by_lms(t: &Tool<'_>, q: &Question) -> Result<(String, Spent), MemberError> {
    let args = ["chat", &t.link.model, "-p", "Do what the following text asks.", "--dont-fetch-catalog", "-y"];
    let r = t.run(&args, &q.prompt, WHOLE.as_secs(), &q.stop, None).await;
    if r.why.is_some() || r.code != Some(0) || trim(&r.out).is_empty() {
        return Err(t.wrong(&r));
    }
    Ok((plain(&r.out), Spent::default()))
}
/// What it said in this run or in the record of it, whether it ended by itself, and what it cost.
#[derive(Debug, Default, PartialEq)]
struct Heard {
    text: String,
    over: bool,
    /// It did something, which it must not be able to.
    acted: bool,
    wrong: String,
    session: String,
    read: Option<f64>,
    wrote: Option<f64>,
    cost: Option<f64>,
}
impl Heard {
    fn part(&mut self, p: &Value) {
        match p["type"].as_str() {
            Some("text") => self.text += p["text"].as_str().unwrap_or(""),
            Some("tool") => self.acted |= p["state"]["status"] == "completed",
            Some("step-finish") => {
                self.over = p["reason"] != "tool-calls";
                let add = |a: &mut Option<f64>, b: &Value| {
                    if let Some(b) = b.as_f64() {
                        *a = Some(a.unwrap_or(0.0) + b);
                    }
                };
                add(&mut self.read, &p["tokens"]["input"]);
                add(&mut self.wrote, &p["tokens"]["output"]);
                add(&mut self.cost, &p["cost"]);
            }
            _ => {}
        }
    }
    fn events(out: &str) -> Heard {
        let mut h = Heard::default();
        for j in out.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
            if let Some(s) = j["sessionID"].as_str() {
                h.session = s.into();
            }
            if j["type"] == "error" {
                let e = &j["error"];
                h.wrong = e["data"]["message"].as_str().or(e["name"].as_str()).unwrap_or("error").into();
            }
            h.part(&j["part"]);
        }
        h
    }
    /// The same talk as OpenCode keeps it. Its first line may be a word of its own.
    fn record(out: &str) -> Option<Heard> {
        let j: Value = serde_json::from_str(trim(&out[out.find('{')?..])).ok()?;
        let mut h = Heard { session: j["info"]["id"].as_str().unwrap_or("").into(), ..Default::default() };
        for m in j["messages"].as_array()?.iter().filter(|m| m["info"]["role"] == "assistant") {
            if let Some(e) = m["info"]["error"].as_object() {
                h.wrong = e.get("data").and_then(|d| d["message"].as_str()).unwrap_or("error").into();
            }
            m["parts"].as_array().into_iter().flatten().for_each(|p| h.part(p));
        }
        Some(h)
    }
}
/// It may close before it has printed the end of a quick answer (seen in 1.14.48), so what it kept is read too. The talk it kept is Batriq's own, and is deleted after.
async fn by_opencode(t: &Tool<'_>, q: &Question) -> Result<(String, Spent), MemberError> {
    let title = format!("batriq-{}", uuid::Uuid::new_v4().simple());
    let args = ["run", "--pure", "--agent", AGENT, "--model", &t.link.model, "--format", "json", "--title", &title];
    let r = t.run(&args, &q.prompt, WHOLE.as_secs(), &q.stop, q.ear.as_ref()).await;
    let mut h = Heard::events(&r.out);
    let free = CancellationToken::new();
    if h.session.is_empty() {
        let l = t.run(&["session", "list", "--format", "json"], "", 20, &free, None).await;
        let mine = list(&plain(&l.out)).into_iter().find(|x| x["title"] == title.as_str());
        h.session = mine.and_then(|x| x["id"].as_str().map(String::from)).unwrap_or_default();
    }
    if !h.session.is_empty() {
        if r.why.is_none() && !h.over {
            let e = t.run(&["export", &h.session], "", 30, &free, None).await;
            h = Heard::record(&plain(&e.out)).filter(|x| x.session == h.session).unwrap_or(h);
        }
        t.run(&["session", "delete", &h.session], "", 20, &free, None).await;
    }
    if h.acted {
        // the walls did not hold: what came after is not trusted
        return Err(MemberError::new("OpenCode استعمل أداة مع أنها ممنوعة، فما أخذنا رده.", Trouble::Other));
    }
    if r.why.is_some() || !h.wrong.is_empty() || trim(&h.text).is_empty() {
        let err = if h.wrong.is_empty() { r.err.clone() } else { h.wrong };
        return Err(t.wrong(&Out { err, out: String::new(), ..r }));
    }
    if !h.over {
        return Err(MemberError::new(format!("انقطع رد {} قبل ما يكمله.", t.link.label()), Trouble::Net));
    }
    Ok((h.text, Spent { read: h.read, wrote: h.wrote, cost: h.cost.filter(|c| *c > 0.0), ..Default::default() }))
}
/// The version of the program, as it says it.
pub async fn version(l: &Link) -> Option<String> {
    let t = Tool::new(l).ok()?;
    let r = t
        .run(&[if l.maker == Maker::LmsCli { "version" } else { "--version" }], "", 15, &CancellationToken::new(), None)
        .await;
    re!(r"\d+\.\d+(?:\.\d+)?").take(&plain(&r.out), 0).map(String::from)
}
/// Is this file one that can be asked at all?
pub fn fits(p: &Path) -> bool {
    p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_a_program_lists_is_read_and_another_computers_model_is_not_here() {
        let l = of_lms(
            r#"note
[{"type":"llm","modelKey":"qwen/a","displayName":"A","maxContextLength":32768,"deviceIdentifier":null},
 {"type":"embedding","modelKey":"e"},{"type":"llm","modelKey":"far/b","deviceIdentifier":"desk-2"}]"#
                .trim_start_matches("note"),
        );
        assert_eq!(l.len(), 1);
        assert!(l[0].id == "qwen/a" && l[0].caps.context == Some(32768.0));
        let l = of_opencode("opencode/free\nlmstudio/qwen/a:4b\nsome words here\n");
        assert_eq!(l.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["opencode/free", "lmstudio/qwen/a:4b"]);
    }
    #[test]
    fn an_answer_that_was_not_printed_to_its_end_is_not_whole() {
        let h = Heard::events(
            "{\"type\":\"step_start\",\"sessionID\":\"s1\",\"part\":{\"type\":\"step-start\"}}\n{\"type\":\"text\",\"sessionID\":\"s1\",\"part\":{\"type\":\"text\",\"text\":\"نص\"}}\n",
        );
        assert!(h.session == "s1" && h.text == "نص" && !h.over);
        let h = Heard::record(r#"Exporting
{"info":{"id":"s1"},"messages":[{"info":{"role":"user"},"parts":[{"type":"text","text":"سؤال"}]},{"info":{"role":"assistant"},"parts":[{"type":"text","text":"جواب"},{"type":"step-finish","reason":"stop","cost":0,"tokens":{"input":12,"output":5}}]}]}"#).unwrap();
        assert!(h.over && h.text == "جواب" && h.read == Some(12.0) && !h.acted, "{h:?}");
        let used = r#"{"type":"tool_use","sessionID":"s","part":{"type":"tool","state":{"status":"completed"}}}"#;
        assert!(Heard::events(used).acted);
    }
}
