//! A project handed over whole: what he chooses before it begins, how far it is, and what he receives with its evidence.
//! What was not tried is never shown as tried, and what waits for him says so whatever he chose.
use super::*;
use crate::pages::usage::{asks, guessed, money};
use batriq_core::clock::worked;
use batriq_core::drive::{self, Drive, KINDS, LEVELS, LOOKS, Line, Orders, SAYS, SMALL};
use batriq_core::model::{Goal, GoalState, Task, TaskState};
use batriq_core::words::brief;

/// Where his words are kept.
pub const TEXT: &str = "drive-text";
pub const PART: &str = "drive-part";
pub const LIKE: &str = "drive-like";
pub const AVOID: &str = "drive-avoid";
pub const LOGO: &str = "drive-logo";
pub const NAME: &str = "drive-name";
pub const MINUTES: [i64; 5] = [0, 30, 60, 180, 480];
pub const ASKS: [u32; 6] = [0, 12, 24, 40, 80, 150];
pub const COST: [f64; 5] = [0.0, 1.0, 5.0, 10.0, 25.0];
pub const ROUNDS: [u32; 5] = [0, 1, 2, 4, 8];

/// What he is choosing. It is gone when he opens another project.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Driving {
    pub room: String,
    pub orders: Orders,
    /// The one whose choices he is changing.
    pub task: Option<String>,
    /// He is giving these choices a name.
    pub naming: bool,
}
pub fn own_key(task: &str, open: &str) -> String {
    format!("own-drive-{task}-{open}")
}
fn level(l: Lang, k: &str) -> (&'static str, &'static str) {
    match k {
        "draft" => (
            l.t("Quick draft", "نموذج سريع"),
            l.t(
                "The main path works from end to end. Rare cases and polish are left out, and they name what they left.",
                "المسار الأساسي يعمل من أوله لآخره. بدون الحالات النادرة والتلميع، ويقولون لك وش تركوا.",
            ),
        ),
        "pro" => (
            l.t("Professional", "احترافي"),
            l.t(
                "Every path with wrong, long and empty input, considered details, and tests for what matters.",
                "كل المسارات مع مدخلات خاطئة وطويلة وفارغة، وتفاصيل مدروسة، واختبارات للمهم.",
            ),
        ),
        "final" => (
            l.t("Final product", "منتج نهائي"),
            l.t(
                "Every screen, state, size and language it needs, easy for everyone to use, with its papers. It does not widen your request, and gives them no new permission.",
                "كل شاشة وحالة ومقاس ولغة يحتاجها، وسهل على الجميع، ومعه مستنداته. ما يوسّع طلبك ولا يعطيهم إذناً جديداً.",
            ),
        ),
        _ => (
            l.t("Whole", "متكامل"),
            l.t("Every path and its states, reviewed. No extra polish.", "كل المسارات وحالاتها، مع مراجعة. بدون تلميع زائد."),
        ),
    }
}
fn look(l: Lang, k: &str) -> (&'static str, &'static str) {
    match k {
        "plain" => (
            l.t("Plain", "بسيط"),
            l.t("Clear, with room to breathe. No decoration.", "واضح ومساحاته مريحة. بدون زخرفة."),
        ),
        "lux" => (
            l.t("Bespoke", "فاخر"),
            l.t("A character of its own in type, colour and motion.", "شخصية خاصة فيه بالخط واللون والحركة."),
        ),
        "own" => (
            l.t("My identity", "هويتي"),
            l.t(
                "They follow what the project already has, and invent nothing.",
                "يتبعون الموجود في المشروع، وما يخترعون هوية.",
            ),
        ),
        _ => (
            l.t("Professional", "احترافي"),
            l.t("Colours, type and space thought out for this project.", "ألوان وخطوط ومسافات مدروسة لهذا المشروع."),
        ),
    }
}
fn say(l: Lang, k: &str) -> (&'static str, &'static str) {
    match k {
        "each" => (
            l.t("Before each stage", "قبل كل مرحلة"),
            l.t("They stop before the plan, the building and the trying.", "يوقفون قبل الخطة، وقبل البناء، وقبل التجربة."),
        ),
        "gone" => (
            l.t("Go on without me", "كمّلوا بدوني"),
            l.t(
                "They go on within what you chose, and keep what needs you for when you are back. Being away is not a yes.",
                "يكملون داخل اللي اخترته، ويجمعون لك اللي يحتاجك. وغيابك مو موافقة.",
            ),
        ),
        _ => (
            l.t("Only what matters", "المهم فقط"),
            l.t("They assume the small things and tell you, and ask about the rest.", "يفترضون التفاصيل الصغيرة ويقولون لك، ويسألون عن المهم."),
        ),
    }
}
fn kind(l: Lang, k: &str) -> &'static str {
    match k {
        "app" => l.t("an app or a site", "تطبيق أو موقع"),
        "api" => l.t("a library or an API", "مكتبة أو API"),
        "cli" => l.t("a command-line tool", "أداة سطر أوامر"),
        "data" => l.t("data or automation", "بيانات أو أتمتة"),
        "game" => l.t("a game", "لعبة"),
        "paper" => l.t("a report or a document", "تقرير أو مستند"),
        "design" => l.t("a design", "تصميم"),
        _ => l.t("something else", "شيء آخر"),
    }
}
fn stage(l: Lang, n: usize) -> &'static str {
    [
        l.t("understanding it", "الفهم"),
        l.t("the plan", "الخطة"),
        l.t("building", "البناء"),
        l.t("trying and reviewing", "التجربة والمراجعة"),
        l.t("the hand-over", "التسليم"),
    ][n.min(4)]
}
fn at<T: PartialEq>(l: &[T], x: &T) -> i32 {
    l.iter().position(|y| y == x).unwrap_or(0) as i32
}
/// The steps of a walk as a person would say them. The engine keeps them in Arabic.
fn steps(l: Lang, all: &[drive::Move]) -> String {
    if l == Lang::Ar {
        return drive::steps(all);
    }
    let one = |m: &drive::Move| {
        let (on, with) = (&m.on, &m.with);
        let v = if with.is_empty() { on } else { with };
        match m.act.as_str() {
            "fill" => format!("write “{with}” in “{on}”"),
            "press" => format!("press “{on}”"),
            "pick" => format!("choose “{with}” in “{on}”"),
            "key" => format!("key {v}"),
            "see" => format!("“{v}” shows"),
            "not" => format!("“{v}” does not show"),
            "reopen" => "open it again".into(),
            "open" => format!("open {v}"),
            "wait" => "wait a little".into(),
            "run" => format!("run {on} {with}").trim().to_string(),
            "serve" => format!("start the service {on} {with}").trim().to_string(),
            "ask" => format!("ask it {on} {with}").trim().to_string(),
            "code" if v.len() == 3 => format!("answer code {v}"),
            "code" => format!("exit code {v}"),
            "says" => format!("it writes “{v}”"),
            "quiet" => format!("it does not write “{v}”"),
            "write" => format!("a trial file {on}"),
            "twice" => "run it again, with the same result".into(),
            "same" if on.is_empty() => "the answer is as expected".into(),
            "same" => format!("{on} is as expected"),
            "file" => format!("{on} is there"),
            "has" => format!("“{with}” is in {on}"),
            "order" => format!("the headings of {on} are in order"),
            "pdf" => format!("{on} is exported to PDF"),
            x => x.to_string(),
        }
    };
    all.iter().map(one).collect::<Vec<_>>().join(" → ")
}
/// Why a line is not proven, in his language. It begins with the thing it stopped at.
fn why(l: Lang, s: &str) -> String {
    if l == Lang::En
        && let Some((on, w)) = s.strip_prefix("عند «").and_then(|x| x.split_once("»: "))
    {
        return format!("At “{on}”: {}", said(l, w));
    }
    if l == Lang::En
        && let Some(o) = s.strip_prefix("ينتظر قرارك: ")
    {
        return format!("Waits for your decision: {o}");
    }
    said(l, s)
}

