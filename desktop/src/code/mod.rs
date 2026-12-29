//! The editor of a project, between its engine (`batriq-code`) and the window. It lives on the window's own thread, and what takes long is done
//! elsewhere and brought back. Nothing of it is made before he opens it the first time.
mod aide;
pub use aide::mode_name;
pub mod call;
mod low;
mod show;
mod side;
mod tongue;

use crate::desk::Desk;
use crate::keys;
use crate::pages::many;
use crate::rows::{CUT, cmd};
use batriq_code::files::{self, FileError, Stamp};
use batriq_code::find::{self, Ask, Hit};
use batriq_code::look::{Colours, tongue_of};
use batriq_code::paint::{Change, Painter, Side, View, WRAPS};
use batriq_code::text::{Doc, Edit, Go, Pos, Sel, pos};
use batriq_core::Read;
use batriq_ui::{App, Code};
use low::Low;
use serde_json::{Value, json};
use side::{Beside, Chooser};
use slint::{ComponentHandle, Weak};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tongue::Tongues;

/// Where the app keeps its data.
pub static DATA: OnceLock<PathBuf> = OnceLock::new();
thread_local! {
    static BENCH: RefCell<Option<Bench>> = const { RefCell::new(None) };
}
/// What is to be drawn again.
pub const TEXT: u8 = 1;
pub const LIST: u8 = 2;
pub const LOW: u8 = 4;
pub const FOOT: u8 = 8;
pub const ALL: u8 = 15;
/// Larger than this is read away from the window.
const HEAVY: u64 = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Stand {
    #[default]
    Good,
    /// It was written elsewhere, and he has changes of his own.
    Changed,
    Gone,
}
struct File {
    doc: Doc,
    colours: Colours,
    stamp: Option<Stamp>,
    stand: Stand,
    /// It is on its way, or could not be read.
    wait: bool,
    err: Option<FileError>,
    /// Only to be read: a comparison. With the name it goes by.
    only: Option<(String, Vec<Side>)>,
    head: Option<String>,
    changed: Vec<(usize, Change)>,
    /// The text these belong to: what the server was told, what is kept beside the project, and what was compared.
    told: usize,
    kept: usize,
    marked: usize,
    edited: Instant,
    lines: usize,
}
impl File {
    fn new(rel: &str, text: &str, dark: bool) -> File {
        File {
            doc: Doc::new(text),
            colours: Colours::new(rel, text.len(), dark),
            stamp: None,
            stand: Stand::Good,
            wait: false,
            err: None,
            only: None,
            head: None,
            changed: vec![],
            told: usize::MAX,
            kept: 0,
            marked: usize::MAX,
            edited: Instant::now(),
            lines: 0,
        }
    }
    fn reads(&self) -> bool {
        !self.wait && self.err.is_none()
    }
    fn writes(&self) -> bool {
        self.reads() && self.only.is_none()
    }
}
/// Where he was in a file.
#[derive(Debug, Clone, Default)]
struct Seen {
    top: f32,
    left: f32,
    sels: Vec<Sel>,
}
#[derive(Default)]
struct Place {
    tabs: Vec<String>,
    now: usize,
    seen: HashMap<String, Seen>,
    width: f32,
    height: f32,
}
impl Place {
    fn file(&self) -> Option<&String> {
        self.tabs.get(self.now)
    }
}
/// One project as he left it in the editor.
struct Work {
    room: String,
    root: PathBuf,
    files: HashMap<String, File>,
    places: Vec<Place>,
    now: usize,
    down: bool,
    closed: Vec<String>,
    stops: BTreeMap<String, Vec<usize>>,
    /// The commands he allowed here, with what they would run.
    allowed: HashSet<String>,
    beside: Beside,
    low: Low,
    tongues: Tongues,
    aide: aide::Aide,
    /// Something of it is not kept yet.
    loose: bool,
}
#[derive(Default)]
struct Finding {
    text: String,
    with: String,
    ask: Ask,
    hits: Vec<Hit>,
    /// The file and the text they were found in.
    of: (String, usize),
    now: Option<usize>,
    bad: String,
}
struct Press {
    at: Instant,
    x: f32,
    y: f32,
    times: u8,
    from: Pos,
    unit: (Pos, Pos),
    block: bool,
}
type Later = Box<dyn FnOnce(&mut Bench)>;
struct Bench {
    desk: Desk,
    app: Weak<App>,
    painter: Painter,
    works: Vec<Work>,
    now: usize,
    again: u8,
    finding: Finding,
    press: Option<Press>,
    /// Where he writes: 0 and 1 are the files, 8 is the terminal, and -1 is anywhere else.
    held: i32,
    chooser: Option<Chooser>,
    /// What he was asked about, until his yes.
    later: Option<Later>,
    here: Vec<batriq_ui::Act>,
    dark: bool,
    ticks: u32,
    _timer: slint::Timer,
    soon: slint::Timer,
    next: aide::Next,
}

/// Does something with the editor, on the window's thread.
fn with(f: impl FnOnce(&mut Bench)) {
    BENCH.with(|b| match b.try_borrow_mut() {
        Ok(mut b) => {
            if let Some(b) = b.as_mut().filter(|b| !b.works.is_empty()) {
                f(b);
                b.show();
            }
        }
        Err(_) => tracing::warn!("the editor was asked while it worked"),
    });
}
/// The same, from any thread.
fn back(desk: &Desk, f: impl FnOnce(&mut Bench) + Send + 'static) {
    desk.with_app(move |_| with(f));
}
fn dir_of(room: &str) -> PathBuf {
    DATA.get().cloned().unwrap_or_default().join("code").join(room)
}
/// Everything the editor runs for one project ends: its commands, its terminals, and a run he was stepping through.
pub fn stop_room(room: &str) {
    let room = room.to_string();
    with(move |b| {
        let run = b.desk.run().clone();
        let Some(w) = b.works.iter_mut().find(|w| w.room == room) else { return };
        w.low.outs.iter().filter_map(|o| o.stop.as_ref()).for_each(|s| s.cancel());
        w.low.terms.clear();
        w.low.term = 0;
        if let Some(s) = w.beside.run.clone() {
            run.spawn(async move { s.end().await });
        }
        b.again |= LOW | FOOT;
    });
}
/// He opened the page: the project he is in, as he left it.
pub fn enter(desk: &Desk) {
    let desk = desk.clone();
    desk.clone().with_app(move |a| {
        let room = desk.ui().room.clone();
        let root = match desk.engine().see(|r| r.folder_of(&room)) {
            Ok(r) => r,
            Err(e) => return desk.say(e.to_string(), true),
        };
        BENCH.with(|b| {
            let Ok(mut b) = b.try_borrow_mut() else { return };
            let b = b.get_or_insert_with(|| Bench::new(&desk, a));
            b.enter(&room, root);
            b.show();
        });
    });
}
/// Something of the assistant's, pressed in either talk. It is done in the editor of the project he is in.
pub fn aide(desk: &Desk, p: &[String]) {
    let mut p = p.to_vec();
    let Some(k) = p.first_mut() else { return };
    *k = if k == "run" { k.clone() } else { format!("aide-{k}") };
    if desk.ui().path.first().is_none_or(|x| x != "code") {
        desk.goto("code");
    }
    desk.with_app(move |_| act(&p));
}
/// What a button of it does, when it is pressed from outside of the page: a question, or the list of commands.
pub fn act(p: &[String]) {
    with(|b| b.act(p));
}
/// The app closes: all that is not saved is kept.
pub fn keep_all() {
    with(|b| {
        for i in 0..b.works.len() {
            b.keep(i, true);
            b.works[i].tongues.stop();
            b.works[i].low.end();
        }
    });
}
/// Is something written there and not saved?
fn listen(a: &App) {
    let c = a.global::<Code>();
    c.on_act(|id| {
        let p: Vec<String> = id.split(CUT).map(String::from).collect();
        crate::actions::note_press(&format!("code:{}", p[0]));
        with(|b| b.act(&p));
    });
    c.on_key(|at, text, ctrl, shift, alt| {
        let mut taken = false;
        with(|b| taken = b.key(at, &text, ctrl, shift, alt));
        taken
    });
    c.on_press(|at, x, y, ctrl, shift, alt| with(|b| b.pressed(at, x, y, ctrl, shift, alt)));
    c.on_drag(|at, x, y| with(|b| b.dragged(at, x, y)));
    c.on_up(|_| with(|b| b.press = b.press.take().filter(|p| !p.block)));
    c.on_asked(|at, x, y| with(|b| b.asked(at, x, y)));
    c.on_wheel(|at, x, y, ctrl| with(|b| b.wheel(at, x, y, ctrl)));
    c.on_to(|at, x, y| with(|b| b.to(at, x, y)));
    c.on_over(|at, x, y| with(|b| b.over(at, x, y)));
    c.on_size(|at, w, h| {
        // it is told while the page is made, when nothing else may be asked
        slint::Timer::single_shot(Duration::ZERO, move || with(|b| b.size(at, w, h)));
    });
    c.on_focus(|at, on| {
        slint::Timer::single_shot(Duration::ZERO, move || with(|b| b.focus(at, on)));
    });
    c.on_typed(|k, t| with(|b| b.typed(&k, &t)));
    c.on_way(|text, ctrl, shift, alt| {
        let mut way = "";
        BENCH.with(|b| {
            if let Ok(Some(b)) = b.try_borrow().as_deref() {
                way = b.way(&text, ctrl, shift, alt);
            }
        });
        way.into()
    });
}
/// The name of a key that writes nothing.
fn named(text: &str) -> &'static str {
    use slint::platform::Key as K;
    const F: [&str; 12] = ["f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12"];
    let Some(c) = text.chars().next() else { return "" };
    let l = [
        (K::LeftArrow, "left"),
        (K::RightArrow, "right"),
        (K::UpArrow, "up"),
        (K::DownArrow, "down"),
        (K::Home, "home"),
        (K::End, "end"),
        (K::PageUp, "pageup"),
        (K::PageDown, "pagedown"),
        (K::Return, "enter"),
        (K::Tab, "tab"),
        (K::Backtab, "backtab"),
        (K::Backspace, "backspace"),
        (K::Delete, "delete"),
        (K::Escape, "escape"),
        (K::Insert, "insert"),
        (K::Space, "space"),
    ];
    if let Some(x) = l.iter().find(|x| char::from(x.0) == c) {
        return x.1;
    }
    F.get((c as u32).wrapping_sub(0xF704) as usize).copied().unwrap_or("")
}

