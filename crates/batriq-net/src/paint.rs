//! The map as it stands this moment: shapes, threads, things, and what moves along them. Names are not drawn here.
use crate::body::{Bend, P, Pack, Thing, World, bent};
use crate::{Form, Ink, Mark};
use resvg::tiny_skia::{
    Color, FillRule, FilterQuality, LineCap, LineJoin, Paint, Path, PathBuilder, Pattern, Pixmap, PixmapMut, Rect,
    Shader, SpreadMode, Stroke, StrokeDash, Transform,
};
use std::collections::HashMap;
use std::f32::consts::TAU;

/// What is kept between two pictures.
#[derive(Default)]
pub struct Painter {
    hatch: HashMap<(Form, bool), Pixmap>,
}
/// The outline of a member's part of the map: each has one of his own, so that he is known without his colour.
fn outline(f: Form) -> Vec<P> {
    let round = |n: usize, q: &dyn Fn(usize) -> f32| {
        let at = |j: usize| (j as f32 / n as f32 * TAU - TAU / 4.0, q(j));
        (0..n).map(at).map(|(a, q)| (a.cos() * q, a.sin() * q)).collect()
    };
    match f {
        Form::Claude => round(24, &|j| if j % 2 == 1 { 0.86 } else { 0.74 }),
        Form::Chatgpt => round(6, &|_| 0.9),
        Form::Gemini => round(4, &|_| 0.98),
        _ => vec![(-0.72, -0.72), (0.72, -0.72), (0.72, 0.72), (-0.72, 0.72)],
    }
}
fn turned(f: Form) -> f32 {
    match f {
        Form::Claude => 45.0,
        Form::Chatgpt => 90.0,
        Form::Gemini => -45.0,
        _ => 20.0,
    }
}
struct Sheet<'a, 'b> {
    p: &'a mut PixmapMut<'b>,
    dark: bool,
    k: f32,
    x: f32,
    y: f32,
    /// Points of the screen for one of the window.
    z: f32,
}
impl Sheet<'_, '_> {
    fn at(&self, p: P) -> P {
        (p.0 * self.k + self.x, p.1 * self.k + self.y)
    }
    fn sees(&self, p: P, more: f32) -> bool {
        p.0 > -more && p.1 > -more && p.0 < self.p.width() as f32 + more && p.1 < self.p.height() as f32 + more
    }
    fn ink(&self, i: Ink, a: f32) -> Paint<'static> {
        let (r, g, b) = i.rgb(self.dark);
        let mut p = Paint::default();
        p.set_color_rgba8(r, g, b, (a.clamp(0.0, 1.0) * 255.0) as u8);
        p
    }
    fn fine(&mut self, i: Ink, a: f32) -> Fine<'_> {
        let (w, h) = (self.p.width() as i32, self.p.height() as i32);
        Fine { d: self.p.data_mut(), w, h, ink: i.rgb(self.dark), a: a.clamp(0.0, 1.0) }
    }
    /// A bent thread, with nothing drawn twice where its parts meet.
    fn bow(&mut self, s: &Bend, i: Ink, a: f32, wide: f32) {
        let s = s.map(|p| self.at(p));
        let wide = wide * self.z;
        let mut f = self.fine(i, a);
        let mut was = s[0];
        for j in 1..=28 {
            let p = bent(&s, j as f32 / 28.0);
            f.thread(was, p, wide);
            was = p;
        }
    }
    fn fill(&mut self, b: PathBuilder, i: Ink, a: f32) {
        if let Some(path) = b.finish().filter(|_| a > 0.004) {
            let paint = self.ink(i, a);
            self.p.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
    fn line(&mut self, b: PathBuilder, i: Ink, a: f32, width: f32, dash: Option<(f32, f32, f32)>) {
        let Some(path) = b.finish().filter(|_| a > 0.004) else { return };
        self.trace(&path, i, a, width, dash);
    }
    fn trace(&mut self, path: &Path, i: Ink, a: f32, width: f32, dash: Option<(f32, f32, f32)>) {
        let z = self.z;
        let stroke = Stroke {
            width: width * z,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            dash: dash.and_then(|(on, off, at)| StrokeDash::new(vec![on.max(0.01) * z, off * z], at * z)),
            ..Stroke::default()
        };
        let paint = self.ink(i, a);
        self.p.stroke_path(path, &paint, &stroke, Transform::identity(), None);
    }
    fn bend(&self, b: &mut PathBuilder, s: &Bend) {
        let [p, q, r, t] = s.map(|p| self.at(p));
        b.move_to(p.0, p.1);
        b.cubic_to(q.0, q.1, r.0, r.1, t.0, t.1);
    }
    fn dot(&self, b: &mut PathBuilder, p: P, r: f32) {
        b.push_circle(p.0, p.1, r * self.z);
    }
}
/// Thousands of threads and small things are put on the picture point by point: a general drawing of paths is ten times slower at it.
struct Fine<'a> {
    d: &'a mut [u8],
    w: i32,
    h: i32,
    ink: (u8, u8, u8),
    a: f32,
}
impl Fine<'_> {
    fn put(&mut self, x: i32, y: i32, cover: f32) {
        let a = (cover.clamp(0.0, 1.0) * self.a * 256.0) as i32;
        if a <= 0 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let i = ((y * self.w + x) * 4) as usize;
        // the ground is never clear, so there is nothing to keep of what is under it but its colour
        for (to, c) in self.d[i..i + 3].iter_mut().zip([self.ink.0, self.ink.1, self.ink.2]) {
            *to = (i32::from(*to) + (i32::from(c) - i32::from(*to)) * a / 256) as u8;
        }
    }
    fn thread(&mut self, a: P, b: P, wide: f32) {
        let d = (b.0 - a.0, b.1 - a.1);
        let flat = d.0.abs() >= d.1.abs();
        let turn = |p: P| if flat { p } else { (p.1, p.0) };
        let (mut a, mut b) = (turn(a), turn(b));
        if a.0 > b.0 {
            (a, b) = (b, a);
        }
        let run = b.0 - a.0;
        if run < 0.01 {
            return;
        }
        let up = (b.1 - a.1) / run;
        let half = wide / 2.0 * (1.0 + up * up).sqrt();
        let most = if flat { self.w } else { self.h };
        // a line thinner than a point is a paler one
        let (half, pale) = if half < 0.5 { (0.5, half * 2.0) } else { (half, 1.0) };
        for x in (a.0.ceil() as i32).max(0)..(b.0.ceil() as i32).min(most) {
            let y = a.1 + (x as f32 - a.0) * up;
            for j in (y - half).floor() as i32..=(y + half).ceil() as i32 {
                let c = (half + 0.5 - (j as f32 - y).abs()).clamp(0.0, 1.0) * pale;
                if flat { self.put(x, j, c) } else { self.put(j, x, c) }
            }
        }
    }
    /// `far`: how far a point is outside of the shape.
    fn small(&mut self, p: P, r: f32, far: impl Fn(f32, f32) -> f32) {
        for y in (p.1 - r - 1.0).floor() as i32..=(p.1 + r + 1.0).ceil() as i32 {
            for x in (p.0 - r - 1.0).floor() as i32..=(p.0 + r + 1.0).ceil() as i32 {
                self.put(x, y, 0.5 - far((x as f32 - p.0).abs(), (y as f32 - p.1).abs()));
            }
        }
    }
    fn mark(&mut self, m: Mark, p: P, big: f32) {
        match m {
            Mark::Dot | Mark::Disc => {
                let r = if m == Mark::Dot { 1.75 } else { 2.6 } * big;
                self.small(p, r, |x, y| x.hypot(y) - r);
            }
            Mark::Sheet => self.small(p, 4.6 * big, |x, y| (x - 4.6 * big).max(y - 2.4 * big)),
            Mark::Box => self.small(p, 3.6 * big, |x, y| (x.max(y) - 3.0 * big).abs() - 0.7 * big),
            Mark::Gem => self.small(p, 4.4 * big, |x, y| (x + y - 4.4 * big) * 0.707),
        }
    }
}

