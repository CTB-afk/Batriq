//! A file while it is being written: its lines, where the cursors are, and the way back from every change.
use std::cmp::Ordering;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// A place in the text: the line, and the byte in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PartialOrd, Ord, Hash)]
pub struct Pos {
    pub line: usize,
    pub at: usize,
}
pub fn pos(line: usize, at: usize) -> Pos {
    Pos { line, at }
}
/// One cursor. Between its two ends is what is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sel {
    pub anchor: Pos,
    pub head: Pos,
    /// How far across it was when it began to go up or down.
    pub goal: Option<f32>,
}
impl Sel {
    pub fn at(p: Pos) -> Sel {
        Sel { anchor: p, head: p, goal: None }
    }
    pub fn span(a: Pos, b: Pos) -> Sel {
        Sel { anchor: a, head: b, goal: None }
    }
    pub fn from(&self) -> Pos {
        self.anchor.min(self.head)
    }
    pub fn to(&self) -> Pos {
        self.anchor.max(self.head)
    }
    pub fn empty(&self) -> bool {
        self.anchor == self.head
    }
}
/// These words in place of what is between the two.
#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub from: Pos,
    pub to: Pos,
    pub text: String,
}
impl Edit {
    pub fn new(from: Pos, to: Pos, text: impl Into<String>) -> Edit {
        Edit { from, to, text: text.into() }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Typed,
    Erased,
    Other,
}
#[derive(Debug, Clone)]
struct Step {
    /// What takes it back, in the order it is done.
    back: Vec<Edit>,
    before: Vec<Sel>,
    after: Vec<Sel>,
    kind: Kind,
    /// The state of the text before it.
    was: u64,
}
/// Where to go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    Left,
    Right,
    WordLeft,
    WordRight,
    Home,
    End,
    Top,
    Bottom,
}
#[derive(Debug, Default)]
pub struct Doc {
    lines: Vec<String>,
    pub crlf: bool,
    pub bom: bool,
    pub sels: Vec<Sel>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Every state of the text has its own number, and going back gives the number back.
    state: u64,
    next: u64,
    saved: u64,
    /// The first line that changed since somebody last asked.
    touched: Option<usize>,
    /// Lines that are closed: the first stays in sight and the others, to the last, do not.
    pub folds: Vec<Range<usize>>,
    sealed: bool,
    changes: usize,
    /// How far in one step goes, as the file itself does it.
    pub indent: String,
}
const DEEP: usize = 2000;

/// Where `p` is once this was done.
fn moved(p: Pos, from: Pos, to: Pos, end: Pos) -> Pos {
    if p <= from {
        p
    } else if p < to {
        end
    } else if p.line == to.line {
        pos(end.line, end.at + p.at - to.at)
    } else {
        pos(p.line + end.line - to.line, p.at)
    }
}
#[derive(PartialEq, Clone, Copy)]
enum Sort {
    Space,
    Word,
    Mark,
}
fn sort(g: &str) -> Sort {
    match g.chars().next() {
        Some(c) if c.is_whitespace() => Sort::Space,
        Some(c) if c.is_alphanumeric() || c == '_' => Sort::Word,
        _ => Sort::Mark,
    }
}
fn split(s: &str) -> impl Iterator<Item = &str> {
    s.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l))
}
/// How the file itself goes in: tabs, or so many spaces.
fn own_indent(lines: &[String]) -> String {
    let (mut tabs, mut by) = (0, [0usize; 9]);
    let mut last = 0;
    for l in lines.iter().take(2000).filter(|l| !l.trim().is_empty()) {
        if l.starts_with('\t') {
            tabs += 1;
            continue;
        }
        let n = l.len() - l.trim_start_matches(' ').len();
        let step = n.abs_diff(last);
        if (2..=8).contains(&step) {
            by[step] += 1;
        }
        last = n;
    }
    let best = (2..=8).max_by_key(|n| (by[*n], 9 - n)).filter(|n| by[*n] > 0);
    match best {
        Some(n) if by[n] >= tabs => " ".repeat(n),
        _ if tabs > 0 => "\t".into(),
        _ => "  ".into(),
    }
}
impl Doc {
    pub fn new(text: &str) -> Doc {
        let (bom, text) = text.strip_prefix('\u{feff}').map_or((false, text), |t| (true, t));
        let crlf = text.find('\n').is_some_and(|i| text[..i].ends_with('\r'));
        let lines: Vec<String> = split(text).map(String::from).collect();
        let indent = own_indent(&lines);
        Doc { lines, crlf, bom, indent, sels: vec![Sel::default()], next: 1, ..Default::default() }
    }
    /// All of it, as it is written to the disk.
    pub fn text(&self) -> String {
        let end = if self.crlf { "\r\n" } else { "\n" };
        let mut s = String::with_capacity(self.lines.iter().map(|l| l.len() + 2).sum::<usize>() + 3);
        if self.bom {
            s.push('\u{feff}');
        }
        for (i, l) in self.lines.iter().enumerate() {
            if i > 0 {
                s += end;
            }
            s += l;
        }
        s
    }
    pub fn lines(&self) -> &[String] {
        &self.lines
    }
    pub fn len(&self) -> usize {
        self.lines.len()
    }
    pub fn is_empty(&self) -> bool {
        self.lines.iter().all(String::is_empty)
    }
    pub fn line(&self, i: usize) -> &str {
        self.lines.get(i).map_or("", String::as_str)
    }
    pub fn end(&self) -> Pos {
        let n = self.lines.len() - 1;
        pos(n, self.lines[n].len())
    }
    pub fn state(&self) -> u64 {
        self.state
    }
    pub fn dirty(&self) -> bool {
        self.state != self.saved
    }
    pub fn was_saved(&mut self, state: u64) {
        self.saved = state;
        self.sealed = true;
    }
    /// It is not as it is on the disk: what was not saved is brought back.
    pub fn unsaved(&mut self) {
        self.saved = u64::MAX;
    }
    pub fn touched(&mut self) -> Option<usize> {
        self.touched.take()
    }
    /// The nearest place that is there.
    pub fn sound(&self, p: Pos) -> Pos {
        let line = p.line.min(self.lines.len() - 1);
        let l = &self.lines[line];
        let mut at = if p.line > line { l.len() } else { p.at.min(l.len()) };
        while !l.is_char_boundary(at) {
            at -= 1;
        }
        pos(line, at)
    }
    pub fn slice(&self, from: Pos, to: Pos) -> String {
        if from.line == to.line {
            return self.lines[from.line][from.at..to.at].into();
        }
        let mut s = self.lines[from.line][from.at..].to_string();
        for l in &self.lines[from.line + 1..to.line] {
            s.push('\n');
            s += l;
        }
        s.push('\n');
        s + &self.lines[to.line][..to.at]
    }

