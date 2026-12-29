//! The network in motion: every thing has a weight and a spring, every thread is tied at both its ends, and members who meet push each other away.
//! It knows nothing of the project or of the window. It is given what there is, and gives back a picture and where everything stands in it.
pub mod body;
pub mod film;
pub mod names;
pub mod paint;

/// Whose shape it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Form {
    #[default]
    Hub,
    Claude,
    Chatgpt,
    Gemini,
    Team,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Ink {
    Claude,
    Chatgpt,
    Gemini,
    Team,
    Skill,
    Gold,
    Bad,
    Good,
    Warn,
    Map,
    #[default]
    Ink,
    Soft,
    Hub,
}
impl Ink {
    /// The colours of the approved design. The light one stands on ivory.
    pub fn rgb(self, dark: bool) -> (u8, u8, u8) {
        let (d, l) = match self {
            Ink::Claude => (0xff9d5c, 0xa94a27),
            Ink::Chatgpt => (0x4fd69a, 0x12693b),
            Ink::Gemini => (0x76abff, 0x2456c4),
            Ink::Team => (0xc3c8d0, 0x4a4f58),
            Ink::Skill => (0xb79bff, 0x6b46c8),
            Ink::Gold => (0xe8c45a, 0x7a5a00),
            Ink::Bad => (0xff8379, 0xb92a20),
            Ink::Good => (0x6fd19a, 0x1a7043),
            Ink::Warn => (0xf0b35c, 0x8a5000),
            Ink::Map => (0x000000, 0xf8f5ec),
            Ink::Ink => (0xf4f4f6, 0x1d1d1f),
            Ink::Soft => (0xb9b9bf, 0x5a5a60),
            Ink::Hub => (0xffffff, 0x1d1d1f),
        };
        let c: u32 = if dark { d } else { l };
        ((c >> 16) as u8, (c >> 8) as u8, c as u8)
    }
    pub fn of(f: Form) -> Ink {
        match f {
            Form::Hub => Ink::Hub,
            Form::Claude => Ink::Claude,
            Form::Chatgpt => Ink::Chatgpt,
            Form::Gemini => Ink::Gemini,
            Form::Team => Ink::Team,
        }
    }
}
/// How a thing is drawn where it has no name beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mark {
    #[default]
    Dot,
    Disc,
    Sheet,
    Box,
    Gem,
}
/// A member, as he is given.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IsleIn {
    pub id: String,
    pub form: Form,
    /// He is answering now.
    pub busy: bool,
    /// He looks at what others made.
    pub looks: bool,
}
/// A thing of the project, as it is given.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NodeIn {
    pub id: String,
    /// Its place in `isles`. The first is Batriq.
    pub isle: usize,
    pub mark: Mark,
    pub ink: Ink,
    /// The name it is shown with, when there is room.
    pub name: String,
    /// It is there at the time that is looked at, and not hidden by him.
    pub shown: bool,
    pub proven: bool,
    pub bad: bool,
    /// It is not of what he looks at.
    pub faint: bool,
    /// How much its name matters: at 7 and above it always has a place.
    pub rank: u8,
    pub ties: Vec<usize>,
    /// It has a place of its own beside its member. The others stand around what they are tied to.
    pub main: bool,
    /// Where he put it himself, from its member.
    pub put: Option<(f32, f32)>,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Feed {
    pub isles: Vec<IsleIn>,
    pub nodes: Vec<NodeIn>,
    /// What waits, and what it waits for.
    pub waits: Vec<(usize, usize)>,
    /// A transfer that is looked at: the thing, from whom, and to whom.
    pub way: Option<(usize, usize, usize)>,
    /// How many pieces are proven, of how many.
    pub rays: (usize, usize),
    pub picked: Option<usize>,
    /// Only these members are in full colour.
    pub lone: Option<Vec<usize>>,
}
/// Something that happened, and is seen to happen once.
#[derive(Debug, Clone, PartialEq)]
pub enum Pulse {
    /// A request went to a member, about this thing, and with these in it.
    Took { isle: usize, about: Option<usize>, with: Vec<usize> },
    /// He answered.
    Gave { isle: usize },
    /// A thing is there for the first time.
    New { node: usize },
    /// It was proven, or found wrong.
    Seen { node: usize },
    /// It was sent back; `says` stands over it for a moment.
    Back { node: usize, says: String },
    /// It went from one to another; `id` is its number on the record.
    Move { node: usize, from: usize, to: usize, name: String, id: String },
}
/// Where the eye is: a point of the map is at `p * k + (x, y)` on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Cam {
    pub k: f32,
    pub x: f32,
    pub y: f32,
}
impl Cam {
    pub fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.k + self.x, y * self.k + self.y)
    }
    pub fn back(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.x) / self.k, (y - self.y) / self.k)
    }
}
