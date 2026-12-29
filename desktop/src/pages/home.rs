//! The pages that belong to no single project: the start, the first run, the team, the memory, all projects, what has a time, and the settings.
use super::*;
use crate::keys;
use batriq_core::scene::capital;
use batriq_core::words::{IDS, now};

pub struct Ask {
    pub icon: &'static str,
    pub name: (&'static str, &'static str),
    pub more: (&'static str, &'static str),
    pub text: (&'static str, &'static str),
    pub folder: bool,
}
/// Ways to begin. The dots are for him to fill: the first of them is selected.
pub const ASKS: [Ask; 5] = [
    Ask {
        icon: "file",
        name: ("A page or a website", "صفحة أو موقع"),
        more: ("The name, the visitors, the sections and the colours", "الاسم والزوار والأقسام والألوان"),
        text: (
            "Design a page about … . Its visitors are … . It has these sections: … . The colours: … .",
            "صمّموا لي صفحة عن … . اللي يزورها … . فيها هذه الأقسام: … . والألوان: … .",
        ),
        folder: false,
    },
    Ask {
        icon: "you",
        name: ("Check my project for holes", "فحص ثغرات مشروعي"),
        more: ("They read its files and fix them", "يفحصون ملفاته ويصلحونها"),
        text: (
            "Check my project for security holes. Order them by how dangerous they are, fix them without breaking anything that works, and write me a clear report. Look closest at … .",
            "افحصوا مشروعي من ناحية الثغرات. رتبوها حسب خطورتها، وأصلحوها بدون ما تخرب أي ميزة شغّالة، واكتبوا لي تقريراً واضحاً. انتبهوا أكثر لـ … .",
        ),
        folder: true,
    },
    Ask {
        icon: "book",
        name: ("Research with real references", "بحث بمراجع حقيقية"),
        more: ("Papers and books, and the app confirms they exist", "أبحاث وكتب، ويتأكد التطبيق أنها موجودة"),
        text: (
            "Write a paper about … . From … to … words. The references are peer-reviewed papers and known books, each with its DOI or ISBN.",
            "اكتبوا بحثاً عن … . من … إلى … كلمة. المراجع أبحاث محكّمة وكتب معروفة، ومع كل مرجع رقم DOI أو ISBN.",
        ),
        folder: false,
    },
    Ask {
        icon: "image",
        name: ("A picture, described exactly", "صورة بوصف دقيق"),
        more: ("How many, where, the colour and the size", "العدد والمكان واللون والمقاس"),
        text: (
            "Draw a picture with … . On the right … and on the left … . The style: … . The size 1280×720.",
            "ارسموا صورة فيها … . على اليمين … وعلى اليسار … . الأسلوب: … . المقاس 1280×720.",
        ),
        folder: false,
    },
    Ask {
        icon: "list",
        name: ("A calculation or a table", "حساب أو جدول"),
        more: ("The numbers come from code, not from memory", "الأرقام تنحسب بكود، مو من الراس"),
        text: (
            "Calculate … for me. What is given: … . I want a CSV table and a summary that explains the result.",
            "احسبوا لي … . المعطيات: … . وأبغى جدول CSV وملخصاً يشرح النتيجة.",
        ),
        folder: false,
    },
];
const TAKE_OVER: (&str, &str) = (
    "Take over this existing project. Understand how it is built first, say what is finished, missing and broken, then fix the most important faults and finish what is missing. Keep its style and its files.",
    "استلموا هذا المشروع القائم. افهموا بنيته وتقنياته أولاً، وحددوا المكتمل والناقص والأخطاء، ثم أصلحوا أهم الأخطاء وكمّلوا الناقص، وحافظوا على أسلوبه وملفاته الحالية.",
);
pub const IDEA: &str = "idea";
/// From here down a member's usage is nearly finished.
pub const LOW: f64 = 20.0;

pub fn hello(l: Lang) -> &'static str {
    use chrono::Timelike;
    match chrono::Local::now().hour() {
        0..4 => l.t("Still up? What do we build tonight?", "سهران؟ وش نبني الليلة؟"),
        4..12 => l.t("Good morning. What do we build today?", "صباح الخير، وش نبني اليوم؟"),
        12..17 => l.t("Hello. What do we build today?", "يا هلا، وش نبني اليوم؟"),
        _ => l.t("Good evening. What do we build tonight?", "مساء الخير، وش نبني الليلة؟"),
    }
}
/// How a member is now, before a project: the face, and the words.
pub fn readiness(c: &Ctx, id: &str) -> (&'static str, String) {
    let l = c.l;
    match c.k.stands(id) {
        "unknown" => ("idle", c.t("Checking the sign-in…", "نتأكد من دخوله…")),
        "busy" => ("work", c.t("Getting ready", "يتجهز الآن")),
        "site" if c.member(id).b("alone") => {
            (if c.k.reach(id) { "idle" } else { "wait" }, c.t("Through its website", "عبر موقعه"))
        }
        "site" => ("wait", c.t("Through its website, you carry the answers", "عبر موقعه، وأنت تنقل الرد")),
        "missing" => ("worry", c.t("Its program is not installed", "برنامجه غير مثبّت")),
        "login" => ("worry", c.t("Not signed in yet", "باقي تسجيل دخوله")),
        "out" if c.k.no_way(id) => ("sleep", c.t("No connection now", "ما فيه اتصال الآن")),
        "out" => {
            let at = c.k.back_at(id);
            (
                "sleep",
                if at.is_empty() {
                    c.t("Its usage is finished", "خلصت حصته")
                } else {
                    say!(l, "Asleep, back {at}", "نايم، يرجع {at}")
                },
            )
        }
        _ => (
            "idle",
            match c.k.left_of(id) {
                None => c.t("Ready", "جاهز"),
                Some(n) if n <= LOW => say!(l, "Nearly out, {n:.0}% left", "قرب يخلص، باقي {n:.0}%"),
                Some(n) => say!(l, "Ready, {n:.0}% left", "جاهز، باقي {n:.0}%"),
            },
        ),
    }
}

// ---- models ----
pub fn models<'a>(c: &Ctx<'a>, id: &str) -> &'a [Value] {
    c.k.usage.at("models").l(id)
}
fn model_name(c: &Ctx, id: &str, m: &str) -> Option<String> {
    models(c, id).iter().find(|x| x.s("id") == m).map(|x| x.s("name").to_string())
}
/// What he can choose for a member in one project: what is saved, and how it reads.
pub fn models_here(c: &Ctx, id: &str) -> Vec<(Option<String>, String)> {
    let l = c.l;
    let team = c.k.home.at("choice").s(id);
    let auto = c.t("automatic", "تلقائي");
    let now = if team.is_empty() { auto.clone() } else { model_name(c, id, team).unwrap_or(auto) };
    let mut out = vec![(None, say!(l, "As in the team's settings ({now})", "مثل إعدادات الفريق ({now})"))];
    if !team.is_empty() {
        out.push((Some("auto".into()), c.t("Automatic", "تلقائي")));
    }
    out.extend(
        models(c, id).iter().filter(|m| m.s("id") != team).map(|m| (Some(m.s("id").into()), m.s("name").into())),
    );
    out
}
/// The same for all his work.
pub fn models_all(c: &Ctx, id: &str) -> Vec<(Option<String>, String)> {
    let first = (None, c.t("Automatic (our advice)", "تلقائي (ننصح به)"));
    std::iter::once(first).chain(models(c, id).iter().map(|m| (Some(m.s("id").into()), m.s("name").into()))).collect()
}
fn model_rows(s: &mut Sheet, c: &Ctx, what: &str, team: &[&str], now: impl Fn(&str) -> String) {
    let l: Vec<&&str> = team.iter().filter(|m| c.account(m) && !models(c, m).is_empty()).collect();
    if l.is_empty() {
        return;
    }
    s.head(c.t("Each member's model in this project", "موديل كل عضو في هذا المشروع"));
    for m in l {
        let all = models_here(c, m);
        let n = now(m);
        let at = all.iter().position(|x| x.0.as_deref().unwrap_or("") == n).unwrap_or(0);
        s.choice(&cmd(&[what, m]), c.name(m), "", all.into_iter().map(|x| x.1).collect(), at as i32).look = "list";
    }
    s.dim(c.l.t(
        "For this project only. The team's settings stay as they are.",
        "لهذا المشروع فقط. إعدادات الفريق ما تتغير.",
    ));
}
/// When they begin: now, at an hour, or once his usage renews.
pub fn when_rows(s: &mut Sheet, c: &Ctx, key: &str) {
    let now = s.kept.text(key).parse().unwrap_or(0);
    s.choice(
        &cmd(&["when", key]),
        c.t("When do they begin?", "متى يبدؤون"),
        "",
        vec![c.t("Now", "الآن"), c.t("At an hour", "الساعة…"), c.t("When the usage renews", "لما تتجدد الحصة")],
        now,
    );
    if now == 1 {
        s.field(&format!("{key}-at"), c.t("The hour, as in 02:00", "الساعة، مثل 02:00"), "02:00");
    }
}

// ---- the start ----
/// The examples he does not want to see.
pub fn hidden_asks(p: &crate::prefs::Prefs) -> Vec<String> {
    p.get("asks-off").as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}