    // ---- changing it ----
    /// Puts one in, and gives where it ends and what takes it back.
    fn put(&mut self, e: &Edit) -> (Pos, Edit) {
        let old = self.slice(e.from, e.to);
        let mut new: Vec<String> = split(&e.text).map(String::from).collect();
        let n = new.len();
        let end = if n == 1 {
            pos(e.from.line, e.from.at + new[0].len())
        } else {
            pos(e.from.line + n - 1, new[n - 1].len())
        };
        let tail = self.lines[e.to.line][e.to.at..].to_string();
        new[0].insert_str(0, &self.lines[e.from.line][..e.from.at]);
        new[n - 1] += &tail;
        if n == 1 && e.from.line == e.to.line {
            self.lines[e.from.line] = new.remove(0);
        } else {
            self.lines.splice(e.from.line..=e.to.line, new);
        }
        self.changes += 1;
        self.touched = Some(self.touched.map_or(e.from.line, |t| t.min(e.from.line)));
        for f in &mut self.folds {
            // a change inside of what is closed opens it
            if e.from.line <= f.start && e.to.line <= f.start {
                let by = end.line as isize - e.to.line as isize;
                *f = (f.start as isize + by) as usize..(f.end as isize + by) as usize;
            } else if e.from.line < f.end {
                *f = 0..0;
            }
        }
        self.folds.retain(|f| !f.is_empty());
        (end, Edit { from: e.from, to: end, text: old })
    }
    /// Does all of these as one step. They are places of the text as it is now, and none reaches into another.
    /// Gives where each ends.
    pub fn apply(&mut self, edits: Vec<Edit>) -> Vec<Pos> {
        self.change(edits, Kind::Other, None)
    }
    fn change(&mut self, mut edits: Vec<Edit>, kind: Kind, after: Option<Vec<Sel>>) -> Vec<Pos> {
        edits.sort_by_key(|e| e.from);
        let mut had = Pos::default();
        edits.retain(|e| {
            let good = e.from >= had && e.from <= e.to;
            if good {
                had = e.to;
            }
            good && (e.from != e.to || !e.text.is_empty())
        });
        if edits.is_empty() {
            return vec![];
        }
        let before = self.sels.clone();
        let (mut ends, mut back): (Vec<Pos>, Vec<Edit>) = (vec![], vec![]);
        for e in edits.iter().rev() {
            let (end, b) = self.put(e);
            for p in &mut ends {
                *p = moved(*p, e.from, e.to, end);
            }
            for s in &mut self.sels {
                s.anchor = moved(s.anchor, e.from, e.to, end);
                s.head = moved(s.head, e.from, e.to, end);
                s.goal = None;
            }
            ends.push(end);
            back.push(b);
        }
        ends.reverse();
        back.reverse();
        if let Some(l) = after {
            self.sels = l.iter().map(|s| Sel::span(self.sound(s.anchor), self.sound(s.head))).collect();
        }
        if kind != Kind::Other {
            self.sels = ends.iter().map(|e| Sel::at(*e)).collect();
        }
        self.tidy();
        self.redo.clear();
        let step = Step { back, before, after: self.sels.clone(), kind, was: self.state };
        self.state = self.next;
        self.next += 1;
        // a word that is typed goes back as a word
        let joins = !self.sealed
            && kind != Kind::Other
            && edits.iter().all(|e| !e.text.contains('\n') && e.from.line == e.to.line)
            && !(kind == Kind::Typed && edits[0].text.starts_with(char::is_whitespace));
        match self.undo.last_mut() {
            Some(s) if joins && s.kind == kind && s.after == step.before && s.back.len() % edits.len() == 0 => {
                s.back.splice(0..0, step.back);
                s.after = step.after;
            }
            _ => self.undo.push(step),
        }
        if self.undo.len() > DEEP {
            self.undo.remove(0);
        }
        self.sealed = false;
        ends
    }
    fn travel(&mut self, back: bool) -> bool {
        let Some(s) = (if back { &mut self.undo } else { &mut self.redo }).pop() else { return false };
        let mut again = vec![];
        for e in &s.back {
            again.push(self.put(e).1);
        }
        again.reverse();
        self.sels = s.before.clone();
        let now = Step { back: again, before: s.after, after: s.before, kind: s.kind, was: self.state };
        self.state = s.was;
        (if back { &mut self.redo } else { &mut self.undo }).push(now);
        self.sealed = true;
        true
    }
    pub fn undo(&mut self) -> bool {
        self.travel(true)
    }
    pub fn redo(&mut self) -> bool {
        self.travel(false)
    }
    /// What is typed next does not go back with what was typed before.
    pub fn seal(&mut self) {
        self.sealed = true;
    }