impl Bench {
    fn new(desk: &Desk, a: &App) -> Bench {
        listen(a);
        let font: &'static [u8] = include_bytes!("../../ui/fonts/PlexArabic-Regular.ttf");
        let timer = slint::Timer::default();
        timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), || with(Bench::tick));
        let c = a.global::<Code>();
        let p = desk.prefs.get("code");
        let wide = p.at("aide").as_f64().map(|n| n.clamp(260.0, 700.0) as f32);
        if let Some(n) = wide {
            c.set_aide_width(n);
        }
        let len = |k: &str, from: f64, to: f64| p.at(k).as_f64().map(|n| n.clamp(from, to) as f32);
        if let Some(n) = len("side", 200.0, 600.0) {
            c.set_side_width(n);
        }
        if let Some(n) = len("low", 110.0, 700.0) {
            c.set_low_height(n);
        }
        Bench {
            desk: desk.clone(),
            app: a.as_weak(),
            painter: Painter::new(&[font]),
            works: vec![],
            now: 0,
            again: ALL,
            finding: Finding::default(),
            press: None,
            held: -1,
            chooser: None,
            later: None,
            here: vec![],
            dark: false,
            ticks: 0,
            _timer: timer,
            soon: slint::Timer::default(),
            next: aide::Next::default(),
        }
    }
    fn lines(&self, n: usize) -> String {
        many(self.desk.lang(), n, ("line", "lines"), ("سطر واحد", "سطرين", "أسطر", "سطراً"))
    }
    fn files(&self, n: usize) -> String {
        many(self.desk.lang(), n, ("file", "files"), ("ملف واحد", "ملفين", "ملفات", "ملفاً"))
    }
    fn t(&self, en: &str, ar: &str) -> String {
        self.desk.t(en, ar)
    }
    fn say(&self, text: impl Into<String>, bad: bool) {
        self.desk.say(text, bad);
    }
    fn w(&self) -> &Work {
        &self.works[self.now]
    }
    fn wm(&mut self) -> &mut Work {
        &mut self.works[self.now]
    }
    /// The file he is in.
    fn rel(&self) -> Option<String> {
        let w = self.w();
        w.places[w.now].file().cloned()
    }
    fn file(&mut self) -> Option<&mut File> {
        let r = self.rel()?;
        self.wm().files.get_mut(&r)
    }
    /// He reads the page now.
    fn seen(&self) -> bool {
        self.app.upgrade().is_some_and(|a| a.global::<batriq_ui::Nav>().get_page() == "code" && a.window().is_visible())
    }
    fn code(&self, f: impl FnOnce(&Code)) {
        if let Some(a) = self.app.upgrade() {
            f(&a.global::<Code>());
        }
    }
    /// The files take the keys.
    fn take(&self) {
        self.code(|c| {
            c.set_to_aide(false);
            c.set_take(c.get_take() + 1);
        });
    }

    // ---- projects ----
    fn enter(&mut self, room: &str, root: PathBuf) {
        self.dark = self.app.upgrade().is_some_and(|a| a.global::<batriq_ui::Theme>().get_dark());
        self.again = ALL;
        if let Some(i) = self.works.iter().position(|w| w.room == room) {
            if self.works[i].root == root {
                self.now = i;
                self.read_beside();
                self.outside();
                return self.take();
            }
            // it was moved to another folder: what is open there is kept, and read from the new one
            self.keep(i, true);
            self.works.remove(i);
        }
        let v = std::fs::read(dir_of(room).join("session.json")).ok();
        let v: Value = v.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
        let strs = |v: &Value| -> Vec<String> {
            crate::pages::strs(v.as_array().map_or(&[], Vec::as_slice)).into_iter().map(String::from).collect()
        };
        let mut w = Work {
            room: room.into(),
            root,
            files: HashMap::new(),
            places: vec![],
            now: v.n("now") as usize,
            down: v.b("down"),
            closed: vec![],
            stops: BTreeMap::new(),
            allowed: strs(v.at("allowed")).into_iter().collect(),
            beside: Beside { open: strs(v.at("open")), part: (v.n("part") as usize).min(4), ..Default::default() },
            low: Low { part: (v.n("low_part") as usize).min(2), ..Default::default() },
            tongues: Tongues { on: strs(v.at("tongues")).into_iter().collect(), ..Default::default() },
            aide: aide::Aide::default(),
            loose: false,
        };
        for (k, l) in v.at("stops").as_object().into_iter().flatten() {
            let l = l.as_array().into_iter().flatten();
            w.stops.insert(k.clone(), l.filter_map(|n| n.as_u64().map(|n| n as usize)).collect());
        }
        let spot =
            |v: &Value| pos(v.at("line").as_u64().unwrap_or(0) as usize, v.at("at").as_u64().unwrap_or(0) as usize);
        for p in v.l("places").iter().take(2) {
            let mut place = Place { now: p.n("now") as usize, ..Default::default() };
            for t in p.l("tabs") {
                let rel = t.s("rel").to_string();
                let sel = Sel::span(spot(t.at("from")), spot(t.at("to")));
                place.seen.insert(rel.clone(), Seen { top: t.n("top") as f32, left: 0.0, sels: vec![sel] });
                place.tabs.push(rel);
            }
            place.now = place.now.min(place.tabs.len().saturating_sub(1));
            w.places.push(place);
        }
        if w.places.is_empty() {
            w.places.push(Place::default());
        }
        w.now = w.now.min(w.places.len() - 1);
        self.works.push(w);
        self.now = self.works.len() - 1;
        let (side, low) = (v.at("side") != false, v.b("low"));
        self.code(|c| {
            c.set_side(side);
            c.set_low(low);
            c.set_share(v.at("share").as_f64().unwrap_or(0.5) as f32);
        });
        let all: HashSet<String> = self.w().places.iter().flat_map(|p| p.tabs.clone()).collect();
        for rel in all {
            let left = v.at("unsaved").s(&rel).to_string();
            let left = (!left.is_empty())
                .then(|| std::fs::read_to_string(dir_of(room).join("unsaved").join(left)).ok())
                .flatten();
            self.load(&rel, left);
        }
        self.read_beside();
        self.wake_tongue();
        if low {
            self.open_low(None);
        }
        self.take();
    }
    /// What he has open there, and all that is not saved, for the next time.
    fn keep(&mut self, i: usize, now: bool) {
        for k in 0..self.works[i].places.len() {
            self.remember_in(i, k);
        }
        let (side, low, share, wide, tall, aide) =
            self.app.upgrade().map_or((true, false, 0.5, 262.0, 220.0, 344.0), |a| {
                let c = a.global::<Code>();
                (c.get_side(), c.get_low(), c.get_share(), c.get_side_width(), c.get_low_height(), c.get_aide_width())
            });
        self.desk.prefs.set("code", json!({ "side": wide, "low": tall, "aide": aide }));
        let w = &mut self.works[i];
        if !w.loose && !now {
            return;
        }
        let dir = dir_of(&w.room);
        let mut left = serde_json::Map::new();
        for (rel, f) in &mut w.files {
            if !f.writes() || !f.doc.dirty() {
                continue;
            }
            let name = format!("{:016x}.txt", name_of(rel));
            if f.kept != f.doc.text_mark() || !dir.join("unsaved").join(&name).exists() {
                let r = std::fs::create_dir_all(dir.join("unsaved")).and_then(|()| {
                    batriq_system::files::save(&dir.join("unsaved").join(&name), f.doc.text().as_bytes())
                });
                match r {
                    Ok(()) => f.kept = f.doc.text_mark(),
                    Err(e) => tracing::error!("what is not saved could not be kept: {e}"),
                }
            }
            left.insert(rel.clone(), json!(name));
        }
        let spot = |p: Pos| json!({ "line": p.line, "at": p.at });
        let places: Vec<Value> = w
            .places
            .iter()
            .map(|p| {
                let own = p.tabs.iter().filter(|t| w.files.get(*t).is_none_or(|f| f.only.is_none()));
                let one = |t: &String| {
                    let s = p.seen.get(t).cloned().unwrap_or_default();
                    let sel = s.sels.last().copied().unwrap_or(Sel::at(Pos::default()));
                    json!({ "rel": t, "top": s.top, "from": spot(sel.anchor), "to": spot(sel.head) })
                };
                json!({ "now": p.now, "tabs": own.map(one).collect::<Vec<_>>() })
            })
            .collect();
        let v = json!({
            "now": w.now, "down": w.down, "share": share, "side": side, "low": low, "part": w.beside.part, "low_part": w.low.part,
            "open": w.beside.open, "stops": w.stops, "allowed": w.allowed, "tongues": w.tongues.on, "places": places, "unsaved": left,
        });
        let r = std::fs::create_dir_all(&dir)
            .and_then(|()| batriq_system::files::save(&dir.join("session.json"), v.to_string().as_bytes()));
        if let Err(e) = r {
            return tracing::error!("where he was in the editor is not kept: {e}");
        }
        w.loose = false;
        // what was saved since does not stay beside it
        for e in std::fs::read_dir(dir.join("unsaved")).into_iter().flatten().flatten() {
            if !left.values().any(|n| n == &*e.file_name().to_string_lossy()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    fn remember_in(&mut self, i: usize, k: usize) {
        let w = &mut self.works[i];
        // the cursors in the document are those of the place he writes in
        if k == w.now
            && let Some(r) = w.places[k].file().cloned()
            && let Some(f) = w.files.get(&r).filter(|f| f.reads())
        {
            w.places[k].seen.entry(r).or_default().sels = f.doc.sels.clone();
        }
    }
    /// The cursors of this place are the ones in its document.
    fn recall(&mut self) {
        let w = self.wm();
        let k = w.now;
        let Some(r) = w.places[k].file().cloned() else { return };
        if let Some(f) = w.files.get_mut(&r).filter(|f| f.reads())
            && let Some(s) = w.places[k].seen.get(&r).filter(|s| !s.sels.is_empty())
        {
            let l = s.sels.iter().map(|s| Sel::span(f.doc.sound(s.anchor), f.doc.sound(s.head))).collect();
            f.doc.select(l);
        }
    }
    fn remember(&mut self) {
        let (i, k) = (self.now, self.w().now);
        self.remember_in(i, k);
    }
    fn go_place(&mut self, k: usize) {
        if k >= self.w().places.len() || k == self.w().now {
            return;
        }
        self.remember();
        self.quiet();
        self.wm().now = k;
        self.recall();
        self.wm().loose = true;
        self.again |= TEXT | FOOT;
    }

    // ---- files ----
    fn load(&mut self, rel: &str, left: Option<String>) {
        if self.w().files.contains_key(rel) {
            return;
        }
        let (root, dark) = (self.w().root.clone(), self.dark);
        let heavy = files::inside(&root, rel).ok().and_then(|p| files::stamp(&p)).is_some_and(|s| s.size > HEAVY);
        let mut f = File::new(rel, "", dark);
        if heavy {
            f.wait = true;
            self.wm().files.insert(rel.into(), f);
            let (desk, room, rel) = (self.desk.clone(), self.w().room.clone(), rel.to_string());
            self.desk.run().spawn_blocking(move || {
                let r = files::read(&root, &rel).map(|(t, s)| (File::new(&rel, &t, dark).doc, t.len(), s));
                back(&desk, move |b| {
                    let Some(w) = b.works.iter_mut().find(|w| w.room == room) else { return };
                    let Some(f) = w.files.get_mut(&rel).filter(|f| f.wait) else { return };
                    f.wait = false;
                    match r {
                        Ok((doc, n, stamp)) => {
                            (f.doc, f.colours, f.stamp) = (doc, Colours::new(&rel, n, dark), Some(stamp));
                            f.kept = f.doc.text_mark();
                        }
                        Err(e) => f.err = Some(e),
                    }
                    b.put_left(&rel, left);
                    b.recall();
                    b.again |= ALL;
                });
            });
            return;
        }
        match files::read(&root, rel) {
            Ok((t, s)) => {
                f = File::new(rel, &t, dark);
                f.stamp = Some(s);
            }
            // it is not there any more, but he wrote in it
            Err(_) if left.is_some() => f.stand = Stand::Gone,
            Err(e) => f.err = Some(e),
        }
        self.wm().files.insert(rel.into(), f);
        self.put_left(rel, left);
        self.recall();
        self.ask_head(rel);
    }
    /// What he wrote the last time and did not save.
    fn put_left(&mut self, rel: &str, left: Option<String>) {
        let Some(f) = self.wm().files.get_mut(rel).filter(|f| f.err.is_none()) else { return };
        if let Some(t) = left {
            let end = f.doc.end();
            f.doc.apply(vec![Edit::new(Pos::default(), end, t)]);
            f.doc.seal();
            f.doc.touched();
            f.doc.unsaved();
            f.doc.one_cursor();
            f.kept = f.doc.text_mark();
        }
    }
    fn open(&mut self, rel: &str, at: Option<(Pos, Pos)>) {
        self.quiet();
        self.remember();
        self.load(rel, None);
        let w = self.wm();
        let k = w.now;
        let p = &mut w.places[k];
        p.now = p.tabs.iter().position(|t| t == rel).unwrap_or_else(|| {
            let i = if p.tabs.is_empty() { 0 } else { p.now + 1 };
            p.tabs.insert(i, rel.into());
            i
        });
        self.recall();
        if let Some((a, b)) = at {
            if let Some(f) = self.file() {
                let s = Sel::span(f.doc.sound(a), f.doc.sound(b));
                f.doc.select(vec![s]);
            }
            self.reveal(true);
        }
        // the list that lies over the code has done its work
        if self.app.upgrade().is_some_and(|a| a.window().size().to_logical(a.window().scale_factor()).width < 940.0) {
            self.code(|c| {
                if c.get_side() && c.get_part() != 3 {
                    c.set_side(false);
                }
            });
        }
        self.wm().loose = true;
        self.again |= TEXT | LIST | FOOT;
        self.wake_tongue();
        self.take();
    }
    fn close_tab(&mut self, k: usize, rel: &str) {
        self.remember();
        self.quiet();
        let w = self.wm();
        if k >= w.places.len() {
            return;
        }
        let elsewhere = w.places.iter().enumerate().any(|(i, p)| i != k && p.tabs.iter().any(|t| t == rel));
        if !elsewhere && w.files.get(rel).is_some_and(|f| f.writes() && f.doc.dirty()) {
            return self.ask_close(k, rel);
        }
        self.let_go(k, rel);
    }
    fn ask_close(&mut self, k: usize, rel: &str) {
        let name = rel.rsplit('/').next().unwrap_or(rel).to_string();
        self.chooser = Some(Chooser::few(
            self.t(&format!("“{name}” is not saved"), &format!("«{name}» ما انحفظ")),
            vec![
                (self.t("Save it, and close", "احفظه واقفله"), "save", cmd(&["close-saved", &k.to_string(), rel])),
                (self.t("Close it without saving", "اقفله بدون حفظ"), "x", cmd(&["close-lost", &k.to_string(), rel])),
                (self.t("Leave it open", "خلّه مفتوح"), "back", "choose-shut".into()),
            ],
        ));
        self.again |= FOOT;
    }
    fn let_go(&mut self, k: usize, rel: &str) {
        let w = self.wm();
        let Some(p) = w.places.get_mut(k) else { return };
        let Some(i) = p.tabs.iter().position(|t| t == rel) else { return };
        p.tabs.remove(i);
        if p.now > i || p.now >= p.tabs.len() {
            p.now = p.now.saturating_sub(1);
        }
        let empty = p.tabs.is_empty();
        if !w.places.iter().any(|p| p.tabs.iter().any(|t| t == rel)) {
            if rel == aide::SEE {
                w.aide.see = None;
            }
            if w.files.remove(rel).is_some_and(|f| f.only.is_none()) {
                w.closed.retain(|c| c != rel);
                w.closed.push(rel.into());
                w.tongues.closed(rel);
            }
        }
        if empty && w.places.len() > 1 {
            w.places.remove(k);
            w.now = 0;
        }
        w.loose = true;
        self.recall();
        self.wake_tongue();
        self.again |= TEXT | LIST | FOOT;
        self.take();
    }
    fn why(&self, e: &FileError) -> String {
        match e {
            FileError::Outside => {
                self.t("This is outside of the project, so it is not touched.", "هذا برا المشروع، فلا ينلمس.")
            }
            FileError::Large => {
                self.t("It is larger than 50 MB. Open it in its own program.", "أكبر من 50 ميجابايت. افتحه في برنامجه.")
            }
            FileError::NotText => self.t("This is not a text file.", "هذا مو ملف نص."),
            FileError::Changed => {
                self.t("The file was changed outside Batriq meanwhile.", "الملف تغيّر برا بطريق في هذه الأثناء.")
            }
            FileError::There => self.t("Something of this name is there already.", "فيه شيء بهذا الاسم من قبل."),
            FileError::Io(e) => self.t(&format!("Windows did not allow it: {e}"), &format!("ويندوز ما سمح: {e}")),
        }
    }
    fn save(&mut self, rel: &str) -> bool {
        let root = self.w().root.clone();
        let Some(f) = self.wm().files.get_mut(rel).filter(|f| f.writes()) else { return true };
        if !f.doc.dirty() && f.stand != Stand::Gone {
            return true;
        }
        if f.stand == Stand::Changed {
            self.say(
                self.t("Choose first: yours, or what was written outside.", "اختر أولاً: حقك، أو اللي انكتب برا."),
                true,
            );
            return false;
        }
        let (text, was) = (f.doc.text(), if f.stand == Stand::Gone { None } else { f.stamp });
        match files::write(&root, rel, &text, was) {
            Ok(s) => {
                f.stamp = Some(s);
                f.stand = Stand::Good;
                let now = f.doc.state();
                f.doc.was_saved(now);
                let w = self.wm();
                w.loose = true;
                w.tongues.saved(rel);
                self.again |= TEXT | LIST | FOOT;
                self.ask_git();
                true
            }
            Err(FileError::Changed) => {
                f.stand = Stand::Changed;
                self.again |= TEXT;
                false
            }
            Err(e) => {
                let e = self.why(&e);
                self.say(e, true);
                false
            }
        }
    }
    fn save_all(&mut self) -> bool {
        let l: Vec<String> =
            self.w().files.iter().filter(|f| f.1.writes() && f.1.doc.dirty()).map(|f| f.0.clone()).collect();
        // every one is tried, also after one that could not be saved
        let mut all = true;
        for r in &l {
            all &= self.save(r);
        }
        all
    }
    /// What was written elsewhere meanwhile: by a member, or by another program.
    fn outside(&mut self) {
        let root = self.w().root.clone();
        let mut fresh = vec![];
        for (rel, f) in &mut self.works[self.now].files {
            if f.only.is_some() || f.wait {
                continue;
            }
            let now = files::inside(&root, rel).ok().and_then(|p| files::stamp(&p));
            match now {
                None if f.stand != Stand::Gone && f.err.is_none() => {
                    f.stand = Stand::Gone;
                    f.doc.unsaved();
                    self.again |= TEXT | FOOT;
                }
                // it is there again
                Some(_) if f.err.is_some() && f.stamp != now => fresh.push(rel.clone()),
                Some(_) if f.stamp != now && f.err.is_none() => {
                    if f.doc.dirty() && f.stand != Stand::Gone {
                        if f.stand != Stand::Changed {
                            f.stand = Stand::Changed;
                            self.again |= TEXT | FOOT;
                        }
                    } else {
                        fresh.push(rel.clone());
                    }
                }
                _ => {}
            }
        }
        for r in fresh {
            self.reload(&r);
        }
    }
    /// It is read again, and what is new in it is one step he can undo.
    fn reload(&mut self, rel: &str) {
        let root = self.w().root.clone();
        let r = files::read(&root, rel);
        let dark = self.dark;
        let Some(f) = self.wm().files.get_mut(rel) else { return };
        match r {
            Ok((t, s)) => {
                if f.err.take().is_some() {
                    f.colours = Colours::new(rel, t.len(), dark);
                }
                let new = Doc::new(&t);
                let (a, b) = (f.doc.lines(), new.lines());
                let same = a.iter().zip(b).take_while(|(a, b)| a == b).count();
                if same < a.len() || a.len() != b.len() {
                    let most = a.len().min(b.len()) - same.min(a.len().min(b.len()));
                    let tail = a.iter().rev().zip(b.iter().rev()).take(most).take_while(|(a, b)| a == b).count();
                    let whole = same + tail == 0 || same >= a.len() || same >= b.len();
                    let e = if whole || a.len() == same + tail || b.len() == same + tail {
                        Edit::new(Pos::default(), f.doc.end(), b.join("\n"))
                    } else {
                        let last = a.len() - tail - 1;
                        Edit::new(pos(same, 0), pos(last, a[last].len()), b[same..b.len() - tail].join("\n"))
                    };
                    let keep = f.doc.sels.clone();
                    f.doc.apply(vec![e]);
                    f.doc.seal();
                    let l = keep.iter().map(|s| Sel::span(f.doc.sound(s.anchor), f.doc.sound(s.head))).collect();
                    f.doc.select(l);
                }
                (f.doc.crlf, f.doc.bom) = (new.crlf, new.bom);
                let now = f.doc.state();
                f.doc.was_saved(now);
                (f.stamp, f.stand) = (Some(s), Stand::Good);
                if let Some(l) = f.doc.touched() {
                    f.colours.forget(l);
                }
            }
            Err(e) => f.err = Some(e),
        }
        self.wm().loose = true;
        self.again |= TEXT | FOOT;
    }
    /// A copy of a file of his before something of it goes away. Says the name it is kept by.
    fn copy_first(&self, rel: &str) -> std::io::Result<String> {
        let from = files::inside(&self.w().root, rel).map_err(|e| std::io::Error::other(e.to_string()))?;
        if !from.exists() {
            return Ok(String::new());
        }
        let at = format!("{}/{rel}", chrono::Local::now().format("%Y%m%d-%H%M%S-%3f"));
        let to = dir_of(&self.w().room).join("kept").join(&at);
        if let Some(d) = to.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::copy(from, to)?;
        Ok(at)
    }

    // ---- writing ----
    fn view(&self, k: usize) -> View {
        let w = self.w();
        let p = &w.places[k];
        let rel = p.file().map_or("", String::as_str);
        let seen = p.seen.get(rel).cloned().unwrap_or_default();
        let (scale, size) = self
            .app
            .upgrade()
            .map_or((1.0, 1.0), |a| (a.window().scale_factor(), a.global::<batriq_ui::Theme>().get_scale()));
        let f = w.files.get(rel);
        let prose = batriq_code::look::prose(rel) && f.is_none_or(|f| f.only.is_none());
        let wrap =
            self.desk.prefs.get("code-wrap").as_bool().unwrap_or(prose) && f.is_none_or(|f| f.doc.len() <= WRAPS);
        let live = k == w.now && f.is_some_and(File::reads);
        View {
            width: p.width,
            height: p.height,
            scale,
            size: self.letters() * size,
            top: seen.top,
            left: seen.left,
            wrap,
            prose,
            live,
        }
    }
    fn letters(&self) -> f32 {
        self.desk.prefs.get("code-letters").as_f64().unwrap_or(14.0).clamp(9.0, 32.0) as f32
    }
    fn scroll_to(&mut self, k: usize, top: f32, left: f32) {
        let v = self.view(k);
        let w = &mut self.works[self.now];
        let Some(rel) = w.places[k].file().cloned() else { return };
        let Some(f) = w.files.get(&rel) else { return };
        let all = self.painter.tall(&f.doc, &v, false);
        let most = lowest(all, v.height);
        let wide = (self.painter.widest + Painter::gutter(&f.doc, &v, false) - v.width).max(0.0);
        let s = w.places[k].seen.entry(rel).or_default();
        s.top = top.clamp(0.0, most);
        s.left = if v.wrap { 0.0 } else { left.clamp(0.0, wide.max(s.left)) };
        self.again |= TEXT;
    }
    /// Goes to where the cursor is, and into the middle when it is far.
    fn reveal(&mut self, middle: bool) {
        let k = self.w().now;
        let v = self.view(k);
        if v.height < 20.0 {
            return;
        }
        let w = &mut self.works[self.now];
        let Some(rel) = w.places[k].file().cloned() else { return };
        let Some(f) = w.files.get(&rel) else { return };
        let s = self.painter.spot(&f.doc, f.doc.main().head, &v, false);
        let room = v.width - Painter::gutter(&f.doc, &v, false) - 24.0;
        let (mut top, mut left) = (v.top, v.left);
        if s.y < top || s.y + s.h > top + v.height - 14.0 {
            let far = s.y + s.h * 3.0 < top || s.y > top + v.height + s.h * 3.0;
            top = if middle && far {
                s.y - v.height * 0.4
            } else if s.y < top {
                s.y
            } else {
                s.y + s.h - v.height + 14.0
            };
        }
        if s.x < left + 4.0 {
            left = s.x - 40.0;
        } else if s.x > left + room {
            left = s.x - room + 40.0;
        }
        self.painter.widest = self.painter.widest.max(s.x + 24.0);
        self.scroll_to(k, top, left);
    }
    /// After anything he did in the text.
    fn wrote(&mut self) {
        let Some(rel) = self.rel() else { return };
        let Some(f) = self.wm().files.get_mut(&rel) else { return };
        if let Some(l) = f.doc.touched() {
            f.colours.forget(l);
            f.edited = Instant::now();
            let more = f.doc.len() as isize - std::mem::replace(&mut f.lines, f.doc.len()) as isize;
            let w = self.wm();
            w.loose = true;
            // where a run stops goes with its line
            if more != 0
                && let Some(s) = w.stops.get_mut(&rel)
            {
                s.iter_mut().filter(|n| **n > l).for_each(|n| *n = n.saturating_add_signed(more).max(l));
                s.dedup();
                self.tell_stops(&rel);
            }
            self.again |= FOOT;
        }
        self.again |= TEXT | FOOT;
        self.reveal(false);
    }
    /// Closes what is open over the text.
    fn quiet(&mut self) {
        self.wm().tongues.shut();
        self.code(|c| {
            if !c.get_tip().is_empty() {
                c.set_tip("".into());
            }
        });
        self.again |= TEXT;
    }
    fn way(&self, text: &str, ctrl: bool, shift: bool, alt: bool) -> &'static str {
        let key = if text == "|" && ctrl { "Ctrl \\".into() } else { keys::said(text, ctrl, shift, alt) };
        if key.is_empty() {
            return "";
        }
        let Some(w) = keys::editor_of(&self.desk.prefs.get(crate::desk::KEYS), &key) else { return "" };
        // in the text of a file all of them work. A box and a program keep the keys they know themselves
        const INSIDE: [&str; 13] = [
            "remark",
            "next-same",
            "drop-line",
            "fold",
            "fold-all",
            "open-all",
            "rename",
            "definition",
            "uses",
            "format",
            "symbol",
            "line",
            "stop-at",
        ];
        let words = ["terminal", "low", "beside", "debug", "debug-end", "over", "into", "outof"];
        match self.held {
            0 | 1 => w.id,
            8 if self.w().low.part == 0 && !(shift && ctrl) && !words.contains(&w.id) => "",
            _ if INSIDE.contains(&w.id) => "",
            _ => w.id,
        }
    }
    fn key(&mut self, at: i32, text: &str, ctrl: bool, shift: bool, alt: bool) -> bool {
        if at == 8 {
            return self.key_low(text, ctrl, shift, alt);
        }
        let k = at.max(0) as usize;
        self.go_place(k);
        let (name, said) = (named(text), keys::said(text, ctrl, shift, alt));
        if self.key_offer(name)
            || self.key_next(name, text, !ctrl && !alt && !shift || name.is_empty() && !ctrl && !alt)
        {
            return true;
        }
        self.drop_next();
        if name == "escape" {
            let open = !self.w().tongues.offers.is_empty()
                || self.app.upgrade().is_some_and(|a| !a.global::<Code>().get_tip().is_empty());
            self.quiet();
            let many = self.file().is_some_and(|f| f.doc.sels.len() > 1);
            if many && let Some(f) = self.file() {
                f.doc.one_cursor();
            }
            let finding = self.app.upgrade().is_some_and(|a| a.global::<Code>().get_finding());
            if finding && !open && !many {
                self.shut_find();
            }
            return open || many || finding;
        }
        let v = self.view(k);
        let page = ((v.height / Painter::line_height(&v)) as isize - 2).max(1);
        let work = &mut self.works[self.now];
        let Some(rel) = work.places[k].file().cloned() else { return false };
        let Some(f) = work.files.get_mut(&rel).filter(|f| f.reads()) else { return false };
        let writes = f.writes();
        f.lines = f.doc.len();
        let doc = &mut f.doc;
        let head = doc.main().head;
        // in a line that begins from the right the arrows go the way he sees
        let turned = ["left", "right"].contains(&name) && self.painter.from_right(doc, head.line, &v, false);
        let to = match (name, ctrl) {
            ("left", c) | ("right", c) => match ((name == "left") != turned, c) {
                (true, false) => Some(Go::Left),
                (true, true) => Some(Go::WordLeft),
                (false, false) => Some(Go::Right),
                (false, true) => Some(Go::WordRight),
            },
            ("home", false) => Some(Go::Home),
            ("end", false) => Some(Go::End),
            ("home", true) => Some(Go::Top),
            ("end", true) => Some(Go::Bottom),
            _ => None,
        };
        let (mut offers, mut cut, mark) = (false, String::new(), doc.text_mark());
        if let Some(to) = to.filter(|_| !alt) {
            doc.go(to, shift);
        } else if ["up", "down"].contains(&name) {
            let by = if name == "up" { -1 } else { 1 };
            match (ctrl, shift, alt) {
                (true, _, true) => self.painter.another(doc, by, &v, false),
                (false, true, true) if writes => doc.twice(),
                (false, false, true) if writes => doc.shift(by > 0),
                (true, false, false) => {
                    self.scroll_to(k, v.top + by as f32 * Painter::line_height(&v), v.left);
                    return true;
                }
                _ => self.painter.climb(doc, by, shift, &v, false),
            }
        } else if ["pageup", "pagedown"].contains(&name) {
            if ctrl {
                self.next_tab(if name == "pageup" { -1 } else { 1 });
                return true;
            }
            self.painter.climb(doc, if name == "pageup" { -page } else { page }, shift, &v, false);
        } else if name == "tab" && ctrl {
            self.next_tab(if shift { -1 } else { 1 });
            return true;
        } else if said == "Ctrl A" {
            doc.all();
            self.again |= TEXT | FOOT;
            return true;
        } else if said == "Ctrl C" || name == "insert" && ctrl {
            let t = doc.copied();
            self.copy(&t);
            return true;
        } else if !writes {
            return false;
        } else if name == "space" && ctrl {
            self.ask_offers(true);
            return true;
        } else if let Some(done) = match said.as_str() {
            "Ctrl X" => {
                cut = doc.cut();
                Some(true)
            }
            "Ctrl V" => crate::clip::text().map(|t| {
                doc.paste(&t);
                true
            }),
            "Ctrl Z" => Some(doc.undo()),
            "Ctrl Y" | "Ctrl Shift Z" => Some(doc.redo()),
            _ => None,
        } {
            if !done {
                return true;
            }
        } else {
            match name {
                "enter" => doc.enter(),
                "tab" if shift => doc.shallower(),
                "backtab" => doc.shallower(),
                "tab" => doc.deeper(),
                "backspace" => {
                    doc.erase(if ctrl { Go::WordLeft } else { Go::Left });
                    offers = !self.works[self.now].tongues.offers.is_empty();
                }
                "delete" => doc.erase(if ctrl { Go::WordRight } else { Go::Right }),
                _ => {
                    // the other Alt writes a sign, as Ctrl and Alt together
                    let c = text.chars().next().unwrap_or('\0');
                    if (ctrl || alt) && !(ctrl && alt) || c.is_control() || ('\u{e000}'..'\u{f900}').contains(&c) {
                        return false;
                    }
                    // an apostrophe of a talk, and the name of a life in Rust, stand alone
                    let quotes = if batriq_code::look::prose(&rel) {
                        ""
                    } else if tongue_of(&rel).id == "rust" {
                        "\""
                    } else {
                        "\"'`"
                    };
                    doc.key(text, quotes);
                    offers = c.is_alphanumeric() || "._:>\"'/<".contains(c);
                }
            }
        }
        self.copy(&cut);
        if !offers {
            self.wm().tongues.shut();
        }
        self.code(|c| c.set_tip("".into()));
        self.wrote();
        if offers {
            self.ask_offers(false);
        }
        // only where he writes on, not after he took something back
        let on = self.file().is_some_and(|f| f.doc.text_mark() != mark) && (said.is_empty() || name == "enter");
        if on {
            self.wait_next();
        }
        true
    }
    fn copy(&self, t: &str) {
        if t.is_empty() {
            return;
        }
        if let Err(e) = crate::clip::set(t) {
            self.say(e, true);
        }
    }
    fn next_tab(&mut self, by: isize) {
        self.remember();
        self.quiet();
        let w = self.wm();
        let p = &mut w.places[w.now];
        if !p.tabs.is_empty() {
            p.now = (p.now as isize + by).rem_euclid(p.tabs.len() as isize) as usize;
        }
        self.recall();
        self.wake_tongue();
        self.again |= TEXT | LIST | FOOT;
    }

    // ---- the mouse ----
    fn pressed(&mut self, at: i32, x: f32, y: f32, ctrl: bool, shift: bool, alt: bool) {
        let times = match &self.press {
            Some(p) if p.at.elapsed() < Duration::from_millis(450) && (p.x - x).abs() + (p.y - y).abs() < 6.0 => {
                p.times % 3 + 1
            }
            _ => 1,
        };
        let mut press =
            Press { at: Instant::now(), x, y, times, from: Pos::default(), unit: Default::default(), block: false };
        if at == 8 {
            self.press_low(x, y, shift, &mut press);
            self.press = Some(press);
            return;
        }
        let k = at as usize;
        self.go_place(k);
        self.quiet();
        self.drop_next();
        let v = self.view(k);
        let work = &mut self.works[self.now];
        let Some(rel) = work.places[k].file().cloned() else { return };
        let Some(f) = work.files.get_mut(&rel).filter(|f| f.reads()) else { return };
        let side = Painter::gutter(&f.doc, &v, false);
        let p = self.painter.hit(&f.doc, x, y, &v, false);
        if x < side - 16.0 && f.only.is_none() {
            if x < 20.0 {
                return self.stop_at(&rel, p.line);
            }
            let l = f.doc.line(p.line).len();
            let end = if p.line + 1 < f.doc.len() { pos(p.line + 1, 0) } else { pos(p.line, l) };
            f.doc.select(vec![Sel::span(pos(p.line, 0), end)]);
            self.again |= TEXT | FOOT;
            return;
        }
        if x < side && (f.doc.opens(p.line) || f.doc.folds.iter().any(|r| r.start == p.line)) {
            f.doc.fold(p.line);
            self.again |= TEXT;
            return;
        }
        if ctrl {
            f.doc.select(vec![Sel::at(p)]);
            self.press = None;
            return self.definition();
        }
        press.from = p;
        press.unit = match times {
            2 => {
                let r = f.doc.word(p);
                (pos(p.line, r.start), pos(p.line, r.end))
            }
            3 => (
                pos(p.line, 0),
                if p.line + 1 < f.doc.len() { pos(p.line + 1, 0) } else { pos(p.line, f.doc.line(p.line).len()) },
            ),
            _ => (p, p),
        };
        if alt && shift {
            press.block = true;
        } else if alt {
            let mut l = f.doc.sels.clone();
            l.push(Sel::at(p));
            f.doc.select(l);
        } else if shift && times == 1 {
            let a = f.doc.main().anchor;
            press.unit = (a, a);
            f.doc.select(vec![Sel::span(a, p)]);
        } else {
            f.doc.select(vec![Sel::span(press.unit.0, press.unit.1)]);
        }
        f.doc.seal();
        self.press = Some(press);
        self.again |= TEXT | FOOT;
    }
    fn dragged(&mut self, at: i32, x: f32, y: f32) {
        let Some(p) = self.press.take() else { return };
        if (p.x - x).abs() + (p.y - y).abs() > 3.0 || p.at.elapsed() > Duration::from_millis(450) {
            if at == 8 {
                self.drag_low(x, y, &p);
            } else {
                let k = at as usize;
                let mut v = self.view(k);
                // over the edge it goes on
                if y < 0.0 || y > v.height {
                    self.scroll_to(k, v.top + if y < 0.0 { y.max(-60.0) } else { (y - v.height).min(60.0) }, v.left);
                    v = self.view(k);
                }
                let work = &mut self.works[self.now];
                if let Some(rel) = work.places[k].file().cloned()
                    && let Some(f) = work.files.get_mut(&rel).filter(|f| f.reads())
                {
                    if p.block {
                        self.painter.block(&mut f.doc, (p.x, p.y + v.top), (x, y + v.top), &v, false);
                    } else {
                        let to = self.painter.hit(&f.doc, x, y.clamp(0.0, v.height), &v, false);
                        let (a, b) = p.unit;
                        let r = match p.times {
                            2 => f.doc.word(to),
                            3 => 0..f.doc.line(to.line).len(),
                            _ => to.at..to.at,
                        };
                        let s = if to < a {
                            Sel::span(b, pos(to.line, r.start))
                        } else {
                            Sel::span(a, pos(to.line, r.end).max(b))
                        };
                        let mut l = f.doc.sels.clone();
                        l.pop();
                        l.push(s);
                        f.doc.select(l);
                    }
                }
            }
            self.again |= TEXT | FOOT;
        }
        self.press = Some(p);
    }
    fn wheel(&mut self, at: i32, x: f32, y: f32, ctrl: bool) {
        if ctrl {
            return self.bigger(if y > 0.0 { 1.0 } else { -1.0 });
        }
        if at == 8 {
            return self.wheel_low(y);
        }
        self.wm().tongues.shut();
        self.code(|c| c.set_tip("".into()));
        let v = self.view(at as usize);
        self.scroll_to(at as usize, v.top - y, v.left - x);
    }
    fn bigger(&mut self, by: f32) {
        let n = (self.letters() + by).clamp(9.0, 32.0);
        self.desk.prefs.set("code-letters", json!(n));
        self.again |= TEXT | LOW;
    }
    fn to(&mut self, at: i32, x: f32, y: f32) {
        let v = self.view(at as usize);
        self.scroll_to(at as usize, if y < 0.0 { v.top } else { y }, if x < 0.0 { v.left } else { x });
    }
    fn size(&mut self, at: i32, w: f32, h: f32) {
        if at == 8 {
            return self.size_low(w, h);
        }
        if let Some(p) = self.wm().places.get_mut(at as usize)
            && (p.width, p.height) != (w, h)
        {
            (p.width, p.height) = (w, h);
            self.again |= TEXT;
        }
    }
    fn focus(&mut self, at: i32, on: bool) {
        if on {
            self.held = at;
            if at < 8 {
                self.go_place(at as usize);
            }
        } else if self.held == at {
            self.held = -1;
            if at < 8 && self.desk.prefs.on("code-saves", false) {
                self.save_all();
            }
        }
        self.again |= TEXT | LOW;
    }

    // ---- finding in the file ----
    fn seek(&mut self) {
        let Some(rel) = self.rel() else { return };
        let work = &self.works[self.now];
        let Some(f) = work.files.get(&rel).filter(|f| f.reads()) else { return };
        let of = (rel, f.doc.text_mark());
        if self.finding.of == of {
            return;
        }
        self.finding.ask.text = self.finding.text.clone();
        (self.finding.hits, self.finding.bad) = match self.finding.ask.made() {
            Ok(Some(r)) => (find::in_lines(f.doc.lines(), &r), String::new()),
            Ok(None) => (vec![], String::new()),
            Err(_) => (vec![], self.t("This pattern is not complete.", "هذا النمط ناقص.")),
        };
        self.finding.of = of;
        let s = f.doc.main();
        self.finding.now = self.finding.hits.iter().position(|h| h.from == s.from() && h.to == s.to());
    }
    fn seek_again(&mut self) {
        self.finding.of = Default::default();
        self.again |= TEXT;
    }
    fn go_hit(&mut self, by: isize, stay: bool) {
        self.seek();
        let l = std::mem::take(&mut self.finding.hits);
        if let Some(f) = self.file().filter(|_| !l.is_empty()) {
            let s = f.doc.main();
            let i = if stay {
                l.iter().position(|h| h.from >= s.from()).unwrap_or(0)
            } else if by > 0 {
                l.iter().position(|h| h.from >= s.to() && (h.from, h.to) != (s.from(), s.to())).unwrap_or(0)
            } else {
                l.iter().rposition(|h| h.to <= s.from()).unwrap_or(l.len() - 1)
            };
            let h = l[i].clone();
            // a closed block opens for what is in it
            f.doc.folds.retain(|r| !(r.start < h.from.line && r.end > h.from.line));
            f.doc.select(vec![Sel::span(h.from, h.to)]);
            self.finding.now = Some(i);
        }
        self.finding.hits = l;
        self.reveal(true);
        self.again |= TEXT | FOOT;
    }
    fn open_find(&mut self, replacing: bool) {
        if let Some(f) = self.file() {
            let s = f.doc.main();
            let t =
                if !s.empty() && s.from().line == s.to().line { f.doc.slice(s.from(), s.to()) } else { String::new() };
            if !t.is_empty() {
                self.finding.text = t;
            }
        }
        let (text, with) = (self.finding.text.clone(), self.finding.with.clone());
        self.code(|c| {
            c.set_find(text.as_str().into());
            c.set_with(with.as_str().into());
            c.set_finding(true);
            c.set_replacing(replacing || c.get_replacing());
            c.set_take_find(c.get_take_find() + 1);
        });
        self.seek_again();
    }
    fn shut_find(&mut self) {
        self.code(|c| {
            c.set_finding(false);
            c.set_replacing(false);
        });
        self.take();
        self.again |= TEXT;
    }
    fn put(&mut self, all: bool) {
        self.seek();
        let Ok(Some(r)) = self.finding.ask.made() else { return };
        let (with, pattern) = (self.finding.with.clone(), self.finding.ask.pattern);
        let hits = self.finding.hits.clone();
        let Some(f) = self.file().filter(|f| f.writes()) else { return };
        let s = f.doc.main();
        let one = hits.iter().find(|h| (h.from, h.to) == (s.from(), s.to()));
        if !all && one.is_none() {
            return self.go_hit(1, true);
        }
        let l = find::changes(f.doc.lines(), &r, &with, pattern);
        let l: Vec<Edit> = l.into_iter().filter(|e| all || one.is_some_and(|h| e.from == h.from)).collect();
        let n = l.len();
        f.lines = f.doc.len();
        f.doc.seal();
        f.doc.apply(l);
        f.doc.seal();
        self.wrote();
        self.seek_again();
        if all {
            self.say(
                self.t(&format!("Replaced {n}. Ctrl Z brings them back."), &format!("استبدلت {n}. Ctrl Z يرجعها.")),
                false,
            );
        } else {
            self.go_hit(1, true);
        }
    }
    fn typed(&mut self, key: &str, text: &str) {
        match key {
            "find" => {
                self.finding.text = text.into();
                self.seek_again();
                self.go_hit(1, true);
            }
            "with" => self.finding.with = text.into(),
            "look" | "look-with" => self.look_typed(key == "look", text),
            "did" => self.wm().beside.did = text.into(),
            "choose" => self.choose_typed(text),
            "value" => self.ask_value(text),
            "aide" => self.aide_typed(text),
            _ => {}
        }
    }

    // ---- once a second ----
    fn tick(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        let seen = self.seen();
        self.rest(seen);
        if self.desk.prefs.on("code-saves", false) {
            let l: Vec<String> = self
                .w()
                .files
                .iter()
                .filter(|f| {
                    f.1.doc.dirty() && f.1.stand == Stand::Good && f.1.edited.elapsed() > Duration::from_secs(1)
                })
                .map(|f| f.0.clone())
                .collect();
            for r in l {
                self.save(&r);
            }
        }
        for i in 0..self.works.len() {
            if self.works[i].loose {
                self.keep(i, false);
            }
        }
        if !seen {
            return;
        }
        let dark = self.app.upgrade().is_some_and(|a| a.global::<batriq_ui::Theme>().get_dark());
        if dark != self.dark {
            self.dark = dark;
            for (rel, f) in &mut self.works[self.now].files {
                if f.only.is_none() {
                    f.colours = Colours::new(rel, f.doc.len() * 40, dark);
                }
            }
            self.again = ALL;
        }
        self.outside();
        self.mark_changes();
        self.show_tongue();
        self.follow_folder();
        if self.ticks.is_multiple_of(5) && self.desk.focused.load(std::sync::atomic::Ordering::Relaxed) {
            self.ask_git();
        }
    }
    /// The lines that are not as in the last commit.
    fn mark_changes(&mut self) {
        let mut on = false;
        for f in self.wm().files.values_mut() {
            let mark = f.doc.text_mark();
            if f.marked == mark
                || !f.writes()
                || f.edited.elapsed() < Duration::from_millis(300)
                || f.doc.len() > 20_000
            {
                continue;
            }
            if let Some(h) = &f.head {
                f.changed = batriq_code::diff::marks(h, &f.doc.text());
                on = true;
            }
            f.marked = mark;
        }
        if on {
            self.again |= TEXT;
        }
    }

    // ---- everything that is pressed ----
    fn act(&mut self, p: &[String]) {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        let n = |i: usize| at(i).parse::<usize>().unwrap_or(0);
        let rel = self.rel().unwrap_or_default();
        match at(0) {
            "" => {}
            "write" => self.take(),
            // ---- files ----
            "open" => self.open(at(1), None),
            "open-at" => {
                let line = n(2);
                self.open(at(1), Some((pos(line, n(3)), pos(line, n(4).max(n(3))))));
            }
            "tab" => {
                self.go_place(n(1));
                self.open(at(2), None);
            }
            "close-tab" => self.close_tab(n(1), at(2)),
            "close-saved" => {
                self.chooser = None;
                if self.save(at(2)) {
                    self.let_go(n(1), at(2));
                }
                self.again |= FOOT;
            }
            "close-lost" => {
                self.chooser = None;
                self.let_go(n(1), at(2));
            }
            "close" => {
                let k = self.w().now;
                self.close_tab(k, &rel);
            }
            "close-others" => {
                let l = self.w().places.get(n(1)).map_or(vec![], |p| p.tabs.clone());
                for t in l.iter().filter(|t| *t != at(2)) {
                    if self.w().files.get(t).is_none_or(|f| !f.doc.dirty()) {
                        self.let_go(n(1), t);
                    }
                }
            }
            "reopen" => {
                if let Some(r) = self.wm().closed.pop() {
                    self.open(&r, None);
                }
            }
            "save" => {
                self.save(&rel);
            }
            "save-all" => {
                self.save_all();
            }
            "saves" => {
                let on = !self.desk.prefs.on("code-saves", false);
                self.desk.prefs.set("code-saves", json!(on));
                self.again |= FOOT;
            }
            "mine" => {
                // what was written outside is kept before his goes over it
                if let Err(e) = self.copy_first(&rel) {
                    return self.say(e.to_string(), true);
                }
                let root = self.w().root.clone();
                let now = files::inside(&root, &rel).ok().and_then(|p| files::stamp(&p));
                if let Some(f) = self.file() {
                    (f.stamp, f.stand) = (now, Stand::Good);
                }
                self.save(&rel);
                self.say(
                    self.t("Yours is saved. A copy of the other is kept.", "انحفظ حقك، ونسخة من الثاني محفوظة."),
                    false,
                );
            }
            "theirs" => {
                if let Some(f) = self.file() {
                    f.stand = Stand::Good;
                }
                self.reload(&rel);
                self.say(self.t("Taken. Ctrl Z brings yours back.", "أخذت الجديد. Ctrl Z يرجع حقك."), false);
            }
            "compare-outside" => self.compare(&rel, false, false),
            "compare" => self.compare(if at(1).is_empty() { &rel } else { at(1) }, true, false),
            "split" => self.split(if at(1).is_empty() { self.w().now } else { n(1) }),
            "turn" => {
                let w = self.wm();
                (w.down, w.loose) = (!w.down, true);
                self.again |= TEXT;
            }
            "tab-menu" => self.menu_of_tab(n(1), at(2)),
            // ---- text ----
            "undo" | "redo" | "remark" | "next-same" | "drop-line" | "fold" | "fold-all" | "open-all" | "cut"
            | "copy" | "paste" | "every" => {
                self.edit(at(0));
            }
            "wrap" => {
                let k = self.w().now;
                let on = !self.view(k).wrap;
                self.desk.prefs.set("code-wrap", json!(on));
                self.reveal(false);
            }
            "bigger" => self.bigger(1.0),
            "smaller" => self.bigger(-1.0),
            "find" => self.open_find(false),
            "replace" => self.open_find(true),
            "find-next" => self.go_hit(1, false),
            "find-back" => self.go_hit(-1, false),
            "find-shut" => self.shut_find(),
            "find-put" => self.put(false),
            "find-put-all" => self.put(true),
            "find-case" | "find-word" | "find-pattern" => {
                let a = &mut self.finding.ask;
                let x = match at(0) {
                    "find-case" => &mut a.case,
                    "find-word" => &mut a.word,
                    _ => &mut a.pattern,
                };
                *x = !*x;
                self.seek_again();
                self.look_again();
            }
            "quiet" => {
                if let Some(a) = self.app.upgrade() {
                    let n = a.global::<batriq_ui::Nav>();
                    n.set_focus(!n.get_focus());
                }
            }
            "go-on" => {
                self.take();
                if let Some(f) = self.later.take() {
                    f(self);
                }
            }
            k => {
                if !self.act_side(k, p) && !self.act_aide(k, p) && !self.act_low(k, p) && !self.act_tongue(k, p) {
                    tracing::warn!("the editor does not know {k}");
                }
            }
        }
    }
    /// Asks, and goes on only after his yes.
    fn sure(&mut self, title: String, text: String, yes: String, risk: bool, then: impl FnOnce(&mut Bench) + 'static) {
        self.later = Some(Box::new(then));
        self.desk.ask_first(title, text, yes, if risk { "risk" } else { "" }, cmd(&["code", "go-on"]));
    }
    fn split(&mut self, k: usize) {
        self.remember();
        let w = self.wm();
        if w.places.len() > 1 {
            // back to one, with all that was open
            let other = w.places.remove(1);
            for t in other.tabs {
                if !w.places[0].tabs.contains(&t) {
                    w.places[0].tabs.push(t);
                }
            }
            w.now = 0;
        } else {
            let p = &w.places[k.min(w.places.len() - 1)];
            let mut new = Place::default();
            if let Some(f) = p.file() {
                new.seen.insert(f.clone(), p.seen.get(f).cloned().unwrap_or_default());
                new.tabs.push(f.clone());
            }
            w.places.push(new);
            w.now = 1;
        }
        w.loose = true;
        self.recall();
        self.again |= TEXT | FOOT;
        self.take();
    }
    fn edit(&mut self, what: &str) {
        let paste = if what == "paste" { crate::clip::text() } else { None };
        let sign = tongue_of(&self.rel().unwrap_or_default()).remark;
        let mut copied = String::new();
        let Some(f) = self.file().filter(|f| f.reads()) else { return };
        f.lines = f.doc.len();
        let (writes, d) = (f.writes(), &mut f.doc);
        let line = d.main().head.line;
        match what {
            "copy" => copied = d.copied(),
            "every" => d.all(),
            "fold" => {
                // the block he is in, when his own line opens none
                let own = (0..=line).rev().find(|i| {
                    d.block(*i).is_some_and(|r| r.contains(&line))
                        || d.folds.iter().any(|r| r.start == *i && r.contains(&line))
                });
                if let Some(i) = own {
                    d.fold(i);
                }
            }
            "fold-all" => d.fold_all(true),
            "open-all" => d.fold_all(false),
            "next-same" => d.next_same(),
            _ if !writes => {}
            "undo" => drop(d.undo()),
            "redo" => drop(d.redo()),
            "remark" => d.remark(sign),
            "drop-line" => d.drop_lines(),
            "cut" => copied = d.cut(),
            _ => d.paste(&paste.unwrap_or_default()),
        }
        self.copy(&copied);
        self.wrote();
        self.take();
    }
}
/// One name for one path, whatever is in it.
fn name_of(rel: &str) -> u64 {
    rel.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}
/// How far down it goes: the last line may come up to the upper part of the page, when there is more than the page holds.
fn lowest(all: f32, height: f32) -> f32 {
    if all <= height { 0.0 } else { all - height * 0.4 }
}
/// The end of a path.
fn last(rel: &str) -> &str {
    rel.rsplit('/').next().unwrap_or(rel)
}
fn there(root: &Path, rel: &str) -> bool {
    files::inside(root, rel).is_ok_and(|p| p.is_file())
}
