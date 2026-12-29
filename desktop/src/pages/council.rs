//! What waits for him, and what the members are doing now.
use super::*;
use crate::rows::clock;
use batriq_core::scene::{Scene, Seat, current, is_done, is_todo, owner};
use batriq_core::words::{IDS, brief, moment, nof, tasks};

/// Two who do not agree yet: the one who objects, and the last who answered him.
pub struct Clash<'a> {
    pub a: &'a Value,
    pub b: &'a Value,
    pub round: usize,
}
fn last_said<'a>(t: &'a Value, id: &str) -> Option<&'a Value> {
    t.l("debate").iter().rev().find(|d| d.s("member") == id)
}
pub fn clash(t: Option<&Value>) -> Option<Clash<'_>> {
    let t = t.filter(|t| t.l("goals").is_empty())?;
    let no: Vec<&str> = IDS.into_iter().filter(|id| last_said(t, id).is_some_and(|d| d.at("ok") == false)).collect();
    let l = t.l("debate");
    let a = l.iter().rev().find(|d| no.contains(&d.s("member")))?;
    let other = |d: &&Value| d.s("member") != a.s("member");
    let b = l.iter().rev().find(other).or_else(|| t.l("opinions").iter().rev().find(other))?;
    Some(Clash { a, b, round: l.iter().map(|d| d.n("round") as usize).max().unwrap_or(1) })
}
/// Under a member's name while there is no plan yet, once what he said in the talk is no longer how he stands:
/// his turn failed, or the talk is over and the others wait for whoever writes.
fn standing(l: Lang, t: &Value, phase: u8, id: &str) -> Option<(&'static str, String)> {
    if let Some((kind, goal)) = fails::stuck_at(t, id) {
        let at = fails::step(l, t, kind, goal);
        return Some(("worry", say!(l, "Failed at {at}", "تعثّر في {at}")));
    }
    let what = match phase {
        1 => l.t("Waiting for what you asked for to be written down", "ينتظر كتابة متطلباتك"),
        2 => l.t("Waiting for the plan", "ينتظر الخطة"),
        _ => return None,
    };
    Some(("listen", what.into()))
}
/// How a member is now, as it is said under his name.
pub fn seat(c: &Ctx, x: &Scene, id: &str) -> Seat {
    let s = c.k.seat(id, x);
    let t = current(c.room()).filter(|t| t.s("status") == "running" && t.l("goals").is_empty() && !c.k.asking(Some(t)));
    // whoever works, sleeps or waits for the owner is said to do so already
    let settled =
        s.live || s.you || s.off || s.mood == "sleep" || ["test", "try"].contains(&c.room().at("turn").s("kind"));
    match t.filter(|_| !settled).and_then(|t| standing(c.l, t, x.phase, id)) {
        Some((mood, what)) => Seat { mood, what, ..s },
        None => s,
    }
}
/// A member's own words, shortened, while they talk: the words, and whether he agrees.
pub fn bubble(c: &Ctx, x: &Scene, id: &str) -> Option<(String, &'static str)> {
    let t = current(c.room()).filter(|t| t.s("status") == "running" && t.l("goals").is_empty())?;
    if x.phase != 0 || x.off || !c.team().contains(&id) {
        return None;
    }
    let d = last_said(t, id);
    let o = t.l("opinions").iter().rev().find(|o| o.s("member") == id);
    let tone = d.map_or("", |d| {
        if d.at("ok") == true {
            "good"
        } else if d.at("ok") == false {
            "you"
        } else {
            ""
        }
    });
    Some((brief(d.or(o)?.s("text"), 84), tone))
}
/// Where a paused task stands: what is kept, and what begins when he resumes it.
fn left_off(c: &Ctx, t: &Value) -> String {
    let (l, goals) = (c.l, t.l("goals"));
    let next = goals.iter().find(|g| !["done", "needs_you"].contains(&g.s("status")));
    let kept = if goals.iter().any(is_done) {
        l.t("What is finished is kept.", "اللي خلص محفوظ.")
    } else {
        l.t("Your request and their talk are kept.", "طلبك ونقاشهم محفوظان.")
    };
    match next {
        Some(g) => {
            let (b, n) = (brief(g.s("title"), 60), c.name(owner(g)));
            // his own member is out: who takes it is settled when they start, so no name is promised
            if ["out", "login", "missing"].contains(&c.k.stands(owner(g))) {
                return say!(l, "they resume from “{b}”. {kept}", "يكملون من «{b}». {kept}");
            }
            say!(l, "they resume from “{b}” with {n}. {kept}", "يكملون من «{b}» مع {n}. {kept}")
        }
        None => say!(l, "they go on from the last point that was saved. {kept}", "يتابعون من آخر نقطة محفوظة. {kept}"),
    }
}
/// What comes after this, by the engine's own order.
pub fn next_up(c: &Ctx, x: &Scene) -> String {
    let (l, r) = (c.l, c.room());
    let Some(t) = current(r).filter(|t| ["running", "queued", "paused"].contains(&t.s("status"))) else {
        return String::new();
    };
    if t.s("status") == "paused" {
        return if t.b("startAt") && !t.b("shut") {
            l.t("They begin with the discussion at the time you chose.", "يبدؤون بالنقاش في موعدهم.")
        } else if t.b("resumeAt") {
            l.t("They go on from the last point that was saved.", "يكملون من آخر نقطة محفوظة.")
        } else {
            return left_off(c, t);
        }
        .into();
    }
    if t.b("mode") {
        return l
            .t(
                "One of them writes the summary, and it comes to you in the talk.",
                "واحد منهم يكتب الخلاصة، وتوصلك في المحادثة.",
            )
            .into();
    }
    match x.phase {
        0 if clash(Some(t)).is_some_and(|c| c.round > 2) => l.t(
            "If they agree they go on. If they reach round 6, the evidence decides and the reason is written down.",
            "إن اتفقوا كمّلوا. وإن وصلوا الجولة 6، يُحسم بالدليل ويُكتب السبب.",
        ),
        0 => l.t(
            "They agree, then write down what you asked for and divide the work.",
            "يتفقون، ثم يكتبون متطلباتك ويوزعون المهام.",
        ),
        1 => l.t("They divide the work.", "يوزعون المهام."),
        2 if t.b("preview") => {
            l.t("You see the plan, and nothing begins before you approve.", "تطلع لك الخطة، وما يبدؤون إلا بعد موافقتك.")
        }
        2 => l.t("They start the work.", "يبدؤون التنفيذ."),
        4 => l.t(
            "If all of it holds they hand it over. If something is missing they go back and finish it.",
            "إن تحققت كلها يسلّمون. وإن نقص شيء يرجعون يكملونه.",
        ),
        _ => {
            let busy = c.k.working();
            let g = t.l("goals").iter().find(|g| is_todo(g) && !busy.iter().any(|q| q.s("goal") == g.s("id")));
            return match g {
                Some(g) => {
                    let (b, n) = (brief(g.s("title"), 60), c.name(owner(g)));
                    say!(l, "“{b}” with {n}.", "«{b}» مع {n}.")
                }
                None => c.t(
                    "The review, then the final audit of what you asked for.",
                    "المراجعة، ثم التدقيق الأخير على متطلباتك.",
                ),
            };
        }
    }
    .into()
}

