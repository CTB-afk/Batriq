//! What the members may do in a project, what they ask leave for, and the record of what was done.
//! It only shows and passes on: the engine decides at the moment of each act.
use super::*;
use batriq_core::model::Op;
use batriq_core::words::brief;

/// The words of each kind of leave: its name, what a member says he wants, and what it means.
fn words_of(l: Lang, op: &str) -> (&'static str, &'static str, &'static str) {
    match op {
        "write" => (
            l.t("Write in the project's files", "الكتابة في ملفات المشروع"),
            l.t("write in the project", "يكتب في المشروع"),
            l.t("After a review, with a copy kept before every change.", "بعد المراجعة، ومع نسخة محفوظة قبل كل تغيير."),
        ),
        "commands" => (
            l.t("Run commands on this computer", "تشغيل أوامر على جهازك"),
            l.t("run commands on this computer", "يشغّل أوامر على جهازك"),
            l.t(
                "With commands a member can read, change and delete any file your account reaches.",
                "مع الأوامر يقدر العضو يقرأ ويغيّر ويحذف أي ملف يوصل له حسابك.",
            ),
        ),
        "web" => (
            l.t("Search the internet", "البحث في الإنترنت"),
            l.t("search the internet", "يبحث في الإنترنت"),
            l.t("The subject of your request goes to search engines.", "موضوع طلبك يروح لمحركات البحث."),
        ),
        "programs" => (
            l.t("Run a small program that works a file out", "تشغيل برنامج صغير للحساب"),
            l.t("run a small program", "يشغّل برنامجاً صغيراً"),
            l.t("Shut in: no internet, and none of your files.", "معزول: بدون إنترنت وبدون ملفاتك."),
        ),
        "tools" => (
            l.t("Use the added tools", "استخدام الأدوات المضافة"),
            l.t("use an added tool", "يستخدم أداة مضافة"),
            l.t(
                "Each tool also has its own answer, on its page. The stricter of the two holds.",
                "وكل أداة لها جوابها في صفحتها، والأشد بين الاثنين هو اللي يمشي.",
            ),
        ),
        _ => (
            l.t("Open the page to try it", "فتح الصفحة للتجربة"),
            l.t("open the page to try it", "يفتح الصفحة ويجرّبها"),
            l.t("In a hidden browser on this computer.", "في متصفح مخفي على جهازك."),
        ),
    }
}
fn asks(op: Op) -> bool {
    op != Op::Programs
}
/// Allow, ask, never: the place of each in the choice, as `rule_at` reads it back.
fn options(l: Lang, op: Op, project: bool) -> Vec<String> {
    let mut o = if project { vec![] } else { vec![l.t("As the project", "مثل المشروع").to_string()] };
    o.push(l.t("Allow", "اسمح").into());
    if asks(op) {
        o.push(l.t("Ask me", "اسألني").into());
    }
    o.push(l.t("No", "لا").into());
    o
}
/// What the place he pressed means, or None for “as the project”.
pub fn rule_at(op: Op, project: bool, i: usize) -> Option<batriq_core::model::Rule> {
    use batriq_core::model::Rule::*;
    let l = if asks(op) { vec![Allow, Ask, Never] } else { vec![Allow, Never] };
    let i = if project { Some(i) } else { i.checked_sub(1) };
    i.and_then(|i| l.get(i).copied())
}
fn place_of(op: Op, project: bool, rule: &str, usual: &str) -> i32 {
    let rule = match (rule, project) {
        ("", false) => return 0,
        ("", true) => usual,
        (r, _) => r,
    };
    let at = match (rule, asks(op)) {
        ("allow", _) => 0,
        ("ask", true) | ("never", false) => 1,
        _ => 2,
    };
    at + i32::from(!project)
}
/// The task or the goal a leave is for, by its own name.
fn for_what(c: &Ctx, g: &Value) -> String {
    let t = c.room().l("tasks").iter().find(|t| t.s("id") == g.s("task"));
    let goal = t.and_then(|t| t.l("goals").iter().find(|x| x.s("id") == g.s("goal")));
    let name = brief(goal.map_or_else(|| t.map_or("", |t| t.s("text")), |x| x.s("title")), 60);
    if goal.is_some() {
        say!(c.l, "For “{name}” only, and it ends with it.", "للهدف «{name}» فقط، وينتهي معه.")
    } else {
        say!(c.l, "For the task “{name}”, and it ends with it.", "للمهمة «{name}»، وينتهي معها.")
    }
}
pub fn page(s: &mut Sheet, c: &Ctx) {
    let (l, r) = (c.l, c.room());
    if !r.b("id") {
        return s.empty("claude", "listen", l.t("Open a project first", "افتح مشروعاً أولاً"), "", vec![]);
    }
    let rights = r.at("rights");
    let read = rights.b("readOnly");
    s.lead(l.t("Project permissions", "صلاحيات المشروع"), c.called(r.s("id"), r.s("title")));
    s.acts([act(l.t("Back to the project", "ارجع للمشروع"), cmd(&["go", "room"]))]);
    // what is given for a while comes first: it is what he may want to take back now
    let grants = rights.l("grants");
    if !grants.is_empty() {
        s.head(l.t("Given for now", "أذونات مؤقتة الآن"));
        for g in grants {
            let (who, what) = (c.name(g.s("member")), words_of(l, g.s("op")).1);
            s.row("clock", say!(l, "{who} may {what}", "{who} {what}"), for_what(c, g))
                .act(act(l.t("Take it back", "اسحبه"), cmd(&["grant-back", g.s("id")])).risk());
        }
    }
    s.card(if read { "you" } else { "" }, |s| {
        s.switch(
            "read-only",
            l.t("Read only", "للقراءة فقط"),
            l.t(
                "They read, discuss and suggest. Nothing in the project's files changes, and no command is run.",
                "يقرؤون ويناقشون ويقترحون. ما يتغيّر شيء في ملفات المشروع، وما يشتغل أي أمر.",
            ),
            read,
        );
    });
    let shut = rights.b("shut");
    s.card(if shut { "you" } else { "" }, |s| {
        s.switch(
            "shut-in",
            l.t("I don't trust this project's code", "ما أثق بكود هذا المشروع"),
            l.t(
                "Its tests run only inside walls Windows keeps: no internet, none of your files or keys, half the processor and 2 GB at most. The members run no commands, and its server and packaging stay off. A tool Windows cannot shut in is not run at all.",
                "اختباراته تشتغل داخل عزل من ويندوز نفسه: بدون إنترنت، وبدون ملفاتك ومفاتيحك، وبنص المعالج و2 غيغابايت كحد أعلى. الأعضاء ما يشغّلون أوامر، وخادمه وتجهيزه متوقفين. والأداة اللي ما يقدر ويندوز يعزلها ما تشتغل أبداً.",
            ),
            shut,
        );
    });
    if c.k.home.b("local") {
        s.row(
            "you",
            l.t("Local mode is on for the whole app", "الوضع المحلي مفعّل في كل التطبيق"),
            l.t("Nobody who works over the internet is asked now.", "ما يُسأل أي عضو يعمل عبر الإنترنت الآن."),
        );
    }
    s.head(l.t("What they may do here", "وش يقدرون يسوون هنا"));
    let powers = c.k.home.b("full") || r.b("auto");
    for (i, op) in Op::ALL.into_iter().enumerate() {
        if i > 0 {
            s.line();
        }
        let usual = if op == Op::Commands && !powers { "never" } else { "allow" };
        let (name, _, note) = words_of(l, op.id());
        let now = place_of(op, true, rights.at("rules").s(op.id()), usual);
        s.choice(&cmd(&["rule", op.id(), ""]), name, note, options(l, op, true), now);
        if op == Op::Commands && now < 2 {
            s.switch(
                "apart",
                l.t("Work in a separate copy", "يشتغلون في نسخة منفصلة"),
                l.t(
                    "Each one runs commands in a copy of the project. What changed comes back through a check of conflicts with your files. Hidden files and node_modules are not in the copy.",
                    "كل واحد يشغّل أوامره في نسخة من المشروع، واللي تغيّر يرجع بعد فحص التعارض مع ملفاتك. الملفات المخفية و node_modules ما تنتسخ.",
                ),
                r.b("apart"),
            );
        }
        if op == Op::Tools && now < 2 {
            hub::here(s, c);
        }
    }
    s.fold("rights-bounds", l.t("Reading, deleting, and what is outside the project", "القراءة والحذف، وما هو خارج المشروع"), false, |s| {
        s.row(
            "file",
            l.t("Reading", "القراءة"),
            l.t(
                "They read the project's files, except those you closed under “Not to be read” beside the plan. Keys in them are hidden while “Hide passwords and keys” is on in the settings.",
                "يقرؤون ملفات المشروع، إلا اللي قفلته من «ممنوع قراءته» بجانب الخطة. والمفاتيح اللي فيها تنحجب ما دام «احجب كلمات السر» مفعّلاً في الإعدادات.",
            ),
        );
        s.row(
            "you",
            l.t("Deleting", "الحذف"),
            l.t(
                "Without commands a member cannot delete a file: he only writes, and what was there is kept. With commands he can.",
                "بدون الأوامر ما يقدر العضو يحذف ملفاً: يكتب فقط، والقديم محفوظ. ومع الأوامر يقدر.",
            ),
        );
        s.row(
            "folder",
            l.t("Outside the project", "خارج المشروع"),
            l.t(
                "The same: closed without commands. With commands nothing on this computer holds him back but your account, so there is no switch that would promise it.",
                "نفس الشيء: مقفل بدون الأوامر. ومع الأوامر ما يمنعه إلا حدود حسابك في ويندوز، فما حطينا زراً يوعدك بشيء ما نضمنه.",
            ),
        );
    });
    s.dim(l.t(
        "“Ask me” makes the goal wait for you while the others go on. If you have left the project to them, no answer means no.",
        "«اسألني» توقف الهدف حتى تجاوب، والباقون يكملون. وإذا كنت مسلّمهم المشروع فعدم ردك يعني لا.",
    ));
    s.head(l.t("For each member", "لكل عضو"));
    s.dim(l.t("The stricter of the two holds.", "الأشد بين الاثنين هو اللي يمشي."));
    for m in r.l("team").iter().filter_map(Value::as_str) {
        let his = rights.at("members").at(m);
        let n = Op::ALL.iter().filter(|o| his.b(o.id())).count();
        let note = if n == 0 {
            c.t("As the project", "مثل المشروع")
        } else {
            let who = c.name(m);
            {
                let all = Op::ALL.len();
                say!(l, "{n} of {all} set for {who} alone", "{n} من {all} تخص {who} وحده")
            }
        };
        s.fold_with(&format!("rights-{}-{m}", r.s("id")), c.name(m), note, false, |s| {
            for op in Op::ALL {
                let now = place_of(op, false, his.s(op.id()), "");
                s.choice(&cmd(&["rule", op.id(), m]), words_of(l, op.id()).0, "", options(l, op, false), now);
            }
        });
    }
    s.gap(8.0);
    s.row(
        "list",
        l.t("The record of what they did", "سجل ما سوّوه"),
        l.t("Permissions, files and commands, without any secret in it.", "الأذونات والملفات والأوامر، بدون أي سر."),
    )
    .act(act(l.t("Open it", "افتحه"), "log-of"));
}