impl Painter {
    fn hatch(&mut self, f: Form, dark: bool) -> &Pixmap {
        self.hatch.entry((f, dark)).or_insert_with(|| {
            let mut p = Pixmap::new(18, 18).unwrap_or_else(|| unreachable!("18 is not nothing"));
            let (r, g, b) = Ink::of(f).rgb(dark);
            let mut ink = Paint::default();
            ink.set_color_rgba8(r, g, b, 255);
            if let Some(r) = Rect::from_xywh(7.4, 0.0, 3.2, 18.0) {
                p.fill_rect(r, &ink, Transform::identity(), None);
            }
            p
        })
    }
    /// Draws on `out`: `w` by `h` points of the screen, `z` of them for one of the window.
    pub fn draw(&mut self, w: &World, out: &mut [u8], size: (u32, u32), z: f32, dark: bool) {
        let Some(mut p) = PixmapMut::from_bytes(out, size.0, size.1) else { return };
        let (r, g, b) = Ink::Map.rgb(dark);
        p.fill(Color::from_rgba8(r, g, b, 255));
        let e = w.eye;
        let mut s = Sheet { p: &mut p, dark, k: e.k * z, x: e.x * z, y: e.y * z, z };
        let dim = 1.0 - w.dim * w.deep;
        let big = (e.k / 0.62).clamp(0.75, 1.8);
        let hot = w.hot;
        let lone = |i: usize| if w.lone.as_ref().is_some_and(|l| !l.contains(&i)) { 0.18 } else { 1.0 };
        let seen: Vec<bool> = w.nodes.iter().map(|n| !n.hidden && w.drawn(n)).collect();
        let mut lines: Vec<Vec<(P, P, bool)>> = vec![vec![]; w.isles.len()];
        for l in &w.lines {
            if !seen[l.a] || !seen[l.b] {
                continue;
            }
            let (a, b) = (s.at(w.nodes[l.a].at), s.at(w.nodes[l.b].at));
            if !s.sees(a, 0.0) && !s.sees(b, 0.0) {
                continue;
            }
            lines[w.nodes[l.a].isle].push((a, b, l.tight(w)));
        }
        for (i, m) in w.isles.iter().enumerate() {
            let mine = hot == Some(Thing::Isle(i));
            let a = lone(i) * if mine { 1.0 } else { dim };
            let ink = Ink::of(m.form);
            if i > 0 {
                self.isle(&mut s, w, i, a);
                // each main thing hangs from its member
                for n in m.own.iter().filter(|n| seen[**n] && w.nodes[**n].main && w.nodes[**n].turn < 9) {
                    lines[i].push((s.at(m.at), s.at(w.nodes[*n].at), false));
                }
            }
            for tight in [false, true] {
                let (a, wide) = if tight { (a * 0.95, 1.5 * big * z) } else { (a * 0.44, 0.8 * big * z) };
                let mut f = s.fine(ink, a);
                lines[i].iter().filter(|l| l.2 == tight).for_each(|l| f.thread(l.0, l.1, wide));
            }
            // grey until it is proven
            for n in m.own.iter().map(|n| (&w.nodes[*n], seen[*n])).filter(|n| n.1).map(|n| n.0) {
                let p = s.at(n.at);
                if s.sees(p, 20.0) {
                    let ink = if n.bad {
                        Ink::Bad
                    } else if n.proven {
                        n.ink
                    } else {
                        Ink::Soft
                    };
                    let a = a * if n.faint { 0.22 } else { 0.95 } * if n.proven || n.bad { 1.0 } else { 0.75 };
                    s.fine(ink, a).mark(n.mark, p, big * z);
                }
            }
            if i > 0 {
                let (a, wide) = if mine { (0.8, 2.0) } else { (dim * 0.34, 1.0) };
                s.bow(&w.lane(i, false), Ink::Hub, lone(i) * a, wide);
                s.bow(&w.lane(i, true), Ink::Hub, lone(i) * a, wide);
            }
        }
        self.middle(&mut s, w, dim, big);
        self.links(&mut s, w, dim);
        flow(&mut s, w, dim);
        // the ones looked at, with their own threads only
        for t in [hot, w.picked.map(Thing::Node)].into_iter().flatten() {
            let Thing::Node(n) = t else { continue };
            if !seen.get(n).copied().unwrap_or(false) {
                continue;
            }
            let a = if hot == Some(t) { w.dim } else { 0.9 * dim };
            let (o, ink) = (s.at(w.nodes[n].at), w.nodes[n].ink);
            let mut d = PathBuilder::new();
            s.dot(&mut d, o, 5.5);
            for q in w.kin(t) {
                let (p, node) = match q {
                    Thing::Node(q) if q != n && seen[q] => (w.nodes[q].at, true),
                    Thing::Isle(i) if w.nodes[n].main && i > 0 => (w.isles[i].at, false),
                    _ => continue,
                };
                let p = s.at(p);
                s.fine(ink, a).thread(o, p, 1.9 * z);
                if node {
                    s.dot(&mut d, p, 3.6);
                }
            }
            s.fill(d, ink, a);
        }
        sky(&mut s, w, dim);
    }
    /// The ground of a member, never quite still.
    fn isle(&mut self, s: &mut Sheet, w: &World, i: usize, a: f32) {
        let m = &w.isles[i];
        let t = w.clock as f32;
        let mut b = PathBuilder::new();
        for (j, (x, y)) in outline(m.form).into_iter().enumerate() {
            let wave = if w.moving { (t / 1400.0 + j as f32 * 1.7 + i as f32).sin() * 0.022 } else { 0.0 };
            let f = 1.0 + m.sway * 2.0 + wave;
            let p = s.at((m.at.0 + x * m.r.0 * f, m.at.1 + y * m.r.1 * f));
            if j == 0 { b.move_to(p.0, p.1) } else { b.line_to(p.0, p.1) }
        }
        b.close();
        if w.lite {
            return s.fill(b, Ink::of(m.form), a * 0.09);
        }
        let Some(path) = b.finish() else { return };
        let c = s.at(m.at);
        let k = s.k / 2.0;
        let place = Transform::from_translate(c.0, c.1).pre_rotate(turned(m.form)).pre_scale(k, k);
        let hatch = self.hatch(m.form, s.dark);
        let paint = Paint {
            shader: Pattern::new(hatch.as_ref(), SpreadMode::Repeat, FilterQuality::Bilinear, a * 0.34, place),
            ..Paint::default()
        };
        if !matches!(paint.shader, Shader::SolidColor(_)) {
            s.p.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
    /// Batriq in the middle, with a ray for each piece. The proven ones are lit.
    fn middle(&self, s: &mut Sheet, w: &World, dim: f32, big: f32) {
        let (done, all) = w.rays;
        if w.nodes.is_empty() {
            return;
        }
        // forty of them, as in the drawing he approved: as many are lit as the share that is proven
        let n = 40;
        let lit = (done * n).checked_div(all).unwrap_or(0);
        let turn = if w.moving { w.clock as f32 * 0.00016 } else { 0.0 };
        let c = s.at(w.isles[0].at);
        for on in [false, true] {
            let (ink, light) = if on { (Ink::Hub, dim) } else { (Ink::Soft, dim * 0.45) };
            for j in (0..n).filter(|j| (*j < lit) == on) {
                let a = j as f32 / n as f32 * TAU - TAU / 4.0 + turn;
                let q = 78.0 + (j % 3) as f32 * 9.0 + if on { w.beat * (10.0 + (j % 4) as f32 * 7.0) } else { 0.0 };
                let p = (c.0 + a.cos() * q * s.k, c.1 + a.sin() * q * s.k);
                let (wide, r) = (0.8 * s.z, big * s.z);
                s.fine(ink, light * 0.4).thread(c, p, wide);
                s.fine(ink, light).mark(Mark::Dot, p, r);
            }
        }
    }
    /// Who waits, and for what; and what went from one to another, while it is looked at.
    fn links(&self, s: &mut Sheet, w: &World, dim: f32) {
        let on = if w.moving { w.clock as f32 } else { 0.0 };
        for (a, b) in w.waits.iter().copied().take(8) {
            let near = [a, b].iter().any(|n| w.hot == Some(Thing::Node(*n)));
            let mut l = PathBuilder::new();
            if w.nodes[a].isle == w.nodes[b].isle {
                let (p, q) = (w.nodes[a].at, w.nodes[b].at);
                let bow = (-(q.1 - p.1) * 0.18, (q.0 - p.0) * 0.18);
                let c = ((p.0 + q.0) / 2.0 + bow.0, (p.1 + q.1) / 2.0 + bow.1);
                s.bend(&mut l, &[p, c, c, q]);
            } else {
                s.bend(&mut l, &w.inward(a));
                let [p, q, r, t] = w.inward(b);
                s.bend(&mut l, &[t, r, q, p]);
            }
            let a = if near { 1.0 } else { dim * 0.9 };
            s.line(l, Ink::Bad, a, 1.8, Some((6.0, 8.0, -(on / 34.0) % 14.0)));
        }
        let Some((n, from, to)) = w.way else { return };
        for (q, who) in [(w.inward(n), from), (w.outward(to), to)] {
            let ink = Ink::of(w.isles[who].form);
            for (a, wide, dash) in
                [(0.2, 9.0, None), (1.0, 2.4, None), (1.0, 7.0, Some((0.0, 26.0, -(on / 22.0) % 26.0)))]
            {
                let mut b = PathBuilder::new();
                s.bend(&mut b, &q);
                s.line(b, ink, dim * a, wide, dash);
            }
        }
    }
}
/// What is on its way, and the words of whoever is answering now. Who is not working sends nothing.
fn flow(s: &mut Sheet, w: &World, dim: f32) {
    let one = |s: &mut Sheet, p: &Pack| {
        let Some((t, light, going)) = w.along(p) else { return };
        let q = w.bend(p);
        if p.line {
            let (a, b) = (s.at(q[0]), s.at(bent(&q, t)));
            let wide = 2.2 * s.z;
            s.fine(p.ink, dim * 0.95 * light).thread(a, b, wide);
        }
        if !going {
            return;
        }
        if p.still {
            return arrow(s, p, &q, dim);
        }
        if !p.name.is_empty() {
            return train(s, p, &q, t, dim);
        }
        for j in (0..if w.lite { 1 } else { 9 }).rev() {
            let u = t - j as f32 * 0.022;
            if u >= 0.0 {
                let f = j as f32;
                let r = p.r * s.z * if j > 0 { 1.0 - f / 12.0 } else { 1.25 };
                let at = s.at(bent(&q, u));
                s.fine(p.ink, dim * if j > 0 { 0.5 * (1.0 - f / 9.0) } else { 1.0 }).mark(Mark::Dot, at, r / 1.75);
            }
        }
    };
    w.packs.iter().for_each(|p| one(s, p));
    if !w.moving {
        return;
    }
    for i in (1..w.isles.len()).filter(|i| w.isles[*i].busy) {
        let q = w.lane(i, true);
        for j in 0..9 {
            let t = (w.clock as f32 / 2100.0 + j as f32 / 9.0).fract();
            let (at, r) = (s.at(bent(&q, t)), if j % 3 == 0 { 3.8 } else { 2.4 } * s.z);
            let a = dim * (5.0 * t).min(5.0 * (1.0 - t)).min(1.0) * 0.9;
            s.fine(Ink::of(w.isles[i].form), a).mark(Mark::Dot, at, r / 1.75);
        }
    }
}
/// A journey with the motion off: the whole way, and which way it went.
fn arrow(s: &mut Sheet, p: &Pack, q: &Bend, dim: f32) {
    s.bow(q, p.ink, dim * 0.85, 2.4);
    let (a, b) = (s.at(bent(q, 0.46)), s.at(bent(q, 0.54)));
    let (d, z) = ((b.0 - a.0, b.1 - a.1), s.z);
    let n = d.0.hypot(d.1).max(0.001);
    let (x, y) = ((d.0 / n * 9.0 * z, d.1 / n * 9.0 * z), (-d.1 / n * 7.0 * z, d.0 / n * 7.0 * z));
    let c = s.at(bent(q, 0.5));
    let mut b = PathBuilder::new();
    b.move_to(c.0 + x.0, c.1 + x.1);
    b.line_to(c.0 - x.0 + y.0, c.1 - x.1 + y.1);
    b.line_to(c.0 - x.0 - y.0, c.1 - x.1 - y.1);
    b.close();
    s.fill(b, p.ink, dim);
}
/// What goes from one to another: a lit head with the sign of what it carries, and five cars that turn with the way.
/// The cars are one journey. They are not a measure of its size.
fn train(s: &mut Sheet, p: &Pack, q: &Bend, t: f32, dim: f32) {
    let b = q.map(|p| s.at(p));
    let long: f32 = (0..12)
        .map(|i| (bent(&b, i as f32 / 12.0), bent(&b, (i + 1) as f32 / 12.0)))
        .map(|(a, b)| (b.0 - a.0).hypot(b.1 - a.1))
        .sum::<f32>()
        .max(1.0);
    s.bow(q, p.ink, dim * 0.3, 1.6);
    let car = |s: &mut Sheet, u: f32, (l, h): P, a: f32| {
        let (c, to) = (bent(&b, u), (bent(&b, (u - 0.01).max(0.0)), bent(&b, (u + 0.01).min(1.0))));
        let d = (to.1.0 - to.0.0, to.1.1 - to.0.1);
        let n = d.0.hypot(d.1).max(0.001);
        let (x, y) = ((d.0 / n * l * s.z, d.1 / n * l * s.z), (-d.1 / n * h * s.z, d.0 / n * h * s.z));
        let mut b = PathBuilder::new();
        b.move_to(c.0 - x.0 - y.0, c.1 - x.1 - y.1);
        b.line_to(c.0 + x.0 - y.0, c.1 + x.1 - y.1);
        b.line_to(c.0 + x.0 + y.0, c.1 + x.1 + y.1);
        b.line_to(c.0 - x.0 + y.0, c.1 - x.1 + y.1);
        b.close();
        s.fill(b, p.ink, a);
        c
    };
    for j in (1..=5).rev() {
        let u = t - (15.0 + (j - 1) as f32 * 14.0) * s.z / long;
        if u >= 0.0 {
            car(s, u, (5.2, 3.0), dim * (0.92 - j as f32 * 0.11));
        }
    }
    let mut halo = PathBuilder::new();
    s.dot(&mut halo, bent(&b, t), 15.0);
    s.fill(halo, p.ink, dim * 0.2);
    let c = car(s, t, (9.0, 6.5), dim);
    let z = s.z * 1.05;
    s.fine(Ink::Map, dim).mark(p.of, c, z);
}
/// Rings, and what flies when two of them meet.
fn sky(s: &mut Sheet, w: &World, dim: f32) {
    let now = w.clock;
    let ring = |s: &mut Sheet, p: P, r: f32, ink: Ink, a: f32, wide: f32| {
        let mut b = PathBuilder::new();
        b.push_circle(p.0, p.1, r * s.z);
        s.line(b, ink, a, wide, None);
    };
    // what is held up breathes where it stopped, and with the motion off a still ring stands there
    for n in w.nodes.iter().filter(|n| n.bad && n.main && !n.hidden && w.drawn(n)).take(6) {
        let t = if w.moving { (now / 2200.0).fract() as f32 } else { 0.35 };
        let p = s.at(n.at);
        ring(s, p, 9.0 + 13.0 * t, Ink::Bad, dim * 0.55 * (1.0 - t), 1.6);
    }
    for r in w.rings.iter().filter(|r| r.at <= now) {
        let t = ((now - r.at) / 900.0) as f32;
        let p = s.at(w.nodes[r.node].at);
        ring(s, p, if w.nodes[r.node].main { 12.0 } else { 4.0 } + t * 20.0, r.ink, dim * (1.0 - t), 1.8);
    }
    for p in &w.sparks {
        let (at, r) = (s.at(p.at), p.r * s.z);
        s.fine(p.ink, 1.0 - (now - p.born) as f32 / p.life).mark(Mark::Dot, at, r / 1.75);
    }
    if let Some(x) = w.blast {
        let t = ((now - x.born) / 650.0) as f32;
        let q = 1.0 - (1.0 - t) * (1.0 - t);
        for f in [1.0, 0.62] {
            let r = q * (50.0 + x.hard * 3.2) * f;
            ring(s, s.at(x.at), r, Ink::Hub, (1.0 - t) * 0.9 * f, 1.0 + (1.0 - t) * 5.0 * f);
        }
    }
}