// ---- what each one did, by its own program ----
fn did(l: Lang, what: &str, now: bool) -> &'static str {
    let (a, b, x, y) = match what {
        "read" => ("Reading", "Read", "يقرأ", "قرأ"),
        "edit" => ("Editing", "Edited", "يعدّل", "عدّل"),
        "write" => ("Writing", "Wrote", "يكتب", "كتب"),
        "search" => ("Searching the files for", "Searched the files for", "يبحث في الملفات عن", "بحث في الملفات عن"),
        "list" => ("Looking through", "Looked through", "يتصفح", "تصفّح"),
        "web" => ("Searching the web for", "Searched the web for", "يبحث في الإنترنت عن", "بحث في الإنترنت عن"),
        "picture" => ("Drawing the picture", "Drew the picture", "يرسم الصورة", "رسم الصورة"),
        "plan" => ("Ordering its steps", "Ordered its steps", "يرتّب خطواته", "رتّب خطواته"),
        "test" => ("Running the tests", "Ran the tests", "يشغّل الاختبارات", "شغّل الاختبارات"),
        "types" => ("Checking the code", "Checked the code", "يفحص الكود", "فحص الكود"),
        "build" => ("Building the project", "Built the project", "يبني المشروع", "بنى المشروع"),
        "install" => ("Installing the libraries", "Installed the libraries", "يثبّت المكتبات", "ثبّت المكتبات"),
        "git" => {
            ("Looking at the last changes", "Looked at the last changes", "يشوف آخر التغييرات", "شاف آخر التغييرات")
        }
        "run" => ("Running a command", "Ran a command", "يشغّل أمراً", "شغّل أمراً"),
        _ => ("Using a tool", "Used a tool", "يستخدم أداة", "استخدم أداة"),
    };
    match (l, now) {
        (Lang::En, true) => a,
        (Lang::En, false) => b,
        (Lang::Ar, true) => x,
        (Lang::Ar, false) => y,
    }
}
fn step_words(l: Lang, s: &Value, now: bool) -> String {
    let w = did(l, s.s("what"), now);
    if s.s("name").is_empty() { w.into() } else { format!("{w} {}", crate::md::code(s.s("name"))) }
}
/// Everything he did in this turn. `over`: the turn has ended.
pub fn step_list(s: &mut Sheet, l: Lang, w: &Value, over: bool) {
    let (n, steps) = (w.n("n") as usize, w.l("steps"));
    if n > steps.len() {
        let before = steps_n(l, n - steps.len());
        s.dim(&say!(l, "Before these, {before}", "وقبلها {before}"));
    }
    for x in steps {
        let now = !over && x.at("ms").is_null();
        let bad = x.at("ok") == false;
        let text = step_words(l, x, now) + if bad { l.t(" **did not work**", " **ما نجحت**") } else { "" };
        let r = s.row(
            if now {
                "on"
            } else if bad {
                "bad"
            } else if x.b("ok") {
                "ok"
            } else {
                "dot"
            },
            "",
            "",
        );
        r.text = crate::md::sided(text);
        if now {
            r.since = x.n("at") as i64;
        } else if x.n("ms") >= 1000.0 {
            r.side = clock(x.n("ms") as i64);
        }
    }
}
const QUIET: i64 = 3 * 60_000;
/// When something last came from his program. It is said roughly: the page is not written again every second.
fn arrival(l: Lang, w: &Value, now: i64) -> String {
    let (last, ago) = (w.n("last") as i64, now - w.n("last") as i64);
    if w.s("state").is_empty() && !w.b("n") && last == w.n("at") as i64 {
        return l.t("Nothing has come from its program yet", "ما وصل شيء من برنامجه بعد").into();
    }
    if ago < 15_000 {
        return if w.s("state") == "write" {
            l.t("its words are arriving now", "كلامه يصل الآن").into()
        } else {
            l.t("news of it is arriving now", "أخباره تصل الآن").into()
        };
    }
    let t = roughly(l, ago);
    say!(l, "the last news of it came {t} ago", "آخر خبر وصل منه قبل {t}")
}
fn roughly(l: Lang, ms: i64) -> String {
    let unit = if ms < 60_000 { 10_000 } else { 60_000 };
    span(l, (ms / unit * unit) as f64)
}
/// Each working member: what is happening now, and under it everything it did in this turn.
pub fn live(s: &mut Sheet, c: &Ctx, x: &Scene) {
    let l = c.l;
    let steps = c.e.see(|r| r.steps(&c.ui.room));
    for q in c.k.working() {
        let w = steps.get(q.s("id")).and_then(|w| serde_json::to_value(w).ok()).unwrap_or_default();
        let now = w.l("steps").iter().rev().find(|x| x.at("ms").is_null());
        let quiet = !w.is_null() && now.is_none() && c.k.now - w.n("last") as i64 > QUIET;
        let what = if w.is_null() {
            if q.s("status") == "browser" {
                l.t("On the website with your account. Waiting for the answer", "في موقعه بحسابك، وننتظر رده").into()
            } else {
                l.t("Waiting for the first word from its program", "ينتظر أول خبر من برنامجه").to_string()
            }
        } else if let Some(n) = now {
            format!("{} {}", did(l, n.s("what"), true), n.s("name")).trim().into()
        } else if quiet {
            let t = roughly(l, c.k.now - w.n("last") as i64);
            say!(
                l,
                "Nothing has arrived for {t}. It may be thinking, or it may be stuck",
                "ما وصلنا منه شيء من {t}. ممكن يفكر، وممكن علّق"
            )
        } else if w.s("state") == "write" {
            l.t("Writing the answer", "يكتب الرد").into()
        } else if w.s("state") == "think" || w.b("n") {
            l.t("Thinking", "يفكر").into()
        } else {
            l.t("Started", "بدأ").into()
        };
        let what = if w.is_null() || quiet { what } else { format!("{what} · {}", arrival(l, &w, c.k.now)) };
        let who = q.s("member");
        let seat = c.k.seat(who, x);
        let r = s.add("live").title(format!("{} {}", c.name(who), c.k.doing(q))).note(what).who(who, seat.mood);
        r.key = q.s("id").into();
        r.since = moment(q.at("since")).unwrap_or(0);
        if quiet {
            r.tone = "bad";
        }
        // the last of what is being written, as it arrives
        // an answer whose writer is hidden is not shown under his name
        let text = if crate::pages::staff::apart(c, q) { "" } else { w.s("text").trim() };
        if !text.is_empty() {
            let from = text.char_indices().rev().nth(600).map_or(0, |x| x.0);
            let part = if from > 0 { format!("…{}", &text[from..]) } else { text.into() };
            r.text = crate::md::plain(&part);
        }
        if !w.l("steps").is_empty() {
            s.fold(&format!("live-{}", q.s("id")), steps_n(l, w.n("n") as usize), false, |s| {
                step_list(s, l, &w, false)
            });
        }
    }
}

