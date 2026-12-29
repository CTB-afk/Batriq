//! A project handed over whole: what he chose, what was understood, the list of what he receives, and how each line of it is proven.
//! How good it has to be, and how much they decide without him, are two separate choices, and neither gives anyone a new permission.
//! The app walks each line itself: what a member says about it never counts as its proof.
use crate::model::{Gate, GateItem, Goal, GoalState, Task, saved};
use crate::re;
use crate::text::{Find, head, len, trim};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const LEVELS: [&str; 4] = ["draft", "whole", "pro", "final"];
pub const LOOKS: [&str; 4] = ["plain", "pro", "lux", "own"];
pub const SAYS: [&str; 3] = ["each", "key", "gone"];
/// What he can turn off. What was turned off is never told as done.
pub const SWITCHES: [&str; 9] =
    ["details", "identity", "assets", "cover", "visual", "tests", "improve", "reviewer", "ship"];
pub const KINDS: [&str; 8] = ["app", "api", "cli", "data", "game", "paper", "design", "other"];
/// These wait for him whatever he chose, however long he is away.
pub const MUST: [&str; 8] = ["publish", "pay", "send", "account", "delete", "real", "legal", "outside"];
/// The stages, in their order.
pub const STAGES: [&str; 5] = ["understand", "plan", "build", "try", "over"];
/// Lines of the list at most, and moves of one walk.
pub const MOST_LINES: usize = 40;
pub const MOST_MOVES: usize = 24;
/// With no more requests than this, one view is heard before the plan, and one reviewer.
pub const SMALL: u32 = 24;
/// Requests kept for the review and the report, at least.
const KEPT: u32 = 3;

saved!(
    /// What he chose before it began.
    Orders {
        level: String,
        /// Empty: the work has nothing to look at.
        look: String,
        say: String,
        off: Vec<String>,
        minutes: i64,
        /// Requests to the members. 0: no limit.
        asks: u32,
        cost: f64,
        /// Rounds of repair. 0: as the level has it.
        rounds: u32,
        /// A part or a goal of the project. Empty: all of it.
        part: String,
        /// Taken from his words, unless he chose it.
        kind: String,
        like: String,
        avoid: String,
        logo: String,
        /// Programs they made may be run on a copy, to see that they work.
        run: bool,
        /// Three designs of the main screen before anything is built, to choose from.
        ways: bool,
    }
);
saved!(Preset { id: String, name: String, orders: Orders });
saved!(Aim {
    goal: String,
    audience: String,
    problem: String,
    results: Vec<String>,
    platforms: String,
    language: String,
    limits: Vec<String>,
    data: String,
    links: Vec<String>,
});
saved!(
    /// A decision only he can take.
    Open {
        id: String,
        text: String,
        options: Vec<String>,
        why: String,
        /// One of `MUST`, or empty when the team could not settle it.
        must: String,
        /// The requirements that rest on it.
        covers: Vec<u32>,
        pick: String,
        at: String,
    }
);
saved!(
    /// One step of a walk: what is done, on what, and with what.
    Move { act: String, on: String, with: String }
);
saved!(
    /// One line of what is handed over.
    Line {
        id: u32,
        role: String,
        path: String,
        screen: String,
        input: String,
        result: String,
        fails: String,
        covers: Vec<u32>,
        /// `page`, `run`, `file`, or `read` when only an eye can judge it.
        proof: String,
        /// The page or the program it begins at.
        at: String,
        walk: Vec<Move>,
        /// `ok`, `bad`, `idle`, or empty before it was tried.
        state: String,
        /// What really happened, step by step.
        seen: Vec<String>,
        why: String,
        /// How the page looked at its end.
        shot: String,
        /// He tried it himself.
        his: bool,
        /// The app added it, because its kind needs it and nobody wrote it.
        added: bool,
    }
);
saved!(Left { path: String, why: String });
saved!(Screen { name: String, file: String, from: Vec<String>, states: Vec<String> });
saved!(Style { mood: String, colors: Vec<String>, font: String, space: String, corners: String, icons: String, motion: String, why: String });
saved!(
    /// A picture, a font or a sound of the result.
    Asset {
        file: String,
        /// `made`, `his`, `outside` or `unknown`.
        source: String,
        by: Option<crate::model::Who>,
        size: Option<(u32, u32)>,
        bytes: u64,
        used: Vec<String>,
        alt: String,
        /// It is asked for and is not there.
        missing: bool,
    }
);
saved!(Walked { made: usize, at: String, skipped: Option<String>, good: usize, all: usize });
saved!(Drive {
    orders: Orders,
    aim: Aim,
    kinds: Vec<String>,
    /// Only offered: nothing of it is done before he asks.
    offers: Vec<String>,
    open: Vec<Open>,
    list: Vec<Line>,
    out: Vec<Left>,
    screens: Vec<Screen>,
    style: Option<Style>,
    assets: Vec<Asset>,
    /// Signs of something unfinished in the files.
    loose: Vec<String>,
    /// The stages he approved, and the one that waits for him.
    passed: Vec<String>,
    stop: String,
    /// It was asked once more for what its kind needs.
    asked: bool,
    lacks: Vec<String>,
    /// The auditor corrected the names in a walk, once.
    mended: bool,
    walked: Option<Walked>,
    /// The point with the most lines proven, and how many.
    best: Option<Best>,
    /// The limit he set was reached: what was not begun is named.
    short: Vec<String>,
    /// How often he gave more.
    gave: u32,
});
saved!(Best { point: String, good: usize, all: usize, at: String });

