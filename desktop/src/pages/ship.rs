//! Getting a project ready to be handed over: what will happen, how each line went and why, and the package on his computer.
//! Sending it anywhere is his to decide, and nothing here does it.
use super::*;
use batriq_core::ship::{Check, Ship, Step, next};
use batriq_core::words::brief;
use batriq_engine::ship::Before;

/// The box with the words of a commit.
pub const WORDS: &str = "ship-words";
/// What he set on this page. It is gone when he opens another project.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shipping {
    pub room: String,
    /// He looks at the plan again although one was made.
    pub plan: bool,
    pub bump: usize,
    pub untested: bool,
    pub out: Vec<String>,
    pub fine: Vec<String>,
    /// The files that would go into a commit, once git was asked.
    pub commit: Option<Vec<String>>,
}
pub const BUMPS: [&str; 3] = ["fix", "add", "big"];
fn title(l: Lang, key: &str) -> &'static str {
    let en = match key {
        "tests" => "Tests",
        "build" => "The final build",
        "installer" => "Installer",
        "docs" => "Documents",
        "licences" => "Licences of packages",
        "secrets" => "Secrets",
        "private" => "Private files",
        "package" => "The package",
        _ => "The package, unpacked and tried",
    };
    l.t(en, batriq_core::ship::name_of(key))
}
/// The engine's sentences, one after another, in his language.
fn told(l: Lang, note: &str) -> String {
    if l == Lang::Ar || said(l, note) != note {
        return said(l, note);
    }
    note.split_inclusive(". ").map(|p| said(l, p.trim()) + if p.ends_with(' ') { " " } else { "" }).collect()
}
fn sign(s: Step) -> &'static str {
    match s {
        Step::Good => "ok",
        Step::Note => "warn",
        Step::Bad => "bad",
        Step::Run => "clock",
        _ => "ring",
    }
}
fn secs(l: Lang, n: f64) -> String {
    let n = n.round().max(1.0) as u64;
    if n < 60 { say!(l, "{n} s", "{n} ث") } else { say!(l, "{} min", "{} د", n.div_ceil(60)) }
}
fn line(s: &mut Sheet, l: Lang, x: &Check) {
    let mut note = match x.step {
        Step::Wait => String::new(),
        Step::Run => [l.t("Going on now", "يشتغل الآن").to_string(), x.note.clone()]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        _ => told(l, &x.note),
    };
    if x.secs >= 1.0 {
        note += &format!(" · {}", secs(l, x.secs));
    }
    if ["private", "docs"].contains(&x.key.as_str()) && !x.list.is_empty() {
        // a name that begins with a dot keeps it on its own side
        let l_: Vec<String> = x.list.iter().take(8).map(|f| format!("\u{200e}{f}\u{200e}")).collect();
        note += &format!("\n{}", l_.join(l.t(", ", "، ")));
    } else if matches!(x.step, Step::Note | Step::Bad) {
        for t in x.list.iter().take(6) {
            note += &format!("\n• {}", brief(&told(l, t), 220));
        }
        if x.list.len() > 6 {
            note += &say!(l, "\nand {} more", "\nو{} غيرها", x.list.len() - 6);
        }
    }
    s.row(sign(x.step), title(l, &x.key), note);
}
fn kind(l: Lang, k: &str) -> &'static str {
    match k {
        "site" => l.t("a site", "موقع"),
        "node" => l.t("a Node.js project", "مشروع Node.js"),
        "rust" => l.t("a Rust program", "برنامج Rust"),
        "dotnet" => l.t("a .NET program", "برنامج .NET"),
        "go" => l.t("a Go program", "برنامج Go"),
        "python" => l.t("a Python project", "مشروع Python"),
        _ => l.t("files, handed over as they are", "ملفات تتسلّم كما هي"),
    }
}
pub fn page(s: &mut Sheet, c: &Ctx) {
    let (l, r) = (c.l, c.room());
    let id = r.s("id").to_string();
    let last = c.e.see(|e| e.get(&id).and_then(|r| r.ships.last().cloned()));
    let mine = if c.ui.ship.room == id { c.ui.ship.clone() } else { Shipping { bump: 1, ..Default::default() } };
    match last {
        Some(x) if x.state == Step::Run => going(s, l, &x),
        Some(x) if !mine.plan => ended(s, c, &x, &mine),
        _ => match c.e.see(|e| e.before_ship(&id)) {
            Ok(b) => plan(s, c, &b, &mine),
            Err(e) => {
                s.lead(c.t("Get it ready to hand over", "جهّز للتسليم"), "");
                s.row("bad", c.said(&e.text), "");
            }
        },
    }
}
fn plan(s: &mut Sheet, c: &Ctx, b: &Before, x: &Shipping) {
    let (l, p, r) = (c.l, &b.plan, c.room());
    s.lead(
        l.t("Get it ready to hand over", "جهّز للتسليم"),
        format!("{} · {}", c.called(r.s("id"), r.s("title")), kind(l, p.kind)),
    );
    if p.empty {
        s.empty(
            "chatgpt",
            "think",
            l.t("Nothing to hand over yet", "ما فيه شيء يتسلّم بعد"),
            l.t(
                "Once the project has files, it is made ready from here.",
                "أول ما يكون في المشروع ملفات، تجهّزه من هنا.",
            ),
            vec![go(l.t("Back to the talk", "ارجع للمحادثة"), "room")],
        );
        return;
    }
    if p.was.is_empty() {
        s.row(
            "dot",
            l.t("This is version 1.0.0", "هذا الإصدار 1.0.0"),
            l.t("The project had no number until now.", "المشروع كان بدون رقم إصدار."),
        );
    } else {
        let of = |i: usize, en: &str, ar: &str| format!("{} {}", l.t(en, ar), next(&p.was, BUMPS[i]));
        let all = [of(0, "Fix", "إصلاح"), of(1, "Addition", "إضافة"), of(2, "Large change", "تغيير كبير")];
        let now = say!(l, "Now {}", "الحالي {}", p.was);
        s.choice("ship-bump", l.t("Version", "رقم الإصدار"), now, all.to_vec(), x.bump.min(2) as i32);
    }
    s.head(l.t("What will happen", "اللي بيصير"));
    if p.tests.is_empty() {
        s.row("ring", title(l, "tests"), l.t("The project has none.", "ما فيه اختبارات في المشروع."));
    } else {
        s.switch("ship-tests", title(l, "tests"), p.tests.join(l.t(", ", "، ")), !x.untested);
    }
    match &p.build {
        None => s.row(
            "dot",
            title(l, "build"),
            l.t("Not needed: its files are used as they are", "ما يحتاج: ملفاته تُستخدم كما هي"),
        ),
        Some(j) => match &j.missing {
            Some(why) => s.row("bad", title(l, "build"), format!("{} · {}", j.command, c.said(why))),
            None => s.row("dot", title(l, "build"), j.command.clone()),
        },
    };
    match &p.installer {
        None => s.row(
            "ring",
            title(l, "installer"),
            l.t(
                "The project is not set up for one. You get a copy that runs from its folder.",
                "المشروع ما فيه إعداد له. تاخذ نسخة تشتغل من مجلدها.",
            ),
        ),
        Some(j) => s.row(
            if j.missing.is_some() { "ring" } else { "dot" },
            title(l, "installer"),
            j.missing.as_ref().map_or(j.command.clone(), |w| c.said(w)),
        ),
    };
    let readme = if p.papers.contains(&"readme") {
        l.t("README is there", "README موجود")
    } else {
        l.t("The app writes a README from what it knows of the project", "التطبيق يكتب README من بيانات المشروع")
    };
    s.row(
        "dot",
        title(l, "docs"),
        format!(
            "{readme} · {}",
            l.t("the list of changes is written from the finished tasks", "وسجل التغييرات من المهام المنتهية")
        ),
    );
    s.row(
        "dot",
        l.t("Secrets, licences and private files", "الأسرار والرخص والملفات الخاصة"),
        l.t(
            "Anything that looks like a key stops it. Your private files stay out.",
            "أي شيء يشبه مفتاحاً سرياً يوقفها. وملفاتك الخاصة تبقى برّا.",
        ),
    );
    s.row(
        "dot",
        l.t("One package, unpacked and tried in an empty folder", "حزمة مضغوطة، تنفك وتتجرّب في مجلد نظيف"),
        "",
    );
    if !x.out.is_empty() {
        s.row("file", l.t("You leave out", "بتخلّي برّا"), x.out.join(l.t(", ", "، ")));
    }
    if !p.papers.contains(&"docs") {
        s.row(
            "ring",
            l.t("There is no guide for whoever uses it", "ما فيه دليل استخدام"),
            l.t(
                "The team can write one, with the technical notes. That is a task like any other.",
                "الفريق يقدر يكتبه مع التوثيق التقني، كمهمة عادية.",
            ),
        )
        .act(act(l.t("Ask for it", "اطلبه"), "ship-docs"));
    }
    if p.build.is_some() || p.installer.is_some() || (!p.tests.is_empty() && !x.untested) {
        s.card("you", |s| {
            s.row(
                "you",
                l.t("It runs the project's code on your computer", "يشغّل كود المشروع على جهازك"),
                l.t(
                    "On a copy, but it is not walled off from the computer. Nothing is uploaded.",
                    "على نسخة مؤقتة، لكنها غير معزولة عن الجهاز. وما ينرفع شيء.",
                ),
            );
        });
    }
    if let Some(no) = &b.no {
        s.row("bad", c.said(no), "");
    }
    let mut a = vec![];
    if b.no.is_none() {
        a.push(act(l.t("Allow it and begin", "اسمح وابدأ"), cmd(&["ship-go", &p.mark])).go());
    }
    a.push(if x.plan {
        act(l.t("Back to the last result", "ارجع لآخر نتيجة"), "ship-last")
    } else {
        go(l.t("Back to the talk", "ارجع للمحادثة"), "room")
    });
    s.acts(a);
}
fn going(s: &mut Sheet, l: Lang, x: &Ship) {
    s.lead(l.t("Getting it ready…", "نجهّزها…"), say!(l, "Version {}", "الإصدار {}", x.version));
    x.checks.iter().for_each(|c| line(s, l, c));
    s.acts([act(l.t("Stop it", "أوقفه"), "ship-stop").icon("stop")]);
}
fn ended(s: &mut Sheet, c: &Ctx, x: &Ship, mine: &Shipping) {
    let l = c.l;
    let at = c.when(&Value::from(x.at.clone()));
    let v = say!(l, "Version {}", "الإصدار {}", x.version);
    if !x.good() {
        let bad = x.checks.iter().find(|c| c.step == Step::Bad);
        let why = bad.map_or_else(
            || l.t("You stopped it, or the app was closed.", "أوقفته أنت، أو انقفل التطبيق.").to_string(),
            |b| say!(l, "it stopped at: {}.", "وقف عند: {}.", title(l, &b.key)),
        );
        s.lead(
            if x.stopped { l.t("Stopped", "توقفت") } else { l.t("Not ready", "ما تجهزت") },
            format!(
                "{v} · {why} {}",
                l.t("No package was made, and your project did not change.", "ما انعملت حزمة، ومشروعك ما تغيّر.")
            ),
        );
        if !x.leaks.is_empty() {
            s.card("you", |s| {
                for k in x.leaks.iter().take(8) {
                    let what = if k.start.is_empty() {
                        l.t("Looks like a password or a key", "يشبه كلمة سر أو مفتاحاً").to_string()
                    } else {
                        say!(l, "Looks like a key: {}•••••", "يشبه مفتاحاً: {}•••••", k.start)
                    };
                    let r = s.row("bad", say!(l, "{}, line {}", "{}، السطر {}", k.file, k.line), what);
                    r.act(act(l.t("Open the file", "افتح الملف"), cmd(&["open", &k.file])));
                    if k.whole {
                        r.menu(act(l.t("Leave this file out", "خلّ الملف برّا الحزمة"), cmd(&["ship-out", &k.file])));
                    }
                    r.menu(act(l.t("This is no secret", "هذا مو سر"), cmd(&["ship-fine", &k.mark])));
                }
                s.dim(l.t("Take it out of the file, then try again.", "شيله من الملف، ثم أعد المحاولة."));
            });
        } else if let Some(b) = bad {
            s.card("you", |s| line(s, l, b));
        }
        let mut a = vec![act(l.t("Try again", "أعد المحاولة"), "ship-again").go()];
        if bad.is_some() && c.idle() {
            a.push(act(l.t("Let them mend it", "خلّهم يصلحونه"), "ship-mend"));
        }
        a.push(act(l.t("See the plan", "شوف الخطة"), "ship-plan"));
        s.acts(a);
        s.head(l.t("How each went", "كل فحص وش صار فيه"));
        x.checks.iter().filter(|k| k.step != Step::Bad).for_each(|k| line(s, l, k));
        return;
    }
    let notes = x.checks.iter().filter(|k| k.step == Step::Note).count();
    s.lead(
        if notes > 0 {
            l.t("Ready, with something to read", "جاهزة، ومعها ملاحظات")
        } else {
            l.t("Ready to hand over", "جاهزة للتسليم")
        },
        format!("{v} · {at}"),
    );
    if let Some(p) = &x.parcel {
        let there = c.e.see(|e| e.delivery(c.room().s("id"), &x.id)).is_some();
        s.card("", |s| {
            let kb = p.bytes.div_ceil(1024);
            let size = if kb < 1024 {
                say!(l, "{kb} KB", "{kb} ك.ب")
            } else {
                say!(l, "{:.1} MB", "{:.1} م.ب", kb as f64 / 1024.0)
            };
            let mark = format!("{}…{}", &p.sum[..4.min(p.sum.len())], &p.sum[p.sum.len().saturating_sub(4)..]);
            if there {
                s.row(
                    "file",
                    p.file.clone(),
                    say!(l, "{size} · {} · its mark {mark}", "{size} · {} · بصمتها {mark}", files_n(l, p.files)),
                );
                s.acts([
                    act(l.t("Open the folder", "افتح المجلد"), cmd(&["ship-folder", &x.id])).go().icon("folder"),
                    act(l.t("Save a copy…", "احفظ نسخة…"), cmd(&["ship-save", &x.id])).icon("save"),
                ]);
            } else {
                s.row(
                    "bad",
                    p.file.clone(),
                    l.t("It is not in its place any more. Make it again.", "ما عادت في مكانها. جهّزها من جديد."),
                );
            }
        });
    }
    // what is worth a look comes first
    let shown = |k: &&Check| k.key != "package";
    x.checks.iter().filter(shown).filter(|k| k.step == Step::Note).for_each(|k| line(s, l, k));
    x.checks.iter().filter(shown).filter(|k| k.step != Step::Note).for_each(|k| line(s, l, k));
    s.head(l.t("Publishing is up to you", "النشر قرارك"));
    s.row(
        "dot",
        l.t("Nothing was uploaded", "ما انرفع شيء"),
        l.t(
            "The package carries no digital signature. These two stay on your computer.",
            "الحزمة بدون توقيع رقمي. وهذي الثنتين تبقى على جهازك.",
        ),
    );
    if let Some(files) = &mine.commit {
        s.card("", |s| {
            if files.is_empty() {
                s.row("ok", l.t("Git already has everything", "كل شيء محفوظ في Git"), "");
                return;
            }
            s.area(WORDS, l.t("The words of the commit", "نص الـ Commit"), l.t("What was done", "وش انعمل"), 5);
            s.fold(
                "ship-files",
                say!(l, "What goes into it: {}", "اللي يدخل فيه: {}", files_n(l, files.len())),
                false,
                |s| {
                    for f in files.iter().take(200) {
                        s.row("file", f.clone(), "");
                    }
                },
            );
            s.acts([
                act(l.t("Keep it on this computer", "احفظه على جهازي"), "ship-commit-yes").go(),
                act(l.t("Not now", "مو الآن"), "ship-commit-no"),
            ]);
        });
    }
    let git = c.e.see(|e| e.folder_of(c.room().s("id"))).is_ok_and(|d| d.join(".git").exists());
    let mut a = vec![];
    if git && mine.commit.is_none() {
        a.push(act(l.t("Prepare a commit…", "جهّز Commit…"), "ship-commit"));
    }
    a.push(act(l.t("Pull request draft", "مسودة Pull Request"), cmd(&["ship-pull", &x.id])));
    s.acts(a);
    if s.kept.opened("ship-pull") == Some(true)
        && let Some(t) =
            c.e.see(|e| e.delivery(c.room().s("id"), &x.id))
                .and_then(|d| std::fs::read_to_string(d.join("PULL_REQUEST.md")).ok())
    {
        s.card("", |s| {
            s.say(&t);
            s.acts([act(l.t("Copy it", "انسخها"), cmd(&["copy", &t])).icon("paste")]);
        });
    }
    if !git {
        s.dim(l.t(
            "The project is not kept in Git, so there is no commit to prepare.",
            "المشروع مو محفوظ في Git، فما فيه Commit نجهّزه.",
        ));
    }
    s.acts([act(l.t("Make another version", "جهّز إصداراً ثانياً"), "ship-plan").icon("plus")]);
    let old = c.e.see(|e| e.get(c.room().s("id")).map(|r| r.ships.clone())).unwrap_or_default();
    let old: Vec<&Ship> = old.iter().rev().filter(|o| o.good() && o.id != x.id).collect();
    if !old.is_empty() {
        s.fold("ship-old", l.t("Earlier ones", "اللي قبلها"), false, |s| {
            for o in old {
                let name = o.parcel.as_ref().map_or(String::new(), |p| p.file.clone());
                s.row("file", name, c.when(&Value::from(o.at.clone())))
                    .act(act(l.t("Open the folder", "افتح المجلد"), cmd(&["ship-folder", &o.id])));
            }
        });
    }
}