// ---- what waits for him ----
fn task_cmd(t: &Value, what: &str) -> String {
    cmd(&["task", t.s("id"), what])
}
/// Work begins the moment it is pressed, and the button says so. When nobody can begin, it says that too.
pub fn approve_act(l: Lang, t: &Value, x: &Scene) -> Act {
    let later = !x.halt.is_empty() && !x.again;
    act(
        if later {
            l.t("Approve, and they start when they can", "اعتمد الخطة، ويبدؤون لما يقدرون")
        } else {
            l.t("Approve and start", "اعتمد الخطة وابدؤوا")
        },
        task_cmd(t, "approve"),
    )
    .go()
}
/// The one thing that brings a paused task forward now: going on, waiting for the usage, or the sign-in that is missing.
pub fn resume_acts(c: &Ctx, t: &Value, x: &Scene) -> Vec<Act> {
    let l = c.l;
    let on = |name| act(name, task_cmd(t, "resume")).icon("play");
    let waits = t.b("resumeAt");
    let again = x.again.then(|| on(l.t("Try now", "جرّبوا الآن")));
    match x.halt {
        "" if waits => vec![on(l.t("Resume without waiting", "أكمل بدون انتظار"))],
        "" => vec![on(l.t("Resume the work", "أكمل التنفيذ")).go()],
        "login" | "missing" => {
            let name = if x.halt == "login" {
                l.t("Open the sign-in", "افتح تسجيل الدخول")
            } else {
                l.t("Get the program ready", "جهّز البرنامج")
            };
            let who = x.who.first().map_or("", String::as_str);
            [Some(act(name, cmd(&["to-member", who])).go()), again].into_iter().flatten().collect()
        }
        _ if waits => again.into_iter().collect(),
        _ => [
            Some(
                act(
                    if x.halt == "net" {
                        l.t("Go on when it is back", "كمّلوا لما يرجع الاتصال")
                    } else {
                        l.t("Go on when they can", "كمّلوا لما ترجع الحصة")
                    },
                    task_cmd(t, "wait"),
                )
                .go()
                .icon("clock"),
            ),
            again,
        ]
        .into_iter()
        .flatten()
        .collect(),
    }
}
pub fn turn_cmd(q: &Value, what: &str) -> String {
    cmd(&["turn", q.s("id"), what])
}
pub fn stop_act(c: &Ctx, t: &Value) -> Act {
    act(c.t("Pause", "أوقف"), task_cmd(t, "stop")).icon("pause")
}
fn cancel(c: &Ctx, t: &Value) -> Act {
    let l = c.l;
    act(
        l.t("Cancel the rest", "ألغِ الباقي"),
        sure_risk(
            l.t("Cancel the rest?", "تلغي الباقي؟"),
            l.t(
                "What is finished stays in the project. The tasks that are left are not done.",
                "اللي خلص يبقى في المشروع. المهام الباقية ما يكملونها.",
            ),
            l.t("Cancel the rest", "ألغِ الباقي"),
            &task_cmd(t, "cancel"),
        ),
    )
    .risk()
}
/// Back to the last version that worked, when there is one and nobody is working.
pub fn go_back(c: &Ctx) -> Option<Act> {
    let (l, r) = (c.l, c.room());
    let g = r.at("good").some().filter(|_| idle(r))?;
    let n = g.n("files") as usize;
    let files = many(l, n, ("file goes", "files go"), ("ملف واحد", "ملفان", "ملفات", "ملفاً"));
    Some(
        act(
            if g.s("kind") == "start" {
                l.t("Back to before this task", "ارجع لما قبل المهمة")
            } else {
                l.t("Back to the last version that worked", "ارجع لآخر نسخة شغالة")
            },
            sure(
                l.t("Go back to the earlier version?", "ترجع للنسخة السابقة؟"),
                &say!(
                    l,
                    "{files} back to the earlier version. The current one stays in the drafts.",
                    "يرجع {files} للنسخة السابقة. النسخة الحالية تبقى في المسودات."
                ),
                l.t("Go back", "ارجع"),
                "back-good",
            ),
        )
        .icon("back"),
    )
}
pub fn missing_text(l: Lang, t: &Value) -> Option<(bool, String)> {
    let faults = t.at("trial").l("faults");
    let miss: Vec<&Value> = t.l("reqs").iter().filter(|q| q.at("ok") == false).collect();
    if !faults.is_empty() {
        let list: Vec<String> = faults.iter().map(|f| format!("- {}: {}", f.s("page"), f.s("text"))).collect();
        return Some((
            true,
            format!(
                "{}\n{}",
                l.t("Fix what showed when the page was tried:", "أصلحوا ما ظهر عند تجربة الصفحة:"),
                list.join("\n")
            ),
        ));
    }
    let bad: Vec<String> = (t.at("tested").l("runs").iter())
        .filter(|q| q.at("ok") == false)
        .map(|q| format!("- {}: {}", q.s("command"), brief(q.s("said"), 300)))
        .collect();
    if miss.is_empty() && !bad.is_empty() && !t.b("untested") {
        let head = l.t(
            "The project's own tests failed. Repair the code they caught, not the tests:",
            "اختبارات المشروع فشلت. أصلحوا الكود اللي كشفته، لا الاختبارات:",
        );
        return Some((true, format!("{head}\n{}", bad.join("\n"))));
    }
    if miss.is_empty() {
        return None;
    }
    let one = |q: &&Value| {
        if q.b("note") { format!("- {} ({})", q.s("text"), q.s("note")) } else { format!("- {}", q.s("text")) }
    };
    let list: Vec<String> = miss.iter().map(one).collect();
    let mut text =
        format!("{}\n{}", l.t("Finish these missing requirements:", "كمّلوا هذه المتطلبات الناقصة:"), list.join("\n"));
    // he sees what is likely to be touched before he sends it, and may change it
    let mut files: Vec<&str> =
        miss.iter().flat_map(|q| plan::pieces_of(t, q)).map(|g| g.s("file")).filter(|f| !f.is_empty()).collect();
    files.sort_unstable();
    files.dedup();
    if !files.is_empty() {
        let files = files.join(l.t(", ", "، "));
        text += &say!(
            l,
            "\nFiles that will likely change: {files}\nLeave the rest as it is, with what I changed by hand.",
            "\nالملفات المتوقع تتغير: {files}\nخلّوا الباقي مثل ما هو، ومعه اللي عدّلته بيدي."
        );
    }
    Some((false, text))
}
/// What he may press now.
/// What to do now. What is already open beside the talk is not offered again.
fn buttons(c: &Ctx, x: &Scene) -> Vec<Act> {
    let mut a = all_buttons(c, x);
    if c.ui.side {
        let open = cmd(&["tab", &c.ui.tab.to_string()]);
        a.retain(|b| b.id != open);
    }
    one_main(&mut a);
    a
}
/// Two main buttons side by side say nothing of which matters: the first of them stays, and the others are quiet.
fn one_main(a: &mut [Act]) {
    a.iter_mut().filter(|b| b.tone == "go").skip(1).for_each(|b| b.tone = "");
}
fn all_buttons(c: &Ctx, x: &Scene) -> Vec<Act> {
    let (l, r) = (c.l, c.room());
    let Some(t) = current(r).filter(|_| !x.off) else { return vec![] };
    let page = r.b("page");
    let busy = ["running", "queued"].contains(&t.s("status"));
    let first = || act(c.t("Open the first version", "افتح النسخة الأولى"), "preview").icon("eye");
    match t.s("status") {
        "approve" if t.at("meet").is_object() => {
            vec![act(c.t("Compare the answers", "قارن الإجابات"), cmd(&["tab", "0"])).go().icon("eye")]
        }
        "approve" => vec![
            approve_act(l, t, x),
            act(c.t("Review the plan", "راجع الخطة"), cmd(&["tab", "0"])),
            act(c.t("Later", "أجّلها"), task_cmd(t, "stop")),
        ],
        "paused" if t.b("shut") && t.b("resumeAt") => {
            vec![act(c.t("Change the work hours", "غيّر ساعات العمل"), "to-hours").icon("clock")]
        }
        "paused" if t.b("startAt") => vec![
            act(c.t("Start now", "ابدؤوا الآن"), task_cmd(t, "resume")).go(),
            act(c.t("Cancel the time", "ألغِ الموعد"), task_cmd(t, "stop")).risk(),
        ],
        "paused" => {
            // going back and cancelling are not beside it: they are behind the three dots
            let mut a = resume_acts(c, t, x);
            if t.at("stuck").is_object() && !t.b("resumeAt") {
                // nothing usable came of one step: the same again, somebody else, or other words
                if let Some(b) = a.first_mut() {
                    b.name = l.t("Try it again", "جرّبوها مرة ثانية").into();
                }
                let by = t.at("stuck").s("by");
                for m in c.team().into_iter().filter(|m| *m != by) {
                    let n = c.name(m);
                    let one = act(say!(l, "Let {n} do it", "خلّ {n} يسويها"), cmd(&["hand-step", t.s("id"), m]));
                    a.push(one.icon("people"));
                }
                a.push(act(l.t("Change the request", "عدّل الطلب"), cmd(&["edit", t.s("id")])).icon("pen"));
            }
            a.push(act(c.t("See the plan", "شوف الخطة"), cmd(&["tab", "0"])));
            a
        }
        "attention" if x.card.is_empty() => {
            let fix = missing_text(l, t).map(|(fault, text)| {
                act(
                    if fault {
                        c.t("Fix it", "أصلحوه")
                    } else {
                        c.t("Finish what is missing", "كمّلوا الناقص")
                    },
                    cmd(&["write", &text, "again"]),
                )
                .go()
            });
            fix.into_iter()
                .chain([if lab::waits(c, t) {
                    act(c.t("See what the tests need", "شوف وش تحتاج الاختبارات"), cmd(&["tab", "2"])).go()
                } else {
                    act(c.t("See the quality report", "شوف تقرير الجودة"), cmd(&["tab", "2"]))
                }])
                .collect()
        }
        "done" if t.b("mode") => {
            // what they said is the start of the next request
            let plan =
                l.t("Carry out what you agreed on in the summary above.", "نفّذوا اللي اتفقتوا عليه في الخلاصة فوق.");
            vec![
                act(c.t("Let them carry it out", "خلّهم ينفذونها"), cmd(&["write", plan, ""])).go().icon("play"),
                act(c.t("Ask about it", "اسأل عنها"), cmd(&["write", "", ""])),
            ]
        }
        "done" => vec![
            act(
                if page {
                    c.t("See the result", "شوف النتيجة")
                } else {
                    c.t("Show what they made", "اعرض اللي سوّوه")
                },
                cmd(&["tab", "2"]),
            )
            .go()
            .icon("eye"),
            act(c.t("Ask for a change", "اطلب تعديلاً"), cmd(&["write", "", ""])),
        ],
        _ if r.b("auto") => [
            (t.b("usable") && page && busy).then(first),
            Some(act(c.t("Take the decisions back", "رجّع القرار لي"), "take-back")),
            busy.then(|| stop_act(c, t)),
        ]
        .into_iter()
        .flatten()
        .collect(),
        _ if busy => {
            [(t.b("usable") && page).then(|| first().go()), Some(stop_act(c, t))].into_iter().flatten().collect()
        }
        _ => vec![],
    }
}
/// The key a question's own answer is written under.
pub fn own_key(task: &str, i: usize) -> String {
    format!("own-{task}-{i}")
}
fn questions(s: &mut Sheet, c: &Ctx, t: &Value) {
    let l = c.l;
    for (i, q) in t.l("questions").iter().enumerate() {
        let key = own_key(t.s("id"), i);
        let own = s.kept.text(&key);
        let pick = c.ui.picks.get(&key).copied().filter(|_| own.trim().is_empty());
        s.add("text").text = format!("**{}**", crate::md::plain(q.s("text")));
        for (n, o) in strs(q.l("options")).into_iter().enumerate() {
            let r = s.add("option").title(o);
            (r.key, r.open) = (cmd(&["pick", &key, &n.to_string()]), pick == Some(n));
            if n == 0 {
                r.side = l.t("what they suggest", "اقتراحهم").into();
            }
        }
        s.field(&key, "", l.t("Or write your own answer", "أو اكتب جوابك"));
    }
    s.acts([
        act(l.t("Use my answers", "اعتمد إجاباتي"), cmd(&["answer", t.s("id")])).go(),
        act(l.t("Use what they suggest", "اعتمد اقتراحاتهم"), cmd(&["answer-theirs", t.s("id")])),
    ]);
}
/// A task they could not finish: why, the last copy, and his decision.
pub fn stuck_card(s: &mut Sheet, c: &Ctx, t: &Value, g: &Value) {
    let l = c.l;
    s.card("you", |s| {
        s.head(g.s("title"));
        let i = t.l("goals").iter().position(|x| x.s("id") == g.s("id")).map_or(0, |i| i + 1);
        let turn = |x: &&Value| x.s("g") == g.s("id") && ["work", "draw"].contains(&x.s("k"));
        let (n, tries) = (t.l("goals").len(), t.l("clock").iter().filter(turn).count());
        let mut at = say!(l, "Goal {i} of {n}", "الهدف {i} من {n}");
        if g.b("file") {
            at += &format!(" · {}", crate::names::file(g.s("file")));
        }
        if tries > 0 {
            let k = many(l, tries, ("try", "tries"), ("محاولة وحدة", "محاولتين", "محاولات", "محاولة"));
            at += &format!(" · {k}");
        }
        s.dim(&at);
        let problems = strs(g.l("problems"));
        if problems.is_empty() {
            s.say(&if g.b("why") {
                c.said(g.s("why"))
            } else {
                c.t("This task stopped.", "وقفت هذه المهمة.")
            });
        } else {
            let by = if g.b("checkedBy") && g.s("checkedBy") != "user" {
                c.name(g.s("checkedBy"))
            } else {
                l.t("the reviewer", "المراجع")
            };
            s.dim(&say!(l, "The reason {by} wrote:", "السبب اللي كتبه {by}:"));
            plain(s, &problems, "bad");
        }
        let draft = g.s("draft");
        if is_picture(draft) {
            if let Some(p) = c.pic(draft, "") {
                s.add("pics").pics = vec![p];
            }
        } else if !draft.is_empty() {
            s.acts([act(l.t("See the last copy", "شوف آخر نسخة"), cmd(&["open", draft])).icon("eye")]);
        }
        let n = c.name(owner(g));
        s.field(
            &format!("note-{}", g.s("id")),
            say!(l, "Your note to {n}, if you like", "ملاحظتك لـ {n}، اختيارية"),
            if g.s("type") == "image" {
                l.t("Example: no writing on it, and one plain background", "مثال: بدون أي كتابة، وخلفية وحدة")
            } else {
                l.t("Example: make it shorter, and keep the names as they are", "مثال: خله أقصر، وخل الأسماء مثل ما هي")
            },
        );
        let mut a = vec![act(l.t("Try again", "أعيدوا المحاولة"), cmd(&["retry", t.s("id"), g.s("id")])).go()];
        if !draft.is_empty() {
            let name = if problems.is_empty() {
                l.t("Accept as it is", "اقبلها كما هي")
            } else {
                l.t("Accept in spite of the remarks", "اقبلها رغم الملاحظات")
            };
            a.push(act(name, cmd(&["accept", t.s("id"), g.s("id")])));
        }
        s.acts(a);
        if !is_picture(g.s("file")) && g.s("type") != "image" {
            let team = c.team();
            let others = team.iter().enumerate().filter(|(_, m)| **m != owner(g));
            s.acts(others.map(|(i, m)| {
                let n = c.name(m);
                let id = cmd(&["pass-on", t.s("id"), g.s("id"), &i.to_string()]);
                act(say!(l, "Give it to {n}", "سلّمها لـ {n}"), id).icon("people")
            }));
            let staff = crate::pages::staff::writers(c);
            let staff: Vec<_> = staff.into_iter().filter(|x| x.0 != g.s("staff")).collect();
            if !staff.is_empty() {
                s.dim(l.t("Or call a specialist to it:", "أو استدعِ لها مختصاً:"));
                s.acts(staff.into_iter().map(|(x, n)| act(n, cmd(&["give", t.s("id"), g.s("id"), &x])).icon("people")));
            }
        }
    });
}
fn lost(s: &mut Sheet, c: &Ctx) {
    let (l, q) = (c.l, c.room().at("turn"));
    let n = c.name(q.s("member"));
    let limit = q.b("limit");
    s.say(&if limit {
        say!(l, "How do we go on without {n}?", "كيف نكمل بدون {n}؟")
    } else {
        say!(l, "How do we go on without {n}'s answer?", "كيف نكمل بدون رد {n}؟")
    });
    let site = act(l.t("Go on through the website", "أكمل عبر موقعه"), turn_cmd(q, "site"));
    let again = act(say!(l, "Try {n} again", "أعد المحاولة مع {n}"), turn_cmd(q, "retry"));
    let skip = act(l.t("Go on without it", "كمّلوا بدون رده"), turn_cmd(q, "skip"));
    s.acts(if limit { [site.go(), again, skip] } else { [again.go(), site, skip] });
    s.fold(&format!("err-{}", q.s("id")), l.t("What went wrong", "تفاصيل الخطأ"), false, |s| {
        s.dim(q.s("error"));
    });
}