/// Where a new project will be.
pub fn kept_in(c: &Ctx) -> String {
    match &c.ui.start.folder {
        Some(_) => c.t("They work inside the folder you chose.", "يشتغلون داخل المجلد اللي اخترته."),
        None => c.t("With no folder it is kept inside Batriq.", "بدون مجلد، ينحفظ المشروع داخل بطريق."),
    }
}
/// Who begins the next project: whom he chose, and until he chooses, everybody whose program is not missing.
pub fn starters(c: &Ctx) -> Vec<String> {
    let mut l = c.prefs.team();
    if !c.prefs.chose_team() && l.iter().any(|m| c.k.stands(m) != "missing") {
        l.retain(|m| c.k.stands(m) != "missing");
    }
    l
}
/// Why nothing can begin with this team, when that is so.
pub fn cannot_begin(c: &Ctx) -> String {
    let l = c.l;
    let team = starters(c);
    let no = |m: &String| ["missing", "login", "out"].contains(&c.k.stands(m));
    if !team.iter().all(no) {
        return String::new();
    }
    if c.k.cut() {
        return c.t(
            "This computer has no internet. You can write now, and they begin when it is back.",
            "جهازك بدون إنترنت. تقدر تكتب الآن، ويبدؤون أول ما يرجع.",
        );
    }
    if team.iter().all(|m| c.k.stands(m) == "out") {
        return c.t(
            "Everyone in this team has used up their quota. You can write now, and they begin when it renews.",
            "كل اللي في الفريق خلصت حصتهم. تقدر تكتب الآن، ويبدؤون لما تتجدد.",
        );
    }
    let who = names(l, &team.iter().map(String::as_str).collect::<Vec<_>>());
    say!(
        l,
        "Not ready yet: {who}. Open “Team and usage” to sign in, or add another member.",
        "باقي تجهيز: {who}. افتح «الفريق والحصص» وسجّل الدخول، أو أضف عضواً ثانياً."
    )
}
/// Under the box he writes his idea in.
pub fn start(s: &mut Sheet, c: &Ctx) {
    let (l, x) = (c.l, &c.ui.start);
    let team = starters(c);
    away::glimpse(s, c);
    if team.len() < 2 {
        s.row(
            "you",
            c.t("One member only", "عضو واحد فقط"),
            c.t("It checks its own work, and nobody else audits it.", "يراجع شغله بنفسه، وما فيه أحد غيره يدققه."),
        );
    }
    if let Some(f) = &x.folder {
        let f = f.display().to_string();
        let r = s.row(
            "folder",
            c.t(
                "They read the files of this folder, and write in it after the review",
                "يقرؤون ملفات هذا المجلد، ويكتبون فيه بعد المراجعة",
            ),
            f,
        );
        r.menu(act(
            l.t("An old project? Let them take it over", "مشروع قديم؟ خلّهم يستلمونه"),
            cmd(&["write", l.t(TAKE_OVER.0, TAKE_OVER.1), ""]),
        ));
        r.menu(act(l.t("Without a folder", "بدون مجلد"), "folder-off"));
        if let Some(t) = &x.known {
            s.dim(&say!(
                l,
                "This folder is open already as “{t}”, and your request joins it.",
                "هذا المجلد مفتوح من قبل باسم «{t}»، وسيُضاف طلبك إليه."
            ));
        }
    }
    if s.kept.opened("asks").unwrap_or(false) {
        let off = hidden_asks(c.prefs);
        s.card("", |s| {
            s.head(l.t("Which examples show?", "أي أمثلة تطلع لك؟"));
            for a in &ASKS {
                s.switch(
                    &cmd(&["ask-shown", a.icon]),
                    l.t(a.name.0, a.name.1),
                    l.t(a.more.0, a.more.1),
                    !off.iter().any(|x| x == a.icon),
                );
            }
        });
    }
    if !s.kept.opened("start-opts").unwrap_or(false) {
        return;
    }
    s.card("", |s| {
        away::kinds(s, c, "start");
        if !c.simple() {
            crate::pages::usage::pace(s, c, "start");
        }
        s.switch(
            &cmd(&["opt", "away"]),
            c.t("I am leaving: do not wait for me with questions", "أنا رايح: لا تنتظروني في الأسئلة"),
            c.t(
                "Full delivery: they choose what suits best and go on to the result.",
                "تسليم كامل: يختارون الأنسب عنك ويكملون حتى النتيجة.",
            ),
            c.prefs.on("away", false),
        );
        if away::kind(&s.kept, c.prefs, "start") < 2 && !c.simple() {
            s.switch(
                &cmd(&["opt", "contest"]),
                c.t(
                    "A design contest: 3 directions, and they choose the best fit",
                    "منافسة تصاميم: 3 اتجاهات للواجهة، ويختارون الأنسب",
                ),
                c.t("Uses 3 pictures of the usage of whoever draws.", "يستهلك 3 صور من حصة من يرسم."),
                c.prefs.on("contest", false),
            );
        }
        when_rows(s, c, "start-when");
        if !c.simple() {
            away::limit(s, c, "start");
            s.fold(
                "start-more",
                c.t("Conditions, date and order", "الشروط والموعد والترتيب"),
                false,
                |s| board::ahead(s, c, "start"),
            );
            model_rows(s, c, "start-model", &team.iter().map(String::as_str).collect::<Vec<_>>(), |m| {
                x.models.get(m).cloned().unwrap_or_default()
            });
        }
        s.field("path", c.t("Or write the folder's path", "أو اكتب مسار المجلد"), "F:\\Projects\\cafe")
            .act(act(c.t("Use it", "استخدمه"), "use-path"));
    });
}

