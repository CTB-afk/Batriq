//! Two changes to one text put together, by the text both began from. Where they touch the same lines nobody but the owner decides.
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// Both agree, or only one of them touched it.
    One(String),
    /// Both changed the same place, each in a way of his own.
    Two { base: String, mine: String, theirs: String },
}
fn lines(s: &str) -> Vec<&str> {
    s.split_inclusive('\n').collect()
}
/// For every line of `a`, the line of `b` that is the same one. Always in order.
fn same(a: &[&str], b: &[&str]) -> Vec<Option<usize>> {
    let mut out = vec![None; a.len()];
    let s = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let e = a[s..].iter().rev().zip(b[s..].iter().rev()).take_while(|(x, y)| x == y).count();
    (0..s).for_each(|i| out[i] = Some(i));
    (0..e).for_each(|i| out[a.len() - 1 - i] = Some(b.len() - 1 - i));
    let (x, y) = (&a[s..a.len() - e], &b[s..b.len() - e]);
    if x.len() * y.len() <= 4_000_000 {
        let w = y.len() + 1;
        let mut t = vec![0u32; (x.len() + 1) * w];
        for i in (0..x.len()).rev() {
            for j in (0..y.len()).rev() {
                t[i * w + j] =
                    if x[i] == y[j] { t[(i + 1) * w + j + 1] + 1 } else { t[(i + 1) * w + j].max(t[i * w + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < x.len() && j < y.len() {
            if x[i] == y[j] {
                out[s + i] = Some(s + j);
                (i, j) = (i + 1, j + 1);
            } else if t[(i + 1) * w + j] >= t[i * w + j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
        return out;
    }
    // too long for that: only lines that stand once in both hold them together
    let once = |l: &[&str]| {
        let mut m: HashMap<String, (usize, usize)> = HashMap::new();
        l.iter().enumerate().for_each(|(i, x)| {
            let e = m.entry((*x).into()).or_insert((0, i));
            e.0 += 1;
        });
        m
    };
    let (p, q) = (once(x), once(y));
    let mut last = 0;
    for (i, l) in x.iter().enumerate() {
        if let (Some((1, _)), Some((1, j))) = (p.get(*l), q.get(*l))
            && *j >= last
        {
            out[s + i] = Some(s + j);
            last = j + 1;
        }
    }
    out
}
fn unix(s: &str) -> String {
    s.replace("\r\n", "\n")
}
/// The parts in order. The three are read with the same line ends; `whole` puts back the ones `mine` had.
pub fn merge(base: &str, mine: &str, theirs: &str) -> Vec<Part> {
    let (base, mine, theirs) = (unix(base), unix(mine), unix(theirs));
    let (o, a, b) = (lines(&base), lines(&mine), lines(&theirs));
    let (ma, mb) = (same(&o, &a), same(&o, &b));
    let mut out: Vec<Part> = vec![];
    let one = |s: String, out: &mut Vec<Part>| match out.last_mut() {
        _ if s.is_empty() => {}
        Some(Part::One(x)) => x.push_str(&s),
        _ => out.push(Part::One(s)),
    };
    let (mut i, mut x, mut y) = (0, 0, 0);
    loop {
        // the next line all three have
        let next = (i..o.len()).find(|&k| ma[k].is_some_and(|p| p >= x) && mb[k].is_some_and(|q| q >= y));
        let (k, p, q) = next.map_or((o.len(), a.len(), b.len()), |k| (k, ma[k].unwrap_or(0), mb[k].unwrap_or(0)));
        let (was, his, hers) = (o[i..k].concat(), a[x..p].concat(), b[y..q].concat());
        if his == hers || hers == was {
            one(his, &mut out);
        } else if his == was {
            one(hers, &mut out);
        } else {
            out.push(Part::Two { base: was, mine: his, theirs: hers });
        }
        if next.is_none() {
            return out;
        }
        one(o[k].into(), &mut out);
        (i, x, y) = (k + 1, p + 1, q + 1);
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Take {
    Mine,
    Theirs,
    Both,
}
pub fn clashes(l: &[Part]) -> usize {
    l.iter().filter(|p| matches!(p, Part::Two { .. })).count()
}
/// The text with an answer for each place both touched, in their order. `like`: whose line ends it gets.
pub fn whole(l: &[Part], takes: &[Take], like: &str) -> String {
    let mut takes = takes.iter();
    let mut out = String::new();
    for p in l {
        match p {
            Part::One(s) => out.push_str(s),
            Part::Two { mine, theirs, .. } => match takes.next().unwrap_or(&Take::Mine) {
                Take::Mine => out.push_str(mine),
                Take::Theirs => out.push_str(theirs),
                Take::Both => {
                    out.push_str(mine);
                    if !mine.is_empty() && !mine.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str(theirs);
                }
            },
        }
    }
    if like.contains("\r\n") { out.replace('\n', "\r\n") } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: &str = "one\ntwo\nthree\nfour\nfive\nsix\nseven\n";
    #[test]
    fn changes_apart_come_together() {
        let mine = BASE.replace("two", "TWO");
        let theirs = BASE.replace("six\n", "six\nsix and a half\n");
        let l = merge(BASE, &mine, &theirs);
        assert_eq!(clashes(&l), 0);
        assert_eq!(whole(&l, &[], &mine), "one\nTWO\nthree\nfour\nfive\nsix\nsix and a half\nseven\n");
        // the same whichever side each stands on
        assert_eq!(whole(&merge(BASE, &theirs, &mine), &[], ""), whole(&l, &[], ""));
    }
    #[test]
    fn the_same_place_waits_for_him() {
        let (mine, theirs) = (BASE.replace("four", "4"), BASE.replace("four", "IV").replace("one", "ONE"));
        let l = merge(BASE, &mine, &theirs);
        assert_eq!(clashes(&l), 1);
        assert_eq!(whole(&l, &[Take::Mine], ""), "ONE\ntwo\nthree\n4\nfive\nsix\nseven\n");
        assert_eq!(whole(&l, &[Take::Theirs], ""), theirs);
        assert_eq!(whole(&l, &[Take::Both], ""), "ONE\ntwo\nthree\n4\nIV\nfive\nsix\nseven\n");
    }
    #[test]
    fn nothing_is_lost_or_made_up() {
        assert_eq!(merge(BASE, BASE, BASE), [Part::One(BASE.into())]);
        assert_eq!(whole(&merge(BASE, "", BASE), &[], ""), "");
        assert_eq!(clashes(&merge("", "a\n", "b\n")), 1, "both made it new");
        assert_eq!(clashes(&merge("", "a\n", "a\n")), 0, "the same thing twice is one");
        // he took a line away that the other changed
        assert_eq!(clashes(&merge("a\nb\nc\n", "a\nc\n", "a\nB\nc\n")), 1);
        // line ends alone are not a change
        let crlf = BASE.replace('\n', "\r\n");
        let l = merge(&crlf, &crlf.replace("two", "2"), &BASE.replace("six", "6"));
        assert_eq!(clashes(&l), 0);
        assert_eq!(whole(&l, &[], &crlf), "one\r\n2\r\nthree\r\nfour\r\nfive\r\n6\r\nseven\r\n");
        // no line end at the end of the text
        assert_eq!(whole(&merge("a\nb", "a\nb", "a\nc"), &[], ""), "a\nc");
    }
    #[test]
    fn a_very_long_text_is_put_together_too() {
        let base: String = (0..5000).map(|i| format!("line {i}\n")).collect();
        let mine = base.replace("line 10\n", "mine\n").replace("line 4000\n", "");
        let theirs = base.replace("line 2500\n", "theirs\n").replace("line 60\n", "line 60\nnew\n");
        let l = merge(&base, &mine, &theirs);
        let out = whole(&l, &[], "");
        assert_eq!(clashes(&l), 0);
        assert!(
            out.contains("mine\n") && out.contains("theirs\n") && out.contains("new\n") && !out.contains("line 4000\n")
        );
    }
}
