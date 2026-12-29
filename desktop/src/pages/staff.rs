//! Specialists he writes, teams of them, and the meetings he calls.
use super::*;
use batriq_core::model::{Op, Rule, Who};
use batriq_core::staff::{KINDS, READY, Staff, TEAMS};
use batriq_core::text::brief;
use batriq_engine::Rooms;

/// The signs one can have, each with its name.
pub const SIGNS: [(&str, &str, &str); 9] = [
    ("people", "People", "ناس"),
    ("sum", "Numbers", "أرقام"),
    ("gear", "Gear", "ترس"),
    ("image", "Picture", "صورة"),
    ("pen", "Pen", "قلم"),
    ("file", "File", "ملف"),
    ("find", "Search", "بحث"),
    ("eye", "Eye", "عين"),
    ("out", "Handing over", "تسليم"),
];
/// What a form keeps while it is open.
pub const FORM: &str = "st-";
pub const TEAM: &str = "cr-";
pub const MEET: &str = "mt-";
pub const ROUNDS: [u32; 4] = [1, 2, 3, 4];
/// Rounds of talk before the plan, and how often a piece is sent back. 0: as usual.
pub const TALKS: [u32; 5] = [0, 1, 2, 3, 4];
pub const LOOKS: [u32; 5] = [0, 1, 2, 4, 6];

fn sign(s: &Staff) -> &'static str {
    let by = match s.trade.as_str() {
        "analyst" => "sum",
        "engineer" => "gear",
        "designer" => "image",
        "coder" => "pen",
        "tester" => "find",
        "security" => "eye",
        "release" => "out",
        _ => "people",
    };
    SIGNS.iter().map(|x| x.0).find(|x| *x == s.icon).unwrap_or(by)
}
fn hue(s: &Staff) -> &'static str {
    home::HUES.into_iter().find(|h| *h == s.hue).unwrap_or("")
}
pub fn kind_name(l: Lang, k: &str) -> &'static str {
    match k {
        "pages" => l.t("Pages", "صفحات"),
        "style" => l.t("Style and icons", "تنسيق وأيقونات"),
        "code" => l.t("Code", "برمجة"),
        _ => l.t("Documents and data", "مستندات وبيانات"),
    }
}
fn with_mind(l: Lang, s: &Staff) -> String {
    let a = s.by.map_or("", Who::name);
    match s.other.map(Who::name) {
        Some(b) => say!(l, "With the mind of {a}, and {b} when he is out", "بعقل {a}، وإذا وقف فبعقل {b}"),
        None => say!(l, "With the mind of {a}", "بعقل {a}"),
    }
}
fn does(l: Lang, s: &Staff) -> String {
    let mut out: Vec<&str> = s.kinds.iter().map(|k| kind_name(l, k)).collect();
    if s.checks {
        out.push(l.t("reviews the others", "يراجع شغل غيره"));
    }
    if s.trade == "lead" && out.is_empty() {
        out.push(l.t("leads the plan", "يقود الخطة"));
    }
    if out.is_empty() {
        out.push(l.t("speaks in meetings only", "يتكلم في الاجتماعات فقط"));
    }
    out.join(l.t(", ", "، "))
}

