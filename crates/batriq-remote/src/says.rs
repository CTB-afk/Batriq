//! The words of the talk. A phone gets what its screen shows and nothing more: no path of this computer, no prompt, no key.
use serde::{Deserialize, Serialize};

/// What the owner lets one phone do. Seeing is there from the pairing on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Right {
    /// Write to them in a project.
    Write,
    /// Allow and refuse what they ask for.
    Answer,
    /// Stop a task, or everything.
    Stop,
}
impl Right {
    pub const ALL: [Right; 3] = [Right::Write, Right::Answer, Right::Stop];
    pub fn id(self) -> &'static str {
        match self {
            Right::Write => "write",
            Right::Answer => "answer",
            Right::Stop => "stop",
        }
    }
    pub fn read(s: &str) -> Option<Right> {
        Right::ALL.into_iter().find(|r| r.id() == s)
    }
}
/// `key` names one press: said twice, it is done once.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Ask {
    /// `renew`: he looked again himself, so requests that ran out may be answered again.
    Home {
        #[serde(default)]
        renew: bool,
    },
    Room {
        id: String,
    },
    Say {
        room: String,
        text: String,
        key: String,
    },
    /// `mark` is what he saw. If it is something else by now, his answer does not count.
    Answer {
        room: String,
        wish: String,
        mark: String,
        yes: bool,
        key: String,
    },
    Stop {
        room: String,
        key: String,
    },
    StopAll {
        key: String,
    },
    Picture {
        room: String,
        name: String,
    },
    /// This phone takes its own access back.
    Leave,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Req {
    pub n: u64,
    pub ask: Ask,
}
/// How a project stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Now {
    #[default]
    Quiet,
    Working,
    Yours,
    Later,
}
macro_rules! said {
    ($($(#[$m:meta])* $n:ident { $($(#[$fm:meta])* $f:ident: $t:ty),* $(,)? })*) => {$(
        $(#[$m])*
        #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
        #[serde(default, rename_all = "camelCase")]
        pub struct $n { $($(#[$fm])* pub $f: $t),* }
    )*};
}
said! {
    Card { id: String, title: String, now: Now, done: usize, total: usize, need: String, updated: i64 }
    /// One request, with all he needs to decide it.
    Wish {
        id: String, room: String, title: String,
        /// Who asks: a member by his name.
        who: String,
        /// `write`, `commands`, `web`, `tool` or `plan`.
        op: String,
        what: String, file: String, note: String,
        until: i64, mark: String,
    }
    Quota { who: String, name: String, left: u32, back: i64 }
    Home { cards: Vec<Card>, wishes: Vec<Wish>, quotas: Vec<Quota>, rights: Vec<String>, at: i64 }
    Goal { title: String, who: String, /// `done`, `now`, `wait` or `bad`.
        state: String }
    Line { who: String, name: String, text: String, at: i64, pictures: Vec<String> }
    Page { card: Card, goals: Vec<Goal>, lines: Vec<Line>, pictures: Vec<String>, /// Something runs that he can stop.
        running: bool }
    /// Something happened that is worth a notice.
    News { /// `done`, `wish`, `stopped` or `over`.
        kind: String, room: String, title: String, text: String, at: i64, /// The request it is about.
        wish: String }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", content = "of", rename_all = "camelCase")]
pub enum Back {
    Home(Home),
    Page(Page),
    /// How many were stopped, or 1.
    Done(usize),
    /// The bytes come right after it, as a message of their own.
    Picture(usize),
}
/// What the computer sends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum Out {
    Yes {
        n: u64,
        back: Back,
    },
    /// Why not, in both languages.
    No {
        n: u64,
        ar: String,
        en: String,
    },
    /// Look again.
    Changed,
    News {
        news: News,
    },
    /// Its access was taken back.
    Gone,
}
/// What a new phone says of itself, and what it is told.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hello {
    pub name: String,
    /// `android`, `ios` or `windows`.
    pub kind: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum Verdict {
    Welcome { rights: Vec<String> },
    No,
    Late,
}
/// Without what could break a line or hide itself, and no longer than this.
pub fn tidy(s: &str, most: usize) -> String {
    let odd = |c: &char| {
        c.is_control()
            || matches!(*c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    s.chars().filter(|c| !odd(c)).take(most).collect::<String>().trim().to_string()
}
