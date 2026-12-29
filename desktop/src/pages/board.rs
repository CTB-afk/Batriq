//! All his projects three ways: a list, a board of their tasks, and a line of time. The search and the tag hold in all of them.
//! And what he says about a task: how important it is, what it waits for, when it is due, whether it begins again, and when it is done.
use super::home::{SEARCH, remove_act, threads};
use super::*;
use batriq_core::words::{now, tasks, time};
use batriq_engine::Rooms;
use batriq_engine::board::{Card, Guess};

/// What he picked is kept under these.
pub const VIEW: &str = "projects-view";
pub const TAG: &str = "projects-tag";
const DAY: i64 = 86_400_000;
/// Cards of one column that are shown before he asks for more.
const FEW: usize = 12;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Lane {
    pub name: String,
    pub tone: &'static str,
    pub count: usize,
    pub cards: Vec<One>,
    /// Shows the rest of them.
    pub more: Option<Act>,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct One {
    pub id: String,
    pub title: String,
    pub note: String,
    pub side: String,
    pub tone: &'static str,
    pub first: bool,
    pub menu: Vec<Act>,
}
/// A task that may come before another: its project, its number, and how it is read.
pub type First = (String, String, String);
#[derive(Clone, Debug, PartialEq)]
pub struct Placing {
    pub room: String,
    pub task: String,
    pub firsts: Vec<First>,
}

// ---- when it is due, and how often ----
const DUES: [(&str, &str); 7] = [
    ("No date", "بدون موعد"),
    ("Today", "اليوم"),
    ("Tomorrow", "بكرة"),
    ("In 3 days", "بعد 3 أيام"),
    ("In a week", "بعد أسبوع"),
    ("In two weeks", "بعد أسبوعين"),
    ("In a month", "بعد شهر"),
];
/// The end of that day.
pub fn due_at(i: usize) -> Option<i64> {
    use chrono::{Days, Local, NaiveTime, TimeZone};
    let days = *[0, 0, 1, 3, 7, 14, 30].get(i).filter(|_| i > 0)?;
    let day = Local::now().date_naive().checked_add_days(Days::new(days))?;
    let end = NaiveTime::from_hms_opt(23, 59, 0)?;
    Local.from_local_datetime(&day.and_time(end)).latest().map(|t| t.timestamp_millis())
}
pub const EVERY: [&str; 4] = ["", "day", "week", "month"];
fn every(l: Lang) -> Vec<String> {
    [("Once", "مرة وحدة"), ("Every day", "كل يوم"), ("Every week", "كل أسبوع"), ("Every month", "كل شهر")]
        .map(|x| l.t(x.0, x.1).to_string())
        .into()
}
fn often(l: Lang, e: &str) -> String {
    EVERY.iter().position(|x| *x == e).filter(|i| *i > 0).map_or(String::new(), |i| every(l).swap_remove(i))
}
pub fn guessed(l: Lang, g: &Guess) -> String {
    let (low, high, n) = (span(l, g.low as f64), span(l, g.high as f64), g.of);
    if low == high {
        return say!(
            l,
            "Expected about {low}, from {n} earlier tasks of this size.",
            "المتوقع قرابة {low}، من {n} مهام سابقة بنفس الحجم."
        );
    }
    say!(
        l,
        "Expected {low} to {high}, from {n} earlier tasks of this size.",
        "المتوقع بين {low} و{high}، من {n} مهام سابقة بنفس الحجم."
    )
}
/// Tasks that are still to be done, for one of them to wait for.
pub fn firsts(r: &Rooms, but: &str) -> Vec<First> {
    let l = r.board().into_iter().rev().filter(|c| c.task != but && c.lane != "done").take(30);
    l.map(|c| (c.room, c.task, format!("{} · {}", short(&c.text, 44), short(&c.project, 24)))).collect()
}
fn short(s: &str, n: usize) -> String {
    let s = s.lines().next().unwrap_or("").trim();
    if s.chars().count() <= n {
        s.into()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>().trim_end())
    }
}
/// The same things for a task that is not asked yet. `key` is where they are kept until he sends it.
pub fn ahead(s: &mut Sheet, c: &Ctx, key: &str) {
    let l = c.l;
    let (kept, k) = (s.kept.clone(), |x: &str| format!("{key}-{x}"));
    let n = |x: &str| kept.text(&k(x)).parse().unwrap_or(0);
    let frames = c.e.see(|r| r.set.frames.clone());
    if !frames.is_empty() {
        let names = std::iter::once(c.t("None", "بدون")).chain(frames.iter().map(|f| f.name.clone())).collect();
        let r = s.choice(&cmd(&["frame-use", key]), l.t("A template", "قالب"), "", names, n("frame"));
        r.look = "list";
    }
    let r = s.area(
        &k("accept"),
        l.t("When is it done? One condition a line, if you like", "متى تعتبرها خلصت؟ شرط في كل سطر، اختياري"),
        l.t("It opens on a phone with nothing cut off", "تفتح على الجوال بدون تمرير جانبي"),
        2,
    );
    r.value = kept.text(&k("accept"));
    let due = DUES.map(|x| l.t(x.0, x.1).to_string()).into();
    s.choice(&cmd(&["when", &k("due")]), l.t("Due", "موعد التسليم"), "", due, n("due"));
    s.choice(
        &cmd(&["when", &k("repeat")]),
        l.t("How often", "التكرار"),
        if n("repeat") > 0 {
            l.t("Once this one is finished, the next is made for its time.", "إذا خلصت هذه، تنجهز اللي بعدها لموعدها.")
        } else {
            ""
        },
        every(l),
        n("repeat"),
    );
    let first = c.e.see(|r| firsts(r, ""));
    if !first.is_empty() {
        let was = kept.text(&k("after"));
        let now = first.iter().position(|x| x.1 == was).map_or(0, |i| i as i32 + 1);
        after_choice(s, l, &cmd(&["after-pick", key]), &first, now);
    }
}
fn after_choice(s: &mut Sheet, l: Lang, id: &str, first: &[First], now: i32) {
    let names = std::iter::once(l.t("Waits for nothing", "ما تنتظر شيء").to_string());
    s.choice(
        id,
        l.t("Begins after", "تبدأ بعد"),
        if now > 0 {
            l.t("It begins by itself once that one is done.", "تبدأ وحدها أول ما تكتمل تلك.")
        } else {
            ""
        },
        names.chain(first.iter().map(|x| x.2.clone())).collect(),
        now,
    )
    .look = "list";
}