// ---- before it begins ----
pub fn kinds_of(o: &Orders, text: &str) -> Vec<String> {
    if o.kind.is_empty() { drive::guess(text) } else { vec![o.kind.clone()] }
}
fn choices(s: &mut Sheet, c: &Ctx, o: &Orders, kinds: &[String]) {
    let l = c.l;
    s.choice(
        "drive-level",
        l.t("How far", "مستوى التنفيذ"),
        level(l, &o.level).1,
        LEVELS.map(|k| level(l, k).0.into()).to_vec(),
        at(&LEVELS, &o.level.as_str()),
    );
    if drive::visual(kinds) {
        let now = if o.look.is_empty() { "pro" } else { &o.look };
        s.choice(
            "drive-look",
            l.t("The look", "التصميم"),
            look(l, now).1,
            LOOKS.map(|k| look(l, k).0.into()).to_vec(),
            at(&LOOKS, &now),
        );
    }
    if drive::visual(kinds) {
        s.switch(
            "drive-ways",
            l.t("Three designs to choose from", "ثلاثة تصاميم تختار منها"),
            if o.say == "gone" {
                l.t(
                    "Before anything is built. You are away, so they choose and tell you why. It needs a member who draws.",
                    "قبل ما يبنون أي شيء. وأنت بعيد يختارون هم ويقولون لك السبب. تحتاج عضواً يرسم.",
                )
            } else {
                l.t(
                    "Before anything is built, and it waits for your choice. It needs a member who draws.",
                    "قبل ما يبنون أي شيء، وينتظرون اختيارك. تحتاج عضواً يرسم.",
                )
            },
            o.ways,
        );
    }
    s.choice(
        "drive-say",
        l.t("When they come back to you", "متى يرجعون لك"),
        say(l, &o.say).1,
        SAYS.map(|k| say(l, k).0.into()).to_vec(),
        at(&SAYS, &o.say.as_str()),
    );
    let programs = kinds.is_empty() || kinds.iter().any(|k| ["cli", "api", "data", "other"].contains(&k.as_str()));
    if programs || o.run {
        s.switch(
            "drive-run",
            l.t("They may run the programs they write", "يشغّلون البرامج اللي يكتبونها"),
            l.t(
                "To see that they work: on a copy, for this task only. It is not walled off from the computer. Without it these lines stay untried.",
                "علشان يتأكدون إنها تعمل: على نسخة، ولهذه المهمة فقط. لكنها غير معزولة عن الجهاز. وبدونها تبقى بنودها بلا تجربة.",
            ),
            o.run,
        );
    }
    s.fold_with(
        "drive-more-open",
        l.t("More choices", "تفاصيل أكثر"),
        l.t("Limits, pictures, tests, the reviewer", "السقوف، الصور، الاختبارات، المراجع"),
        false,
        |s| more(s, l, o, drive::visual(kinds)),
    );
}
fn more(s: &mut Sheet, l: Lang, o: &Orders, visual: bool) {
    let none = || l.t("None", "بدون").to_string();
    s.head(l.t("Limits", "السقوف"));
    s.choice(
        "drive-minutes",
        l.t("Time", "الوقت"),
        "",
        MINUTES.map(|m| if m == 0 { none() } else { span(l, m as f64 * 60_000.0) }).to_vec(),
        at(&MINUTES, &o.minutes),
    );
    let small = (1..=SMALL).contains(&o.asks);
    let note = if small {
        l.t(
            "With so few, one member speaks before the plan and one reviews. Part of it is kept for the review and the report.",
            "بهذا العدد يتكلم واحد قبل الخطة ويراجع واحد. وجزء منه محجوز للمراجعة والتقرير.",
        )
    } else {
        l.t("Part of it is kept for the review and the report.", "جزء منه محجوز للمراجعة والتقرير.")
    };
    s.choice(
        "drive-asks",
        l.t("Requests to the members", "الطلبات للأعضاء"),
        note,
        ASKS.map(|n| if n == 0 { none() } else { n.to_string() }).to_vec(),
        at(&ASKS, &o.asks),
    );
    s.choice(
        "drive-cost",
        l.t("Cost", "التكلفة"),
        l.t(
            "Counts only what a service reports. Your accounts report none.",
            "ينحسب فقط اللي تعلنه الخدمة. وحساباتك ما تعلن تكلفة.",
        ),
        COST.map(|n| if n == 0.0 { none() } else { money(n) }).to_vec(),
        COST.iter().position(|x| (x - o.cost).abs() < 0.001).unwrap_or(0) as i32,
    );
    s.choice(
        "drive-rounds",
        l.t("Rounds of mending", "جولات الإصلاح"),
        "",
        ROUNDS.map(|n| if n == 0 { l.t("By the level", "حسب المستوى").into() } else { n.to_string() }).to_vec(),
        at(&ROUNDS, &o.rounds),
    );
    s.head(l.t("What they do besides", "وش يسوّون معها"));
    s.dim(l.t(
        "Turning one off takes nothing from your safety, and it is never told as checked.",
        "إقفال أي واحد ما ينقص من الأمان، وما نقول عنه إنه تحقق.",
    ));
    let all = [
        (
            "details",
            false,
            l.t("Add the small things it needs", "يضيفون التفاصيل اللي يحتاجها"),
            l.t("Each with its reason", "كل واحد مع سببه"),
        ),
        ("identity", true, l.t("A name and an identity, when there is none", "اسم وهوية إذا ما كانت موجودة"), ""),
        ("assets", true, l.t("Pictures and icons", "الصور والأيقونات"), ""),
        ("cover", false, l.t("All the screens and paths", "كل الشاشات والمسارات"), ""),
        ("visual", true, l.t("Look at the pages after building", "يفحصون شكل الصفحات بعد البناء"), ""),
        ("tests", false, l.t("Tests", "الاختبارات"), ""),
        ("improve", false, l.t("Mend what fails by themselves", "يصلحون اللي يفشل وحدهم"), ""),
        ("reviewer", false, l.t("A reviewer who did not write it", "مراجع غير الكاتب"), ""),
        ("ship", false, l.t("README and what a hand-over needs", "README وما يحتاجه التسليم"), ""),
    ];
    for (k, _, name, note) in all.into_iter().filter(|x| visual || !x.1) {
        s.switch(&cmd(&["drive-sw", k]), name, note, o.on(k));
    }
    if visual {
        s.head(l.t("The look you want", "الشكل اللي تبيه"));
        s.field(
            LIKE,
            l.t("You like", "يعجبك"),
            l.t("Example: quiet, like a paper notebook", "مثال: هادئ، يشبه دفتر ورق"),
        );
        s.field(AVOID, l.t("You do not want", "ما تبيه"), l.t("Example: no gradients", "مثال: بدون تدرجات ألوان"));
        s.field(
            LOGO,
            l.t("Your logo and references", "شعارك ومراجعك"),
            l.t("The name of a file in the project, or in words", "اسم ملف في المشروع، أو وصف"),
        );
    }
}
fn presets(s: &mut Sheet, c: &Ctx, x: &Driving) {
    let l = c.l;
    let mine = c.e.see(|e| e.presets().to_vec());
    if !mine.is_empty() {
        s.fold("drive-presets", l.t("Your saved choices", "اختياراتك المحفوظة"), false, |s| {
            for p in &mine {
                let o = &p.orders;
                let note = [level(l, &o.level).0, say(l, &o.say).0].join(" · ");
                s.row("list", p.name.clone(), note)
                    .act(act(l.t("Use it", "استخدمه"), cmd(&["drive-use", &p.id])))
                    .menu(act(l.t("Delete it", "احذفه"), cmd(&["drive-drop", &p.id])).risk());
            }
        });
    }
    if x.naming {
        s.field(
            NAME,
            l.t("A name for these choices", "اسم لهذه الاختيارات"),
            l.t("Example: quick trials", "مثال: التجارب السريعة"),
        );
        s.acts([act(l.t("Keep it", "احفظه"), "drive-keep").go(), act(l.t("Cancel", "إلغاء"), "drive-name")]);
    }
}
fn before(s: &mut Sheet, c: &Ctx, fresh: bool) {
    let l = c.l;
    let mut x = c.ui.drive.clone();
    if x.orders.level.is_empty() {
        x.orders = Orders::fresh();
    }
    let o = &x.orders;
    let text = s.kept.text(TEXT);
    let kinds = kinds_of(o, &text);
    s.lead(
        l.t("Hand it over", "سلّمهم المشروع"),
        l.t(
            "One sentence is enough. The rest they ask, or assume and tell you.",
            "جملة تكفي. والباقي يسألون عنه، أو يفترضونه ويقولون لك.",
        ),
    );
    s.area(
        TEXT,
        l.t("What do you want?", "وش تبيهم يسوّون؟"),
        l.t(
            "Example: an appointments app for a salon, never two bookings at one time",
            "مثال: تطبيق مواعيد لصالون، وما ينحجز الوقت مرتين",
        ),
        3,
    );
    if fresh {
        if let Some(f) = &c.ui.start.folder {
            s.row(
                "folder",
                say!(l, "In {}", "في {}", f.display()),
                l.t("They look at what is there first, and keep to it.", "ينظرون للموجود أول، ويمشون عليه."),
            );
        }
        if c.ui.start.file.is_some() {
            s.row("image", l.t("With the picture you attached", "مع الصورة اللي أرفقتها"), "");
        }
    } else {
        s.field(
            PART,
            l.t("Only a part of it?", "جزء منه فقط؟"),
            l.t("Leave it empty for the whole project", "اتركه فاضي إذا تبي المشروع كله"),
        );
        s.row(
            "folder",
            l.t("They look at what is there first", "ينظرون للموجود أول"),
            l.t(
                "They keep to its technology and its look, and do not begin again from nothing.",
                "يمشون على تقنيته وشكله، وما يبدؤون من الصفر.",
            ),
        );
    }
    choices(s, c, o, &kinds);
    s.head(l.t("Before it begins", "قبل ما نبدأ"));
    let names: Vec<String> = [l.t("From my words", "من كلامي").to_string()]
        .into_iter()
        .chain(KINDS.map(|k| kind(l, k).to_string()))
        .collect();
    let from = match (o.kind.is_empty(), kinds.is_empty()) {
        (true, true) => l
            .t(
                "Not clear from your words yet. They settle it when they read them.",
                "ما اتضح من كلامك بعد. يحددونه لما يقرؤونه.",
            )
            .to_string(),
        (true, false) => {
            let k = kinds.iter().map(|k| kind(l, k)).collect::<Vec<_>>().join(" + ");
            say!(l, "From your words: {k}", "عرفناه من كلامك: {k}")
        }
        _ => l.t("As you chose.", "مثل ما اخترت.").to_string(),
    };
    let now = if o.kind.is_empty() { 0 } else { at(&KINDS, &o.kind.as_str()) + 1 };
    s.choice("drive-kind", l.t("What it is", "وش هو"), from, names, now);
    match c.e.see(|r| r.expects(o.pace(), "")) {
        Some(g) => guessed(s, l, &g, false),
        None => {
            s.row(
                "clock",
                l.t("How long it takes is not known yet", "المدة غير معروفة بعد"),
                l.t(
                    "There are too few finished tasks like it to say. Nothing is guessed.",
                    "ما عندك مهام مكتملة مثلها تكفي للتقدير، وما نخمّن.",
                ),
            );
        }
    }
    must(s, l);
    presets(s, c, &x);
    let trouble = if fresh { home::cannot_begin(c) } else { String::new() };
    if !trouble.is_empty() {
        s.row("bad", trouble, "");
    }
    let mut a = vec![act(l.t("Hand it over", "سلّمهم"), if fresh { "drive-new-go" } else { "drive-go" }).go()];
    if !x.naming {
        a.push(act(l.t("Keep these choices", "احفظ الاختيارات"), "drive-name").icon("save"));
    }
    s.acts(a);
}
fn must(s: &mut Sheet, l: Lang) {
    s.row(
        "you",
        l.t("Waits for you whatever you choose", "ينتظرك مهما اخترت"),
        l.t(
            "Publishing, buying, sending, deleting, real data, accounts, and anything outside your request.",
            "النشر، والشراء، والإرسال، والحذف، والبيانات الحقيقية، والحسابات، وأي شيء خارج طلبك.",
        ),
    );
}

