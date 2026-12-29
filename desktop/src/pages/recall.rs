//! What the team remembers and finds: notes with their source and date, two that disagree, a search over everything, what he keeps from
//! them, and which file leans on which.
use super::*;
use crate::pages::home::notes;
use crate::pages::result::hint_row;
use batriq_core::memory::Note;
use batriq_core::mind::{Map, Touched, touched};
use batriq_engine::{Against, Fate, Found, Source};
use std::collections::HashMap;

pub const FIND: &str = "mem-find";
pub const SCOPE: &str = "mem-scope";
/// Whose notes a list is, in words.
fn whose(c: &Ctx, projects: &[(String, String)], key: &str) -> String {
    if key.is_empty() {
        return c.t("All your projects", "كل مشاريعك");
    }
    if let Some(m) = batriq_core::memory::of_member(key) {
        let m = m.name();
        return say!(c.l, "{m} only", "{m} وحده");
    }
    projects.iter().find(|p| p.0 == key).map_or(String::new(), |p| c.called(&p.1, ""))
}
fn day(c: &Ctx, at: &str) -> String {
    if at.is_empty() { String::new() } else { c.when(&Value::from(at)) }
}
fn joined(l: &[String]) -> String {
    l.iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" · ")
}
/// Where a note comes from, and since when.
pub fn origin(c: &Ctx, id: &str) -> String {
    let f = c.e.see(|r| r.facts(id));
    let from = match f.from.as_str() {
        "team" => c.t("They suggested it, you agreed", "اقترحوها ووافقت"),
        "file" => c.t("From a file you brought", "من ملف استوردته"),
        "you" => c.t("You wrote it", "كتبتها أنت"),
        // from before the app kept this
        _ => c.t("Its date was not kept", "تاريخها غير محفوظ"),
    };
    joined(&[from, day(c, &f.at)])
}
fn disagree(s: &mut Sheet, c: &Ctx, projects: &[(String, String)], x: &Against) {
    let l = c.l;
    s.card("you", |s| {
        s.head(l.t("These two disagree. Which one is right?", "هاتان متعارضتان. أيهم الصحيح؟"));
        for (one, other) in [(&x.a, &x.b), (&x.b, &x.a)] {
            let note = joined(&[whose(c, projects, &one.0), origin(c, &one.1.id)]);
            let key = if other.0.is_empty() { "all" } else { &other.0 };
            s.row("dot", one.1.text.as_str(), note)
                .act(act(l.t("Keep this", "خلّ هذي"), cmd(&["note-keep", key, &other.1.id])));
        }
        s.acts([act(l.t("Both are right", "الاثنتان صحيحتان"), cmd(&["note-both", &x.a.1.id, &x.b.1.id]))]);
    });
}
/// Why a note should be looked at again, in words.
pub fn stale(c: &Ctx, key: &str, n: &Note) -> Option<String> {
    let x = c.e.see(|r| r.stale(key, n))?;
    Some(if let Some(f) = x.gone.first() {
        say!(c.l, "{f} is not in the project any more. Still true?", "{f} ما عاد موجود في المشروع. ما زالت صحيحة؟")
    } else {
        let m = x.days / 30;
        say!(c.l, "From {m} months ago. Still true?", "من {m} شهور. ما زالت صحيحة؟")
    })
}
fn result(s: &mut Sheet, c: &Ctx, projects: &[(String, String)], f: &Found) {
    let l = c.l;
    let place = whose(c, projects, &f.key);
    let near = if f.near { c.t("close in meaning", "قريب في المعنى") } else { String::new() };
    let at = day(c, &f.at);
    match f.from {
        Source::File => {
            let (file, line) = (&f.file, f.line);
            let title = if line > 0 { say!(l, "{file}, line {line}", "{file}، سطر {line}") } else { file.clone() };
            let note = joined(&[f.text.clone(), place, at, near]);
            s.row("file", title, note)
                .act(act(l.t("Open", "افتحه"), cmd(&["found-open", &f.room, &format!("output/{file}")])));
        }
        from => {
            let by = f.by.map_or("", |b| if b == batriq_core::model::Who::User { l.t("you", "أنت") } else { b.name() });
            let (icon, kind) = match from {
                Source::Note => ("dot", c.t("A note", "ملاحظة")),
                Source::Decision => ("ok", c.t("A decision", "قرار")),
                Source::Problem => ("bad", c.t("An earlier error", "خطأ سابق")),
                _ => ("talk", say!(l, "Said in the talk by {by}", "من المحادثة، قالها {by}")),
            };
            let more = match (from, f.more.as_str()) {
                (_, "") => String::new(),
                (Source::Problem, m) => say!(l, "repaired: {m}", "الحل: {m}"),
                (_, m) => say!(l, "because {m}", "السبب: {m}"),
            };
            let row = s.row(icon, f.text.as_str(), joined(&[kind, place, at, near, more]));
            if !f.room.is_empty() {
                row.act(act(l.t("Its project", "مشروعها"), cmd(&["room", &f.room])));
            }
        }
    }
}
fn search(s: &mut Sheet, c: &Ctx, projects: &[(String, String)]) -> bool {
    let l = c.l;
    s.field(
        FIND,
        "",
        l.t(
            "Search notes, decisions, talks and project files",
            "ابحث في الملاحظات والقرارات والمحادثات وملفات المشاريع",
        ),
    );
    let ask = s.kept.text(FIND);
    if ask.trim().chars().count() < 2 {
        return false;
    }
    let scope = s.kept.text(SCOPE);
    let at = projects.iter().position(|p| p.0 == scope);
    if projects.len() > 1 {
        let names = std::iter::once(c.t("Everywhere", "كل مكان")).chain(projects.iter().map(|p| c.called(&p.1, "")));
        s.choice("mem-scope-pick", l.t("Where", "أين"), "", names.collect(), at.map_or(0, |i| i as i32 + 1)).look =
            "list";
    }
    let found = c.e.see(|r| r.seek(&ask, at.map(|i| projects[i].0.as_str())));
    if found.is_empty() {
        s.say(l.t(
            "Nothing found. Files you keep from them, and projects whose file search is off, are not searched.",
            "ما لقينا شيئاً. الملفات الممنوعة من القراءة، والمشاريع اللي بحث ملفاتها موقوف، ما تدخل في البحث.",
        ));
    } else {
        let n = found.len();
        s.head(many(l, n, ("result", "results"), ("نتيجة واحدة", "نتيجتان", "نتائج", "نتيجة")));
    }
    for f in &found {
        result(s, c, projects, f);
    }
    true
}
/// What a file of notes would bring, before anything of it is kept.
fn coming(s: &mut Sheet, c: &Ctx, paper: &str) {
    let l = c.l;
    let all = match c.e.see(|r| r.notes_coming(paper)) {
        Ok(l) => l,
        Err(e) => {
            s.card("you", |s| {
                s.say(&c.said(&e.text));
                s.acts([act(l.t("Close", "أغلق"), "notes-off")]);
            });
            return;
        }
    };
    s.card("", |s| {
        let fresh = all.iter().filter(|x| matches!(x.fate, Fate::New | Fate::Against(_))).count();
        s.head(if fresh == 0 {
            c.t("Nothing new in this file", "ما فيه شيء جديد في هذا الملف")
        } else {
            let n = many(l, fresh, ("note", "notes"), ("ملاحظة واحدة", "ملاحظتين", "ملاحظات", "ملاحظة"));
            say!(l, "Add {n}?", "نضيف {n}؟")
        });
        for x in all.iter().take(60) {
            let (icon, note) = match &x.fate {
                Fate::New => ("plus", c.t("New", "جديدة")),
                Fate::Against(t) => ("you", say!(l, "Yours says: {t}", "عندك ملاحظة تقول: {t}")),
                Fate::Same => ("ok", c.t("You already have it", "موجودة عندك")),
                Fate::Secret => {
                    ("no", c.t("Left out: it looks like a password or a key", "لن تُضاف: تشبه كلمة سر أو مفتاحاً"))
                }
                Fate::Homeless => {
                    let p = x.key.as_deref().unwrap_or("");
                    ("no", say!(l, "Left out: you have no project named “{p}”", "لن تُضاف: ما عندك مشروع اسمه «{p}»"))
                }
                Fate::Full => ("no", c.t("Left out: that list is full", "لن تُضاف: القائمة ممتلئة")),
            };
            s.row(icon, x.text.as_str(), note);
        }
        let mut a = vec![];
        if fresh > 0 {
            a.push(act(l.t("Add them", "أضفها"), "notes-bring").go());
        }
        a.push(act(l.t("Cancel", "إلغاء"), "notes-off"));
        s.acts(a);
    });
}
pub fn page(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let m = c.e.see(|r| r.recall());
    let projects: Vec<(String, String)> = m.projects.iter().map(|p| (p.0.clone(), p.1.clone())).collect();
    let bare = m.prefs.is_empty() && m.hints.is_empty() && m.projects.iter().all(|p| p.2.is_empty());
    if bare && m.members.iter().all(|x| x.1.is_empty()) {
        s.empty(
            "gemini",
            "idle",
            l.t("They remember nothing yet", "ما يتذكرون شيئاً بعد"),
            l.t(
                "Write a preference once, and they keep to it in all your projects.",
                "اكتب تفضيلاً مرة وحدة، ويلتزمون به في كل مشاريعك.",
            ),
            vec![],
        );
    } else {
        s.lead(l.t("Memory", "الذاكرة"), l.t("Write it once, and they keep to it in every task. If a new request says otherwise, the request comes first.", "اكتبها مرة، ويلتزمون بها في كل مهمة. وإن خالفها طلبك الجديد، فالطلب هو الأهم."));
    }
    if !projects.is_empty() && search(s, c, &projects) {
        return;
    }
    if let Some(p) = &c.ui.notes_in {
        coming(s, c, p);
    }
    for x in c.e.see(|r| r.against()).iter().take(5) {
        disagree(s, c, &projects, x);
    }
    if !m.hints.is_empty() {
        s.card("", |s| {
            s.head(l.t("Remember this for next time?", "نتذكر هذا للمرات الجاية؟"));
            for (room, title, h) in &m.hints {
                hint_row(s, c, &serde_json::to_value(h).unwrap_or_default(), room, &c.called(room, title));
            }
        });
    }
    s.head(l.t("For all your projects", "لكل مشاريعك"));
    notes(s, c, &m.prefs, "", l.t("Example: keep the texts short", "مثال: خلّوا النصوص قصيرة"));
    let hint = l.t("Something about this project", "شيء يخص هذا المشروع");
    let (with, without): (Vec<_>, Vec<_>) = m.projects.iter().partition(|p| !p.2.is_empty());
    for (key, room, items) in with {
        s.head(c.called(room, ""));
        notes(s, c, items, key, hint);
    }
    if !without.is_empty() {
        s.fold("mem-projects", l.t("For one project", "لمشروع واحد"), false, |s| {
            for (key, room, items) in without {
                s.head(c.called(room, ""));
                notes(s, c, items, key, hint);
            }
        });
    }
    let any = m.members.iter().any(|x| !x.1.is_empty());
    s.fold("mem-members", l.t("For one member", "لعضو واحد"), any, |s| {
        for (who, items) in &m.members {
            s.head(who.name());
            notes(
                s,
                c,
                items,
                &format!("@{}", who.id()),
                l.t("Something only this member is told", "شيء يوصل لهذا العضو وحده"),
            );
        }
    });
    s.gap(10.0);
    let mut a = vec![];
    if !bare || any {
        a.push(act(l.t("Save the memory to a file…", "احفظ الذاكرة في ملف…"), "notes-out").icon("save"));
    }
    a.push(act(l.t("Bring a memory in…", "استورد ذاكرة…"), "notes-in").icon("file"));
    s.acts(a);
    s.dim(l.t(
        "Kept on this computer, and given to the members with each task. Do not write passwords in it.",
        "محفوظة على جهازك، وتوصل للأعضاء مع كل مهمة. لا تكتب فيها كلمات سر.",
    ));
}

