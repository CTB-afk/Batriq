//! Before he leaves, while he is away, and when he is back: what they do without him, when they may work, and how to stop all of it.
use super::*;
use batriq_core::scene::{capital, current, is_done, owner};
use batriq_core::when::Hours;
use batriq_engine::board::Came;

/// Minutes a task may take before he is asked. 0: as long as it needs.
pub const LIMITS: [i64; 4] = [0, 30, 60, 180];
/// What he may ask of them: the first two do the work, the others only talk.
pub const KINDS: [&str; 4] = ["", "", "talk", "review"];

// ---- what he asks of them ----
/// Which of the four he chose for what he is writing under this key.
pub fn kind(kept: &Kept, prefs: &crate::prefs::Prefs, key: &str) -> usize {
    match kept.text(&format!("{key}-mode")).as_str() {
        "talk" => 2,
        "review" => 3,
        _ => usize::from(prefs.on("previewFirst", true)),
    }
}
/// What the button that sends it says. Empty: its own words.
pub fn word(l: Lang, kind: usize) -> &'static str {
    match kind {
        2 => l.t("Discuss it", "ناقشوا"),
        3 => l.t("Review it", "راجعوا"),
        _ => "",
    }
}
pub fn kinds(s: &mut Sheet, c: &Ctx, key: &str) {
    let l = c.l;
    let now = kind(&s.kept, c.prefs, key);
    s.choice(
        &cmd(&["kind", key]),
        l.t("What do you want from them?", "وش تبغى منهم؟"),
        [
            l.t("They plan and carry it out at once.", "يخططون وينفذون مباشرة."),
            l.t(
                "They show you the plan. Nothing is written before you approve it.",
                "يعرضون عليك الخطة، وما ينكتب شيء قبل اعتمادك.",
            ),
            l.t(
                "They talk it over and write you a summary. No file is changed.",
                "يتناقشون ويكتبون لك الخلاصة. ما يغيّرون أي ملف.",
            ),
            l.t(
                "They read the project and write what they find. No file is changed.",
                "يقرؤون المشروع ويكتبون ملاحظاتهم. ما يغيّرون أي ملف.",
            ),
        ][now],
        vec![c.t("Do it", "ينفذون"), c.t("Plan first", "يخططون"), c.t("Discuss", "يتناقشون"), c.t("Review", "يراجعون")],
        now as i32,
    );
}
pub fn limit(s: &mut Sheet, c: &Ctx, key: &str) {
    let l = c.l;
    let key = format!("{key}-limit");
    let now = s.kept.text(&key).parse().unwrap_or(0);
    let names = LIMITS.map(|m| if m == 0 { c.t("None", "بدون") } else { span(l, m as f64 * 60_000.0) });
    s.choice(
        &cmd(&["when", &key]),
        l.t("Time limit", "حد المهمة"),
        l.t("When they reach it they stop and ask you.", "إذا وصلوه يوقفون ويسألونك."),
        names.into(),
        now,
    );
}

// ---- the hours they work in ----
fn hour(l: Lang, m: u32) -> String {
    let (h, m) = (m / 60 % 24, m % 60);
    let (n, half) = (if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { l.t("AM", "ص") } else { l.t("PM", "م") });
    if m == 0 { format!("{n} {half}") } else { format!("{n}:{m:02} {half}") }
}
fn hours_of(c: &Ctx) -> Hours {
    c.e.see(|r| r.set.hours)
}
pub fn hours(s: &mut Sheet, c: &Ctx) {
    let (l, h) = (c.l, hours_of(c));
    s.switch(
        "hours-on",
        l.t("Work hours", "ساعات العمل"),
        l.t(
            "Outside them nothing new begins, even if you press Resume. What is being written is finished first, and they go on by themselves later.",
            "خارجها ما يبدأ شيء جديد، حتى لو ضغطت أكمل. اللي ينكتب الآن يخلص أول، وبعدها يكملون وحدهم في وقتهم.",
        ),
        h.on,
    );
    if !h.on {
        return;
    }
    let names: Vec<String> = (0..24).map(|n| hour(l, n * 60)).collect();
    for (id, title, at) in [("hours-from", l.t("From", "من"), h.from), ("hours-to", l.t("To", "إلى"), h.to)] {
        s.choice(id, title, "", names.clone(), (at / 60) as i32).look = "list";
    }
    s.switch("hours-week", l.t("Not on Friday and Saturday", "بدون الجمعة والسبت"), "", h.week);
    let words = match h.shut(c.k.now) {
        Some(t) => {
            let w = when(l, t);
            say!(l, "Now is outside them. They begin {w}.", "الآن خارجها. يبدؤون {w}.")
        }
        None => c.t("Now is inside them.", "الآن داخلها."),
    };
    s.dim(&words);
}

