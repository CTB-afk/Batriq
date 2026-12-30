//! What each member is told. The words are in `prompts/*.jinja`; here is what goes into them.
//! Every turn gets a short packet for that turn only, not the whole conversation: it saves usage and keeps members on the task.
use crate::alike::words;
use crate::model::{Fact, Goal, GoalState, GoalType, Limit, Message, Task, TaskState, Who};
use crate::outside::{fenced, no_commands};
use crate::re;
use crate::text::{Find, head, len};
use minijinja::value::{Kwargs, Serde, Value};
use minijinja::{Environment, Error, UndefinedBehavior};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

pub const MAX_TRIES: u32 = 3;
pub const MAX_GOALS: usize = 24;
/// Pictures are drawn beside the files and hold nobody up, so they do not take the place of files in a plan.
pub const MAX_PICTURES: usize = 30;
pub const MAX_REQS: usize = 80;
pub const MAX_ROUNDS: u32 = 3;
pub const MAX_MISSING: usize = 8;
pub const MAX_QUESTIONS: usize = 3;
pub const MAX_SKILLS: usize = 4;
pub const MAX_LIST: usize = 8;
pub const MAX_EDIT: usize = 100_000;
/// Longer than that and a file is changed by its parts only: written again whole, some of it would be lost on the way.
pub const MAX_PARTS: usize = 380_000;
/// An auditor who reads whole files gets this much of each.
pub const WHOLE: usize = 120_000;
pub const MAX_ASKS: usize = 4;
pub const MAX_FOUND: usize = 8;
pub const ASK_ROUNDS: u32 = 3;
pub const ASK_DEPTH: u32 = 2;
pub const MAX_LOOK: usize = 3;
pub const MAX_PROBLEMS: usize = 8;
pub const ANGLES: [&str; 3] = [
    "الأساس العلمي والمعايير الرسمية: ما تقوله الجهات الرسمية والمراجع والأبحاث في هذا المجال، والأنظمة التي تنطبق، ومعايير الأمان وسهولة الوصول",
    "أفضل الأمثلة الموجودة: منتجات أو مشاريع مشابهة ناجحة، وكيف يعمل بها المحترفون الآن، وما الذي يجعلها جيدة",
    "ما يفشل وما ينساه الناس: أخطاء شائعة، وشكاوى مستخدمين بأرقامها، وما يحتاجه المستخدم الحقيقي. معايير الأمان والوصول والأنظمة عند زميلك",
];

pub fn clip(s: &str, n: usize) -> String {
    let all = len(s);
    if all > n {
        format!("{}\n[… اختُصر، الطول الكامل {all} حرفاً]", head(s, n))
    } else {
        s.to_string()
    }
}

/// What a turn needs to know about the project and its team.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Desk {
    pub title: String,
    pub team: Vec<Who>,
    pub full: bool,
    /// The owner handed the whole project over and is away.
    pub auto: bool,
    pub solo: bool,
    /// Who can make pictures now, and who is reached by the owner carrying messages to a website.
    pub makers: Vec<Who>,
    pub manual: Vec<Who>,
    /// In this turn he can look things up.
    pub opens: bool,
    /// The app can run a short piece of code for whoever writes a file of numbers.
    pub reckons: bool,
    /// What is left of each member's subscription, in words.
    pub left: String,
    /// Is Node.js on his computer? None when nobody looked.
    pub node: Option<bool>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyFile {
    pub name: String,
    pub text: String,
    /// The owner named it, so more of it is sent.
    pub named: bool,
}
/// The project folder, or what this team made earlier.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Files {
    pub names: Vec<String>,
    pub key: Vec<KeyFile>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub name: String,
    pub text: String,
}
impl Item {
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Item {
        Item { name: name.into(), text: text.into() }
    }
}
/// A skill as a member reads it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Aid {
    pub name: String,
    /// `ready`: a published guide. Otherwise the owner's own.
    pub from: String,
    pub when: String,
    pub steps: Vec<String>,
    pub avoid: Vec<String>,
    pub facts: Vec<Fact>,
    pub guide: Option<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub name: String,
    pub when: String,
}
/// What changed in a file that was there before the task.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Edit {
    pub file: String,
    /// The whole of it as it was, when it was written anew.
    pub old: Option<String>,
    pub same: usize,
    pub of: usize,
    pub text: String,
    pub left: usize,
}

