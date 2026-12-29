//! Draws the lines in sight as a picture: colours, mixed Arabic and English, cursors and what is chosen.
//! Only what is in sight is ever laid out, so a large file costs as much as a small one.
use crate::find::Hit;
use crate::look::{Colours, Ink, Part};
use crate::text::{Doc, Pos, Sel, pos};
use parley::{
    Affinity, Alignment, AlignmentOptions, BaseDirection, Cursor, FontContext, FontFamily, FontWeight, Layout,
    LayoutContext, LineHeight, PositionedLayoutItem, Selection, StyleProperty,
};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;
use swash::FontRef;
use swash::scale::{Render, ScaleContext, Source, StrikeWith, image::Content};
use swash::zeno::{Angle, Format, Transform, Vector};

const FAMILIES: &str =
    "Cascadia Mono, Consolas, IBM Plex Sans Arabic, Segoe UI, Segoe UI Emoji, Segoe UI Symbol, monospace";
/// More of a line than this is not drawn.
pub const WIDE: usize = 20_000;
/// Lines go on under themselves only in files up to this many.
pub const WRAPS: usize = 6_000;

/// The colours of the page, from the app's own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inks {
    pub paper: Ink,
    pub text: Ink,
    pub dim: Ink,
    pub line: Ink,
    pub chosen: Ink,
    pub hit: Ink,
    pub now: Ink,
    pub accent: Ink,
    pub bad: Ink,
    pub warn: Ink,
    pub good: Ink,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub width: f32,
    pub height: f32,
    /// Points of the screen for each of ours.
    pub scale: f32,
    pub size: f32,
    /// How far down and across it is, in ours.
    pub top: f32,
    pub left: f32,
    pub wrap: bool,
    /// Written for people: each line from its own side.
    pub prose: bool,
    /// He writes in it: the cursors are drawn.
    pub live: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    New,
    Other,
    /// Lines went away over this one.
    Gone,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Fault {
    pub from: Pos,
    pub to: Pos,
    /// 1 is an error, 2 a warning, and more is a word of advice.
    pub weight: u8,
    pub text: String,
    pub by: String,
}
/// What is drawn beside the text itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct Marks<'a> {
    pub hits: &'a [Hit],
    pub now: Option<usize>,
    pub faults: &'a [Fault],
    /// Where a run stops, and whether the debugger took it.
    pub stops: &'a [(usize, bool)],
    /// The line a run is standing on.
    pub stands: Option<usize>,
    pub changed: &'a [(usize, Change)],
    /// No numbers, no marks: a page only for reading.
    pub bare: bool,
    /// Each line has its own number, sign and ground: a comparison, or what a program wrote.
    pub sides: Option<&'a [Side]>,
    /// Words that are not there yet, and come in at this place when he takes them.
    pub ghost: Option<(Pos, &'a str)>,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Side {
    pub n: Option<usize>,
    /// '+' came, '-' went, '@' is the head of a piece.
    pub sign: char,
    /// The words of it that are not as they were.
    pub strong: Vec<Range<usize>>,
    pub backs: Vec<(Range<usize>, Ink)>,
}
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub h: f32,
}
#[derive(PartialEq, Clone, Copy)]
enum Add {
    Tab,
    /// Words begin here, and a cursor at their first letter stands inside of them.
    Opens,
    Sign,
}
struct Row {
    lay: Layout<Ink>,
    /// What was added to its words so they are shown well: at which byte, and how much. A tab is one of them.
    adds: Vec<(usize, usize, Add)>,
    long: bool,
}
impl Row {
    fn shown(&self, at: usize) -> usize {
        at + self.adds.iter().take_while(|a| a.0 < at || (a.0 == at && a.2 == Add::Opens)).map(|a| a.1).sum::<usize>()
    }
    fn own(&self, shown: usize) -> usize {
        let mut back = 0;
        for (t, more, add) in &self.adds {
            let from = t + back;
            if shown <= from {
                break;
            }
            if *add == Add::Tab && shown <= from + more {
                // inside of a tab: to its nearer side
                return if shown - from < more.div_ceil(2) { *t } else { t + 1 };
            }
            if *add != Add::Tab && shown <= from + more {
                return *t;
            }
            back += more;
        }
        shown - back
    }
}
struct Glyph {
    left: i32,
    top: i32,
    w: usize,
    h: usize,
    colour: bool,
    data: Vec<u8>,
}
/// The last is the weight and its like, for a font that has them all in one.
type GlyphKey = (u64, u32, u32, u32, u8, bool, u64);
#[derive(Default)]
struct Shape {
    key: u64,
    /// The first row of every line in sight, and one past the last.
    tops: Vec<u32>,
}
pub struct Painter {
    fonts: FontContext,
    lay: LayoutContext<Ink>,
    scale: ScaleContext,
    glyphs: HashMap<GlyphKey, Option<Glyph>>,
    rows: HashMap<u64, Rc<Row>>,
    /// How many rows a line takes at this width, by its words.
    tall: HashMap<u64, u32>,
    shape: Shape,
    /// The widest line drawn so far, in ours.
    pub widest: f32,
    /// How wide a letter of code is, for its size.
    letter: f32,
}
fn arabic(c: char) -> bool {
    matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}') && c.is_alphabetic()
}
/// What stands between quotes or after the sign of a remark in a line of code: it is read as words, not as code.
fn sayings(line: &str) -> Vec<Range<usize>> {
    if line.chars().find(|c| c.is_alphabetic()).is_some_and(arabic) {
        let from = line.find(|c: char| !c.is_whitespace() && !"/*#-!<>".contains(c)).unwrap_or(0);
        let after = line[from..].trim_start_matches(|c: char| c.is_alphanumeric() || c == '_').trim_start();
        // a name of his before a sign is still code
        let said = !line[..from].trim().is_empty() || after.is_empty() || after.starts_with(|c| arabic(c) || c == '،');
        if said && !line[from..].starts_with(['"', '\'', '`']) {
            // the sign that ends the remark is not of its words
            let all = line.trim_end();
            let end =
                all.strip_suffix("*/").or_else(|| all.strip_suffix("-->")).map_or(line.len(), |s| s.trim_end().len());
            return std::iter::once(from..end.max(from)).collect();
        }
    }
    let (mut out, b, mut i) = (vec![], line.as_bytes(), 0);
    while i < b.len() {
        match b[i] {
            q @ (b'"' | b'\'' | b'`') => {
                let mut z = i + 1;
                while z < b.len() && b[z] != q {
                    z += if b[z] == b'\\' { 2 } else { 1 };
                }
                if z < b.len() {
                    out.push(i + 1..z);
                }
                // one that is not closed is only a sign
                i = if z < b.len() { z + 1 } else { i + 1 };
            }
            b'/' | b'#' | b'-' | b'<' if ["//", "/*", "# ", "-- ", "<!--"].iter().any(|s| line[i..].starts_with(s)) => {
                let from = line[i..].find(|c: char| !"/*#-!< ".contains(c)).map_or(line.len(), |n| i + n);
                let to = line[from..].find("*/").or_else(|| line[from..].find("-->")).map_or(line.len(), |n| from + n);
                let to = from + line[from..to].trim_end().len();
                out.push(from..to);
                i = to.max(i + 1);
            }
            // between two signs of a page
            b'>' => {
                let to = line[i..].find('<').map_or(line.len(), |n| i + n);
                if line[..i].contains('<') && line[i + 1..to].contains(arabic) {
                    out.push(i + 1..to);
                    i = to;
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    out.retain(|r| !r.is_empty() && line.is_char_boundary(r.start) && line.is_char_boundary(r.end));
    out
}
/// The line as it is laid out. In code the Arabic words stand where they were written: what is said goes its own way
/// between its quotes, and a name does not take the signs after it to its other side.
fn dress(text: &str, tab: usize, prose: bool) -> (String, Vec<(usize, usize, Add)>, bool) {
    let mut end = text.len().min(WIDE);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let (mut s, mut adds) = (String::with_capacity(end + 8), vec![]);
    let (mut opens, mut shuts) = (vec![], vec![]);
    if !prose && text[..end].contains(arabic) {
        for r in sayings(&text[..end]).into_iter().filter(|r| text[r.clone()].contains(arabic)) {
            opens.push(r.start);
            shuts.push(r.end);
        }
    }
    let (mut inside, mut last) = (prose, false);
    let mut sign = |s: &mut String, at: usize, c: Option<char>| {
        s.extend(c);
        adds.push(match c {
            None => (at, tab - 1, Add::Tab),
            Some('\u{2068}') => (at, 3, Add::Opens),
            Some(_) => (at, 3, Add::Sign),
        });
    };
    for (i, c) in text[..end].char_indices() {
        if shuts.contains(&i) {
            sign(&mut s, i, Some('\u{2069}'));
            inside = false;
        } else if last && !inside && !c.is_alphanumeric() && c != '_' {
            sign(&mut s, i, Some('\u{200e}'));
        }
        if opens.contains(&i) {
            sign(&mut s, i, Some('\u{2068}'));
            inside = true;
        }
        last = arabic(c) || (last && (c.is_alphanumeric() || c == '_'));
        match c {
            '\t' => {
                s.extend(std::iter::repeat_n(' ', tab));
                sign(&mut s, i, None);
            }
            // these turn what comes after them round, so the code would not be what the eye reads
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => s.push('\u{fffd}'),
            c if (c as u32) < 32 => s.push('.'),
            c => s.push(c),
        }
    }
    if shuts.contains(&end) {
        sign(&mut s, end, Some('\u{2069}'));
    }
    (s, adds, end < text.len())
}
impl Painter {
    /// `own`: fonts that come with the app.
    pub fn new(own: &[&'static [u8]]) -> Painter {
        let mut fonts = FontContext::new();
        for f in own {
            fonts.collection.register_fonts(parley::fontique::Blob::new(std::sync::Arc::new(*f)), None);
        }
        Painter {
            fonts,
            lay: LayoutContext::new(),
            scale: ScaleContext::new(),
            glyphs: HashMap::new(),
            rows: HashMap::new(),
            tall: HashMap::new(),
            shape: Shape::default(),
            widest: 0.0,
            letter: 0.0,
        }
    }
    pub fn line_height(v: &View) -> f32 {
        (v.size * 1.55 * v.scale).round() / v.scale
    }
    /// How wide one letter of code is.
    pub fn step(&mut self, v: &View) -> f32 {
        let v = View { left: 0.0, wrap: false, prose: false, ..*v };
        self.row("MMMMMMMMMM", &[], &v, [0; 4], 0.0, 4).lay.width() / v.scale / 10.0
    }
    /// The side where the numbers are.
    pub fn gutter(doc: &Doc, v: &View, bare: bool) -> f32 {
        if bare {
            return 14.0;
        }
        let digits = doc.len().to_string().len().max(3) as f32;
        (digits * v.size * 0.6 + 44.0).round()
    }
    fn room(doc: &Doc, v: &View, bare: bool) -> f32 {
        (v.width - Self::gutter(doc, v, bare) - 18.0).max(60.0)
    }
    /// The nearest size whose letters are whole points of the screen, so that all of them are equally sharp.
    fn even(&mut self, size: f32) -> f32 {
        if self.letter == 0.0 {
            let mut b = self.lay.ranged_builder(&mut self.fonts, "MMMMMMMMMM", 1.0, false);
            b.push_default(StyleProperty::FontFamily(FontFamily::Source(FAMILIES.into())));
            b.push_default(StyleProperty::FontSize(100.0));
            let mut l: Layout<Ink> = b.build("MMMMMMMMMM");
            l.break_all_lines(None);
            self.letter = (l.width() / 1000.0).clamp(0.3, 1.0);
        }
        (size * self.letter).round().max(3.0) / self.letter
    }
    fn row(&mut self, text: &str, parts: &[Part], v: &View, ink: Ink, room: f32, tab: usize) -> Rc<Row> {
        let mut h = DefaultHasher::new();
        (text, ink, (v.size * v.scale).to_bits(), v.wrap, v.prose, tab).hash(&mut h);
        if v.wrap || v.prose {
            room.to_bits().hash(&mut h);
        }
        for p in parts {
            (p.at.start, p.ink, p.bold).hash(&mut h);
        }
        let key = h.finish();
        if let Some(r) = self.rows.get(&key) {
            return r.clone();
        }
        let (shown, adds, long) = dress(text, tab, v.prose);
        let mut r = Row { lay: Layout::new(), adds, long };
        let size = if v.prose { v.size * v.scale } else { self.even(v.size * v.scale) };
        let mut b = self.lay.ranged_builder(&mut self.fonts, &shown, 1.0, false);
        b.set_base_direction(if v.prose { BaseDirection::Auto } else { BaseDirection::Ltr });
        b.push_default(StyleProperty::FontFamily(FontFamily::Source(FAMILIES.into())));
        b.push_default(StyleProperty::FontSize(size));
        b.push_default(StyleProperty::Brush(ink));
        b.push_default(StyleProperty::LineHeight(LineHeight::Absolute((Self::line_height(v) * v.scale).round())));
        // letters that join in code hide what was written
        b.push_default(StyleProperty::FontFeatures(parley::FontFeatures::Source("\"calt\" 1, \"liga\" 0".into())));
        for p in parts {
            let at = r.shown(p.at.start).min(shown.len())..r.shown(p.at.end).min(shown.len());
            if at.start < at.end && shown.is_char_boundary(at.start) && shown.is_char_boundary(at.end) {
                b.push(StyleProperty::Brush(p.ink), at.clone());
                if p.bold {
                    b.push(StyleProperty::FontWeight(FontWeight::BOLD), at);
                }
            }
        }
        b.build_into(&mut r.lay, &shown);
        let wide = room * v.scale;
        r.lay.break_all_lines(v.wrap.then_some(wide));
        if v.prose && r.lay.is_rtl() {
            // it begins from the right edge, or from its own end where it is wider
            if v.wrap || r.lay.width() < wide {
                r.lay.break_all_lines(Some(wide));
            }
            r.lay.align(Alignment::Start, AlignmentOptions::default());
        }
        let r = Rc::new(r);
        if self.rows.len() > 1500 {
            self.rows.clear();
        }
        self.rows.insert(key, r.clone());
        r
    }
    fn plain(&mut self, doc: &Doc, line: usize, v: &View, bare: bool) -> Rc<Row> {
        let room = Self::room(doc, v, bare);
        // for measuring, the colours do not matter
        self.row(doc.line(line), &[], v, [0; 4], room, Self::tab(doc))
    }
    fn tab(doc: &Doc) -> usize {
        if doc.indent == "\t" { 4 } else { doc.indent.len().clamp(2, 8) }
    }
    /// Where the rows of each line begin. Where nothing goes on under itself every line is one.
    fn shaped(&mut self, doc: &Doc, v: &View, bare: bool) -> bool {
        if !v.wrap {
            return false;
        }
        let room = Self::room(doc, v, bare);
        let mut h = DefaultHasher::new();
        (doc.state(), doc.len(), room.to_bits(), (v.size * v.scale).to_bits(), v.prose).hash(&mut h);
        for f in &doc.folds {
            f.hash(&mut h);
        }
        doc.text_mark().hash(&mut h);
        let key = h.finish();
        if self.shape.key == key {
            return true;
        }
        let mut tops = Vec::with_capacity(doc.rows() + 1);
        let mut n = 0;
        for r in 0..doc.rows() {
            tops.push(n);
            let line = doc.line(doc.line_of(r));
            // a short line is one without a look
            n += if (line.len() as f32) * v.size * 0.35 < room && !line.contains('\t') && line.is_ascii() {
                1
            } else {
                let mut h = DefaultHasher::new();
                (line, room.to_bits(), (v.size * v.scale).to_bits()).hash(&mut h);
                let k = h.finish();
                match self.tall.get(&k) {
                    Some(t) => *t,
                    None => {
                        let r = self.row(line, &[], v, [0; 4], room, Self::tab(doc));
                        let t = r.lay.len().max(1) as u32;
                        if self.tall.len() > 50_000 {
                            self.tall.clear();
                        }
                        self.tall.insert(k, t);
                        t
                    }
                }
            };
        }
        tops.push(n);
        self.shape = Shape { key, tops };
        true
    }
    /// How tall all of it is, in ours.
    pub fn tall(&mut self, doc: &Doc, v: &View, bare: bool) -> f32 {
        let rows = if self.shaped(doc, v, bare) { *self.shape.tops.last().unwrap_or(&1) as usize } else { doc.rows() };
        rows as f32 * Self::line_height(v)
    }
    fn top_of(&mut self, doc: &Doc, row: usize, v: &View, bare: bool) -> usize {
        if self.shaped(doc, v, bare) { self.shape.tops[row.min(self.shape.tops.len() - 1)] as usize } else { row }
    }
    /// The row of the file at that height, and how many of its own are over it.
    fn at_height(&mut self, doc: &Doc, n: usize, v: &View, bare: bool) -> (usize, usize) {
        if !self.shaped(doc, v, bare) {
            return (n.min(doc.rows() - 1), 0);
        }
        let t = &self.shape.tops;
        let i = t[..t.len() - 1].partition_point(|x| *x as usize <= n).saturating_sub(1);
        (i, (n - t[i] as usize).min((t[i + 1] - t[i]) as usize - 1))
    }
    fn cursor(row: &Row, at: usize) -> Cursor {
        Cursor::from_byte_index(&row.lay, row.shown(at), Affinity::Downstream)
    }
    /// Where a place is, from the top left of the text and not of what is in sight.
    pub fn spot(&mut self, doc: &Doc, p: Pos, v: &View, bare: bool) -> Spot {
        let r = self.plain(doc, p.line, v, bare);
        let top = self.top_of(doc, doc.row_of(p.line), v, bare) as f32 * Self::line_height(v);
        let b = Self::cursor(&r, p.at).geometry(&r.lay, 1.0);
        Spot { x: b.x0 as f32 / v.scale, y: top + (b.y0 as f32 / v.scale), h: Self::line_height(v) }
    }
    /// The place under a point of the view.
    pub fn hit(&mut self, doc: &Doc, x: f32, y: f32, v: &View, bare: bool) -> Pos {
        let h = Self::line_height(v);
        let n = ((y + v.top) / h).floor();
        if n < 0.0 {
            return Pos::default();
        }
        let (row, under) = self.at_height(doc, n as usize, v, bare);
        let line = doc.line_of(row);
        let r = self.plain(doc, line, v, bare);
        let x = (x - Self::gutter(doc, v, bare) + v.left) * v.scale;
        let y = (under as f32 + 0.5) * (h * v.scale).round();
        let c = Cursor::from_point(&r.lay, x, y);
        doc.sound(pos(line, r.own(c.index())))
    }
    /// Its text begins from the right, so the arrows go the other way in it.
    pub fn from_right(&mut self, doc: &Doc, line: usize, v: &View, bare: bool) -> bool {
        v.prose && self.plain(doc, line, v, bare).lay.is_rtl()
    }
    /// Every cursor so many rows up or down, as far across as it was.
    pub fn climb(&mut self, doc: &mut Doc, by: isize, stretch: bool, v: &View, bare: bool) {
        let h = Self::line_height(v);
        let all = Self::tall(self, doc, v, bare);
        let mut l = vec![];
        for s in doc.sels.clone() {
            let at = self.spot(doc, s.head, v, bare);
            let goal = s.goal.unwrap_or(at.x);
            let y = at.y + h * (by as f32 + 0.5);
            let still = View { top: 0.0, left: 0.0, ..*v };
            let head = if y < 0.0 {
                Pos::default()
            } else if y > all {
                doc.end()
            } else {
                self.hit(doc, goal + Self::gutter(doc, v, bare), y, &still, bare)
            };
            l.push(Sel { anchor: if stretch { s.anchor } else { head }, head, goal: Some(goal) });
        }
        doc.select(l);
    }
    /// One more cursor over the first of them, or under the last.
    pub fn another(&mut self, doc: &mut Doc, by: isize, v: &View, bare: bool) {
        let old = doc.sels.clone();
        let Some(end) = (if by < 0 { old.iter().min_by_key(|s| s.head) } else { old.iter().max_by_key(|s| s.head) })
        else {
            return;
        };
        doc.select(vec![*end]);
        self.climb(doc, by, false, v, bare);
        let new = doc.sels.clone();
        doc.select(old.into_iter().chain(new).collect());
    }
    /// A block of the screen: a cursor on every row between the two points.
    pub fn block(&mut self, doc: &mut Doc, a: (f32, f32), b: (f32, f32), v: &View, bare: bool) {
        let h = Self::line_height(v);
        let (from, to) = ((a.1.min(b.1) / h) as usize, (a.1.max(b.1) / h) as usize);
        let still = View { top: 0.0, ..*v };
        let mut l: Vec<Sel> = (from..=to.min(from + 2000))
            .map(|n| {
                let y = (n as f32 + 0.5) * h;
                Sel::span(self.hit(doc, a.0, y, &still, bare), self.hit(doc, b.0, y, &still, bare))
            })
            .collect();
        l.dedup_by_key(|s| (s.anchor, s.head));
        if a.1 > b.1 {
            l.reverse();
        }
        doc.select(l);
    }

    /// The picture of what is in sight, row after row of red, green, blue and full. Says whether all its colours are known.
    pub fn paint(
        &mut self,
        doc: &Doc,
        colours: &mut Colours,
        v: &View,
        m: &Marks,
        i: &Inks,
    ) -> (Vec<u8>, u32, u32, bool) {
        let s = v.scale;
        let (w, h) = ((v.width * s).round().max(1.0) as usize, (v.height * s).round().max(1.0) as usize);
        let mut p = Page { w, h, left: 0, data: i.paper.repeat(w * h) };
        let lh = Self::line_height(v);
        let row_h = (lh * s).round();
        let gutter = Self::gutter(doc, v, m.bare);
        let first = (v.top / lh).floor().max(0.0) as usize;
        let (mut row, _) = self.at_height(doc, first, v, m.bare);
        // what is shown is worked out first, for as long as nobody notices
        let from = doc.line_of(row);
        let to = doc.line_of((row + (v.height / lh) as usize + 2).min(doc.rows() - 1)) + 1;
        let known = colours.ready(doc.lines(), from..to, Duration::from_millis(12));
        let main = doc.main();
        let pair = if v.live { doc.pair() } else { None };
        let chosen: Vec<Range<Pos>> = doc.sels.iter().filter(|s| !s.empty()).map(|s| s.from()..s.to()).collect();
        let stops: HashMap<usize, bool> = m.stops.iter().copied().collect();
        let changed: HashMap<usize, Change> = m.changed.iter().copied().collect();
        let closed: HashSet<usize> = doc.folds.iter().map(|f| f.start).collect();
        let edge = (gutter * s).round() as i32;
        let room = Self::room(doc, v, m.bare);
        let baseline = (row_h * 0.5 + v.size * s * 0.34).round();
        let mut ghost = 0;
        while row < doc.rows() {
            let line = doc.line_of(row);
            let y = (self.top_of(doc, row, v, m.bare) as f32 * row_h - (v.top * s).round()) as i32;
            if y >= h as i32 {
                break;
            }
            let r = self.row(doc.line(line), colours.of(line), v, i.text, room, Self::tab(doc));
            self.widest = self.widest.max(r.lay.width() / s + 24.0);
            let tall = r.lay.len().max(1) as i32 * row_h as i32;
            let x = edge - (v.left * s).round() as i32;
            if m.stands == Some(line) {
                p.fill(0, y, w as i32, tall, i.now);
            } else if v.live && !m.bare && main.head.line == line && chosen.is_empty() {
                p.fill(edge - (6.0 * s) as i32, y, w as i32, tall, i.line);
            }
            let side = m.sides.and_then(|l| l.get(line));
            let ground = side.and_then(|x| match x.sign {
                '+' => Some(i.good),
                '-' => Some(i.bad),
                _ => None,
            });
            if let Some(ink) = ground {
                p.fill(0, y, w as i32, tall, [ink[0], ink[1], ink[2], 26]);
            } else if side.is_some_and(|x| x.sign == '@') {
                p.fill(0, y, w as i32, tall, i.line);
            }
            p.left = edge - (4.0 * s) as i32;
            let band = |p: &mut Page, a: usize, b: usize, ink: Ink, whole: bool| {
                let sel = Selection::new(
                    Self::cursor(&r, a),
                    Cursor::from_byte_index(&r.lay, r.shown(b), Affinity::Upstream),
                );
                if a < b {
                    for (b, _) in sel.geometry(&r.lay) {
                        p.fill(x + b.x0 as i32, y + b.y0 as i32, (b.x1 - b.x0).ceil() as i32, row_h as i32, ink);
                    }
                }
                if whole {
                    // the end of the line is chosen too
                    let c = Self::cursor(&r, b).geometry(&r.lay, 1.0);
                    let wide = (v.size * s * 0.5) as i32;
                    let at = if r.lay.is_rtl() { c.x0 as i32 - wide } else { c.x0 as i32 };
                    p.fill(x + at, y + c.y0 as i32, wide, row_h as i32, ink);
                }
            };
            if let Some(x) = side {
                for (r, ink) in &x.backs {
                    band(&mut p, r.start, r.end, *ink, false);
                }
                for r in &x.strong {
                    band(&mut p, r.start, r.end, ground.map_or(i.hit, |k| [k[0], k[1], k[2], 62]), false);
                }
            }
            for c in &chosen {
                if c.start.line <= line && c.end.line >= line {
                    let a = if c.start.line == line { c.start.at } else { 0 };
                    let b = if c.end.line == line { c.end.at } else { doc.line(line).len() };
                    band(&mut p, a, b, i.chosen, c.end.line > line);
                }
            }
            let near = m.hits.partition_point(|x| x.from.line < line);
            for (n, x) in m.hits.iter().enumerate().skip(near).take_while(|(_, x)| x.from.line == line) {
                band(&mut p, x.from.at, x.to.at, if m.now == Some(n) { i.now } else { i.hit }, false);
            }
            if let Some((a, b)) = pair {
                for x in [a, b].iter().filter(|x| x.line == line) {
                    band(&mut p, x.at, x.at + 1, i.hit, false);
                }
            }
            self.words(&mut p, &r, x, y, row_h, baseline);
            for f in m.faults.iter().filter(|f| f.from.line <= line && f.to.line >= line) {
                let len = doc.line(line).len();
                let a = if f.from.line == line { f.from.at.min(len) } else { 0 };
                let b = if f.to.line == line { f.to.at.min(len) } else { len };
                let ink = [i.bad, i.warn, i.dim][usize::from(f.weight.clamp(1, 3)) - 1];
                let sel = Selection::new(Self::cursor(&r, a), Self::cursor(&r, b));
                let mut l: Vec<(i32, i32, i32)> =
                    sel.geometry(&r.lay).iter().map(|(b, _)| (b.x0 as i32, b.x1 as i32, b.y0 as i32)).collect();
                if l.is_empty() {
                    let c = Self::cursor(&r, a).geometry(&r.lay, 1.0);
                    l.push((c.x0 as i32, c.x0 as i32 + (v.size * s * 0.6) as i32, c.y0 as i32));
                }
                for (a, b, top) in l {
                    p.wave(x + a, x + b, y + top + row_h as i32 - (2.0 * s).round() as i32, s, ink);
                }
            }
            if closed.contains(&line) {
                let c = Self::cursor(&r, doc.line(line).len()).geometry(&r.lay, 1.0);
                let at = x + c.x0 as i32 + (8.0 * s) as i32;
                let mid = y + c.y0 as i32 + (row_h * 0.5) as i32;
                p.round(at, mid - (6.0 * s) as i32, (24.0 * s) as i32, (12.0 * s) as i32, i.line, 5.0 * s);
                for k in 0..3 {
                    p.dot(at as f32 + (7.0 + 5.0 * k as f32) * s, mid as f32, 1.4 * s, i.dim);
                }
            }
            if r.long {
                let t = self.small("…", v, i.dim);
                let at = x + r.lay.width() as i32;
                self.words(&mut p, &t, at, y, row_h, baseline);
            }
            p.left = 0;
            if !m.bare {
                // the side: what a run stops at, the number, what changed, and what can be closed
                let mid = y as f32 + row_h * 0.5;
                if let Some(taken) = stops.get(&line) {
                    p.dot(9.0 * s, mid, 4.6 * s, i.bad);
                    if !taken {
                        p.dot(9.0 * s, mid, 2.8 * s, i.paper);
                    }
                }
                if m.stands == Some(line) {
                    p.arrow(9.0 * s, mid, 4.0 * s, i.accent, false);
                }
                let own = main.head.line == line && v.live;
                let n = match side {
                    Some(x) => x.n.map(|n| (n + 1).to_string()).unwrap_or_default(),
                    None => (line + 1).to_string(),
                };
                let n = self.small(&n, v, if own { i.text } else { i.dim });
                let at = edge - (26.0 * s) as i32 - n.lay.width() as i32;
                self.words(&mut p, &n, at, y, row_h, baseline);
                if let Some(x) = side.filter(|x| "+-".contains(x.sign)) {
                    let sign = self.small(&x.sign.to_string(), v, ground.unwrap_or(i.dim));
                    self.words(&mut p, &sign, edge - (18.0 * s) as i32, y, row_h, baseline);
                }
                match changed.get(&line) {
                    Some(Change::Gone) => p.arrow((gutter - 20.0) * s, y as f32, 3.5 * s, i.bad, false),
                    Some(c) => {
                        let ink = if *c == Change::New { i.good } else { i.accent };
                        p.fill(edge - (21.0 * s) as i32, y, (3.0 * s) as i32, tall, ink);
                    }
                    None => {}
                }
                if closed.contains(&line) {
                    p.arrow((gutter - 10.0) * s, mid, 3.5 * s, i.dim, false);
                } else if side.is_none() && doc.opens(line) {
                    p.arrow((gutter - 10.0) * s, mid, 3.5 * s, i.dim, true);
                }
            }
            if let Some((at, words)) = m.ghost.filter(|g| g.0.line == line) {
                let c = Self::cursor(&r, at.at).geometry(&r.lay, 1.0);
                let (gx, gy) = (x + c.x0 as i32, y + c.y0 as i32);
                p.left = edge - (4.0 * s) as i32;
                let ground = if v.live && chosen.is_empty() { i.line } else { [0; 4] };
                let mut far = gx;
                for (n, l) in words.split('\n').enumerate() {
                    let ink = self.small(l, v, i.dim);
                    let (at_x, at_y) = if n == 0 { (gx, gy) } else { (x, gy + n as i32 * row_h as i32) };
                    // what lies under it waits until he took it or wrote on
                    p.fill(if n == 0 { gx } else { edge - (6.0 * s) as i32 }, at_y, w as i32, row_h as i32, i.paper);
                    p.fill(if n == 0 { gx } else { edge - (6.0 * s) as i32 }, at_y, w as i32, row_h as i32, ground);
                    self.words(&mut p, &ink, at_x, at_y, row_h, baseline);
                    if n == 0 {
                        far = at_x + ink.lay.full_width() as i32;
                    }
                }
                let rest = &doc.line(line)[at.at.min(doc.line(line).len())..];
                if !rest.is_empty() {
                    let ink = self.small(rest, v, i.text);
                    self.words(&mut p, &ink, far, gy, row_h, baseline);
                }
                p.left = 0;
                ghost = words.split('\n').count() - 1;
            }
            // the last cursor is drawn by the window itself, which makes it blink
            if v.live {
                for c in doc.sels[..doc.sels.len() - 1].iter().filter(|c| c.head.line == line) {
                    let g = Self::cursor(&r, c.head.at).geometry(&r.lay, 1.0);
                    p.fill(x + g.x0 as i32, y + g.y0 as i32, (1.6 * s).ceil() as i32, row_h as i32, i.accent);
                }
            }
            row += 1;
            // the lines under the words that may come are covered by them
            row += std::mem::take(&mut ghost).min(doc.rows() - row);
        }
        (p.data, w as u32, h as u32, known)
    }
    fn small(&mut self, text: &str, v: &View, ink: Ink) -> Rc<Row> {
        let v = View { wrap: false, prose: false, ..*v };
        self.row(text, &[], &v, ink, 0.0, 4)
    }
    fn words(&mut self, p: &mut Page, r: &Row, x: i32, y: i32, row_h: f32, baseline: f32) {
        for (n, line) in r.lay.lines().enumerate() {
            let base = y + (n as f32 * row_h) as i32 + baseline as i32;
            if base < -(row_h as i32) || base > p.h as i32 + row_h as i32 {
                continue;
            }
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(run) = item else { continue };
                let ink = run.style().brush;
                let own = run.run();
                let up = run.baseline();
                let mut h = DefaultHasher::new();
                own.normalized_coords().iter().for_each(|c| c.to_bits().hash(&mut h));
                let kind = h.finish();
                for g in run.positioned_glyphs() {
                    let at = x as f32 + g.x;
                    if at > p.w as f32 {
                        break;
                    }
                    if at + g.advance < p.left as f32 - 40.0 {
                        continue;
                    }
                    let whole = at.floor();
                    let part = ((at - whole) * 4.0) as u8;
                    let font = own.font();
                    let key = (
                        font.data.id(),
                        font.index,
                        g.id,
                        own.font_size().to_bits(),
                        part,
                        own.synthesis().embolden(),
                        kind,
                    );
                    if !self.glyphs.contains_key(&key) {
                        if self.glyphs.len() > 6000 {
                            self.glyphs.clear();
                        }
                        let made = Self::glyph(&mut self.scale, &run, g.id, f32::from(part) / 4.0);
                        self.glyphs.insert(key, made);
                    }
                    if let Some(Some(i)) = self.glyphs.get(&key) {
                        p.stamp(i, whole as i32 + i.left, base + (g.y - up).round() as i32 - i.top, ink);
                    }
                }
            }
        }
    }
    fn glyph(scale: &mut ScaleContext, run: &parley::GlyphRun<Ink>, id: u32, part: f32) -> Option<Glyph> {
        let own = run.run();
        let font = FontRef::from_index(own.font().data.as_ref(), own.font().index as usize)?;
        let mut scaler = scale
            .builder(font)
            .size(own.font_size())
            .hint(false)
            .normalized_coords(own.normalized_coords().iter().map(|c| c.to_bits()))
            .build();
        let mut r = Render::new(&[Source::ColorOutline(0), Source::ColorBitmap(StrikeWith::BestFit), Source::Outline]);
        r.format(Format::Alpha).offset(Vector::new(part, 0.0));
        if own.synthesis().embolden() {
            r.embolden(own.font_size() / 40.0);
        }
        if let Some(k) = own.synthesis().skew() {
            r.transform(Some(Transform::skew(Angle::from_degrees(k), Angle::from_degrees(0.0))));
        }
        let i = r.render(&mut scaler, u16::try_from(id).ok()?)?;
        let (w, h) = (i.placement.width as usize, i.placement.height as usize);
        (w > 0 && h > 0).then_some(Glyph {
            left: i.placement.left,
            top: i.placement.top,
            w,
            h,
            colour: i.content == Content::Color,
            data: i.data,
        })
    }
}
struct Page {
    w: usize,
    h: usize,
    /// Nothing is drawn before it.
    left: i32,
    data: Vec<u8>,
}
fn mix(d: &mut [u8], ink: Ink, a: u32) {
    for k in 0..3 {
        d[k] = ((u32::from(ink[k]) * a + u32::from(d[k]) * (255 - a) + 127) / 255) as u8;
    }
}
impl Page {
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, ink: Ink) {
        let (a, b) = (x.max(self.left).max(0), (x + w).min(self.w as i32));
        for y in y.max(0)..(y + h).min(self.h as i32) {
            for x in a..b {
                let at = (y as usize * self.w + x as usize) * 4;
                mix(&mut self.data[at..at + 4], ink, u32::from(ink[3]));
            }
        }
    }
    fn at(&mut self, x: i32, y: i32, ink: Ink, cover: f32) {
        if x >= self.left.max(0) && y >= 0 && x < self.w as i32 && y < self.h as i32 && cover > 0.0 {
            let at = (y as usize * self.w + x as usize) * 4;
            mix(&mut self.data[at..at + 4], ink, (cover.min(1.0) * f32::from(ink[3])) as u32);
        }
    }
    fn dot(&mut self, x: f32, y: f32, r: f32, ink: Ink) {
        for py in (y - r) as i32 - 1..=(y + r) as i32 + 1 {
            for px in (x - r) as i32 - 1..=(x + r) as i32 + 1 {
                let d = ((px as f32 + 0.5 - x).powi(2) + (py as f32 + 0.5 - y).powi(2)).sqrt();
                self.at(px, py, ink, r - d + 0.5);
            }
        }
    }
    fn round(&mut self, x: i32, y: i32, w: i32, h: i32, ink: Ink, r: f32) {
        for py in y..y + h {
            for px in x..x + w {
                let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
                let cx = fx.clamp(x as f32 + r, (x + w) as f32 - r);
                let cy = fy.clamp(y as f32 + r, (y + h) as f32 - r);
                self.at(px, py, ink, r - ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt() + 0.5);
            }
        }
    }
    /// A small sign: to the right, or down.
    fn arrow(&mut self, x: f32, y: f32, r: f32, ink: Ink, down: bool) {
        for a in -(r as i32) - 1..=(r as i32) + 1 {
            for b in -(r as i32) - 1..=(r as i32) + 1 {
                let (along, across) = if down { (b, a) } else { (a, b) };
                let wide = r * (1.0 - (along as f32 + r * 0.5) / (r * 1.5));
                if along as f32 >= -r * 0.5 {
                    self.at(x as i32 + a, y as i32 + b, ink, wide - (across as f32).abs() + 0.5);
                }
            }
        }
    }
    fn wave(&mut self, a: i32, b: i32, y: i32, s: f32, ink: Ink) {
        for x in a..b {
            let up = ((x as f32 / (1.9 * s)).sin() * 1.2 * s).round() as i32;
            for k in 0..s.round().max(1.0) as i32 {
                self.at(x, y + up - k, ink, 0.95);
            }
        }
    }
    fn stamp(&mut self, g: &Glyph, x: i32, y: i32, ink: Ink) {
        for gy in 0..g.h {
            let py = y + gy as i32;
            if py < 0 || py >= self.h as i32 {
                continue;
            }
            for gx in 0..g.w {
                let px = x + gx as i32;
                if px < self.left.max(0) || px >= self.w as i32 {
                    continue;
                }
                let at = (py as usize * self.w + px as usize) * 4;
                if g.colour {
                    let c = &g.data[(gy * g.w + gx) * 4..][..4];
                    mix(&mut self.data[at..at + 4], [c[0], c[1], c[2], 255], u32::from(c[3]));
                } else {
                    let a = u32::from(g.data[gy * g.w + gx]);
                    if a > 0 {
                        mix(&mut self.data[at..at + 4], ink, a);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub const INKS: Inks = Inks {
        paper: [30, 32, 36, 255],
        text: [220, 220, 220, 255],
        dim: [120, 124, 130, 255],
        line: [255, 255, 255, 14],
        chosen: [70, 110, 190, 130],
        hit: [200, 160, 60, 90],
        now: [230, 150, 40, 110],
        accent: [240, 130, 80, 255],
        bad: [240, 90, 80, 255],
        warn: [230, 180, 60, 255],
        good: [90, 190, 110, 255],
    };
    fn view() -> View {
        View {
            width: 700.0,
            height: 420.0,
            scale: 1.5,
            size: 13.0,
            top: 0.0,
            left: 0.0,
            wrap: false,
            prose: false,
            live: true,
        }
    }
    fn painter() -> Painter {
        Painter::new(&[include_bytes!("../../../desktop/ui/fonts/PlexArabic-Regular.ttf")])
    }
    const CODE: &str = "fn main() {\n\tlet سعر = 12; // السعر بالريال price\n\tprintln!(\"مرحبا {}\", سعر);\n}\n\nlet s = \"😀 a\u{202e}b\";";
    #[test]
    fn every_place_is_found_again_under_its_point() {
        let mut p = painter();
        for (v, text) in [
            (view(), CODE.to_string()),
            (
                View { wrap: true, prose: true, width: 260.0, ..view() },
                format!(
                    "عنوان طويل بالعربي فيه English words وأرقام 123 {}\nplain line\n\nآخر سطر",
                    "كلمة ".repeat(40)
                ),
            ),
        ] {
            let d = Doc::new(&text);
            for line in 0..d.len() {
                let mut at = pos(line, 0);
                while at.line == line {
                    let s = p.spot(&d, at, &v, false);
                    let g = Painter::gutter(&d, &v, false);
                    // its own point, from either side, is it or stands at the same point
                    let near = [0.4, -0.4].map(|x| p.hit(&d, s.x + g + x, s.y + s.h / 2.0, &v, false));
                    let same = |q: Pos, p: &mut Painter| {
                        let o = p.spot(&d, q, &v, false);
                        q == at || ((o.x - s.x).abs() < 1.5 && (o.y - s.y).abs() < 1.0)
                    };
                    assert!(near.iter().any(|q| same(*q, &mut p)), "{at:?} {s:?} {near:?} {:?}", d.line(line));
                    let next = d.after(at);
                    if next == at {
                        break;
                    }
                    at = next;
                }
            }
        }
    }
    #[test]
    fn arabic_in_code_stays_where_it_was_written() {
        let (mut p, v) = (painter(), view());
        let d = Doc::new(
            "let سعر = 12; // السعر price\nsay(\"مرحبا {}\", اسم, 5);\n<b>نص</b>\n\tسعر\t= 1;\n// تعليق (مهم)، 5",
        );
        let mut x = |line: usize, what: &str| p.spot(&d, pos(line, d.line(line).find(what).unwrap()), &v, false).x;
        assert!(x(0, "سعر") < x(0, "=") && x(0, "=") < x(0, "12") && x(0, "12") < x(0, "//"));
        assert!(x(0, "//") < x(0, "price"));
        assert!(x(1, "{}") < x(1, "\",") && x(1, "\",") < x(1, ", 5") && x(1, ", 5") < x(1, "5"));
        assert!(x(2, "<b>") < x(2, "</b>") && x(3, "=") < x(3, "1"));
        let l = ["5", "(", "تعليق"].map(|w| x(4, w));
        assert!(l[0] < l[1] && l[1] < l[2], "words go their own way: {l:?}");
    }
    #[test]
    fn up_and_down_keep_the_column() {
        let (mut p, v) = (painter(), view());
        let mut d = Doc::new("abcdef\nab\nabcdef");
        d.select(vec![Sel::at(pos(0, 5))]);
        p.climb(&mut d, 1, false, &v, false);
        assert_eq!(d.main().head, pos(1, 2));
        p.climb(&mut d, 1, false, &v, false);
        assert_eq!(d.main().head, pos(2, 5));
        p.climb(&mut d, 1, true, &v, false);
        assert_eq!((d.main().anchor, d.main().head), (pos(2, 5), pos(2, 6)));
        d.select(vec![Sel::at(pos(0, 1))]);
        p.another(&mut d, 1, &v, false);
        p.another(&mut d, 1, &v, false);
        d.insert("X");
        assert_eq!(d.text(), "aXbcdef\naXb\naXbcdef");
        assert!(p.from_right(&Doc::new("مرحبا"), 0, &View { prose: true, ..v }, false));
    }
    /// Draws one, and leaves the picture where it can be looked at when it is asked for.
    #[test]
    fn a_page_is_drawn() {
        let mut p = painter();
        let mut d = Doc::new(&format!("{CODE}\n{}", "    if a > 1 { go(\"نص\") }\n        deeper();\n".repeat(20)));
        d.select(vec![Sel::span(pos(1, 5), pos(2, 11)), Sel::at(pos(4, 0)), Sel::at(pos(6, 8))]);
        d.fold(8);
        let mut c = Colours::new("a.rs", 100, true);
        c.ready(d.lines(), 0..60, Duration::from_secs(20));
        let faults = [Fault { from: pos(2, 11), to: pos(2, 20), weight: 1, text: String::new(), by: String::new() }];
        let hits = crate::find::in_lines(d.lines(), &regex::Regex::new("deeper").unwrap());
        let m = Marks {
            faults: &faults,
            hits: &hits,
            now: Some(1),
            stops: &[(1, true), (3, false)],
            stands: Some(3),
            changed: &[(1, Change::New), (2, Change::Other), (5, Change::Gone)],
            bare: false,
            sides: None,
            ghost: Some((pos(0, 4), "ab()\nif x {")),
        };
        let (px, w, h, known) = p.paint(&d, &mut c, &view(), &m, &INKS);
        assert!(known && px.len() == (w * h * 4) as usize);
        let own = px.chunks(4).filter(|c| c[..3] != INKS.paper[..3]).count();
        assert!(own > 9000, "{own}");
        if let Some(f) = std::env::var_os("BATRIQ_PICTURE") {
            let mut out =
                format!("P7\nWIDTH {w}\nHEIGHT {h}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n").into_bytes();
            out.extend(px);
            std::fs::write(f, out).unwrap();
        }
        // a second time everything is known
        let t = std::time::Instant::now();
        for i in 0..20 {
            p.paint(&d, &mut c, &View { top: i as f32, ..view() }, &m, &INKS);
        }
        println!("{:?} a picture", t.elapsed() / 20);
    }
    #[test]
    fn a_large_file_is_drawn_as_quickly() {
        let mut p = painter();
        let text = "let value = compute(سطر, 42); // remark\n".repeat(100_000);
        let d = Doc::new(&text);
        let mut c = Colours::new("a.js", text.len(), true);
        let h = Painter::line_height(&view());
        p.paint(&d, &mut c, &view(), &Marks::default(), &INKS);
        let t = std::time::Instant::now();
        for i in 0..10 {
            p.paint(&d, &mut c, &View { top: h * 9_000.0 * i as f32, ..view() }, &Marks::default(), &INKS);
        }
        println!("{:?} a picture", t.elapsed() / 10);
        assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
        assert_eq!(p.hit(&d, 5.0, 3.0, &View { top: h * 99_000.0, ..view() }, false).line, 99_000);
    }
}
