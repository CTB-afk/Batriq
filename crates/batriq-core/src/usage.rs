//! What was used, day by day, and the limits he sets. Every number is one a program or a service gave, or one the app counted itself.
use crate::model::{Task, TaskState, Who, saved};
use serde::{Deserialize, Serialize};

saved!(
    /// What one member, or one added model, used in one project on one day.
    Use {
        /// As `2026-12-25`, by the clock of this computer.
        day: String,
        room: String,
        by: Option<Who>,
        /// The added model that wrote in his place.
        link: Option<String>,
        /// How it was called then, so that it is known after it is taken away.
        label: String,
        /// How many requests were sent, and how many of them brought nothing.
        asks: u32,
        failed: u32,
        /// How many of them told what they used.
        told: u32,
        ms: i64,
        read: Option<f64>,
        again: Option<f64>,
        wrote: Option<f64>,
        cost: Option<f64>,
        /// Letters that were not sent a second time in the same request.
        spared: u64,
    }
);
saved!(
    /// Nothing here: no limit.
    Cap { asks: Option<u32>, minutes: Option<u32>, cost: Option<f64> }
);
saved!(Budget { day: Cap, month: Cap });
impl Cap {
    pub fn none(&self) -> bool {
        self.asks.is_none() && self.minutes.is_none() && self.cost.is_none()
    }
}

/// How much is put into a task.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pace {
    #[default]
    Usual,
    /// One view before the plan, one reviewer for it, and lighter thinking. What checks the work stays.
    Saver,
    /// Longer thinking for the plan, the work and the checks, and no lighter model.
    Best,
}
impl Pace {
    pub const ALL: [Pace; 3] = [Pace::Saver, Pace::Usual, Pace::Best];
    pub fn id(self) -> &'static str {
        ["saver", "usual", "best"][Pace::ALL.iter().position(|x| *x == self).unwrap_or(1)]
    }
    pub fn read(s: &str) -> Pace {
        Pace::ALL.into_iter().find(|p| p.id() == s).unwrap_or_default()
    }
}

/// Sums of several.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sum {
    pub asks: u32,
    pub failed: u32,
    pub told: u32,
    pub ms: i64,
    pub read: f64,
    pub again: f64,
    pub wrote: f64,
    pub cost: Option<f64>,
    pub spared: u64,
}
impl Sum {
    pub fn of<'a>(l: impl IntoIterator<Item = &'a Use>) -> Sum {
        let mut s = Sum::default();
        for u in l {
            (s.asks, s.failed, s.told) = (s.asks + u.asks, s.failed + u.failed, s.told + u.told);
            (s.ms, s.spared) = (s.ms + u.ms, s.spared + u.spared);
            s.read += u.read.unwrap_or(0.0);
            s.again += u.again.unwrap_or(0.0);
            s.wrote += u.wrote.unwrap_or(0.0);
            if let Some(c) = u.cost {
                s.cost = Some(s.cost.unwrap_or(0.0) + c);
            }
        }
        s
    }
}

/// How long something like it took him before. Never a promise, and nothing when there is too little to measure by.
#[derive(Debug, Clone, PartialEq)]
pub struct Guess {
    /// From how many earlier tasks.
    pub from: usize,
    pub ms: (i64, i64),
    pub asks: (u32, u32),
    /// Only when every one of them has a cost.
    pub cost: Option<(f64, f64)>,
}
/// Fewer say nothing.
pub const LEAST: usize = 3;
const LAST: usize = 20;
/// The middle half: one strange task does not stretch it.
fn half(mut l: Vec<f64>) -> (f64, f64) {
    l.sort_by(f64::total_cmp);
    let at = |q: f64| l[((l.len() - 1) as f64 * q).round() as usize];
    (at(0.25), at(0.75))
}
fn like<'a>(all: &[&'a Task], pace: Pace, mode: &str) -> Vec<(&'a Task, f64)> {
    let mut l: Vec<_> = all
        .iter()
        .filter(|t| {
            matches!(t.status, TaskState::Done | TaskState::Attention)
                && t.pace == pace
                && t.mode == mode
                && t.turns > 0
        })
        .map(|t| (*t, crate::clock::worked(t) as f64))
        .filter(|x| x.1 > 0.0)
        .collect();
    l.sort_by(|a, b| b.0.ended.cmp(&a.0.ended));
    l.truncate(LAST);
    l
}
fn cost_of(t: &Task) -> Option<f64> {
    let l: Option<Vec<f64>> = t.spent.values().map(|s| s.cost).collect();
    l.filter(|l| !l.is_empty()).map(|l| l.iter().sum())
}
fn guess(l: &[(&Task, f64)], by: impl Fn(&Task) -> f64) -> Option<Guess> {
    if l.len() < LEAST {
        return None;
    }
    let each = |f: &dyn Fn(&(&Task, f64)) -> f64| half(l.iter().map(|x| f(x) * by(x.0)).collect());
    let (ms, asks) = (each(&|x| x.1), each(&|x| f64::from(x.0.turns)));
    let cost = l.iter().all(|x| cost_of(x.0).is_some()).then(|| each(&|x| cost_of(x.0).unwrap_or(0.0)));
    let up = |n: f64| n.ceil() as u32;
    Some(Guess { from: l.len(), ms: (ms.0 as i64, ms.1 as i64), asks: (up(asks.0), up(asks.1)), cost })
}
/// Before anything is known of it but how he wants it done.
pub fn guess_new(all: &[&Task], pace: Pace, mode: &str) -> Option<Guess> {
    guess(&like(all, pace, mode), |_| 1.0)
}
/// Once there is a plan: by how many pieces are left.
pub fn guess_left(all: &[&Task], t: &Task) -> Option<Guess> {
    let left = t.goals.iter().filter(|g| !g.done()).count() as f64;
    let l: Vec<_> =
        like(all, t.pace, &t.mode).into_iter().filter(|x| !x.0.goals.is_empty() && x.0.id != t.id).collect();
    if left == 0.0 {
        return None;
    }
    guess(&l, |x| left / x.goals.len() as f64)
}

