//! What was used and the limits on it, how much is put into a task, and what it may take. Every number is one that was reported or counted: what is not known is said to be so.
use super::*;
use batriq_core::model::Who;
use batriq_core::usage::{Budget, Cap, Guess, LEAST, Pace, Sum, Use};
use batriq_core::when::{first_day, now_ms};
use batriq_engine::budget::PIECES;

pub const SPAN: &str = "use-span";
pub const CAP_OF: &str = "use-cap";
pub const ASKS: [u32; 6] = [0, 10, 20, 50, 100, 200];
pub const MINUTES: [u32; 6] = [0, 30, 60, 180, 360, 720];
pub const COST: [u32; 6] = [0, 1, 5, 10, 20, 50];
const SPANS: [&str; 3] = ["day", "week", "month"];

pub fn asks(l: Lang, n: u32) -> String {
    many(l, n as usize, ("request", "requests"), ("طلب واحد", "طلبان", "طلبات", "طلباً"))
}
pub fn money(n: f64) -> String {
    // a sign that stays to the left of its number in Arabic too
    format!("\u{2066}${n:.2}\u{2069}")
}
/// Tokens, short: nobody reads seven digits.
fn tokens(l: Lang, n: f64) -> String {
    if n >= 1_000_000.0 {
        let m = (n / 100_000.0).round() / 10.0;
        say!(l, "{m} million tokens", "{m} مليون رمز")
    } else if n >= 1000.0 {
        let k = (n / 1000.0).round();
        say!(l, "{k} thousand tokens", "{k} ألف رمز")
    } else {
        many(l, n as usize, ("token", "tokens"), ("رمز واحد", "رمزان", "رموز", "رمزاً"))
    }
}
/// How many requests, how long, and what was written, in one line.
fn line(l: Lang, x: &Sum) -> String {
    let mut out = vec![asks(l, x.asks)];
    if x.ms > 0 {
        out.push(span(l, x.ms as f64));
    }
    if x.told == 0 {
        out.push(l.t("tokens not reported", "عدد الرموز غير معلن").into());
    } else {
        let w = tokens(l, x.wrote);
        out.push(say!(l, "wrote {w}", "كتب {w}"));
    }
    if let Some(c) = x.cost {
        out.push(money(c));
    }
    if x.failed > 0 {
        let n = asks(l, x.failed);
        out.push(say!(l, "{n} brought nothing", "{n} بلا رد"));
    }
    out.join(" · ")
}
/// The sums of each, the one that was asked most first.
fn by<K: PartialEq>(all: &[Use], key: impl Fn(&Use) -> K) -> Vec<(K, Sum)> {
    let mut l: Vec<(K, Vec<&Use>)> = vec![];
    for u in all {
        let k = key(u);
        match l.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1.push(u),
            None => l.push((k, vec![u])),
        }
    }
    let mut l: Vec<(K, Sum)> = l.into_iter().map(|(k, v)| (k, Sum::of(v))).collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.1.asks));
    l
}