// ---- the page ----
pub fn page(s: &mut Sheet, c: &Ctx) {
    match c.ui.path.get(1).map(String::as_str) {
        Some("edit") => return form(s, c),
        Some("crew") => return crew(s, c),
        _ => {}
    }
    let l = c.l;
    let (all, crews) = c.e.see(|r| (r.staff().to_vec(), r.set.crews.clone()));
    s.lead(
        l.t("Specialists", "الموظفون"),
        l.t(
            "Specialists you write, and each works with the mind of Claude, ChatGPT or Gemini. They are optional: the three work without them.",
            "مختصون تكتبهم أنت، وكل واحد يشتغل بعقل Claude أو ChatGPT أو Gemini. وهم اختياريون: الثلاثة يشتغلون بدونهم.",
        ),
    );
    if all.is_empty() {
        s.row(
            "ring",
            l.t("None yet", "ما عندك موظفون بعد"),
            l.t("Take a ready one below, or write your own.", "خذ واحداً جاهزاً من تحت، أو اكتب واحداً من عندك."),
        );
    }
    for x in &all {
        s.fold_with(&format!("staff-{}", x.id), x.name.clone(), x.about.clone(), false, |s| one(s, c, x));
        face(s, x);
    }
    s.acts([act(l.t("New specialist", "موظف جديد"), "st-new").icon("plus")]);
    teams(s, c, &all, &crews);
    ready(s, c, &all);
    marks(s, c);
}
fn face(s: &mut Sheet, x: &Staff) {
    if let Some(r) = s.rows.iter_mut().rev().find(|r| r.kind == "fold" && r.title == crate::md::sided(x.name.clone())) {
        (r.icon, r.look) = (sign(x), hue(x));
    }
}
fn one(s: &mut Sheet, c: &Ctx, x: &Staff) {
    let l = c.l;
    s.row("dot", does(l, x), l.t("What comes to it", "وش يجيه"));
    s.row("dot", with_mind(l, x), x.model.clone().unwrap_or_default());
    if !x.manner.is_empty() {
        s.row("dot", x.manner.clone(), l.t("Manner", "أسلوبه"));
    }
    if !x.duties.is_empty() {
        plain(s, &x.duties.iter().map(String::as_str).collect::<Vec<_>>(), "dot");
    }
    let no: Vec<&str> = [
        (Op::Write, l.t("writes no files", "ما يكتب ملفات")),
        (Op::Commands, l.t("runs no commands", "ما يشغّل أوامر")),
        (Op::Web, l.t("looks nothing up", "ما يبحث في الإنترنت")),
    ]
    .into_iter()
    .filter(|o| x.never(o.0))
    .map(|o| o.1)
    .collect();
    if !no.is_empty() {
        s.row("stop", no.join(l.t(", ", "، ")), l.t("Never, in any project", "أبداً، في أي مشروع"));
    }
    s.acts([
        act(l.t("Change", "عدّله"), cmd(&["st-edit", &x.id])).icon("pen"),
        act(
            l.t("Delete", "احذفه"),
            sure_risk(
                l.t("Delete this specialist?", "تحذف هذا الموظف؟"),
                l.t(
                    "It leaves your teams and projects. What it made stays.",
                    "يطلع من فرقك ومشاريعك. وكل اللي سوّاه يبقى.",
                ),
                l.t("Delete", "احذفه"),
                &cmd(&["st-drop", &x.id]),
            ),
        )
        .risk(),
    ]);
}
fn teams(s: &mut Sheet, c: &Ctx, all: &[Staff], crews: &[batriq_core::staff::Crew]) {
    let l = c.l;
    let name = |id: &String| all.iter().find(|x| x.id == *id).map(|x| x.name.clone());
    s.head(l.t("Teams", "الفرق"));
    s.dim(l.t(
        "Bring a whole team to a project with one press, from its plan.",
        "تجيب الفريق كامل لمشروعك بضغطة، من صفحة خطته.",
    ));
    for x in crews {
        let who: Vec<String> = x.staff.iter().filter_map(name).collect();
        let mut note = who.join(l.t(", ", "، "));
        if let Some(n) = x.lead.as_ref().and_then(name) {
            note = say!(l, "{n} leads. {note}", "يقودهم {n}. {note}");
        }
        s.row("people", x.name.clone(), note).act(act(l.t("Change", "عدّله"), cmd(&["cr-edit", &x.id])));
    }
    let taken = |n: &(&str, &str)| crews.iter().any(|x| x.name == n.0 || x.name == n.1);
    for (i, (n, trades)) in TEAMS.iter().enumerate().filter(|(_, t)| !taken(&t.0)) {
        let who: Vec<&str> = trades
            .iter()
            .filter_map(|t| READY.iter().find(|r| r.trade == *t))
            .map(|r| l.t(r.name.0, r.name.1))
            .collect();
        let who = who.join(l.t(", ", "، "));
        s.row("ring", l.t(n.0, n.1), say!(l, "Ready: {who}", "جاهز: {who}"))
            .act(act(l.t("Add it", "أضفه"), cmd(&["st-team", &i.to_string()])));
    }
    if !all.is_empty() {
        s.acts([act(l.t("New team", "فريق جديد"), "cr-new").icon("plus")]);
    }
}
fn ready(s: &mut Sheet, c: &Ctx, all: &[Staff]) {
    let l = c.l;
    let left: Vec<_> = READY.iter().filter(|r| !all.iter().any(|x| x.trade == r.trade)).collect();
    if left.is_empty() {
        return;
    }
    s.fold("staff-ready", l.t("Ready specialists", "موظفون جاهزون"), all.is_empty(), |s| {
        for r in left {
            s.row(sign(&r.staff(false)), l.t(r.name.0, r.name.1), l.t(r.about.0, r.about.1))
                .act(act(l.t("Add", "أضفه"), cmd(&["st-ready", r.trade])));
        }
    });
}
/// How their work went, by who wrote it, with which model, and what kind it was.
fn marks(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let (all, names) =
        c.e.see(|r| (r.marks(), r.staff().iter().map(|x| (x.id.clone(), x.name.clone())).collect::<Vec<_>>()));
    s.fold("staff-marks", l.t("How their work went", "كيف كان شغلهم"), false, |s| {
        if all.is_empty() {
            s.row(
                "ring",
                l.t("Nothing to count yet", "ما فيه شيء نعدّه بعد"),
                l.t("It is counted from work that another member reviewed.", "ينعد من الشغل اللي راجعه عضو ثانٍ."),
            );
            return;
        }
        s.dim(l.t(
            "Counted from your projects, only what another member reviewed. A model is named as its program reports it.",
            "معدود من مشاريعك، وفقط ما راجعه عضو ثانٍ. واسم الموديل كما يبلّغه برنامجه.",
        ));
        for m in all.iter().take(40) {
            let by = m.by.map_or("", |w| c.name(w.id()));
            let staff = m.staff.as_ref().and_then(|id| names.iter().find(|n| n.0 == *id)).map(|n| n.1.as_str());
            let who = staff.map_or(by.to_string(), |n| say!(l, "{n}, with {by}’s mind", "{n} بعقل {by}"));
            let kind = piece_kind(l, m.kind);
            let (all, first) = (m.all, m.first);
            let mut note = vec![say!(l, "{first} of {all} accepted at the first review", "{first} من {all} انقبلت من أول مراجعة")];
            note.push(if m.model.is_empty() {
                c.t("model not told", "الموديل غير معلن")
            } else {
                format!("\u{2066}{}\u{2069}", m.model)
            });
            if m.timed > 0 {
                let x = span(l, m.ms as f64 / f64::from(m.timed));
                note.push(say!(l, "{x} each", "{x} للواحدة"));
            }
            if m.faults > 0 {
                let n = m.faults;
                note.push(say!(l, "faults found: {n}", "أخطاء انكشفت: {n}"));
            }
            if m.broke > 0 {
                let n = m.broke;
                note.push(say!(l, "tasks whose tests failed: {n}", "مهام فشلت اختباراتها: {n}"));
            }
            note.push(match m.cost {
                Some(x) => crate::pages::usage::money(x),
                None => c.t("cost not told", "التكلفة غير معلنة"),
            });
            if m.good + m.bad > 0 {
                let (a, b) = (m.good, m.bad);
                note.push(say!(l, "you: {a} good, {b} not", "تقييمك: {a} زين، {b} لا"));
            }
            s.row("sum", format!("{who} · {kind}"), note.join(" · "));
        }
    });
}

