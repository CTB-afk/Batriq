//! What he wants to know when he comes back: what was done, why it was done so, how the design was chosen, and what changed.
use super::*;
use batriq_core::scene::{Scene, is_done, owner};

/// The tasks of the time he was away.
fn batch<'a>(r: &'a Value, t: &'a Value) -> Option<Vec<&'a Value>> {
    let at = |v: &Value| batriq_core::words::moment(v);
    let (since, until) = (at(r.at("awaySince")), at(r.at("awayUntil")));
    let within = |x: &Value| {
        x.s("id") == r.s("awayTask")
            || since.is_some_and(|s| at(x.at("at")).is_some_and(|a| a >= s && until.is_none_or(|u| a <= u)))
    };
    if since.is_some() && within(t) {
        return Some(r.l("tasks").iter().filter(|x| within(x)).collect());
    }
    (t.b("solo") || r.b("auto")).then(|| vec![t])
}
pub fn morning(s: &mut Sheet, c: &Ctx, t: &Value, scene: &Scene) {
    let (l, r) = (c.l, c.room());
    let Some(all) = batch(r, t) else { return };
    let goals: Vec<&Value> = all.iter().flat_map(|x| x.l("goals")).collect();
    let done: Vec<&&Value> = goals.iter().filter(|g| is_done(g)).collect();
    let stuck: Vec<&str> = goals.iter().filter(|g| g.s("status") == "needs_you").map(|g| g.s("title")).collect();
    let fixed = all.iter().flat_map(|x| x.l("slips")).filter(|x| x.b("solved")).count();
    let spent: f64 = all.iter().map(|x| r.at("paces").at(x.s("id")).n("busy")).sum();
    let busy = all.iter().any(|x| ["running", "queued"].contains(&x.s("status")));
    let wait = all.iter().find(|x| x.s("status") == "paused");
    let (n, total) = (done.len(), goals.len());
    s.card("", |s| {
        s.head(l.t("While you were away", "تقرير غيابك"));
        let time = span(l, spent);
        s.say(&if spent <= 0.0 {
            c.t("The work itself has not begun yet.", "ما بدأ الشغل الفعلي للحين.")
        } else if busy {
            say!(l, "They are working now, {time} so far.", "يعملون الآن، ومجموع وقتهم حتى الآن {time}.")
        } else {
            say!(l, "They worked for {time}.", "اشتغلوا {time}.")
        });
        if n > 0 {
            let pages = done.iter().filter(|g| g.s("file").to_ascii_lowercase().ends_with(".html")).count();
            let pics = done.iter().filter(|g| g.s("type") == "image").count();
            let mut w = vec![];
            if pages > 0 {
                w.push(many(l, pages, ("page", "pages"), ("صفحة واحدة", "صفحتان", "صفحات", "صفحة")));
            }
            if pics > 0 {
                w.push(many(l, pics, ("picture", "pictures"), ("صورة واحدة", "صورتان", "صور", "صورة")));
            }
            s.row("ok", say!(l, "Finished {n} of {total}", "اكتملت {n} من {total}"), w.join(l.t(", ", "، ")));
        }
        if fixed > 0 {
            let w = many(l, fixed, ("problem", "problems"), ("مشكلة واحدة", "مشكلتين", "مشاكل", "مشكلة"));
            s.row(
                "ok",
                say!(l, "Fixed {w}", "صلّحوا {w}"),
                l.t("The reviewer found them before they reached you", "اكتشفها المراجع قبل ما توصلك"),
            );
        }
        let moved = goals.iter().filter(|g| g.b("rescued")).count();
        if moved > 0 {
            let w = many(l, moved, ("task", "tasks"), ("مهمة واحدة", "مهمتين", "مهام", "مهمة"));
            s.row(
                "dot",
                say!(l, "Changed the way in {w}", "غيّروا الطريقة في {w}"),
                l.t(
                    "After it kept failing, instead of trying the same again",
                    "بعد ما تكرر الفشل، بدل إعادة نفس المحاولة",
                ),
            );
        }
        let chose = all.iter().map(|x| x.l("decisions").len()).sum();
        if chose > 0 {
            let w = many(l, chose, ("thing", "things"), ("قراراً واحداً", "قرارين", "قرارات", "قراراً"));
            s.row(
                "dot",
                say!(l, "Decided {w} for you", "قرروا عنك {w}"),
                l.t("The reasons are under “Why did you do it this way?”", "أسبابها تحت في «ليش سويتوا كذا؟»"),
            );
        }
        let rest = total - n - stuck.len();
        if rest > 0 {
            s.row("ring", say!(l, "{rest} left", "باقي {rest}"), wait.map_or(String::new(), |w| c.said(w.s("why"))));
        }
        if !stuck.is_empty() {
            let w = many(
                l,
                stuck.len(),
                ("task waits", "tasks wait"),
                ("مهمة تنتظر", "مهمتان تنتظران", "مهام تنتظر", "مهمة تنتظر"),
            );
            s.row("you", say!(l, "{w} for your decision", "{w} قرارك"), stuck.join(l.t(", ", "، ")));
        }
        let mut a = vec![];
        if r.b("page") {
            a.push(act(l.t("See the project", "شاهد المشروع"), "preview").icon("eye"));
        }
        if n > 0 {
            a.push(act(l.t("Before and after", "قبل وبعد"), "compare"));
        }
        s.acts(a);
        // what brings it forward is under the talk. It is here only while the talk is not in sight
        if let Some(w) = wait.filter(|w| !w.b("startAt")) {
            s.add("acts").look("alone").acts = super::council::resume_acts(c, w, scene);
        }
    });
}
/// Why it was done this way. Only from what was written down at the time: nobody is asked to make up a reason afterwards.
pub fn why(s: &mut Sheet, c: &Ctx, t: &Value) {
    let l = c.l;
    let goals = t.l("goals");
    if goals.is_empty() {
        return;
    }
    s.fold(
        &format!("why-{}", t.s("id")),
        l.t("Why did you do it this way?", "ليش سويتوا كذا؟"),
        false,
        |s| {
            s.dim(
                l.t("From what they wrote while working, not a new explanation.", "من سجلهم وقت الشغل، مو تفسير جديد."),
            );
            let led = t.at("led");
            if !led.is_null() {
                let n = c.name(led.s("member"));
                s.row("dot", say!(l, "{n} led the plan", "قاد الخطة {n}"), c.said(led.s("why")));
            }
            if t.b("critic") {
                let n = c.name(t.s("critic"));
                s.row(
                    "dot",
                    say!(l, "{n} argued against it", "المعارض {n}"),
                    l.t(
                        "The part of finding why the idea may fail before it is approved",
                        "مهمته يلقى أسباب فشل الفكرة قبل اعتمادها",
                    ),
                );
            }
            let id = if t.b("chosen") { t.s("chosen") } else { t.s("winner") };
            if let Some(g) = goals.iter().find(|g| g.s("id") == id) {
                let w = g.s("title");
                s.row(
                    "ok",
                    say!(l, "The approved design: “{w}”", "التصميم المعتمد: {w}"),
                    if t.b("chosen") {
                        l.t("You chose it", "اخترته أنت")
                    } else {
                        l.t("The reason is in design/reviews/choice.md", "سبب الاختيار في ملف design/reviews/choice.md")
                    },
                );
            }
            for d in strs(t.l("decisions")) {
                s.row("ok", d, l.t("Decided instead of asking you", "قرار بدل ما يسألونك"));
            }
            if !t.l("disputes").is_empty() {
                s.head(l.t("Where they differed", "وين اختلفوا"));
                council::verdicts(s, c, t.l("disputes"));
            }
            s.head(l.t("Each task", "كل مهمة"));
            for g in goals {
                let words = about(c, t, g);
                if !words.is_empty() {
                    s.fold(&format!("why-{}", g.s("id")), g.s("title"), false, |s| {
                        words.iter().for_each(|w| {
                            s.row("dot", w.as_str(), "");
                        });
                    });
                }
            }
        },
    );
}
fn about(c: &Ctx, t: &Value, g: &Value) -> Vec<String> {
    let l = c.l;
    let mut out = vec![];
    if g.b("why") {
        let (n, w) = (c.name(owner(g)), c.said(g.s("why")));
        out.push(say!(l, "{n} made it: {w}", "نفذها {n}: {w}"));
    }
    for x in t.l("slips").iter().filter(|x| x.s("goal") == g.s("id")).take(4) {
        let (n, w) = (
            if x.s("from") == "app" { l.t("The app's check", "فحص التطبيق") } else { c.name(x.s("from")) },
            x.s("what"),
        );
        out.push(say!(l, "{n} refused it: {w}", "{n} رفضها: {w}"));
    }
    if g.b("rescued") {
        let (n, w) = (c.name(g.at("rescued").s("by")), g.at("rescued").s("note"));
        out.push(say!(l, "An emergency meeting led by {n}: “{w}”", "اجتماع طوارئ بقيادة {n}: {w}"));
    }
    let n = c.name(g.s("checkedBy"));
    if g.b("settled") {
        let w = g.s("settled");
        out.push(say!(l, "{n} accepted it in spite of one remark: {w}", "قبلها {n} رغم ملاحظة باقية: {w}"));
    }
    if is_done(g) && g.b("checkedBy") {
        let tries = g.n("tries") as usize;
        out.push(if tries > 0 {
            let w = many(l, tries, ("change", "changes"), ("تعديل واحد", "تعديلين", "تعديلات", "تعديلاً"));
            say!(l, "{n} accepted it after {w}", "قبلها {n} بعد {w}")
        } else {
            say!(l, "{n} accepted it at the first review", "قبلها {n} من أول مراجعة")
        });
    }
    out
}
/// The competing designs beside each other.
pub fn contest(s: &mut Sheet, c: &Ctx, t: &Value) {
    let l = c.l;
    let goals = t.l("goals");
    let refs: Vec<&Value> = goals.iter().filter(|g| g.s("art") == "reference").collect();
    if refs.len() < 2 {
        return;
    }
    let won = if t.b("chosen") { t.s("chosen") } else { t.s("winner") };
    let open = !goals.iter().any(|g| ["asset", "layout"].contains(&g.s("art")) && g.b("by"))
        && !["done", "cancelled"].contains(&t.s("status"));
    s.head(l.t("The design contest", "منافسة التصاميم"));
    s.dim(if won.is_empty() {
        l.t(
            "Each design takes another direction. They choose the best fit, and you can choose too.",
            "كل تصميم له اتجاه مختلف. يختارون الأنسب، وتقدر تختار أنت.",
        )
    } else if t.b("chosen") {
        l.t("You chose the design they build on.", "اخترت أنت التصميم اللي يبنون عليه.")
    } else {
        l.t(
            "They chose one, and another member checks the choice. You can change it before the building starts.",
            "اختاروا واحداً، ويراجع الاختيار عضو ثاني. تقدر تغيّره قبل ما يبدؤون البناء.",
        )
    });
    let pics: Vec<Pic> = refs.iter().filter_map(|g| c.pic(g.s("draft"), g.s("title"))).collect();
    if !pics.is_empty() {
        s.add("pics").pics = pics;
    }
    for g in refs {
        let state = if is_done(g) {
            l.t("ready", "جاهز")
        } else if g.b("draft") {
            l.t("with the reviewer", "عند المراجع")
        } else if g.s("status") == "needs_you" {
            l.t("it did not work", "ما ضبط")
        } else {
            l.t("being drawn", "ينرسم")
        };
        let mine = g.s("id") == won;
        let r = s.row(if mine { "ok" } else { "image" }, g.s("title"), format!("{} · {state}", c.name(owner(g))));
        if mine {
            r.side(l.t("Approved", "المعتمد"), "good");
        } else if open && is_done(g) {
            r.act(act(l.t("Choose this", "اختر هذا"), cmd(&["choose", t.s("id"), g.s("id")])));
        }
    }
}
/// Every file this task touched, as it was and as it is.
pub fn compare(s: &mut Sheet, c: &Ctx, all: &[Change], what: &str) {
    let l = c.l;
    let w = many(
        l,
        all.len(),
        ("file changed", "files changed"),
        ("ملف واحد تغيّر", "ملفان تغيّرا", "ملفات تغيّرت", "ملفاً تغيّر"),
    );
    s.lead(
        l.t("Before and after", "قبل وبعد"),
        if !what.is_empty() {
            format!("{what} · {w}")
        } else if all.is_empty() {
            c.t("Nothing has changed yet.", "ما تغيّر شيء للحين.")
        } else {
            say!(l, "{w} in the last task.", "{w} في آخر مهمة.")
        },
    );
    for (i, f) in all.iter().enumerate() {
        let mut note = vec![];
        if f.before.is_none() {
            note.push(l.t("new", "جديد"));
        }
        if f.after.is_none() {
            note.push(l.t("deleted", "انحذف"));
        }
        s.fold_with(&format!("ch-{}", f.file), f.file.as_str(), note.join(l.t(", ", "، ")), i == 0, |s| {
            if f.picture {
                let side = |p: &Option<PathBuf>, w: &str| {
                    p.as_ref().map(|p| Pic { file: p.clone(), label: w.into(), ..Pic::default() })
                };
                s.add("pics").pics = [side(&f.before, l.t("Before", "قبل")), side(&f.after, l.t("After", "بعد"))]
                    .into_iter()
                    .flatten()
                    .collect();
            } else if let Some(d) = &f.diff {
                crate::md::code_block(s, "diff", d, c.dark);
            } else {
                s.dim(if f.before.is_some() {
                    l.t(
                        "Written again from the start, so comparing line by line does not help.",
                        "انكتب من جديد، فالمقارنة سطراً بسطر ما تفيد.",
                    )
                } else {
                    l.t("A whole new file.", "ملف جديد كامل.")
                });
            }
        });
    }
    s.acts([act(l.t("Done", "تم"), "shut").go()]);
}
