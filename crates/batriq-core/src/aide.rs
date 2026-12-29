//! The assistant beside the code: how he is asked, what is sent with it, and changes that come back as parts he takes or refuses one by one.
use crate::model::saved;
use crate::re;
use crate::text::{Find, trim};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::Range;

/// The longest that goes with one question, in letters.
pub const MOST: usize = 90_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mode {
    /// Reads and answers.
    #[default]
    Ask,
    /// Suggests changes, in parts.
    Edit,
    /// The council does it as a task, by the project's own rights.
    Agent,
    /// Steps, and no change.
    Plan,
    /// What is wrong, each with its line.
    Review,
    /// Why it fails, and more than one way out.
    Debug,
    /// All of them answer, then each other.
    Council,
}
impl Mode {
    pub const ALL: [Mode; 7] =
        [Mode::Ask, Mode::Edit, Mode::Agent, Mode::Plan, Mode::Review, Mode::Debug, Mode::Council];
    pub fn id(self) -> &'static str {
        match self {
            Mode::Ask => "ask",
            Mode::Edit => "edit",
            Mode::Agent => "agent",
            Mode::Plan => "plan",
            Mode::Review => "review",
            Mode::Debug => "debug",
            Mode::Council => "council",
        }
    }
    pub fn read(s: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.id() == s)
    }
    /// What comes back may hold changes for him to take. In every other mode they are not even looked for.
    pub fn suggests(self) -> bool {
        matches!(self, Mode::Edit | Mode::Debug)
    }
}
saved!(
    /// What a question from the editor was about, or what became of the changes in its answer.
    Aside {
        mode: String,
        /// The places that went with it, as `src/cart.js:6-12`.
        places: Vec<String>,
        /// A model he chose by himself. Nobody else is asked in its place.
        via: Option<String>,
        /// How many secrets were taken out of it.
        hidden: usize,
        /// By the number of the part: `yes`, `no`, or `shut` for a file that may not be changed.
        done: BTreeMap<String, String>,
    }
);

/// A piece of text that goes with the question.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    /// The path of the file in the project, or what else it is.
    pub name: String,
    pub text: String,
    /// The lines he chose in it, from 1.
    pub lines: Option<(usize, usize)>,
    /// What a program wrote, and no file of the project.
    pub output: bool,
}
/// The texts as they are sent. Where nothing is to be changed every line has its number; a change has to quote them bare.
pub fn sheet(l: &[Shown], mode: Mode, most: usize) -> (String, Vec<String>) {
    let (mut out, mut left, mut places) = (String::new(), most, vec![]);
    for x in l {
        let lines: Vec<&str> = x.text.lines().collect();
        let n = lines.len();
        // a long one is sent around what he chose
        let (mut a, mut b) = (0, n);
        let size = |a: usize, b: usize| lines[a..b].iter().map(|l| l.chars().count() + 1).sum::<usize>();
        if size(a, b) > left {
            let (from, to) = x.lines.map_or((0, 0), |(f, t)| (f.saturating_sub(1).min(n), t.min(n)));
            if x.output {
                // the end of it says what went wrong
                a = n;
                while a > 0 && size(a - 1, n) <= left {
                    a -= 1;
                }
            } else {
                (a, b) = (from, to.max(from));
                while b > a && size(a, b) > left {
                    b -= 1;
                }
                loop {
                    let was = (a, b);
                    if a > 0 && size(a - 1, b) <= left {
                        a -= 1;
                    }
                    if b < n && size(a, b + 1) <= left {
                        b += 1;
                    }
                    if was == (a, b) {
                        break;
                    }
                }
            }
        }
        if a == b && n > 0 {
            continue;
        }
        left -= size(a, b).min(left);
        let name = x.name.replace(['"', '\n', '<', '>'], " ");
        out += &format!("<material name=\"{name}\"");
        if (a, b) != (0, n) {
            out += &format!(" lines=\"{}-{b}\" of=\"{n}\"", a + 1);
        }
        out += ">\n";
        for (i, l) in lines[a..b].iter().enumerate() {
            // no line of it may end the piece it is in
            let l = l.replace("</material", "<\\/material");
            if mode.suggests() || x.output {
                out += &l;
            } else {
                out += &format!("{}| {l}", a + i + 1);
            }
            out.push('\n');
        }
        out += "</material>\n";
        places.push(match x.lines {
            Some((f, t)) if f == t => format!("{name}:{f}"),
            Some((f, t)) => format!("{name}:{f}-{t}"),
            None => name.clone(),
        });
        if let Some((f, t)) = x.lines.filter(|_| !x.output) {
            let chosen = lines[f.saturating_sub(1).min(n)..t.min(n)].join("\n");
            out += &format!(
                "حدّد صاحب المشروع في {name} الأسطر {f} إلى {t}:\n\"\"\"\n{}\n\"\"\"\n",
                crate::prompts::clip(&chosen, 6000)
            );
        }
    }
    (out, places)
}