impl Orders {
    pub fn fresh() -> Orders {
        Orders { level: "whole".into(), look: "pro".into(), say: "key".into(), ..Default::default() }
    }
    /// Whatever cannot be is put right.
    pub fn tidy(mut self) -> Orders {
        let one = |v: &mut String, l: &[&str], usual: &str| {
            if !l.contains(&v.as_str()) {
                *v = usual.into();
            }
        };
        one(&mut self.level, &LEVELS, "whole");
        one(&mut self.say, &SAYS, "key");
        if !self.look.is_empty() {
            one(&mut self.look, &LOOKS, "pro");
        }
        if !self.kind.is_empty() {
            one(&mut self.kind, &KINDS, "");
        }
        self.off.retain(|k| SWITCHES.contains(&k.as_str()));
        self.off.dedup();
        self.minutes = self.minutes.clamp(0, 24 * 60);
        self.asks = if self.asks == 0 { 0 } else { self.asks.clamp(8, 400) };
        self.cost = if self.cost.is_finite() { self.cost.clamp(0.0, 1000.0) } else { 0.0 };
        self.rounds = self.rounds.min(10);
        for t in [&mut self.part, &mut self.like, &mut self.avoid, &mut self.logo] {
            *t = head(trim(t), 600).to_string();
        }
        self
    }
    pub fn on(&self, key: &str) -> bool {
        !self.off.iter().any(|k| k == key)
    }
    pub fn rounds(&self) -> u32 {
        if !self.on("improve") {
            return 0;
        }
        match (self.rounds, self.level.as_str()) {
            (0, "draft") => 1,
            (0, "pro") => 4,
            (0, "final") => 6,
            (0, _) => 3,
            (n, _) => n,
        }
    }
    pub fn pace(&self) -> crate::usage::Pace {
        if (1..=SMALL).contains(&self.asks) {
            return crate::usage::Pace::Saver; // or the talk would take all of it
        }
        crate::usage::Pace::read(match self.level.as_str() {
            "draft" => "saver",
            "whole" => "",
            _ => "best",
        })
    }
}
impl Open {
    pub fn waits(&self) -> bool {
        self.pick.is_empty()
    }
}
/// Kinds that have something to look at.
pub fn visual(kinds: &[String]) -> bool {
    kinds.is_empty() || kinds.iter().any(|k| ["app", "game", "design", "paper", "other"].contains(&k.as_str()))
}
/// A picture of the main screen comes before a new thing with screens is built. Not for a draft, nor when hardly anything may be asked.
pub fn seen_first(d: &Drive) -> bool {
    let o = &d.orders;
    o.level != "draft"
        && o.on("assets")
        && !(1..=SMALL).contains(&o.asks)
        && d.kinds.iter().any(|k| ["app", "game", "design"].contains(&k.as_str()))
}
/// From his sentence: only so that the choices that make no sense are not shown. What the team understands counts later.
pub fn guess(text: &str) -> Vec<String> {
    let t = text.to_lowercase();
    let mut l: Vec<String> = vec![];
    let kinds = [
        ("cli", re!(r"سطر (ال)?[أا]وامر|\bcli\b|command[- ]line|terminal|سكربت|\bscript\b").is(&t)),
        ("api", re!(r"\bapi\b|واجهة برمجية|مكتبة برمجية|\blibrary\b|\bsdk\b").is(&t)),
        ("game", re!(r"لعبة|لعبه|\bgame\b").is(&t)),
        (
            "paper",
            re!(r"تقرير|مستند|وثيقة|بحث|عرض تقديمي|سيرة ذاتية|\breport\b|\bdocument\b|\bslides\b|\bpaper\b").is(&t),
        ),
        ("design", re!(r"شعار|هوية بصرية|بوستر|\blogo\b|\bposter\b|\bbranding\b").is(&t)),
        (
            "app",
            re!(r"تطبيق|موقع|صفحة|متجر|لوحة تحكم|نظام|\bapp\b|website|web ?site|\bpage\b|dashboard|\bstore\b").is(&t),
        ),
    ];
    l.extend(kinds.into_iter().filter(|x| x.1).map(|x| x.0.to_string()));
    let data = re!(r"تحويل بيانات|أتمتة|اتمتة|تنظيف بيانات|\bcsv\b|\bautomat|\bpipeline\b|\betl\b").is(&t);
    if data && !l.iter().any(|k| k != "paper" && k != "design") {
        l.push("data".into());
    }
    l
}
fn join(l: impl IntoIterator<Item = String>, by: &str) -> String {
    l.into_iter().collect::<Vec<_>>().join(by)
}
fn dashes(l: impl IntoIterator<Item = String>) -> String {
    join(l.into_iter().map(|x| format!("- {x}")), "\n")
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn word(v: &Value, n: usize) -> String {
    match v {
        Value::String(s) => head(trim(s), n).to_string(),
        Value::Number(x) => x.to_string(),
        _ => String::new(),
    }
}
fn words(v: &Value, most: usize, n: usize) -> Vec<String> {
    let l = if v.is_string() { std::slice::from_ref(v) } else { list(v) };
    l.iter().map(|x| word(x, n)).filter(|x| !x.is_empty()).take(most).collect()
}
fn numbers(v: &Value) -> Vec<u32> {
    let mut l: Vec<u32> = list(v)
        .iter()
        .filter_map(|x| x.as_u64().or_else(|| x.as_str()?.trim_start_matches(['R', 'r']).parse().ok()))
        .map(|n| n as u32)
        .collect();
    l.dedup();
    l
}
const PAGE: [&str; 9] = ["fill", "press", "pick", "key", "see", "not", "reopen", "open", "wait"];
const RUN: [&str; 9] = ["run", "serve", "ask", "code", "says", "quiet", "write", "twice", "same"];
const FILE: [&str; 4] = ["file", "has", "order", "pdf"];
/// The steps as a member wrote them: `["fill","الاسم","سارة"]`, or the same with names.
pub fn moves(v: &Value) -> Vec<Move> {
    let one = |x: &Value| {
        let m = match x.as_array() {
            Some(l) => {
                let at = |i: usize| l.get(i).map_or(String::new(), |v| word(v, 4000));
                Move { act: at(0).to_lowercase(), on: at(1), with: at(2), ..Default::default() }
            }
            None => Move {
                act: word(&x["act"], 20).to_lowercase(),
                on: word(&x["on"], 4000),
                with: word(&x["with"], 4000),
                ..Default::default()
            },
        };
        let known = [&PAGE[..], &RUN[..], &FILE[..]].iter().any(|l| l.contains(&m.act.as_str()));
        known.then_some(m)
    };
    list(v).iter().filter_map(one).take(MOST_MOVES).collect()
}
/// What a walk is made of tells how it is walked.
pub fn proof_of(l: &[Move]) -> &'static str {
    let any = |of: &[&str]| l.iter().any(|m| of.contains(&m.act.as_str()));
    match () {
        () if any(&["run", "serve"]) => "run",
        () if any(&["press", "fill", "see", "not", "reopen", "pick", "key"]) => "page",
        () if any(&FILE) => "file",
        () => "read",
    }
}
/// How many of them look at something, so that a walk cannot be made to pass by asking for less.
pub fn looks(l: &[Move]) -> usize {
    let eyes = ["see", "not", "code", "says", "quiet", "file", "has", "order", "pdf", "twice", "same", "reopen"];
    l.iter().filter(|m| eyes.contains(&m.act.as_str())).count()
}
/// What was understood, out of the answer that holds the requirements. False when there is none in it.
pub fn take(d: &mut Drive, j: &Value) -> bool {
    let h = &j["handover"];
    if !h.is_object() {
        return false;
    }
    let a = &h["aim"];
    d.aim = Aim {
        goal: word(&a["goal"], 400),
        audience: word(&a["audience"], 200),
        problem: word(&a["problem"], 400),
        results: words(&a["results"], 8, 200),
        platforms: word(&a["platforms"], 200),
        language: word(&a["language"], 80),
        limits: words(&a["limits"], 8, 200),
        data: word(&a["data"], 400),
        links: words(&a["links"], 8, 200),
        ..Default::default()
    };
    let mut kinds: Vec<String> = words(&h["kinds"], 4, 20);
    kinds.retain(|k| KINDS.contains(&k.as_str()));
    if !d.orders.kind.is_empty() {
        kinds.retain(|k| *k != d.orders.kind);
        kinds.insert(0, d.orders.kind.clone());
    }
    kinds.dedup();
    d.kinds = if kinds.is_empty() { vec!["other".into()] } else { kinds };
    d.offers = words(&h["offers"], 6, 240);
    let was = std::mem::take(&mut d.open);
    let mut n = 0;
    for x in list(&h["open"]).iter().take(8) {
        let must = word(&x["must"], 20);
        let text = word(&x["text"], 300);
        if text.is_empty() {
            continue;
        }
        n += 1;
        // what he already answered stays answered
        let old = was.iter().find(|o| o.text == text && !o.waits());
        d.open.push(Open {
            id: format!("D{n}"),
            options: words(&x["options"], 4, 120),
            why: word(&x["why"], 300),
            must: if MUST.contains(&must.as_str()) { must } else { String::new() },
            covers: numbers(&x["covers"]),
            pick: old.map_or(String::new(), |o| o.pick.clone()),
            at: old.map_or(String::new(), |o| o.at.clone()),
            text,
            ..Default::default()
        });
    }
    let line = |(i, x): (usize, &Value)| {
        let walk = moves(&x["walk"]);
        let proof = proof_of(&walk);
        Line {
            id: i as u32 + 1,
            role: word(&x["role"], 80),
            path: word(&x["path"], 200),
            screen: word(&x["screen"], 120),
            input: word(&x["input"], 200),
            result: word(&x["result"], 300),
            fails: word(&x["fails"], 300),
            covers: numbers(&x["covers"]),
            at: word(&x["at"], 160),
            proof: proof.into(),
            walk,
            ..Default::default()
        }
    };
    let all = list(&h["list"]).iter().filter(|x| !word(&x["path"], 200).is_empty());
    d.list = all.take(MOST_LINES).enumerate().map(line).collect();
    let left = |x: &Value| Left { path: word(&x["path"], 200), why: word(&x["why"], 300), ..Default::default() };
    d.out = list(&h["out"]).iter().map(left).filter(|x| !x.path.is_empty()).take(12).collect();
    let screen = |x: &Value| Screen {
        name: word(&x["name"], 80),
        file: word(&x["file"], 160),
        from: words(&x["from"], 8, 80),
        states: words(&x["states"], 12, 80),
        ..Default::default()
    };
    d.screens = list(&h["screens"]).iter().map(screen).filter(|x| !x.name.is_empty()).take(30).collect();
    let s = &h["style"];
    d.style = (s.is_object() && !d.orders.look.is_empty() && visual(&d.kinds)).then(|| Style {
        mood: word(&s["mood"], 160),
        colors: words(&s["colors"], 10, 60),
        font: word(&s["font"], 120),
        space: word(&s["space"], 120),
        corners: word(&s["corners"], 120),
        icons: word(&s["icons"], 120),
        motion: word(&s["motion"], 160),
        why: word(&s["why"], 300),
        ..Default::default()
    });
    d.lacks = lacks(d);
    true
}
/// What the kind of the work needs to be believed and no line of the list looks at.
pub fn lacks(d: &Drive) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut need = |yes: bool, text: &str| {
        if !yes && !out.iter().any(|x| x == text) {
            out.push(text.into());
        }
    };
    let draft = d.orders.level == "draft" || !d.orders.on("cover");
    let any = |proof: &str, f: &dyn Fn(&Line) -> bool| d.list.iter().any(|l| l.proof == proof && f(l));
    let has = |l: &Line, act: &str| l.walk.iter().any(|m| m.act == act);
    // the exit of a program is not 0, or the answer of a service is a refusal
    let bad = |l: &Line| {
        let calls = has(l, "ask");
        l.walk.iter().filter(|m| m.act == "code").any(|m| {
            let v = if m.with.is_empty() { &m.on } else { &m.with };
            if calls { v.starts_with(['4', '5', '!']) } else { v != "0" }
        })
    };
    let office = d.list.iter().flat_map(|l| &l.walk).any(|m| re!(r"\.(docx|pptx|xlsx)$", "i").is(&m.on));
    for k in &d.kinds {
        match k.as_str() {
            "app" => {
                need(
                    any("page", &|l| looks(&l.walk) > 0 && has(l, "press")),
                    "رحلة كاملة في الصفحة من أول ضغطة إلى نتيجتها",
                );
                if !draft {
                    need(
                        any("page", &|l| has(l, "reopen")),
                        "رحلة تعيد فتح الصفحة وتتأكد أن ما انحفظ باقٍ، أو أن فتحها مرة ثانية يعمل",
                    );
                    need(
                        any("page", &|l| has(l, "not") || !l.fails.is_empty()),
                        "رحلة لإدخال خاطئ أو ممنوع، وما الذي يظهر عندها",
                    );
                }
            }
            "cli" | "api" | "data" => {
                need(any("run", &|l| looks(&l.walk) > 0 && !bad(l)), "تشغيل بمدخل سليم ونتيجته المعروفة مسبقاً");
                if !draft {
                    need(any("run", &bad), "تشغيل بمدخل تالف أو ناقص، ورمز خروج غير الصفر ورسالة واضحة");
                    if k == "api" && any("run", &|l| has(l, "serve")) {
                        let refused = |l: &Line| {
                            l.walk
                                .iter()
                                .any(|m| m.act == "code" && ["401", "403"].iter().any(|c| m.with == *c || m.on == *c))
                        };
                        let open = d.list.iter().any(|l| l.fails.contains("بلا تفويض"));
                        need(
                            any("run", &refused) || open,
                            "طلب بلا إذن ورده 401 أو 403، أو بند سببه في fails «بلا تفويض» إن كانت الخدمة مفتوحة عمداً",
                        );
                    }
                }
                if k == "cli" {
                    need(
                        any("run", &|l| l.walk.iter().any(|m| m.act == "run" && m.with.contains("help"))),
                        "تشغيل ‎--help يعرض طريقة الاستخدام",
                    );
                }
                if k != "api" && !draft {
                    need(any("run", &|l| has(l, "twice")), "التشغيل مرتين بلا أثر مكرر");
                }
            }
            "game" => {
                need(
                    any("page", &|l| (has(l, "press") || has(l, "key")) && looks(&l.walk) > 0),
                    "جولة لعب: بداية وحركة ونتيجة تظهر",
                );
                if !draft {
                    need(
                        any("page", &|l| l.walk.iter().filter(|m| m.act == "press").count() > 1 || has(l, "reopen")),
                        "إعادة اللعب من جديد بعد النهاية",
                    );
                }
            }
            "paper" => {
                let paper = |act: &str| any("file", &|l| has(l, act)) || any("run", &|l| has(l, act));
                need(paper("has"), "الأجزاء المطلوبة موجودة في المستند");
                need(paper("order"), "ترتيب العناوين للقراءة");
                need(office || paper("pdf"), "تصدير المستند إلى PDF");
            }
            "design" => {
                need(any("file", &|_| true) || any("page", &|_| true), "ملف التصميم النهائي موجود وقابل للتعديل")
            }
            _ => need(d.list.iter().any(|l| l.proof != "read"), "بند واحد على الأقل يُجرَّب فعلاً"),
        }
    }
    out
}
/// What nobody wrote after being asked twice is on the list all the same, and is not proven.
pub fn add_lacking(d: &mut Drive) {
    for x in std::mem::take(&mut d.lacks) {
        let id = d.list.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        d.list.push(Line {
            id,
            path: x,
            proof: "read".into(),
            state: "idle".into(),
            why: "ما كتب أحد كيف يُجرَّب، فما نقدر نقول إنه مثبت.".into(),
            added: true,
            ..Default::default()
        });
    }
}
/// New walks from the auditor: only the names in them may change, never how much they look at.
pub fn mend(d: &mut Drive, v: &Value) -> usize {
    let mut n = 0;
    for x in list(v) {
        let Some(l) = x["id"].as_u64().and_then(|id| d.list.iter_mut().find(|l| u64::from(l.id) == id)) else {
            continue;
        };
        let walk = moves(&x["walk"]);
        if l.state != "bad" || walk == l.walk || proof_of(&walk) != l.proof || looks(&walk) < looks(&l.walk) {
            continue;
        }
        l.walk = walk;
        (l.state, l.seen, l.why) = (String::new(), vec![], String::new());
        n += 1;
    }
    n
}