// ---- writing one ----
fn form(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let id = c.ui.path.get(2).cloned().unwrap_or_default();
    let old = c.e.see(|r| r.one_of(&id).cloned());
    let key = |k: &str| format!("{FORM}{k}");
    s.lead(
        old.as_ref().map_or(c.t("New specialist", "موظف جديد"), |x| x.name.clone()),
        l.t("All of this is told to it before each piece of its work.", "كل هذا ينقال له قبل كل مهمة يشتغلها."),
    );
    s.field(&key("name"), l.t("Name", "الاسم"), l.t("Example: Sara", "مثال: سارة"));
    s.field(
        &key("about"),
        l.t("Specialty", "التخصص"),
        l.t("Example: pages that work on a phone", "مثال: صفحات تشتغل على الجوال"),
    );
    s.field(
        &key("manner"),
        l.t("Character and manner", "الشخصية والأسلوب"),
        l.t("Example: careful, asks for a proof", "مثال: دقيقة، وتطلب دليلاً"),
    );
    s.area(&key("duties"), l.t("Duties, one on each line", "المسؤوليات، كل وحدة في سطر"), "", 3);
    let at = |k: &str| s_text(s, &key(k)).parse::<usize>().unwrap_or(0);
    let (icon, hue) = (at("icon"), at("hue"));
    s.choice(
        &cmd(&["when", &key("icon")]),
        l.t("Its sign", "الأيقونة"),
        "",
        SIGNS.iter().map(|x| l.t(x.1, x.2).into()).collect(),
        icon as i32,
    )
    .look = "list";
    s.choice(&cmd(&["when", &key("hue")]), l.t("Colour", "اللون"), "", home::hue_names(l), hue as i32).look = "list";

    s.head(l.t("Its mind", "عقله"));
    let minds: Vec<String> = Who::MEMBERS.iter().map(|m| m.name().to_string()).collect();
    let by = s_text(s, &key("by")).parse::<usize>().unwrap_or(0).min(2);
    let other = s_text(s, &key("other")).parse::<usize>().unwrap_or(0).min(3);
    s.choice(
        &cmd(&["when", &key("by")]),
        l.t("Works with", "يشتغل بعقل"),
        l.t("Uses his subscription", "ويستخدم اشتراكه"),
        minds.clone(),
        by as i32,
    );
    let mut l2 = vec![c.t("Nobody", "بدون")];
    l2.extend(minds);
    s.choice(
        &cmd(&["when", &key("other")]),
        l.t("When he is out", "وإذا وقف"),
        l.t("Another takes his place at once", "يكمل مكانه واحد ثانٍ على طول"),
        l2,
        other as i32,
    );
    let offers: Vec<String> = c.e.see(|r| {
        r.models.get(&Who::MEMBERS[by]).map(|l| l.iter().map(|m| m.name.clone()).collect()).unwrap_or_default()
    });
    if !offers.is_empty() {
        let mut names = vec![c.t("As usual", "كالمعتاد")];
        names.extend(offers);
        let now = s_text(s, &key("model")).parse::<i32>().unwrap_or(0).min(names.len() as i32 - 1);
        s.choice(&cmd(&["when", &key("model")]), l.t("Model", "الموديل"), "", names, now).look = "list";
    }

    s.head(l.t("What comes to it", "وش يجيه"));
    for k in KINDS {
        let id = key(&format!("k-{k}"));
        let on = s_text(s, &id) == "1";
        s.switch(&cmd(&["flip", &id]), kind_name(l, k), "", on);
    }
    let on = s_text(s, &key("checks")) == "1";
    s.switch(&cmd(&["flip", &key("checks")]), l.t("Reviews the others' work", "يراجع شغل غيره"), "", on);
    s.head(l.t("What it may never do", "وش ممنوع عليه"));
    s.dim(l.t(
        "This only narrows what the project allows, and never adds to it.",
        "هذه تضيّق أذونات المشروع فقط، وما تزيد عليها شيئاً.",
    ));
    for (k, en, ar) in [
        ("no-write", "Write files", "يكتب ملفات"),
        ("no-run", "Run commands", "يشغّل أوامر"),
        ("no-web", "Look things up on the internet", "يبحث في الإنترنت"),
    ] {
        let on = s_text(s, &key(k)) == "1";
        s.switch(&cmd(&["flip", &key(k)]), l.t(en, ar), "", on);
    }
    s.acts([act(l.t("Keep it", "احفظه"), cmd(&["st-save", &id])).go(), go(l.t("Cancel", "إلغاء"), "staff")]);
}
fn s_text(s: &Sheet, key: &str) -> String {
    s.kept.text(key)
}
/// What is written in the form before he changes anything.
pub fn drafts(r: &Rooms, x: &Staff) -> Vec<(String, String)> {
    let at = |m: Option<Who>| m.and_then(|m| Who::MEMBERS.iter().position(|x| *x == m));
    let model =
        x.by.and_then(|m| r.models.get(&m)).and_then(|l| l.iter().position(|o| Some(&o.id) == x.model.as_ref()));
    let on = |b: bool| if b { "1".to_string() } else { String::new() };
    let mut l = vec![
        ("name", x.name.clone()),
        ("about", x.about.clone()),
        ("manner", x.manner.clone()),
        ("duties", x.duties.join("\n")),
        ("icon", SIGNS.iter().position(|i| i.0 == sign(x)).unwrap_or(0).to_string()),
        ("hue", home::HUES.iter().position(|h| *h == hue(x)).unwrap_or(0).to_string()),
        ("by", at(x.by).unwrap_or(0).to_string()),
        ("other", at(x.other).map_or(0, |i| i + 1).to_string()),
        ("model", model.map_or(0, |i| i + 1).to_string()),
        ("checks", on(x.checks)),
        ("no-write", on(x.never(Op::Write))),
        ("no-run", on(x.never(Op::Commands))),
        ("no-web", on(x.never(Op::Web))),
    ];
    let kinds = KINDS.map(|k| (format!("{FORM}k-{k}"), on(x.kinds.iter().any(|y| y == k))));
    let mut out: Vec<(String, String)> = l.drain(..).map(|(k, v)| (format!("{FORM}{k}"), v)).collect();
    out.extend(kinds);
    out
}
/// The form as he left it.
pub fn written(r: &Rooms, k: &Kept, id: &str) -> Staff {
    let t = |x: &str| k.text(&format!("{FORM}{x}"));
    let n = |x: &str| t(x).parse::<usize>().unwrap_or(0);
    let mut s = r.one_of(id).cloned().unwrap_or_default();
    (s.name, s.about, s.manner) = (t("name"), t("about"), t("manner"));
    s.duties = t("duties").lines().map(String::from).collect();
    s.icon = SIGNS.get(n("icon")).map_or("people", |x| x.0).into();
    s.hue = (*home::HUES.get(n("hue")).unwrap_or(&"")).into();
    s.by = Who::MEMBERS.get(n("by")).copied();
    s.other = n("other").checked_sub(1).and_then(|i| Who::MEMBERS.get(i)).copied();
    let l = s.by.and_then(|m| r.models.get(&m));
    s.model = n("model").checked_sub(1).and_then(|i| l?.get(i)).map(|m| m.id.clone());
    s.kinds = KINDS.iter().filter(|x| t(&format!("k-{x}")) == "1").map(|x| x.to_string()).collect();
    s.checks = t("checks") == "1";
    s.rules.clear();
    for (k, op) in [("no-write", Op::Write), ("no-run", Op::Commands), ("no-web", Op::Web)] {
        if t(k) == "1" {
            s.rules.insert(op, Rule::Never);
        }
    }
    s
}
fn crew(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let id = c.ui.path.get(2).cloned().unwrap_or_default();
    let all = c.e.see(|r| r.staff().to_vec());
    s.lead(
        if id.is_empty() { l.t("New team", "فريق جديد") } else { l.t("The team", "الفريق") },
        l.t("Who is in it, and who leads the plan.", "مين فيه، ومين يقود الخطة."),
    );
    s.field(&format!("{TEAM}name"), l.t("Its name", "اسم الفريق"), "");
    let on = |s: &Sheet, x: &Staff| s.kept.text(&format!("{TEAM}s-{}", x.id)) == "1";
    for x in &all {
        let now = on(s, x);
        s.switch(&cmd(&["flip", &format!("{TEAM}s-{}", x.id)]), x.name.clone(), x.about.clone(), now);
    }
    let mut names = vec![c.t("Whoever has the best record", "صاحب أفضل سجل")];
    names.extend(all.iter().map(|x| x.name.clone()));
    let now = s.kept.text(&format!("{TEAM}lead")).parse().unwrap_or(0);
    s.choice(&cmd(&["when", &format!("{TEAM}lead")]), l.t("Leads", "القائد"), "", names, now).look = "list";
    let mut a = vec![act(l.t("Keep it", "احفظه"), cmd(&["cr-save", &id])).go(), go(l.t("Cancel", "إلغاء"), "staff")];
    if !id.is_empty() {
        a.push(act(l.t("Delete the team", "احذف الفريق"), cmd(&["cr-drop", &id])).risk());
    }
    s.acts(a);
}

