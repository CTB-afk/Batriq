//! Looking for words in one file or in all of them, and putting others in their place once he has seen where.
use crate::files::{self, FileError, Stamp};
use crate::text::{Edit, Pos, pos};
use regex::{Regex, RegexBuilder};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ask {
    pub text: String,
    pub case: bool,
    pub word: bool,
    pub pattern: bool,
}
impl Ask {
    /// None while there is nothing to look for; an error when what he wrote is no pattern.
    pub fn made(&self) -> Result<Option<Regex>, String> {
        if self.text.is_empty() {
            return Ok(None);
        }
        let s = if self.pattern { self.text.clone() } else { regex::escape(&self.text) };
        let s = if self.word { format!(r"\b(?:{s})\b") } else { s };
        let r = RegexBuilder::new(&s).case_insensitive(!self.case).size_limit(4 << 20).build();
        r.map(Some).map_err(|e| e.to_string().lines().last().unwrap_or("").trim().to_string())
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub from: Pos,
    pub to: Pos,
}
pub const MOST: usize = 5000;

pub fn in_lines(lines: &[String], r: &Regex) -> Vec<Hit> {
    let mut out = vec![];
    for (i, l) in lines.iter().enumerate() {
        for m in r.find_iter(l).filter(|m| !m.is_empty()) {
            out.push(Hit { from: pos(i, m.start()), to: pos(i, m.end()) });
            if out.len() >= MOST {
                return out;
            }
        }
    }
    out
}
/// The words that come in place of each. In a pattern `$1` is what the first brackets held.
pub fn changes(lines: &[String], r: &Regex, with: &str, pattern: bool) -> Vec<Edit> {
    let mut out = vec![];
    for (i, l) in lines.iter().enumerate() {
        for c in r.captures_iter(l) {
            let Some(m) = c.get(0).filter(|m| !m.is_empty()) else { continue };
            let mut new = String::new();
            if pattern {
                c.expand(with, &mut new);
            } else {
                new.push_str(with);
            }
            out.push(Edit::new(pos(i, m.start()), pos(i, m.end()), new));
        }
    }
    out
}
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub line: usize,
    pub at: usize,
    pub to: usize,
    /// The line as it is, and as it would be.
    pub text: String,
    pub new: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub rel: String,
    pub stamp: Option<Stamp>,
    pub lines: Vec<Line>,
}
/// In every file of the project. `with`: the words that would come in their place. `open`: what he wrote and did not
/// save is read as he sees it. Ends early when `stop` is set, and says whether there was more.
pub fn in_all(
    root: &Path,
    ask: &Ask,
    with: Option<&str>,
    open: impl Fn(&str) -> Option<Vec<String>>,
    stop: &AtomicBool,
) -> Result<(Vec<Found>, bool), String> {
    let Some(r) = ask.made()? else { return Ok((vec![], false)) };
    let (mut out, mut n) = (vec![], 0);
    for e in files::walk(root) {
        if stop.load(Ordering::Relaxed) {
            return Ok((out, true));
        }
        if e.metadata().map_or(0, |m| m.len()) > 2 << 20 {
            continue;
        }
        let Some(rel) = files::relative(root, e.path()) else { continue };
        let (lines, stamp) = match open(&rel) {
            Some(l) => (l, None),
            None => {
                let Ok((t, s)) = files::read(root, &rel) else { continue };
                (t.lines().map(String::from).collect::<Vec<_>>(), Some(s))
            }
        };
        let mut l = vec![];
        for (i, text) in lines.iter().enumerate() {
            let Some(m) = r.find_iter(text).find(|m| !m.is_empty()) else { continue };
            let new = match with {
                Some(w) if ask.pattern => r.replace_all(text, w).into_owned(),
                Some(w) => r.replace_all(text, regex::NoExpand(w)).into_owned(),
                None => String::new(),
            };
            l.push(Line { line: i, at: m.start(), to: m.end(), text: text.clone(), new });
            n += 1;
            if n >= MOST {
                out.push(Found { rel, stamp, lines: l });
                return Ok((out, true));
            }
        }
        if !l.is_empty() {
            out.push(Found { rel, stamp, lines: l });
        }
    }
    Ok((out, false))
}
/// Puts them in one file, exactly the lines he saw. A file that was written since is left as it is.
pub fn put(root: &Path, f: &Found) -> Result<Stamp, FileError> {
    let (text, now) = files::read(root, &f.rel)?;
    if f.stamp != Some(now) {
        return Err(FileError::Changed);
    }
    let mut d = crate::text::Doc::new(&text);
    let l =
        f.lines.iter().map(|l| Edit::new(pos(l.line, 0), pos(l.line, d.line(l.line).len()), l.new.clone())).collect();
    d.apply(l);
    files::write(root, &f.rel, &d.text(), Some(now))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tests::dir;
    fn ask(t: &str) -> Ask {
        Ask { text: t.into(), ..Default::default() }
    }
    #[test]
    fn he_sees_every_line_before_it_changes() {
        let d = dir("find");
        files::write(&d, "a.js", "let price = 5;\r\nPrice(price);\r\n", None).unwrap();
        files::write(&d, "ب.md", "السعر price", None).unwrap();
        files::write(&d, "node_modules/x.js", "price", None).unwrap();
        files::write(&d, ".gitignore", "secret.txt", None).unwrap();
        files::write(&d, "secret.txt", "price", None).unwrap();
        let no = AtomicBool::new(false);
        let (l, more) = in_all(&d, &ask("price"), Some("$cost"), |_| None, &no).unwrap();
        assert_eq!((l.iter().map(|f| f.rel.as_str()).collect::<Vec<_>>(), more), (vec!["a.js", "ب.md"], false));
        assert_eq!(l[0].lines[1].new, "$cost($cost);");
        put(&d, &l[0]).unwrap();
        assert_eq!(files::read(&d, "a.js").unwrap().0, "let $cost = 5;\r\n$cost($cost);\r\n");
        files::write(&d, "ب.md", "تغيّر price الآن", None).unwrap();
        assert_eq!(put(&d, &l[1]), Err(FileError::Changed));
        let open = |r: &str| (r == "ب.md").then(|| vec!["ما فيه شيء".to_string()]);
        assert!(
            in_all(&d, &ask("price"), None, open, &no).unwrap().0.is_empty(),
            "what he wrote and did not save counts"
        );
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn the_ways_of_looking() {
        let l: Vec<String> = ["Price prices", "price-1"].map(String::from).to_vec();
        let n = |a: Ask| in_lines(&l, &a.made().unwrap().unwrap()).len();
        assert_eq!(n(ask("price")), 3);
        assert_eq!(n(Ask { case: true, ..ask("price") }), 2);
        assert_eq!(n(Ask { word: true, ..ask("price") }), 2);
        let p = Ask { pattern: true, ..ask(r"(\w+)-(\d)") };
        assert_eq!(changes(&l, &p.made().unwrap().unwrap(), "$2-$1", true)[0].text, "1-price");
        assert!(Ask { pattern: true, ..ask("(") }.made().is_err());
        assert_eq!(ask("").made().unwrap().map(|_| ()), None);
    }
}