// ---- what waits for him, and what is left of what he gave ----
/// The decision this goal rests on, when he has not taken it.
pub fn waits_on<'a>(d: &'a Drive, g: &Goal) -> Option<&'a Open> {
    // a goal that also does other things is not held for one of them, unless nothing else is in it
    d.open.iter().find(|o| o.waits() && !g.covers.is_empty() && g.covers.iter().all(|c| o.covers.contains(c)))
}
/// The same for a line of the list: it cannot be there before he decides.
pub fn line_waits<'a>(d: &'a Drive, l: &Line) -> Option<&'a Open> {
    d.open.iter().find(|o| o.waits() && !l.covers.is_empty() && l.covers.iter().all(|c| o.covers.contains(c)))
}
pub fn spent(t: &Task) -> Option<f64> {
    let l: Vec<f64> = t.spent.values().filter_map(|s| s.cost).collect();
    (!l.is_empty()).then(|| l.iter().sum())
}
/// Requests that may still begin new work. The rest is kept for the review and the report.
pub fn may_build(t: &Task, d: &Drive) -> bool {
    let o = &d.orders;
    let kept = (o.asks / 5).max(KEPT);
    let asks = o.asks == 0 || t.turns + kept < o.asks;
    let cost = o.cost <= 0.0 || spent(t).is_none_or(|c| c < o.cost * 0.8);
    asks && cost
}
/// Nothing at all is left.
pub fn used_up(t: &Task, d: &Drive) -> bool {
    let o = &d.orders;
    (o.asks > 0 && t.turns >= o.asks) || (o.cost > 0.0 && spent(t).is_some_and(|c| c >= o.cost))
}
/// Which stage it is in, by what is really there.
pub fn stage(t: &Task) -> usize {
    match () {
        () if t.status.over() || t.gate.is_some() => 4,
        () if t.reqs.is_none() => 0,
        () if t.goals.is_empty() || !t.plan_ok => 1,
        () if t.goals.iter().any(|g| matches!(g.status, GoalState::Todo | GoalState::Check)) => 2,
        () => 3,
    }
}

