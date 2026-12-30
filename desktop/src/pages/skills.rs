//! Skills: what they know, what waits for his yes, and the ways to bring a new one. Nothing is kept or changed here without him.
use super::*;
use batriq_core::skills::{Body, Skill, areas};
use batriq_core::words::IDS;

/// Everything about skills at one moment, as the pages read it.
fn known(c: &Ctx) -> Value {
    c.e.see(|r| {
        let k = &r.skills;
        let mut v = serde_json::to_value(k).unwrap_or_default();
        let now: Vec<Value> = k.skills.iter().map(|s| serde_json::to_value(s.now()).unwrap_or_default()).collect();
        for (i, n) in now.into_iter().enumerate() {
            v["skills"][i]["now"] = n;
        }
        for (i, p) in k.proposals.iter().enumerate() {
            v["proposals"][i]["versus"] = serde_json::to_value(k.versus(p)).unwrap_or_default();
        }
        v
    })
}
/// Is something going on that this page shows as it moves?
fn area_name(l: Lang, id: &str) -> String {
    let en = match id {
        "research" => "Research",
        "design" => "Design",
        "code" => "Programming",
        "marketing" => "Marketing",
        "legal" => "Legal review",
        "management" => "Project management",
        _ => "",
    };
    let ar = areas().get(id).map_or(id, String::as_str);
    if l == Lang::En && !en.is_empty() { en.into() } else { ar.into() }
}
fn used(l: Lang, n: usize) -> String {
    if n == 0 {
        return l.t("Not used yet", "لم تُستخدم بعد").into();
    }
    let w = projects_n(l, n);
    say!(l, "Helped {w}", "استفاد منها {w}")
}
fn times(s: &Value) -> usize {
    s.l("uses").iter().map(|u| u.s("title")).collect::<HashSet<_>>().len()
}
fn source(l: Lang, s: &Value) -> String {
    let (k, t) = (s.at("source").s("kind"), s.at("source").s("title"));
    let head = match k {
        "gather" => l.t("Gathered from their search about", "جمعوها من بحثهم عن"),
        "learned" => l.t("Learned from", "تعلموها من"),
        "import" => l.t("You brought it from", "جبتها من"),
        "build" => l.t("Made in a talk:", "بنوها بالنقاش:"),
        "study" => l.t("From their search before", "من بحثهم قبل"),
        "user" => return l.t("You wrote it", "أنت كتبتها").into(),
        _ => return l.t("Came with Batriq", "أساسية مع بطريق").into(),
    };
    format!("{head} {}", l.t("“{}”", "«{}»").replace("{}", t))
}
fn from_word(l: Lang, k: &str) -> String {
    match k {
        "gather" => l.t("from the skills chat, you approved it", "من شات المهارات واعتمدته"),
        "base" => l.t("the first text", "النص الأساسي"),
        "user" => l.t("your change", "تعديلك"),
        "learned" => l.t("they learned it, you approved it", "تعلموه واعتمدته"),
        "back" => l.t("gone back", "رجوع"),
        "import" => l.t("from outside, you approved it", "من مصدر خارجي، واعتمدته"),
        "build" => l.t("from their talk, you approved it", "من نقاشهم واعتمدته"),
        "study" => l.t("from their search, you approved it", "من بحثهم واعتمدته"),
        k => k,
    }
    .into()
}
/// The parts of the library, as the first line of its pages.
const TABS: [(&str, &str, &str); 6] = [
    ("skills", "Skills", "المهارات"),
    ("skills/chat", "Skills chat", "شات المهارات"),
    ("skills/ready", "Ready-made", "جاهزة"),
    ("skills/past", "Experience", "خبرات"),
    ("skills/tools", "Tools", "الأدوات"),
    ("skills/templates", "Templates", "القوالب"),
];
pub fn tab_path(i: usize) -> &'static str {
    TABS[i.min(TABS.len() - 1)].0
}
pub(super) fn tabs(s: &mut Sheet, l: Lang, at: usize) {
    s.choice("skill-tab", "", "", TABS.map(|t| l.t(t.1, t.2).to_string()).into(), at as i32).look = "";
    s.gap(6.0);
}
/// What a skill says. `old`: what is new and what goes is marked.
fn body(s: &mut Sheet, c: &Ctx, d: &Value, old: Option<&Value>) {
    let l = c.l;
    s.row("clock", l.t("When", "متى"), c.said(d.s("when")));
    for (k, sign) in [("steps", "ok"), ("avoid", "no")] {
        let was = old.map(|o| strs(o.l(k)));
        let now = strs(d.l(k));
        for x in &now {
            let new = was.as_ref().is_some_and(|w| !w.contains(x));
            let mut t = String::new();
            if new {
                t += l.t("New: ", "جديد: ");
            }
            if k == "avoid" {
                t += l.t("Avoid: ", "يتجنبون: ");
            }
            let shown = c.said(x);
            let r = s.row(sign, format!("{t}{shown}"), "");
            if new {
                r.side(l.t("new", "جديد"), "good");
            }
        }
        for x in was.into_iter().flatten().filter(|x| !now.contains(x)) {
            let shown = c.said(x);
            s.row("no", format!("{} {shown}", l.t("Goes:", "يُحذف:")), "").side(l.t("goes", "يُحذف"), "bad");
        }
    }
    let f = d.l("facts");
    if !f.is_empty() {
        let n = f.len();
        s.head(say!(l, "Facts with their sources ({n})", "معلومات بمصادرها ({n})"));
        plan::facts(s, c, f);
    }
}
/// The skill as a file: read back here without asking anyone.
pub fn as_file(b: &Body) -> String {
    let list = |l: &[String]| l.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n");
    let mut out = format!(
        "# مهارة: {}\nالمجال: {}\nمتى: {}\n\n## الخطوات\n{}\n",
        b.name,
        areas().get(&b.area).map_or("", String::as_str),
        b.when,
        list(&b.steps)
    );
    if !b.avoid.is_empty() {
        out += &format!("\n## ما يتجنبونه\n{}\n", list(&b.avoid));
    }
    if !b.facts.is_empty() {
        let l: Vec<String> = b
            .facts
            .iter()
            .map(|f| format!("- {} <{}> {}", f.text, f.url, f.at.chars().take(10).collect::<String>()))
            .collect();
        out += &format!("\n## معلومات بمصادرها\n{}\n", l.join("\n"));
    }
    out
}
/// Everything one chat gathered, as one file: the facts with their sources, and the skills.
pub fn whole_file(r: &batriq_engine::Rooms, id: &str) -> Option<(String, String)> {
    let c = r.skills.chats.iter().find(|c| c.id == id)?;
    let mut parts = vec![];
    for p in &c.parts {
        let mut t = format!("## {}\n", p.title);
        if p.status == "done" {
            let l: Vec<String> = p.facts.iter().map(|f| format!("- {}\n  {}: {}", f.text, f.title, f.url)).collect();
            t += &if l.is_empty() { "بدون مصادر مفتوحة".into() } else { l.join("\n") };
        } else {
            t += "ما تغطى";
        }
        if !p.gaps.is_empty() {
            t += &format!("\n\nما لقوا له مصدراً: {}", p.gaps.join("، "));
        }
        parts.push(t);
    }
    let kept = r.skills.skills.iter().filter(|s| kept_of(s, &c.title)).filter_map(|s| s.now().map(|v| v.body()));
    let mine = r.skills.proposals.iter().filter(|p| p.chat.as_deref() == Some(id)).map(|p| p.draft.clone());
    let all: Vec<String> = mine.chain(kept).map(|b| as_file(&b)).collect();
    Some((c.title.clone(), format!("# {}\n\n{}\n\n{}", c.title, parts.join("\n\n"), all.join("\n"))))
}
fn kept_of(s: &Skill, title: &str) -> bool {
    s.gone.is_none() && s.source.kind == "gather" && s.source.title.as_deref() == Some(title)
}

