//! What was asked from the editor and what came of it, in the council's talk and beside the code: the same rows in both.
use super::*;
use crate::code::mode_name;
use batriq_core::aide::{Aside, Mode, has_offer, offer};
use batriq_core::re;

/// The talk beside the code goes back as far as this.
const LAST: usize = 40;

fn aside_of(m: &Value) -> Option<Aside> {
    let c = m.at("code");
    if c.is_null() { None } else { serde_json::from_value(c.clone()).ok() }
}
/// Under his question: how he asked it, and what went with it.
pub fn asked(s: &mut Sheet, c: &Ctx, m: &Value) {
    let (Some(a), l) = (aside_of(m), c.l) else { return };
    let mode = Mode::read(&a.mode).unwrap_or_default();
    // a plain question needs no name
    if mode == Mode::default() && a.places.is_empty() && a.hidden == 0 {
        return;
    }
    let mut t = vec![mode_name(l, mode).0.to_string()];
    match a.places.len() {
        0 => {}
        1..=3 => t.extend(a.places.iter().map(|p| {
            if p == "output" {
                l.t("what was written last", "آخر مخرجات").into()
            } else {
                format!("\u{2066}{p}\u{2069}")
            }
        })),
        n => t.push(say!(l, "{n} files", "{n} ملفات")),
    }
    if a.hidden > 0 {
        t.push(many(
            l,
            a.hidden,
            ("secret hidden", "secrets hidden"),
            ("سر مخفي", "سرّين مخفيين", "أسرار مخفية", "سراً مخفياً"),
        ));
    }
    s.dim(&t.join(" · "));
}
/// The words of an answer, without the changes in it.
pub fn words(m: &Value) -> Option<String> {
    let text = m.s("text");
    (!m.at("code").is_null() && has_offer(text)).then(|| offer(text).say)
}
/// After an answer: its changes, part by part, and the places it named.
pub fn answered(s: &mut Sheet, c: &Ctx, m: &Value) {
    let (Some(a), l, id) = (aside_of(m), c.l, m.s("id")) else { return };
    let mode = Mode::read(&a.mode).unwrap_or_default();
    let o = offer(m.s("text"));
    places(s, c, &o.say);
    if o.parts.is_empty() && !o.cut {
        return;
    }
    if !mode.suggests() {
        s.dim(l.t(
            "It wrote changes too, but you asked only to read. Choose “Edit” if you want them.",
            "كتب معه تعديلات، وسؤالك كان للقراءة فقط. اختر «عدّل» لو تبيها.",
        ));
        return;
    }
    let own = |k: &str, i: usize| cmd(&["aide", "part", k, id, &i.to_string()]);
    if o.parts.is_empty() {
        s.dim(l.t("It was cut off before a change was whole.", "انقطع قبل ما يكتمل أي تعديل."));
        s.acts([act(l.t("Ask again", "اسأله من جديد"), cmd(&["aide", "again", id])).icon("back")]);
        return;
    }
    let (n, files, ways) = (o.parts.len(), o.files().len(), o.ways());
    let title = if ways.is_empty() {
        let p = many(l, n, ("part", "parts"), ("جزء واحد", "جزأين", "أجزاء", "جزءاً"));
        let f = many(l, files, ("file", "files"), ("ملف واحد", "ملفين", "ملفات", "ملفاً"));
        say!(l, "{p} in {f}", "{p} في {f}")
    } else {
        let w = many(l, ways.len(), ("way out", "ways out"), ("حل واحد", "حلّين", "حلول", "حلاً"));
        say!(l, "{w}, take one", "{w}، خذ واحداً")
    };
    let state = |i: usize| a.done.get(&i.to_string()).map_or("", String::as_str);
    let open: Vec<usize> = (0..n).filter(|i| state(*i).is_empty()).collect();
    let took = (0..n).any(|i| state(i) == "yes");
    s.card("", |s| {
        s.head(title);
        let mut way = "";
        for (i, p) in o.parts.iter().enumerate() {
            if !ways.is_empty() && p.way != way {
                way = &p.way;
                let r = s.row("dot", way, "");
                if (0..n).any(|k| o.parts[k].way == way && state(k).is_empty()) {
                    r.act(act(l.t("Take this one", "خذ هذا الحل"), cmd(&["aide", "rest", "yes", id, way])));
                }
            }
            let clash = c.ui.clash.get(&format!("{id}:{i}")).copied().unwrap_or("");
            let (icon, said, tone) = match state(i) {
                "yes" => ("ok", l.t("Taken", "انقبل"), "good"),
                "no" => ("no", l.t("Refused", "انرفض"), ""),
                "shut" => ("stop", l.t("You forbade changing it", "منعت تغييره"), "you"),
                _ => match clash {
                    "" => ("pen", if p.fresh { l.t("New", "جديد") } else { "" }, ""),
                    "twice" => ("warn", l.t("Its place is not clear", "مكانه مو واضح"), "you"),
                    "there" => ("warn", l.t("There already", "موجود من قبل"), "you"),
                    "secret" => ("warn", l.t("Holds a hidden secret", "فيه سر مخفي"), "you"),
                    _ => ("warn", l.t("Changed since, left alone", "تغيّر بعدها، ما لمسناه"), "you"),
                },
            };
            let r = s.row(icon, crate::md::sided(p.file.clone()), p.why.clone());
            // a press on it shows it among its lines
            r.kind = "part";
            r.side = said.into();
            r.side_tone = tone;
            r.tone = tone;
            r.key = own("see", i);
            match state(i) {
                "" if clash.is_empty() => {
                    r.act(act(l.t("Take", "اقبل"), own("yes", i)).icon("ok"));
                    r.act(act(l.t("Refuse", "ارفض"), own("no", i)).icon("x"));
                }
                "" => {
                    r.act(act(l.t("Refuse", "ارفض"), own("no", i)).icon("x"));
                }
                "yes" => {
                    r.menu(act(l.t("Bring back the old", "رجّع القديم"), own("back", i)));
                }
                "no" => {
                    r.menu(act(l.t("Think again", "أعد النظر"), own("back", i)));
                }
                _ => {}
            }
        }
        if o.cut {
            s.dim(l.t(
                "The answer was cut off. The parts above are whole and can be taken.",
                "انقطع الرد. الأجزاء اللي فوق كاملة وتقدر تقبلها.",
            ));
        }
        if open.len() > 1 && ways.is_empty() {
            let all = open.len() == n;
            s.acts([
                act(
                    if all {
                        l.t("Take all", "اقبل الكل")
                    } else {
                        l.t("Take the rest", "اقبل الباقي")
                    },
                    cmd(&["aide", "rest", "yes", id]),
                )
                .go(),
                act(
                    if all {
                        l.t("Refuse all", "ارفض الكل")
                    } else {
                        l.t("Refuse the rest", "ارفض الباقي")
                    },
                    cmd(&["aide", "rest", "no", id]),
                ),
            ]);
        } else if open.is_empty() && took {
            s.acts([act(l.t("Run or test it", "شغّله أو اختبره"), cmd(&["aide", "run"])).icon("play")]);
        }
    });
}
/// The app's own line: the model he chose did not answer.
pub fn lost(s: &mut Sheet, c: &Ctx, m: &Value) {
    let (l, ask) = (c.l, m.s("ask"));
    if m.at("code").s("mode") != "lost" || ask.is_empty() {
        return;
    }
    s.acts([
        act(l.t("Try again", "جرّبه ثاني"), cmd(&["aide", "again", ask])).icon("back"),
        act(l.t("Ask another", "اسأل غيره"), cmd(&["aide", "other", ask])).icon("people"),
    ]);
}
/// The way from an answer to the lines it speaks of. Only files that are really there.
fn places(s: &mut Sheet, c: &Ctx, text: &str) {
    let Ok(root) = c.e.see(|r| r.folder_of(&c.ui.room)) else { return };
    let mut l: Vec<(String, String)> = vec![];
    for m in re!(r"([\p{L}\p{N}_./\\-]+\.[A-Za-z0-9]{1,8}):(\d{1,6})", "u").find_iter(text) {
        let Some((f, n)) = text[m.range()].rsplit_once(':') else { continue };
        let f = f.replace('\\', "/").trim_start_matches("./").to_string();
        let one = (f, n.to_string());
        if !l.contains(&one) && batriq_code::files::inside(&root, &one.0).is_ok_and(|p| p.is_file()) {
            l.push(one);
        }
        if l.len() == 6 {
            break;
        }
    }
    if !l.is_empty() {
        s.acts(l.iter().map(|(f, n)| {
            act(format!("{}:{n}", f.rsplit('/').next().unwrap_or(f)), cmd(&["aide", "go", f, n])).icon("file")
        }));
    }
}
/// The project's own talk, beside the code.
pub fn page(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let all = c.room().l("messages");
    let working = !c.k.working().is_empty();
    if all.is_empty() && !working {
        s.gap(18.0);
        s.empty(
            "claude",
            "listen",
            l.t("Choose some code and ask", "حدد كوداً واسأل عنه"),
            l.t(
                "What is said here is the project's own talk, so the council knows of it too.",
                "الكلام هنا هو نفسه محادثة المشروع، فالمجلس يعرف عنه.",
            ),
            vec![],
        );
        for (id, icon, en, ar) in [
            ("explain", "talk", "Explain it", "اشرحه"),
            ("fix", "warn", "Fix what is wrong in it", "صلّح أخطاءه"),
            ("tests", "ok", "Write tests for it", "اكتب له اختبارات"),
        ] {
            s.acts([act(l.t(en, ar), cmd(&["aide", "quick", id])).icon(icon)]);
        }
        s.acts([act(l.t("Find repeated code", "دوّر على المكرر"), cmd(&["aide", "twins"])).icon("find")]);
        return;
    }
    if all.len() > LAST {
        s.dim(l.t("The last of the talk. All of it is in the council.", "آخر المحادثة. وكلها في المجلس."));
    }
    for m in &all[all.len().saturating_sub(LAST)..] {
        talk::message(s, c, m);
    }
    council::live(s, c, &c.k.scene());
    for q in c.k.working().into_iter().filter(|q| q.s("kind") == "chat") {
        s.acts([act(l.t("Stop the answer", "أوقف الرد"), council::turn_cmd(q, "stop")).icon("stop")]);
    }
    s.gap(10.0);
}