// ---- the team ----
fn strong(l: Lang, id: &str) -> &'static str {
    match id {
        "claude" => l.t("Strong at writing code and getting it done.", "قوي في كتابة الكود والتنفيذ."),
        "chatgpt" => l.t("Strong at reviewing and writing.", "قوي في المراجعة والكتابة."),
        _ => l.t("Strong at research, design and pictures.", "قوي في البحث والتصميم والصور."),
    }
}
fn maker(id: &str) -> &'static str {
    match id {
        "claude" => "Anthropic",
        "chatgpt" => "OpenAI",
        _ => "Google",
    }
}
/// The websites inside the app: who is signed in, and how he signs in the first time.
fn helper(s: &mut Sheet, c: &Ctx) {
    let (l, on) = (c.l, IDS.into_iter().filter(|m| c.member(m).b("alone")).collect::<Vec<_>>());
    if on.is_empty() {
        return;
    }
    let site = c.k.home.at("site");
    let (own, here) = (c.k.mine(), site.b("here"));
    let all = site.at("browsers").l("all");
    let now = site.at("browsers").s("now");
    let named = |b: &str| all.iter().find(|x| x.s("id") == b).map_or(String::new(), |x| x.s("name").into());
    let risk = l.t(
        "If a website asks for a check or reaches its limit, we tell you. The terms of some websites forbid automatic use and may stop the account. The decision is yours.",
        "لو طلب الموقع تحققاً أو وصل حدّه، نقول لك. شروط بعض المواقع تمنع التشغيل الآلي وقد توقف الحساب، والقرار لك.",
    );
    let inside = site.at("inside");
    let todo = on.iter().any(|m| !inside.at(m).b("signed") && !here);
    let bad = on.iter().any(|m| site.at("proof").at(m).at("ok") == false);
    let calm = if own { here && !bad && !site.b("old") } else { !todo };
    s.card(if calm { "" } else { "you" }, |s| {
        s.head(if own && !here {
            l.t("Your browser is not connected", "متصفحك غير متصل")
        } else if own && site.b("old") {
            l.t("The extension needs an update", "الإضافة تحتاج تحديث")
        } else if own {
            l.t("Your browser is connected", "متصفحك متصل")
        } else if todo {
            l.t("Sign in inside the app", "سجّل دخولك داخل التطبيق")
        } else {
            l.t("The websites are ready inside the app", "المواقع جاهزة داخل التطبيق")
        });
        s.choice(
            "road",
            l.t("Whose sign-in do they work with?", "بأي دخول يشتغلون؟"),
            if own {
                l.t("From your own browser, with the accounts that are open in it. No email and no password, and it has to stay open.", "من متصفحك نفسه، بحساباتك المفتوحة فيه. بدون إيميل ولا كلمة سر، ولازم يبقى مفتوحاً.")
            } else {
                l.t("You sign in once for each website. After that your browser is not needed.", "تسجّل مرة واحدة لكل موقع، وبعدها ما تحتاج متصفحك.")
            },
            vec![c.t("My browser", "متصفحي المسجّل"), c.t("A window in the app", "نافذة داخل التطبيق")],
            i32::from(!own),
        );
        let browser = |s: &mut Sheet, t: &str, note: &str| {
            if all.len() > 1 {
                let at = all.iter().position(|b| b.s("id") == now).unwrap_or(0);
                s.choice("browser", t, note, all.iter().map(|b| b.s("name").into()).collect(), at as i32);
            }
        };
        if own && !here {
            s.say(l.t("Installed the extension before? Just open your browser, and it connects by itself within half a minute.", "ركّبت الإضافة من قبل؟ افتح متصفحك بس، ويتصل وحده خلال نصف دقيقة."));
            browser(s, l.t("Which browser do you use?", "أي متصفح تستخدم؟"), "");
            let n = named(now);
            s.acts([act(if n.is_empty() { c.t("Open my browser", "افتح متصفحي") } else { say!(l, "Open {n}", "افتح {n}") }, "his-browser").go()]);
            s.fold("ext", l.t("First time? Install the extension", "أول مرة؟ ركّب الإضافة"), false, |s| {
                for (i, t) in [
                    l.t("Press “Open the extension's folder” below.", "اضغط «افتح مجلد الإضافة» تحت."),
                    l.t("In your browser open chrome://extensions", "في متصفحك افتح: chrome://extensions"),
                    l.t("Turn on Developer mode.", "فعّل «وضع المطور» (Developer mode) فوق."),
                    l.t("Drag the extension folder onto the page, then come back here.", "اسحب مجلد extension للصفحة، وارجع هنا."),
                ]
                .into_iter()
                .enumerate()
                {
                    let r = s.add("li").text(t);
                    r.title = format!("{}.", i + 1);
                }
                s.acts([act(l.t("Open the extension's folder", "افتح مجلد الإضافة"), "ext-folder").icon("out"), act(l.t("Copy the address", "انسخ العنوان"), cmd(&["copy", "chrome://extensions"]))]);
            });
        } else if own {
            if site.b("old") {
                s.say(l.t("Open chrome://extensions in your browser, and press the round update button at “Batriq” (or its older name, “المجلس”).", "افتح chrome://extensions في متصفحك، واضغط زر التحديث الدائري عند «بطريق: ربط المواقع» (واسمها السابق «المجلس: ربط المواقع»)."));
            }
            for m in &on {
                let p = site.at("proof").at(m);
                let wait = strs(site.l("asking")).contains(m);
                let why = c.said(p.s("why"));
                let (sign, w) = if wait {
                    ("on", l.t("Checking your sign-in…", "نتأكد من دخولك…"))
                } else if p.b("ok") {
                    ("ok", l.t("You are signed in there, and it is ready", "أنت مسجّل فيه، وجاهز"))
                } else if p.is_null() {
                    ("ring", l.t("Your sign-in has not been checked yet", "لم نتأكد من دخولك بعد"))
                } else {
                    ("bad", why.as_str())
                };
                let n = c.name(m);
                let r = s.row(sign, n, w).who(m, if p.b("ok") { "happy" } else { "wait" });
                if !wait && !site.b("old") {
                    r.act(act(if p.b("ok") { c.t("Check again", "تأكد مرة ثانية") } else { say!(l, "Check {n}", "تأكد من {n}") }, cmd(&["probe", m])));
                }
            }
            s.dim(&format!(
                "{} {risk}",
                l.t(
                    "While they work, tabs open in your browser and close by themselves. Leave them. The app never copies your sign-in and never reads your password.",
                    "أثناء العمل تُفتح تبويبات في متصفحك وتُغلق وحدها، فلا تغلقها. التطبيق لا ينسخ دخولك ولا يقرأ كلمة سرك."
                )
            ));
        } else {
            browser(s, l.t("Which browser do you sign in from?", "من أي متصفح تسجّل؟"), l.t("We open a new window of it, apart from the one you use.", "نفتح لك نافذة جديدة منه، منفصلة عن متصفحك المعتاد."));
            for m in &on {
                let x = inside.at(m);
                let (n, from) = (c.name(m), named(x.s("browser")));
                let w = if x.b("window") {
                    c.t("Sign in in the open window, then come back here", "سجّل دخولك في النافذة المفتوحة، ثم ارجع هنا")
                } else if x.b("checking") {
                    c.t("Checking your sign-in…", "نتأكد من تسجيلك…")
                } else if x.b("signed") {
                    if all.len() > 1 && !from.is_empty() { say!(l, "Signed in with your account, from {from}", "مسجّل بحسابك، من {from}") } else { c.t("Signed in with your account", "مسجّل بحسابك") }
                } else if here {
                    c.t("Not signed in here, so it works from your browser", "ما سجّلت هنا، فيشتغل من متصفحك")
                } else {
                    c.t("Not signed in yet", "لم تسجّل الدخول بعد")
                };
                let note = if x.b("trouble") && !x.b("window") && !x.b("checking") { format!("{w}\n{}", x.s("trouble")) } else { w };
                let r = s.row("ring", n, note).who(m, if x.b("signed") { "happy" } else { "wait" });
                if x.b("window") {
                    r.act(act(l.t("I have signed in", "أكملت التسجيل"), cmd(&["signed", m])).go());
                } else if !x.b("checking") {
                    let other = named(now);
                    r.act(if x.b("signed") {
                        let t = if !now.is_empty() && x.b("browser") && x.s("browser") != now { say!(l, "Sign in from {other}", "سجّله من {other}") } else { c.t("Open its window", "افتح نافذته") };
                        act(t, cmd(&["login", m]))
                    } else {
                        act(say!(l, "Sign in to {n}", "سجّل دخولك في {n}"), cmd(&["login", m])).go()
                    });
                }
            }
            s.dim(&format!(
                "{} {risk}",
                l.t("You sign in yourself in the website's own window, and the app never reads your password. The sign-in stays on this computer.", "تسجّل الدخول بنفسك في نافذة الموقع، والتطبيق لا يقرأ كلمة سرك. يُحفظ الدخول على جهازك فقط.")
            ));
        }
    });
}
pub(super) fn windows<'a>(c: &Ctx<'a>, id: &str) -> Vec<&'a Value> {
    let now = c.k.now as f64;
    c.k.usage
        .at(id)
        .l("windows")
        .iter()
        .filter(|w| !w.at("left").is_null() && !(w.b("resets") && w.n("resets") < now))
        .collect()
}
fn person(s: &mut Sheet, c: &Ctx, id: &str) {
    let l = c.l;
    let (m, st, u) = (c.member(id), c.k.status.at(id), c.k.usage.at(id));
    let (bare, n) = (c.k.home.b("fresh"), c.name(id));
    let stands = c.k.stands(id);
    let (acct, alone) = (c.account(id), m.b("alone"));
    let left = windows(c, id);
    let low = c.k.left_of(id).is_some_and(|n| n <= 20.0);
    let failed = st.at("failed");
    let program = m.s("program");
    let (mood, side, tone, text): (&'static str, String, &'static str, String) = match stands {
        "unknown" => ("idle", c.t("Checking the sign-in…", "نتأكد من دخوله…"), "", strong(l, id).into()),
        "busy" => (
            "work",
            match st.s("busy") {
                "install" => c.t("Installing", "جارٍ التثبيت"),
                "update" => c.t("Updating", "يتحدث الآن"),
                _ => c.t("Waiting for your sign-in", "ينتظر دخولك"),
            },
            "on",
            if st.s("busy") == "login" {
                c.t(
                    "A window and a browser opened. Sign in there, then come back here.",
                    "انفتحت لك نافذة ومتصفح. سجّل دخولك فيهما، وارجع هنا.",
                )
            } else {
                c.t(
                    "It may take minutes. Get another one ready meanwhile, this goes on by itself.",
                    "قد يأخذ دقائق. جهّز غيره الآن، وهذا يكمل وحده.",
                )
            },
        ),
        "site" => (
            if alone && c.k.reach(id) { "happy" } else { "wait" },
            c.t("Through the website", "عبر الموقع"),
            "",
            if alone {
                c.t("Works from its website with your account.", "يعمل من موقعه بحسابك.")
            } else {
                c.t(
                    "Batriq copies the message for you, and you bring the answer back.",
                    "ينسخ لك بطريق الرسالة، وأنت ترجع الرد بيدك.",
                )
            },
        ),
        "out" if c.k.no_way(id) => (
            "sleep",
            c.t("No connection", "ما فيه اتصال"),
            "",
            c.t(
                "Its service cannot be reached now. We try again by ourselves, and nothing is lost.",
                "ما نقدر نوصل لخدمته الآن. نجرّب وحدنا مرة ثانية، وما يضيع شيء.",
            ),
        ),
        "out" => (
            "sleep",
            c.t("Its usage is finished", "خلصت حصته"),
            "",
            c.t("Its work goes to the others until its usage is back.", "تنتقل مهامه إلى زملائه حتى تتجدد حصته."),
        ),
        "ready" => (if low { "yawn" } else { "happy" }, c.t("Ready", "جاهز"), "good", strong(l, id).into()),
        _ if !failed.is_null() => {
            let install = failed.s("what") == "install";
            (
                "worry",
                if install {
                    c.t("It was not installed", "ما تثبّت")
                } else {
                    c.t("The sign-in was not finished", "ما اكتمل الدخول")
                },
                "bad",
                if install {
                    c.t(
                        "Check the internet and try again, or use the website.",
                        "تأكد من الإنترنت وجرّب مرة ثانية، أو استخدم الموقع.",
                    )
                } else {
                    c.t("The window closed before the sign-in was finished.", "انقفلت النافذة قبل ما يكتمل الدخول.")
                },
            )
        }
        "login" => (
            "idle",
            c.t("Waiting for your sign-in", "بانتظار دخولك"),
            "",
            say!(
                l,
                "The program is there. Sign in in {program}'s own window.",
                "البرنامج موجود. سجّل دخولك في نافذة {program} الرسمية."
            ),
        ),
        _ => {
            let by = maker(id);
            (
                "idle",
                c.t("Not installed", "غير مثبّت"),
                "",
                say!(
                    l,
                    "We install {program} for you, the official program by {by}.",
                    "نثبّت لك {program}، البرنامج الرسمي من {by}."
                ),
            )
        }
    };
    s.card("", |s| {
        s.add("person").title(n).note(text).side(side, tone).who(id, mood);
        if !bare && ["ready", "out", "site"].contains(&stands) {
            let at = if acct { 0 } else if alone { 1 } else { 2 };
            s.choice(
                &cmd(&["place", id]),
                c.t("Connection method", "طريقة الاتصال"),
                [
                    c.t("Its official program on this computer, from its usage.", "برنامجه الرسمي على جهازك، ويصرف من حصته."),
                    c.t("From its website with your account, sending and receiving by itself. The website has limits of its own.", "يعمل من موقعه بحسابك، ويرسل ويستلم وحده. للموقع حدوده الخاصة."),
                    c.t("Batriq copies the message for you, and you bring the answer back.", "بطريق ينسخ لك الرسالة، وأنت ترجع الرد."),
                ][at]
                    .clone(),
                vec![c.t("My computer", "جهازي"), c.t("Website", "الموقع"), c.t("Manual transfer", "النقل اليدوي")],
                at as i32,
            );
        }
        match stands {
            "site" if bare => s.acts([act(c.t("Move it to its program, and it works by itself", "حوّله لبرنامجه، ويشتغل وحده"), cmd(&["mode", id, "app"]))]),
            "site" => {
                s.dim(&if alone {
                    say!(l, "The model is chosen on {n}'s own website.", "الموديل تختاره من موقع {n} نفسه.")
                } else {
                    say!(l, "The model is chosen on {n}'s own website before you send. Batriq cannot change it from here.", "تختار الموديل من موقع {n} نفسه قبل الإرسال. لا يستطيع بطريق تغييره من هنا.")
                });
            }
            "ready" | "out" => {
                if !bare {
                    // its program being there, the sign-in and a real answer are three things, and none stands for another
                    let v = st.s("version");
                    s.row("ok", c.t("Its program is on this computer", "برنامجه موجود على جهازك"), if v.is_empty() { String::new() } else { format!("\u{2066}{v}\u{2069}") });
                    s.row("ok", c.t("Its program says you are signed in", "برنامجه يقول إنك مسجّل دخولك"), "");
                    let at = c.member(id).at("answered");
                    if at.is_null() {
                        s.row("ring", c.t("It has not answered here yet", "ما رد هنا للحين"), l.t("Known with the first request. We do not use your quota only to check.", "يبان مع أول طلب. ما نصرف من حصتك عشان نتأكد."));
                    } else {
                        let at = c.when(at);
                        s.row("ok", c.t("Its last real answer", "آخر رد فعلي منه"), at);
                    }
                    let all = models_all(c, id);
                    if all.len() < 2 {
                        s.dim(l.t("The model is automatic. Its program has not told us its models yet.", "الموديل تلقائي. لم يعطنا برنامجه قائمة موديلاته بعد."));
                    } else {
                        let now = c.k.home.at("choice").s(id);
                        let one = models(c, id).iter().find(|x| x.s("id") == now);
                        let note = if !now.is_empty() && one.is_none() {
                            c.t("The model you chose is no longer in its program's list, so it is automatic again.", "الموديل الذي اخترته لم يعد في قائمة برنامجه، فعاد إلى التلقائي.")
                        } else if let Some(x) = one {
                            let mut w = String::new();
                            if x.b("about") {
                                let (a, by) = (x.s("about"), maker(id));
                                w = say!(l, "“{a}”, as {by} puts it. ", "«{a}»، حسب وصف {by}. ");
                            }
                            w + l.t("Used for all its work. How fast the usage goes differs from model to model.", "يستخدمه في كل عمله. تختلف سرعة صرف الحصة من موديل إلى آخر.")
                        } else {
                            c.t("It uses the model set in its program, and the lightest for simple tasks, to spare your usage.", "يستخدم الموديل المضبوط في برنامجه، والأخف للمهام البسيطة لتوفير حصتك.")
                        };
                        let at = all.iter().position(|x| x.0.as_deref().unwrap_or("") == now).unwrap_or(0);
                        s.choice(&cmd(&["model", id]), c.t("Model", "الموديل"), note, all.into_iter().map(|x| x.1).collect(), at as i32).look = "list";
                    }
                }
                for w in &left {
                    let p = w.n("left");
                    let mut side = if p > 0.0 { say!(l, "{p}% left", "باقي {p}%") } else { c.t("Finished", "انتهت") };
                    if w.b("resets") {
                        let at = when(l, w.n("resets") as i64);
                        side += &say!(l, ", renews {at}", "، تتجدد {at}");
                    }
                    let r = s.add("bar").title(window_name(l, w.s("name"))).side(side, "");
                    r.share = (p / 100.0) as f32;
                    r.who = id.into();
                }
                if !left.is_empty() && u.b("at") {
                    let at = when(l, u.n("at") as i64);
                    s.dim(&say!(l, "From its official program, last read {at}. Each limit counts on its own.", "المصدر برنامجه الرسمي، وآخر قراءة {at}. كل حد يُحسب وحده."));
                }
                let old = u.b("old");
                if left.is_empty() {
                    s.dim(if old && failed.s("what") == "update" {
                        l.t("The update did not work. Its program is old and does not say what is left.", "تعذّر التحديث. نسخة برنامجه قديمة، وما تعطي الحصة الباقية.")
                    } else if old {
                        l.t("Its program is old and does not say what is left.", "نسخة برنامجه قديمة، وما تعطي الحصة الباقية.")
                    } else if u.b("error") {
                        l.t("What is left could not be read just now. It works as usual.", "تعذّرت قراءة حصته الآن، ولا يؤثر ذلك على عمله.")
                    } else {
                        l.t("You are signed in, and it works by itself. What is left: not available.", "دخلت بحسابك، ويعمل وحده. الحصة الباقية: غير متوفر.")
                    });
                }
                if old {
                    s.acts([act(c.t("Update app", "تحديث البرنامج"), cmd(&["setup", id, "update"]))]);
                } else if u.b("error") && left.is_empty() {
                    s.acts([act(c.t("Read it again", "أعد القراءة"), cmd(&["read-usage", id]))]);
                }
            }
            "login" | "missing" => {
                let has = stands == "login";
                let f = !failed.is_null();
                let t = match (has, f) {
                    (true, true) => c.t("Sign in again", "أعد تسجيل الدخول"),
                    (true, false) => c.t("Sign in", "سجّل دخولك"),
                    (false, true) => c.t("Install again", "أعد التثبيت"),
                    (false, false) => c.t("Install the program", "ثبّت البرنامج"),
                };
                s.acts([act(t, cmd(&["setup", id, if has { "login" } else { "install" }])).go(), act(c.t("Use the website instead", "استخدم الموقع بدل البرنامج"), cmd(&["mode", id, "site"]))]);
                if failed.b("why") {
                    s.fold(&format!("why-{id}"), c.t("What went wrong", "تفاصيل الخطأ"), false, |s| {
                        crate::md::code_block(s, "", failed.s("why"), c.dark);
                    });
                }
            }
            _ => {}
        }
        if bare {
            return;
        }
        about(s, c, id);
        if acct && st.b("installed") {
            accounts(s, c, id);
        }
        if c.k.room.b("id") {
            let t = c.called(c.k.room.s("id"), c.k.room.s("title"));
            s.switch(&cmd(&["in-room", id]), say!(l, "In the team of “{t}”", "داخل فريق «{t}»"), "", c.team().contains(&id));
        }
        let mut more = vec![act(c.t("Its official usage page", "صفحة استهلاكه الرسمية"), cmd(&["usage-page", id])).icon("out")];
        if acct && st.b("installed") && !st.b("busy") {
            more.push(act(c.t("Update app", "تحديث البرنامج"), cmd(&["setup", id, "update"])));
        }
        s.acts(more);
    });
}
/// The accounts he has for this member's program, each apart from the others.
fn accounts(s: &mut Sheet, c: &Ctx, id: &str) {
    let l = c.l;
    let Some(who) = batriq_core::model::Who::read(id).filter(|m| batriq_system::programs::home_name(*m).is_some())
    else {
        return;
    };
    let (all, now) = c.e.see(|r| {
        let l: Vec<_> = r.set.accounts.iter().filter(|a| a.who == who).cloned().collect();
        (l, r.set.account.get(&who).cloned())
    });
    s.fold(&format!("acc-{id}"), c.t("His accounts", "حساباته"), !all.is_empty(), |s| {
        s.dim(l.t(
            "Each has a sign-in of its own, apart from the others. You choose which one works: the app never moves to another by itself, even when one is used up.",
            "لكل حساب تسجيل دخول مستقل عن غيره. أنت تختار أيهم يشتغل: التطبيق ما ينتقل لحساب ثاني من نفسه، حتى لو خلصت الحصة.",
        ));
        let mut one = |name: String, key: &str, on: bool| {
            let r = s.row(if on { "ok" } else { "ring" }, name, if on { l.t("In use now", "المستخدم الآن") } else { "" });
            if !on {
                r.act(act(l.t("Use it", "استعمله"), cmd(&["acc-use", id, key])));
            }
            if !key.is_empty() {
                r.menu(
                    act(
                        l.t("Take it away", "شيله"),
                        sure_risk(
                            l.t("Take this account away?", "نشيل هذا الحساب؟"),
                            l.t(
                                "Its sign-in is deleted from this computer. The account itself stays at its service.",
                                "ينحذف تسجيل دخوله من جهازك. والحساب نفسه باقٍ في خدمته.",
                            ),
                            l.t("Take it away", "شيله"),
                            &cmd(&["acc-drop", id, key]),
                        ),
                    )
                    .risk(),
                );
            }
        };
        one(c.t("The usual one of the program", "حساب البرنامج المعتاد"), "", now.is_none());
        for a in &all {
            one(a.name.clone(), &a.id, now.as_ref() == Some(&a.id));
        }
        s.field(&format!("acc-{id}-name"), "", l.t("Another account, like: work", "حساب ثاني، مثل: العمل"))
            .act(act(l.t("Add it", "أضفه"), cmd(&["acc-add", id])));
    });
}
fn about(s: &mut Sheet, c: &Ctx, id: &str) {
    let (l, x) = (c.l, c.member(id).at("self"));
    s.fold(&format!("ab-{id}"), c.t("Capabilities and specialties", "القدرات والتخصصات"), false, |s| {
        for (k, en, ar, sign) in [
            ("strong", "Good at", "يتقن", "ok"),
            ("can", "Can do here", "متاح له هنا", "ok"),
            ("cannot", "Cannot do here", "غير متاح له هنا", "no"),
        ] {
            s.head(l.t(en, ar));
            plain(s, &strs(x.l(k)), sign);
        }
        s.head(l.t("Its real record", "سجله الحقيقي"));
        let r = x.at("record");
        let done = r.n("done") as usize;
        if done == 0 {
            s.dim(l.t(
                "No work yet. It is counted from your projects, not from what it says of itself.",
                "لا توجد أعمال بعد. يُحسب السجل من مشاريعك، لا من وصفه لنفسه.",
            ));
            return;
        }
        let w = many(
            l,
            done,
            ("piece of work accepted", "pieces of work accepted"),
            ("عمل واحد انقبل", "عملين انقبلوا", "أعمال انقبلت", "عملاً انقبل"),
        );
        let first = r.n("first");
        let mut t = say!(l, "{w}, {first} at the first review.", "{w}، منها {first} من أول مراجعة.");
        let n = r.n("caught") as usize;
        if n > 0 {
            let w = many(l, n, ("fault", "faults"), ("عيباً واحداً", "عيبين", "عيوب", "عيباً"));
            t += &say!(l, " Found {w} in the others' work.", " واكتشف {w} عند زملائه.");
        }
        if r.n("mean") > 0.0 {
            let m = span(l, r.n("mean"));
            t += &say!(l, " A piece of work takes {m} on average.", " متوسط شغلته {m}.");
        }
        let n = r.n("checked");
        if n > 0.0 {
            t += &say!(l, " Reviewed {n} for the others.", " وراجع {n} لزملائه.");
        }
        s.say(&t);
        if r.l("kinds").len() > 1 {
            for k in r.l("kinds") {
                let (n, a, b) = (piece_kind(l, k.s("name")), k.n("first"), k.n("done"));
                s.row("dot", say!(l, "{n}: {a} of {b} at the first review", "{n}: {a} من {b} من أول مراجعة"), "");
            }
        }
    });
}
/// Is he part of the team on the first run?
pub fn uses(c: &Ctx, id: &str) -> bool {
    if c.account(id) {
        c.k.status.at(id).b("ready")
    } else {
        !c.k.home.b("fresh") || c.prefs.get("site").as_array().is_some_and(|l| l.iter().any(|x| x == id))
    }
}
/// Minutes without a touch until the window locks.
pub const IDLES: [u32; 4] = [0, 5, 10, 30];
/// In the place of everything, until his code is written.
pub fn locked(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    s.gap(90.0);
    let working = c.k.home.l("rooms").iter().any(|r| r.s("state") == "working");
    s.empty(
        "app",
        "",
        l.t("Batriq is locked", "بطريق مقفل"),
        if working {
            l.t("What they are doing goes on.", "الشغل الجاري مستمر.")
        } else {
            l.t("Write your code to open it.", "اكتب رمزك لتفتحه.")
        },
        vec![],
    );
    let f = s.field("lock-code", l.t("Code", "الرمز"), "");
    f.look = "secret";
    f.menu = vec![act("", "unlock")];
    if !c.ui.lock_says.is_empty() {
        s.row("bad", c.ui.lock_says.as_str(), "");
    }
    s.acts([act(l.t("Unlock", "افتح"), "unlock").go()]);
}
/// The records locked on the disk: the switch, the code to write down, and the copies from before.
/// Where each kind of his things is, who can open it, and what goes out.
fn wheres(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let sealed = c.e.sealed();
    s.fold("wheres", l.t("Where each thing is, and what leaves this computer", "وين كل شيء، ووش يطلع من جهازك"), false, |s| {
        s.row(
            if sealed { "ok" } else { "ring" },
            l.t("Talks, plans, memory and settings", "المحادثات والخطط والذاكرة والإعدادات"),
            if sealed {
                l.t("batriq.db, encrypted. Its copies too.", "batriq.db، مشفرة. ونسخها كذلك.")
            } else {
                l.t(
                    "batriq.db, not encrypted: whoever uses this Windows account can read it. You can encrypt it below.",
                    "batriq.db، غير مشفرة: يقرؤها أي أحد يستخدم حسابك في ويندوز. وتقدر تشفرها من تحت.",
                )
            },
        );
        s.row(
            "ok",
            l.t("Keys of services you added", "مفاتيح الخدمات اللي أضفتها"),
            l.t(
                "keys.bin, locked by Windows to your account on this computer. They are in no copy and no report.",
                "keys.bin، قافلها ويندوز على حسابك في هذا الجهاز. ما تدخل في أي نسخة ولا تقرير.",
            ),
        );
        s.row(
            "ring",
            l.t("Sign-ins", "تسجيلات الدخول"),
            l.t(
                "Of the websites, in the folder “sites”, as a browser keeps them. Of Claude, ChatGPT and Gemini's programs, with those programs: Batriq does not read them.",
                "حقت المواقع في مجلد sites مثل ما يحفظها أي متصفح. وحقت برامج Claude وChatGPT وGemini عند البرامج نفسها، وبطريق ما يقرؤها.",
            ),
        );
        s.row(
            "ring",
            l.t("Pictures, attachments and drafts", "الصور والمرفقات والمسودات"),
            l.t("In the folder “rooms”, as files, not encrypted.", "في مجلد rooms كملفات، غير مشفرة."),
        );
        s.row(
            "ring",
            l.t("Records of errors", "سجلات الأخطاء"),
            l.t("In the folder “logs”, without what you wrote and without keys.", "في مجلد logs، بدون كلامك وبدون مفاتيح."),
        );
        s.row(
            "you",
            l.t("What leaves this computer", "وش يطلع من جهازك"),
            l.t(
                "Your request, the part of the talk and the files a member needs go to his company. What is searched for goes to search engines, what you say into the microphone to Microsoft, and skills you ask for come from GitHub. In local mode none of it leaves.",
                "طلبك والجزء اللي يحتاجه العضو من المحادثة والملفات يروح لشركته. واللي ينبحث عنه يروح لمحركات البحث، وكلامك في المايك لمايكروسوفت، والمهارات اللي تطلبها تجي من GitHub. وفي الوضع المحلي ما يطلع شيء من هذا.",
            ),
        );
    });
}
fn seal_rows(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let on = c.e.sealed();
    s.switch(
        "seal",
        l.t("Encrypt my records on the disk", "شفّر سجلاتي على القرص"),
        l.t(
            "Talks, plans, memory, skills and settings. Only your Windows account opens them, or the recovery code. Your projects' own files, the pictures and what you have not sent yet are not covered.",
            "المحادثات والخطط والذاكرة والمهارات والإعدادات. ما يفتحها إلا حسابك في ويندوز أو رمز الاسترداد. ما يشمل ملفات مشاريعك نفسها والصور والمسودة اللي ما أرسلتها.",
        ),
        on,
    );
    if !on {
        return;
    }
    s.fold("seal-code", l.t("The recovery code", "رمز الاسترداد"), true, |s| match c.e.seal_code() {
        Some(code) => {
            s.row(
                "you",
                code.clone(),
                l.t(
                    "Keep it somewhere outside this computer. If Windows or the computer changes, your records do not open without it, and nobody can bring them back.",
                    "احفظه بمكان خارج هذا الجهاز. إذا تغيّر ويندوز أو الجهاز ما تنفتح سجلاتك بدونه، وما يقدر أحد يرجّعها.",
                ),
            )
            .act(act(l.t("Copy it", "انسخه"), cmd(&["copy", &code])));
        }
        None => {
            s.row("bad", l.t("Windows does not give the code back", "ويندوز ما رجّع الرمز"), l.t("Turn the encryption off and on again to have a new one.", "ألغِ التشفير ثم شغّله لتأخذ رمزاً جديداً."));
        }
    });
    let n = c.e.plain_copies().len();
    if n > 0 {
        let what =
            many(l, n, ("older copy", "older copies"), ("نسخة قديمة", "نسختان قديمتان", "نسخ قديمة", "نسخة قديمة"));
        s.row(
            "warn",
            say!(l, "{what} without encryption", "{what} بدون تشفير"),
            l.t(
                "From before you turned it on. Anyone who uses this computer can read them. A new encrypted copy is there already.",
                "من قبل ما تشغّله. يقدر يقرؤها أي أحد يستخدم الجهاز. وعندك نسخة جديدة مشفرة.",
            ),
        )
        .act(act(
            l.t("Delete them…", "احذفها…"),
            sure_risk(
                l.t("Delete the older copies?", "تحذف النسخ القديمة؟"),
                l.t("They do not come back. The encrypted copy stays.", "ما ترجع. وتبقى النسخة المشفرة."),
                l.t("Delete them", "احذفها"),
                "seal-drop",
            ),
        ));
    }
}
fn lock_rows(s: &mut Sheet, c: &Ctx, on: bool, idle: u32) {
    let l = c.l;
    let note = l.t(
        "It hides the window until you write a code, and what they are doing goes on. To encrypt your records, see “Your data”.",
        "يخفي النافذة حتى تكتب رمزاً، والشغل الجاري يستمر. وتشفير سجلاتك في «بياناتك».",
    );
    s.row(
        if on { "ok" } else { "eye" },
        if on {
            l.t("The app's lock: on", "قفل التطبيق: مفعّل")
        } else {
            l.t("The app's lock: off", "قفل التطبيق: غير مفعّل")
        },
        note,
    );
    if on {
        s.choice(
            "lock-idle",
            l.t("Lock it by itself", "يقفل وحده"),
            l.t(
                "When you do not touch the window. It always locks on opening.",
                "إذا ما لمست النافذة. وعند الفتح يقفل دائماً.",
            ),
            vec![
                c.t("No", "لا"),
                c.t("5 minutes", "5 دقائق"),
                c.t("10 minutes", "10 دقائق"),
                c.t("30 minutes", "30 دقيقة"),
            ],
            IDLES.iter().position(|x| *x == idle).unwrap_or(0) as i32,
        );
        s.acts([act(l.t("Lock it now", "اقفله الآن"), "lock-now")]);
        s.fold("lock-change", l.t("Turn the lock off", "ألغِ القفل"), false, |s| {
            s.field("lock-old", l.t("The code you have now", "رمزك الحالي"), "").look = "hidden";
            if !c.ui.lock_says.is_empty() {
                s.row("bad", c.ui.lock_says.as_str(), "");
            }
            s.acts([act(l.t("Turn it off", "ألغِه"), "lock-off").risk()]);
        });
    } else {
        s.fold("lock-set", l.t("Turn the lock on", "شغّل القفل"), false, |s| {
            s.field(
                "lock-new",
                l.t("A code of four figures or letters at least", "رمز من أربعة أرقام أو حروف على الأقل"),
                "",
            )
            .look = "hidden";
            s.field("lock-again", l.t("The same again", "نفسه مرة ثانية"), "").look = "hidden";
            if !c.ui.lock_says.is_empty() {
                s.row("bad", c.ui.lock_says.as_str(), "");
            }
            s.acts([act(l.t("Turn it on", "شغّله"), "lock-on").go()]);
            s.dim(l.t(
                "If you forget it: close the app and take away the file lock.json from the data folder.",
                "إذا نسيته: اقفل التطبيق واحذف ملف lock.json من مجلد البيانات.",
            ));
        });
    }
}
fn erase_rows(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let inside = c.k.home.l("rooms").iter().filter(|r| !r.b("folder")).count();
    s.fold("erase", l.t("Delete all my data from Batriq", "احذف كل بياناتي من بطريق"), false, |s| {
        s.say(l.t(
            "The projects' records, the talks, skills, memory, settings, website sign-ins and the app's own backups go for good, and the app closes. This cannot be undone.",
            "سجلات المشاريع والنقاشات والمهارات والذاكرة والإعدادات وتسجيلات دخول المواقع والنسخ الاحتياطية داخل التطبيق تنحذف نهائياً، ثم يقفل التطبيق. ما فيه رجعة.",
        ));
        s.say(l.t(
            "Your own project folders stay as they are.",
            "مجلدات مشاريعك على جهازك تبقى كما هي.",
        ));
        if inside > 0 {
            let what = tasks_in(l, inside);
            s.row(
                "you",
                say!(l, "{what} with no folder of their own", "{what} بدون مجلد خاص"),
                l.t(
                    "Their files are only inside the app, and go with it. Save a copy first if you want them.",
                    "ملفاتها داخل التطبيق فقط وتنحذف معه. احفظ نسخة أول إذا تبيها.",
                ),
            )
            .act(act(l.t("Save a copy", "احفظ نسخة"), "copy-data"));
        }
        s.field(
            "erase-word",
            l.t("To be sure, write: delete", "للتأكيد اكتب: احذف"),
            "",
        );
        if !c.ui.lock_says.is_empty() {
            s.row("bad", c.ui.lock_says.as_str(), "");
        }
        s.acts([act(l.t("Delete everything and close", "احذف كل شيء واقفل"), "erase-all").risk()]);
    });
}
fn tasks_in(l: Lang, n: usize) -> String {
    match (l, n) {
        (Lang::En, 1) => "1 project".into(),
        (Lang::En, _) => format!("{n} projects"),
        (_, 1) => "مشروع واحد".into(),
        (_, 2) => "مشروعان".into(),
        (_, 3..=10) => format!("{n} مشاريع"),
        _ => format!("{n} مشروعاً"),
    }
}
pub fn welcome(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let on: Vec<&str> = IDS.into_iter().filter(|m| uses(c, m)).collect();
    let off: Vec<&str> = IDS.into_iter().filter(|m| !uses(c, m)).collect();
    let busy = IDS.iter().any(|m| c.k.status.at(m).b("busy"));
    s.gap(20.0);
    s.add("logo");
    s.lead(
        l.t("Welcome to Batriq", "أهلاً بك في بطريق"),
        l.t(
            "Three members who work for you as one team, with your own accounts.",
            "ثلاثة أعضاء يعملون لك فريقاً واحداً، بحساباتك أنت.",
        ),
    );
    s.choice(
        "language",
        l.t("Language", "اللغة"),
        "",
        vec!["العربية".into(), "English".into()],
        i32::from(l == Lang::En),
    );
    if !on.is_empty() && !busy {
        s.acts([act(l.t("Begin", "ابدأ"), "first-done").go()]);
    }
    s.gap(8.0);
    IDS.iter().for_each(|m| person(s, c, m));
    let (a, b) = (names(l, &on), names(l, &off));
    s.dim(&if on.is_empty() {
        c.t("Get one member ready to begin.", "جهّز عضواً واحداً لتبدأ.")
    } else if off.is_empty() {
        c.t("The three are ready.", "الثلاثة جاهزين.")
    } else {
        say!(
            l,
            "{a} ready. {b} stays out of the team until you get it ready.",
            "جاهز: {a}. خارج الفريق حتى تجهّزه: {b}."
        )
    });
    s.acts([act(l.t("Bring my projects from the earlier version", "استورد مشاريعي من النسخة السابقة"), "import-old")
        .icon("folder")]);
    s.dim(l.t(
        "The sign-in happens in the company's own window. Batriq never sees or keeps the password.",
        "يتم الدخول في نافذة الشركة نفسها. لا يرى بطريق كلمة السر ولا يحفظها.",
    ));
    s.dim(whose_data(l, c).1);
}
/// Is his real work read here, or data that stand alone?
fn whose_data(l: Lang, c: &Ctx) -> (&'static str, &'static str) {
    if crate::about::his_own(c.e.data()) {
        ("ok", l.t("This copy works on your own projects and data", "هذه النسخة تشتغل على مشاريعك وبياناتك"))
    } else {
        (
            "you",
            l.t(
                "This copy has data of its own, apart from your main data",
                "لهذه النسخة بيانات لحالها، غير بياناتك الأساسية",
            ),
        )
    }
}
/// The build, how it came here, from where it runs, and where the data are.
fn about_rows(s: &mut Sheet, c: &Ctx) {
    use crate::about::{ABOUT, Way};
    let (l, a) = (c.l, &*ABOUT);
    let way = match a.way {
        Way::Portable => l.t("Portable", "محمولة"),
        Way::Installed => l.t("Installed", "مثبتة"),
        Way::Trial => l.t("A trial copy", "تجريبية"),
    };
    let build = format!("\u{2066}{}\u{2069}", a.build);
    s.row("gear", say!(l, "Build {build} · {way}", "البناء {build} · {way}"), a.exe.display().to_string())
        .act(act(l.t("Copy the details", "انسخ التفاصيل"), "copy-about"));
    let (sign, whose) = whose_data(l, c);
    s.row(sign, whose, c.e.data().display().to_string()).act(act(l.t("Open the folder", "افتح المجلد"), "data-folder"));
    if let Some(p) = &a.other {
        s.row(
            "you",
            l.t("Another build of Batriq is installed on this computer", "فيه نسخة ثانية من بطريق مثبتة على جهازك"),
            say!(
                l,
                "This is not it. That one is at {}, and stays as it is.",
                "هذه غيرها. المثبتة في {}، وباقية كما هي.",
                p.display()
            ),
        );
    }
}
/// The same without his name: it stands in the paths of his folders.
pub fn about_text(c: &Ctx) -> String {
    let a = &*crate::about::ABOUT;
    let me = std::env::var("USERPROFILE").unwrap_or_default();
    let plain = |p: &std::path::Path| {
        let s = p.display().to_string();
        if me.is_empty() { s } else { s.replace(&me, "%USERPROFILE%") }
    };
    format!(
        "Batriq {}\nbuild: {}\nway: {:?}\nprogram: {}\ndata: {} ({})\n",
        c.k.home.s("version"),
        a.build,
        a.way,
        plain(&a.exe),
        plain(c.e.data()),
        if crate::about::his_own(c.e.data()) { "main" } else { "separate" }
    )
}
/// Who can work now, who is at work, whose usage is nearly finished, and what renews first.
fn summary(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let of = |f: &dyn Fn(&str) -> bool| IDS.into_iter().filter(|m| f(m)).collect::<Vec<_>>();
    let busy: Vec<String> = c.k.working().iter().map(|q| q.s("member").to_string()).collect();
    let can = of(&|m| c.k.stands(m) == "ready" || (c.k.stands(m) == "site" && c.k.reach(m)));
    let work = of(&|m| busy.iter().any(|b| b == m));
    // whose share is gone is not «nearly»: his own card and the line above say so
    let low = of(&|m| can.contains(&m) && c.k.left_of(m).is_some_and(|n| n <= LOW));
    let next = IDS
        .iter()
        .flat_map(|m| windows(c, m).into_iter().filter(|w| w.b("resets")).map(move |w| (*m, w)))
        .min_by(|a, b| a.1.n("resets").total_cmp(&b.1.n("resets")));
    let none = || c.t("Nobody", "ولا أحد");
    let who = |x: &[&str]| if x.is_empty() { none() } else { names(l, x) };
    s.card("", |s| {
        s.row("ok", l.t("Available members", "الأعضاء المتاحون"), "")
            .side(who(&can), if can.is_empty() { "bad" } else { "" });
        s.row("on", l.t("Working now", "الأعضاء النشطون الآن"), "").side(who(&work), "");
        s.row(if low.is_empty() { "ring" } else { "you" }, l.t("Low remaining quota", "حصص قاربت على النفاد"), "")
            .side(who(&low), if low.is_empty() { "" } else { "you" });
        let when = next.map_or(c.t("Not available", "غير متوفر"), |(m, w)| {
            format!("{}{}{}", c.name(m), l.t(", ", "، "), when(l, w.n("resets") as i64))
        });
        s.row("clock", l.t("Next renewal", "أقرب تجدد"), "").side(when, "");
    });
}
pub fn team(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let out: Vec<&str> = IDS.into_iter().filter(|m| c.k.stands(m) == "out" && !c.k.no_way(m)).collect();
    let who = names(l, &out);
    s.lead(
        l.t("Team and usage", "الفريق والحصص"),
        if c.k.cut() {
            c.t(
                "This computer has no internet. They go on by themselves when it is back.",
                "جهازك بدون إنترنت. يكملون وحدهم أول ما يرجع.",
            )
        } else if out.is_empty() {
            c.t(
                "Each member works with your own subscription, through its official program or website.",
                "كل عضو يعمل باشتراكك أنت، عبر برنامجه الرسمي أو موقعه.",
            )
        } else if out.len() < 3 {
            say!(
                l,
                "The usage of {who} is finished. Their work goes to the others.",
                "نفدت حصة {who}. تنتقل المهام إلى الباقين."
            )
        } else {
            say!(l, "The usage of {who} is finished. They go on when it renews.", "نفدت حصة {who}. يكملون عند تجددها.")
        },
    );
    summary(s, c);
    helper(s, c);
    IDS.iter().for_each(|m| person(s, c, m));
    if c.k.room.b("id") {
        let r = c.room();
        model_rows(s, c, "room-model", &c.team(), |m| r.at("models").s(m).into());
        let t = c.called(r.s("id"), r.s("title"));
        s.dim(&say!(l, "The project: “{t}”", "المشروع: {t}"));
    }
    floor(s, c);
    let staff = c.e.see(|r| r.staff().iter().map(|x| x.name.clone()).collect::<Vec<_>>());
    s.row(
        "people",
        l.t("Specialists and teams", "الموظفون والفرق"),
        if staff.is_empty() {
            c.t("A tester, a designer or whoever you write. You need none.", "مختبِر أو مصمم أو اللي تكتبه. ومو لازم.")
        } else {
            staff.join(l.t(", ", "، "))
        },
    )
    .act(go(l.t("Open", "افتحهم"), "staff"));
    let links = c.e.see(|r| r.set.links.iter().map(|x| x.label().to_string()).collect::<Vec<_>>());
    s.row(
        "dot",
        l.t("More models", "نماذج إضافية"),
        if links.is_empty() {
            c.t(
                "On this computer, or a service you have a key for. You need none.",
                "على جهازك، أو خدمة عندك مفتاحها. ومو لازم.",
            )
        } else {
            links.join(l.t(", ", "، "))
        },
    )
    .act(go(l.t("Open", "افتحها"), "models"));
    s.row(
        "sum",
        l.t("Usage and budgets", "الاستهلاك والميزانية"),
        l.t(
            "What each used in each project, and a limit for the day or the month.",
            "كم استهلك كل واحد في كل مشروع، وحد لليوم أو للشهر.",
        ),
    )
    .act(go(l.t("Open", "افتحه"), "usage"));
    s.head(l.t("Who does each task", "توزيع المهام"));
    s.dim(l.t(
        "Nobody has a fixed part. Before each task they choose by what the member can do, what is left of its usage and what the task is, and write the reason in the plan. Whoever did it does not review it unless nobody else is left, and they tell you so.",
        "لا يوجد دور ثابت. قبل كل مهمة يختارون حسب قدرة العضو وحصته وطبيعة المهمة، ويكتبون السبب في الخطة. ومن نفّذ لا يراجع عمله إلا إذا لم يبقَ غيره، ويخبرونك بذلك.",
    ));
    s.acts([act(l.t("Read the usage and the state again", "حدّث الحصص والحالة"), "refresh").icon("back")]);
}
pub fn floor(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let now = c.k.home.n("floor") as u32;
    let all = batriq_engine::FLOORS;
    s.choice(
        "floor",
        l.t("Usage kept for yourself", "الحد المحجوز لك من الحصة"),
        l.t(
            "A member that reaches it stops, and its work goes to the others or waits for the renewal. The number comes from their programs and may be late, so it can go a little under. Your direct questions are not stopped.",
            "إذا وصل العضو إلى هذا الحد توقف، وانتقلت مهامه إلى زملائه أو انتظر التجدد. الرقم من برامجهم وقد يتأخر، فقد ينزل تحته قليلاً. لا يوقف هذا أسئلتك المباشرة.",
        ),
        all.iter().map(|n| if *n == 0 { c.t("None", "بدون") } else { format!("{n}%") }).collect(),
        all.iter().position(|n| *n == now).unwrap_or(0) as i32,
    )
    .look = "";
}