// ---- in a project ----
/// Who of them works here, who leads, and how long they talk. In its plan.
pub fn of_project(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let id = c.ui.room.clone();
    let (all, crews, room) = c.e.see(|r| {
        let x = r.get(&id);
        let can = |s: &Staff| x.is_some_and(|x| r.mind(x, s).is_some());
        let all: Vec<(Staff, bool)> = r.staff().iter().map(|s| (s.clone(), can(s))).collect();
        (all, r.set.crews.clone(), x.map(|x| (x.staff.clone(), x.chief.clone(), x.talks, x.looks)))
    });
    let Some((here, chief, talks, looks)) = room else { return };
    s.fold(
        "staff-here",
        l.t("Specialists, leader and rounds", "الموظفون والقائد والجولات"),
        false,
        |s| {
            if all.is_empty() {
                s.row(
                    "people",
                    l.t("No specialists", "ما عندك موظفون"),
                    l.t("The three members share the work.", "الأعضاء الثلاثة يتقاسمون الشغل."),
                )
                .act(go(l.t("Open", "افتحهم"), "staff"));
            }
            for x in &crews {
                s.row("people", x.name.clone(), l.t("In place of who is here now", "بدل الموجودين الآن"))
                    .act(act(l.t("Bring them", "جيبهم"), cmd(&["cr-use", &x.id])));
            }
            for (x, can) in &all {
                let on = here.contains(&x.id);
                let note = if *can {
                    does(l, x)
                } else {
                    {
                        let who = with_mind(l, x);
                        say!(l, "{who}: not in this project", "{who}: مو في هذا المشروع")
                    }
                };
                s.switch(&cmd(&["st-here", &x.id]), x.name.clone(), note, on);
            }
            let (names, now) = leaders(c, &all, &here, chief.as_deref());
            s.choice("chief", l.t("Leads the plan", "يقود الخطة"), "", names, now).look = "list";
            let word = |n: u32, usual: &str| if n == 0 { usual.to_string() } else { n.to_string() };
            let at = |l: &[u32], n: u32| l.iter().position(|x| *x == n).unwrap_or(0) as i32;
            let names = TALKS.map(|n| word(n, l.t("Usual", "المعتاد"))).to_vec();
            s.choice(
                &cmd(&["rounds", "talks"]),
                l.t("Rounds of talk", "جولات النقاش"),
                "",
                names,
                at(&TALKS, talks),
            )
            .look = "list";
            let names = LOOKS.map(|n| word(n, l.t("Usual", "المعتاد"))).to_vec();
            s.choice(
                &cmd(&["rounds", "looks"]),
                l.t("Tries for a piece", "محاولات المهمة"),
                "",
                names,
                at(&LOOKS, looks),
            )
            .look = "list";
        s.dim(l.t(
            "When the talk reaches its last round, the lead decides by the proof. When a piece uses up its tries, they ask you.",
            "إذا وصل النقاش لآخر جولة يحسم القائد بالدليل. وإذا خلصت محاولات المهمة يسألونك.",
        ));
        },
    );
    s.row(
        "talk",
        l.t("Call a meeting", "اعقد اجتماعاً"),
        l.t("They talk and write minutes. No file changes.", "يتكلمون ويكتبون محضراً. ما يتغير أي ملف."),
    )
    .act(act(l.t("Open", "افتحه"), "meet-open"));
}
/// Who may lead: nobody named, the members of the project, then the specialists in it.
pub fn chiefs(c: &Ctx, here: &[String]) -> Vec<String> {
    let mut l = vec![String::new()];
    l.extend(c.team().iter().map(|m| m.to_string()));
    l.extend(here.iter().cloned());
    l
}
fn leaders(c: &Ctx, all: &[(Staff, bool)], here: &[String], chief: Option<&str>) -> (Vec<String>, i32) {
    let l = chiefs(c, here);
    let name = |id: &String| {
        if id.is_empty() {
            return c.t("Whoever has the best record", "صاحب أفضل سجل");
        }
        all.iter().find(|x| x.0.id == *id).map_or_else(|| c.name(id).to_string(), |x| x.0.name.clone())
    };
    let now = l.iter().position(|x| Some(x.as_str()) == chief).unwrap_or(0) as i32;
    (l.iter().map(name).collect(), now)
}
/// Who a piece can be given to, beside the members: his specialists who write.
pub fn writers(c: &Ctx) -> Vec<(String, String)> {
    let id = &c.ui.room;
    c.e.see(|r| {
        let Some(room) = r.get(id) else { return vec![] };
        let can = |s: &&Staff| !s.never(Op::Write) && r.mind(room, s).is_some();
        r.staff().iter().filter(can).map(|s| (s.id.clone(), s.name.clone())).collect()
    })
}
pub fn name_of(c: &Ctx, id: &str) -> Option<String> {
    c.e.see(|r| r.one_of(id).map(|s| s.name.clone()))
}

