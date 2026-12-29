//! The list beside the picture in the studio: his notes, the page's colours, what a check found, the versions, the reference, and the first plan.
use super::*;
use crate::rows::Pic;
use batriq_core::easel::{Board, KINDS, Note, SIZES};
use batriq_core::words::{moment, when};
use batriq_system::trial::Part;

/// The list of what is on the page goes this far.
const ITEMS: usize = 80;

fn st(l: &[&str]) -> String {
    let mut v = vec!["st"];
    v.extend(l);
    cmd(&v)
}
fn on_name(l: Lang, on: &str) -> &'static str {
    match on {
        "phone" => l.t("phone", "الجوال"),
        "tablet" => l.t("tablet", "التابلت"),
        _ => l.t("computer", "الكمبيوتر"),
    }
}
fn at(l: Lang, s: &str) -> String {
    moment(&json!(s)).map_or(String::new(), |t| when(l, t))
}
/// What it is, in words; its name in the page comes after it.
pub fn thing(l: Lang, tag: &str, text: &str) -> String {
    let kind = match tag.split(['.', '#']).next().unwrap_or("") {
        "button" | "summary" => l.t("Button", "زر"),
        "a" => l.t("Link", "رابط"),
        "img" | "svg" | "picture" | "video" | "canvas" => l.t("Picture", "صورة"),
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => l.t("Title", "عنوان"),
        "input" | "select" | "textarea" => l.t("Field", "خانة"),
        "p" | "span" | "label" | "li" | "b" | "strong" | "small" | "em" => l.t("Words", "نص"),
        "nav" => l.t("Menu", "قائمة"),
        "header" => l.t("Top of the page", "رأس الصفحة"),
        "footer" => l.t("End of the page", "ذيل الصفحة"),
        "body" | "html" | "main" => l.t("The page", "الصفحة"),
        _ => l.t("Section", "قسم"),
    };
    let t: String = text.chars().take(38).collect();
    if t.trim().is_empty() {
        kind.into()
    } else {
        say!(l, "{kind} “\u{2068}{}\u{2069}”", "{kind} «{}»", t.trim())
    }
}
fn ltr(s: &str) -> String {
    format!("\u{2066}{s}\u{2069}")
}
fn facts(l: Lang, p: &Part) -> String {
    let mut t = vec![ltr(&p.tag), ltr(&format!("{:.0}×{:.0}", p.w, p.h))];
    if let Some(r) = p.ratio.filter(|_| !p.text.is_empty()) {
        t.push(say!(l, "contrast {r:.1}", "التباين {r:.1}"));
    }
    t.join(" · ")
}
fn board(c: &Ctx) -> Board {
    c.e.see(|r| r.easel(&c.stage.room))
}

