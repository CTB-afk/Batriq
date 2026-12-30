//! The plan, the minutes, and what they know about the project.
use super::*;
use batriq_core::scene::{Scene, current, is_done, is_todo, owner};
use batriq_core::words::{brief, tasks};

/// Why this member, which model and how much was left: only what really happened.
fn how_text(l: Lang, g: &Value) -> String {
    let h = g.at("how");
    if h.is_null() {
        return String::new();
    }
    let mut out = vec![];
    if !h.at("left").is_null() {
        let n = h.n("left");
        out.push(say!(l, "{n}% was left", "كان باقي له {n}%"));
    }
    let (chosen, model, via) = (h.s("chosen"), h.s("model"), h.s("via"));
    if !via.is_empty() {
        out.push(say!(l, "Written by {via}, in his place", "كتبها {via} مكانه"));
    } else if !chosen.is_empty() {
        out.push(say!(l, "With {chosen}, which you chose", "موديل {chosen} لأنك اخترته"));
    } else if !model.is_empty() {
        out.push(say!(l, "With {model}, because it is simple", "موديل {model} لأنها بسيطة"));
    } else if h.s("effort") == "low" {
        out.push(l.t("With light thinking, because it is simple", "بتفكير خفيف لأنها بسيطة").into());
    }
    out.join(l.t(". ", "، "))
}
/// Sentences after each other. Two that run in different ways would mix on one line, so each gets its own.
fn after(l: &[String]) -> String {
    l.iter().fold(String::new(), |mut all, x| {
        if !all.is_empty() {
            let last = all.rsplit('\n').next().unwrap_or_default();
            all += if crate::md::arabic(last) == crate::md::arabic(x) { ". " } else { "\n" };
        }
        all + x
    })
}
fn reviewed(c: &Ctx, g: &Value) -> String {
    let (l, by) = (c.l, g.s("checkedBy"));
    let n = c.name(by);
    match by {
        "" => String::new(),
        "user" => c.t("You accepted it", "قبلته أنت"),
        _ if by == owner(g) => say!(l, "{n} checked it alone", "راجعه {n} بنفسه"),
        _ => say!(l, "{n} checked it", "راجعه {n}"),
    }
}
pub fn goal_state(c: &Ctx, g: &Value) -> (&'static str, &'static str) {
    let l = c.l;
    let on = c.k.working().iter().any(|q| q.s("goal") == g.s("id"));
    match g.s("status") {
        "done" => (l.t("Accepted", "انقبلت"), "good"),
        "check" => (l.t("With the reviewer", "عند المراجع"), "on"),
        "needs_you" => (l.t("Needs your decision", "تحتاج قرارك"), "you"),
        _ if on => (l.t("Being made", "يشتغل عليها"), "on"),
        _ => (l.t("Not started", "ما بدأت"), ""),
    }
}
/// What the app checked by itself about this file: worked out by a program, and references found in their registers.
fn marks(s: &mut Sheet, c: &Ctx, g: &Value) {
    let l = c.l;
    if g.b("code") {
        s.row(
            "sum",
            l.t("Worked out by code", "محسوب بكود"),
            l.t(
                "The numbers came from code the app ran, and another member checked it",
                "الأرقام طلعت من كود شغّله التطبيق، وراجعه عضو ثاني",
            ),
        );
    }
    let all = g.l("cites");
    if all.is_empty() {
        return;
    }
    let ok = all.iter().filter(|x| x.s("state") == "found" && !x.b("taken")).count();
    let no = all.iter().filter(|x| x.s("state") == "none" || x.b("taken")).count();
    let n = all.len();
    let title = if no > 0 {
        say!(l, "{no} of {n} references do not exist", "{no} من {n} مراجع غير موجودة")
    } else if ok == n {
        let w = many(
            l,
            ok,
            ("reference is", "references are"),
            ("مرجع واحد موجود", "مرجعان موجودان", "مراجع موجودة", "مرجعاً موجوداً"),
        );
        say!(l, "{w} in the official register", "{w} في السجل الرسمي")
    } else {
        say!(l, "{ok} of {n} references confirmed", "{ok} من {n} مراجع تأكدنا منها")
    };
    s.fold(&format!("cites-{}", g.s("id")), title, false, |s| {
        for x in all {
            let bad = x.s("state") == "none" || x.b("taken");
            let note = if x.b("taken") {
                l.t("A withdrawn paper", "ورقة مسحوبة").into()
            } else if x.s("state") == "none" {
                l.t("Not in the register", "غير موجود في السجل").into()
            } else if x.s("state") == "unknown" {
                l.t("We could not confirm it", "ما قدرنا نتأكد منه").to_string()
            } else {
                let year = x.at("year").as_i64().map_or_else(|| x.s("year").to_string(), |y| y.to_string());
                let w: Vec<&str> = [x.s("title"), x.s("who"), &year].into_iter().filter(|w| !w.is_empty()).collect();
                if w.is_empty() { l.t("It is there", "موجود").into() } else { w.join(l.t(", ", "، ")) }
            };
            s.row(
                if bad {
                    "bad"
                } else if x.s("state") == "found" {
                    "ok"
                } else {
                    "ring"
                },
                x.s("id"),
                note,
            );
        }
        if ok + no < n {
            s.dim(l.t(
                "What we could not confirm may still be right. Its register did not answer.",
                "اللي ما تأكدنا منه ممكن يكون صحيحاً، لكن سجله ما رد.",
            ));
        }
    });
}
/// Another task that needs nothing of this one and is with another member, so both can go on at once.
fn beside<'a>(t: &'a Value, g: &Value) -> Option<&'a Value> {
    let needs = |x: &Value| {
        let mut l: Vec<String> = strs(x.l("needs")).into_iter().map(String::from).collect();
        l.sort();
        l
    };
    t.l("goals")
        .iter()
        .find(|x| x.s("id") != g.s("id") && !is_done(x) && !is_done(g) && owner(x) != owner(g) && needs(x) == needs(g))
}
/// What has to come before is above what waits for it.
fn in_turn(goals: &[Value]) -> Vec<&Value> {
    fn deep(all: &[Value], g: &Value, left: usize) -> usize {
        let needs = strs(g.l("needs"));
        let before = all.iter().filter(|x| needs.contains(&x.s("id")));
        if left == 0 { 0 } else { before.map(|x| deep(all, x, left - 1) + 1).max().unwrap_or(0) }
    }
    let mut out: Vec<&Value> = goals.iter().collect();
    out.sort_by_cached_key(|g| deep(goals, g, goals.len().min(8)));
    out
}
/// Why each one took what it took.
fn reasons(s: &mut Sheet, c: &Ctx, t: &Value) {
    let l = c.l;
    let of = |g: &Value| {
        let why = Some(open_end(&c.said(g.s("why"))).to_string()).filter(|x| !x.is_empty());
        after(&why.into_iter().chain(Some(how_text(l, g)).filter(|x| !x.is_empty())).collect::<Vec<_>>())
    };
    let all: Vec<(&Value, String)> = t.l("goals").iter().map(|g| (g, of(g))).filter(|x| !x.1.is_empty()).collect();
    if all.is_empty() {
        return;
    }
    s.fold(
        &format!("split-{}", t.s("id")),
        l.t("Why the work is divided this way", "ليش توزعت المهام كذا"),
        false,
        |s| {
            for (g, w) in all {
                s.row("dot", g.s("title"), w).who(owner(g), "idle");
            }
        },
    );
}
fn goal_row(s: &mut Sheet, c: &Ctx, t: &Value, g: &Value) {
    let (l, id) = (c.l, owner(g));
    let on = c.k.working().iter().any(|q| q.s("goal") == g.s("id"));
    let mood = if is_done(g) {
        "happy"
    } else if on {
        "work"
    } else if g.s("status") == "needs_you" {
        "wait"
    } else {
        "idle"
    };
    let team = c.team();
    let staff = crate::pages::staff::writers(c);
    let free = is_todo(g) && !is_picture(g.s("file")) && g.s("type") != "image";
    let edit = t.s("status") == "approve" && free && team.len() + staff.len() > 1;
    let mind = c.name(id);
    let named = Some(g.s("staff")).filter(|x| !x.is_empty()).and_then(|x| crate::pages::staff::name_of(c, x));
    let who = named.map_or(mind.to_string(), |n| say!(l, "{n}, with {mind}’s mind", "{n} بعقل {mind}"));
    let mut about = vec![if is_done(g) {
        say!(l, "{who} made it", "نفّذها {who}")
    } else {
        say!(l, "{who} makes it", "ينفّذها {who}")
    }];
    if g.b("askedBy") {
        let by = c.name(g.s("askedBy"));
        about[0] += &say!(l, ", asked for by {by}", "، وطلبها {by}");
    }
    let needs = strs(g.l("needs"));
    let wait: Vec<String> = t
        .l("goals")
        .iter()
        .filter(|x| needs.contains(&x.s("id")))
        .map(|x| l.t("“{}”", "«{}»").replace("{}", &brief(x.s("title"), 40)))
        .collect();
    let mut more = vec![];
    if is_done(g) {
        more.push(reviewed(c, g));
        let ms = c.room().at("paces").at(t.s("id")).at("goals").n(g.s("id"));
        if ms > 0.0 {
            let x = span(l, ms);
            more.push(say!(l, "Took {x}", "أخذت {x}"));
        }
    }
    if !is_done(g) && !wait.is_empty() {
        let w = wait.join(l.t(", ", "، "));
        more.push(say!(l, "Starts after {w}", "تبدأ بعد {w}"));
    }
    if let Some(x) = beside(t, g) {
        let w = brief(x.s("title"), 40);
        more.push(say!(l, "Can go on together with “{w}”", "تقدر تمشي مع «{w}» بنفس الوقت"));
    }
    about.extend(more.into_iter().filter(|x| !x.is_empty()));
    let (word, tone) = goal_state(c, g);
    let r = s.row("dot", g.s("title"), after(&about)).who(id, mood);
    if !edit {
        r.side(word, tone);
    }
    if g.b("file") {
        let f = g.s("file");
        if is_done(g) {
            r.act(act(f.rsplit('/').next().unwrap_or(f), cmd(&["open", &format!("output/{f}")])).icon("file"));
        } else {
            r.text = crate::md::code(f);
        }
    }
    // also while they work: a specialist is called to what nobody has begun
    if free && !edit && !on && !["done", "cancelled"].contains(&t.s("status")) {
        for (x, n) in staff.iter().filter(|x| x.0 != g.s("staff")) {
            r.menu(act(say!(l, "Give it to {n}", "أعطها {n}"), cmd(&["give", t.s("id"), g.s("id"), x])).icon("people"));
        }
    }
    if edit {
        let his = staff.iter().position(|x| x.0 == g.s("staff")).map(|i| i + team.len());
        let now = his.or_else(|| team.iter().position(|m| *m == id)).unwrap_or(0) as i32;
        let names = staff.iter().map(|x| x.1.clone());
        let options = team.iter().map(|m| c.name(m).to_string()).chain(names).collect();
        s.choice(&cmd(&["assign", t.s("id"), g.s("id")]), "", "", options, now);
    }
    marks(s, c, g);
}
/// The pieces of the plan that were to bring this requirement about.
pub fn pieces_of<'a>(t: &'a Value, q: &'a Value) -> impl Iterator<Item = &'a Value> {
    t.l("goals").iter().filter(|g| g.l("covers").contains(q.at("id")))
}
/// What nobody judged yet: written and waiting, a part of it, held up, or not begun. Written is not proved.
fn stage_of(l: Lang, t: &Value, q: &Value) -> (&'static str, &'static str, &'static str) {
    let all: Vec<&Value> = pieces_of(t, q).collect();
    let done = all.iter().filter(|g| batriq_core::scene::is_done(g)).count();
    match () {
        () if all.iter().any(|g| g.s("status") == "needs_you") => ("bad", l.t("Held up", "متعثر"), "bad"),
        () if all.is_empty() => ("ring", l.t("Not checked", "ما انفحص"), ""),
        () if done == all.len() => ("ring", l.t("Written, not proved yet", "انكتب، ولسه ما تحقق"), "you"),
        () if done > 0 => ("ring", l.t("A part of it", "جزء منه"), "you"),
        () => ("ring", l.t("Not begun", "ما بدأ"), ""),
    }
}
/// Every requirement with what proves it. What nobody judged says so.
pub fn proofs(s: &mut Sheet, c: &Ctx, t: &Value) {
    let l = c.l;
    let mut all: Vec<&Value> = t.l("reqs").iter().collect();
    let rank = |q: &Value| {
        if q.at("ok") == false {
            0
        } else if q.b("ok") {
            2
        } else {
            1
        }
    };
    all.sort_by_key(|q| rank(q));
    for q in all {
        let (sign, word, tone) = match q.at("ok") {
            Value::Bool(true) => ("ok", l.t("Proved", "متحقق"), "good"),
            Value::Bool(false) => ("bad", l.t("Missing", "ناقص"), "bad"),
            _ => stage_of(l, t, q),
        };
        let mut note = vec![];
        if q.at("ok").is_null() {
            let held = pieces_of(t, q).find(|g| g.s("status") == "needs_you" && g.b("why"));
            note.extend(held.map(|g| format!("{}: {}", g.s("title"), said::said(l, g.s("why")))));
        }
        if q.s("from") == "team" {
            note.push(l.t("Added by the team", "أضافه الفريق").to_string());
        }
        if q.b("note") {
            note.push(q.s("note").into());
        }
        if q.b("try") {
            note.push(format!("{} {}", l.t("Try it:", "جرّبه:"), q.s("try")));
        }
        let r = s.row(sign, q.s("text"), note.join("\n")).side(word, tone);
        if q.b("file") {
            r.act(act(l.t("Open", "افتحه"), cmd(&["open", &format!("output/{}", q.s("file"))])));
        }
    }
}
pub fn spent(s: &mut Sheet, c: &Ctx, t: &Value) {
    let l = c.l;
    let Some(all) = t.at("spent").as_object().filter(|x| !x.is_empty()) else { return };
    s.fold(
        &format!("spent-{}", t.s("id")),
        l.t("How much this task used", "كم استهلكوا في هذه المهمة"),
        false,
        |s| {
            for (m, x) in all {
                let turns = many(l, x.n("turns") as usize, ("turn", "turns"), ("دور واحد", "دورين", "أدوار", "دوراً"));
                let words = if x.at("out").is_null() {
                    say!(l, "{turns}. Its program does not say how much it used", "{turns}، وبرنامجه ما يبلّغ كم استهلك")
                } else {
                    let (read, wrote) = (thousands(x.n("in")), thousands(x.n("out")));
                    let again = if x.n("again") > 0.0 {
                        let a = thousands(x.n("again"));
                        say!(
                            l,
                            " ({a} of them from its memory, which costs less)",
                            " (منها {a} مكررة من ذاكرته، واستهلاكها أقل)"
                        )
                    } else {
                        String::new()
                    };
                    say!(
                        l,
                        "{turns}, read {read}{again} and wrote {wrote} tokens",
                        "{turns}، قرأ {read}{again} وكتب {wrote} توكن"
                    )
                };
                let words = match x.at("cost").as_f64() {
                    Some(n) => format!("{words} · {}", crate::pages::usage::money(n)),
                    None => words,
                };
                s.row("clock", c.name(m), words).side(strs(x.l("models")).join(", "), "");
            }
            s.dim(l.t("The numbers are as their own programs report them.", "الأرقام كما أبلغتها برامجهم الرسمية."));
        },
    );
}
/// What they are never to touch.
fn limits(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let x = c.room().at("context");
    if x.is_null() {
        return;
    }
    s.head(l.t("Not to be changed", "ممنوع تغييره"));
    if x.l("limits").is_empty() {
        s.dim(l.t("Nothing is off limits yet.", "ما فيه شيء ممنوع للحين."));
    }
    for one in x.l("limits") {
        let mut note =
            if one.b("only") { c.t("For this task only. ", "لهذه المهمة فقط. ") } else { String::new() };
        let files = strs(one.l("files")).join(", ");
        note += &if files.is_empty() {
            c.t("No file named, so the auditor watches it", "بلا ملف محدد، فيراقبه المدقق")
        } else {
            say!(l, "The app blocks it: {files}", "يمنعه التطبيق: {files}")
        };
        s.row("no", one.s("text"), note).menu(
            act(
                l.t("Remove", "احذفه"),
                sure(
                    l.t("Allow it to be changed?", "تسمح بتغييره؟"),
                    one.s("text"),
                    l.t("Remove the limit", "احذف المنع"),
                    &cmd(&["limit-drop", one.s("id")]),
                ),
            )
            .risk(),
        );
    }
    s.field("limit-text", "", l.t("Example: do not change the payment page", "مثال: لا تغيّروا صفحة الدفع"));
    s.field("limit-file", "", l.t("Its files, if you like", "ملفاته، اختياري"))
        .act(act(l.t("Forbid it", "امنعه"), "limit-add"));
}
fn remove_act(c: &Ctx, t: &Value) -> Act {
    let l = c.l;
    act(
        l.t("Delete the request", "احذف الطلب"),
        sure_risk(
            l.t("Delete this request?", "تحذف هذا الطلب؟"),
            l.t(
                "The request and its talk are removed from Batriq. The files that were finished stay.",
                "ينحذف الطلب وكلامه من بطريق. الملفات اللي خلصت باقية.",
            ),
            l.t("Delete it", "احذفه"),
            &cmd(&["task", t.s("id"), "remove"]),
        ),
    )
    .risk()
}
fn editable(t: &Value) -> bool {
    !["done", "attention", "cancelled"].contains(&t.s("status"))
}
fn details(s: &mut Sheet, c: &Ctx, t: &Value) {
    let (l, id) = (c.l, t.s("id"));
    let reqs = t.l("reqs");
    if !reqs.is_empty() {
        let n = reqs.len();
        s.fold(
            &format!("req-{id}"),
            say!(l, "Requirements ({n})", "المتطلبات ({n})"),
            reqs.iter().any(|q| q.at("ok") == false),
            |s| proofs(s, c, t),
        );
    }
    let answered = t.l("answered");
    if !answered.is_empty() {
        let n = answered.len();
        s.fold(
            &format!("ans-{id}"),
            say!(l, "Their questions and the answers ({n})", "أسئلتهم وجوابها ({n})"),
            false,
            |s| {
                for a in answered {
                    let mine = a.s("by") == "user";
                    s.row(if mine { "ok" } else { "dot" }, a.s("text"), a.s("pick")).side(
                        if mine {
                            l.t("your answer", "جوابك")
                        } else {
                            l.t("what they suggested", "اقتراحهم")
                        },
                        "",
                    );
                }
            },
        );
    }
    if t.b("report") {
        s.fold(&format!("rep-{id}"), l.t("The final report", "التقرير النهائي"), false, |s| {
            crate::md::write(s, t.s("report"), c.dark)
        });
    }
    spent(s, c, t);
    s.fold(&format!("txt-{id}"), l.t("What you wrote", "نص طلبك"), false, |s| {
        s.say(t.s("text"));
        if let Some(p) = c.pic(t.s("image"), l.t("The attached picture", "الصورة المرفقة")) {
            s.add("pics").pics = vec![p];
        }
    });
}
fn editor(s: &mut Sheet, c: &Ctx, t: &Value) {
    let l = c.l;
    s.lead(
        l.t("Change the request", "عدّل الطلب"),
        l.t(
            "They start again with the new words. The files that were finished stay in the project.",
            "يبدؤون من جديد بالنص الجديد. الملفات اللي خلصت تبقى في المشروع.",
        ),
    );
    s.area(&format!("edit-{}", t.s("id")), "", "", 10).value = t.s("text").into();
    s.acts([
        act(l.t("Save and start again", "احفظ وابدؤوا من جديد"), cmd(&["task", t.s("id"), "edit"])).go(),
        act(l.t("Cancel", "إلغاء"), "edit-off"),
    ]);
}
pub fn studio(s: &mut Sheet, c: &Ctx, t: &Value) {
    let l = c.l;
    let goals = t.l("goals");
    let race = goals.iter().filter(|g| g.s("art") == "reference").count() > 1;
    let images: Vec<&Value> =
        goals.iter().filter(|g| g.s("type") == "image" && !(race && g.s("art") == "reference")).collect();
    let guide = strs(t.l("fieldGuide"));
    if (!t.b("studio") && guide.is_empty()) || (images.is_empty() && guide.is_empty()) {
        return;
    }
    s.head(if images.is_empty() {
        l.t("The skill of this task", "مهارة المهمة")
    } else {
        l.t("The studio", "الاستوديو")
    });
    for two in images.chunks(2) {
        let pics: Vec<Pic> = two.iter().filter_map(|g| c.pic(g.s("draft"), g.s("title"))).collect();
        if !pics.is_empty() {
            s.add("pics").pics = pics;
        }
        for g in two {
            let mut w = vec![
                if g.s("status") == "done" {
                    l.t("approved", "معتمد")
                } else if g.b("draft") {
                    l.t("being checked", "تحت المراجعة")
                } else {
                    l.t("waiting to be drawn", "بانتظار الرسم")
                }
                .to_string(),
                c.name(owner(g)).into(),
            ];
            let n = g.n("tries") as usize;
            if n > 0 {
                w.push(many(l, n, ("change", "changes"), ("تعديل واحد", "تعديلان", "تعديلات", "تعديلاً")));
            }
            if g.b("enlarged") {
                let x = g.n("enlarged");
                w.push(say!(l, "{x} times its first size", "مكبّرة {x} مرة عن أصلها"));
            }
            let head = if g.s("art") == "reference" {
                format!("{} · {}", l.t("Reference", "مرجع"), g.s("title"))
            } else {
                g.s("title").into()
            };
            let r = s.row("image", head, w.join(" · "));
            if g.b("original") {
                r.act(act(l.t("Before it was sized", "قبل ضبط المقاس"), cmd(&["open", g.s("original")])));
            }
        }
    }
    if !guide.is_empty() {
        s.fold(
            &format!("field-{}", t.s("id")),
            l.t("What guided them in this task", "الإرشادات المستخدمة لهذه المهمة"),
            false,
            |s| plain(s, &guide, "dot"),
        );
    }
}

