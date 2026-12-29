//! Tools he adds and ways to begin: what there is, what each may do, and what is stopped because he did not allow it.
//! It shows and passes on. Whether a tool may be used is decided in the engine, at the moment it is asked for.
use super::*;
use batriq_core::hub::{Halt, Need, Pack, READY, Sort, Source, Template, ToolDef, Two, ready};
use batriq_core::model::Rule;
use batriq_core::staff;
use batriq_core::words::brief;
use batriq_runtime::hub::Tryout;
use batriq_system::connect::{on_path, program_of};

/// The boxes of these pages. What is written in them is not kept when he leaves.
pub const FORM: &str = "hub-";
/// An add-on he is looking at before he takes it in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Review {
    pub text: String,
    pub pack: Pack,
    /// Lines that were taken out of its words.
    pub out: usize,
    pub sum: String,
    pub from: String,
    pub given: Vec<Need>,
    pub tries: Vec<Tryout>,
}
/// A server he is connecting.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Serving {
    pub source: Source,
    pub address: bool,
    /// How many secret values it is given.
    pub keys: usize,
    pub said: Option<Result<Vec<ToolDef>, String>>,
    /// He is on the page of the service now.
    pub signing: bool,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hub {
    pub review: Option<Review>,
    pub serving: Option<Serving>,
    /// A template made out of a project, before he keeps it.
    pub draft: Option<Template>,
    pub busy: bool,
    /// Why the key he wrote was not taken.
    pub refused: String,
}
fn ar(l: Lang) -> bool {
    l == Lang::Ar
}
pub fn need_words(l: Lang, n: Need) -> (&'static str, &'static str) {
    match n {
        Need::Read => (
            l.t("Read the project's files", "تقرأ ملفات المشروع"),
            l.t(
                "Only the file a member names, and never one you keep from them",
                "الملف اللي يطلبه العضو فقط، وما تشوف اللي منعته عنهم",
            ),
        ),
        Need::Write => (
            l.t("Write in the project", "تكتب في المشروع"),
            l.t(
                "Text files only, with a point to go back to before each",
                "ملفات نصية فقط، ومع نقطة رجوع قبل كل كتابة",
            ),
        ),
        Need::Web => (
            l.t("Reach the internet", "تتصل بالإنترنت"),
            l.t("Only the sites it names, and only to read", "المواقع اللي كتبتها بس، وللقراءة فقط"),
        ),
    }
}
fn tools_n(l: Lang, n: usize) -> String {
    many(l, n, ("tool", "tools"), ("أداة واحدة", "أداتين", "أدوات", "أداة"))
}
/// Why a tool is not to be used, in his words.
fn halt_said(l: Lang, h: &Halt) -> String {
    match h {
        Halt::Off => l.t("Stopped: it is switched off", "متوقفة: الأداة معطّلة"),
        Halt::Never => l.t("Stopped: you said no to it", "متوقفة: قلت لها لا"),
        Halt::Gone => l.t("Stopped: it is not there any more", "متوقفة: ما عادت موجودة"),
        Halt::Taken(Need::Read) => l.t("Stopped: it may not read the project", "متوقفة: ما عندها إذن القراءة"),
        Halt::Taken(Need::Write) => l.t("Stopped: it may not write in the project", "متوقفة: ما عندها إذن الكتابة"),
        Halt::Taken(Need::Web) => l.t("Stopped: it may not reach the internet", "متوقفة: ما عندها إذن الإنترنت"),
    }
    .into()
}
/// What kind of thing it is, how many tools, and how it stands now.
fn about(l: Lang, s: &Source) -> String {
    let kind = match s.sort {
        Sort::Addon => {
            let v = &s.version;
            say!(l, "Shut-in add-on, {v}", "إضافة معزولة، {v}")
        }
        Sort::Server => l.t("MCP server", "خادم MCP").to_string(),
        Sort::Ready => l.t("Connector, reads only", "موصل للقراءة فقط").to_string(),
    };
    let (n, stopped) = (tools_n(l, s.tools.len()), s.tools.iter().filter(|t| s.halted(&t.name).is_some()).count());
    let state = if !s.on {
        l.t("off, so nobody uses it", "معطّلة، فما يستخدمها أحد").to_string()
    } else if !s.lost.is_empty() {
        said(l, &s.lost)
    } else if stopped > 0 {
        say!(l, "stopped: {stopped}", "المتوقف منها: {stopped}")
    } else if s.tools.iter().all(|t| t.rule == Some(Rule::Allow)) {
        l.t("goes on without asking you", "تمشي بدون ما تسألك").to_string()
    } else {
        l.t("asks you each time", "تسألك كل مرة").to_string()
    };
    format!("{kind} · {n} · {state}")
}
/// What a tool was given or gave, on one line: names and values instead of braces.
fn flat(l: Lang, t: &str) -> String {
    match serde_json::from_str::<Value>(t) {
        Ok(Value::Object(m)) => {
            let one =
                |(k, v): (&String, &Value)| format!("{k}: {}", v.as_str().map_or_else(|| v.to_string(), String::from));
            m.iter().map(one).collect::<Vec<_>>().join(l.t(", ", "، "))
        }
        _ => t.split_whitespace().collect::<Vec<_>>().join(" "),
    }
}
fn sign(s: &Source) -> &'static str {
    if !s.on {
        "ring"
    } else if !s.lost.is_empty() {
        "you"
    } else {
        "ok"
    }
}
pub fn tools(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    s.lead(
        l.t("Tools", "الأدوات"),
        l.t(
            "What the members can ask for while they work. The app runs it with your leave, each by itself.",
            "أدوات يقدر الأعضاء يطلبونها وهم يشتغلون. التطبيق يشغّلها بإذنك، وكل وحدة لحالها.",
        ),
    );
    skills::tabs(s, l, 4);
    let (l_, local) = c.e.see(|r| (r.hub().to_vec(), r.set.local));
    let open = |s: &Source| go(l.t("Open", "افتحها"), &format!("skills/tool/{}", s.id));
    let mine: Vec<&Source> = l_.iter().filter(|s| s.sort != Sort::Ready).collect();
    if local && l_.iter().any(Source::leaves) {
        s.row(
            "you",
            l.t("Local mode is on", "الوضع المحلي مفعّل"),
            l.t(
                "Tools that could reach the internet are not used now.",
                "الأدوات اللي ممكن تتصل بالإنترنت ما تُستخدم الآن.",
            ),
        );
    }
    s.head(l.t("Yours", "المركّبة"));
    if mine.is_empty() {
        s.dim(l.t(
            "None yet. Look at one that comes with the app, or add one from a file.",
            "ما ركّبت شيئاً للحين. شوف وحدة جاهزة مع التطبيق، أو أضف وحدة من ملف.",
        ));
    }
    for x in mine {
        s.row(sign(x), x.name.get(ar(l)), about(l, x)).act(open(x));
    }
    s.acts([
        go(l.t("Add an add-on…", "أضف إضافة…"), "skills/tool-add").icon("plus"),
        act(l.t("Connect an MCP server…", "وصّل خادم MCP…"), cmd(&["mcp-new", ""])),
    ]);
    s.head(l.t("Connectors", "موصلات"));
    for id in READY {
        let Some(x) = ready(id) else { continue };
        if let Some(his) = l_.iter().find(|s| s.id == id) {
            s.row(sign(his), his.name.get(ar(l)), about(l, his)).act(open(his));
            continue;
        }
        let missing = program_of(id).filter(|p| on_path(p).is_none());
        if id == "figma" || (id == "gitlab" && missing.is_some()) {
            let note = if id == "figma" {
                x.about.get(ar(l))
            } else {
                l.t(
                    "Its program glab is not here, so it is read with a key you make there.",
                    "برنامجه glab غير موجود، فينقرأ بمفتاح تسويه أنت هناك.",
                )
            };
            let way = go(l.t("Connect it", "وصّله"), &format!("skills/keyed/{id}"));
            s.row("ring", x.name.get(ar(l)), note).act(way);
            continue;
        }
        let note = match missing {
            Some(p) => say!(
                l,
                "Not available: it needs the program {p} on this computer",
                "غير متاح: يحتاج برنامج {p} على جهازك"
            ),
            None => x.about.get(ar(l)).to_string(),
        };
        let r = s.row(if missing.is_some() { "ring" } else { "dot" }, x.name.get(ar(l)), note);
        if missing.is_none() {
            r.act(act(l.t("Switch it on", "شغّله"), cmd(&["hub-ready", id])));
        }
    }
    let far = |s: &mut Sheet, name: &str, note: &str| {
        if !l_.iter().any(|x| x.sort == Sort::Server && x.name.en.eq_ignore_ascii_case(name)) {
            s.row("ring", name, note).act(act(l.t("Connect it", "وصّله"), cmd(&["mcp-new", name])));
        }
    };
    far(
        s,
        "Blender",
        l.t(
            "Not connected. It goes in as an MCP server, by the add-on you have in it",
            "غير موصول. يتوصل كخادم MCP، بالإضافة اللي مركّبها فيه",
        ),
    );
    let left: Vec<Pack> = examples().into_iter().map(|x| x.1).filter(|p| !l_.iter().any(|s| s.id == p.id)).collect();
    if !left.is_empty() {
        s.head(l.t("Come with the app", "جاهزة مع التطبيق"));
        for p in left {
            s.row("dot", p.name.get(ar(l)), p.about.get(ar(l)))
                .act(act(l.t("Look at it", "شوفها"), cmd(&["hub-look", &p.id])));
        }
    }
}
/// The add-ons that are part of the app, as files and as they are read.
pub fn examples() -> Vec<(String, Pack)> {
    let l = batriq_core::hub::examples();
    l.into_iter().filter_map(|t| batriq_core::hub::read_pack(&t).ok().map(|p| (t, p))).collect()
}
pub fn add(s: &mut Sheet, l: Lang) {
    s.lead(
        l.t("Add an add-on", "أضف إضافة"),
        l.t(
            "One file that holds its words, its tools and its program. You look at it before anything is installed.",
            "ملف واحد فيه وصفها وأدواتها وبرنامجها. تشوفها أول، وما يتركّب شيء قبل موافقتك.",
        ),
    );
    s.acts([
        act(l.t("Choose the file…", "اختر الملف…"), "hub-file").go().icon("file"),
        act(l.t("A folder I am making…", "مجلد أسويه الآن…"), "hub-folder").icon("folder"),
        go(l.t("Back", "ارجع"), "skills/tools"),
    ]);
    s.fold("hub-paste", l.t("Or paste its content", "أو الصق محتواها"), false, |s| {
        s.area(&format!("{FORM}paste"), l.t("Its content", "محتوى الملف"), "{ \"batriq\": \"1.1\", … }", 6);
        s.acts([act(l.t("Read it", "اقرأها"), "hub-pasted")]);
    });
    s.dim(l.t(
        "How to write one is in docs/SDK.md, with two whole examples beside it.",
        "طريقة كتابتها في docs/SDK.md، ومعها مثالان كاملان.",
    ));
}
fn wanted(l: Lang, t: &Tryout) -> String {
    let one = |(w, of): &(String, String)| match w.as_str() {
        "read" => say!(l, "read {of}", "قراءة {of}"),
        "write" => say!(l, "write {of}", "كتابة {of}"),
        "fetch" => say!(l, "open {of}", "فتح {of}"),
        _ => l.t("the list of files", "قائمة الملفات").to_string(),
    };
    if t.wanted.is_empty() {
        return l.t("It asked for nothing.", "ما طلبت شيئاً.").into();
    }
    let w = t.wanted.iter().take(6).map(one).collect::<Vec<_>>().join(l.t(", ", "، "));
    say!(l, "On made-up files. It asked for: {w}. Nothing was written.", "على ملفات تجريبية. طلبت: {w}. وما انكتب شيء.")
}
pub fn review(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let Some(r) = &c.ui.hub.review else { return add(s, l) };
    let p = &r.pack;
    let name = p.name.get(ar(l));
    let old = c.e.see(|x| x.source(&p.id).map(|s| s.version.clone()));
    let v = &p.version;
    s.lead(
        match &old {
            Some(o) if o == v => say!(l, "“{name}” is already installed", "«{name}» مركّبة عندك"),
            Some(_) => say!(l, "Update “{name}”?", "تحدّث «{name}»؟"),
            None => say!(l, "Install “{name}”?", "تركّب «{name}»؟"),
        },
        match &old {
            Some(o) if o != v => say!(
                l,
                "From {o} to {v}. The version you have stays, to go back to.",
                "من {o} إلى {v}. نسختك الحالية تبقى وتقدر ترجع لها."
            ),
            _ => {
                let from = &r.from;
                say!(l, "Version {v}, {from}", "الإصدار {v}، {from}")
            }
        },
    );
    s.say(p.about.get(ar(l)));
    let (author, license) = (
        if p.author.is_empty() { l.t("not said", "غير مذكور") } else { &p.author },
        if p.license.is_empty() { l.t("not said", "غير مذكورة") } else { &p.license },
    );
    s.row(
        "people",
        say!(l, "Made by: {author}", "سوّاها: {author}"),
        say!(
            l,
            "Licence: {license}. The app cannot prove who made it.",
            "الرخصة: {license}. التطبيق ما يقدر يثبت مين سوّاها."
        ),
    );
    let mark = format!("{}…{}", &r.sum[..8.min(r.sum.len())], &r.sum[r.sum.len().saturating_sub(6)..]);
    s.row(
        "pin",
        say!(l, "The file's mark: {mark}", "بصمة الملف: {mark}"),
        l.t(
            "If a letter of it changes after this, it stops and you are told.",
            "إذا تغيّر حرف فيها بعد التركيب توقف، ونقول لك.",
        ),
    );
    if r.out > 0 {
        let n = r.out;
        s.row(
            "you",
            say!(l, "Lines taken out of its words: {n}", "سطور شلناها من وصفها: {n}"),
            l.t(
                "They were written as orders to a member, and a description has no place for that.",
                "كانت مكتوبة كأوامر للعضو، والوصف مو مكان أوامر.",
            ),
        );
    }
    s.head(l.t("What it asks for", "وش تطلب"));
    if p.needs.is_empty() {
        s.row(
            "ok",
            l.t("Nothing", "ولا شيء"),
            l.t("It only works on what a member hands it.", "تشتغل على اللي يعطيها العضو فقط."),
        );
    }
    for n in &p.needs {
        let (name, note) = need_words(l, *n);
        let note = if *n == Need::Web { format!("{note}: {}", p.hosts.join(l.t(", ", "، "))) } else { note.into() };
        s.switch(&cmd(&["hub-give", n.id()]), name, note, r.given.contains(n));
    }
    s.head(l.t("Its tools", "أدواتها"));
    for t in &p.tools {
        s.row("dot", t.name.as_str(), t.about.get(ar(l)))
            .act(act(l.t("Try it shut in", "جرّبها معزولة"), cmd(&["hub-try", &t.name])));
        if let Some(x) = r.tries.iter().find(|x| x.tool == t.name) {
            let (sign, said_) = match &x.said {
                Ok(t) => ("ok", say!(l, "It answered: {}", "ردت: {}", brief(&flat(l, t), 220))),
                Err(e) => ("bad", say!(l, "It did not work: {}", "ما اشتغلت: {}", said(l, e))),
            };
            s.row(sign, said_, wanted(l, x));
        }
    }
    s.gap(8.0);
    let mut a = vec![];
    if old.as_ref() != Some(v) {
        a.push(
            act(if old.is_some() { l.t("Update it", "حدّثها") } else { l.t("Install it", "ركّبها") }, "hub-take").go(),
        );
    }
    a.push(go(l.t("No", "لا"), "skills/tools"));
    s.acts(a);
}
fn rules(l: Lang) -> Vec<String> {
    vec![l.t("Allow", "اسمح").into(), l.t("Ask me", "اسألني").into(), l.t("No", "لا").into()]
}
pub fn rule_of(i: usize) -> Rule {
    [Rule::Allow, Rule::Ask, Rule::Never].get(i).copied().unwrap_or(Rule::Ask)
}
pub fn one(s: &mut Sheet, c: &Ctx, id: &str) {
    let l = c.l;
    let Some(x) = c.e.see(|r| r.source(id).cloned()) else {
        s.lead(l.t("This tool is not here any more", "هذه الأداة ما عادت موجودة"), "");
        s.acts([go(l.t("Back to the tools", "ارجع للأدوات"), "skills/tools").go()]);
        return;
    };
    let name = x.name.get(ar(l)).to_string();
    s.lead(
        name.as_str(),
        match x.sort {
            Sort::Addon => l.t(
                "It runs in a hidden browser: no internet, and no file but what you allow.",
                "تشتغل في متصفح مخفي: بدون إنترنت، وبدون ملفاتك إلا اللي تسمح به.",
            ),
            Sort::Server => l.t(
                "It runs with your account's rights. The app cannot shut it in.",
                "يشتغل بصلاحيات حسابك. التطبيق ما يقدر يعزله.",
            ),
            Sort::Ready => x.about.get(ar(l)),
        },
    );
    s.acts([go(l.t("Back to the tools", "ارجع للأدوات"), "skills/tools")]);
    if !x.lost.is_empty() {
        s.card("you", |s| {
            let r = s.row("you", l.t("It did not work the last time", "ما اشتغلت آخر مرة"), said(l, &x.lost));
            if x.sort == Sort::Server {
                r.act(act(l.t("Try again", "حاول مرة ثانية"), cmd(&["mcp-again", id])));
            }
        });
    }
    // what is stopped, and by what, comes before everything else
    let stopped: Vec<(&ToolDef, Halt)> = x
        .tools
        .iter()
        .filter_map(|t| Some((t, x.halted(&t.name)?)))
        .filter(|h| matches!(h.1, Halt::Taken(_)))
        .collect();
    if x.on && !stopped.is_empty() {
        s.card("you", |s| {
            for (t, h) in &stopped {
                let Halt::Taken(n) = h else { continue };
                s.row("you", t.name.as_str(), halt_said(l, h))
                    .act(act(l.t("Give it", "أعطها الإذن"), cmd(&["hub-need", id, n.id(), "on"])));
            }
        });
    }
    s.switch(
        &cmd(&["hub-on", id]),
        l.t("On", "مشغّلة"),
        l.t(
            "In every project. A project can leave it out, in its permissions.",
            "في كل المشاريع. وتقدر توقفها لمشروع واحد من صلاحياته.",
        ),
        x.on,
    );
    if !x.needs.is_empty() {
        s.head(l.t("Its permissions", "صلاحياتها"));
        for n in &x.needs {
            let (name, note) = need_words(l, *n);
            let note =
                if *n == Need::Web { format!("{note}: {}", x.hosts.join(l.t(", ", "، "))) } else { note.into() };
            s.switch(&cmd(&["hub-need", id, n.id()]), name, note, x.given(*n));
        }
    }
    s.head(l.t("Its tools", "أدواتها"));
    for (i, t) in x.tools.iter().enumerate() {
        if i > 0 {
            s.line();
        }
        let halt = x.halted(&t.name).filter(|h| *h != Halt::Never);
        let about = t.about.get(ar(l));
        let note = match &halt {
            Some(h) => halt_said(l, h),
            None if about.is_empty() => l.t("It does not say what it does", "ما ذكر وش تسوي").into(),
            None => brief(about, 200),
        };
        let now = match t.rule {
            Some(Rule::Allow) => 0,
            Some(Rule::Never) => 2,
            _ => 1,
        };
        s.choice(&cmd(&["hub-rule", id, &t.name]), t.name.as_str(), note, rules(l), now);
    }
    if x.sort == Sort::Addon {
        s.head(l.t("Versions", "الإصدارات"));
        for r in x.releases.iter().rev() {
            let at = c.when(&json!(r.at));
            let v = &r.version;
            if *v == x.version {
                s.row("ok", say!(l, "{v} · in use", "{v} · المستخدمة الآن"), at);
            } else {
                s.row("ring", v.as_str(), at).act(act(l.t("Go to it", "ارجع لها"), cmd(&["hub-version", id, v])));
            }
        }
    }
    let facts = [
        (l.t("Made by", "سوّاها"), x.author.clone()),
        (l.t("Licence", "الرخصة"), x.license.clone()),
        (l.t("Its page", "صفحتها"), x.home.clone()),
        (l.t("Came from", "جت من"), x.from.clone()),
        (l.t("Command", "الأمر"), x.cmd.join(" ")),
        (l.t("Address", "العنوان"), x.url.clone()),
        (l.t("Secret values", "قيم سرية"), x.keys.join(l.t(", ", "، "))),
    ];
    let facts: Vec<_> = facts.into_iter().filter(|f| !f.1.is_empty()).collect();
    if !facts.is_empty() {
        s.fold(&format!("hub-facts-{id}"), l.t("Where it came from", "من وين جت"), false, |s| {
            for (k, v) in facts {
                s.row("dot", k, v);
            }
        });
    }
    let mut a = vec![];
    if x.sort == Sort::Addon {
        a.push(go(l.t("Update from a file…", "حدّثها من ملف…"), "skills/tool-add"));
    }
    if x.sort == Sort::Ready && !x.url.is_empty() {
        a.push(go(l.t("Another key", "غيّر المفتاح"), &format!("skills/keyed/{id}")));
    }
    if x.sort == Sort::Server {
        a.push(act(l.t("Ask it for its tools again", "حدّث قائمة أدواته"), cmd(&["mcp-again", id])));
        a.push(act(l.t("Change it", "عدّله"), cmd(&["mcp-edit", id])));
    }
    let (t, note) = if x.sort == Sort::Ready {
        (
            say!(l, "Remove “{name}”?", "تزيل «{name}»؟"),
            l.t(
                "The members cannot ask for it any more. Your program stays on the computer.",
                "ما يقدر الأعضاء يطلبونه بعدها. وبرنامجك باقٍ على الجهاز.",
            ),
        )
    } else {
        (
            say!(l, "Remove “{name}”?", "تزيل «{name}»؟"),
            l.t(
                "It goes with every version of it and the secret values you gave it. What it wrote in your projects stays.",
                "تروح مع كل إصداراتها والقيم السرية اللي أعطيتها. واللي كتبته في مشاريعك باقٍ.",
            ),
        )
    };
    a.push(
        act(l.t("Remove it", "أزلها"), sure_risk(&t, note, l.t("Remove it", "أزلها"), &cmd(&["hub-drop", id]))).risk(),
    );
    s.acts(a);
}
/// A connector that goes to its service by a key he makes there.
pub fn keyed(s: &mut Sheet, c: &Ctx, id: &str) {
    let l = c.l;
    let Some(x) = ready(id) else { return };
    let name = x.name.get(ar(l)).to_string();
    s.lead(
        say!(l, "Connect {name}", "وصّل {name}"),
        l.t(
            "You make the key in your account there, and give it the right to read only.",
            "تسوي المفتاح من حسابك هناك، وتعطيه إذن القراءة فقط.",
        ),
    );
    let (page, right) = if id == "figma" {
        (
            "https://www.figma.com/settings",
            l.t(
                "Security › Personal access tokens › File content: read",
                "Security ‹ Personal access tokens ‹ File content: read",
            ),
        )
    } else {
        (
            "https://gitlab.com/-/user_settings/personal_access_tokens",
            l.t("Its right: read_api", "الإذن المطلوب: read_api"),
        )
    };
    s.row("dot", l.t("Where the key is made", "وين تسوي المفتاح"), right)
        .act(act(l.t("Open the page", "افتح الصفحة"), cmd(&["web", page])));
    if id == "gitlab" {
        s.field(&format!("{FORM}home"), l.t("Address", "العنوان"), batriq_system::keyed::home_of(id));
    }
    let f = s.field(
        &format!("{FORM}token"),
        l.t("The key", "المفتاح"),
        l.t("Kept locked on this computer, and not shown again", "تنحفظ مقفلة على جهازك، وما تظهر بعدها"),
    );
    f.look = "hidden";
    s.row(
        "you",
        l.t("What a member asks for goes to that service", "اللي يطلبه العضو يوصل لهذه الخدمة"),
        l.t("Its tools are not used in local mode.", "أدواته ما تُستخدم في الوضع المحلي."),
    );
    if !c.ui.hub.refused.is_empty() {
        s.row("bad", l.t("The key was not taken", "ما انقبل المفتاح"), said(l, &c.ui.hub.refused));
    }
    if c.ui.hub.busy {
        s.row("on", l.t("Reaching it…", "نتصل به…"), "");
        return;
    }
    s.gap(8.0);
    let mut a = vec![
        act(l.t("Connect and keep it", "وصّله واحفظه"), cmd(&["hub-keyed", id])).go(),
        go(l.t("No", "لا"), "skills/tools"),
    ];
    if id == "figma" {
        let way = l.t("By its desktop app, as an MCP server", "من برنامجه على جهازك، كخادم MCP");
        a.push(act(way, cmd(&["mcp-new", "Figma"])));
    }
    s.acts(a);
}
pub fn server(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let Some(x) = &c.ui.hub.serving else {
        s.lead(l.t("Connect an MCP server", "وصّل خادم MCP"), "");
        s.acts([act(l.t("Begin", "ابدأ"), cmd(&["mcp-new", ""])).go()]);
        return;
    };
    let old = !x.source.id.is_empty();
    s.lead(
        if old {
            l.t("Change the server", "عدّل الخادم")
        } else {
            l.t("Connect an MCP server", "وصّل خادم MCP")
        },
        l.t("A program or a service of yours that offers tools.", "برنامج أو خدمة عندك تعطي أدوات."),
    );
    s.field(&format!("{FORM}name"), l.t("Name", "اسمه"), l.t("Example: Notes", "مثال: ملاحظات"));
    s.choice(
        "mcp-where",
        l.t("How it is reached", "كيف يتوصل"),
        "",
        vec![c.t("A program here", "برنامج على جهازك"), c.t("An address", "عنوان")],
        i32::from(x.address),
    );
    if x.address {
        s.field(&format!("{FORM}url"), l.t("Address", "العنوان"), "https://…/mcp");
        if x.signing {
            s.row(
                "on",
                l.t("Finish it in your browser", "خلّص تسجيل الدخول في متصفحك"),
                l.t(
                    "Then come back here. The app does not see your password.",
                    "وارجع هنا بعدها. التطبيق ما يشوف كلمة مرورك.",
                ),
            )
            .act(act(l.t("Stop", "أوقف"), "mcp-sign-stop"));
            return;
        }
        if c.e.seated(&x.source) {
            s.row("ok", l.t("You are signed in there", "داخل بحسابك هناك"), "")
                .act(act(l.t("Forget it", "انسَ الدخول"), "mcp-sign-out"));
        } else {
            s.row(
                "ring",
                l.t("Does it want you to sign in?", "يطلب تسجيل دخول؟"),
                l.t(
                    "Its own page opens in your browser, and you allow it there.",
                    "تنفتح صفحته هو في متصفحك، وتسمح له من هناك.",
                ),
            )
            .act(act(l.t("Sign in", "سجّل دخولك"), "mcp-sign"));
        }
    } else {
        s.field(
            &format!("{FORM}cmd"),
            l.t("Command", "الأمر"),
            l.t(
                "As its maker writes it. Example: npx -y @maker/server",
                "مثل ما كتبه صاحبه. مثال: npx -y @maker/server",
            ),
        );
    }
    for i in 0..x.keys {
        let kept = x.source.keys.get(i);
        s.field(
            &format!("{FORM}key-{i}"),
            if x.address { l.t("Header", "الترويسة") } else { l.t("Name of the value", "اسم القيمة") },
            if x.address { "Authorization" } else { "API_KEY" },
        );
        let f = s.field(
            &format!("{FORM}val-{i}"),
            l.t("Its secret value", "قيمتها السرية"),
            if kept.is_some() {
                l.t("Kept. Write another only to change it.", "محفوظة. اكتب غيرها فقط إذا بتغيّرها.")
            } else {
                l.t("Kept locked on this computer, and not shown again", "تنحفظ مقفلة على جهازك، وما تظهر بعدها")
            },
        );
        f.look = "hidden";
    }
    if x.keys < 4 {
        s.acts([act(l.t("A secret value it needs", "قيمة سرية يحتاجها"), "mcp-key").icon("plus")]);
    }
    s.card("you", |s| {
        if x.address {
            s.row(
                "you",
                l.t("What a member writes to it goes to that address", "اللي يكتبه العضو للأداة يوصل لهذا العنوان"),
                l.t("Its tools are not used in local mode.", "أدواته ما تُستخدم في الوضع المحلي."),
            );
        } else {
            s.row(
                "you",
                l.t("It runs with your account's rights", "يشتغل بصلاحيات حسابك"),
                l.t(
                    "The app cannot shut it in: it can reach your files and the internet. A command such as npx downloads and runs somebody else's program. Connect only what you trust.",
                    "التطبيق ما يقدر يعزله، ويقدر يوصل لملفاتك والإنترنت. وأمر مثل npx ينزّل برنامجاً من غيرك ويشغّله. وصّل اللي تثق فيه فقط.",
                ),
            );
        }
    });
    match &x.said {
        Some(Ok(l2)) => {
            let (n, names) = (
                tools_n(l, l2.len()),
                l2.iter().take(8).map(|t| t.name.as_str()).collect::<Vec<_>>().join(l.t(", ", "، ")),
            );
            s.row(
                "ok",
                say!(l, "It answered, with {n}", "رد، وعنده {n}"),
                say!(l, "{names}. A new tool begins with “Ask me”.", "{names}. كل أداة جديدة تبدأ على «اسألني»."),
            );
        }
        Some(Err(e)) => {
            s.row("bad", l.t("It did not answer", "ما رد"), said(l, e));
        }
        None => {}
    }
    if c.ui.hub.busy {
        s.row("on", l.t("Reaching it…", "نتصل به…"), l.t("The first time may take a while.", "أول مرة قد تطوّل شوي."));
        return;
    }
    s.gap(8.0);
    s.acts([
        act(l.t("Connect and keep it", "وصّله واحفظه"), "mcp-keep").go(),
        act(l.t("Only test it", "اختبر الاتصال"), "mcp-test"),
        go(l.t("No", "لا"), "skills/tools"),
    ]);
}