// ---- the templates ----
fn list(v: &Value) -> Vec<Value> {
    v.try_iter().map(Iterator::collect).unwrap_or_default()
}
fn nothing(v: &Value) -> bool {
    v.is_undefined() || v.is_none()
}
fn who(v: &Value) -> &'static str {
    match v.as_str() {
        Some("user") => Who::User.name(),
        Some("app") => Who::App.name(),
        Some(id) => Who::read(id).map_or("", Who::name),
        None => "",
    }
}
fn strs(v: &Value) -> Vec<String> {
    list(v).iter().map(|x| x.to_string()).collect()
}
static PAGES: LazyLock<Environment<'static>> = LazyLock::new(|| {
    let mut e = Environment::empty();
    e.set_undefined_behavior(UndefinedBehavior::Chainable);
    e.add_function("dict", |v: Value, more: Kwargs| -> Result<Value, Error> {
        let mut all: BTreeMap<String, Value> =
            v.try_iter()?.map(|k| (k.to_string(), v.get_item(&k).unwrap_or_default())).collect();
        for k in more.args() {
            all.insert(k.to_string(), more.get(k)?);
        }
        more.assert_all_used()?;
        Ok(Value::from(all))
    });
    e.add_filter("name", |v: &Value| who(v));
    e.add_filter("names", |v: &Value| list(v).iter().map(who).collect::<Vec<_>>());
    e.add_filter("role", |v: &Value| v.as_str().and_then(Who::read).and_then(Who::card).map_or("", |c| c.role));
    e.add_filter("clip", |s: &Value, n: usize| if nothing(s) { String::new() } else { clip(&s.to_string(), n) });
    e.add_filter("fenced", |s: &Value| if nothing(s) { String::new() } else { fenced(&s.to_string()) });
    e.add_filter("nocommands", |s: &str| no_commands(s));
    e.add_filter("string", |v: &Value| if nothing(v) { String::new() } else { v.to_string() });
    e.add_filter("replace", |s: &str, a: &str, b: &str| s.replace(a, b));
    e.add_filter("default", |v: &Value, d: Value| if nothing(v) { d } else { v.clone() });
    e.add_filter("length", |v: &Value| match v.as_str() {
        Some(s) => len(s),
        None => v.len().unwrap_or(0),
    });
    e.add_filter("join", |v: &Value, sep: &str| strs(v).join(sep));
    e.add_filter("top", |v: &Value, n: usize| match v.as_str() {
        Some(s) => Value::from(head(s, n)),
        None => list(v).into_iter().take(n).collect(),
    });
    e.add_filter("end", |v: &Value, n: usize| -> Value {
        let l = list(v);
        l[l.len().saturating_sub(n)..].iter().cloned().collect()
    });
    e.add_filter("last", |v: &Value| list(v).pop().unwrap_or_default());
    e.add_filter("chain", |a: &Value, b: &Value| -> Value { list(a).into_iter().chain(list(b)).collect() });
    e.add_filter("items", |v: &Value| -> Value {
        list(v).into_iter().map(|k| Value::from(vec![k.clone(), v.get_item(&k).unwrap_or_default()])).collect()
    });
    // the records with these numbers, or all of them
    e.add_filter("pick", |v: &Value, only: Option<Value>| -> Value {
        let only = only.filter(|o| !nothing(o)).map(|o| list(&o));
        let has = |r: &Value| only.as_ref().is_none_or(|o| r.get_attr("id").is_ok_and(|id| o.contains(&id)));
        list(v).into_iter().filter(has).collect()
    });
    e.add_filter("where", |v: &Value, key: &str, is: Value| -> Value {
        list(v).into_iter().filter(|r| r.get_attr(key).is_ok_and(|x| x == is)).collect()
    });
    e.add_filter("within", |v: &Value, of: &Value| -> Value {
        list(v).into_iter().filter(|x| list(of).contains(x)).collect()
    });
    e.add_filter("without", |v: &Value, one: Value| -> Value { list(v).into_iter().filter(|x| *x != one).collect() });
    // where a goal stands in the plan, by its identifier
    e.add_filter("place", |v: &Value, id: Value| {
        list(v).iter().position(|g| g.get_attr("id").is_ok_and(|x| x == id)).map_or(-1, |i| i as i64)
    });
    let numbers = [
        ("MAX_GOALS", MAX_GOALS),
        ("MAX_PICTURES", MAX_PICTURES),
        ("MAX_REQS", MAX_REQS),
        ("MAX_MISSING", MAX_MISSING),
        ("MAX_QUESTIONS", MAX_QUESTIONS),
        ("MAX_LIST", MAX_LIST),
        ("MAX_EDIT", MAX_EDIT),
        ("MAX_PARTS", MAX_PARTS),
        ("MAX_ASKS", MAX_ASKS),
        ("MAX_FOUND", MAX_FOUND),
        ("MAX_LOOK", MAX_LOOK),
        ("MAX_PROBLEMS", MAX_PROBLEMS),
    ];
    for (name, n) in numbers {
        e.add_global(name, n);
    }
    static TEMPLATES: LazyLock<String> = LazyLock::new(|| {
        concat!(include_str!("../prompts/parts.jinja"), include_str!("../prompts/turns.jinja")).replace("\r\n", "\n")
    });
    if let Err(e) = e.add_template("turns", &TEMPLATES) {
        unreachable!("the prompts are part of the program and are tested: {e:#}");
    }
    e
});
pub type Words = Result<String, Error>;

