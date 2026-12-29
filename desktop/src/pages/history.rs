//! Every version of the project's files: the line of time, what going back would do, two versions side by side, and a file two have changed.
use super::*;
use batriq_core::merge::{Part, Take, clashes};
use batriq_engine::history::{Effect, Version};

/// Two versions of a file, and all there are to choose from.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sides {
    pub file: String,
    pub all: Vec<Version>,
    pub a: String,
    pub b: String,
    pub before: Option<PathBuf>,
    pub after: Option<PathBuf>,
    pub diff: Option<String>,
}
fn time_of(v: &Value) -> i64 {
    chrono::DateTime::parse_from_rfc3339(v.str()).map_or(0, |t| t.timestamp_millis())
}
trait Str {
    fn str(&self) -> &str;
}
impl Str for Value {
    fn str(&self) -> &str {
        self.as_str().unwrap_or("")
    }
}
fn files(l: Lang, n: usize) -> String {
    many(l, n, ("file", "files"), ("ملف واحد", "ملفان", "ملفات", "ملفاً"))
}
/// A point's name as he reads it, and what kind it is.
pub fn point_name(l: Lang, kind: &str, name: &str) -> (String, &'static str) {
    let name = batriq_core::words::brief(name, 70);
    match kind {
        "named" => (name, l.t("a point you named", "نقطة سمّيتها أنت")),
        "start" if name.is_empty() => {
            (l.t("The beginning", "البداية").into(), l.t("an automatic point", "نقطة تلقائية"))
        }
        "start" => (say!(l, "Before “{name}”", "قبل «{name}»"), l.t("an automatic point", "نقطة تلقائية")),
        "ship" => (
            say!(l, "Before the hand-over of {name}", "قبل تسليم الإصدار {name}"),
            l.t("an automatic point", "نقطة تلقائية"),
        ),
        "look" => (say!(l, "Before {}", "قبل {}", said(l, &name)), l.t("an automatic point", "نقطة تلقائية")),
        _ => (
            say!(l, "Before going back to “{name}”", "قبل الرجوع إلى «{name}»"),
            l.t("an automatic point", "نقطة تلقائية"),
        ),
    }
}
/// The points and every accepted change, the newest first.
pub fn timeline(s: &mut Sheet, c: &Ctx) {
    let (l, r) = (c.l, c.room());
    s.lead(
        l.t("Timeline", "الخط الزمني"),
        l.t(
            "Every version of the project's files. Going back keeps what is there now first.",
            "كل نسخة من ملفات المشروع. الرجوع يحفظ الحالي أولاً.",
        ),
    );
    s.acts([act(l.t("Save a point now", "احفظ نقطة الآن"), "point-new").icon("pin")]);
    let with = c.ui.with.as_ref().and_then(|id| r.l("points").iter().find(|p| p.s("id") == id));
    if let Some(p) = with {
        let name = point_name(l, p.s("kind"), p.s("name")).0;
        s.row(
            "you",
            say!(l, "Comparing with: {name}", "تقارن بـ: {name}"),
            l.t("Choose the other point below.", "اختر النقطة الثانية من تحت."),
        )
        .act(act(l.t("Cancel", "إلغاء"), "point-with"));
    }
    let mut all: Vec<(i64, bool, &Value)> = r.l("points").iter().map(|p| (time_of(p.at("at")), true, p)).collect();
    // while he looks for the other point, only points can be chosen
    if with.is_none() {
        all.extend(r.l("made").iter().map(|m| (time_of(m.at("at")), false, m)));
    }
    if all.is_empty() {
        s.dim(l.t(
            "Nothing yet. A point is kept by itself before the first change of each task.",
            "ما فيه شيء للحين. تنحفظ نقطة وحدها قبل أول تغيير في كل مهمة.",
        ));
        return;
    }
    // of the same moment the change stands above the point it came after
    all.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
    let row = |s: &mut Sheet, (at, point, x): &(i64, bool, &Value)| {
        if *point {
            let (name, kind) = point_name(l, x.s("kind"), x.s("name"));
            let n = files(l, x.n("files") as usize);
            let id = x.s("id");
            let r = s.row(if x.s("kind") == "named" { "pin" } else { "clock" }, name, format!("{kind} · {n}"));
            r.side(when(l, *at), "");
            match with {
                Some(p) if p.s("id") == id => {}
                Some(p) => {
                    r.act(act(l.t("Compare with this", "قارن بها"), cmd(&["points", p.s("id"), id])).go());
                }
                None => {
                    r.act(act(l.t("Open", "افتح"), cmd(&["point", id])));
                }
            }
        } else {
            let (who, title) = (c.name(x.s("by")), x.s("title"));
            let note = match x.s("by") {
                "user" => c.t("You", "أنت"),
                _ if title.is_empty() || title == x.s("file") => who.into(),
                _ => format!("{who} · {title}"),
            };
            s.row(if is_picture(x.s("file")) { "image" } else { "file" }, x.s("file"), c.said(&note))
                .side(when(l, *at), "")
                .act(act(l.t("Compare", "قارن"), cmd(&["versions", x.s("file")])));
        }
    };
    let (first, rest) = all.split_at(all.len().min(8));
    first.iter().for_each(|x| row(s, x));
    if !rest.is_empty() {
        let n = rest.len();
        s.fold_with("line-more", l.t("Earlier", "الأقدم"), n.to_string(), false, |s| {
            rest.iter().take(150).for_each(|x| row(s, x));
        });
    }
}
fn listed(w: Lang, l: &[String]) -> String {
    let sep = w.t(", ", "، ");
    let all: Vec<&str> = l.iter().take(12).map(String::as_str).collect();
    if l.len() > 12 { format!("{}{sep}… ({})", all.join(sep), l.len()) } else { all.join(sep) }
}
/// What going back to a point does, before he does it.
/// A project that went into one file: what is in it, and what is not.
pub fn parcel(s: &mut Sheet, c: &Ctx, to: &std::path::Path, n: (usize, usize, usize), left: &[String]) {
    let l = c.l;
    s.lead(
        l.t("The project is saved in one file", "انحفظ المشروع في ملف واحد"),
        l.t("Open it in Batriq on another computer from “Your data”.", "افتحه في بطريق على جهاز ثاني من «بياناتك»."),
    );
    let notes = many(l, n.1, ("note", "notes"), ("ذكرى", "ذكرتين", "ذكريات", "ذكرى"));
    let all = files(l, n.0);
    s.row("ok", say!(l, "In it: {all} and {notes}", "فيه: {all} و{notes}"), to.display().to_string());
    s.row(
        "ring",
        l.t("Not in it", "ما هو فيه"),
        l.t(
            "Sign-ins, keys, permissions you gave, the talk, and the timeline.",
            "تسجيلات الدخول، والمفاتيح، والأذونات اللي أعطيتها، والمحادثة، والخط الزمني.",
        ),
    );
    if !left.is_empty() {
        s.row("you", l.t("Left out, they may hold a key", "تركناها، ممكن فيها مفتاح"), listed(l, left));
    }
    if n.2 > 0 {
        s.row(
            "you",
            l.t("The words you hide did not go", "الكلمات اللي تخفيها ما راحت معه"),
            l.t("Write them again there.", "اكتبها هناك من جديد."),
        );
    }
    s.acts([act(l.t("Open the folder", "افتح المجلد"), "parcel-folder").go(), act(l.t("Done", "تم"), "shut")]);
}
/// What goes back, comes back, leaves, and stays.
pub fn effect_rows(s: &mut Sheet, l: Lang, e: &Effect) {
    for (sign, title, files) in [
        ("back", l.t("Changes back", "يرجع مثل ما كان"), &e.back),
        ("plus", l.t("Comes back, it was deleted", "يرجع بعد ما انحذف"), &e.again),
        ("bad", l.t("Leaves the project, kept in the records", "يطلع من المشروع، ونسخته في السجل"), &e.away),
        ("ok", l.t("Yours, added later: stays", "أضفته أنت بعدها: يبقى"), &e.his),
    ] {
        if !files.is_empty() {
            s.row(sign, title, listed(l, files));
        }
    }
}
pub fn point(s: &mut Sheet, c: &Ctx, id: &str, e: &Effect) {
    let (l, r) = (c.l, c.room());
    let Some(p) = r.l("points").iter().find(|p| p.s("id") == id) else {
        s.lead(l.t("This point is gone", "هذه النقطة ما عادت موجودة"), "");
        return s.acts([act(l.t("Done", "تم"), "shut")]);
    };
    let (name, kind) = point_name(l, p.s("kind"), p.s("name"));
    s.lead(name.as_str(), format!("{} · {kind}", when(l, time_of(p.at("at")))));
    let nothing = e.back.is_empty() && e.again.is_empty() && e.away.is_empty();
    if nothing {
        s.row(
            "ok",
            l.t("The files are as they were then", "الملفات مثل ما كانت وقتها"),
            l.t("There is nothing to bring back.", "ما فيه شيء يرجع."),
        );
    } else {
        s.head(l.t("If you go back to it", "إذا رجعت لها"));
    }
    effect_rows(s, l, e);
    let n = files(l, e.same);
    s.dim(&say!(
        l,
        "Stays as it is: {n}. Never in a point: .env and hidden files, node_modules, and files above 20 MB.",
        "يبقى كما هو: {n}. وما تدخل النقاط أبداً: ملفات ‎.env‎ والمخفية، و node_modules، وما زاد عن 20 م.ب."
    ));
    let free = c.idle();
    if !nothing && !free {
        s.row(
            "clock",
            l.t("The team is working now", "الفريق يشتغل الحين"),
            l.t("Going back is open after they finish or you pause them.", "الرجوع ينفتح بعد ما يخلصون أو توقفهم."),
        );
    }
    let mut a = vec![];
    if !nothing && free {
        a.push(act(l.t("Go back to all of it", "ارجع لها كلها"), cmd(&["point-back", id, ""])).go());
    }
    a.push(act(l.t("Start a second project from it", "ابدأ منها مشروعاً ثانياً"), cmd(&["point-branch", id])));
    a.push(act(l.t("Compare with another", "قارنها بنقطة ثانية"), cmd(&["point-with", id])));
    a.push(act(l.t("Close", "إغلاق"), "shut"));
    s.acts(a);
    let one: Vec<&String> = e.back.iter().chain(&e.again).collect();
    if !one.is_empty() {
        s.head(l.t("Or one file", "أو ملفاً واحداً"));
        for f in one.iter().take(40) {
            let row = s.row(if is_picture(f) { "image" } else { "file" }, f.as_str(), "");
            if free {
                row.act(act(l.t("Go back to it", "ارجع له"), cmd(&["point-back", id, f])));
            }
            row.act(act(l.t("Compare", "قارن"), cmd(&["versions", f, id])));
        }
    }
    s.line();
    s.acts([act(l.t("Delete this point", "احذف هذه النقطة"), cmd(&["point-drop", id])).risk()]);
}
/// A name for the point he keeps now.
pub fn new_point(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    s.lead(
        l.t("Save a point now", "احفظ نقطة الآن"),
        l.t(
            "All the project's files as they are at this moment. It stays until you delete it.",
            "كل ملفات المشروع مثل ما هي هاللحظة. تبقى حتى تحذفها أنت.",
        ),
    );
    let f =
        s.field("point-name", l.t("Name", "الاسم"), l.t("Example: before the new colours", "مثال: قبل تغيير الألوان"));
    f.look = "enter";
    f.menu = vec![act("", "point-save")];
    s.acts([act(l.t("Save it", "احفظها"), "point-save").go(), act(l.t("Cancel", "إلغاء"), "shut")]);
}
fn version_name(c: &Ctx, v: &Version) -> (String, String) {
    let l = c.l;
    match v.kind.as_str() {
        "now" => (c.t("As it is now", "النسخة الحالية"), String::new()),
        "made" => {
            let who = v.by.map_or("", |w| c.name(w.id()));
            let why = if v.why.is_empty() { String::new() } else { format!(" · {}", c.said(&v.why)) };
            (say!(l, "From {who}", "من {who}"), format!("{}{why}", c.when(&json!(v.at))))
        }
        k => {
            let (name, kind) = point_name(l, k, &v.why);
            (name, format!("{} · {kind}", c.when(&json!(v.at))))
        }
    }
}
/// Any two versions of a file.
pub fn versions(s: &mut Sheet, c: &Ctx, x: &Sides) {
    let l = c.l;
    let named = |copy: &str| x.all.iter().find(|v| v.copy == copy).map_or(String::new(), |v| version_name(c, v).0);
    let (a, b) = (named(&x.a), named(&x.b));
    let both = say!(l, "{a}, beside: {b}", "{a}، بجانب: {b}");
    s.lead(x.file.as_str(), if x.a == x.b { a.clone() } else { both });
    if x.a == x.b {
        s.dim(l.t(
            "No earlier version differs from it. It changes when they write in it, or you do.",
            "ما فيه نسخة سابقة تختلف عنها. تظهر الفروق إذا كتبوا فيه أو غيّرته أنت.",
        ));
    } else if is_picture(&x.file) {
        let side = |p: &Option<PathBuf>, w: &str| {
            p.as_ref().map(|p| Pic { file: p.clone(), label: w.into(), ..Pic::default() })
        };
        s.add("pics").pics = [side(&x.before, &a), side(&x.after, &b)].into_iter().flatten().collect();
    } else {
        match x.diff.as_deref() {
            Some(d) if !d.is_empty() => {
                crate::md::code_block(s, "diff", d, c.dark);
            }
            _ => {
                s.dim(l.t(
                    "No difference in the text, or it is not a text that can be shown.",
                    "ما فيه فرق في النص، أو أنه ملف ما ينعرض كنص.",
                ));
            }
        }
    }
    s.head(l.t("The versions", "النسخ"));
    let place = |copy: &str| x.all.iter().position(|v| v.copy == copy);
    let (one, two) = (place(&x.a), place(&x.b));
    for (i, v) in x.all.iter().enumerate() {
        let (name, note) = version_name(c, v);
        let r = s.row(if v.kind == "now" { "ok" } else { "clock" }, name, note);
        if Some(i) != one && Some(i) != two {
            r.act(act(l.t("Compare", "قارن"), cmd(&["side-of", "a", &v.copy])));
            r.menu(act(l.t("Put it on the second side", "حطها في الجهة الثانية"), cmd(&["side-of", "b", &v.copy])));
        } else {
            r.side(if Some(i) == one { l.t("first", "الأولى") } else { l.t("second", "الثانية") }, "");
        }
    }
    s.acts([act(l.t("Done", "تم"), "shut").go()]);
}

