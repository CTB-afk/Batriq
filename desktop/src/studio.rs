//! The studio: a project's page as it is, seen by a hidden browser that is only there while he looks, and what he points at in it.
//! The picture on the screen is either of the files as they are this moment, or a kept one with its date; the page never leaves him to guess which.
use crate::desk::{Desk, Done, lock};
use crate::pages::many;
use crate::rows::{act, cmd};
use batriq_core::Read;
use batriq_core::easel::{self, Board, KINDS, Note, PLAN, Piece, Place, SIZES};
use batriq_core::project::list_files;
use batriq_engine::easel::{Keepsake, Looks, Shots};
use batriq_system::picture;
use batriq_system::trial::{Easel, Part, View, cannot_try};
use batriq_ui::{App, Ring, Shades, Sight, Slab, Studio};
use serde_json::json;
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

/// The browser waits this long for him to come back.
const IDLE: Duration = Duration::from_secs(45);
/// A picture as it is, half of it, and a quarter.
type Pixels = [SharedPixelBuffer<Rgba8Pixel>; 3];

/// Why there is no picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Not {
    #[default]
    Nothing,
    /// The project has no page yet.
    Empty,
    /// It needs a command that he has not allowed.
    Command,
    Said(String),
}
#[derive(Clone, Debug, PartialEq)]
enum Drag {
    /// From where, and what was under it.
    Thing(f64, f64, Option<Part>),
    Line,
    /// A new box, from its corner.
    Box(f64, f64),
    /// A box he moves: how far the mouse is from its corner.
    Carry(String, f64, f64),
    Pull(String),
}
/// What the hidden browser is asked for.
#[derive(Clone, Copy)]
enum Ask<'a> {
    Look(&'a str, &'a str),
    Piece(&'a str, &'a str, &'a str),
    Draw(&'a str, u32, u32),
}
enum Got {
    View(Box<View>),
    Piece(Option<(String, String)>),
    Drawn(Vec<u8>),
}
/// All that the page shows, for the project he is in.
#[derive(Clone, Debug, Default)]
pub struct Stage {
    pub room: String,
    pub page: String,
    pub pages: Vec<String>,
    /// phone, tablet, desktop, all
    pub size: usize,
    pub tool: usize,
    pub part: usize,
    pub views: BTreeMap<String, Arc<View>>,
    /// When these were taken, in milliseconds, and whether they follow the files.
    pub taken: i64,
    pub live: bool,
    pub busy: bool,
    pub not: Not,
    /// A kept version in place of the page as it is.
    pub old: Option<String>,
    pub way: usize,
    /// What it is compared with: `model`, or a version.
    pub with: String,
    pub differ: BTreeMap<String, (usize, f64)>,
    pub on: String,
    pub picked: Option<Part>,
    pub to: Option<Place>,
    pub line: Vec<Vec<[f64; 2]>>,
    pub looks: Arc<Looks>,
    /// The colour he opened: its name, and its value.
    pub hue: Option<(String, String)>,
    /// Colours of another project, before any is taken.
    pub coming: Vec<(String, String, String)>,
    /// The kind of the next box, and the box he chose.
    pub kind: usize,
    pub slab: String,
    pub sending: bool,
    drag: Option<Drag>,
    held: Option<[f64; 4]>,
}
impl Stage {
    pub fn view(&self) -> Option<&Arc<View>> {
        let on = if self.on.is_empty() { SIZES[self.size.min(2)] } else { &self.on };
        self.views.get(on).or_else(|| self.views.values().next())
    }
    /// The screens that are to be in sight.
    fn wanted(&self) -> Vec<&'static str> {
        if self.size == 3 { SIZES.to_vec() } else { vec![SIZES[self.size.min(2)]] }
    }
    fn let_go(&mut self) {
        (self.picked, self.to, self.drag, self.held) = (None, None, None, None);
        self.line.clear();
    }
}
#[derive(Default)]
pub struct Atelier {
    stage: Mutex<Stage>,
    easel: tokio::sync::Mutex<Option<(String, Easel)>>,
    going: AtomicBool,
    again: Notify,
    /// What was seen last: the project, its page and files, by the screen.
    looked: Mutex<HashMap<String, String>>,
    pixels: Mutex<HashMap<String, Pixels>>,
}
thread_local! {
    static IMAGES: RefCell<HashMap<String, (Pixels, Shades)>> = RefCell::default();
}
fn place(p: &Part) -> Place {
    Place {
        x: p.x,
        y: p.y,
        w: p.w,
        h: p.h,
        tag: p.tag.clone(),
        text: p.text.clone(),
        path: p.path.clone(),
        ..Default::default()
    }
}
/// The smallest thing at a place. A press on it again gives the one around it.
fn under(v: &View, x: f64, y: f64, now: Option<&Part>) -> Option<Part> {
    let mut l: Vec<&Part> = v.items.iter().filter(|p| p.holds(x, y)).collect();
    l.sort_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)));
    let next = now.and_then(|n| l.iter().position(|p| p.path == n.path)).map_or(0, |i| (i + 1) % l.len().max(1));
    l.get(next).map(|p| (*p).clone())
}
/// How the project's files stand: another word when any of them changed.
fn stamp(root: &Path) -> String {
    let mut n: u64 = 0xcbf2_9ce4_8422_2325;
    let mut add = |b: &[u8]| b.iter().for_each(|x| n = (n ^ u64::from(*x)).wrapping_mul(0x0100_0000_01b3));
    for f in list_files(root, 3000) {
        let m = std::fs::metadata(root.join(&f)).ok();
        let at = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
        add(f.as_bytes());
        add(&at.map_or(0, |t| t.as_nanos() as u64).to_le_bytes());
        add(&m.map_or(0, |m| m.len()).to_le_bytes());
    }
    format!("{n:x}")
}
fn read(file: &Path, most: u32) -> Option<Pixels> {
    let p =
        picture::small(file, most).inspect_err(|e| tracing::warn!("a picture of the studio was not read: {e}")).ok()?;
    let half = p.half();
    let quarter = half.half();
    Some([p, half, quarter].map(|p| SharedPixelBuffer::clone_from_slice(&p.pixels, p.width, p.height)))
}
/// How wide a picture is kept for its place: three beside each other are small.
fn most(on: &str, all: bool) -> u32 {
    match (on, all) {
        ("phone", true) => 420,
        ("tablet", true) => 620,
        (_, true) => 900,
        ("phone", _) => 780,
        ("tablet", _) => 768,
        _ => 1366,
    }
}
fn path_of(l: &[Vec<[f64; 2]>]) -> String {
    let one = |l: &Vec<[f64; 2]>| {
        l.iter()
            .enumerate()
            .map(|(i, p)| format!("{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, p[0], p[1]))
            .collect::<String>()
    };
    l.iter().map(one).collect()
}
/// The frame around all that he drew.
fn around(l: &[Vec<[f64; 2]>]) -> [f64; 4] {
    let p = || l.iter().flatten();
    let (x0, y0) = (p().map(|p| p[0]).fold(f64::MAX, f64::min), p().map(|p| p[1]).fold(f64::MAX, f64::min));
    let (x1, y1) = (p().map(|p| p[0]).fold(0.0, f64::max), p().map(|p| p[1]).fold(0.0, f64::max));
    if x0 > x1 { [0.0; 4] } else { [x0, y0, x1 - x0, y1 - y0] }
}
/// What a check found, said to the members in their own language.
pub fn fix_words(kind: &str, value: &str) -> String {
    match kind {
        "faint" => format!("النص باهت على خلفيته: تباينه {value} والمطلوب 4.5 على الأقل. وضّحه بلون من ألوان الصفحة"),
        "tiny" => format!("النص صغير جداً: {value} بكسل. خلّه 12 على الأقل"),
        "small" => format!("المكان صغير على الإصبع: {value}. خلّه 40×40 على الأقل في الجوال"),
        "silent" => "الصورة بلا وصف لمن لا يراها. أضف alt مناسباً".into(),
        "broken" => format!("الصورة لا تظهر: {value}. صحّح مسارها أو بدّلها"),
        "nameless" => "زر أو رابط بلا اسم يُقرأ. أضف له اسماً".into(),
        _ => format!("أعرض من الشاشة بـ {value} بكسل. خلّه يلتزم بعرض الشاشة"),
    }
}
fn said(v: &serde_json::Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), String::from)
}