/// The values one turn is written from.
struct Say(BTreeMap<&'static str, Value>);
impl Say {
    fn new(desk: &Desk, id: Who) -> Say {
        Say(BTreeMap::new()).with("room", desk).with("id", id)
    }
    fn with(mut self, name: &'static str, v: impl Serialize) -> Say {
        self.0.insert(name, Value::from(Serde(v)));
        self
    }
    fn task(self, t: &Task) -> Say {
        let old: Vec<_> = t.past.iter().flatten().flat_map(earlier_errors).take(8).collect();
        self.with("task", t).with("old_errors", old).with("handed", crate::drive::told(t))
    }
    fn goal(self, g: &Goal) -> Say {
        self.with("g", g)
    }
    fn aids(self, list: &[Labelled]) -> Say {
        self.with("aids", list)
    }
    fn edits(self, list: &[Edit]) -> Say {
        let (new, old): (Vec<&Edit>, Vec<&Edit>) = list.iter().partition(|e| e.old.is_some());
        self.with("rewritten", new).with("changed", old)
    }
    fn write(self, turn: &str) -> Words {
        let ctx = Value::from_pairs(self.0);
        PAGES.get_template("turns")?.render_captured(ctx)?.with_state_mut(|s| s.call_macro(turn, &[]))
    }
}
fn earlier_errors(p: &serde_json::Value) -> Vec<serde_json::Value> {
    let title = p["title"].as_str().unwrap_or("");
    let one = |e: &serde_json::Value| {
        let mut e = e.clone();
        e["what"] = format!("{} ({title})", e["what"].as_str().unwrap_or("")).into();
        e
    };
    p["errors"].as_array().into_iter().flatten().map(one).collect()
}

/// A skill with the mark members call it by.
#[derive(Debug, Clone, Serialize)]
pub struct Labelled {
    pub label: String,
    #[serde(flatten)]
    pub aid: Aid,
    /// Its whole text is sent: two published guides at most, more would bury the work.
    open: bool,
    /// All of it as one text, for whoever judges it.
    reading: String,
}
/// The skills one goal works by. A repair, or a piece a teammate asked for, has those of whatever wrote the same file; where the plan gave each piece its own, a piece without any needs none.
fn aids_for(aids: &[Aid], task: &Task, g: &Goal) -> Vec<Labelled> {
    if !g.skills.is_empty() || !task.goals.iter().any(|x| !x.skills.is_empty()) {
        return aids_of(aids, Some(g));
    }
    let same = |x: &&Goal| x.file.is_some() && x.file == g.file && !x.skills.is_empty();
    task.goals.iter().rev().find(same).map_or_else(Vec::new, |x| aids_of(aids, Some(x)))
}
/// The skills of this task; for one goal, only the ones the plan gave it.
pub fn aids_of(aids: &[Aid], g: Option<&Goal>) -> Vec<Labelled> {
    let label = |(i, a): (usize, &Aid)| {
        let reading = a.guide.clone().unwrap_or_else(|| {
            a.steps.iter().cloned().chain(a.avoid.iter().map(|x| format!("تجنّب: {x}"))).collect::<Vec<_>>().join("\n")
        });
        Labelled { label: format!("S{}", i + 1), aid: a.clone(), open: true, reading }
    };
    let all: Vec<Labelled> = aids.iter().enumerate().map(label).collect();
    let mine: Vec<Labelled> = all.iter().filter(|s| g.is_some_and(|g| g.skills.contains(&s.label))).cloned().collect();
    let mut out = if mine.is_empty() { all } else { mine };
    // in the order he was given them: the first are read whole
    out.sort_by_key(|s| g.and_then(|g| g.skills.iter().position(|l| *l == s.label)));
    out.iter_mut().filter(|s| s.aid.from == "ready").skip(2).for_each(|s| s.open = false);
    out
}

// ---- what goes into a turn, cut to size ----
/// The last talk within a budget, and older messages that are about what is being asked now.
fn history(messages: &[Message], budget: usize) -> String {
    let (mut out, mut used, mut whole) = (vec![], 0, true);
    let sent: Vec<&Message> = messages.iter().filter(|m| m.from != Some(Who::App)).collect();
    let name = |m: &Message| m.from.map_or("", Who::name);
    for m in sent.iter().rev() {
        let image = m.image.as_ref().map_or(String::new(), |i| format!("\n[أرفق صورة: {i}]"));
        // what he answers may be far up, or cut off
        let of = m.reply.as_ref().and_then(|id| messages.iter().find(|x| x.id == *id));
        let of = of.map_or(String::new(), |x| {
            format!("[يرد على {}: «{}»]\n", name(x), clip(&re!(r"\s+").swap(&x.text, " "), 600))
        });
        let line = format!("### {}\n{of}{}{image}", name(m), clip(&m.text, 4000));
        if used + len(&line) > budget {
            whole = false;
            break;
        }
        used += len(&line);
        out.push(line);
    }
    let older = &sent[..sent.len() - out.len()];
    let ask = sent.iter().rfind(|m| m.from == Some(Who::User)).map_or("", |m| m.text.as_str());
    let old = recalled(older, ask, 5);
    if !whole {
        out.push("[رسائل أقدم لم تُرسل]".into());
    }
    out.reverse();
    let talk = out.join("\n\n");
    if old.is_empty() {
        return talk;
    }
    let one = |m: &&Message| format!("- {}: {}", name(m), clip(&re!(r"\s+").swap(&m.text, " "), 500));
    format!("من رسائل أقدم، لأنها عن الموضوع نفسه:\n{}\n\n{talk}", old.iter().map(one).collect::<Vec<_>>().join("\n"))
}
/// Older messages about what is being asked now. A word said everywhere points to nothing, so rare ones count more; the owner's own words come first.
pub fn recalled<'a>(old: &[&'a Message], ask: &str, most: usize) -> Vec<&'a Message> {
    let want = words(ask);
    if old.is_empty() || want.is_empty() {
        return vec![];
    }
    let sets: Vec<_> = old.iter().map(|m| words(&m.text)).collect();
    let weight = |w: &String| 1.0 / (sets.iter().filter(|s| s.contains(w)).count() as f64).sqrt();
    let weights: HashMap<&String, f64> = want.iter().map(|w| (w, weight(w))).collect();
    let mut l: Vec<(usize, f64)> = vec![];
    for (i, m) in old.iter().enumerate() {
        let has: Vec<_> = want.iter().filter(|w| sets[i].contains(*w)).collect();
        if has.len() > 1 {
            l.push((
                i,
                has.iter().map(|w| weights[*w]).sum::<f64>() * if m.from == Some(Who::User) { 1.5 } else { 1.0 },
            ));
        }
    }
    l.sort_by(|a, b| b.1.total_cmp(&a.1));
    l.truncate(most);
    l.sort_by_key(|x| x.0);
    l.into_iter().map(|x| old[x.0]).collect()
}
/// The start and end of a long file, and the lines around what is being asked about. What is left out is said, with its line numbers.
pub fn excerpt(text: &str, hints: &[String], max: usize) -> String {
    if len(text) <= max {
        return text.to_string();
    }
    let hints = hints.join(" ").to_lowercase();
    let (mut terms, mut known): (Vec<&str>, std::collections::HashSet<&str>) = Default::default();
    for m in re!(r"[a-z_$][\w$-]{3,}|[\u0621-\u064a]{4,}|\d{2,}").find_iter(&hints) {
        if known.insert(&hints[m.range()]) {
            terms.push(&hints[m.range()]);
        }
    }
    let cut = |l: &str| if len(l) > 2000 { format!("{}…", head(l, 2000)) } else { l.to_string() };
    let lines: Vec<String> = text.split('\n').map(cut).collect();
    let (low, size): (Vec<String>, Vec<usize>) = lines.iter().map(|l| (l.to_lowercase(), len(l) + 1)).unzip();
    // A word found everywhere points to nowhere: the rarer it is in this file, the more its lines matter.
    let mut score = vec![0f64; lines.len()];
    // all the words are looked for in one pass: a long file against thousands of them took minutes one by one
    let mut found: Vec<Vec<usize>> = vec![vec![]; terms.len()];
    if let Ok(all) = aho_corasick::AhoCorasick::new(&terms) {
        for (i, l) in low.iter().enumerate() {
            for m in all.find_overlapping_iter(l) {
                let at = &mut found[m.pattern().as_usize()];
                if at.last() != Some(&i) {
                    at.push(i);
                }
            }
        }
    }
    for at in found {
        for &i in &at {
            for s in &mut score[i.saturating_sub(6)..=(i + 14).min(lines.len() - 1)] {
                *s += 1.0 / at.len() as f64;
            }
        }
    }
    let max = max as f64;
    let (mut keep, mut used) = (vec![false; lines.len()], 0);
    let mut take = |i: usize| {
        if keep[i] {
            return true;
        }
        if (used + size[i]) as f64 > max * 0.96 {
            return false;
        }
        keep[i] = true;
        used += size[i];
        true
    };
    let mut side = |order: &mut dyn Iterator<Item = usize>, share: f64| {
        let mut room = max * share;
        for i in order {
            room -= size[i] as f64;
            if room <= 0.0 {
                break;
            }
            take(i);
        }
    };
    side(&mut (0..lines.len()), 0.12);
    side(&mut (0..lines.len()).rev(), 0.05);
    let mut best: Vec<usize> = (0..lines.len()).filter(|&i| score[i] > 0.0).collect();
    best.sort_by(|&a, &b| score[b].total_cmp(&score[a]).then(a.cmp(&b)));
    let _ = best.into_iter().all(&mut take);
    let _ = (0..lines.len()).all(&mut take); // room is left: more of the start
    let (mut out, mut gap) = (vec![], None);
    for i in 0..=lines.len() {
        if i < lines.len() && !keep[i] {
            gap.get_or_insert(i);
            continue;
        }
        if let Some(g) = gap.take() {
            out.push(format!("[… حُذفت الأسطر {}-{i}]", g + 1));
        }
        if i < lines.len() {
            out.push(lines[i].clone());
        }
    }
    out.join("\n")
}
#[derive(Debug, Clone, Default, Serialize)]
struct Piece {
    name: String,
    text: String,
    cut: bool,
    away: bool,
}
/// Finished work from earlier goals, within a budget; of a long file, the lines this piece needs.
fn material(items: &[Item], each: usize, total: usize, about: &[String]) -> Vec<Piece> {
    let mut used = 0;
    items
        .iter()
        .map(|f| {
            let text = if about.is_empty() { clip(&f.text, each) } else { excerpt(&f.text, about, each) };
            let cut = used + len(&text) > total;
            used += if cut { 0 } else { len(&text) };
            Piece { name: f.name.clone(), text: if cut { String::new() } else { text }, cut, away: cut }
        })
        .collect()
}
/// What an auditor judges by: whole files. Only what is too long for one message is cut, around what he is asked about.
fn evidence(items: &[Item], task: &Task, ids: Option<&[u32]>, each: usize, total: usize) -> Vec<Piece> {
    let reqs = task.reqs.iter().flatten().filter(|r| ids.is_none_or(|l| l.contains(&r.id)));
    let asked: Vec<String> = reqs.flat_map(|r| [r.text.clone(), r.note.clone()]).collect();
    let about = |f: &str| -> Vec<String> {
        let goals = task.goals.iter().filter(|g| g.file.as_deref() == Some(f));
        let of =
            |g: &Goal| [g.title.clone()].into_iter().chain(g.check.clone()).chain([g.note.clone()]).collect::<Vec<_>>();
        asked.iter().cloned().chain(goals.flat_map(of)).collect()
    };
    let all: usize = items.iter().map(|f| len(&f.text).min(each)).sum();
    let share = if all <= total { each } else { (total / items.len()).max(6000) };
    let mut left = total;
    items
        .iter()
        .map(|f| {
            let text = excerpt(&f.text, &about(&f.name), share.min(each).min(left));
            if left < 2000 && len(&f.text) > left {
                return Piece { name: f.name.clone(), text: String::new(), cut: true, away: true };
            }
            left = left.saturating_sub(len(&text));
            Piece { name: f.name.clone(), cut: text != f.text, text, away: false }
        })
        .collect()
}
#[derive(Debug, Clone, Serialize)]
struct Count {
    name: String,
    all: usize,
    body: Option<usize>,
}
/// The number of words is counted, not guessed, when the owner asked for a length.
fn counts(task: &Task, items: &[Item]) -> Vec<Count> {
    let asked = [&task.text].into_iter().chain(&task.notes).cloned().collect::<Vec<_>>().join("\n");
    if !re!(r"(\d|[٠-٩]|مئة|مئتي|ألف|الف)[^.\n]{0,25}(كلم[ةه]|كلمات|words?\b)", "i").is(&asked)
    {
        return vec![];
    }
    let n = |s: &str| s.split(crate::text::space).filter(|w| w.chars().any(char::is_alphanumeric)).count();
    let one = |f: &Item| {
        let page = re!(r"\.html?$", "i").is(&f.name);
        let text =
            if page { re!(r"<(script|style)[\s\S]*?<\/\1>|<[^>]+>", "i").swap(&f.text, " ") } else { f.text.clone() };
        let refs =
            re!(r"^#{1,4}\s*(?:\d+[.)]\s*)?(?:قائمة\s+)?(?:المراجع|المصادر|References)\s*:?\s*$", "im").find(&text);
        Count {
            name: f.name.clone(),
            all: n(&text),
            body: refs.filter(|m| m.start() > 0).map(|m| n(&text[..m.start()])),
        }
    };
    items.iter().filter(|f| !f.text.is_empty() && re!(r"\.(md|txt|html?)$", "i").is(&f.name)).map(one).collect()
}
/// Work that stands on references: papers, books, official sources.
pub fn needs_sources(task: &Task, g: &Goal) -> bool {
    g.what == GoalType::File
        && re!(r"\.(md|txt|html?|docx?|bib|csv)$", "i").is(g.path())
        && re!(r"\bDOI\b|\bISBN\b|مراجع|مصادر|مصدر موث|أبحاث|بحث علمي|دراسات|أوراق علمية|محك[ّ]?مة|peer.?review|citation|references|literature", "i")
            .is(&format!("{} {} {}", task.text, g.title, g.check.join(" ")))
}
/// Files made of numbers that follow a rule.
fn by_rule(g: &Goal) -> bool {
    re!(r"\.(csv|tsv|json|geojson|svg|ics|xml|sql)$", "i").is(g.path())
        || (re!(r"\.(md|txt|html?)$", "i").is(g.path())
            && re!(r"احسب|حساب|جدول|قسط|تمويل|معادل|إحصا|احصا|ميزاني|calculat|schedule", "i").is(&format!(
                "{} {}",
                g.title,
                g.check.join(" ")
            )))
}
/// Is changing parts of it cheaper than writing it all again?
pub fn can_edit(prior: Option<&str>, g: &Goal) -> bool {
    prior.is_some_and(|p| only_parts(p) || (!g.whole && (1501..=MAX_EDIT).contains(&len(p))))
}
/// Too long to be written again whole.
pub fn only_parts(prior: &str) -> bool {
    (MAX_EDIT + 1..=MAX_PARTS).contains(&len(prior))
}