pub fn page(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    s.lead(
        l.t("Usage and budgets", "الاستهلاك والميزانية"),
        l.t(
            "Every request the app sent, counted here, with the numbers their programs report. What they do not report is said to be so.",
            "كل طلب أرسله التطبيق معدود هنا، مع الأرقام اللي تبلّغها برامجهم. واللي ما يبلّغونه مكتوب أنه غير معلن.",
        ),
    );
    let full = c.e.see(batriq_engine::Rooms::full_now);
    if let Some(f) = &full {
        s.card("you", |s| {
            s.row(
                "stop",
                c.said(&f.why),
                l.t(
                    "No new request begins. All that was finished is kept. Raise the budget below, and they go on by themselves.",
                    "ما يبدأ طلب جديد، وكل ما خلص محفوظ. ارفع الميزانية من تحت ويكملون وحدهم.",
                ),
            );
        });
    }
    used(s, c);
    s.line();
    budgets(s, c);
    s.line();
    fit(s, c);
}
fn used(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let i = s.kept.text(SPAN).parse::<usize>().unwrap_or(1).min(2);
    let (of, now) = (SPANS[i], now_ms());
    let (from, last) = (first_day(now, of, 0), first_day(now, of, 1));
    let (all, before): (Vec<Use>, Sum) =
        c.e.see(|r| (r.used.between(&from, None).cloned().collect(), Sum::of(r.used.between(&last, Some(&from)))));
    s.choice(
        &cmd(&["when", SPAN]),
        "",
        "",
        vec![c.t("Today", "اليوم"), c.t("This week", "هذا الأسبوع"), c.t("This month", "هذا الشهر")],
        i as i32,
    );
    let sum = Sum::of(&all);
    if sum.asks == 0 && all.is_empty() {
        s.row(
            "ring",
            l.t("Nothing was sent in this time", "ما أُرسل شيء في هذه المدة"),
            l.t("It is counted from the first request.", "يبدأ العد من أول طلب."),
        );
    } else {
        s.card("", |s| {
            let (n, time) = (asks(l, sum.asks), span(l, sum.ms as f64));
            let old = asks(l, before.asks);
            let note = match (before.asks, of) {
                (0, _) => c.t("Nothing was counted in the time before it", "ما فيه شيء معدود في المدة اللي قبلها"),
                (_, "day") => say!(l, "Yesterday: {old}", "أمس: {old}"),
                (_, "week") => say!(l, "The week before: {old}", "الأسبوع اللي قبله: {old}"),
                _ => say!(l, "The month before: {old}", "الشهر اللي قبله: {old}"),
            };
            s.row("sum", if sum.ms > 0 { say!(l, "{n}, in {time} of work", "{n}، في {time} من العمل") } else { n }, note);
            if sum.told > 0 {
                let (a, b, again) = (tokens(l, sum.read), tokens(l, sum.wrote), tokens(l, sum.again));
                let silent = asks(l, sum.asks - sum.told);
                let mut note = vec![];
                if sum.again > 0.0 {
                    note.push(say!(
                        l,
                        "{again} of what was read came from their memory, which costs less",
                        "منها {again} مكررة من ذاكرتهم، واستهلاكها أقل"
                    ));
                }
                if sum.asks > sum.told {
                    note.push(say!(l, "Not reported in {silent}", "وغير معلن في {silent}"));
                }
                s.row("book", say!(l, "Read {a} and wrote {b}", "قرؤوا {a} وكتبوا {b}"), note.join(l.t(". ", ". ")));
            } else {
                s.row(
                    "book",
                    l.t("Tokens are not reported", "عدد الرموز غير معلن"),
                    l.t("None of their programs said how many.", "ما بلّغ أي برنامج كم رمزاً استخدم."),
                );
            }
            match sum.cost {
                Some(n) => {
                    let n = money(n);
                    s.row(
                        "list",
                        say!(l, "Reported cost: {n}", "التكلفة المعلنة: {n}"),
                        l.t(
                            "From the services that tell it. Your subscriptions have no price for each request.",
                            "من الخدمات اللي تعلنها فقط. اشتراكاتك ما لها سعر لكل طلب.",
                        ),
                    );
                }
                None => {
                    s.row(
                        "list",
                        l.t("No cost was reported", "ما فيه تكلفة معلنة"),
                        l.t(
                            "Your subscriptions have no price for each request.",
                            "اشتراكاتك ما لها سعر لكل طلب.",
                        ),
                    );
                }
            }
            if sum.spared > 0 {
                let n = tokens(l, sum.spared as f64 / 4.0);
                s.row(
                    "ok",
                    say!(l, "Not sent twice: about {n}", "ما أُرسل مرتين: تقريباً {n}"),
                    l.t(
                        "Text that stood twice in the same request was sent once. Counted by its letters, so it is near and not exact.",
                        "نص تكرر داخل الطلب نفسه فأُرسل مرة واحدة. محسوب من عدد الحروف، فهو تقريبي.",
                    ),
                );
            }
        });
        s.head(l.t("By who wrote", "حسب من كتب"));
        for ((who, _, label), x) in by(&all, |u| (u.by.filter(|_| u.link.is_none()), u.link.clone(), u.label.clone())) {
            let name = who.map_or(label, |m: Who| c.name(m.id()).into());
            s.row("dot", name, line(l, &x));
        }
        s.head(l.t("By project", "حسب المشروع"));
        for (id, x) in by(&all, |u| u.room.clone()) {
            let known = c.k.home.l("rooms").iter().any(|r| r.s("id") == id);
            let name = if id.is_empty() {
                c.t("Outside the projects, as in the study of skills", "خارج المشاريع، مثل دراسة المهارات")
            } else if known {
                c.called(&id, "")
            } else {
                c.t("A project that was removed", "مشروع محذوف")
            };
            let r = s.row("folder", name, line(l, &x));
            if known {
                r.act(act(l.t("Open", "افتحه"), cmd(&["room", &id])));
            }
        }
    }
    s.row(
        "clock",
        l.t("What is left of each subscription", "الباقي من حصة كل اشتراك"),
        l.t(
            "And when it renews, where its program tells. It is apart from the progress of a task.",
            "وموعد تجددها إذا أعلنه برنامجها. وهي غير تقدم المهمة.",
        ),
    )
    .act(go(l.t("Open", "افتحها"), "team"));
}
/// The list of one limit, with what is saved even if it is none of the usual ones.
fn cap(s: &mut Sheet, c: &Ctx, of: &str, what: &str, now: Option<f64>) {
    let l = c.l;
    let (all, title, note) = match what {
        "asks" => (ASKS, l.t("Requests", "الطلبات"), l.t("Every turn of a member is one", "كل دور لعضو طلب واحد")),
        "minutes" => (
            MINUTES,
            l.t("Working time", "وقت العمل"),
            l.t("Theirs, added up, and not yours", "وقتهم هم مجموعاً، لا وقتك"),
        ),
        _ => (
            COST,
            l.t("Cost", "التكلفة"),
            l.t(
                "Only for services with a key that tell their price. Subscriptions are not counted",
                "للخدمات اللي بمفتاح وتعلن سعرها فقط. الاشتراكات ما تدخل فيها",
            ),
        ),
    };
    let word = |n: u32| match (n, what) {
        (0, _) => c.t("None", "بدون"),
        (n, "asks") => n.to_string(),
        (n, "minutes") => span(l, f64::from(n) * 60_000.0),
        (n, _) => format!("\u{2066}${n}\u{2069}"),
    };
    let at = now.map_or(Some(0), |n| all.iter().position(|x| f64::from(*x) == n));
    let mut names: Vec<String> = all.into_iter().map(word).collect();
    if at.is_none() {
        names.push(now.map_or(String::new(), |n| if what == "cost" { money(n) } else { format!("{n:.0}") }));
    }
    let i = at.unwrap_or(names.len() - 1);
    // beside the talk there is no room for it
    let note = if of == "room" { "" } else { note };
    s.choice(&cmd(&["cap", of, what]), title, note, names, i as i32).look = "list";
}
fn caps(s: &mut Sheet, c: &Ctx, of: &str, x: &Cap) {
    cap(s, c, of, "asks", x.asks.map(f64::from));
    cap(s, c, of, "minutes", x.minutes.map(f64::from));
    cap(s, c, of, "cost", x.cost);
}
fn budgets(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let b: Budget = c.e.see(|r| r.set.budget.clone());
    let month = s.kept.text(CAP_OF) == "1";
    s.head(l.t("A budget for all the projects", "ميزانية لكل المشاريع"));
    s.dim(l.t(
        "When it is reached no new request begins, what is being written is let finish, and the reason is told. Each project can have its own too, in its plan.",
        "إذا اكتملت ما يبدأ طلب جديد، ويكمل اللي ينكتب الآن، ويُكتب لك السبب. ولكل مشروع ميزانية تخصه من صفحة خطته.",
    ));
    s.choice(
        &cmd(&["when", CAP_OF]),
        "",
        "",
        vec![c.t("In a day", "في اليوم"), c.t("In a month", "في الشهر")],
        i32::from(month),
    );
    let (of, x) = if month { ("month", &b.month) } else { ("day", &b.day) };
    caps(s, c, of, x);
    let other = if month { &b.day } else { &b.month };
    if !other.none() {
        s.dim(if month {
            l.t("There is a budget for the day too.", "وفيه ميزانية لليوم أيضاً.")
        } else {
            l.t("There is a budget for the month too.", "وفيه ميزانية للشهر أيضاً.")
        });
    }
}
/// The same for one project, in its plan.
pub fn of_project(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let id = c.ui.room.clone();
    let (b, x) = c.e.see(|r| (r.get(&id).map(|x| x.budget.clone()).unwrap_or_default(), Sum::of(r.used.of_room(&id))));
    if x.asks == 0 && b.none() && c.room().l("tasks").is_empty() {
        return;
    }
    s.fold("budget", l.t("The project's budget", "ميزانية المشروع"), !b.none(), |s| {
        if x.asks > 0 {
            s.row("sum", l.t("Used so far", "المستهلك حتى الآن"), line(l, &x));
        }
        caps(s, c, "room", &b);
        s.dim(l.t(
            "From the first request of this project. When it is reached they stop until you raise it.",
            "من أول طلب في هذا المشروع. إذا اكتملت يوقفون لين ترفعها.",
        ));
    });
}
/// Who does well what another member checked, and which is the cheapest that does.
fn fit(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let (all, best, light) = c.e.see(|r| (r.fits(), r.cheapest_that_fits(), r.set.light.clone()));
    s.head(l.t("Quality beside cost", "الجودة مقابل التكلفة"));
    s.dim(&{
        let n = PIECES;
        say!(
            l,
            "From their work for you alone: how much of it passed another member's review at the first try. Nothing is compared before {n} pieces.",
            "من شغلهم عندك فقط: كم مهمة قبلها عضو ثانٍ من أول مراجعة. وما نقارن قبل {n} مهام."
        )
    });
    if all.is_empty() {
        s.row(
            "ring",
            l.t("Nothing to compare yet", "ما فيه شيء نقارنه بعد"),
            l.t("It shows after their first reviewed pieces.", "تطلع بعد أول مهام تتراجع."),
        );
        return;
    }
    let taken = best.as_ref().is_some_and(|b| b.link == light && light.is_some());
    for f in &all {
        let name = f.by.map_or(f.label.clone(), |m| c.name(m.id()).into());
        let (first, n) = (f.first, f.all);
        let price = if f.by.is_some() {
            c.t("from its subscription", "من اشتراكه")
        } else if f.here {
            c.t("on this computer, no cost", "على جهازك، بلا تكلفة")
        } else {
            match f.price {
                Some(p) => {
                    let p = money(p);
                    say!(l, "{p} for a million tokens written", "{p} لكل مليون رمز يكتبه")
                }
                None => c.t("its price is not told", "سعره غير معلن"),
            }
        };
        let text = if n < PIECES {
            say!(
                l,
                "{n} pieces so far, too few to compare · {price}",
                "المراجَع من شغله {n}، وهذا قليل للمقارنة · {price}"
            )
        } else {
            say!(
                l,
                "{first} of {n} passed at the first review · {price}",
                "{first} من {n} انقبلت من أول مراجعة · {price}"
            )
        };
        let chosen = best.as_ref().is_some_and(|b| b == f);
        let r = s.row(if chosen { "ok" } else { "dot" }, name, text);
        if chosen && taken {
            r.side(l.t("does the light pieces", "عليه المهام الخفيفة"), "");
        } else if chosen {
            let i = c.e.see(|r| r.set.links.iter().position(|x| Some(&x.id) == f.link.as_ref()));
            if let Some(i) = i {
                r.act(act(
                    l.t("Give it the light pieces", "خله للمهام الخفيفة"),
                    cmd(&["lm-light", &(i + 1).to_string()]),
                ));
            }
        }
    }
    if best.is_none() {
        s.dim(l.t(
            "No cheaper one is suggested: none of the added models has enough reviewed work that is nearly as good.",
            "ما نقترح أرخص منهم: ما فيه نموذج إضافي له شغل مراجَع كافٍ وقريب من جودتهم.",
        ));
    }
}

