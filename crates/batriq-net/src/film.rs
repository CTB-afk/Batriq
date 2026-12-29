//! What the penguins do: short films of sixteen pictures, kept as one table of parts and numbers. Only what is on show is drawn.
use crate::Form;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use serde_json::Value;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Act {
    Held,
    Fly,
    Bump,
    Dizzy,
    Land,
    Carry,
    Read,
    Search,
}
impl Act {
    pub const ALL: [Act; 8] =
        [Act::Held, Act::Fly, Act::Bump, Act::Dizzy, Act::Land, Act::Carry, Act::Read, Act::Search];
    pub fn id(self) -> &'static str {
        ["held", "fly", "bump", "dizzy", "land", "carry", "read", "search"][self as usize]
    }
    /// The hand or a blow, and not the work.
    pub fn play(self) -> bool {
        matches!(self, Act::Held | Act::Fly | Act::Bump | Act::Dizzy | Act::Land)
    }
}
static FILM: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/film.json")).unwrap_or_default());

/// How each of them stands when it is not in motion.
static STILL: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/still.json")).unwrap_or_default());

fn who(f: Form) -> &'static str {
    match f {
        Form::Claude => "claude",
        Form::Chatgpt => "chatgpt",
        Form::Gemini => "gemini",
        Form::Hub | Form::Team => "batriq",
    }
}
/// Which of the sixteen is on show so long after it began.
pub fn frame_at(f: Form, a: Act, ms: f64) -> usize {
    let one = &FILM[1][format!("{}-{}", who(f), a.id())];
    let n = (ms.max(0.0) / one[0].as_f64().unwrap_or(70.0)) as usize;
    if one[1].as_i64() == Some(1) || one[1].as_bool() == Some(true) { n % 16 } else { n.min(15) }
}
fn svg(f: Form, a: Act, i: usize) -> Option<String> {
    let one = FILM[1].get(format!("{}-{}", who(f), a.id()))?;
    let frame = one[4].get(i)?.as_array()?;
    let mut nums = frame.iter().skip(1);
    let mut out = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">"#);
    for w in one[3].get(frame.first()?.as_u64()? as usize)?.as_array()? {
        let mut parts = FILM[0].get(w.as_u64()? as usize)?.as_str()?.split('~');
        out += parts.next()?;
        for p in parts {
            out += &nums.next()?.to_string();
            out += p;
        }
    }
    Some(out + "</svg>")
}
/// One picture of it, `size` points wide, as colours already multiplied by their own opacity.
pub fn picture(f: Form, a: Act, i: usize, size: u32) -> Option<Pixmap> {
    drawn(&svg(f, a, i)?, size)
}
/// The same for one that stands still, by the names the app has for how it feels.
pub fn still(f: Form, mood: &str, size: u32) -> Option<Pixmap> {
    let l = STILL[1].get(format!("{}-{mood}", who(f))).or_else(|| STILL[1].get(format!("{}-idle", who(f))))?;
    let mut s = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">"#);
    for i in l.as_array()? {
        s += STILL[0].get(i.as_u64()? as usize)?.as_str()?;
    }
    drawn(&(s + "</svg>"), size)
}
fn drawn(svg: &str, size: u32) -> Option<Pixmap> {
    let tree = Tree::from_str(svg, &Options::default()).ok()?;
    let mut p = Pixmap::new(size, size)?;
    let k = size as f32 / 100.0;
    resvg::render(&tree, Transform::from_scale(k, k), &mut p.as_mut());
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_is_there() {
        for f in [Form::Claude, Form::Chatgpt, Form::Gemini, Form::Hub] {
            for a in Act::ALL {
                for i in 0..16 {
                    let s = svg(f, a, i).unwrap();
                    assert!(!s.contains('~') && !s.contains("null"), "{s}");
                }
                let p = picture(f, a, 7, 40).unwrap();
                assert!(p.pixels().iter().filter(|x| x.alpha() > 200).count() > 200, "{f:?} {a:?}");
            }
        }
        for f in [Form::Claude, Form::Chatgpt, Form::Gemini, Form::Hub] {
            for m in ["idle", "work", "review", "wait", "sleep", "give", "take", "worry", "no such mood"] {
                assert!(still(f, m, 40).unwrap().pixels().iter().filter(|x| x.alpha() > 200).count() > 200);
            }
        }
        assert_eq!(frame_at(Form::Claude, Act::Bump, 9e9), 15);
        assert!(frame_at(Form::Claude, Act::Held, 70.0 * 17.0) == 1);
    }
}
