//! What the team knows how to do (skills) and what it went through (experiences).
//! A skill, or a change to one, exists only after the owner said yes; until then it is a proposal that no member is given.
//! An experience is the record of finished work: what was decided, and every rejection or fault that really happened. The app writes it, not a model.
use crate::alike::{Words, alike, words};
use crate::links::clean_url;
use crate::memory::secret;
use crate::model::{Fact, Who, saved};
use crate::text::brief;
use crate::when::now;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::sync::LazyLock;
use uuid::Uuid;

pub const MAX_SKILLS: usize = 120;
pub const MAX_PAST: usize = 300;
pub const PICK: usize = 4;
pub const MAX_FACTS: usize = 12;

saved!(Body { name: String, area: String, when: String, steps: Vec<String>, avoid: Vec<String>, facts: Vec<Fact> });
saved!(
/// Every change is a new version. The one in use is always the newest.
Version {
    v: u32,
    at: String,
    name: String,
    area: String,
    when: String,
    steps: Vec<String>,
    avoid: Vec<String>,
    facts: Vec<Fact>,
    from: String,
    back: Option<u32>,
    why: String,
    proof: Vec<Value>,
    by: Option<Who>,
    room: Option<String>,
    title: Option<String>,
    made: Option<Value>,
});
saved!(Source { kind: String, room: Option<String>, title: Option<String>, by: Option<Who>, file: Option<String> });
saved!(
/// What a reviewer saw of a skill in one piece of work.
Sight { goal: String, by: Option<Who>, from: Option<Who>, ok: bool, note: String });
saved!(
/// One task that worked by a skill, and how that work went.
Use {
    task: String,
    title: String,
    room: Option<String>,
    at: String,
    v: Option<u32>,
    why: String,
    done: bool,
    goals: Option<(usize, usize)>,
    first: usize,
    reqs: Option<(usize, usize)>,
    tried: bool,
    faults: usize,
    pressed: u32,
    slips: usize,
    seen: Vec<Sight>,
});
saved!(Skill { id: String, on: bool, source: Source, versions: Vec<Version>, uses: Vec<Use>, gone: Option<String> });
saved!(
/// What waits for the owner's yes. Without a `kind` the team learned it from its own work.
Proposal {
    id: String,
    at: String,
    kind: Option<String>,
    skill: Option<String>,
    draft: Body,
    why: String,
    proof: Vec<Value>,
    by: Option<Who>,
    room: Option<String>,
    title: Option<String>,
    task: Option<String>,
    file: Option<String>,
    made: Option<Value>,
    like: Option<String>,
    // brought, or made in a talk
    job: Option<String>,
    /// The text it came from.
    raw: String,
    /// Objections nobody settled.
    open: Vec<crate::school::Objection>,
    rounds: u32,
    team: Vec<Who>,
    /// The earlier work it came from.
    from: Option<String>,
    // looked up
    chat: Option<String>,
    part: Option<String>,
    /// None of its sources opened.
    bare: bool,
});
saved!(Helped { task: String, at: String, room: Option<String>, title: String });
saved!(
/// How a task went, counted by the app. The pairs say how many, and of how many.
Outcome { done: bool, goals: Option<(usize, usize)>, first: usize, reqs: Option<(usize, usize)>, tried: bool, faults: usize, pressed: u32, slips: usize });
saved!(Mistake {
    what: String,
    #[serde(rename = "where")]
    place: String,
    by: Option<Who>,
    from: Option<Who>,
    kind: String,
    cause: String,
    fix: String,
    solved: bool,
});
saved!(Known { id: String, name: String, v: Option<u32> });
saved!(Past {
    id: String,
    room: Option<String>,
    skills: Vec<Known>,
    key: Option<String>,
    title: String,
    text: String,
    at: String,
    decisions: Vec<String>,
    errors: Vec<Mistake>,
    result: Outcome,
    on: Option<bool>,
    helped: Vec<Helped>,
});