// ---- two changes to one file ----
fn from_whom(c: &Ctx, x: &Value) -> (String, &'static str) {
    let you = x.s("other") == "user" || x.s("other").is_empty();
    (if you { c.t("you", "أنت") } else { c.name(x.s("other")).into() }, c.name(x.s("by")))
}
pub fn clash_card(s: &mut Sheet, c: &Ctx, x: &Value) {
    let l = c.l;
    let (file, (one, two)) = (x.s("file"), from_whom(c, x));
    s.card("you", |s| {
        s.row(
            "you",
            say!(l, "{file} was changed from two sides", "{file} تغيّر من جهتين"),
            say!(
                l,
                "Changed by {one} and by {two} in the same place. Nothing was written over.",
                "عدّله {one} وعدّله {two} في نفس المكان. ما انكتب فوق أي نسخة."
            ),
        );
        s.acts([
            act(l.t("Look and decide", "شوفه واحسمه"), cmd(&["clash", x.s("id")])).go(),
            act(l.t("Keep the present one whole", "خلّ الموجود كاملاً"), cmd(&["clash-end", x.s("id"), "whole"])),
        ]);
    });
}
/// What he chose for one place, by its number.
pub fn take(kept: &Kept, i: usize) -> Take {
    [Take::Mine, Take::Theirs, Take::Both][kept.text(&format!("take-{i}")).parse::<usize>().unwrap_or(0).min(2)]
}
pub fn clash(s: &mut Sheet, c: &Ctx, id: &str) {
    let (l, r) = (c.l, c.room());
    let Some(x) = r.l("clashes").iter().find(|x| x.s("id") == id) else {
        s.lead(l.t("This is settled", "هذا التعارض انحسم"), "");
        return s.acts([act(l.t("Done", "تم"), "shut")]);
    };
    let (one, two) = from_whom(c, x);
    let file = x.s("file");
    s.lead(
        say!(l, "{file} was changed from two sides", "{file} تغيّر من جهتين"),
        say!(l, "By {one}, and by {two}.", "عدّله {one}، وعدّله {two}."),
    );
    let mine = if x.s("other") == "user" || x.s("other").is_empty() {
        c.t("Mine", "خذ حقي")
    } else {
        say!(l, "{one}'s", "خذ حق {one}")
    };
    let theirs = say!(l, "{two}'s", "خذ حق {two}");
    match c.e.see(|e| e.clash_parts(r.s("id"), id)) {
        Some(parts) => {
            let (n, alone) = (clashes(&parts), parts.iter().filter(|p| matches!(p, Part::One(_))).count());
            let places = many(l, n, ("place", "places"), ("موضع واحد", "موضعان", "مواضع", "موضعاً"));
            s.dim(&if alone == 0 {
                say!(l, "It needs you in {places}.", "يحتاجك: {places}.")
            } else {
                say!(
                    l,
                    "Everything else comes together by itself. It needs you in {places}.",
                    "الباقي ينجمع وحده. يحتاجك: {places}."
                )
            });
            let mut i = 0;
            for p in &parts {
                let Part::Two { mine: a, theirs: b, .. } = p else { continue };
                let nothing = l.t("(deleted)", "(محذوف)");
                let or = |x: &str| if x.trim().is_empty() { nothing.to_string() } else { x.trim_end().to_string() };
                s.say(&one);
                crate::md::code_block(s, "", &or(a), c.dark);
                s.say(two);
                crate::md::code_block(s, "", &or(b), c.dark);
                let now = match take(&s.kept, i) {
                    Take::Mine => 0,
                    Take::Theirs => 1,
                    Take::Both => 2,
                };
                s.choice(
                    &cmd(&["take", &i.to_string()]),
                    "",
                    "",
                    vec![mine.clone(), theirs.clone(), c.t("Keep both", "خلّ الاثنين")],
                    now,
                );
                i += 1;
            }
            s.acts([
                act(l.t("Accept the joined file", "اعتمد الدمج"), cmd(&["clash-end", id, "joined"])).go(),
                act(l.t("Keep the present one whole", "خلّ الموجود كاملاً"), cmd(&["clash-end", id, "whole"])),
                act(l.t("Later", "لاحقاً"), "shut"),
            ]);
        }
        None => {
            let pic = |f: &str, w: &str| c.file(f).map(|p| Pic { file: p, label: w.into(), ..Pic::default() });
            if is_picture(file) {
                s.add("pics").pics = [pic(x.s("mine"), &one), pic(x.s("theirs"), two)].into_iter().flatten().collect();
            }
            s.dim(l.t(
                "This one cannot be joined line by line. Choose one of the two; the other stays in the records.",
                "هذا الملف ما ينجمع سطراً بسطر. اختر وحدة من النسختين، والثانية تبقى في السجل.",
            ));
            s.acts([
                act(mine, cmd(&["clash-end", id, "whole"])).go(),
                act(theirs, cmd(&["clash-end", id, "theirs"])),
                act(l.t("Later", "لاحقاً"), "shut"),
            ]);
        }
    }
}