// ---- one task ----
/// Its place among the others, said in one line.
pub fn told_of(c: &Ctx, x: &Card) -> Vec<String> {
    let l = c.l;
    let mut out = vec![];
    if let Some(a) = &x.after {
        let a = short(a, 34);
        out.push(say!(l, "Waits for “{a}”", "تنتظر «{a}»"));
    }
    if let Some(at) = x.start.filter(|_| x.lane == "next") {
        out.push(when(l, at));
    }
    if x.rank > 0 && x.lane != "done" {
        out.push(c.t("Before the others", "قبل غيرها"));
    } else if x.rank < 0 && x.lane != "done" {
        out.push(c.t("After the others", "بعد غيرها"));
    }
    if let Some(d) = x.due.filter(|_| x.lane != "done") {
        let d = date(l, d);
        out.push(if x.late {
            say!(l, "Late: it was due {d}", "فات موعدها: {d}")
        } else {
            say!(l, "Due {d}", "موعدها {d}")
        });
    }
    if !x.repeat.is_empty() {
        out.push(often(l, &x.repeat));
    }
    out
}
/// A day without its hour.
fn date(l: Lang, ms: i64) -> String {
    let day = |ms: i64| {
        use chrono::{Local, TimeZone};
        Local.timestamp_millis_opt(ms).earliest().map(|t| t.date_naive())
    };
    let away = day(ms).zip(day(now())).map_or(0, |(a, b)| (a - b).num_days());
    match away {
        0 => l.t("today", "اليوم").into(),
        1 => l.t("tomorrow", "بكرة").into(),
        -1 => l.t("yesterday", "أمس").into(),
        _ => {
            let (s, t) = (when(l, ms), time(l, ms));
            let s = s.replace(&t, "");
            s.trim().trim_end_matches("في").trim().trim_end_matches([',', '،']).trim().into()
        }
    }
}
fn menu_of(c: &Ctx, x: &Card) -> Vec<Act> {
    let l = c.l;
    let of = |a: &str| cmd(&["task-of", &x.room, &x.task, a]);
    let mut m = vec![act(l.t("Open its project", "افتح مشروعها"), cmd(&["room", &x.room])).icon("talk")];
    if x.lane != "done" {
        m.push(act(l.t("Arrange it", "رتّبها"), cmd(&["arrange", &x.room, &x.task])).icon("list"));
        if x.rank < 1 {
            m.push(
                act(l.t("Before the others", "قدّمها على غيرها"), cmd(&["place-rank", &x.room, &x.task, "0"]))
                    .icon("pin"),
            );
        } else {
            m.push(
                act(l.t("As the others", "رجّعها مثل غيرها"), cmd(&["place-rank", &x.room, &x.task, "1"])).icon("back"),
            );
        }
    }
    if x.lane == "now" {
        m.push(act(l.t("Stop it", "أوقفها"), of("stop")).icon("pause"));
    }
    if x.start.is_some() && x.lane == "next" {
        m.push(act(l.t("Begin now", "ابدأها الآن"), of("resume")).icon("play"));
    }
    if x.lane == "done" {
        m.push(act(l.t("Keep it as a template", "احفظها قالباً"), cmd(&["arrange", &x.room, &x.task])).icon("save"));
    }
    m
}
fn one(c: &Ctx, x: &Card) -> One {
    let l = c.l;
    let mut side = told_of(c, x);
    if x.lane == "now" && x.total > 0 {
        let (d, n) = (x.done, x.total);
        side.insert(0, say!(l, "{d} of {n}", "{d} من {n}"));
    }
    if x.lane == "yours" && side.is_empty() && !x.why.is_empty() {
        side.push(short(&c.said(&x.why), 60));
    }
    if x.lane == "done" {
        side.extend(x.ended.map(|t| when(l, t)));
    }
    One {
        id: cmd(&["room", &x.room]),
        title: short(&x.text, 80),
        note: short(&c.called(&x.room, &x.project), 34),
        side: side.join(" · "),
        tone: if x.late && x.lane != "done" { "bad" } else { lane_of(l, x.lane).1 },
        first: x.rank > 0 && x.lane != "done",
        menu: menu_of(c, x),
    }
}
fn lane_of(l: Lang, k: &str) -> (&'static str, &'static str) {
    let (en, ar, tone) = match k {
        "next" => ("Next", "جاية", ""),
        "now" => ("Working", "شغّالة", "on"),
        "yours" => ("Yours", "تنتظرك", "you"),
        _ => ("Done", "خلصت", "good"),
    };
    (l.t(en, ar), tone)
}