// ---- how one looks in the library ----
/// The signs a skill can have, each with its name.
const ICONS: [(&str, &str, &str); 8] = [
    ("book", "Book", "كتاب"),
    ("pen", "Pen", "قلم"),
    ("image", "Picture", "صورة"),
    ("file", "File", "ملف"),
    ("sum", "Numbers", "أرقام"),
    ("find", "Search", "بحث"),
    ("heart", "Bookmark", "علامة"),
    ("people", "People", "ناس"),
];
fn by_area(area: &str) -> (&'static str, &'static str) {
    match area {
        "research" => ("find", "teal"),
        "design" => ("image", "rose"),
        "code" => ("file", ""),
        "marketing" => ("heart", "violet"),
        "legal" => ("book", "graphite"),
        "management" => ("people", "teal"),
        _ => ("book", "graphite"),
    }
}
/// His own sign and colour for it, or those of its field. Kept with the look of the app, not in the skill.
pub fn face(p: &crate::prefs::Prefs, id: &str, area: &str) -> (&'static str, &'static str) {
    let (icon, hue) = by_area(area);
    let all = p.get("skill-marks");
    let own = all.at(id);
    (
        ICONS.iter().map(|x| x.0).find(|x| *x == own.s("icon")).unwrap_or(icon),
        if own.is_null() { hue } else { home::HUES.into_iter().find(|x| *x == own.s("hue")).unwrap_or(hue) },
    )
}
pub fn set_face(p: &crate::prefs::Prefs, id: &str, icon: &str, hue: &str) {
    let mut all = p.get("skill-marks");
    if !all.is_object() {
        all = serde_json::json!({});
    }
    all[id] = serde_json::json!({ "icon": icon, "hue": hue });
    p.set("skill-marks", all);
}
/// The sign and the colour chosen in a form, when he chose any.
pub fn chosen_face(k: &Kept, key: &str) -> Option<(String, String)> {
    let (i, h) = (k.draft(&format!("{key}-icon")), k.draft(&format!("{key}-hue")));
    let at = |x: &Option<String>| x.as_ref().and_then(|x| x.parse::<usize>().ok());
    (i.is_some() || h.is_some()).then(|| {
        (
            ICONS.get(at(&i).unwrap_or(0)).unwrap_or(&ICONS[0]).0.into(),
            (*home::HUES.get(at(&h).unwrap_or(0)).unwrap_or(&"")).into(),
        )
    })
}
/// What the form shows for its sign or its colour before he chose.
pub fn face_now(c: &Ctx, k: &Kept, key: &str, what: &str) -> usize {
    let id = c.ui.path.get(2).map_or("", String::as_str);
    let old =
        c.e.see(|r| r.skills.skills.iter().find(|s| s.id == id).and_then(|s| s.now().map(|v| v.area.to_string())))
            .unwrap_or("design".into());
    let area = k.draft(&format!("{key}-area")).unwrap_or(old);
    let (icon, hue) = face(c.prefs, id, &area);
    if what == "icon" {
        ICONS.iter().position(|x| x.0 == icon).unwrap_or(0)
    } else {
        home::HUES.iter().position(|x| *x == hue).unwrap_or(0)
    }
}
/// Something to begin from: name, field, when, steps, what to avoid.
type Start = (&'static str, &'static str, &'static str, &'static str, &'static str);
pub const STARTS: [[Start; 2]; 3] = [
    [
        (
            "Page review",
            "design",
            "When a page is finished, before it is handed over",
            "Open the page on a phone and on a computer\nRead every heading aloud\nPress every button once",
            "Saying it works without opening it",
        ),
        (
            "مراجعة صفحة",
            "design",
            "لما تخلص الصفحة وقبل تسليمها",
            "افتح الصفحة على الجوال وعلى الكمبيوتر\nاقرأ كل عنوان بصوت\nاضغط كل زر مرة",
            "القول إنها تعمل بدون فتحها",
        ),
    ],
    [
        (
            "Checked numbers",
            "research",
            "When the answer has numbers or prices",
            "Write where each number came from\nWork the total out again in another way\nSay which numbers are estimates",
            "A number with no source",
        ),
        (
            "أرقام مؤكدة",
            "research",
            "لما يكون في الجواب أرقام أو أسعار",
            "اكتب مصدر كل رقم\nاحسب المجموع مرة ثانية بطريقة مختلفة\nوضّح أي رقم تقديري",
            "رقم بدون مصدر",
        ),
    ],
    [
        (
            "Short and clear writing",
            "marketing",
            "When they write words that people will read",
            "Begin with what the reader gets\nOne idea in each sentence\nEnd with one clear step",
            "Long introductions\nWords the reader does not know",
        ),
        (
            "كتابة قصيرة وواضحة",
            "marketing",
            "لما يكتبون كلاماً يقرؤه الناس",
            "ابدأ بالفائدة للقارئ\nفكرة وحدة في كل جملة\nاختم بخطوة وحدة واضحة",
            "المقدمات الطويلة\nكلمات ما يعرفها القارئ",
        ),
    ],
];
/// What is still missing before it can be kept, by its field.
pub fn lacks(d: &Value) -> Vec<&'static str> {
    let mut out = vec![];
    if d.s("name").trim().is_empty() {
        out.push("name");
    }
    if d.s("when").trim().is_empty() {
        out.push("when");
    }
    if d.l("steps").is_empty() {
        out.push("steps");
    }
    out
}

// ---- writing one ----
/// The boxes of a skill he writes, kept under `key`.
fn form(s: &mut Sheet, c: &Ctx, key: &str, d: &Value, label: &str, send: &str, cancel: &str) {
    let l = c.l;
    let lines = |k: &str| strs(d.l(k)).join("\n");
    let now = read_form(&s.kept, key, d);
    let wrote = form_keys(key).iter().any(|k| s.kept.draft(k).is_some());
    let missing = lacks(&now);
    let need = |s: &mut Sheet, f: &str, w: &str| {
        // said only after he began, so an empty form does not look like a mistake
        if wrote && missing.contains(&f) {
            s.dim(w);
        }
    };
    if key == "new" {
        s.dim(l.t("Begin from an example, and change what you like:", "ابدأ من مثال وعدّل فيه ما تريد:"));
        let a: Vec<Act> = STARTS
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let name = x[usize::from(l == Lang::Ar)].0;
                let go = cmd(&["skill-start", &i.to_string()]);
                act(
                    name,
                    if wrote {
                        sure(
                            l.t("Put the example over what you wrote?", "استبدال ما كتبته بالمثال؟"),
                            l.t("What is in the boxes now goes away.", "سيُحذف النص الموجود في الخانات الآن."),
                            l.t("Use the example", "استخدم المثال"),
                            &go,
                        )
                    } else {
                        go
                    },
                )
            })
            .collect();
        s.acts(a);
    }
    s.head(l.t("What it is", "تعريفها"));
    s.field(
        &format!("{key}-name"),
        l.t("The skill's name", "اسم المهارة"),
        l.t("Example: Page review", "مثال: مراجعة صفحة"),
    )
    .value = d.s("name").into();
    need(s, "name", l.t("Write a name for it", "اكتب لها اسم"));
    let ids: Vec<&String> = areas().keys().collect();
    let area = now.s("area").to_string();
    s.choice(
        &cmd(&["area", key]),
        l.t("Its field", "المجال"),
        "",
        ids.iter().map(|a| area_name(l, a)).collect(),
        ids.iter().position(|a| **a == area).unwrap_or(0) as i32,
    )
    .look = "form-list";
    s.head(l.t("How they work by it", "طريقة استخدامها"));
    s.field(
        &format!("{key}-when"),
        l.t("When do they use it", "متى يستخدمونها"),
        l.t("Example: when a page is finished, before the hand-over", "مثال: لما تخلص الصفحة وقبل تسليمها"),
    )
    .value = d.s("when").into();
    need(
        s,
        "when",
        l.t(
            "Say when they use it, or they will not know to choose it",
            "اكتب متى يستخدمونها، وإلا ما يعرفون متى يختارونها",
        ),
    );
    s.area(
        &format!("{key}-steps"),
        l.t("The steps, one on each line", "الخطوات، كل خطوة في سطر"),
        l.t(
            "Example:\nOpen the page on a phone\nPress every button once",
            "مثال:\nافتح الصفحة على الجوال\nاضغط كل زر مرة",
        ),
        7,
    )
    .value = lines("steps");
    need(s, "steps", l.t("Write one step at least", "اكتب خطوة وحدة على الأقل"));
    s.area(
        &format!("{key}-avoid"),
        l.t("What they avoid, one on each line, if you like", "ما يتجنبونه، كل شيء في سطر (اختياري)"),
        l.t("Example: saying it works without opening it", "مثال: القول إنها تعمل بدون فتحها"),
        3,
    )
    .value = lines("avoid");
    if key == "new" || !cancel.starts_with("skills/offer") {
        look(s, c, key, &area);
    }
    let bar = act(label, if missing.is_empty() { send.to_string() } else { cmd(&["skill-lacks", key]) }).go();
    let off = cmd(&["form-off", key, cancel]);
    s.acts([
        bar,
        act(
            l.t("Cancel", "إلغاء"),
            if wrote {
                sure_risk(
                    l.t("Leave without keeping it?", "تطلع بدون حفظ؟"),
                    l.t(
                        "What you wrote here goes away. To keep it for later, just open another page: it stays as it is.",
                        "سيُحذف ما كتبته هنا. للاحتفاظ به، افتح أي صفحة أخرى وستبقى المسودة كما هي.",
                    ),
                    l.t("Leave", "اطلع"),
                    &off,
                )
            } else {
                off
            },
        ),
    ]);
}
/// Its sign and colour, and its card as the library will show it.
fn look(s: &mut Sheet, c: &Ctx, key: &str, area: &str) {
    let l = c.l;
    let now = read_form(&s.kept, key, &Value::Null);
    let id = c.ui.path.get(2).map_or("", String::as_str);
    let (mut icon, mut hue) = face(c.prefs, id, area);
    if let Some((i, h)) = chosen_face(&s.kept, key) {
        icon = ICONS.iter().map(|x| x.0).find(|x| *x == i).unwrap_or(icon);
        hue = home::HUES.into_iter().find(|x| *x == h).unwrap_or(hue);
    }
    s.head(l.t("How it looks in the library", "شكلها في المكتبة"));
    s.choice(
        &cmd(&["mark-of", key, "icon"]),
        l.t("Its sign", "الأيقونة"),
        "",
        ICONS.iter().map(|x| l.t(x.1, x.2).to_string()).collect(),
        ICONS.iter().position(|x| x.0 == icon).unwrap_or(0) as i32,
    )
    .look = "list";
    s.choice(
        &cmd(&["mark-of", key, "hue"]),
        l.t("Its colour", "اللون"),
        "",
        home::hue_names(l),
        home::HUES.iter().position(|x| *x == hue).unwrap_or(0) as i32,
    )
    .look = "list";
    let was = |k: &str, other: &str| Some(now.s(k).to_string()).filter(|x| !x.is_empty()).unwrap_or(other.into());
    let old = if id.is_empty() {
        Value::Null
    } else {
        c.e.see(|r| r.skills.skills.iter().find(|s| s.id == id).and_then(|s| serde_json::to_value(s.now()).ok()))
            .unwrap_or_default()
    };
    let name = was("name", if old.b("name") { old.s("name") } else { l.t("The skill's name", "اسم المهارة") });
    let when = was("when", if old.b("when") { old.s("when") } else { l.t("When they use it", "متى يستخدمونها") });
    s.card("", |s| {
        s.fold_with("skill-look", name, when, false, |s| {
            s.dim(l.t("Its steps open here.", "تظهر خطواتها هنا."));
        });
        if let Some(r) = s.rows.iter_mut().rev().find(|r| r.kind == "fold") {
            (r.icon, r.look) = (icon, hue);
        }
    });
}
/// What he wrote in a form, with what was there where he wrote nothing.
pub fn read_form(k: &Kept, key: &str, d: &Value) -> Value {
    let text = |f: &str, was: String| k.draft(&format!("{key}-{f}")).unwrap_or(was);
    let lines = |f: &str| -> Vec<String> {
        let was = strs(d.l(f)).join("\n");
        text(f, was).lines().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
    };
    let area = text("area", d.s("area").into());
    serde_json::json!({
        "name": text("name", d.s("name").into()), "area": if area.is_empty() { "design" } else { &area }, "when": text("when", d.s("when").into()),
        "steps": lines("steps"), "avoid": lines("avoid"), "facts": d.at("facts"),
    })
}
pub fn form_keys(key: &str) -> [String; 7] {
    ["name", "area", "when", "steps", "avoid", "icon", "hue"].map(|f| format!("{key}-{f}"))
}
pub fn short(id: &str) -> String {
    id.chars().take(6).collect()
}