    // ---- the cursors ----
    /// In order, and those that reach into each other are one. The last he made stays the last.
    fn tidy(&mut self) {
        let main = *self.sels.last().unwrap_or(&Sel::default());
        let mut l = std::mem::take(&mut self.sels);
        l.sort_by(|a, b| a.from().cmp(&b.from()).then(a.to().cmp(&b.to())));
        let mut out: Vec<Sel> = vec![];
        for s in l {
            match out.last_mut() {
                Some(p)
                    if s.from() < p.to()
                        || s.from() == p.from()
                        || (s.from() == p.to() && (s.empty() || p.empty())) =>
                {
                    let (from, to) = (p.from(), p.to().max(s.to()));
                    let down = p.head >= p.anchor && s.head >= s.anchor;
                    *p = if down { Sel::span(from, to) } else { Sel::span(to, from) };
                }
                _ => out.push(s),
            }
        }
        let i = out.iter().position(|s| s.from() <= main.head && main.head <= s.to()).unwrap_or(out.len() - 1);
        let last = out.remove(i);
        out.push(last);
        self.sels = out;
    }
    pub fn main(&self) -> Sel {
        *self.sels.last().unwrap_or(&Sel::default())
    }
    pub fn select(&mut self, l: Vec<Sel>) {
        let l: Vec<Sel> =
            l.into_iter().map(|s| Sel { anchor: self.sound(s.anchor), head: self.sound(s.head), ..s }).collect();
        self.sels = if l.is_empty() { vec![Sel::default()] } else { l };
        self.sealed = true;
        self.tidy();
        // where he stands is always in sight
        let at: Vec<usize> = self.sels.iter().map(|s| s.head.line).collect();
        self.folds.retain(|f| !at.iter().any(|l| *l > f.start && *l < f.end));
    }
    pub fn all(&mut self) {
        self.select(vec![Sel::span(Pos::default(), self.end())]);
    }
    /// The last place before this one.
    pub fn before(&self, p: Pos) -> Pos {
        match self.line(p.line)[..p.at].graphemes(true).next_back() {
            Some(g) => pos(p.line, p.at - g.len()),
            None if p.line > 0 => pos(p.line - 1, self.line(p.line - 1).len()),
            None => p,
        }
    }
    pub fn after(&self, p: Pos) -> Pos {
        match self.line(p.line)[p.at..].graphemes(true).next() {
            Some(g) => pos(p.line, p.at + g.len()),
            None if p.line + 1 < self.len() => pos(p.line + 1, 0),
            None => p,
        }
    }
    fn word_before(&self, p: Pos) -> Pos {
        if p.at == 0 {
            return self.before(p);
        }
        let mut at = p.at;
        let mut of = None;
        for g in self.line(p.line)[..p.at].graphemes(true).rev() {
            let s = sort(g);
            match of {
                None if s != Sort::Space => of = Some(s),
                Some(o) if o != s => break,
                _ => {}
            }
            at -= g.len();
        }
        pos(p.line, at)
    }
    fn word_after(&self, p: Pos) -> Pos {
        let l = self.line(p.line);
        if p.at == l.len() {
            return self.after(p);
        }
        let mut at = p.at;
        let mut of = None;
        for g in l[p.at..].graphemes(true) {
            let s = sort(g);
            match of {
                None if s != Sort::Space => of = Some(s),
                Some(o) if o != s => break,
                _ => {}
            }
            at += g.len();
        }
        pos(p.line, at)
    }
    /// The word he is on. Empty where there is none.
    pub fn word(&self, p: Pos) -> Range<usize> {
        let l = self.line(p.line);
        let is = |g: &str| sort(g) == Sort::Word;
        let from = p.at - l[..p.at].graphemes(true).rev().take_while(|g| is(g)).map(str::len).sum::<usize>();
        let to = p.at + l[p.at..].graphemes(true).take_while(|g| is(g)).map(str::len).sum::<usize>();
        from..to
    }
    pub fn go(&mut self, to: Go, stretch: bool) {
        let l = self.sels.clone();
        let l = l.into_iter().map(|s| {
            // out of what is chosen, to its side
            if !stretch && !s.empty() && matches!(to, Go::Left | Go::Right) {
                return Sel::at(if to == Go::Left { s.from() } else { s.to() });
            }
            let p = s.head;
            let line = self.line(p.line);
            let head = match to {
                Go::Left => self.before(p),
                Go::Right => self.after(p),
                Go::WordLeft => self.word_before(p),
                Go::WordRight => self.word_after(p),
                Go::Home => {
                    // to the first letter, and from there to the edge
                    let first = line.len() - line.trim_start().len();
                    pos(p.line, if p.at == first { 0 } else { first })
                }
                Go::End => pos(p.line, line.len()),
                Go::Top => Pos::default(),
                Go::Bottom => self.end(),
            };
            Sel { anchor: if stretch { s.anchor } else { head }, head, goal: None }
        });
        let l = l.collect();
        self.select(l);
    }