// ---- what he keeps from them ----
pub fn kept(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let k = c.e.see(|r| r.kept_of(&c.ui.room));
    let any = !k.places.is_empty() || !k.words.is_empty();
    s.fold("keep-from", l.t("Not to be read", "ممنوع قراءته"), any, |s| {
        s.dim(l.t(
            "It reaches no member and no search. Whoever works in the folder himself gets a copy without these files. A word is hidden in what is sent, but whoever opens a file himself sees it there.",
            "ما يوصل لأي عضو ولا يدخل في البحث. ومن يشتغل في المجلد بنفسه ياخذ نسخة بلا هذه الملفات. أما الكلمة فتنحجب من الرسائل، ومن يفتح الملف بنفسه يشوفها فيه.",
        ));
        for (p, n) in &k.places {
            let note = if *n == 0 {
                c.t("Nothing there by this name now", "ما فيه شيء بهذا الاسم الآن")
            } else {
                files_n(l, *n)
            };
            s.row("no", p.as_str(), note).act(act(l.t("Allow it", "ارفعه"), cmd(&["keep-drop", "place", p])));
        }
        for w in &k.words {
            s.row("no", w.as_str(), l.t("A sign goes in its place, and it comes back in your files", "يوصل مكانها رمز، وترجع في ملفاتك"))
                .act(act(l.t("Allow it", "ارفعه"), cmd(&["keep-drop", "word", w])));
        }
        s.field("keep-place", "", l.t("A file or a folder, like contracts/", "ملف أو مجلد، مثل contracts/"))
            .act(act(l.t("Keep it", "امنعه"), cmd(&["keep-add", "place"])));
        s.field("keep-word", "", l.t("A word or a name, like the client’s", "كلمة أو اسم، مثل اسم العميل"))
            .act(act(l.t("Hide it", "احجبها"), cmd(&["keep-add", "word"])));
    });
    if !k.can {
        s.row(
            "find",
            l.t("Searching the project's files is not available", "البحث في ملفات المشروع غير متاح"),
            l.t("Its index could not be opened. Everything else works.", "ما قدرنا نفتح فهرسه. وكل شيء غيره يشتغل."),
        );
    } else if k.on {
        let when = batriq_core::when::iso(k.at);
        let mut note = vec![c.t("On your computer alone", "على جهازك وحده")];
        if k.at > 0 {
            let at = day(c, &when);
            note.push(say!(l, "read {at}", "آخر قراءة {at}"));
        }
        if k.out > 0 {
            let n = k.out;
            note.push(say!(l, "{n} left out", "مستثنى {n}"));
        }
        let n = files_n(l, k.files);
        s.row("find", say!(l, "Searchable: {n} of the project", "يدخل في البحث: {n} من المشروع"), joined(&note))
            .act(act(l.t("Turn off", "أوقفه"), cmd(&["index-use", "off"])));
    } else {
        s.row(
            "find",
            l.t("Searching the project's files is off", "البحث في ملفات المشروع موقوف"),
            l.t(
                "Its index was erased. The members get only the files a task names.",
                "انمسح فهرسه. ويوصل للأعضاء ما تذكره المهمة من الملفات فقط.",
            ),
        )
        .act(act(l.t("Turn on", "شغّله"), cmd(&["index-use", "on"])));
    }
}