impl Desk {
    pub fn stage(&self) -> Stage {
        lock(&self.studio.stage).clone()
    }
    fn on_stage<T>(&self, f: impl FnOnce(&mut Stage) -> T) -> T {
        let out = f(&mut lock(&self.studio.stage));
        self.redraw();
        out
    }
    /// He opened the page.
    pub fn enter_studio(&self) {
        let room = self.room();
        let fresh = lock(&self.studio.stage).room != room;
        if fresh {
            let (b, me) = (self.engine().see(|r| r.easel(&room)), self.clone());
            *lock(&self.studio.stage) =
                Stage { room: room.clone(), page: b.page, size: 2, busy: true, ..Stage::default() };
            lock(&self.studio.looked).clear();
            lock(&self.studio.pixels).clear();
            self.kept().clean(&["st-note", "st-name", "st-words"]);
            // what was seen the last time, until it is seen again
            self.run().spawn_blocking(move || me.recall_look(&room));
        }
        let me = self.clone();
        self.with_app(move |a| {
            thread_local!(static HEARD: RefCell<bool> = const { RefCell::new(false) });
            if !HEARD.with(|h| h.replace(true)) {
                me.listen_studio(a);
            }
            me.draw_studio(a);
        });
        if !self.studio.going.swap(true, Relaxed) {
            self.run().spawn(self.clone().watch_page());
        }
        self.studio.again.notify_one();
    }
    fn there(&self) -> bool {
        self.ui().path.first().is_some_and(|p| p == "studio")
    }
    fn recall_look(&self, room: &str) {
        let dir = self.engine().see(|r| r.easel_dir(room));
        let Some(v) =
            std::fs::read(dir.join("now.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        else {
            return;
        };
        let views: BTreeMap<String, View> = serde_json::from_value(v.at("views").clone()).unwrap_or_default();
        for on in views.keys() {
            self.take_pixels(&format!("now-{on}"), &dir.join(format!("now-{on}.jpg")), most(on, false));
        }
        self.on_stage(|s| {
            if s.room == room && s.taken == 0 && v.s("page") == s.page {
                (s.views, s.taken) = (views.into_iter().map(|(k, v)| (k, Arc::new(v))).collect(), v.n("at") as i64);
            }
        });
    }
    fn take_pixels(&self, key: &str, file: &Path, most: u32) {
        if let Some(p) = read(file, most) {
            lock(&self.studio.pixels).insert(key.into(), p);
        }
    }
    /// Looks again whenever a file of the project changed, as long as he is here.
    async fn watch_page(self) {
        let mut left: Option<Instant> = None;
        loop {
            if self.there() {
                left = None;
                self.look_once().await;
            } else {
                let since = *left.get_or_insert_with(Instant::now);
                if since.elapsed() > IDLE {
                    let old = self.studio.easel.lock().await.take();
                    if let Some((_, e)) = old {
                        e.close().await;
                    }
                    lock(&self.studio.pixels).clear();
                    lock(&self.studio.looked).clear();
                    self.with_app(|_| IMAGES.with(|i| i.borrow_mut().clear()));
                    self.studio.going.store(false, Relaxed);
                    if !self.there() || self.studio.going.swap(true, Relaxed) {
                        return;
                    }
                }
            }
            let nap = if self.focused.load(Relaxed) { 900 } else { 2500 };
            let _ = tokio::time::timeout(Duration::from_millis(nap), self.studio.again.notified()).await;
        }
    }
    fn not_now(&self, why: Not) {
        let same = {
            let s = lock(&self.studio.stage);
            s.not == why && !s.busy && !s.live
        };
        if !same {
            self.on_stage(|s| (s.not, s.busy, s.live) = (why, false, false));
            self.paint();
        }
    }
    async fn look_once(&self) {
        let (room, page, wanted) = {
            let s = lock(&self.studio.stage);
            (s.room.clone(), s.page.clone(), s.wanted())
        };
        let me = self.clone();
        let r = room.clone();
        let read = tokio::task::spawn_blocking(move || {
            let (root, pages) = me.engine().see(|e| (e.easel_root(&r), e.easel_pages(&r)));
            root.map(|(root, dev)| (stamp(&root), root, dev, pages))
        });
        let (now, root, dev, pages) = match read.await {
            Ok(Ok(x)) => x,
            Ok(Err(true)) => return self.not_now(Not::Command),
            _ => {
                return self.not_now(Not::Said(
                    self.t("The project's folder cannot be reached.", "ما نقدر نوصل لمجلد المشروع."),
                ));
            }
        };
        if pages.is_empty() {
            self.on_stage(|s| s.pages.clear());
            return self.not_now(Not::Empty);
        }
        let page = if pages.contains(&page) { page } else { pages[0].clone() };
        self.on_stage(|s| {
            if s.room == room {
                (s.pages, s.page) = (pages, page.clone());
            }
        });
        let mark = format!("{room}|{page}|{now}");
        let todo: Vec<&str> =
            wanted.into_iter().filter(|on| lock(&self.studio.looked).get(*on) != Some(&mark)).collect();
        if todo.is_empty() {
            return;
        }
        if dev.is_none()
            && let Some(why) = cannot_try(&root, &page)
        {
            return self.not_now(Not::Said(why));
        }
        // a member may be in the middle of writing it
        if lock(&self.studio.looked).values().any(|m| m.starts_with(&format!("{room}|{page}|"))) {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let r = root.clone();
            if tokio::task::spawn_blocking(move || stamp(&r)).await.is_ok_and(|s| s != now) {
                self.studio.again.notify_one();
                return;
            }
        }
        self.on_stage(|s| s.busy = true);
        for on in todo {
            match self.look_at(&room, &root, dev.as_deref(), &page, on).await {
                Ok(v) => {
                    self.take_look(&room, &page, on, v).await;
                    lock(&self.studio.looked).insert(on.into(), mark.clone());
                }
                Err(e) => {
                    lock(&self.studio.looked).insert(on.into(), mark.clone());
                    return self.not_now(Not::Said(e));
                }
            }
        }
        let looks = {
            let (me, r) = (self.clone(), room.clone());
            tokio::task::spawn_blocking(move || me.engine().see(|e| e.looks_of(&r))).await.unwrap_or_default()
        };
        self.on_stage(|s| {
            if s.room == room {
                (s.busy, s.live, s.not, s.looks) = (false, true, Not::Nothing, Arc::new(looks));
            }
        });
        self.keep_look_file(&room);
        self.compare_now();
        self.paint();
    }
    async fn look_at(&self, room: &str, root: &Path, dev: Option<&str>, page: &str, on: &str) -> Result<View, String> {
        match self.ask(room, root, dev, Ask::Look(page, on)).await? {
            Got::View(v) => Ok(*v),
            _ => Err(String::new()),
        }
    }
    /// Does something with the hidden browser. One that fell is opened again, once.
    async fn ask(&self, room: &str, root: &Path, dev: Option<&str>, what: Ask<'_>) -> Result<Got, String> {
        let key = format!("{room}|{}", dev.unwrap_or(""));
        let mut held = self.studio.easel.lock().await;
        for last in [false, true] {
            if held.as_ref().is_some_and(|(k, e)| *k != key || e.gone())
                && let Some((_, e)) = held.take()
            {
                e.close().await;
            }
            if held.is_none() {
                *held = Some((key.clone(), Easel::open(root, dev, &CancellationToken::new()).await?));
            }
            let Some((_, e)) = &*held else { break };
            let got = match what {
                Ask::Look(page, on) => {
                    e.look(page, on).await.map(|v| Got::View(Box::new(v))).map_err(|e| e.to_string())
                }
                Ask::Piece(page, on, path) => e.piece(page, on, path).await.map(Got::Piece).map_err(|e| e.to_string()),
                Ask::Draw(html, w, h) => e.draw(html, w, h).await.map(Got::Drawn).map_err(|e| e.to_string()),
            };
            match got {
                Err(_) if !last && e.gone() => {}
                r => return r,
            }
        }
        Err(self.t("The page could not be opened.", "ما قدرنا نفتح الصفحة."))
    }
    async fn take_look(&self, room: &str, page: &str, on: &str, mut v: View) {
        let jpg = std::mem::take(&mut v.picture);
        let (me, room, page, name) = (self.clone(), room.to_string(), page.to_string(), format!("now-{on}"));
        let on = on.to_string();
        let done = tokio::task::spawn_blocking(move || {
            let to = me.engine().see(|r| r.easel_dir(&room)).join(format!("{name}.jpg"));
            let _ = to.parent().map(std::fs::create_dir_all);
            std::fs::write(&to, jpg).map_err(|e| tracing::warn!("the studio's picture was not kept: {e}")).ok();
            let all = lock(&me.studio.stage).size == 3;
            me.take_pixels(&name, &to, most(&on, all));
            me.on_stage(|s| {
                if s.room == room && s.page == page {
                    // what he chose stays chosen when it is still there
                    if s.on == on
                        && s.drag.is_none()
                        && let Some(p) = &s.picked
                    {
                        s.picked = v.items.iter().find(|x| x.path == p.path).cloned();
                    }
                    s.taken = batriq_core::words::now();
                    s.views.insert(on, Arc::new(v));
                }
            });
        });
        let _ = done.await;
    }
    fn keep_look_file(&self, room: &str) {
        let s = self.stage();
        let v = json!({ "at": s.taken, "page": s.page, "views": s.views.iter().map(|(k, v)| (k, &**v)).collect::<BTreeMap<_, _>>() });
        let to = self.engine().see(|r| r.easel_dir(room)).join("now.json");
        self.run().spawn_blocking(move || std::fs::write(to, v.to_string()));
    }

    // ---- what is in sight ----
    fn redraw(&self) {
        let me = self.clone();
        self.with_app(move |a| me.draw_studio(a));
    }
    fn image(&self, key: &str) -> Shades {
        let Some(p) = lock(&self.studio.pixels).get(key).cloned() else { return Shades::default() };
        IMAGES.with(|i| {
            let mut i = i.borrow_mut();
            if let Some((was, image)) = i.get(key)
                && std::ptr::eq(was[0].as_bytes().as_ptr(), p[0].as_bytes().as_ptr())
            {
                return image.clone();
            }
            let [full, half, quarter] = p.clone().map(Image::from_rgba8);
            let image = Shades { full, half, quarter, wide: p[0].width() as f32 };
            i.insert(key.into(), (p, image.clone()));
            image
        })
    }
    fn size_name(&self, on: &str) -> String {
        match on {
            "phone" => self.t("Phone · 390", "جوال · 390"),
            "tablet" => self.t("Tablet · 768", "تابلت · 768"),
            _ => self.t("Computer · 1366", "كمبيوتر · 1366"),
        }
    }
    /// The page's own part of the window. The list beside it is made with all the other pages.
    pub fn draw_studio(&self, a: &App) {
        let s = self.stage();
        if !self.there() || s.room.is_empty() {
            return;
        }
        let g = a.global::<Studio>();
        let board = self.engine().see(|r| r.easel(&s.room));
        let two = s.way > 0;
        let version = |id: &str| board.versions.iter().find(|v| v.id == id);
        let ring = |p: &Place, n: String, tone: &str| Ring {
            x: p.x as f32,
            y: p.y as f32,
            w: p.w as f32,
            h: p.h as f32,
            n: n.into(),
            tone: tone.into(),
            line: SharedString::new(),
        };
        let mut sights: Vec<Sight> = vec![];
        for on in s.wanted() {
            let share =
                if s.size == 3 { [1.0, 1.5, 2.1][SIZES.iter().position(|x| *x == on).unwrap_or(0)] } else { 1.0 };
            let (picture, width, height) = match s.old.as_deref().and_then(version) {
                Some(v) => match v.shots.get(on) {
                    Some(x) => (self.image(&x.file), x.width, x.height),
                    None => continue,
                },
                None => match s.views.get(on) {
                    Some(v) => (self.image(&format!("now-{on}")), v.width, v.height),
                    None => continue,
                },
            };
            let other = match s.with.as_str() {
                "model" => board.model.as_ref().map(|m| (m.file.clone(), width * m.height / m.width.max(1.0))),
                id => version(id)
                    .and_then(|v| v.shots.get(on))
                    .map(|x| (x.file.clone(), x.height * width / x.width.max(1.0))),
            }
            .filter(|_| two);
            let mut rings = vec![];
            if !two && s.old.is_none() {
                let open = board.notes.iter().filter(|n| n.task.is_none()).enumerate();
                for (i, n) in open.filter(|(_, n)| n.on == on && n.page == s.page) {
                    let p = n.place.clone().unwrap_or_default();
                    // it is drawn where the thing is now, if the page moved meanwhile
                    let p = s
                        .views
                        .get(on)
                        .and_then(|v| v.items.iter().find(|x| !p.path.is_empty() && x.path == p.path))
                        .map_or(p, place);
                    let line = path_of(&n.line);
                    // the number of a drawing stands at the drawing
                    let p =
                        if n.line.is_empty() { p } else { Place { x: around(&n.line)[0], y: around(&n.line)[1], ..p } };
                    rings.push(Ring { line: line.into(), ..ring(&p, (i + 1).to_string(), "") });
                    if let Some(t) = &n.to {
                        rings.push(ring(t, String::new(), "soft"));
                    }
                }
                if s.on == on {
                    if let Some(p) = &s.picked {
                        rings.push(ring(&place(p), String::new(), "you"));
                    }
                    if let Some(t) = &s.to {
                        rings.push(ring(t, String::new(), "soft"));
                    }
                    if !s.line.is_empty() {
                        rings.push(Ring { line: path_of(&s.line).into(), tone: "you".into(), ..Ring::default() });
                    }
                }
            }
            let (old, old_height) = other.map_or((Shades::default(), 0.0), |(f, h)| (self.image(&f), h));
            sights.push(Sight {
                on: on.into(),
                name: self.size_name(on).into(),
                picture,
                width: width as f32,
                height: height as f32,
                share,
                two: old_height > 0.0,
                old,
                old_height: old_height as f32,
                rings: ModelRc::from(std::rc::Rc::new(VecModel::from(rings))),
            });
        }
        g.set_title(self.name_of(&s.room).into());
        let was = g.get_sights();
        match was.as_any().downcast_ref::<VecModel<Sight>>().filter(|m| m.row_count() == sights.len()) {
            Some(m) => sights.into_iter().enumerate().for_each(|(i, x)| m.set_row_data(i, x)),
            None => g.set_sights(ModelRc::from(std::rc::Rc::new(VecModel::from(sights)))),
        }
        g.set_part(s.part as i32);
        g.set_tool(s.tool as i32);
        g.set_size(s.size as i32);
        g.set_way(s.way as i32);
        g.set_live(s.live && s.old.is_none());
        g.set_busy(s.busy);
        let when = |ms: i64| batriq_core::words::when(self.lang(), ms);
        let state = match s.old.as_deref().and_then(version) {
            Some(v) => {
                self.t("A kept picture, ", "لقطة محفوظة، ")
                    + &batriq_core::words::moment(&json!(v.at)).map_or(String::new(), when)
            }
            None if s.busy && !s.live && s.views.is_empty() => self.t("Opening the page…", "يفتح الصفحة…"),
            None if s.busy => self.t("Looking again…", "يتحدث…"),
            None if s.live => self.t("Live: follows every save", "حية: تتحدث مع كل حفظ"),
            None if s.taken > 0 => self.t("A kept picture, ", "لقطة محفوظة، ") + &when(s.taken),
            None => String::new(),
        };
        g.set_state(state.into());
        let pages: Vec<SharedString> = s.pages.iter().map(SharedString::from).collect();
        if g.get_pages().iter().ne(pages.iter().cloned()) {
            g.set_pages(ModelRc::from(std::rc::Rc::new(VecModel::from(pages))));
        }
        g.set_page(s.pages.iter().position(|p| *p == s.page).unwrap_or(0) as i32);
        g.set_plan(s.part == 5);
        let slab = |p: &Piece| Slab {
            id: p.id.as_str().into(),
            kind: p.kind.as_str().into(),
            text: if p.text.is_empty() { self.kind_name(&p.kind).into() } else { p.text.as_str().into() },
            x: p.x as f32,
            y: p.y as f32,
            w: p.w as f32,
            h: p.h as f32,
        };
        let slabs: Vec<Slab> = board.plan.iter().map(slab).collect();
        if g.get_slabs().iter().ne(slabs.iter().cloned()) {
            g.set_slabs(ModelRc::from(std::rc::Rc::new(VecModel::from(slabs))));
        }
        g.set_slab(s.slab.as_str().into());
        let (none, note, acts) = self.nothing(&s);
        g.set_none(none.into());
        g.set_none_note(note.into());
        if g.get_none_acts().iter().map(|a| a.id).ne(acts.iter().map(|a| SharedString::from(&a.id))) {
            g.set_none_acts(crate::rows::acts(&acts));
        }
        self.draw_held(&g, &s);
    }
    /// Only what follows the mouse.
    fn draw_held(&self, g: &Studio<'_>, s: &Stage) {
        let on = if s.part == 5 { "plan" } else { s.on.as_str() };
        match (s.held, &s.drag) {
            (Some(h), _) => {
                let line = if s.drag == Some(Drag::Line) { path_of(&s.line) } else { String::new() };
                g.set_held(Ring {
                    x: h[0] as f32,
                    y: h[1] as f32,
                    w: h[2] as f32,
                    h: h[3] as f32,
                    line: line.into(),
                    tone: "you".into(),
                    ..Ring::default()
                });
                g.set_held_on(on.into());
            }
            _ => g.set_held_on(SharedString::new()),
        }
    }
    fn nothing(&self, s: &Stage) -> (String, String, Vec<crate::rows::Act>) {
        let again = || act(self.t("Look again", "افتحها من جديد"), cmd(&["st", "again"])).icon("back");
        match &s.not {
            Not::Nothing if s.busy => (self.t("Opening the page…", "يفتح الصفحة…"), String::new(), vec![]),
            Not::Nothing => (String::new(), String::new(), vec![]),
            Not::Empty => (
                self.t("No page yet", "ما فيه صفحة بعد"),
                self.t(
                    "Draw a first plan, add a picture it should look like, or ask them in the council.",
                    "ارسم مخططاً أولياً، أو أرفق صورة تبيها مثلها، أو اطلبها منهم في المجلس.",
                ),
                vec![
                    act(self.t("Draw a plan", "ارسم مخططاً"), cmd(&["st", "part", "5"])).go(),
                    act(self.t("Add a reference", "أرفق مرجعاً"), cmd(&["st", "part", "4"])),
                ],
            ),
            Not::Command => (
                self.t("This project needs a command to run", "هذا المشروع يحتاج تشغيل أمر"),
                self.t(
                    "Only while the page is looked at. It is never run without your word.",
                    "وقت عرض الصفحة فقط، وما يشتغل بدون موافقتك.",
                ),
                vec![act(self.t("Allow it", "اسمح بتشغيله"), cmd(&["dev", "on"])).go()],
            ),
            Not::Said(why) => (
                self.t("The page could not be shown", "ما قدرنا نعرض الصفحة"),
                crate::pages::said(self.lang(), why),
                vec![again()],
            ),
        }
    }
    fn kind_name(&self, k: &str) -> String {
        crate::pages::studio::kind(self.lang(), k).into()
    }

    // ---- the mouse ----
    fn listen_studio(&self, a: &App) {
        let g = a.global::<Studio>();
        let me = self.clone();
        g.on_down(move |on, x, y| me.mouse_down(&on, f64::from(x), f64::from(y)));
        let me = self.clone();
        g.on_drag(move |on, x, y| me.mouse_drag(&on, f64::from(x), f64::from(y)));
        let me = self.clone();
        g.on_up(move |on, x, y| me.mouse_up(&on, f64::from(x), f64::from(y)));
        let (me, w) = (self.clone(), a.as_weak());
        g.on_over(move |on, x, y| {
            let Some(a) = w.upgrade() else { return };
            let s = lock(&me.studio.stage);
            let p = if s.tool == 2 || s.old.is_some() {
                None
            } else {
                s.views.get(on.as_str()).and_then(|v| under(v, f64::from(x), f64::from(y), None))
            };
            let g = a.global::<Studio>();
            g.set_near(p.map_or(Ring::default(), |p| Ring {
                x: p.x as f32,
                y: p.y as f32,
                w: p.w as f32,
                h: p.h as f32,
                ..Ring::default()
            }));
            g.set_near_on(on);
        });
        let w = a.as_weak();
        g.on_away(move || {
            if let Some(a) = w.upgrade() {
                a.global::<Studio>().set_near_on(SharedString::new());
            }
        });
    }
    fn mouse_down(&self, on: &str, x: f64, y: f64) {
        if on == "plan" {
            let b = self.engine().see(|r| r.easel(&self.room()));
            self.on_stage(|s| {
                let hit =
                    b.plan.iter().rev().find(|p| x >= p.x && y >= p.y && x <= p.x + p.w + 6.0 && y <= p.y + p.h + 6.0);
                s.drag = Some(match hit {
                    Some(p) if p.id == s.slab && x > p.x + p.w - 14.0 && y > p.y + p.h - 14.0 => {
                        Drag::Pull(p.id.clone())
                    }
                    // a section is a ground for others: a box can be drawn in it
                    Some(p) if p.kind != "area" || p.id == s.slab => Drag::Carry(p.id.clone(), x - p.x, y - p.y),
                    _ => Drag::Box(x, y),
                });
                s.slab = hit.map_or(String::new(), |p| p.id.clone());
                s.held = None;
            });
            self.kept().write(
                "st-box",
                &b.plan
                    .iter()
                    .find(|p| p.id == lock(&self.studio.stage).slab)
                    .map_or(String::new(), |p| p.text.clone()),
            );
            return self.paint();
        }
        if lock(&self.studio.stage).old.is_some() {
            return self.say(
                self.t(
                    "This is a kept picture. Go back to the page as it is to write on it.",
                    "هذي لقطة محفوظة. ارجع للصفحة الحية عشان تعلّق عليها.",
                ),
                false,
            );
        }
        self.on_stage(|s| {
            let v = s.views.get(on).cloned();
            let same = s.on == on;
            if !same {
                s.let_go();
            }
            s.on = on.into();
            let hit = v.as_ref().and_then(|v| under(v, x, y, None));
            match s.tool {
                2 => {
                    s.line.push(vec![[x, y]]);
                    s.held = Some([x, y, 0.0, 0.0]);
                    s.drag = Some(Drag::Line);
                }
                _ => s.drag = Some(Drag::Thing(x, y, hit)),
            }
        });
    }
    fn mouse_drag(&self, on: &str, x: f64, y: f64) {
        let mut s = lock(&self.studio.stage);
        let (x, y) = if on == "plan" { (x.clamp(0.0, PLAN.0), y.clamp(0.0, PLAN.1)) } else { (x.max(0.0), y.max(0.0)) };
        match s.drag.clone() {
            Some(Drag::Line) => {
                if let Some(l) = s.line.last_mut()
                    && l.last().is_some_and(|p| (p[0] - x).hypot(p[1] - y) > 2.0)
                    && l.len() < 4000
                {
                    l.push([x, y]);
                }
            }
            Some(Drag::Thing(a, b, Some(p))) if s.tool == 1 && (s.held.is_some() || (x - a).hypot(y - b) > 6.0) => {
                s.held = Some([p.x + x - a, p.y + y - b, p.w, p.h]);
            }
            Some(Drag::Box(a, b)) => s.held = Some([a.min(x), b.min(y), (a - x).abs(), (b - y).abs()]),
            Some(Drag::Carry(id, dx, dy)) => {
                let b = self.engine().see(|r| r.easel(&s.room));
                if let Some(p) = b.plan.iter().find(|p| p.id == id) {
                    s.held = Some([(x - dx).clamp(0.0, PLAN.0 - p.w), (y - dy).clamp(0.0, PLAN.1 - p.h), p.w, p.h]);
                }
            }
            Some(Drag::Pull(id)) => {
                let b = self.engine().see(|r| r.easel(&s.room));
                if let Some(p) = b.plan.iter().find(|p| p.id == id) {
                    s.held = Some([p.x, p.y, (x - p.x).max(30.0), (y - p.y).max(20.0)]);
                }
            }
            _ => return,
        }
        let s = s.clone();
        let me = self.clone();
        self.with_app(move |a| me.draw_held(&a.global::<Studio>(), &s));
    }
    fn mouse_up(&self, on: &str, x: f64, y: f64) {
        let (drag, held, kind, tool) = {
            let mut s = lock(&self.studio.stage);
            (s.drag.take(), s.held.take(), s.kind, s.tool)
        };
        let near = |v: f64| (v / 10.0).round() * 10.0;
        match (drag, held) {
            (Some(Drag::Box(..)), Some(h)) if h[2] > 14.0 && h[3] > 10.0 => {
                let id = uuid::Uuid::new_v4().to_string();
                let p = Piece {
                    id: id.clone(),
                    kind: KINDS[kind.min(KINDS.len() - 1)].into(),
                    x: near(h[0]),
                    y: near(h[1]),
                    w: near(h[2]).max(30.0),
                    h: near(h[3]).max(20.0),
                    ..Default::default()
                };
                self.on_board(|b| b.plan.push(p));
                self.kept().write("st-box", "");
                self.on_stage(|s| s.slab = id);
            }
            (Some(Drag::Carry(id, ..) | Drag::Pull(id)), Some(h)) => self.on_board(|b| {
                if let Some(p) = b.plan.iter_mut().find(|p| p.id == id) {
                    (p.x, p.y, p.w, p.h) = (near(h[0]), near(h[1]), near(h[2]).max(30.0), near(h[3]).max(20.0));
                }
            }),
            (Some(Drag::Line), _) => self.on_stage(|s| {
                s.line.retain(|l| l.len() > 1);
                let [a, b, w, h] = around(&s.line);
                s.picked = s.views.get(on).and_then(|v| {
                    // what holds most of it, and is not the whole page
                    let l = v.items.iter().filter(|p| p.holds(a + w / 2.0, b + h / 2.0) && p.h < v.height * 0.7);
                    l.min_by(|p, q| (p.w * p.h - w * h).abs().total_cmp(&(q.w * q.h - w * h).abs())).cloned()
                });
            }),
            (Some(Drag::Thing(_, _, Some(p))), Some(_)) => self.on_stage(|s| {
                let to = s
                    .views
                    .get(on)
                    .and_then(|v| under(v, x, y, None))
                    .filter(|t| t.path != p.path && !t.path.starts_with(&format!("{} >", p.path)));
                s.to = Some(to.as_ref().map_or(Place { x, y, w: 1.0, h: 1.0, ..Default::default() }, place));
                s.picked = Some(p);
            }),
            (Some(Drag::Thing(a, b, p)), None) => self.on_stage(|s| {
                s.to = None;
                s.line.clear();
                s.picked = match (tool, p) {
                    // the exact place matters, not only what is there
                    (3, p) => Some(Part { x: a - 6.0, y: b - 6.0, w: 12.0, h: 12.0, ..p.unwrap_or_default() }),
                    _ => s.views.get(on).and_then(|v| under(v, a, b, s.picked.as_ref())),
                };
            }),
            _ => {}
        }
        if on != "plan" {
            self.on_stage(|s| {
                if s.picked.is_some() || !s.line.is_empty() {
                    s.part = 0;
                }
            });
            self.with_app(|a| {
                a.global::<Studio>().set_open(true);
                a.global::<Studio>().set_over_it(true);
            });
        }
        self.redraw();
        self.paint();
    }
    fn on_board(&self, f: impl FnOnce(&mut Board)) {
        let room = lock(&self.studio.stage).room.clone();
        if let Err(e) = self.engine().act(|r| r.on_easel(&room, f)) {
            self.say(crate::pages::said(self.lang(), &e.text), true);
        }
        self.redraw();
    }

    // ---- what is compared ----
    fn compare_now(&self) {
        let me = self.clone();
        self.run().spawn_blocking(move || {
            let s = me.stage();
            if s.way == 0 {
                return;
            }
            let (b, dir) = me.engine().see(|r| (r.easel(&s.room), r.easel_dir(&s.room)));
            let mut out = BTreeMap::new();
            for on in SIZES {
                let other = match s.with.as_str() {
                    "model" => b.model.as_ref().map(|m| m.file.clone()),
                    id => b.versions.iter().find(|v| v.id == id).and_then(|v| v.shots.get(on)).map(|x| x.file.clone()),
                };
                let Some(f) = other else { continue };
                me.take_pixels(&f, &dir.join(&f), most(on, s.size == 3));
                // a reference is another picture altogether: counting its places says nothing
                if s.with != "model"
                    && s.views.contains_key(on)
                    && let Ok(d) = picture::differ(&dir.join(&f), &dir.join(format!("now-{on}.jpg")))
                {
                    out.insert(on.to_string(), (d.places, d.share));
                }
            }
            me.on_stage(|s| s.differ = out);
            me.paint();
        });
    }
    /// All three screens as they are now, for a version or a request.
    async fn all_three(&self) -> Result<Shots, String> {
        let s = self.stage();
        let (root, dev) = self
            .engine()
            .see(|r| r.easel_root(&s.room))
            .map_err(|_| self.t("The page cannot be opened now.", "ما نقدر نفتح الصفحة الآن."))?;
        let mut out = vec![];
        for on in SIZES {
            let v = self.look_at(&s.room, &root, dev.as_deref(), &s.page, on).await?;
            out.push((on.to_string(), v.picture.clone(), v.width, v.height));
        }
        Ok(out)
    }
    async fn draw_sheet(&self, html: String, w: u32, h: u32) -> Result<Vec<u8>, String> {
        let room = self.room();
        let (root, dev) = self
            .engine()
            .see(|r| r.easel_root(&room))
            .unwrap_or_else(|_| (self.engine().see(|r| r.easel_dir(&room)), None));
        let _ = std::fs::create_dir_all(&root);
        match self.ask(&room, &root, dev.as_deref(), Ask::Draw(&html, w, h)).await? {
            Got::Drawn(b) => Ok(b),
            _ => Err(String::new()),
        }
    }
    async fn send_notes(&self, contest: bool) -> Done {
        let (room, page) = (self.room(), self.stage().page);
        let notes: Vec<Note> =
            self.engine().see(|r| r.easel(&room)).notes.into_iter().filter(|n| n.task.is_none()).collect();
        if notes.is_empty() {
            return Err(self.t("There is no new note to send.", "ما فيه ملاحظات جديدة ترسلها."));
        }
        // how it was before them, with its pictures: what they do is compared with it
        let shots = self.all_three().await?;
        let mut on: Vec<(String, String)> = vec![];
        for n in &notes {
            let k = (n.page.clone(), n.on.clone());
            if !on.contains(&k) {
                on.push(k);
            }
        }
        let mut under: Vec<(String, String, String, f64, f64)> = vec![];
        let (root, dev) = self
            .engine()
            .see(|r| r.easel_root(&room))
            .map_err(|_| self.t("The page cannot be opened now.", "ما نقدر نفتح الصفحة الآن."))?;
        for (p, o) in on {
            use base64::Engine;
            let there = shots.iter().find(|s| p == page && s.0 == o).cloned();
            let (jpg, w, h) = match there {
                Some(s) => (s.1, s.2, s.3),
                None => {
                    let v = self.look_at(&room, &root, dev.as_deref(), &p, &o).await?;
                    (v.picture, v.width, v.height)
                }
            };
            let url = format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(jpg));
            under.push((url, o, p, w, h));
        }
        let l: Vec<easel::Under> = under
            .iter()
            .map(|(picture, on, page, width, height)| easel::Under {
                picture,
                on,
                page,
                width: *width,
                height: *height,
            })
            .collect();
        let (html, w, h) = easel::sheet(&l, &notes);
        let sheet = self.draw_sheet(html, w, h).await?;
        let name = format!(
            "{} {}",
            self.t("Before:", "قبل:"),
            batriq_core::text::short(if notes[0].text.is_empty() { "نقل" } else { &notes[0].text }, 50)
        );
        let v = self.told(self.engine().act(|r| r.keep_look(&room, &name, &page, shots)))?;
        let sent = self.engine().act(|r| r.send_notes(&room, Some(&sheet), contest));
        if sent.is_err() {
            let _ = self.engine().act(|r| r.drop_look(&room, &v));
        }
        let n = self.told(sent)?;
        self.on_stage(|s| s.with = v);
        let what = many(self.lang(), n, ("note", "notes"), ("الملاحظة", "الملاحظتان", "ملاحظات", "ملاحظة"));
        Ok(Some(self.t(
            &format!("Sent: {what}. The page here follows what they write."),
            &format!("وصلتهم {what}. والصفحة هنا تتحدث مع شغلهم."),
        )))
    }
    async fn send_plan(&self, contest: bool) -> Done {
        let room = self.room();
        let b = self.engine().see(|r| r.easel(&room));
        if b.plan.is_empty() {
            return Err(self.t("Draw a box first.", "ارسم صندوقاً أولاً."));
        }
        let png = self.draw_sheet(easel::plan_sheet(&b.plan), PLAN.0 as u32, PLAN.1 as u32).await?;
        let words = self.kept().text("st-words");
        self.told(
            self.engine().act(|r| r.ask_easel(&room, easel::plan_request(&b.plan, &words), Some(&png), contest)),
        )?;
        let name = self.t("A first plan", "مخطط أولي");
        self.told(self.engine().act(|r| r.keep_design(&room, &name, vec![("desktop".into(), png, PLAN.0, PLAN.1)])))?;
        self.kept().clean(&["st-words"]);
        self.open_room(&room);
        Ok(Some(self.t("The plan reached them.", "وصلهم المخطط.")))
    }
    async fn send_model(&self, contest: bool) -> Done {
        let room = self.room();
        let b = self.engine().see(|r| r.easel(&room));
        let Some(m) = b.model else {
            return Err(self.t("Add a reference first.", "أرفق مرجعاً أولاً."));
        };
        let page = self.stage().page;
        let bytes = self
            .engine()
            .see(|r| r.easel_picture(&room, &m.file))
            .and_then(|f| std::fs::read(f).ok())
            .ok_or_else(|| self.t("The reference was not found.", "المرجع غير موجود."))?;
        let words = self.kept().text("st-words");
        let what = if page.is_empty() {
            "ابنوا صفحة".to_string()
        } else {
            format!("عدّلوا الصفحة {page}")
        };
        let more = if words.trim().is_empty() { String::new() } else { format!("\n\n{}", words.trim()) };
        let text = format!(
            "{what} لتطابق المرجع المرفق: ترتيبه وأحجامه ومسافاته وألوانه وخطوطه. النصوص والوظائف الموجودة تبقى، ولا تنقلوا شعارات أو صوراً ليست لنا.{more}"
        );
        if !page.is_empty() {
            let shots = self.all_three().await?;
            let name = self.t("Before the reference", "قبل المرجع");
            self.told(self.engine().act(|r| r.keep_look(&room, &name, &page, shots)))?;
        }
        self.told(self.engine().act(|r| r.ask_easel(&room, text, Some(&bytes), contest)))?;
        self.told(
            self.engine().act(|r| r.keep_design(&room, &m.name, vec![("desktop".into(), bytes, m.width, m.height)])),
        )?;
        self.kept().clean(&["st-words"]);
        Ok(Some(self.t(
            "The reference reached them. The page here follows what they write.",
            "وصلهم المرجع. والصفحة هنا تتحدث مع شغلهم.",
        )))
    }
    pub async fn take_model(&self, file: PathBuf) -> Done {
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let bytes = tokio::fs::read(&file).await.map_err(|e| e.to_string())?;
        self.model_of(bytes, &name).await
    }
    /// Any picture of his becomes the reference.
    pub async fn model_of(&self, bytes: Vec<u8>, name: &str) -> Done {
        let (bytes, _) = tokio::task::spawn_blocking(move || picture::fit(bytes, None))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|_| self.t("This file is not a picture.", "الملف ليس صورة PNG أو JPG أو WebP."))?;
        let size = picture::png_size(&bytes).unwrap_or((1, 1));
        let room = self.room();
        self.told(self.engine().act(|r| r.set_reference(&room, &bytes, name, size)))?;
        self.on_stage(|s| {
            s.part = 4;
            s.with = "model".into();
            s.way = if s.views.is_empty() { 0 } else { 1 };
        });
        self.compare_now();
        Ok(None)
    }
    async fn keep_component(&self, path: String, name: String) -> Done {
        let s = self.stage();
        let (root, dev) = self
            .engine()
            .see(|r| r.easel_root(&s.room))
            .map_err(|_| self.t("The page cannot be opened now.", "ما نقدر نفتح الصفحة الآن."))?;
        let Some(v) = s.view().cloned() else { return Ok(None) };
        let gone = || self.t("It is not on the page any more.", "ما عاد موجود في الصفحة.");
        let Got::Piece(Some((tag, html))) =
            self.ask(&s.room, &root, dev.as_deref(), Ask::Piece(&s.page, &v.on, &path)).await?
        else {
            return Err(gone());
        };
        let p = v.items.iter().find(|p| p.path == path).cloned().ok_or_else(gone)?;
        let doc = format!(
            "<!doctype html><meta charset=utf-8><body dir='{}' style='margin:0;padding:12px;background:#fff'>{html}",
            if v.rtl { "rtl" } else { "ltr" }
        );
        let png = self
            .draw_sheet(doc, (p.w + 24.0).clamp(80.0, 1200.0) as u32, (p.h + 24.0).clamp(40.0, 900.0) as u32)
            .await?;
        let from = self.name_of(&s.room);
        let name = if name.trim().is_empty() { tag } else { name };
        self.told(self.engine().act(|r| r.keep_keepsake(Keepsake { name, html, from, ..Default::default() }, &png)))?;
        Ok(Some(self.t("Kept in your library, for every project.", "انحفظ في مكتبتك، لكل مشاريعك.")))
    }
    fn paint_colours(&self, l: Vec<(String, String, String)>) -> Done {
        let room = self.room();
        let n = self.told(self.engine().act(|r| r.paint_look(&room, &l)))?;
        self.on_stage(|s| (s.hue, s.coming) = (None, vec![]));
        self.studio.again.notify_one();
        let f = many(self.lang(), n, ("file", "files"), ("ملف واحد", "ملفين", "ملفات", "ملفاً"));
        Ok(Some(self.t(
            &format!("Changed in {f}. How it was is kept in the timeline."),
            &format!("تغيّر في {f}. والوضع اللي قبله محفوظ في الخط الزمني."),
        )))
    }
    fn note_now(&self, kind: Option<(&str, String, String)>) -> Result<(), String> {
        let s = self.stage();
        let Some(v) = s.view().cloned() else {
            return Err(self.t("Choose a place on the page first.", "اختر مكاناً في الصفحة أولاً."));
        };
        let place = s.picked.as_ref().map(place);
        if place.is_none() && s.line.is_empty() {
            return Err(self.t("Choose a place on the page first.", "اختر مكاناً في الصفحة أولاً."));
        }
        let own = if s.to.is_some() {
            "move"
        } else if !s.line.is_empty() {
            "draw"
        } else if s.tool == 3 {
            "pin"
        } else {
            "pick"
        };
        let (kind, text, html) = kind.unwrap_or((own, self.kept().text("st-note"), String::new()));
        let n = Note {
            kind: kind.into(),
            page: s.page.clone(),
            on: v.on.clone(),
            wide: v.width,
            text,
            place,
            to: s.to.clone(),
            line: s.line.clone(),
            html,
            ..Default::default()
        };
        let room = s.room;
        self.told(self.engine().act(|r| r.add_note(&room, n)))?;
        self.kept().clean(&["st-note"]);
        self.on_stage(Stage::let_go);
        Ok(())
    }
    fn fix_note(&self, i: usize) -> Result<(), String> {
        let s = self.stage();
        let Some((v, f)) = s.view().and_then(|v| Some((v.clone(), v.faults.get(i)?.clone()))) else { return Ok(()) };
        let Some(p) = v.items.get(f.at) else { return Ok(()) };
        let n = Note {
            kind: "fix".into(),
            page: s.page,
            on: v.on.clone(),
            wide: v.width,
            text: fix_words(&f.kind, &said(&f.value)),
            place: Some(place(p)),
            ..Default::default()
        };
        let there = self
            .engine()
            .see(|r| r.easel(&s.room))
            .notes
            .iter()
            .any(|x| x.task.is_none() && x.text == n.text && x.place.as_ref().map(|p| &p.path) == Some(&p.path));
        if !there {
            self.told(self.engine().act(|r| r.add_note(&s.room, n)))?;
        }
        Ok(())
    }

    // ---- its buttons ----
    pub fn on_studio(&self, p: &[String]) {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        let n = || at(1).parse::<usize>().unwrap_or(0);
        let room = lock(&self.studio.stage).room.clone();
        let tell = |r: Result<(), String>| {
            if let Err(e) = r {
                self.say(e, true);
            }
        };
        match at(0) {
            "part" => {
                let i = n().min(5);
                if !self.there() {
                    self.goto("studio");
                }
                self.on_stage(|s| {
                    s.part = i;
                    if i != 4 {
                        s.way = 0;
                    }
                });
            }
            "tool" => self.on_stage(|s| {
                s.let_go();
                s.tool = n().min(3);
            }),
            "size" => {
                self.on_stage(|s| {
                    let all = s.size == 3 || n() == 3;
                    s.size = n().min(3);
                    s.on.clear();
                    s.let_go();
                    if all {
                        lock(&self.studio.looked).clear();
                    }
                });
                self.studio.again.notify_one();
                self.load_kept();
            }
            "page" => {
                let page = self.stage().pages.get(n()).cloned().unwrap_or_default();
                self.on_stage(|s| {
                    s.let_go();
                    (s.page, s.old, s.way, s.busy) = (page.clone(), None, 0, true);
                    s.views.clear();
                });
                self.on_board(|b| b.page = page);
                self.studio.again.notify_one();
            }
            "again" => {
                lock(&self.studio.looked).clear();
                self.on_stage(|s| (s.busy, s.not) = (true, Not::Nothing));
                self.studio.again.notify_one();
            }
            "esc" => self.on_stage(|s| {
                if s.picked.is_some() || !s.line.is_empty() {
                    s.let_go();
                } else if s.way > 0 {
                    s.way = 0;
                } else if s.old.is_some() {
                    s.old = None;
                } else {
                    s.tool = 0;
                }
            }),
            // from the list of what is on the page
            "pick" => self.on_stage(|s| {
                let v = s.view().cloned();
                if let Some(v) = v {
                    s.let_go();
                    (s.on, s.picked, s.part, s.old, s.way) = (v.on.clone(), v.items.get(n()).cloned(), 0, None, 0);
                }
            }),
            "up" => self.on_stage(|s| {
                let v = s.view().cloned();
                if let (Some(v), Some(p)) = (v, &s.picked) {
                    let l = v.items.iter().filter(|x| p.path.starts_with(&format!("{} >", x.path)));
                    s.picked = l.max_by_key(|x| x.path.len()).cloned().or_else(|| s.picked.clone());
                }
            }),
            "unpick" => {
                self.kept().clean(&["st-note"]);
                self.on_stage(Stage::let_go);
            }
            "add" => tell(self.note_now(None)),
            "note-drop" => self.on_board(|b| b.notes.retain(|n| n.id != at(1))),
            "notes-clean" => {
                let gone: Vec<String> = self.engine().see(|r| {
                    r.easel(&room)
                        .notes
                        .iter()
                        .filter(|n| n.task.is_some() && r.note_state(&room, n) != "with")
                        .map(|n| n.id.clone())
                        .collect()
                });
                self.on_board(|b| b.notes.retain(|n| !gone.contains(&n.id)));
            }
            "note-again" => self.on_board(|b| {
                if let Some(n) = b.notes.iter_mut().find(|n| n.id == at(1)) {
                    n.task = None;
                }
            }),
            "note-show" => {
                let b = self.engine().see(|r| r.easel(&room));
                if let Some(x) = b.notes.into_iter().find(|n| n.id == at(1)) {
                    self.on_stage(|s| {
                        s.let_go();
                        (s.old, s.way) = (None, 0);
                        if let Some(i) = SIZES.iter().position(|o| *o == x.on).filter(|_| s.size != 3) {
                            s.size = i;
                        }
                        s.page = x.page;
                    });
                    self.studio.again.notify_one();
                }
            }
            "send" | "send-race" | "plan-send" | "plan-race" | "model-ask" | "model-race" | "keep" => {
                // the same press twice is one request
                if std::mem::replace(&mut lock(&self.studio.stage).sending, true) {
                    return;
                }
                let (me, what) = (self.clone(), at(0).to_string());
                self.paint();
                self.perform(async move {
                    let r = match what.as_str() {
                        "send" => me.send_notes(false).await,
                        "send-race" => me.send_notes(true).await,
                        "plan-send" => me.send_plan(false).await,
                        "plan-race" => me.send_plan(true).await,
                        "model-ask" => me.send_model(false).await,
                        "model-race" => me.send_model(true).await,
                        _ => me.keep_version().await,
                    };
                    me.on_stage(|s| s.sending = false);
                    r
                });
            }
            "code" => {
                let words = self.stage().picked.map(|p| {
                    let class = p.tag.split(['.', '#']).nth(1).unwrap_or("").to_string();
                    (p.text.chars().take(24).collect::<String>().trim().to_string(), class)
                });
                let found = words.and_then(|(t, c)| self.engine().see(|r| r.written_in(&room, &[&t, &c])));
                match found {
                    Some((f, line)) => {
                        self.goto("code");
                        let order = ["open-at".to_string(), f, line.to_string(), "0".to_string()];
                        self.with_app(move |_| crate::code::act(&order));
                    }
                    None => {
                        self.say(self.t("Its place in the files was not found.", "ما لقينا مكانه في الملفات."), true)
                    }
                }
            }
            // ---- versions
            "look-at" => {
                let id = at(1).to_string();
                self.on_stage(|s| {
                    s.let_go();
                    (s.old, s.way) = (Some(id), 0);
                });
                self.load_kept();
            }
            "now" => self.on_stage(|s| (s.old, s.way) = (None, 0)),
            "step" => {
                let r = self.engine().act(|r| r.step_look(&room, at(1), at(2)));
                tell(self.told(r));
            }
            "back-to" => {
                let r = self.engine().act(|r| r.back_to_look(&room, at(1)));
                match self.told(r) {
                    Ok(()) => {
                        self.on_stage(|s| (s.old, s.way) = (None, 0));
                        self.studio.again.notify_one();
                        self.say(
                            self.t(
                                "The project is as it was in that version. What was there before it is kept.",
                                "رجع المشروع مثل ما كان في هذي النسخة. واللي كان قبله محفوظ.",
                            ),
                            false,
                        );
                    }
                    Err(e) => self.say(e, true),
                }
            }
            "drop-look" => {
                let r = self.engine().act(|r| r.drop_look(&room, at(1)));
                self.on_stage(|s| {
                    if s.old.as_deref() == Some(at(1)) || s.with == at(1) {
                        (s.old, s.with, s.way) = (None, String::new(), 0);
                    }
                });
                tell(self.told(r));
            }
            "with" => {
                self.on_stage(|s| {
                    s.let_go();
                    (s.with, s.old, s.part) = (at(1).into(), None, 4);
                    s.way = s.way.max(if at(1) == "model" { 1 } else { 2 });
                });
                self.compare_now();
            }
            "way" => self.on_stage(|s| s.way = n().min(3)),
            // ---- what it is to look like
            "model-file" => {
                let me = self.clone();
                self.perform(async move {
                    match me.choose(&["png", "jpg", "jpeg", "webp"]).await {
                        Some(f) => me.take_model(f).await,
                        None => Ok(None),
                    }
                });
            }
            "model-asset" => {
                if let Some(f) =
                    self.engine().see(|r| r.folder_of(&room)).ok().and_then(|d| batriq_core::project::inside(&d, at(1)))
                {
                    let me = self.clone();
                    self.perform(async move { me.take_model(f).await });
                }
            }
            "model-drop" => {
                self.on_stage(|s| (s.way, s.with) = (0, String::new()));
                tell(self.told(self.engine().act(|r| r.drop_reference(&room))));
            }
            // ---- its colours and pictures
            "hue" => {
                self.kept().write("st-hue", at(2));
                self.on_stage(|s| {
                    let it = (at(1).to_string(), at(2).to_string());
                    s.hue = if s.hue.as_ref() == Some(&it) { None } else { Some(it) };
                });
            }
            "hue-set" => {
                let new = self.kept().text("st-hue").trim().to_string();
                if let Some((name, old)) = self.stage().hue {
                    self.done(self.paint_colours(vec![(name, old, new)]));
                }
            }
            "tokens-out" => {
                let fonts: Vec<String> =
                    self.stage().view().map(|v| v.fonts.iter().map(|f| f.0.clone()).collect()).unwrap_or_default();
                let r = self.told(self.engine().act(|r| r.export_look(&room, &fonts)));
                self.done(r.map(|f| {
                    Some(
                        self.t(
                            &format!("Written in the project: {f}"),
                            &format!("انكتبت في المشروع: \u{2066}{f}\u{2069}"),
                        ),
                    )
                }));
            }
            "tokens-in" => {
                let me = self.clone();
                self.perform(async move {
                    let Some(f) = me.choose(&["json"]).await else { return Ok(None) };
                    let bad = || me.t("There are no colours in this file.", "ما فيه ألوان في هذا الملف.");
                    let v = tokio::fs::read(&f)
                        .await
                        .ok()
                        .filter(|b| b.len() < 4_000_000)
                        .and_then(|b| serde_json::from_slice(&b).ok())
                        .ok_or_else(bad)?;
                    me.bring_colours(easel::from_tokens(&v))
                });
            }
            "figma-hues" => {
                let me = self.clone();
                self.perform(async move {
                    let l = me.engine().figma_colours(&me.kept().text("st-figma")).await;
                    me.bring_colours(me.told(l)?)
                });
            }
            "figma-frame" => {
                let me = self.clone();
                self.perform(async move {
                    let b = me.engine().figma_picture(&me.kept().text("st-figma")).await;
                    me.model_of(me.told(b)?, "Figma.png").await
                });
            }
            "tokens-from" => {
                let l = self
                    .engine()
                    .see(|r| r.looks_of(at(1)))
                    .hues
                    .into_iter()
                    .filter(|h| !h.name.is_empty())
                    .filter_map(|h| Some((h.name, h.hex?)))
                    .collect();
                self.done(self.bring_colours(l));
            }
            "tokens-take" => self.done(self.paint_colours(self.stage().coming)),
            "tokens-leave" => self.on_stage(|s| s.coming.clear()),
            "assets-in" => {
                let me = self.clone();
                self.perform(async move {
                    let kinds = ["png", "jpg", "jpeg", "webp", "svg", "gif", "ico"];
                    let Some(l) = me.choose_many("png, jpg, webp, svg", &kinds).await else { return Ok(None) };
                    let room = me.room();
                    let out = me.told(me.engine().act(|r| r.bring_assets(&room, &l)))?;
                    me.studio.again.notify_one();
                    Ok(Some(me.t(&format!("Added: {}", out.join(", ")), &format!("أضيفت: {}", out.join("، ")))))
                });
            }
            "part-keep" => {
                let (me, path, name) = (self.clone(), at(1).to_string(), self.kept().text("st-name"));
                self.kept().clean(&["st-name"]);
                self.perform(async move { me.keep_component(path, name).await });
            }
            "part-use" => {
                let k = self.engine().see(|r| r.keepsakes()).into_iter().find(|k| k.id == at(1));
                if let Some(k) = k {
                    tell(self.note_now(Some(("part", k.name, k.html))));
                    self.on_stage(|s| s.part = 0);
                }
            }
            "part-drop" => self.engine().act(|r| r.drop_keepsake(at(1))),
            // ---- the check
            "fault" => self.on_stage(|s| {
                let v = s.view().cloned();
                if let Some((v, p)) = v.and_then(|v| Some((v.clone(), v.items.get(v.faults.get(n())?.at)?.clone()))) {
                    s.let_go();
                    (s.on, s.picked, s.old, s.way) = (v.on.clone(), Some(p), None, 0);
                }
            }),
            "fix" => {
                tell(self.fix_note(n()));
                self.on_stage(|s| s.part = 0);
            }
            "fix-all" => {
                let n = self.stage().view().map_or(0, |v| v.faults.len());
                tell((0..n.min(20)).try_for_each(|i| self.fix_note(i)));
                self.on_stage(|s| s.part = 0);
            }
            // ---- the first plan
            "kind" => {
                let k = n().min(KINDS.len() - 1);
                let slab = self.on_stage(|s| {
                    s.kind = k;
                    s.slab.clone()
                });
                self.on_board(|b| b.plan.iter_mut().filter(|p| p.id == slab).for_each(|p| p.kind = KINDS[k].into()));
            }
            "box-text" => {
                let (t, slab) = (self.kept().text("st-box"), self.stage().slab);
                self.on_board(|b| {
                    b.plan
                        .iter_mut()
                        .filter(|p| p.id == slab)
                        .for_each(|p| p.text = t.trim().chars().take(300).collect())
                });
            }
            // a box can be added and moved without the mouse
            "box-new" => {
                let k = self.stage().kind;
                let id = uuid::Uuid::new_v4().to_string();
                let new = id.clone();
                self.on_board(move |b| {
                    let y = b.plan.iter().map(|p| p.y + p.h).fold(10.0, f64::max).min(PLAN.1 - 90.0) + 10.0;
                    b.plan.push(Piece {
                        id: new,
                        kind: KINDS[k].into(),
                        x: 60.0,
                        y,
                        w: 880.0,
                        h: 80.0,
                        ..Default::default()
                    });
                });
                self.kept().write("st-box", "");
                self.on_stage(|s| s.slab = id);
            }
            "box-pick" => {
                let b = self.engine().see(|r| r.easel(&room));
                self.kept()
                    .write("st-box", &b.plan.iter().find(|p| p.id == at(1)).map_or(String::new(), |p| p.text.clone()));
                self.on_stage(|s| s.slab = at(1).into());
            }
            "box-drop" => {
                let slab = self.on_stage(|s| std::mem::take(&mut s.slab));
                self.on_board(|b| b.plan.retain(|p| p.id != slab));
            }
            "plan-clear" => {
                self.on_board(|b| b.plan.clear());
                self.on_stage(|s| s.slab.clear());
            }
            "wait" => {}
            x => tracing::warn!("no such button of the studio: {x}"),
        }
        self.paint();
    }
    fn done(&self, r: Done) {
        match r {
            Ok(Some(t)) => self.say(t, false),
            Ok(None) => {}
            Err(e) => self.say(e, true),
        }
    }
    fn bring_colours(&self, l: Vec<(String, String)>) -> Done {
        let room = self.room();
        let l = self.engine().see(|r| r.coming_look(&room, &l));
        if l.is_empty() {
            return Err(self.t(
                "No colour there has the name of one here with another value.",
                "ما فيه لون هناك بنفس اسم لون هنا وقيمته مختلفة.",
            ));
        }
        self.on_stage(|s| (s.coming, s.part) = (l, 1));
        Ok(None)
    }
    async fn keep_version(&self) -> Done {
        let (room, page, name) = (self.room(), self.stage().page, self.kept().text("st-name"));
        let name = if name.trim().is_empty() { self.t("A version", "نسخة") } else { name };
        let shots = self.all_three().await?;
        self.told(self.engine().act(|r| r.keep_look(&room, &name, &page, shots)))?;
        self.kept().clean(&["st-name"]);
        Ok(Some(self.t("Kept: its three pictures and the project's files.", "انحفظت: صورها الثلاث وملفات المشروع.")))
    }
    /// The pictures of the version he looks at, or compares with.
    fn load_kept(&self) {
        let me = self.clone();
        self.run().spawn_blocking(move || {
            let s = me.stage();
            let (b, dir) = me.engine().see(|r| (r.easel(&s.room), r.easel_dir(&s.room)));
            for v in b.versions.iter().filter(|v| s.old.as_ref() == Some(&v.id)) {
                for (on, x) in &v.shots {
                    me.take_pixels(&x.file, &dir.join(&x.file), most(on, s.size == 3));
                }
            }
            me.redraw();
        });
        self.compare_now();
    }
}
/// Behind the three dots.
pub fn menu(desk: &Desk) -> Vec<crate::rows::Act> {
    vec![
        act(desk.t("Look at the page again", "افتح الصفحة من جديد"), cmd(&["st", "again"])).icon("back"),
        act(desk.t("Open the page in your browser", "افتح الصفحة في متصفحك"), cmd(&["preview"])).icon("out"),
    ]
}
#[cfg(test)]
mod tests {
    use super::*;
    fn part(path: &str, x: f64, y: f64, w: f64, h: f64) -> Part {
        Part { x, y, w, h, path: path.into(), tag: path.into(), ..Default::default() }
    }
    #[test]
    fn a_press_takes_the_smallest_and_again_the_one_around_it() {
        let v = View {
            items: vec![part("a", 0.0, 0.0, 500.0, 500.0), part("a > b", 10.0, 10.0, 100.0, 50.0)],
            ..Default::default()
        };
        let one = under(&v, 20.0, 20.0, None).unwrap();
        let two = under(&v, 20.0, 20.0, Some(&one)).unwrap();
        assert_eq!(
            (one.path.as_str(), two.path.as_str(), under(&v, 20.0, 20.0, Some(&two)).unwrap().path.as_str()),
            ("a > b", "a", "a > b")
        );
        assert!(under(&v, 600.0, 1.0, None).is_none());
    }
    #[test]
    fn what_he_drew_is_one_path() {
        let l = vec![vec![[1.0, 2.0], [3.0, 8.0]], vec![[9.0, 4.0], [5.0, 5.0]]];
        assert_eq!(path_of(&l), "M1.0 2.0L3.0 8.0M9.0 4.0L5.0 5.0");
        assert_eq!((around(&l), around(&[])), ([1.0, 2.0, 8.0, 6.0], [0.0; 4]));
    }
    #[test]
    fn another_word_when_a_file_changes() {
        let d = std::env::temp_dir().join(format!("batriq-stamp-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.css"), "1").unwrap();
        let a = stamp(&d);
        assert_eq!(a, stamp(&d));
        std::fs::write(d.join("a.css"), "22").unwrap();
        assert_ne!(a, stamp(&d));
        let _ = std::fs::remove_dir_all(d);
    }
}
