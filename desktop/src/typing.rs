//! «/» and «@» while he writes: which word he is in, and what fits it.
use crate::desk::Desk;
use crate::pages::home::ASKS;
use batriq_core::Read;
use batriq_core::words::Lang;
use batriq_ui::Choice;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Text as it is compared: no case, no Arabic marks, and letters that are written in more than one way are one.
pub fn plainly(s: &str) -> String {
    let one = |c: char| match c {
        '\u{64b}'..='\u{652}' | '\u{640}' => None,
        'أ' | 'إ' | 'آ' => Some('ا'),
        'ى' => Some('ي'),
        'ة' => Some('ه'),
        c => Some(c),
    };
    s.to_lowercase().chars().filter_map(one).collect()
}
/// Every word of `q` is somewhere in it.
pub fn has(text: &str, q: &str) -> bool {
    let text = plainly(text);
    plainly(q).split_whitespace().all(|w| text.contains(w))
}
#[derive(Debug, PartialEq, Clone)]
pub struct Word {
    pub kind: char,
    pub q: String,
    /// Where its sign is.
    pub from: usize,
    pub to: usize,
}
/// The word he is writing now, when it began with «/» or «@».
pub fn word(text: &str, cursor: usize) -> Option<Word> {
    let s = text.get(..cursor)?;
    let from = s.rfind(['/', '@']).filter(|i| s[..*i].chars().next_back().is_none_or(char::is_whitespace))?;
    let kind = s[from..].chars().next()?;
    let q = &s[from + 1..];
    let spaces = q.split(char::is_whitespace).filter(|w| !w.is_empty()).count();
    let long = q.contains("  ") || spaces > 3 || (spaces == 3 && q.ends_with(char::is_whitespace));
    let fits = q.chars().count() <= 41 && !q.contains('\n') && !q.starts_with(char::is_whitespace) && !long;
    fits.then(|| Word { kind, q: q.into(), from, to: cursor })
}
/// What is put in his text when he picks one.
#[derive(Clone, Debug, PartialEq)]
pub enum Put {
    Words(String),
    /// With a place for him to fill.
    Blank(String),
    Nothing,
}
#[derive(Default)]
pub struct Assist {
    turn: u64,
    word: Option<Word>,
    text: String,
    picks: Vec<Put>,
    names: Option<(String, Instant, Vec<String>)>,
}
pub type Assisting = Mutex<Assist>;