// ---- the memory ----
/// One list of notes. `key` is a project, a member, or empty for what every project is told.
pub fn notes(s: &mut Sheet, c: &Ctx, items: &[batriq_core::memory::Note], key: &str, hint: &str) {
    let l = c.l;
    let named = key;
    let key = if key.is_empty() { "all" } else { key };
    for n in items {
        let (id, text) = (&n.id, &n.text);
        if c.ui.note.as_deref() == Some(id) {
            let r = s.field(&format!("ed-{id}"), "", "");
            r.value = text.clone();
            r.act(act(l.t("Save", "احفظ"), cmd(&["note-save", key, id])).go());
            r.act(act(l.t("Cancel", "إلغاء"), "note-off"));
            continue;
        }
        let old = recall::stale(c, named, n);
        let r = match &old {
            Some(why) => s.row("clock", text.as_str(), why.as_str()),
            None => s.row("dot", text.as_str(), recall::origin(c, id)),
        };
        if old.is_some() {
            r.act(act(l.t("Still true", "ما زالت صحيحة"), cmd(&["note-sure", id])));
        }
        r.menu(act(l.t("Change", "عدّل"), cmd(&["note-edit", id])));
        r.menu(
            act(
                l.t("Delete", "احذف"),
                sure(
                    l.t("Delete this note?", "تحذف هذه الملاحظة؟"),
                    text,
                    l.t("Delete it", "احذفها"),
                    &cmd(&["note-drop", key, id]),
                ),
            )
            .risk(),
        );
    }
    s.field(&format!("note-{key}"), "", hint).act(act(l.t("Add", "أضف"), cmd(&["note-add", key])));
}
// ---- all projects ----
pub const SEARCH: &str = "search";
pub fn remove_act(l: Lang, id: &str, title: &str) -> Act {
    let note = l.t(
        "Your project's files do not change, and you can bring it back from “Removed” in “All projects”.",
        "ملفات مشروعك ما تتغيّر، وتقدر ترجّعه من «المُزالة» في «كل المشاريع».",
    );
    act(
        l.t("Remove from Batriq", "إزالة من بطريق"),
        sure_risk(
            l.t("Remove this project from the list?", "تشيل هذا المشروع من القائمة؟"),
            &format!("{title}\n{note}"),
            l.t("Remove from Batriq", "إزالة من بطريق"),
            &cmd(&["remove-room", id]),
        ),
    )
    .risk()
}
/// How many tasks each member has there, and how many of them are done.
pub fn threads(l: Lang, all: &[Value]) -> String {
    let count = |id: &str| {
        let mine: Vec<&Value> = all.iter().filter(|t| t[0] == id).collect();
        (mine.iter().filter(|t| t[1] == true).count(), mine.len())
    };
    let l: Vec<String> = IDS
        .iter()
        .map(|m| (m, count(m)))
        .filter(|x| x.1.1 > 0)
        .map(|(m, (d, n))| format!("{} {d}/{n}", name(l, m)))
        .collect();
    l.join(" · ")
}
/// What begins, or goes on, at a time.
pub fn scheduled(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let l1: Vec<&Value> =
        c.k.home.l("rooms").iter().filter(|r| ["scheduled", "renewal"].contains(&r.s("state"))).collect();
    if l1.is_empty() {
        return s.empty(
            "gemini",
            "sleep",
            l.t("Nothing has a time", "ما فيه شيء له موعد"),
            l.t(
                "Under “Start options” choose when they begin, and it shows here.",
                "من «خيارات البدء» اختر متى يبدؤون، ويطلع هنا.",
            ),
            vec![],
        );
    }
    s.lead(l.t("Scheduled", "المجدول"), l.t("Batriq has to be open at that time.", "لازم يكون بطريق مفتوحاً وقتها."));
    for r in l1 {
        let (word, tone) = standing(l, r);
        let note = if r.b("next") { when(l, r.n("next") as i64) } else { c.said(r.s("need")) };
        s.row("clock", c.called(r.s("id"), r.s("title")), note)
            .side(word, tone)
            .act(go(l.t("Open", "افتحه"), &cmd(&["room", r.s("id")])));
    }
}