pub fn page(s: &mut Sheet, c: &Ctx) {
    let b = board(c);
    match c.stage.part {
        0 => notes(s, c, &b),
        1 => identity(s, c),
        2 => check(s, c),
        3 => versions(s, c, &b),
        4 => reference(s, c, &b),
        _ => plan(s, c, &b),
    }
}
/// What is under the list and always in sight.
pub fn foot(c: &Ctx) -> Vec<Act> {
    let (x, l, b) = (&c.stage, c.l, board(c));
    if x.sending {
        return vec![act(l.t("Being prepared…", "يتجهز…"), st(&["wait"])).icon("clock")];
    }
    match x.part {
        0 => {
            let n = b.notes.iter().filter(|n| n.task.is_none()).count();
            if n == 0 || x.views.is_empty() {
                return vec![];
            }
            let what = many(l, n, ("note", "notes"), ("الملاحظة", "الملاحظتين", "ملاحظات", "ملاحظة"));
            vec![
                act(say!(l, "Send {what} to them", "نفّذوا {what}"), st(&["send"])).go(),
                act(l.t("As three ways to choose from", "ثلاثة بدائل أختار منها"), st(&["send-race"])),
            ]
        }
        2 if x.view().is_some_and(|v| !v.faults.is_empty()) => {
            vec![act(l.t("Turn all into notes", "حوّلها كلها ملاحظات"), st(&["fix-all"])).go()]
        }
        3 if x.live => vec![act(l.t("Keep it as it is now", "احفظ الوضع الحالي"), st(&["keep"])).go()],
        4 if b.model.is_some() && x.way == 0 && x.not != crate::studio::Not::Command => {
            vec![
                act(l.t("Make the page like it", "خلّوا الصفحة مثله"), st(&["model-ask"])).go(),
                act(l.t("As three ways to choose from", "ثلاثة بدائل أختار منها"), st(&["model-race"])),
            ]
        }
        5 if !b.plan.is_empty() => vec![
            act(l.t("Build on it", "ابنوا عليه"), st(&["plan-send"])).go(),
            act(l.t("As three ways to choose from", "ثلاثة بدائل أختار منها"), st(&["plan-race"])),
        ],
        _ => vec![],
    }
}
fn notes(s: &mut Sheet, c: &Ctx, b: &Board) {
    let (x, l) = (&c.stage, c.l);
    if x.old.is_some() {
        s.dim(l.t(
            "This is a kept picture. Notes are written on the page as it is now.",
            "هذي لقطة محفوظة. الملاحظات تنكتب على الصفحة الحية.",
        ));
        s.acts([act(l.t("Back to the page now", "ارجع للصفحة الحية"), st(&["now"])).go()]);
        s.gap(8.0);
    } else if x.picked.is_some() || !x.line.is_empty() {
        chosen(s, c);
    } else if !x.views.is_empty() {
        s.dim(match x.tool {
            1 => l.t("Drag a thing of the page to where you want it.", "اسحب أي شيء في الصفحة للمكان اللي تبيه."),
            2 => l.t("Draw around a place, then write what you want there.", "ارسم حول المكان، واكتب وش تبي فيه."),
            3 => l.t("Press an exact point and write about it.", "اضغط نقطة محددة واكتب عنها."),
            _ => l.t(
                "Press a thing of the page and write what you want of it. Press again for what is around it.",
                "اضغط أي شيء في الصفحة واكتب وش تبي فيه. وضغطة ثانية تختار اللي حوله.",
            ),
        });
    }
    let open: Vec<&Note> = b.notes.iter().filter(|n| n.task.is_none()).collect();
    for n in &open {
        let same = n.page == x.page;
        let i = if same {
            b.notes
                .iter()
                .filter(|m| m.task.is_none() && m.on == n.on && m.page == n.page)
                .position(|m| m.id == n.id)
                .unwrap_or(0)
                + 1
        } else {
            0
        };
        note_row(s, l, n, if same { i.to_string() } else { ltr(&n.page) });
    }
    let sent: Vec<(&Note, &str)> =
        c.e.see(|r| b.notes.iter().rev().filter(|n| n.task.is_some()).map(|n| (n, r.note_state(&x.room, n))).collect());
    if !sent.is_empty() {
        s.head(l.t("Sent", "اللي أرسلتها"));
        for (n, state) in &sent {
            let (sign, word, tone) = match *state {
                "done" => ("ok", l.t("Done", "تمت"), "good"),
                "with" => ("clock", l.t("With them", "عندهم"), "on"),
                _ => ("bad", l.t("Not finished", "ما كملت"), "bad"),
            };
            let r = s.row(sign, note_title(l, n), place_of(l, n)).side(word, tone);
            r.menu = vec![
                act(l.t("Add it again", "أضفها من جديد"), st(&["note-again", &n.id])).icon("back"),
                act(l.t("Remove it from here", "شلها من هنا"), st(&["note-drop", &n.id])).icon("wipe"),
            ];
        }
        let mut acts = vec![];
        if !x.with.is_empty()
            && x.with != "model"
            && sent.iter().any(|n| n.1 == "done")
            && b.versions.iter().any(|v| v.id == x.with)
        {
            acts.push(act(l.t("Compare with before", "قارن بالوضع السابق"), st(&["with", &x.with])).go());
        }
        if sent.iter().any(|n| n.1 != "with") {
            acts.push(act(l.t("Clear the finished ones", "نظّف المنتهية"), st(&["notes-clean"])));
        }
        s.acts(acts);
    }
    if let (Some(v), None) = (x.view(), &x.old) {
        s.fold("st-items", l.t("What is on the page", "وش في الصفحة"), false, |s| {
            for (i, p) in
                v.items.iter().enumerate().filter(|(_, p)| !p.text.is_empty() || p.image || p.press).take(ITEMS)
            {
                let r = s.add("part").title(thing(l, &p.tag, &p.text)).note(facts(l, p));
                (r.key, r.icon) = (
                    st(&["pick", &i.to_string()]),
                    if p.image {
                        "image"
                    } else if p.press {
                        "dot"
                    } else {
                        "file"
                    },
                );
            }
        });
    }
}
fn note_title(l: Lang, n: &Note) -> String {
    match &*n.kind {
        _ if !n.text.trim().is_empty() && n.kind != "part" => n.text.clone(),
        "part" => say!(l, "Put “{}” here", "أضف «{}» هنا", n.text),
        "move" => l.t("Move it", "انقله").into(),
        _ => l.t("Look at this place", "انتبهوا لهذا المكان").into(),
    }
}
fn place_of(l: Lang, n: &Note) -> String {
    let p = n.place.clone().unwrap_or_default();
    let mut t = thing(l, &p.tag, &p.text);
    if let Some(to) = &n.to {
        t += &if to.tag.is_empty() {
            l.t(" → an empty place", " ← مكان فاضي").to_string()
        } else {
            say!(l, " → {}", " ← {}", thing(l, &to.tag, &to.text))
        };
    }
    format!("{t} · {}", on_name(l, &n.on))
}
fn note_row(s: &mut Sheet, l: Lang, n: &Note, number: String) {
    let title = if number.starts_with(|c: char| c.is_ascii_digit()) {
        format!("{number}. {}", note_title(l, n))
    } else {
        note_title(l, n)
    };
    let r = s.row(if n.kind == "fix" { "find" } else { "pin" }, title, place_of(l, n));
    if !number.starts_with(|c: char| c.is_ascii_digit()) {
        r.side = number;
    }
    r.menu = vec![
        act(l.t("Show it on the page", "أظهرها في الصفحة"), st(&["note-show", &n.id])).icon("eye"),
        act(l.t("Remove", "احذفها"), st(&["note-drop", &n.id])).icon("wipe"),
    ];
}
fn chosen(s: &mut Sheet, c: &Ctx) {
    let (x, l) = (&c.stage, c.l);
    s.card("", |s| {
        match &x.picked {
            Some(p) if x.tool == 3 => s.row(
                "pin",
                l.t("This point", "هذي النقطة"),
                if p.tag.is_empty() { String::new() } else { say!(l, "in {}", "في {}", thing(l, &p.tag, &p.text)) },
            ),
            Some(p) => s.row("pin", thing(l, &p.tag, &p.text), facts(l, p)),
            None => s.row("pen", l.t("What you drew", "اللي رسمته"), ""),
        };
        if let Some(t) = &x.to {
            s.dim(&if t.tag.is_empty() {
                l.t("It goes to an empty place.", "بينتقل لمكان فاضي.").to_string()
            } else {
                say!(l, "It goes to where {} is.", "بينتقل مكان {}.", thing(l, &t.tag, &t.text))
            });
        }
        s.area(
            "st-note",
            if x.to.is_some() {
                l.t("A word about it, if you like", "كلمة عنه إذا حبيت")
            } else {
                l.t("What do you want here?", "وش تبي هنا؟")
            },
            l.t("Bigger, and green", "أكبر، ولونه أخضر"),
            3,
        );
        s.acts([
            act(l.t("Add the note", "أضف الملاحظة"), st(&["add"])).go(),
            act(l.t("Cancel", "ألغ"), st(&["unpick"])),
        ]);
        if let Some(p) = x.picked.as_ref().filter(|p| !p.path.is_empty() && x.to.is_none()) {
            let mut acts = vec![act(l.t("What is around it", "اللي حوله"), st(&["up"])).icon("back")];
            acts.push(act(l.t("Its code", "كوده"), st(&["code"])).icon("file"));
            acts.push(act(l.t("Keep in my library", "احفظه في مكتبتي"), st(&["part-keep", &p.path])).icon("save"));
            s.acts(acts);
        }
    });
    let kept = c.e.see(|r| r.keepsakes());
    if !kept.is_empty() && x.to.is_none() {
        s.fold(
            "st-put",
            l.t("Put something of your library after it", "أضف بعده شيء من مكتبتك"),
            false,
            |s| {
                for k in &kept {
                    s.row("save", &k.name, &k.from).act(act(l.t("Put it", "أضفه"), st(&["part-use", &k.id])));
                }
            },
        );
    }
}
fn identity(s: &mut Sheet, c: &Ctx) {
    let (x, l) = (&c.stage, c.l);
    if !x.coming.is_empty() {
        s.card("", |s| {
            s.head(l.t("Colours that would change", "ألوان بتتغير"));
            for (name, old, new) in &x.coming {
                s.row("dot", ltr(name), format!("\u{2066}{old} → {new}\u{2069}"));
            }
            s.acts([
                act(l.t("Use them", "استعملها"), st(&["tokens-take"])).go(),
                act(l.t("Leave", "خلها"), st(&["tokens-leave"])),
            ]);
        });
    }
    s.head(l.t("Colours", "الألوان"));
    if x.looks.hues.is_empty() {
        s.dim(l.t("No colours were found in the project's files.", "ما لقينا ألواناً في ملفات المشروع."));
    }
    for h in &x.looks.hues {
        let open = x.hue.as_ref() == Some(&(h.name.clone(), h.value.clone()));
        let uses = many(l, h.uses, ("use", "uses"), ("مرة واحدة", "مرتين", "مرات", "مرة"));
        let hex = h.hex.clone().unwrap_or_default();
        let r =
            s.add("hue").title(ltr(if h.name.is_empty() { &hex } else { &h.name })).note(ltr(&h.file)).side(uses, "");
        (r.key, r.open) = (st(&["hue", &h.name, &h.value]), open);
        r.ink = batriq_core::easel::colour(&h.value).unwrap_or_default();
        if open {
            s.card("", |s| {
                s.field("st-hue", l.t("Its new value", "قيمته الجديدة"), "#6b4a2b");
                s.acts([act(l.t("Change it everywhere", "غيّره في كل مكان"), st(&["hue-set"])).go()]);
            });
        }
    }
    if let Some(v) = x.view().filter(|v| !v.fonts.is_empty()) {
        s.head(l.t("Fonts on this page", "خطوط هذي الصفحة"));
        for (f, n) in &v.fonts {
            s.row("pen", ltr(f), many(l, *n as usize, ("place", "places"), ("مكان واحد", "مكانين", "أماكن", "مكاناً")));
        }
    }
    if let Some(v) = x.view().filter(|v| !v.same.is_empty()) {
        s.head(l.t("Repeated on this page", "المتكرر في الصفحة"));
        for g in &v.same {
            let Some(p) = g.first().and_then(|i| v.items.get(*i)) else { continue };
            let n = many(l, g.len(), ("time", "times"), ("مرة", "مرتين", "مرات", "مرة"));
            let r = s.row("list", thing(l, &p.tag, &p.text), format!("{} · {n}", ltr(&p.tag)));
            r.menu = vec![
                act(l.t("Show it", "أظهره"), st(&["pick", &g[0].to_string()])).icon("eye"),
                act(l.t("Keep in my library", "احفظه في مكتبتي"), st(&["part-keep", &p.path])).icon("save"),
            ];
        }
    }
    let kept = c.e.see(|r| r.keepsakes().into_iter().map(|k| (r.keepsake_picture(&k.id), k)).collect::<Vec<_>>());
    if !kept.is_empty() {
        s.head(l.t("Your library, in every project", "مكتبتك، في كل مشاريعك"));
        for (file, k) in kept {
            if let Some(f) = file {
                s.add("pics").pics = vec![Pic { file: f, label: String::new(), id: String::new(), tall: false }];
            }
            let r = s.row("save", &k.name, say!(l, "from {}", "من {}", k.from));
            r.menu = vec![
                act(
                    l.t("Remove from the library", "شله من المكتبة"),
                    sure(
                        l.t("Remove it from your library?", "نشيله من مكتبتك؟"),
                        l.t("The projects that have it stay as they are.", "المشاريع اللي فيها تبقى كما هي."),
                        l.t("Remove", "شله"),
                        &st(&["part-drop", &k.id]),
                    ),
                )
                .icon("wipe")
                .risk(),
            ];
        }
    }
    s.head(l.t("Pictures and icons", "الصور والأيقونات"));
    let n = x.looks.assets.len();
    if n == 0 {
        s.dim(l.t("The project has no pictures.", "ما في المشروع صور."));
    }
    s.fold(
        "st-assets",
        many(l, n, ("file", "files"), ("ملف واحد", "ملفان", "ملفات", "ملفاً")),
        false,
        |s| {
            for (f, size) in &x.looks.assets {
                let r = s.row("image", ltr(f), super::history::size(l, *size));
                if !f.ends_with(".svg") && !f.ends_with(".ico") {
                    r.menu =
                        vec![act(l.t("Use as the reference", "اجعلها المرجع"), st(&["model-asset", f])).icon("eye")];
                }
            }
        },
    );
    s.acts([act(l.t("Add pictures…", "أضف صوراً…"), st(&["assets-in"])).icon("plus")]);
    s.head(l.t("Take it elsewhere", "انقل الهوية"));
    s.acts([
        act(l.t("Write it as design tokens", "اكتبها ملف Design Tokens"), st(&["tokens-out"])).icon("save"),
        act(l.t("From a file…", "من ملف…"), st(&["tokens-in"])).icon("file"),
    ]);
    let others: Vec<(String, String)> = c.e.see(|r| {
        r.list()
            .into_iter()
            .filter(|g| g.id != x.room && g.folder.is_some())
            .map(|g| (g.id, g.title))
            .take(20)
            .collect()
    });
    if !others.is_empty() {
        s.fold("st-from", l.t("From another project of yours", "من مشروع ثاني لك"), false, |s| {
            for (id, t) in &others {
                s.row("folder", t, "").act(act(l.t("Its colours", "ألوانه"), st(&["tokens-from", id])));
            }
        });
    }
    if c.e.see(|r| r.source("figma").is_some_and(|f| f.on)) {
        s.head("Figma");
        s.field(
            "st-figma",
            l.t("Link of the file or the frame", "رابط الملف أو الإطار"),
            "https://www.figma.com/design/…",
        );
        s.acts([
            act(l.t("Its colours", "ألوانه"), st(&["figma-hues"])),
            act(l.t("The frame as the reference", "الإطار كمرجع للشكل"), st(&["figma-frame"])).icon("eye"),
        ]);
        return;
    }
    s.row(
        "out",
        "Figma",
        l.t(
            "Not connected. A tokens file or a picture exported from it works here.",
            "غير موصول. ملف Tokens أو صورة مصدّرة منه تشتغل هنا.",
        ),
    )
    .act(super::go(l.t("Connect it", "وصّله"), "skills/keyed/figma"));
}
fn fault(l: Lang, kind: &str, value: &str) -> (&'static str, String) {
    match kind {
        "faint" => (
            l.t("Words too close to their background", "النص باهت على خلفيته"),
            say!(l, "contrast {value}, 4.5 is needed", "التباين {value}، والمطلوب 4.5"),
        ),
        "tiny" => (
            l.t("Very small words", "نص صغير جداً"),
            say!(l, "{value} px, 12 or more is readable", "{value} بكسل، والمقروء 12 وأكثر"),
        ),
        "small" => (
            l.t("Small for a finger", "صغير على الإصبع"),
            say!(l, "{}, 40×40 is needed", "{}، والمطلوب 40×40", ltr(value)),
        ),
        "silent" => (
            l.t("A picture without a description", "صورة بلا وصف"),
            l.t("Who cannot see it is told nothing.", "اللي ما يشوفها ما ينقال له شيء.").into(),
        ),
        "broken" => (l.t("A picture that does not show", "صورة ما تظهر"), ltr(value)),
        "nameless" => (
            l.t("A button without a name", "زر بلا اسم"),
            l.t("A screen reader cannot say what it is.", "قارئ الشاشة ما يعرف وش يقول عنه.").into(),
        ),
        _ => (l.t("Wider than the screen", "أعرض من الشاشة"), say!(l, "by {value} px", "بزيادة {value} بكسل")),
    }
}
fn check(s: &mut Sheet, c: &Ctx) {
    let (x, l) = (&c.stage, c.l);
    if x.views.is_empty() {
        s.dim(l.t("The check reads the page when it is shown.", "الفحص يقرأ الصفحة وقت عرضها."));
        return;
    }
    for on in SIZES.into_iter().filter(|on| x.size == 3 || SIZES[x.size.min(2)] == *on) {
        let Some(v) = x.views.get(on) else { continue };
        let n = v.faults.len();
        s.head(on_name(l, on)).side(
            if n == 0 { l.t("Nothing found", "ما فيه ملاحظات").to_string() } else { n.to_string() },
            if n == 0 { "good" } else { "you" },
        );
        if x.size == 3 {
            if n > 0 {
                let i = SIZES.iter().position(|s| *s == on).unwrap_or(0).to_string();
                s.acts([act(l.t("Show them", "أظهرها"), st(&["size", &i])).icon("eye")]);
            }
        } else {
            for (i, f) in v.faults.iter().enumerate() {
                let value = f.value.as_str().map_or_else(|| f.value.to_string(), String::from);
                let (title, note) = fault(l, &f.kind, &value);
                let who = v.items.get(f.at).map_or(String::new(), |p| thing(l, &p.tag, &p.text) + " · ");
                let r = s.add("part").title(title).note(who + &note);
                (r.key, r.icon, r.tone) = (st(&["fault", &i.to_string()]), "warn", "you");
                r.acts = vec![act(l.t("Turn into a note", "حوّلها ملاحظة"), st(&["fix", &i.to_string()])).icon("plus")];
            }
        }
        for w in &v.said {
            s.row("bad", l.t("The page said", "الصفحة قالت"), ltr(w));
        }
        if v.offline {
            s.dim(l.t("It asked for something from the internet and was not given it here, so a part may look different in your browser.", "طلبت شيئاً من الإنترنت وما نسمح به هنا، فممكن جزء منها يختلف في متصفحك."));
        }
        if v.cut {
            s.dim(
                l.t("The page is very long: only its beginning was looked at.", "الصفحة طويلة جداً: فحصنا بدايتها فقط."),
            );
        }
    }
    s.gap(6.0);
    s.dim(l.t(
        "It measures contrast, sizes, names and what goes out of the screen. It does not judge taste.",
        "يقيس التباين والأحجام والأسماء وما يطلع عن الشاشة. ما يحكم على الذوق.",
    ));
}
fn versions(s: &mut Sheet, c: &Ctx, b: &Board) {
    let (x, l) = (&c.stage, c.l);
    if x.live {
        s.field(
            "st-name",
            l.t("A name for how it is now", "اسم للوضع الحالي"),
            l.t("Before the new header", "قبل الرأس الجديد"),
        );
    }
    if b.versions.is_empty() {
        s.dim(l.t(
            "A version keeps the page's pictures on three screens and the project's files, so you can go back to it.",
            "النسخة تحفظ صور الصفحة على ثلاث شاشات وملفات المشروع، عشان ترجع لها.",
        ));
        return;
    }
    if x.old.is_some() {
        s.acts([act(l.t("Back to the page now", "ارجع للصفحة الحية"), st(&["now"])).go()]);
    }
    for v in b.versions.iter().rev() {
        let (word, tone) = match v.state() {
            "approved" => (l.t("Approved", "معتمدة"), "good"),
            "built" => (l.t("Approved, given to them to build", "معتمدة، وانعطت لهم للتنفيذ"), "good"),
            _ => (l.t("Draft", "مسودة"), ""),
        };
        let on = x.old.as_deref() == Some(&v.id);
        s.card(if on { "on" } else { "" }, |s| {
            let r = s.row(if on { "on" } else { "clock" }, &v.name, format!("{} · {word}", at(l, &v.at)));
            r.tone = tone;
            let mut m = vec![act(l.t("Look at its pictures", "شف صورها"), st(&["look-at", &v.id])).icon("eye")];
            if x.live && !v.page.is_empty() {
                m.push(act(l.t("Compare with now", "قارنها بالآن"), st(&["with", &v.id])).icon("image"));
            }
            match v.state() {
                "draft" => m.push(act(l.t("Approve it", "اعتمدها"), st(&["step", &v.id, "approved"])).icon("ok")),
                _ => m.push(act(l.t("Back to a draft", "رجّعها مسودة"), st(&["step", &v.id, "draft"])).icon("back")),
            }
            m.push(act(l.t("Remove", "احذفها"), sure(l.t("Remove this version?", "نحذف هذي النسخة؟"), l.t("Its pictures go. The project's files are not touched.", "تنحذف صورها. ملفات المشروع ما تنلمس."), l.t("Remove", "احذفها"), &st(&["drop-look", &v.id]))).icon("wipe").risk());
            r.menu = m;
            if v.steps.len() > 1 {
                let name = |w: &str| match w {
                    "approved" => l.t("approved", "اعتمدت"),
                    "built" => l.t("given to build", "انعطت للتنفيذ"),
                    _ => l.t("a draft", "مسودة"),
                };
                s.dim(&v.steps.iter().map(|t| format!("{} {}", name(&t.what), at(l, &t.at))).collect::<Vec<_>>().join(" · "));
            }
            if v.point.is_some() {
                let back = sure(
                    &say!(l, "Go back to “{}”?", "نرجع إلى «{}»؟", v.name),
                    l.t("The project's files become what they were then. How they are now is kept first, in the timeline.", "ملفات المشروع ترجع مثل ما كانت وقتها. والوضع الحالي ينحفظ قبلها في الخط الزمني."),
                    l.t("Go back to it", "ارجع لها"),
                    &st(&["back-to", &v.id]),
                );
                s.acts([act(l.t("Go back to it", "ارجع لها"), back).icon("back")]);
            }
        });
    }
}
fn reference(s: &mut Sheet, c: &Ctx, b: &Board) {
    let (x, l) = (&c.stage, c.l);
    if x.way > 0 {
        let name = if x.with == "model" {
            l.t("The reference", "المرجع").to_string()
        } else {
            b.versions.iter().find(|v| v.id == x.with).map_or(String::new(), |v| v.name.clone())
        };
        s.card("", |s| {
            s.row("image", l.t("Compared with now", "مقارنة بالآن"), name);
            for on in SIZES {
                let Some((n, share)) = x.differ.get(on) else { continue };
                let p = share * 100.0;
                let what = if *n == 0 {
                    l.t("the same", "نفسها").to_string()
                } else {
                    say!(
                        l,
                        "{} · {p:.1}% of it",
                        "{} · {p:.1}% منها",
                        many(
                            l,
                            *n,
                            ("place changed", "places changed"),
                            ("مكان تغيّر", "مكانان تغيّرا", "أماكن تغيّرت", "مكاناً تغيّر")
                        )
                    )
                };
                s.row(if *n == 0 { "ok" } else { "dot" }, on_name(l, on), what);
            }
            s.acts([act(l.t("End the comparison", "أنه المقارنة"), st(&["now"]))]);
        });
    }
    s.head(l.t("What it is to look like", "المرجع"));
    match &b.model {
        Some(m) => {
            if let Some(f) = c.e.see(|r| r.easel_picture(&x.room, &m.file)) {
                s.add("pics").pics = vec![Pic { file: f, label: String::new(), id: String::new(), tall: false }];
            }
            s.dim(&format!("{} · {}", ltr(&m.name), at(l, &m.at)));
            let mut a = vec![];
            if !x.views.is_empty() {
                a.push(act(l.t("Compare with the page", "قارنه بالصفحة"), st(&["with", "model"])).icon("image"));
            }
            a.push(act(l.t("Another picture…", "صورة ثانية…"), st(&["model-file"])));
            a.push(act(l.t("Remove", "شله"), st(&["model-drop"])));
            s.acts(a);
            s.area(
                "st-words",
                l.t("What to take from it, if not all", "وش ناخذ منه، إذا مو كله"),
                l.t("Only its colours", "ألوانه فقط"),
                2,
            );
        }
        None => {
            s.dim(l.t("A picture of a page you like: they make yours like it, with your own words and pictures. Drop it here, or choose it.", "صورة لصفحة أعجبتك: يسوون صفحتك مثلها، بكلامك وصورك. أفلتها هنا أو اخترها."));
            s.acts([act(l.t("Choose a picture…", "اختر صورة…"), st(&["model-file"])).go().icon("image")]);
        }
    }
    let l2: Vec<_> = b.versions.iter().rev().filter(|v| !v.page.is_empty()).take(12).collect();
    if x.live && !l2.is_empty() {
        s.head(l.t("Compare now with", "قارن الآن مع"));
        for v in l2 {
            let r = s.add("part").title(&v.name).note(at(l, &v.at));
            (r.key, r.icon, r.tone) = (
                st(&["with", &v.id]),
                if x.way > 0 && x.with == v.id { "on" } else { "clock" },
                if x.way > 0 && x.with == v.id { "on" } else { "" },
            );
        }
    }
}
fn plan(s: &mut Sheet, c: &Ctx, b: &Board) {
    let (x, l) = (&c.stage, c.l);
    s.dim(l.t(
        "Drag on the empty page to draw a box. Drag a box to move it, and its corner to make it bigger.",
        "اسحب في الصفحة الفاضية لترسم صندوقاً. اسحب الصندوق لتنقله، وزاويته لتكبّره.",
    ));
    s.choice(
        &st(&["kind"]),
        l.t("Box", "الصندوق"),
        "",
        KINDS.iter().map(|k| kind(l, k).to_string()).collect(),
        x.kind as i32,
    );
    if let Some(p) = b.plan.iter().find(|p| p.id == x.slab) {
        s.card("", |s| {
            s.field("st-box", l.t("What is in it", "وش فيه"), kind(l, &p.kind));
            s.acts([
                act(l.t("Write it", "اكتبه"), st(&["box-text"])).go(),
                act(l.t("Remove the box", "احذف الصندوق"), st(&["box-drop"])),
            ]);
        });
    }
    s.acts([act(l.t("Add a box", "أضف صندوقاً"), st(&["box-new"])).icon("plus")]);
    if b.plan.is_empty() {
        return;
    }
    s.fold(
        "st-boxes",
        many(l, b.plan.len(), ("box", "boxes"), ("صندوق واحد", "صندوقان", "صناديق", "صندوقاً")),
        false,
        |s| {
            for p in &b.plan {
                let r = s
                    .add("part")
                    .title(if p.text.is_empty() { kind(l, &p.kind) } else { &p.text })
                    .note(kind(l, &p.kind));
                (r.key, r.icon) = (st(&["box-pick", &p.id]), if p.id == x.slab { "on" } else { "dot" });
            }
        },
    );
    s.area(
        "st-words",
        l.t("Anything else about it", "أي شيء ثاني عنه"),
        l.t("A shop for dates, warm colours", "متجر تمور، بألوان دافئة"),
        2,
    );
    s.acts([act(
        l.t("Clear the plan", "امسح المخطط"),
        sure(
            l.t("Clear the whole plan?", "نمسح المخطط كله؟"),
            l.t("Its boxes cannot be brought back.", "صناديقه ما ترجع."),
            l.t("Clear", "امسحه"),
            &st(&["plan-clear"]),
        ),
    )
    .icon("wipe")]);
}
pub fn kind(l: Lang, k: &str) -> &'static str {
    match k {
        "title" => l.t("Title", "عنوان"),
        "words" => l.t("Words", "نص"),
        "picture" => l.t("Picture", "صورة"),
        "button" => l.t("Button", "زر"),
        "field" => l.t("Field", "خانة"),
        _ => l.t("Section", "قسم"),
    }
}