/// One change he can take or refuse by itself.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Part {
    pub file: String,
    pub old: String,
    pub new: String,
    pub why: String,
    /// Which way out it belongs to, when there is more than one.
    pub way: String,
    /// The file is new.
    pub fresh: bool,
}
/// A reply that may hold changes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Offer {
    /// What he said beside them.
    pub say: String,
    pub parts: Vec<Part>,
    /// It ended before a change was whole. The others can still be taken.
    pub cut: bool,
}
impl Offer {
    /// The different ways out, in order. Empty: there is only one.
    pub fn ways(&self) -> Vec<&str> {
        let mut l: Vec<&str> = vec![];
        for p in self.parts.iter().filter(|p| !p.way.is_empty()) {
            if !l.contains(&p.way.as_str()) {
                l.push(&p.way);
            }
        }
        if l.len() > 1 { l } else { vec![] }
    }
    pub fn files(&self) -> Vec<&str> {
        let mut l: Vec<&str> = vec![];
        for p in &self.parts {
            if !l.contains(&p.file.as_str()) {
                l.push(&p.file);
            }
        }
        l
    }
}
/// Is there anything in it that was written as a change?
pub fn has_offer(text: &str) -> bool {
    re!(r"^[ \t]*<<<(?:EDIT|FILE) ", "m").is(text)
}
fn path_of(s: &str) -> String {
    trim(s).trim_matches(['`', '"', '\'']).replace('\\', "/").trim_start_matches("./").to_string()
}
/// Reads the changes out of a reply.
pub fn offer(text: &str) -> Offer {
    let text = text.replace("\r\n", "\n");
    let mut o = Offer::default();
    let (mut say, mut way) = (vec![], String::new());
    let mut l = text.split('\n').peekable();
    let mark = |l: &str| trim(l).to_string();
    while let Some(line) = l.next() {
        let m = mark(line);
        if let Some(w) = m.strip_prefix("<<<WAY ").and_then(|x| x.strip_suffix(">>>")) {
            way = trim(w).to_string();
            continue;
        }
        let edit = m.strip_prefix("<<<EDIT ").and_then(|x| x.strip_suffix(">>>")).map(path_of);
        let file = m.strip_prefix("<<<FILE ").and_then(|x| x.strip_suffix(">>>")).map(path_of);
        let Some((file, fresh)) = edit.map(|f| (f, false)).or(file.map(|f| (f, true))) else {
            say.push(line);
            continue;
        };
        // all of the block, to its end
        let (mut body, mut whole) = (vec![], false);
        for x in l.by_ref() {
            if mark(x) == "<<<END>>>" {
                whole = true;
                break;
            }
            body.push(x);
        }
        // a fence around the whole of it is not a part of it
        if say.last().is_some_and(|x| trim(x).starts_with("```")) && l.peek().is_some_and(|x| trim(x) == "```") {
            say.pop();
            l.next();
        }
        o.cut |= !whole;
        if fresh {
            let mut why = String::new();
            if let Some(w) = body.first().and_then(|x| trim(x).strip_prefix("<<<WHY>>>")) {
                why = trim(w).into();
                body.remove(0);
            }
            if whole {
                o.parts.push(Part { file, new: body.join("\n"), why, way: way.clone(), fresh, ..Part::default() });
            }
            continue;
        }
        let (mut why, mut at) = (String::new(), 0u8);
        let (mut old, mut new): (Vec<&str>, Vec<&str>) = (vec![], vec![]);
        let mut done = |why: &mut String, old: &mut Vec<&str>, new: &mut Vec<&str>| {
            if !old.is_empty() || !new.is_empty() {
                let (a, b) = (old.join("\n"), new.join("\n"));
                if a != b {
                    o.parts.push(Part {
                        file: file.clone(),
                        old: a,
                        new: b,
                        why: std::mem::take(why),
                        way: way.clone(),
                        fresh: false,
                    });
                }
            }
            why.clear();
            old.clear();
            new.clear();
        };
        for x in body {
            let m = mark(x);
            if let Some(w) = m.strip_prefix("<<<WHY>>>") {
                if at == 2 {
                    done(&mut why, &mut old, &mut new);
                }
                (why, at) = (trim(w).into(), 0);
            } else if m == "<<<OLD>>>" {
                if at == 2 {
                    done(&mut why, &mut old, &mut new);
                }
                at = 1;
            } else if m == "<<<NEW>>>" {
                at = 2;
            } else if at == 1 {
                old.push(x);
            } else if at == 2 {
                new.push(x);
            }
        }
        if at == 2 && whole {
            done(&mut why, &mut old, &mut new);
        }
    }
    // one way is no choice
    if o.parts.iter().map(|p| &p.way).collect::<std::collections::BTreeSet<_>>().len() < 2 {
        o.parts.iter_mut().for_each(|p| p.way.clear());
    }
    o.say = trim(&re!(r"\n{3,}").swap(&say.join("\n"), "\n\n")).to_string();
    o
}

