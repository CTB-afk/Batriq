//! One moment of the whole window: made away from the screen as plain data, then put on it where something is different.
use crate::desk::Desk;
use crate::pages::{
    self, Ctx, Ui, away, board, council, go, home, plan, recall, result, rights, skills, standing, steer, talk,
};
use crate::rows::{Act, Kept, Row, Rows, Sheet, act, acts, cmd};
use crate::{keys, names, news, pictures, say};
use batriq_core::Read;
use batriq_core::scene::{Known, Scene, current, owner};
use batriq_core::words::{IDS, Lang, name, tasks};
use batriq_ui::{App, Beside, Block, Data, Mate, Nav, Part, Project, Seat, Theme};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::path::PathBuf;
use std::rc::Rc;

/// A project in the list at the side.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listed {
    id: String,
    title: String,
    full: String,
    state: String,
    tone: &'static str,
    when: String,
    group: &'static str,
    menu: Vec<Act>,
}
/// Everything the window shows.
#[derive(Default)]
pub struct Frame {
    pub page: &'static str,
    pub at: String,
    /// The place he is in, to know when he went to another.
    pub place: String,
    pub projects: Vec<Listed>,
    pub now: String,
    pub usage: String,
    pub skills: i32,
    pub hints: i32,
    pub warning: String,
    /// How many tasks «stop everything» would stop.
    pub going: i32,
    /// What the button that sends says, when it is not its own words.
    pub word: &'static str,
    pub window: String,
    pub over: Vec<Row>,
    pub over_large: bool,
    /// The message he answers, over the box.
    pub answers: String,
    // a project
    pub title: String,
    pub note: String,
    pub note_tone: &'static str,
    pub seats: Vec<Seat>,
    pub pass: Option<(i32, i32)>,
    pub talk: Vec<Row>,
    pub card: Vec<Row>,
    pub aside: Vec<Row>,
    /// The talk as it stands beside the code.
    pub aide: Vec<Row>,
    pub studio: Vec<Row>,
    pub net: Option<pages::net::Show>,
    pub foot: Vec<Act>,
    pub options: Vec<Row>,
    /// How what he writes reaches them while they work.
    pub steer: Vec<Row>,
    pub menu: Vec<Act>,
    pub tab: i32,
    pub waits: i32,
    pub picture: Option<PathBuf>,
    // a new one
    pub hello: String,
    pub hello_note: String,
    pub mates: Vec<Mate>,
    pub examples: Vec<Act>,
    pub start: Vec<Row>,
    pub kept_in: String,
    pub trouble: String,
    pub optioned: bool,
    pub choosing: bool,
    pub last: Act,
    pub folder: String,
    pub new_picture: Option<PathBuf>,
    // any other page
    pub page_title: String,
    pub list: Vec<Row>,
    pub parts: Vec<Part>,
    pub part: i32,
    pub news: i32,
    /// He is choosing a key.
    pub keying: bool,
    /// What stands in the window of the plan: the project's name and its rows.
    pub beside: Option<(String, Vec<Row>)>,
    /// Its part, what waits in it, and whether it stays with one project.
    pub beside_at: (i32, i32, bool),
}
fn sheet(kept: &Kept, f: impl FnOnce(&mut Sheet)) -> Vec<Row> {
    let mut s = Sheet::new(kept);
    f(&mut s);
    s.rows
}
fn at(ui: &Ui, i: usize) -> &str {
    ui.path.get(i).map_or("", String::as_str)
}
/// The options of what he is about to send in a project.
fn options(s: &mut Sheet, c: &Ctx) {
    away::kinds(s, c, "task");
    if !s.kept.text(&box_key(c.room().s("id"))).trim().is_empty()
        && let Some(m) = c.team().first()
    {
        let n = c.name(m);
        s.row(
            "pen",
            c.t("Write it better first", "حسّن صياغته أول"),
            say!(
                c.l,
                "{n} writes it more clearly, and you decide whether to use it. One request.",
                "{n} يكتبه أوضح، وأنت تقرر تستخدمه أو لا. طلب واحد."
            ),
        )
        .act(act(c.t("Improve", "حسّنه"), "better"));
    }
    if c.simple() {
        return home::when_rows(s, c, "task-when");
    }
    crate::pages::usage::pace(s, c, "task");
    home::when_rows(s, c, "task-when");
    away::limit(s, c, "task");
    s.fold(
        "task-more",
        c.t("Conditions, date and order", "الشروط والموعد والترتيب"),
        false,
        |s| board::ahead(s, c, "task"),
    );
    let team = c.team();
    if team.len() > 1 {
        s.head(c.t("With “Only ask”, who answers?", "إذا اخترت «اسأل فقط»، مين يرد؟"));
        for m in team {
            s.switch(&cmd(&["to", m]), c.name(m), "", c.ui.to.iter().any(|x| x == m));
        }
    }
}
fn menu(c: &Ctx) -> Vec<Act> {
    let (l, r) = (c.l, c.room());
    let id = r.s("id");
    let mut m = vec![
        act(l.t("Rename in the list", "غيّر الاسم في القائمة"), cmd(&["rename", id])),
        act(l.t("Open the project's folder", "افتح مجلد المشروع"), "folder"),
        act(l.t("A new chat for the same project", "شات جديد لنفس المشروع"), cmd(&["again", id])),
        act(l.t("Go on in a new chat, with what was said", "كمّل في محادثة جديدة بنفس السياق"), "carry-open"),
        act(l.t("Move the talk to another project", "انقل المحادثة إلى مشروع ثاني"), cmd(&["move-open", id])),
        act(l.t("Export the talk", "صدّر المحادثة"), "out-open"),
        act(l.t("Save the project to a file", "احفظ المشروع في ملف"), cmd(&["parcel-out", id])),
        act(l.t("The map of the work", "خريطة العمل"), cmd(&["map", ""])),
        act(l.t("Call a meeting", "اعقد اجتماعاً"), "meet-open"),
        act(l.t("Hand it over whole", "سلّمهم المشروع"), "drive-open"),
        act(l.t("Get it ready to hand over", "جهّز للتسليم"), "ship-open"),
        act(l.t("Stop this project now", "أوقف هذا المشروع الآن"), cmd(&["stop-room", id])).risk(),
        go(l.t("The project's permissions", "صلاحيات المشروع"), "rights"),
        go(l.t("The members and their models", "الأعضاء وموديلاتهم"), "team"),
    ];
    m.extend(board::project_acts(l, id, r.b("archived")).into_iter().map(|a| a.icon("")));
    m.push(home::remove_act(l, id, &c.called(id, r.s("title"))));
    m
}
fn seats(c: &Ctx, x: &Scene) -> Vec<Seat> {
    IDS.iter()
        .map(|id| {
            let s = council::seat(c, x, id);
            let said = council::bubble(c, x, id);
            let tone = if s.you { "you" } else { said.as_ref().map_or("", |b| b.1) };
            Seat {
                id: (*id).into(),
                name: name(c.l, id).into(),
                mood: s.mood.into(),
                what: s.what.into(),
                say: said.map_or(String::new(), |b| b.0).into(),
                off: s.off,
                live: s.live,
                tone: tone.into(),
                left: s.left.map_or(String::new(), |n| say!(c.l, "{n:.0}% left", "باقي {n:.0}%")).into(),
            }
        })
        .collect()
}
/// Work that has just gone from whoever made it to whoever checks it: the turn, and who they are.
pub fn passed(k: &Known) -> Vec<(String, i32, i32)> {
    let place = |m: &str| IDS.iter().position(|x| *x == m).map(|i| i as i32);
    k.working()
        .into_iter()
        .filter(|q| q.s("kind") == "check")
        .filter_map(|q| {
            let from = owner(k.goal_of(q)?);
            (from != q.s("member")).then(|| Some((q.s("id").to_string(), place(from)?, place(q.s("member"))?)))?
        })
        .collect()
}
fn room(f: &mut Frame, c: &Ctx, kept: &Kept, x: &Scene) {
    let r = c.room();
    if !r.b("id") {
        f.page = "page";
        f.list = sheet(kept, |s| {
            let l = c.l;
            s.empty(
                "claude",
                "worry",
                l.t("This project is not here", "ما لقينا هذا المشروع"),
                l.t(
                    "It may have been deleted. If you deleted it here, it is under “Deleted”.",
                    "ممكن انحذف. تلقاه في «المحذوفة» إن حذفته من بطريق.",
                ),
                vec![go(l.t("All projects", "كل المشاريع"), "projects").go()],
            );
        });
        return;
    }
    f.title =
        c.k.home
            .l("rooms")
            .iter()
            .find(|p| p.s("id") == r.s("id"))
            .map_or_else(|| r.s("title").into(), |p| c.named(p).0);
    f.note = match current(r) {
        Some(_) if !x.head.is_empty() => x.head.clone(),
        _ => String::new(),
    };
    f.note_tone = if x.you {
        "you"
    } else if x.good {
        "good"
    } else if x.off {
        "bad"
    } else {
        ""
    };
    f.seats = seats(c, x);
    f.talk = sheet(kept, |s| talk::page(s, c, x));
    f.card = sheet(kept, |s| council::card(s, c, x));
    f.aside = aside(c, kept, x);
    f.options = sheet(kept, |s| options(s, c));
    f.steer = sheet(kept, |s| steer::rows(s, c));
    f.word = match steer::goes(kept, c.ui, r) {
        Some((_, _, w, _)) => steer::word(c.l, w),
        None => away::word(c.l, away::kind(kept, c.prefs, "task")),
    };
    f.menu = menu(c);
    f.tab = c.ui.tab as i32;
    f.picture = c.ui.image.as_ref().and_then(|i| c.file(i));
    f.waits = waits(c);
    if let Some(id) = &c.ui.reply
        && let Some(m) = r.l("messages").iter().find(|m| m.s("id") == id)
    {
        let (who, said) = (talk::sender(c, m), batriq_core::words::brief(m.s("text"), 120));
        f.answers = say!(c.l, "Answer to {who}: {said}", "رد على {who}: {said}");
    }
}
/// The plan, the minutes, the result or the files of the open project.
fn aside(c: &Ctx, kept: &Kept, x: &Scene) -> Vec<Row> {
    sheet(kept, |s| match c.ui.tab {
        0 => plan::page(s, c, x),
        1 => {
            plan::minutes(s, c, x);
            rights::log(s, c);
        }
        2 => result::page(s, c),
        _ => result::files(s, c),
    })
}
/// How many things of the open project wait for him.
fn waits(c: &Ctx) -> i32 {
    let t = current(c.room());
    (c.k.waits_for().len()
        + usize::from(t.is_some_and(|t| t.s("status") == "approve"))
        + rights::wishes(c).len()
        + c.room().l("clashes").len()
        + usize::from(c.k.asking(t))) as i32
        + t.map_or(0, |t| t.l("goals").iter().filter(|g| g.s("status") == "needs_you").count()) as i32
}
fn start(f: &mut Frame, c: &Ctx, kept: &Kept) {
    let l = c.l;
    f.hello = home::hello(l).into();
    let kind = away::kind(kept, c.prefs, "start");
    f.word = away::word(l, kind);
    f.hello_note = if kind > 1 {
        c.t(
            "Write what you want to talk about. They talk it over and write you a summary, and no file is changed.",
            "اكتب الموضوع بكلامك. يتناقشون فيه ويكتبون لك الخلاصة، وما يتغيّر أي ملف.",
        )
    } else if kind == 1 {
        c.t(
            "Write your idea in your own words. They talk it over and show you the plan before they begin.",
            "اكتب فكرتك بكلامك. يناقشونها، ويعرضون عليك الخطة قبل ما يبدؤون.",
        )
    } else {
        c.t(
            "Write your idea in your own words. They talk it over, then begin.",
            "اكتب فكرتك بكلامك. يناقشونها، ثم يبدؤون التنفيذ.",
        )
    };
    let team = home::starters(c);
    f.mates = IDS
        .iter()
        .map(|id| {
            let (mood, note) = home::readiness(c, id);
            Mate {
                id: (*id).into(),
                name: name(l, id).into(),
                mood: mood.into(),
                note: note.into(),
                left: c.k.left_of(id).map_or(-1.0, |n| (n / 100.0) as f32),
                low: c.k.left_of(id).is_some_and(|n| n <= home::LOW),
                on: team.iter().any(|m| m == id),
            }
        })
        .collect();
    let off = home::hidden_asks(c.prefs);
    f.examples = home::ASKS
        .iter()
        .enumerate()
        .filter(|(_, a)| !off.iter().any(|x| x == a.icon))
        .map(|(i, a)| act(l.t(a.name.0, a.name.1), cmd(&["example", &i.to_string()])).icon(a.icon))
        .chain([act(l.t("Hand it over whole", "سلّمهم المشروع"), "drive-new").icon("out")])
        .chain([go(l.t("Templates", "القوالب"), "skills/templates").icon("list")])
        .collect();
    f.start = sheet(kept, |s| home::start(s, c));
    f.kept_in = home::kept_in(c);
    f.trouble = home::cannot_begin(c);
    f.optioned = kept.opened("start-opts").unwrap_or(false);
    f.choosing = kept.opened("asks").unwrap_or(false);
    if let Some(p) = c.k.home.l("rooms").first() {
        let name = c.named(p).0;
        f.last = act(say!(l, "Open the last project: {name}", "فتح آخر مشروع: {name}"), cmd(&["room", p.s("id")]));
    }
    f.folder = c.ui.start.folder.as_ref().map_or(String::new(), |p| {
        p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
    });
    f.new_picture = c.ui.start.file.clone();
}
/// How a project stands, in the few words the list has room for.
fn in_short(l: Lang, r: &Value) -> (String, &'static str) {
    let (words, tone) = standing(l, r);
    let (d, n) = (r.n("done") as usize, r.n("total") as usize);
    let of = tasks(l, n);
    let state = r.s("state");
    match state {
        "yours" if !r.b("paused") => (l.t("Waits for your decision", "ينتظر قرارك").into(), "you"),
        "yours" if n == 0 => (l.t("Paused", "متوقف مؤقتاً").into(), "you"),
        "yours" => (say!(l, "Paused, {d} of {of}", "متوقف مؤقتاً، {d} من {of}"), "you"),
        "working" if n > 0 => (say!(l, "Working, {d} of {n}", "قيد التنفيذ، {d} من {n}"), "on"),
        "quiet" if n > 0 && d < n => (say!(l, "Stopped, {d} of {of}", "متوقف، {d} من {of}"), ""),
        _ => (words.into(), tone),
    }
}
fn projects(c: &Ctx) -> Vec<Listed> {
    let l = c.l;
    let pins = names::pins(c.prefs);
    let rooms = c.k.home.l("rooms");
    let find = |id: &String| rooms.iter().find(|r| r.s("id") == id);
    let (up, rest): (Vec<&Value>, Vec<&Value>) = (
        pins.iter().filter_map(find).collect(),
        rooms.iter().filter(|r| !r.b("archived") && !pins.iter().any(|p| p == r.s("id"))).collect(),
    );
    let one = |r: &Value, pinned: bool, group: &'static str| {
        let (words, tone) = in_short(l, r);
        let (name, full) = c.named(r);
        let id = r.s("id");
        let menu = [
            act(l.t("Open", "افتحه"), cmd(&["room", id])).icon("talk"),
            act(l.t("Rename in the list", "غيّر الاسم في القائمة"), cmd(&["rename", id])).icon("pen"),
            if pinned {
                act(l.t("Unpin", "ألغِ التثبيت"), cmd(&["pin", id, "off"])).icon("pin")
            } else {
                act(l.t("Pin to the top", "ثبّته فوق"), cmd(&["pin", id, "on"])).icon("pin")
            },
            act(l.t("Open its folder", "افتح مجلده"), cmd(&["folder-of", id])).icon("folder"),
            act(l.t("Its plan in the second window", "خطته في النافذة الثانية"), cmd(&["apart-of", id])).icon("list"),
            act(l.t("Archive it", "أرشفه"), cmd(&["archive", id, "on"])).icon("save"),
            home::remove_act(l, id, &name).icon("x"),
        ];
        Listed {
            id: id.into(),
            title: name,
            full,
            state: words,
            tone,
            when: names::ago(l, c.k.now, r.at("updated")),
            group,
            menu: menu.into(),
        }
    };
    let first = |i: usize, name: &'static str| if i == 0 && !up.is_empty() { name } else { "" };
    let mut out: Vec<Listed> =
        up.iter().enumerate().map(|(i, r)| one(r, true, first(i, l.t("Pinned", "المثبّتة")))).collect();
    out.extend(rest.iter().enumerate().map(|(i, r)| one(r, false, first(i, l.t("Recent", "الأخيرة")))));
    out
}
/// The whole window as it should be now.
pub fn build(c: &Ctx, kept: &Kept, passed: Option<(i32, i32)>) -> Frame {
    let (l, h) = (c.l, &c.k.home);
    if c.ui.locked {
        let mut f = Frame { page: "welcome", place: "locked".into(), ..Frame::default() };
        f.page_title = c.t("Locked", "مقفل");
        f.list = sheet(kept, |s| home::locked(s, c));
        return f;
    }
    let mut f = Frame { pass: passed, now: c.ui.room.clone(), ..Frame::default() };
    let top = at(c.ui, 0);
    f.place = if top == "room" { format!("room/{}", c.ui.room) } else { c.ui.path.join("/") };
    if top == "settings" {
        f.place = format!("settings/{}", c.ui.settings);
    }
    f.at = match top {
        "drive" if at(c.ui, 1) == "new" => "start",
        "room" | "drive" | "rights" | "meet" | "map" | "code" | "studio" | "net" | "ship" => "project",
        "" => "start",
        t => t,
    }
    .into();
    f.projects = projects(c);
    f.skills = h.n("proposals") as i32;
    f.hints = h.n("hints") as i32;
    f.news = news::unread(&c.prefs.get(news::NEWS), c.prefs.get(news::READ).as_i64().unwrap_or(0)) as i32;
    f.keying = matches!(c.ui.over, Some(pages::Over::Key(_)));
    f.going = h.n("going") as i32;
    let least = IDS.iter().filter_map(|m| c.k.left_of(m)).min_by(f64::total_cmp);
    f.usage = least.map_or(String::new(), |n| say!(l, "Lowest {n:.0}%", "أقل حصة {n:.0}%"));
    if h.b("unsaved") {
        f.warning = c.t(
            "The last changes are not saved yet, because another program holds the file or the disk is full. We try again every second, so do not close Batriq.",
            "لم تُحفظ آخر التغييرات حتى الآن، لأن برنامجاً آخر يستخدم الملف أو لأن القرص ممتلئ. نعيد المحاولة كل ثانية، فلا تقفل بطريق.",
        );
    }
    let title: String;
    if h.b("fresh") {
        (f.page, title) = ("welcome", String::new());
        f.list = sheet(kept, |s| home::welcome(s, c));
    } else {
        f.page = "page";
        title = match top {
            "room" => {
                f.page = "project";
                room(&mut f, c, kept, &c.k.scene());
                f.title.clone()
            }
            "code" => {
                f.page = "code";
                if c.ui.aide {
                    f.aide = sheet(kept, |s| pages::aide::page(s, c));
                }
                String::new()
            }
            "studio" => {
                f.page = "studio";
                f.studio = sheet(kept, |s| pages::studio::page(s, c));
                f.foot = pages::studio::foot(c);
                String::new()
            }
            "net" => {
                let x = c.k.scene();
                if c.net.left.chat {
                    // the talk stands beside the map as it is, with the same words in its box
                    room(&mut f, c, kept, &x);
                }
                f.net = Some(pages::net::page(c, kept, &x));
                f.page = "net";
                String::new()
            }
            "projects" => c.t("All projects", "كل المشاريع"),
            "skills" => c.t("Skills", "المهارات"),
            "scheduled" => c.t("Scheduled", "المجدول"),
            "memory" => c.t("Memory", "الذاكرة"),
            "team" => c.t("Team and usage", "الفريق والحصص"),
            "models" => c.t("More models", "نماذج إضافية"),
            "staff" => c.t("Specialists", "الموظفون"),
            "meet" => c.t("Call a meeting", "اعقد اجتماعاً"),
            "map" => c.t("The map of the work", "خريطة العمل"),
            "usage" => c.t("Usage and budgets", "الاستهلاك والميزانية"),
            "since" => c.t("While you were away", "من يوم رحت"),
            "news" => c.t("Notices", "الإشعارات"),
            "prompts" => c.t("My requests", "طلباتي الجاهزة"),
            "learn" => c.t("Learn Batriq", "تعلّم بطريق"),
            "rights" => c.t("Project permissions", "صلاحيات المشروع"),
            "drive" => c.t("Hand it over whole", "سلّمهم المشروع"),
            "ship" => c.t("Get it ready to hand over", "جهّز للتسليم"),
            "settings" => c.t("Settings", "الإعدادات"),
            _ => {
                f.page = "start";
                start(&mut f, c, kept);
                String::new()
            }
        };
        if f.page == "page" && f.list.is_empty() {
            f.list = sheet(kept, |s| match top {
                "projects" => board::projects(s, c),
                "skills" => skills::page(s, c),
                "scheduled" => home::scheduled(s, c),
                "memory" => recall::page(s, c),
                "team" => home::team(s, c),
                "models" => crate::pages::models::page(s, c),
                "staff" => crate::pages::staff::page(s, c),
                "meet" => crate::pages::staff::meet(s, c),
                "map" => crate::pages::map::page(s, c),
                "usage" => crate::pages::usage::page(s, c),
                "since" => away::page(s, c),
                "news" => news::page(s, c),
                "prompts" => pages::chats::library(s, c),
                "learn" => news::learn(s, c),
                "rights" => rights::page(s, c),
                "drive" => pages::drive::page(s, c),
                "ship" => pages::ship::page(s, c),
                _ => home::settings(s, c),
            });
        }
        if top == "settings" {
            f.page = "settings";
            f.parts = home::PARTS
                .iter()
                .enumerate()
                .map(|(i, p)| Part { name: home::part_name(l, i).into(), icon: p.0.into() })
                .collect();
            f.part = c.ui.settings as i32;
        }
    }
    let there = |id: &&String| c.e.see(|r| r.get(id).is_some());
    let other = c.ui.apart_room.as_ref().filter(|r| **r != c.ui.room).filter(there);
    if let Some(id) = other.filter(|_| c.ui.apart && !h.b("fresh")) {
        // it stays with that project, wherever he goes in the first window
        let k = Known { room: crate::known::room(c.e, id), ..c.k.clone() };
        let mut ui = c.ui.clone();
        (ui.room, ui.tab, ui.edit, ui.look) = (id.clone(), c.ui.apart_tab, None, None);
        ui.path = vec!["room".into()];
        let c = Ctx {
            e: c.e,
            k: &k,
            l,
            ui: &ui,
            prefs: c.prefs,
            code: c.code,
            made: c.made,
            dark: c.dark,
            names: Default::default(),
            stage: Default::default(),
            net: Default::default(),
        };
        let r = c.room();
        f.beside = Some((c.called(r.s("id"), r.s("title")), aside(&c, kept, &k.scene())));
        f.beside_at = (ui.tab as i32, waits(&c), true);
    } else if c.ui.apart && !h.b("fresh") {
        let r = c.room();
        f.beside = Some(if r.b("id") {
            // the same rows, when they stand beside the talk too
            let rows = if f.page == "project" { f.aside.clone() } else { aside(c, kept, &c.k.scene()) };
            f.waits = waits(c);
            f.tab = c.ui.tab as i32;
            f.beside_at = (f.tab, f.waits, c.ui.apart_room.is_some());
            (c.called(r.s("id"), r.s("title")), rows)
        } else {
            let rows = sheet(kept, |s| {
                s.empty(
                    "claude",
                    "idle",
                    l.t("No project is open", "ما فيه مشروع مفتوح"),
                    l.t("Open one, and its plan shows here.", "افتح مشروعاً، وتطلع خطته هنا."),
                    vec![],
                );
            });
            (String::new(), rows)
        });
    }
    f.page_title = title.clone();
    let need = h.l("rooms").iter().filter(|r| r.s("state") == "yours").count();
    f.window = [
        if need > 0 { format!("({need}) ") } else { String::new() },
        if title.is_empty() { String::new() } else { format!("{} · ", title.chars().take(40).collect::<String>()) },
        "Batriq".into(),
    ]
    .concat();
    f.over = sheet(kept, |s| pages::over(s, c));
    f.over_large = matches!(
        c.ui.over,
        Some(
            pages::Over::Compare(..)
                | pages::Over::File { .. }
                | pages::Over::Picture { .. }
                | pages::Over::Versions(_)
                | pages::Over::Clash(_)
        )
    );
    f
}