// ---- the library ----
fn skill_card(s: &mut Sheet, c: &Ctx, k: &Value) {
    let (l, id, now) = (c.l, k.s("id"), k.at("now"));
    let on = k.b("on");
    let when_said = c.said(now.s("when"));
    let note = if on { when_said } else { format!("{} {}", l.t("Off.", "معطّلة."), when_said) };
    let from = s.rows.len();
    s.fold_with(&format!("sk-{id}"), c.said(now.s("name")), note, false, |s| {
        let (a, from, v, u) = (area_name(l, now.s("area")), source(l, k), now.n("v"), used(l, times(k)));
        s.dim(&say!(l, "{a}. {from}. Version {v}. {u}", "{a}. {from}. الإصدار {v}. {u}"));
        body(s, c, now, None);
        if !k.l("uses").is_empty() {
            s.fold(
                &format!("su-{id}"),
                l.t("The projects it helped", "المشاريع التي استفادت منها"),
                false,
                |s| {
                    for u in k.l("uses").iter().rev().take(12) {
                        let (at, v, first, of) =
                            (c.when(u.at("at")), u.n("v"), u.n("first"), u.at("goals")[1].as_f64().unwrap_or(0.0));
                        let done = if u.b("done") {
                            l.t("Finished", "اكتمل")
                        } else {
                            l.t("Not finished", "لم يكتمل")
                        };
                        let n = u.n("slips");
                        let bad = if n > 0.0 {
                            say!(l, "Errors written down: {n}", "أخطاء سُجلت: {n}")
                        } else {
                            c.t("No errors written down", "بلا أخطاء مسجلة")
                        };
                        let mut t = say!(
                            l,
                            "{at}. Version {v}. {done}. {first} of {of} accepted at the first review. {bad}",
                            "{at}. الإصدار {v}. {done}. قُبل {first} من {of} من أول مراجعة. {bad}"
                        );
                        if u.b("why") {
                            t += &format!(". {} {}", l.t("Why it was chosen:", "سبب اختيارها:"), u.s("why"));
                        }
                        let r = s.row(if u.b("done") { "ok" } else { "ring" }, u.s("title"), t);
                        if u.b("room") {
                            r.act(go(l.t("Open", "افتحه"), &cmd(&["room", u.s("room")])));
                        }
                    }
                },
            );
        }
        let seen: Vec<(&Value, &str)> =
            k.l("uses").iter().flat_map(|u| u.l("seen").iter().map(move |x| (x, u.s("title")))).collect();
        if !seen.is_empty() {
            s.fold(&format!("sv-{id}"), l.t("What the reviewer saw", "وش شاف المراجع"), false, |s| {
                for (x, t) in seen.iter().rev().take(6) {
                    let g = x.s("goal");
                    let head = if x.b("ok") {
                        say!(l, "Kept to it in “{g}”", "التزموا بها في «{g}»")
                    } else {
                        say!(l, "Did not keep to it in “{g}”", "خالفوها في «{g}»")
                    };
                    let by = c.name(x.s("from"));
                    s.row(
                        if x.b("ok") { "ok" } else { "bad" },
                        head,
                        format!(
                            "{t}: {}{}",
                            x.s("note"),
                            if x.b("from") {
                                say!(l, " (reviewed by {by})", " (راجعه {by})")
                            } else {
                                String::new()
                            }
                        ),
                    );
                }
            });
        }
        let vs = k.l("versions");
        let n = vs.len();
        s.fold(&format!("se-{id}"), say!(l, "Versions ({n})", "الإصدارات ({n})"), false, |s| {
            for (i, v) in vs.iter().enumerate().rev() {
                let (no, last) = (v.n("v") as u32, i + 1 == n);
                let mut t = from_word(l, v.s("from"));
                if v.b("back") {
                    let b = v.n("back");
                    t += &say!(l, " to version {b}", " للإصدار {b}");
                }
                if v.s("from") != "base" {
                    t += &format!("{}{}", l.t(", ", "، "), c.when(v.at("at")));
                }
                if v.b("why") {
                    t += &format!(". {} {}", l.t("The reason:", "السبب:"), v.s("why"));
                }
                for p in strs(v.l("proof")) {
                    t += &format!("\n• {p}");
                }
                let r = s.row("back", say!(l, "Version {no}", "الإصدار {no}"), t);
                if !last {
                    r.act(act(l.t("Go back to it", "ارجع له"), cmd(&["skill-back", id, &no.to_string()])));
                    s.fold(&format!("st-{id}-{no}"), l.t("Show what it said", "اعرض نصه"), false, |s| {
                        body(s, c, v, None)
                    });
                }
            }
        });
        s.acts([
            go(l.t("Change it", "عدّلها"), &format!("skills/edit/{id}")).icon("pen"),
            act(l.t("Save it as a file", "احفظها كملف"), cmd(&["skill-file", id])).icon("save"),
            act(
                if on { l.t("Turn it off", "أوقفها") } else { l.t("Turn it on", "شغّلها") },
                cmd(&["skill-set", id, if on { "off" } else { "on" }]),
            ),
            act(
                l.t("Delete", "حذفا"),
                sure_risk(
                    l.t("Delete this skill?", "تحذف هذه المهارة؟"),
                    l.t(
                        "They stop using it, and you can bring it back from the end of the page.",
                        "ما يستخدمونها بعد الآن، وترجّعها متى شئت من آخر الصفحة.",
                    ),
                    l.t("Delete it", "حذفا"),
                    &cmd(&["skill-remove", id]),
                ),
            )
            .risk(),
        ]);
    });
    if let Some(r) = s.rows.get_mut(from) {
        (r.icon, r.look) = face(c.prefs, id, now.s("area"));
    }
}
fn job_note(s: &mut Sheet, c: &Ctx, k: &Value) {
    let (l, j) = (c.l, k.at("job"));
    if j.is_null() {
        return;
    }
    let (on, t) = (j.s("status") == "running", batriq_core::words::brief(j.s("topic"), 60));
    let follow = l.t("Follow them", "تابعهم");
    if j.s("kind") == "gather" {
        if on {
            s.card("", |s| {
                s.row("on", say!(l, "They are gathering now about: “{t}”", "يجمعون الآن عن: {t}"), "")
                    .act(go(follow, &format!("skills/chat/{}", j.s("chat"))));
            });
        }
        return;
    }
    if j.s("status") == "done" && !k.l("proposals").iter().any(|p| p.s("job") == j.s("id")) {
        return;
    }
    s.card("", |s| {
        let head = match j.s("status") {
            "running" if j.s("kind") == "build" => {
                say!(l, "They are talking now about a skill: “{t}”", "يتناقشون الآن في مهارة: {t}")
            }
            "running" => say!(l, "They are reading and ordering: “{t}”", "يقرؤون ويرتبون: {t}"),
            "done" => c.t("They finished, and it waits for your approval", "خلصوا، وبانتظار موافقتك"),
            "stopped" => c.t("They stopped before they finished", "وقفوا قبل ما يخلصون"),
            _ => c.t("The skill was not finished", "ما اكتملت المهارة"),
        };
        let r = s.row(if on { "on" } else { "dot" }, head, j.s("why"));
        r.act(go(if on { follow } else { l.t("See what happened", "شوف وش صار") }, "skills/work"));
        if !on {
            r.act(act(l.t("All right", "تمام"), "skill-clear"));
        }
    });
}
fn library(s: &mut Sheet, c: &Ctx, k: &Value) {
    let l = c.l;
    let all: Vec<&Value> = k.l("skills").iter().filter(|s| s.at("gone").is_null()).collect();
    let gone: Vec<&Value> = k.l("skills").iter().filter(|s| !s.at("gone").is_null()).collect();
    let own = |s: &Value| s.at("source").s("kind") != "base" || s.l("versions").len() > 1;
    let wait = k.l("proposals");
    s.lead(
        l.t("Skills", "المهارات"),
        l.t(
            "They choose from them what suits your request. No skill is kept or changed without your yes.",
            "يختارون منها ما يناسب طلبك. لا تُحفظ مهارة ولا تتغير إلا بموافقتك.",
        ),
    );
    tabs(s, l, 0);
    job_note(s, c, k);
    if !wait.is_empty() {
        let w = many(
            l,
            wait.len(),
            ("skill waits", "skills wait"),
            ("مهارة تنتظر", "مهارتان تنتظران", "مهارات تنتظر", "مهارة تنتظر"),
        );
        s.card("you", |s| {
            let first = &wait[0];
            let to = if wait.len() == 1 { format!("skills/offer/{}", first.s("id")) } else { "skills/offers".into() };
            s.row(
                "you",
                say!(l, "{w} for your approval", "{w} موافقتك"),
                if wait.len() == 1 { first.at("draft").s("name") } else { "" },
            )
            .act(go(l.t("Review", "راجعها"), &to).go());
        });
    }
    s.acts([
        go(l.t("Skills chat", "شات المهارات"), "skills/chat").go(),
        go(l.t("Add a skill", "أضف مهارة"), "skills/add").icon("plus"),
    ]);
    let f = if c.ui.area.is_empty() { "all" } else { &c.ui.area };
    let opts = area_filter(k);
    let names = opts
        .iter()
        .map(|a| match a.as_str() {
            "all" => {
                let n = all.len();
                say!(l, "All ({n})", "الكل ({n})")
            }
            "own" => c.t("Yours, or learned", "أضفتها أو تعلموها"),
            a => area_name(l, a),
        })
        .collect();
    s.choice(
        "skill-area",
        l.t("The library", "المكتبة"),
        "",
        names,
        opts.iter().position(|a| a == f).unwrap_or(0) as i32,
    )
    .look = "list";
    let shown: Vec<&&Value> =
        all.iter().filter(|x| f == "all" || if f == "own" { own(x) } else { x.at("now").s("area") == f }).collect();
    if shown.is_empty() {
        s.dim(if f == "own" {
            l.t(
                "You have added no skill yet, and they have learned none. They show here after your yes.",
                "ما أضفت مهارة بعد، وما تعلموا وحدة. تظهر هنا بعد موافقتك.",
            )
        } else {
            l.t("No skills here.", "لا توجد مهارات هنا.")
        });
    }
    shown.iter().for_each(|x| skill_card(s, c, x));
    if !gone.is_empty() {
        let n = gone.len();
        s.fold("skgone", say!(l, "Deleted ({n})", "المحذوفة ({n})"), false, |s| {
            for x in gone {
                s.row("dot", x.at("now").s("name"), "")
                    .act(act(l.t("Bring it back", "رجّعها"), cmd(&["skill-restore", x.s("id")])));
            }
        });
    }
    s.gap(8.0);
    s.dim(l.t(
        "Kept on this computer. The members are given only what the task needs.",
        "محفوظة على جهازك، ويُرسل للأعضاء منها ما يخص المهمة فقط.",
    ));
}
fn area_filter(k: &Value) -> Vec<String> {
    let has: HashSet<&str> =
        k.l("skills").iter().filter(|s| s.at("gone").is_null()).map(|s| s.at("now").s("area")).collect();
    std::iter::once("all")
        .chain(areas().keys().map(String::as_str).filter(|a| has.contains(a)))
        .chain(["own"])
        .map(String::from)
        .collect()
}
/// Which part of the library is the one he picked in the list.
pub fn area_at(r: &batriq_engine::Rooms, i: usize) -> String {
    let has: HashSet<String> =
        r.skills.skills.iter().filter(|s| s.gone.is_none()).filter_map(|s| s.now().map(|v| v.area.clone())).collect();
    let l: Vec<&str> = std::iter::once("all")
        .chain(areas().keys().map(String::as_str).filter(|a| has.contains(*a)))
        .chain(["own"])
        .collect();
    l.get(i).copied().unwrap_or("all").into()
}

