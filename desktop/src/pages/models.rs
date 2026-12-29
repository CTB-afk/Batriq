//! Models beside the members' subscriptions: on this computer or a service he has a key for, who they stand in for, and which project may use them.
use super::*;
use batriq_core::link::{Caps, Link, Maker, Place, Reach};
use batriq_core::model::Who;
use batriq_engine::links::Via;
use batriq_system::api::Offered;

pub const FIND: &str = "lm-find";
/// One that is being added, or changed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Adding {
    pub link: Link,
    pub list: Option<Vec<Offered>>,
    pub says: String,
}
/// The services of one kind, in the order they are shown.
pub fn makers(here: bool) -> Vec<Maker> {
    if here {
        vec![Maker::Ollama, Maker::LmStudio, Maker::LmsCli, Maker::LlamaCpp]
    } else {
        vec![Maker::OpenRouter, Maker::Anthropic, Maker::OpenAi, Maker::Gemini, Maker::OpenCode, Maker::Custom]
    }
}
/// One of this kind that nothing is written in yet.
pub fn blank(maker: Maker) -> Link {
    Link { maker, url: maker.url().into(), ..Default::default() }
}
/// The model a press is about: by its own id, or by its place in a list where the first is none.
pub fn meant<'a>(r: &'a batriq_engine::Rooms, p: &[String]) -> Option<&'a Link> {
    let at = |i: usize| p.get(i).map_or("", String::as_str);
    if at(0) == "lm-stand" {
        return if at(2) == "on" { r.link(at(1)) } else { None };
    }
    let i: usize = at(if at(0) == "lm-seat" { 2 } else { 1 }).parse().ok()?;
    r.set.links.get(i.checked_sub(1)?)
}
fn short(l: Lang, n: f64) -> String {
    let k = (n / 1000.0).round();
    if n >= 1_000_000.0 {
        let m = (n / 100_000.0).round() / 10.0;
        say!(l, "{m} million tokens", "{m} مليون رمز")
    } else {
        say!(l, "{k} thousand tokens", "{k} ألف رمز")
    }
}
/// Where what is sent to it goes, in words.
pub fn place(c: &Ctx, x: &Link) -> String {
    let h = x.host();
    match x.place() {
        Place::Here => c.t("On this computer", "على جهازك"),
        Place::Near => say!(c.l, "On your network, {h}", "على شبكتك، {h}"),
        Place::Far => say!(c.l, "Outside service, {h}", "خدمة خارجية، {h}"),
    }
}
/// What its service says it can do. What it does not say is not guessed.
pub fn can(c: &Ctx, x: &Caps) -> String {
    let l = c.l;
    let mut out = vec![];
    match x.context {
        Some(n) => {
            let n = short(l, n);
            out.push(say!(l, "reads up to {n}", "يقرأ إلى {n}"));
        }
        None => out.push(c.t("its size is not told", "حجمه غير معلن")),
    }
    out.push(match x.images {
        Some(true) => c.t("sees pictures", "يشوف الصور"),
        Some(false) => c.t("text only", "نص فقط"),
        None => c.t("pictures: not told", "الصور: غير معلن"),
    });
    match x.loaded {
        Some(true) => out.push(c.t("in memory now", "محمّل في الذاكرة الآن")),
        Some(false) => out.push(c.t("it is loaded with the first turn", "يتحمّل مع أول دور")),
        None => {}
    }
    if let (Some(a), Some(b)) = (x.price_in, x.price_out) {
        let two = |n: f64| format!("{n:.2}");
        let (a, b) = (two(a), two(b));
        out.push(if a == "0.00" && b == "0.00" {
            c.t("free there", "مجاني هناك")
        } else {
            say!(l, "${a} read and ${b} written, for each million", "كل مليون رمز: ‎${a} قراءة و‎${b} كتابة")
        });
    }
    out.join(" · ")
}
/// How it did with the three small questions.
fn did(c: &Ctx, x: &Link) -> Option<String> {
    let q = &x.quiz;
    if q.at == 0 || q.model != x.model {
        return None;
    }
    let one = |name: &str, ok: Option<bool>| {
        let how = if ok == Some(true) { c.t("right", "صح") } else { c.t("wrong", "غلط") };
        format!("{name}: {how}")
    };
    let l = [
        one(c.l.t("Arabic", "عربي"), q.arabic),
        one(c.l.t("English", "إنجليزي"), q.english),
        one(c.l.t("a table", "جدول"), q.table),
    ];
    let (all, s) = (l.join(" · "), format!("{:.1}", q.ms as f64 / 1000.0));
    Some(say!(c.l, "Tried: {all}. The first answer took {s} s", "التجربة: {all}. أول رد أخذ {s} ث"))
}
fn row(s: &mut Sheet, c: &Ctx, x: &Link, tired: Option<&str>) {
    let l = c.l;
    let bad = x.caps.ok == Some(false) || tired.is_some();
    let (icon, note) = if bad {
        ("clock", c.said(tired.unwrap_or(&x.caps.why)))
    } else {
        let made = if x.maker == Maker::Custom { String::new() } else { format!(" · {}", x.maker.name()) };
        (if x.caps.ok.is_none() { "ring" } else { "ok" }, {
            let tried = did(c, x).map_or(String::new(), |d| format!("\n{d}"));
            format!("{}{made} · {}{tried}", place(c, x), can(c, &x.caps))
        })
    };
    let title = if x.name.is_empty() { x.model.clone() } else { format!("{} · {}", x.name, x.model) };
    let r = s.row(icon, title, note).act(act(l.t("Try it", "جرّبه"), cmd(&["lm-try", &x.id])));
    let ask = act(l.t("Test it with three questions", "اختبره بثلاثة أسئلة"), cmd(&["lm-quiz", &x.id]));
    r.menu(ask.icon("find"));
    r.menu(act(l.t("Change", "عدّله"), cmd(&["lm-edit", &x.id])).icon("pen"));
    r.menu(
        act(
            l.t("Take it away", "شيله"),
            sure_risk(
                l.t("Take this model away?", "تشيل هذا النموذج؟"),
                l.t(
                    "Its key is deleted from this computer. The model itself and your account there stay as they are.",
                    "ينحذف مفتاحه من جهازك. النموذج نفسه وحسابك هناك يبقون مثل ما هم.",
                ),
                l.t("Take it away", "شيله"),
                &cmd(&["lm-drop", &x.id]),
            ),
        )
        .risk(),
    );
}
pub fn page(s: &mut Sheet, c: &Ctx) {
    if c.ui.path.get(1).is_some_and(|p| p == "add") {
        return add(s, c);
    }
    let l = c.l;
    s.lead(
        l.t("More models", "نماذج إضافية"),
        l.t(
            "Models on this computer, or services you have a key for. They stand in for a member who stopped, or all the time. You need none of them.",
            "نماذج على جهازك، أو خدمات عندك مفتاحها. تشتغل مكان عضو إذا وقف، أو دائماً. وتقدر تستغني عنها كلها.",
        ),
    );
    let (all, standby, light, out) = c.e.see(|r| {
        let tired = |x: &Link| r.tired_of(&x.id).map(|b| b.why.clone());
        let all: Vec<(Link, Option<String>)> = r.set.links.iter().map(|x| (x.clone(), tired(x))).collect();
        (all, r.set.standby.clone(), r.set.light.clone(), r.wide())
    });
    let new = act(l.t("Add a model", "أضف نموذجاً"), "lm-new").icon("plus");
    let look = act(l.t("See what is on this computer", "شف الموجود على جهازك"), "lm-around").icon("find");
    if all.is_empty() {
        s.row(
            "ring",
            l.t("None yet", "ما فيه شيء بعد"),
            l.t(
                "Ollama, LM Studio and llama.cpp work without internet once their model is there.",
                "Ollama وLM Studio وllama.cpp تشتغل بدون إنترنت إذا كان نموذجها منزّلاً عندك.",
            ),
        );
        s.acts([new.go(), look]);
        around(s, c);
        return;
    }
    s.head(l.t("Connected", "المتصلة"));
    all.iter().for_each(|(x, tired)| row(s, c, x, tired.as_deref()));
    s.acts([new, look]);
    around(s, c);
    s.line();
    s.head(l.t("When a member stops", "إذا وقف عضو"));
    s.dim(l.t(
        "The first that is allowed and answers takes his turns, and each reply says who wrote it. He comes back as soon as he can.",
        "أول واحد مسموح ويرد يأخذ دوره، وكل رد مكتوب عليه من كتبه. والعضو يرجع أول ما يقدر.",
    ));
    let find = |id: &str| all.iter().find(|x| x.0.id == id).map(|x| &x.0);
    let where_to = |x: &Link| {
        if x.here() {
            c.t("In every project, as it is on this computer", "في كل المشاريع، لأنه على جهازك")
        } else if out == 0 {
            c.t("In no project yet. Allow it in the project's plan.", "ولا مشروع سمحت له بعد. اسمح له من خطة المشروع.")
        } else {
            say!(l, "Only in the projects you allowed: {out}", "في المشاريع اللي سمحت لها فقط: {out}")
        }
    };
    for (i, x) in standby.iter().filter_map(|id| find(id)).enumerate() {
        let r = s.row("ok", format!("{}. {}", i + 1, x.label()), where_to(x));
        r.act(act(l.t("Take out", "شيله من البدلاء"), cmd(&["lm-stand", &x.id, ""])));
        if i > 0 {
            r.menu(act(l.t("Before the others", "خله الأول"), cmd(&["lm-stand", &x.id, "first"])));
        }
    }
    for (x, _) in all.iter().filter(|x| !standby.contains(&x.0.id)) {
        s.row("ring", x.label(), l.t("Not a stand-in", "ليس من البدلاء"))
            .act(act(l.t("Let it stand in", "خله بديلاً"), cmd(&["lm-stand", &x.id, "on"])));
    }
    s.line();
    let names = |none: String| std::iter::once(none).chain(all.iter().map(|x| x.0.label().to_string())).collect();
    let at = |id: Option<&String>| id.and_then(|id| all.iter().position(|x| x.0.id == *id)).map_or(0, |i| i as i32 + 1);
    s.choice(
        "lm-light",
        l.t("Light pieces of work", "المهام الخفيفة"),
        l.t(
            "The team marks them in the plan. The model you choose does them, and your usage stays for the harder ones. If it fails once, the member does it himself.",
            "الفريق يعلّمها في الخطة. يعملها النموذج اللي تختاره، وتبقى حصتك للأصعب. وإذا تعثر مرة، يعملها العضو بنفسه.",
        ),
        names(c.t("The members themselves", "الأعضاء نفسهم")),
        at(light.as_ref()),
    )
    .look = "list";
    let seats = c.e.see(|r| Who::MEMBERS.map(|m| (m, r.set.seats.get(&m).cloned())));
    s.fold(
        "lm-seats",
        l.t("Always in a member's place", "مكان عضو دائماً"),
        seats.iter().any(|x| x.1.is_some()),
        |s| {
            for (m, id) in &seats {
                s.choice(
                    &cmd(&["lm-seat", m.id()]),
                    m.name(),
                    "",
                    names(c.t("He himself", "هو نفسه")),
                    at(id.as_ref()),
                )
                .look = "list";
            }
        },
    );
    s.dim(l.t(
        "A stand-in gets text and answers with text: it does not open the project's folder, run commands or search. If one model stands in for two members, its review of its own work is not a second opinion.",
        "البديل يستلم نصاً ويرد بنص: ما يفتح مجلد المشروع، ولا يشغّل أوامر، ولا يبحث. وإذا كان نموذج واحد مكان عضوين، فمراجعته لعمله ليست رأياً ثانياً.",
    ));
    sense(s, c, &all);
}
/// The programs for models, and how each of them stands. Shown once he has looked.
fn around(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let Some(all) = &c.ui.around else { return };
    s.card("", |s| {
        for x in all {
            let (icon, note) = match (x.maker.cli(), &x.at, x.models) {
                (true, None, _) => ("ring", c.t("Not found on this computer", "ما لقيناه على جهازك")),
                (true, Some(_), _) => {
                    let v = x.version.as_deref().unwrap_or("");
                    let far = if x.maker == Maker::OpenCode {
                        l.t(
                            ". What is asked goes to the service of the model you choose",
                            ". والسؤال يروح إلى خدمة النموذج اللي تختاره",
                        )
                    } else {
                        ""
                    };
                    ("ok", say!(l, "Installed {v}{far}", "مثبت {v}{far}"))
                }
                (_, _, None) => (
                    "ring",
                    c.t(
                        "Not running, or not installed. Open it and look again.",
                        "مقفل أو غير مثبت. افتحه وشف مرة ثانية.",
                    ),
                ),
                (_, _, Some(0)) => ("you", c.t("Running, with no model in it", "شغّال، وما فيه نموذج")),
                (_, _, Some(n)) => (
                    "ok",
                    many(
                        l,
                        n,
                        ("model, and it is running", "models, and it is running"),
                        ("نموذج، وهو شغّال", "نموذجان، وهو شغّال", "نماذج، وهو شغّال", "نموذجاً، وهو شغّال"),
                    ),
                ),
            };
            let r = s.row(icon, x.maker.name(), note);
            if icon == "ok" {
                r.act(act(l.t("Add from it", "أضف منه"), cmd(&["lm-new", "", x.maker.name()])));
            }
        }
        s.dim(l.t("Nothing was installed, started or asked.", "ما ثبّتنا شيء، ولا شغّلنا شيء، ولا سألنا أي نموذج."));
    });
}
/// Finding by meaning, with a small model that he has on this computer already.
fn sense(s: &mut Sheet, c: &Ctx, all: &[(Link, Option<String>)]) {
    let l = c.l;
    if !all.iter().any(|x| x.0.here()) {
        return;
    }
    s.line();
    s.head(l.t("Finding by meaning", "البحث بالمعنى"));
    if let Some(x) = c.e.see(|r| r.set.sense.clone()) {
        let (read, of) = c.e.sensed();
        let note = if read < of {
            say!(l, "Read {read} of {of} pieces of your files so far", "قرأ {read} من {of} قطعة من ملفاتك للحين")
        } else {
            c.t("It has read the files of your projects, on this computer alone", "قرأ ملفات مشاريعك، على جهازك وحده")
        };
        s.row(if read < of { "on" } else { "ok" }, x.model.as_str(), note)
            .act(act(l.t("Stop it", "أوقفه"), cmd(&["sense-set", "", ""])));
        return;
    }
    s.dim(l.t(
        "A small embedding model on this computer finds what means the same in other words. Without it the search goes by words and what is close to them.",
        "نموذج تضمين (embedding) صغير على جهازك يلقى ما له نفس المعنى بكلمات ثانية. وبدونه يبحث التطبيق بالكلمات وما يقاربها.",
    ));
    match &c.ui.sensers {
        None => s.acts([act(l.t("See which you have", "شف المتوفر عندك"), "sense-look").icon("find")]),
        Some(l_) if l_.is_empty() => {
            s.row(
                "ring",
                l.t("None of your programs has one", "ما فيه نموذج منها في برامجك"),
                l.t("You can get one from inside Ollama or LM Studio.", "تقدر تنزّل واحداً من داخل Ollama أو LM Studio."),
            )
            .act(act(l.t("Look again", "شف مرة ثانية"), "sense-look"));
        }
        Some(l_) => {
            for (id, of, model) in l_ {
                s.row("dot", model.as_str(), of.as_str())
                    .act(act(l.t("Use it", "استعمله"), cmd(&["sense-set", id, model])));
            }
        }
    }
}
/// The box for its key.
fn key(s: &mut Sheet, c: &Ctx, x: &Link) {
    let (l, own) = (c.l, x.maker.own());
    let f = s.field(
        "lm-key",
        if own {
            l.t("Its key, if it has one", "مفتاحه، إن كان له مفتاح")
        } else {
            l.t("Your key", "مفتاحك")
        },
        if x.key {
            l.t("Kept. Write another only to change it.", "محفوظ. اكتب غيره فقط إذا بتغيّره.")
        } else {
            l.t("Kept locked on this computer, and not shown again", "ينحفظ مقفلاً على جهازك، وما يظهر بعدها")
        },
    );
    f.look = "hidden";
}
fn add(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let Some(a) = &c.ui.adding else { return };
    let x = &a.link;
    let old = !x.id.is_empty();
    let own = x.maker.own();
    s.lead(
        if old {
            l.t("Change the model", "عدّل النموذج")
        } else {
            l.t("Add a model", "أضف نموذجاً")
        },
        l.t("Where does it run?", "وين يشتغل؟"),
    );
    if !old {
        s.choice(
            "lm-where",
            "",
            "",
            vec![c.t("On this computer", "على جهازك"), c.t("An outside service", "خدمة خارجية")],
            i32::from(!own),
        );
        let l2 = makers(own);
        let names = l2.iter().map(|m| if *m == Maker::Custom { c.t("Other", "غيرها") } else { m.name().into() });
        s.choice(
            "lm-maker",
            if own { l.t("The program", "البرنامج") } else { l.t("The service", "الخدمة") },
            if own {
                if x.maker.cli() {
                    c.t(
                        "It is asked by its command line, without its server. It needs a model you got already.",
                        "يُسأل من سطر الأوامر بدون تشغيل خادمه. ويحتاج نموذجاً منزّلاً عندك.",
                    )
                } else {
                    c.t("It has to be running, with a model in it.", "لازم يكون شغالاً وفيه نموذج.")
                }
            } else if x.maker == Maker::OpenCode {
                c.t(
                    "Your request and the files of the task go through OpenCode to the service of the model you choose, on your account there. It gets no tool: it writes, and touches no file.",
                    "يمر طلبك وملفات المهمة عبر OpenCode إلى خدمة النموذج اللي تختاره، وعلى حسابك هناك. وما نعطيه أي أداة: يكتب رداً فقط، وما يلمس ملفاً.",
                )
            } else if x.maker == Maker::Custom {
                c.t("Any service that speaks as OpenAI's does.", "أي خدمة تتكلم بطريقة OpenAI.")
            } else {
                let h = x.host();
                say!(
                    l,
                    "Your request and the files of the task go to {h}, and it costs on your account there.",
                    "يوصل طلبك وملفات المهمة إلى {h}، والتكلفة على حسابك هناك."
                )
            },
            names.collect(),
            l2.iter().position(|m| *m == x.maker).unwrap_or(0) as i32,
        )
        .look = "";
    }
    if x.maker.cli() {
        let at = batriq_system::cli::command(x).and_then(|l| l.into_iter().next());
        let (icon, note) = match &at {
            Some(p) => ("ok", p.clone()),
            None => ("ring", c.t("Not found in its usual place", "ما لقيناه في مكانه المعتاد")),
        };
        let r = s.row(icon, x.maker.name(), note);
        r.act(act(l.t("Choose its file", "اختر ملفه"), "lm-tool").icon("file"));
    }
    if (own && !x.maker.cli()) || x.maker == Maker::Custom {
        s.field("lm-url", l.t("Address", "العنوان"), "https://…/v1");
    }
    if !x.maker.cli() {
        key(s, c, x);
    }
    s.field(
        "lm-name",
        l.t("A name for it", "اسم يميّزه"),
        l.t("Example: work account. Two accounts are two names.", "مثال: حساب العمل. كل حساب باسمه."),
    );
    let ask = act(l.t("Connect and list its models", "اتصل واعرض نماذجه"), "lm-ask");
    let back = act(l.t("Cancel", "إلغاء"), cmd(&["go", "models"]));
    if !a.says.is_empty() {
        s.row("bad", c.said(&a.says), "");
    }
    let Some(list) = &a.list else {
        s.acts([ask.go(), back]);
        return;
    };
    s.acts([ask, back]);
    let find = s.kept.text(FIND);
    let word = find.trim().to_lowercase();
    let fits: Vec<&Offered> = list
        .iter()
        .filter(|m| word.is_empty() || m.id.to_lowercase().contains(&word) || m.name.to_lowercase().contains(&word))
        .collect();
    let n = list.len();
    s.card("", |s| {
        s.row(
            "ok",
            say!(l, "It answered. Models there: {n}", "اتصل. النماذج هناك: {n}"),
            if n == 0 {
                l.t(
                    "Get a model in the program first, then list again.",
                    "نزّل نموذجاً في البرنامج أول، ثم اعرضها مرة ثانية.",
                )
            } else {
                l.t("Choose the one to use.", "اختر اللي تبي تستخدمه.")
            },
        );
        if n > 8 {
            s.field(FIND, "", l.t("Search the models", "ابحث في النماذج"));
        }
        for m in fits.iter().take(30) {
            let now = old && m.id == x.model;
            // what the list does not say is found out when it is added
            let known = m.caps.context.is_some() || m.caps.images.is_some();
            let note = if known { can(c, &m.caps) } else { String::new() };
            let r = s.row(if now { "ok" } else { "dot" }, m.id.as_str(), note);
            r.act(act(if old { l.t("Keep this", "اعتمده") } else { l.t("Add it", "أضفه") }, cmd(&["lm-add", &m.id])));
        }
        let more = fits.len().saturating_sub(30);
        if more > 0 {
            s.dim(&say!(l, "{more} more. Write a word to find it.", "وباقي {more}. اكتب كلمة لتلقاه."));
        }
    });
}
/// In a project's plan: where its words may go. Only once there is something to choose between.
pub fn reach(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let id = c.ui.room.clone();
    let (now, any, far, local) = c.e.see(|r| {
        let far: Vec<String> =
            r.set.links.iter().filter(|x| !x.here()).map(|x| format!("{} ({})", x.label(), x.host())).collect();
        (r.get(&id).map(|x| x.reach).unwrap_or_default(), !r.set.links.is_empty(), far, r.set.local)
    });
    if !any && now == Reach::Usual {
        return;
    }
    s.fold(
        "reach",
        l.t("Where this project's data goes", "وين تروح بيانات هذا المشروع"),
        now != Reach::Usual,
        |s| {
            s.choice(
                "lm-reach",
                "",
                "",
                vec![
                    c.t("My computer only", "جهازي فقط"),
                    c.t("My accounts too", "حساباتي وجهازي"),
                    c.t("All I added", "كل ما أضفته"),
                ],
                [Reach::Here, Reach::Usual, Reach::Wide].iter().position(|x| *x == now).unwrap_or(1) as i32,
            );
            s.dim(if local {
                l.t(
                    "Local mode is on for all projects, so nothing leaves now.",
                    "الوضع المحلي مفعّل لكل المشاريع، فما يطلع شيء الآن.",
                )
            } else {
                match now {
                    Reach::Here => l.t(
                        "Only models on this computer, and no search. Your accounts are not asked.",
                        "النماذج اللي على جهازك فقط، وبدون بحث. وحساباتك ما تُسأل.",
                    ),
                    Reach::Usual => l.t(
                        "Your accounts, and models on this computer. Added services are shut out here.",
                        "حساباتك، والنماذج اللي على جهازك. الخدمات الإضافية ممنوعة هنا.",
                    ),
                    Reach::Wide => l.t(
                        "Your accounts, this computer, and the services you added.",
                        "حساباتك، وجهازك، والخدمات اللي أضفتها.",
                    ),
                }
            });
            if now == Reach::Wide && !far.is_empty() {
                s.dim(&far.join(l.t(", ", "، ")));
            }
            for m in c.team() {
                let Some(m) = Who::read(m) else { continue };
                let one = c.e.see(|r| {
                    let Some(room) = r.get(&id) else { return (None, true, true, false) };
                    let v = r.by_room(room, m);
                    let may = r.may_reach(now, &v);
                    let Via::Link(x) = &v else { return (None, may, true, false) };
                    let own = room.seats.get(&m).or(r.set.seats.get(&m)) == Some(x);
                    (r.link(x).map(|x| (x.label().to_string(), x.here())), may, own, true)
                });
                match one {
                    (_, false, ..) => {
                        let m = m.name();
                        s.row("ring", say!(l, "{m} is not asked here", "{m} ما ينسأل هنا"), "");
                    }
                    (Some((x, here)), _, own, true) => {
                        let note = match (own, here) {
                            (true, true) => c.t("Always, on this computer", "دائماً، على جهازك"),
                            (true, false) => c.t("Always, over the internet", "دائماً، عبر الإنترنت"),
                            (false, true) => c.t("Until he is back, on this computer", "إلى أن يرجع، على جهازك"),
                            (false, false) => c.t("Until he is back, over the internet", "إلى أن يرجع، عبر الإنترنت"),
                        };
                        let m = m.name();
                        s.row("ok", say!(l, "{x} in the place of {m}", "{x} مكان {m}"), note);
                    }
                    _ => {}
                }
            }
            seats(s, c, &id);
        },
    );
}
/// The added models this project may use, in the order they are chosen from.
pub fn allowed(r: &batriq_engine::Rooms, room: &str) -> Vec<Link> {
    let reach = r.get(room).map(|x| x.reach).unwrap_or_default();
    r.set.links.iter().filter(|x| r.may_reach(reach, &Via::Link(x.id.clone()))).cloned().collect()
}
/// Who sits in a member's place in this project alone.
fn seats(s: &mut Sheet, c: &Ctx, id: &str) {
    let l = c.l;
    let (all, now) = c.e.see(|r| (allowed(r, id), r.get(id).map(|x| x.seats.clone()).unwrap_or_default()));
    if all.is_empty() {
        return;
    }
    s.head(l.t("In this project alone", "في هذا المشروع وحده"));
    s.dim(l.t(
        "It holds from a member's next turn. What he is writing now is finished as it began.",
        "يبدأ من الدور الجاي للعضو. واللي يكتبه الآن يكمله كما بدأ.",
    ));
    for m in c.team() {
        let Some(m) = Who::read(m) else { continue };
        let mut names = vec![c.t("As in the other projects", "مثل باقي المشاريع"), c.t("He himself", "هو نفسه")];
        names.extend(all.iter().map(|x| x.label().to_string()));
        let at = match now.get(&m) {
            None => 0,
            Some(x) if x.is_empty() => 1,
            Some(x) => all.iter().position(|a| a.id == *x).map_or(0, |i| i as i32 + 2),
        };
        s.choice(&cmd(&["lm-room", m.id()]), m.name(), "", names, at).look = "list";
    }
}