// ---- they ask ----
/// Every leave that is waited for in this task.
pub fn wishes<'a>(c: &'a Ctx) -> Vec<&'a Value> {
    let id = batriq_core::scene::current(c.room()).map_or("", |t| t.s("id"));
    c.room().at("rights").l("asks").iter().filter(|w| w.b("tool") || w.s("task") == id).collect()
}
pub fn wish_card(s: &mut Sheet, c: &Ctx, w: &Value) {
    let l = c.l;
    let (who, op) = (c.name(w.s("member")), w.s("op"));
    if w.b("tool") {
        return hub::wish(s, c, w);
    }
    let (_, what, note) = words_of(l, op);
    s.card("you", |s| {
        let title = brief(w.s("title"), 70);
        let about = if w.b("goal") {
            say!(l, "For “{title}”.", "للهدف «{title}».")
        } else {
            say!(l, "For the task “{title}”.", "للمهمة «{title}».")
        };
        let file = w.s("file");
        let about = if file.is_empty() || file == w.s("title") {
            about
        } else {
            say!(l, "{about} The file: {file}", "{about} الملف: {file}")
        };
        s.row("you", say!(l, "{who} asks leave to {what}", "{who} يطلب إذنك: {what}"), about);
        s.dim(note);
        s.dim(match op {
            "write" => l.t(
                "If you refuse, this goal stops and stays for you to decide.",
                "إذا رفضت يوقف هذا الهدف ويبقى لقرارك.",
            ),
            "commands" => l.t(
                "If you refuse, the work goes on without commands: the member writes the file and the app saves it.",
                "إذا رفضت يكمل بدون أوامر: يكتب الملف والتطبيق يحفظه.",
            ),
            "web" => l.t("If you refuse, they go on with what they know.", "إذا رفضت يكملون بما يعرفونه."),
            _ => l.t("If you refuse, the page is not tried.", "إذا رفضت ما تنجرّب الصفحة."),
        });
        let answer = |a: &str, whole: &str| cmd(&["wish", w.s("id"), a, whole]);
        let mut a = vec![];
        if w.b("goal") {
            a.push(act(l.t("Allow for this goal", "اسمح لهذا الهدف"), answer("yes", "goal")).go());
            a.push(act(l.t("Allow for this task", "اسمح لهذه المهمة"), answer("yes", "task")));
        } else {
            a.push(act(l.t("Allow for this task", "اسمح لهذه المهمة"), answer("yes", "task")).go());
        }
        a.push(act(l.t("Refuse", "ارفض"), answer("no", "goal")));
        s.acts(a);
    });
}