// ---- the ways to a new one ----
fn add(s: &mut Sheet, l: Lang) {
    s.lead(
        l.t("Add a skill", "أضف مهارة"),
        l.t(
            "A skill is a way of working they follow whenever it suits your request.",
            "المهارة طريقة عمل يتبعونها كلما ناسبت طلبك.",
        ),
    );
    for (who, mood, t, d, to) in [
        (
            "gemini",
            "work",
            l.t("Skills chat", "شات المهارات"),
            l.t(
                "Write the subject, and they search the web and gather skills that cover all of it",
                "تكتب الموضوع، ويبحثون في النت ويجمعون لك مهارات تغطيه كله",
            ),
            "skills/chat",
        ),
        (
            "chatgpt",
            "talk",
            l.t("Let them make one", "خلّهم يبنونها"),
            l.t(
                "One skill, which they talk over and get ready for you without searching",
                "مهارة وحدة، يتناقشون فيها ويجهزونها لك بدون بحث",
            ),
            "skills/build",
        ),
        (
            "claude",
            "review",
            l.t("Bring one from outside", "من مصدر خارجي"),
            l.t(
                "A file, a folder or copied text, and they put it in their own order",
                "ملف أو مجلد أو نص منسوخ، ويرتبونها بطريقتهم",
            ),
            "skills/import",
        ),
        (
            "claude",
            "listen",
            l.t("Write it yourself", "اكتبها بنفسك"),
            l.t("The name and the steps, in your words", "الاسم والخطوات، بكلامك"),
            "skills/new",
        ),
    ] {
        s.card("", |s| {
            s.row("dot", t, d).who(who, mood).look("tall").act(go(l.t("Choose", "اختر"), to).go());
        });
    }
    s.acts([go(l.t("Back to the library", "ارجع للمكتبة"), "skills")]);
}
fn bring(s: &mut Sheet, l: Lang) {
    s.lead(
        l.t("Bring a skill from outside", "أضف مهارة من مصدر خارجي"),
        l.t("From a website, a friend or a file of yours.", "من موقع أو صديق أو ملف عندك."),
    );
    s.acts([
        act(l.t("Choose files", "اختر ملفاً"), "bring-files").icon("file"),
        act(l.t("Choose a folder", "اختر مجلداً"), "bring-folder").icon("folder"),
    ]);
    s.area(
        "bring",
        l.t("Or paste the text here", "أو الصق النص هنا"),
        l.t("Paste instructions, an explanation or a list of steps", "الصق تعليمات أو شرحاً أو قائمة خطوات"),
        8,
    );
    s.dim(l.t(
        "What is written is read as material only. No order in it is carried out, and nothing is kept without your yes. The text goes to the company of the member who reads it, like any request.",
        "يُقرأ النص كمادة فقط، ولا يُحفظ شيء إلا بموافقتك. ويُرسل المحتوى إلى شركة العضو الذي يقرؤه، مثل أي طلب.",
    ));
    s.acts([
        act(l.t("Read it and order it", "اقرؤوها ورتبوها"), "bring-text").go(),
        go(l.t("Cancel", "إلغاء"), "skills/add"),
    ]);
}
fn build(s: &mut Sheet, c: &Ctx, k: &Value, past: Option<&str>) {
    let l = c.l;
    s.lead(
        l.t("Let them make a skill", "خلّهم يبنون مهارة"),
        l.t(
            "They talk it over like any project, and get a draft ready for you.",
            "يتناقشون فيها مثل أي مشروع، ويجهزون لك مسودة.",
        ),
    );
    s.area(
        "topic",
        if past.is_some() {
            l.t(
                "What should they master? Leave it empty and they choose the lesson from the project itself",
                "وش تبيهم يتقنون؟ اتركها فاضية ليختاروا الدرس من المشروع نفسه",
            )
        } else {
            l.t("What should they master?", "وش تبيهم يتقنون؟")
        },
        l.t("Example: websites that are easy for old people", "مثال: مواقع سهلة لكبار السن"),
        4,
    );
    let all = k.l("past");
    if !all.is_empty() {
        let mut names = vec![c.t("None", "بدون")];
        names.extend(all.iter().map(|p| p.s("title").to_string()));
        let now = s.kept.draft("topic-past").unwrap_or_else(|| past.unwrap_or("").into());
        let at = all.iter().position(|p| p.s("id") == now).map_or(0, |i| i + 1);
        s.choice(
            "topic-past",
            l.t("From an earlier project? (if you like)", "من مشروع سابق؟ (اختياري)"),
            "",
            names,
            at as i32,
        )
        .look = "list";
    }
    s.dim(l.t(
        "The talk uses their usage like any request, and ends after 3 rounds at most.",
        "النقاش يستهلك من حصصهم مثل أي طلب، وحده 3 جولات.",
    ));
    s.acts([
        act(l.t("Begin the talk", "ابدؤوا النقاش"), cmd(&["build", past.unwrap_or("")])).go(),
        go(l.t("Cancel", "إلغاء"), "skills/add"),
    ]);
}
fn makers(s: &mut Sheet, c: &Ctx, all: &[Value]) {
    let l = c.l;
    for m in all {
        let n = c.name(m.s("by"));
        s.row("dot", m.s("text"), say!(l, "{n}'s idea", "اقترحها {n}")).who(m.s("by"), "proud");
    }
}
fn log_words(l: Lang, s: &str) -> String {
    // the engine writes what a member does in Arabic
    let en = match s {
        "يرتب المكتوب إلى خطوات" => "orders the text into steps",
        "يقترح خطواته" => "suggests the steps",
        "يجمع كلامهم في مسودة" => "gathers what they said into a draft",
        "يعدّل المسودة بعد الاعتراض" => "changes the draft after an objection",
        "يراجع المسودة" => "reviews the draft",
        "يقسّم الموضوع" => "divides the subject",
        "يراجع التقسيم" => "reviews the division",
        "يتأكد إن الموضوع مغطى" => "checks that the subject is covered",
        _ => match s.strip_prefix("يبحث عن: ") {
            Some(what) if l == Lang::En => return format!("searches for: {what}"),
            _ => "",
        },
    };
    if l == Lang::En && !en.is_empty() { en.into() } else { s.into() }
}
/// What they are doing on a skill now, or how it ended.
fn work(s: &mut Sheet, c: &Ctx, k: &Value) {
    let (l, j) = (c.l, k.at("job"));
    if j.is_null() {
        return library(s, c, k);
    }
    if j.s("kind") == "gather" {
        return chat(s, c, k, Some(j.s("chat")));
    }
    let (on, build) = (j.s("status") == "running", j.s("kind") == "build");
    let mine: Vec<&Value> = k.l("proposals").iter().filter(|p| p.s("job") == j.s("id")).collect();
    let t = batriq_core::words::brief(j.s("topic"), 70);
    let n = skills_n(l, mine.len());
    let head = match j.s("status") {
        "running" if build => say!(l, "They are making a skill: “{t}”", "يبنون مهارة: {t}"),
        "running" => c.t("They are reading and ordering", "يقرؤون ويرتبون"),
        "done" if !mine.is_empty() && build => c.t("The skill is ready", "جهزوا المهارة"),
        "done" if !mine.is_empty() => say!(l, "They found {n}", "لقوا {n}"),
        "done" if j.n("found") > 0.0 => c.t("You reviewed all of it", "راجعتها كلها"),
        "done" => c.t("No skill came of this text", "ما طلعت مهارة من هذا المحتوى"),
        "stopped" => c.t("They stopped before they finished", "وقفوا قبل ما يخلصون"),
        _ => c.t("The skill was not finished", "ما اكتملت المهارة"),
    };
    let sub = if on && build {
        c.t(
            "They are talking over the steps. Nothing is kept before your yes.",
            "يتناقشون في الخطوات. لا يُحفظ شيء قبل موافقتك.",
        )
    } else if on {
        c.t(
            "You can leave this page. A number shows beside “Skills” when they are ready.",
            "يمكنك مغادرة الصفحة، ويظهر رقم عند «المهارات» حين تجهز.",
        )
    } else if j.b("why") {
        j.s("why").into()
    } else if !mine.is_empty() {
        c.t("Review each one by itself. Nothing has been kept yet.", "راجع كل مهارة على حدة. لم يُحفظ شيء حتى الآن.")
    } else {
        String::new()
    };
    s.lead(head, sub);
    if build && on {
        for m in IDS {
            let last = j.l("log").iter().rev().find(|x| x.s("by") == m);
            let Some(x) = last else { continue };
            let (now, review) = (x.at("ms").is_null(), x.s("doing").contains("يراجع"));
            let mood = if now {
                if review {
                    "review"
                } else if x.s("doing").contains("مسودة") {
                    "work"
                } else {
                    "think"
                }
            } else if x.b("bad") {
                "worry"
            } else if x.at("ok") == false {
                "object"
            } else if review {
                "agree"
            } else {
                "listen"
            };
            let (w, tone) = if now {
                (log_words(l, x.s("doing")), "on")
            } else if x.b("bad") {
                (c.t("The answer did not arrive", "ما وصل رده"), "bad")
            } else if x.at("ok") == false {
                (c.t("disagrees", "معترض"), "you")
            } else if review {
                (c.t("agrees", "موافق"), "good")
            } else {
                (c.t("gave an opinion", "قال رأيه"), "")
            };
            let said = if x.b("say") {
                x.s("say")
            } else {
                j.l("ideas").iter().find(|i| i.s("by") == m).map_or("", |i| i.s("say"))
            };
            let r = s.row("dot", c.name(m), said).who(m, mood).look("tall").side(w, tone);
            if now {
                r.since = x.n("at") as i64;
            }
        }
        if !j.at("draft").is_null() {
            let n = j.n("round");
            s.head(l.t("The draft so far", "المسودة حتى الآن")).side(say!(l, "Round {n} of 3", "الجولة {n} من 3"), "");
            makers(s, c, j.l("made"));
        }
    }
    if !on && !(mine.len() == 1 && build) {
        for p in &mine {
            let (by, v) = (p.s("by"), p.at("versus"));
            let f = if p.b("file") { p.s("file") } else { p.s("title") };
            let steps = steps_n(l, p.at("draft").l("steps").len());
            let like = v.s("name");
            let a = if v.is_null() {
                steps
            } else {
                say!(l, "You have one like it: “{like}”", "عندك مثلها: «{like}»")
            };
            let who = c.name(by);
            let b = if by.is_empty() {
                say!(l, "From {f}", "من {f}")
            } else {
                say!(l, "{who} put it in order from {f}", "رتبها {who} من {f}")
            };
            s.card("", |s| {
                s.row("dot", p.at("draft").s("name"), format!("{a}\n{b}"))
                    .who(if by.is_empty() { "claude" } else { by }, "review")
                    .look("tall")
                    .act(
                        go(
                            if v.is_null() { l.t("Review", "راجعها") } else { l.t("Compare", "قارنهم") },
                            &format!("skills/offer/{}", p.s("id")),
                        )
                        .go(),
                    );
            });
        }
    }
    s.head(if on { l.t("Now", "الآن") } else { l.t("What happened", "وش صار") });
    for x in j.l("log").iter().rev() {
        let now = x.at("ms").is_null() && on;
        let r = s.row(
            if now {
                "on"
            } else if x.b("bad") {
                "bad"
            } else if x.at("ok") == false {
                "no"
            } else {
                "ok"
            },
            format!("{} {}", c.name(x.s("by")), log_words(l, x.s("doing"))),
            x.s("say"),
        );
        if now {
            r.since = x.n("at") as i64;
        } else if x.n("ms") >= 1000.0 {
            r.side = crate::rows::clock(x.n("ms") as i64);
        }
    }
    if j.s("kind") == "import" {
        let n = j.n("hid") as usize;
        if n > 0 {
            let w = many(l, n, ("line", "lines"), ("سطراً واحداً", "سطرين", "أسطر", "سطراً"));
            s.row(
                "ok",
                say!(l, "Took out {w} that looked like a key or a password", "شلنا {w} فيها ما يشبه مفتاحاً أو كلمة سر"),
                "",
            );
        }
        let w = many(l, j.n("read") as usize, ("file", "files"), ("ملفاً واحداً", "ملفين", "ملفات", "ملفاً"));
        s.row("ok", say!(l, "Read {w}", "قرأنا {w}"), "");
    }
    let mut a = vec![];
    if on {
        a.push(act(l.t("Stop them", "أوقفهم"), "skill-halt").icon("pause"));
    } else {
        if mine.len() == 1 && build {
            a.push(go(l.t("Review the skill", "راجع المهارة"), &format!("skills/offer/{}", mine[0].s("id"))).go());
        }
        if mine.is_empty() {
            a.push(go(l.t("Try again", "جرّب مرة ثانية"), if build { "skills/build" } else { "skills/import" }));
        }
        a.push(act(l.t("All right, take this away", "تمام، شيل هذا الإشعار"), "skill-clear"));
    }
    s.acts(a);
    if !j.l("ignored").is_empty() {
        s.head(l.t("What was not used", "محتوى ما استخدموه"));
        for x in j.l("ignored") {
            s.row("no", x.s("what"), x.s("file"));
        }
    }
}