// ---- how much is put into a task ----
pub fn pace_of(kept: &Kept, key: &str) -> Pace {
    kept.text(&format!("{key}-pace")).parse::<usize>().ok().and_then(|i| Pace::ALL.get(i).copied()).unwrap_or_default()
}
pub fn pace(s: &mut Sheet, c: &Ctx, key: &str) {
    let l = c.l;
    let now = pace_of(&s.kept, key);
    let i = Pace::ALL.iter().position(|p| *p == now).unwrap_or(1);
    s.choice(
        &cmd(&["when", &format!("{key}-pace")]),
        l.t("How much to put into it", "كم يبذلون فيها"),
        [
            l.t(
                "One view before the plan, one reviewer for it, and lighter thinking. The checks of the files and the result stay.",
                "رأي واحد قبل الخطة ومراجع واحد لها وتفكير أخف. فحص الملفات والنتيجة يبقى.",
            ),
            l.t("Each says his view, and they review each other.", "كل واحد يقول رأيه، ويراجعون بعضهم."),
            l.t(
                "Longer thinking for the plan, the work and the checks. It takes longer and uses more.",
                "تفكير أطول للخطة والتنفيذ والفحص. يأخذ وقتاً واستهلاكاً أكثر.",
            ),
        ][i],
        vec![c.t("Saver", "اقتصادي"), c.t("Balanced", "متوازن"), c.t("Best", "أعلى جودة")],
        i as i32,
    );
    let mode = s.kept.text(&format!("{key}-mode"));
    match c.e.see(|r| r.expects(now, &mode)) {
        Some(g) => guessed(s, l, &g, false),
        None => {
            let n = LEAST;
            s.dim(&say!(
                l,
                "How long it takes is not known yet: it needs {n} finished tasks done this way.",
                "ما نقدر نقدّر المدة بعد: نحتاج {n} مهام مكتملة بنفس الطريقة."
            ));
        }
    }
}
pub fn guessed(s: &mut Sheet, l: Lang, g: &Guess, left: bool) {
    let round = |ms: i64| span(l, ((ms as f64 / 60_000.0).round().max(1.0)) * 60_000.0);
    let two = |a: String, b: String| if a == b { a } else { say!(l, "{a} to {b}", "{a} إلى {b}") };
    let time = two(round(g.ms.0), round(g.ms.1));
    let n = if g.asks.0 == g.asks.1 {
        asks(l, g.asks.0)
    } else {
        let (a, b) = (g.asks.0, asks(l, g.asks.1));
        say!(l, "{a} to {b}", "من {a} إلى {b}")
    };
    let mut head = if left {
        say!(l, "Usually {time} are left, and {n}", "الباقي غالباً {time}، و{n}")
    } else {
        say!(l, "Usually {time}, and {n}", "غالباً {time}، و{n}")
    };
    if let Some((a, b)) = g.cost {
        head += &format!(" · {}", two(money(a), money(b)));
    }
    let from = many(
        l,
        g.from,
        ("earlier task of yours", "earlier tasks of yours"),
        ("مهمة سابقة", "مهمتين سابقتين", "مهام سابقة", "مهمة سابقة"),
    );
    let text = if left {
        say!(l, "By the pieces left, from {from}. Not a promise.", "حسب المهام الباقية، من {from} لك. وليس وعداً.")
    } else {
        say!(l, "From {from} done the same way. Not a promise.", "من {from} لك بنفس الطريقة. وليس وعداً.")
    };
    s.row("clock", head, text);
}
/// Before he agrees to a plan: what is left by his own earlier tasks, and whose usage nobody can tell.
pub fn before(s: &mut Sheet, c: &Ctx, task: &str) {
    let l = c.l;
    match c.e.see(|r| r.expects_left(&c.ui.room, task)) {
        Some(g) => guessed(s, l, &g, true),
        None => {
            s.row(
                "clock",
                l.t("How long it takes is not known", "المدة غير معروفة"),
                l.t(
                    "There are too few finished tasks like it to say. Nothing is guessed.",
                    "ما عندك مهام مكتملة مثلها تكفي للتقدير، وما نخمّن.",
                ),
            );
        }
    }
    let silent: Vec<&str> =
        c.team().into_iter().filter(|m| c.account(m) && c.k.left_of(m).is_none()).map(|m| c.name(m)).collect();
    if !silent.is_empty() {
        let n = silent.join(l.t(" and ", " و"));
        s.row(
            "ring",
            say!(l, "Usage left is not reported: {n}", "الحصة غير معلنة: {n}"),
            l.t(
                "So nobody can say whether it is enough. If it ends they stop, and all they finished is kept.",
                "فما نقدر نقول هل تكفي. وإذا خلصت يوقفون، وكل ما خلصوه محفوظ.",
            ),
        );
    }
}