// ---- added to a turn after it is written, in the same place, once ----
const KEPT: &str = "ملاحظات حفظها صاحب المشروع لكم، والتزموا بها ما لم يخالفها طلبه الحالي:";
fn put_in(prompt: &str, text: &str) -> Option<String> {
    let at = prompt.find("\n\n")?;
    Some(format!("{}\n{text}{}", &prompt[..at], &prompt[at..]))
}
/// What the owner asked to be remembered goes right after the introduction. What he asks for now always wins over it.
pub fn with_memory(prompt: String, notes: &[String], draw: bool) -> String {
    if notes.is_empty() || prompt.contains(KEPT) {
        return prompt;
    }
    let lines = format!("{KEPT}\n{}", notes.iter().map(|n| format!("- {n}")).collect::<Vec<_>>().join("\n"));
    if draw { None } else { put_in(&prompt, &lines) }.unwrap_or_else(|| format!("{prompt}\n\n{lines}"))
}
/// What a member is told about himself.
pub fn with_self(prompt: String, text: &str) -> String {
    if text.is_empty() || prompt.contains("ملفك كما يعرفه التطبيق:") {
        return prompt;
    }
    put_in(&prompt, text).unwrap_or(prompt)
}
/// What the project's own record says.
pub fn with_context(prompt: String, text: &str) -> String {
    if text.is_empty() || prompt.contains("<project_context>") {
        return prompt;
    }
    put_in(&prompt, text).unwrap_or_else(|| format!("{text}\n\n{prompt}"))
}
/// What the application itself looked up for this question.
pub fn with_found(prompt: String, text: &str) -> String {
    if text.is_empty() || prompt.contains("<found>") {
        return prompt;
    }
    put_in(&prompt, text).unwrap_or_else(|| format!("{text}\n\n{prompt}"))
}
/// The tools he may ask for.
pub fn with_tools(prompt: String, text: &str) -> String {
    if text.is_empty() || prompt.contains("<tools>") {
        return prompt;
    }
    put_in(&prompt, text).unwrap_or_else(|| format!("{text}\n\n{prompt}"))
}
/// The part of a prompt that says what the answer looks like.
pub fn shape_of(prompt: &str) -> Option<&str> {
    prompt.rfind("أعد JSON فقط").map(|at| head(&prompt[at..], 8000))
}
/// Does this say anything the talk does not already have?
pub fn adds(text: &str, before: &[String]) -> bool {
    let w = words(text);
    if w.len() < 6 {
        return false;
    }
    let had = words(&before.join(" "));
    w.iter().filter(|x| !had.contains(*x)).count() as f64 / w.len() as f64 > 0.2
}

