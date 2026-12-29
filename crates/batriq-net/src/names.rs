//! Which names are written, and where: the picked one first, then what needs him, then the rest. No name lies over another.
use crate::body::{P, Thing, World};

#[derive(Debug, Clone, PartialEq)]
pub struct Name {
    pub node: usize,
    /// How far it stands from its thing, where its own place was taken.
    pub by: P,
    pub w: f32,
    pub small: bool,
    pub text: String,
}
/// Two ends of a long name are what tells it from others.
pub fn short(s: &str) -> String {
    let l: Vec<char> = s.chars().collect();
    if l.len() <= 26 {
        return s.into();
    }
    let (a, b): (String, String) = (l[..11].iter().collect(), l[l.len() - 12..].iter().collect());
    format!("{a}…{b}")
}
/// `f`: how big he wants the words. `wide`: what is written under each member.
pub fn lay(w: &World, f: f32, wide: &[f32]) -> Vec<Name> {
    let (c, ratio, (sw, sh)) = (w.want(), w.ratio(), w.size);
    let mut boxes: Vec<[f32; 4]> = vec![];
    let free = |b: &[[f32; 4]], x: f32, y: f32, q: f32, h: f32| {
        !b.iter().any(|b| (b[0] - x).abs() < (b[2] + q) / 2.0 && (b[1] - y).abs() < (b[3] + h) / 2.0)
    };
    let face = w.face();
    for (i, m) in w.isles.iter().enumerate() {
        let (x, y) = c.at(m.at.0, m.at.1);
        // the face, and under it the name and what he does
        let q = if i == 0 { (face * 1.3).max(96.0) } else { wide.get(i).copied().unwrap_or(110.0) };
        boxes.push([x, y + 23.0 * f, q, face + 52.0 * f]);
    }
    let mut l: Vec<usize> = (0..w.nodes.len())
        .filter(|i| {
            let n = &w.nodes[*i];
            let near = ratio > 1.5 && (n.mark != crate::Mark::Dot || ratio > 2.2);
            !n.name.is_empty() && !n.hidden && w.drawn(n) && (n.rank >= 7 || n.main && ratio > 0.72 || near)
        })
        .collect();
    l.sort_by_key(|i| (std::cmp::Reverse(w.nodes[*i].rank), !w.nodes[*i].main, *i));
    let mut out = vec![];
    // from afar each member has a few names, and more of them as one comes nearer
    let (few, mut told) = (if ratio < 1.35 { 6 } else { 70 }, vec![0; w.isles.len()]);
    for i in l {
        let n = &w.nodes[i];
        let must = n.rank >= 7;
        if told[n.isle] >= few && n.rank < 9 {
            continue;
        }
        let small = !n.main || !must && c.k < 0.52;
        let p = w.isles[n.isle].at;
        let (x, y) = c.at(p.0 + n.off.0, p.1 + n.off.1);
        let out_of = x < 30.0 || y < 62.0 || x > sw - 30.0 || y > sh - 50.0;
        if out_of || out.len() >= 70 {
            continue;
        }
        let text = short(&n.name);
        let q = text.chars().count() as f32 * if small { 6.6 } else { 7.3 } * f + if small { 34.0 } else { 58.0 };
        let h = if small { 29.0 } else { 36.0 } * f;
        let mut at = (x, y);
        if !free(&boxes, x, y, q, h) {
            let far: &[f32] = if must { &[30.0, 46.0, 64.0, 86.0, 112.0, 140.0] } else { &[30.0, 46.0, 64.0] };
            let fits = |u: f32, v: f32| {
                u > q / 2.0 + 6.0 && u < sw - q / 2.0 - 6.0 && v > 66.0 && v < sh - 60.0 && free(&boxes, u, v, q, h)
            };
            let spot = far.iter().find_map(|r| {
                let mut ring = (0..16)
                    .map(|a| (a as f32 * std::f32::consts::FRAC_PI_8).sin_cos())
                    .map(|(s, c)| (x + c * r * 1.6, y + s * r));
                ring.find(|(u, v)| fits(*u, *v))
            });
            match spot {
                Some(s) => at = s,
                None if must && n.rank >= 9 => {}
                None => continue,
            }
        }
        told[n.isle] += 1;
        boxes.push([at.0, at.1, q, h]);
        out.push(Name { node: i, by: (at.0 - x, at.1 - y), w: q, small, text });
    }
    out
}
/// The name at a place of the screen.
pub fn under(w: &World, l: &[Name], f: f32, x: f32, y: f32) -> Option<Thing> {
    let one = |n: &&Name| {
        let p = w.nodes.get(n.node).map(|q| w.eye.at(q.at.0, q.at.1));
        p.is_some_and(|p| {
            let h = if n.small { 13.0 } else { 17.0 } * f;
            (p.0 + n.by.0 - x).abs() < n.w / 2.0 && (p.1 + n.by.1 - y).abs() < h
        })
    };
    l.iter().find(one).map(|n| Thing::Node(n.node))
}