// ---- replies he carries from a website ----
/// What is asked of a member on his website.
pub fn wanted(c: &Ctx, q: &Value) -> String {
    let l = c.l;
    let title = c.k.goal_of(q).map(|g| g.s("title"));
    if q.s("kind") == "check" {
        let t = title.unwrap_or("");
        return say!(l, "the review: {t}", "مراجعة: {t}");
    }
    title
        .unwrap_or(match q.s("kind") {
            "chat" => l.t("the answer to your question", "رده على سؤالك"),
            "opinion" => l.t("the opinion on what you asked", "رأيه في الطلب"),
            "spec" => l.t("the details of what you asked", "تفاصيل الطلب"),
            "plan" => l.t("the division of the work", "توزيع المهام"),
            "report" => l.t("the final report", "التقرير النهائي"),
            _ => l.t("the answer", "رده"),
        })
        .into()
}
fn site_card(s: &mut Sheet, c: &Ctx, q: &Value, first: bool) {
    let (l, id, m) = (c.l, q.s("id"), q.s("member"));
    let n = c.name(m);
    let reach = c.k.reach(m);
    if c.member(m).b("alone") && !c.ui.by_hand.contains(id) {
        s.card("you", |s| {
            s.head(if reach { say!(l, "The work stopped on {n}'s website", "وقف الشغل في موقع {n}") } else { c.k.missing(m) });
            let why = c.k.home.at("site").at("jobs").at(id).s("why");
            s.say(if reach {
                why
            } else if c.k.mine() {
                l.t("It works from your browser with the sign-in you have there, and goes on by itself once it connects.", "يشتغل من متصفحك بدخولك الموجود، ويكمل وحده أول ما يتصل.")
            } else {
                l.t("Once only. After that it goes on by itself.", "مرة واحدة، وبعدها يكمل وحده.")
            });
            let first = if reach {
                act(l.t("Go on", "كمّل"), cmd(&["site-retry", id]))
            } else if c.k.mine() {
                act(l.t("Open my browser", "افتح متصفحي"), "his-browser")
            } else {
                go(l.t("Sign in", "سجّل الدخول"), "team")
            };
            s.acts([
                first.go(),
                act(l.t("I will carry it myself", "أنقله بنفسي"), cmd(&["by-hand", id])),
                act(say!(l, "Move {n} to its program", "حوّل {n} لبرنامجه"), cmd(&["mode", m, "app"])),
            ]);
        });
        return;
    }
    let make = q.s("kind") == "draw";
    let sent = c.ui.sent.contains(id) || q.b("opened");
    let team = c.team();
    let auto = team.iter().find(|x| c.account(x));
    let ready = c.k.status.at(m).b("ready");
    let here = make
        && !c.k.home.b("paint")
        && c.k.status.at("gemini").b("ready")
        && team.contains(&"gemini")
        && !c.account("gemini");
    s.card("you", |s| {
        let w = wanted(c, q);
        s.head(say!(l, "Bring {w} from {n}", "انقل {w} من {n}")).who(m, "wait");
        if make && sent {
            let wrong = q.s("wrong");
            if !wrong.is_empty() {
                s.row(
                    "bad",
                    say!(l, "The picture that came was not accepted: {wrong}", "الصورة اللي وصلت ما انقبلت: {wrong}"),
                    "",
                );
            } else {
                s.dim(if q.b("found") {
                    l.t("The picture came. It is being prepared.", "وصلت الصورة، ونجهزها.")
                } else {
                    l.t("Waiting for the picture in your downloads folder.", "ننتظر الصورة في مجلد التنزيلات.")
                });
            }
        }
        if first || sent {
            let steps = [
                c.t("Copy the message and open the website", "انسخ الرسالة وافتح الموقع"),
                say!(l, "Paste it in {n} and send it", "الصقها في {n} وأرسلها"),
                if make {
                    c.t("Download the picture. It comes here by itself", "نزّل الصورة، وتوصل هنا وحدها")
                } else {
                    c.t("Copy the answer and come back here", "انسخ رده وارجع هنا")
                },
            ];
            for (i, t) in steps.iter().enumerate() {
                let r = s.add("li");
                r.title = format!("{}.", i + 1);
                let words = crate::md::plain(t);
                r.text = if i == usize::from(sent) { format!("**{words}**") } else { words };
            }
        }
        let copy = act(
            if sent {
                l.t("Copy again", "انسخ مرة ثانية")
            } else {
                l.t("Copy and open the website", "انسخ وافتح الموقع")
            },
            cmd(&["carry", id]),
        )
        .icon("out");
        let paste = act(
            if make {
                l.t("Paste the picture", "ألصق الصورة")
            } else {
                l.t("Paste the answer", "ألصق الرد")
            },
            cmd(&["paste", id]),
        )
        .icon("paste");
        let draw = act(l.t("Draw it on this computer", "أنشئها على جهازي"), "paint-here").icon("image");
        let mut a = if sent {
            vec![if make { paste } else { paste.go() }, copy]
        } else {
            vec![if first { copy.go() } else { copy }, if here { draw } else { paste }]
        };
        if q.s("kind") == "opinion" && !q.b("late") && auto.is_some() {
            a.push(act(l.t("Go on without this opinion", "كمّلوا بدون رأيه"), turn_cmd(q, "later")));
        }
        if ["chat", "opinion"].contains(&q.s("kind")) {
            a.push(act(l.t("Skip it", "تخطَّه"), turn_cmd(q, "skip")));
        }
        if let Some(o) = auto.filter(|_| ["work", "check"].contains(&q.s("kind"))) {
            let o = c.name(o);
            a.push(act(say!(l, "Let {o} do it", "خلّ {o} يسويها"), turn_cmd(q, "hand")));
        }
        s.acts(a);
        s.fold(
            &format!("site-{id}"),
            l.t("Other ways, and the message itself", "طرق ثانية، ونص الرسالة"),
            false,
            |s| {
                let mut a = vec![];
                if make {
                    a.push(act(l.t("Choose the picture's file", "اختر ملف الصورة"), cmd(&["pick-image", id])));
                }
                if here && !sent {
                    a.push(act(l.t("Paste the picture", "ألصق الصورة"), cmd(&["paste", id])));
                }
                if here && sent {
                    a.push(act(l.t("Draw it on this computer", "أنشئها على جهازي"), "paint-here"));
                }
                for f in strs(q.l("images")) {
                    a.push(act(l.t("Copy the attached picture", "انسخ الصورة المرفقة"), cmd(&["copy-picture", f])));
                }
                s.acts(a);
                if !make {
                    s.area(&format!("reply-{id}"), "", say!(l, "Or paste {n}'s answer here", "أو الصق رد {n} هنا"), 3);
                    s.acts([act(l.t("Add the answer", "أضف الرد"), cmd(&["reply", id]))]);
                }
                crate::md::code_block(s, "", q.s("prompt"), c.dark);
            },
        );
        if ready && !make {
            s.acts([act(
                say!(l, "Let {n} answer by itself, through its program", "خلّ {n} يرد وحده، عبر برنامجه الرسمي"),
                cmd(&["mode", m, "app"]),
            )]);
        }
    });
}