// ---- the copies of the records ----
const STAY: [u32; 3] = [7, 14, 30];
pub fn stay_at(i: usize) -> u32 {
    STAY.get(i).copied().unwrap_or(7)
}
pub fn size(l: Lang, b: u64) -> String {
    let mb = b as f64 / 1_000_000.0;
    let n = if mb < 0.1 {
        "0.1".into()
    } else if mb < 100.0 {
        format!("{mb:.1}")
    } else {
        format!("{mb:.0}")
    };
    say!(l, "{n} MB", "{n} م.ب")
}
pub fn copies(s: &mut Sheet, c: &Ctx) {
    let (l, h) = (c.l, &c.k.home);
    s.choice(
        "copies-every",
        l.t("A copy by itself", "نسخة تلقائية"),
        l.t("Of the talks, tasks, settings and memory.", "من المحادثات والمهام والإعدادات والذاكرة."),
        vec![c.t("Every day", "كل يوم"), c.t("Every week", "كل أسبوع")],
        i32::from(h.b("weekly")),
    );
    s.line();
    let stay = STAY.iter().position(|n| f64::from(*n) == h.n("copies")).unwrap_or(0);
    s.choice(
        "copies-stay",
        l.t("How many copies stay", "كم نسخة تبقى"),
        l.t("The oldest goes by itself.", "الأقدم ينشال وحده."),
        STAY.map(|n| n.to_string()).into(),
        stay as i32,
    );
    s.line();
    let all = c.e.copies();
    let said = |x: &batriq_runtime::Copy| {
        let tried = c.ui.tried.get(&x.file).map(|t| match t {
            Ok((n, _)) => {
                let what = many(l, *n, ("project", "projects"), ("مشروع واحد", "مشروعان", "مشاريع", "مشروعاً"));
                say!(l, " · opened and read whole: {what}", " · انفتحت وانقرت كاملة: {what}")
            }
            Err(()) => c.t(" · damaged", " · تالفة"),
        });
        format!("{} · {}{}", when(l, x.at), size(l, x.size), tried.unwrap_or_default())
    };
    let deeds = |r: &mut Row, x: &batriq_runtime::Copy| {
        let f = x.file.display().to_string();
        r.act(act(l.t("Try it", "جرّب الاستعادة"), cmd(&["copy-try", &f])));
        r.menu(act(l.t("Go back to it…", "ارجع لها…"), cmd(&["copy-back-ask", &f])));
    };
    match all.first() {
        Some(x) => deeds(s.row("ok", l.t("The last copy", "آخر نسخة"), said(x)), x),
        None => {
            s.row("dot", l.t("No copy yet", "ما فيه نسخة للحين"), "");
        }
    }
    s.acts([act(l.t("Make a copy now", "سوّ نسخة الآن"), "copy-now")]);
    if all.len() > 1 {
        s.fold_with(
            "copies-all",
            l.t("The earlier copies", "النسخ السابقة"),
            (all.len() - 1).to_string(),
            false,
            |s| {
                for x in &all[1..] {
                    deeds(s.row("clock", said(x), ""), x);
                }
            },
        );
    }
    if c.k.room.b("id") {
        s.line();
        let name = c.called(c.k.room.s("id"), c.k.room.s("title"));
        s.fold("kept-size", say!(l, "Kept versions of “{name}”", "النسخ المحفوظة من «{name}»"), false, |s| {
            let used = size(l, c.e.see(|e| e.kept_size(c.k.room.s("id"))));
            s.row(
                "folder",
                say!(l, "They take {used}", "تاخذ {used}"),
                l.t(
                    "Cleaning takes away the automatic points but the last 5. The points you named, and every version a file can go back to, stay.",
                    "التنظيف يشيل النقاط التلقائية إلا آخر 5. النقاط اللي سمّيتها تبقى، ومعها كل نسخة يرجع لها ملف.",
                ),
            )
            .act(act(l.t("Clean the old ones", "نظّف القديم"), "clean-old"));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_kind_of_point_has_a_name_in_both() {
        assert_eq!(point_name(Lang::En, "named", "colours").0, "colours");
        assert_eq!(point_name(Lang::Ar, "start", "").0, "البداية");
        assert_eq!(point_name(Lang::En, "start", "a page").0, "Before “a page”");
        assert_eq!(point_name(Lang::Ar, "back", "ألوان").0, "قبل الرجوع إلى «ألوان»");
        assert_eq!(size(Lang::En, 2_400_000), "2.4 MB");
        assert_eq!((stay_at(1), stay_at(9)), (14, 7));
    }
}
