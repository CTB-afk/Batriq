//! What each page says. Every word comes from what is known; nothing here is made up.
mod said;
#[macro_use]
mod words;
pub mod aide;
pub mod away;
pub mod board;
pub mod chats;
pub mod council;
pub mod drive;
pub mod fails;
pub mod health;
pub mod history;
pub mod home;
pub mod hub;
pub mod insight;
pub mod lab;
pub mod map;
pub mod models;
pub mod net;
pub mod phone;
pub mod plan;
pub mod recall;
pub mod result;
pub mod rights;
pub mod ship;
pub mod skills;
pub mod staff;
pub mod steer;
pub mod studio;
pub mod talk;
pub mod update;
pub mod usage;

use crate::rows::{Act, Kept, Pic, Row, Sheet, act, cmd};
use batriq_core::Read;
use batriq_core::scene::Known;
use batriq_core::words::{Lang, name, when};
use batriq_runtime::Engine;
pub use said::said;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
pub use words::*;

/// Asked before something that is hard to undo, or anything else that comes over the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Over {
    Sure {
        title: String,
        text: Vec<String>,
        yes: String,
        tone: &'static str,
        then: String,
    },
    /// What a project is called in his list.
    Rename(String),
    /// Before he leaves the project to them.
    Leave,
    /// Every file of the last task, or of two points, as it was and as it is. The words are what is compared; none for the task.
    Compare(Vec<Change>, String),
    NewPoint,
    /// What a new chat begins with.
    Carry,
    Rewind(batriq_engine::rewind::Rewind),
    /// A project went into one file: where, how many files and notes, and which were left out because of a key.
    Parcel {
        to: PathBuf,
        files: usize,
        notes: usize,
        left: Vec<String>,
        hidden: usize,
    },
    /// Which project this talk moves to.
    MoveTalk(String),
    Export,
    Exported(crate::export::Made),
    /// A request he keeps; no number for a new one.
    Prompt(String),
    /// The next press is the key of this.
    Key(String),
    Tags(String),
    /// What a task waits for, when it is due, and the rest.
    Place(board::Placing),
    /// What going back to it would do.
    Point(String, batriq_engine::history::Effect),
    Versions(history::Sides),
    Clash(String),
    Health(health::State),
    Report(String),
    /// A place on the picture of a page.
    Mark(Marked),
    /// A file, read here.
    File {
        name: String,
        text: String,
    },
    Picture {
        file: PathBuf,
        label: String,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub file: String,
    pub before: Option<PathBuf>,
    pub after: Option<PathBuf>,
    pub picture: bool,
    pub diff: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Marked {
    pub room: String,
    pub shot: PathBuf,
    pub phone: bool,
    pub page: String,
    pub tag: String,
    pub text: String,
    /// Left, top, width and height, by the width the page had.
    pub at: [f64; 4],
    pub width: f64,
    pub cut: PathBuf,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Start {
    pub folder: Option<PathBuf>,
    /// A project of his is already open in that folder.
    pub known: Option<String>,
    pub file: Option<PathBuf>,
    pub models: HashMap<String, String>,
}
/// Where he is in the app, and what he has begun there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ui {
    /// The page and what is open in it, as in `skills/offer/<id>`.
    pub path: Vec<String>,
    pub room: String,
    /// Beside the talk: plan, minutes, result, files.
    pub tab: usize,
    /// It is in sight, beside the talk.
    pub side: bool,
    /// When he left, for what happened meanwhile.
    pub back: Option<(String, i64)>,
    /// The same for all the projects, and whether he has read it.
    pub since: Option<i64>,
    pub since_read: bool,
    pub edit: Option<String>,
    pub note: Option<String>,
    /// A model he is adding.
    pub adding: Option<models::Adding>,
    /// The programs for models on this computer, once he has looked.
    pub around: Option<Vec<batriq_runtime::Near>>,
    /// The models on this computer that find by meaning, once he has looked: the link, its program and the model.
    pub sensers: Option<Vec<(String, String, String)>>,
    /// Tools and templates he is adding.
    pub hub: hub::Hub,
    /// How he wants the project made ready.
    pub ship: ship::Shipping,
    /// How he wants a project handed over whole.
    pub drive: drive::Driving,
    /// A file of notes he chose, before anything of it is kept.
    pub notes_in: Option<String>,
    /// The picture he attached in this project.
    pub image: Option<String>,
    /// The message he answers.
    pub reply: Option<String>,
    /// The message that is read aloud.
    pub reading: Option<String>,
    /// The talk is opened for this message: it goes to it once.
    pub at_message: Option<String>,
    pub to: Vec<String>,
    pub sent: HashSet<String>,
    pub by_hand: HashSet<String>,
    pub paste_to: Option<String>,
    /// The answer he chose for each question, by the task and its place.
    pub picks: HashMap<String, usize>,
    pub start: Start,
    /// Which skills are listed.
    pub area: String,
    pub over: Option<Over>,
    pub settings: usize,
    /// Where he was before the settings.
    pub before: String,
    /// Whom the page is opened for: it goes down to him once.
    pub look: Option<String>,
    pub options: bool,
    /// The map goes through its record by itself.
    pub playing: bool,
    /// The plan has its own window.
    pub apart: bool,
    /// The project that window stays with, whichever one is open here, and its part.
    pub apart_room: Option<String>,
    pub apart_tab: usize,
    /// What came after this is new to him.
    pub news_from: i64,
    /// Nothing of his is shown until he writes his code.
    pub locked: bool,
    pub lock_says: String,
    /// The point he compares another with.
    pub with: Option<String>,
    /// The copies of the records that were opened for trial: the projects and skills in it, or that it is damaged.
    pub tried: HashMap<PathBuf, Result<(usize, usize), ()>>,
    /// The assistant is open beside the code.
    pub aide: bool,
    /// Why a part of a suggestion could not be put in its file, by its message and number.
    pub clash: HashMap<String, &'static str>,
}
impl Ui {
    /// He is here again. What he has not read yet stays, and is told together with the rest.
    pub fn came_back(&mut self, left: i64) {
        if self.since.is_none() || self.since_read {
            (self.since, self.since_read) = (Some(left), false);
        }
    }
}
/// Rows that cost something to make, kept while what they come from is the same.
pub type Made = Mutex<HashMap<String, (u64, Vec<Row>)>>;
pub struct Ctx<'a> {
    pub e: &'a Engine,
    pub k: &'a Known,
    pub l: Lang,
    pub ui: &'a Ui,
    pub prefs: &'a crate::prefs::Prefs,
    pub code: &'a crate::privacy::Lock,
    pub made: &'a Made,
    pub dark: bool,
    pub names: std::cell::OnceCell<crate::names::Names>,
    /// What the studio shows, when he is in it.
    pub stage: crate::studio::Stage,
    /// The same of the network.
    pub net: crate::net::Stage,
}
impl Ctx<'_> {
    /// He asked for only what he needs every day.
    pub fn simple(&self) -> bool {
        self.prefs.on("simple", false)
    }
    pub fn t(&self, en: &str, ar: &str) -> String {
        self.l.t(en, ar).into()
    }
    pub fn room(&self) -> &Value {
        &self.k.room
    }
    /// A project's short name, by its number or, where only that is known, by its title.
    pub fn called(&self, id: &str, title: &str) -> String {
        let rooms = self.k.home.l("rooms");
        match rooms.iter().find(|r| r.s("id") == id).or_else(|| rooms.iter().find(|r| r.s("title") == title)) {
            Some(r) => self.named(r).0,
            None => title.into(),
        }
    }
    /// The name in the list, and all of it.
    pub fn named(&self, r: &Value) -> (String, String) {
        let all = self.names.get_or_init(|| crate::names::all(self.prefs, self.k.home.l("rooms")));
        all.get(r.s("id")).cloned().unwrap_or_else(|| (r.s("title").into(), r.s("title").into()))
    }
    pub fn name(&self, id: &str) -> &'static str {
        name(self.l, id)
    }
    pub fn member(&self, id: &str) -> &Value {
        self.k.home.at("members").at(id)
    }
    pub fn team(&self) -> Vec<&str> {
        strs(self.k.room.l("team"))
    }
    pub fn account(&self, id: &str) -> bool {
        self.member(id).s("mode") == "account"
    }
    /// The date of something saved, as it is said.
    pub fn when(&self, v: &Value) -> String {
        batriq_core::words::moment(v).map_or(String::new(), |t| when(self.l, t))
    }
    /// The real place of a file the records name.
    pub fn file(&self, name: &str) -> Option<PathBuf> {
        let id = &self.ui.room;
        self.e.see(|r| r.file_of(id, name))
    }
    pub fn pic(&self, name: &str, label: &str) -> Option<Pic> {
        Some(Pic { file: self.file(name)?, label: label.into(), id: cmd(&["open", name]), tall: false })
    }
    /// Is a page of settings in this project's own words, or the engine's? Fixed sentences of the engine are said in his language.
    pub fn said(&self, s: &str) -> String {
        said(self.l, s)
    }
    pub fn idle(&self) -> bool {
        idle(self.room())
    }
}
/// Goes to another page.
pub fn go(name: impl Into<String>, path: &str) -> Act {
    act(name, cmd(&["go", path]))
}
/// Asks first. `then` is what a yes does.
pub fn sure(title: &str, text: &str, yes: &str, then: &str) -> String {
    cmd(&["sure", title, text, yes, "", then])
}
pub fn sure_risk(title: &str, text: &str, yes: &str, then: &str) -> String {
    cmd(&["sure", title, text, yes, "risk", then])
}
pub fn strs(l: &[Value]) -> Vec<&str> {
    l.iter().filter_map(Value::as_str).collect()
}
pub fn idle(r: &Value) -> bool {
    r.at("turn").is_null() && !r.l("tasks").iter().any(|t| ["running", "queued"].contains(&t.s("status")))
}
pub fn has_result(t: Option<&Value>) -> bool {
    t.is_some_and(|t| ["done", "attention"].contains(&t.s("status")) && !t.l("goals").is_empty())
}
pub fn is_picture(f: &str) -> bool {
    let f = f.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".webp"].iter().any(|x| f.ends_with(x))
}
/// A page of words with a sign before each.
pub fn plain(s: &mut Sheet, l: &[&str], sign: &'static str) {
    for x in l {
        s.row(sign, *x, "");
    }
}
/// What comes over the page.
pub fn over(s: &mut Sheet, c: &Ctx) {
    match &c.ui.over {
        None => {}
        Some(Over::Sure { title, text, yes, tone, .. }) => {
            s.lead(title.as_str(), "");
            text.iter().for_each(|t| {
                s.say(t);
            });
            let mut y = act(yes.as_str(), "yes").go();
            if *tone == "risk" {
                y = y.risk();
            }
            // “Cancel” could be read as cancelling the work it asks about
            s.acts([y, act(c.t("No, go back", "لا، ارجع"), "shut")]);
        }
        Some(Over::Key(id)) => home::key_over(s, c, id),
        Some(Over::Rename(id)) => {
            let l = c.l;
            let r = c.k.home.l("rooms").iter().find(|r| r.s("id") == id).cloned().unwrap_or_default();
            let (name, full) = c.named(&r);
            s.lead(l.t("Rename in the list", "غيّر الاسم في القائمة"), "");
            let f = s.field("rename", l.t("Name", "الاسم"), l.t("Example: Palm café", "مثال: مقهى النخلة"));
            f.value = name;
            // Enter in the box saves it too
            f.look = "enter";
            f.menu = vec![act("", cmd(&["rename-save", id]))];
            s.dim(&say!(
                l,
                "Only the name you see changes. The files and your request stay as they are.",
                "يتغيّر الاسم اللي تشوفه فقط. الملفات وطلبك باقية كما هي."
            ));
            s.dim(&full);
            s.acts([
                act(l.t("Save the name", "احفظ الاسم"), cmd(&["rename-save", id])).go(),
                act(l.t("Use the short name", "ارجع للاسم المختصر"), cmd(&["rename-off", id])),
                act(l.t("Cancel", "إلغاء"), "shut"),
            ]);
        }
        Some(Over::Leave) => council::leaving(s, c),
        Some(Over::Compare(l, what)) => insight::compare(s, c, l, what),
        Some(Over::NewPoint) => history::new_point(s, c),
        Some(Over::Carry) => chats::carrying(s, c),
        Some(Over::Rewind(r)) => talk::rewinding(s, c, r),
        Some(Over::Parcel { to, files, notes, left, hidden }) => {
            history::parcel(s, c, to, (*files, *notes, *hidden), left);
        }
        Some(Over::MoveTalk(id)) => talk::moving(s, c, id),
        Some(Over::Export) => chats::exporting(s, c),
        Some(Over::Exported(m)) => chats::exported(s, c, m),
        Some(Over::Prompt(id)) => chats::one(s, c, id),
        Some(Over::Tags(id)) => board::tags(s, c, id),
        Some(Over::Place(p)) => board::place(s, c, p),
        Some(Over::Point(id, e)) => history::point(s, c, id, e),
        Some(Over::Versions(x)) => history::versions(s, c, x),
        Some(Over::Clash(id)) => history::clash(s, c, id),
        Some(Over::Health(x)) => health::page(s, c, x),
        Some(Over::Report(t)) => health::report_page(s, c, t),
        Some(Over::Mark(m)) => result::mark_form(s, c, m),
        Some(Over::File { name, text }) => {
            s.lead(name.rsplit('/').next().unwrap_or(name), name.as_str());
            if name.to_ascii_lowercase().ends_with(".md") {
                crate::md::write(s, text, c.dark);
            } else {
                let lang = name.rsplit('.').next().unwrap_or("").to_lowercase();
                crate::md::code_block(s, &lang, text, c.dark);
            }
            s.acts([
                act(c.t("Show it in its folder", "اعرضه في مجلده"), cmd(&["reveal", name])).icon("folder"),
                act(c.t("Done", "تم"), "shut"),
            ]);
        }
        Some(Over::Picture { file, label }) => {
            s.lead(label.as_str(), "");
            let r = s.add("pics");
            r.pics = vec![Pic { file: file.clone(), ..Pic::default() }];
            r.share = 900.0;
            s.acts([act(c.t("Done", "تم"), "shut")]);
        }
    }
}