// ---- a meeting ----
/// Those who can sit in it: the members, then the specialists whose mind is in the project.
pub fn seats(r: &Rooms, room: &str) -> Vec<(String, String, String)> {
    let Some(x) = r.get(room) else { return vec![] };
    let mut l: Vec<(String, String, String)> =
        x.team.iter().map(|m| (m.id().to_string(), m.name().to_string(), String::new())).collect();
    let can = r.staff().iter().filter(|s| r.mind(x, s).is_some());
    l.extend(can.map(|s| (s.id.clone(), s.name.clone(), s.about.clone())));
    l
}
pub fn meet(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let t = |s: &Sheet, k: &str| s.kept.text(&format!("{MEET}{k}"));
    let rival = t(s, "kind") == "1";
    s.lead(
        l.t("Call a meeting", "اعقد اجتماعاً"),
        if rival {
            l.t(
                "Each answers alone and sees nobody. You compare, then choose one or have them made into one.",
                "كل واحد يجاوب وحده وما يشوف غيره. تقارن أنت، ثم تختار واحدة أو يدمجونها.",
            )
        } else {
            l.t(
                "They talk about one question and write its minutes. No file changes.",
                "يتكلمون في موضوع واحد ويكتبون محضره. ما يتغير أي ملف.",
            )
        },
    );
    s.choice(
        &cmd(&["when", &format!("{MEET}kind")]),
        "",
        "",
        vec![c.t("A meeting", "اجتماع"), c.t("Separate answers", "إجابات مستقلة")],
        i32::from(rival),
    );
    s.area(
        &format!("{MEET}topic"),
        if rival { l.t("The question", "السؤال") } else { l.t("What is it about?", "وش موضوعه؟") },
        l.t("Example: do we launch now, or after the test?", "مثال: نطلق الآن، أو بعد الاختبار؟"),
        3,
    );
    s.head(l.t("Who attends?", "مين يحضر؟"));
    let all = c.e.see(|r| seats(r, &c.ui.room));
    let mut n = 0;
    for (id, name, about) in &all {
        let on = t(s, &format!("s-{id}")) == "1";
        n += u32::from(on);
        s.switch(&cmd(&["flip", &format!("{MEET}s-{id}")]), name.clone(), about.clone(), on);
    }
    if all.len() < 2 {
        s.row(
            "ring",
            l.t("One is alone here", "ما فيه إلا واحد"),
            l.t("Add a specialist, or another member to the project.", "أضف موظفاً، أو عضواً ثانياً للمشروع."),
        )
        .act(go(l.t("Specialists", "الموظفون"), "staff"));
    }
    if rival {
        let on = t(s, "names") != "1";
        s.switch(
            &cmd(&["flip", &format!("{MEET}names")]),
            l.t("Hide the names until I choose", "أخفِ الأسماء لين أختار"),
            l.t("So you judge the answer and not its writer", "علشان تحكم على الإجابة لا على كاتبها"),
            on,
        );
    } else {
        let now = t(s, "rounds").parse().unwrap_or(1);
        s.choice(
            &cmd(&["when", &format!("{MEET}rounds")]),
            l.t("Rounds", "كم جولة؟"),
            l.t("They stop there even if they disagree", "يوقفون عندها حتى لو ما اتفقوا"),
            ROUNDS.map(|n| n.to_string()).to_vec(),
            now,
        );
    }
    // each of them speaks once in a round, and one writes the end
    let rounds = if rival { 1 } else { ROUNDS[t(s, "rounds").parse::<usize>().unwrap_or(1).min(3)] };
    let most = crate::pages::usage::asks(l, n * rounds + u32::from(!rival));
    s.dim(&if n < 2 {
        c.t("Choose two at least.", "اختر اثنين على الأقل.")
    } else {
        say!(l, "At most {most} from their usage.", "بحد أقصى {most} من حصصهم.")
    });
    let mut go_ =
        act(if rival { l.t("Ask them", "اسألهم") } else { l.t("Begin the meeting", "ابدأ الاجتماع") }, "meet-start")
            .icon("play");
    if n > 1 {
        go_ = go_.go();
    }
    s.acts([go_, act(l.t("Cancel", "إلغاء"), cmd(&["room", &c.ui.room]))]);
}
/// A meeting in the plan's place: who sits there, what was said so far, and what came of it. True when the task is one.
pub fn table(s: &mut Sheet, c: &Ctx, t: &Value) -> bool {
    let (l, m) = (c.l, t.at("meet"));
    if !m.is_object() {
        return false;
    }
    let (seats, lines) = (m.l("seats"), m.l("lines"));
    let name = |i: usize| seats.get(i).map_or(String::new(), |x| x.s("name").to_string());
    let at = |x: &Value| x.n("seat") as usize;
    let facts = strs(m.l("facts"));
    let rival = m.b("rival");
    s.lead(
        if rival {
            l.t("Separate answers", "إجابات مستقلة")
        } else {
            l.t("The meeting", "الاجتماع")
        },
        brief(t.s("text"), 200),
    );
    if !facts.is_empty() {
        s.card("you", |s| {
            s.row(
                "warn",
                l.t("The project's tests failed", "اختبارات المشروع فشلت"),
                l.t("What was tried comes before any vote.", "النتيجة المجرّبة تتقدم على أي تصويت."),
            );
            plain(s, &facts, "bad");
        });
    }
    if rival {
        rivals(s, c, t, m);
    } else {
        let n = m.at("minutes");
        if n.is_object() {
            result(s, c, n, !facts.is_empty());
        }
        let last = lines.iter().map(|x| x.n("round") as u32).max().unwrap_or(0);
        let all = m.n("rounds") as u32;
        s.head(if last == 0 {
            c.t("Who attends", "الحضور")
        } else {
            say!(l, "Round {last} of {all}", "الجولة {last} من {all}")
        });
        for (i, x) in seats.iter().enumerate() {
            let said = lines.iter().rev().find(|y| at(y) == i);
            let (word, tone) = match said {
                Some(y) if y.b("lost") => (l.t("Did not come", "ما حضر"), ""),
                Some(y) => match y.at("ok").as_bool() {
                    Some(true) => (l.t("Agrees", "موافق"), "good"),
                    Some(false) => (l.t("Objects", "معترض"), "you"),
                    None => (l.t("Spoke", "قال رأيه"), ""),
                },
                None => ("", ""),
            };
            let text = said.map_or(String::new(), |y| brief(y.s("text"), 140));
            let mind = said.map_or("", |y| y.s("by"));
            let mind = if mind.is_empty() { x.s("by") } else { mind };
            let r = s.row("people", name(i), text);
            if !mind.is_empty() {
                r.who(mind, "idle");
            }
            r.side(word, tone);
        }
    }
    liked(s, c, t);
    true
}
fn result(s: &mut Sheet, c: &Ctx, n: &Value, failed: bool) {
    let l = c.l;
    let (yes, no) = (n.n("yes") as u32, n.n("no") as u32);
    let votes = say!(l, "{yes} agree, {no} object", "{yes} موافق، {no} معترض");
    if n.b("decided") {
        s.row("ok", n.s("decided"), l.t("The decision", "القرار")).side(votes, "");
    } else {
        s.row(
            "dot",
            votes,
            l.t("The summary is in the talk, in its writer's words.", "الخلاصة في المحادثة بكلام كاتبها."),
        );
    }
    if failed && yes > no {
        s.row(
            "warn",
            l.t("Most agree, and a test still fails", "أغلبهم موافق، وفيه اختبار فاشل"),
            l.t("Repair it before you carry this out.", "أصلحه قبل ما تنفّذ القرار."),
        );
    }
    for (k, en, ar, icon) in [
        ("proofs", "What it stands on", "الدليل", "dot"),
        ("apart", "Where they differ", "الخلاف", "you"),
        ("risks", "The risks", "المخاطر", "warn"),
    ] {
        let x = strs(n.l(k));
        if !x.is_empty() {
            s.head(l.t(en, ar));
            plain(s, &x, icon);
        }
    }
}
fn letter(l: Lang, i: usize) -> String {
    let c = l.t("ABCDEFGH", "أبجدهوزح").chars().nth(i).unwrap_or('؟');
    say!(l, "Answer {c}", "الإجابة {c}")
}
fn rivals(s: &mut Sheet, c: &Ctx, t: &Value, m: &Value) {
    let l = c.l;
    let (seats, lines) = (m.l("seats"), m.l("lines"));
    let got = lines.iter().filter(|x| !x.b("lost")).count();
    let hidden = m.b("blind") && !m.b("shown");
    let choose = t.s("status") == "approve";
    let order = m.l("order");
    if order.is_empty() {
        let all = seats.len();
        s.row(
            "clock",
            say!(l, "{got} of {all} have answered", "وصلت {got} من {all} إجابات"),
            l.t("They show together when all of them are in.", "تطلع كلها مع بعض لما تكتمل."),
        );
        return;
    }
    if choose {
        s.dim(if hidden {
            l.t(
                "Read them, then press the one you find best. The names show after you choose.",
                "اقرأها، ثم اضغط الأفضل عندك. تظهر الأسماء بعد ما تختار.",
            )
        } else {
            l.t("Read them, then press the one you find best.", "اقرأها، ثم اضغط الأفضل عندك.")
        });
    }
    for (i, seat) in order.iter().filter_map(Value::as_u64).enumerate() {
        let Some(x) = lines.iter().find(|x| x.n("seat") as u64 == seat) else { continue };
        let name = seats.get(seat as usize).map_or("", |x| x.s("name"));
        let won = m.at("pick").as_u64() == Some(seat);
        s.card(if won { "you" } else { "" }, |s| {
            let r = s.row(if won { "ok" } else { "dot" }, letter(l, i), if hidden { "" } else { name });
            if won {
                r.side(l.t("Your choice", "اختيارك"), "good");
            }
            crate::md::write(s, x.s("text"), c.dark);
            if choose {
                s.acts([act(l.t("This one is best", "هذه الأفضل"), cmd(&["meet-pick", t.s("id"), &seat.to_string()]))
                    .icon("ok")]);
            }
        });
    }
    if choose {
        let mut a = vec![act(l.t("Make one of them all", "ادمجوها في وحدة"), cmd(&["meet-pick", t.s("id"), "all"]))];
        if hidden {
            a.push(act(l.t("Show the names", "اكشف الأسماء"), cmd(&["meet-show", t.s("id")])).icon("eye"));
        }
        s.acts(a);
    }
}
/// Was it good? It goes into the record of whoever worked on it.
pub fn liked(s: &mut Sheet, c: &Ctx, t: &Value) {
    let l = c.l;
    if !["done", "attention"].contains(&t.s("status")) {
        return;
    }
    let now = match t.at("liked").as_bool() {
        Some(true) => 0,
        Some(false) => 1,
        None => -1,
    };
    s.choice(
        &cmd(&["like", t.s("id")]),
        l.t("How was it?", "كيف كانت؟"),
        l.t("It goes into their record", "تدخل في سجلهم"),
        vec![c.t("Good", "زينة"), c.t("Not good", "مو زينة")],
        now,
    );
}
/// Is this turn an answer written apart from the others, and still hidden?
pub fn apart(c: &Ctx, q: &Value) -> bool {
    let t = c.room().l("tasks").iter().find(|t| t.s("id") == q.s("task"));
    let m = t.map(|t| t.at("meet")).filter(|m| m.b("rival") && !m.b("shown"));
    m.is_some() && !q.at("seat").is_null()
}
/// The minutes of every meeting of this project, the last first.
fn over(t: &Value) -> bool {
    let m = t.at("meet");
    m.is_object() && if m.b("rival") { t.s("status") == "done" } else { m.at("minutes").is_object() }
}
pub fn kept(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let all: Vec<&Value> = c.room().l("tasks").iter().rev().filter(|t| over(t)).collect();
    if all.is_empty() {
        return;
    }
    s.head(l.t("Meetings", "الاجتماعات"));
    for (i, t) in all.into_iter().enumerate() {
        let m = t.at("meet");
        let who: Vec<&str> = m.l("seats").iter().map(|x| x.s("name")).collect();
        s.fold_with(&format!("meet-{}", t.s("id")), brief(t.s("text"), 90), who.join(l.t(", ", "، ")), i == 0, |s| {
            if !m.b("rival") {
                return result(s, c, m.at("minutes"), !m.l("facts").is_empty());
            }
            // answers written apart have a choice and no votes
            let took = m.at("pick").as_u64().and_then(|n| m.l("seats").get(n as usize));
            match took {
                Some(x) => s.row("ok", x.s("name"), l.t("You chose this answer", "اخترت إجابته")),
                None => s.row(
                    "ok",
                    l.t("One answer made of them", "إجابة واحدة منها كلها"),
                    l.t("It is in the talk.", "تلقاها في المحادثة."),
                ),
            };
        });
    }
}
