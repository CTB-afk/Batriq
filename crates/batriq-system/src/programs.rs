//! Each member through its vendor's official program on this computer, signed in by the owner through his browser. No API key is used.
use crate::run::{Cut, Lines, Out, Program, Scratch, Way, exec};
use batriq_core::limits::{Window, claude_event};
use batriq_core::live::plain_words;
use batriq_core::model::{Spent, Who};
use batriq_core::project::any_picture;
use batriq_core::re;
use batriq_core::text::{Find, head, len, tail, trim};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

fn env(name: &str) -> PathBuf {
    std::env::var_os(name).unwrap_or_default().into()
}
/// `BATRIQ_FAKE` points at a stand-in program, so tests never spend the owner's subscription.
pub fn faked() -> bool {
    std::env::var_os("BATRIQ_FAKE").is_some()
}
/// In a trial that presses every button, nothing may reach his desktop: not his browser, not his clipboard, not a window of Windows.
/// What would have happened is written down instead. The app as it is released does not know this at all.
pub fn stays_in(what: &str) -> bool {
    #[cfg(debug_assertions)]
    if let Some(f) = std::env::var_os("BATRIQ_STAY_IN") {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
            let _ = std::io::Write::write_all(&mut f, format!("{}\n", what.replace('\n', " ")).as_bytes());
        }
        return true;
    }
    let _ = what;
    false
}
// ---- more than one account ----
/// Where the program of a member keeps his sign-in now, when it is not its usual place. Its own maker gave it a name for this.
static HOMES: RwLock<Vec<(Who, PathBuf)>> = RwLock::new(vec![]);
/// How the program of this member is told where its account is. Some have no way for it.
pub fn home_name(m: Who) -> Option<&'static str> {
    match m {
        Who::Claude => Some("CLAUDE_CONFIG_DIR"),
        Who::Chatgpt => Some("CODEX_HOME"),
        _ => None,
    }
}
/// From now on his program works with the account that is in this folder, or with its usual one.
pub fn set_home(m: Who, at: Option<PathBuf>) {
    let mut l = HOMES.write().unwrap_or_else(PoisonError::into_inner);
    l.retain(|x| x.0 != m);
    l.extend(at.map(|p| (m, p)));
}
/// What this program has to be told of it, when it is one of theirs.
pub fn home_of(cmd: &[String]) -> Option<(&'static str, PathBuf)> {
    let l = HOMES.read().unwrap_or_else(PoisonError::into_inner);
    let (m, at) = l.iter().find(|x| command(x.0).is_some_and(|c| cmd.starts_with(&c)))?;
    Some((home_name(*m)?, at.clone()))
}
/// Where the member's program is, or None when it is not on this computer.
pub fn command(m: Who) -> Option<Program> {
    let first = |l: Vec<PathBuf>| l.into_iter().find(|p| p.exists()).map(|p| vec![p.to_string_lossy().into_owned()]);
    if let Some(fake) = std::env::var_os("BATRIQ_FAKE") {
        return Some(vec![fake.to_string_lossy().into_owned(), m.id().into()]);
    }
    let npm = env("APPDATA").join("npm/node_modules");
    match m {
        Who::Claude => first(vec![
            npm.join("@anthropic-ai/claude-code/bin/claude.exe"),
            env("USERPROFILE").join(".local/bin/claude.exe"),
        ]),
        Who::Chatgpt => {
            // the program itself, without the small script npm puts before it
            let own = "vendor/x86_64-pc-windows-msvc";
            let pack = npm.join("@openai/codex");
            let places = [pack.join("node_modules/@openai/codex-win32-x64"), npm.join("@openai/codex-win32-x64"), pack];
            let mut l: Vec<PathBuf> =
                places.iter().flat_map(|p| ["bin", "codex"].map(|d| p.join(own).join(d).join("codex.exe"))).collect();
            l.push(env("LOCALAPPDATA").join("Programs/OpenAI/Codex/bin/codex.exe"));
            first(l)
        }
        Who::Gemini => first(vec![env("LOCALAPPDATA").join("agy/bin/agy.exe")]),
        _ => None,
    }
}
fn words(l: &[&str]) -> Vec<String> {
    l.iter().map(|x| x.to_string()).collect()
}
fn program(m: Who) -> &'static str {
    m.card().map_or("", |c| c.program)
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Status {
    pub installed: bool,
    pub ready: bool,
    pub note: String,
}
/// Is the program here, and is it signed in with an account (not an API key)? Addresses are never returned.
pub async fn check(m: Who) -> Status {
    let Some(cmd) = command(m) else {
        return Status {
            note: format!("برنامج {} غير موجود على هذا الجهاز", program(m)), ..Default::default()
        };
    };
    let args = match m {
        Who::Claude => words(&["auth", "status", "--json"]),
        Who::Chatgpt => words(&["login", "status"]),
        _ => words(&["login", "--status"]),
    };
    let r = exec(&cmd, &args, Way::default()).await;
    let text = format!("{}{}", r.out, r.err);
    let says = |p: &str| batriq_core::text::pattern(p, "i").is(&text);
    let (ready, key) = match m {
        Who::Claude => {
            let j: Value = serde_json::from_str(&r.out).unwrap_or_default();
            let (inside, account) = (j["loggedIn"] == true, j["authMethod"] == "claude.ai");
            (inside && account, inside && !account)
        }
        Who::Chatgpt => (says("logged in using chatgpt"), says("api key")),
        _ => (says("signed in as") && says("oauth"), says("api key")),
    };
    let note = match (ready, key) {
        (true, _) => "مسجّل بحسابك",
        (_, true) => "مسجّل بمفتاح API، وهذا التطبيق لا يستخدمه",
        _ => "لم تسجّل الدخول بعد",
    };
    Status { installed: true, ready, note: note.into() }
}

