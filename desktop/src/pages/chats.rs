//! What goes round a talk: carrying it to a new chat, taking it out as files, and the requests he keeps to use again.
use super::*;
use batriq_core::context::context_of;

/// Requests he wrote himself and keeps.
pub const PROMPTS: &str = "prompts";
pub const CARRY: &str = "carry-text";
const MOST: usize = 200;

/// The talk in short, from its records.
pub fn digest(e: &Engine, l: Lang, id: &str) -> String {
    e.see(|r| {
        let Some(room) = r.get(id) else { return String::new() };
        // what a member wrote of it is better than what the records say
        let asked = |m: &batriq_core::model::Message| {
            let of = m.ask.as_ref().and_then(|a| room.messages.iter().find(|x| x.id == *a));
            of.is_some_and(|x| x.wants == "digest")
        };
        let s = match room.messages.iter().rfind(|m| asked(m)) {
            Some(m) => m.text.clone(),
            None => batriq_core::chat::digest(l, room, &context_of(&[room], None)),
        };
        r.covered(id, &s)
    })
}
pub fn carrying(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    s.lead(
        l.t("Go on in a new chat", "كمّل في محادثة جديدة"),
        l.t(
            "The new chat begins with these words. Change them as you like. The old chat stays as it is.",
            "المحادثة الجديدة تبدأ بهذا الكلام. عدّله مثل ما تبي. القديمة تبقى كما هي.",
        ),
    );
    s.area(CARRY, l.t("What the new chat has to know", "وش لازم تعرفه المحادثة الجديدة"), "", 7);
    let from = c.team().into_iter().next();
    let mut l2 = vec![act(l.t("Open the new chat", "افتح المحادثة الجديدة"), "carry-go").go()];
    if let Some(m) = from {
        let n = c.name(m);
        l2.push(act(say!(l, "Let {n} write it", "خلّ {n} يكتبه"), cmd(&["carry-ask", m])));
    }
    l2.push(act(l.t("Cancel", "إلغاء"), "shut"));
    s.acts(l2);
    s.dim(l.t(
        "This was put together from the records, with no request. If a member writes it, that is one request from his usage.",
        "هذا مجموع من السجل بدون أي طلب. ولو كتبه عضو فهو طلب واحد من حصته.",
    ));
}
pub fn exporting(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    s.lead(
        l.t("Export the talk", "صدّر المحادثة"),
        l.t(
            "A PDF to read or print, a Markdown file to edit, and its pictures beside them.",
            "ملف PDF للقراءة والطباعة، وملف Markdown للتعديل، ومعهما الصور.",
        ),
    );
    s.switch(
        &cmd(&["flip", "out-notes"]),
        l.t("With the app's own lines", "مع سطور التطبيق"),
        l.t("Such as “Everyone knows his work”.", "مثل «كل واحد عرف شغله»."),
        s.kept.text("out-notes") == "1",
    );
    s.line();
    s.switch(
        &cmd(&["flip", "out-open"]),
        l.t("Show my private words too", "أظهر كلماتي الخاصة أيضاً"),
        l.t(
            "Off: keys and the words you hide from the members stay hidden in the files.",
            "إذا كان مقفولاً: المفاتيح والكلمات اللي تخفيها عن الأعضاء تبقى مخفية في الملفات.",
        ),
        s.kept.text("out-open") == "1",
    );
    s.acts([act(l.t("Export", "صدّر"), "out-go").go(), act(l.t("Cancel", "إلغاء"), "shut")]);
    s.dim(l.t("Nothing leaves this computer.", "ما يطلع شيء من جهازك."));
}
pub fn exported(s: &mut Sheet, c: &Ctx, m: &crate::export::Made) {
    let l = c.l;
    s.lead(l.t("The talk is exported", "المحادثة انحفظت"), "");
    let of = |p: &std::path::Path| p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    match &m.pdf {
        Some(f) => {
            s.row("ok", of(f), l.t("To read and print", "للقراءة والطباعة"));
        }
        None => {
            s.row(
                "bad",
                l.t("The PDF was not made", "ملف PDF ما انكتب"),
                l.t("It needs Edge or Chrome. The rest is whole.", "يحتاج Edge أو Chrome. الباقي كامل."),
            );
        }
    }
    s.row("ok", of(&m.text), l.t("To edit", "للتعديل"));
    if m.pictures > 0 {
        s.row("ok", many(l, m.pictures, ("picture", "pictures"), ("صورة واحدة", "صورتان", "صور", "صورة")), "");
    }
    if m.lost > 0 {
        s.row(
            "bad",
            many(
                l,
                m.lost,
                ("picture is gone", "pictures are gone"),
                ("صورة مفقودة", "صورتان مفقودتان", "صور مفقودة", "صورة مفقودة"),
            ),
            l.t("They were deleted from the disk before.", "انحذفت من القرص من قبل."),
        );
    }
    let name = of(&m.folder);
    s.dim(&say!(l, "In the folder “{name}”, inside the app's data.", "في مجلد «{name}»، داخل بيانات التطبيق."));
    let mut a = vec![act(l.t("Open the folder", "افتح المجلد"), "out-folder").go()];
    if m.pdf.is_some() {
        a.push(act(l.t("Open the PDF", "افتح PDF"), "out-pdf"));
    }
    a.push(act(l.t("Done", "تم"), "shut"));
    s.acts(a);
}

