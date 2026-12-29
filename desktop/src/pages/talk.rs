//! Every word they said, in order, and what each message carries with it.
use super::*;
use crate::rows::clock;
use batriq_core::words::{IDS, brief, moment};
use std::hash::{DefaultHasher, Hash, Hasher};

/// Everything he can do with one message.
fn menu(c: &Ctx, m: &Value) -> Vec<Act> {
    let (l, from) = (c.l, m.s("from"));
    let (by, mine) = (IDS.contains(&from), from == "user");
    let mut out = vec![];
    let (id, pinned) = (m.s("id"), c.room().l("pins").iter().any(|p| p == m.s("id")));
    if by || mine {
        out.push(act(l.t("Answer this", "رد عليه"), cmd(&["reply-to", id])));
    }
    if by && !m.b("checks") {
        for x in c.team().into_iter().filter(|x| *x != from) {
            let (n, f) = (c.name(x), c.name(from));
            let words = say!(l, "What do you think of {f}'s last answer? ", "ما رأيك في رد {f} الأخير؟ ");
            out.push(act(say!(l, "Ask {n} about this", "اسأل {n} عن هذا"), cmd(&["ask-about", x, &words])));
        }
    }
    if by && !m.b("task") && !m.b("checks") {
        out.push(act(
            l.t("Make it a task", "حوّله إلى مهمة"),
            cmd(&["write", &format!("{}\n{}", l.t("Do this:", "نفذوا هذا:"), m.s("text")), ""]),
        ));
    }
    if by || mine {
        out.push(act(l.t("Copy", "انسخ"), cmd(&["copy", m.s("text")])));
        let pin = if pinned { l.t("Unpin", "ألغِ التثبيت") } else { l.t("Pin", "ثبّته") };
        out.push(act(pin, cmd(&["pin-msg", id, if pinned { "off" } else { "on" }])));
        out.push(act(l.t("A new chat from here", "محادثة جديدة من هنا"), cmd(&["fork", id])));
        out.push(act(l.t("Go back to here", "رجّع المحادثة إلى هنا"), cmd(&["rewind-open", id])));
        out.push(act(l.t("Sum up from here", "لخّص من هنا"), cmd(&["sum-part", id])));
    }
    if (by || mine) && c.prefs.on("network", true) {
        out.push(act(l.t("Show in the network", "شوفها في الشبكة"), cmd(&["to-net", &format!("m/{id}")])));
    }
    if mine {
        out.push(act(l.t("Say it differently", "عدّله وأعد إرساله"), cmd(&["fork-edit", id])));
        out.push(act(l.t("Keep it in my requests", "احفظه في طلباتي"), cmd(&["prompt-keep", id])));
    }
    if by && !m.b("checks") {
        out.push(act(l.t("Keep it as a source of the project", "احفظه مصدراً للمشروع"), cmd(&["keep-answer", id])));
    }
    if by {
        let on = c.ui.reading.as_deref() == Some(id);
        let name = if on {
            l.t("Stop reading", "وقّف القراءة")
        } else {
            l.t("Read it aloud", "اقرأه بصوت")
        };
        out.push(act(name, cmd(&["read-aloud", if on { "" } else { id }])));
    }
    if m.b("image") && !mine {
        out.push(act(l.t("Only review its design", "راجعوا تصميمها فقط"), cmd(&["review", m.s("image")])));
    }
    if mine && m.b("to") && !m.b("steer") {
        out.push(
            act(
                l.t("Delete", "احذفه"),
                sure_risk(
                    l.t("Delete your question?", "تحذف سؤالك؟"),
                    &brief(m.s("text"), 120),
                    l.t("Delete it", "احذفه"),
                    &cmd(&["forget", m.s("id")]),
                ),
            )
            .risk(),
        );
    }
    out
}
fn reqs(s: &mut Sheet, l: &[Value]) {
    let mut l: Vec<&Value> = l.iter().collect();
    l.sort_by_key(|q| q.at("ok") != false);
    for q in l {
        let note: Vec<&str> = [q.s("file"), q.s("note")].into_iter().filter(|x| !x.is_empty()).collect();
        s.row(
            if q.b("ok") {
                "ok"
            } else if q.at("ok") == false {
                "bad"
            } else {
                "ring"
            },
            q.s("text"),
            note.join(" · "),
        );
    }
}
/// The words of a message as pieces of a page. Made once, while the message stays the same.
fn body(s: &mut Sheet, c: &Ctx, m: &Value) {
    let words = aide::words(m);
    let text = words.as_deref().unwrap_or(m.s("text")).trim();
    let mut h = DefaultHasher::new();
    (text, c.dark).hash(&mut h);
    let mark = h.finish();
    let mut made = c.made.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((k, rows)) = made.get(m.s("id"))
        && *k == mark
    {
        return s.rows.extend(rows.iter().cloned());
    }
    let from = s.rows.len();
    crate::md::write(s, text, c.dark);
    made.insert(m.s("id").into(), (mark, s.rows[from..].to_vec()));
}
/// What one member writes to another about the work: a piece handed over, sent back, asked for or answered. Not what the owner asked to read.
fn between(m: &Value) -> bool {
    let his = ["ask", "report", "deal", "reqs", "plan", "coverage", "chosen", "study", "learned", "code"];
    IDS.contains(&m.s("from"))
        && !his.iter().any(|k| m.b(k))
        && ["re", "order", "file", "checks"].iter().any(|k| m.b(k))
}
/// The beginning of a long text, in about two lines and without its code. None when it is short enough as it is.
pub fn opening(text: &str) -> Option<String> {
    const MOST: usize = 180;
    let text = text.trim();
    if !text.contains("```") && text.lines().count() <= 3 && text.chars().count() <= MOST + 60 {
        return None;
    }
    let words: Vec<&str> = text.split("```").step_by(2).flat_map(str::lines).collect();
    let mut out = String::new();
    for x in words {
        let left = MOST.saturating_sub(out.chars().count());
        // a few words such as a name and a colon do not say what it is about
        if out.chars().count() >= 60 || left < 30 {
            break;
        }
        let part = brief(x, left);
        if !part.is_empty() {
            out = format!("{out} {part}").trim().into();
        }
    }
    Some(out)
}
pub fn message(s: &mut Sheet, c: &Ctx, m: &Value) {
    let (l, from, id) = (c.l, m.s("from"), m.s("id"));
    let (by, mine) = (IDS.contains(&from), from == "user");
    let begun = s.rows.len();
    let at = moment(m.at("at")).map_or(String::new(), |t| when(l, t));
    let tag = if m.b("report") {
        l.t("The final report", "التقرير النهائي")
    } else if m.b("deal") {
        l.t("What the talk came to", "خلاصة النقاش")
    } else if m.b("chosen") {
        l.t("The next task", "المهمة التالية")
    } else if m.b("answer") {
        l.t("Your answer", "جوابك")
    } else if m.s("wants") == "carried" {
        l.t("From the earlier chat", "من المحادثة السابقة")
    } else if m.b("steer") {
        l.t("While they worked", "توجيه أثناء العمل")
    } else if m.b("task") && mine {
        l.t("Task", "مهمة")
    } else {
        ""
    };
    let pinned = c.room().l("pins").iter().any(|p| p == id);
    let tag = if pinned && tag.is_empty() { l.t("Pinned", "مثبّتة") } else { tag };
    if mine {
        let r = s.add("mine").text(m.s("text").trim());
        r.side = if tag.is_empty() { at } else { format!("{tag} · {at}") };
        r.menu = menu(c, m);
        r.key = id.into();
        // what he answered, and the way to it
        if m.b("reply")
            && let Some(of) = c.room().l("messages").iter().find(|x| x.s("id") == m.s("reply"))
        {
            let (who, said) = (sender(c, of), brief(of.s("text"), 60));
            r.title = say!(l, "Answers {who}: “{said}”", "رد على {who}: «{said}»");
            r.note = cmd(&["to-msg", "", of.s("id")]);
        }
        aide::asked(s, c, m);
        if m.b("steer") {
            steer::became(s, c, m);
        }
    } else {
        let re = strs(m.l("re"));
        let who = names(l, &re);
        let mut note = vec![];
        if !re.is_empty() {
            note.push(if m.b("order") {
                say!(l, "asks {who}", "يطلب من {who}")
            } else if m.s("about") == "plan" {
                say!(l, "reviews {who}'s plan", "يراجع خطة {who}")
            } else {
                say!(l, "answers {who}", "يرد على {who}")
            });
        }
        let ok = m.at("ok").as_bool();
        if let Some(ok) = ok {
            note.push(if ok { l.t("agrees", "موافق") } else { l.t("disagrees", "معترض") }.into());
        }
        if !tag.is_empty() {
            note.push(tag.into());
        }
        let via = m.at("work").s("via");
        // beside the code he may ask a model by itself: then it speaks for itself, not for a member
        let alone = !via.is_empty() && !m.at("code").is_null();
        if !via.is_empty() && !alone {
            note.push(say!(l, "written by {via}", "كتبه {via}"));
        }
        if by {
            let mood = match ok {
                Some(true) => "agree",
                Some(false) => "object",
                None if m.b("report") => "proud",
                None => "idle",
            };
            let r = s.add("from").title(c.name(from)).note(note.join(" · ")).who(from, mood);
            r.side = at;
            r.tone = ok.map_or("", |ok| if ok { "good" } else { "you" });
            r.menu = menu(c, m);
            r.key = id.into();
            if alone {
                r.title = crate::md::sided(via.to_string());
                r.who = String::new();
            }
        } else {
            // the app's own lines are quiet
            let r = s.row("dot", "", at);
            r.text = crate::md::plain(&c.said(m.s("text").trim()));
            r.key = id.into();
        }
        if by {
            // the owner's talk shows what a note between them is about, and the rest of it when he presses
            match opening(m.s("text")).filter(|_| between(m)) {
                Some(short) => {
                    let key = format!("m-{id}t");
                    let open = s.kept.opened(&key) == Some(true);
                    if !open && !short.is_empty() {
                        s.say(&short);
                    }
                    let title = if open {
                        l.t("Show less", "اختصرها")
                    } else {
                        l.t("Read all of it", "اقرأها كاملة")
                    };
                    s.fold(&key, title, false, |_| {});
                    if open {
                        body(s, c, m);
                    }
                }
                None => body(s, c, m),
            }
            aide::answered(s, c, m);
        } else {
            aide::lost(s, c, m);
        }
    }
    for o in m.l("order") {
        let note: Vec<&str> = [o.s("file"), o.s("size")].into_iter().filter(|x| !x.is_empty()).collect();
        s.row("dot", o.s("title"), note.join(" · "));
    }
    let w = m.at("work");
    if w.b("n") {
        let (n, t) = (steps_n(l, w.n("n") as usize), clock(w.n("ms") as i64));
        s.fold(&format!("m-{id}w"), say!(l, "{n} in {t}", "{n} في {t}"), false, |s| {
            council::step_list(s, l, w, true)
        });
    } else if w.n("ms") > 5000.0 {
        let t = clock(w.n("ms") as i64);
        s.dim(&say!(l, "Took {t}", "أخذ {t}"));
    }
    hub::used(s, c, w.l("tools"));
    if m.b("reqs") {
        let n = m.l("reqs").len();
        s.fold(&format!("m-{id}r"), say!(l, "Requirements ({n})", "المتطلبات ({n})"), false, |s| {
            reqs(s, m.l("reqs"))
        });
    }
    let cover = m.l("coverage");
    if !cover.is_empty() {
        let (met, n) = (cover.iter().filter(|x| x.b("ok")).count(), cover.len());
        s.fold(
            &format!("m-{id}c"),
            say!(l, "{met} of {n} requirements proved", "تحقق {met} من {n} متطلبات"),
            met < n,
            |s| reqs(s, cover),
        );
    }
    let mut pics = vec![];
    if let Some(shots) = m.at("shots").as_object() {
        for (size, f) in shots.iter().rev() {
            let label = match size.as_str() {
                "phone" => l.t("The page on a phone", "الصفحة على الجوال"),
                "tablet" => l.t("The page on a tablet", "الصفحة على التابلت"),
                "dark" => l.t("The page in the dark theme", "الصفحة بالمظهر الداكن"),
                _ => l.t("The page on a computer", "الصفحة على الكمبيوتر"),
            };
            pics.extend(c.pic(f.as_str().unwrap_or(""), label).map(|p| Pic { tall: size == "phone", ..p }));
        }
    }
    pics.extend(c.pic(m.s("image"), ""));
    pics.extend(
        strs(m.l("files")).into_iter().filter(|f| is_picture(f)).filter_map(|f| c.pic(&format!("output/{f}"), f)),
    );
    for l in pics.chunks(3) {
        s.add("pics").pics = l.to_vec();
    }
    for g in m.l("plan") {
        s.row("dot", g.s("title"), c.name(g.s("member"))).who(g.s("member"), "idle");
    }
    let mut files = vec![];
    if m.b("file") {
        let f = m.s("file");
        files.push(act(crate::names::file(f), cmd(&["open", f])).icon("file"));
    }
    files.extend(
        strs(m.l("files"))
            .into_iter()
            .filter(|f| !is_picture(f))
            .map(|f| act(f, cmd(&["open", &format!("output/{f}")])).icon("file")),
    );
    for l in files.chunks(3) {
        s.acts(l.to_vec());
    }
    let checks = m.l("checks");
    if !checks.is_empty() {
        let (bad, n) = (checks.iter().filter(|x| !x.b("ok")).count(), checks.len());
        let title = if bad > 0 {
            say!(l, "{bad} of {n} conditions are not met", "{bad} من {n} شروط غير مطابقة")
        } else {
            say!(l, "Every condition is met ({n})", "كل الشروط مطابقة ({n})")
        };
        s.fold(&format!("m-{id}k"), title, bad > 0, |s| {
            for x in checks {
                s.row(if x.b("ok") { "ok" } else { "bad" }, x.s("need"), x.s("note"));
            }
        });
    }
    let asked = if by && m.b("ask") {
        c.room().l("messages").iter().find(|x| x.s("id") == m.s("ask")).map_or("", |x| x.s("wants"))
    } else {
        ""
    };
    match asked {
        "better" => {
            s.acts([act(l.t("Put it in the box", "حطه في الصندوق"), cmd(&["take-words", id])).icon("pen")]);
        }
        "digest" => {
            s.acts([act(l.t("Open a new chat with it", "افتح به محادثة جديدة"), "carry-open").icon("talk")]);
        }
        _ => {}
    }
    // all of it belongs to who said it
    if by {
        s.rows[begun..].iter_mut().for_each(|r| r.rail = from.into());
    }
}
/// Who said it, as he is called here.
pub fn sender(c: &Ctx, m: &Value) -> String {
    match m.s("from") {
        "user" => c.t("you", "كلامك"),
        x if IDS.contains(&x) => c.name(x).into(),
        _ => c.t("Batriq", "بطريق"),
    }
}
/// The messages he pinned, each with the way to it.
pub fn pinned(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let all: Vec<&Value> =
        c.room().l("pins").iter().filter_map(|p| c.room().l("messages").iter().find(|m| m.at("id") == p)).collect();
    if all.is_empty() {
        return;
    }
    s.head(l.t("Pinned", "المثبّتة"));
    for m in all {
        let id = m.s("id");
        s.row("pin", brief(m.s("text"), 140), format!("{} · {}", sender(c, m), c.when(m.at("at"))))
            .act(act(l.t("Go to it", "روح لها"), cmd(&["to-msg", "", id])))
            .menu = vec![act(l.t("Unpin", "ألغِ التثبيت"), cmd(&["pin-msg", id, "off"]))];
    }
    s.gap(14.0);
}
/// Where this chat left the one it came from.
fn parting(s: &mut Sheet, c: &Ctx) {
    let (l, o) = (c.l, c.room().at("origin"));
    let there = c.e.see(|r| r.get(o.s("room")).is_some());
    let t = c.called(o.s("room"), o.s("title"));
    let r = s.row(
        "back",
        say!(l, "From “{t}”", "من محادثة «{t}»"),
        if there {
            l.t("What is above was copied from it, and it stays as it was.", "اللي فوق منسوخ منها، وهي باقية كما كانت.")
        } else {
            l.t("What is above was copied from it. It was deleted since.", "اللي فوق منسوخ منها. انحذفت بعدها.")
        },
    );
    if there {
        r.act(act(l.t("Go back to it", "ارجع لها"), cmd(&["to-msg", o.s("room"), o.s("message")])));
    }
    s.line();
}
/// What stood after this message when he went back to it.
fn asides(s: &mut Sheet, c: &Ctx, after: &str) {
    let l = c.l;
    for a in c.room().l("asides").iter().filter(|a| a.s("after") == after) {
        let n = messages(l, a.l("messages").len());
        let r = s.row(
            "back",
            say!(l, "Put aside from here: {n}", "على جنب من هنا: {n}"),
            say!(l, "Since {}. Nothing of it was deleted.", "من {}. ما انحذف منها شيء.", c.when(a.at("at"))),
        );
        if c.idle() {
            r.act(act(l.t("Bring it back", "رجّعها"), cmd(&["aside-back", a.s("at")])));
        }
    }
}
fn messages(l: Lang, n: usize) -> String {
    many(l, n, ("message", "messages"), ("رسالة", "رسالتين", "رسائل", "رسالة"))
}
/// Before a talk goes back to a message: what goes aside, and what the files would do.
pub fn rewinding(s: &mut Sheet, c: &Ctx, r: &batriq_engine::rewind::Rewind) {
    let l = c.l;
    s.lead(l.t("Go back to this message", "ترجع المحادثة إلى هذه الرسالة"), format!("«{}»", r.text));
    if r.messages > 0 {
        let (n, t) = (messages(l, r.messages), r.tasks);
        let with = if t > 0 {
            let t = many(l, t, ("task", "tasks"), ("مهمة", "مهمتين", "مهام", "مهمة"));
            say!(l, " with {t}", " ومعها {t}")
        } else {
            String::new()
        };
        s.row(
            "back",
            say!(l, "Goes aside: {n}{with}", "تروح على جنب: {n}{with}"),
            l.t(
                "They stay with this talk, and one press brings them back. The members no longer read them.",
                "تبقى مع المحادثة وترجع بضغطة. والأعضاء ما عاد يقرونها.",
            ),
        );
    } else {
        s.row("ok", l.t("This is the last message", "هذه آخر رسالة"), "");
    }
    let changed =
        r.files.as_ref().map(|(_, e)| e).filter(|e| !(e.back.is_empty() && e.again.is_empty() && e.away.is_empty()));
    match changed {
        Some(e) => {
            s.head(l.t("If the files go back too", "إذا رجعت الملفات معها"));
            history::effect_rows(s, l, e);
            s.dim(l.t(
                "How they are now is kept first, in the timeline. What a command did outside the files does not go back.",
                "وضعها الآن ينحفظ أولاً في الخط الزمني. واللي سوّاه أمر خارج الملفات ما يرجع.",
            ));
        }
        None => {
            s.dim(l.t(
                "The files are as they were at this message, or no copy was kept since. They stay as they are.",
                "الملفات مثل ما كانت عند هذه الرسالة، أو ما انحفظت لها نسخة بعدها. تبقى كما هي.",
            ));
        }
    }
    if !c.idle() {
        s.row(
            "clock",
            l.t("The team is working now", "الفريق يشتغل الحين"),
            l.t("Going back is open after they finish or you pause them.", "الرجوع ينفتح بعد ما يخلصون أو توقفهم."),
        );
        return s.acts([act(l.t("Close", "إغلاق"), "shut")]);
    }
    let mut a = vec![];
    if r.messages > 0 {
        a.push(act(l.t("Only the talk", "المحادثة فقط"), cmd(&["rewind", &r.message, ""])).go());
    }
    if changed.is_some() {
        a.push(act(l.t("The talk and the files", "المحادثة والملفات"), cmd(&["rewind", &r.message, "files"])));
    }
    a.push(act(l.t("Cancel", "إلغاء"), "shut"));
    s.acts(a);
}
/// Where this talk goes: every other project, one line for each.
pub fn moving(s: &mut Sheet, c: &Ctx, id: &str) {
    let l = c.l;
    s.lead(
        l.t("Move the talk to another project", "انقل المحادثة إلى مشروع ثاني"),
        l.t(
            "What was said goes there with its pictures. This one is archived with its tasks, and no file of either project changes.",
            "ينتقل الكلام هناك ومعه صوره. وهذه تتأرشف ومعها مهامها، وما يتغير ملف في أي مشروع.",
        ),
    );
    let all = c.e.see(|r| r.other_projects(id));
    if all.is_empty() {
        s.dim(l.t("There is no other project.", "ما فيه مشروع ثاني."));
    }
    for (room, title) in all.iter().take(60) {
        s.row("folder", c.called(room, title), "")
            .act(act(l.t("Move it here", "انقلها هنا"), cmd(&["move-talk", id, room])));
    }
    s.acts([act(l.t("Cancel", "إلغاء"), "shut")]);
}
/// The key what he searches for in the talk is kept under.
pub const FIND: &str = "find-talk";
pub fn page(s: &mut Sheet, c: &Ctx, x: &batriq_core::scene::Scene) {
    let l = c.l;
    let all = c.room().l("messages");
    let q = s.kept.text(FIND).trim().to_lowercase();
    if all.is_empty() && c.k.working().is_empty() {
        s.gap(30.0);
        s.empty(
            "chatgpt",
            "listen",
            l.t("Nothing said yet", "ما قالوا شيئاً بعد"),
            l.t("Write to them below, and all they say shows here.", "اكتب لهم تحت، ويطلع كلامهم هنا كامل."),
            vec![],
        );
        return;
    }
    let before = s.rows.len();
    // while he searches, every message stands for itself
    let fails = if q.is_empty() { fails::all(c.room()) } else { vec![] };
    let told: HashMap<&str, usize> =
        fails.iter().enumerate().flat_map(|(i, f)| f.messages().map(move |m| (m.s("id"), i))).collect();
    let from = c.room().at("origin");
    let mut left = !from.is_null() && q.is_empty();
    for m in all.iter().filter(|m| q.is_empty() || m.s("text").to_lowercase().contains(&q)) {
        // times are written one way everywhere, so they stand in order as they are
        if left && m.s("at") >= from.s("at") {
            left = false;
            parting(s, c);
        }
        match told.get(m.s("id")).map(|i| &fails[*i]) {
            Some(f) if f.place() == m.s("id") => f.line(s, c),
            Some(_) => {}
            None => message(s, c, m),
        }
        if q.is_empty() {
            asides(s, c, m.s("id"));
        }
    }
    if left {
        parting(s, c);
    }
    if !q.is_empty() {
        if s.rows.len() == before {
            s.dim(l.t("Nothing by those words.", "ما لقينا هذا الكلام."));
        }
        return;
    }
    council::live(s, c, x);
    s.gap(16.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_long_note_is_begun_and_a_short_one_is_whole() {
        assert_eq!(opening("كتبت index.html."), None);
        assert_eq!(opening("سطر\nسطر\nسطر"), None);
        let note = "يا ChatGPT، أحتاج منك:\n\n```js\nconst secret = 1;\n```\nأضف الدالة total إلى db.mjs لأن الصفحة تناديها. وهذا كلام بعدها.\n- سطر\n- سطر";
        let short = opening(note).unwrap();
        assert_eq!(short, "يا ChatGPT، أحتاج منك: أضف الدالة total إلى db.mjs لأن الصفحة تناديها.");
        let short = opening(&"كلمة ".repeat(400)).unwrap();
        assert!(short.ends_with('…') && short.chars().count() <= 181, "{short}");
        assert_eq!(opening("```js\nlet a = 1;\n```").as_deref(), Some(""), "code alone has no beginning to show");
    }
    #[test]
    fn only_what_they_write_to_each_other_is_shortened() {
        let is = |m: Value| between(&m);
        assert!(is(json!({ "from": "claude", "re": ["gemini"], "task": "t" })));
        assert!(is(json!({ "from": "claude", "checks": [] })), "what a reviewer sends back");
        assert!(is(json!({ "from": "chatgpt", "file": "drafts/a.js" })));
        assert!(!is(json!({ "from": "claude", "ask": "m", "re": ["gemini"] })), "an answer to the owner");
        assert!(!is(json!({ "from": "claude", "report": true, "file": "a" })));
        assert!(!is(json!({ "from": "claude", "task": "t" })), "an opinion is said to everybody");
        assert!(!is(json!({ "from": "user", "file": "a" })));
    }
}