#[derive(Deserialize)]
struct Start {
    areas: IndexMap<String, String>,
    skills: Vec<Value>,
}
/// The skills the team starts with. The owner can change, switch off or delete any of them; his change becomes a new version.
static BASE: LazyLock<Start> = LazyLock::new(|| match serde_json::from_str(include_str!("../data/base-skills.json")) {
    Ok(x) => x,
    Err(e) => unreachable!("part of the program, and tested: {e}"),
});
pub fn areas() -> &'static IndexMap<String, String> {
    &BASE.areas
}

impl Version {
    pub fn body(&self) -> Body {
        Body {
            name: self.name.clone(),
            area: self.area.clone(),
            when: self.when.clone(),
            steps: self.steps.clone(),
            avoid: self.avoid.clone(),
            facts: self.facts.clone(),
            ..Default::default()
        }
    }
    fn of(v: u32, body: Body, from: &str) -> Version {
        let Body { name, area, when, steps, avoid, facts, .. } = body;
        Version { v, at: now(), name, area, when, steps, avoid, facts, from: from.into(), ..Default::default() }
    }
    /// The proof that came with a proposal stays with the version.
    fn proved(mut self, p: &Proposal) -> Version {
        self.why = p.why.clone();
        self.proof = p.proof.clone();
        self.by = p.by;
        self.room = p.room.clone();
        self.title = p.title.clone();
        self.made = p.made.clone();
        self
    }
}
fn text(v: &Value, n: usize) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => brief(s, n),
        v => brief(&v.to_string(), n),
    }
}
fn lines(v: &Value, n: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for x in v.as_array().into_iter().flatten().filter_map(Value::as_str).map(|x| brief(x, 260)) {
        if !x.is_empty() && !out.contains(&x) {
            out.push(x);
        }
    }
    out.truncate(n);
    out
}
/// What was looked up, with where it was read and when.
fn facts(v: &Value) -> Vec<Fact> {
    let mut out: Vec<Fact> = vec![];
    for f in v.as_array().into_iter().flatten() {
        let Some(url) = clean_url(f["url"].as_str().unwrap_or("")) else { continue };
        let text_ = text(&f["text"], 300);
        if text_.is_empty() || out.iter().any(|x| x.url == url && x.text == text_) {
            continue;
        }
        let at = Some(text(&f["at"], 30)).filter(|a| !a.is_empty()).unwrap_or_else(now);
        let state = if f["state"] == "read" { "read" } else { "open" };
        out.push(Fact {
            text: text_,
            url,
            title: text(&f["title"], 140),
            state: state.into(),
            at,
            ..Default::default()
        });
    }
    out.truncate(MAX_FACTS);
    out
}
/// Checks what a person or a model wrote. The error says why it is not a skill.
pub fn shape(d: &Value) -> Result<Body, String> {
    let area = d["area"].as_str().filter(|a| areas().contains_key(*a)).unwrap_or("").to_string();
    let body = Body {
        name: text(&d["name"], 80),
        area,
        when: text(&d["when"], 240),
        steps: lines(&d["steps"], 8),
        avoid: lines(&d["avoid"], 5),
        facts: facts(&d["facts"]),
        ..Default::default()
    };
    if body.name.is_empty() || body.area.is_empty() || body.when.is_empty() || body.steps.is_empty() {
        return Err("المهارة تحتاج اسماً ومجالاً ومتى تُستخدم وخطوة واحدة على الأقل.".into());
    }
    let secrets = [&body.name, &body.when]
        .into_iter()
        .chain(&body.steps)
        .chain(&body.avoid)
        .chain(body.facts.iter().map(|f| &f.text))
        .any(|x| secret(x));
    if secrets {
        return Err("فيها ما يشبه كلمة سر أو مفتاحاً، فلن تُحفظ: كل عضو يقرأ المهارات.".into());
    }
    Ok(body)
}
fn value(b: &Body) -> Value {
    serde_json::to_value(b).unwrap_or_default()
}
/// All its words: what it is called, what it is for, and its steps.
fn all_words(name: &str, when: &str, steps: &[String]) -> Words {
    words(&[name, when].into_iter().chain(steps.iter().map(String::as_str)).collect::<Vec<_>>().join(" "))
}
fn least(a: &Words, b: &Words) -> f64 {
    a.len().min(b.len()) as f64
}