// ---- while they work, and at the end ----
pub fn page(s: &mut Sheet, c: &Ctx) {
    let part = c.ui.path.get(1).map_or("", String::as_str);
    if part == "new" {
        return before(s, c, true);
    }
    let id = c.room().s("id").to_string();
    let t = c.e.see(|e| last(e.get(&id)?, part).cloned());
    let Some((t, d)) = t.and_then(|t| Some((t.clone(), t.drive?))).filter(|_| part != "edit") else {
        return before(s, c, false);
    };
    if c.ui.drive.task.as_ref() == Some(&t.id) && c.ui.drive.room == id {
        return change(s, c, &t, &d);
    }
    if t.status.over() || t.status == TaskState::Attention { ended(s, c, &t, &d) } else { going(s, c, &t, &d) }
}
/// The one he opened, or the last that was handed over.
pub fn last<'a>(r: &'a batriq_core::model::Room, id: &str) -> Option<&'a Task> {
    r.tasks.iter().rev().filter(|t| t.drive.is_some()).find(|t| id.is_empty() || t.id == id)
}
fn change(s: &mut Sheet, c: &Ctx, t: &Task, d: &Drive) {
    let (l, x) = (c.l, &c.ui.drive);
    s.lead(
        l.t("Change your choices", "غيّر اختياراتك"),
        l.t("They hold for what has not begun yet.", "تسري على اللي ما بدؤوا فيه."),
    );
    choices(s, c, &x.orders, if d.kinds.is_empty() { &[] } else { &d.kinds });
    must(s, l);
    s.acts([
        act(l.t("Use them", "اعتمدها"), cmd(&["drive-set", &t.id])).go(),
        act(l.t("Cancel", "إلغاء"), "drive-same"),
    ]);
}
fn decisions(s: &mut Sheet, l: Lang, t: &Task, d: &Drive) {
    if !d.open.iter().any(drive::Open::waits) {
        return;
    }
    s.card("you", |s| {
        for o in d.open.iter().filter(|o| o.waits()) {
            let rest: Vec<String> = d
                .list
                .iter()
                .filter(|x| drive::line_waits(d, x).is_some_and(|y| y.id == o.id))
                .map(|x| x.path.clone())
                .collect();
            let mut note = vec![o.why.clone()];
            if !rest.is_empty() {
                note.push(say!(l, "Rests on it: {}", "يتوقف عليه: {}", rest.join(l.t(", ", "، "))));
            }
            if ["publish", "pay", "send", "account", "delete"].contains(&o.must.as_str()) {
                note.push(
                    l.t(
                        "Your answer is written down only. Nothing is done from here.",
                        "جوابك ينكتب فقط، وما يتنفذ شيء من هنا.",
                    )
                    .into(),
                );
            }
            note.retain(|x| !x.is_empty());
            s.row("you", o.text.clone(), note.join("\n"));
            let key = own_key(&t.id, &o.id);
            let own = s.kept.opened(&key) == Some(true) || o.options.is_empty();
            let mut a: Vec<Act> =
                o.options.iter().map(|p| act(p.clone(), cmd(&["drive-pick", &t.id, &o.id, p]))).collect();
            if !own {
                a.push(act(l.t("Your own answer", "اكتب جوابك"), cmd(&["fold", &key, "on"])).icon("pen"));
            }
            s.acts(a);
            if own {
                s.field(&key, "", l.t("Write your own answer", "اكتب جوابك"));
                s.acts([act(l.t("Use my answer", "اعتمد جوابي"), cmd(&["drive-own", &t.id, &o.id])).go()]);
            }
        }
    });
}
fn doing<'a>(t: &'a Task, x: &Line) -> Vec<&'a Goal> {
    t.goals.iter().filter(|g| g.covers.iter().any(|n| x.covers.contains(n))).collect()
}
/// Who makes it and who looks at it after him.
fn hands(l: Lang, of: &[&Goal]) -> String {
    let mut by: Vec<&str> = of.iter().filter_map(|g| Some(g.by.or(g.member)?.name())).collect();
    let mut eyes: Vec<&str> = of.iter().filter_map(|g| Some(g.checked_by?.name())).collect();
    for x in [&mut by, &mut eyes] {
        x.sort_unstable();
        x.dedup();
    }
    let and = l.t(" and ", " و");
    let a = (!by.is_empty()).then(|| say!(l, "made by {}", "نفّذه {}", by.join(and)));
    let b = (!eyes.is_empty()).then(|| say!(l, "reviewed by {}", "راجعه {}", eyes.join(and)));
    a.into_iter().chain(b).collect::<Vec<_>>().join(" · ")
}
/// How many pages the PDF came to, and its size, as the trial wrote them down.
fn printed(l: Lang, x: &Line) -> String {
    let Some(at) = x.walk.iter().position(|m| m.act == "pdf").and_then(|i| x.seen.get(i)) else { return String::new() };
    let tail = at.rsplit_once('(').map_or("", |x| x.1);
    let n: Vec<&str> = tail.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).collect();
    match n[..] {
        [pages, kb] => say!(l, " ({} pages, {} KB)", " (عدد الصفحات {}، {} ك.ب)", pages, kb),
        _ => String::new(),
    }
}
fn line(s: &mut Sheet, c: &Ctx, t: &Task, d: &Drive, x: &Line, over: bool) {
    let l = c.l;
    let of = doing(t, x);
    let title = if x.role.is_empty() { x.path.clone() } else { format!("{}: {}", x.role, x.path) };
    if let Some(o) = drive::line_waits(d, x) {
        s.row("you", title, say!(l, "Waits for your decision: {}", "ينتظر قرارك: {}", o.text));
        return;
    }
    let (sign, note) = match x.state.as_str() {
        "ok" if x.his => ("ok", l.t("You tried it yourself", "جرّبته أنت بنفسك").to_string()),
        "ok" => ("ok", [steps(l, &x.walk), printed(l, x)].concat()),
        "bad" => (
            "bad",
            format!("{}\n{}", why(l, &x.why), steps(l, &x.walk[..x.seen.len().min(x.walk.len())])).trim().to_string(),
        ),
        "idle" => ("ring", say!(l, "Not tried. {}", "ما انجرّب. {}", why(l, &x.why))),
        _ => {
            let busy = c.k.working();
            let now: Vec<&str> = of
                .iter()
                .filter(|g| busy.iter().any(|q| q.s("goal") == g.id))
                .filter_map(|g| Some(g.by.or(g.member)?.name()))
                .collect();
            let all = !of.is_empty() && of.iter().all(|g| g.done());
            match () {
                () if !now.is_empty() => ("on", say!(l, "{} is on it", "يشتغل عليه {}", now.join(l.t(" and ", " و")))),
                () if of.iter().any(|g| g.status == GoalState::NeedsYou) => {
                    ("you", l.t("Stopped: it needs a look from you", "وقف، ويحتاج نظرك").to_string())
                }
                () if all => (
                    "dot",
                    l.t("Built. It is tried once the rest is ready", "انبنى. ينجرّب أول ما يجهز الباقي").to_string(),
                ),
                _ => ("ring", if x.result.is_empty() { x.input.clone() } else { x.result.clone() }),
            }
        }
    };
    let who = hands(l, &of);
    let note = [note, if ["ok", "bad"].contains(&sign) { who } else { String::new() }]
        .into_iter()
        .filter(|n| !n.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let r = s.row(sign, title, brief(&note, 700));
    if !x.shot.is_empty() {
        r.act(act(l.t("Its picture", "صورته"), cmd(&["open", &x.shot])).icon("image"));
    }
    if over && (x.his || x.state == "idle") {
        let name = if x.his {
            l.t("Take that back", "تراجع")
        } else {
            l.t("I tried it, it works", "جرّبته ويعمل")
        };
        r.act(act(name, cmd(&["drive-vouch", &t.id, &x.id.to_string()])));
    }
}
fn figures(l: Lang, t: &Task, d: &Drive) -> String {
    let ms = worked(t);
    let time =
        if ms < 60_000 { l.t("under a minute", "أقل من دقيقة").to_string() } else { span(l, ms as f64) };
    let n = if d.orders.asks > 0 {
        say!(l, "{} of {}", "{} من {}", t.turns, asks(l, d.orders.asks))
    } else {
        asks(l, t.turns)
    };
    let cost = drive::spent(t).map(money);
    [time, n].into_iter().chain(cost).collect::<Vec<_>>().join(" · ")
}
fn going(s: &mut Sheet, c: &Ctx, t: &Task, d: &Drive) {
    let l = c.l;
    let n = drive::stage(t);
    let head = say!(l, "Stage {} of 5: {}", "المرحلة {} من 5: {}", n + 1, stage(l, n));
    s.lead(brief(&t.text, 90), format!("{head} · {}", figures(l, t, d)));
    let v = c.room().l("tasks").iter().find(|x| x.s("id") == t.id);
    let x = c.k.scene();
    match t.status {
        TaskState::Approve => s.card("you", |s| {
            s.row("you", c.said(&t.why), l.t("You asked to see each stage first.", "طلبت تشوف كل مرحلة قبل ما تبدأ."));
            let mut a = vec![act(l.t("Go on", "كمّلوا"), cmd(&["task", &t.id, "approve"])).go()];
            a.push(act(l.t("In the talk", "في المحادثة"), cmd(&["came", c.room().s("id"), "0"])));
            s.acts(a);
        }),
        TaskState::Paused if drive::used_up(t, d) || !drive::may_build(t, d) => s.card("you", |s| {
            s.row("you", c.said(&t.why), figures(l, t, d));
            more_acts(s, l, t, d);
        }),
        TaskState::Paused => s.card("you", |s| {
            s.row("pause", l.t("They stopped", "متوقفين"), c.said(&t.why));
            s.acts(v.map_or(vec![], |v| council::resume_acts(c, v, &x)));
        }),
        TaskState::Queued => {
            s.row("clock", status(l, "queued"), c.said(&t.why));
        }
        _ => {}
    }
    decisions(s, l, t, d);
    if d.list.is_empty() {
        s.row(
            "on",
            l.t("They are reading your request", "يقرؤون طلبك"),
            l.t("What you receive shows here once they agree on it.", "أول ما يتفقون على اللي تستلمه يطلع هنا."),
        );
    } else {
        s.head(l.t("What you receive", "قائمة التسليم"));
        d.list.iter().for_each(|x| line(s, c, t, d, x, false));
    }
    understood(s, l, t, d);
    let mut a = vec![];
    if t.status == TaskState::Running {
        a.extend(v.map(|v| council::stop_act(c, v)));
    }
    a.push(act(l.t("Change your choices", "غيّر اختياراتك"), cmd(&["drive-edit", &t.id])).icon("gear"));
    a.push(go(l.t("To the talk", "للمحادثة"), "room").icon("talk"));
    s.acts(a);
}
fn more_acts(s: &mut Sheet, l: Lang, t: &Task, d: &Drive) {
    let o = &d.orders;
    let mut a = vec![];
    if o.asks > 0 {
        a.push(act(l.t("20 more requests", "20 طلباً زيادة"), cmd(&["drive-give", &t.id, "20", "0", "0"])).go());
    }
    if o.minutes > 0 {
        a.push(act(l.t("30 more minutes", "30 دقيقة زيادة"), cmd(&["drive-give", &t.id, "0", "30", "0"])));
    }
    if o.cost > 0.0 {
        a.push(act(l.t("$5 more", "5 دولار زيادة"), cmd(&["drive-give", &t.id, "0", "0", "5"])));
    }
    s.acts(a);
}
fn ended(s: &mut Sheet, c: &Ctx, t: &Task, d: &Drive) {
    let (l, r) = (c.l, c.room());
    let busy = !c.idle();
    let v = drive::verdict(t);
    let word = v.as_ref().map_or("short", |v| v.word);
    let left = v.as_ref().map_or(0, |v| v.left.len());
    if t.status == TaskState::Cancelled {
        s.lead(
            l.t("You cancelled it", "ألغيتها"),
            l.t("What was finished stays in the project.", "اللي خلص باقي في المشروع."),
        );
    } else {
        let rest = many(
            l,
            left,
            ("thing is left", "things are left"),
            ("باقي شيء واحد", "باقي شيئان", "أشياء باقية", "شيئاً باقياً"),
        );
        let (title, text) = match word {
            "ship" => (
                l.t("Ready to hand over", "جاهز للتسليم"),
                l.t("Every line has its evidence.", "كل بند له دليل.").to_string(),
            ),
            "try" => (
                l.t("Ready to try", "جاهز للتجربة"),
                say!(l, "{rest} before it is handed over.", "{rest} قبل التسليم."),
            ),
            _ => (
                l.t("Not finished", "ما اكتمل"),
                l.t("Do not rely on it yet. What is left is below.", "لا تعتمد عليه بعد. الباقي تحت.").to_string(),
            ),
        };
        s.lead(title, text)
            .who(if word == "ship" { "claude" } else { "gemini" }, if word == "ship" { "happy" } else { "think" });
    }
    let mut a = vec![];
    if r.b("page") {
        a.push(act(l.t("Try it", "جرّبه"), "preview").go().icon("eye"));
    }
    a.push(act(l.t("The files", "الملفات"), "drive-files").icon("file"));
    a.push(act(l.t("What changed", "وش تغيّر"), "drive-diff").icon("list"));
    if word == "ship" {
        let ship = act(l.t("Get it ready to hand over", "جهّز للتسليم"), "ship-open").icon("out");
        a.push(if r.b("page") { ship } else { ship.go() });
    }
    s.acts(a);
    decisions(s, l, t, d);
    let asks_to_run = !d.orders.run && d.list.iter().any(|x| x.proof == "run" && x.state == "idle");
    if let Some(g) =
        t.gate.as_ref().filter(|g| drive::left(t, g).iter().any(|i| i.ok == Some(false) && i.key != "decided"))
    {
        s.head(l.t("What is left", "الباقي"));
        // his decisions and the lines are told in their own places
        for i in drive::left(t, g)
            .into_iter()
            .filter(|i| i.ok == Some(false) && !["decided", "walks"].contains(&i.key.as_str()))
        {
            let mut note = c.said(&i.note);
            for x in i.list.iter().take(8) {
                note += &format!("\n• {}", said(l, x));
            }
            let r = s.row("bad", c.said(&i.text), note.trim());
            if i.key == "assets" {
                r.act(act(l.t("Put it in the folder", "حطها في المجلد"), "folder").icon("folder"));
            }
        }
        let bad = d.list.iter().filter(|x| x.state == "bad").count();
        if bad > 0 {
            s.row(
                "bad",
                many(
                    l,
                    bad,
                    ("line failed when it was tried", "lines failed when they were tried"),
                    (
                        "بند واحد فشل عند التجربة",
                        "بندان فشلا عند التجربة",
                        "بنود فشلت عند التجربة",
                        "بنداً فشلت عند التجربة",
                    ),
                ),
                l.t("Each says why, below.", "كل واحد مكتوب سببه تحت."),
            );
        }
        if !busy {
            let out = drive::used_up(t, d) || !d.short.is_empty();
            if out {
                s.dim(l.t(
                    "They reached the limit you set. Give more, and they go on from here.",
                    "وصلوا السقف اللي حددته. زِده ويكملون من هنا.",
                ));
                more_acts(s, l, t, d);
            } else {
                let a = act(l.t("Finish the rest", "كمّلوا الناقص"), cmd(&["drive-give", &t.id, "0", "0", "0"]))
                    .icon("play");
                // when only his yes is missing, more requests would change nothing
                match () {
                    () if !asks_to_run => s.acts([a.go()]),
                    () if bad > 0
                        || drive::left(t, g)
                            .iter()
                            .any(|i| !["trial", "walks", "decided"].contains(&i.key.as_str())) =>
                    {
                        s.acts([a])
                    }
                    () => {}
                }
            }
        }
    }
    for i in t.gate.iter().flat_map(|g| &g.items).filter(|i| i.key == "off") {
        s.row("ring", c.said(&i.text), i.list.iter().map(|x| said(l, x)).collect::<Vec<_>>().join(l.t(", ", "، ")));
    }
    s.head(l.t("What was tried", "وش جرّبنا"));
    d.list.iter().for_each(|x| line(s, c, t, d, x, true));
    if !busy && !d.list.is_empty() {
        let mut a =
            vec![act(l.t("Try the list again", "جرّبوا القائمة من جديد"), cmd(&["drive-walk", &t.id])).icon("play")];
        if asks_to_run {
            a.insert(
                0,
                act(
                    l.t("Let them run the programs…", "اسمح بتشغيل البرامج…"),
                    sure(
                        l.t("Run the programs they wrote?", "تسمح بتشغيل البرامج اللي كتبوها؟"),
                        l.t(
                            "On a copy of the project, and for this task only. It is not walled off from the computer.",
                            "على نسخة من المشروع، ولهذه المهمة فقط. لكنها غير معزولة عن الجهاز.",
                        ),
                        l.t("Allow it", "اسمح"),
                        &cmd(&["drive-allow", &t.id]),
                    ),
                )
                .go(),
            );
        }
        s.acts(a);
    }
    let good = d.list.iter().filter(|x| x.state == "ok").count();
    if let Some(b) = d.best.as_ref().filter(|b| b.good > good && !busy) {
        s.row(
            "back",
            say!(
                l,
                "An earlier version had more that worked: {} of {}",
                "نسخة قبلها كان الناجح فيها أكثر: {} من {}",
                b.good,
                b.all
            ),
            c.when(&Value::from(b.at.clone())),
        )
        .act(act(l.t("See what going back does", "شوف وش يصير لو رجعت"), cmd(&["point", &b.point])));
    }
    assets(s, l, d);
    understood(s, l, t, d);
    s.row("ring", l.t("Nothing is published", "ما انتشر شيء"), l.t("Publishing is up to you.", "النشر قرارك."));
    let silent = if drive::spent(t).is_none() {
        l.t("The cost is not reported.", "التكلفة غير معلنة.")
    } else {
        ""
    };
    s.row("clock", figures(l, t, d), silent);
    s.acts([
        act(l.t("Hand over something else", "سلّمهم شيئاً ثانياً"), "drive-again").icon("plus"),
        act(l.t("Change your choices", "غيّر اختياراتك"), cmd(&["drive-edit", &t.id])).icon("gear"),
        go(l.t("To the talk", "للمحادثة"), "room").icon("talk"),
    ]);
}
fn assets(s: &mut Sheet, l: Lang, d: &Drive) {
    if d.assets.is_empty() {
        return;
    }
    let gone = d.assets.iter().filter(|a| a.missing).count();
    let n = d.assets.len();
    let note = if gone > 0 { say!(l, "{gone} missing", "{gone} ناقصة") } else { String::new() };
    s.fold_with(
        "drive-assets",
        say!(l, "Pictures and other assets ({n})", "الصور والأصول ({n})"),
        note,
        false,
        |s| {
            for a in &d.assets {
                let from = match a.source.as_str() {
                    "made" => a.by.map_or(l.t("made here", "انعمل هنا").to_string(), |w| {
                        say!(l, "made by {}", "سواها {}", w.name())
                    }),
                    "his" => l.t("yours", "منك").into(),
                    "outside" => l
                        .t("from outside: look at its rights before you publish", "من برّا: تأكد من حقوقها قبل النشر")
                        .into(),
                    _ => l.t("its source is not known", "مصدرها غير معروف").into(),
                };
                let size = a.size.map(|(w, h)| format!("\u{2066}{w} × {h}\u{2069}"));
                let used = if a.used.is_empty() {
                    l.t("not used anywhere", "ما تُستخدم في أي مكان").to_string()
                } else {
                    say!(l, "in {}", "في {}", a.used.join(l.t(", ", "، ")))
                };
                let alt =
                    if a.alt.is_empty() { None } else { Some(say!(l, "said as “{}”", "وصفها «{}»", a.alt)) };
                let words = [Some(from), size, Some(used), alt].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                if a.missing {
                    s.row(
                        "bad",
                        a.file.clone(),
                        say!(l, "Missing. Asked for {}", "ناقصة. مطلوبة {}", a.used.join(l.t(", ", "، "))),
                    );
                } else {
                    s.row("image", a.file.clone(), words);
                }
            }
        },
    );
}
/// How they read his request, what they added and why, and what they only offer.
fn understood(s: &mut Sheet, l: Lang, t: &Task, d: &Drive) {
    let reqs = t.reqs.as_deref().unwrap_or(&[]);
    if reqs.is_empty() && d.aim.goal.is_empty() {
        return;
    }
    let (his, team): (Vec<_>, Vec<_>) = reqs.iter().partition(|r| r.from != Some(batriq_core::model::Who::Team));
    let note = say!(
        l,
        "{} from you · {} added · {} only offered",
        "{} منك · {} أضافوها · {} يقترحونها",
        his.len(),
        team.len(),
        d.offers.len()
    );
    s.fold_with("drive-aim", l.t("How they understood it", "كيف فهموا طلبك"), note, false, |s| {
        let a = &d.aim;
        let and = l.t(", ", "، ");
        let kinds = d.kinds.iter().map(|k| kind(l, k)).collect::<Vec<_>>().join(" + ");
        for (name, v) in [
            (l.t("The aim", "الهدف"), a.goal.clone()),
            (l.t("For whom", "لمن"), a.audience.clone()),
            (l.t("What it solves", "المشكلة"), a.problem.clone()),
            (l.t("What it is", "وش هو"), kinds),
            (l.t("Runs on", "يعمل على"), a.platforms.clone()),
            (l.t("Language", "اللغة"), a.language.clone()),
            (l.t("Its data", "بياناته"), a.data.clone()),
            (l.t("Bound by", "القيود"), a.limits.join(and)),
            (l.t("Connects to", "يتصل بـ"), a.links.join(and)),
        ] {
            if !v.is_empty() {
                s.row("dot", name, v);
            }
        }
        if !his.is_empty() {
            s.head(l.t("You asked for", "طلبته"));
            for r in &his {
                s.row("you", r.text.clone(), "");
            }
        }
        if !team.is_empty() {
            s.head(l.t("Added because it is needed", "أضافوه لأنه لازم"));
            for r in &team {
                s.row("plus", r.text.clone(), r.why.clone());
            }
        }
        if !t.decisions.is_empty() {
            s.head(l.t("Assumed", "افترضوه"));
            for x in &t.decisions {
                s.row("dot", x.clone(), "");
            }
        }
        if !d.offers.is_empty() {
            s.head(l.t("Only offered, not done", "يقترحونه وما نفذوه"));
            for (i, x) in d.offers.iter().enumerate() {
                s.row("ring", x.clone(), "")
                    .act(act(l.t("Ask for it", "اطلبه"), cmd(&["drive-offer", &t.id, &i.to_string()])));
            }
        }
        if !d.out.is_empty() {
            s.head(l.t("Left out, and why", "تركوه، وسببه"));
            for x in &d.out {
                s.row("x", x.path.clone(), x.why.clone());
            }
        }
        for o in d.open.iter().filter(|o| !o.waits()) {
            s.row("you", o.text.clone(), o.pick.clone());
        }
    });
    if d.screens.is_empty() && d.style.is_none() {
        return;
    }
    let n = d.screens.len();
    s.fold_with(
        "drive-look-at",
        if n == 0 { l.t("Its look", "شكله") } else { l.t("Its screens and its look", "شاشاته وشكله") },
        if n == 0 {
            String::new()
        } else {
            many(l, n, ("screen", "screens"), ("شاشة واحدة", "شاشتان", "شاشات", "شاشة"))
        },
        false,
        |s| {
            for x in &d.screens {
                let and = l.t(", ", "، ");
                let from = (!x.from.is_empty()).then(|| say!(l, "reached from {}", "توصلها من {}", x.from.join(and)));
                let states = (!x.states.is_empty()).then(|| x.states.join(and));
                s.row("file", x.name.clone(), from.into_iter().chain(states).collect::<Vec<_>>().join(" · "));
            }
            if let Some(y) = &d.style {
                for (name, v) in [
                    (l.t("Character", "الطابع"), y.mood.clone()),
                    (l.t("Colours", "الألوان"), y.colors.join(l.t(", ", "، "))),
                    (l.t("Type", "الخط"), y.font.clone()),
                    (l.t("Space", "المسافات"), y.space.clone()),
                    (l.t("Corners", "الزوايا"), y.corners.clone()),
                    (l.t("Icons", "الأيقونات"), y.icons.clone()),
                    (l.t("Motion", "الحركة"), y.motion.clone()),
                    (l.t("Why", "ليش"), y.why.clone()),
                ] {
                    if !v.is_empty() {
                        s.row("dot", name, v);
                    }
                }
            }
        },
    );
}
/// Where the plan and the result are read: how far the list is, and the way to it.
pub fn glimpse(s: &mut Sheet, c: &Ctx, t: &Value) {
    let Some(d) = t.at("drive").some() else { return };
    let l = c.l;
    let (all, good) = (d.l("list").len(), d.l("list").iter().filter(|x| x.s("state") == "ok").count());
    let wait = d.l("open").iter().filter(|o| !o.b("pick")).count();
    let mut note = if all == 0 {
        String::new()
    } else {
        say!(l, "{good} of {all} have evidence", "{good} من {all} لها دليل")
    };
    if wait > 0 {
        let w = many(
            l,
            wait,
            ("decision waits for you", "decisions wait for you"),
            ("قرار ينتظرك", "قراران ينتظرانك", "قرارات تنتظرك", "قراراً تنتظرك"),
        );
        note = [note, w].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
    }
    s.row(if wait > 0 { "you" } else { "list" }, l.t("Handed over whole", "مشروع مسلّم بالكامل"), note)
        .act(go(l.t("What you receive", "قائمة التسليم"), &format!("drive/{}", t.s("id"))));
}