// ---- the settings ----
pub const PARTS: [(&str, &str, &str); 8] = [
    ("gear", "General", "عام"),
    ("moon", "Appearance", "المظهر"),
    ("people", "How they work", "طريقة العمل"),
    ("you", "Permissions", "الصلاحيات"),
    ("save", "Your data", "بياناتك"),
    ("phone", "Your phone", "جوالك"),
    ("list", "Shortcuts", "الاختصارات"),
    ("heart", "About", "عن التطبيق"),
];
/// The key what he looks for in the settings is kept under.
pub const FIND: &str = "find-settings";
pub fn hue_names(l: Lang) -> Vec<String> {
    [("Blue", "أزرق"), ("Violet", "بنفسجي"), ("Teal", "فيروزي"), ("Rose", "وردي"), ("Graphite", "رمادي")]
        .map(|x| l.t(x.0, x.1).to_string())
        .into()
}
pub const HUES: [&str; 5] = ["", "violet", "teal", "rose", "graphite"];
/// What a choice of the look is saved as.
pub fn looks(k: &str) -> &'static [&'static str] {
    match k {
        "look" => &["system", "light", "dark"],
        "font" => &["", "segoe", "tahoma", "arial"],
        "begin" => &["new", "last", "projects"],
        "size" => &["small", "normal", "large", "largest"],
        "hue" => &HUES,
        _ => &["full", "soft", "none"],
    }
}
/// What a section puts back when he resets it.
pub fn keys_of(part: usize) -> &'static [&'static str] {
    match part {
        0 => &["notify", "keep-open", BEGIN],
        1 => &["look", "font", "size", "dense", "faces", "motion", "hue", "network", "simple", "panel-near"],
        6 => &[crate::desk::KEYS],
        _ => &[],
    }
}
/// The page he begins with, as it is kept.
pub const BEGIN: &str = "begin";
/// The fonts he may choose from. The first comes with the app, and the others are in every Windows.
const FONTS: [(&str, &str); 4] =
    [("", "IBM Plex Sans Arabic"), ("segoe", "Segoe UI"), ("tahoma", "Tahoma"), ("arial", "Arial")];
