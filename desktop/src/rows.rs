//! A page as a list of pieces. Written away from the screen, compared with what is there, and only what changed is drawn again.
use crate::md;
use crate::pages::board::{Lane, One};
use crate::pages::map::{Spot, Wire};
use crate::pictures::{self, Picture};
use batriq_core::words::now;
use batriq_ui::{
    Act as ActUi, Block, Card, Cell as CellUi, Lane as LaneUi, Mark, Pic as PicUi, Spot as SpotUi, Tick, Wire as WireUi,
};
use slint::{Model, ModelNotify, ModelRc, ModelTracker, SharedString, StyledText, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

/// Says that what follows runs from the right.
const RLM: char = '\u{200f}';

/// Between the parts of what a button says to Rust.
pub const CUT: char = '\u{1f}';
pub fn cmd(parts: &[&str]) -> String {
    parts.join("\u{1f}")
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Act {
    pub name: String,
    pub id: String,
    pub icon: &'static str,
    /// `go` the main one, `risk` hard to undo.
    pub tone: &'static str,
}
pub fn act(name: impl Into<String>, id: impl Into<String>) -> Act {
    Act { name: name.into(), id: id.into(), ..Act::default() }
}
impl Act {
    pub fn go(mut self) -> Act {
        self.tone = "go";
        self
    }
    pub fn risk(mut self) -> Act {
        self.tone = "risk";
        self
    }
    pub fn icon(mut self, i: &'static str) -> Act {
        self.icon = i;
        self
    }
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Pic {
    pub file: PathBuf,
    pub label: String,
    pub id: String,
    /// A phone's page: narrower than what is beside it.
    pub tall: bool,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Row {
    pub kind: &'static str,
    pub key: String,
    pub who: String,
    pub mood: &'static str,
    pub icon: &'static str,
    pub tone: &'static str,
    pub title: String,
    /// Inline marks as in Markdown. `md::plain` for words that must stay as they are.
    pub text: String,
    pub note: String,
    pub side: String,
    pub side_tone: &'static str,
    pub acts: Vec<Act>,
    pub menu: Vec<Act>,
    pub cells: Vec<String>,
    pub options: Vec<String>,
    pub pics: Vec<Pic>,
    pub marks: Vec<(String, &'static str)>,
    pub value: String,
    pub pick: i32,
    pub share: f32,
    pub open: bool,
    /// Something that goes on since then: its time is shown, and grows.
    pub since: i64,
    pub level: i32,
    pub group: i32,
    pub ground: &'static str,
    pub look: &'static str,
    /// Whose message this is a part of.
    pub rail: String,
    pub lanes: Vec<Lane>,
    pub spots: Vec<Spot>,
    pub wires: Vec<Wire>,
    /// Where it begins and ends on a line of time, from 0 to 1, and as far as it is expected.
    pub from: f32,
    pub till: f32,
    pub maybe: f32,
    pub now: f32,
    pub ticks: Vec<(f32, String)>,
    /// It takes the whole page, not only the width words are read at.
    pub wide: bool,
    /// What is a colour itself.
    pub ink: [u8; 3],
}
impl Row {
    pub fn title(&mut self, s: impl Into<String>) -> &mut Row {
        self.title = md::sided(s.into());
        self
    }
    pub fn note(&mut self, s: impl Into<String>) -> &mut Row {
        self.note = md::parts(s.into());
        self
    }
    /// Words as they are.
    pub fn text(&mut self, s: &str) -> &mut Row {
        self.text = md::plain(s);
        self
    }
    pub fn side(&mut self, s: impl Into<String>, tone: &'static str) -> &mut Row {
        self.side = s.into();
        self.side_tone = tone;
        self
    }
    pub fn act(&mut self, a: Act) -> &mut Row {
        self.acts.push(a);
        self
    }
    pub fn menu(&mut self, a: Act) -> &mut Row {
        self.menu.push(a);
        self
    }
    pub fn who(&mut self, who: &str, mood: &'static str) -> &mut Row {
        self.who = who.into();
        self.mood = mood;
        self
    }
    pub fn look(&mut self, look: &'static str) -> &mut Row {
        self.look = look;
        self
    }
}

/// What he opened, and what he is writing: the same for every page.
#[derive(Default)]
pub struct Desktop {
    open: HashMap<String, bool>,
    drafts: HashMap<String, String>,
    turns: HashMap<String, i32>,
    /// How often something was written or taken away for him.
    written: u64,
}
#[derive(Clone, Default)]
pub struct Kept(Arc<Mutex<Desktop>>);
impl Kept {
    fn with<T>(&self, f: impl FnOnce(&mut Desktop) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
    pub fn opened(&self, key: &str) -> Option<bool> {
        self.with(|d| d.open.get(key).copied())
    }
    pub fn open(&self, key: &str, on: bool) {
        self.with(|d| d.open.insert(key.into(), on));
    }
    pub fn draft(&self, key: &str) -> Option<String> {
        self.with(|d| d.drafts.get(key).cloned())
    }
    pub fn text(&self, key: &str) -> String {
        self.draft(key).unwrap_or_default()
    }
    pub fn typed(&self, key: &str, text: &str) {
        self.with(|d| d.drafts.insert(key.into(), text.into()));
    }
    /// Writes in a box for him.
    pub fn write(&self, key: &str, text: &str) {
        self.with(|d| {
            d.written += 1;
            d.drafts.insert(key.into(), text.into());
            *d.turns.entry(key.into()).or_default() += 1;
        });
    }
    /// What was sent is not written there any more.
    pub fn clean(&self, keys: &[&str]) {
        self.with(|d| {
            d.written += 1;
            for k in keys {
                d.drafts.remove(*k);
                *d.turns.entry((*k).into()).or_default() += 1;
            }
        });
    }
    pub fn written(&self) -> u64 {
        self.with(|d| d.written)
    }
    pub fn drafts(&self) -> HashMap<String, String> {
        self.with(|d| d.drafts.clone())
    }
    /// He left the page: what he had begun there is not kept.
    pub fn forget(&self, which: impl Fn(&str) -> bool) {
        self.with(|d| d.drafts.retain(|k, _| !which(k)));
    }
    fn turn(&self, key: &str) -> i32 {
        self.with(|d| d.turns.get(key).copied().unwrap_or(0))
    }
}

/// Writes a page.
pub struct Sheet {
    pub kept: Kept,
    pub rows: Vec<Row>,
    level: i32,
}
impl Sheet {
    pub fn new(kept: &Kept) -> Sheet {
        Sheet { kept: kept.clone(), rows: vec![], level: 0 }
    }
    pub fn add(&mut self, kind: &'static str) -> &mut Row {
        self.rows.push(Row { kind, level: self.level, ..Row::default() });
        self.rows.last_mut().unwrap_or_else(|| unreachable!("it was just added"))
    }
    pub fn lead(&mut self, title: impl Into<String>, note: impl Into<String>) -> &mut Row {
        self.add("lead").title(title).note(note)
    }
    pub fn head(&mut self, title: impl Into<String>) -> &mut Row {
        self.add("head").title(title)
    }
    pub fn say(&mut self, s: &str) -> &mut Row {
        self.add("text").text(s)
    }
    /// Quiet words beside the point.
    pub fn dim(&mut self, s: &str) -> &mut Row {
        self.add("text").text(s).look("dim")
    }
    /// A sign, a line, and what explains it.
    pub fn row(&mut self, sign: &'static str, title: impl Into<String>, note: impl Into<String>) -> &mut Row {
        let r = self.add("row").title(title).note(note);
        r.icon = sign;
        r.tone = match sign {
            "ok" => "good",
            "bad" => "bad",
            "you" => "you",
            "on" | "back" => "on",
            _ => "",
        };
        r
    }
    pub fn acts(&mut self, l: impl IntoIterator<Item = Act>) {
        let acts: Vec<Act> = l.into_iter().collect();
        if !acts.is_empty() {
            self.add("acts").acts = acts;
        }
    }
    pub fn gap(&mut self, px: f32) {
        self.add("gap").share = px;
    }
    pub fn line(&mut self) {
        self.add("line");
    }
    /// One line to write in. `key` is where his words are kept.
    pub fn field(&mut self, key: &str, title: impl Into<String>, hint: impl Into<String>) -> &mut Row {
        let r = self.add("field").title(title).note(hint);
        r.key = key.into();
        r
    }
    pub fn area(&mut self, key: &str, title: impl Into<String>, hint: impl Into<String>, lines: i32) -> &mut Row {
        let r = self.add("area").title(title).note(hint);
        (r.key, r.pick) = (key.into(), lines);
        r
    }
    pub fn switch(&mut self, id: &str, title: impl Into<String>, note: impl Into<String>, on: bool) -> &mut Row {
        let r = self.add("switch").title(title).note(note);
        (r.key, r.open) = (cmd(&[id, ""]), on);
        r
    }
    /// One of a few. Rust is told `id` and which one.
    pub fn choice(
        &mut self,
        id: &str,
        title: impl Into<String>,
        note: impl Into<String>,
        options: Vec<String>,
        now: i32,
    ) -> &mut Row {
        let r = self.add("choice").title(title).note(note);
        (r.key, r.pick) = (format!("{id}{CUT}"), now);
        r.look = if options.len() > 4 { "list" } else { "" };
        r.options = options;
        r
    }
    /// A part that opens. It stays as he left it.
    pub fn fold(&mut self, key: &str, title: impl Into<String>, open: bool, f: impl FnOnce(&mut Sheet)) {
        self.fold_with(key, title, "", open, f);
    }
    pub fn fold_with(
        &mut self,
        key: &str,
        title: impl Into<String>,
        note: impl Into<String>,
        open: bool,
        f: impl FnOnce(&mut Sheet),
    ) {
        let on = self.kept.opened(key).unwrap_or(open);
        let r = self.add("fold").title(title).note(note);
        (r.key, r.open) = (cmd(&["fold", key, if on { "off" } else { "on" }]), on);
        if on {
            self.level += 1;
            f(self);
            self.level -= 1;
        }
    }
    /// What belongs together, on a ground of its own.
    pub fn card(&mut self, look: &'static str, f: impl FnOnce(&mut Sheet)) {
        let from = self.rows.len();
        let level = std::mem::take(&mut self.level);
        f(self);
        self.level = level;
        let n = self.rows.len() - from;
        for (i, r) in self.rows[from..].iter_mut().enumerate() {
            r.group = match (i == 0, i + 1 == n) {
                (true, true) => 4,
                (true, false) => 1,
                (false, false) => 2,
                (false, true) => 3,
            };
            r.ground = look;
            r.level = 0; // the ground goes from side to side, also under a part that opens
        }
        if n > 0 {
            self.gap(12.0);
        }
    }
    pub fn empty(
        &mut self,
        who: &str,
        mood: &'static str,
        title: impl Into<String>,
        note: impl Into<String>,
        acts: Vec<Act>,
    ) {
        let r = self.add("empty").title(title).note(note).who(who, mood);
        r.acts = acts;
    }
}

/// The rows as the screen reads them. A row becomes something to draw only when it is in sight.
pub struct Rows {
    rows: RefCell<Vec<Row>>,
    notify: ModelNotify,
    kept: Kept,
}
impl Rows {
    pub fn new(kept: &Kept) -> Rc<Rows> {
        Rc::new(Rows { rows: RefCell::default(), notify: ModelNotify::default(), kept: kept.clone() })
    }
    /// Puts the new page in the place of the old one, and touches only what is different.
    pub fn set(&self, new: Vec<Row>) {
        let (start, gone, came, same) = {
            let old = self.rows.borrow();
            let start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
            let most = old.len().min(new.len()) - start;
            let end = old.iter().rev().zip(new.iter().rev()).take(most).take_while(|(a, b)| a == b).count();
            let (gone, came) = (old.len() - end - start, new.len() - end - start);
            // what became something else in its place keeps the place
            let alike =
                |i: usize| old[start + i].kind == new[start + i].kind && old[start + i].key == new[start + i].key;
            let same = (0..gone.min(came)).take_while(|i| alike(*i)).count();
            (start, gone, came, same)
        };
        *self.rows.borrow_mut() = new;
        for i in start..start + same {
            self.notify.row_changed(i);
        }
        if gone > same {
            self.notify.row_removed(start + same, gone - same);
        }
        if came > same {
            self.notify.row_added(start + same, came - same);
        }
    }
    /// A second went by for whatever is going on.
    pub fn tick(&self) {
        let l: Vec<usize> =
            self.rows.borrow().iter().enumerate().filter(|(_, r)| r.since > 0).map(|(i, _)| i).collect();
        l.into_iter().for_each(|i| self.notify.row_changed(i));
    }
    /// Boxes he writes in show what is kept for them now.
    pub fn refill(&self) {
        let l: Vec<usize> = self
            .rows
            .borrow()
            .iter()
            .enumerate()
            .filter(|(_, r)| ["field", "area"].contains(&r.kind))
            .map(|(i, _)| i)
            .collect();
        l.into_iter().for_each(|i| self.notify.row_changed(i));
    }
    /// A picture was read from the disk.
    pub fn arrived(&self) {
        let l: Vec<usize> =
            self.rows.borrow().iter().enumerate().filter(|(_, r)| !r.pics.is_empty()).map(|(i, _)| i).collect();
        l.into_iter().for_each(|i| self.notify.row_changed(i));
    }
}
fn model<T: Clone + 'static>(v: impl IntoIterator<Item = T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(v.into_iter().collect::<VecModel<T>>()))
}
pub fn styled(s: &str) -> StyledText {
    StyledText::from_markdown(s).unwrap_or_else(|_| StyledText::from_plain_text(s))
}
pub fn clock(ms: i64) -> String {
    let s = (ms.max(0) + 500) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}
pub fn acts(l: &[Act]) -> ModelRc<ActUi> {
    model(l.iter().map(|a| ActUi {
        name: a.name.as_str().into(),
        id: a.id.as_str().into(),
        icon: a.icon.into(),
        tone: a.tone.into(),
    }))
}
fn lane(l: &Lane) -> LaneUi {
    let card = |c: &One| Card {
        id: c.id.as_str().into(),
        title: md::sided(c.title.clone()).into(),
        note: md::sided(c.note.clone()).into(),
        side: md::parts(c.side.clone()).into(),
        tone: c.tone.into(),
        first: c.first,
        menu: acts(&c.menu),
    };
    let more = l.more.as_ref();
    LaneUi {
        name: l.name.as_str().into(),
        tone: l.tone.into(),
        count: l.count as i32,
        cards: model(l.cards.iter().map(card)),
        more: more.map_or("", |a| a.name.as_str()).into(),
        more_id: more.map_or("", |a| a.id.as_str()).into(),
    }
}
impl Model for Rows {
    type Data = Block;
    fn row_count(&self) -> usize {
        self.rows.borrow().len()
    }
    fn row_data(&self, i: usize) -> Option<Block> {
        let rows = self.rows.borrow();
        let r = rows.get(i)?;
        let writes = ["field", "area"].contains(&r.kind);
        let value = if writes { self.kept.draft(&r.key) } else { None };
        let side = if r.since > 0 {
            let run = clock(now() - r.since);
            if r.side.is_empty() { run } else { format!("{} · {run}", r.side) }
        } else {
            r.side.clone()
        };
        // «Claude و ChatGPT» begins with a Latin name and is still read from the right
        let side = if side.chars().any(|c| ('\u{600}'..='\u{6ff}').contains(&c))
            && !md::sided(side.clone()).starts_with(RLM)
        {
            format!("{RLM}{side}")
        } else {
            side
        };
        let pic = |p: &Pic| {
            let Picture { image, ratio } = pictures::of(
                &p.file,
                if p.tall {
                    260
                } else if r.pics.len() > 1 {
                    480
                } else {
                    1040
                },
            );
            PicUi { src: image, label: p.label.as_str().into(), id: p.id.as_str().into(), ratio, tall: p.tall }
        };
        Some(Block {
            kind: r.kind.into(),
            key: r.key.as_str().into(),
            who: r.who.as_str().into(),
            mood: r.mood.into(),
            icon: r.icon.into(),
            tone: r.tone.into(),
            title: r.title.as_str().into(),
            text: if r.text.is_empty() { StyledText::default() } else { styled(&r.text) },
            has_text: !r.text.is_empty(),
            heard: md::heard(&r.text).into(),
            // a line of numbers alone goes with the words before it
            rtl: rows[i.saturating_sub(12)..=i]
                .iter()
                .rev()
                .find(|r| r.text.chars().any(char::is_alphabetic))
                .is_some_and(|r| md::arabic(&r.text)),
            note: r.note.as_str().into(),
            side: side.into(),
            side_tone: r.side_tone.into(),
            acts: acts(&r.acts),
            menu: acts(&r.menu),
            cells: model(r.cells.iter().map(|c| CellUi { text: styled(c), heard: md::heard(c).into() })),
            options: model(r.options.iter().map(SharedString::from)),
            pics: model(r.pics.iter().map(pic)),
            marks: model(r.marks.iter().map(|(w, s)| Mark { who: w.as_str().into(), state: (*s).into() })),
            value: value.unwrap_or_else(|| r.value.clone()).into(),
            turn: if writes { self.kept.turn(&r.key) } else { 0 },
            pick: r.pick,
            share: r.share,
            open: r.open,
            level: r.level,
            group: r.group,
            ground: r.ground.into(),
            look: r.look.into(),
            rail: r.rail.as_str().into(),
            lanes: model(r.lanes.iter().map(lane)),
            spots: model(r.spots.iter().map(|p| SpotUi {
                x: p.x,
                row: p.row,
                id: p.id.as_str().into(),
                title: md::sided(p.name.clone()).into(),
                note: md::parts(p.note.clone()).into(),
                who: p.who.as_str().into(),
                mood: p.mood.into(),
                tone: p.tone.into(),
                on: p.on,
            })),
            wires: model(r.wires.iter().map(|w| WireUi {
                from_x: w.from.0,
                from_row: w.from.1,
                to_x: w.to.0,
                to_row: w.to.1,
                tone: w.tone.into(),
            })),
            from: r.from,
            till: r.till,
            maybe: r.maybe,
            now: r.now,
            ticks: model(r.ticks.iter().map(|t| Tick { at: t.0, name: t.1.as_str().into() })),
            ink: slint::Color::from_rgb_u8(r.ink[0], r.ink[1], r.ink[2]),
            wide: r.wide,
        })
    }
    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::pin::Pin;

    #[test]
    fn a_card_is_closed_at_both_ends() {
        let mut s = Sheet::new(&Kept::default());
        s.card("you", |s| {
            s.say("one");
            s.say("two");
            s.dim("three");
        });
        assert_eq!(s.rows.iter().map(|r| r.group).collect::<Vec<_>>(), [1, 2, 3, 0]);
        assert_eq!(
            (s.rows[0].ground, s.rows[2].ground, s.rows[2].look),
            ("you", "you", "dim"),
            "one colour to its end"
        );
    }
    #[test]
    fn a_part_stays_as_he_left_it() {
        let kept = Kept::default();
        let page = |k: &Kept| {
            let mut s = Sheet::new(k);
            s.fold("a", "Details", false, |s| {
                s.say("inside");
            });
            s.rows.len()
        };
        assert_eq!(page(&kept), 1);
        kept.open("a", true);
        assert_eq!(page(&kept), 2);
    }
    #[test]
    fn only_what_changed_is_drawn_again() {
        #[derive(Default)]
        struct Seen {
            changed: Cell<usize>,
            added: Cell<usize>,
            removed: Cell<usize>,
        }
        impl slint::private_unstable_api::re_exports::ModelChangeListener for Seen {
            fn row_changed(self: Pin<&Self>, _: usize) {
                self.changed.set(self.changed.get() + 1);
            }
            fn row_added(self: Pin<&Self>, _: usize, n: usize) {
                self.added.set(self.added.get() + n);
            }
            fn row_removed(self: Pin<&Self>, _: usize, n: usize) {
                self.removed.set(self.removed.get() + n);
            }
            fn reset(self: Pin<&Self>) {}
        }
        let m = Rows::new(&Kept::default());
        let peer = Box::pin(slint::private_unstable_api::re_exports::ModelChangeListenerContainer::<Seen>::default());
        m.model_tracker().attach_peer(Pin::as_ref(&peer).model_peer());
        let page = |n: usize, last: &str| {
            (0..n)
                .map(|i| Row {
                    kind: "text",
                    text: if i + 1 == n { last.into() } else { i.to_string() },
                    ..Row::default()
                })
                .collect::<Vec<_>>()
        };
        m.set(page(5000, "a"));
        m.set(page(5000, "b"));
        let seen = Pin::as_ref(&peer).get();
        assert_eq!((seen.changed.get(), seen.added.get(), seen.removed.get()), (1, 5000, 0));
        m.set(page(5001, "b"));
        assert_eq!(seen.added.get(), 5001);
    }
}
