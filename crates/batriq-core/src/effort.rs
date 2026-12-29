//! How long a member should think, by how hard the piece is and how it went before. Quick talk stays quick; what is costly to get wrong gets more.
use crate::model::{Goal, Kind, Size, Task};
use crate::re;
use crate::text::Find;

/// Thinking for each kind of turn. The work itself keeps the program's own setting until something says otherwise.
fn usual(k: Kind) -> Option<&'static str> {
    Some(match k {
        Kind::Study => "high",
        Kind::Opinion
        | Kind::Chat
        | Kind::Spec
        | Kind::Plan
        | Kind::Check
        | Kind::Report
        | Kind::Decide
        | Kind::Sum
        | Kind::Next => "medium",
        Kind::Debate | Kind::Review | Kind::Kit => "low",
        Kind::Work | Kind::Draw | Kind::Try | Kind::Test | Kind::Walk => return None,
    })
}
/// Where a mistake hurts the owner or his users, not only the look.
fn delicate(s: &str) -> bool {
    re!(r"(?:^|[^a-z])(?:auth(?!or)|login|passw|payment|checkout|billing|invoice|payroll|migration|security|permission)|دفع|فاتور|رواتب|راتب|كلم[ةه] (?:ال)?مرور|تسجيل (?:ال)?دخول|صلاحيات|حسابات (?:ال)?مستخدم|بيانات حساس", "i").is(s)
}
#[derive(Default)]
pub struct Case<'a> {
    pub t: Option<&'a Task>,
    pub g: Option<&'a Goal>,
    /// Little is left of his subscription, so nothing is raised.
    pub thin: bool,
    /// His last try at this ran out of time.
    pub slow: bool,
    pub errors: u32,
    pub round: u32,
    pub size: usize,
}
pub fn effort_for(kind: Kind, c: &Case) -> Option<&'static str> {
    let usual = usual(kind);
    if c.slow {
        // the same length of thought would run out again
        return Some(if usual != Some("low") && (kind == Kind::Work || usual == Some("high")) {
            "medium"
        } else {
            "low"
        });
    }
    if c.errors > 0 {
        return None;
    }
    if c.thin {
        return usual;
    }
    let hard = match kind {
        Kind::Work => c.g.is_some_and(|g| g.tries > 0 || (g.fix && c.t.is_some_and(|t| t.round > 1))), // it came back: the first way of thinking was not enough
        Kind::Plan => c.t.is_some_and(|t| t.size == Some(Size::Large)), // the talk before it stays quick; the plan is what everything is built on
        Kind::Report => c.t.is_some_and(|t| t.round > 0 || t.reqs.as_ref().is_some_and(|r| r.len() > 20)),
        Kind::Check => {
            c.size > 60_000 || delicate(&c.g.map_or(String::from(" "), |g| format!("{} {}", g.title, g.path())))
        }
        Kind::Decide => c.g.is_some_and(|g| g.tries > 0),
        _ => false,
    };
    if hard {
        return Some("high");
    }
    if kind == Kind::Debate && c.round > 2 { Some("medium") } else { usual } // they still differ: a hasty answer would not settle it
}