    // ---- writing ----
    /// Types it at every cursor.
    pub fn insert(&mut self, text: &str) {
        let l = self.sels.iter().map(|s| Edit::new(s.from(), s.to(), text)).collect();
        self.change(l, Kind::Typed, None);
    }
    /// One key of his. A bracket or a quote closes itself where nothing follows, goes round what is chosen, and is not
    /// written twice. `quotes`: those that do so here.
    pub fn key(&mut self, text: &str, quotes: &str) {
        let Some(c) = text
            .chars()
            .next()
            .filter(|c| text.len() == c.len_utf8() && ("()[]{}".contains(*c) || quotes.contains(*c)))
        else {
            return self.insert(text);
        };
        let shut = match c {
            '(' => ')',
            '[' => ']',
            '{' => '}',
            c => c,
        };
        let opens = "([{".contains(c);
        let quote = quotes.contains(c);
        if (opens || quote) && self.sels.iter().all(|s| !s.empty()) {
            let l = self
                .sels
                .iter()
                .flat_map(|s| [Edit::new(s.from(), s.from(), c), Edit::new(s.to(), s.to(), shut)])
                .collect();
            self.change(l, Kind::Other, None);
            return self.step_back(|s| {
                *(if s.anchor > s.head { &mut s.head } else { &mut s.anchor }) = pos(s.from().line, s.from().at + 1)
            });
        }
        let every = |f: &dyn Fn(&str, &str) -> bool| {
            self.sels
                .iter()
                .all(|s| s.empty() && f(&self.line(s.head.line)[..s.head.at], &self.line(s.head.line)[s.head.at..]))
        };
        let count = |s: &str, c: char| s.chars().filter(|x| *x == c).count();
        // the one that is there already is only gone over
        let there = |a: &str, z: &str| {
            z.starts_with(c)
                && if quote {
                    count(a, c) % 2 == 1 && count(z, c) % 2 == 1
                } else {
                    let open = [('(', ')'), ('[', ']'), ('{', '}')].iter().find(|x| x.1 == c).map_or('\0', |x| x.0);
                    count(a, open) + count(z, open) == count(a, c) + count(z, c)
                }
        };
        if !opens && every(&there) {
            self.sealed = true;
            self.sels.iter_mut().for_each(|s| *s = Sel::at(pos(s.head.line, s.head.at + 1)));
            return;
        }
        let bare = |a: &str, z: &str| {
            z.chars().next().is_none_or(|n| n.is_whitespace() || ")]};,".contains(n))
                && (opens
                    || (count(a, c) % 2 == 0
                        && count(z, c) % 2 == 0
                        && !a.ends_with(|p: char| p.is_alphanumeric() || p == '_' || p == '\\' || p == c)))
        };
        if (opens || quote) && every(&bare) {
            let l = self.sels.iter().map(|s| Edit::new(s.head, s.head, format!("{c}{shut}"))).collect();
            self.change(l, Kind::Typed, None);
            return self.step_back(|s| *s = Sel::at(pos(s.head.line, s.head.at - 1)));
        }
        self.insert(text);
    }
    /// Where the cursors stand after what has just been done.
    fn step_back(&mut self, f: impl Fn(&mut Sel)) {
        self.sels.iter_mut().for_each(f);
        if let Some(s) = self.undo.last_mut() {
            s.after = self.sels.clone();
        }
    }
    /// What was copied: a line of it for every cursor when there are as many.
    pub fn paste(&mut self, text: &str) {
        self.sealed = true;
        let text = text.replace("\r\n", "\n");
        let parts: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
        let mut l = self.sels.clone();
        l.sort_by_key(Sel::from);
        let each = l.len() > 1 && parts.len() == l.len();
        let edits = l.iter().enumerate().map(|(i, s)| Edit::new(s.from(), s.to(), if each { parts[i] } else { &text }));
        self.change(edits.collect(), Kind::Typed, None);
        self.sealed = true;
    }
    /// What he copies: what is chosen, or the whole line where nothing is.
    pub fn copied(&self) -> String {
        let mut l = self.sels.clone();
        l.sort_by_key(Sel::from);
        if l.iter().all(Sel::empty) {
            return l.iter().map(|s| format!("{}\n", self.line(s.head.line))).collect();
        }
        l.iter().filter(|s| !s.empty()).map(|s| self.slice(s.from(), s.to())).collect::<Vec<_>>().join("\n")
    }
    pub fn cut(&mut self) -> String {
        let t = self.copied();
        if self.sels.iter().all(Sel::empty) {
            self.drop_lines()
        } else {
            self.erase(Go::Left)
        }
        t
    }
    /// A new line that begins as far in as this one, and further after what opens a block.
    pub fn enter(&mut self) {
        let mut inside = false;
        let l = self.sels.iter().map(|s| {
            let line = &self.line(s.from().line)[..s.from().at];
            let base: String = line.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            let opens = line.trim_end().ends_with(['{', '(', '[', ':', '>']) && !line.trim_end().ends_with("=>");
            let opens = opens && !(line.trim_end().ends_with('>') && !line.contains('<'));
            let next = self.line(s.to().line)[s.to().at..].trim_start().to_string();
            let closes =
                next.starts_with(['}', ')', ']']) || (next.starts_with("</") && line.trim_end().ends_with('>'));
            let deep = if opens { self.indent.as_str() } else { "" };
            inside = opens && closes;
            let more = if inside { format!("\n{base}") } else { String::new() };
            Edit::new(s.from(), s.to(), format!("\n{base}{deep}{more}"))
        });
        let l: Vec<Edit> = l.collect();
        let one = l.len() == 1 && inside;
        let ends = self.change(l, Kind::Typed, None);
        if let (true, Some(e)) = (one, ends.first()) {
            let line = e.line - 1;
            self.sels = vec![Sel::at(pos(line, self.line(line).len()))];
            if let Some(s) = self.undo.last_mut() {
                s.after = self.sels.clone();
            }
        }
        self.sealed = true;
    }
    pub fn erase(&mut self, to: Go) {
        let l = self.sels.iter().map(|s| {
            if !s.empty() {
                return Edit::new(s.from(), s.to(), "");
            }
            let p = s.head;
            let o = match to {
                Go::Right => self.after(p),
                Go::WordLeft => self.word_before(p),
                Go::WordRight => self.word_after(p),
                Go::Home => pos(p.line, 0),
                Go::End => pos(p.line, self.line(p.line).len()),
                _ => {
                    // the spaces before the first letter go a step at a time
                    let head = &self.line(p.line)[..p.at];
                    let n = self.indent.len();
                    let rest = &self.line(p.line)[p.at..];
                    if ["()", "[]", "{}", "\"\"", "''", "``"]
                        .iter()
                        .any(|x| head.ends_with(&x[..1]) && rest.starts_with(&x[1..]))
                    {
                        // both of an empty pair
                        return Edit::new(pos(p.line, p.at - 1), pos(p.line, p.at + 1), "");
                    }
                    if !head.is_empty() && !self.indent.starts_with('\t') && head.bytes().all(|b| b == b' ') {
                        pos(p.line, (head.len() - 1) / n * n)
                    } else {
                        self.before(p)
                    }
                }
            };
            Edit::new(p.min(o), p.max(o), "")
        });
        let mut l: Vec<Edit> = l.collect();
        l.sort_by_key(|e| e.from);
        for i in 1..l.len() {
            let to = l[i - 1].to;
            l[i].from = l[i].from.max(to);
        }
        let l = l.into_iter().filter(|e| e.from < e.to).collect();
        self.change(l, Kind::Erased, None);
    }
    /// The lines the cursors touch.
    fn touched_lines(&self) -> Vec<usize> {
        let mut l: Vec<usize> = vec![];
        for s in &self.sels {
            let last = if s.to().at == 0 && s.to().line > s.from().line { s.to().line - 1 } else { s.to().line };
            l.extend(s.from().line..=last);
        }
        l.sort_unstable();
        l.dedup();
        l
    }
    /// One step in. A choice of several lines goes in whole; a cursor only puts the spaces.
    pub fn deeper(&mut self) {
        if self.sels.iter().all(|s| s.from().line == s.to().line) {
            let w = self.indent.len();
            let one = |s: &Sel| {
                let text = if self.indent == "\t" {
                    "\t".to_string()
                } else {
                    let across = self.line(s.from().line)[..s.from().at].chars().count();
                    " ".repeat(w - across % w)
                };
                Edit::new(s.from(), s.to(), text)
            };
            let l = self.sels.iter().map(one).collect();
            self.change(l, Kind::Typed, None);
            return;
        }
        let l = self.touched_lines().into_iter().filter(|i| !self.line(*i).is_empty());
        let l: Vec<Edit> = l.map(|i| Edit::new(pos(i, 0), pos(i, 0), self.indent.clone())).collect();
        self.apply(l);
    }
    pub fn shallower(&mut self) {
        let n = self.indent.len();
        let l = self.touched_lines().into_iter().filter_map(|i| {
            let l = self.line(i);
            let cut = if l.starts_with('\t') { 1 } else { l.bytes().take(n).take_while(|b| *b == b' ').count() };
            (cut > 0).then(|| Edit::new(pos(i, 0), pos(i, cut), ""))
        });
        let l: Vec<Edit> = l.collect();
        self.apply(l);
    }
    pub fn drop_lines(&mut self) {
        let mut l: Vec<Range<usize>> = vec![];
        for i in self.touched_lines() {
            match l.last_mut() {
                Some(r) if r.end == i => r.end = i + 1,
                _ => l.push(i..i + 1),
            }
        }
        let n = self.len();
        let l = l.into_iter().map(|r| {
            if r.end < n {
                Edit::new(pos(r.start, 0), pos(r.end, 0), "")
            } else if r.start > 0 {
                Edit::new(pos(r.start - 1, self.line(r.start - 1).len()), self.end(), "")
            } else {
                Edit::new(Pos::default(), self.end(), "")
            }
        });
        let l: Vec<Edit> = l.collect();
        self.apply(l);
        self.sealed = true;
    }
    /// The same lines once more, under them or over them.
    pub fn twice(&mut self) {
        let l = self.touched_lines();
        let (Some(a), Some(b)) = (l.first().copied(), l.last().copied()) else { return };
        let t = self.slice(pos(a, 0), pos(b, self.line(b).len()));
        // the cursor goes with the new ones
        self.apply(vec![Edit::new(pos(a, 0), pos(a, 0), format!("{t}\n"))]);
        self.sealed = true;
    }
    /// Lines change places with the one over them or under them.
    pub fn shift(&mut self, down: bool) {
        let l = self.touched_lines();
        let (Some(a), Some(b)) = (l.first().copied(), l.last().copied()) else { return };
        if (down && b + 1 >= self.len()) || (!down && a == 0) {
            return;
        }
        let to = |p: Pos| pos(if down { p.line + 1 } else { p.line - 1 }, p.at);
        let after = self.sels.iter().map(|s| Sel::span(to(s.anchor), to(s.head))).collect();
        let (from, end, text) = if down {
            let t = self.slice(pos(a, 0), pos(b, self.line(b).len()));
            (a, b + 1, format!("{}\n{t}", self.line(b + 1)))
        } else {
            let t = self.slice(pos(a, 0), pos(b, self.line(b).len()));
            (a - 1, b, format!("{t}\n{}", self.line(a - 1)))
        };
        let e = Edit::new(pos(from, 0), pos(end, self.line(end).len()), text);
        self.change(vec![e], Kind::Other, Some(after));
    }
    /// Puts the sign of a remark before the lines, or takes it away when all of them have it. `sign`: before, and after.
    pub fn remark(&mut self, sign: (&str, &str)) {
        let l: Vec<usize> = self.touched_lines().into_iter().filter(|i| !self.line(*i).trim().is_empty()).collect();
        let (a, z) = sign;
        let has = |i: usize| {
            let t = self.line(i).trim();
            t.starts_with(a) && t.ends_with(z)
        };
        let mut out = vec![];
        if l.iter().all(|i| has(*i)) {
            for i in l {
                let t = self.line(i);
                let at = t.len() - t.trim_start().len();
                let cut = a.len() + usize::from(t[at + a.len()..].starts_with(' '));
                out.push(Edit::new(pos(i, at), pos(i, at + cut), ""));
                if !z.is_empty() {
                    let end = t.trim_end().len();
                    let from = (end - z.len()).max(at + cut);
                    let from = if from > at + cut && t[..from].ends_with(' ') { from - 1 } else { from };
                    out.push(Edit::new(pos(i, from), pos(i, end), ""));
                }
            }
        } else {
            let at = l.iter().map(|i| self.line(*i).len() - self.line(*i).trim_start().len()).min().unwrap_or(0);
            for i in l {
                out.push(Edit::new(pos(i, at), pos(i, at), format!("{a} ")));
                if !z.is_empty() {
                    let end = pos(i, self.line(i).trim_end().len());
                    out.push(Edit::new(end, end, format!(" {z}")));
                }
            }
        }
        self.apply(out);
    }