// ---- his yes or no ----
fn offers(s: &mut Sheet, c: &Ctx, k: &Value) {
    let l = c.l;
    let all = k.l("proposals");
    if all.is_empty() {
        return library(s, c, k);
    }
    s.lead(
        l.t("Waiting for your approval", "تنتظر موافقتك"),
        l.t("Only what you agree to is kept.", "لا يُحفظ إلا ما توافق عليه."),
    );
    for p in all {
        let (t, f, part, by) =
            (p.s("title"), if p.b("file") { p.s("file") } else { p.s("title") }, p.s("part"), c.name(p.s("by")));
        let w = if p.b("skill") {
            c.t("A change to a skill you have", "تحديث لمهارة عندك")
        } else {
            match p.s("kind") {
                "import" => say!(l, "From your file: {f}", "من ملفك: {f}"),
                "gather" => say!(l, "{part}, from the chat “{t}”", "{part}، من شات «{t}»"),
                "build" => c.t("Made in a talk", "بنوها بالنقاش"),
                "study" => {
                    say!(l, "Facts and a skill from their search before “{t}”", "معلومات ومهارة من بحثهم قبل «{t}»")
                }
                _ => say!(l, "{by} suggested it after “{t}”", "اقترحها {by} بعد «{t}»"),
            }
        };
        s.row("you", p.at("draft").s("name"), format!("{w}{}{}", l.t(", ", "، "), c.when(p.at("at"))))
            .act(go(l.t("Review", "راجعها"), &format!("skills/offer/{}", p.s("id"))));
    }
    s.acts([go(l.t("Back to the library", "ارجع للمكتبة"), "skills")]);
}
fn offer(s: &mut Sheet, c: &Ctx, k: &Value, id: &str, more: &str) {
    let l = c.l;
    let Some(p) = k.l("proposals").iter().find(|p| p.s("id") == id) else { return offers(s, c, k) };
    let (d, v) = (p.at("draft"), p.at("versus"));
    let kind = if p.b("kind") { p.s("kind") } else { "learned" };
    let here = format!("skills/offer/{id}");
    if more == "edit" {
        s.lead(
            l.t("Change it, then approve", "عدّل ثم اعتمد"),
            l.t("It is kept in your own words.", "يُحفظ بصيغتك أنت."),
        );
        return form(
            s,
            c,
            &format!("p{}", short(id)),
            d,
            l.t("Keep it with my changes", "احفظها بتعديلي"),
            &cmd(&["offer-edit", id]),
            &here,
        );
    }
    if more == "join" && !v.is_null() {
        s.lead(
            l.t("Add what is new to my skill", "خذوا الزيادة لمهارتي"),
            if v.n("over") > 0.0 {
                l.t(
                    "A skill holds 8 steps, so look through the list before you keep it.",
                    "المهارة حدها 8 خطوات، فراجع القائمة قبل ما تحفظ.",
                )
            } else {
                l.t(
                    "Your steps stay, and the new ones are added. Change what you like.",
                    "خطواتك باقية، وأُضيف إليها الجديد. عدّل ما تريد.",
                )
            },
        );
        return form(
            s,
            c,
            &format!("j{}", short(id)),
            v.at("both"),
            l.t("Keep it as a new version", "احفظ كإصدار جديد"),
            &cmd(&["offer-join", id, v.s("id")]),
            &here,
        );
    }
    if !v.is_null() {
        s.lead(
            l.t("You have a skill like it", "عندك مهارة تشبهها"),
            l.t("Choose one, so that they are not torn between the two.", "اختر وحدة، حتى ما يحتارون بين الثنتين."),
        );
        let (yes, no) = (l.t("has it", "فيها"), l.t("not in it", "غير موجود فيها"));
        let head = |t: &str, n: &str| format!("**{}** {}", crate::md::plain(t), crate::md::plain(n));
        let r = s.add("cells");
        r.open = true;
        r.cells = vec![
            String::new(),
            head(l.t("Yours", "الموجودة عندك"), v.s("name")),
            head(l.t("The new one", "الجديدة"), d.s("name")),
        ];
        for x in v.l("rows") {
            let mark = |on: bool| if on { format!("✓ {yes}") } else { format!("– {no}") };
            s.add("cells").cells = vec![crate::md::plain(x.s("text")), mark(x.b("mine")), mark(x.b("theirs"))];
        }
        s.dim(l.t("They are compared by how alike the words are, so read the steps yourself. If you replace yours, you can go back to it whenever you like.", "المقارنة بتشابه الكلمات، فاقرأ الخطوات بنفسك. ولو بدّلتها، القديمة ترجع لها متى شئت."));
        s.acts([
            go(l.t("Add what is new to mine", "خذوا الزيادة لمهارتي"), &format!("{here}/join")).go(),
            act(l.t("Keep mine", "أبقِ الموجودة"), cmd(&["offer-no", id])),
            act(l.t("Replace it with the new one", "بدّلها بالجديدة"), cmd(&["offer-into", id, v.s("id")])),
            act(l.t("Keep both", "أبقِ الاثنتين"), cmd(&["offer-yes", id])),
        ]);
        return;
    }
    let old = Some(p.s("skill")).filter(|x| !x.is_empty()).and_then(|x| k.l("skills").iter().find(|s| s.s("id") == x));
    let (n, by, t) = (d.s("name"), c.name(p.s("by")), p.s("title"));
    let rounds = many(l, p.n("rounds") as usize, ("round", "rounds"), ("جولة واحدة", "جولتين", "جولات", "جولة"));
    let open = p.l("open");
    let head = match (old, kind) {
        (Some(s), _) => {
            let n = s.at("now").s("name");
            say!(l, "A change to: “{n}”", "تحديث مهارة: {n}")
        }
        (_, "import") => say!(l, "A skill from outside: “{n}”", "مهارة من مصدر خارجي: {n}"),
        (_, "build") => say!(l, "The skill is ready: “{n}”", "جهزوا المهارة: {n}"),
        (_, "study") => say!(l, "Facts and a skill: “{n}”", "معلومات ومهارة: {n}"),
        _ => say!(l, "A new skill: “{n}”", "مهارة جديدة: {n}"),
    };
    let how = match kind {
        "import" if p.b("by") => say!(l, "{by} put it in order from your file.", "رتبها {by} من ملفك."),
        "import" => c.t("Read from a saved skill file.", "انقرأت من ملف مهارة محفوظ."),
        "build" if !open.is_empty() => {
            say!(l, "They talked it over for {rounds}, and an objection is left.", "ناقشوها {rounds} وبقي اعتراض.")
        }
        "build" if p.l("team").len() > 1 => say!(l, "They agreed after {rounds}.", "اتفقوا عليها بعد {rounds}."),
        "build" => c.t("One member wrote it, and nobody reviewed it.", "كتبها عضو واحد بدون من يراجعه."),
        "gather" if p.b("bare") => say!(
            l,
            "{by} gathered it from the internet, but no source of it opened, so review it with care.",
            "جمعها {by} من الإنترنت، لكن لم يُفتح لها مصدر، فراجعها بعناية."
        ),
        "gather" => say!(l, "{by} gathered it from the internet.", "جمعها {by} من الإنترنت."),
        "study" => say!(
            l,
            "They gathered it from the internet before “{t}”, and {by} wrote it.",
            "جمعوها من الإنترنت قبل «{t}»، وكتبها {by}."
        ),
        _ => say!(l, "{by} suggested it after “{t}”.", "اقترحها {by} بعد «{t}»."),
    };
    s.lead(head, format!("{how} {}", l.t("It is kept only with your yes.", "لا تُحفظ إلا بموافقتك.")));
    s.card("", |s| {
        s.dim(&area_name(l, d.s("area")));
        if !p.l("made").is_empty() && p.l("made").len() == d.l("steps").len() {
            s.row("clock", l.t("When", "متى"), d.s("when"));
            makers(s, c, p.l("made"));
            for x in strs(d.l("avoid")) {
                s.row("no", format!("{} {x}", l.t("Avoid:", "يتجنبون:")), "");
            }
        } else {
            body(s, c, d, old.map(|o| o.at("now")));
        }
        if p.b("why") {
            s.row("dot", l.t("The reason", "السبب"), p.s("why"));
        }
        if kind != "learned" {
            s.row(
                "ring",
                l.t("Not tried yet", "ما انجرّبت بعد"),
                l.t("They judge it after they use it in a project.", "يقيّمونها بعد ما يستخدمونها في مشروع."),
            );
        }
    });
    if !open.is_empty() {
        s.head(l.t("An objection is left", "بقي اعتراض"));
        for o in open {
            s.row("no", o.s("say"), c.name(o.s("by")));
        }
    }
    let proof = strs(p.l("proof"));
    if !proof.is_empty() {
        s.head(l.t("The proof, from how the work went", "الدليل من نتيجة العمل"));
        plain(s, &proof, "ok");
    }
    if p.b("raw") {
        let f = p.s("file");
        s.fold(
            &format!("raw-{id}"),
            say!(l, "The text it came from: {f}", "النص الأصلي من {f}"),
            false,
            |s| {
                s.dim(p.s("raw"));
            },
        );
    }
    let mut a = vec![
        act(l.t("Approve", "اعتمدها"), cmd(&["offer-yes", id])).go(),
        go(l.t("Change it, then approve", "عدّل ثم اعتمد"), &format!("{here}/edit")),
    ];
    if kind == "build" {
        a.push(act(l.t("Talk it over some more", "ناقشوها أكثر"), cmd(&["offer-more", id])));
    }
    a.push(act(l.t("Refuse", "ارفض"), cmd(&["offer-no", id])));
    s.acts(a);
}