// ---- the requests he keeps ----
pub fn prompts(p: &crate::prefs::Prefs) -> Vec<Value> {
    p.get(PROMPTS).as_array().cloned().unwrap_or_default()
}
/// Keeps one, or changes it. Says why not.
pub fn keep(p: &crate::prefs::Prefs, l: Lang, id: &str, name: &str, text: &str) -> Result<(), String> {
    let (name, text) = (name.trim(), text.trim());
    if text.is_empty() {
        return Err(l.t("Write the request first.", "اكتب الطلب أولاً.").into());
    }
    let name = if name.is_empty() { batriq_core::words::brief(text, 40) } else { name.chars().take(60).collect() };
    let text: String = text.chars().take(20_000).collect();
    let mut all = prompts(p);
    if all.iter().any(|x| x.s("id") != id && x.s("name") == name) {
        return Err(l.t("Another one has this name.", "فيه طلب ثاني بهذا الاسم.").into());
    }
    match all.iter().position(|x| x.s("id") == id) {
        Some(i) => all[i] = json!({ "id": id, "name": name, "text": text }),
        None if all.len() >= MOST => {
            return Err(l.t("You have 200. Delete one first.", "عندك 200 طلب. احذف واحداً أولاً.").into());
        }
        None => all.insert(0, json!({ "id": format!("p{:x}", batriq_core::words::now()), "name": name, "text": text })),
    }
    p.set(PROMPTS, json!(all));
    Ok(())
}
/// One place up or down in his list.
pub fn move_one(p: &crate::prefs::Prefs, id: &str, up: bool) {
    let mut all = prompts(p);
    let Some(i) = all.iter().position(|x| x.s("id") == id) else { return };
    let to = if up { i.checked_sub(1) } else { Some(i + 1).filter(|n| *n < all.len()) };
    if let Some(to) = to {
        all.swap(i, to);
        p.set(PROMPTS, json!(all));
    }
}
pub fn library(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    s.lead(
        l.t("My requests", "طلباتي الجاهزة"),
        l.t(
            "Requests you use often. Write / in the box and they show there too.",
            "طلبات تكررها. اكتب / في الصندوق وتطلع لك هناك أيضاً.",
        ),
    );
    let all = prompts(c.prefs);
    if all.is_empty() {
        s.empty(
            "chatgpt",
            "listen",
            l.t("Nothing kept yet", "ما حفظت شيئاً بعد"),
            l.t(
                "Add one here, or keep a message of yours from its three dots.",
                "أضف واحداً هنا، أو احفظ رسالة من رسائلك من النقاط الثلاث.",
            ),
            vec![act(l.t("Add a request", "أضف طلباً"), cmd(&["prompt-open", ""])).go()],
        );
        return;
    }
    s.acts([act(l.t("Add a request", "أضف طلباً"), cmd(&["prompt-open", ""])).icon("plus")]);
    for (i, x) in all.iter().enumerate() {
        let mut m = vec![];
        if i > 0 {
            m.push(act(l.t("Move it up", "ارفعه فوق"), cmd(&["prompt-move", x.s("id"), "up"])));
        }
        if i + 1 < all.len() {
            m.push(act(l.t("Move it down", "نزّله تحت"), cmd(&["prompt-move", x.s("id"), "down"])));
        }
        m.extend([
            act(l.t("Change it", "عدّله"), cmd(&["prompt-open", x.s("id")])),
            act(
                l.t("Delete it", "احذفه"),
                sure_risk(
                    l.t("Delete this request?", "تحذف هذا الطلب؟"),
                    x.s("name"),
                    l.t("Delete it", "احذفه"),
                    &cmd(&["prompt-drop", x.s("id")]),
                ),
            )
            .risk(),
        ]);
        s.row("pen", x.s("name"), batriq_core::text::short(x.s("text"), 160))
            .act(act(l.t("Use it", "استخدمه"), cmd(&["prompt-use", x.s("id")])))
            .menu = m;
    }
}
pub fn one(s: &mut Sheet, c: &Ctx, id: &str) {
    let l = c.l;
    s.lead(
        if id.is_empty() {
            l.t("A request to keep", "طلب تحفظه")
        } else {
            l.t("Change the request", "عدّل الطلب")
        },
        "",
    );
    s.field("prompt-name", l.t("Name", "الاسم"), l.t("Example: Check the prices", "مثال: راجع الأسعار"));
    s.area(
        "prompt-text",
        l.t("The request", "الطلب"),
        l.t("Put … where you want to fill something in", "حط … مكان اللي بتعبّيه كل مرة"),
        7,
    );
    if !c.ui.lock_says.is_empty() {
        s.row("bad", c.ui.lock_says.as_str(), "");
    }
    s.acts([act(l.t("Keep it", "احفظه"), cmd(&["prompt-save", id])).go(), act(l.t("Cancel", "إلغاء"), "shut")]);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_he_keeps_is_kept_once() {
        let d = std::env::temp_dir().join(format!("batriq-prompts-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = crate::prefs::Prefs::open(&d);
        keep(&p, Lang::En, "", "", "Check the prices of … in the page. Then fix them.").unwrap();
        assert!(keep(&p, Lang::En, "", "x", " ").is_err());
        let id = prompts(&p)[0].s("id").to_string();
        let name = prompts(&p)[0].s("name").to_string();
        assert!(keep(&p, Lang::En, "", &name, "other").is_err(), "two of one name");
        keep(&p, Lang::En, &id, "Prices", "new words").unwrap();
        let l = prompts(&crate::prefs::Prefs::open(&d));
        assert_eq!((l.len(), l[0].s("name"), l[0].s("text")), (1, "Prices", "new words"));
        // he orders them as he likes, and the ends stay where they are
        keep(&p, Lang::En, "", "Second", "more").unwrap();
        let names = || prompts(&p).iter().map(|x| x.s("name").to_string()).collect::<Vec<_>>();
        assert_eq!(names(), ["Second", "Prices"]);
        move_one(&p, &id, true);
        assert_eq!(names(), ["Prices", "Second"]);
        move_one(&p, &id, true);
        assert_eq!(names(), ["Prices", "Second"]);
        move_one(&p, &id, false);
        assert_eq!(names(), ["Second", "Prices"]);
        let _ = std::fs::remove_dir_all(&d);
    }
}