// ---- the end ----
/// The three words he may be told, and what keeps it from the next one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    /// `ship`: every line is proven. `try`: what is there works, and something is left. `short`: it is not to be relied on.
    pub word: &'static str,
    pub left: Vec<String>,
}
fn item(key: &str, ok: Option<bool>, text: &str, note: String, mut l: Vec<String>) -> GateItem {
    l.truncate(12);
    GateItem { key: key.into(), ok, text: text.into(), note, list: l, ..Default::default() }
}
/// What the door asks besides the usual, when the project was handed over whole.
pub fn at_the_door(t: &Task, g: &mut Gate) {
    let Some(d) = &t.drive else { return };
    let name = |l: &&Line| if l.why.is_empty() { l.path.clone() } else { format!("{}: {}", l.path, l.why) };
    let of = |s: &str| d.list.iter().filter(|l| l.state == s).collect::<Vec<_>>();
    let (good, bad) = (of("ok"), of("bad"));
    let idle: Vec<&Line> = d.list.iter().filter(|l| l.state != "ok" && l.state != "bad").collect();
    let count = format!("{} من {} بنود لها دليل", good.len(), d.list.len());
    // a program that ran on a copy, or a page that was walked through, was tried
    let tried = !good.is_empty() && bad.is_empty() && good.iter().any(|l| ["page", "run"].contains(&l.proof.as_str()));
    let untouched = t.trial.as_ref().is_none_or(|x| x.faults.is_empty()) && t.ran.iter().all(|r| r.ok);
    if let Some(i) = g.items.iter_mut().find(|i| i.key == "trial" && i.ok == Some(false) && tried && untouched) {
        (i.ok, i.text) = (Some(true), "جرّبه التطبيق بنفسه".into());
        (i.note, i.list) = ("بخطوات قائمة التسليم.".into(), vec![]);
    }
    if d.list.is_empty() {
        g.items.push(item(
            "walks",
            Some(false),
            "ما فيه قائمة تسليم",
            "ما كتب أحد وش يُسلَّم، فما فيه شيء نثبته.".into(),
            vec![],
        ));
    } else if !bad.is_empty() {
        g.items.push(item("walks", Some(false), "بنود ما نجحت عند تجربتها", count, bad.iter().map(name).collect()));
    } else if !idle.is_empty() {
        g.items.push(item("walks", Some(false), "بنود ما انجرّبت", count, idle.iter().map(name).collect()));
    } else {
        g.items.push(item("walks", Some(true), "كل بند في قائمة التسليم انجرّب", count, vec![]));
    }
    let open: Vec<String> = d.open.iter().filter(|o| o.waits()).map(|o| o.text.clone()).collect();
    if !open.is_empty() {
        g.items.push(item("decided", Some(false), "قرارات تنتظرك", "ما اخترنا عنك.".into(), open));
    }
    if !d.short.is_empty() {
        g.items.push(item(
            "budget",
            Some(false),
            "انتهت الميزانية قبل ما يكتمل",
            "ما بدؤوا في:".into(),
            d.short.clone(),
        ));
    }
    let gone: Vec<String> = d.assets.iter().filter(|a| a.missing).map(|a| a.file.clone()).collect();
    if !gone.is_empty() {
        g.items.push(item("assets", Some(false), "صور أو ملفات ناقصة", String::new(), gone));
    }
    if !d.loose.is_empty() {
        g.items.push(item("loose", Some(false), "بقي كلام مؤقت أو رابط فارغ", String::new(), d.loose.clone()));
    }
    let off = |k: &str| !d.orders.on(k);
    let shut: Vec<String> = [
        ("visual", "الفحص البصري"),
        ("tests", "الاختبارات"),
        ("reviewer", "المراجع المستقل"),
        ("cover", "تغطية كل الشاشات والمسارات"),
    ]
    .into_iter()
    .filter(|x| off(x.0))
    .map(|x| x.1.to_string())
    .collect();
    if !shut.is_empty() {
        // said, and it does not stand in the way of trying it
        g.items.push(item("off", None, "أقفلتها أنت، فما نقول إنها تحققت", String::new(), shut));
    }
    g.pass = g.items.iter().all(|i| i.ok != Some(false));
}
/// Everything that is not there yet rests on a decision of his: nothing else is wrong with it.
pub fn only_waits(t: &Task) -> bool {
    let Some(d) = t.drive.as_ref().filter(|d| d.open.iter().any(Open::waits)) else { return false };
    let rests = |id: u32| d.open.iter().any(|o| o.waits() && o.covers.contains(&id));
    t.goals.iter().all(|g| g.done() || waits_on(d, g).is_some())
        && t.reqs.iter().flatten().all(|r| r.ok != Some(false) || rests(r.id))
        && d.list.iter().all(|l| l.state == "ok" || line_waits(d, l).is_some())
}
/// What is told as left: a thing that only waits for his decision is told once, by its question.
pub fn left<'a>(t: &'a Task, g: &'a Gate) -> Vec<&'a GateItem> {
    let waits = only_waits(t);
    let told = |i: &&GateItem| i.ok != Some(true) && !(waits && ["reqs", "goals", "walks"].contains(&i.key.as_str()));
    g.items.iter().filter(told).collect()
}
pub fn verdict(t: &Task) -> Option<Verdict> {
    let (d, g) = (t.drive.as_ref()?, t.gate.as_ref()?);
    let mut left: Vec<String> = vec![];
    for i in self::left(t, g) {
        if i.key == "decided" && !i.list.is_empty() {
            left.extend(i.list.iter().cloned());
        } else if i.key == "reqs" && i.list.is_empty() && !i.note.is_empty() {
            left.push(i.note.clone());
        } else {
            left.push(i.text.clone());
        }
    }
    let done = t.goals.iter().any(Goal::done);
    let bad = |k: &str| g.items.iter().any(|i| i.key == k && i.ok == Some(false));
    let proven = d.list.iter().any(|l| l.state == "ok");
    let works = done && proven && !bad("files") && !bad("limits") && !d.list.iter().any(|l| l.state == "bad");
    let word = match () {
        () if g.pass && !g.items.iter().any(|i| i.key == "off") => "ship",
        () if works => "try",
        () => "short",
    };
    Some(Verdict { word, left })
}