// ---- the record ----
const KINDS: [&[&str]; 4] = [
    &[],
    &["tool", "rule", "ask", "yes", "no", "back", "ended", "reach", "seat", "secret", "kept"],
    &["file", "joined", "clash", "restore", "look"],
    &["command", "ship", "shipped"],
];
fn deed(l: Lang, c: &Ctx, d: &Value) -> (&'static str, String, String) {
    let (what, note, by) = (d.s("what"), d.s("note"), c.name(d.s("by")));
    let does = words_of(l, what).1;
    let (first, rest) = note.split_once(' ').unwrap_or((note, ""));
    let whom =
        |id: &str| if id.is_empty() { l.t("the team", "الفريق").to_string() } else { c.name(id).to_string() };
    let whose = whom(first);
    let tool = |at: &str| {
        let (name, tool) = hub::called(c, at);
        format!("{name} · {tool}")
    };
    match d.s("kind") {
        "tool" => (
            if d.b("ok") { "ok" } else { "ring" },
            if d.b("ok") {
                say!(l, "{by} used the tool {}", "{by} استخدم الأداة {}", tool(what))
            } else {
                say!(l, "{by} did not get the tool {}", "{by} ما حصّل الأداة {}", tool(what))
            },
            c.said(note),
        ),
        "ask" if what == "tools" => {
            ("you", say!(l, "{by} asked for the tool {}", "{by} طلب الأداة {}", tool(note)), String::new())
        }
        "yes" if what == "tools" => {
            ("ok", say!(l, "You allowed {whose} the tool {}", "سمحت لـ {whose} بالأداة {}", tool(rest)), String::new())
        }
        "no" if what == "tools" => {
            ("bad", say!(l, "You refused {whose} the tool {}", "رفضت لـ {whose} الأداة {}", tool(rest)), String::new())
        }
        _ if what == "tools-here" => (
            "gear",
            if d.b("ok") {
                say!(l, "{} may be used in this project", "{} تُستخدم في هذا المشروع", hub::called(c, note).0)
            } else {
                say!(l, "{} is left out of this project", "{} موقوفة في هذا المشروع", hub::called(c, note).0)
            },
            String::new(),
        ),
        "ship" => (
            "play",
            say!(l, "You let version {what} be made ready", "سمحت بتجهيز الإصدار {what} للتسليم"),
            String::new(),
        ),
        "shipped" => (
            if d.b("ok") { "ok" } else { "bad" },
            if d.b("ok") {
                say!(l, "Version {what} was made ready", "تجهّز الإصدار {what}")
            } else {
                say!(l, "Version {what} was not made ready", "ما تجهّز الإصدار {what}")
            },
            String::new(),
        ),
        "phone" => (
            "phone",
            match what {
                "yes" => c.t("You allowed it from your phone", "سمحت من جوالك"),
                "no" => c.t("You refused it from your phone", "رفضت من جوالك"),
                "stop" => c.t("You stopped them from your phone", "أوقفتهم من جوالك"),
                _ => c.t("You wrote to them from your phone", "كتبت لهم من جوالك"),
            },
            note.into(),
        ),
        "file" => ("file", say!(l, "{by} wrote {what}", "{by} كتب {what}"), String::new()),
        "command" => (
            "play",
            say!(l, "{by} ran: {what}", "{by} شغّل: {what}"),
            match d.at("ok").as_bool() {
                Some(true) => c.t("It succeeded", "نجح"),
                Some(false) => c.t("It failed", "فشل"),
                None => c.t("Its end is not known", "نهايته غير معروفة"),
            },
        ),
        "ask" => ("you", say!(l, "{by} asked leave to {does}", "{by} طلب إذنك: {does}"), note.into()),
        "yes" => ("ok", say!(l, "You allowed it: {whose} may {does}", "سمحت: {whose} {does}"), rest.into()),
        "no" => ("bad", say!(l, "You refused: {whose} may not {does}", "رفضت: {whose} {does}"), rest.into()),
        "back" => {
            ("back", say!(l, "You took it back from {whose}: {does}", "سحبت الإذن من {whose}: {does}"), String::new())
        }
        "ended" => ("clock", say!(l, "The leave of {by} ended: {does}", "انتهى إذن {by}: {does}"), String::new()),
        "reach" => (
            "gear",
            match what {
                "here" => c.t("You kept the project's data on this computer", "خليت بيانات المشروع على جهازك فقط"),
                "wide" => c.t("You allowed the services you added", "سمحت للخدمات اللي أضفتها"),
                _ => c.t("Your accounts and this computer only", "حساباتك وجهازك فقط"),
            },
            String::new(),
        ),
        "seat" => (
            "gear",
            match what {
                "model" => {
                    say!(l, "A model in his place in this project. {note}", "نموذج مكانه في هذا المشروع. {note}")
                }
                "own" => say!(l, "He works himself in this project. {note}", "يشتغل بنفسه في هذا المشروع. {note}"),
                _ => say!(l, "As in the other projects. {note}", "مثل باقي المشاريع. {note}"),
            },
            String::new(),
        ),
        "secret" => (
            "you",
            say!(l, "Hidden before {by} got the question: {what}", "انحجب قبل ما يوصل السؤال إلى {by}: {what}"),
            c.t("Passwords or keys. Their values are not kept here.", "كلمات سر أو مفاتيح. قيمها ما تنحفظ هنا."),
        ),
        "kept" => (
            "you",
            say!(
                l,
                "Kept from {by} before the question was sent: {what}",
                "استُثني قبل ما يوصل السؤال إلى {by}: {what}"
            ),
            c.t("Files or words you said are not to be read.", "ملفات أو كلمات منعت قراءتها."),
        ),
        "joined" => {
            ("ok", say!(l, "Two changes to {what} were put together", "انجمع تعديلان على {what}"), String::new())
        }
        "clash" => (
            "you",
            say!(l, "Two changed {what} in the same place", "تغيّر {what} من جهتين في نفس المكان"),
            String::new(),
        ),
        "look" => ("pen", say!(l, "You changed the look: {what}", "غيّرت الشكل: {what}"), note.into()),
        "restore" => ("back", say!(l, "You went back to “{what}”", "رجعت إلى «{what}»"), note.into()),
        _ if what == "apart" => (
            "gear",
            if note == "on" {
                c.t("Commands run in a separate copy", "الأوامر تشتغل في نسخة منفصلة")
            } else {
                c.t("Commands run in the project itself", "الأوامر تشتغل في المشروع نفسه")
            },
            String::new(),
        ),
        _ if what == "stopped" => ("you", c.t("You stopped the project", "أوقفت المشروع"), String::new()),
        _ if what == "shut" => (
            "you",
            if note == "on" {
                c.t("You had the project's code shut in", "عزلت كود المشروع")
            } else {
                c.t("You trusted the project's code", "وثقت بكود المشروع وألغيت العزل")
            },
            String::new(),
        ),
        _ if what == "readonly" => (
            "you",
            if note == "on" {
                c.t("You made the project read only", "جعلت المشروع للقراءة فقط")
            } else {
                c.t("You ended “read only”", "ألغيت «للقراءة فقط»")
            },
            String::new(),
        ),
        _ => {
            let (m, rule) = if rest.is_empty() { ("", first) } else { (first, rest) };
            let m = whom(m);
            let rule = match rule {
                "allow" => l.t("allowed", "مسموح"),
                "ask" => l.t("asks you", "يسألك"),
                "never" => l.t("not allowed", "ممنوع"),
                _ => l.t("as usual", "مثل المعتاد"),
            };
            ("gear", format!("{}: {rule}", words_of(l, what).0), say!(l, "For {m}", "يخص {m}"))
        }
    }
}
pub fn log(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let all = c.room().l("log");
    let open = s.kept.opened("log").unwrap_or(false);
    if all.is_empty() && !open {
        return;
    }
    s.fold_with(
        "log",
        l.t("What was done, and the permissions", "سجل الأفعال والأذونات"),
        all.len().to_string(),
        false,
        |s| {
            let at = s.kept.text("log-kind").parse::<usize>().unwrap_or(0).min(KINDS.len() - 1);
            let names =
                [l.t("All", "الكل"), l.t("Permissions", "الأذونات"), l.t("Files", "الملفات"), l.t("Commands", "الأوامر")];
            s.choice("log-kind", "", "", names.map(String::from).into(), at as i32);
            let l_: Vec<&Value> = all.iter().rev().filter(|d| at == 0 || KINDS[at].contains(&d.s("kind"))).collect();
            if l_.is_empty() {
                s.dim(l.t("Nothing of this kind yet.", "ما فيه شيء من هذا النوع للحين."));
            }
            // the last hundred are enough to look at; the rest is in the project's record
            for d in l_.iter().take(100) {
                let (sign, title, note) = deed(l, c, d);
                let at = chrono::DateTime::parse_from_rfc3339(d.s("at")).map_or(0, |t| t.timestamp_millis());
                s.row(sign, title, note).side(when(l, at), "");
            }
            if l_.len() > 100 {
                let n = l_.len();
                s.dim(&say!(l, "The last 100 of {n}.", "آخر 100 من {n}."));
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use batriq_core::model::Rule;
    #[test]
    fn what_he_presses_is_what_is_shown() {
        for op in Op::ALL {
            for project in [true, false] {
                let n = options(Lang::En, op, project).len();
                for i in 0..n {
                    let id = rule_at(op, project, i).map_or("", |r| match r {
                        Rule::Allow => "allow",
                        Rule::Ask => "ask",
                        Rule::Never => "never",
                    });
                    assert_eq!(place_of(op, project, id, "allow"), i as i32, "{op:?} {project} {i}");
                }
                assert_eq!(rule_at(op, project, n), None);
            }
        }
        assert_eq!(place_of(Op::Commands, true, "", "never"), 2);
    }
}