fn asks(l: Lang, q: &str) -> Vec<(Choice, Put)> {
    let fits = ASKS.iter().filter(|a| q.is_empty() || has(l.t(a.name.0, a.name.1), q));
    fits.map(|a| {
        (
            Choice { icon: a.icon.into(), name: l.t(a.name.0, a.name.1).into(), more: l.t(a.more.0, a.more.1).into() },
            Put::Blank(l.t(a.text.0, a.text.1).into()),
        )
    })
    .collect()
}
impl Desk {
    /// He wrote: looks for what fits, a moment later and away from the screen.
    pub fn assist(&self, text: &str, cursor: usize, fresh: bool) {
        let w = word(text, cursor);
        let turn = {
            let mut a = self.assisting();
            a.turn += 1;
            (a.word, a.text) = (w.clone(), text.into());
            a.turn
        };
        let Some(w) = w else { return self.show_choices(turn, vec![]) };
        let me = self.clone();
        self.run().spawn(async move {
            tokio::time::sleep(Duration::from_millis(if w.kind == '@' { 60 } else { 150 })).await;
            if me.assisting().turn == turn {
                let _ = tokio::task::spawn_blocking(move || {
                    let l = me.fits(&w, fresh);
                    me.show_choices(turn, l);
                })
                .await;
            }
        });
    }
    fn fits(&self, w: &Word, fresh: bool) -> Vec<(Choice, Put)> {
        let l = self.lang();
        if w.kind == '@' {
            let id = self.ui().room.clone();
            if fresh || id.is_empty() {
                return vec![];
            }
            let kept = self
                .assisting()
                .names
                .as_ref()
                .filter(|n| n.0 == id && n.1.elapsed() < Duration::from_secs(20))
                .map(|n| n.2.clone());
            let names = kept.unwrap_or_else(|| {
                let all = self
                    .engine()
                    .see(|r| r.folder_of(&id))
                    .map(|f| batriq_core::project::list_files(&f, 2000))
                    .unwrap_or_default();
                self.assisting().names = Some((id, Instant::now(), all.clone()));
                all
            });
            let one = |f: &String| {
                let (more, name) = f.rsplit_once('/').map_or(("", f.as_str()), |x| (f.as_str(), x.1));
                (Choice { icon: "file".into(), name: name.into(), more: more.into() }, Put::Words(f.clone()))
            };
            return names.iter().filter(|f| has(f, &w.q)).take(8).map(one).collect();
        }
        let q = w.q.trim();
        let his = crate::pages::chats::prompts(&self.prefs);
        let his = his.iter().filter(|x| q.is_empty() || has(x.s("name"), q)).take(6);
        let mut out: Vec<(Choice, Put)> = his
            .map(|x| {
                let more = batriq_core::text::short(x.s("text"), 80);
                (
                    Choice { icon: "pen".into(), name: x.s("name").into(), more: more.as_str().into() },
                    Put::Blank(x.s("text").into()),
                )
            })
            .collect();
        out.extend(asks(l, q));
        if q.is_empty() {
            out.push((
                Choice {
                    icon: "book".into(),
                    name: l.t("Write a skill's name after the slash", "اكتب اسم مهارة بعد الشرطة").into(),
                    more: l.t("As in /sql or /logo", "مثل: ‎/sql أو ‎/شعار").into(),
                },
                Put::Nothing,
            ));
            return out;
        }
        let found = self.engine().see(|r| r.shelf.find(q)).1;
        out.extend(found.iter().filter(|s| s.b("on")).take(7).map(|s| {
            let en = if s.b("en") { s.s("en") } else { s.s("name") };
            let name = if l == Lang::En { en } else { s.s("name") };
            let words = l.t("Use the skill “{}”", "استخدموا مهارة «{}»").replace("{}", en);
            (Choice { icon: "book".into(), name: name.into(), more: s.s("when").into() }, Put::Words(words))
        }));
        out
    }
    fn show_choices(&self, turn: u64, l: Vec<(Choice, Put)>) {
        let (show, picks): (Vec<Choice>, Vec<Put>) = l.into_iter().unzip();
        {
            let mut a = self.assisting();
            if a.turn != turn || (picks.is_empty() && a.picks.is_empty()) {
                return;
            }
            a.picks = picks;
        }
        self.choices(show);
    }
    pub fn leave_choices(&self) {
        let turn = {
            let mut a = self.assisting();
            a.turn += 1;
            a.turn
        };
        self.show_choices(turn, vec![]);
    }
    /// He picked one: the whole new text, and what is selected in it.
    pub fn picked(&self, i: usize) -> Option<(String, usize, usize)> {
        let (put, w, text) = {
            let a = self.assisting();
            (a.picks.get(i).cloned()?, a.word.clone()?, a.text.clone())
        };
        self.leave_choices();
        put_in(&text, &w, &put)
    }
}
fn put_in(text: &str, w: &Word, put: &Put) -> Option<(String, usize, usize)> {
    let (words, blank) = match put {
        Put::Words(s) => (s, false),
        Put::Blank(s) => (s, true),
        Put::Nothing => return None,
    };
    let new = format!("{}{words} {}", text.get(..w.from)?, text.get(w.to..)?);
    let end = w.from + words.len() + 1;
    let dots = blank.then(|| words.find('…')).flatten().map(|i| w.from + i);
    Some(dots.map_or((new.clone(), end, end), |d| (new, d, d + '…'.len_utf8())))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn q(s: &str) -> Option<(char, String)> {
        word(s, s.len()).map(|w| (w.kind, w.q))
    }
    #[test]
    fn a_word_begins_with_its_sign() {
        assert_eq!(q("/"), Some(('/', String::new())));
        assert_eq!(q("غيّر @src"), Some(('@', "src".into())));
        assert_eq!(q("a/b"), None);
        assert_eq!(q("https://x"), None);
        assert_eq!(q("/شعار مطعم"), Some(('/', "شعار مطعم".into())));
        assert_eq!(q("/one two three four"), None);
        assert_eq!(q("/one  two"), None);
        assert_eq!(q("/one\n"), None);
        assert_eq!(word("نص @x", 3), None); // in the middle of a letter
    }
    #[test]
    fn letters_written_in_more_than_one_way_are_one() {
        assert!(has("المهارة الأُولى", "اولي"));
        assert!(has("Landing Page", "page land"));
        assert!(!has("page", "page x"));
    }
    #[test]
    fn what_he_picks_takes_the_place_of_the_word() {
        let t = "ابدؤوا /ش الآن";
        let w = word(t, "ابدؤوا /ش".len()).expect("a word");
        let (new, a, b) = put_in(t, &w, &Put::Blank("صفحة عن … .".into())).expect("put");
        assert_eq!(new, "ابدؤوا صفحة عن … .  الآن");
        assert_eq!(&new[a..b], "…");
        let (new, a, b) = put_in(t, &w, &Put::Words("x".into())).expect("put");
        assert_eq!((new.as_str(), a), ("ابدؤوا x  الآن", b));
        assert!(put_in(t, &w, &Put::Nothing).is_none());
    }
}