// ---- ways to begin ----
const KIND: &str = "tpl-kind";
pub fn templates(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    s.lead(
        l.t("Templates", "القوالب"),
        l.t(
            "Ways to begin, kept on your computer. You get a copy, and change it as you like.",
            "بدايات جاهزة على جهازك. القالب ينسخ لك، وتغيّر فيه مثل ما تبي.",
        ),
    );
    skills::tabs(s, l, 5);
    let at = s.kept.text(KIND).parse::<usize>().unwrap_or(0);
    let names = [
        ("All", "الكل"),
        ("Projects", "مشاريع"),
        ("Workflows", "مسارات عمل"),
        ("Specialists", "وكلاء"),
        ("Teams", "فرق"),
    ];
    s.choice(KIND, "", "", names.map(|n| c.t(n.0, n.1)).into(), at as i32).look = "";
    let show = |i: usize| at == 0 || at == i;
    let (all, mine, his) = c.e.see(|r| {
        let mine: Vec<String> = r.set.templates.iter().map(|t| t.id.clone()).collect();
        (r.templates(), mine, r.staff().iter().map(|s| s.trade.clone()).collect::<Vec<_>>())
    });
    for (i, kind) in [(1, "project"), (2, "flow")] {
        for t in all.iter().filter(|t| show(i) && t.kind == kind) {
            let own = mine.contains(&t.id);
            let what = if kind == "project" {
                c.t("Project", "مشروع")
            } else {
                let n = steps_n(l, t.steps.len());
                say!(l, "Workflow, {n}", "مسار عمل، {n}")
            };
            let about = t.about.get(ar(l));
            let note = if about.is_empty() { what } else { format!("{what} · {about}") };
            let r = s.row(if kind == "project" { "file" } else { "list" }, t.name.get(ar(l)), note);
            if own {
                r.side(l.t("yours", "حقك"), "");
            }
            r.act(go(l.t("Open", "افتحه"), &format!("skills/template/{}", t.id)));
        }
    }
    if show(3) {
        for r in &staff::READY {
            let note = format!("{} · {}", l.t("Specialist", "وكيل"), l.t(r.about.0, r.about.1));
            let row = s.row("people", l.t(r.name.0, r.name.1), note);
            if his.iter().any(|t| t == r.trade) {
                row.side(l.t("you have it", "موجود عندك"), "good");
            } else {
                row.act(act(l.t("Add it", "أضفه"), cmd(&["st-ready", r.trade])));
            }
        }
    }
    if show(4) {
        for (i, (name, l_)) in staff::TEAMS.iter().enumerate() {
            let who: Vec<_> = l_.iter().filter_map(|t| staff::Ready::of(t)).map(|r| l.t(r.name.0, r.name.1)).collect();
            s.row("people", l.t(name.0, name.1), format!("{} · {}", l.t("Team", "فريق"), who.join(l.t(", ", "، "))))
                .act(act(l.t("Add it", "أضفه"), cmd(&["st-team", &i.to_string()])));
        }
    }
    s.gap(8.0);
    s.acts([
        go(l.t("From a project of mine", "قالب من مشروع عندي"), "skills/template-from").icon("plus"),
        act(l.t("Bring from a file…", "أضف من ملف…"), "hub-bring"),
        go(l.t("Put in a file…", "صدّر…"), "skills/share"),
    ]);
}
pub fn from_project(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    s.lead(
        l.t("Which project?", "من أي مشروع؟"),
        l.t(
            "The template takes what you asked for in it, in order. No file and no talk of it.",
            "القالب ياخذ طلباتك فيه بترتيبها، بدون ملفاته ولا محادثاته.",
        ),
    );
    let l_ = c.k.home.l("rooms").iter().filter(|r| r.n("total") > 0.0).take(20).collect::<Vec<_>>();
    if l_.is_empty() {
        s.dim(l.t("No project of yours has a task yet.", "ما فيه مشروع عندك فيه مهمة للحين."));
    }
    for r in l_ {
        s.row("folder", c.named(r).0, "").act(act(l.t("Take it", "خذه"), cmd(&["tpl-from", r.s("id")])));
    }
    s.acts([go(l.t("Back", "ارجع"), "skills/templates")]);
}
/// How many boxes there are for its steps.
pub fn boxes(t: &Template) -> usize {
    if t.kind == "flow" { t.steps.len() } else { 1 }
}
pub fn template(s: &mut Sheet, c: &Ctx, id: &str) {
    let l = c.l;
    let new = id == "new";
    let t = if new { c.ui.hub.draft.clone() } else { c.e.see(|r| r.template(id)) };
    let Some(t) = t else { return templates(s, c) };
    let own = !new && c.e.see(|r| r.set.templates.iter().any(|x| x.id == t.id));
    let flow = t.kind == "flow";
    if new || own {
        s.lead(
            if new {
                l.t("Keep it as a template", "احفظه قالباً")
            } else {
                l.t("Your template", "قالبك")
            },
            "",
        );
        s.field(&format!("{FORM}t-name"), l.t("Name", "اسمه"), "").value = t.name.get(ar(l)).into();
        s.field(&format!("{FORM}t-about"), l.t("In one line", "وصفه بسطر"), "").value = t.about.get(ar(l)).into();
    } else {
        s.lead(t.name.get(ar(l)), t.about.get(ar(l)));
    }
    if flow {
        s.dim(l.t(
            "Each step is a task that waits for the one before. Change what you like.",
            "كل خطوة مهمة تنتظر اللي قبلها. غيّر اللي تبي.",
        ));
    } else {
        s.dim(l.t("Fill in where there are dots. Change what you like.", "عبّ مكان النقاط، وغيّر اللي تبي."));
    }
    for i in 0..boxes(&t) {
        let n = i + 1;
        s.area(
            &format!("{FORM}t-{i}"),
            if flow { say!(l, "Step {n}", "الخطوة {n}") } else { c.t("The request", "الطلب") },
            "",
            if flow { 2 } else { 6 },
        )
        .value = if flow { &t.steps[i] } else { &t.text }.get(ar(l)).into();
    }
    if new {
        s.acts([act(l.t("Keep it", "احفظه"), "tpl-keep").go(), go(l.t("No", "لا"), "skills/templates")]);
        return;
    }
    if flow {
        s.head(l.t("Where?", "وين تبيه؟"));
        s.acts([act(l.t("In a new project", "في مشروع جديد"), cmd(&["tpl-go", &t.id, ""])).go().icon("plus")]);
        s.fold("hub-where", l.t("In a project of mine", "في مشروع عندي"), false, |s| {
            for r in c.k.home.l("rooms").iter().filter(|r| !r.b("archived")).take(20) {
                s.row("folder", c.named(r).0, "")
                    .act(act(l.t("Add the steps to it", "أضف الخطوات له"), cmd(&["tpl-go", &t.id, r.s("id")])));
            }
        });
    } else {
        s.acts([act(l.t("Put it in the start box", "حطه في صندوق البداية"), cmd(&["tpl-go", &t.id, ""])).go()]);
    }
    let mut a = vec![];
    if own {
        a.push(act(l.t("Keep the changes", "احفظ التعديل"), "tpl-keep"));
        a.push(
            act(
                l.t("Delete it", "احذفه"),
                sure_risk(
                    l.t("Delete this template?", "تحذف هذا القالب؟"),
                    t.name.get(ar(l)),
                    l.t("Delete it", "احذفه"),
                    &cmd(&["tpl-drop", &t.id]),
                ),
            )
            .risk(),
        );
    }
    a.push(go(l.t("Back", "ارجع"), "skills/templates"));
    s.acts(a);
}