// ---- before he leaves ----
/// What goes on without him: the work, what is left of each member's share, and the hours.
pub fn plan(s: &mut Sheet, c: &Ctx) {
    let (l, r) = (c.l, c.room());
    let t = current(r).filter(|t| !["done", "cancelled", "attention"].contains(&t.s("status")));
    match t {
        Some(t) => {
            let goals = t.l("goals");
            let left: Vec<&Value> = goals.iter().filter(|g| !is_done(g)).collect();
            let (n, done) = (goals.len(), goals.iter().filter(|g| is_done(g)).count());
            let title = left.first().map_or(t.s("text"), |g| g.s("title"));
            let title = batriq_core::words::brief(title, 60);
            let next = left.get(1).map_or(String::new(), |g| {
                let (b, w) = (batriq_core::words::brief(g.s("title"), 60), c.name(owner(g)));
                say!(l, "Then: {b}, with {w}", "وبعدها: {b}، مع {w}")
            });
            let side = if n > 0 { say!(l, "{done} of {n}", "{done} من {n}") } else { String::new() };
            s.row("play", say!(l, "They go on with: {title}", "يكملون: {title}"), next).side(side, "");
        }
        None => {
            s.row(
                "play",
                l.t("They choose what is left to do in the project", "يختارون وش باقي في المشروع"),
                l.t("Nothing is going on in it now.", "ما فيه شيء ماشي فيه الآن."),
            );
        }
    }
    for m in c.team().into_iter().filter(|m| c.account(m)) {
        let left = c.k.left_of(m);
        let n = c.name(m);
        let title = match left {
            Some(x) => say!(l, "{n}, {x:.0}% left", "{n}، باقي {x:.0}%"),
            None => say!(l, "{n}, what is left is not known", "{n}، حصته غير متاحة"),
        };
        // the share that ends first says when it is back
        let next = home::windows(c, m)
            .into_iter()
            .filter(|w| w.b("resets") && Some(w.n("left")) == left)
            .map(|w| w.n("resets") as i64)
            .min();
        let low = left.is_some_and(|x| x <= 25.0);
        let note = if low {
            l.t("When it is used up, the others take its work.", "إذا خلصت حصته يكمل الباقون.")
        } else {
            ""
        };
        let side = next.map_or(String::new(), |t| {
            let w = when(l, t);
            say!(l, "Renews {w}", "تتجدد {w}")
        });
        s.row("", title, note).who(m, if low { "yawn" } else { "idle" }).side(side, "");
    }
    let h = hours_of(c);
    if h.on {
        let (a, b) = (hour(l, h.from), hour(l, h.to));
        s.row(
            "clock",
            say!(l, "They work from {a} to {b}", "ساعات عملهم من {a} إلى {b}"),
            l.t(
                "They stop after that and go on by themselves the next time.",
                "يوقفون بعدها ويكملون وحدهم في وقتهم الجاي.",
            ),
        );
    }
    s.row(
        "stop",
        l.t("You can stop them whenever you like", "تقدر توقفهم متى ما تبي"),
        l.t(
            "“Stop everything” is in the list at the side and beside the clock. If the internet goes, they wait and go on when it is back.",
            "«أوقف الكل» في القائمة الجانبية وبجانب الساعة. وإذا انقطع الإنترنت ينتظرون، ويكملون لما يرجع.",
        ),
    );
}