/// A skill as it is offered for a request, with how near it is to it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Card {
    pub id: String,
    pub v: u32,
    pub name: String,
    pub area: String,
    pub when: String,
    pub steps: Vec<String>,
    pub avoid: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<Fact>,
    pub from: String,
    pub found: Option<Who>,
    pub at: Option<String>,
    pub near: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Found {
    #[serde(flatten)]
    pub past: Past,
    /// It was done in the same project.
    pub mine: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    pub text: String,
    pub mine: bool,
    pub theirs: bool,
}
/// Two skills that say nearly the same: what is in which, and both together.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Versus {
    pub id: String,
    pub name: String,
    pub uses: usize,
    pub rows: Vec<Row>,
    pub over: usize,
    pub both: Body,
}
type Told = Result<(), String>;
fn no<T>(why: &str) -> Result<T, String> {
    Err(why.into())
}
const NOT_HERE: &str = "هذه المهارة غير موجودة.";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Skills {
    pub skills: Vec<Skill>,
    pub proposals: Vec<Proposal>,
    pub past: Vec<Past>,
    pub dropped: Vec<String>,
    pub refused: Vec<String>,
    pub chats: Vec<crate::school::Chat>,
    /// Making a skill out of something the owner brought, while it goes on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job: Option<crate::school::Job>,
}
impl Skills {
    /// The skill as a member gets it now.
    pub fn card_of(&self, id: &str) -> Option<Card> {
        let s = self.get(id)?;
        Some(s.card(s.now()?))
    }
    /// The skills the app comes with are added when they are missing, and never put back over the owner's changes.
    pub fn with_base(mut self) -> Skills {
        for b in &BASE.skills {
            let id = b["id"].as_str().unwrap_or("");
            if self.get(id).is_none()
                && let Ok(body) = shape(b)
            {
                let source = Source { kind: "base".into(), ..Default::default() };
                let versions = vec![Version::of(1, body, "base")];
                self.skills.push(Skill { id: id.into(), on: true, source, versions, ..Default::default() });
            }
        }
        self
    }
    pub fn get(&self, id: &str) -> Option<&Skill> {
        self.skills.iter().find(|s| s.id == id)
    }
    fn there(&mut self, id: &str) -> Result<&mut Skill, String> {
        self.skills.iter_mut().find(|s| s.id == id && s.gone.is_none()).ok_or_else(|| NOT_HERE.into())
    }
    pub fn live(&self) -> impl Iterator<Item = &Skill> {
        self.skills.iter().filter(|s| s.on && s.gone.is_none())
    }
    /// A skill that says nearly the same.
    pub fn twin(&self, body: &Body, but: Option<&str>) -> Option<&Skill> {
        let mine = all_words(&body.name, &body.when, &body.steps);
        self.skills.iter().find(|s| {
            let Some(c) = s.now().filter(|_| s.gone.is_none() && Some(s.id.as_str()) != but) else { return false };
            let theirs = all_words(&c.name, &c.when, &c.steps);
            c.name == body.name || alike(&mine, &theirs) >= 0.8 * least(&mine, &theirs)
        })
    }