/// What can be done from here, each with its key. What needs an open project is there only with one.
fn commands(c: &Ctx, q: &str) -> Vec<batriq_ui::Hit> {
    let l = c.l;
    let hit = |icon: &str, name: &str, note: String, id: String| batriq_ui::Hit {
        id: id.into(),
        name: name.into(),
        note: note.into(),
        icon: icon.into(),
    };
    let his = c.prefs.get(crate::desk::KEYS);
    let inside = c.ui.path.first().is_some_and(|p| p == "room") && c.room().b("id");
    let code = c.ui.path.first().is_some_and(|p| p == "code");
    let mut out: Vec<batriq_ui::Hit> = keys::WAYS
        .iter()
        .filter(|w| match w.id {
            "commands" | "new-2" => false,
            "plan" | "focus" | "find" | "map" => inside,
            "stop" => c.k.home.b("going"),
            "space" => inside || code || c.ui.path.first().is_some_and(|p| p == "studio" || p == "net"),
            id => inside || !id.starts_with("tab-"),
        })
        .map(|w| hit(w.icon, w.name(l), keys::key_of(&his, w), cmd(&["key", w.id])))
        .collect();
    if code {
        let own = keys::EDITOR
            .iter()
            .map(|w| hit(w.icon, w.name(l), keys::key_at(&his, &keys::code(w.id)), cmd(&["code", w.id])));
        out.splice(0..0, own);
    }
    if inside {
        let t = c.called(c.room().s("id"), c.room().s("title"));
        let all = menu(c).into_iter().filter(|a| a.id != cmd(&["map", ""]));
        out.extend(all.map(|a| hit(if a.icon.is_empty() { "dot" } else { a.icon }, &a.name, t.clone(), a.id)));
    }
    let simple = c.simple();
    let dark = c.dark;
    let more = [
        ("gear", l.t("Learn Batriq", "تعلّم بطريق"), cmd(&["go", "learn"])),
        ("people", l.t("Specialists and teams", "الموظفون والفرق"), cmd(&["go", "staff"])),
        ("dot", l.t("More models", "نماذج إضافية"), cmd(&["go", "models"])),
        ("sum", l.t("Usage and budgets", "الاستهلاك والميزانية"), cmd(&["go", "usage"])),
        ("clock", l.t("Scheduled", "المجدول"), cmd(&["go", "scheduled"])),
        ("pen", l.t("My requests", "طلباتي الجاهزة"), cmd(&["go", "prompts"])),
        ("book", l.t("Skills", "المهارات"), cmd(&["go", "skills"])),
        ("heart", l.t("Memory", "الذاكرة"), cmd(&["go", "memory"])),
        ("ok", l.t("The app's health", "حالة التطبيق"), "health".to_string()),
        (
            "moon",
            if dark {
                l.t("Light look", "الوضع الفاتح")
            } else {
                l.t("Dark look", "الوضع الداكن")
            },
            cmd(&["look", if dark { "1" } else { "2" }]),
        ),
        (
            "eye",
            if simple {
                l.t("Show everything", "أظهر كل شيء")
            } else {
                l.t("Simple view", "العرض المبسط")
            },
            cmd(&["simple", if simple { "0" } else { "1" }]),
        ),
        ("talk", l.t("العربية", "English"), cmd(&["language", if l == Lang::Ar { "1" } else { "0" }])),
        ("pen", l.t("Change the keys", "غيّر الاختصارات"), "to-keys".to_string()),
    ];
    out.extend(more.into_iter().map(|(i, n, id)| hit(i, n, String::new(), id)));
    out.retain(|h| q.is_empty() || crate::typing::has(&format!("{} {}", h.name, h.note), q));
    out.sort_by_key(|h| !q.is_empty() && !crate::typing::has(&h.name, q));
    out
}
/// Where he may go by typing. What begins with `>` is a command.
pub fn hits(c: &Ctx, text: &str) -> Vec<batriq_ui::Hit> {
    use crate::typing::has;
    let l = c.l;
    let q = text.trim();
    if let Some(q) = q.strip_prefix('>') {
        return commands(c, q.trim());
    }
    let hit = |icon: &str, name: String, note: String, id: String| batriq_ui::Hit {
        id: id.into(),
        name: name.into(),
        note: note.into(),
        icon: icon.into(),
    };
    let mut all = vec![];
    if c.room().b("id") {
        let parts = [
            ("list", "The plan", "الخطة"),
            ("talk", "The minutes", "المحضر"),
            ("check", "The result", "النتيجة"),
            ("file", "The files", "الملفات"),
        ];
        let t = c.called(c.room().s("id"), c.room().s("title"));
        all.push(hit("people", c.t("The council", "المجلس"), t.clone(), cmd(&["room", c.room().s("id")])));
        all.extend(
            parts
                .iter()
                .enumerate()
                .map(|(i, p)| hit(p.0, c.t(p.1, p.2), t.clone(), cmd(&["part-of", &i.to_string()]))),
        );
    }
    let of = |r: &Value| {
        (hit("folder", c.called(r.s("id"), r.s("title")), standing(l, r).0.into(), cmd(&["room", r.s("id")])), true)
    };
    let rooms: Vec<_> = c.k.home.l("rooms").iter().map(of).collect();
    let places = [
        ("start", "pen", "New project", "مشروع جديد"),
        ("projects", "folder", "All projects", "كل المشاريع"),
        ("skills", "book", "Skills", "المهارات"),
        ("skills/tools", "gear", "Tools and connectors", "الأدوات والموصلات"),
        ("skills/templates", "list", "Templates", "القوالب"),
        ("scheduled", "clock", "Scheduled", "المجدول"),
        ("memory", "heart", "Memory", "الذاكرة"),
        ("team", "people", "Team and usage", "الفريق والحصص"),
        ("staff", "people", "Specialists and teams", "الموظفون والفرق"),
        ("models", "dot", "More models", "نماذج إضافية"),
        ("usage", "sum", "Usage and budgets", "الاستهلاك والميزانية"),
        ("news", "clock", "Notices", "الإشعارات"),
        ("prompts", "pen", "My requests", "طلباتي الجاهزة"),
        ("learn", "ok", "Learn Batriq", "تعلّم بطريق"),
        ("settings", "gear", "Settings", "الإعدادات"),
    ];
    if c.k.home.b("going") {
        all.push(hit(
            "stop",
            c.t("Stop everything", "أوقف الكل"),
            c.t("All that works or waits, in every project", "كل اللي يشتغل أو ينتظر، في كل المشاريع"),
            "stop-all".into(),
        ));
    }
    all.extend(places.iter().map(|p| hit(p.1, c.t(p.2, p.3), String::new(), cmd(&["go", p.0]))));
    let wear =
        if c.dark { c.t("Light look", "الوضع الفاتح") } else { c.t("Dark look", "الوضع الداكن") };
    all.push(hit(
        "gear",
        wear,
        c.t("The colour of the whole app", "لون التطبيق كله"),
        cmd(&["look", if c.dark { "1" } else { "2" }]),
    ));
    let mut out: Vec<batriq_ui::Hit>;
    if q.is_empty() {
        out = all;
        out.extend(rooms.into_iter().take(5).map(|r| r.0));
    } else {
        out = all
            .into_iter()
            .chain(rooms.into_iter().map(|r| r.0))
            .filter(|h| has(&format!("{} {}", h.name, h.note), q))
            .collect();
        out.sort_by_key(|h| !has(&h.name, q));
    }
    out.truncate(30);
    // what was said, in every talk
    if q.chars().count() > 2 {
        for m in c.e.see(|r| r.said(q, 8)) {
            let title = c.e.see(|r| r.get(&m.room).map(|x| x.title.clone())).unwrap_or_default();
            let by = m
                .by
                .map_or("", |b| if b == batriq_core::model::Who::User { l.t("you", "أنت") } else { c.name(b.id()) });
            let note = format!("{by} · {} · {}", c.called(&m.room, &title), c.when(&json!(m.at)));
            out.push(hit("talk", m.text, note, cmd(&["to-msg", &m.room, &m.message])));
        }
    }
    if q.chars().count() > 1 {
        let none = if out.is_empty() {
            c.t("Nothing here by that name", "ما فيه شيء هنا بهذا الاسم")
        } else {
            String::new()
        };
        out.push(hit(
            "book",
            say!(l, "Search for “{q}” in the skills", "ابحث عن «{q}» في المهارات"),
            none,
            cmd(&["look-in", "skills", q]),
        ));
        out.push(hit(
            "folder",
            say!(l, "Search for “{q}” in the projects", "ابحث عن «{q}» في المشاريع"),
            String::new(),
            cmd(&["look-in", "projects", q]),
        ));
    }
    out
}