fn past(s: &mut Sheet, c: &Ctx, k: &Value) {
    let l = c.l;
    let all = k.l("past");
    if all.is_empty() {
        tabs(s, l, 3);
        return s.empty(
            "claude",
            "think",
            l.t("No experience yet", "لا توجد خبرات بعد"),
            l.t(
                "After every project that ends, what went wrong and how it was solved is kept here.",
                "بعد كل مشروع ينتهي، تُحفظ هنا الأخطاء التي حدثت وكيف حُلّت.",
            ),
            vec![go(l.t("New project", "مشروع جديد"), "start").go().icon("plus")],
        );
    }
    s.lead(
        l.t("Experience from projects", "خبرات المشاريع"),
        l.t(
            "They search it before every task, so the same fault does not happen again.",
            "يبحثون فيها قبل كل مهمة، حتى ما يتكرر الخطأ نفسه.",
        ),
    );
    tabs(s, l, 3);
    for p in all {
        let id = p.s("id");
        let on = p.at("on") != false;
        let n = p.l("helped").iter().map(|x| x.s("title")).collect::<HashSet<_>>().len();
        let done = p.at("result").b("done");
        let mut note = vec![c.when(p.at("at")), used(l, n)];
        if !on {
            note.push(c.t("off", "معطّلة"));
        }
        s.fold_with(&format!("pa-{id}"), p.s("title"), note.join(" · "), false, |s| {
            for e in p.l("errors") {
                let by =
                    if e.s("kind") == "browser" { l.t("the browser", "المتصفح") } else { c.name(e.s("from")) };
                let mut t = say!(l, "Found by {by}", "اكتشفه {by}");
                if e.b("where") {
                    t = format!("{}{}{t}", e.s("where"), l.t(", ", "، "));
                }
                let cause = if e.b("cause") { e.s("cause") } else { l.t("not written", "لم يُكتب") };
                let fix = if !e.b("solved") {
                    l.t("not solved", "لم ينحل")
                } else if e.b("fix") {
                    e.s("fix")
                } else {
                    l.t("the work was changed, then accepted", "عُدّل العمل ثم قُبل")
                };
                s.row(
                    if e.b("solved") { "ok" } else { "bad" },
                    e.s("what"),
                    format!("{t}\n{} {cause}\n{} {fix}", l.t("The reason:", "السبب:"), l.t("The fix:", "الحل:")),
                );
            }
            s.dim(p.s("text"));
            if !p.l("decisions").is_empty() {
                s.head(l.t("Decisions they went by", "قرارات أخذوا بها"));
                plain(s, &strs(p.l("decisions")), "dot");
            }
            if !p.l("skills").is_empty() {
                let w: Vec<String> = p.l("skills").iter().map(|x| format!("{} ({})", x.s("name"), x.n("v"))).collect();
                s.row("book", l.t("The skills they used", "المهارات المستخدمة"), w.join(l.t(", ", "، ")));
            }
            s.acts([
                go(l.t("Make a skill of it", "ابنوا منها مهارة"), &format!("skills/build/{id}")),
                act(
                    if on { l.t("Do not use it", "لا تستخدمها") } else { l.t("Use it", "استخدمها") },
                    cmd(&["past-set", id, if on { "off" } else { "on" }]),
                ),
                act(
                    l.t("Delete", "حذفا"),
                    sure_risk(
                        l.t("Delete this experience?", "تحذف هذه الخبرة؟"),
                        l.t("It is deleted for good and does not come back.", "حذفها نهائي وما ترجع."),
                        l.t("Delete it", "حذفا"),
                        &cmd(&["past-forget", id]),
                    ),
                )
                .risk(),
            ]);
        });
        if let Some(r) = s.rows.iter_mut().rev().find(|r| r.kind == "fold" && r.key.contains(&format!("pa-{id}"))) {
            r.side(
                if done { l.t("Done", "اكتمل") } else { l.t("Not finished", "لم يكتمل") },
                if done { "good" } else { "" },
            );
        }
    }
}

