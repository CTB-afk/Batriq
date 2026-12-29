//! How each reply of a member is read. A reply that is missing, partial or blind is an error, never a pass.
use crate::alike::{alike, words};
use crate::links::clean_url;
use crate::model::{Checked, Dispute, Goal, GoalType, Kept, Question, Ran, Req, Size, Task, Who};
use crate::project::{any_picture, refused, safe_name, safe_picture, safe_stem};
use crate::prompts::{
    MAX_ASKS, MAX_FOUND, MAX_LIST, MAX_LOOK, MAX_MISSING, MAX_PROBLEMS, MAX_QUESTIONS, MAX_REQS, MAX_SKILLS, choices,
    clip,
};
use crate::re;
use crate::reply::json;
use crate::text::{Find, brief, flat, head, len, trim, trim_end};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};

/// The reply cannot be used as it is. The words are for the member who wrote it, and for the owner.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{0}")]
pub struct BadReply(pub String);
fn bad<T>(why: &str) -> Result<T, BadReply> {
    Err(BadReply(why.to_string()))
}
type Read<T> = Result<T, BadReply>;

// ---- values as a member writes them: a number in quotation marks, a word where a list belongs ----
fn said(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            n.as_f64().filter(|f| f.fract() == 0.0 && f.abs() < 1e15).map_or(n.to_string(), |f| format!("{f:.0}"))
        }
        Value::Bool(b) => b.to_string(),
        Value::Array(l) => l.iter().map(said).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}
