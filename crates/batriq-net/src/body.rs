//! Weights, springs, blows, and what goes along the threads.
use crate::film::Act;
use crate::{Cam, Feed, Form, Ink, Mark, NodeIn, Pulse};
use std::collections::{HashMap, HashSet};

pub type P = (f32, f32);
pub const HUB: P = (800.0, 455.0);
/// The part of the map that is in sight when all of it is.
const WIDE: P = (1560.0, 925.0);
const TURN: f32 = std::f32::consts::TAU;
/// So many are drawn for each member when all of him is in sight. Coming nearer shows more.
const DRAWN: f32 = 420.0;
/// He is thrown no faster than this.
const FAST: f32 = 45.0;
/// How long a train takes from a member to the middle, or from there to a member.
const TRIP: f32 = 1150.0;
/// How long the arrow of a journey stands there with the motion off.
const STAND: f32 = 2600.0;

fn hypot(p: P) -> f32 {
    p.0.hypot(p.1)
}
fn less(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}
fn on(a: P, b: P, t: f32) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}
pub type Bend = [P; 4];
/// A point of a bent line.
pub fn bent(s: &Bend, t: f32) -> P {
    let u = 1.0 - t;
    let q = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
    (q(s[0].0, s[1].0, s[2].0, s[3].0), q(s[0].1, s[1].1, s[2].1, s[3].1))
}

#[derive(Debug, Clone, Default)]
pub struct Isle {
    pub id: String,
    pub form: Form,
    pub busy: bool,
    pub looks: bool,
    pub at: P,
    pub r: P,
    /// Where he stands, and where he stood before he was moved by hand.
    pole: P,
    first: P,
    v: P,
    /// He was thrown, and still goes on.
    thrown: P,
    pub sway: f32,
    sway_v: f32,
    phase: f32,
    grab: Option<P>,
    held: f64,
    met: f64,
    act: Option<(Act, f64, f64)>,
    dizzy: f64,
    flew: bool,
    does: Option<(Act, f64, f64)>,
    pub lean: f32,
    pub big: f32,
    shot: Option<(Act, f64)>,
    left: bool,
    /// What stands with him.
    pub own: Vec<usize>,
}
#[derive(Debug, Clone, Default)]
pub struct Node {
    pub id: String,
    pub isle: usize,
    pub mark: Mark,
    pub ink: Ink,
    pub name: String,
    pub shown: bool,
    pub proven: bool,
    pub bad: bool,
    pub faint: bool,
    pub rank: u8,
    pub main: bool,
    pub ties: Vec<usize>,
    pub at: P,
    /// Its place from its member, and where it was put first.
    pub off: P,
    first: P,
    v: P,
    aim: P,
    phase: f32,
    loose: f32,
    grab: Option<P>,
    /// How many of his are before it: the last ones wait until he comes nearer.
    pub turn: usize,
    /// The place it was given among its own kind.
    slot: usize,
    /// It is on its way out of its member, and is not there yet.
    pub hidden: bool,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub a: usize,
    pub b: usize,
    rest: f32,
}
#[derive(Debug, Clone)]
enum Seg {
    Lane(usize, bool),
    Line(usize, usize),
    /// A thing goes to the middle, and from there to a member.
    In(usize),
    Out(usize),
}
#[derive(Debug, Clone)]
enum End {
    Nudge(usize),
    Beat,
    Arrive(usize),
    Kick(usize, usize),
}
#[derive(Debug, Clone)]
pub struct Pack {
    seg: Seg,
    pub ink: Ink,
    born: f64,
    ms: f32,
    pub r: f32,
    /// What goes from one to another has a name, and is drawn as a train.
    pub name: String,
    pub id: String,
    pub of: Mark,
    pub line: bool,
    glow: f32,
    /// With the motion off: an arrow that stands on the way for a moment, in place of the train.
    pub still: bool,
    end: Option<End>,
    pub spot: Option<P>,
}
#[derive(Debug, Clone)]
pub struct Ring {
    pub node: usize,
    pub ink: Ink,
    pub at: f64,
}
#[derive(Debug, Clone)]
pub struct Spark {
    pub at: P,
    v: P,
    pub ink: Ink,
    pub born: f64,
    pub life: f32,
    pub r: f32,
}
#[derive(Debug, Clone, Copy)]
pub struct Blast {
    pub at: P,
    pub born: f64,
    pub hard: f32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Thing {
    Isle(usize),
    Node(usize),
}
/// What is seen of a member now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Nothing special: he is as his work has him.
    pub act: Option<Act>,
    pub frame: usize,
    pub lean: f32,
    pub big: f32,
    pub flip: bool,
}
struct Drag {
    what: Option<Thing>,
    from: P,
    /// Where on the thing it was taken.
    by: P,
    cam: Cam,
    moved: bool,
    /// The names were what was pressed, and where they stand is not where the thing is.
    last: P,
}

pub struct World {
    pub isles: Vec<Isle>,
    pub nodes: Vec<Node>,
    pub lines: Vec<Line>,
    pub waits: Vec<(usize, usize)>,
    pub way: Option<(usize, usize, usize)>,
    pub rays: (usize, usize),
    pub picked: Option<usize>,
    pub lone: Option<Vec<usize>>,
    /// Nothing moves by itself when this is off: it all stands in its place.
    pub moving: bool,
    /// There is too much for this computer: what is only for the eye goes first.
    pub lite: bool,
    pub clock: f64,
    pub packs: Vec<Pack>,
    pub rings: Vec<Ring>,
    pub sparks: Vec<Spark>,
    /// What stands over a thing for a moment: which one, the words, and since when.
    pub notes: Vec<(usize, String, f64)>,
    pub blast: Option<Blast>,
    pub beat: f32,
    pub eye: Cam,
    goal: Option<Cam>,
    /// It goes with one member.
    follow: Option<usize>,
    pub size: P,
    mouse: Option<P>,
    pub hot: Option<Thing>,
    next: Option<(Thing, f64)>,
    pub dim: f32,
    pub deep: f32,
    drag: Option<Drag>,
    /// He put things in places of his own.
    pub arranged: bool,
    seed: u32,
    /// How far things went in the last step: when it is nothing, nothing is drawn again.
    pub stir: f32,
}
impl Default for World {
    fn default() -> World {
        World {
            isles: vec![],
            nodes: vec![],
            lines: vec![],
            waits: vec![],
            way: None,
            rays: (0, 0),
            picked: None,
            lone: None,
            moving: true,
            lite: false,
            clock: 0.0,
            packs: vec![],
            rings: vec![],
            sparks: vec![],
            notes: vec![],
            blast: None,
            beat: 0.0,
            eye: Cam::default(),
            goal: None,
            follow: None,
            size: (0.0, 0.0),
            mouse: None,
            hot: None,
            next: None,
            dim: 0.0,
            deep: 0.84,
            drag: None,
            arranged: false,
            seed: 0x9e37_79b9,
            stir: 1.0,
        }
    }
}
/// Where the members stand, by how many they are. The middle is Batriq's.
fn poles(n: usize) -> Vec<(P, P)> {
    match n {
        0 => vec![],
        1 => vec![((985.0, 440.0), (470.0, 350.0))],
        2 => vec![((1190.0, 455.0), (330.0, 330.0)), ((410.0, 455.0), (330.0, 330.0))],
        3 => {
            vec![((1170.0, 270.0), (325.0, 205.0)), ((430.0, 270.0), (325.0, 205.0)), ((800.0, 745.0), (360.0, 185.0))]
        }
        n => {
            let r = (1500.0 / n as f32).clamp(120.0, 270.0);
            let one = |i: usize| {
                let a = -0.6 + i as f32 / n as f32 * TURN;
                ((HUB.0 + a.cos() * 610.0, HUB.1 + a.sin() * 345.0), (r, r * 0.62))
            };
            (0..n).map(one).collect()
        }
    }
}
fn golden(i: usize) -> f32 {
    i as f32 * 2.399_963
}
/// How finely the ground of a member is counted, and which part of it a place is in.
const CELLS: usize = 14;
fn cell(p: P) -> usize {
    let one = |v: f32| (((v + 1.15) / 2.3 * CELLS as f32).max(0.0) as usize).min(CELLS - 1);
    one(p.1) * CELLS + one(p.0)
}