// ---- what the members are told ----
fn level_words(l: &str) -> &'static str {
    match l {
        "draft" => {
            "نموذج أولي سريع: المسار الأساسي وحده يعمل فعلاً من أوله إلى آخره. اترك الحالات النادرة والتلميع، واذكر ما تركته في out."
        }
        "pro" => {
            "مشروع احترافي: كل المسارات والحالات، مع مدخلات خاطئة وطويلة وفارغة، وتفاصيل مدروسة، واختبارات للمنطق المهم."
        }
        "final" => {
            "منتج نهائي بأقصى عناية: كل ما في الاحترافي، وكل شاشة وحالة ومقاس ولغة مطلوبة، وسهولة وصول، وسرعة، ومستندات. لا يوسّع هذا المستوى نطاق الطلب ولا يعطيك إذناً جديداً."
        }
        _ => "مشروع متكامل: كل المسارات التي يحتاجها المستخدم وحالاتها الفارغة والخاطئة، مع مراجعة، بلا تلميع زائد.",
    }
}
fn look_words(l: &str) -> &'static str {
    match l {
        "plain" => "بسيط: عناصر واضحة ومساحات مريحة، بلا زخرفة.",
        "lux" => "فاخر ومخصص: شخصية بصرية خاصة بهذا المشروع في الخط واللون والمسافة والحركة، بلا قوالب جاهزة.",
        "own" => "اتبع الهوية القائمة في المشروع كما هي: ألوانها وخطوطها ومسافاتها. لا تخترع هوية ولا شعاراً.",
        _ => "احترافي: ألوان وخطوط ومسافات مدروسة ومتسقة في كل الشاشات.",
    }
}
/// What he chose, for everyone who works on it. Empty when nothing was handed over.
pub fn told(t: &Task) -> String {
    let Some(d) = &t.drive else { return String::new() };
    let o = &d.orders;
    let mut l = vec![format!("مستوى التنفيذ الذي اختاره: {}", level_words(&o.level))];
    if !o.part.is_empty() {
        l.push(format!("المطلوب جزء من المشروع فقط: {}. لا تغيّر غيره.", o.part));
    }
    let kinds = if d.kinds.is_empty() { guess(&t.text) } else { d.kinds.clone() };
    if !o.look.is_empty() && visual(&kinds) {
        l.push(format!("مستوى التصميم: {}", look_words(&o.look)));
        for (k, v) in [("يعجبه", &o.like), ("لا يريد", &o.avoid), ("الشعار والمراجع", &o.logo)]
        {
            if !v.is_empty() {
                l.push(format!("{k}: {v}"));
            }
        }
        if let Some(s) = &d.style {
            let parts = [
                ("الطابع", s.mood.clone()),
                ("الألوان", s.colors.join("، ")),
                ("الخط", s.font.clone()),
                ("المسافات", s.space.clone()),
                ("الزوايا", s.corners.clone()),
                ("الأيقونات", s.icons.clone()),
                ("الحركة", s.motion.clone()),
            ];
            let parts = parts.into_iter().filter(|x| !x.1.is_empty()).map(|(k, v)| format!("{k}: {v}"));
            l.push(format!("الأنماط المشتركة، وكل ملف يستخدمها بأسمائها: {}", join(parts, ". ")));
        }
    }
    let off = [
        ("details", "لا تضف تفاصيل منطقية لم يطلبها، واذكرها في offers."),
        ("identity", "لا تعمل اسماً ولا شعاراً ولا هوية."),
        ("assets", "لا تعمل صوراً ولا أصولاً جديدة."),
        ("cover", "لا يلزم تغطية كل الشاشات والمسارات، يكفي الأساسي."),
        ("ship", "لا تجهّز ملفات تسليم مثل README."),
    ];
    l.extend(off.into_iter().filter(|x| !o.on(x.0)).map(|x| x.1.to_string()));
    l.push("الاقتراحات في offers لا تُنفّذ. لا نص مؤقت ولا رابط فارغ ولا بيانات مزيفة تبدو حقيقية: بيانات التجربة مفصولة ومكتوب أنها تجربة. لا حسابات ولا دفع ولا لوحة إدارة إن لم يحتجها الطلب.".into());
    for x in d.open.iter() {
        l.push(if x.waits() {
            format!("قرار ينتظر صاحب المشروع، فلا تحسمه عنه ولا تبنِ عليه: {}", x.text)
        } else {
            format!("قرّر صاحب المشروع: {} {}", x.text, x.pick)
        });
    }
    if !d.list.is_empty() && !t.goals.is_empty() {
        let line = |x: &Line| {
            let at = if x.at.is_empty() { String::new() } else { format!(" [{}]", x.at) };
            let mut s = format!("{}. {}{at}: {}", x.id, x.path, steps(&x.walk));
            if x.state == "bad" {
                s += &format!("  ← فشل: {}", x.why);
            }
            s
        };
        l.push(format!(
            "هذه بنود التسليم. التطبيق يجرّب كل واحد بنفسه بهذه الخطوات حرفياً، فاستخدم الأسماء والعناوين المكتوبة فيها كما هي:\n{}",
            d.list.iter().filter(|x| !x.walk.is_empty()).map(line).collect::<Vec<_>>().join("\n")
        ));
    }
    format!("سلّمكم صاحب المشروع هذا العمل كاملاً.\n{}", dashes(l))
}
/// The moves as one line that a person can follow too.
pub fn steps(l: &[Move]) -> String {
    let one = |m: &Move| {
        let (on, with) = (&m.on, &m.with);
        let v = if with.is_empty() { on } else { with };
        match m.act.as_str() {
            "fill" => format!("اكتب «{with}» في «{on}»"),
            "press" => format!("اضغط «{on}»"),
            "pick" => format!("اختر «{with}» من «{on}»"),
            "key" => format!("مفتاح {v}"),
            "see" => format!("يظهر «{v}»"),
            "not" => format!("لا يظهر «{v}»"),
            "reopen" => "أعد فتح الصفحة".into(),
            "open" => format!("افتح {v}"),
            "wait" => "انتظر قليلاً".into(),
            "run" => format!("شغّل {on} {with}").trim().to_string(),
            "serve" => format!("شغّل الخدمة {on} {with}").trim().to_string(),
            "ask" => format!("اطلب {on} {with}").trim().to_string(),
            "code" if v.len() == 3 => format!("رمز الرد {v}"),
            "code" => format!("رمز الخروج {v}"),
            "says" => format!("يكتب «{v}»"),
            "quiet" => format!("لا يكتب «{v}»"),
            "write" => format!("ملف تجربة {on}"),
            "twice" => "شغّله مرة ثانية، والنتيجة نفسها".into(),
            "same" if on.is_empty() => format!("الرد مثل {with}"),
            "same" => format!("{on} مثل {with}"),
            "file" => format!("الملف {on} موجود"),
            "has" => format!("في {on} «{with}»"),
            "order" => format!("عناوين {on} مرتبة"),
            "pdf" => format!("يُصدَّر {on} إلى PDF"),
            x => x.to_string(),
        }
    };
    join(l.iter().map(one), " ← ")
}
/// What the one who writes the requirements is asked for besides them. `again`: what the last answer lacked.
pub fn form(t: &Task) -> String {
    let Some(d) = &t.drive else { return String::new() };
    let ask = match d.orders.say.as_str() {
        "gone" => "هو غائب: كل ما يمكن الرجوع عنه افترضه واذكر سببه في decisions.",
        "each" => "سيوافق على كل مرحلة قبل أن تبدأ.",
        _ => "افترض ما يمكن الرجوع عنه بسهولة، ولا تضع في open إلا ما يغيّر الناتج فعلاً.",
    };
    let again = if d.asked && !d.lacks.is_empty() {
        format!("\nقائمتك السابقة ينقصها، فأضف لكل واحد بنداً بخطواته: {}", join(d.lacks.iter().cloned(), "؛ "))
    } else {
        String::new()
    };
    let kind = if d.orders.kind.is_empty() {
        String::new()
    } else {
        format!(" اختار هو النوع {}.", d.orders.kind)
    };
    format!(
        r#"
سلّمك المشروع كاملاً، فأضف إلى JSON الحقل handover. {ask}{kind}
- انظر أولاً إلى الموجود في المشروع: تقنيته وهويته تُحترم. لا تفرض لغة برمجة ولا إطاراً لم يطلبه.
- لكل متطلب مصدره team اكتب why: لماذا لا يكتمل الطلب بدونه. وما لا يلزم ضعه في offers ولا تنفّذه.
- open للقرارات التي لا يحق لكم أخذها: النشر، الدفع، الإرسال، إنشاء حساب، حذف بيانات، بيانات حقيقية، أثر قانوني، أو تغيير خارج الطلب. اكتب نوعها في must، والمتطلبات التي تتوقف عليها في covers. غيابه ليس موافقة.
- list هي ما يستلمه: بند لكل دور ومسار ونتيجة، بحد أقصى {MOST_LINES}، ومع كل بند walk: خطوات يجرّبها التطبيق بنفسه. اكتبها دقيقة بأسماء ستظهر حرفياً، ولا تكتب خطوة لا تتأكد منها.
  صفحة: at ملف الصفحة، والخطوات ["fill","عنوان الحقل","القيمة"] ["pick","عنوان القائمة","الخيار"] ["press","نص الزر"] ["key","","Enter"] ["see","","نص يظهر"] ["not","","نص لا يظهر"] ["reopen"]. كل بند يبدأ كمستخدم جديد بلا بيانات، وreopen يعيد الفتح ببياناته.
  برنامج أو بيانات: at ملف .py أو .js أو .go أو .java، أو Cargo.toml أو ملف .csproj، والخطوات ["write","in.csv","المحتوى"] ["run","tool.py","in.csv out.json"] ["code","","0"] (ولأي فشل ["code","","!0"]) ["says","","نص"] ["file","out.json"] ["has","out.json","نص"] ["same","out.json","المحتوى المتوقع كاملاً"] ["twice"]. لا تعمل واجهة رسومية لما لا يحتاجها.
  خدمة API: ["serve","server.js",""] يشغّلها على المنفذ الذي في متغير البيئة PORT وعنوان 127.0.0.1، ثم ["ask","GET /items",""] ["ask","POST /items","{{\"name\":\"سارة\"}}"] ["code","","201"] ["says","","نص في الرد"] ["same","","JSON الرد كاملاً"]. الترويسات أسطر قبل المحتوى يليها سطر فارغ.
  مستند أو ملف: ["file","report.html"] ["has","report.html","عنوان مطلوب"] ["order","report.html"] ["pdf","report.html"]. وملف Word أو PowerPoint أو Excel يصنعه برنامج: ["run","make.py",""] ["file","report.docx"] ["has","report.docx","نص"] ["order","report.docx"].
  عمل يجمع أنواعاً: اكتب كل أنواعه في kinds، وبنداً واحداً على الأقل يمر من جزء إلى الجزء الذي يعتمد عليه، مثل برنامج يكتب ملفاً ثم صفحة تعرضه.
  ما لا يُجرَّب بخطوات اترك walk فيه فارغة واذكر السبب في fails.
- out ما تركته عمداً وسببه. screens كل شاشة ومن أين يوصل إليها وحالاتها (فارغ، تحميل، خطأ، نجاح…)، للأعمال المرئية فقط. style الأنماط المشتركة، للأعمال المرئية فقط.{again}
"handover":{{"aim":{{"goal":"","audience":"","problem":"","results":[""],"platforms":"","language":"","limits":[""],"data":"","links":[""]}},"kinds":["{kinds}"],"offers":["اقتراح لا ينفّذ"],"open":[{{"text":"السؤال بجملة","options":["خيار","بديل"],"why":"لماذا لا نقرره","must":"{must}","covers":[1]}}],"list":[{{"role":"من","path":"ماذا يفعل","screen":"الشاشة","at":"index.html","input":"المدخل","result":"النتيجة","fails":"حالات الفشل","covers":[1],"walk":[["press","ابدأ"],["see","","تم"]]}}],"out":[{{"path":"","why":""}}],"screens":[{{"name":"","file":"","from":[""],"states":[""]}}],"style":{{"mood":"","colors":["الاسم #hex"],"font":"","space":"","corners":"","icons":"","motion":"","why":""}}}}"#,
        kinds = KINDS.join("|"),
        must = MUST.join("|"),
    )
}
/// For the auditor: what the walks showed, and how he may correct a name in one.
pub fn seen_words(t: &Task) -> String {
    let Some(d) = t.drive.as_ref().filter(|d| d.walked.is_some()) else { return String::new() };
    let line = |l: &Line| {
        let state = match l.state.as_str() {
            "ok" => "نجح",
            "bad" => "فشل",
            _ => "ما انجرّب",
        };
        let why = if l.why.is_empty() { String::new() } else { format!(": {}", l.why) };
        format!("{}. {} ({state}{why})", l.id, l.path)
    };
    let l = dashes(d.list.iter().map(line));
    let mend = if d.list.iter().any(|l| l.state == "bad") && !d.mended {
        "\nإن كان الفشل لأن اسم زر أو حقل في الخطوات يختلف عما كُتب في الملف، والعمل نفسه صحيح، فأضف إلى JSON الحقل \"walks\":[{\"id\":1,\"walk\":[…]}] بالخطوات نفسها والأسماء الصحيحة. لا تحذف خطوة تتأكد من نتيجة. وإن كان العيب في العمل فاطلب إصلاحه في missing."
    } else {
        ""
    };
    format!("\nجرّب التطبيق بنود التسليم بنفسه على نسخة، وهذا ما رآه:\n{l}{mend}\n")
}
/// Signs that something was left for later, in a text file that goes to him.
pub fn loose(file: &str, text: &str) -> Vec<String> {
    let mut out = vec![];
    let page = re!(r"\.(html?|vue|svelte|jsx|tsx)$", "i").is(file);
    if re!(r"lorem ipsum|نص تجريبي هنا|اكتب النص هنا", "i").is(text) {
        out.push(format!("{file}: نص مؤقت"));
    }
    if re!(r"(via\.placeholder\.com|placehold\.co|picsum\.photos|dummyimage\.com)", "i").is(text) {
        out.push(format!("{file}: صورة مؤقتة من موقع خارجي"));
    }
    if page && re!(r#"<a\b[^>]*href\s*=\s*["']#?["'][^>]*>"#, "i").is(text) {
        out.push(format!("{file}: رابط لا يفتح شيئاً"));
    }
    if re!(r"\b(TODO|FIXME)\b").is(text) && len(text) < 2_000_000 {
        out.push(format!("{file}: ملاحظة TODO"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Req, TaskState};
    use serde_json::json;

    fn drive(kinds: &[&str], list: Value) -> Drive {
        let mut d = Drive { orders: Orders::fresh(), ..Default::default() };
        assert!(take(&mut d, &json!({ "handover": { "kinds": kinds, "list": list } })));
        d
    }
    #[test]
    fn each_kind_asks_for_its_own_proof() {
        let app = drive(&["app"], json!([{ "path": "يحجز", "walk": [["press", "احجز"], ["see", "", "تم"]] }]));
        assert_eq!(app.lacks.len(), 2); // opened again, and a wrong input
        let cli = drive(&["cli"], json!([{ "path": "سليم", "walk": [["run", "a.py", "x"], ["code", "", "0"]] }]));
        assert_eq!(cli.lacks.len(), 3);
        assert!(cli.lacks.iter().all(|x| !x.contains("صفحة")));
        let paper = drive(
            &["paper"],
            json!([{ "path": "ينقرأ", "walk": [["order", "r.html"], ["has", "r.html", "ملخص"], ["pdf", "r.html"]] }]),
        );
        assert!(paper.lacks.is_empty(), "{:?}", paper.lacks);
        assert!(!visual(&["cli".into()]) && visual(&["paper".into()]));
        // both kinds of a joined work are asked for
        assert_eq!(drive(&["app", "cli"], json!([])).lacks.len(), 7);
    }
    #[test]
    fn his_sentence_says_what_it_is() {
        assert_eq!(guess("تطبيق مواعيد لصالون"), ["app"]);
        assert_eq!(guess("أداة سطر أوامر تحوّل ملفات CSV إلى JSON"), ["cli"]);
        assert_eq!(guess("تقرير عن استهلاك المياه"), ["paper"]);
        assert!(guess("شيء حلو").is_empty());
    }
    #[test]
    fn a_walk_is_not_made_easier() {
        let mut d = drive(&["app"], json!([{ "path": "يحجز", "walk": [["press", "احجز"], ["see", "", "تم"]] }]));
        d.list[0].state = "bad".into();
        assert_eq!(mend(&mut d, &json!([{ "id": 1, "walk": [["press", "احجز الموعد"]] }])), 0);
        assert_eq!(mend(&mut d, &json!([{ "id": 1, "walk": [["press", "احجز الموعد"], ["see", "", "تم"]] }])), 1);
        assert_eq!(d.list[0].state, "");
    }
    #[test]
    fn a_decision_of_his_holds_only_what_rests_on_it() {
        let mut d = drive(&["app"], json!([]));
        take(&mut d, &json!({ "handover": { "open": [{ "text": "الدوام؟", "covers": [4], "must": "real" }] } }));
        let goal = |covers: &[u32]| Goal { covers: covers.to_vec(), ..Default::default() };
        assert!(waits_on(&d, &goal(&[4])).is_some());
        assert!(waits_on(&d, &goal(&[1, 4])).is_none() && waits_on(&d, &goal(&[])).is_none());
        d.open[0].pick = "9 إلى 9".into();
        assert!(waits_on(&d, &goal(&[4])).is_none());
        // asked again, his answer is still there
        take(&mut d, &json!({ "handover": { "open": [{ "text": "الدوام؟", "covers": [4] }] } }));
        assert_eq!(d.open[0].pick, "9 إلى 9");
    }
    #[test]
    fn some_requests_are_kept_for_the_end() {
        let mut d = Drive { orders: Orders { asks: 20, ..Orders::fresh() }, ..Default::default() };
        let t = |turns| Task { turns, ..Default::default() };
        assert!(may_build(&t(15), &d) && !may_build(&t(16), &d));
        assert!(!used_up(&t(19), &d) && used_up(&t(20), &d));
        d.orders.asks = 0;
        assert!(may_build(&t(500), &d) && !used_up(&t(500), &d));
    }
    #[test]
    fn it_is_called_ready_only_when_every_line_is_proven() {
        let mut d = drive(
            &["app"],
            json!([{ "path": "أ", "walk": [["see", "", "x"]] }, { "path": "ب", "walk": [["see", "", "y"]] }]),
        );
        d.list[0].state = "ok".into();
        let goal = Goal { status: GoalState::Done, ..Default::default() };
        let mut t = Task {
            drive: Some(d),
            goals: vec![goal],
            reqs: Some(vec![Req::default()]),
            status: TaskState::Attention,
            ..Default::default()
        };
        let look = |t: &mut Task| {
            let mut g = Gate { pass: true, ..Default::default() };
            at_the_door(t, &mut g);
            t.gate = Some(g);
            verdict(t).map(|v| v.word)
        };
        assert_eq!(look(&mut t), Some("try")); // one line was not tried
        let set = |t: &mut Task, s: &str| t.drive.as_mut().unwrap().list[1].state = s.into();
        set(&mut t, "bad");
        assert_eq!(look(&mut t), Some("short"));
        set(&mut t, "ok");
        assert_eq!(look(&mut t), Some("ship"));
        t.drive.as_mut().unwrap().orders.off = vec!["visual".into()];
        assert_eq!(look(&mut t), Some("try")); // what he turned off is not told as verified
        assert!(t.gate.as_ref().is_some_and(|g| g.pass));
        t.drive.as_mut().unwrap().assets.push(Asset { file: "hero.png".into(), missing: true, ..Default::default() });
        assert_eq!(look(&mut t), Some("try"));
        assert!(t.gate.as_ref().is_some_and(|g| !g.pass));
    }
}
