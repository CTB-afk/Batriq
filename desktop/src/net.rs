//! The network of a project: all that is on its record, in motion. One thread of its own owns what moves and draws it; the window only shows the last picture.
//! It reads the record and changes nothing in it. When nobody looks, it stands still and costs nothing.
use crate::desk::{Desk, lock};
use crate::pages::net as page;
use batriq_core::net::Net as Data;
use batriq_core::words::now;
use batriq_net::body::{Thing, World};
use batriq_net::film::{self, Act as Play};
use batriq_net::names::{self, Name};
use batriq_net::paint::Painter;
use batriq_net::{Cam, Feed, Form, Pulse};
use batriq_ui::{App, At, Chip, Dab, Net, Stand, Tag};
use serde::{Deserialize, Serialize};
use serde_json::json;
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_micros(16_400);
/// The pictures of the members are made once for this many points.
const FACE: u32 = 132;
/// What came later than this after the last look is not played: it is simply there.
const RECENT: i64 = 30_000;
pub const SPEEDS: [i64; 3] = [1, 5, 20];

/// How he left the map of a project.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Left {
    pub mode: usize,
    /// The kinds he does not want to see.
    pub off: Vec<String>,
    /// Only what stands with this member.
    pub who: String,
    pub hide_done: bool,
    pub list: bool,
    pub chat: bool,
    pub shut: bool,
    /// The point in the middle, and how near.
    pub eye: Option<[f32; 3]>,
    pub places: Vec<(String, f32, f32)>,
}
/// All that the page is made of.
#[derive(Clone, Debug, Default)]
pub struct Stage {
    pub room: String,
    pub left: Left,
    /// What is in the panel, and what was there before it.
    pub on: String,
    pub back: Vec<String>,
    pub lone: bool,
    /// The moment that is shown. None: now.
    pub at: Option<i64>,
    pub playing: bool,
    pub speed: usize,
    pub query: String,
    pub moving: bool,
    pub net: Arc<Data>,
    pub turned: i32,
}
impl Stage {
    /// The time that is looked at.
    pub fn time(&self) -> i64 {
        self.at.unwrap_or(self.net.to)
    }
}
/// What is told of a thing where its name stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Detail {
    pub id: String,
    pub icon: &'static str,
    pub sign: &'static str,
    pub ink: batriq_net::Ink,
    pub tone: batriq_net::Ink,
    pub note: String,
    pub more: String,
}
enum Say {
    Size(f32, f32, f32, bool),
    Feed(Box<Feed>, Vec<Detail>, Vec<Pulse>, Looks),
    /// Another project: nothing of the last one stays.
    Room(Left),
    Down(f32, f32),
    Over(f32, f32, bool),
    Up,
    Away,
    Wheel(f32, f32, f32),
    Twice(f32, f32),
    Ask(f32, f32),
    Zoom(f32),
    Shift(f32, f32),
    Fit,
    Tidy,
    Follow,
    Near(String, f32),
    /// A press on the small map, in parts of it.
    Glance(f32, f32),
    /// The window took the last picture. It is out of sight when it says so.
    Taken(bool),
}
#[derive(Clone, Debug, Default, PartialEq)]
struct Looks {
    here: bool,
    moving: bool,
    words: f32,
    /// How wide what is written under each member is.
    wide: Vec<f32>,
    /// How each member feels, in the order of the map.
    moods: Vec<&'static str>,
}
#[derive(Default)]
pub struct Loom {
    stage: Mutex<Stage>,
    say: Mutex<Option<Sender<Say>>>,
    /// The project and the moment of the last look.
    seen: Mutex<(String, i64)>,
    clock: AtomicBool,
    pub drawn: AtomicU64,
    /// Thousandths of a second for a picture, the last hundred of them.
    pub took: Mutex<Vec<f32>>,
}
type Pixels = SharedPixelBuffer<Rgba8Pixel>;
type Key = (Form, Pose);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Pose {
    Still(&'static str),
    Film(Play, usize),
}
/// A picture and all that stands over it.
struct Shot {
    ground: Pixels,
    chips: Option<Vec<Chip>>,
    spots: Vec<At>,
    stands: Vec<(f32, f32, f32, Key, f32, bool)>,
    films: Vec<(Key, Pixels)>,
    tags: Vec<Tag>,
    flags: [bool; 5],
    mini: (Vec<Dab>, Dab),
    card: Option<(String, String, String, f32, f32)>,
}
thread_local! {
    static FILMS: RefCell<HashMap<Key, Image>> = RefCell::default();
}
pub fn color(i: batriq_net::Ink, dark: bool) -> slint::Color {
    let (r, g, b) = i.rgb(dark);
    slint::Color::from_rgb_u8(r, g, b)
}

// ---- the thread that moves and draws ----
struct Loomer {
    desk: Desk,
    w: World,
    p: Painter,
    details: Vec<Detail>,
    names: Vec<Name>,
    looks: Looks,
    dark: bool,
    z: f32,
    /// Something is asked of it: the names are to be laid again.
    lay: bool,
    laid: Option<Cam>,
    made: HashSet<Key>,
    puts: Vec<(String, f32, f32)>,
    eye: Option<[f32; 3]>,
    ready: bool,
    slow: f32,
    /// The transfer that was under the press.
    caught: Option<String>,
}
impl Loomer {
    fn at(&self, x: f32, y: f32) -> Option<Thing> {
        names::under(&self.w, &self.names, self.looks.words, x, y).or_else(|| self.w.under(x, y))
    }
    fn id(&self, t: Thing) -> String {
        match t {
            Thing::Isle(i) => format!("@{}", self.w.isles.get(i).map_or("", |m| &m.id)),
            Thing::Node(n) => self.w.nodes.get(n).map_or(String::new(), |n| n.id.clone()),
        }
    }
    fn thing(&self, id: &str) -> Option<Thing> {
        match id.strip_prefix('@') {
            Some(m) => self.w.isles.iter().position(|x| x.id == m).map(Thing::Isle),
            None => self.w.nodes.iter().position(|x| x.id == id).map(Thing::Node),
        }
    }
    /// The eye goes where he left it, once it is known how big the page is.
    fn settle(&mut self) {
        if self.w.size.0 < 1.0 || self.w.isles.len() < 2 {
            return;
        }
        if let Some([x, y, by]) = self.eye.take() {
            let c = self.w.near((x, y), by);
            self.w.go(Some(c));
            self.w.eye = c;
        } else {
            // it opens where it stands, and does not fly there from nowhere
            self.w.eye = self.w.want();
        }
        for (id, x, y) in std::mem::take(&mut self.puts) {
            if let Some(m) = id.strip_prefix('@') {
                self.w.put(m, (x, y));
            }
        }
    }
    /// Where he is, for the next time he opens it.
    fn keep(&self) {
        let eye = self.w.moved().then(|| {
            let p = self.w.want().back(self.w.size.0 / 2.0, self.w.size.1 / 2.0 + 12.0);
            [p.0, p.1, self.w.ratio()]
        });
        let places = self.w.places().into_iter().map(|(id, p)| (id, p.0, p.1)).collect();
        let mut s = lock(&self.desk.net.stage);
        (s.left.eye, s.left.places) = (eye, places);
        drop(s);
        self.desk.keep_net();
    }
    fn hear(&mut self, s: Say) {
        self.w.stir = self.w.stir.max(1.0);
        match s {
            Say::Size(w, h, z, dark) => {
                (self.z, self.dark, self.lay) = (z.clamp(0.5, 3.0), dark, true);
                self.w.resize(w, h);
                self.settle();
            }
            Say::Room(left) => {
                let (size, moving) = (self.w.size, self.w.moving);
                self.w = World::default();
                (self.w.size, self.w.moving) = (size, moving);
                (self.puts, self.eye, self.lay) = (left.places, left.eye, true);
                self.names.clear();
                self.details.clear();
            }
            Say::Feed(f, details, pulses, looks) => {
                let first = self.w.isles.is_empty();
                self.w.moving = looks.moving;
                (self.details, self.looks, self.lay) = (details, looks, true);
                self.w.feed(&f);
                if first {
                    self.settle();
                }
                pulses.iter().for_each(|p| self.w.pulse(p));
            }
            Say::Down(x, y) => {
                let on = self.at(x, y);
                self.caught = self.w.train(x, y).map(str::to_string);
                self.w.down(x, y, on);
            }
            Say::Over(x, y, true) => self.w.drag(x, y),
            Say::Over(x, y, false) => {
                let on = self.at(x, y);
                self.w.hover(x, y, on);
            }
            Say::Up => {
                match self.w.up() {
                    Some(on) => {
                        // a train on its way is over whatever it passes
                        let id = self.caught.take();
                        let id = id.unwrap_or_else(|| {
                            on.filter(|t| *t != Thing::Isle(0)).map_or(String::new(), |t| self.id(t))
                        });
                        let me = self.desk.clone();
                        self.desk.with_app(move |_| me.act(&crate::rows::cmd(&["net", "open", &id])));
                    }
                    None => self.keep(),
                }
                self.lay = true;
            }
            Say::Away => self.w.away(),
            Say::Wheel(x, y, by) => self.w.zoom((by * 0.0022).clamp(-0.6, 0.6).exp(), Some((x, y))),
            Say::Twice(x, y) => match self.at(x, y) {
                Some(Thing::Isle(0)) => self.w.go(None),
                Some(t) => self.w.go_near(t, if matches!(t, Thing::Isle(_)) { 1.75 } else { 2.4 }),
                None => self.w.zoom(1.6, Some((x, y))),
            },
            Say::Ask(x, y) => {
                let on = if x < 0.0 { None } else { Some(self.at(x, y).map_or(String::new(), |t| self.id(t))) };
                let me = self.desk.clone();
                self.desk.with_app(move |a| me.net_asked(a, on.as_deref()));
            }
            Say::Zoom(by) => self.w.zoom(by, None),
            Say::Glance(x, y) => {
                let p = self.w.whole().back(x * self.w.size.0, y * self.w.size.1);
                let c = self.w.near(p, self.w.ratio());
                self.w.go(Some(c));
            }
            Say::Shift(x, y) => self.w.shift(x, y),
            Say::Fit => self.w.go(None),
            Say::Tidy => {
                self.w.tidy();
                self.keep();
                self.lay = true;
            }
            Say::Follow => {
                let on = self.w.isles.iter().position(|m| m.busy).or((self.w.isles.len() > 1).then_some(1));
                self.w.go_with(on);
            }
            Say::Near(id, by) => {
                if let Some(t) = self.thing(&id) {
                    self.w.go_near(t, by);
                }
            }
            Say::Taken(_) => self.ready = true,
        }
    }
    fn chips(&self) -> Vec<Chip> {
        let one = |n: &Name| {
            let (q, d) = (&self.w.nodes[n.node], self.details.get(n.node).cloned().unwrap_or_default());
            Chip {
                id: q.id.as_str().into(),
                text: n.text.as_str().into(),
                icon: d.icon.into(),
                sign: if n.small { "" } else { d.sign }.into(),
                ink: color(d.ink, self.dark),
                tone: color(d.tone, self.dark),
                small: n.small,
                picked: self.w.picked == Some(n.node),
                dim: q.faint,
                bad: q.bad,
                said: format!("{} · {}", q.name, d.note).into(),
            }
        };
        self.names.iter().map(one).collect()
    }
    fn shot(&mut self, by: Duration) {
        let t = Instant::now();
        self.w.step(by.as_secs_f32() * 1000.0);
        let want = self.w.want();
        if !self.w.dragging() && self.laid != Some(want) {
            self.lay = true;
        }
        let chips = self.lay.then(|| {
            (self.lay, self.laid) = (false, Some(want));
            self.names = names::lay(&self.w, self.looks.words, &self.looks.wide);
            self.chips()
        });
        // what is only for the eye goes first when this computer cannot follow
        self.w.lite = self.slow > 26.0 || self.w.lite && self.slow > 15.0;
        let (w, h) =
            ((self.w.size.0 * self.z).round().max(1.0) as u32, (self.w.size.1 * self.z).round().max(1.0) as u32);
        let mut ground = Pixels::new(w, h);
        self.p.draw(&self.w, ground.make_mut_bytes(), (w, h), self.z, self.dark);
        let eye = self.w.eye;
        let at = |x: f32, y: f32| At { x, y };
        let spots = self.names.iter().filter_map(|n| {
            let p = eye.at(self.w.nodes.get(n.node)?.at.0, self.w.nodes[n.node].at.1);
            Some(at(p.0 + n.by.0, p.1 + n.by.1))
        });
        let spots = spots.collect();
        let (mut stands, mut films) = (vec![], vec![]);
        let face = self.w.face();
        for i in 0..self.w.isles.len() {
            let q = self.w.pose(i);
            let (p, form) = (eye.at(self.w.isles[i].at.0, self.w.isles[i].at.1), self.w.isles[i].form);
            let mood = self.looks.moods.get(i).copied().unwrap_or("idle");
            // it blinks now and then, each at its own time
            let blinks = self.w.moving && mood != "sleep" && (self.w.clock as u64 + i as u64 * 1370) % 4600 < 130;
            let key =
                (form, q.act.map_or(Pose::Still(if blinks { "blink" } else { mood }), |a| Pose::Film(a, q.frame)));
            if self.made.insert(key) {
                let x = match key.1 {
                    Pose::Still(m) => film::still(form, m, FACE),
                    Pose::Film(a, n) => film::picture(form, a, n, FACE),
                };
                films.extend(x.map(|x| (key, Pixels::clone_from_slice(x.data(), FACE, FACE))));
            }
            stands.push((p.0, p.1, face * q.big, key, q.lean, q.flip));
        }
        let tag = |p: &batriq_net::body::Pack| {
            let c = eye.at(p.spot?.0, p.spot?.1);
            (!p.name.is_empty()).then(|| Tag { text: names::short(&p.name).as_str().into(), x: c.0, y: c.1 })
        };
        let over = |r: &(usize, String, f64)| {
            let c = self.w.nodes.get(r.0).map(|n| eye.at(n.at.0, n.at.1))?;
            Some(Tag { text: r.1.as_str().into(), x: c.0, y: c.1 - 12.0 })
        };
        let tags =
            self.w.notes.iter().filter_map(over).take(4).chain(self.w.packs.iter().filter_map(tag).take(6)).collect();
        let card = self.w.hot.filter(|_| !self.w.dragging()).and_then(|t| {
            let Thing::Node(n) = t else { return None };
            if self.w.picked == Some(n) {
                return None;
            }
            let (q, d, p) =
                (self.w.nodes.get(n)?, self.details.get(n)?, eye.at(self.w.nodes[n].at.0, self.w.nodes[n].at.1));
            Some((q.name.clone(), d.note.clone(), d.more.clone(), p.0, p.1))
        });
        let w = &self.w;
        let mini = if w.moved() && w.ratio() > 1.3 {
            // parts of what is in sight when all of it is
            let (all, (sw, sh)) = (w.whole(), w.size);
            let part = |p: (f32, f32)| (p.0 / sw, p.1 / sh);
            let dab = |m: &batriq_net::body::Isle| {
                let (p, k) = (part(all.at(m.at.0, m.at.1)), 1.7 * all.k);
                Dab {
                    x: p.0,
                    y: p.1,
                    w: (m.r.0 * k / sw).max(0.08),
                    h: (m.r.1 * k / sh).max(0.1),
                    ink: color(batriq_net::Ink::of(m.form), self.dark),
                }
            };
            let (a, b) = (eye.back(0.0, 0.0), eye.back(sw, sh));
            let (a, b) = (part(all.at(a.0, a.1)), part(all.at(b.0, b.1)));
            (
                w.isles.iter().map(dab).collect(),
                Dab { x: a.0, y: a.1, w: b.0 - a.0, h: b.1 - a.1, ink: Default::default() },
            )
        } else {
            Default::default()
        };
        let flags = [w.moved(), w.arranged, w.hot.is_some(), w.dragging(), w.follows()];
        let took = t.elapsed().as_secs_f32() * 1000.0;
        self.slow = self.slow * 0.9 + took * 0.1;
        self.desk.net.drawn.fetch_add(1, Relaxed);
        {
            let mut l = lock(&self.desk.net.took);
            if l.len() >= 100 {
                l.remove(0);
            }
            l.push(took);
        }
        self.ready = false;
        let (me, s) = (self.desk.clone(), Shot { ground, chips, spots, stands, films, tags, flags, mini, card });
        self.desk.with_app(move |a| me.net_shown(a, s));
    }
    fn run(mut self, asked: &Receiver<Say>) {
        let mut last = Instant::now();
        let mut out = false;
        loop {
            let goes = self.looks.here
                && !out
                && self.w.stir > 0.0
                && self.w.size.0 > 120.0
                && self.w.size.1 > 120.0
                && !self.w.isles.is_empty();
            let frame = if self.w.calm() { FRAME * 2 } else { FRAME };
            let first = if goes && self.ready {
                match asked.recv_timeout(frame.saturating_sub(last.elapsed())) {
                    Ok(s) => Some(s),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(_) => return,
                }
            } else {
                let Ok(s) = asked.recv() else { return };
                if !goes {
                    last = Instant::now().checked_sub(FRAME).unwrap_or(last);
                }
                Some(s)
            };
            for s in first.into_iter().chain(asked.try_iter().collect::<Vec<_>>()) {
                match s {
                    Say::Taken(gone) => {
                        self.ready = true;
                        out = gone;
                    }
                    s => {
                        out = false;
                        self.hear(s);
                    }
                }
            }
            if self.ready
                && self.looks.here
                && !out
                && self.w.stir > 0.0
                && last.elapsed() >= if self.w.calm() { FRAME * 2 } else { FRAME }
                && self.w.size.0 > 1.0
                && !self.w.isles.is_empty()
            {
                let by = last.elapsed();
                last = Instant::now();
                self.shot(by);
            }
        }
    }
}

// ---- on the window's own thread ----
impl Desk {
    fn net_shown(&self, a: &App, s: Shot) {
        let g = a.global::<Net>();
        let gone = a.window().is_minimized() || !a.window().is_visible();
        g.set_ground(Image::from_rgba8_premultiplied(s.ground));
        if let Some(l) = s.chips {
            // there is a place for every name before the names are there
            set(g.get_spots(), s.spots, |m| g.set_spots(m));
            set(g.get_chips(), l, |m| g.set_chips(m));
        } else {
            set(g.get_spots(), s.spots, |m| g.set_spots(m));
        }
        FILMS.with_borrow_mut(|f| {
            for (k, p) in s.films {
                f.insert(k, Image::from_rgba8_premultiplied(p));
            }
            let one = |x: &(f32, f32, f32, Key, f32, bool)| Stand {
                x: x.0,
                y: x.1,
                dim: x.2,
                picture: f.get(&x.3).cloned().unwrap_or_default(),
                lean: x.4,
                flip: x.5,
            };
            set(g.get_stands(), s.stands.iter().map(one).collect(), |m| g.set_stands(m));
        });
        set(g.get_tags(), s.tags, |m| g.set_tags(m));
        g.set_moved(s.flags[0]);
        set(g.get_mini(), s.mini.0, |m| g.set_mini(m));
        g.set_window(s.mini.1);
        g.set_arranged(s.flags[1]);
        g.set_hot(s.flags[2]);
        g.set_held(s.flags[3]);
        g.set_follows(s.flags[4]);
        g.set_card(s.card.is_some());
        if let Some((name, note, more, x, y)) = s.card {
            g.set_card_name(name.into());
            g.set_card_note(note.into());
            g.set_card_more(more.into());
            g.set_card_x(x);
            g.set_card_y(y);
        }
        self.tell(Say::Taken(gone));
    }
    fn tell(&self, s: Say) {
        if let Some(t) = lock(&self.net.say).as_ref() {
            let _ = t.send(s);
        }
    }
    /// What the page is made of now.
    pub fn net_stage(&self) -> Stage {
        let mut s = lock(&self.net.stage);
        let room = s.room.clone();
        let made = self.engine().see(|r| r.get(&room).map(|x| batriq_core::net::net(x, None, now())));
        s.net = Arc::new(made.unwrap_or_default());
        s.clone()
    }
    fn at_net(&self) -> bool {
        self.ui().path.first().is_some_and(|p| p == "net")
    }
    pub fn enter_net(&self) {
        let room = self.room();
        let fresh = lock(&self.net.stage).room != room;
        if lock(&self.net.say).is_none() {
            let (t, r) = channel();
            let me = Loomer {
                desk: self.clone(),
                w: World::default(),
                p: Painter::default(),
                details: vec![],
                names: vec![],
                looks: Looks { words: 1.0, ..Looks::default() },
                dark: true,
                z: 1.0,
                lay: true,
                laid: None,
                made: HashSet::new(),
                puts: vec![],
                eye: None,
                ready: true,
                slow: 0.0,
                caught: None,
            };
            if let Err(e) = std::thread::Builder::new().name("network".into()).spawn(move || me.run(&r)) {
                tracing::error!("the network cannot be drawn: {e}");
            }
            *lock(&self.net.say) = Some(t);
            let me = self.clone();
            self.with_app(move |a| me.listen_net(a));
        }
        if fresh {
            let left: Left = serde_json::from_value(self.prefs.get(&format!("net-{room}"))).unwrap_or_default();
            self.tell(Say::Room(left.clone()));
            *lock(&self.net.stage) = Stage { room: room.clone(), left, ..Stage::default() };
        }
        // what happened while he was elsewhere is there, and is not played before him
        *lock(&self.net.seen) = (String::new(), 0);
        let motion = self.prefs.text("motion") != "none" && self.prefs.on("net-motion", true);
        lock(&self.net.stage).moving = motion;
        if !self.net.clock.swap(true, Relaxed) {
            self.run().spawn(self.clone().tick_net());
        }
    }
    /// While he is there: the clock goes on, or the recording does.
    async fn tick_net(self) {
        let mut n = 0u32;
        while self.at_net() {
            tokio::time::sleep(Duration::from_millis(125)).await;
            n += 1;
            let playing = {
                let mut s = lock(&self.net.stage);
                if s.playing {
                    let long = s.net.long().max(1);
                    let from = (f64::from(s.net.place(s.time())) * long as f64) as i64;
                    let to = from + 125 * SPEEDS[s.speed];
                    // a silence is passed over as it is on the bar
                    let at = s.net.moment(to as f32 / long as f32).max(s.time() + 1);
                    if to >= long || at >= s.net.to {
                        (s.playing, s.at) = (false, None);
                    } else {
                        s.at = Some(at);
                    }
                }
                s.playing
            };
            if playing || n.is_multiple_of(8) && lock(&self.net.stage).net.live {
                self.paint();
            }
        }
        self.net.clock.store(false, Relaxed);
        // it stands still as long as nobody looks
        self.tell(Say::Feed(Box::default(), vec![], vec![], Looks { words: 1.0, ..Looks::default() }));
        *lock(&self.net.stage) = Stage::default();
    }
    fn keep_net(&self) {
        let (room, left) = {
            let s = lock(&self.net.stage);
            (s.room.clone(), s.left.clone())
        };
        if !room.is_empty() {
            self.prefs.set(&format!("net-{room}"), json!(left));
        }
    }
    /// Hands what there is to the thread that draws it, with what happened since the last look.
    pub fn feed_net(&self, f: page::Fed) {
        let s = lock(&self.net.stage).clone();
        let t = f.at;
        let pulses = {
            let mut seen = lock(&self.net.seen);
            let was = std::mem::replace(&mut *seen, (s.room.clone(), t));
            let step = if s.playing { 60_000 } else { RECENT };
            if was.0 == s.room && t > was.1 && t - was.1 < step {
                page::pulses(self.lang(), &f.net, was.1, t)
            } else {
                vec![]
            }
        };
        let words = match self.prefs.text("size").as_str() {
            "small" => 0.92,
            "large" => 1.12,
            "largest" => 1.25,
            _ => 1.0,
        };
        let looks = Looks { here: !s.left.list, moving: s.moving, words, wide: f.wide, moods: f.moods };
        self.tell(Say::Feed(Box::new(f.feed), f.details, pulses, looks));
    }
    fn net_asked(&self, a: &App, on: Option<&str>) {
        let id = on.map_or_else(|| lock(&self.net.stage).on.clone(), String::from);
        let l = self.ctx(|c| page::can(c, &id));
        let g = a.global::<Net>();
        if !l.is_empty() {
            g.set_acts(crate::rows::acts(&l));
            g.set_asked(g.get_asked() + 1);
        }
    }
    fn listen_net(&self, a: &App) {
        let g = a.global::<Net>();
        let (me, w) = (self.clone(), a.as_weak());
        g.on_size(move |x, y, dark| {
            let z = w.upgrade().map_or(1.0, |a| a.window().scale_factor());
            me.tell(Say::Size(x, y, z, dark));
        });
        macro_rules! pass {
            ($on:ident, $($a:ident),* => $s:expr) => {{
                let me = self.clone();
                g.$on(move |$($a),*| me.tell($s));
            }};
        }
        pass!(on_down, x, y => Say::Down(x, y));
        pass!(on_over, x, y, d => Say::Over(x, y, d));
        pass!(on_up, => Say::Up);
        pass!(on_away, => Say::Away);
        pass!(on_wheel, x, y, d => Say::Wheel(x, y, d));
        pass!(on_twice, x, y => Say::Twice(x, y));
        pass!(on_glance, x, y => Say::Glance(x, y));
        pass!(on_ask, x, y => Say::Ask(x, y));
        let me = self.clone();
        g.on_scrub(move |p| {
            {
                let mut s = lock(&me.net.stage);
                s.playing = false;
                s.at = (p < 0.998).then(|| s.net.moment(p));
            }
            *lock(&me.net.seen) = (String::new(), 0);
            me.paint();
        });
        let me = self.clone();
        g.on_find(move |t| {
            lock(&me.net.stage).query = t.into();
            me.paint();
        });
        let (me, w) = (self.clone(), a.as_weak());
        g.on_first(move || {
            let g = w.upgrade();
            if let Some(f) = g.and_then(|a| a.global::<Net>().get_found().row_data(0)) {
                me.act(&crate::rows::cmd(&["net", "near", &f.id]));
            }
        });
        let me = self.clone();
        g.on_key(move |k| {
            match k.as_str() {
                "left" => me.tell(Say::Shift(60.0, 0.0)),
                "right" => me.tell(Say::Shift(-60.0, 0.0)),
                "up" => me.tell(Say::Shift(0.0, 60.0)),
                "down" => me.tell(Say::Shift(0.0, -60.0)),
                "+" | "=" => me.tell(Say::Zoom(1.3)),
                "-" => me.tell(Say::Zoom(1.0 / 1.3)),
                "0" => me.tell(Say::Fit),
                "next" | "before" => me.net_next(k == "next"),
                "near" => {
                    let on = lock(&me.net.stage).on.clone();
                    me.tell(Say::Near(on, 1.9));
                }
                _ => return false,
            }
            true
        });
    }
    /// From one thing that has a name to the next, for whoever has no mouse.
    fn net_next(&self, on: bool) {
        let l = self.ctx(|c| page::order(&c.net));
        if l.is_empty() {
            return;
        }
        let now = lock(&self.net.stage).on.clone();
        let i = l.iter().position(|x| *x == now);
        let to = match (i, on) {
            (None, _) => 0,
            (Some(i), true) => (i + 1) % l.len(),
            (Some(i), false) => (i + l.len() - 1) % l.len(),
        };
        self.act(&crate::rows::cmd(&["net", "near", &l[to]]));
    }
    /// A press on the page of the network.
    pub fn on_net(&self, p: &[String]) {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        let mut s = lock(&self.net.stage);
        let open = |s: &mut Stage, id: &str| {
            if s.on != id {
                if !s.on.is_empty() && !id.is_empty() {
                    let was = std::mem::take(&mut s.on);
                    s.back.push(was);
                } else if id.is_empty() {
                    s.back.clear();
                }
                (s.on, s.lone) = (id.into(), s.lone && !id.is_empty());
                s.turned += 1;
            }
        };
        let mut then: Vec<Say> = vec![];
        let mut keep = true;
        match at(0) {
            "mode" => {
                s.left.mode = at(1).parse().unwrap_or(0).min(6);
                s.left.shut = false;
                open(&mut s, "");
            }
            "kind" => match s.left.off.iter().position(|k| k == at(1)) {
                Some(i) => {
                    s.left.off.remove(i);
                }
                None => s.left.off.push(at(1).into()),
            },
            "who" => s.left.who = if s.left.who == at(1) { String::new() } else { at(1).into() },
            "clear" => {
                s.query.clear();
                s.left.off.clear();
                s.left.who.clear();
                (s.left.hide_done, s.left.mode) = (false, 0);
            }
            "hide" => s.left.hide_done = !s.left.hide_done,
            "list" => s.left.list = at(1) == "on",
            "chat" => s.left.chat = !s.left.chat,
            "open" => open(&mut s, at(1)),
            "near" => {
                open(&mut s, at(1));
                s.query.clear();
                then.push(Say::Near(at(1).into(), 1.9));
            }
            "back" => {
                s.on = s.back.pop().unwrap_or_default();
                s.turned += 1;
            }
            "shut" => {
                if s.on.is_empty() {
                    s.left.shut = true;
                }
                open(&mut s, "");
            }
            "panel" => s.left.shut = false,
            "lone" => {
                if !at(1).is_empty() {
                    open(&mut s, at(1));
                }
                s.lone = !s.lone;
            }
            "esc" => {
                if s.lone {
                    s.lone = false;
                } else {
                    open(&mut s, "");
                }
            }
            "play" => {
                keep = false;
                if s.playing {
                    s.playing = false;
                } else if s.at.is_none() && s.net.live {
                    // what goes on is held as it is now. Only the picture: their work goes on
                    s.at = Some(s.net.to);
                } else {
                    if s.at.is_none() {
                        s.at = Some(s.net.from);
                    }
                    s.playing = true;
                }
            }
            "speed" => s.speed = (s.speed + 1) % SPEEDS.len(),
            "live" => (s.at, s.playing) = (None, false),
            "stall" => {
                if let Some(e) = page::stall(&s.net) {
                    s.at = Some(e.0);
                    s.playing = false;
                    open(&mut s, &e.1);
                    then.push(Say::Near(e.1, 1.6));
                }
            }
            "knot" => {
                if let Some(e) = at(1).parse::<usize>().ok().and_then(|i| s.net.events.get(i).cloned()) {
                    s.at = Some(e.at);
                    s.playing = false;
                    let id = e.moved.map(|m| s.net.moves[m].id.clone()).or(e.item.map(|i| s.net.items[i].id.clone()));
                    if let Some(id) = id {
                        open(&mut s, &id);
                    }
                }
            }
            // to the moment in which this one went as it did
            "moment" => {
                if let Some(i) = s.net.find(at(1)) {
                    s.at = Some(s.net.items[i].since(s.net.to));
                    s.playing = false;
                    open(&mut s, at(1));
                    then.push(Say::Near(at(1).into(), 1.6));
                }
            }
            "motion" => {
                s.moving = !s.moving;
                self.prefs.set("net-motion", json!(s.moving));
            }
            "fit" => then.push(Say::Fit),
            "tidy" => then.push(Say::Tidy),
            "follow" => then.push(Say::Follow),
            "zoom" => then.push(Say::Zoom(if at(1) == "in" { 1.35 } else { 1.0 / 1.35 })),
            _ => {}
        }
        drop(s);
        if ["live", "stall", "knot", "moment", "play"].contains(&at(0)) {
            *lock(&self.net.seen) = (String::new(), 0);
        }
        then.into_iter().for_each(|x| self.tell(x));
        match at(0) {
            "file" => {
                self.goto("code");
                let order = ["open-at".to_string(), at(1).to_string(), at(2).to_string(), "0".to_string()];
                self.with_app(move |_| crate::code::act(&order));
            }
            "talk" => {
                self.ui().at_message = Some(at(1).into()).filter(|m: &String| !m.is_empty());
                self.goto("room");
            }
            "forget" => {
                let (me, e, id) = (self.clone(), self.engine().clone(), self.ui().room.clone());
                self.perform(async move {
                    me.told(e.act(|r| r.forget_moves(&id)))?;
                    Ok(Some(crate::say!(me.lang(), "The record of transfers was cleared", "انمسح سجل الحركة")))
                });
            }
            "off" => {
                self.prefs.set("network", json!(false));
                self.dressed();
                self.goto("room");
            }
            _ if keep => self.keep_net(),
            _ => {}
        }
    }
    /// From a thing in the talk, or the button there, to its place on the map.
    pub fn show_in_net(&self, id: &str) {
        self.goto("net");
        if !id.is_empty() {
            self.on_net(&["near".to_string(), id.to_string()]);
        }
    }
}
/// Puts new values in the places of the old ones: the window draws only what is different.
fn set<T: Clone + PartialEq + 'static>(old: ModelRc<T>, new: Vec<T>, put: impl FnOnce(ModelRc<T>)) {
    if let Some(v) = old.as_any().downcast_ref::<VecModel<T>>() {
        for (i, x) in new.iter().enumerate() {
            match v.row_data(i) {
                Some(o) if o == *x => {}
                Some(_) => v.set_row_data(i, x.clone()),
                None => v.push(x.clone()),
            }
        }
        while v.row_count() > new.len() {
            v.remove(v.row_count() - 1);
        }
        return;
    }
    put(ModelRc::from(Rc::new(VecModel::from(new))));
}