// ---- on the screen ----
/// The models the window reads. They live on the window's own thread.
pub struct Screen {
    projects: Vec<Listed>,
    talk: Rc<Rows>,
    card: Rc<Rows>,
    aside: Rc<Rows>,
    aide: Rc<Rows>,
    studio: Rc<Rows>,
    net: Rc<Rows>,
    net_menu: Vec<Act>,
    foot: Vec<Act>,
    options: Rc<Rows>,
    steer: Rc<Rows>,
    start: Rc<Rows>,
    list: Rc<Rows>,
    over: Rc<Rows>,
    beside: Rc<Rows>,
    beside_of: (String, i32),
    place: String,
    tab: i32,
    talked: usize,
    menu: Vec<Act>,
    examples: Vec<Act>,
    last: Act,
    written: u64,
}
pub fn same<T: Clone + PartialEq + 'static>(old: ModelRc<T>, new: Vec<T>, set: impl FnOnce(ModelRc<T>)) {
    if let Some(v) = old.as_any().downcast_ref::<VecModel<T>>().filter(|v| v.row_count() == new.len()) {
        for (i, x) in new.into_iter().enumerate() {
            if v.row_data(i).as_ref() != Some(&x) {
                v.set_row_data(i, x);
            }
        }
        return;
    }
    set(ModelRc::from(Rc::new(VecModel::from(new))));
}
impl Screen {
    pub fn new(app: &App, kept: &Kept) -> Screen {
        let new = || Rows::new(kept);
        let s = Screen {
            projects: vec![],
            talk: new(),
            card: new(),
            aside: new(),
            aide: new(),
            studio: new(),
            net: new(),
            net_menu: vec![],
            foot: vec![],
            options: new(),
            steer: new(),
            start: new(),
            list: new(),
            over: new(),
            beside: new(),
            beside_of: Default::default(),
            place: String::new(),
            tab: 0,
            talked: 0,
            menu: vec![],
            examples: vec![],
            last: Act::default(),
            written: 0,
        };
        let d = app.global::<Data>();
        let of = |r: &Rc<Rows>| ModelRc::<Block>::from(r.clone() as Rc<dyn Model<Data = Block>>);
        d.set_talk(of(&s.talk));
        d.set_card(of(&s.card));
        d.set_aside(of(&s.aside));
        app.global::<batriq_ui::Code>().set_aide(of(&s.aide));
        app.global::<batriq_ui::Studio>().set_side(of(&s.studio));
        app.global::<batriq_ui::Net>().set_side(of(&s.net));
        d.set_options(of(&s.options));
        d.set_steer(of(&s.steer));
        d.set_start(of(&s.start));
        d.set_page(of(&s.list));
        d.set_over(of(&s.over));
        s
    }
    /// Gives the second window its rows.
    pub fn beside(&self, b: &Beside) {
        b.set_list(ModelRc::<Block>::from(self.beside.clone() as Rc<dyn Model<Data = Block>>));
    }
    fn all(&self) -> [&Rc<Rows>; 12] {
        [
            &self.talk,
            &self.card,
            &self.aside,
            &self.aide,
            &self.studio,
            &self.net,
            &self.options,
            &self.steer,
            &self.start,
            &self.list,
            &self.over,
            &self.beside,
        ]
    }
    pub fn tick(&self) {
        self.all().into_iter().for_each(|r| r.tick());
    }
    pub fn refill(&self) {
        self.all().into_iter().for_each(|r| r.refill());
    }
    pub fn arrived(&self) {
        self.all().into_iter().for_each(|r| r.arrived());
    }
    fn show_net(&mut self, app: &App, n: pages::net::Show) {
        let g = app.global::<batriq_ui::Net>();
        let t = |s: &str| SharedString::from(s);
        let st = &n.stage;
        g.set_title(t(&n.title));
        g.set_note(t(&crate::md::sided(n.note)));
        g.set_note_tone(n.tone.into());
        g.set_banner(t(&n.banner));
        g.set_offline(n.offline);
        g.set_about(t(&n.about));
        g.set_count(t(&n.count));
        let (none, note, does) = n.none.unwrap_or_default();
        if g.get_none() != none.as_str() {
            g.set_none_acts(acts(&does));
        }
        g.set_none(t(&none));
        g.set_none_note(t(&note));
        g.set_mode(st.left.mode as i32);
        g.set_list(st.left.list);
        g.set_chat(st.left.chat);
        g.set_panel(!st.left.shut || !st.on.is_empty());
        g.set_can_back(!st.back.is_empty());
        g.set_moving(st.moving);
        g.set_can_follow(st.at.is_none() && st.net.live);
        same(g.get_plates(), n.plates, |m| g.set_plates(m));
        same(g.get_kinds(), n.kinds, |m| g.set_kinds(m));
        same(g.get_found(), n.found, |m| g.set_found(m));
        same(g.get_rows(), n.rows, |m| g.set_rows(m));
        same(g.get_knots(), n.knots, |m| g.set_knots(m));
        same(g.get_strips(), n.strips, |m| g.set_strips(m));
        g.set_live(st.at.is_none());
        g.set_goes(st.net.live);
        g.set_playing(st.playing);
        g.set_speed(t(&pages::net::speed_name(st)));
        g.set_at(n.place);
        g.set_clock(t(&n.clock));
        g.set_caption(t(&n.caption));
        g.set_fresh(n.fresh);
        g.set_stall(n.stall);
        self.net.set(n.side);
        g.set_turned(st.turned);
        if self.net_menu != n.menu {
            g.set_menu(acts(&n.menu));
            self.net_menu = n.menu;
        }
    }
    pub fn show(&mut self, app: &App, desk: &Desk, mut f: Frame) {
        let (d, nav) = (app.global::<Data>(), app.global::<Nav>());
        let moved = self.place != f.place;
        let t = |s: &str| SharedString::from(s);
        app.set_name(t(&f.window));
        // a menu made again is another menu to the window, so they are compared before
        if self.projects != f.projects {
            let one = |p: &Listed| Project {
                id: t(&p.id),
                title: t(&p.title),
                full: t(&p.full),
                state: t(&p.state),
                tone: p.tone.into(),
                when: t(&p.when),
                group: p.group.into(),
                menu: acts(&p.menu),
            };
            same(d.get_projects(), f.projects.iter().map(one).collect(), |m| d.set_projects(m));
            self.projects = f.projects;
        }
        d.set_usage(t(&f.usage));
        d.set_skills(f.skills);
        d.set_hints(f.hints);
        d.set_going(f.going);
        d.set_news(f.news);
        nav.set_keying(f.keying);
        d.set_word(f.word.into());
        d.set_warning(t(&f.warning));
        d.set_now(t(&f.now));
        d.set_over_large(f.over_large);
        let covered = d.get_over().row_count() > 0;
        self.over.set(f.over);
        // while it is locked nothing of his stays in the second window either
        let (name, rows) = f.beside.unwrap_or_default();
        self.beside.set(rows);
        crate::desk::BESIDE.with_borrow(|b| {
            let Some(b) = b else { return };
            b.set_name(t(&name));
            let (tab, waits, stays) = f.beside_at;
            b.set_tab(tab);
            b.set_waits(waits);
            b.set_stays(stays);
            let now = (if stays { name.clone() } else { f.now.clone() }, tab);
            if self.beside_of != now {
                self.beside_of = now;
                b.invoke_to_top();
            }
            // what is asked from there is asked in the first window
            if !covered && self.over.row_count() > 0 && !desk.focused.load(std::sync::atomic::Ordering::Relaxed) {
                desk.front();
            }
        });
        d.set_page_title(t(&f.page_title));
        if f.page == "code" {
            self.aide.set(f.aide);
        }
        if f.page == "studio" {
            self.studio.set(f.studio);
            if self.foot != f.foot {
                app.global::<batriq_ui::Studio>().set_foot(acts(&f.foot));
                self.foot = f.foot;
            }
            let s = app.global::<batriq_ui::Studio>();
            if s.get_menu().row_count() == 0 {
                s.set_menu(acts(&crate::studio::menu(desk)));
            }
        }
        if let Some(n) = f.net {
            if n.talk {
                self.talk.set(f.talk);
            }
            self.show_net(app, n);
            f.talk = vec![];
        }
        if f.page == "project" {
            let low = moved || app.invoke_talk_low();
            d.set_title(t(&f.title));
            d.set_note(t(&crate::md::sided(f.note)));
            d.set_note_tone(f.note_tone.into());
            same(d.get_seats(), f.seats, |m| d.set_seats(m));
            if let Some((a, b)) = f.pass {
                d.set_pass_from(a);
                d.set_pass_to(b);
                d.set_passes(d.get_passes() + 1);
            }
            let n = f.talk.len();
            self.talk.set(f.talk);
            self.card.set(f.card);
            self.aside.set(f.aside);
            self.options.set(f.options);
            self.steer.set(f.steer);
            if self.menu != f.menu {
                d.set_menu(acts(&f.menu));
                self.menu = f.menu;
            }
            d.set_tab(f.tab);
            d.set_waits(f.waits);
            d.set_answers(t(&f.answers));
            d.set_has_picture(f.picture.is_some());
            d.set_picture(f.picture.map(|p| pictures::of(&p, 240).image).unwrap_or_default());
            if moved {
                d.set_draft(desk.kept().text(&box_key(&f.now)).into());
                d.set_opened(false);
                d.set_finding(false);
            }
            let to = desk.ui().at_message.take();
            let to = to.and_then(|m| {
                (0..self.talk.row_count()).find(|i| self.talk.row_data(*i).is_some_and(|b| b.key == m.as_str()))
            });
            if let Some(row) = to {
                // it is guessed how far down that is, and right once the rows near it have their heights
                for ms in [60, 250, 600] {
                    let w = app.as_weak();
                    slint::Timer::single_shot(std::time::Duration::from_millis(ms), move || {
                        if let Some(a) = w.upgrade() {
                            a.invoke_talk_row(row as i32);
                        }
                    });
                }
            } else if low && (moved || n != self.talked) {
                let w = app.as_weak();
                // once the new rows have their heights
                slint::Timer::single_shot(std::time::Duration::from_millis(30), move || {
                    if let Some(a) = w.upgrade() {
                        a.invoke_talk_end();
                    }
                });
            }
            if self.tab != f.tab || moved {
                app.invoke_side_top();
            }
            (self.talked, self.tab) = (n, f.tab);
        } else if f.page == "start" {
            d.set_hello(t(&f.hello));
            d.set_hello_note(t(&f.hello_note));
            same(d.get_mates(), f.mates, |m| d.set_mates(m));
            if self.examples != f.examples {
                d.set_examples(acts(&f.examples));
                self.examples = f.examples;
            }
            self.start.set(f.start);
            d.set_kept_in(t(&f.kept_in));
            d.set_trouble(t(&f.trouble));
            d.set_optioned(f.optioned);
            d.set_choosing(f.choosing);
            if self.last != f.last {
                if let Some(a) = acts(std::slice::from_ref(&f.last)).row_data(0) {
                    d.set_last(a);
                }
                self.last = f.last;
            }
            d.set_folder(t(&f.folder));
            d.set_has_new_picture(f.new_picture.is_some());
            d.set_new_picture(f.new_picture.map(|p| pictures::of(&p, 240).image).unwrap_or_default());
        } else {
            self.list.set(f.list);
            same(d.get_parts(), f.parts, |m| d.set_parts(m));
            d.set_part(f.part);
        }
        nav.set_page(f.page.into());
        nav.set_at(t(&f.at));
        let written = desk.kept().written();
        if self.written != written {
            // what was sent is not in its box any more
            self.written = written;
            self.refill();
        }
        self.place = f.place;
        if moved {
            if f.page == "page" || f.page == "settings" {
                app.invoke_page_top();
            }
            app.invoke_write();
        } else if covered && self.over.row_count() == 0 {
            app.invoke_write();
        }
        let look = if f.page == "page" { desk.ui().look.take() } else { None };
        if let Some(m) = look
            && let Some(i) = (0..self.list.row_count()).find(|i| self.list.row_data(*i).is_some_and(|b| b.who == *m))
        {
            // down to the first buttons under his name, so that what he came for is in sight with it
            let row = (i..self.list.row_count())
                .find(|n| self.list.row_data(*n).is_some_and(|b| b.kind == "acts"))
                .unwrap_or(i);
            // once the page is drawn: before that it does not know how far down that is. What was guessed the first time
            // is right the second
            for ms in [80, 350] {
                let w = app.as_weak();
                slint::Timer::single_shot(std::time::Duration::from_millis(ms), move || {
                    if let Some(a) = w.upgrade() {
                        a.invoke_page_row(row as i32);
                    }
                });
            }
        }
        desk.saw_dark(app.global::<Theme>().get_dark());
    }
}
/// Where what he writes in a project is kept.
pub fn box_key(room: &str) -> String {
    format!("box-{room}")
}