/// The words, white space joined.
fn line(v: &Value, n: usize) -> String {
    brief(&said(v), n)
}
/// The words as they are written, without the ends.
fn cut(v: &Value, n: usize) -> String {
    head(trim(&said(v)), n).to_string()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn texts(v: &Value) -> impl Iterator<Item = &str> {
    list(v).iter().filter_map(Value::as_str).filter(|s| !trim(s).is_empty())
}
fn whole(s: &str) -> Option<i64> {
    let s = trim(s);
    if s.is_empty() {
        return Some(0);
    }
    s.parse::<f64>().ok().filter(|f| f.fract() == 0.0 && f.abs() < 1e9).map(|f| f as i64)
}
/// The place in a list that a mark such as `R3` or `S1` names.
fn place(v: &Value, letters: [char; 2]) -> Option<usize> {
    let s = said(v);
    let s = trim(&s);
    usize::try_from(whole(s.strip_prefix(letters).unwrap_or(s))? - 1).ok()
}
fn is_mark(v: &Value) -> bool {
    re!(r"^S\d{1,2}$", "i").is(&said(v))
}
fn unique<T: PartialEq>(l: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut out = vec![];
    for x in l {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

// ---- the talk ----
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stance {
    pub ok: Option<bool>,
    pub text: String,
    /// How he understood the one he disagrees with.
    pub got: Option<(Who, String)>,
}
/// The last line of a reply in a discussion says where the member stands. No clear line means no objection was made.
pub fn stance(text: &str) -> Stance {
    let m = re!(r#"\n?[^\S\n]*[*_«"]*الموقف[*_]*\s*[:：][\s*_]*(موافق|معترض)[^\n]*\s*$"#).find(text);
    let ok = m.as_ref().and_then(|m| m.group(1)).map(|r| &text[r] == "موافق");
    let body = trim(m.map_or(text, |m| &text[..m.start()]));
    let got = re!(r"^[\s*_]*فهمت من (Claude|ChatGPT|Gemini)[*_]*\s*[:：][\s*_]*([^\n]{3,})").find(body).and_then(|g| {
        let who = Who::read(&body[g.group(1)?].to_lowercase())?;
        Some((who, head(trim(&body[g.group(2)?]), 240).to_string()))
    });
    let text = match body {
        "" if ok == Some(false) => "أعترض.",
        "" => "موافق.",
        b => b,
    };
    Stance { ok, text: text.to_string(), got }
}
/// What the first to speak says the work needs to know, in English words, so the whole shelf is searched by it and not only by the words of the request.
pub fn needs(text: &str) -> (String, Vec<String>) {
    let Some(m) = re!(r#"^[^\S\n]*[*_«"]*المهارات المطلوبة[*_]*\s*:[*_]*([^\n]*)$"#, "m").find(text)
    else {
        return (text.to_string(), vec![]);
    };
    let rest = format!("{}{}", &text[..m.start()], &text[m.end()..]);
    let line = m.group(1).map_or("", |r| &text[r]);
    let one = |x: &str| flat(&re!(r"[^A-Za-z0-9 .+#/-]").swap(x, " ")).to_lowercase();
    let l = line.split([';', '؛', '،', ',', '|']).map(one).filter(|x| re!("[a-z]{2}").is(x) && len(x) <= 60);
    let mut l = unique(l);
    l.truncate(6);
    (trim(&re!(r"\n{3,}").swap(&rest, "\n\n")).to_string(), l)
}
/// The first to speak says how big the request is. Anything unclear counts as big, so nobody is left out by mistake.
pub fn size(text: &str) -> (Size, String) {
    let m = re!(r#"\n?[^\S\n]*[*_«"]*الحجم[*_]*\s*:[\s*_]*(صغير|متوسط|كبير)[^\n]*\s*$"#).find(text);
    let size = match m.as_ref().and_then(|m| m.group(1)).map(|r| &text[r]) {
        Some("صغير") => Size::Small,
        Some("متوسط") => Size::Medium,
        _ => Size::Large,
    };
    let text = trim(m.map_or(text, |m| &text[..m.start()]));
    (size, if text.is_empty() { "طلب واضح، أبدأ به." } else { text }.to_string())
}
/// A member with nothing to add says so, and stays silent in the chat.
pub fn silent(text: &str) -> bool {
    re!(r#"^[\s«"*]*لا جديد[\s»".*]*$"#).is(text)
}
/// What the copy button of a website adds to plain talk and the member never wrote: little site pictures, "Site+1" labels, a written space.
pub fn tidy_talk(s: &str) -> String {
    let s = re!("&#x20;|&nbsp;").swap(s, " ");
    let s = re!(
        r"^[ \t]*!?\[image\]\(https:\/\/www\.google\.com\/s2\/favicons[^)\n]*\)[ \t]*\n+(?:[^\n]{1,60}\+\d+[ \t]*(?:\n|$))?",
        "m"
    )
    .swap(&s, "");
    let s = re!(r"[ \t]+$", "m").swap(&s, "");
    trim(&re!(r"\n{3,}").swap(&s, "\n\n")).to_string()
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cited {
    pub text: String,
    pub url: String,
    pub title: String,
    pub quote: String,
}
/// Takes the lines that name a source out of the reply: the rest, the sources, and how many could not be read.
pub fn cited(text: &str) -> (String, Vec<Cited>, u32) {
    let (mut found, mut lost, mut rest) = (vec![], 0, vec![]);
    for l in text.split('\n') {
        let Some(m) = re!(r"^[\s*•\-\d.]*مصدر[\s*]*::?[\s*]*(.+)$").take(l, 1) else {
            rest.push(l);
            continue;
        };
        let mut parts = m.split('|').map(trim);
        let (say, link) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let quote = parts.collect::<Vec<_>>().join(" ");
        let url = re!(r#"https:\/\/[^\s)\]>"]+"#).take(link, 0).and_then(clean_url);
        match url.filter(|_| !say.is_empty() && found.len() < 5) {
            Some(url) => found.push(Cited {
                text: head(say, 300).into(),
                url,
                title: String::new(),
                quote: head(&re!(r#"^["«“]|["»”]$"#).swap(&quote, ""), 300).into(),
            }),
            None => lost += 1,
        }
    }
    (trim(&rest.join("\n")).to_string(), found, lost)
}
/// Takes the requirements and the plan out of a first opinion. A block that cannot be read is no block: the longer way still works.
pub fn start(text: &str) -> (String, Option<String>) {
    if let Some(m) = re!(r"<<<START>>>\s*([\s\S]*?)\s*<<<END>>>").find(text) {
        let body = m.group(1).map_or("", |r| &text[r]);
        let rest = trim(&format!("{}{}", &text[..m.start()], &text[m.end()..])).to_string();
        return (rest, json(body).map(|_| body.to_string()));
    }
    // a website takes the marks for tags of a page and swallows them, wholly or partly: the plan is then known by what it holds
    let Some(at) = re!(r#"\{\s*"requirements"\s*:"#).find(text).map(|m| m.start()) else {
        return (text.to_string(), None);
    };
    let to = text.rfind('}').filter(|to| *to >= at);
    let body = to.map_or("", |to| &text[at..=to]);
    let before = re!(r"(?:\s*(?:```[\w-]*|[\\<>]+(?:START)?[\\<>]*|(?:&[lg]t;)+))+\s*$").swap(&text[..at], "");
    let after =
        to.map_or(String::new(), |to| re!(r"^\s*(?:```)?[\s\\<>]*(?:END)?[\\<>]*(?:```)?").swap(&text[to + 1..], ""));
    let rest = [trim_end(&before), trim(&after)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n\n");
    let good = json(body).is_some_and(|j| truthy(&j["requirements"]) && truthy(&j["goals"]));
    (rest, good.then(|| body.to_string()))
}
fn truthy(v: &Value) -> bool {
    !matches!(v, Value::Null | Value::Bool(false)) && v.as_str() != Some("") && v.as_f64() != Some(0.0)
}
/// What has to be looked up before the files are written.
pub fn look(text: &str) -> Vec<String> {
    let j = json(text).unwrap_or_default();
    texts(&j["look"]).map(|x| brief(x, 240)).take(MAX_LOOK).collect()
}

// ---- what they looked up ----
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Studied {
    pub needed: bool,
    pub why: String,
    pub found: Vec<Cited>,
    pub lost: u32,
    pub advice: String,
    pub unknown: Vec<String>,
    /// A skill he proposes, not checked yet.
    pub skill: Option<Value>,
}
fn draft(k: &Value) -> Value {
    json!({ "name": k["name"], "area": k["area"], "when": k["when"], "steps": k["steps"], "avoid": k["avoid"] })
}
pub fn study(text: &str) -> Read<Studied> {
    let j = json(text).filter(|j| j["needed"] == false || j["findings"].is_array());
    let Some(j) = j else { return bad("لم يرسل نتيجة البحث بالشكل المطلوب.") };
    if j["needed"] == false {
        return Ok(Studied { why: line(&j["why"], 200), ..Default::default() });
    }
    let mut lost = 0;
    let mut found = vec![];
    for f in list(&j["findings"]) {
        let text = line(&f["text"], 300);
        if text.is_empty() {
            continue;
        }
        match clean_url(&said(&f["url"])) {
            Some(url) => found.push(Cited { text, url, title: line(&f["title"], 120), quote: line(&f["quote"], 300) }),
            None => lost += 1,
        }
    }
    found.truncate(MAX_FOUND);
    Ok(Studied {
        needed: true,
        why: String::new(),
        found,
        lost,
        advice: line(&j["advice"], 700),
        unknown: list(&j["unknown"]).iter().map(|x| line(x, 200)).filter(|x| !x.is_empty()).take(4).collect(),
        skill: Some(&j["skill"]).filter(|k| k.is_object()).map(draft),
    })
}

// ---- the plan ----
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Judged {
    pub at: usize,
    pub ok: bool,
    pub why: String,
}
/// Whoever read the skills says of each one whether it suits the project.
pub fn kit(text: &str, n: usize) -> Read<Vec<Judged>> {
    let j = json(text).unwrap_or_default();
    let one = |x: &Value| {
        let at = place(&x["id"], ['S', 's']).filter(|_| is_mark(&x["id"])).filter(|at| *at < n)?;
        Some(Judged { at, ok: x["ok"].as_bool()?, why: line(&x["why"], 200) })
    };
    let l: Vec<Judged> = list(&j["skills"]).iter().filter_map(one).collect();
    if unique(l.iter().map(|x| x.at)).len() != n {
        return bad("لم يحكم على كل المهارات.");
    }
    if l.iter().any(|x| !x.ok && x.why.is_empty()) {
        return bad("رفض مهارة بلا سبب.");
    }
    Ok(l)
}
/// A goal of a plan. `needs`: the places of the earlier goals it builds on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Step {
    pub goal: Goal,
    pub needs: Vec<usize>,
}
fn pixels(v: &Value) -> Option<(u32, u32)> {
    let s = said(v);
    let m = re!(r"^\s*(\d{2,4})\s*[x×*]\s*(\d{2,4})\s*$", "i").find(&s)?;
    let n = |i| s[m.group(i)?].parse::<u32>().ok().filter(|n| (16..=4096).contains(n));
    Some((n(1)?, n(2)?))
}
/// How every refusal of a goal begins.
pub const LACKING: &str = "في الخطة هدف ناقص";
/// Drawn, whether he called it a picture or gave a file the name of one.
fn drawn(g: &Value, makers: &[Who]) -> bool {
    g["type"] == "image" || (!makers.is_empty() && g["file"].as_str().is_some_and(|f| any_picture(trim(f))))
}
/// What keeps a goal from being worked on, named so that he can put exactly that right.
fn lacks(i: usize, g: &Value, makers: &[Who]) -> Option<String> {
    let title = g["title"].as_str().map_or("", trim);
    let mut l = vec![];
    if title.is_empty() {
        l.push("بلا title".to_string());
    }
    if texts(&g["check"]).next().is_none() {
        l.push("بلا شروط في check".to_string());
    }
    if drawn(g, makers) {
        if makers.is_empty() {
            l.push("صورة، ولا أحد في الفريق ينشئ صوراً. احذفه أو اجعله ملف svg من النوع file".into());
        }
    } else {
        match g["file"].as_str().map(trim).filter(|f| !f.is_empty()) {
            None => l.push("بلا file".to_string()),
            Some(f) => l.extend(refused(f).map(|why| format!("الملف {} لا يُقبل: {why}", head(f, 80)))),
        }
    }
    let name = if title.is_empty() { String::new() } else { format!(" «{}»", head(title, 60)) };
    (!l.is_empty()).then(|| format!("الهدف {}{name}: {}", i + 1, l.join("، ")))
}
/// The goals that can be worked on, with their numbers put right, and what was left out. For a plan that came back with the same fault:
/// one file nobody can write is no reason to throw the rest of it away.
fn usable(v: &Value, makers: &[Who]) -> (Value, Vec<String>) {
    let (mut kept, mut out, mut at) = (vec![], vec![], HashMap::new());
    for (i, g) in list(v).iter().enumerate() {
        let mut g = g.clone();
        let title = g["title"].as_str().map_or("", trim).to_string();
        let file = g["file"].as_str().map_or("", trim).to_string();
        let title = if title.is_empty() { file } else { title };
        if g.is_object() && !title.is_empty() {
            if texts(&g["check"]).next().is_none() {
                g["check"] = Value::from(vec![title.clone()]);
            }
            g["title"] = title.into();
        }
        match lacks(i, &g, makers) {
            Some(why) => out.push(why),
            None => {
                at.insert(i as i64 + 1, kept.len() + 1);
                kept.push(g);
            }
        }
    }
    for g in &mut kept {
        let needs = list(&g["needs"]).iter().filter_map(|n| at.get(&whole(&said(n))?).copied());
        g["needs"] = needs.collect::<Vec<_>>().into();
    }
    (kept.into(), out)
}
pub fn goals(v: &Value, team: &[Who], max: usize, makers: Option<&[Who]>) -> Read<Vec<Step>> {
    let Some(l) = v.as_array() else { return bad("الخطة لا تحتوي على أهداف.") };
    let own: Vec<Who> = team.iter().copied().filter(|m| m.card().is_some_and(|c| c.makes_images)).collect();
    let makers = makers.unwrap_or(&own);
    // what is over the limit is left out from the end, files and pictures each by their own, and the numbers follow
    let (mut n, mut at): ([usize; 2], HashMap<i64, usize>) = ([0, 0], HashMap::new());
    let mut few: Vec<Value> = vec![];
    for (i, g) in l.iter().enumerate() {
        let k = usize::from(drawn(g, makers));
        n[k] += 1;
        if n[k] <= [max, crate::prompts::MAX_PICTURES][k] {
            few.push(g.clone());
            at.insert(i as i64 + 1, few.len());
        }
    }
    if few.len() < l.len() {
        for g in &mut few {
            let needs = list(&g["needs"]).iter().filter_map(|n| at.get(&whole(&said(n))?).copied());
            g["needs"] = needs.collect::<Vec<_>>().into();
        }
    }
    let (l, max) = (&few, few.len());
    let faults: Vec<String> = l.iter().take(max).enumerate().filter_map(|(i, g)| lacks(i, g, makers)).collect();
    if !faults.is_empty() {
        return bad(&format!("{LACKING}. {}.", faults.join("؛ ")));
    }
    // each file and the last goal that writes it
    let mut names: HashMap<String, (usize, String)> = HashMap::new();
    let (mut pictures, mut out) = (vec![], vec![]);
    for (i, g) in l.iter().take(max).enumerate() {
        let check: Vec<String> = texts(&g["check"]).map(|c| trim(c).to_string()).take(5).collect();
        let image = drawn(g, makers);
        let file = if image { None } else { g["file"].as_str().and_then(safe_name) };
        // one spelling for one file
        let file = file.map(|p| names.get(&p.to_lowercase()).map_or(p, |x| x.1.clone()));
        let title = g["title"].as_str().map_or("", trim);
        let able = if image { makers } else { team };
        let member = g["member"].as_str().and_then(Who::read).filter(|m| able.contains(m)).or(able.first().copied());
        // A page waits for the pictures planned before it, unless the app has already settled their names.
        let number = |n: &Value| match n {
            Value::Bool(b) => Some(i64::from(*b)),
            n => whole(&said(n)),
        };
        let earlier = |n: &Value| usize::try_from(number(n)? - 1).ok().filter(|n| *n < i);
        let mut needs = unique(list(&g["needs"]).iter().filter_map(earlier));
        let mut need = |n: usize| {
            if !needs.contains(&n) {
                needs.push(n);
            }
        };
        if file.as_deref().is_some_and(|f| re!(r"\.(html?|css|jsx|tsx|vue|svelte)$", "i").is(f)) {
            pictures.iter().for_each(|n| need(*n));
        }
        if image {
            pictures.push(i);
        }
        // Two goals on one file never stop the work: the second waits for the first, then builds on what it wrote.
        if let Some(f) = &file
            && let Some((at, _)) = names.insert(f.to_lowercase(), (i, f.clone()))
        {
            need(at);
        }
        let reads: Vec<String> = list(&g["reads"]).iter().filter_map(|r| safe_name(r.as_str()?)).take(6).collect();
        for r in &reads {
            if let Some((at, _)) = names.get(&r.to_lowercase()).filter(|w| w.0 < i) {
                need(*at); // it reads what an earlier goal writes
            }
        }
        let cover = |n: &Value| {
            let s = said(n);
            whole(s.strip_prefix(['R', 'r']).unwrap_or(&s)).and_then(|n| u32::try_from(n).ok())
        };
        let mut skills = unique(
            list(&g["skills"])
                .iter()
                .filter(|x| is_mark(&Value::from(trim(&said(x)))))
                .map(|x| trim(&said(x)).to_uppercase()),
        );
        skills.truncate(MAX_SKILLS);
        let goal = Goal {
            member,
            covers: unique(list(&g["covers"]).iter().filter_map(cover)),
            light: g["level"] == "light",
            expert: cut(&g["expert"], 60),
            skills,
            why: cut(&g["why"], 160),
            title: head(title, 200).to_string(),
            what: if image { GoalType::Image } else { GoalType::File },
            file,
            stem: if image { g["file"].as_str().and_then(safe_stem) } else { None },
            size: if image { pixels(&g["size"]) } else { None },
            reads,
            check,
            ..Default::default()
        };
        out.push(Step { goal, needs });
    }
    Ok(out)
}
/// Paths inside the project; a folder ends with "/".
pub fn paths(v: &Value) -> Vec<String> {
    let one = |f: &Value| {
        let f = trim(&said(f)).replace('\\', "/");
        re!(r"^\.?\/").swap(&f, "")
    };
    let good = |f: &String| {
        !f.is_empty()
            && len(f) < 200
            && !f.split('/').any(|p| p == "..")
            && !re!("^[a-z]:", "i").is(f)
            && !f.contains(['*', '?', '"', '<', '>', '|', '\n'])
    };
    let mut l = unique(list(v).iter().map(one).filter(good));
    l.truncate(12);
    l
}
/// A requirement, and the owner's own words for it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asked {
    pub req: Req,
    pub said: String,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ban {
    pub text: String,
    pub files: Vec<String>,
    /// For this task only.
    pub once: bool,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picked {
    pub at: usize,
    pub why: String,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spec {
    pub limits: Vec<Ban>,
    pub lifted: Vec<usize>,
    pub picked: Option<Vec<Picked>>,
    pub questions: Vec<Question>,
    pub reqs: Vec<Asked>,
    pub decisions: Vec<String>,
    pub agreed: Vec<String>,
    pub disputes: Vec<Dispute>,
}
pub fn spec(text: &str) -> Read<Spec> {
    let j = json(text).unwrap_or_default();
    let mut reqs: Vec<Asked> = vec![];
    for r in list(&j["requirements"]) {
        let text = cut(&r["text"], 400);
        if text.is_empty() || reqs.len() == MAX_REQS || reqs.iter().any(|x| x.req.text == text) {
            continue;
        }
        let team = r["from"] == "team";
        let id = reqs.len() as u32 + 1;
        let req = Req {
            id,
            text,
            from: Some(if team { Who::Team } else { Who::User }),
            why: if team { cut(&r["why"], 200) } else { String::new() },
            ..Default::default()
        };
        reqs.push(Asked { req, said: if team { String::new() } else { cut(&r["said"], 200) } });
    }
    if reqs.is_empty() {
        return bad("لم يكتب سجل المتطلبات.");
    }
    let lines = |v: &Value| texts(v).take(12).map(str::to_string).collect::<Vec<_>>();
    let dispute = |d: &Value| {
        let by = if d["by"].is_array() { list(&d["by"]) } else { std::slice::from_ref(&d["by"]) };
        let by = by.iter().filter_map(|m| Who::read(m.as_str()?)).collect();
        Dispute {
            by,
            point: cut(&d["point"], 400),
            ruling: cut(&d["ruling"], 400),
            why: cut(&d["why"], 400),
            ..Default::default()
        }
    };
    let question = |q: &Value| {
        let options = list(&q["options"]).iter().filter_map(Value::as_str).map(|o| head(trim(o), 100).to_string());
        let mut options = unique(options.filter(|o| !o.is_empty()));
        options.truncate(4);
        Question { text: cut(&q["text"], 240), options, ..Default::default() }
    };
    let pick = |x: &Value| {
        let id = if x["id"].is_null() { x } else { &x["id"] };
        Some(Picked { at: place(id, ['S', 's'])?, why: cut(&x["why"], 200) })
    };
    let ban = |l: &Value| Ban { text: line(&l["text"], 240), files: paths(&l["files"]), once: l["scope"] == "task" };
    Ok(Spec {
        limits: list(&j["limits"]).iter().map(ban).filter(|l| !l.text.is_empty()).take(8).collect(),
        lifted: list(&j["lifted"]).iter().filter_map(|x| place(x, ['L', 'l'])).collect(),
        picked: j["skills"].is_array().then(|| list(&j["skills"]).iter().filter_map(pick).take(MAX_LIST).collect()),
        questions: list(&j["questions"])
            .iter()
            .map(question)
            .filter(|q| !q.text.is_empty() && q.options.len() > 1)
            .take(MAX_QUESTIONS)
            .collect(),
        reqs,
        decisions: lines(&j["decisions"]),
        agreed: lines(&j["agreed"]),
        disputes: list(&j["disputes"])
            .iter()
            .map(dispute)
            .filter(|d| !d.point.is_empty() && !d.ruling.is_empty())
            .take(8)
            .collect(),
    })
}
/// All the owner said about this task, as words.
fn his_words(task: &Task) -> crate::alike::Words {
    let answered = task.answered.iter().flatten().map(|a| format!("{} {}", a.text, a.pick));
    words(&[task.text.clone()].into_iter().chain(task.notes.clone()).chain(answered).collect::<Vec<_>>().join(" "))
}
/// A member may take what the app told him about the work for something the owner asked. The app compares each line with both texts:
/// its own rules are left out, and what the owner did not say is marked as the team's idea. Nothing the owner said is ever dropped.
/// Returns what stays, and what was left out.
pub fn grounded(reqs: &[Asked], task: &Task) -> (Vec<Req>, Vec<Req>) {
    let (his, own) = (his_words(task), &*crate::prompts::OWN_RULES);
    let part = |t: &str, of: &crate::alike::Words| {
        let w = words(t);
        if w.is_empty() { 0.0 } else { w.iter().filter(|x| of.contains(*x)).count() as f64 / w.len() as f64 }
    };
    let quoted = reqs.iter().any(|r| !r.said.is_empty());
    let real = |r: &Asked| !r.said.is_empty() && part(&r.said, &his) >= 0.6;
    let stays = |r: &&Asked| {
        r.req.from != Some(Who::User)
            || real(r)
            || part(&r.req.text, &his) >= 0.2
            || part(&r.req.text, own) < if quoted { 0.35 } else { 0.5 }
    };
    let (kept, out): (Vec<&Asked>, Vec<&Asked>) = reqs.iter().partition(stays);
    if kept.is_empty() {
        return (reqs.iter().map(|r| r.req.clone()).collect(), vec![]);
    }
    let mark = |r: &&Asked| {
        let mut q = r.req.clone();
        if quoted && q.from == Some(Who::User) && !real(r) && part(&q.text, &his) < 0.4 {
            q.from = Some(Who::Team);
        }
        q
    };
    (kept.iter().map(mark).collect(), out.iter().map(|r| r.req.clone()).collect())
}
/// Is this in the owner's own words? A ban nobody asked for would otherwise bind every task that comes after.
pub fn said_by(text: &str, task: &Task) -> bool {
    let w = words(text);
    w.is_empty() || alike(&w, &his_words(task)) / w.len() as f64 >= 0.5
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub summary: String,
    pub goals: Vec<Step>,
    pub answers: Vec<(Who, String)>,
    /// What nobody can write, left out after he was told and it came back.
    pub left: Vec<String>,
}
/// `told`: he already heard what was wrong with his goals, so what still cannot be used is left out and the rest is taken.
/// A plan put right by its changes: the goals he rewrote or added, by their numbers, and those he took out. All others stay as they were.
/// `None`: he wrote the whole plan again.
pub fn changed(text: &str, old: &[Goal]) -> Option<String> {
    let mut j = json(text)?;
    let at = |v: &Value| whole(&said(v)).and_then(|n| usize::try_from(n).ok()).filter(|n| *n > 0);
    let new = j["goals"].as_array()?.clone();
    let out: Vec<usize> = list(&j["drop"]).iter().filter_map(at).collect();
    if out.is_empty() && !new.is_empty() && new.iter().all(|g| at(&g["n"]).is_none()) {
        return None;
    }
    let mut l: BTreeMap<usize, Value> = old.iter().enumerate().map(|(i, g)| (i + 1, written(g, old))).collect();
    l.retain(|n, _| !out.contains(n));
    for g in new.into_iter().filter(Value::is_object) {
        let next = l.last_key_value().map_or(0, |x| *x.0).max(old.len()) + 1;
        l.insert(at(&g["n"]).unwrap_or(next), g);
    }
    // what a goal builds on comes before it
    let needs = |g: &Value| -> Vec<usize> { list(&g["needs"]).iter().filter_map(at).collect() };
    let mut order: Vec<usize> = vec![];
    while order.len() < l.len() {
        let left = || l.iter().filter(|x| !order.contains(x.0));
        let ready =
            |x: &(&usize, &Value)| needs(x.1).iter().all(|n| n == x.0 || order.contains(n) || !l.contains_key(n));
        let n = left().find(ready).or(left().next()).map(|x| *x.0)?;
        order.push(n);
    }
    let goals = order.iter().map(|n| {
        let mut g = l[n].clone();
        let own: Vec<usize> =
            needs(&g).iter().filter_map(|n| order.iter().position(|x| x == n)).map(|i| i + 1).collect();
        g["needs"] = own.into();
        g
    });
    j["goals"] = goals.collect::<Vec<_>>().into();
    Some(j.to_string())
}
/// A goal as he would write it.
fn written(g: &Goal, all: &[Goal]) -> Value {
    let needs: Vec<usize> = g.needs.iter().filter_map(|n| all.iter().position(|x| x.id == *n)).map(|i| i + 1).collect();
    let file = if g.image() { g.stem.as_deref() } else { g.file.as_deref() };
    json!({
        "member": g.member.map(Who::id), "title": g.title, "type": if g.image() { "image" } else { "file" }, "file": file,
        "reads": g.reads, "covers": g.covers, "skills": g.skills, "expert": g.expert, "why": g.why, "needs": needs,
        "check": g.check, "level": if g.light { "light" } else { "full" }, "size": g.size.map(|(w, h)| format!("{w}x{h}")),
    })
}
pub fn plan(text: &str, team: &[Who], makers: &[Who], told: bool) -> Read<Plan> {
    let j = json(text).unwrap_or_default();
    let (l, left) =
        if told && j["goals"].is_array() { usable(&j["goals"], makers) } else { (j["goals"].clone(), vec![]) };
    let goals = goals(&l, team, crate::prompts::MAX_GOALS, Some(makers))?;
    if goals.is_empty() {
        return bad("الخطة فارغة.");
    }
    let answer = |a: &Value| {
        let text = trim(a["text"].as_str()?);
        Some((Who::read(a["to"].as_str()?)?, head(text, 600).to_string())).filter(|x| !x.1.is_empty())
    };
    Ok(Plan {
        summary: trim(&said(&j["summary"])).to_string(),
        goals,
        left,
        answers: list(&j["answers"]).iter().filter_map(answer).collect(),
    })
}

// ---- the work ----
/// The requests to teammates inside a reply, each as it was written, and the reply without them.
pub fn ask_blocks(text: &str) -> (Vec<Value>, String) {
    let blocks = re!(r"<<<ASK>>>\s*([\s\S]*?)\s*<<<END>>>");
    let l = blocks.find_iter(text).map(|m| json(m.group(1).map_or("", |r| &text[r])).unwrap_or_default()).collect();
    (l, trim(&blocks.swap(text, "")).to_string())
}
/// Requests to teammates. One that cannot be carried out is left out and counted, so the asker is told.
pub fn asks(l: &[Value], id: Who, team: &[Who], makers: &[Who], own: Option<&str>) -> (Vec<Step>, usize) {
    let but = |l: &[Who]| l.iter().copied().filter(|m| *m != id).collect::<Vec<_>>();
    let (others, art) = (but(team), but(makers));
    let l = &l[..l.len().min(MAX_ASKS)];
    let one = |a: &Value| {
        if others.is_empty() {
            return None;
        }
        let mut a = a.as_object().cloned().unwrap_or_else(Map::new);
        a.insert("member".into(), a.get("to").cloned().unwrap_or_default());
        a.insert("why".into(), format!("طلبه {}", id.name()).into());
        a.remove("needs");
        a.remove("covers");
        let g = goals(&Value::Array(vec![a.into()]), &others, 1, Some(&art)).ok()?.pop()?;
        (g.goal.file.as_deref() != own || own.is_none()).then_some(g)
    };
    let asks: Vec<Step> = l.iter().filter_map(one).collect();
    let lost = l.len() - asks.len();
    (asks, lost)
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Written {
    /// Nothing when he only asked teammates for something.
    pub body: Option<String>,
    pub note: String,
    pub asks: Vec<Value>,
}
/// `manual`: copied from a website, so the whole reply or only its code block is the file.
pub fn work(text: &str, file: &str, manual: bool) -> Read<Written> {
    let markdown = re!(r"\.md$", "i").is(file);
    if manual && !text.contains("<<<FILE ") {
        let blocks: Vec<&str> = if markdown {
            re!(r"```[\w-]*\r?\n([\s\S]*)\r?\n```")
                .find_iter(text)
                .filter_map(|m| m.group(1))
                .map(|r| &text[r])
                .collect()
        } else {
            re!(r"```[^\n]*\r?\n([\s\S]*?)\r?\n```")
                .find_iter(text)
                .filter_map(|m| m.group(1))
                .map(|r| &text[r])
                .collect()
        };
        if blocks.is_empty() && !markdown && re!(r"^\s*```", "m").is(text) {
            return bad("انقطع الرد قبل نهاية الملف.");
        }
        let mut best: Option<&str> = None;
        for b in blocks {
            if best.is_none_or(|x| len(b) > len(x)) {
                best = Some(b);
            }
        }
        return Ok(Written { body: Some(best.unwrap_or(trim(text)).to_string()), ..Default::default() });
    }
    let Some(m) = re!(r"<<<FILE [^\n>]*>>>\r?\n([\s\S]*?)\r?\n<<<END>>>").find(text) else {
        let (asks, note) = ask_blocks(text);
        if !asks.is_empty() {
            return Ok(Written { body: None, note, asks });
        }
        let his = re!(r"```[\s\S]*?(?:```|$)").swap(text, " ");
        let his = flat(&re!(r"<<<[^>]*>>>").swap(&his, " "));
        let quote = if re!("<<<(?:FILE|CODE)").is(text) || his.is_empty() {
            String::new()
        } else {
            format!(" قال: «{}»", clip(&his, 220))
        };
        return Err(BadReply(format!("لم يكتب الملف بالشكل المطلوب، أو انقطع قبل نهايته.{quote}")));
    };
    let body = m.group(1).map_or("", |r| &text[r]);
    let fence = re!(r"^\s*```[\w-]*\r?\n([\s\S]*?)\r?\n```\s*$").take(body, 1).filter(|_| !markdown);
    let rest = if text[..m.start()].contains("<<<ASK>>>") {
        format!("{}{}", &text[..m.start()], &text[m.end()..])
    } else {
        text[m.end()..].to_string()
    };
    let (asks, note) = ask_blocks(&rest);
    Ok(Written { body: Some(fence.unwrap_or(body).to_string()), note, asks })
}
/// A change to a file that is there: only the parts that differ, each one quoted as it stands. None: the whole file was sent instead.
pub fn edits(text: &str, prior: &str) -> Read<Option<Written>> {
    // one block for all of them, or a block for each: both are read, and none is dropped in silence
    let all: Vec<_> = re!(r"<<<EDIT [^\n>]*>>>\r?\n([\s\S]*?)\r?\n<<<END>>>").find_iter(text).collect();
    if all.len() < re!("^<<<EDIT ", "m").find_iter(text).count() || (all.is_empty() && text.contains("<<<EDIT ")) {
        return bad("انقطع التعديل قبل نهايته.");
    }
    if all.is_empty() {
        return Ok(None);
    }
    let mut body = prior.replace("\r\n", "\n");
    let mut parts: Vec<String> = vec![];
    for m in &all {
        let block = m.group(1).map_or("", |r| &text[r]).replace("\r\n", "\n");
        let marks: Vec<_> = re!("^<<<OLD>>>\\n", "m").find_iter(&block).map(|m| m.range()).collect();
        for (i, r) in marks.iter().enumerate() {
            parts.push(block[r.end..marks.get(i + 1).map_or(block.len(), |n| n.start)].to_string());
        }
    }
    if parts.is_empty() {
        return bad("لم يكتب ما الذي يتغيّر.");
    }
    for p in &parts {
        let m = re!(r"^([\s\S]*?)\n<<<NEW>>>(?:\n([\s\S]*))?$").find(p);
        let get = |n| m.as_ref().and_then(|m| m.group(n)).map_or("", |r| &p[r]);
        let (old, new) = (get(1), get(2));
        if trim(old).is_empty() {
            return bad("جزء من التعديل بلا نص قديم.");
        }
        let Some(at) = body.find(old) else {
            return Err(BadReply(format!("النص القديم غير موجود في الملف حرفياً: {}", head(trim(old), 120))));
        };
        let after = at + body[at..].chars().next().map_or(1, char::len_utf8);
        if body[after..].contains(old) {
            return Err(BadReply(format!("النص القديم مكرر في الملف: {}", head(trim(old), 120))));
        }
        body.replace_range(at..at + old.len(), new.strip_suffix('\n').unwrap_or(new));
    }
    let (mut rest, mut from) = (String::new(), 0);
    for m in &all {
        rest.push_str(&text[from..m.start()]);
        from = m.end();
    }
    rest.push_str(&text[from..]);
    let (asks, note) = ask_blocks(&rest);
    Ok(Some(Written { body: Some(if prior.contains("\r\n") { body.replace('\n', "\r\n") } else { body }), note, asks }))
}
/// A link its owner fills in later (YOUR-DISCORD-INVITE, {{link}}): a mark, not a file somebody forgot.
fn to_fill(r: &str) -> bool {
    re!(r"^(\[|%5B|\{|%7B)", "i").is(r)
        || (!re!(r"\.[a-z0-9]{1,5}$", "i").is(r)
            && !r.contains('/')
            && (re!("^[A-Z0-9]+([-_][A-Z0-9]+)+$").is(r) || re!("placeholder|^your[-_]", "i").is(r)))
}
/// Two paths as one, without `.` and `..`.
fn joined(base: &str, f: &str) -> String {
    let mut out: Vec<&str> = vec![];
    for p in base.split('/').chain(f.split('/')) {
        match p {
            "" | "." => {}
            ".." if out.last().is_some_and(|x| *x != "..") => {
                out.pop();
            }
            p => out.push(p),
        }
    }
    let end = if f.ends_with('/') { "/" } else { "" };
    if out.is_empty() { ".".into() } else { format!("{}{end}", out.join("/")) }
}
fn plain_url(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        if b[i] == b'%' {
            match b
                .get(i + 1..i + 3)
                .and_then(|h| std::str::from_utf8(h).ok())
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                Some(n) => out.push(n),
                None => return s.to_string(),
            }
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}
const NO_FILE: &str = "الصفحة تشير إلى ملف غير موجود: ";
/// The page is whole, and only a picture it shows is not there.
pub fn lacks_picture(problem: &str) -> bool {
    let to =
        |r: &str| r.split(['?', '#']).next().is_some_and(|f| any_picture(f) || re!(r"\.(svg|avif|ico)$", "i").is(f));
    problem.strip_prefix(NO_FILE).or_else(|| problem.strip_prefix("ملف غير موجود: ")).is_some_and(to)
}
/// Cheap checks before a reviewer spends a turn. `exists`: is this path, from the top of the project, there or planned?
pub fn local_problems(name: &str, body: &str, exists: impl Fn(&str) -> bool) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    if len(trim(body)) < 5 {
        out.push("الملف شبه فارغ.".into());
    }
    if re!(r"\.json$", "i").is(name) && serde_json::from_str::<serde::de::IgnoredAny>(body).is_err() {
        out.push("ملف JSON غير صالح.".into());
    }
    if re!(r"\.html$", "i").is(name) {
        if !re!(r"<\/html>\s*$", "i").is(body) {
            out.push("صفحة HTML غير مكتملة: لا تنتهي بـ </html>.".into());
        }
        let page = re!(r"<script[\s\S]*?<\/script>", "i").swap(body, "");
        let refs = re!(r#"(?:\b(?:src|href)\s*=\s*|url\(\s*)["']?([^"'\s)>]+)"#, "i");
        for r in unique(refs.find_iter(&page).filter_map(|m| m.group(1)).map(|r| &page[r])) {
            if re!(r"^(#|data:|https?:|\/\/|mailto:|tel:|javascript:)", "i").is(r) || to_fill(r) {
                continue;
            }
            let f = r.split(['?', '#']).next().unwrap_or("");
            let f = plain_url(f.strip_prefix("./").unwrap_or(f));
            let home = name.rsplit_once('/').map_or("", |x| x.0);
            let f = match f.strip_prefix('/') {
                Some(f) => {
                    // the top of a site is often the folder its page is in, and a server answers addresses that are no files
                    let served = exists("package.json") && !f.rsplit('/').next().is_some_and(|x| x.contains('.'));
                    let mut tops = std::iter::successors(Some(home), |d| d.rsplit_once('/').map(|x| x.0));
                    if served || tops.any(|d| !d.is_empty() && exists(&joined(d, f))) {
                        continue;
                    }
                    f.to_string()
                }
                None => joined(home, &f),
            };
            if !f.is_empty() && f != "." && !f.ends_with('/') && f != name && !exists(&f) {
                out.push(format!("{NO_FILE}{r}"));
            }
        }
    }
    out.extend(crate::syntax::problems(name, body));
    if re!(r"\.svg$", "i").is(name) && !re!(r"<\/svg>\s*$", "i").is(body) {
        out.push("ملف SVG غير مكتمل.".into());
    }
    out
}

/// Code of the project that this file starts or imports, and that is not there. Only what is certain: a relative or rooted name with its ending.
pub fn absent_code(name: &str, body: &str, exists: impl Fn(&str) -> bool) -> Vec<String> {
    let home = name.rsplit_once('/').map_or("", |x| x.0);
    let (says, code) = if re!(r"\.html?$", "i").is(name) {
        let body = re!(r"<!--[\s\S]*?-->").swap(body, "");
        (re!(r#"<script\b[^>]*?\bsrc\s*=\s*["']?([^"'\s>]+)"#, "i"), body.to_string())
    } else if re!(r"\.(m?js|jsx|tsx?)$", "i").is(name) {
        // at the start of a line, so that a line of an example inside a text or a comment is not taken for one
        (re!(r#"^(?:import|export)\b[^;"'`]*?["'](\.{1,2}/[^"'\s]+)["']"#, "m"), body.to_string())
    } else {
        return vec![];
    };
    let mut out: Vec<String> = vec![];
    for r in says.find_iter(&code).filter_map(|m| m.group(1)).map(|r| &code[r]) {
        let f = plain_url(r.split(['?', '#']).next().unwrap_or(""));
        if re!(r"^([a-z][\w+.-]*:|//)", "i").is(&f) || to_fill(&f) || !re!(r"\.(m?js|jsx|tsx?)$", "i").is(&f) {
            continue;
        }
        let at = match f.strip_prefix('/') {
            // made by a library's own server, never by hand
            Some(f) if re!(r"^(socket\.io|@|node_modules|_)", "i").is(f) => continue,
            Some(f) => {
                let mut tops = std::iter::successors(Some(home), |d| d.rsplit_once('/').map(|x| x.0));
                if exists(f) || exists(&joined("public", f)) || tops.any(|d| exists(&joined(d, f))) {
                    continue;
                }
                joined(home, f)
            }
            None => joined(home, &f),
        };
        // TypeScript names the file it will become
        let typed = re!(r"\.tsx?$", "i").is(name)
            && at.rsplit_once('.').is_some_and(|(stem, end)| {
                let l: &[&str] = if end == "mjs" { &["mts"] } else { &["ts", "tsx", "d.ts"] };
                l.iter().any(|e| exists(&format!("{stem}.{e}")))
            });
        if !at.starts_with("..") && at != name && !typed && !exists(&at) && !out.contains(&at) {
            out.push(at);
        }
    }
    out
}

// ---- the judgements ----
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Verdict {
    pub ok: bool,
    pub checks: Vec<Checked>,
    pub problems: Vec<String>,
    pub kept: Vec<Kept>,
    pub comment: String,
    pub more: Vec<Value>,
}
pub fn check(text: &str, g: &Goal) -> Read<Verdict> {
    let j = json(text).unwrap_or_default();
    if j["seen"] == false {
        return bad("لم يستطع المراجع رؤية الصورة، فلم يحكم عليها.");
    }
    let l = list(&j["checks"]);
    if !j["checks"].is_array()
        || l.len() != g.check.len()
        || l.iter().any(|c| !c["ok"].is_boolean())
        || (g.image() && j["seen"] != true)
    {
        return bad("لم يرجع المراجع حكماً كاملاً على كل شرط.");
    }
    let one = |(c, need): (&Value, &String)| Checked {
        need: need.clone(),
        ok: c["ok"] == true,
        note: said(&c["note"]),
        ..Default::default()
    };
    let checks: Vec<Checked> = l.iter().zip(&g.check).map(one).collect();
    let ok = checks.iter().all(|c| c.ok);
    let mut problems = vec![];
    if !ok {
        let given = texts(&j["problems"]).take(MAX_PROBLEMS).map(str::to_string);
        let failed = checks
            .iter()
            .filter(|c| !c.ok)
            .map(|c| if c.note.is_empty() { c.need.clone() } else { format!("{}: {}", c.need, c.note) });
        problems = unique(given.chain(failed));
        problems.truncate(MAX_PROBLEMS + 2);
    }
    let kept = |x: &Value| {
        Some(Kept {
            id: said(&x["id"]).to_uppercase(),
            ok: x["ok"].as_bool()?,
            note: cut(&x["note"], 240),
            ..Default::default()
        })
    };
    Ok(Verdict {
        ok,
        checks,
        problems,
        kept: list(&j["skills"]).iter().filter(|x| is_mark(&x["id"])).filter_map(kept).take(MAX_SKILLS).collect(),
        comment: trim(&said(&j["comment"])).to_string(),
        more: list(&j["more"]).to_vec(),
    })
}
/// `proof`: does this file exist, or is it a picture on its way? A requirement without such a file is not met.
fn coverage(j: &Value, reqs: &[Req], proof: &dyn Fn(&str) -> bool) -> Vec<Req> {
    let id = |c: &Value| {
        let s = said(&c["id"]);
        whole(s.strip_prefix(['R', 'r']).unwrap_or(&s))
    };
    let one = |r: &Req| {
        let c = list(&j["coverage"]).iter().find(|c| id(c) == Some(i64::from(r.id)));
        let null = Value::Null;
        let v = c.unwrap_or(&null);
        let file = v["file"].as_str().and_then(|f| safe_name(f).or_else(|| safe_picture(f)));
        let file = file.filter(|f| v["ok"] == true && proof(f));
        let note = cut(&v["note"], 400);
        Req {
            ok: Some(file.is_some()),
            note: if note.is_empty() && c.is_none() { "لم يُراجع.".into() } else { note },
            how: cut(&v["try"], 240),
            owner: file.is_none() && v["owner"] == true,
            quote: if file.is_some() { cut(&v["quote"], 200) } else { String::new() },
            file,
            ..r.clone()
        }
    };
    reqs.iter().map(one).collect()
}
pub fn second(text: &str, reqs: &[Req], proof: &dyn Fn(&str) -> bool) -> Read<Vec<Req>> {
    let j = json(text).unwrap_or_default();
    if list(&j["coverage"]).is_empty() {
        return bad("لم يحكم على المتطلبات واحداً واحداً.");
    }
    Ok(coverage(&j, reqs, proof))
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lesson {
    pub at: usize,
    pub cause: String,
    pub fix: String,
}
/// A skill the auditor proposes. The owner decides; the app checks the proof.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Proposal {
    /// It changes a skill that is there, and which one.
    pub improve: bool,
    pub at: Option<usize>,
    pub why: String,
    pub errors: Vec<usize>,
    pub draft: Value,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub complete: bool,
    pub summary: String,
    pub coverage: Vec<Req>,
    pub missing: Vec<Step>,
    pub broken: Vec<usize>,
    pub ran: Vec<Ran>,
    pub lessons: Vec<Lesson>,
    pub skill: Option<Proposal>,
    /// What to remember, and whether for every project.
    pub remember: Vec<(String, bool)>,
}
pub fn report(text: &str, team: &[Who], makers: &[Who], reqs: &[Req], proof: &dyn Fn(&str) -> bool) -> Read<Report> {
    let j = json(text).unwrap_or_default();
    let (Some(complete), Some(summary)) =
        (j["complete"].as_bool(), j["summary"].as_str().map(trim).filter(|s| !s.is_empty()))
    else {
        return bad("التقرير النهائي غير واضح.");
    };
    if !reqs.is_empty() && !j["coverage"].is_array() {
        return bad("لم يحكم التقرير على المتطلبات واحداً واحداً.");
    }
    let coverage = coverage(&j, reqs, proof);
    let at = |v: &Value| {
        let s = said(v);
        let s = trim(&s);
        usize::try_from(whole(s.strip_prefix(['E', 'S', 'e', 's']).unwrap_or(s))? - 1).ok()
    };
    let lesson =
        |x: &Value| Some(Lesson { at: at(&x["id"])?, cause: line(&x["cause"], 300), fix: line(&x["fix"], 300) });
    let k = Some(&j["skill"]).filter(|k| k["action"] == "new" || k["action"] == "improve");
    let skill = k.map(|k| {
        let improve = k["action"] == "improve";
        let draft = if improve {
            let mut d = Map::new();
            if !list(&k["steps"]).is_empty() {
                d.insert("steps".into(), k["steps"].clone());
            }
            if k["avoid"].is_array() {
                d.insert("avoid".into(), k["avoid"].clone());
            }
            d.into()
        } else {
            draft(k)
        };
        let errors = list(&k["errors"]).iter().filter_map(at).collect();
        Proposal { improve, at: if improve { at(&k["id"]) } else { None }, why: line(&k["why"], 300), errors, draft }
    });
    let broken = |x: &Value| place(if x["id"].is_null() { x } else { &x["id"] }, ['L', 'l']);
    let ran = |r: &Value| {
        Some(Ran {
            what: line(&r["what"], 120),
            ok: r["ok"].as_bool()?,
            saw: line(&r["saw"], 200),
            ..Default::default()
        })
    };
    let remember = list(&j["remember"]).iter().map(|x| (line(&x["text"], 300), x["for"] == "all"));
    Ok(Report {
        complete: complete && coverage.iter().all(|r| r.ok == Some(true)),
        summary: summary.to_string(),
        missing: if list(&j["missing"]).is_empty() {
            vec![]
        } else {
            goals(&j["missing"], team, MAX_MISSING, Some(makers))?
        },
        broken: list(&j["broken"]).iter().filter_map(broken).collect(),
        ran: list(&j["ran"]).iter().filter(|r| truthy(&r["what"])).filter_map(ran).take(6).collect(),
        lessons: list(&j["lessons"])
            .iter()
            .filter_map(lesson)
            .filter(|x| !x.cause.is_empty() || !x.fix.is_empty())
            .collect(),
        skill,
        remember: remember.filter(|x| !x.0.is_empty()).take(2).collect(),
        coverage,
    })
}
/// The next task, or None when he says the project is finished.
pub fn next(text: &str) -> Read<(Option<String>, String)> {
    let j = json(text).unwrap_or_default();
    let (task, why) = (cut(&j["task"], 8000), cut(&j["why"], 600));
    match j["finished"].as_bool() {
        Some(true) => Ok((None, why)),
        Some(false) if len(&task) >= 5 => Ok((Some(task), why)),
        _ => bad("لم يحدد الخطوة التالية."),
    }
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ruling {
    /// `accept`, `retry` or `drop`.
    pub choice: String,
    pub note: String,
    pub member: Option<Who>,
    pub fresh: bool,
}
pub fn decision(text: &str, g: &Goal, again: bool, may: bool) -> Read<Ruling> {
    let j = json(text).unwrap_or_default();
    let Some(choice) = choices(g, again, may).into_iter().find(|c| j["choice"] == *c) else {
        return bad("لم يحسم القرار.");
    };
    let member = j["member"].as_str().and_then(Who::read);
    Ok(Ruling { choice: choice.into(), note: cut(&j["note"], 1500), member, fresh: j["fresh"] == true })
}

#[cfg(test)]
mod plans {
    use super::*;
    const TEAM: [Who; 2] = [Who::Claude, Who::Gemini];
    fn shop() -> String {
        json!({ "summary": "متجر", "goals": [
            { "title": "تجاهل الملفات", "file": ".gitignore", "check": ["موجود"] },
            { "title": "القاعدة", "file": "server/db.js", "check": ["تعمل"] },
            { "title": "كلمة المرور", "file": "server/password.js", "check": ["مجزأة"], "needs": [2] },
            { "title": "صورة", "type": "file", "file": "design/images/latte.png", "check": ["واضحة"] },
            { "title": "الخادم", "file": "server/index.js", "check": [], "needs": [1, 2, 3] },
            { "title": "التشغيل", "file": "start.cmd", "check": ["يعمل"], "needs": [5] },
        ] })
        .to_string()
    }
    #[test]
    fn code_that_a_page_starts_and_nobody_wrote_is_named() {
        let has = |l: &'static [&'static str]| move |f: &str| l.contains(&f);
        let page = r#"<link href=/styles.css><!-- <script src="/old.js"></script> -->
<script type="module" src="/app.js?v=2"></script><script src="https://a.b/c.js"></script><script src=/socket.io/socket.io.js></script>"#;
        assert_eq!(absent_code("public/index.html", page, has(&[])), ["public/app.js"]);
        assert!(absent_code("public/index.html", page, has(&["public/app.js"])).is_empty());
        assert!(absent_code("index.html", page, has(&["public/app.js"])).is_empty());
        let js = "import { a } from './core.js';\nimport fs from 'node:fs';\nimport './gone.js';\nexport * from '../src/more.mjs';\n// import './no.js'\nimport x from './typed';";
        assert_eq!(absent_code("public/app.js", js, has(&["public/core.js"])), ["public/gone.js", "src/more.mjs"]);
        let ts = "import { a } from './a.js';\nimport { b } from './b.js';\n";
        assert_eq!(absent_code("src/main.ts", ts, has(&["src/a.ts"])), ["src/b.js"]);
    }
    #[test]
    fn a_served_page_may_point_at_addresses_and_at_its_own_top() {
        let page = r#"<html><link href="/styles.css"><a href="/menu">x</a><a href="/gone.css">y</a></html>"#;
        let has = |l: &'static [&'static str]| move |f: &str| l.contains(&f);
        let served = local_problems("public/index.html", page, has(&["package.json", "public/styles.css"]));
        assert!(served.len() == 1 && served[0].contains("/gone.css"), "{served:?}");
        // opened by hand there is nobody to answer such an address
        assert_eq!(local_problems("public/index.html", page, has(&["public/styles.css"])).len(), 2);
    }
    #[test]
    fn every_fault_of_a_plan_is_named_at_once() {
        let e = plan(&shop(), &TEAM, &[Who::Gemini], false).unwrap_err().0;
        assert!(e.starts_with(LACKING));
        for w in [
            "الهدف 1",
            ".gitignore",
            "الهدف 3",
            "password.js",
            "الهدف 5",
            "check",
            "الهدف 6",
            "start.cmd",
            "package.json",
        ] {
            assert!(e.contains(w), "{w}\n{e}");
        }
        assert!(!e.contains("الهدف 2") && !e.contains("الهدف 4"), "a good one is not blamed: {e}");
    }
    #[test]
    fn pictures_do_not_push_files_out_of_a_plan() {
        let goal = |i: usize| match i {
            0..20 => {
                json!({ "member": "chatgpt", "type": "image", "title": format!("صورة {i}"), "file": format!("p{i}"), "check": ["واضحة"] })
            }
            _ => {
                json!({ "member": "claude", "title": format!("ملف {i}"), "file": format!("f{i}.js"), "check": ["يعمل"], "needs": [i] })
            }
        };
        let plan = |n: usize| json!({ "summary": "x", "goals": (0..n).map(goal).collect::<Vec<_>>() }).to_string();
        let team = [Who::Claude, Who::Chatgpt];
        let p = super::plan(&plan(40), &team, &[Who::Chatgpt], false).unwrap();
        assert_eq!(p.goals.len(), 40);
        let late = json!({ "summary": "x", "goals": (20..46).chain(0..2).chain([45]).map(goal).collect::<Vec<_>>() })
            .to_string();
        let late = super::plan(&late, &team, &[Who::Chatgpt], false).unwrap();
        assert_eq!(late.goals.iter().filter(|g| g.goal.image()).count(), 2, "pictures after the last file stay");
        assert_eq!(
            super::plan(&plan(60), &team, &[Who::Chatgpt], false).unwrap().goals.len(),
            44,
            "24 files and their pictures"
        );
    }
    #[test]
    fn a_plan_is_put_right_by_its_changes_alone() {
        let whole = |t: &str| plan(t, &Who::MEMBERS, &[Who::Gemini], false).unwrap().goals;
        let made = |l: Vec<Step>| -> Vec<Goal> {
            let id = |i: usize| format!("g{i}");
            let one =
                |(i, x): (usize, Step)| Goal { id: id(i), needs: x.needs.into_iter().map(id).collect(), ..x.goal };
            l.into_iter().enumerate().map(one).collect()
        };
        let old = made(whole(
            r#"{"goals":[
            {"member":"claude","title":"العقد","type":"file","file":"api.md","covers":[1],"check":["واضح"]},
            {"member":"gemini","title":"شعار","type":"image","file":"logo","size":"800x600","covers":[2],"check":["واضح"]},
            {"member":"chatgpt","title":"الخادم","type":"file","file":"server.js","covers":[3],"needs":[1],"check":["يعمل"],"level":"light"},
            {"member":"claude","title":"ملاحظات","type":"file","file":"notes.md","covers":[],"check":["قصيرة"]}]}"#,
        ));
        let names = |l: &[Goal]| l.iter().map(|g| g.stem.clone().unwrap_or(g.path().into())).collect::<Vec<_>>();
        // nothing changes: only his answers were asked for
        let same = made(whole(&changed(r#"{"answers":[],"goals":[]}"#, &old).unwrap()));
        assert_eq!(same, old);
        // one is rewritten and now waits for a new one, and one is out
        let text = r#"{"drop":[4],"goals":[
            {"n":3,"member":"claude","title":"الخادم","type":"file","file":"server.js","covers":[3],"needs":[1,5],"check":["يعمل ويحفظ"]},
            {"n":5,"member":"chatgpt","title":"القاعدة","type":"file","file":"db.js","covers":[3],"needs":[1],"check":["تحفظ"]}]}"#;
        let l = made(whole(&changed(text, &old).unwrap()));
        assert_eq!(names(&l), ["api.md", "logo", "db.js", "server.js"]);
        assert_eq!((l[3].needs.clone(), l[3].member), (vec!["g0".to_string(), "g2".into()], Some(Who::Claude)));
        assert_eq!(l[1].size, Some((800, 600)));
        // the whole plan again is still a plan
        assert!(
            changed(r#"{"goals":[{"member":"claude","title":"صفحة","type":"file","file":"index.html"}]}"#, &old)
                .is_none()
        );
    }
    #[test]
    fn what_nobody_can_write_does_not_cost_the_rest_of_the_plan() {
        let p = plan(&shop(), &TEAM, &[Who::Gemini], true).unwrap();
        let files: Vec<_> = p.goals.iter().map(|g| g.goal.file.as_deref()).collect();
        assert_eq!(files, [Some("server/db.js"), None, Some("server/index.js")]);
        assert_eq!(p.goals[1].goal.what, GoalType::Image);
        assert_eq!(p.goals[2].needs, [0], "the numbers follow what is left");
        assert_eq!(p.goals[2].goal.check, ["الخادم"]);
        assert_eq!(p.left.len(), 3);
        // what is nothing at all stays a mistake
        let none = plan(&shop().replace("\"type\":\"file\"", "\"type\":\"image\""), &TEAM, &[], true).unwrap();
        assert_eq!((none.goals.len(), none.left.len()), (2, 4), "a picture nobody can make is left out too");
        assert!(plan(r#"{"goals":"لا"}"#, &TEAM, &[], true).is_err());
        assert!(plan(r#"{"goals":[{"title":"س","file":".env","check":["ص"]}]}"#, &TEAM, &[], true).is_err());
    }
}