    // ---- more than one cursor ----
    /// The next place that says what is chosen gets a cursor too. With nothing chosen, first the word.
    pub fn next_same(&mut self) {
        let m = self.main();
        if m.empty() {
            let w = self.word(m.head);
            if !w.is_empty() {
                let l = m.head.line;
                let mut all = self.sels.clone();
                all.pop();
                all.push(Sel::span(pos(l, w.start), pos(l, w.end)));
                self.select(all);
            }
            return;
        }
        let want = self.slice(m.from(), m.to());
        if want.contains('\n') {
            return;
        }
        let n = self.len();
        let taken: Vec<Pos> = self.sels.iter().map(Sel::from).collect();
        for k in 0..=n {
            let i = (m.to().line + k) % n;
            let l = self.line(i);
            let from = if k == 0 { m.to().at } else { 0 };
            for (at, _) in l[from..].match_indices(&want) {
                let p = pos(i, from + at);
                if !taken.contains(&p) {
                    let mut all = self.sels.clone();
                    all.push(Sel::span(p, pos(i, p.at + want.len())));
                    self.select(all);
                    return;
                }
            }
        }
    }
    pub fn one_cursor(&mut self) {
        let m = self.main();
        self.select(vec![if self.sels.len() > 1 { m } else { Sel::at(m.head) }]);
    }