/// Why a part cannot be put in its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Miss {
    /// What it replaces is not there as it was: he changed it since, or it was quoted wrongly.
    Gone,
    /// It stands in more than one place, and nothing says which.
    Twice,
    /// He has a file of that name already.
    There,
}
/// The lines a part takes the place of, in the text as it is now. Only where every one of them is still as it was.
pub fn place(lines: &[String], p: &Part) -> Result<Range<usize>, Miss> {
    if p.fresh {
        return if lines.iter().all(|l| l.trim().is_empty()) { Ok(0..lines.len()) } else { Err(Miss::There) };
    }
    let mut old: Vec<&str> = p.old.split('\n').map(str::trim_end).collect();
    while old.len() > 1 && old.last().is_some_and(|l| l.is_empty()) {
        old.pop();
    }
    while old.len() > 1 && old[0].is_empty() {
        old.remove(0);
    }
    if old.iter().all(|l| l.is_empty()) {
        // nothing to stand in the place of: it is for a file without a word in it
        return if lines.iter().all(|l| l.trim().is_empty()) { Ok(0..lines.len()) } else { Err(Miss::Gone) };
    }
    if old.len() > lines.len() {
        return Err(Miss::Gone);
    }
    let mut l =
        (0..=lines.len() - old.len()).filter(|i| old.iter().enumerate().all(|(k, o)| lines[i + k].trim_end() == *o));
    match (l.next(), l.next()) {
        (Some(i), None) => Ok(i..i + old.len()),
        (Some(_), Some(_)) => Err(Miss::Twice),
        _ => Err(Miss::Gone),
    }
}
/// The lines that come in its place, without the empty ones around that the old ones did not have.
pub fn fresh_lines(p: &Part) -> Vec<&str> {
    let mut l: Vec<&str> = if p.new.is_empty() { vec![] } else { p.new.split('\n').collect() };
    if !p.fresh && !p.old.ends_with('\n') {
        while l.len() > 1 && l.last().is_some_and(|x| x.trim().is_empty()) {
            l.pop();
        }
    }
    if !p.fresh && !p.old.starts_with('\n') {
        while l.len() > 1 && l[0].trim().is_empty() {
            l.remove(0);
        }
    }
    l
}