pub fn page(s: &mut Sheet, c: &Ctx, x: &Scene) {
    let (l, r) = (c.l, c.room());
    let Some(t) = current(r) else {
        s.empty(
            "claude",
            "idle",
            l.t("No plan yet", "ما فيه خطة بعد"),
            l.t(
                "It shows here once you write what you want and they divide the work.",
                "تطلع هنا أول ما تكتب طلبك ويوزعون المهام.",
            ),
            vec![],
        );
        limits(s, c);
        crate::pages::staff::of_project(s, c);
        crate::pages::models::reach(s, c);
        crate::pages::usage::of_project(s, c);
        return recall::kept(s, c);
    };
    if let Some(t) = c.ui.edit.as_ref().and_then(|id| r.l("tasks").iter().find(|t| t.s("id") == id)) {
        return editor(s, c, t);
    }
    if crate::pages::staff::table(s, c, t) {
        s.line();
        return crate::pages::staff::of_project(s, c);
    }
    let goals = t.l("goals");
    let stuck: Vec<&Value> = goals.iter().filter(|g| g.s("status") == "needs_you").collect();
    let (done, all, wait) =
        (goals.iter().filter(|g| is_done(g)).count(), tasks(l, goals.len()), t.s("status") == "approve");
    let (title, text) = if wait {
        (
            c.t("The plan is ready", "خطتهم جاهزة"),
            c.t("Nothing is written in your project before you approve.", "ما ينكتب شيء في مشروعك قبل موافقتك."),
        )
    } else {
        let n = tasks(l, stuck.len());
        let head = if stuck.is_empty() {
            c.t("The plan", "الخطة")
        } else {
            say!(l, "{n}: your decision is needed", "{n} تحتاج قرارك")
        };
        let now = status(l, t.s("status"));
        let text = if t.b("mode") {
            say!(
                l,
                "{now}. You asked only for their opinion, so there are no tasks and no file is changed.",
                "{now}. طلبت رأيهم فقط، فما فيه مهام وما يتغيّر أي ملف."
            )
        } else if goals.is_empty() {
            say!(l, "{now}. They agree first, then their tasks show here.", "{now}. يتفقون أول، ثم تطلع مهامهم هنا.")
        } else {
            let (n, some) = (goals.len(), tasks(l, done));
            let head = if done == 0 {
                say!(l, "None of the {all} is finished yet.", "ما اكتملت أي مهمة من {n}.")
            } else {
                say!(l, "Finished {done} of {all}.", "اكتملت {some} من {n}.")
            };
            let ms = r.at("paces").at(t.s("id")).n("total");
            if ms > 0.0 {
                let x = span(l, ms);
                let n = crate::pages::usage::asks(l, t.n("turns") as u32);
                format!("{head} {}", say!(l, "{x} and {n} so far.", "مضى {x} و{n}."))
            } else {
                head
            }
        };
        (head, text)
    };
    s.lead(title, text);
    crate::pages::drive::glimpse(s, c, t);
    phases(s, c, x, t);
    if !goals.is_empty() {
        s.acts([act(l.t("See it as a map", "شوفها خريطة"), cmd(&["map", t.s("id")])).icon("eye")]);
    }
    if !c.simple() {
        board::line(s, c, t);
    }
    if !goals.is_empty() && !wait {
        let busy = c.k.working();
        let mark = |g: &Value| {
            let now = busy.iter().any(|q| q.s("goal") == g.s("id")) || ["check", "needs_you"].contains(&g.s("status"));
            (
                owner(g).to_string(),
                if is_done(g) {
                    "done"
                } else if now {
                    "now"
                } else {
                    ""
                },
            )
        };
        let n = goals.len();
        s.add("track").title(say!(l, "{done} of {n} tasks finished", "اكتملت {done} من {n} مهام")).marks =
            in_turn(goals).into_iter().map(mark).collect();
    }
    if x.card != "stuck" {
        stuck.iter().for_each(|g| council::stuck_card(s, c, t, g));
    }
    insight::contest(s, c, t);
    studio(s, c, t);
    insight::morning(s, c, t, x);
    in_turn(goals).into_iter().for_each(|g| goal_row(s, c, t, g));
    reasons(s, c, t);
    council::shares(s, c, t);
    if wait {
        s.card("", |s| {
            s.row(
                "folder",
                l.t("What happens when you approve?", "وش يصير لما تعتمدها؟"),
                if r.b("folder") {
                    l.t(
                        "They write inside your project's folder only, and a copy is kept before every change.",
                        "يكتبون داخل مجلد مشروعك فقط، وتنحفظ نسخة قبل كل تعديل.",
                    )
                } else {
                    l.t(
                        "They write inside the project's folder in Batriq, and a copy is kept before every change.",
                        "يكتبون داخل مجلد المشروع في بطريق، وتنحفظ نسخة قبل كل تعديل.",
                    )
                },
            );
            crate::pages::usage::before(s, c, t.s("id"));
            // the one who approves is under the talk. It is here only while the talk is not in sight
            s.add("acts").look("alone").acts =
                vec![council::approve_act(l, t, x), act(l.t("Later", "أجّلها"), cmd(&["task", t.s("id"), "stop"]))];
            s.acts([act(l.t("Change the request", "عدّل الطلب"), cmd(&["edit", t.s("id")])).icon("pen")]);
        });
    }
    s.line();
    if c.simple() {
        s.dim(l.t("The advanced parts are hidden.", "الأجزاء المتقدمة مخفية."));
        s.acts([act(l.t("Show everything", "أظهر كل شيء"), cmd(&["simple", "0"])).icon("eye")]);
    } else {
        details(s, c, t);
        insight::why(s, c, t);
        recall::reach(s, c, t);
        studied(s, c, t);
        kit(s, c);
        knows(s, c);
        limits(s, c);
        crate::pages::staff::of_project(s, c);
        crate::pages::models::reach(s, c);
        crate::pages::usage::of_project(s, c);
        recall::kept(s, c);
    }
    if !wait {
        let edit =
            editable(t).then(|| act(l.t("Change the request", "عدّل الطلب"), cmd(&["edit", t.s("id")])).icon("pen"));
        let done = t.s("status") == "done";
        let keep = done.then(|| {
            act(l.t("Keep it as a template", "احفظها قالباً"), cmd(&["arrange", r.s("id"), t.s("id")])).icon("save")
        });
        s.acts(edit.into_iter().chain(keep).chain([remove_act(c, t)]));
    }
    let older: Vec<&Value> = r.l("tasks").iter().filter(|o| o.s("id") != t.s("id")).rev().collect();
    if !older.is_empty() {
        s.head(l.t("Earlier requests", "طلبات سابقة"));
    }
    for o in older {
        let mut note = format!("{}{}{}", status(l, o.s("status")), l.t(", ", "، "), c.when(o.at("at")));
        if o.b("from") {
            let n = c.name(o.s("from"));
            note += &say!(l, ", chosen by {n}", "، اختارها {n}");
        }
        s.fold_with(&format!("old-{}", o.s("id")), brief(o.s("text"), 70), note, false, |s| {
            o.l("goals").iter().for_each(|g| goal_row(s, c, o, g));
            details(s, c, o);
            let mut a = vec![];
            if editable(o) {
                a.push(act(l.t("Change the request", "عدّل الطلب"), cmd(&["edit", o.s("id")])));
            }
            if o.s("status") == "paused" {
                a.extend(council::resume_acts(c, o, x).into_iter().map(|mut a| {
                    a.tone = "";
                    a
                }));
            }
            a.push(remove_act(c, o));
            s.acts(a);
        });
    }
}
pub fn phase_name(l: Lang, i: usize) -> &'static str {
    let (en, ar) = [
        ("Discussion", "النقاش"),
        ("Requirements", "المتطلبات"),
        ("Plan", "الخطة"),
        ("Work and review", "التنفيذ والمراجعة"),
        ("Audit", "التدقيق"),
        ("Ready", "جاهز"),
    ][i.min(5)];
    if l == Lang::Ar { ar } else { en }
}
fn phases(s: &mut Sheet, c: &Ctx, x: &Scene, t: &Value) {
    if t.b("mode") {
        return; // they only talk: there are no stages after it
    }
    let i = usize::from(x.phase);
    let name = if i == 0 && t.b("small") { c.l.t("Opinion", "الرأي") } else { phase_name(c.l, i) };
    let n = i + 1;
    s.dim(&say!(c.l, "Stage {n} of 6: {name}", "المرحلة {n} من 6: {name}"));
}
/// What the team carries from one task, or one week, to the next.
fn knows(s: &mut Sheet, c: &Ctx) {
    let (l, x) = (c.l, c.room().at("context"));
    if x.l("open").is_empty() && x.l("problems").is_empty() && x.l("decisions").is_empty() {
        return;
    }
    s.fold(
        "knows",
        l.t("What they know about the project before each task", "وش يعرفون عن المشروع قبل كل مهمة"),
        false,
        |s| {
            s.dim(l.t(
                "They read it even after a week, or in another chat of the same project.",
                "يقرؤونه ولو بعد أسبوع، أو في شات ثاني لنفس المشروع.",
            ));
            if !x.l("open").is_empty() {
                s.head(l.t("Still missing", "ناقص للحين"));
                x.l("open").iter().for_each(|q| {
                    s.row("ring", q.s("text"), q.s("note"));
                });
            }
            if !x.l("decisions").is_empty() {
                s.head(l.t("Decisions and their reasons", "القرارات وأسبابها"));
                for d in x.l("decisions") {
                    s.row(
                        "ok",
                        d.s("text"),
                        if d.b("why") {
                            format!("{} {}", l.t("The reason:", "السبب:"), d.s("why"))
                        } else {
                            String::new()
                        },
                    );
                }
            }
            if !x.l("problems").is_empty() {
                s.head(l.t("Problems that showed", "مشاكل ظهرت"));
                problems(s, l, x.l("problems"));
            }
        },
    );
}
fn problems(s: &mut Sheet, l: Lang, all: &[Value]) {
    for p in all {
        let mut w = vec![];
        if p.b("cause") {
            w.push(format!("{} {}", l.t("The reason:", "السبب:"), open_end(p.s("cause"))));
        }
        w.push(if p.b("solved") {
            format!(
                "{} {}",
                l.t("The fix:", "الحل:"),
                if p.b("fix") { p.s("fix") } else { l.t("changed, then accepted", "تعدّل ثم انقبل") }
            )
        } else {
            l.t("Not solved", "ما انحلت").into()
        });
        s.row(if p.b("solved") { "ok" } else { "bad" }, p.s("what"), w.join(". "));
    }
}