/// What happened while he was away: only between his last visit and now.
fn away(s: &mut Sheet, c: &Ctx) {
    let (l, r) = (c.l, c.room());
    let Some(since) = c.ui.back.as_ref().filter(|b| b.0 == r.s("id")).map(|b| b.1) else { return };
    let Some(t) = current(r) else { return };
    let after = |m: &Value| m.s("from") != "user" && batriq_core::words::moment(m.at("at")).is_some_and(|a| a > since);
    if !r.l("messages").iter().any(after) {
        return;
    }
    let (total, done) = (t.l("goals").len(), t.l("goals").iter().filter(|g| is_done(g)).count());
    let w = when(l, since);
    // with nothing done and nothing tried there is no news: the card above says how it stands
    let x = t.at("trial");
    let tried = !x.is_null() && !x.b("skipped");
    if done == 0 && !tried {
        return;
    }
    let bad = tried && !x.l("faults").is_empty();
    let of = tasks(l, total);
    let mut line = say!(l, "Since you left: {done} of {of} finished", "من يوم رحت: اكتملت {done} من {of}");
    if bad {
        line += l.t(", and errors showed", "، وطلعت أخطاء");
    }
    s.fold(&format!("away-{}", r.s("id")), line, false, |s| {
        s.dim(&say!(l, "You left {w}", "كنت هنا آخر مرة {w}"));
        let proved = met(l, t);
        if !proved.is_empty() {
            s.row(if done == total { "ok" } else { "on" }, proved, "");
        }
        if tried {
            let words = if bad {
                l.t("Errors showed when they tried the page", "طلعت أخطاء لما جرّبوا الصفحة")
            } else {
                l.t("They tried the page and nothing went wrong", "جرّبوا الصفحة وما طلع خطأ")
            };
            s.row(if bad { "bad" } else { "ok" }, words, c.when(x.at("at")));
        }
        s.acts([act(l.t("Hide this summary", "أخفِ الملخص"), "back-seen")]);
    });
}
/// How many of the requirements are proved. Empty before anybody judged them.
pub fn met(l: Lang, t: &Value) -> String {
    let q = t.l("reqs");
    if !q.iter().any(|x| !x.at("ok").is_null()) {
        return String::new();
    }
    let (n, all) = (q.iter().filter(|x| x.b("ok")).count(), q.len());
    say!(l, "{n} of {all} requirements proved", "تحقق {n} من {all} متطلبات")
}
/// Between the talk and the box he writes in: how it stands, and what waits for him.
pub fn card(s: &mut Sheet, c: &Ctx, x: &Scene) {
    let (l, r) = (c.l, c.room());
    let t = current(r);
    let site = c.k.waits_for();
    let b = buttons(c, x);
    let busy = !c.k.working().is_empty();
    // a tool asked for in the talk: its own card says all of it
    if x.card == "wish" && t.is_none_or(|t| t.s("status") != "running") {
        rights::wishes(c).into_iter().for_each(|w| rights::wish_card(s, c, w));
        return;
    }
    // while nothing needs him, one quiet line is enough
    if t.is_none() && !x.you && !busy {
        return;
    }
    let sign = if x.you {
        "you"
    } else if x.good {
        "ok"
    } else if x.off {
        "bad"
    } else if busy {
        "on"
    } else {
        "dot"
    };
    let running = t.filter(|t| ["running", "queued"].contains(&t.s("status")) && !r.b("auto") && !x.off);
    s.card(if x.you { "you" } else { "" }, |s| {
        // the engine writes its reasons in Arabic
        let mut text = x.text.clone();
        for w in t.iter().flat_map(|t| [t.s("why"), t.s("was")]).filter(|w| !w.is_empty()) {
            text = text.replace(w, &said::said(l, w));
        }
        let row = s.row(sign, x.head.as_str(), text);
        if let Some(t) = t.filter(|t| t.s("status") == "paused" && t.at("stuck").is_object()) {
            let k = t.at("stuck");
            let (at, n) = (fails::step(l, t, k.s("kind"), ""), k.n("tries") as usize);
            let n = many(l, n, ("try", "tries"), ("محاولة وحدة", "محاولتين", "محاولات", "محاولة"));
            row.note += &say!(l, "\nStopped at {at}, after {n}.", "\nالخطوة: {at}، بعد {n}.");
        }
        if let Some(t) = running {
            if t.b("solo") {
                row.menu(act(l.t("I am back, wait for me", "رجعت، انتظروني"), task_cmd(t, "together")));
            } else {
                row.menu(act(l.t("I am leaving, go on without me", "أنا رايح، كمّلوا بدوني"), "leave"));
            }
            if let Some(q) = c.k.working().iter().find(|q| q.s("kind") == "chat") {
                row.menu(act(l.t("Stop the answer", "أوقف الرد"), turn_cmd(q, "stop")));
            }
        }
        if x.card.is_empty() && b.len() <= 1 {
            row.acts = b.clone();
        }
        if let Some(t) =
            t.filter(|t| t.s("status") == "paused" && (!t.b("startAt") || t.b("shut")) && x.card.is_empty() && !x.off)
        {
            if t.b("resumeAt") {
                row.menu(act(l.t("Do not go on by themselves", "لا يكملون وحدهم"), task_cmd(t, "stop")));
            }
            row.menu.extend(go_back(c).into_iter().chain([cancel(c, t)]));
        }
        if let Some(t) = running {
            let ms = r.at("paces").at(t.s("id")).n("total");
            if ms >= 60_000.0 {
                row.side(span(l, ms), "");
            }
        }
        if running.is_some() && x.card.is_empty() {
            crate::pages::steer::last(s, c);
        }
        let next = next_up(c, x);
        if !next.is_empty() && x.card.is_empty() {
            s.dim(&format!("{} {next}", l.t("Next:", "بعدها:")));
        }
        if r.b("auto") && t.is_some_and(|t| t.s("status") != "done") {
            s.dim(l.t(
                "The team has the project, with full access to this computer until you take the decisions back.",
                "الفريق مستلم المشروع، ومعهم صلاحية كاملة على جهازك لين ترجّع القرار لك.",
            ));
        }
        match (x.card, t) {
            ("questions", Some(t)) => questions(s, c, t),
            ("lost", _) => lost(s, c),
            _ if b.len() > 1 => s.acts(b.clone()),
            _ => {}
        }
        // the decision comes first, then what he missed: one line until he opens it
        away(s, c);
    });
    if x.card == "clash" {
        c.room().l("clashes").iter().for_each(|x| history::clash_card(s, c, x));
    }
    if x.card == "wish" || rights::wishes(c).iter().any(|w| w.b("tool")) {
        for w in rights::wishes(c) {
            rights::wish_card(s, c, w);
        }
    }
    if x.card == "site" {
        for (i, q) in site.iter().enumerate() {
            site_card(s, c, q, i == 0);
        }
    }
    if let (Some(t), "stuck") = (t, x.card) {
        let his = |g: &Value| c.room().l("clashes").iter().any(|x| x.s("goal") == g.s("id"));
        for g in t.l("goals").iter().filter(|g| g.s("status") == "needs_you" && !his(g)) {
            stuck_card(s, c, t, g);
        }
        // what is stuck is his to settle, but a paused task can go on without it
        if t.s("status") == "paused" {
            s.acts(resume_acts(c, t, x));
        }
    }
    let late: Vec<&Value> = r.l("waiting").iter().filter(|q| q.b("late") && !c.k.carried(q)).collect();
    if !late.is_empty() {
        let who = names(l, &late.iter().map(|q| q.s("member")).collect::<Vec<_>>());
        s.fold(
            "late",
            say!(l, "Take {who}'s opinion too (if you like, the work goes on)", "خذ رأي {who} (اختياري، والعمل مستمر)"),
            false,
            |s| {
                late.iter().for_each(|q| site_card(s, c, q, false));
            },
        );
    }
}

