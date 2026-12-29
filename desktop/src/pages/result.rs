//! The result: the page as they saw it, the quality report, the files, and the way back.
use super::*;
use batriq_core::scene::{current, is_done};
use batriq_core::words::{brief, errors, tasks};

/// The one command the app may run, and only here: said plainly, and taken back in one press.
fn dev_note(s: &mut Sheet, c: &Ctx) {
    let (l, d) = (c.l, c.room().at("dev"));
    if d.is_null() {
        return;
    }
    let run = d.s("command");
    // a server of the project runs on a copy, inside walls; a page that is built runs where it is
    let server = run == "npm start";
    let (title, text) = if d.b("full") {
        (
            l.t("Trying it runs {}", "التجربة تشغّل {}").replace("{}", run),
            l.t(
                "Because you gave the team full access to your computer. You take it back in the settings.",
                "لأنك أعطيت الفريق صلاحية كاملة على جهازك. تسحبها من الإعدادات.",
            ),
        )
    } else if d.b("on") {
        (
            l.t("They may run {} here", "مسموح لهم بتشغيل {} هنا").replace("{}", run),
            if server {
                l.t(
                    "Only while it is tried, on a temporary copy it cannot read or write outside of. If package.json changes, you are asked again.",
                    "وقت التجربة فقط، على نسخة مؤقتة لا يقرأ ولا يكتب خارجها. إن تغيّر package.json يُطلب إذنك من جديد.",
                )
            } else {
                l.t("Only while it is tried, then it stops. If package.json or the vite settings change, you are asked again.", "وقت التجربة فقط، ثم يتوقف. إن تغيّر package.json أو إعدادات vite يُطلب إذنك من جديد.")
            },
        )
    } else if d.b("changed") {
        (
            l.t("They may no longer run {}", "توقف السماح بتشغيل {}").replace("{}", run),
            l.t("What decides how it starts changed after you allowed it. Look at the change before you allow it again.", "تغيّر ما يحدد طريقة تشغيله بعد إذنك. راجع التغيير قبل أن تسمح به."),
        )
    } else {
        (
            l.t("Trying the project needs {}", "تجربة المشروع تحتاج {}").replace("{}", run),
            if server {
                l.t(
                    "It runs the project's server only while it is tried, on a temporary copy it cannot read or write outside of. It can reach the internet.",
                    "يشغّل خادم المشروع وقت التجربة فقط، على نسخة مؤقتة لا يقرأ ولا يكتب خارجها. ويقدر يتصل بالإنترنت.",
                )
            } else {
                l.t(
                    "It runs the project's code on your computer only while it is tried, in this project alone.",
                    "يشغّل كود المشروع على جهازك وقت التجربة فقط، في هذا المشروع وحده.",
                )
            },
        )
    };
    s.line();
    let r = s.row("play", title, text);
    if d.b("full") {
    } else if d.b("on") {
        r.act(act(l.t("Take it back", "ألغِ السماح"), cmd(&["dev", "off"])));
    } else if d.b("can") {
        r.act(act(l.t("Allow it", "اسمح به"), cmd(&["dev", "on"])));
    }
}
fn gate(s: &mut Sheet, c: &Ctx, t: &Value) {
    let (l, g) = (c.l, t.at("gate"));
    let items = g.l("items");
    let (n, all) = (items.iter().filter(|i| i.b("ok")).count(), items.len());
    let at = c.when(g.at("at"));
    let inside = |s: &mut Sheet| {
        s.dim(&if g.b("auditor") {
            let mut who = vec![g.s("auditor")];
            who.extend(Some(g.s("helper")).filter(|x| !x.is_empty()));
            let who = names(l, &who);
            say!(
                l,
                "Audited by {who} {at}, and the app confirmed each item itself.",
                "دققه {who} {at}، والتطبيق تأكد من كل بند بنفسه."
            )
        } else {
            say!(l, "Checked {at}.", "انفحص {at}.")
        });
        let mut items: Vec<&Value> = items.iter().collect();
        items.sort_by_key(|i| i.at("ok") != false);
        for i in items {
            let list = strs(i.l("list"));
            let mut note = c.said(i.s("note"));
            for x in list {
                note += &format!("{}• {x}", if note.is_empty() { "" } else { "\n" });
            }
            s.row(
                if i.b("ok") {
                    "ok"
                } else if i.at("ok") == false {
                    "bad"
                } else {
                    "ring"
                },
                c.said(i.s("text")),
                note,
            );
        }
        if c.room().at("turn").is_null() && t.s("status") == "attention" {
            let mut a = vec![act(l.t("Audit it again", "دققوه مرة ثانية"), cmd(&["task", t.s("id"), "recheck"]))];
            let trial =
                g.l("items").iter().any(|i| i.s("key") == "trial" && i.at("ok") == false && i.l("list").is_empty());
            if trial {
                a.push(
                    act(l.t("I tried it myself and it works", "جرّبته بنفسي ويعمل"), cmd(&["task", t.s("id"), "tried"]))
                        .go(),
                );
            }
            s.acts(a);
        }
    };
    if g.b("pass") {
        s.fold(
            &format!("gate-{}", t.s("id")),
            say!(l, "Quality report: it passed the audit ({n} of {all})", "تقرير الجودة: اجتاز التدقيق ({n} من {all})"),
            false,
            inside,
        );
    } else {
        s.head(l.t("Quality report: it did not pass", "تقرير الجودة: ما اجتاز"))
            .side(l.t("blocks the hand-over", "يمنع التسليم"), "bad");
        inside(s);
    }
}
/// What they brought to this work, and what it taught them.
fn learned(s: &mut Sheet, c: &Ctx, t: &Value) {
    let l = c.l;
    let (skills, past, slips) = (t.l("skills"), t.l("past"), t.l("slips"));
    if skills.is_empty() && past.is_empty() && slips.is_empty() {
        return;
    }
    s.head(l.t("What they worked by, and what they learned", "وش اشتغلوا به، ووش تعلموا"));
    for x in skills {
        let (n, v) = (x.s("name"), x.n("v"));
        let mut note = if x.s("from") == "ready" {
            c.t("ready-made", "جاهزة")
        } else {
            say!(l, "version {v}", "الإصدار {v}")
        };
        if x.b("why") {
            note = format!("{note}. {}", x.s("why"));
        }
        s.row("ok", say!(l, "Skill: {n}", "مهارة: {n}"), note);
    }
    for p in past {
        let (n, e) = (p.s("title"), errors(l, p.l("errors").len()));
        s.row(
            "ok",
            say!(l, "Experience from “{n}”", "خبرة من «{n}»"),
            if p.l("errors").is_empty() {
                c.t("Earlier decisions", "قرارات سابقة")
            } else {
                say!(l, "With {e} from before, so they do not happen again", "معها {e} سابقة حتى لا تتكرر")
            },
        );
    }
    if !slips.is_empty() {
        let (n, k) = (slips.len(), slips.iter().filter(|x| x.b("solved")).count());
        s.row(
            "ring",
            say!(l, "Errors written down in this work: {n}", "الأخطاء المسجلة في هذا العمل: {n}"),
            say!(
                l,
                "{k} of them solved. Kept with the project's experience",
                "المحلول منها: {k}. محفوظة مع خبرة المشروع"
            ),
        );
    }
    let n = c.k.home.n("proposals") as usize;
    s.acts([if n > 0 {
        let w = many(l, n, ("skill waits", "skills wait"), ("مهارة", "مهارتين", "مهارات", "مهارة"));
        go(say!(l, "{w} for your approval", "عندهم {w} تنتظر موافقتك"), "skills/offers")
    } else {
        go(l.t("Open the skills", "افتح المهارات"), "skills")
    }]);
}
/// Where the time went, from the app's own record of each turn. Work from before there was a record shows nothing.
fn timing(s: &mut Sheet, c: &Ctx, t: &Value) {
    let (l, p) = (c.l, c.room().at("paces").at(t.s("id")));
    if !p.b("turns") {
        return;
    }
    let total = span(l, p.n("total"));
    s.fold(
        &format!("time-{}", t.s("id")),
        say!(l, "Where the time went ({total})", "توزيع الوقت ({total})"),
        false,
        |s| {
            if !p.at("first").is_null() {
                let x = span(l, p.n("first"));
                s.row(
                    "ok",
                    say!(l, "The first version that opens came after {x}", "أول نسخة تنفتح بعد {x}"),
                    l.t("After it came the audit and the fixing", "وبعدها كان التدقيق والإصلاح"),
                );
            }
            for (k, en, ar) in [
                ("talk", "Opinions and discussion", "الرأي والنقاش"),
                ("study", "Research", "البحث"),
                ("plan", "Requirements and plan", "المتطلبات والخطة"),
                ("work", "Writing and drawing", "الكتابة والرسم"),
                ("check", "Review and audit", "المراجعة والتدقيق"),
                ("try", "Trying and testing", "التجربة والاختبار"),
            ] {
                let ms = p.at("parts").n(k);
                if ms > 0.0 {
                    s.row("dot", l.t(en, ar), "").side(span(l, ms), "");
                }
            }
            if p.n("held") > 0.0 {
                s.row("ring", l.t("Paused", "متوقف"), "").side(span(l, p.n("held")), "");
            }
            if p.n("idle") > 1000.0 {
                s.row("ring", l.t("Between one answer and the next", "بين رد ورد"), "").side(span(l, p.n("idle")), "");
            }
            if p.n("queued") > 1000.0 {
                s.row(
                    "ring",
                    l.t("Longest wait of a file that was ready to begin", "أطول انتظار لملف كان جاهزاً يبدأ"),
                    l.t("For a member who was busy", "لين يفضى له عضو"),
                )
                .side(span(l, p.n("queued")), "");
            }
            if p.n("line") > 0.0 {
                let w = p.at("words");
                let note = if w.is_null() {
                    l.t(
                        "Their services do not tell when the first words are written.",
                        "خدماتهم ما تقول متى انكتبت أول كلمة.",
                    )
                    .into()
                } else {
                    let w = span(l, w.as_f64().unwrap_or(0.0));
                    say!(l, "The first words of an answer after {w}", "وأول كلمات الرد بعد {w}")
                };
                s.row(
                    "dot",
                    l.t("Until a member's program first says something", "لين يوصل أول خبر من برنامج العضو"),
                    note,
                )
                .side(span(l, p.n("line")), "");
            }
            if p.n("take") > 1000.0 {
                s.row("dot", l.t("The app's own checks of what came", "فحص التطبيق للي وصل"), "")
                    .side(span(l, p.n("take")), "");
            }
            if p.n("together") > 1.05 {
                s.dim(l.t(
                    "Some of it went on at the same time, so together it is more than the whole.",
                    "بعضها مشى مع بعض في نفس الوقت، فمجموعها أكبر من الوقت الكلي.",
                ));
            }
            s.head(l.t("Each member", "كل عضو"));
            for (m, x) in p.at("members").as_object().into_iter().flatten() {
                let (mean, most, bad) = (span(l, x.n("mean")), span(l, x.n("longest")), x.n("failed"));
                let mut w = say!(l, "{mean} on average, {most} at most", "متوسطه {mean}، وأطوله {most}");
                if bad > 0.0 {
                    w += &say!(l, ", {bad} of no use", "، وما نفع منها {bad}");
                }
                s.row("dot", c.name(m), w).who(m, "idle").side(
                    many(l, x.n("turns") as usize, ("answer", "answers"), ("رد واحد", "ردّان", "ردود", "رداً")),
                    "",
                );
            }
            let why = p.l("why");
            if !why.is_empty() {
                s.head(l.t("What took the most extra time", "أكثر ما أخذ وقتاً زيادة"));
            }
            for w in why {
                let (ms, n) = (span(l, w.n("ms")), c.name(w.s("m")));
                let (head, more) = match w.s("kind") {
                    "hold" => (say!(l, "Paused for {ms}", "توقف {ms}"), w.s("text")),
                    "failed" => (
                        say!(l, "An answer from {n} was of no use after {ms}", "رد من {n} ما نفع بعد {ms}"),
                        w.s("text"),
                    ),
                    _ => (
                        say!(l, "Doing it again with {n} took {ms}", "إعادة عند {n} أخذت {ms}"),
                        t.l("goals").iter().find(|g| g.s("id") == w.s("g")).map_or("", |g| g.s("title")),
                    ),
                };
                s.row("dot", head, more);
            }
        },
    );
}
pub fn hint_row(s: &mut Sheet, c: &Ctx, x: &Value, room: &str, title: &str) {
    let (l, by) = (c.l, c.name(x.s("by")));
    let place = if x.b("all") {
        l.t("For all your projects", "لكل مشاريعك")
    } else {
        l.t("For this project", "لهذا المشروع")
    };
    let mut note = say!(l, "Suggested by {by}. {place}", "اقترحه {by}. {place}");
    if !title.is_empty() {
        note += &say!(l, ", from “{title}”", "، من «{title}»");
    }
    let r = s.row("heart", x.s("text"), note);
    r.act(act(l.t("Keep it", "احفظه"), cmd(&["hint", room, x.s("id"), "yes"])));
    r.act(act(l.t("No", "لا"), cmd(&["hint", room, x.s("id"), "no"])));
}
/// How many requirements are proved, missing, and not judged by anybody. Words and signs, so colour is not needed to read it.
fn counts(s: &mut Sheet, l: Lang, t: &Value) {
    let all = t.l("reqs");
    if all.is_empty() {
        return;
    }
    let n = |f: &dyn Fn(&Value) -> bool| all.iter().filter(|q| f(q.at("ok"))).count();
    let (yes, no) = (n(&|x| *x == true), n(&|x| *x == false));
    let none = all.len() - yes - no;
    s.row(
        if no > 0 {
            "bad"
        } else if none > 0 {
            "ring"
        } else {
            "ok"
        },
        if yes == all.len() {
            say!(l, "Every requirement is proved ({yes})", "تحققت المتطلبات كلها ({yes})")
        } else if none == all.len() {
            say!(l, "No requirement was checked yet ({none})", "ما انفحص أي متطلب بعد ({none})")
        } else {
            say!(
                l,
                "Requirements: {yes} proved, {no} missing, {none} not checked",
                "المتطلبات: {yes} متحققة، {no} ناقصة، {none} ما انفحصت"
            )
        },
        "",
    );
}
pub fn page(s: &mut Sheet, c: &Ctx) {
    let (l, r) = (c.l, c.room());
    let Some(t) = current(r).filter(|t| has_result(Some(t))) else {
        if let Some(task) = current(r) {
            let note = match task.s("status") {
                "approve" => l.t("Nothing was made yet. Work begins when you approve the plan.", "ما نفّذوا شيئاً بعد. يبدؤون لما تعتمد الخطة."),
                "paused" if task.b("startAt") => l.t("They begin at the time you chose.", "يبدؤون في الموعد اللي اخترته."),
                "paused" => l.t(
                    "They stopped before the end, so there is no result to judge yet. Resume the work and it shows here.",
                    "وقفوا قبل النهاية، فما فيه نتيجة نحكم عليها. أكمل التنفيذ وتطلع لك هنا.",
                ),
                "queued" => l.t("It waits for the task before it.", "تنتظر المهمة اللي قبلها."),
                "running" => l.t("They are working. The result shows here after the audit.", "يشتغلون الآن. تطلع النتيجة هنا بعد التدقيق."),
                _ => l.t("The plan has the last details of this task.", "آخر تفاصيل المهمة في الخطة."),
            };
            let why = Some(task.s("why")).filter(|x| !x.is_empty() && task.s("status") == "paused");
            let detail = why.map_or(note.to_string(), |w| format!("{}\n{note}", said::said(l, w)));
            s.empty(
                "gemini",
                "think",
                status(l, task.s("status")),
                detail,
                vec![act(l.t("See the plan", "شوف الخطة"), cmd(&["tab", "0"]))],
            );
            counts(s, l, task);
            let bad: Vec<&Value> = task.l("reqs").iter().filter(|q| q.at("ok") == false).collect();
            for q in bad {
                s.row("bad", q.s("text"), q.s("note")).side(l.t("Missing", "ناقص"), "bad");
            }
            return dev_note(s, c);
        }
        s.empty(
            "gemini",
            "think",
            l.t("No result yet", "النتيجة ما طلعت بعد"),
            l.t(
                "Once they finish and it passes the audit, its picture and report show here.",
                "أول ما يخلصون ويجتاز التدقيق تلقى هنا صورتها وتقريرها.",
            ),
            vec![],
        );
        return dev_note(s, c);
    };
    let x = t.at("trial");
    let faults = x.l("faults");
    let miss: Vec<&Value> = t.l("reqs").iter().filter(|q| q.at("ok") == false).collect();
    let done = t.s("status") == "done";
    let marks = x.b("marks");
    let red = t.at("tested").l("runs").iter().any(|q| q.at("ok") == false) && !t.b("untested");
    s.lead(
        if done {
            l.t("Your project is ready", "مشروعك جاهز")
        } else if !faults.is_empty() {
            l.t("An error showed when it was tried", "طلع خطأ عند التجربة")
        } else if !miss.is_empty() {
            l.t("Not handed over: a requirement is missing", "ما سلّموه، لأن فيه متطلباً ناقصاً")
        } else if red && lab::holds(t) {
            l.t("Not handed over: a test failed", "ما سلّموه، لأن فيه اختباراً فشل")
        } else {
            l.t("They finished, and something needs a look from you", "انتهوا، وباقي شيء يحتاج نظرك")
        },
        if done && marks {
            l.t(
                "Open it and try it. To change something, press it in the picture.",
                "افتحه وجرّبه. ولو تبغى تغيّر شيئاً، اضغط عليه في الصورة.",
            )
        } else if done {
            l.t("Open it and try it, and ask for any change.", "افتحه وجرّبه، واطلب أي تعديل تبيه.")
        } else {
            l.t(
                "The project is saved and you can open it, but it is not ready.",
                "المشروع محفوظ وتقدر تفتحه، لكنه غير مكتمل.",
            )
        },
    );
    let mut a = vec![if r.b("page") {
        let b = act(
            if done {
                l.t("Open the page", "افتح الصفحة")
            } else {
                l.t("Preview this version", "عاين النسخة الحالية")
            },
            "preview",
        )
        .icon("eye");
        if done { b.go() } else { b }
    } else {
        // what is unfinished has its own first button under the talk
        let b = act(l.t("See the files", "شوف الملفات"), cmd(&["tab", "3"])).icon("file");
        if done { b.go() } else { b }
    }];
    if done {
        a.push(act(l.t("Ask for a change", "اطلب تعديلاً"), cmd(&["write", "", ""])).icon("pen"));
        a.push(act(l.t("Get it ready to hand over", "جهّز للتسليم"), "ship-open").icon("out"));
    }
    counts(s, l, t);
    s.acts(a);
    crate::pages::drive::glimpse(s, c, t);
    // what keeps it comes before what they did
    let held = lab::holds(t);
    if held {
        lab::section(s, c, t);
    }
    if !done {
        report(s, c, t, &miss);
    }
    insight::morning(s, c, t, &c.k.scene());
    insight::contest(s, c, t);
    plan::studio(s, c, t);

    let shots = x.at("shots");
    let shot = |size: &str, label: &str| {
        let f = shots.s(size);
        c.pic(f, label).map(|p| Pic {
            tall: size == "phone",
            id: if marks { cmd(&["mark", size]) } else { cmd(&["open", f]) },
            ..p
        })
    };
    let pics: Vec<Pic> =
        [shot("desktop", l.t("On a computer", "على الكمبيوتر")), shot("phone", l.t("On a phone", "على الجوال"))]
            .into_iter()
            .flatten()
            .collect();
    if !pics.is_empty() {
        let row = s.add("pics");
        (row.pics, row.share) = (pics, 420.0);
        let at = c.when(x.at("at"));
        let mut w = say!(l, "The picture is from when they tried it, {at}.", "صورة من تجربتهم {at}.");
        if marks {
            w += l.t(" Press anything in it and write what should change.", " اضغط على أي شيء فيها واكتب وش يتغيّر.");
        }
        s.dim(&w);
    } else {
        let made: Vec<Pic> = r
            .l("files")
            .iter()
            .filter(|f| is_picture(f.s("file")))
            .take(6)
            .filter_map(|f| {
                c.pic(&format!("output/{}", f.s("file")), if f.b("title") { f.s("title") } else { f.s("file") })
            })
            .collect();
        if made.is_empty() && r.b("page") {
            s.row(
                "dot",
                l.t("No picture of the page yet", "ما عندنا صورة للصفحة بعد"),
                l.t("Open it yourself, or let them try it.", "افتحها بنفسك، أو خلّهم يجرّبونها."),
            )
            .who("gemini", "idle");
        }
        for two in made.chunks(2) {
            s.add("pics").pics = two.to_vec();
        }
    }
    if done {
        report(s, c, t, &miss);
    }
    if !held {
        lab::section(s, c, t);
    }
    let hints = r.l("hints");
    if !hints.is_empty() {
        s.card("", |s| {
            s.head(l.t("Remember this for next time?", "نتذكر هذا للمرات الجاية؟"));
            hints.iter().for_each(|h| hint_row(s, c, h, r.s("id"), ""));
        });
    }
    if t.b("gate") {
        gate(s, c, t);
    }
    if !t.l("reqs").is_empty() {
        let (n, all) = (t.l("reqs").iter().filter(|q| q.b("ok")).count(), t.l("reqs").len());
        s.fold(
            &format!("proof-{}", t.s("id")),
            say!(
                l,
                "The proof of each requirement, and how to try it yourself ({n} of {all})",
                "إثبات كل متطلب، وكيف تجرّبه بنفسك ({n} من {all})"
            ),
            !miss.is_empty(),
            |s| plan::proofs(s, c, t),
        );
    }
    if done {
        s.head(l.t("What you can do with it now", "وش تقدر تسوي فيه الآن"));
        s.row(
            "folder",
            l.t("It is on your computer", "تلقاه على جهازك"),
            if r.b("folder") {
                r.s("folder")
            } else {
                l.t("Kept inside Batriq. You open it from the files", "محفوظ داخل بطريق، وتفتحه من صفحة الملفات")
            },
        )
        .act(act(l.t("Open the folder", "افتح المجلد"), "folder"));
        if r.b("page") {
            s.row(
                "ok",
                l.t("Send it to somebody", "أرسله لأحد"),
                l.t(
                    "Copy the whole project folder, and the page opens there without Batriq",
                    "انسخ مجلد المشروع كامل، وتنفتح الصفحة عنده بدون بطريق",
                ),
            );
        }
        s.row(
            "ok",
            l.t("Want it on the internet?", "تبيه على الإنترنت؟"),
            l.t(
                "Ask them and they explain the steps. They publish nothing themselves",
                "اسألهم ويشرحون لك الخطوات. ما ينشرون شيئاً بأنفسهم",
            ),
        );
    }
    insight::why(s, c, t);
    learned(s, c, t);
    crate::pages::staff::liked(s, c, t);
    timing(s, c, t);
    crate::pages::plan::spent(s, c, t);
    dev_note(s, c);
}
fn report(s: &mut Sheet, c: &Ctx, t: &Value, miss: &[&Value]) {
    let (l, r, x) = (c.l, c.room(), t.at("trial"));
    let goals = t.l("goals");
    let faults = x.l("faults");
    let stale = !x.is_null() && x.n("made") as usize != r.l("made").len();
    let site = c.k.waits_for();
    let stuck: Vec<&Value> = goals.iter().filter(|g| g.s("status") == "needs_you").collect();
    s.head(l.t("The team's report", "تقرير الفريق"));
    let (n, all) = (goals.iter().filter(|g| is_done(g)).count(), tasks(l, goals.len()));
    s.row(
        if n == goals.len() { "ok" } else { "ring" },
        say!(l, "Finished {n} of {all}", "اكتملت {n} من {all}"),
        council::met(l, t),
    );
    faults.iter().for_each(|f| {
        s.row("bad", f.s("text"), f.s("page"));
    });
    for q in miss {
        let w = q.s("text");
        s.row("bad", say!(l, "Missing: “{w}”", "ناقص: {w}"), q.s("note"));
    }
    if r.b("page") || r.b("dev") {
        if r.at("turn").s("kind") == "try" {
            s.row(
                "on",
                l.t("They are trying the page now", "يجرّبون الصفحة الآن"),
                l.t("On a phone and a computer", "على الجوال والكمبيوتر"),
            );
        } else if x.is_null() || x.b("skipped") {
            s.row("ring", l.t("The page was not tried", "ما انجرّبت الصفحة"), c.said(x.s("skipped")));
        } else if faults.is_empty() {
            let mut w = c.t("It opened on a phone and a computer", "انفتحت على الجوال والكمبيوتر");
            if x.b("pressed") {
                w += l.t(", and the buttons that show were pressed", "، وانضغطت أزرارها الظاهرة");
            }
            w += ".";
            if stale {
                w += l.t(" Files changed after that.", " تغيّرت الملفات بعدها.");
            }
            s.row("ok", l.t("They tried it and nothing went wrong", "جرّبوها وما طلع خطأ"), w);
        }
    }
    for g in &stuck {
        let w = g.s("title");
        s.row("you", say!(l, "Waits for your decision: “{w}”", "ينتظر قرارك: {w}"), "");
    }
    for q in &site {
        let w = council::wanted(c, q);
        s.row("you", say!(l, "Waits for you on the website: “{w}”", "ينتظرك في الموقع: {w}"), "");
    }
    if stuck.is_empty()
        && site.is_empty()
        && miss.is_empty()
        && faults.is_empty()
        && (t.at("gate").is_null() || t.at("gate").b("pass"))
    {
        s.row("ok", l.t("Nothing waits for you", "ما فيه شيء ينتظرك"), "");
    }
    let mut a = vec![];
    if c.idle()
        && let Some((fault, text)) = council::missing_text(l, t)
    {
        a.push(act(
            if fault {
                l.t("Fix it", "أصلحوه")
            } else {
                l.t("Finish what is missing", "كمّلوا الناقص")
            },
            cmd(&["write", &text, "again"]),
        ));
    }
    let d = r.at("dev");
    if d.b("can") && !d.b("on") {
        a.push(act(l.t("Allow running it while it is tried", "اسمح بتشغيله وقت التجربة"), cmd(&["dev", "on"])));
    } else if (r.b("page") || r.b("dev")) && (stale || !faults.is_empty() || x.is_null() || x.b("skipped")) && c.idle()
    {
        a.push(act(
            if x.is_null() || x.b("skipped") {
                l.t("Try it now", "جرّبوها الآن")
            } else {
                l.t("Try it again", "جرّبوها مرة ثانية")
            },
            "try",
        ));
    }
    a.extend(council::go_back(c));
    s.acts(a);
}
/// What should change at the place he pressed in the picture.
pub fn mark_form(s: &mut Sheet, c: &Ctx, m: &Marked) {
    let l = c.l;
    let place =
        if m.text.is_empty() { m.tag.clone() } else { l.t("“{}”", "«{}»").replace("{}", &brief(&m.text, 60)) };
    s.lead(l.t("What should change here?", "وش يتغيّر هنا؟"), place);
    let r = s.add("pics");
    (r.pics, r.share) = (vec![Pic { file: m.cut.clone(), ..Pic::default() }], 260.0);
    s.area("note-mark", "", l.t("Example: make the button bigger and green", "مثال: كبّر الزر وخلّ لونه أخضر"), 3);
    s.acts([act(l.t("Send the change", "أرسل التعديل"), "mark-send").go(), act(l.t("Cancel", "إلغاء"), "shut")]);
}