// ---- the page ----
fn view_of(c: &Ctx) -> i32 {
    c.prefs.get(VIEW).as_i64().unwrap_or(0) as i32
}
fn matches(c: &Ctx, r: &Value, q: &str, tag: &str) -> bool {
    let words = || {
        let tags = strs(r.l("tags")).join(" ");
        format!("{} {} {} {tags}", c.named(r).0, r.s("title"), r.s("words")).to_lowercase()
    };
    (tag.is_empty() || strs(r.l("tags")).contains(&tag)) && (q.is_empty() || words().contains(q))
}
pub fn projects(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let all = c.k.home.l("rooms");
    let (here, away): (Vec<&Value>, Vec<&Value>) = all.iter().partition(|r| !r.b("archived"));
    let q = s.kept.text(SEARCH).trim().trim_start_matches('#').to_lowercase();
    if all.is_empty() {
        s.empty(
            "claude",
            "wait",
            l.t("No projects yet", "ما عندك مشاريع بعد"),
            l.t("Tell them your idea, even in one line.", "احكِ لهم فكرتك، ولو بسطر واحد."),
            vec![go(l.t("New project", "مشروع جديد"), "start").go().icon("plus")],
        );
    } else {
        s.lead(l.t("All projects", "كل المشاريع"), projects_n(l, here.len()));
        away::stopped(s, c);
        s.field(
            SEARCH,
            "",
            l.t("Search by a project's name or by something you asked in it", "ابحث باسم المشروع أو بشيء طلبته فيه"),
        );
        let view = view_of(c);
        let names = vec![c.t("List", "قائمة"), c.t("Board", "لوحة"), c.t("Timeline", "زمني")];
        s.choice(VIEW, "", "", names, view);
        let mut tags: Vec<&str> = here.iter().flat_map(|r| strs(r.l("tags"))).collect();
        tags.sort_unstable();
        tags.dedup();
        let chosen = s.kept.text(TAG);
        let tag = tags.iter().find(|t| **t == chosen).copied().unwrap_or("");
        if !tags.is_empty() {
            let names = std::iter::once(c.t("All", "الكل")).chain(tags.iter().map(|t| format!("#{t}"))).collect();
            let now = tags.iter().position(|t| *t == tag).map_or(0, |i| i as i32 + 1);
            s.choice("tag-pick", l.t("Tag", "الوسم"), "", names, now).look = "list";
        }
        let shown: Vec<&Value> = here.into_iter().filter(|r| matches(c, r, &q, tag)).collect();
        if shown.is_empty() {
            s.dim(l.t("No project or request by those words.", "لا يوجد مشروع أو طلب بهذه الكلمات."));
        } else if view == 0 {
            shown.iter().for_each(|r| list_row(s, c, r));
        } else {
            let in_it = |x: &Card| shown.iter().any(|r| r.s("id") == x.room);
            let cards: Vec<Card> = c.e.see(|r| r.board()).into_iter().filter(in_it).collect();
            if cards.is_empty() {
                s.gap(8.0);
                s.dim(l.t("Nothing was asked in these projects yet.", "ما فيه طلبات في هذه المشاريع بعد."));
            } else if view == 1 {
                board(s, c, cards);
            } else {
                timeline(s, c, cards);
            }
        }
        if !away.is_empty() {
            let n = away.len();
            s.fold("archive", say!(l, "Archive ({n})", "الأرشيف ({n})"), !q.is_empty(), |s| {
                for r in away.iter().filter(|r| matches(c, r, &q, "")) {
                    s.row("folder", c.named(r).0, "")
                        .act(act(l.t("Bring it back", "رجّعه"), cmd(&["archive", r.s("id"), "off"])))
                        .menu(act(l.t("Open", "افتحه"), cmd(&["room", r.s("id")])));
                }
            });
        }
    }
    if view_of(c) > 0 {
        s.rows.iter_mut().for_each(|r| r.wide = true);
    }
    let frames = c.e.see(|r| r.set.frames.clone());
    if !frames.is_empty() {
        let n = frames.len();
        s.fold("frames", say!(l, "Templates ({n})", "القوالب ({n})"), false, |s| {
            for f in &frames {
                s.row("file", f.name.as_str(), short(&f.text, 90))
                    .act(act(l.t("Begin with it", "ابدأ منه"), cmd(&["frame-begin", &f.id])))
                    .menu(
                        act(
                            l.t("Delete the template", "احذف القالب"),
                            sure_risk(
                                l.t("Delete this template?", "تحذف هذا القالب؟"),
                                &f.name,
                                l.t("Delete it", "احذفه"),
                                &cmd(&["frame-drop", &f.id]),
                            ),
                        )
                        .risk(),
                    );
            }
        });
    }
    let gone = c.k.home.l("removed");
    if !gone.is_empty() {
        let n = gone.len();
        s.fold("bin", say!(l, "Removed ({n})", "المُزالة ({n})"), false, |s| {
            s.dim(l.t("Their files are still on your computer.", "ملفاتها باقية على جهازك."));
            for g in gone.iter().take(40) {
                s.row("folder", g.s("title"), c.when(g.at("at")))
                    .act(act(l.t("Bring it back", "رجّعه"), cmd(&["restore", g.s("id")])));
            }
        });
    }
}
/// What is done with a project as a whole, wherever its menu is.
pub fn project_acts(l: Lang, id: &str, archived: bool) -> Vec<Act> {
    let mut m = vec![
        act(l.t("Its tags", "وسومه"), cmd(&["tags", id])).icon("list"),
        act(
            l.t("A copy to try things in", "نسخة للتجربة"),
            sure(
                l.t("Copy this project to try things in?", "تنسخ المشروع للتجربة؟"),
                l.t(
                    "Its files are copied into a new project. Whatever happens there, this one does not change.",
                    "تنسخ ملفاته في مشروع جديد. مهما صار هناك، هذا ما يتغيّر.",
                ),
                l.t("Copy it", "انسخه"),
                &cmd(&["duplicate", id]),
            ),
        )
        .icon("paste"),
    ];
    if !archived {
        m.push(act(l.t("Archive it", "أرشفه"), cmd(&["archive", id, "on"])).icon("save"));
    }
    m
}
fn list_row(s: &mut Sheet, c: &Ctx, r: &Value) {
    let l = c.l;
    let (word, tone) = standing(l, r);
    let mut note = vec![];
    if r.n("total") > 0.0 {
        let (d, t) = (r.n("done"), tasks(l, r.n("total") as usize));
        note.push(say!(l, "Finished {d} of {t}", "اكتملت {d} من {t}"));
    }
    let who = threads(l, r.l("threads"));
    if !who.is_empty() {
        note.push(who);
    }
    if r.b("need") {
        note.push(c.said(r.s("need")));
    }
    let tags = strs(r.l("tags"));
    if !tags.is_empty() {
        note.push(tags.iter().map(|t| format!("#{t}")).collect::<Vec<_>>().join(" "));
    }
    let name = c.called(r.s("id"), r.s("title"));
    let row = s.row("folder", name.as_str(), note.join(". ")).side(word, tone);
    row.act(go(l.t("Open", "افتحه"), &cmd(&["room", r.s("id")])));
    row.menu(
        act(l.t("New chat of the same project", "شات جديد لنفس المشروع"), cmd(&["again", r.s("id")])).icon("talk"),
    );
    row.menu.extend(project_acts(l, r.s("id"), false));
    row.menu(remove_act(l, r.s("id"), &name).icon("x"));
}
fn board(s: &mut Sheet, c: &Ctx, cards: Vec<Card>) {
    let l = c.l;
    let mut lanes = vec![];
    for k in ["next", "now", "yours", "done"] {
        let mut mine: Vec<&Card> = cards.iter().filter(|x| x.lane == k).collect();
        match k {
            "done" => mine.sort_by_key(|x| std::cmp::Reverse(x.ended)),
            // those with a day come first among equals
            _ => mine.sort_by_key(|x| (-x.rank, x.due.unwrap_or(i64::MAX), x.start.unwrap_or(0))),
        }
        let (name, tone) = lane_of(l, k);
        let open = s.kept.opened(&format!("lane-{k}")).unwrap_or(false);
        let n = mine.len();
        let more = (n > FEW && !open).then(|| {
            let n = n - FEW;
            act(say!(l, "{n} more", "باقي {n}"), cmd(&["fold", &format!("lane-{k}"), "on"]))
        });
        mine.truncate(if open { 200 } else { FEW });
        lanes.push(Lane {
            name: name.into(),
            tone,
            count: n,
            cards: mine.into_iter().map(|x| one(c, x)).collect(),
            more,
        });
    }
    s.add("board").lanes = lanes;
}
fn timeline(s: &mut Sheet, c: &Ctx, cards: Vec<Card>) {
    let (l, now) = (c.l, now());
    let recent = |x: &Card| x.lane != "done" || x.ended.is_some_and(|t| now - t < 14 * DAY);
    let (timed, not): (Vec<Card>, Vec<Card>) =
        cards.into_iter().filter(recent).partition(|x| x.began.is_some() || x.start.is_some() || x.due.is_some());
    // when each begins and ends as far as it is known, and what is only expected
    let ends = |x: &Card| {
        let from = x.began.or(x.start).unwrap_or_else(|| x.due.unwrap_or(now).min(now));
        let sure = match x.lane {
            "done" => x.ended.unwrap_or(from),
            _ if x.began.is_some() => x.held.unwrap_or(now),
            _ => from,
        };
        let maybe =
            if x.lane == "done" || x.held.is_some() { sure } else { x.guess.map_or(sure, |g| sure.max(from + g.high)) };
        (from, sure, maybe)
    };
    if timed.is_empty() {
        s.gap(8.0);
        s.dim(l.t("No task has begun or has a time yet.", "ما فيه مهمة بدأت أو لها موعد بعد."));
    } else {
        let first = timed.iter().map(|x| ends(x).0).min().unwrap_or(now).min(now - DAY / 12);
        let last = timed.iter().map(|x| ends(x).2.max(x.due.unwrap_or(0))).max().unwrap_or(now).max(now + DAY / 6);
        let whole = (last - first) as f32 * 1.04;
        let at = |t: i64| ((t - first) as f32 / whole).clamp(0.0, 1.0);
        let ticks: Vec<(f32, String)> =
            marks(l, first, first + whole as i64).into_iter().map(|t| (at(t.0), t.1)).collect();
        s.add("ticks").ticks.clone_from(&ticks);
        for x in &timed {
            let (from, sure, maybe) = ends(x);
            let o = one(c, x);
            let r = s.add("span");
            (r.key, r.menu, r.tone) = (o.id, o.menu, lane_of(l, x.lane).1);
            (r.from, r.till, r.maybe) = (at(from), at(sure), at(maybe));
            r.share = x.due.map_or(-1.0, at);
            r.now = at(now);
            if x.began.is_none() && x.start.is_none() {
                r.from = -1.0; // only its day is known
            }
            r.ticks.clone_from(&ticks);
            let side = if o.side.is_empty() { lane_of(l, x.lane).0.to_string() } else { o.side };
            r.title(o.title).note(format!("{} · {side}", o.note));
            r.side_tone = if x.late && x.lane != "done" { "bad" } else { "" };
            r.open = x.late && x.lane != "done";
        }
        let due = timed.iter().any(|x| x.due.is_some());
        let guess = timed.iter().any(|x| ends(x).2 > ends(x).1);
        let told = [
            Some(l.t("The blue line is now.", "الخط الأزرق هو الآن.")),
            due.then(|| l.t("The thin mark is when it is due.", "العلامة الرفيعة موعد التسليم.")),
            guess.then(|| {
                l.t(
                    "The pale part is a guess from earlier tasks of the same size.",
                    "الجزء الفاتح تقدير من مهام سابقة بنفس الحجم.",
                )
            }),
        ];
        let told: Vec<&str> = told.into_iter().flatten().collect();
        if !told.is_empty() {
            s.dim(&told.join(" "));
        }
    }
    if !not.is_empty() {
        let n = not.len();
        s.fold("no-time", say!(l, "Without a time ({n})", "بدون وقت ({n})"), true, |s| {
            for x in not.iter().take(60) {
                let o = one(c, x);
                let r = s.row("dot", o.title, o.note).side(o.side, o.tone);
                r.menu = o.menu;
            }
        });
    }
}