// ---- the minutes ----
fn cut_text(s: &str, n: usize) -> String {
    let s: String = s.chars().filter(|c| !"*`#".contains(*c)).collect();
    let s = s.trim();
    if s.chars().count() <= n {
        return s.into();
    }
    let part: String = s.chars().take(n).collect();
    format!("{}…", part.rsplit_once(char::is_whitespace).map_or(part.as_str(), |x| x.0))
}
/// Two sides that do not agree, beside what comes next.
pub fn differ(s: &mut Sheet, c: &Ctx, x: &Scene) {
    let l = c.l;
    let Some(k) = clash(current(c.room())).filter(|k| k.round > 1) else { return };
    let round = k.round;
    s.head(l.t("What each one thinks", "رأي كل واحد")).side(say!(l, "Round {round} of 6", "الجولة {round} من 6"), "");
    let mut both = [k.a, k.b];
    both.sort_by_key(|d| order(d.s("member")));
    for d in both {
        let (ok, m) = (d.at("ok"), d.s("member"));
        let (word, tone, mood) = if ok == false {
            (l.t("disagrees", "معترض"), "you", "object")
        } else if ok == true {
            (l.t("agrees", "موافق"), "good", "agree")
        } else {
            (l.t("gave an opinion", "قال رأيه"), "", "talk")
        };
        let body: Vec<&str> =
            d.s("text").lines().filter(|l| !l.trim_start_matches(['*', '_', ' ']).starts_with("فهمت من ")).collect();
        let r = s.row("dot", c.name(m), "").who(m, mood).side(word, tone);
        r.text = crate::md::plain(&cut_text(&body.join("\n"), 260));
        let got = d.at("got");
        if !got.is_null() {
            let from = c.name(got.s("from"));
            r.note =
                crate::md::sided(format!("{}: {}", say!(l, "Understood from {from}", "فهم من {from}"), got.s("text")));
        }
    }
    let next = next_up(c, x);
    s.dim(&format!("{} {next}", l.t("Next:", "بعدها:")));
}
/// A disagreement and how it was settled.
pub fn verdicts(s: &mut Sheet, c: &Ctx, l: &[Value]) {
    for d in l {
        let by = strs(d.l("by"));
        let who = names(c.l, &by);
        s.row(
            "dot",
            d.s("point"),
            if by.is_empty() { String::new() } else { say!(c.l, "{who} disagreed", "اعترض {who}") },
        );
        s.row(
            "ok",
            d.s("ruling"),
            if d.b("why") { format!("{} {}", c.l.t("The reason:", "السبب:"), d.s("why")) } else { String::new() },
        );
        s.line();
    }
}
/// Who does what, and the order of those who write in one file.
pub fn shares(s: &mut Sheet, c: &Ctx, t: &Value) {
    let l = c.l;
    let goals = t.l("goals");
    let mut seen = vec![];
    for g in goals.iter().filter(|g| g.b("file")) {
        let f = g.s("file");
        if seen.contains(&f) {
            continue;
        }
        seen.push(f);
        let all: Vec<&Value> = goals.iter().filter(|x| x.s("file") == f).collect();
        let makers: HashSet<&str> = all.iter().map(|g| owner(g)).collect();
        if makers.len() < 2 {
            continue;
        }
        s.row("file", l.t("One file, each in turn", "ملف واحد، وكل واحد بدوره"), f);
        for (i, g) in all.iter().enumerate() {
            s.row("dot", format!("{}. {}", i + 1, c.name(owner(g))), g.s("title")).who(owner(g), "idle");
        }
    }
}
pub struct Decision {
    pub head: String,
    pub by: String,
    pub settled: String,
    pub why: String,
    pub at: String,
    pub no: bool,
}
/// Every decision of this project, from what the engine saved with each task.
pub fn decisions(c: &Ctx) -> Vec<Decision> {
    let l = c.l;
    let mut out = vec![];
    for t in c.room().l("tasks").iter().rev() {
        let at = c.when(t.at("at"));
        for d in t.l("disputes") {
            let by = strs(d.l("by"));
            let who = names(l, &by);
            out.push(Decision {
                head: d.s("point").into(),
                by: if by.is_empty() {
                    c.t("They differed, and it was settled", "اختلفوا، وانحسم")
                } else {
                    say!(l, "{who} disagreed, and it was settled", "اعترض {who}، وانحسم")
                },
                settled: d.s("ruling").into(),
                why: d.s("why").into(),
                at: at.clone(),
                no: true,
            });
        }
        let mut add = |head: String, by: &str| {
            out.push(Decision {
                head,
                by: by.into(),
                settled: String::new(),
                why: String::new(),
                at: at.clone(),
                no: false,
            })
        };
        for a in t.l("answered") {
            let by = if a.s("by") == "user" {
                l.t("Your answer", "جوابك أنت")
            } else {
                l.t("What they suggested, since you did not answer", "اقتراحهم، لأنك ما جاوبت")
            };
            add(format!("{} {}", a.s("text"), a.s("pick")), by);
        }
        strs(t.l("agreed")).into_iter().for_each(|x| add(x.into(), l.t("They agreed on it", "اتفقوا عليه")));
        strs(t.l("decisions"))
            .into_iter()
            .for_each(|x| add(x.into(), l.t("They decided instead of asking you", "قرروه بدل ما يسألونك")));
    }
    out
}