    // ---- what the owner does ----
    fn push(&mut self, body: Body, source: Source, p: Option<&Proposal>) -> Told {
        if self.live().any(|s| s.now().is_some_and(|c| c.name == body.name)) {
            return no("توجد مهارة بهذا الاسم. عدّلها بدلاً من ذلك.");
        }
        if self.skills.iter().filter(|s| s.gone.is_none()).count() >= MAX_SKILLS {
            return Err(format!("وصلت إلى {MAX_SKILLS} مهارة. احذف ما لا تحتاجه."));
        }
        let mut v = Version::of(1, body, &source.kind);
        if let Some(p) = p {
            v = v.proved(p);
        }
        self.skills.push(Skill {
            id: Uuid::new_v4().to_string(),
            on: true,
            source,
            versions: vec![v],
            ..Default::default()
        });
        Ok(())
    }
    pub fn add(&mut self, d: &Value) -> Told {
        self.push(shape(d)?, Source { kind: "user".into(), ..Default::default() }, None)
    }
    fn change(&mut self, id: &str, body: Body, from: &str, more: impl FnOnce(Version) -> Version) -> Told {
        let s = self.there(id)?;
        let Some(old) = s.now() else { return no(NOT_HERE) };
        if old.body() != body {
            let v = more(Version::of(old.v + 1, body, from));
            s.versions.push(v);
        }
        Ok(())
    }
    /// What he does not say about facts stays as it was.
    pub fn edit(&mut self, id: &str, d: &Value) -> Told {
        let s = self.there(id)?;
        let mut body = shape(d)?;
        if d["facts"].is_null() {
            body.facts = s.now().map(|c| c.facts.clone()).unwrap_or_default();
        }
        self.change(id, body, "user", |v| v)
    }
    /// Going back writes the old words again as a new version, so nothing is lost.
    pub fn back(&mut self, id: &str, v: u32) -> Told {
        let old = self.there(id).ok().and_then(|s| s.versions.iter().find(|x| x.v == v)).map(Version::body);
        let Some(old) = old else { return no("هذا الإصدار غير موجود.") };
        self.change(id, old, "back", |x| Version { back: Some(v), ..x })
    }
    pub fn set(&mut self, id: &str, on: bool) -> Told {
        self.there(id)?.on = on;
        Ok(())
    }
    pub fn remove(&mut self, id: &str) -> Told {
        let Some(s) = self.skills.iter_mut().find(|s| s.id == id) else { return no(NOT_HERE) };
        s.gone = Some(now());
        self.proposals.retain(|p| p.skill.as_deref() != Some(id));
        Ok(())
    }
    pub fn restore(&mut self, id: &str) -> Told {
        let gone = self.skills.iter_mut().find(|s| s.id == id && s.gone.is_some());
        gone.map(|s| s.gone = None).ok_or_else(|| NOT_HERE.into())
    }
    fn waiting(&self, id: &str) -> Result<Proposal, String> {
        self.proposals.iter().find(|p| p.id == id).cloned().ok_or_else(|| "هذا الاقتراح غير موجود.".into())
    }
    /// His yes, with his own changes if he made any. `into`: he puts it into a skill he has.
    pub fn accept(&mut self, id: &str, draft: Option<&Value>, into: Option<&str>) -> Told {
        let p = self.waiting(id)?;
        let at = p.skill.as_deref().or(into);
        let kind = p.kind.clone().unwrap_or_else(|| "learned".into());
        let mut d = draft.cloned().unwrap_or_else(|| value(&p.draft));
        let theirs = at.and_then(|id| self.get(id)).and_then(Skill::now).map(|c| c.facts.clone()).unwrap_or_default();
        let all: Vec<Fact> = p.draft.facts.iter().cloned().chain(theirs).collect();
        if !all.is_empty() {
            d["facts"] = serde_json::to_value(all).unwrap_or_default();
        }
        let body = shape(&d)?;
        match at {
            Some(at) => self.change(at, body, &kind, |v| v.proved(&p))?,
            None => {
                let source = Source {
                    kind,
                    room: p.room.clone(),
                    title: p.title.clone(),
                    by: p.by,
                    file: p.file.clone(),
                    ..Default::default()
                };
                self.push(body, source, Some(&p))?;
            }
        }
        self.proposals.retain(|x| x.id != p.id);
        Ok(())
    }
    pub fn refuse(&mut self, id: &str) -> Told {
        let p = self.waiting(id)?;
        self.proposals.retain(|x| x.id != p.id);
        self.refused.push(p.mark());
        self.refused.drain(..self.refused.len().saturating_sub(200));
        Ok(())
    }