pub fn files(s: &mut Sheet, c: &Ctx) {
    let (l, r) = (c.l, c.room());
    let uses = c.e.see(|x| x.uses(&c.ui.room));
    if !r.l("made").is_empty() || !r.l("points").is_empty() || uses.len() > 1 {
        let now = s.kept.text("files-view").parse::<i32>().unwrap_or(0).min(if uses.len() > 1 { 2 } else { 1 });
        let mut views = vec![c.t("Files", "الملفات"), c.t("Timeline", "الخط الزمني")];
        if uses.len() > 1 {
            views.push(c.t("Map", "الخريطة"));
        }
        s.choice("files-view", "", "", views, now);
        if now == 1 {
            history::timeline(s, c);
            back_rows(s, c);
            return;
        }
        if now == 2 {
            return recall::map(s, c, &uses);
        }
    }
    let files = r.l("files");
    let mut top = vec![act(l.t("Open the folder", "افتح المجلد"), "folder").icon("folder")];
    if !r.l("made").is_empty() {
        top.push(act(l.t("Before and after", "قبل وبعد"), "compare"));
    }
    top.push(act(l.t("Drafts and earlier copies", "المسودات والنسخ السابقة"), "drafts"));
    if files.is_empty() {
        s.empty(
            "gemini",
            "idle",
            l.t("No files yet", "ما فيه ملفات بعد"),
            l.t("Files show here once the reviewer accepts them.", "تطلع هنا الملفات بعد ما يقبلها المراجع."),
            vec![],
        );
        s.acts(top);
    } else {
        s.lead(
            l.t("Files", "الملفات"),
            l.t("Only a file the reviewer accepted gets here.", "ما يوصل هنا إلا ملف قبله المراجع."),
        );
        s.acts(top);
    }
    for f in files {
        let (name, new) = (f.s("file"), f.b("isNew"));
        let out = format!("output/{name}");
        let by = c.name(f.s("by"));
        let kind = if new {
            l.t("a new file", "ملف جديد")
        } else {
            l.t("changed a file that was there", "عدّل ملفاً موجوداً")
        };
        let title = if f.b("title") { f.s("title") } else { name };
        let row = s.row(if is_picture(name) { "image" } else { "file" }, title, format!("{name} · {by} · {kind}"));
        row.act(act(l.t("Open", "افتحه"), cmd(&["open", &out])));
        row.menu(act(l.t("Save a copy…", "نزّله…"), cmd(&["save-copy", &out])));
        row.menu(act(l.t("Show it in its folder", "اعرضه في مجلده"), cmd(&["reveal", &out])));
        if is_picture(name) {
            row.menu(act(l.t("Review its design", "راجعوا تصميمها"), cmd(&["review", &out])));
        }
        row.menu(if new {
            act(
                l.t("Delete", "احذفه"),
                sure_risk(
                    l.t("Delete the file from the project?", "تحذف الملف من المشروع؟"),
                    l.t("A copy stays in the drafts.", "نسخته تبقى في المسودات."),
                    l.t("Delete it", "احذفه"),
                    &cmd(&["undo", name, "new"]),
                ),
            )
            .risk()
        } else {
            act(
                l.t("Bring the earlier one back", "استعد السابق"),
                sure(
                    l.t("Bring its earlier copy back?", "استعادة نسخته السابقة؟"),
                    l.t("The current copy stays in the drafts.", "النسخة الحالية تبقى في المسودات."),
                    l.t("Bring it back", "رجّعها"),
                    &cmd(&["undo", name, ""]),
                ),
            )
        });
    }
    dev_note(s, c);
}
/// The last version that worked, for the whole project.
fn back_rows(s: &mut Sheet, c: &Ctx) {
    let (l, r) = (c.l, c.room());
    if !r.l("made").is_empty() {
        s.head(l.t("Go back to an earlier version", "ارجع لنسخة سابقة"));
        s.dim(l.t(
            "Going back does not erase the current version. It stays in the drafts.",
            "الرجوع ما يمسح النسخة الحالية، تبقى في المسودات.",
        ));
        let g = r.at("good");
        if g.is_null() {
            s.say(l.t("The current version is the last one that works. For a single file, use “Bring the earlier one back” beside it.", "النسخة الحالية هي آخر نسخة عاملة. ولملف واحد فقط، استخدم «استعد السابق» عنده."));
        } else {
            let w = many(
                l,
                g.n("files") as usize,
                ("file goes back", "files go back"),
                ("ملف واحد يرجع", "ملفان يرجعان", "ملفات ترجع", "ملفاً يرجع"),
            );
            let at = c.when(g.at("at"));
            let row = s.row(
                "back",
                if g.s("kind") == "start" {
                    l.t("The version before this task", "نسخة ما قبل المهمة")
                } else {
                    l.t("The last version that opened without errors", "آخر نسخة انفتحت بلا أخطاء")
                },
                if at.is_empty() { w } else { format!("{at} · {w}") },
            );
            match council::go_back(c) {
                Some(a) => row.acts = vec![a],
                None => {
                    row.side(l.t("after they finish", "بعد ما يخلصون"), "");
                }
            }
        }
    }
}