pub fn font(name: &str) -> &'static str {
    FONTS.iter().find(|f| f.0 == name).unwrap_or(&FONTS[0]).1
}
/// The keys that belong to writing and to the window, and stay as they are.
pub const KEYS: [(&str, &str, &str); 6] = [
    ("Ctrl Enter", "Do it, or start the project", "نفّذوا، أو ابدأ المشروع"),
    ("Enter", "A new line while you write", "سطر جديد وأنت تكتب"),
    ("/", "A ready example or a skill, while you write", "مثال جاهز أو مهارة، وأنت تكتب"),
    ("@", "A file of the project, while you write", "ملف من المشروع، وأنت تكتب"),
    ("F11", "The whole screen, and back", "ملء الشاشة، والرجوع منه"),
    ("Esc", "Closes what is open, or goes back", "يقفل المفتوح، أو يرجع"),
];
fn key_rows(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let his = c.prefs.get(crate::desk::KEYS);
    s.dim(l.t("They work with the Arabic keyboard and the English one.", "تشتغل والكيبورد عربي أو إنجليزي."));
    let one = |s: &mut Sheet, id: &str, w: &'static keys::Way| {
        let key = keys::key_at(&his, id);
        let r = s.row(w.icon, w.name(l), "");
        r.side(if key.is_empty() { c.t("No key", "بدون اختصار") } else { key.clone() }, "");
        r.menu(act(l.t("Change it", "غيّره"), cmd(&["key-change", id])).icon("pen"));
        if key != w.key {
            let to = w.key;
            r.menu(act(say!(l, "Back to {to}", "رجّعه إلى {to}"), cmd(&["key-back", id])).icon("back"));
        }
        if !key.is_empty() {
            r.menu(act(l.t("Take it off", "ألغِ الاختصار"), cmd(&["key-none", id])).icon("x"));
        }
    };
    keys::WAYS.iter().for_each(|w| one(s, w.id, w));
    s.fold("keys-code", l.t("In the editor", "في المحرر"), false, |s| {
        keys::EDITOR.iter().for_each(|w| one(s, &keys::code(w.id), w));
    });
    s.head(l.t("These stay as they are", "هذه ثابتة"));
    for (k, en, ar) in KEYS {
        s.row("dot", l.t(en, ar), "").side(k, "");
    }
}
/// It waits for the press that becomes the key.
pub fn key_over(s: &mut Sheet, c: &Ctx, id: &str) {
    let l = c.l;
    let Some(w) = keys::by_id(id) else { return };
    s.lead(w.name(l), l.t("Press the new key now.", "اضغط الاختصار الجديد الآن."));
    let now = keys::key_at(&c.prefs.get(crate::desk::KEYS), id);
    if !now.is_empty() {
        s.dim(&say!(l, "Now: {now}", "الحالي: {now}"));
    }
    if !c.ui.lock_says.is_empty() {
        s.row("bad", c.ui.lock_says.clone(), "");
    }
    s.acts([act(l.t("Leave it as it is", "خلّه كما هو"), "shut")]);
}
fn reset(s: &mut Sheet, c: &Ctx, part: usize) {
    let l = c.l;
    if keys_of(part).iter().all(|k| c.prefs.get(k).is_null()) {
        return;
    }
    let what = if part == 6 {
        l.t("Every key goes back to how it came.", "كل اختصار يرجع لوضعه الأصلي.")
    } else if part == 1 {
        l.t(
            "The look, the font and its size, the rows, the members, the motion, the colour and the place of the plan go back to how they came.",
            "المظهر والخط وحجمه والقوائم والشخصيات والحركة واللون ومكان الخطة ترجع لوضعها الأصلي.",
        )
    } else {
        l.t(
            "The notices, staying beside the clock and the first page go back to how they came. The language stays.",
            "التنبيهات والبقاء بجانب الساعة وصفحة البداية ترجع لوضعها الأصلي. اللغة ما تتغيّر.",
        )
    };
    s.gap(10.0);
    s.acts([act(
        l.t("Reset this section", "إعادة هذا القسم إلى الأصل"),
        sure(
            l.t("Reset this section?", "إعادة هذا القسم إلى الأصل؟"),
            &format!("{what}\n{}", l.t("Your projects are not touched.", "مشاريعك ما تتأثر.")),
            l.t("Reset", "رجّعه"),
            &cmd(&["reset", &part.to_string()]),
        ),
    )
    .icon("back")]);
}
pub fn settings(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let q = s.kept.text(FIND);
    if q.trim().is_empty() {
        let part = c.ui.settings.min(PARTS.len() - 1);
        s.lead(l.t(PARTS[part].1, PARTS[part].2), "");
        section(s, c, part);
        return reset(s, c, part);
    }
    s.lead(l.t("Search the settings", "البحث في الإعدادات"), "");
    let before = s.rows.len();
    for (i, p) in PARTS.iter().enumerate() {
        let mut all = Sheet::new(&s.kept);
        section(&mut all, c, i);
        // what stands between two lines, or in one card, is one setting
        let mut one: Vec<Vec<Row>> = vec![vec![]];
        for r in all.rows {
            if ["line", "gap", "slint"].contains(&r.kind) {
                one.push(vec![]);
            } else if let Some(l) = one.last_mut() {
                l.push(r);
            }
        }
        let named = crate::typing::has(l.t(p.1, p.2), &q);
        let says = |r: &Row| {
            let words = [&*r.title, &r.note, &r.side, &r.options.join(" ")].join(" ");
            crate::typing::has(&words, &q)
        };
        // of a list of short rows only those that say it
        let hits: Vec<Row> = if i == 6 {
            one.into_iter().flatten().filter(|r| named || says(r)).collect()
        } else {
            // the example of the look is not a setting
            one.into_iter()
                .filter(|b| !b.iter().any(|r| r.kind == "from") && b.iter().any(|r| says(r) || named))
                .flatten()
                .collect()
        };
        if !hits.is_empty() {
            s.head(l.t(p.1, p.2));
            s.rows.extend(hits);
        }
    }
    if s.rows.len() == before {
        s.dim(&say!(l, "Nothing in the settings says “{q}”.", "لا يوجد إعداد يطابق «{q}»."));
    }
}
fn section(s: &mut Sheet, c: &Ctx, part: usize) {
    let l = c.l;
    match part {
        0 => {
            s.choice(
                "language",
                l.t("Language", "اللغة"),
                "",
                vec!["العربية".into(), "English".into()],
                i32::from(l == Lang::En),
            );
            s.line();
            s.switch(
                "notify",
                l.t("Notify me in Windows", "نبّهني في ويندوز"),
                l.t(
                    "When they finish or need your decision, and the window is not in front of you.",
                    "عند الانتهاء أو الحاجة إلى قرارك، ونافذة بطريق ليست أمامك.",
                ),
                c.prefs.on("notify", true),
            );
            s.line();
            s.switch(
                "keep-open",
                l.t("Stay beside the clock when I close the window", "البقاء بجانب الساعة عند إغلاق النافذة"),
                l.t(
                    "What they are doing goes on. Off: closing the window ends the app.",
                    "يستمر العمل. وإذا أوقفت هذا الخيار، يُغلق التطبيق مع النافذة.",
                ),
                c.prefs.on("keep-open", true),
            );
            s.line();
            let how = c.prefs.text(BEGIN);
            s.choice(
                BEGIN,
                l.t("When it opens, show me", "أول ما يفتح، اعرض لي"),
                "",
                vec![
                    c.t("New project", "مشروع جديد"),
                    c.t("Where I was", "آخر مكان كنت فيه"),
                    c.t("All projects", "كل المشاريع"),
                ],
                looks(BEGIN).iter().position(|x| *x == how).unwrap_or(0) as i32,
            );
            s.line();
            let at = ["always", "battery", "never"].iter().position(|x| *x == c.k.home.s("power")).unwrap_or(1);
            s.choice(
                "power",
                l.t("Speed and power", "السرعة والطاقة"),
                l.t(
                    "Economy: one member at a time in each project, the files are read for search in the background, the characters are still, and usage is not looked at by itself. Balanced: the same only on battery. High: never, except when the computer is short of memory.",
                    "اقتصادي: عضو واحد في الوقت نفسه في كل مشروع، وقراءة الملفات للبحث تمشي على مهل، والشخصيات تهدأ، وما تنفحص الحصص وحدها. متوازن: نفس الشيء على البطارية فقط. عالي: ما يوفّر أبداً، إلا إذا قلّت ذاكرة الجهاز.",
                ),
                vec![c.t("Economy", "اقتصادي"), c.t("Balanced", "متوازن"), c.t("High", "عالي")],
                at as i32,
            );
            if c.k.home.b("saving") {
                s.dim(l.t("It is saving now.", "التوفير شغّال الآن."));
            }
        }
        1 => {
            s.card("", |s| {
                s.dim(l.t("How it looks now. An example only:", "هكذا سيظهر لك. مثال للعرض فقط:"));
                s.add("from").title(c.name("claude")).who("claude", "happy").side = "9:44".into();
                let r = s.add("text");
                r.text = l
                    .t(
                        "I wrote `index.html`, and the price table is next.",
                        "كتبت `index.html`، وأكمل الحين جدول الأسعار.",
                    )
                    .into();
            });
            let at = |k: &str, other: usize| {
                let now = c.prefs.text(k);
                looks(k).iter().position(|x| *x == now).unwrap_or(other) as i32
            };
            let look = at("look", 0);
            s.choice(
                "look",
                l.t("Look", "المظهر"),
                l.t("Light or dark, or as Windows is.", "فاتح أو داكن، أو يتبع وضع ويندوز."),
                vec![c.t("As Windows", "مثل ويندوز"), c.t("Light", "فاتح"), c.t("Dark", "داكن")],
                look,
            );
            s.line();
            s.choice(
                "simple",
                l.t("What the pages show", "تفاصيل الصفحات"),
                l.t(
                    "Simple hides the advanced parts of the plan and the options. Nothing stops, and what needs you still shows.",
                    "المبسط يخفي الأجزاء المتقدمة من الخطة والخيارات. ما يوقف شيء، واللي يحتاجك يظهر دائماً.",
                ),
                vec![c.t("Everything", "كل شيء"), c.t("Simple", "مبسط")],
                i32::from(c.simple()),
            );
            s.line();
            s.choice(
                "font",
                l.t("Font", "الخط"),
                "",
                FONTS
                    .iter()
                    .enumerate()
                    .map(|(i, f)| if i == 0 { c.t("Batriq", "بطريق") } else { f.1.into() })
                    .collect(),
                at("font", 0),
            );
            s.line();
            s.choice(
                "size",
                l.t("Size of the words", "حجم الخط"),
                l.t("In every page.", "في كل الصفحات."),
                vec![c.t("Smaller", "أصغر"), c.t("Normal", "عادي"), c.t("Large", "كبير"), c.t("Larger", "أكبر")],
                at("size", 1),
            );
            s.line();
            s.choice(
                "dense",
                l.t("Rows in the lists", "كثافة القوائم"),
                l.t("How far the rows are from each other.", "المسافة بين الصفوف."),
                vec![c.t("Roomy", "مريحة"), c.t("Close", "متقاربة")],
                i32::from(c.prefs.on("dense", false)),
            );
            s.line();
            s.choice(
                "panel-near",
                l.t("Where the plan stands", "مكان الخطة"),
                l.t("Drag its edge to make it wider.", "اسحب طرفها لتكبيرها."),
                vec![c.t("The far side", "الطرف البعيد"), c.t("Beside the list", "جنب القائمة")],
                i32::from(c.prefs.on("panel-near", false)),
            );
            s.line();
            s.switch(
                "faces",
                l.t("Show the members' characters", "أظهر الشخصيات"),
                l.t("When they are hidden, their names and states stay.", "إذا أخفيتها تبقى الأسماء والحالات."),
                c.prefs.on("faces", true),
            );
            s.line();
            s.choice(
                "motion",
                l.t("Motion", "الحركة"),
                l.t(
                    "Light: their poses change without motion. None: the panels do not slide either.",
                    "خفيفة: تتغيّر وضعياتهم بدون حركة. بدون: حتى اللوحات ما تنزلق.",
                ),
                vec![c.t("Full", "كاملة"), c.t("Light", "خفيفة"), c.t("None", "بدون")],
                at("motion", 0),
            );
            s.line();
            s.choice(
                "hue",
                l.t("Colour of what is picked", "لون التمييز"),
                l.t("For focus and links. The members keep their colours.", "للتركيز والروابط. ألوان الأعضاء ما تتغيّر."),
                hue_names(l),
                at("hue", 0),
            )
            .look = "list";
            s.line();
            s.switch(
                "network",
                l.t("The network of a project", "شبكة المشروع"),
                l.t(
                    "A living map of what your members do and send each other. When it is off its tab goes away, and the council works as it did.",
                    "خريطة حية لشغل أعضائك ووش يرسلون لبعض. إذا أطفأتها يختفي تبويبها، والمجلس يشتغل كما هو.",
                ),
                c.prefs.on("network", true),
            );
        }
        2 => {
            s.switch("study", l.t("Research before a project", "البحث قبل المشروع"), l.t("They gather sources from the internet before every big project, and Batriq opens them and makes sure. The start takes longer and uses more, and the subject of your request goes to search engines.", "يجمعون مصادر من الإنترنت قبل كل مشروع كبير، وبطريق يفتحها ويتأكد. يطوّل البداية ويستخدم من حصتك، وموضوع طلبك يروح لمحركات البحث."), c.k.home.b("study"));
            s.line();
            s.switch(
                "paint",
                l.t("Draw pictures with Gemini's program", "رسم الصور ببرنامج Gemini"),
                l.t(
                    "It draws them by itself on this computer, without opening its website.",
                    "يرسمها وحده على جهازك، بدون ما تفتح موقعه.",
                ),
                c.k.home.b("paint"),
            );
            s.line();
            floor(s, c);
            s.line();
            away::hours(s, c);
        }
        3 => {
            let full = c.k.home.b("full");
            s.card(if full { "you" } else { "" }, |s| {
                let r = s.row(
                    if full { "you" } else { "ok" },
                    if full { l.t("Full access to your computer: on", "صلاحية كاملة على جهازك: مفعّلة") } else { l.t("Full access to your computer: off", "صلاحية كاملة على جهازك: غير مفعّلة") },
                    if full {
                        l.t("They change the project and run commands without asking. A copy of the project's files is kept before every turn.", "يعدّلون المشروع ويشغّلون الأوامر بدون سؤال. قبل كل دور تُحفظ نسخة من ملفات المشروع.")
                    } else {
                        l.t("Now they write the text and the pictures, and the app saves them in the project. They run no commands.", "الآن يكتبون النص والصور، والتطبيق يحفظها في المشروع. ما يشغّلون أوامر.")
                    },
                );
                if full {
                    r.act(act(l.t("Take it back", "اسحب الصلاحية"), cmd(&["full", "off"])).go());
                } else {
                    let all = [
                        l.t(
                            "Claude, ChatGPT and Gemini will be able to run any command, install programs, and read, change and delete any file your Windows account can reach, without asking you, in all the projects of Batriq.",
                            "يستطيع Claude وChatGPT وGemini تشغيل أي أمر، وتثبيت البرامج، وقراءة أي ملف يصل إليه حسابك في ويندوز وتغييره وحذفه، دون سؤالك، وفي كل مشاريع بطريق.",
                        ),
                        l.t(
                            "We asked them to stay in the project's folder, and nothing forces them to. Backups cover the project's files only.",
                            "طلبنا منهم البقاء داخل مجلد المشروع، وما فيه شيء يمنعهم. والنسخ الاحتياطية لملفات المشروع فقط.",
                        ),
                    ];
                    r.act(act(l.t("Read what it means", "اقرأ ما تعنيه"), sure_risk(l.t("Full access to your computer", "صلاحية كاملة على جهازك"), &all.join("\n"), l.t("I understand, give it", "فهمت، أعطهم"), &cmd(&["full", "on"]))));
                }
            });
            s.row(
                "play",
                l.t("Running a project while it is tried", "تشغيل المشروع وقت التجربة"),
                l.t(
                    "Its permission belongs to each project alone. You find it under “Result” or “Files”.",
                    "إذنه يخص كل مشروع لحاله، وتلقاه في صفحة «النتيجة» أو «الملفات».",
                ),
            );
            s.line();
            let r = s.row(
                "gear",
                l.t("Each project has its own permissions", "لكل مشروع صلاحياته"),
                l.t(
                    "Reading only, writing, commands, the internet, and each member alone. In the menu of the project.",
                    "القراءة فقط، والكتابة، والأوامر، والإنترنت، وكل عضو لحاله. من قائمة المشروع.",
                ),
            );
            if c.k.room.b("id") {
                r.act(act(l.t("Open them", "افتحها"), cmd(&["go", "rights"])));
            }
            s.line();
            s.switch(
                "local",
                l.t("Local mode: nothing leaves this computer", "الوضع المحلي: ما يطلع شيء من جهازك"),
                l.t(
                    "Members who work over the internet stop at once, and nothing is searched or brought. What you have stays open to read.",
                    "الأعضاء اللي يعملون عبر الإنترنت يوقفون فوراً، ولا بحث ولا جلب. وكل ما عندك يبقى مفتوحاً للقراءة.",
                ),
                c.k.home.b("local"),
            );
            s.line();
            s.switch(
                "hide",
                l.t("Hide passwords and keys before sending", "احجب كلمات السر والمفاتيح قبل الإرسال"),
                l.t(
                    "In your messages and in the files they read. The value goes back into your own file by itself. Commands are apart: with them a member can read any file.",
                    "في رسائلك وفي الملفات اللي يقرؤونها. والقيمة ترجع في ملفك وحدها. الأوامر شيء ثاني: معها يقدر العضو يقرأ أي ملف.",
                ),
                c.k.home.b("hide"),
            );
            s.line();
            s.row(
                "mic",
                l.t("Where your voice goes", "وين يروح صوتك"),
                l.t(
                    "What you say into the microphone is turned into words by Microsoft, through Edge, and stops in local mode. Replies are read by Windows' own voices, on this computer.",
                    "كلامك في المايك يحوّله لكتابة مايكروسوفت عن طريق Edge، ويتوقف في الوضع المحلي. وقراءة الردود بأصوات ويندوز، على جهازك.",
                ),
            );
            s.line();
            lock_rows(s, c, c.code.on(), c.code.idle());
        }
        4 => {
            s.row(
                "folder",
                l.t("Everything is kept on this computer", "كل شيء محفوظ على جهازك"),
                c.e.data().display().to_string(),
            )
            .act(act(l.t("Open the folder", "افتح المجلد"), "data-folder"));
            wheres(s, c);
            s.line();
            seal_rows(s, c);
            s.line();
            history::copies(s, c);
            s.line();
            s.row(
                "save",
                l.t("A copy of all your data", "نسخة من كل بياناتك"),
                l.t(
                    "Projects, talks, skills and memory, in a folder you choose. Website sign-ins are left out.",
                    "المشاريع والنقاشات والمهارات والذاكرة، في مجلد تختاره. بدون تسجيلات دخول المواقع.",
                ),
            )
            .act(act(l.t("Save a copy", "احفظ نسخة"), "copy-data"));
            s.line();
            super::update::settings(s, c);
            s.line();
            s.row(
                "folder",
                l.t("A project saved in a file", "مشروع محفوظ في ملف"),
                l.t(
                    "Its files, notes and settings come into a new folder you choose the place of.",
                    "تجي ملفاته وذكرياته وإعداداته في مجلد جديد تختار مكانه.",
                ),
            )
            .act(act(l.t("Open it", "افتحه"), "parcel-in"));
            s.line();
            s.row(
                "back",
                l.t("Bring my projects from the earlier version", "استورد مشاريعي من النسخة السابقة"),
                l.t(
                    "They are copied here. The earlier version and its data stay as they are.",
                    "تنتسخ هنا. النسخة السابقة وبياناتها تبقى كما هي.",
                ),
            )
            .act(act(l.t("Bring them", "جيبها"), "import-old"));
            s.line();
            let r = s.row(
                "clock",
                l.t("Go back to an earlier version of a project", "ارجع لنسخة سابقة من مشروع"),
                l.t(
                    "From the timeline in each project: the whole project to any point, or a single file.",
                    "من «الخط الزمني» في كل مشروع: المشروع كامل إلى أي نقطة، أو ملف واحد.",
                ),
            );
            if c.k.room.b("id") {
                r.act(act(l.t("Open it", "افتحها"), "files-of"));
            }
            s.line();
            erase_rows(s, c);
        }
        5 => super::phone::page(s, c),
        6 => {
            key_rows(s, c);
        }
        _ => {
            let v = c.k.home.s("version");
            s.add("logo");
            s.row(
                "ok",
                say!(l, "Batriq, version {v}", "بطريق، الإصدار {v}"),
                l.t(
                    "Made in Rust and Slint. Everything is kept on this computer.",
                    "مكتوب بلغة Rust وواجهة Slint. كل شيء محفوظ على جهازك.",
                ),
            );
            about_rows(s, c);
            super::update::page(s, c);
            s.line();
            s.row(
                "heart",
                l.t("The app's health", "حالة التطبيق"),
                l.t(
                    "Its database, memory, leftovers and last errors, and a report without anything private.",
                    "قاعدة البيانات والذاكرة والبقايا وآخر الأخطاء، وتقرير بدون شيء خاص.",
                ),
            )
            .act(act(l.t("Look at it", "شوفها"), "health"));
            s.row("ring", l.t("Learn Batriq", "تعلّم بطريق"), l.t("Eight things to try.", "ثمانية أشياء تجربها."))
                .act(go(l.t("Open", "افتحها"), "learn"));
            s.row("book", l.t("Whose the ready skills are, and their licences", "أصحاب المهارات الجاهزة ورخصها"), "")
                .act(act(l.t("Open", "افتحها"), "credits"));
            s.row(
                "file",
                l.t("The licences of the parts this app is made of", "رخص المكتبات المستخدمة في التطبيق"),
                "",
            )
            .act(act(l.t("Open", "افتحها"), "licences"));
            s.add("slint");
        }
    }
}
/// One of the settings' parts as words for the palette.
pub fn part_name(l: Lang, i: usize) -> String {
    PARTS.get(i).map_or(String::new(), |p| capital(l, l.t(p.1, p.2).into()))
}
/// The moment he chose: today or tomorrow at that hour.
pub fn hour_of(s: &str) -> Option<i64> {
    use chrono::{Days, Local, NaiveTime, TimeZone};
    let s: String = s
        .trim()
        .chars()
        .map(|c| {
            c.to_digit(10)
                .or_else(|| "٠١٢٣٤٥٦٧٨٩".chars().position(|x| x == c).map(|n| n as u32))
                .and_then(|d| char::from_digit(d, 10))
                .unwrap_or(c)
        })
        .collect();
    let t = NaiveTime::parse_from_str(if s.is_empty() { "02:00" } else { &s }, "%H:%M").ok()?;
    let day = Local::now().date_naive();
    let at = |d: chrono::NaiveDate| Local.from_local_datetime(&d.and_time(t)).earliest().map(|x| x.timestamp_millis());
    at(day).filter(|x| *x > now()).or_else(|| at(day.checked_add_days(Days::new(1))?))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_key_does_two_things() {
        let ways = keys::WAYS.iter().map(|w| w.key);
        let mut all: Vec<&str> = KEYS.iter().map(|k| k.0).chain(ways).collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), KEYS.len() + keys::WAYS.len());
        assert!(FONTS.iter().zip(looks("font")).all(|(f, x)| f.0 == *x));
    }
    #[test]
    fn a_reset_puts_back_only_its_own_section() {
        assert!(keys_of(0).iter().all(|k| !keys_of(1).contains(k)));
        assert!(!keys_of(0).contains(&"language") && keys_of(3).is_empty() && keys_of(4).is_empty());
    }
    #[test]
    fn an_hour_is_always_to_come() {
        let day = 24 * 3600 * 1000;
        for h in ["00:00", "13:30", "٠٢:٠٠", ""] {
            let t = hour_of(h).expect(h);
            assert!(t > now() && t <= now() + day + 3600 * 1000, "{h}");
        }
        assert!(hour_of("25:00").is_none());
        assert!(hour_of("two").is_none());
    }
}