/// The same words are not sent twice in one request: the second time only says where they are. `spared`: letters left out.
pub fn once(text: &str) -> (String, usize) {
    const LINES: usize = 8;
    const LETTERS: usize = 600;
    let l: Vec<&str> = text.split('\n').collect();
    if l.len() < LINES * 2 || text.len() < LETTERS * 2 {
        return (text.into(), 0);
    }
    let mut seen: std::collections::HashMap<&[&str], usize> = Default::default();
    let (mut out, mut spared, mut i): (Vec<String>, _, _) = (vec![], 0, 0);
    while i < l.len() {
        let here = l.get(i..i + LINES).filter(|w| w.iter().any(|x| x.trim().len() > 3));
        if let Some(from) = here.and_then(|w| seen.get(w).copied()) {
            let mut n = 0;
            while i + n < l.len() && from + n < i && l[from + n] == l[i + n] {
                n += 1;
            }
            let size: usize = l[i..i + n].iter().map(|x| x.len() + 1).sum();
            if size >= LETTERS {
                let named = |x: &str| crate::text::head(x.trim(), 60).to_string();
                let mut full = l[i..i + n].iter().filter(|x| !x.trim().is_empty());
                let a = full.next().map_or(String::new(), |x| named(x));
                let b = full.next_back().map_or(a.clone(), |x| named(x));
                out.push(format!("[{n} سطراً هنا هي نفسها المكتوبة فوق في هذا الطلب، من «{a}» إلى «{b}»]"));
                spared += size;
                i += n;
                continue;
            }
        }
        if let Some(w) = here {
            seen.entry(w).or_insert(i);
        }
        out.push(l[i].into());
        i += 1;
    }
    if spared == 0 { (text.into(), 0) } else { (out.join("\n"), spared) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Clock, Goal, Kind, Spent};

    #[test]
    fn what_was_sent_above_is_not_sent_again() {
        let file: String = (0..60).map(|i| format!("  <li class=\"row\">item number {i}</li>\n")).collect();
        let text = format!("the file\n{file}\nand its neighbour\nother\n{file}\nthe end");
        let (t, n) = once(&text);
        assert!(n > 2000 && t.len() < text.len() - 1900, "{n}");
        assert!(t.contains("«<li class=\"row\">item number 0</li>»") && t.ends_with("the end"));
        assert_eq!(t.matches("item number 30<").count(), 1);
        // one that differs in the middle is only shortened where it is the same
        let other = file.replace("number 30<", "number 31b<");
        let (t, _) = once(&format!("{file}--\n{other}"));
        assert!(t.contains("number 31b<"));
        // nothing is said twice in a short one
        assert_eq!(once("a\nb\na\nb").1, 0);
        let blank = "\n".repeat(3000);
        assert_eq!(once(&blank), (blank.clone(), 0));
    }
    fn task(min: i64, turns: u32, goals: usize, cost: Option<f64>) -> Task {
        let clock = Clock {
            k: Some(Kind::Work),
            m: Some(Who::Claude),
            at: "2026-12-01T10:00:00.000Z".into(),
            ms: min * 60_000,
            ok: true,
            ..Default::default()
        };
        let mut t = Task { status: TaskState::Done, turns, clock: Some(vec![clock]), ..Default::default() };
        t.goals = vec![Goal::default(); goals];
        t.spent.insert(Who::Claude, Spent { cost, ..Default::default() });
        t
    }
    #[test]
    fn a_guess_comes_from_what_was_done() {
        let l = [task(4, 8, 2, None), task(6, 12, 3, None), task(8, 16, 4, None), task(90, 200, 4, None)];
        let all: Vec<&Task> = l.iter().collect();
        assert_eq!(guess_new(&all[..2], Pace::Usual, ""), None, "two say nothing");
        assert_eq!(guess_new(&all, Pace::Saver, ""), None, "another way of working says nothing of this one");
        let g = guess_new(&all, Pace::Usual, "").unwrap();
        assert_eq!((g.from, g.ms, g.asks, g.cost), (4, (6 * 60_000, 8 * 60_000), (12, 16), None));
        // two minutes and four requests for each piece
        let mine = Task { id: "x".into(), goals: vec![Goal::default(); 5], ..Default::default() };
        let g = guess_left(&all[..3], &mine).unwrap();
        assert_eq!((g.ms, g.asks), ((10 * 60_000, 10 * 60_000), (20, 20)));
        let paid = [task(4, 8, 2, Some(0.1)), task(4, 8, 2, Some(0.2)), task(4, 8, 2, Some(0.3))];
        let g = guess_new(&paid.iter().collect::<Vec<_>>(), Pace::Usual, "").unwrap();
        assert!(g.cost.is_some_and(|c| c.0 <= c.1 && c.0 > 0.0));
    }
}