// ---- when he is back ----
fn since(c: &Ctx) -> Vec<Came> {
    c.ui.since.map_or(vec![], |t| c.e.see(|r| r.since(t)))
}
fn tasks_n(l: Lang, n: usize) -> String {
    batriq_core::words::tasks(l, n)
}
/// One line where he starts from, only when something happened.
pub fn glimpse(s: &mut Sheet, c: &Ctx) {
    let (l, all) = (c.l, since(c));
    if all.is_empty() {
        return;
    }
    let of = |lane: &str| all.iter().filter(|x| x.lane == lane).count();
    let (you, waits, works, done) = (of("you"), of("waits"), of("works"), of("done"));
    let mut w = vec![];
    let mut add = |n: usize, text: String| {
        if n > 0 {
            w.push(text);
        }
    };
    let one = |n, en: (&str, &str), ar: (&str, &str, &str)| match (l, n) {
        (Lang::Ar, 1) => ar.0.to_string(),
        (Lang::Ar, 2) => ar.1.to_string(),
        (Lang::Ar, n) => format!("{n} {}", ar.2),
        (Lang::En, 1) => format!("1 {}", en.0),
        (Lang::En, n) => format!("{n} {}", en.1),
    };
    add(you, one(you, ("needs you", "need you"), ("واحد يحتاجك", "اثنان يحتاجانك", "تحتاجك")));
    add(done, one(done, ("finished", "finished"), ("واحد خلص", "اثنان خلصا", "خلصت")));
    add(
        works,
        one(works, ("is worked on", "are worked on"), ("واحد يشتغلون فيه", "اثنان يشتغلون فيهما", "يشتغلون فيها")),
    );
    add(
        waits,
        one(
            waits,
            ("goes on by itself", "go on by themselves"),
            ("واحد يكمل وحده", "اثنان يكملان وحدهما", "تكمل وحدها"),
        ),
    );
    let n = projects_n(l, all.len());
    s.card("", |s| {
        s.row(
            if you > 0 { "you" } else { "moon" },
            say!(l, "While you were away: {n}", "من يوم رحت: {n}"),
            w.join(l.t(", ", "، ")),
        )
        .act(go(l.t("See the summary", "شوف الملخص"), "since"))
        .menu(act(l.t("Hide this summary", "أخفِ الملخص"), "since-off"));
    });
}
pub fn page(s: &mut Sheet, c: &Ctx) {
    let (l, all) = (c.l, since(c));
    let Some(then) = c.ui.since.filter(|_| !all.is_empty()) else {
        return s.empty(
            "claude",
            "idle",
            l.t("Nothing happened while you were away", "ما صار شيء وأنت غايب"),
            l.t("When you come back after a while, what changed shows here.", "إذا رجعت بعد غيبة، يطلع هنا اللي تغيّر."),
            vec![go(l.t("All projects", "كل المشاريع"), "projects")],
        );
    };
    let (w, n) = (when(l, then), projects_n(l, all.len()));
    s.lead(
        l.t("While you were away", "من يوم رحت"),
        say!(l, "You were last here {w}. Changed: {n}.", "كنت هنا آخر مرة {w}. تغيّر: {n}."),
    );
    let lanes = [
        ("you", "you", l.t("They need you", "تحتاجك")),
        ("waits", "clock", l.t("Stopped, and go on by themselves", "وقفت، وترجع وحدها")),
        ("works", "on", l.t("Working now", "يشتغلون عليها الآن")),
        ("done", "ok", l.t("Finished", "خلصت")),
    ];
    for (lane, sign, title) in lanes {
        let mine: Vec<&Came> = all.iter().filter(|x| x.lane == lane).collect();
        if mine.is_empty() {
            continue;
        }
        s.head(title);
        for (i, x) in mine.into_iter().enumerate() {
            let some = (x.total > 0 && !x.plan).then(|| {
                let (d, n) = (x.done, tasks_n(l, x.total));
                say!(l, "{d} of {n} finished", "خلص {d} من {n}")
            });
            let time = (x.worked >= 60_000).then(|| {
                let t = span(l, x.worked as f64);
                say!(l, "they worked {t}", "اشتغلوا {t}")
            });
            let files = (x.files > 0).then(|| files_n(l, x.files));
            let words: Vec<String> = match lane {
                "done" if x.mode == "talk" => vec![c.t("the discussion and its summary", "نقاش وخلاصته")],
                "done" if x.mode == "review" => vec![c.t("a review of the project", "مراجعة للمشروع")],
                "done" => [files, time].into_iter().flatten().collect(),
                "works" => some.into_iter().chain(time).collect(),
                _ => [Some(c.said(&x.why)).filter(|w| !w.is_empty()).map(|w| open_end(&w).to_string()), some]
                    .into_iter()
                    .flatten()
                    .collect(),
            };
            let note = capital(l, words.join(". "));
            let at = x.at.map_or(String::new(), |t| when(l, t));
            let mut press = match lane {
                "you" if x.plan => act(l.t("See the plan", "شوف الخطة"), cmd(&["came", &x.room, "0"])),
                "done" if x.mode.is_empty() => act(l.t("See the result", "شوف النتيجة"), cmd(&["came", &x.room, "2"])),
                _ => act(l.t("Open it", "افتحه"), cmd(&["came", &x.room, ""])),
            };
            // one is the first to look at
            if lane == "you" && i == 0 {
                press = press.go();
            }
            s.row(sign, c.called(&x.room, &x.title), note).side(at, "").act(press);
        }
    }
    s.gap(8.0);
    s.acts([act(l.t("Hide this summary", "أخفِ الملخص"), "since-off")]);
}

// ---- stopping everything ----
/// After he stopped everything: what stands still, and the way back.
pub fn stopped(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let (n, p) = c.e.see(|r| (r.halted(), r.halted_in()));
    if n == 0 {
        return;
    }
    let (n, p) = (tasks_n(l, n), projects_n(l, p));
    s.card("you", |s| {
        s.row(
            "stop",
            say!(l, "Everything is stopped: {n} in {p}", "أوقفت كل شيء: {n} في {p}"),
            l.t(
                "Nothing begins by itself. What was written is saved, and an answer that was not finished is asked again.",
                "ما راح يبدأ شيء وحده. اللي انكتب محفوظ، والرد اللي ما اكتمل ينطلب من جديد.",
            ),
        );
        s.acts([
            act(l.t("Put them back as they were", "رجّعهم مثل ما كانوا"), "all-back").go().icon("play"),
            act(l.t("Leave them stopped", "خلّهم موقوفين"), "all-leave"),
        ]);
    });
}