    // ---- brackets and closing ----
    /// The bracket he is beside, and the one that goes with it.
    pub fn pair(&self) -> Option<(Pos, Pos)> {
        const ALL: &[u8] = b"()[]{}";
        let p = self.main().head;
        let l = self.line(p.line).as_bytes();
        let is = |at: usize| l.get(at).and_then(|b| ALL.iter().position(|x| x == b));
        let (at, k) = match (is(p.at), p.at.checked_sub(1).and_then(|a| is(a).map(|k| (a, k)))) {
            (_, Some(x)) => x,
            (Some(k), None) => (p.at, k),
            _ => return None,
        };
        let (own, other) = (ALL[k], ALL[k ^ 1]);
        let (mut deep, mut seen) = (0i32, 0usize);
        let mut check = |line: usize, i: usize, b: u8| {
            seen += 1;
            if b == own {
                deep += 1;
            } else if b == other {
                deep -= 1;
                if deep == 0 {
                    return Some(pos(line, i));
                }
            }
            None
        };
        let near = 3000;
        if k % 2 == 0 {
            for i in p.line..(p.line + near).min(self.len()) {
                let l = self.line(i).as_bytes();
                for (x, b) in l.iter().enumerate().skip(if i == p.line { at } else { 0 }) {
                    if let Some(e) = check(i, x, *b) {
                        return Some((pos(p.line, at), e));
                    }
                }
            }
        } else {
            for i in (p.line.saturating_sub(near)..=p.line).rev() {
                let l = self.line(i).as_bytes();
                let to = if i == p.line { at + 1 } else { l.len() };
                for (x, b) in l[..to].iter().enumerate().rev() {
                    if let Some(e) = check(i, x, *b) {
                        return Some((pos(p.line, at), e));
                    }
                }
            }
        }
        None
    }
    fn deep(&self, i: usize) -> Option<usize> {
        let l = self.line(i);
        let t = l.trim_start();
        (!t.is_empty()).then(|| l[..l.len() - t.len()].chars().map(|c| if c == '\t' { 4 } else { 1 }).sum())
    }
    /// A new one for every change, whatever way it went.
    pub fn text_mark(&self) -> usize {
        self.changes
    }
    /// Something under it is further in, so it can be closed. Looks a little way only.
    pub fn opens(&self, line: usize) -> bool {
        let Some(own) = self.deep(line) else { return false };
        (line + 1..self.len().min(line + 12)).find_map(|i| self.deep(i)).is_some_and(|d| d > own)
    }
    /// The lines under this one that are further in, if it can be closed.
    pub fn block(&self, line: usize) -> Option<Range<usize>> {
        let own = self.deep(line)?;
        let mut last = line;
        for i in line + 1..self.len() {
            match self.deep(i) {
                Some(d) if d <= own => break,
                Some(_) => last = i,
                None => {}
            }
        }
        (last > line).then_some(line..last + 1)
    }
    pub fn fold(&mut self, line: usize) {
        if let Some(i) = self.folds.iter().position(|f| f.start == line) {
            self.folds.remove(i);
        } else if let Some(f) = self.block(line) {
            for s in &mut self.sels {
                if s.head.line > f.start && s.head.line < f.end {
                    *s = Sel::at(pos(f.start, self.lines[f.start].len()));
                }
            }
            self.folds.retain(|x| x.start < f.start || x.start >= f.end);
            self.folds.push(f);
            self.folds.sort_by_key(|f| f.start);
            self.tidy();
        }
    }
    /// Everything on the outer level, closed or open.
    pub fn fold_all(&mut self, on: bool) {
        self.folds.clear();
        let mut i = 0;
        while on && i < self.len() {
            match self.block(i) {
                Some(f) if f.len() > 2 => {
                    i = f.end;
                    self.fold(f.start);
                }
                _ => i += 1,
            }
        }
    }
    fn hidden(&self) -> impl Iterator<Item = &Range<usize>> {
        let mut to = 0;
        self.folds.iter().filter(move |f| {
            let own = f.start >= to;
            if own {
                to = f.end;
            }
            own
        })
    }
    /// How many rows are in sight when what is closed is closed.
    pub fn rows(&self) -> usize {
        self.len() - self.hidden().map(|f| f.len() - 1).sum::<usize>()
    }
    pub fn row_of(&self, line: usize) -> usize {
        let over = self.hidden().take_while(|f| f.start < line);
        line - over.map(|f| line.min(f.end - 1).saturating_sub(f.start)).sum::<usize>()
    }
    pub fn line_of(&self, row: usize) -> usize {
        let mut line = row;
        for f in self.hidden() {
            if f.start >= line {
                break;
            }
            line += f.len() - 1;
        }
        line.min(self.len() - 1)
    }