// ---- leaving them to it ----
pub const HOURS: [u32; 6] = [0, 1, 2, 4, 8, 12];
pub fn leaving(s: &mut Sheet, c: &Ctx) {
    let (l, r) = (c.l, c.room());
    s.lead(l.t("Hand them the project and go?", "تسلّمهم المشروع وتروح؟"), "");
    s.say(l.t(
        "They decide for you without asking, and choose for themselves what is left to do, up to 6 tasks. They use your subscriptions, and go on when those renew.",
        "يقررون بدلك وما يسألونك، ويختارون بأنفسهم وش باقي، حتى 6 مهام. يصرفون من حصص اشتراكاتك، ويكملون لما تتجدد.",
    ));
    away::plan(s, c);
    s.card("you", |s| {
        s.row(
            "you",
            l.t("It needs full access to your computer", "يحتاج صلاحية كاملة على جهازك"),
            l.t(
                "They run any command, install programs, and can read, change and delete any file your account can reach. We asked them to stay in the project folder, and nothing forces them to. Backups cover the project's files only.",
                "يشغّلون أي أمر، ويثبّتون برامج، ويقدرون يقرؤون ويغيّرون ويحذفون أي ملف يوصل له حسابك. طلبنا منهم البقاء داخل مجلد المشروع، وما فيه شيء يمنعهم. النسخ الاحتياطية لملفات المشروع فقط.",
            ),
        );
    });
    let hours = HOURS.map(|h| match h {
        0 => c.t("No limit", "بدون حد"),
        h => {
            let n = h as usize;
            if l == Lang::En {
                batriq_core::words::count(n, "hour", "hours")
            } else {
                nof(n, "ساعة", "ساعتين", "ساعات", "ساعة")
            }
        }
    });
    let now = s.kept.text("away-hours").parse().unwrap_or(0);
    s.choice(
        cmd(&["hours"]).as_str(),
        l.t("How long do you give them?", "كم تعطيهم؟"),
        l.t(
            "After that they start no new task. What has begun they finish.",
            "بعد الوقت ما يبدؤون مهمة جديدة. اللي بدأت يكملونها.",
        ),
        hours.into(),
        now,
    );
    s.acts([
        act(l.t("I agree to the access, take it", "أوافق على الصلاحية، استلموا"), "hand-over").risk(),
        act(l.t("Cancel", "إلغاء"), "shut"),
    ]);
    let can = c.team().iter().any(|m| c.account(m) || c.member(m).b("alone"));
    if let Some(t) = current(r).filter(|t| can && !["done", "attention", "cancelled"].contains(&t.s("status"))) {
        s.row(
            "moon",
            l.t("Or without any new access", "أو بدون أي صلاحية جديدة"),
            l.t("They finish this task only, and do not ask you.", "يكملون هذه المهمة فقط، وما يسألونك."),
        )
        .act(act(l.t("Finish this task only", "كمّلوا هذه المهمة فقط"), task_cmd(t, "solo")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_he_said_in_the_talk_does_not_outlive_it() {
        let l = Lang::Ar;
        let one = |m: &str, k: &str, at: &str, ok: bool| json!({ "m": m, "k": k, "at": at, "ms": 1000, "ok": ok });
        let mut t = json!({
            "status": "running",
            "debate": [{ "member": "claude", "ok": true }],
            "clock": [one("claude", "debate", "2026-12-26T12:00:00.000Z", true)],
        });
        assert_eq!(standing(l, &t, 0, "claude"), None, "during the talk he agrees");
        assert_eq!(standing(l, &t, 2, "claude"), Some(("listen", "ينتظر الخطة".into())));
        t["clock"].as_array_mut().unwrap().push(one("claude", "plan", "2026-12-26T12:01:00.000Z", false));
        assert_eq!(standing(l, &t, 2, "claude"), Some(("worry", "تعثّر في توزيع المهام".into())));
        assert_eq!(standing(l, &t, 2, "gemini"), Some(("listen", "ينتظر الخطة".into())));
    }
    #[test]
    fn only_the_first_button_is_the_main_one() {
        let mut a = [act("a", "1"), act("b", "2").go(), act("c", "3").go(), act("d", "4").risk()];
        one_main(&mut a);
        assert_eq!(a.map(|b| b.tone), ["", "go", "", "risk"]);
    }
    #[test]
    fn it_says_when_something_last_arrived() {
        let w = |state: Value, n: i32, last: i64| json!({ "state": state, "n": n, "at": 1000, "last": last });
        let say = |w: Value, now: i64| arrival(Lang::Ar, &w, now);
        assert_eq!(say(w(Value::Null, 0, 1000), 90_000), "ما وصل شيء من برنامجه بعد");
        assert_eq!(say(w(json!("write"), 0, 5000), 9000), "كلامه يصل الآن");
        assert_eq!(say(w(json!("think"), 0, 5000), 9000), "أخباره تصل الآن");
        assert_eq!(say(w(json!("write"), 0, 5000), 52_000), "آخر خبر وصل منه قبل 40 ثانية");
        assert_eq!(say(w(Value::Null, 2, 5000), 155_000), "آخر خبر وصل منه قبل دقيقتين");
    }
}