// ---- ready-made ones ----
pub const FIND: &str = "shelf-find";
fn ready_row(s: &mut Sheet, l: Lang, x: &Value) {
    let on = x.b("on");
    let r = s
        .row(if on { "ok" } else { "ring" }, x.s("name"), x.s("when"))
        .act(go(l.t("Open", "افتحها"), &format!("skills/ready/{}", x.s("id"))));
    if !on {
        r.side(l.t("off", "معطّلة"), "");
    }
}
/// The parts of the ready page, as the core names them.
const PARTS: [(&str, &str); 11] = [
    ("من عندنا", "Made for you"),
    ("الأمان", "Security"),
    ("الاختبار والجودة", "Testing and quality"),
    ("الألعاب والمجسمات", "Games and 3D"),
    ("قواعد البيانات والسحابة", "Databases and cloud"),
    ("التصميم والفيديو", "Design and video"),
    ("التسويق", "Marketing"),
    ("الأعمال والإدارة", "Business and management"),
    ("البحث والتعلم", "Research and learning"),
    ("البرمجة", "Programming"),
    ("مهارات بطريق", "Batriq skills"),
];
fn part(l: Lang, ar: &str) -> &str {
    PARTS.iter().find(|p| l == Lang::En && p.0 == ar).map_or(ar, |p| p.1)
}
fn pack(s: &mut Sheet, c: &Ctx, p: &Value) {
    let (l, key) = (c.l, p.s("key"));
    let (n, on, mine) = (p.n("n") as usize, p.n("on") as usize, p.b("mine"));
    let mut note = skills_n(l, n);
    if on < n {
        note += &say!(l, ", {on} of them on", "، الشغّال منها {on}");
    }
    // its Arabic title is ours. In English it goes by the name its owner gave it
    let title = if l == Lang::En && p.b("repo") { p.s("repo") } else { part(l, p.s("title")) };
    s.fold_with(&format!("pk-{key}"), title, note, false, |s| {
        if mine {
            s.dim(l.t(
                "Written for you in design, video, games and special fields, and their code was tried.",
                "كتبناها لك في التصميم والفيديو والألعاب والتخصصات، وجرّبنا أكوادها.",
            ));
        } else {
            let at = c.when(p.at("at"));
            s.row(
                "people",
                l.t("Whose it is", "صاحبها"),
                format!("{}\n{}", p.s("repo"), say!(l, "Read {at}", "قرأناها {at}")),
            )
            .act(act(l.t("Open", "افتحها"), cmd(&["web", &format!("https://github.com/{}", p.s("repo"))])).icon("out"));
        }
        let all = c.e.see(|r| r.shelf.list(key));
        all.iter().take(if mine { usize::MAX } else { 60 }).for_each(|x| ready_row(s, l, x));
        if !mine && n > 60 {
            s.dim(&say!(
                l,
                "These are the first 60 of {n}. The search above finds the rest.",
                "هذه أول 60 من {n}. الباقي تلقاه بالبحث فوق."
            ));
        }
        let held = p.n("held") as usize;
        if held > 0 {
            s.fold(
                &format!("ph-{key}"),
                say!(l, "What was left out, and why ({held})", "لم تُضف، والسبب ({held})"),
                false,
                |s| {
                    for w in p.l("why") {
                        let names = strs(w[2].as_array().map_or(&[], Vec::as_slice));
                        let n = w[1].as_u64().unwrap_or(0) as usize;
                        s.row(
                            "no",
                            format!("{} ({n})", w[0].as_str().unwrap_or("")),
                            format!("{}{}", names.join(", "), if n > names.len() { "…" } else { "" }),
                        );
                    }
                },
            );
        }
        let mut a = vec![];
        if !mine {
            a.push(act(l.t("Read it again", "حدّثها"), cmd(&["shelf-add", p.s("repo")])));
        }
        if n > 0 {
            a.push(act(
                if on > 0 {
                    l.t("Turn all off", "أوقفها كلها")
                } else {
                    l.t("Turn all on", "شغّلها كلها")
                },
                cmd(&["pack-set", key, if on > 0 { "off" } else { "on" }]),
            ));
        }
        if !mine {
            a.push(
                act(
                    l.t("Delete", "حذفا"),
                    sure_risk(
                        l.t("Delete this collection?", "تحذف هذه المجموعة؟"),
                        l.t(
                            "They stop using it. You can bring it back from its link.",
                            "لن يستخدموها بعد ذلك. يمكنك إضافتها من رابطها مرة أخرى.",
                        ),
                        l.t("Delete it", "حذفا"),
                        &cmd(&["pack-drop", key]),
                    ),
                )
                .risk(),
            );
        }
        s.acts(a);
    });
}
fn ready(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let v = c.e.see(|r| r.shelf.view());
    let (packs, j) = (v.l("packs"), v.at("job"));
    s.lead(l.t("Ready-made skills", "مهارات جاهزة"), l.t("Published by their owners on GitHub. Their text was read and checked, and the app neither runs nor installs anything of them.", "منشورة من أصحابها في GitHub. قرأنا نصها وفحصناه، وما يشغّل التطبيق ولا يثبّت منها شيئاً."));
    tabs(s, l, 2);
    let total: usize = packs.iter().map(|p| p.n("n") as usize).sum();
    if total == 0 {
        s.dim(l.t("You have no collection.", "لا توجد مجموعات مضافة."));
    } else {
        let w = skills_n(l, total);
        s.field(
            FIND,
            say!(l, "You have {w}", "عندك {w}"),
            l.t("Search in Arabic or English", "ابحث بالعربي أو الإنجليزي"),
        );
        let q = s.kept.text(FIND).trim().to_string();
        if q.is_empty() {
            let mut groups: Vec<(&str, Vec<&Value>)> = vec![];
            for p in packs {
                let g = if p.b("group") { p.s("group") } else { "البرمجة" };
                match groups.iter_mut().find(|x| x.0 == g) {
                    Some(x) => x.1.push(p),
                    None => groups.push((g, vec![p])),
                }
            }
            if groups.len() < 2 {
                packs.iter().for_each(|p| pack(s, c, p));
            } else {
                for (g, ps) in groups {
                    let a = many(
                        l,
                        ps.len(),
                        ("collection", "collections"),
                        ("مجموعة واحدة", "مجموعتان", "مجموعات", "مجموعة"),
                    );
                    let b = skills_n(l, ps.iter().map(|p| p.n("n") as usize).sum());
                    s.fold_with(&format!("gr-{g}"), part(l, g), format!("{a}{}{b}", l.t(", ", "، ")), false, |s| {
                        ps.iter().for_each(|p| pack(s, c, p))
                    });
                }
            }
        } else {
            let (n, hits) = c.e.see(|r| r.shelf.find(&q));
            let w = skills_n(l, n);
            s.dim(&if n == 0 {
                c.t("Nothing found. Try another word.", "ما لقينا شيئاً. جرّب كلمة ثانية.")
            } else if n > 40 {
                say!(l, "{w}, and these are the closest 40", "{w}، وهذه أقرب 40")
            } else {
                w
            });
            hits.iter().for_each(|x| ready_row(s, l, x));
        }
        s.dim(l.t(
            "They choose from it what suits your request, two skills at most in a task.",
            "يختارون منها ما يناسب طلبك، مهارتين بالكثير في المهمة.",
        ));
    }
    s.line();
    let busy = j.s("status") == "running";
    let r = s.field("shelf-link", l.t("Add from a GitHub link", "أضف من رابط GitHub"), "https://github.com/…");
    if !busy {
        r.act(act(l.t("Read it and check it", "اقرأها وافحصها"), cmd(&["shelf-add", ""])));
    }
    if !j.is_null() {
        let (repo, why, a, b) = (j.s("repo"), j.s("why"), j.n("done"), j.n("total"));
        let (found, held) = (j.n("found"), j.n("held"));
        s.row(
            if busy {
                "on"
            } else if j.s("status") == "failed" {
                "bad"
            } else {
                "ok"
            },
            if busy {
                if b > 0.0 {
                    say!(l, "Checking {repo}: {a} of {b}", "يفحص {repo}: {a} من {b}")
                } else {
                    say!(l, "Checking {repo}", "يفحص {repo}")
                }
            } else if j.s("status") == "failed" {
                say!(l, "{repo} could not be added: {why}", "تعذّرت إضافة {repo}: {why}")
            } else {
                say!(
                    l,
                    "{repo} is done: {found} came in, {held} were left out.",
                    "اكتملت {repo}: أُضيفت {found}، ولم تُضف {held}."
                )
            },
            "",
        );
    }
}
fn ready_one(s: &mut Sheet, c: &Ctx, id: &str) {
    let l = c.l;
    let back = || go(l.t("All ready-made skills", "كل الجاهزة"), "skills/ready");
    let Some(x) = c.e.see(|r| r.shelf.one(id)) else {
        s.lead(l.t("This skill was not found", "ما لقينا هذه المهارة"), "");
        return s.acts([back().go()]);
    };
    let (p, repo, lic, on) = (x.s("pack"), x.s("repo"), x.s("license"), x.b("on"));
    let mut t = if x.b("mine") {
        say!(l, "{p}, written by us.", "{p}، من كتابتنا.")
    } else {
        say!(l, "{p}, by {repo}. Licence {lic}.", "{p}، من {repo}. الرخصة {lic}.")
    };
    if !on {
        t += l.t(" Off now.", " معطّلة الآن.");
    }
    s.lead(x.s("name"), t);
    s.row("clock", l.t("When do they use it", "متى يستخدمونها"), x.s("when"));
    let cut = x.n("cut") as usize;
    if cut > 0 {
        let w = many(l, cut, ("line or hidden remark", "lines"), ("سطراً أو ملاحظة مخفية", "سطرين", "أسطر", "سطراً"));
        s.row("you", say!(l, "Took out {w} for safety.", "شلنا منها {w} لأسباب أمان."), "");
    }
    if x.b("long") {
        s.row("ring", l.t("Long, so the members are given its beginning.", "طويلة، فيُعطى الأعضاء أولها."), "");
    }
    let t = act(
        if on { l.t("Turn it off", "أوقفها") } else { l.t("Turn it on", "شغّلها") },
        cmd(&["shelf-set", id, if on { "off" } else { "on" }]),
    );
    let mut a = vec![if on { t } else { t.go() }];
    if !x.b("mine") {
        a.push(act(l.t("The original on GitHub", "النسخة الأصلية في GitHub"), cmd(&["web", x.s("url")])).icon("out"));
    }
    a.push(back());
    s.acts(a);
    s.line();
    crate::md::write(s, x.s("text"), c.dark);
}