    // ---- what the team does ----
    /// Skills to choose from for a request: the closest first. What a skill is for counts more than the words of its steps,
    /// and when many are equal, his own come before the ones the app came with.
    pub fn menu(&self, text: &str, n: usize) -> Vec<Card> {
        let w = words(text);
        let mut l: Vec<(&Skill, &Version, f64)> = self
            .live()
            .filter_map(|s| {
                let c = s.now()?;
                let near = match alike(&w, &words(&format!("{} {}", c.name, c.when))) {
                    0.0 => 0.0,
                    near => {
                        near + alike(&w, &all_words(&c.name, &c.when, &c.steps))
                            + if s.source.kind == "learned" { 0.25 } else { 0.0 }
                    }
                };
                Some((s, c, near))
            })
            .collect();
        l.sort_by(|a, b| b.2.total_cmp(&a.2).then((a.0.source.kind == "base").cmp(&(b.0.source.kind == "base"))));
        l.into_iter().take(n).map(|(s, c, near)| Card { near, ..s.card(c) }).collect()
    }
    /// Earlier work that is like this request, or was done in the same project.
    pub fn search(&self, text: &str, key: Option<&str>, not: Option<&str>, n: usize) -> Vec<Found> {
        let w = words(text);
        let mut l: Vec<(&Past, bool, f64)> = vec![];
        for p in self.past.iter().filter(|p| Some(p.id.as_str()) != not && p.on != Some(false)) {
            let theirs = words(&format!("{} {}", p.text, p.title));
            let (near, mine) = (alike(&w, &theirs), p.key.as_deref() == key);
            if mine || (near >= 1.5 && near >= 0.08 * least(&w, &theirs)) {
                l.push((p, mine, near));
            }
        }
        l.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| b.0.at.cmp(&a.0.at)));
        l.into_iter().take(n).map(|(p, mine, _)| Found { past: p.clone(), mine }).collect()
    }
    /// These experiences were used in a task.
    pub fn helped(&mut self, ids: &[String], by: Helped) {
        for p in self.past.iter_mut().filter(|p| ids.contains(&p.id)) {
            if !p.helped.iter().any(|h| h.task == by.task) {
                p.helped.push(Helped { at: now(), ..by.clone() });
            }
        }
    }
    /// A skill was given to a task: what the reviewers saw of it, and how that work went.
    pub fn used(&mut self, id: &str, u: Use) {
        if let Some(s) = self.skills.iter_mut().find(|s| s.id == id) {
            s.uses.retain(|x| x.task != u.task);
            s.uses.push(u);
            s.uses.drain(..s.uses.len().saturating_sub(100));
        }
    }
    pub fn record(&mut self, e: Past) {
        if self.dropped.contains(&e.id) {
            return;
        }
        let old = self.past.iter().position(|p| p.id == e.id).map(|i| self.past.remove(i)).unwrap_or_default();
        self.past.push(Past { on: Some(old.on.unwrap_or(true)), helped: old.helped, ..e });
        self.past.drain(..self.past.len().saturating_sub(MAX_PAST));
    }
    pub fn drop_past(&mut self, id: &str) {
        self.past.retain(|p| p.id != id);
        if !self.dropped.iter().any(|x| x == id) {
            self.dropped.push(id.into());
        }
        self.dropped.drain(..self.dropped.len().saturating_sub(2000));
    }
    pub fn set_past(&mut self, id: &str, on: bool) -> Told {
        let p = self.past.iter_mut().find(|p| p.id == id);
        p.map(|p| p.on = Some(on)).ok_or_else(|| "هذه الخبرة غير موجودة.".into())
    }
    /// The team learned something. The error is why it is not shown to the owner; otherwise it now waits for him.
    /// `draft`: a whole skill, or only what changes in the one it improves.
    pub fn propose(&mut self, p: Proposal, draft: &Value) -> Told {
        if p.proof.is_empty() {
            return no("بلا دليل من نتيجة حقيقية");
        }
        let mut whole = Map::new();
        let old = match &p.skill {
            Some(id) => {
                Some(self.there(id).ok().and_then(|s| s.now()).map(Version::body).ok_or("المهارة لم تعد موجودة")?)
            }
            None => None,
        };
        if let Some(Value::Object(b)) = old.as_ref().map(value) {
            whole.extend(b);
        }
        whole.extend(draft.as_object().cloned().unwrap_or_default());
        let body = shape(&whole.into())?;
        if old.as_ref() == Some(&body) {
            return no("لا تغيّر شيئاً");
        }
        if old.is_none() && self.twin(&body, None).is_some() {
            return no("تشبه مهارة موجودة");
        }
        let made = Proposal { id: Uuid::new_v4().to_string(), at: now(), draft: body, ..p };
        if self.refused.contains(&made.mark()) {
            return no("رفضها صاحب المشروع من قبل");
        }
        let same = |x: &Proposal| {
            x.kind.is_none()
                && if x.skill.is_some() {
                    x.skill == made.skill
                } else {
                    made.skill.is_none() && x.draft.name == made.draft.name
                }
        };
        self.proposals.retain(|x| !same(x));
        self.proposals.push(made);
        // only the oldest of what they learned gives way, never what he brought
        let mut extra = self.proposals.iter().filter(|x| x.kind.is_none()).count().saturating_sub(40);
        self.proposals.retain(|x| {
            let out = extra > 0 && x.kind.is_none();
            extra -= usize::from(out);
            !out
        });
        Ok(())
    }
    /// Brought from outside or made in a talk: no work has proved it yet, and it says so.
    pub fn offer(&mut self, p: Proposal, draft: &Value) -> Told {
        let body = shape(draft)?;
        let like = self.twin(&body, None).map(|s| s.id.clone());
        self.proposals.push(Proposal { id: Uuid::new_v4().to_string(), at: now(), draft: body, like, ..p });
        Ok(())
    }
    pub fn versus(&self, p: &Proposal) -> Option<Versus> {
        let s = self.get(p.like.as_deref()?).filter(|s| s.gone.is_none())?;
        let (a, b) = (s.now()?, &p.draft);
        let near = |x: &String, y: &String| {
            let (m, n) = (words(x), words(y));
            x == y || (least(&m, &n) > 0.0 && alike(&m, &n) >= 0.6 * least(&m, &n))
        };
        let new = |theirs: &[String], mine: &[String]| {
            theirs.iter().filter(|x| !mine.iter().any(|y| near(x, y))).cloned().collect::<Vec<_>>()
        };
        let (fresh, avoid) = (new(&b.steps, &a.steps), new(&b.avoid, &a.avoid));
        let old =
            a.steps.iter().map(|x| Row { text: x.clone(), mine: true, theirs: b.steps.iter().any(|y| near(x, y)) });
        let rows = old.chain(fresh.iter().map(|x| Row { text: x.clone(), mine: false, theirs: true })).collect();
        let mut titles: Vec<&str> = s.uses.iter().map(|u| u.title.as_str()).collect();
        titles.sort_unstable();
        titles.dedup();
        Some(Versus {
            id: s.id.clone(),
            name: a.name.clone(),
            uses: titles.len(),
            rows,
            over: (a.steps.len() + fresh.len()).saturating_sub(8),
            both: Body {
                steps: a.steps.iter().chain(&fresh).take(8).cloned().collect(),
                avoid: a.avoid.iter().chain(&avoid).take(5).cloned().collect(),
                facts: vec![],
                ..a.body()
            },
        })
    }
}
impl Skill {
    pub fn now(&self) -> Option<&Version> {
        self.versions.last()
    }
    pub fn card(&self, c: &Version) -> Card {
        Card {
            id: self.id.clone(),
            v: c.v,
            name: c.name.clone(),
            area: c.area.clone(),
            when: c.when.clone(),
            steps: c.steps.clone(),
            avoid: c.avoid.clone(),
            facts: c.facts.clone(),
            from: self.source.kind.clone(),
            found: self.source.by,
            at: self.source.title.clone(),
            near: 0.0,
        }
    }
}
impl Proposal {
    /// How a refused proposal is known when it comes again.
    pub fn mark(&self) -> String {
        json!([self.skill, self.draft.name, if self.skill.is_some() { json!(self.draft.steps) } else { json!(0) }])
            .to_string()
    }
}
