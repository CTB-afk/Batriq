//! What is different between two texts: which lines, and which words of them.
use crate::paint::Change;
use similar::{Algorithm, ChangeTag, TextDiff};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// ' ' stayed, '-' went, '+' came.
    pub sign: char,
    pub old: Option<usize>,
    pub new: Option<usize>,
    /// Pieces of the line, and whether each is what changed in it.
    pub parts: Vec<(bool, String)>,
}
fn made<'a>(a: &'a str, b: &'a str) -> TextDiff<'a, 'a, str> {
    TextDiff::configure().algorithm(Algorithm::Patience).timeout(Duration::from_secs(2)).diff_lines(a, b)
}
fn even(s: &str) -> String {
    s.replace("\r\n", "\n")
}
/// The changed lines with a few around them, group by group.
pub fn rows(a: &str, b: &str, near: usize) -> Vec<Vec<Row>> {
    let (a, b) = (even(a), even(b));
    let d = made(&a, &b);
    let group = |g: &Vec<similar::DiffOp>| {
        let l = g.iter().flat_map(|op| d.iter_inline_changes(op));
        l.map(|c| Row {
            sign: match c.tag() {
                ChangeTag::Equal => ' ',
                ChangeTag::Delete => '-',
                ChangeTag::Insert => '+',
            },
            old: c.old_index(),
            new: c.new_index(),
            parts: c.iter_strings_lossy().map(|(on, s)| (on, s.trim_end_matches('\n').to_string())).collect(),
        })
        .collect()
    };
    d.grouped_ops(near).iter().map(group).collect()
}
/// The lines of the new text that are not as they were, for the side of the page.
pub fn marks(a: &str, b: &str) -> Vec<(usize, Change)> {
    let (a, b) = (even(a), even(b));
    let mut out = vec![];
    for op in made(&a, &b).ops() {
        let (tag, old, new) = op.as_tag_tuple();
        match tag {
            similar::DiffTag::Equal => {}
            similar::DiffTag::Delete => out.push((new.start, Change::Gone)),
            similar::DiffTag::Insert => out.extend(new.map(|i| (i, Change::New))),
            similar::DiffTag::Replace => {
                let n = old.len();
                out.extend(new.enumerate().map(|(k, i)| (i, if k < n { Change::Other } else { Change::New })));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_and_words() {
        let a = "a\r\nالسعر 10 ريال\r\nc\r\nd\r\n";
        let b = "a\nالسعر 12 ريال\nnew\nc\n";
        assert_eq!(marks(a, b), [(1, Change::Other), (2, Change::New), (4, Change::Gone)]);
        let r = rows(a, b, 1);
        assert_eq!(r.len(), 1);
        let gone = r[0].iter().find(|r| r.sign == '-').unwrap();
        assert!(gone.parts.iter().any(|(on, s)| *on && s.contains("10")), "{gone:?}");
        assert!(rows(a, a, 3).is_empty() && marks("", "").is_empty());
    }
}