/// What the owner can do about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Trouble {
    #[default]
    Other,
    /// He stopped it himself.
    Stopped,
    Slow,
    /// The subscription window is used up.
    Limit,
    /// A sign-in is needed.
    Login,
    /// He could not reach his service.
    Net,
    /// Only his pictures are used up: he still writes and reviews.
    Paint,
}
#[derive(Debug, Clone, thiserror::Error)]
#[error("{text}")]
pub struct MemberError {
    pub text: String,
    pub kind: Trouble,
    pub windows: Vec<Window>,
    /// When he can be asked again, if his program said so.
    pub again: Option<i64>,
}
impl MemberError {
    pub fn new(text: impl Into<String>, kind: Trouble) -> MemberError {
        MemberError { text: text.into(), kind, windows: vec![], again: None }
    }
}
/// A program says in many ways that nothing answered it. A service that is down for a moment is the same for the work: later, not again at once.
fn no_way_out(s: &str) -> bool {
    re!(r"\b(?:ENOTFOUND|ECONNREFUSED|ECONNRESET|ETIMEDOUT|EAI_AGAIN|ENETUNREACH|EHOSTUNREACH)\b|getaddrinfo|network (?:error|is unreachable)|connection (?:error|refused|reset|timed out)|fetch failed|unable to connect|error sending request|dns error|no internet|overloaded|service unavailable|bad gateway|\b(?:502|503|529)\b", "i").is(s)
}
fn plain(m: Who, r: &Out) -> MemberError {
    let name = m.name();
    match r.why {
        Some(Cut::Stopped) => return MemberError::new("أوقفته أنت.", Trouble::Stopped),
        Some(Cut::Late) => return MemberError::new(format!("لم يرد {name} خلال الوقت المحدد."), Trouble::Slow),
        None => {}
    }
    let raw = if trim(&r.err).is_empty() { trim(&r.out) } else { trim(&r.err) };
    let raw = re!(r#"[^\s@"]+@[^\s@"]+"#).swap(raw, "‹بريد›");
    let raw = tail(&raw, 500);
    if re!(r"usage limit|rate.?limit|quota|limit reached|out of .*messages|resource.?exhausted|\b429\b", "i").is(raw) {
        return MemberError::new(format!("وصل {name} إلى حد الاستخدام في اشتراكك."), Trouble::Limit);
    }
    if re!(r"not logged in|unauthori[sz]ed|\b401\b|sign in|log ?in", "i").is(raw) {
        return MemberError::new(format!("{name} يحتاج تسجيل دخول. افتح «الفريق والحصص» وسجّل دخوله."), Trouble::Login);
    }
    if no_way_out(raw) {
        return MemberError::new(format!("ما قدر {name} يوصل لخدمته: الاتصال مقطوع."), Trouble::Net);
    }
    let code = r.code.map_or("-1".into(), |c| c.to_string());
    MemberError::new(
        if raw.is_empty() {
            format!("توقف {} دون رسالة (رمز {code}).", program(m))
        } else {
            raw.to_string()
        },
        Trouble::Other,
    )
}
fn missing(m: Who) -> MemberError {
    MemberError::new(format!("برنامج {} غير موجود على هذا الجهاز.", program(m)), Trouble::Login)
}
fn broken(e: std::io::Error) -> MemberError {
    MemberError::new(plain_words(&e.to_string()), Trouble::Other)
}
fn objects(out: &str) -> Vec<Value> {
    out.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

pub struct Ask<'a> {
    pub prompt: &'a str,
    pub cwd: &'a Path,
    /// Pictures inside `cwd` that he should look at.
    pub images: &'a [String],
    pub stop: CancellationToken,
    /// The owner gave the team full access to this computer: the program works in `cwd` with all its tools and asks nobody.
    pub full: bool,
    /// This turn may look things up on the internet, and gets nothing else: no files, no commands.
    pub web: bool,
    pub effort: Option<&'a str>,
    pub model: Option<&'a str>,
    pub lines: Lines<'a>,
    pub limit: Option<Duration>,
}
#[derive(Debug, Clone, Default)]
pub struct Reply {
    pub text: String,
    pub windows: Vec<Window>,
    /// What this turn used, as the program itself reports it. What it does not report stays None.
    pub spent: Option<Spent>,
}
/// agy takes the prompt as an argument, and Windows limits its length. A long one goes in a file inside an empty folder.
const ARG_LIMIT: usize = 20_000;

fn claude_args(a: &Ask, live: bool) -> Vec<String> {
    // No settings of the project itself: they can hold commands that run by themselves, and a project may come from somebody else.
    // Read is offered only when there is a picture to look at; anything not allowed is refused, never asked about.
    let mut l = words(&["-p", "--verbose", "--output-format", "stream-json"]);
    if live {
        l.push("--include-partial-messages".into());
    }
    if a.full {
        l.extend(words(&["--permission-mode", "bypassPermissions"]));
    } else {
        l.extend(words(&[
            "--tools",
            if a.web {
                "WebSearch,WebFetch"
            } else if a.images.is_empty() {
                ""
            } else {
                "Read"
            },
        ]));
        if a.web {
            l.extend(words(&["--allowedTools", "WebSearch,WebFetch"]));
        }
        l.extend(words(&["--permission-mode", "dontAsk"]));
    }
    l.extend(words(&[
        "--setting-sources",
        "",
        "--strict-mcp-config",
        "--mcp-config",
        r#"{"mcpServers":{}}"#,
        "--no-session-persistence",
        "--disable-slash-commands",
    ]));
    for (k, v) in [("--model", a.model), ("--effort", a.effort)] {
        l.extend(v.into_iter().flat_map(|v| [k.to_string(), v.to_string()]));
    }
    l
}
fn codex_args(a: &Ask, live: bool, file: &Path) -> Vec<String> {
    let mut l = words(&["exec", "--sandbox", if a.full { "danger-full-access" } else { "read-only" }]);
    l.extend(words(&["--skip-git-repo-check", "--ephemeral", "--ignore-user-config", "--color", "never"]));
    if a.web {
        l.extend(words(&["-c", r#"web_search="live""#]));
        for f in ["shell_tool", "unified_exec", "browser_use", "computer_use", "apps", "plugins"] {
            l.extend(["-c".into(), format!("features.{f}=false")]);
        }
    }
    if live {
        l.push("--json".into());
    }
    if let Some(m) = a.model {
        l.extend(words(&["-m", m]));
    }
    if let Some(e) = a.effort {
        l.extend(["-c".into(), format!("model_reasoning_effort=\"{e}\"")]);
    }
    l.extend(["-o".into(), file.to_string_lossy().into_owned()]);
    l.extend(a.images.iter().map(|i| format!("--image={}", a.cwd.join(i).display())));
    l.push("-".into());
    l
}
fn agy_args(a: &Ask, live: bool, prompt: String, dir: &Path) -> Vec<String> {
    let mut l = vec!["-p".into(), prompt, "--output-format".into(), if live { "stream-json" } else { "json" }.into()];
    if a.full {
        l.extend(["--dangerously-skip-permissions".into(), "--add-dir".into(), dir.to_string_lossy().into_owned()]);
    } else {
        l.extend(words(&["--mode", "plan"]));
        if a.web {
            l.push("--sandbox".into());
        }
    }
    l.push("--disable-slash-commands".into());
    match (a.model, a.effort) {
        (Some(m), e) => l.extend(["--model".into(), format!("{m}-{}", e.unwrap_or("high"))]),
        (None, Some(e)) => l.extend(words(&["--effort", e])),
        _ => {}
    }
    l
}
/// One turn through the official program. Read-only, unless the owner gave the team full access.
pub async fn ask(m: Who, mut a: Ask<'_>) -> Result<Reply, MemberError> {
    let cmd = command(m).ok_or_else(|| missing(m))?;
    let limit = a.limit.unwrap_or(Duration::from_secs(if a.full { 45 } else { 10 } * 60));
    let (lines, stop) = (a.lines.take(), a.stop.clone());
    let live = lines.is_some();
    if m == Who::Claude {
        let args = claude_args(&a, live);
        let r = exec(&cmd, &args, Way { cwd: Some(a.cwd), input: a.prompt, limit, stop, lines }).await;
        let all = objects(&r.out);
        let windows = all
            .iter()
            .filter(|x| x["type"] == "rate_limit_event")
            .filter_map(|x| claude_event(&x["rate_limit_info"]))
            .collect();
        let j = all.iter().rfind(|x| x["type"] == "result");
        let text = j.and_then(|j| j["result"].as_str()).map_or("", trim);
        let Some(j) = j.filter(|j| r.why.is_none() && !text.is_empty() && !matches!(&j["is_error"], Value::Bool(true)))
        else {
            let r = if text.is_empty() { r } else { Out { err: text.into(), ..r } };
            return Err(MemberError { windows, ..plain(m, &r) });
        };
        return Ok(Reply { text: text.into(), windows, spent: Some(spent_claude(j)) });
    }
    let dir = Scratch::new("turn").map_err(broken)?;
    let mine = |name: &str| dir.path().join(name);
    if m == Who::Chatgpt {
        let file = mine("reply.txt");
        let r = exec(&cmd, &codex_args(&a, live, &file), Way { cwd: Some(a.cwd), input: a.prompt, limit, stop, lines })
            .await;
        let text = std::fs::read(&file).map(|b| trim(&String::from_utf8_lossy(&b)).to_string()).unwrap_or_default();
        if r.why.is_some() || r.code != Some(0) || text.is_empty() {
            return Err(plain(m, &r));
        }
        let u = objects(&r.out).into_iter().rfind(|x| x["type"] == "turn.completed").unwrap_or_default();
        let n = |k: &str| u["usage"][k].as_f64();
        let models = a.model.iter().map(|m| m.to_string()).collect();
        let spent = Spent {
            models,
            read: n("input_tokens"),
            again: n("cached_input_tokens"),
            wrote: n("output_tokens"),
            ..Default::default()
        };
        return Ok(Reply { text, spent: Some(spent), ..Default::default() });
    }
    // Gemini works in an empty folder holding only what it needs for this turn.
    let mut prompt = a.prompt.to_string();
    if !a.full {
        for i in a.images {
            let name = Path::new(i).file_name().unwrap_or_default().to_string_lossy().into_owned();
            std::fs::copy(a.cwd.join(i), mine(&name)).map_err(broken)?;
            prompt = prompt.replace(i.as_str(), &name);
        }
    }
    let mut p = format!("Task:\n{prompt}");
    if len(&p) > ARG_LIMIT {
        std::fs::write(mine("request.md"), &prompt).map_err(broken)?;
        let place =
            if a.full { mine("request.md").display().to_string() } else { "request.md in the current folder".into() };
        p = format!("Task:\nRead the whole file {place} and do exactly what it asks. Reply with the result only.");
    }
    let args = agy_args(&a, live, p, dir.path());
    let r =
        exec(&cmd, &args, Way { cwd: Some(if a.full { a.cwd } else { dir.path() }), input: "", limit, stop, lines })
            .await;
    let (text, _) = agy_reply(&r)?;
    let spent = a.model.map(|m| Spent { models: vec![m.into()], ..Default::default() });
    Ok(Reply { text, spent, ..Default::default() })
}
fn spent_claude(j: &Value) -> Spent {
    let u = &j["usage"];
    let read: Vec<f64> = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"]
        .iter()
        .filter_map(|k| u[*k].as_f64())
        .collect();
    Spent {
        models: j["modelUsage"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default(),
        read: (!read.is_empty()).then(|| read.iter().sum()),
        again: u["cache_read_input_tokens"].as_f64(),
        wrote: u["output_tokens"].as_f64(),
        ..Default::default()
    }
}
/// The words of the reply, and the name of the conversation it belongs to.
fn agy_reply(r: &Out) -> Result<(String, Option<String>), MemberError> {
    let last = objects(&r.out).pop().map(|l| if l["event"] == "result" { l["result"].clone() } else { l });
    let j = last.or_else(|| serde_json::from_str(&r.out).ok()).unwrap_or_default();
    let body = ["response", "text", "content"].iter().filter_map(|k| j[*k].as_str()).map(trim).find(|t| !t.is_empty());
    let fine = j["is_error"] != true
        && j["status"].as_str().is_none_or(|s| s.is_empty() || re!("^(success|succeeded|completed|ok)$", "i").is(s));
    match body.filter(|_| fine && r.why.is_none()) {
        Some(b) => Ok((b.to_string(), j["conversation_id"].as_str().map(str::to_string))),
        None => Err(plain(Who::Gemini, r)),
    }
}

/// When a program says its quota starts again: "will reset after 4h27m28s", as milliseconds from now.
fn starts_again(text: &str) -> Option<i64> {
    let m = re!(r"reset (?:after|in) ((?:\d+d ?)?(?:\d+h ?)?(?:\d+m ?)?(?:\d+s)?)", "i").take(text, 1)?;
    let part = |unit: &str| {
        let end = m.find(unit)?;
        let from = m[..end].rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + 1);
        m[from..end].parse::<i64>().ok()
    };
    let n = |unit, seconds| part(unit).unwrap_or(0) * seconds;
    Some((n("d", 86_400) + n("h", 3600) + n("m", 60) + n("s", 1)) * 1000).filter(|ms| *ms > 0)
}
/// One picture, made by a member's own program with its own tool. It works in this turn's empty folder. Returns the bytes.
pub async fn draw(
    m: Who,
    prompt: &str,
    previous: Option<&Path>,
    style: &[PathBuf],
    stop: CancellationToken,
    lines: Lines<'_>,
) -> Result<Vec<u8>, MemberError> {
    let cmd = command(m).ok_or_else(|| missing(m))?;
    let dir = Scratch::new("draw").map_err(broken)?;
    let (mut before, mut given) = (String::new(), vec![]);
    let mut give = |p: &Path, name: &str| -> Result<String, MemberError> {
        let name = format!("{name}.{}", p.extension().unwrap_or_default().to_string_lossy());
        std::fs::copy(p, dir.path().join(&name)).map_err(broken)?;
        given.push(name.clone());
        Ok(name)
    };
    if let Some(p) = previous {
        before = format!(" The previous version is {} in the current folder.", give(p, "previous")?);
    }
    for (i, p) in style.iter().enumerate() {
        let name = give(p, &format!("style-{}", i + 1))?;
        before += &format!(" {name} in the current folder is an accepted picture: match its style, not its subject.");
    }
    // handed to a helper, the turn is over before the picture is there
    let p = format!(
        "Task:\nUse your image generation tool to create exactly one image, yourself and in this turn: no subagents, no background work. Do not run shell commands and look for no other files: everything there is has been given here.{before}\n\n{}\n\nThen reply with only the file path. If the tool refuses, reply with its exact error.",
        head(prompt, ARG_LIMIT)
    );
    let limit = Duration::from_secs(360);
    let (body, places) = if m == Who::Chatgpt {
        let file = dir.path().join("reply.txt");
        let ask = Ask {
            prompt: &p,
            cwd: dir.path(),
            images: &given,
            stop: stop.clone(),
            full: false,
            web: false,
            effort: Some("low"),
            model: None,
            lines: None,
            limit: None,
        };
        let way = Way { cwd: Some(dir.path()), input: &p, limit, stop, lines };
        let r = exec(&cmd, &codex_args(&ask, true, &file), way).await;
        let text = std::fs::read(&file).map(|b| String::from_utf8_lossy(&b).trim().to_string()).unwrap_or_default();
        if r.why.is_some() || r.code != Some(0) {
            return Err(plain(m, &r));
        }
        let talk = objects(&r.out).iter().find_map(|x| x["thread_id"].as_str().map(str::to_string));
        let drawn = std::env::var_os("CODEX_HOME").map_or_else(|| env("USERPROFILE").join(".codex"), PathBuf::from);
        (text, talk.map(|t| (drawn.join("generated_images"), t)))
    } else {
        let kind = if lines.is_some() { "stream-json" } else { "json" };
        let args = words(&[
            "-p",
            &p,
            "--output-format",
            kind,
            "--mode",
            "accept-edits",
            "--sandbox",
            "--disable-slash-commands",
        ]);
        let r = exec(&cmd, &args, Way { cwd: Some(dir.path()), limit, stop, lines, ..Default::default() }).await;
        let (text, talk) = agy_reply(&r)?;
        let brain = std::env::var_os("BATRIQ_FAKE_BRAIN")
            .map_or_else(|| env("USERPROFILE").join(".gemini/antigravity-cli/brain"), PathBuf::from);
        (text, talk.map(|t| (brain, t)))
    };
    let mut l = vec![dir.path().to_path_buf()];
    l.extend(places.filter(|(_, t)| re!("^[0-9a-f-]{36}$").is(t)).map(|(d, t)| d.join(t)));
    let found = l
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|d| d.flatten())
        .filter(|f| f.file_name().to_str().is_some_and(|n| any_picture(n) && !given.iter().any(|g| g == n)))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
        .max_by_key(|x| x.0);
    let Some((_, at)) = found else {
        let name = m.name();
        if re!(r"quota|resource.?exhausted|\b429\b|rate.?limit|usage limit|limit reached", "i").is(&body) {
            let e = MemberError::new(format!("انتهت حصة الصور عند {name}."), Trouble::Paint);
            return Err(MemberError { again: starts_again(&body).map(|ms| batriq_core::when::now_ms() + ms), ..e });
        }
        let said =
            if trim(&body).is_empty() { String::new() } else { format!(" قال: «{}»", head(trim(&body), 300)) };
        return Err(MemberError::new(format!("رد {name} لكنه لم يُنشئ صورة.{said}"), Trouble::Other));
    };
    std::fs::read(at).map_err(broken)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_time_a_quota_starts_again_is_read() {
        let said = |s| starts_again(&format!("Your quota will reset after {s}. Please retry"));
        assert_eq!(said("4h27m28s"), Some(16_048_000));
        assert_eq!((said("28s"), said("2d1h")), (Some(28_000), Some(176_400_000)));
        assert_eq!((said("a while"), starts_again("no quota")), (None, None));
    }
    #[test]
    fn each_account_of_his_is_apart() {
        // only the program it is for is told of it, and by the name its maker gave
        let at = std::env::temp_dir().join("batriq-account");
        set_home(Who::Claude, Some(at.clone()));
        set_home(Who::Gemini, Some(at.clone()));
        if let Some(c) = command(Who::Claude) {
            assert_eq!(home_of(&c), Some(("CLAUDE_CONFIG_DIR", at)));
        }
        assert!(command(Who::Chatgpt).is_none_or(|c| home_of(&c).is_none()));
        assert!(command(Who::Gemini).is_none_or(|c| home_of(&c).is_none()), "it has no way for it");
        assert!(home_of(&["node".into()]).is_none());
        set_home(Who::Claude, None);
        assert!(command(Who::Claude).is_none_or(|c| home_of(&c).is_none()));
    }
}