impl World {
    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16_777_216.0
    }
    /// What there is now. A thing that was here before stays where it is, and goes to its new place by itself.
    pub fn feed(&mut self, f: &Feed) {
        if f.isles.is_empty() {
            return;
        }
        let was: Vec<String> = self.isles.iter().map(|i| i.id.clone()).collect();
        let same = was.len() == f.isles.len() && was.iter().zip(&f.isles).all(|(a, b)| *a == b.id);
        if !same {
            let l = poles(f.isles.len().saturating_sub(1));
            self.isles = (f.isles.iter().enumerate())
                .map(|(n, i)| {
                    let alone = if f.isles.len() == 2 { (300.0, 440.0) } else { HUB };
                    let (at, r) = if n == 0 { (alone, (60.0, 74.0)) } else { l[n - 1] };
                    Isle {
                        id: i.id.clone(),
                        form: i.form,
                        at,
                        r,
                        pole: at,
                        first: at,
                        phase: at.0 * 0.7,
                        met: -999.0,
                        big: 1.0,
                        ..Isle::default()
                    }
                })
                .collect();
            self.packs.clear();
            self.rings.clear();
            self.drag = None;
            self.follow = None;
        }
        for (a, b) in self.isles.iter_mut().zip(&f.isles) {
            (a.busy, a.looks, a.form) = (b.busy, b.looks, b.form);
            a.own.clear();
        }
        let old = std::mem::take(&mut self.nodes);
        let place: HashMap<&str, usize> = old.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
        let mut mains = vec![0; self.isles.len()];
        let mut crowd = vec![vec![0u16; CELLS * CELLS]; self.isles.len()];
        let mut frees = vec![0; self.isles.len()];
        // the slots that are taken stay so, however the rest changes
        for (n, i) in f.nodes.iter().filter_map(|n| Some((n, *place.get(n.id.as_str())?))) {
            let slot = old[i].slot + 1;
            if old[i].isle == n.isle && old[i].main == n.main && same {
                let r = self.isles[n.isle].r;
                crowd[n.isle][cell((old[i].first.0 / r.0, old[i].first.1 / r.1))] += 1;
                let of = if n.main { &mut mains } else { &mut frees };
                of[n.isle] = slot.max(of[n.isle]);
            }
        }
        for (at, n) in f.nodes.iter().enumerate() {
            let isle = n.isle.min(self.isles.len().saturating_sub(1));
            let before = place.get(n.id.as_str()).map(|i| &old[*i]).filter(|_| same);
            let stays = before.filter(|b| b.isle == isle && b.main == n.main);
            let (off, slot) = match stays {
                Some(b) => (b.first, b.slot),
                None => {
                    let l = self.slot(n, isle, at, &mut mains, &mut frees, &crowd);
                    let r = self.isles[isle].r;
                    crowd[isle][cell((l.0.0 / r.0, l.0.1 / r.1))] += 1;
                    l
                }
            };
            let c = self.isles[isle].at;
            let mut x = before.cloned().unwrap_or_else(|| Node {
                at: (c.0 + off.0, c.1 + off.1),
                phase: (off.0 * 7.3 + off.1 * 3.1).rem_euclid(TURN),
                loose: 0.5 + (off.0 * 13.0 + off.1 * 7.0).rem_euclid(10.0) / 14.0,
                ..Node::default()
            });
            if stays.is_none() {
                x.off = off;
            }
            if let Some(p) = n.put {
                (x.off, self.arranged) = (p, true);
            }
            (x.first, x.slot, x.isle) = (off, slot, isle);
            x.id.clone_from(&n.id);
            x.name.clone_from(&n.name);
            x.ties = n.ties.iter().copied().filter(|t| *t != at && *t < f.nodes.len()).collect();
            (x.mark, x.ink, x.shown, x.proven) = (n.mark, n.ink, n.shown, n.proven);
            (x.bad, x.faint, x.rank, x.main) = (n.bad, n.faint, n.rank, n.main);
            self.nodes.push(x);
        }
        // the latest are seen first, after those that have a place of their own
        let mut l: Vec<usize> = (0..self.nodes.len()).collect();
        l.sort_by_key(|i| (std::cmp::Reverse(self.nodes[*i].rank), !self.nodes[*i].main, std::cmp::Reverse(*i)));
        let mut turns = vec![0; self.isles.len()];
        for i in l {
            let n = &mut self.nodes[i];
            n.turn = turns[n.isle];
            turns[n.isle] += usize::from(n.shown);
            self.isles[n.isle].own.push(i);
        }
        self.lines.clear();
        for i in 0..self.nodes.len() {
            for t in self.nodes[i].ties.clone() {
                let (a, b) = (&self.nodes[i], &self.nodes[t]);
                // from one member to another it goes through the middle, and is drawn when it is asked for
                if a.isle == b.isle {
                    self.lines.push(Line { a: i, b: t, rest: hypot(less(a.off, b.off)).max(1.0) });
                }
            }
        }
        let now: HashMap<&str, usize> = f.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
        let to = |i: usize| old.get(i).and_then(|n| now.get(n.id.as_str())).copied();
        self.packs.retain_mut(|p| {
            let seg = match &p.seg {
                Seg::Line(a, b) => to(*a).zip(to(*b)).map(|(a, b)| Seg::Line(a, b)),
                Seg::In(n) => to(*n).map(Seg::In),
                x => Some(x.clone()),
            };
            let end = match &p.end {
                Some(End::Kick(a, b)) => to(*a).zip(to(*b)).map(|(a, b)| End::Kick(a, b)),
                x => x.clone(),
            };
            p.end = end;
            seg.map(|s| p.seg = s).is_some()
        });
        self.rings.retain_mut(|r| to(r.node).map(|n| r.node = n).is_some());
        self.notes.retain_mut(|r| to(r.0).map(|n| r.0 = n).is_some());
        let move_to = |t: Thing| match t {
            Thing::Node(n) => to(n).map(Thing::Node),
            x => same.then_some(x),
        };
        self.hot = self.hot.and_then(move_to);
        self.next = self.next.and_then(|(t, at)| Some((move_to(t)?, at)));
        if let Some(d) = &mut self.drag
            && let Some(t) = d.what
        {
            match move_to(t) {
                Some(t) => d.what = Some(t),
                None => self.drag = None,
            }
        }
        self.waits.clone_from(&f.waits);
        (self.way, self.rays, self.picked) = (f.way, f.rays, f.picked);
        self.lone.clone_from(&f.lone);
        self.stir = 1.0;
    }
    /// A place for something new: the main ones around their member, the others around what they are tied to.
    fn slot(
        &self,
        n: &NodeIn,
        isle: usize,
        at: usize,
        mains: &mut [usize],
        frees: &mut [usize],
        crowd: &[Vec<u16>],
    ) -> (P, usize) {
        let r = self.isles.get(isle).map_or((300.0, 200.0), |i| i.r);
        if isle == 0 {
            let k = if n.main { &mut mains[0] } else { &mut frees[0] };
            *k += 1;
            let (a, q) = (golden(*k) - 1.2, 108.0 + 26.0 * ((*k * 7) % 3) as f32);
            return ((a.cos() * q * 1.15, a.sin() * q), *k - 1);
        }
        if n.main {
            let k = mains[isle];
            mains[isle] += 1;
            let (a, q) = (golden(k) + 0.5 + isle as f32, 0.56 + 0.34 * ((k as f32 * 0.618).fract()));
            return ((a.cos() * r.0 * q, a.sin() * r.1 * q), k);
        }
        let k = frees[isle];
        frees[isle] += 1;
        let ties: Vec<P> = (n.ties.iter().copied().filter(|t| *t < at))
            .filter_map(|t| self.nodes.get(t))
            .filter(|p| p.isle == isle)
            .take(4)
            .map(|p| (p.first.0 / r.0, p.first.1 / r.1))
            .collect();
        // a few places are looked at, the same ones each time: it takes one that is close to its own, with room around it
        let ground = &crowd[isle];
        let mean = 1.0 + ground.iter().map(|c| f32::from(*c)).sum::<f32>() / (CELLS * CELLS) as f32;
        let mut best = (f32::MAX, (0.0, 0.0));
        for c in 0..22 {
            let one = (k * 22 + c) as f32;
            let (u, v) = ((0.5 + one * 0.754_877_7).fract(), (0.5 + one * 0.569_840_3).fract());
            let q = if (k + c).is_multiple_of(9) { 0.98 + v * 0.14 } else { (0.05 + 0.88 * v).sqrt() };
            let p = (u * TURN).sin_cos();
            let p = (p.1 * q, p.0 * q);
            let far = ties.iter().map(|t| (hypot(less(*t, p)) - 0.16).abs()).sum::<f32>() / ties.len().max(1) as f32;
            let cost = far + 0.62 * f32::from(ground[cell(p)]) / mean;
            if cost < best.0 {
                best = (cost, p);
            }
        }
        ((best.1.0 * r.0, best.1.1 * r.1), k)
    }

    // ---- what happened ----
    fn send(&mut self, seg: Seg, ink: Ink, ms: f32, wait: f32, r: f32) -> Option<&mut Pack> {
        if !self.moving || self.packs.len() >= 260 {
            return None;
        }
        self.packs.push(Pack {
            seg,
            ink,
            born: self.clock + f64::from(wait),
            ms,
            r,
            name: String::new(),
            id: String::new(),
            of: Mark::Dot,
            line: false,
            glow: 0.0,
            still: false,
            end: None,
            spot: None,
        });
        self.packs.last_mut()
    }
    /// The same journey for whoever has the motion off: both ways are there at once, and nothing goes along them.
    fn stand(&mut self, node: usize, to: usize, ink: Ink, name: &str, id: &str) {
        let (of, born) = (self.nodes[node].mark, self.clock);
        self.packs.retain(|p| p.id != id);
        if self.packs.len() < 12 {
            for (seg, name) in [(Seg::In(node), ""), (Seg::Out(to), name)] {
                let (name, id) = (name.to_string(), id.to_string());
                let p = Pack {
                    seg,
                    ink,
                    born,
                    ms: STAND,
                    r: 3.4,
                    name,
                    id,
                    of,
                    line: false,
                    glow: 0.0,
                    still: true,
                    end: None,
                    spot: None,
                };
                self.packs.push(p);
            }
        }
    }
    pub fn pulse(&mut self, p: &Pulse) {
        let many = self.isles.len() > 1;
        let ink = |w: &World, i: usize| w.isles.get(i).map_or(Ink::Soft, |i| Ink::of(i.form));
        match p {
            Pulse::Took { isle, about, with } if *isle < self.isles.len() => {
                let (i, ms) = (*isle, 950.0);
                if many && let Some(p) = self.send(Seg::Lane(i, false), Ink::Hub, ms, 0.0, 3.4) {
                    p.end = Some(End::Nudge(i));
                }
                let c = ink(self, i);
                let mut wait = ms * 0.8;
                if let Some(a) = about.filter(|a| *a < self.nodes.len()) {
                    // what went with it is touched, one after the other
                    let all = self.nodes.len();
                    for t in with.iter().copied().filter(|t| *t < all && *t != a).take(12) {
                        if self.nodes[t].isle == self.nodes[a].isle
                            && let Some(p) = self.send(Seg::Line(t, a), c, ms * 0.6, wait, 3.4)
                        {
                            (p.line, p.glow, p.end) = (true, 800.0, Some(End::Kick(t, a)));
                            wait += ms * 0.25;
                        }
                    }
                    self.rings.push(Ring { node: a, ink: c, at: self.clock + f64::from(wait) });
                }
                let long = f64::from(wait) + 2500.0;
                self.isles[i].does = Some((Act::Read, self.clock + f64::from(ms * 0.8), self.clock + long));
            }
            Pulse::Gave { isle } if many && *isle < self.isles.len() => {
                let c = ink(self, *isle);
                if let Some(p) = self.send(Seg::Lane(*isle, true), c, 950.0, 0.0, 3.4) {
                    p.end = Some(End::Beat);
                }
            }
            Pulse::New { node } if *node < self.nodes.len() && self.moving => {
                let n = &self.nodes[*node];
                if n.shown && self.drawn(n) {
                    self.pop(*node);
                }
            }
            Pulse::Seen { node } if *node < self.nodes.len() && self.moving => {
                let (n, c) = (&self.nodes[*node], self.nodes[*node].isle);
                let (d, ink) = (less(n.at, self.isles[c].at), if n.bad { Ink::Bad } else { n.ink });
                self.kick(*node, d, 5.0);
                self.rings.push(Ring { node: *node, ink, at: self.clock });
            }
            // the words of it are there with the motion off as well
            Pulse::Back { node, says } if *node < self.nodes.len() && !self.moving => {
                self.notes.retain(|r| r.0 != *node);
                self.notes.push((*node, says.clone(), self.clock));
            }
            Pulse::Back { node, says } if *node < self.nodes.len() => {
                let (d, now) = (less(self.nodes[*node].at, self.isles[self.nodes[*node].isle].at), self.clock);
                self.kick(*node, d, 7.0);
                self.rings.extend([0.0, 260.0].map(|by| Ring { node: *node, ink: Ink::Bad, at: now + by }));
                self.notes.retain(|r| r.0 != *node);
                self.notes.push((*node, says.clone(), now));
            }
            Pulse::Move { node, from, to, .. } if *node >= self.nodes.len() || *from.max(to) >= self.isles.len() => {}
            Pulse::Move { node, from, to, name, id } if !self.moving => {
                self.stand(*node, *to, ink(self, *from), name, id)
            }
            Pulse::Move { node, from, to, name, id } => {
                // the whole journey has the colour of whoever sent it
                let a = ink(self, *from);
                let of = self.nodes[*node].mark;
                self.rings.push(Ring { node: *node, ink: a, at: self.clock });
                if let Some(p) = self.send(Seg::In(*node), a, TRIP, 0.0, 3.4) {
                    (p.name, p.id, p.of, p.end) = (name.clone(), id.clone(), of, Some(End::Beat));
                }
                if let Some(p) = self.send(Seg::Out(*to), a, TRIP, TRIP, 3.4) {
                    (p.name, p.id, p.of, p.end) = (name.clone(), id.clone(), of, Some(End::Arrive(*to)));
                }
            }
            _ => {}
        }
        self.stir = 1.0;
    }
    /// It leaves its member and takes its place, and those around it make room.
    fn pop(&mut self, n: usize) {
        let c = self.isles[self.nodes[n].isle].at;
        (self.nodes[n].at, self.nodes[n].v, self.nodes[n].hidden) = (c, (0.0, 0.0), false);
        for t in self.nodes[n].ties.clone() {
            let d = less(self.nodes[t].at, self.nodes[n].aim);
            self.kick(t, d, 7.0);
        }
        self.rings.push(Ring { node: n, ink: self.nodes[n].ink, at: self.clock + 260.0 });
    }
    fn kick(&mut self, n: usize, d: P, by: f32) {
        let l = hypot(d).max(1.0);
        let v = &mut self.nodes[n].v;
        *v = (v.0 + d.0 / l * by, v.1 + d.1 / l * by);
    }
    /// One ran into another: the one that is hit is thrown along `n`, the other is stopped, and what is loose near the place flies about.
    fn crash(&mut self, hit: usize, by: usize, n: P, hard: f32) {
        if self.clock - self.isles[hit].met < 380.0 {
            return;
        }
        (self.isles[hit].met, self.isles[by].met) = (self.clock, self.clock);
        let throw = |i: &mut Isle, f: f32| i.thrown = (i.thrown.0 + n.0 * hard * f, i.thrown.1 + n.1 * hard * f);
        throw(&mut self.isles[hit], 0.75);
        if by != 0 && self.isles[by].grab.is_none() {
            throw(&mut self.isles[by], -0.55);
        }
        self.jolt(hit, n, hard);
        self.jolt(by, (-n.0, -n.1), hard * 0.7);
        if by == 0 {
            self.beat = 1.6;
        }
        if !self.moving {
            return;
        }
        let (a, b) = (&self.isles[hit], &self.isles[by]);
        let at = on(a.at, b.at, a.r.0 / (a.r.0 + b.r.0));
        let inks = [Ink::of(a.form), Ink::of(b.form)];
        self.blast = Some(Blast { at, born: self.clock, hard });
        for j in 0..(14 + hard as usize) {
            let (g, v) = (self.rand() * TURN, (0.25 + self.rand()) * hard * 0.42);
            let v = (g.cos() * v - n.0 * v * 0.3, g.sin() * v - n.1 * v * 0.3);
            let (life, r) = (500.0 + self.rand() * 700.0, 1.4 + self.rand() * 2.6);
            self.sparks.push(Spark { at, v, ink: inks[j % 2], born: self.clock, life, r });
        }
    }
    /// The blow goes through him: hardest where it came from.
    fn jolt(&mut self, i: usize, n: P, hard: f32) {
        self.isles[i].sway_v -= hard * 0.0011;
        let dizzy = if hard > 9.0 && i != 0 { 1300.0 + f64::from(hard) * 25.0 } else { 0.0 };
        self.play(i, Act::Bump, 480.0, dizzy);
        if !self.moving {
            return;
        }
        let r = self.isles[i].r;
        for k in 0..self.isles[i].own.len() {
            let d = self.isles[i].own[k];
            let off = self.nodes[d].off;
            let side = -(off.0 / r.0 * n.0 + off.1 / r.1 * n.1);
            let f = hard * (0.18 + side.max(0.0) * 0.75) * (0.5 + self.rand());
            let (a, b) = ((self.rand() - 0.5) * f * 1.1, (self.rand() - 0.5) * f * 1.1);
            let v = &mut self.nodes[d].v;
            *v = (v.0 + n.0 * f + a, v.1 + n.1 * f + b);
        }
    }
    fn play(&mut self, i: usize, a: Act, ms: f64, dizzy: f64) {
        let x = &mut self.isles[i];
        x.act = Some((a, self.clock, self.clock + ms));
        x.dizzy = if dizzy > 0.0 { self.clock + ms + dizzy } else { 0.0 };
        x.flew = false;
    }

    // ---- time goes on ----
    pub fn step(&mut self, ms: f32) {
        let ms = ms.clamp(0.0, 60.0);
        self.clock += f64::from(ms);
        self.stir = 0.0;
        self.look(ms);
        self.beat *= 0.94_f32.powf(ms / 16.7);
        let ends: Vec<End> = {
            let now = self.clock;
            let over = |p: &Pack| now >= p.born + f64::from(p.ms);
            self.packs.iter_mut().filter(|p| over(p)).filter_map(|p| p.end.take()).collect()
        };
        for e in ends {
            match e {
                End::Nudge(i) => {
                    let d = less(self.isles[i].at, self.isles[0].at);
                    let l = hypot(d).max(1.0);
                    let x = &mut self.isles[i];
                    x.sway_v += 0.012;
                    x.v = (x.v.0 + d.0 / l * 1.6, x.v.1 + d.1 / l * 1.6);
                }
                End::Beat => self.beat = 1.0,
                End::Arrive(i) => {
                    self.isles[i].sway_v += 0.03;
                    let c = self.isles[i].at;
                    for k in 0..self.isles[i].own.len() {
                        if self.rand() < 0.3 {
                            let n = self.isles[i].own[k];
                            self.kick(n, less(self.nodes[n].at, c), 6.0);
                        }
                    }
                }
                End::Kick(a, b) => {
                    let d = less(self.nodes[b].at, self.nodes[a].at);
                    self.kick(b, d, 5.0);
                    self.kick(a, d, 2.5);
                }
            }
        }
        let now = self.clock;
        self.packs.retain(|p| now < p.born + f64::from(p.ms + p.glow));
        for i in 0..self.packs.len() {
            let t = (now - self.packs[i].born) as f32 / self.packs[i].ms;
            self.packs[i].spot = (0.0..1.0).contains(&t).then(|| {
                let at = if self.packs[i].still { 0.5 } else { ease(t) };
                bent(&self.bend(&self.packs[i]), at)
            });
        }
        self.rings.retain(|r| now < r.at + 900.0);
        self.notes.retain(|r| now < r.2 + 2600.0);
        self.sparks.retain_mut(|p| {
            let s = ms / 16.7;
            p.at = (p.at.0 + p.v.0 * s, p.at.1 + p.v.1 * s);
            let f = 0.93_f32.powf(s);
            p.v = (p.v.0 * f, p.v.1 * f);
            now - p.born < f64::from(p.life)
        });
        self.blast = self.blast.filter(|b| now - b.born < 650.0);
        self.settle(ms);
        if self.moving || !self.packs.is_empty() || !self.notes.is_empty() || self.drag.is_some() {
            self.stir = self.stir.max(0.1);
        }
    }
    /// Nothing but the slow drift: no file on its way, nothing held, no bump, and the eye rests. Half the pictures show it as well.
    pub fn calm(&self) -> bool {
        self.stir <= 0.1
            && self.packs.is_empty()
            && self.drag.is_none()
            && self.sparks.is_empty()
            && self.rings.is_empty()
            && self.blast.is_none()
            && self.isles.iter().all(|m| hypot(m.v) < 0.6)
    }
    /// The eye goes to where it is asked to be, and what is under the pointer is told of after a moment.
    fn look(&mut self, ms: f32) {
        if self.next.is_some_and(|(t, at)| {
            Some(t) != self.hot && self.clock - at > if matches!(t, Thing::Isle(_)) { 420.0 } else { 110.0 }
        }) {
            self.hot = self.next.map(|n| n.0);
        }
        let to = if self.hot.is_some() { 1.0 } else { 0.0 };
        if let Some(h) = self.hot {
            self.deep = if matches!(h, Thing::Isle(_)) { 0.62 } else { 0.84 };
        }
        let was = self.dim;
        self.dim += (to - self.dim) * (ms / 90.0).min(1.0);
        if (self.dim - to).abs() < 0.004 {
            self.dim = to;
        }
        let q = self.want();
        let e = self.eye;
        let by_hand = self.drag.as_ref().is_some_and(|d| d.moved && d.what.is_none());
        let slow = if self.follow.is_some() && self.goal.is_none() { 0.955_f32 } else { 0.8 };
        let f = if !self.moving || by_hand || e.k == 0.0 { 1.0 } else { 1.0 - slow.powf(ms / 16.7) };
        let far = (q.k - e.k).abs() + (q.x - e.x).abs() * 0.01 + (q.y - e.y).abs() * 0.01;
        self.eye = if far < 0.002 {
            q
        } else {
            Cam { k: e.k + (q.k - e.k) * f, x: e.x + (q.x - e.x) * f, y: e.y + (q.y - e.y) * f }
        };
        self.stir = self.stir.max(if self.eye == e { 0.0 } else { 1.0 }).max((self.dim - was).abs());
    }
    fn settle(&mut self, ms: f32) {
        let (s, t, go) = ((ms / 16.7).min(2.4), self.clock as f32, self.moving);
        let (damp, heavy, slide) = (0.86_f32.powf(s), 0.9_f32.powf(s), 0.93_f32.powf(s));
        // members never lie over each other: they meet, the harder the faster, and the one that is not held makes room
        for a in &mut self.isles {
            a.pole = (a.pole.0 + a.thrown.0 * s, a.pole.1 + a.thrown.1 * s);
            a.thrown = (a.thrown.0 * slide, a.thrown.1 * slide);
            if hypot(a.thrown) < 0.15 {
                a.thrown = (0.0, 0.0);
            }
        }
        for a in 1..self.isles.len() {
            for b in 0..self.isles.len() {
                if a == b || self.isles[a].grab.is_some() {
                    continue;
                }
                let (x, y) = (&self.isles[a], &self.isles[b]);
                let (hx, hy) = if b == 0 { (40.0, 55.0) } else { y.r };
                let r = ((x.r.0 + hx) * 0.93, (x.r.1 + hy) * 0.93);
                let d = ((x.pole.0 - y.pole.0) / r.0, (x.pole.1 - y.pole.1) / r.1);
                let l = hypot(d);
                if l >= 1.0 {
                    continue;
                }
                let u = if l > 0.0 { l } else { 1.0 };
                let or = |v: f32| if v == 0.0 { 0.3 } else { v };
                let n = (or(d.0 / u) * r.0, or(d.1 / u) * r.1);
                let q = hypot(n);
                let speed = |i: &Isle| if i.grab.is_some() { i.v } else { i.thrown };
                let v = less(speed(y), x.thrown);
                let hard = (v.0 * n.0 + v.1 * n.1) / q;
                if hard > 5.0 {
                    self.crash(a, b, (n.0 / q, n.1 / q), hard.min(60.0));
                }
                let f = (1.0 - l) * 0.09 * s;
                let p = &mut self.isles[a].pole;
                *p = (p.0 + n.0 * f, p.1 + n.1 * f);
            }
            if self.isles[a].grab.is_none() && self.goal.is_none() && self.follow.is_none() && self.size.0 > 0.0 {
                self.walls(a, s);
            }
        }
        for (i, m) in self.isles.iter_mut().enumerate() {
            if let Some(g) = m.grab {
                let w = |v: f32, to: f32, at: f32| v * 0.55 + (to - at) / s.max(0.1) * 0.45;
                m.v = (w(m.v.0, g.0, m.at.0), w(m.v.1, g.1, m.at.1));
                (m.at, m.pole) = (g, g);
            } else {
                let far = if go && i > 0 { (7.0, 6.0) } else { (0.0, 0.0) };
                let to =
                    (m.pole.0 + (t / 2300.0 + m.phase).sin() * far.0, m.pole.1 + (t / 2900.0 + m.phase).cos() * far.1);
                if go {
                    let w = |v: f32, to: f32, at: f32| (v + (to - at) * 0.03 * s) * heavy;
                    m.v = (w(m.v.0, to.0, m.at.0), w(m.v.1, to.1, m.at.1));
                    m.at = (m.at.0 + m.v.0 * s, m.at.1 + m.v.1 * s);
                } else {
                    self.stir = self.stir.max(hypot(less(to, m.at)));
                    (m.at, m.v) = (to, (0.0, 0.0));
                }
            }
            let to = if go { (t / 1700.0 + m.phase).sin() * 0.014 } else { 0.0 };
            m.sway_v = (m.sway_v + (to - m.sway) * 0.05 * s) * heavy;
            m.sway = if go { m.sway + m.sway_v * s } else { 0.0 };
        }
        let mut push: Vec<(P, f32, f32)> = vec![];
        if go && self.drag.as_ref().is_none_or(|d| d.what.is_none()) {
            push.extend(self.mouse.map(|m| (m, 70.0, 0.55)));
        }
        push.extend(self.packs.iter().filter(|p| !p.name.is_empty()).filter_map(|p| Some((p.spot?, 95.0, 1.5))));
        for i in 0..self.nodes.len() {
            self.pull(i, s, damp, t, &push);
        }
    }
    /// They stay where he can see them, and come back from the sides when they are thrown there.
    fn walls(&mut self, a: usize, s: f32) {
        let (e, z) = (self.eye, self.size);
        let sides = [((75.0 - e.x) / e.k, (z.0 - 75.0 - e.x) / e.k), ((110.0 - e.y) / e.k, (z.1 - 125.0 - e.y) / e.k)];
        for (j, (lo, hi)) in sides.into_iter().enumerate() {
            let m = &mut self.isles[a];
            let (p, f) = if j == 0 { (m.pole.0, m.thrown.0) } else { (m.pole.1, m.thrown.1) };
            if lo > hi || (lo..=hi).contains(&p) {
                continue;
            }
            let edge = if p < lo { lo } else { hi };
            let back = (edge - p) * (0.25 * s).min(1.0);
            if j == 0 {
                m.pole.0 += back
            } else {
                m.pole.1 += back
            }
            if f.abs() > 5.0 {
                if j == 0 {
                    m.thrown.0 *= -0.55
                } else {
                    m.thrown.1 *= -0.55
                }
                let to = (edge - p).signum();
                self.jolt(a, if j == 0 { (to, 0.0) } else { (0.0, to) }, f.abs());
            }
        }
    }
    fn pull(&mut self, i: usize, s: f32, damp: f32, t: f32, push: &[(P, f32, f32)]) {
        let go = self.moving;
        let c = &self.isles[self.nodes[i].isle];
        let (at, sway) = (c.at, 1.0 + c.sway);
        let few = self.drawn(&self.nodes[i]);
        let d = &self.nodes[i];
        let mut aim = (at.0 + d.off.0 * sway, at.1 + d.off.1 * sway);
        if go && few {
            let drift = 6.5 * d.loose * if d.main { 0.6 } else { 1.0 };
            aim.0 += (t / (1100.0 + d.loose * 900.0) + d.phase).sin() * drift;
            aim.1 += (t / (1300.0 + d.loose * 800.0) + d.phase * 2.0).cos() * drift;
        }
        if let Some(g) = d.grab {
            let d = &mut self.nodes[i];
            (d.aim, d.v, d.at) = (aim, ((g.0 - d.at.0) * 0.5, (g.1 - d.at.1) * 0.5), g);
            return;
        }
        if !go || !few {
            let d = &mut self.nodes[i];
            if d.at != aim && few {
                self.stir = 1.0;
            }
            (d.aim, d.at, d.v) = (aim, aim, (0.0, 0.0));
            return;
        }
        // what it is tied to pulls it along
        let mut a = (0.0, 0.0);
        let mut n = 0.0;
        for t in d.ties.iter().map(|t| &self.nodes[*t]).filter(|q| q.isle == d.isle) {
            a = (a.0 + t.at.0 - t.aim.0, a.1 + t.at.1 - t.aim.1);
            n += 1.0;
        }
        let k = 0.1 / (1.0 + hypot(d.off) / 330.0 * 1.5) * s;
        let n = f32::max(n, 1.0);
        let mut v = (d.v.0 + (aim.0 + a.0 / n * 0.82 - d.at.0) * k, d.v.1 + (aim.1 + a.1 / n * 0.82 - d.at.1) * k);
        for (p, r, f) in push {
            let x = less(d.at, *p);
            let l = hypot(x);
            if l < *r && l > 0.1 {
                let f = (1.0 - l / r) * f * s;
                v = (v.0 + x.0 / l * f, v.1 + x.1 / l * f);
            }
        }
        let d = &mut self.nodes[i];
        d.v = (v.0 * damp, v.1 * damp);
        d.aim = aim;
        d.at = (d.at.0 + d.v.0 * s, d.at.1 + d.v.1 * s);
    }

    // ---- where things go along ----
    /// Between the middle and a member; the way back is beside it.
    pub fn lane(&self, i: usize, back: bool) -> Bend {
        let (h, m) = (self.isles[0].at, self.isles[i].at);
        let d = less(m, h);
        let l = hypot(d).max(1.0);
        let (u, side) = ((d.0 / l, d.1 / l), if back { -32.0 } else { 32.0 });
        let (a, b) = ((h.0 + u.0 * 70.0, h.1 + u.1 * 70.0), (m.0 - u.0 * 78.0, m.1 - u.1 * 78.0));
        let c = ((a.0 + b.0) / 2.0 - u.1 * side, (a.1 + b.1) / 2.0 + u.0 * side);
        if back { [b, c, c, a] } else { [a, c, c, b] }
    }
    /// From a thing to the edge of the middle, a little bent.
    pub fn inward(&self, n: usize) -> Bend {
        let (a, h) = (self.nodes[n].at, self.isles[0].at);
        let d = less(a, h);
        let l = hypot(d).max(1.0);
        let u = (d.0 / l, d.1 / l);
        let b = (h.0 + u.0 * 74.0, h.1 + u.1 * 74.0);
        let bow = (l * 0.12).min(60.0) * if u.0 * u.1 > 0.0 { 1.0 } else { -1.0 };
        let side = |p: P, f: f32| (p.0 - u.1 * bow * f, p.1 + u.0 * bow * f);
        [a, side(on(a, b, 0.33), 1.0), side(on(a, b, 0.7), 0.7), b]
    }
    pub fn outward(&self, i: usize) -> Bend {
        let (h, m) = (self.isles[0].at, self.isles[i].at);
        let d = less(m, h);
        let l = hypot(d).max(1.0);
        let u = (d.0 / l, d.1 / l);
        let bow = (l * 0.12).min(60.0);
        let side = |p: P| (p.0 - u.1 * bow, p.1 + u.0 * bow);
        let (a, b) = ((h.0 + u.0 * 68.0, h.1 + u.1 * 68.0), (m.0 - u.0 * 84.0, m.1 - u.1 * 84.0));
        [a, side(on(a, b, 0.33)), side(on(a, b, 0.67)), b]
    }
    pub fn bend(&self, p: &Pack) -> Bend {
        match p.seg {
            Seg::Lane(i, back) => self.lane(i, back),
            Seg::Line(a, b) => {
                let (a, b) = (self.nodes[a].at, self.nodes[b].at);
                [a, a, b, b]
            }
            Seg::In(n) => self.inward(n),
            Seg::Out(i) => self.outward(i),
        }
    }
    /// How far along it is, how much of its light is left, and whether it is still on its way.
    pub fn along(&self, p: &Pack) -> Option<(f32, f32, bool)> {
        let t = (self.clock - p.born) as f32 / p.ms;
        let left = (1.0 - (t - 1.0).max(0.0) * p.ms / p.glow.max(1.0)).max(0.0);
        (t >= 0.0).then(|| (ease(t.min(1.0)), left, t <= 1.0))
    }

    // ---- the eye ----
    pub fn whole(&self) -> Cam {
        let (w, h) = (self.size.0.max(200.0), self.size.1.max(200.0));
        let k = ((w - 20.0) / WIDE.0).min((h - 68.0) / WIDE.1);
        Cam { k, x: (w - 1600.0 * k) / 2.0, y: 54.0 + (h - 68.0 - WIDE.1 * k) / 2.0 - 28.0 * k }
    }
    pub fn near(&self, p: P, by: f32) -> Cam {
        let k = self.whole().k * by;
        Cam { k, x: self.size.0 / 2.0 - p.0 * k, y: self.size.1 / 2.0 + 12.0 - p.1 * k }
    }
    pub fn want(&self) -> Cam {
        match (self.goal, self.follow.and_then(|i| self.isles.get(i))) {
            (Some(c), _) => c,
            (_, Some(m)) => self.near(m.pole, 1.55),
            _ => self.whole(),
        }
    }
    /// How near it is, where 1 is all of it.
    pub fn ratio(&self) -> f32 {
        self.want().k / self.whole().k
    }
    pub fn resize(&mut self, w: f32, h: f32) {
        if self.size == (w, h) {
            return;
        }
        // what was in the middle stays there
        if let Some(c) = self.goal {
            let p = c.back(self.size.0 / 2.0, self.size.1 / 2.0);
            self.goal = Some(Cam { k: c.k, x: w / 2.0 - p.0 * c.k, y: h / 2.0 - p.1 * c.k });
        }
        self.size = (w, h);
        self.eye = self.want();
        self.stir = 1.0;
    }
    pub fn go(&mut self, c: Option<Cam>) {
        (self.goal, self.follow) = (c, None);
        self.stir = 1.0;
    }
    pub fn follows(&self) -> bool {
        self.follow.is_some()
    }
    pub fn moved(&self) -> bool {
        self.goal.is_some() || self.follow.is_some()
    }
    /// The eye goes with one member, or stops going with them.
    pub fn go_with(&mut self, i: Option<usize>) {
        (self.follow, self.goal) = (i, None);
    }
    pub fn zoom(&mut self, by: f32, at: Option<P>) {
        let (c, f) = (self.want(), self.whole().k);
        let k = (c.k * by).clamp(f * 0.5, f * 6.0);
        let (x, y) = at.unwrap_or((self.size.0 / 2.0, self.size.1 / 2.0));
        self.go(Some(Cam { k, x: x - (x - c.x) * (k / c.k), y: y - (y - c.y) * (k / c.k) }));
    }
    pub fn shift(&mut self, x: f32, y: f32) {
        let c = self.want();
        self.go(Some(Cam { x: c.x + x, y: c.y + y, ..c }));
    }
    pub fn go_near(&mut self, t: Thing, by: f32) {
        let p = match t {
            Thing::Isle(i) => self.isles[i].pole,
            Thing::Node(n) => {
                let (c, o) = (self.isles[self.nodes[n].isle].pole, self.nodes[n].off);
                (c.0 + o.0, c.1 + o.1)
            }
        };
        let c = self.near(p, by);
        self.go(Some(c));
    }

    // ---- the hand ----
    /// Is there room to draw it, this near?
    pub fn drawn(&self, n: &Node) -> bool {
        let r = if self.size.0 > 0.0 { self.ratio() } else { 1.0 };
        n.shown && (n.rank >= 7 || (n.turn as f32) < (DRAWN * r * r * 4.0 / self.isles.len().max(4) as f32).min(1500.0))
    }
    /// The thing at a place of the screen. `names`: where the names stand, which come before what is under them.
    pub fn under(&self, x: f32, y: f32) -> Option<Thing> {
        let p = self.eye.back(x, y);
        let half = 40.0 * self.face() / 78.0 / self.eye.k;
        for (i, m) in self.isles.iter().enumerate() {
            let d = less(p, m.at);
            if d.0.abs() < half * 1.2 && (-half..half + 34.0 / self.eye.k).contains(&d.1) {
                return Some(Thing::Isle(i));
            }
        }
        let mut near = 13.0 / self.eye.k;
        let mut best = None;
        for (i, n) in self.nodes.iter().enumerate().filter(|(_, n)| self.drawn(n)) {
            let l = hypot(less(p, n.at));
            if l < near {
                (near, best) = (l, Some(Thing::Node(i)));
            }
        }
        best
    }
    /// The transfer whose train is under this point.
    pub fn train(&self, x: f32, y: f32) -> Option<&str> {
        let (p, near) = (self.eye.back(x, y), 20.0 / self.eye.k);
        let all = self.packs.iter().filter(|q| !q.id.is_empty()).filter_map(|q| Some((hypot(less(q.spot?, p)), q)));
        all.filter(|q| q.0 < near).min_by(|a, b| a.0.total_cmp(&b.0)).map(|q| q.1.id.as_str())
    }
    /// How wide a member's picture is.
    pub fn face(&self) -> f32 {
        (78.0 * (self.ratio() * (self.eye.k / 0.55).min(1.0)).max(0.01).sqrt()).clamp(48.0, 96.0)
    }
    pub fn down(&mut self, x: f32, y: f32, on: Option<Thing>) {
        let what = on.or_else(|| self.under(x, y)).filter(|t| *t != Thing::Isle(0));
        let p = self.eye.back(x, y);
        let at = what.map_or(p, |t| self.place(t));
        self.drag = Some(Drag { what, from: (x, y), by: less(at, p), cam: self.eye, moved: false, last: (x, y) });
    }
    pub fn place(&self, t: Thing) -> P {
        match t {
            Thing::Isle(i) => self.isles[i].at,
            Thing::Node(n) => self.nodes[n].at,
        }
    }
    pub fn hover(&mut self, x: f32, y: f32, on: Option<Thing>) {
        self.mouse = Some(self.eye.back(x, y));
        let t = on.or_else(|| self.under(x, y));
        if t != self.next.map(|n| n.0) {
            self.next = t.map(|t| (t, self.clock));
            if t.is_none() {
                self.hot = None;
            }
        }
        self.stir = 1.0;
    }
    pub fn away(&mut self) {
        (self.mouse, self.next, self.hot) = (None, None, None);
    }
    pub fn drag(&mut self, x: f32, y: f32) {
        let (eye, size) = (self.eye, self.size);
        let Some(d) = &mut self.drag else { return };
        d.last = (x, y);
        let by = less((x, y), d.from);
        if !d.moved && hypot(by) < 4.0 {
            return;
        }
        d.moved = true;
        let Some(t) = d.what else {
            let c = d.cam;
            return self.go(Some(Cam { x: c.x + by.0, y: c.y + by.1, ..c }));
        };
        let p = eye.back(x, y);
        let room = if matches!(t, Thing::Isle(_)) { 70.0 } else { 40.0 };
        let (lo, hi) = (eye.back(room, 95.0), eye.back((size.0 - room).max(room), (size.1 - 75.0).max(95.0)));
        let to = ((p.0 + d.by.0).clamp(lo.0, hi.0), (p.1 + d.by.1).clamp(lo.1, hi.1));
        match t {
            Thing::Isle(i) => {
                let m = &mut self.isles[i];
                (m.grab, m.pole, m.held, m.thrown) = (Some(to), to, self.clock, (0.0, 0.0));
                self.arranged = true;
            }
            Thing::Node(n) => self.nodes[n].grab = Some(to),
        }
        self.stir = 1.0;
    }
    /// He let go. A press that did not move is returned as what was pressed.
    pub fn up(&mut self) -> Option<Option<Thing>> {
        let d = self.drag.take()?;
        if !d.moved {
            return Some(d.what);
        }
        match d.what {
            Some(Thing::Isle(i)) => {
                let (now, go) = (self.clock, self.moving);
                let m = &mut self.isles[i];
                m.grab = None;
                // held still before he let go, it is put down and not thrown
                if go && now - m.held < 90.0 {
                    let f = (FAST / hypot(m.v).max(1.0)).min(1.0) * 0.8;
                    m.thrown = (m.v.0 * f, m.v.1 * f);
                }
            }
            Some(Thing::Node(n)) => {
                let c = self.isles[self.nodes[n].isle].at;
                let x = &mut self.nodes[n];
                x.grab = None;
                if x.main {
                    x.off = less(x.at, c);
                    self.arranged = true;
                }
            }
            None => {}
        }
        None
    }
    pub fn dragging(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.moved)
    }
    /// Where he put what he moved: its name, and how far it is from its member. A member is told by his own place.
    pub fn places(&self) -> Vec<(String, P)> {
        let n = self.nodes.iter().filter(|n| n.main && hypot(less(n.off, n.first)) > 1.0);
        let m = self.isles.iter().filter(|m| hypot(less(m.pole, m.first)) > 1.0);
        n.map(|n| (n.id.clone(), n.off)).chain(m.map(|m| (format!("@{}", m.id), m.pole))).collect()
    }
    /// A member is put where he was left the last time.
    pub fn put(&mut self, id: &str, p: P) {
        if let Some(m) = self.isles.iter_mut().skip(1).find(|m| m.id == id) {
            (m.pole, m.at) = (p, p);
            self.arranged = true;
        }
    }
    pub fn tidy(&mut self) {
        for m in &mut self.isles {
            (m.pole, m.thrown) = (m.first, (0.0, 0.0));
        }
        for n in &mut self.nodes {
            n.off = n.first;
        }
        self.arranged = false;
        self.stir = 1.0;
    }
    pub fn thrown(&self) -> bool {
        self.isles.iter().any(|m| m.thrown != (0.0, 0.0))
    }

    // ---- how they are seen ----
    /// The hand and the blow come first, then the work that is on record.
    fn acts(&mut self, i: usize) -> Option<Act> {
        let t = self.clock;
        let held = self.isles[i].grab.is_some() && self.dragging();
        if self.isles[i].act.is_some_and(|a| a.2 < t) {
            self.isles[i].act = None;
        }
        if let Some((Act::Bump, ..)) = self.isles[i].act {
            return Some(Act::Bump);
        }
        if held {
            (self.isles[i].flew, self.isles[i].dizzy) = (true, 0.0);
            return Some(Act::Held);
        }
        if self.isles[i].dizzy > t {
            return Some(Act::Dizzy);
        }
        if self.isles[i].flew {
            if hypot(self.isles[i].thrown) > 2.2 {
                return Some(Act::Fly);
            }
            self.play(i, Act::Land, 640.0, 0.0);
        }
        if let Some(a) = self.isles[i].act {
            return Some(a.0);
        }
        if i == 0 {
            let h = self.isles[0].at;
            let p = self.packs.iter().filter(|p| !p.name.is_empty()).filter_map(|p| p.spot);
            let near = p.into_iter().find(|p| hypot(less(*p, h)) < 190.0)?;
            self.isles[0].left = near.0 < h.0;
            return Some(Act::Carry);
        }
        let m = &self.isles[i];
        if !m.busy {
            return None;
        }
        let read = m.does.filter(|d| d.1 <= t && d.2 > t).map(|d| d.0);
        if m.looks { Some(Act::Search) } else { read }
    }
    pub fn pose(&mut self, i: usize) -> Pose {
        let act = if self.moving { self.acts(i) } else { None };
        let t = self.clock;
        let m = &mut self.isles[i];
        let from = match (act, m.shot) {
            (Some(a), Some((b, at))) if a == b => at,
            (Some(a), _) => {
                let at = m.act.map_or(t, |x| x.1);
                m.shot = Some((a, at));
                at
            }
            _ => {
                m.shot = None;
                t
            }
        };
        let flip = match act {
            Some(Act::Fly) => m.thrown.0 < 0.0,
            Some(Act::Carry) => m.left,
            _ => false,
        };
        let side = if flip { -1.0 } else { 1.0 };
        let lean = match act {
            Some(Act::Fly) => m.thrown.1.atan2(m.thrown.0.abs() + 0.01).to_degrees().clamp(-55.0, 55.0) * side,
            Some(Act::Held) => (-m.v.0 * 1.1).clamp(-26.0, 26.0),
            _ => 0.0,
        };
        m.lean += (lean - m.lean) * 0.25;
        let big = act.map_or(1.0, |a| if a.play() { 1.35 } else { 1.12 });
        m.big += (big - m.big) * 0.25;
        if (m.big - big).abs() < 0.003 {
            m.big = big;
        }
        let frame = act.map_or(0, |a| crate::film::frame_at(m.form, a, t - from));
        Pose { act, frame, lean: m.lean, big: m.big, flip }
    }
    /// What stands with the one that is looked at.
    pub fn kin(&self, t: Thing) -> HashSet<Thing> {
        let mut l = HashSet::from([t]);
        match t {
            Thing::Isle(i) => l.extend(self.isles[i].own.iter().map(|n| Thing::Node(*n))),
            Thing::Node(n) => {
                l.insert(Thing::Isle(self.nodes[n].isle));
                l.extend(self.nodes[n].ties.iter().map(|t| Thing::Node(*t)));
                let back = self.nodes.iter().enumerate().filter(|(_, x)| x.ties.contains(&n));
                l.extend(back.map(|(i, _)| Thing::Node(i)));
            }
        }
        l
    }
}
fn ease(t: f32) -> f32 {
    if t < 0.5 { 2.0 * t * t } else { 1.0 - 2.0 * (1.0 - t) * (1.0 - t) }
}
impl Line {
    /// It is pulled longer than it is at rest.
    pub fn tight(&self, w: &World) -> bool {
        hypot(less(w.nodes[self.a].at, w.nodes[self.b].at)) > self.rest * 1.3 + 9.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::IsleIn;

    /// Made up: `members` of them, with `each` things for one, every fifth with a place of its own.
    pub fn made(members: usize, each: usize) -> World {
        let forms = [Form::Claude, Form::Chatgpt, Form::Gemini, Form::Team];
        let mut f = Feed { isles: vec![IsleIn { id: "app".into(), ..Default::default() }], ..Default::default() };
        for i in 0..members {
            f.isles.push(IsleIn { id: format!("m{i}"), form: forms[i.min(3)], busy: i == 0, looks: false });
            for j in 0..each {
                let first = f.nodes.len() - j;
                let main = j < 40 && j % 5 == 0;
                f.nodes.push(NodeIn {
                    id: format!("n{i}-{j}"),
                    isle: i + 1,
                    name: if main { format!("file-{j}.mjs") } else { String::new() },
                    shown: true,
                    proven: j % 3 > 0,
                    main,
                    rank: if j == 0 { 9 } else { 5 },
                    ties: if main { vec![] } else { vec![first + (j % each.min(40)) / 5 * 5] },
                    mark: if main { Mark::Sheet } else { Mark::Dot },
                    ink: Ink::of(forms[i.min(3)]),
                    ..Default::default()
                });
            }
        }
        let mut w = World::default();
        w.resize(1440.0, 760.0);
        w.feed(&f);
        w
    }
    fn whole(w: &World) -> bool {
        let ok = |p: P| p.0.is_finite() && p.1.is_finite() && hypot(p) < 9000.0;
        w.nodes.iter().all(|n| ok(n.at)) && w.isles.iter().all(|m| ok(m.at) && ok(m.pole))
    }
    #[test]
    fn it_finds_its_rest_and_stands_still_when_asked_to() {
        let mut w = made(3, 120);
        (0..900).for_each(|_| w.step(16.7));
        assert!(whole(&w));
        let far = w.nodes.iter().map(|n| hypot(less(n.at, n.aim))).fold(0.0, f32::max);
        assert!(far < 25.0, "{far}");
        w.moving = false;
        (0..3).for_each(|_| w.step(16.7));
        assert_eq!(w.stir, 0.0, "nothing is drawn again when nothing moves");
        let was: Vec<P> = w.nodes.iter().map(|n| n.at).collect();
        w.step(50.0);
        assert_eq!(was, w.nodes.iter().map(|n| n.at).collect::<Vec<_>>());
    }
    #[test]
    fn two_that_meet_push_each_other_away() {
        let mut w = made(3, 60);
        (0..60).for_each(|_| w.step(16.7));
        let (a, b) = (w.isles[1].at, w.isles[2].at);
        let was = b;
        let from = w.eye.at(a.0, a.1);
        w.down(from.0, from.1, Some(Thing::Isle(1)));
        let to = w.eye.at(b.0, b.1);
        for i in 1..=12 {
            let t = i as f32 / 12.0;
            w.drag(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            w.step(16.7);
        }
        assert!(w.blast.is_some() && !w.sparks.is_empty(), "it is seen");
        assert_eq!(w.pose(2).act, Some(crate::film::Act::Bump));
        assert!(w.up().is_none());
        (0..400).for_each(|_| w.step(16.7));
        assert!(whole(&w) && hypot(less(w.isles[2].at, was)) > 60.0, "the one that was hit made room");
        assert!(w.sparks.is_empty() && w.blast.is_none());
        for i in 1..4 {
            for j in 1..i {
                let (x, y) = (&w.isles[i], &w.isles[j]);
                let d = less(x.pole, y.pole);
                assert!((d.0 / (x.r.0 + y.r.0)).hypot(d.1 / (x.r.1 + y.r.1)) > 0.8, "none lies over another");
            }
        }
        assert_eq!(w.places().len(), w.places().iter().filter(|p| p.0.starts_with('@')).count());
        w.tidy();
        (0..400).for_each(|_| w.step(16.7));
        assert!(hypot(less(w.isles[2].at, was)) < 30.0, "his own order is undone");
    }
    #[test]
    fn thrown_anyhow_it_stays_whole() {
        let mut w = made(3, 80);
        for n in 0..40 {
            let i = 1 + n % 3;
            let p = w.eye.at(w.isles[i].at.0, w.isles[i].at.1);
            w.down(p.0, p.1, Some(Thing::Isle(i)));
            let a = w.rand() * TURN;
            for k in 1..8 {
                w.drag(p.0 + a.cos() * k as f32 * 70.0, p.1 + a.sin() * k as f32 * 70.0);
                w.step(16.7);
            }
            w.up();
            (0..40).for_each(|_| w.step(16.7));
            assert!(whole(&w), "{n}");
        }
    }
    #[test]
    fn what_was_here_stays_where_it_is() {
        let mut w = made(2, 50);
        (0..200).for_each(|_| w.step(16.7));
        let mut f = Feed { isles: vec![], ..Default::default() };
        for i in &w.isles {
            f.isles.push(IsleIn { id: i.id.clone(), form: i.form, ..Default::default() });
        }
        // something new comes before all the others in the list
        f.nodes.push(NodeIn { id: "new".into(), isle: 1, shown: true, main: true, ..Default::default() });
        for n in &w.nodes {
            let ties = n.ties.iter().map(|t| t + 1).collect();
            let one = NodeIn { id: n.id.clone(), isle: n.isle, shown: true, main: n.main, ties, ..Default::default() };
            f.nodes.push(one);
        }
        let was: Vec<P> = w.nodes.iter().map(|n| n.off).collect();
        w.pulse(&Pulse::Move { node: 3, from: 1, to: 2, name: "a.js".into(), id: "mv/1/a.js".into() });
        w.feed(&f);
        assert_eq!(was, w.nodes[1..].iter().map(|n| n.off).collect::<Vec<_>>());
        assert!(matches!(w.packs[0].seg, Seg::In(4)), "what is on its way goes on with the same thing");
        assert!(!w.nodes[1..].iter().any(|n| n.off == w.nodes[0].off));
    }
    #[test]
    fn a_name_lies_over_no_other() {
        let mut w = made(3, 200);
        (0..100).for_each(|_| w.step(16.7));
        let l = crate::names::lay(&w, 1.0, &[]);
        assert!(l.len() > 8, "{}", l.len());
        let at = |n: &crate::names::Name| {
            let q = &w.nodes[n.node];
            let c = w.isles[q.isle].at;
            let p = w.want().at(c.0 + q.off.0, c.1 + q.off.1);
            (p.0 + n.by.0, p.1 + n.by.1)
        };
        for (i, a) in l.iter().enumerate() {
            for b in &l[..i] {
                let d = less(at(a), at(b));
                assert!(d.0.abs() >= (a.w + b.w) / 2.0 - 0.1 || d.1.abs() >= 25.9, "{} {}", a.text, b.text);
            }
        }
    }
    #[test]
    fn near_is_more_and_a_press_finds_it() {
        let mut w = made(3, 3000);
        w.step(16.7);
        let count = |w: &World| w.nodes.iter().filter(|n| w.drawn(n)).count();
        let few = count(&w);
        assert!(few < 1400, "{few}");
        w.go_near(Thing::Node(0), 2.0);
        (0..80).for_each(|_| w.step(16.7));
        assert!(count(&w) > few * 2);
        let p = w.eye.at(w.nodes[0].at.0, w.nodes[0].at.1);
        w.down(p.0, p.1, None);
        assert_eq!(w.up(), Some(Some(Thing::Node(0))));
    }
    #[test]
    fn twenty_trains_go_together_and_each_ends_once() {
        let mut w = made(3, 60);
        let go = |i: usize| Pulse::Move {
            node: i * 7,
            from: 1 + i * 7 / 60,
            to: 1 + (i * 7 / 60 + 1) % 3,
            name: format!("f{i}.mjs"),
            id: format!("mv/{i}"),
        };
        (0..20).for_each(|i| w.pulse(&go(i % 25)));
        assert_eq!(w.packs.len(), 40, "to the middle, and from there on");
        assert!(w.packs[..2].iter().all(|p| p.ink == Ink::of(Form::Claude)), "the way has the colour of who sent it");
        let (mut p, mut out) = (crate::paint::Painter::default(), vec![0u8; 1440 * 760 * 4]);
        for _ in 0..200 {
            w.step(16.7);
            p.draw(&w, &mut out, (1440, 760), 1.0, false);
        }
        assert!(whole(&w) && w.packs.is_empty(), "nothing goes round again without a new event");
        w.pulse(&go(3));
        (0..30).for_each(|_| w.step(16.7));
        let at = w.packs.iter().find_map(|p| p.spot).map(|p| w.eye.at(p.0, p.1)).expect("it is on its way");
        assert_eq!(w.train(at.0, at.1), Some("mv/3"), "a press on it finds which one it is");
        w.packs.clear();
        w.pulse(&Pulse::Back { node: 3, says: "2".into() });
        assert_eq!(w.notes.len(), 1);
        (0..170).for_each(|_| w.step(16.7));
        assert!(w.notes.is_empty(), "what stood over it goes away by itself");
        w.moving = false;
        w.pulse(&go(3));
        // the members come to rest first
        (0..40).for_each(|_| w.step(16.7));
        let at = |w: &World| w.packs.iter().map(|p| p.spot).collect::<Vec<_>>();
        let was = at(&w);
        assert_eq!(w.packs.len(), 2, "with the motion off an arrow stands on each half of the way");
        (0..60).for_each(|_| w.step(16.7));
        assert_eq!(was, at(&w), "and nothing moves");
        p.draw(&w, &mut out, (1440, 760), 1.0, false);
        (0..120).for_each(|_| w.step(16.7));
        assert!(w.packs.is_empty() && w.stir == 0.0, "then it goes, and nothing is drawn any more");
    }
}
