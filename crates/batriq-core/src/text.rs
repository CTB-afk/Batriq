//! Text the way the first version counted and cut it, so that limits, prompts and saved data stay the same.
pub use regress::Regex as Pattern;
use regress::{Match, Regex};

/// A pattern compiled once. The engine's patterns are the first version's own, and `regress` gives them the same meaning.
#[macro_export]
macro_rules! re {
    ($pattern:expr) => {
        $crate::re!($pattern, "")
    };
    ($pattern:expr, $flags:expr) => {{
        static RE: std::sync::LazyLock<$crate::text::Pattern> =
            std::sync::LazyLock::new(|| $crate::text::pattern($pattern, $flags));
        &*RE
    }};
}

/// A fixed pattern of the program itself. One that cannot be read would be a mistake in this source, which the tests catch.
pub fn pattern(p: &str, flags: &str) -> Regex {
    match Regex::with_flags(p, flags) {
        Ok(r) => r,
        Err(e) => unreachable!("pattern {p}: {e}"),
    }
}

pub trait Find {
    fn is(&self, text: &str) -> bool;
    /// The group `n` of the first match.
    fn take<'t>(&self, text: &'t str, n: usize) -> Option<&'t str>;
    fn swap(&self, text: &str, with: &str) -> String;
    fn swap_by(&self, text: &str, with: impl Fn(&Match) -> String) -> String;
}
impl Find for Regex {
    fn is(&self, text: &str) -> bool {
        self.find(text).is_some()
    }
    fn take<'t>(&self, text: &'t str, n: usize) -> Option<&'t str> {
        self.find(text)?.group(n).map(|r| &text[r])
    }
    /// Every match replaced by plain words: nothing in `with` has a special meaning.
    fn swap(&self, text: &str, with: &str) -> String {
        self.swap_by(text, |_| with.to_string())
    }
    fn swap_by(&self, text: &str, with: impl Fn(&Match) -> String) -> String {
        let (mut out, mut from) = (String::with_capacity(text.len()), 0);
        for m in self.find_iter(text) {
            out.push_str(&text[from..m.start()]);
            out.push_str(&with(&m));
            from = m.end();
        }
        out.push_str(&text[from..]);
        out
    }
}

/// Length in UTF-16 units: every limit of the first version was counted so.
pub fn len(s: &str) -> usize {
    if s.is_ascii() { s.len() } else { s.encode_utf16().count() }
}
/// Where the first `n` units end. A pair is never cut in two.
fn edge(s: &str, n: usize) -> usize {
    if s.len() <= n {
        return s.len();
    }
    let mut seen = 0;
    for (i, c) in s.char_indices() {
        seen += c.len_utf16();
        if seen > n {
            return i;
        }
    }
    s.len()
}
pub fn head(s: &str, n: usize) -> &str {
    &s[..edge(s, n)]
}
/// The last `n` units.
pub fn tail(s: &str, n: usize) -> &str {
    let all = len(s);
    if all <= n { s } else { from(s, all - n) }
}
/// What is left after the first `n` units.
pub fn from(s: &str, n: usize) -> &str {
    &s[edge(s, n)..]
}
/// White space as JavaScript means it.
pub fn space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}
pub fn trim(s: &str) -> &str {
    s.trim_matches(space)
}
pub fn trim_end(s: &str) -> &str {
    s.trim_end_matches(space)
}
/// One line: every run of white space becomes one blank.
pub fn flat(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for w in s.split(space).filter(|w| !w.is_empty()) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}
/// One line, and no longer than `n`.
pub fn brief(s: &str, n: usize) -> String {
    head(&flat(s), n).to_string()
}
/// The same, with a mark when something was left out.
pub fn short(s: &str, n: usize) -> String {
    let s = flat(s);
    if len(&s) > n { format!("{}…", head(&s, n)) } else { s }
}
/// The name a project gets from his first words: whole words, unless the first one alone is too long.
pub fn named(s: &str, n: usize) -> String {
    let first = flat(s.trim().lines().next().unwrap_or(""));
    let cut = head(&first, n);
    let whole = cut.len() == first.len() || first[cut.len()..].starts_with(' ');
    let end = if whole { cut.len() } else { cut.rfind(' ').unwrap_or(cut.len()) };
    cut[..end].trim_end_matches([' ', ':', '،', ',', '-', '؛']).to_string()
}
#[test]
fn a_name_is_whole_words() {
    assert_eq!(named("ابي صفحة لمقهى النخلة تعرض القائمة والأسعار", 40), "ابي صفحة لمقهى النخلة تعرض القائمة");
    assert_eq!(named("تطبيق مواعيد\nوالباقي", 40), "تطبيق مواعيد");
    assert_eq!(named("ab: cdefghij", 5), "ab");
    assert_eq!(named("abcdefghij", 5), "abcde");
    assert_eq!(named("", 5), "");
}
pub fn lines(s: &str) -> Vec<String> {
    s.replace("\r\n", "\n").split('\n').map(str::to_string).collect()
}
/// Names in the order a person expects: marks, then numbers, then letters, and large or small only when nothing else differs.
pub fn by_name(a: &str, b: &str) -> std::cmp::Ordering {
    const MARKS: &str = "_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";
    let key = |c: char| -> (u8, u32) {
        if space(c) {
            (0, 0)
        } else if let Some(i) = MARKS.find(c) {
            (1, i as u32)
        } else if c.is_ascii_digit() {
            (2, c as u32)
        } else {
            (3, c.to_lowercase().next().unwrap_or(c) as u32)
        }
    };
    let small = |c: char| u8::from(c.is_uppercase());
    a.chars().map(key).cmp(b.chars().map(key)).then_with(|| a.chars().map(small).cmp(b.chars().map(small)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counted_like_the_first_version() {
        assert_eq!(len("سلام😀"), 6);
        assert_eq!(head("سلام😀x", 5), "سلام");
        assert_eq!(tail("abcdef", 2), "ef");
        assert_eq!(flat("  a\u{a0}\n b\u{feff}"), "a b");
        assert_eq!(short("abcdef", 3), "abc…");
        assert_eq!(re!(r"(\w+)@").take("x me@y", 1), Some("me"));
        assert_eq!(re!("a").swap("banana", "$1"), "b$1n$1n$1");
    }
}