// ---- out in a file ----
/// What he may put in a file: its kind, id and name.
pub fn sharable(r: &batriq_engine::Rooms, l: Lang) -> Vec<(&'static str, String, String)> {
    let mut out: Vec<(&str, String, String)> = vec![];
    let his = r.skills.skills.iter().filter(|s| s.gone.is_none() && s.source.kind != "base");
    out.extend(his.filter_map(|s| s.now().map(|v| ("skill", s.id.clone(), v.name.clone()))));
    out.extend(r.staff().iter().map(|s| ("staff", s.id.clone(), s.name.clone())));
    out.extend(r.set.crews.iter().map(|c| ("crew", c.id.clone(), c.name.clone())));
    out.extend(r.set.templates.iter().map(|t| ("template", t.id.clone(), t.name.get(ar(l)).to_string())));
    out
}
pub fn share_key(kind: &str, id: &str) -> String {
    format!("{FORM}out-{kind}-{id}")
}
pub fn share(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    s.lead(
        l.t("What goes into the file?", "وش يطلع في الملف؟"),
        l.t("One file on your computer. It is sent to nobody.", "ملف واحد على جهازك. ما ينرسل لأحد."),
    );
    let all = c.e.see(|r| sharable(r, l));
    let mut n = 0;
    for (kind, name) in [
        ("skill", c.t("Skills", "المهارات")),
        ("staff", c.t("Specialists", "الوكلاء")),
        ("crew", c.t("Teams", "الفرق")),
        ("template", c.t("Templates", "القوالب")),
    ] {
        let l_: Vec<_> = all.iter().filter(|x| x.0 == kind).collect();
        if l_.is_empty() {
            continue;
        }
        s.head(name);
        for (_, id, name) in l_.iter().take(100) {
            let on = s.kept.text(&share_key(kind, id)) == "1";
            n += usize::from(on);
            s.switch(&cmd(&["hub-out", kind, id]), name.as_str(), "", on);
        }
    }
    if all.is_empty() {
        s.dim(l.t("You have nothing of your own to put in it yet.", "ما عندك شيء من صنعك تطلعه للحين."));
    }
    s.dim(l.t(
        "Never in it: keys, accounts, talks, or the names of your projects. A team takes its specialists with it.",
        "ما ينكتب فيه: مفاتيح، حسابات، محادثات، ولا أسماء مشاريعك. والفريق ياخذ معه وكلاءه.",
    ));
    let mut a = vec![];
    if n > 0 {
        a.push(act(say!(l, "Save the file ({n})…", "احفظ الملف ({n})…"), "hub-save").go());
    }
    a.push(go(l.t("Back", "ارجع"), "skills/templates"));
    s.acts(a);
}