    // ---- places as others count them ----
    /// The same place counted in halves of UTF-16, as language servers do.
    pub fn wide(&self, p: Pos) -> (usize, usize) {
        (p.line, self.line(p.line)[..p.at].encode_utf16().count())
    }
    pub fn narrow(&self, line: usize, at: usize) -> Pos {
        if line >= self.len() {
            return self.end();
        }
        let mut n = 0;
        for (i, c) in self.line(line).char_indices() {
            if n >= at {
                return pos(line, i);
            }
            n += c.len_utf16();
        }
        pos(line, self.line(line).len())
    }
}
impl PartialOrd<Range<Pos>> for Pos {
    fn partial_cmp(&self, r: &Range<Pos>) -> Option<Ordering> {
        Some(if *self < r.start {
            Ordering::Less
        } else if *self >= r.end {
            Ordering::Greater
        } else {
            Ordering::Equal
        })
    }
}
impl PartialEq<Range<Pos>> for Pos {
    fn eq(&self, r: &Range<Pos>) -> bool {
        r.contains(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(s: &str) -> Doc {
        Doc::new(s)
    }
    #[test]
    fn it_is_written_as_it_was_read() {
        for s in ["", "a", "a\n", "a\r\nب\r\n", "\u{feff}x\n\ny", "\n\n"] {
            assert_eq!(doc(s).text(), s);
        }
        assert_eq!(doc("a\n\tb\n\tc").indent, "\t");
        assert_eq!(doc("a\n    b\n        c\n    d").indent, "    ");
    }
    #[test]
    fn typing_and_going_back() {
        let mut d = doc("let x = 1;");
        d.select(vec![Sel::at(pos(0, 4))]);
        for c in ["م", "ر", "ح", "ب", "ا"] {
            d.insert(c);
        }
        assert_eq!(d.line(0), "let مرحباx = 1;");
        d.erase(Go::Left);
        d.erase(Go::Left);
        assert!(d.dirty());
        assert_eq!(d.line(0), "let مرحx = 1;");
        d.undo();
        assert_eq!(d.line(0), "let مرحباx = 1;");
        d.undo();
        assert_eq!(
            (d.line(0), d.dirty()),
            ("let x = 1;", false),
            "a word goes back as one, and then it is as it was saved"
        );
        d.redo();
        d.redo();
        assert_eq!(d.line(0), "let مرحx = 1;");
        assert!(!d.redo());
    }
    #[test]
    fn a_bracket_closes_itself() {
        let write = |d: &mut Doc, s: &str| s.chars().for_each(|c| d.key(&c.to_string(), "\"'`"));
        let mut d = doc("");
        write(&mut d, "f(\"س\", [1])");
        assert_eq!(d.text(), "f(\"س\", [1])", "what is written over is not written twice");
        write(&mut d, "; don't");
        assert_eq!(d.text(), "f(\"س\", [1]); don't", "an apostrophe is not a quote");
        let mut d = doc("");
        write(&mut d, "a(");
        assert_eq!((d.text().as_str(), d.main().head), ("a()", pos(0, 2)));
        d.erase(Go::Left);
        assert_eq!(d.text(), "a");
        d.undo();
        assert_eq!(d.text(), "a()");
        // not where a word follows
        let mut d = doc("abc");
        write(&mut d, "(");
        assert_eq!(d.text(), "(abc");
        // round what is chosen, at every place
        let mut d = doc("one two one");
        d.select(vec![Sel::at(pos(0, 1))]);
        d.next_same();
        d.next_same();
        write(&mut d, "[");
        assert_eq!(d.text(), "[one] two [one]");
        assert_eq!(d.copied(), "one\none");
        d.undo();
        assert_eq!(d.text(), "one two one");
        let mut d = doc("x\nx");
        d.select(vec![Sel::at(pos(0, 1)), Sel::at(pos(1, 1))]);
        write(&mut d, "(1)");
        assert_eq!(d.text(), "x(1)\nx(1)");
    }
    #[test]
    fn many_cursors_write_together() {
        let mut d = doc("one two one\none");
        d.select(vec![Sel::at(pos(0, 1))]);
        d.next_same();
        d.next_same();
        d.next_same();
        d.next_same();
        assert_eq!(d.sels.len(), 3);
        d.insert("واحد");
        d.insert("!");
        assert_eq!(d.text(), "واحد! two واحد!\nواحد!");
        d.erase(Go::WordLeft);
        assert_eq!(d.text(), "واحد two واحد\nواحد");
        while d.undo() {}
        assert_eq!(d.text(), "one two one\none");
        d.paste("a\nb\nc");
        assert_eq!(d.text(), "a two b\nc", "a line for each");
    }
    #[test]
    fn lines_as_a_whole() {
        let mut d = doc("a {\n}\nc");
        d.select(vec![Sel::at(pos(0, 3))]);
        d.enter();
        d.insert("b");
        assert_eq!(d.text(), "a {\n  b\n}\nc");
        d.shift(true);
        assert_eq!(d.text(), "a {\n}\n  b\nc");
        d.shift(false);
        d.twice();
        assert_eq!(d.text(), "a {\n  b\n  b\n}\nc");
        d.remark(("//", ""));
        assert_eq!(d.line(2), "  // b");
        d.remark(("//", ""));
        d.remark(("<!--", "-->"));
        assert_eq!(d.line(2), "  <!-- b -->");
        d.remark(("<!--", "-->"));
        assert_eq!(d.line(2), "  b");
        d.drop_lines();
        d.all();
        d.deeper();
        assert_eq!(d.text(), "  a {\n    b\n  }\n  c");
        d.shallower();
        assert_eq!(d.text(), "a {\n  b\n}\nc");
        let mut e = doc("f({})");
        e.select(vec![Sel::at(pos(0, 3))]);
        e.enter();
        assert_eq!((e.text().as_str(), e.main().head), ("f({\n  \n})", pos(1, 2)));
        assert_eq!(doc("(a[b]\n)").pair(), Some((pos(0, 0), pos(1, 0))));
    }
    #[test]
    fn closing_a_block() {
        let mut d = doc("a\n  b\n    c\n  d\ne\n  f");
        d.fold(0);
        assert_eq!((d.rows(), d.row_of(4), d.line_of(1), d.line_of(2)), (3, 1, 4, 5));
        d.select(vec![Sel::at(pos(4, 0))]);
        d.insert("x\n");
        assert_eq!((d.rows(), d.line_of(1)), (4, 4), "what is under it changed, and it stays closed");
        d.select(vec![Sel::at(pos(0, 0))]);
        d.insert("y\n");
        assert_eq!((d.rows(), d.line_of(2)), (5, 5));
        d.select(vec![Sel::at(pos(3, 0))]);
        assert_eq!(d.rows(), 8, "going into it opens it");
        d.fold_all(true);
        assert!(d.rows() < 8);
    }
    #[test]
    fn places_as_others_count_them() {
        let d = doc("a😀ب\nx");
        assert_eq!(d.wide(pos(0, 5)), (0, 3));
        assert_eq!(d.narrow(0, 3), pos(0, 5));
        assert_eq!(d.narrow(9, 9), d.end());
    }
    /// Whatever is done, going all the way back gives the first text, and all the way on gives the last.
    #[test]
    fn nothing_is_lost_on_the_way_back() {
        let mut seed = 7u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for round in 0..40 {
            let first = "fn main() {\n  let كلمة = 1; // 😀\n\n  go(كلمة);\n}\nنهاية";
            let mut d = doc(first);
            for _ in 0..80 {
                let n = 1 + next(3);
                let l = (0..n)
                    .map(|_| {
                        let mut p = || d.sound(pos(next(d.len()), next(24)));
                        if round % 2 == 0 { Sel::at(p()) } else { Sel::span(p(), p()) }
                    })
                    .collect();
                match next(12) {
                    0 | 1 => d.select(l),
                    2 => d.insert("م"),
                    3 => d.insert("ab\nc"),
                    4 => d.erase(Go::Left),
                    5 => d.erase(Go::WordRight),
                    6 => d.enter(),
                    7 => d.deeper(),
                    8 => d.shift(next(2) == 0),
                    9 => d.twice(),
                    10 => d.drop_lines(),
                    _ => {
                        d.undo();
                    }
                }
                let line = next(d.len());
                d.fold(line);
                assert!((0..d.rows()).all(|r| d.row_of(d.line_of(r)) == r));
                assert!(d.sels.iter().all(|s| d.sound(s.head) == s.head && d.sound(s.anchor) == s.anchor));
            }
            while d.redo() {}
            let last = d.text();
            while d.undo() {}
            assert_eq!(d.text(), first);
            assert!(!d.dirty());
            while d.redo() {}
            assert_eq!(d.text(), last);
        }
    }
    #[test]
    fn a_large_file_stays_quick() {
        let text = "  let value = compute(سطر, 42); // remark\n".repeat(200_000);
        let t = std::time::Instant::now();
        let mut d = doc(&text);
        for i in 0..200 {
            d.select(vec![Sel::at(pos(i * 900, 5))]);
            d.insert("x\n");
        }
        while d.undo() {}
        assert_eq!(d.len(), 200_001);
        assert!(t.elapsed().as_secs() < 8, "{:?}", t.elapsed());
    }
}