// ---- the skills chat ----
pub fn ask_key(id: &str) -> String {
    if id.is_empty() { "ask-new".into() } else { format!("ask-{}", id.chars().take(8).collect::<String>()) }
}
fn chat(s: &mut Sheet, c: &Ctx, k: &Value, id: Option<&str>) {
    let l = c.l;
    let one = id.and_then(|id| k.l("chats").iter().find(|x| x.s("id") == id));
    let job = k.at("job");
    let ask = |s: &mut Sheet, on: bool| {
        let id = one.map_or("", |c| c.s("id"));
        s.area(
            &ask_key(id),
            if one.is_some() {
                l.t("Write to them", "اكتب لهم")
            } else {
                l.t("What is the subject?", "وش الموضوع؟")
            },
            if one.is_some() {
                l.t("Ask about what they gathered, or for more", "اسأل عمّا جمعوه، أو اطلب المزيد")
            } else {
                l.t(
                    "Example: everything about designing FiveM maps, from the start to mastery",
                    "مثال: كل شيء عن تصميم خرائط FiveM، من البداية للاحتراف",
                )
            },
            if one.is_some() { 2 } else { 4 },
        );
        if one.is_none() {
            s.dim(l.t(
                "They divide the subject, each member searches one part, and the app opens the sources and makes sure. It uses more than an ordinary question, by how big the subject is.",
                "يقسمون الموضوع، وكل عضو يبحث في جزء، والتطبيق يفتح المصادر ويتأكد. يصرف من حصصهم أكثر من سؤال عادي، حسب حجم الموضوع.",
            ));
        }
        let mut a = vec![
            act(if one.is_some() { l.t("Send", "أرسل") } else { l.t("Gather", "اجمعوا") }, cmd(&["gather", id])).go(),
        ];
        if on {
            a.push(act(l.t("Stop them", "أوقفهم"), "skill-halt").icon("pause"));
        }
        s.acts(a);
    };
    let Some(x) = one else {
        s.lead(
            l.t("Skills chat", "شات المهارات"),
            l.t(
                "Write the subject, and they search and gather skills and facts that cover it. Without a project.",
                "اكتب الموضوع، ويبحثون ويجمعون لك مهارات وبيانات تغطيه. بدون مشروع.",
            ),
        );
        tabs(s, l, 1);
        ask(s, false);
        if !k.l("chats").is_empty() {
            s.head(l.t("Your chats", "شاتاتك"));
            for x in k.l("chats") {
                let on = job.s("chat") == x.s("id") && job.s("status") == "running";
                let (d, n) = (x.l("parts").iter().filter(|p| p.s("status") == "done").count(), x.l("parts").len());
                let at = c.when(if x.b("updated") { x.at("updated") } else { x.at("at") });
                s.row(
                    if on { "on" } else { "ok" },
                    x.s("title"),
                    say!(l, "{at}. Covered {d} of {n}", "{at}. غطّوا {d} من {n}"),
                )
                .act(go(l.t("Open", "افتحه"), &format!("skills/chat/{}", x.s("id"))));
            }
        }
        return;
    };
    let id = x.s("id");
    let j = if job.s("chat") == id { job } else { &Value::Null };
    let on = j.s("status") == "running";
    let parts = x.l("parts");
    let mine: Vec<&Value> = k.l("proposals").iter().filter(|p| p.s("chat") == id).collect();
    let (done, facts) =
        (parts.iter().filter(|p| p.s("status") == "done").count(), parts.iter().map(|p| p.l("facts").len()).sum());
    let (w, f) = (many(l, parts.len(), ("part", "parts"), ("جزء واحد", "جزأين", "أجزاء", "جزءاً")), facts_n(l, facts));
    s.lead(
        x.s("title"),
        if !parts.is_empty() {
            say!(l, "Covered {done} of {w}, with {f} and their sources.", "غطّوا {done} من {w}، ومعهم {f} بمصادرها.")
        } else if on {
            c.t("They are dividing the subject now.", "يقسمون الموضوع الآن.")
        } else {
            String::new()
        },
    );
    if !on && j.b("why") {
        s.card("you", |s| {
            s.say(j.s("why"));
        });
    }
    if !mine.is_empty() {
        let w = many(
            l,
            mine.len(),
            ("skill waits", "skills wait"),
            ("مهارة واحدة تنتظر", "مهارتان تنتظران", "مهارات تنتظر", "مهارة تنتظر"),
        );
        s.card("you", |s| {
            s.head(say!(l, "{w} for your approval", "{w} موافقتك"));
            for p in &mine {
                let (part, like, bare) = (p.s("part"), p.at("versus").s("name"), p.b("bare"));
                let f = facts_n(l, p.at("draft").l("facts").len());
                let t = if !like.is_empty() {
                    say!(l, "like “{like}” that you have", "تشبه «{like}» عندك")
                } else if bare {
                    c.t("no source opened", "بدون مصدر مفتوح")
                } else {
                    say!(l, "{f} with their sources", "{f} بمصادرها")
                };
                s.row(if bare { "you" } else { "ok" }, p.at("draft").s("name"), format!("{part}. {t}")).act(go(
                    if like.is_empty() { l.t("Review", "راجعها") } else { l.t("Compare", "قارنها") },
                    &format!("skills/offer/{}", p.s("id")),
                ));
            }
            if mine.len() > 1 && !on {
                s.acts([act(
                    l.t("Approve all of them", "اعتمدها كلها"),
                    sure(
                        l.t("Approve all the skills?", "تعتمد كل المهارات؟"),
                        l.t(
                            "They use them from the next task on. Those like a skill you have stay for you to compare.",
                            "يستخدمونها من المهمة التالية. وما يشبه مهارة عندك يبقى لتقارنه.",
                        ),
                        l.t("Approve all", "اعتمدها كلها"),
                        &cmd(&["accept-all", id]),
                    ),
                )
                .go()]);
            }
        });
    }
    if !parts.is_empty() {
        let r = s.head(l.t("The parts", "الأجزاء"));
        if !on && done < parts.len() {
            r.act(act(l.t("Finish what is missing", "كمّلوا الناقص"), cmd(&["gather-on", id])).go());
        }
        if facts > 0 {
            r.act(act(l.t("Save all of it", "نزّل كل البيانات"), cmd(&["chat-file", id])).icon("save"));
        }
        for p in parts {
            let (sign, state) = match p.s("status") {
                "doing" => ("on", l.t("searching now", "يبحث الآن")),
                "done" => ("ok", ""),
                "missed" => ("bad", l.t("not covered", "ما تغطى")),
                _ => ("ring", l.t("waiting for its turn", "ينتظر دوره")),
            };
            let by = c.name(p.s("by"));
            let note = if p.s("status") == "done" {
                let m = p.l("made").len();
                format!(
                    "{by}. {}{}{}",
                    facts_n(l, p.l("facts").len()),
                    l.t(", ", "، "),
                    if m > 0 { skills_n(l, m) } else { c.t("no new skill", "بدون مهارة جديدة") }
                )
            } else if p.b("by") {
                format!("{by} {state}")
            } else {
                state.into()
            };
            if p.l("facts").is_empty() && p.l("gaps").is_empty() {
                s.row(sign, p.s("title"), note);
                continue;
            }
            s.fold_with(&format!("gp-{}", p.s("id")), p.s("title"), note, false, |s| {
                if p.b("ask") {
                    s.dim(p.s("ask"));
                }
                plan::facts(s, c, p.l("facts"));
                if !p.l("gaps").is_empty() {
                    s.head(l.t("What they found no source for", "ما لقوا له مصدراً"));
                    plain(s, &strs(p.l("gaps")), "no");
                }
            });
        }
    }
    s.head(l.t("The chat", "الشات"));
    for m in x.l("said").iter().filter(|m| !m.b("note")) {
        let from = m.s("from");
        if from == "user" {
            let r = s.add("mine").text(m.s("text"));
            r.side = c.when(m.at("at"));
        } else {
            let r = s.add("from").title(c.name(from)).who(if IDS.contains(&from) { from } else { "claude" }, "idle");
            r.side = c.when(m.at("at"));
            crate::md::write(s, m.s("text"), c.dark);
        }
    }
    if on {
        for x in j.l("log").iter().filter(|x| x.at("ms").is_null()) {
            s.add("live")
                .title(format!("{} {}", c.name(x.s("by")), log_words(l, x.s("doing"))))
                .who(x.s("by"), "work")
                .since = x.n("at") as i64;
        }
    }
    ask(s, on);
    let mut a = vec![go(l.t("All chats", "كل الشاتات"), "skills/chat")];
    if !on {
        a.push(
            act(
                l.t("Delete the chat", "احذف الشات"),
                sure_risk(
                    l.t("Delete this chat?", "تحذف هذا الشات؟"),
                    l.t(
                        "What was gathered in it is deleted for good. The skills you approved stay.",
                        "تُحذف البيانات المجموعة فيه نهائياً. المهارات التي اعتمدتها تبقى.",
                    ),
                    l.t("Delete it", "حذف"),
                    &cmd(&["chat-drop", id]),
                ),
            )
            .risk(),
        );
    }
    s.acts(a);
}

pub fn page(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let at = |i: usize| c.ui.path.get(i).map_or("", String::as_str);
    let some = |i: usize| Some(at(i)).filter(|x| !x.is_empty());
    if at(1) == "ready" {
        return match some(2) {
            Some(id) => ready_one(s, c, id),
            None => ready(s, c),
        };
    }
    match at(1) {
        "tools" => return hub::tools(s, c),
        "tool" => return hub::one(s, c, at(2)),
        "tool-add" => return hub::add(s, l),
        "review" => return hub::review(s, c),
        "server" => return hub::server(s, c),
        "keyed" => return hub::keyed(s, c, at(2)),
        "templates" => return hub::templates(s, c),
        "template-from" => return hub::from_project(s, c),
        "template" => return hub::template(s, c, at(2)),
        "share" => return hub::share(s, c),
        _ => {}
    }
    let k = known(c);
    match at(1) {
        "add" => add(s, l),
        "import" => bring(s, l),
        "chat" => chat(s, c, &k, some(2)),
        "build" => build(s, c, &k, some(2)),
        "work" => work(s, c, &k),
        "offers" => offers(s, c, &k),
        "offer" => offer(s, c, &k, at(2), at(3)),
        "past" => past(s, c, &k),
        "new" => {
            s.lead(
                l.t("Write a skill", "اكتب مهارة"),
                l.t(
                    "It is kept in your library, and they use it whenever it suits your request.",
                    "تُحفظ في مكتبتك، ويستخدمونها كلما ناسبت طلبك.",
                ),
            );
            form(s, c, "new", &Value::Null, l.t("Keep it", "احفظها"), "skill-new", "skills/add");
        }
        "edit" => {
            match k.l("skills").iter().find(|x| x.s("id") == at(2)) {
                Some(x) => {
                    s.lead(l.t("Change the skill", "عدّل المهارة"), l.t("The change is kept as a new version, and you can go back to the old one whenever you like.", "يُحفظ التعديل كإصدار جديد، ويمكنك العودة إلى القديم متى شئت."));
                    form(
                        s,
                        c,
                        &format!("s{}", short(at(2))),
                        x.at("now"),
                        l.t("Keep it as a new version", "احفظ كإصدار جديد"),
                        &cmd(&["skill-save", at(2)]),
                        "skills",
                    );
                }
                None => library(s, c, &k),
            }
        }
        _ => library(s, c, &k),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part the core adds later must get its English name too.
    #[test]
    fn every_part_has_an_english_name() {
        let files = batriq_core::pack::Files::Packed(crate::actions::CAME_WITH, "seed/");
        let shelf = batriq_core::shelf::Shelf::new(std::path::PathBuf::new(), Some(files), &Value::Null);
        assert!(shelf.packs.len() > 500, "the program carries them all");
        for p in &shelf.packs {
            let g = batriq_core::shelf::group_of(p);
            assert_ne!(part(Lang::En, g), g);
        }
    }
}