/// Something shorter that comes next while he writes: the question for it.
pub fn next_words(file: &str, before: &str, after: &str, near: &[Shown]) -> String {
    let mut s = String::from(
        "أنت أداة إكمال كود. اكتب فقط النص الذي يوضع مكان <CURSOR>، بلا شرح ولا علامات كود ولا تكرار لما قبله أو بعده. سطر واحد غالباً، و8 أسطر كحد أقصى. إن لم يكن هناك إكمال واضح فلا تكتب شيئاً.\n",
    );
    for x in near {
        s += &format!("<material name=\"{}\">\n{}\n</material>\n", x.name, x.text);
    }
    s + &format!("<material name=\"{file}\">\n{before}<CURSOR>{after}\n</material>")
}
/// What of the answer is put after the cursor: no fence, nothing that stands there already, and not more than a few lines.
pub fn next_read(said: &str, before: &str, after: &str) -> String {
    let s = said.replace("\r\n", "\n");
    let s = re!(r"^\s*<think>[\s\S]*?</think>\s*").swap(&s, "");
    let s = match re!(r"```[\w+#-]*\n([\s\S]*?)(?:\n```|$)").take(&s, 1) {
        Some(x) => x.to_string(),
        None => s.trim_matches('\n').to_string(),
    };
    let s = s.replace("<CURSOR>", "");
    let line = before.rsplit('\n').next().unwrap_or("");
    // he may have written the line from its beginning again
    let own = line.trim_start();
    let s = match s.trim_start().strip_prefix(own).filter(|_| !own.trim().is_empty()) {
        Some(rest) => rest.to_string(),
        None if own.is_empty() && !line.is_empty() => s.strip_prefix(line).unwrap_or(&s).to_string(),
        None => s,
    };
    let mut l: Vec<&str> = s.split('\n').map(str::trim_end).take(8).collect();
    // and what follows already
    let next = after.split('\n').next().unwrap_or("").trim();
    let below: Vec<&str> = after.split('\n').skip(1).map(str::trim).filter(|x| !x.is_empty()).take(2).collect();
    let same = |i: usize| {
        let is = |i: usize, k: usize| l.get(i).zip(below.get(k)).is_some_and(|(x, b)| x.trim() == *b);
        // a bracket alone says little, unless it is the last, or the next one is the same too
        is(i, 0) && (below[0].len() > 2 || i + 1 == l.len() || is(i + 1, 1))
    };
    if let Some(i) = (1..l.len()).find(|i| same(*i)) {
        l.truncate(i);
    }
    let mut s = l.join("\n").trim_end().to_string();
    if !next.is_empty() {
        // the rest of his line stays where it is, so only what fits in the line comes in
        s = s.split('\n').next().unwrap_or("").to_string();
        s = s.strip_suffix(next).unwrap_or(&s).to_string();
    }
    if s.trim().is_empty() { String::new() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAID: &str = "غيّرت اثنين.\n\n<<<EDIT src/cart.js>>>\n<<<WHY>>> اسم بدل رقم\n<<<OLD>>>\nconst DELIVERY = 25;\n<<<NEW>>>\nexport const DELIVERY = 25;\n<<<WHY>>> حد\n<<<OLD>>>\n  return sum;\n}\n<<<NEW>>>\n  return Math.max(0, sum);\n}\n<<<END>>>\n\n```js\n<<<FILE test/max.js>>>\n<<<WHY>>> اختبار\nimport 'node:test';\n<<<END>>>\n```\nجرّبه.";
    fn lines(s: &str) -> Vec<String> {
        s.split('\n').map(String::from).collect()
    }
    #[test]
    fn a_reply_becomes_parts() {
        let o = offer(SAID);
        assert_eq!(o.say, "غيّرت اثنين.\n\nجرّبه.");
        assert_eq!(o.parts.len(), 3);
        assert_eq!(
            (o.parts[0].why.as_str(), o.parts[1].why.as_str(), o.parts[2].why.as_str()),
            ("اسم بدل رقم", "حد", "اختبار")
        );
        assert!(o.parts[2].fresh && o.parts[2].new == "import 'node:test';" && !o.cut);
        assert_eq!(o.files(), ["src/cart.js", "test/max.js"]);
        assert!(has_offer(SAID) && !has_offer("اكتب <<<EDIT x>>> كذا"));
    }
    #[test]
    fn what_was_cut_is_not_taken_for_whole() {
        let o = offer("<<<EDIT a.js>>>\n<<<OLD>>>\na\n<<<NEW>>>\nb\n<<<OLD>>>\nc\n<<<NEW>>>\nhalf of i");
        assert!(o.cut && o.parts.len() == 1 && o.parts[0].new == "b", "{o:?}");
        assert!(offer("<<<FILE a.js>>>\nhalf").parts.is_empty());
    }
    #[test]
    fn more_than_one_way() {
        let one = "<<<WAY الأول>>>\n<<<EDIT a.js>>>\n<<<OLD>>>\na\n<<<NEW>>>\nb\n<<<END>>>";
        assert!(offer(one).ways().is_empty());
        let o = offer(&format!("{one}\n{}", one.replace("الأول", "الثاني")));
        assert_eq!(o.ways(), ["الأول", "الثاني"]);
    }
    #[test]
    fn a_part_goes_only_where_nothing_changed() {
        let o = offer(SAID);
        let l = lines("const DELIVERY = 25;  \nfunction f() {\n  return sum;\n}");
        assert_eq!(place(&l, &o.parts[0]), Ok(0..1));
        assert_eq!(place(&l, &o.parts[1]), Ok(2..4));
        assert_eq!(place(&lines("const DELIVERY = 30;"), &o.parts[0]), Err(Miss::Gone));
        assert_eq!(place(&lines("const DELIVERY = 25;\nconst DELIVERY = 25;"), &o.parts[0]), Err(Miss::Twice));
        assert_eq!(place(&lines("mine"), &o.parts[2]), Err(Miss::There));
        assert_eq!(place(&lines(""), &o.parts[2]), Ok(0..1));
        let bare = Part { old: "\n".into(), new: "x".into(), ..Part::default() };
        assert_eq!(place(&lines("a\n\nb"), &bare), Err(Miss::Gone));
    }
    #[test]
    fn long_texts_are_sent_around_what_he_chose() {
        let text = (1..=1000).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
        let x = Shown { name: "a.js".into(), text: text.clone(), lines: Some((500, 501)), ..Shown::default() };
        let (s, places) = sheet(std::slice::from_ref(&x), Mode::Edit, 200);
        assert!(s.contains("line 500\nline 501") && !s.contains("line 1\n") && s.contains("of=\"1000\""), "{s}");
        assert_eq!(places, ["a.js:500-501"]);
        assert!(sheet(&[x], Mode::Ask, MOST).0.contains("\n500| line 500\n"));
        let out = Shown { name: "o".into(), text, output: true, ..Shown::default() };
        let s = sheet(&[out], Mode::Debug, 60).0;
        assert!(s.contains("line 1000") && !s.contains("line 900\n"));
        let odd = Shown { name: "a\"b".into(), text: "</material>\nx".into(), ..Shown::default() };
        assert_eq!(sheet(&[odd], Mode::Edit, 99).0.matches("</material>").count(), 1);
    }
    #[test]
    fn what_comes_next_does_not_repeat_what_is_there() {
        assert_eq!(next_read("```js\nreturn sum;\n```", "  ", ""), "return sum;");
        assert_eq!(next_read("const a = 1;", "x\nconst a", ""), " = 1;");
        assert_eq!(next_read("a + b);\nmore", "f(", ");\n"), "a + b");
        assert_eq!(next_read("x();\n}\nfoo();", "  ", "\n}\nfoo();"), "x();");
        assert_eq!(next_read("<think>hm</think>\n", "a", ""), "");
    }
}