/// Every source with what the app itself saw when it opened it.
pub fn facts(s: &mut Sheet, c: &Ctx, all: &[Value]) {
    let l = c.l;
    for f in all {
        let (sign, saw) = match f.s("state") {
            "read" => ("ok", l.t("It opened, and the words are on the page", "انفتح، ونصه موجود في الصفحة")),
            "closed" => ("no", l.t("Its website did not let us open it", "موقعه ما سمح لنا نفتحه")),
            _ => ("ring", l.t("It opened, and the exact words were not found", "انفتح، وما لقينا النص حرفياً")),
        };
        let title = if f.b("title") {
            f.s("title")
        } else if f.b("site") {
            f.s("site")
        } else {
            f.s("url")
        };
        let r = s.row(sign, "", format!("{title}. {saw} {}", c.when(f.at("at"))));
        r.text = crate::md::plain(f.s("text"));
        r.act(act(l.t("Open", "افتحه"), cmd(&["web", f.s("url")])).icon("out"));
    }
}
fn studied(s: &mut Sheet, c: &Ctx, t: &Value) {
    let (l, x) = (c.l, t.at("study"));
    let n = x.l("found").len();
    if !t.b("studied") || (n == 0 && x.l("unknown").is_empty()) {
        return;
    }
    let title = if n > 0 {
        say!(l, "The project's sources ({n})", "مصادر المشروع ({n})")
    } else {
        c.t("They found no source that opens", "ما لقوا مصدراً ينفتح")
    };
    s.fold(&format!("st-{}", t.s("id")), title, false, |s| {
        facts(s, c, x.l("found"));
        if !x.l("advice").is_empty() {
            s.head(l.t("What each one concluded", "خلاصة كل باحث"));
            x.l("advice").iter().for_each(|a| {
                s.row("ok", a.s("text"), c.name(a.s("by")));
            });
        }
        if !x.l("unknown").is_empty() {
            s.head(l.t("What they found no source for", "ما لقوا له مصدراً"));
            plain(s, &strs(x.l("unknown")), "dot");
        }
    });
}
/// The skills this project is worked by: who read each one, and what was left out and why.
fn kit(s: &mut Sheet, c: &Ctx) {
    let (l, k) = (c.l, c.room().at("kit"));
    let (list, out) = (k.l("list"), k.l("out"));
    if list.is_empty() && out.is_empty() {
        return;
    }
    let n = list.len();
    let title = if n > 0 {
        say!(l, "The project's skills ({n})", "مهارات المشروع ({n})")
    } else {
        c.t("The project's skills: nothing suited it", "مهارات المشروع: ما فيه شيء مناسب")
    };
    s.fold("kit", title, false, |s| {
        s.dim(if list.iter().any(|x| x.s("from") == "ready") {
            l.t(
                "Chosen from your library for this idea, and checked before anybody works by them.",
                "اختاروها من مكتبتك على حسب فكرتك، وانفحصت قبل ما يشتغلون بها.",
            )
        } else {
            l.t("Chosen from your library for this idea.", "اختاروها من مكتبتك على حسب فكرتك.")
        });
        for x in list {
            let by = c.name(x.s("by"));
            let read = if x.s("from") != "ready" {
                c.t("One of your approved skills", "من مهاراتك المعتمدة")
            } else if x.b("by") {
                say!(l, "{by} read it", "قرأها {by}")
            } else {
                c.t("Only the app checked it", "فحصها التطبيق فقط")
            };
            let why_said = c.said(x.s("why"));
            let why = open_end(&why_said);
            s.row("ok", c.said(x.s("name")), if why.is_empty() { read } else { format!("{why}. {read}") });
        }
        if !out.is_empty() {
            s.head(l.t("Taken off the list", "انشالت من القائمة"));
            for x in out {
                let by = c.name(x.s("by"));
                let who = if x.b("by") {
                    say!(l, "{by} decided", "قرار {by}")
                } else {
                    c.t("The app's check", "فحص التطبيق")
                };
                let why_said = c.said(x.s("why"));
                s.row("no", c.said(x.s("name")), format!("{}. {who}", open_end(&why_said)));
            }
            s.dim(l.t(
                "Want one of them? Write its name in your request, and they look at it again.",
                "تبي وحدة منها؟ اكتب اسمها في طلبك، ويرجعون ينظرون فيها.",
            ));
        }
    });
}