/// Round hours or days between two times, no more than five of them, each with its words.
fn marks(l: Lang, from: i64, to: i64) -> Vec<(i64, String)> {
    use chrono::{Local, NaiveTime, TimeZone};
    const HOUR: i64 = DAY / 24;
    let steps =
        [HOUR / 4, HOUR / 2, HOUR, 2 * HOUR, 3 * HOUR, 6 * HOUR, 12 * HOUR, DAY, 2 * DAY, 7 * DAY, 14 * DAY, 30 * DAY];
    let step = steps.into_iter().find(|s| (to - from) / s <= 5).unwrap_or(90 * DAY);
    let midnight = Local
        .timestamp_millis_opt(from)
        .earliest()
        .and_then(|t| Local.from_local_datetime(&t.date_naive().and_time(NaiveTime::MIN)).earliest())
        .map_or(from, |t| t.timestamp_millis());
    let all = (0..).map(|i| midnight + i * step).take_while(|t| *t < to).filter(|t| *t >= from);
    all.map(|t| (t, if step >= DAY { date(l, t) } else { time(l, t) })).collect()
}

// ---- over the page ----
pub fn tags(s: &mut Sheet, c: &Ctx, id: &str) {
    let l = c.l;
    let r = c.k.home.l("rooms").iter().find(|r| r.s("id") == id).cloned().unwrap_or_default();
    s.lead(l.t("The project's tags", "وسوم المشروع"), c.named(&r).0);
    let f = s.field("tags", l.t("Put a comma between them", "افصل بينها بفاصلة"), l.t("café, client", "مقهى، عميل"));
    f.value = strs(r.l("tags")).join(l.t(", ", "، "));
    f.look = "enter";
    f.menu = vec![act("", cmd(&["tags-save", id]))];
    s.acts([act(l.t("Save", "احفظ"), cmd(&["tags-save", id])).go(), act(l.t("Cancel", "إلغاء"), "shut")]);
}
pub fn place(s: &mut Sheet, c: &Ctx, p: &Placing) {
    let l = c.l;
    let found = c.e.see(|r| {
        let t = r.get(&p.room)?.tasks.iter().find(|t| t.id == p.task)?.clone();
        Some((t, r.board().into_iter().find(|x| x.task == p.task)))
    });
    let Some((t, Some(x))) = found else {
        s.lead(l.t("This task is gone", "هذه المهمة لم تعد موجودة"), "");
        return s.acts([act(l.t("Close", "إغلاق"), "shut").go()]);
    };
    let done = x.lane == "done";
    let to = |k: &str| cmd(&[k, &p.room, &p.task]);
    let name = format!("{} · {}", short(&x.text, 70), c.called(&x.room, &x.project));
    s.lead(
        if done {
            l.t("A task that is done", "مهمة خلصت")
        } else {
            l.t("Arrange the task", "رتّب المهمة")
        },
        name,
    );
    if !done {
        let names = vec![c.t("First", "قبل غيرها"), c.t("Normal", "عادية"), c.t("Last", "بعد غيرها")];
        s.choice(&to("place-rank"), l.t("How important", "الأهمية"), "", names, 1 - x.rank);
        let begun = t.began.is_some() || !t.goals.is_empty();
        if !begun {
            let was = t.after.as_ref().map_or("", |a| a.task.as_str());
            let now = p.firsts.iter().position(|f| f.1 == was).map_or(0, |i| i as i32 + 1);
            after_choice(s, l, &to("place-after"), &p.firsts, now);
        }
        let mut due: Vec<String> = DUES.map(|d| l.t(d.0, d.1).to_string()).into();
        let mut at = 0;
        if let Some(d) = x.due {
            due.push(when(l, d));
            at = due.len() as i32 - 1;
        }
        let note = if x.late { l.t("This one is late.", "فات موعدها.") } else { "" };
        s.choice(&to("place-due"), l.t("Due", "موعد التسليم"), note, due, at);
        let now = EVERY.iter().position(|e| *e == x.repeat).unwrap_or(0);
        s.choice(&to("place-repeat"), l.t("How often", "التكرار"), "", every(l), now as i32);
    }
    if t.reqs.is_none() && !done {
        s.area(
            "place-accept",
            l.t("When is it done? One condition a line", "متى تعتبرها خلصت؟ شرط في كل سطر"),
            l.t("It opens on a phone with nothing cut off", "تفتح على الجوال بدون تمرير جانبي"),
            3,
        )
        .value = t.accept.join("\n");
    } else if !t.accept.is_empty() {
        s.head(l.t("Your conditions", "شروطك"));
        for a in &t.accept {
            let ok = t.reqs.iter().flatten().find(|r| r.text == *a).and_then(|r| r.ok);
            s.row(
                match ok {
                    Some(true) => "ok",
                    Some(false) => "bad",
                    None => "ring",
                },
                a.as_str(),
                "",
            );
        }
    }
    match (&x.guess, done) {
        (Some(g), false) => {
            s.dim(&guessed(l, g));
        }
        (None, false) => {
            s.dim(l.t(
                "How long it takes: not available yet. It needs three finished tasks of this size.",
                "المدة المتوقعة: غير متاح. تحتاج ثلاث مهام مكتملة بنفس الحجم.",
            ));
        }
        _ => {}
    }
    s.fold("as-frame", l.t("Keep it as a template", "احفظها قالباً"), done, |s| {
        s.field("frame-name", "", l.t("Its name, as in “A weekly page”", "اسمه، مثل «صفحة أسبوعية»"))
            .act(act(l.t("Keep it", "احفظه"), to("frame-keep")));
        s.dim(l.t(
            "What you asked, its steps and your conditions. Without the files.",
            "نص طلبك وخطواته وشروطك. بدون الملفات.",
        ));
    });
    s.acts([act(l.t("Done", "تم"), to("place-done")).go()]);
}
/// Under the plan: where this task stands among the others.
pub fn line(s: &mut Sheet, c: &Ctx, t: &Value) {
    let l = c.l;
    let Some(x) = c.e.see(|r| r.board()).into_iter().find(|x| x.task == t.s("id")) else { return };
    let mut told = told_of(c, &x);
    if x.lane != "done" {
        told.extend(x.guess.as_ref().map(|g| guessed(l, g)));
    }
    let n = t.l("accept").len();
    if n > 0 {
        told.push(many(
            l,
            n,
            ("condition of yours", "conditions of yours"),
            ("شرط واحد منك", "شرطان منك", "شروط منك", "شرطاً منك"),
        ));
    }
    if x.lane == "done" && told.is_empty() {
        return;
    }
    let title = if told.is_empty() {
        l.t("No order or date", "بدون ترتيب أو موعد").into()
    } else {
        told.join(" · ")
    };
    s.row("clock", title, "").act(act(
        if x.lane == "done" { l.t("Template", "قالب") } else { l.t("Arrange it", "رتّبها") },
        cmd(&["arrange", &x.room, &x.task]),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_due_day_ends_at_its_last_minute_and_none_is_none() {
        assert_eq!(due_at(0), None);
        assert_eq!(due_at(DUES.len()), None);
        let (a, b) = (due_at(1).unwrap(), due_at(2).unwrap());
        assert!(a > now() - 60_000 && a - now() < DAY && ((b - a) - DAY).abs() <= DAY / 24);
        assert_eq!((date(Lang::Ar, a), date(Lang::En, b)), ("اليوم".into(), "tomorrow".into()));
        let (from, hour) = (now(), DAY / 24);
        for long in [hour, 5 * hour, DAY, 3 * DAY, 20 * DAY, 200 * DAY] {
            let n = marks(Lang::Ar, from, from + long).len();
            assert!((1..=6).contains(&n), "{n} marks in {long}");
        }
        let far = due_at(4).unwrap();
        assert!(!date(Lang::Ar, far).contains(':') && !date(Lang::Ar, far).ends_with("في"), "{}", date(Lang::Ar, far));
    }
}