// ---- the turns ----
pub fn chat(desk: &Desk, id: Who, messages: &[Message], image: Option<&str>, back: bool) -> Words {
    Say::new(desk, id)
        .with("talk", history(messages, 12_000))
        .with("image", image)
        .with("back", back)
        .write("chat_turn")
}
/// A question from the editor, with what he had before him.
pub fn code(desk: &Desk, id: Who, mode: crate::aide::Mode, sheet: &str, messages: &[Message], back: bool) -> Words {
    Say::new(desk, id)
        .with("talk", history(messages, 8_000))
        .with("mode", mode.id())
        .with("sheet", sheet)
        .with("back", back)
        .write("code_turn")
}
/// One member, one angle, with the internet open and nothing else. `skill`: he also writes down what he learned as a skill. `look`: teammates wait for it.
pub fn study(desk: &Desk, id: Who, task: &Task, angles: &[String], skill: bool, look: bool) -> Words {
    Say::new(desk, id).task(task).with("angles", angles).with("skill", skill).with("look", look).write("study_turn")
}
#[derive(Default)]
pub struct First<'a> {
    pub files: Files,
    /// The first to speak says how big the request is.
    pub size: bool,
    pub web: bool,
    pub menu: &'a [Choice],
    pub limits: &'a [Limit],
}
pub fn opinion(desk: &Desk, id: Who, task: &Task, o: &First) -> Words {
    let say = Say::new(desk, id).task(task).with("files", &o.files).with("size", o.size).with("web", o.web);
    say.with("menu", o.menu).with("limits", o.limits).write("opinion_turn")
}
/// Only what he thinks, or what he finds in the files: nothing is planned or written.
pub fn view(desk: &Desk, id: Who, task: &Task, files: &Files, sources: &[Item]) -> Words {
    let say = Say::new(desk, id).task(task).with("files", files);
    say.with("items", material(sources, 12_000, 140_000, &[])).write("view_turn")
}
/// What all of them said, in one text for the owner.
pub fn sum(desk: &Desk, id: Who, task: &Task) -> Words {
    Say::new(desk, id).task(task).write("sum_turn")
}
/// The members answer each other. Only the disputed points, so a long talk does not eat the subscription.
pub fn debate(desk: &Desk, id: Who, task: &Task, last: bool, deep: bool) -> Words {
    Say::new(desk, id).task(task).with("last", last).with("deep", deep).write("debate_turn")
}
/// What was said in a meeting, with the name each speaks under.
#[derive(Debug, Clone, Serialize)]
pub struct Word {
    pub name: String,
    pub round: u32,
    pub text: String,
}
#[derive(Debug, Clone)]
pub struct Table<'a> {
    pub words: &'a [Word],
    pub facts: &'a [String],
    pub files: &'a Files,
    pub round: u32,
    pub last: bool,
    /// Each answers alone.
    pub rival: bool,
}
pub fn meet(desk: &Desk, id: Who, name: &str, task: &Task, o: &Table) -> Words {
    let s = Say::new(desk, id).task(task).with("name", name).with("words", o.words).with("facts", o.facts);
    let s = s.with("files", o.files).with("round", o.round).with("last", o.last);
    s.write(if o.rival { "alone_turn" } else { "meet_turn" })
}
/// One of them writes what came of it, or makes one answer of them all.
pub fn minutes(desk: &Desk, id: Who, task: &Task, o: &Table) -> Words {
    let s = Say::new(desk, id).task(task).with("words", o.words).with("facts", o.facts);
    s.write(if o.rival { "merge_turn" } else { "minutes_turn" })
}
/// As whom he speaks, before everything else.
pub fn with_role(prompt: String, role: &str) -> String {
    if role.is_empty() { prompt } else { format!("{role}\n\n{prompt}") }
}
pub fn review(desk: &Desk, id: Who, task: &Task, aids: &[Aid]) -> Words {
    Say::new(desk, id).task(task).aids(&aids_of(aids, None)).write("review_turn")
}
/// The list of skills for this project, read by somebody before anyone works by it.
pub fn kit(desk: &Desk, id: Who, task: &Task, aids: &[Aid]) -> Words {
    Say::new(desk, id).task(task).aids(&aids_of(aids, None)).write("kit_turn")
}
/// Before anyone plans: every detail of the request becomes a numbered line that has to be proven at the end. `ask`: the owner is here to answer.
pub fn spec(desk: &Desk, id: Who, task: &Task, files: &Files, ask: bool, menu: &[Choice], limits: &[Limit]) -> Words {
    let say = Say::new(desk, id).task(task).with("files", files).with("ask", ask);
    say.with("menu", menu).with("limits", limits).with("form", crate::drive::form(task)).write("spec_turn")
}
pub fn plan(desk: &Desk, id: Who, task: &Task, files: &Files, aids: &[Aid], revise: bool) -> Words {
    let say = Say::new(desk, id).task(task).with("files", files).aids(&aids_of(aids, None));
    say.with("revise", revise).write("plan_turn")
}
#[derive(Default)]
pub struct Work<'a> {
    pub items: &'a [Item],
    /// The file as it is now.
    pub previous: Option<&'a str>,
    pub pictures: &'a [String],
    /// The owner carries this turn to a website and back.
    pub manual: bool,
    /// Pictures on their way, by the names they will have.
    pub awaited: &'a [String],
    /// What teammates delivered at his request.
    pub got: &'a [&'a Goal],
    pub can_ask: bool,
    /// The app opens the page in a real browser afterwards.
    pub tried: bool,
    pub aids: &'a [Aid],
}
pub fn work(desk: &Desk, id: Who, task: &Task, g: &Goal, o: &Work) -> Words {
    let others = || task.goals.iter().filter(|x| x.id != g.id);
    let done: Vec<&Goal> = others().filter(|x| x.done() && !x.note.is_empty()).collect();
    let theirs: Vec<&Goal> = others()
        .filter(|x| {
            x.file.is_some() && x.what == GoalType::File && !x.done() && x.member != Some(id) && x.file != g.file
        })
        .collect();
    let mut before: Vec<&str> = vec![];
    for x in others().filter(|x| x.file.is_some() && x.file == g.file && x.done() && x.by != Some(id)) {
        let name = x.by.map_or("", Who::name);
        if !before.contains(&name) {
            before.push(name);
        }
    }
    let mut old: Vec<&String> = vec![];
    for p in g.rounds.iter().take(g.rounds.len().saturating_sub(1)).flat_map(|r| &r.problems) {
        if !g.problems.contains(p) && !old.contains(&p) {
            old.push(p);
        }
    }
    let about: Vec<String> = [&g.title].into_iter().chain(&g.check).chain(&g.problems).cloned().collect();
    // What this piece is built on is read whole: with half of an agreement in hand he can only guess the rest. Everything else is there for the way things are done here.
    let (base, rest): (Vec<Item>, Vec<Item>) = o.items.iter().cloned().partition(|f| {
        let draft = |x: &Goal| !x.done() && g.needs.contains(&x.id) && x.path() == f.name;
        g.reads.iter().any(|r| r.eq_ignore_ascii_case(&f.name)) || task.goals.iter().any(draft)
    });
    // A repair needs what its remarks are about, and a page of words needs the lines about it: the rest of a long file is a request away.
    let words = re!(r"\.(md|txt)$", "i").is(g.path());
    let mended = g.tries > 0 && o.previous.is_some();
    let (each, total) = if mended {
        (30_000, 90_000)
    } else if words {
        (40_000, 120_000)
    } else {
        (140_000, 260_000)
    };
    let (asked, base): (Vec<Item>, Vec<Item>) = base.into_iter().partition(|f| g.wanted.contains(&f.name));
    let mut items = material(&asked, 200_000, 400_000, &about);
    items.extend(material(&base, each, total, &about));
    items.extend(material(&rest, 12_000, 30_000, &about));
    Say::new(desk, id)
        .task(task)
        .goal(g)
        .aids(&aids_for(o.aids, task, g))
        .with("items", items)
        .with("previous", o.previous)
        .with("can_edit", can_edit(o.previous, g))
        .with("only_parts", o.previous.is_some_and(only_parts))
        .with("by_rule", by_rule(g))
        .with("pictures", o.pictures)
        .with("awaited", o.awaited)
        .with("got", o.got)
        .with("manual", o.manual)
        .with("can_ask", o.can_ask)
        .with("tried", o.tried)
        .with("mates_done", &done[done.len().saturating_sub(6)..])
        .with("theirs", theirs)
        .with("wrote_before", before)
        .with("old_faults", &old[old.len().saturating_sub(8)..])
        .write("work_turn")
}
pub fn draw(task: &Task, g: &Goal, aids: &[Aid]) -> Words {
    let l = if g.skills.is_empty() { vec![] } else { aids_of(aids, Some(g)) };
    let lines = |s: &Labelled| {
        s.aid.steps.iter().cloned().chain(s.aid.avoid.iter().map(|x| format!("Avoid: {x}"))).collect::<Vec<_>>()
    };
    let lines: Vec<String> = l.iter().flat_map(lines).collect();
    Say::new(&Desk::default(), Who::App).task(task).goal(g).with("aid_lines", lines).write("draw_turn")
}
#[derive(Default)]
pub struct Check<'a> {
    pub content: Option<&'a str>,
    /// Nobody else can judge it, so its author does.
    pub own: bool,
    pub files: &'a [String],
    /// Files its author changed beside it, and files it has to agree with.
    pub also: &'a [Item],
    pub near: &'a [Item],
    /// Whoever asked for it may ask for more.
    pub more: bool,
    pub edits: &'a [Edit],
    pub aids: &'a [Aid],
    /// The code that made the file, and what the registers say of its references.
    pub code: Option<&'a str>,
    pub cites: &'a str,
}
/// The longest change that is written out for a reviewer, and how much of a file he gets when he looks at it again.
pub const DIFF: usize = 9000;
const AGAIN: usize = 45_000;
pub fn check(desk: &Desk, id: Who, task: &Task, g: &Goal, o: &Check) -> Words {
    let text = o.content.unwrap_or("");
    let hints: Vec<String> = [text.to_string()].into_iter().chain(g.check.iter().cloned()).collect();
    // Whoever refused it read all of it: what changed since and what he asked for is what is left to judge.
    let again = g.rounds.last().filter(|r| r.by == Some(id) && !r.diff.is_empty() && len(&r.diff) < DIFF - 200);
    let seen = again.filter(|_| len(text) > AGAIN).map(|r| {
        let new = r.diff.lines().filter_map(|l| l.strip_prefix('+')).map(String::from);
        excerpt(text, &new.chain(r.problems.iter().cloned()).collect::<Vec<_>>(), AGAIN)
    });
    // what it has to agree with, never much more than the piece itself: of a picture's subject, the lines about it are enough
    let most = match (o.content, again) {
        (None, _) => 16_000,
        (_, Some(_)) => 10_000,
        (Some(c), None) => (len(c) * 2).clamp(12_000, 40_000),
    };
    let near: Vec<Item> = o.near.iter().map(|f| Item::new(&f.name, excerpt(&f.text, &hints, most))).collect();
    Say::new(desk, id)
        .task(task)
        .goal(g)
        .aids(&aids_for(o.aids, task, g))
        .edits(o.edits)
        .with("counts", counts(task, &[Item::new(g.path(), o.content.unwrap_or(""))]))
        .with("content", seen.as_deref().or(o.content))
        .with("partly", seen.is_some())
        .with("self", o.own)
        .with("files", o.files)
        .with("also", material(o.also, 12_000, 40_000, &[]))
        .with("near", material(&near, 42_000, 120_000, &[]))
        .with("more", o.more)
        .with("code_text", o.code)
        .with("cite_list", o.cites)
        .write("check_turn")
}
#[derive(Default)]
pub struct Report<'a> {
    pub items: &'a [Item],
    pub last: bool,
    pub files: &'a [String],
    /// He reads whole files.
    pub wide: bool,
    pub limits: &'a [Limit],
    /// There is no page to open, so he runs the work himself.
    pub run: bool,
    pub edits: &'a [Edit],
    pub aids: &'a [Aid],
}
pub fn report(desk: &Desk, id: Who, task: &Task, o: &Report) -> Words {
    let fixers: Vec<&Goal> = task.goals.iter().filter(|g| g.fix && g.done() && !g.note.is_empty()).collect();
    let (each, total) = if o.wide { (WHOLE, 300_000) } else { (15_000, 40_000) };
    Say::new(desk, id)
        .task(task)
        .aids(&aids_of(o.aids, None))
        .edits(o.edits)
        .with("counts", counts(task, o.items))
        .with("proof", evidence(o.items, task, None, each, total))
        .with("fixers", fixers)
        .with("last", o.last)
        .with("files", o.files)
        .with("limits", o.limits)
        .with("run", o.run)
        .with("walked", crate::drive::seen_words(task))
        .write("report_turn")
}
/// The auditor wrote some of what he judged. Whoever did not write it looks at those requirements alone, without being told what the author said.
pub fn second(desk: &Desk, id: Who, task: &Task, items: &[Item], ids: &[u32], again: &[u32], edits: &[Edit]) -> Words {
    Say::new(desk, id)
        .task(task)
        .edits(edits)
        .with("counts", counts(task, items))
        .with("proof", evidence(items, task, Some(ids), WHOLE, 300_000))
        .with("ids", ids)
        .with("again", again)
        .write("second_turn")
}
/// The owner handed the project over: after each piece of work, one member looks at the whole and says what comes next, or that it is finished.
pub fn next(desk: &Desk, id: Who, tasks: &[Task], files: &Files, sources: &[Item], left: usize) -> Words {
    let done: Vec<&Task> =
        tasks.iter().filter(|t| matches!(t.status, TaskState::Done | TaskState::Attention)).collect();
    let stopped =
        |t: &&Task| t.status == TaskState::Cancelled || (t.status == TaskState::Paused && t.resume_at.is_none());
    let mut short: Vec<&str> = vec![];
    for t in &done {
        short.extend(t.reqs.iter().flatten().filter(|r| r.ok == Some(false)).map(|r| r.text.as_str()));
        short.extend(t.goals.iter().filter(|g| g.status == GoalState::NeedsYou).map(|g| g.title.as_str()));
        short.extend(t.trial.iter().flat_map(|t| &t.faults).map(|f| f.text.as_str()));
    }
    Say::new(desk, id)
        .with("files", files)
        .with("items", material(sources, 12_000, 140_000, &[]))
        .with("off", tasks.iter().filter(stopped).collect::<Vec<_>>())
        .with("done", &done)
        .with("short", short)
        .with("left", left)
        .write("next_turn")
}
#[derive(Default)]
pub struct Decide<'a> {
    pub content: Option<&'a str>,
    pub again: bool,
    /// It may be accepted as it is.
    pub may: bool,
    pub here: bool,
}
/// What may be decided about a piece of work that was refused too often.
pub fn choices(g: &Goal, again: bool, may: bool) -> Vec<&'static str> {
    [(may && g.draft.is_some(), "accept"), (again, "retry"), (true, "drop")]
        .into_iter()
        .filter(|x| x.0)
        .map(|x| x.1)
        .collect()
}
/// Three rejections would normally wait for the owner. When the decision was handed over, a member makes it.
pub fn decide(desk: &Desk, id: Who, task: &Task, g: &Goal, o: &Decide) -> Words {
    let mine = |s: &&crate::model::Slip| s.goal.as_ref() == Some(&g.id) && !g.problems.contains(&s.what);
    Say::new(desk, id)
        .task(task)
        .goal(g)
        .with("earlier", task.slips.iter().filter(mine).take(8).collect::<Vec<_>>())
        .with("last_answer", g.rounds.iter().rev().map(|r| &r.answer).find(|a| !a.is_empty()))
        .with("content", o.content)
        .with("again", o.again)
        .with("may", o.may)
        .with("here", o.here)
        .with("choices", choices(g, o.again, o.may))
        .write("decide_turn")
}
/// The answer is there and only its form is broken: it is put into form, without the files and the request being read again.
pub fn reshape(reply: &str, shape: &str) -> Words {
    let args = [Value::from(reply), Value::from(shape)];
    PAGES
        .get_template("turns")?
        .render_captured(Value::default())?
        .with_state_mut(|s| s.call_macro("reshape_turn", &args))
}
/// The answer reads well and a few places in it cannot be used: he puts those right and keeps the rest, without thinking it all out again.
pub fn mend(reply: &str, shape: &str, why: &str) -> Words {
    let args = [Value::from(reply), Value::from(shape), Value::from(why)];
    PAGES.get_template("turns")?.render_captured(Value::default())?.with_state_mut(|s| s.call_macro("mend_turn", &args))
}
/// The words of the app's own rules for a list of requirements: a member may take them for something the owner asked.
pub static OWN_RULES: LazyLock<crate::alike::Words> = LazyLock::new(|| {
    let desk = Desk { team: vec![Who::Claude], ..Default::default() };
    let said = crate::model::Said { member: Some(Who::Claude), ..Default::default() };
    let task = Task { debate: vec![said], ..Default::default() };
    let text = spec(&desk, Who::Claude, &task, &Files::default(), false, &[Choice::default()], &[]);
    words(&text.unwrap_or_else(|e| unreachable!("the prompts are part of the program and are tested: {e:#}")))
});