pub fn minutes(s: &mut Sheet, c: &Ctx, x: &Scene) {
    let l = c.l;
    let all = council::decisions(c);
    let bad = c.room().at("context").l("problems");
    talk::pinned(s, c);
    council::differ(s, c, x);
    crate::pages::staff::kept(s, c);
    if all.is_empty() && bad.is_empty() {
        if s.rows.is_empty() {
            s.empty(
                "chatgpt",
                "listen",
                l.t("The minutes are empty", "المحضر فاضي"),
                l.t(
                    "Every decision is written here with its reason, and who disagreed.",
                    "ينكتب هنا كل قرار بسببه، ومن اعترض عليه.",
                ),
                vec![],
            );
        }
        return;
    }
    s.lead(
        l.t("The minutes", "المحضر"),
        l.t(
            "The decisions that matter, who disagreed, and how it was settled.",
            "القرارات المهمة، ومن اعترض عليها، وكيف انحسمت.",
        ),
    );
    for (i, d) in all.iter().enumerate() {
        s.row(if d.no { "you" } else { "ok" }, d.head.as_str(), d.by.as_str()).side(d.at.as_str(), "");
        if d.no || !d.why.is_empty() {
            let title = if d.no {
                l.t("Why they differed, and how it was settled", "ليش اختلفوا، وكيف انحسم")
            } else {
                l.t("The reason", "السبب")
            };
            s.fold(&format!("min-{}", d.head), title, i == 0, |s| {
                if !d.settled.is_empty() {
                    s.row("ok", d.settled.as_str(), l.t("The decision", "القرار"));
                }
                if !d.why.is_empty() {
                    s.row("dot", d.why.as_str(), l.t("The reason", "السبب"));
                }
            });
        }
    }
    if !bad.is_empty() {
        s.head(l.t("Problems, and how they were solved", "مشاكل ظهرت وكيف انحلت"));
        problems(s, l, bad);
    }
}