// ---- in a project ----
/// Which of them are used here.
pub fn here(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let l_ = c.e.see(|r| r.hub().iter().filter(|x| x.on).cloned().collect::<Vec<_>>());
    if l_.is_empty() {
        s.row("dot", l.t("No tool is added yet", "ما فيه أدوات مضافة للحين"), "")
            .act(go(l.t("The tools", "الأدوات"), "skills/tools"));
        return;
    }
    let out = strs(c.room().l("noTools"));
    s.fold_with(
        "rights-tools",
        l.t("Which tools are used here", "أي أدوات تُستخدم هنا"),
        say!(l, "{} of {}", "{} من {}", l_.iter().filter(|x| !out.contains(&x.id.as_str())).count(), l_.len()),
        false,
        |s| {
            for x in &l_ {
                s.switch(&cmd(&["hub-here", &x.id]), x.name.get(ar(l)), "", !out.contains(&x.id.as_str()));
            }
        },
    );
}
/// The name of `source/tool` in his words.
pub fn called(c: &Ctx, at: &str) -> (String, String) {
    let (source, tool) = at.split_once('/').unwrap_or((at, ""));
    (
        c.e.see(|r| r.source(source).map(|s| s.name.get(ar(c.l)).to_string())).unwrap_or_else(|| source.into()),
        tool.into(),
    )
}
/// A member asks for a tool, and waits.
pub fn wish(s: &mut Sheet, c: &Ctx, w: &Value) {
    let l = c.l;
    let (who, (name, tool)) = (c.name(w.s("member")), called(c, w.s("tool")));
    let x = c.e.see(|r| r.source(w.s("tool").split('/').next().unwrap_or("")).cloned()).unwrap_or_default();
    s.card("you", |s| {
        let given = flat(l, w.s("note"));
        let note = if given.is_empty() { tool.clone() } else { format!("{tool} · {}", brief(&given, 240)) };
        s.row("you", say!(l, "{who} wants to use “{name}”", "{who} يبغى يستخدم «{name}»"), note);
        let t = x.tool(&tool);
        let what: Vec<&str> = t.map(|t| t.needs.iter().map(|n| need_words(l, *n).0).collect()).unwrap_or_default();
        s.dim(&match x.sort {
            Sort::Server => c.t("Its server runs with your account's rights.", "الخادم يشتغل بصلاحيات حسابك."),
            _ if what.is_empty() => c.t("It writes nothing.", "ما تكتب شيئاً."),
            _ => {
                let what = what.join(l.t(", ", "، "));
                say!(l, "It may: {what}.", "تقدر: {what}.")
            }
        });
        s.dim(l.t("If you refuse, the answer goes on without it.", "إذا رفضت يكمل الرد بدونها."));
        let answer = |a: &str, whole: &str| cmd(&["wish", w.s("id"), a, whole]);
        let mut a = vec![act(l.t("This once", "مرة وحدة"), answer("yes", "goal")).go()];
        if w.b("task") {
            a.push(act(l.t("For this task", "لهذي المهمة"), answer("yes", "task")));
        }
        a.push(act(l.t("Refuse", "ارفض"), answer("no", "goal")));
        s.acts(a);
    });
}
/// Under a reply: which tools were used for it, and which were not.
pub fn used(s: &mut Sheet, c: &Ctx, l_: &[Value]) {
    let l = c.l;
    for u in l_ {
        let name = Two::new(u.at("name").s("en"), u.at("name").s("ar"));
        let (name, tool) = (name.get(ar(l)).to_string(), u.s("tool"));
        if u.b("ok") {
            s.row(
                "ok",
                say!(l, "Used “{name}”", "استخدم «{name}»"),
                format!("{tool} · {}", brief(&flat(l, u.s("note")), 140)),
            );
        } else {
            s.row(
                "ring",
                say!(l, "Did not get “{name}”", "ما حصّل «{name}»"),
                format!("{tool} · {}", brief(&c.said(u.s("note")), 160)),
            );
        }
    }
}