// ---- which file leans on which ----
fn some(l: Lang, all: &[String]) -> String {
    let more = all.len().saturating_sub(3);
    let first = all.iter().take(3).map(String::as_str).collect::<Vec<_>>().join(l.t(", ", "، "));
    if more == 0 { first } else { say!(l, "{first} and {more} more", "{first} و{more} غيرها") }
}
fn reached(s: &mut Sheet, c: &Ctx, l: &[Touched]) {
    for x in l.iter().take(20) {
        let via = &x.via;
        let note = if x.far == 1 {
            say!(c.l, "Uses {via}", "يستخدم {via}")
        } else {
            say!(c.l, "Reached through {via}", "يوصله الأثر عن طريق {via}")
        };
        s.row("file", x.file.as_str(), note);
    }
    if l.len() > 20 {
        let n = l.len() - 20;
        s.dim(&say!(c.l, "and {n} more", "و{n} غيرها"));
    }
}
pub fn map(s: &mut Sheet, c: &Ctx, uses: &Map) {
    let l = c.l;
    s.lead(
        l.t("Map", "الخريطة"),
        l.t(
            "Which file uses which. Open one to see what a change to it would reach.",
            "أي ملف يستخدم أي ملف. افتح واحداً وشوف وين يوصل أثر تعديله.",
        ),
    );
    let mut by: HashMap<&str, Vec<String>> = HashMap::new();
    for (f, l) in uses {
        l.iter().for_each(|u| by.entry(u).or_default().push(f.clone()));
    }
    let mut tied: Vec<(&String, &Vec<String>, Vec<Touched>)> = uses
        .iter()
        .filter(|(f, l)| !l.is_empty() || by.contains_key(f.as_str()))
        .map(|(f, l)| (f, l, touched(uses, std::slice::from_ref(f))))
        .collect();
    tied.sort_by_key(|x| std::cmp::Reverse(x.2.len()));
    if tied.is_empty() {
        s.say(l.t("No file here uses another.", "ما فيه ملف هنا يستخدم ملفاً ثانياً."));
    }
    let alone = uses.len() - tied.len();
    for (f, its, to) in tied.iter().take(60) {
        let mut note = vec![];
        if let Some(u) = by.get(f.as_str()) {
            let u = some(l, u);
            note.push(say!(l, "used by {u}", "يستخدمه {u}"));
        }
        if !its.is_empty() {
            let u = some(l, its);
            note.push(say!(l, "uses {u}", "يستخدم {u}"));
        }
        s.fold_with(&format!("map-{f}"), f.as_str(), joined(&note), false, |s| {
            if to.is_empty() {
                s.dim(l.t("A change to it reaches no other file.", "تعديله ما يوصل لملف غيره."));
            } else {
                let n = files_n(l, to.len());
                s.head(say!(l, "A change to it reaches {n}", "تعديله يوصل إلى {n}"));
                reached(s, c, to);
            }
        });
    }
    if tied.len() > 60 {
        let n = tied.len() - 60;
        s.dim(&say!(l, "and {n} more that reach less", "و{n} غيرها أثرها أقل"));
    }
    if alone > 0 && !tied.is_empty() {
        let n = files_n(l, alone);
        s.dim(&say!(
            l,
            "{n} tied to nothing. The map reads what is written in the files, not what a program builds as it runs.",
            "{n} بلا ارتباط. الخريطة تقرأ المكتوب في الملفات، لا ما يركّبه البرنامج وقت التشغيل."
        ));
    }
}
/// What this plan would reach beyond the files it changes.
pub fn reach(s: &mut Sheet, c: &Ctx, t: &Value) {
    if t.s("status") == "done" {
        return;
    }
    let uses = c.e.see(|r| r.uses(&c.ui.room));
    let own: Vec<String> =
        t.l("goals").iter().map(|g| g.s("file").to_string()).filter(|f| uses.contains_key(f)).collect();
    let to = touched(&uses, &own);
    if to.is_empty() {
        return;
    }
    let l = c.l;
    let n = files_n(l, to.len());
    let title = say!(l, "The change reaches {n} more", "الأثر يوصل إلى {n} غيرها");
    s.fold(&format!("reach-{}", t.s("id")), title, false, |s| {
        s.dim(l.t(
            "Not in the plan, but they use what it changes. The members are told of them.",
            "ليست في الخطة، لكنها تستخدم ما يتغيّر فيها. والأعضاء عندهم خبر بها.",
        ));
        reached(s, c, &to);
    });
}
