//! What a member wrote, as Markdown, turned into pieces of a page. No web page is made of it, and a tag in it is only words.
use crate::rows::{Row, Sheet, cmd};
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use std::sync::OnceLock;
use syntect::easy::HighlightLines;
use syntect::highlighting::ThemeSet;
use syntect::parsing::SyntaxSet;

/// What he writes begins from the right when its first letter or most of it is Arabic, and on the window's own side
/// while it has no letters.
pub fn from_right(s: &str, window: bool) -> bool {
    let first = s.chars().find(|c| c.is_alphabetic());
    first.map_or(window, |c| ('\u{600}'..='\u{6ff}').contains(&c)) || arabic(s)
}
/// An Arabic sentence that opens with «Claude» still runs from the right.
pub fn arabic(s: &str) -> bool {
    // an English sentence of the app says a name between “ ”: an Arabic name there does not turn the sentence
    if s.contains('“') {
        let mut out = true;
        let rest: String = s
            .chars()
            .filter(|c| {
                out = if *c == '“' { false } else { out || *c == '”' };
                out
            })
            .collect();
        if rest.chars().any(char::is_alphabetic) {
            return arabic(&rest);
        }
    }
    let (mut a, mut e, mut first) = (0, 0, None);
    for c in s.chars() {
        if ('\u{600}'..='\u{6ff}').contains(&c) {
            a += 1;
            first.get_or_insert(true);
        } else if c.is_ascii_alphabetic() {
            e += 1;
            first.get_or_insert(false);
        }
    }
    // «كتبت index.html» is Arabic though the file's name is the longer part
    a > 0 && (a * 2 >= e || (first == Some(true) && a * 6 >= e))
}
const RIGHT: char = '\u{200f}';
/// The window is in English: a line of several parts runs from the left, though one of them is Arabic.
pub static ENGLISH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Several short things on one line, such as a time and a title.
pub fn parts(s: String) -> String {
    if !s.contains(" · ") || !ENGLISH.load(std::sync::atomic::Ordering::Relaxed) {
        return sided(s);
    }
    format!("\u{200e}{}", s.replace(" · ", "\u{200e} · \u{200e}"))
}
pub fn sided(s: String) -> String {
    if arabic(&s) && !s.starts_with(RIGHT) {
        s.split('\n')
            .map(|l| if l.is_empty() { String::new() } else { format!("{RIGHT}{l}") })
            .collect::<Vec<_>>()
            .join("\n")
    } else if s.contains('”') && s.chars().any(|c| ('\u{600}'..='\u{6ff}').contains(&c)) {
        // Arabic names one after the other in an English sentence would run together from the right
        s.replace('“', "\u{200e}“").replace('”', "”\u{200e}")
    } else {
        s
    }
}
/// Words that stay as they are when read as Markdown.
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
/// Whole words, line by line, as they are.
pub fn plain(s: &str) -> String {
    let right = arabic(s);
    let line = |l: &str| {
        // spaces before a line would mean something
        let body = l.trim_start();
        let lead = "\u{a0}".repeat(l.len() - body.len());
        format!("{}{lead}{}", if right { "\u{200f}" } else { "" }, esc(body))
    };
    s.split('\n').map(|l| line(l.trim_end_matches('\r'))).collect::<Vec<_>>().join("  \n")
}
/// The same words without their marks: what a screen reader says.
pub fn heard(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = s.char_indices().peekable();
    let ends = |from: usize, c: char| s[from..].find(c).map(|n| from + n);
    while let Some((at, c)) = i.next() {
        match c {
            '\\' => out.extend(i.next_if(|x| x.1.is_ascii_punctuation()).map_or(Some(c), |x| Some(x.1))),
            '*' | '`' | '~' | '\u{200f}' | '\u{200e}' => {}
            // colours and lines under words
            '<' => {
                let to = ends(at, '>').filter(|e| {
                    let tag = s[at + 1..*e].trim_start_matches('/').split(' ').next().unwrap_or("");
                    ["font", "u", "b", "i", "s"].contains(&tag)
                });
                match to {
                    Some(e) => while i.next_if(|x| x.0 <= e).is_some() {},
                    None => out.push(c),
                }
            }
            '[' => {}
            ']' => {
                if let Some(e) = s[at + 1..].starts_with('(').then(|| ends(at, ')')).flatten() {
                    while i.next_if(|x| x.0 <= e).is_some() {}
                }
            }
            c => out.push(c),
        }
    }
    out.replace("  \n", "\n")
}
/// A program's name or a file, inside a sentence.
pub fn code(s: &str) -> String {
    if s.contains('`') { esc(s) } else { format!("`{s}`") }
}
fn safe(url: &str) -> bool {
    ["https://", "http://", "mailto:"].iter().any(|p| url.to_ascii_lowercase().starts_with(p))
}

fn colours() -> &'static (SyntaxSet, ThemeSet) {
    static ALL: OnceLock<(SyntaxSet, ThemeSet)> = OnceLock::new();
    ALL.get_or_init(|| (SyntaxSet::load_defaults_newlines(), ThemeSet::load_defaults()))
}
/// Code with its colours. A very long one stays plain, and nothing waits for it.
pub fn painted(text: &str, lang: &str, dark: bool) -> String {
    let (set, themes) = colours();
    let lang = match lang {
        "ts" | "tsx" | "jsx" | "typescript" | "mjs" => "js",
        "jsonc" => "json",
        "shell" | "console" => "sh",
        l => l,
    };
    let theme = themes.themes.get(if dark { "base16-ocean.dark" } else { "InspiredGitHub" });
    let rule = set.find_syntax_by_token(lang);
    let whole = |l: &str| {
        let body = l.trim_start_matches(' ');
        format!("{}{}", "\u{a0}".repeat(l.len() - body.len()), esc(&body.replace('\t', "\u{a0}\u{a0}\u{a0}\u{a0}")))
    };
    let (Some(rule), Some(theme), true) = (rule, theme, text.len() < 60_000 && !lang.is_empty()) else {
        return text
            .split('\n')
            .map(|l| if l.is_empty() { "\u{a0}".into() } else { whole(l) })
            .collect::<Vec<_>>()
            .join("  \n");
    };
    let mut h = HighlightLines::new(rule, theme);
    let mut out = vec![];
    for l in text.split('\n') {
        let line = format!("{l}\n");
        let mut s = String::new();
        for (style, part) in h.highlight_line(&line, set).unwrap_or_default() {
            let part = part.trim_end_matches('\n');
            if part.is_empty() {
                continue;
            }
            let c = style.foreground;
            // spaces would be folded into one
            let words = esc(&part.replace('\t', "    ")).replace(' ', "\u{a0}");
            if part.trim().is_empty() {
                s.push_str(&words);
            } else {
                s.push_str(&format!("<font color=\"#{:02x}{:02x}{:02x}\">{words}</font>", c.r, c.g, c.b));
            }
        }
        out.push(if s.is_empty() { "\u{a0}".into() } else { s });
    }
    out.join("  \n")
}

#[derive(Default)]
struct Making {
    line: String,
    raw: String,
    lists: Vec<Option<u64>>,
    mark: Option<String>,
    quote: usize,
    links: Vec<String>,
    cells: Vec<String>,
    head: bool,
    table: bool,
}
impl Making {
    fn flush(&mut self, s: &mut Sheet, right: bool) {
        let (line, raw) = (std::mem::take(&mut self.line), std::mem::take(&mut self.raw));
        let line = line.trim().to_string();
        if line.is_empty() {
            return;
        }
        let text = if arabic(&raw) || (right && !raw.chars().any(|c| c.is_ascii_alphabetic())) {
            format!("{RIGHT}{line}")
        } else {
            line
        };
        let depth = self.lists.len();
        if depth > 0 {
            let r = s.add("li");
            r.level += i32::try_from(depth).unwrap_or(1) - 1;
            r.title = self.mark.take().unwrap_or_default();
            r.text = text;
        } else {
            s.add(if self.quote > 0 { "quote" } else { "text" }).text = text;
        }
    }
}
/// What is read in it beside plain Markdown.
pub const OPTIONS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_TASKLISTS)
    .union(Options::ENABLE_MATH);
/// Adds what was written to the page. `dark` is for the colours of code.
pub fn write(s: &mut Sheet, text: &str, dark: bool) {
    let right = arabic(text);
    let mut m = Making::default();
    let mut block: Option<(String, String)> = None;
    let options = OPTIONS;
    for e in Parser::new_ext(text, options) {
        if let Some((_, code)) = &mut block {
            match e {
                Event::Text(t) => code.push_str(&t),
                Event::End(TagEnd::CodeBlock) => {
                    let (lang, code) = block.take().unwrap_or_default();
                    code_block(s, &lang, code.trim_end_matches('\n'), dark);
                }
                _ => {}
            }
            continue;
        }
        match e {
            Event::Start(Tag::CodeBlock(k)) => {
                m.flush(s, right);
                let lang = match k {
                    CodeBlockKind::Fenced(l) => l.split([' ', ',']).next().unwrap_or("").to_lowercase(),
                    CodeBlockKind::Indented => String::new(),
                };
                block = Some((lang, String::new()));
            }
            Event::Start(Tag::Heading { .. }) => m.flush(s, right),
            Event::End(TagEnd::Heading(n)) => {
                let (line, raw) = (std::mem::take(&mut m.line), std::mem::take(&mut m.raw));
                let r = s.add("h");
                r.text = format!("{}**{}**", if arabic(&raw) { "\u{200f}" } else { "" }, line.replace("**", "").trim());
                r.pick = match n {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    _ => 3,
                };
            }
            Event::Start(Tag::List(n)) => {
                m.flush(s, right);
                m.lists.push(n);
            }
            Event::End(TagEnd::List(_)) => {
                m.flush(s, right);
                m.lists.pop();
            }
            Event::Start(Tag::Item) => {
                m.mark = Some(match m.lists.last_mut() {
                    Some(Some(n)) => {
                        *n += 1;
                        format!("{}.", *n - 1)
                    }
                    _ => "•".into(),
                });
            }
            Event::End(TagEnd::Item | TagEnd::Paragraph) => {
                if !m.table {
                    m.flush(s, right);
                }
            }
            Event::Start(Tag::BlockQuote(_)) => {
                m.flush(s, right);
                m.quote += 1;
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                m.flush(s, right);
                m.quote = m.quote.saturating_sub(1);
            }
            Event::Start(Tag::Table(_)) => {
                m.flush(s, right);
                m.table = true;
            }
            Event::End(TagEnd::Table) => {
                m.table = false;
                s.gap(12.0);
            }
            Event::Start(Tag::TableHead) => m.head = true,
            Event::End(TagEnd::TableCell) => {
                let (line, raw) = (std::mem::take(&mut m.line), std::mem::take(&mut m.raw));
                let line = if m.head && !line.trim().is_empty() {
                    format!("**{}**", line.replace("**", "").trim())
                } else {
                    line
                };
                m.cells.push(if arabic(&raw) { format!("{RIGHT}{line}") } else { line });
            }
            Event::End(TagEnd::TableHead | TagEnd::TableRow) => {
                let r = s.add("cells");
                (r.cells, r.open) = (std::mem::take(&mut m.cells), std::mem::take(&mut m.head));
            }
            Event::Start(Tag::Strong) | Event::End(TagEnd::Strong) => m.line.push_str("**"),
            Event::Start(Tag::Emphasis) | Event::End(TagEnd::Emphasis) => m.line.push('*'),
            Event::Start(Tag::Strikethrough) | Event::End(TagEnd::Strikethrough) => m.line.push_str("~~"),
            Event::Start(Tag::Link { dest_url, .. }) => {
                let url = if safe(&dest_url) { dest_url.to_string() } else { String::new() };
                if !url.is_empty() {
                    m.line.push('[');
                }
                m.links.push(url);
            }
            Event::End(TagEnd::Link) => {
                if let Some(u) = m.links.pop().filter(|u| !u.is_empty()) {
                    m.line.push_str(&format!("](<{}>)", u.replace(['<', '>', ' '], "")));
                }
            }
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => {
                m.raw.push_str(&t);
                m.line.push_str(&esc(&t));
            }
            Event::Code(c) => {
                m.raw.push_str(&c);
                m.line.push_str(&code(&c));
            }
            Event::InlineMath(t) => {
                m.raw.push_str(&t);
                // it runs from the left inside an Arabic sentence
                m.line.push_str(&match crate::math::line(&t) {
                    Some(s) => format!("\u{2066}{}\u{2069}", esc(&s)),
                    None => code(&t),
                });
            }
            Event::DisplayMath(t) => {
                let of = crate::math::line(&t);
                if m.table {
                    m.line.push_str(&esc(&of.unwrap_or_else(|| t.to_string())));
                } else {
                    m.flush(s, right);
                    match of {
                        Some(l) => {
                            let r = s.add("text");
                            r.text = format!("\u{200e}{}", esc(&l));
                            r.look = "big";
                        }
                        None => {
                            code_block(s, "latex", t.trim(), dark);
                        }
                    }
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                m.raw.push(' ');
                m.line.push_str(if m.table { " " } else { "  \n" });
            }
            Event::TaskListMarker(on) => m.mark = Some(if on { "✓".into() } else { "○".into() }),
            Event::Rule => {
                m.flush(s, right);
                s.line();
            }
            _ => {}
        }
    }
    if let Some((lang, code)) = block {
        // the reply is still being written
        code_block(s, &lang, &code, dark);
    }
    m.flush(s, right);
}
pub fn code_block<'a>(s: &'a mut Sheet, lang: &str, text: &str, dark: bool) -> &'a mut Row {
    let r = s.add("code");
    r.title = lang.into();
    r.text = painted(text, lang, dark);
    r.key = cmd(&["copy", text]);
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rows::{Kept, styled};

    fn page(t: &str) -> Vec<Row> {
        let mut s = Sheet::new(&Kept::default());
        write(&mut s, t, false);
        s.rows
    }
    fn kinds(t: &str) -> Vec<&'static str> {
        page(t).iter().map(|r| r.kind).collect()
    }
    #[test]
    fn what_he_writes_takes_its_own_side() {
        assert!(from_right("ترتيب القوائم", false) && from_right("عدّل index.html", false));
        assert!(from_right("Claude خلّ النصوص قصيرة", false), "a name at its start changes nothing");
        assert!(!from_right("Fix the price list", true));
        assert!(from_right("", true) && from_right("12.50", true) && !from_right("12.50", false));
    }
    #[test]
    fn every_part_of_a_reply_has_its_place() {
        let t = "# عنوان\n\nكلام **مهم** و`code`.\n\n- أول\n- ثاني\n  1. داخله\n\n> نقل\n\n```rust\nfn main() {}\n```\n\n| أ | ب |\n|---|---|\n| 1 | 2 |\n\n---\n[رابط](https://example.com)";
        assert_eq!(kinds(t), ["h", "text", "li", "li", "li", "quote", "code", "cells", "cells", "gap", "line", "text"]);
        let p = page(t);
        assert_eq!((p[4].level, p[4].title.as_str(), p[2].title.as_str()), (1, "1.", "•"));
        assert!(p[7].open && !p[8].open);
        assert!(p[11].text.contains("https://example.com"));
    }
    #[test]
    fn equations_and_prices() {
        assert_eq!(kinds("المساحة $\\pi r^2$ تقريباً\n\n$$x = \\frac{1}{2}$$"), ["text", "text"]);
        assert!(page("المساحة $\\pi r^2$ تقريباً")[0].text.contains("π r²"));
        assert_eq!(kinds("$$\\begin{matrix}1\\end{matrix}$$"), ["code"]);
        assert!(page("It costs $5 and $10 more")[0].text.contains("\\$5 and \\$10"), "money is not an equation");
    }
    #[test]
    fn whatever_is_written_can_be_shown() {
        for t in [
            "<script>alert(1)</script> a < b && c > d",
            "**bad *marks_ `x",
            "[x](javascript:alert(1))",
            "a\\b \"q\" 'z' #1 100% \\* {x} \\{y}",
            "![صورة](x.png)",
            "- [x] تم\n- [ ] باقي",
            "```\nبلا نهاية",
            "$a_{b}$ و $\\frac{1}{2}$ و $\\bad$",
            "$$x^2$$",
        ] {
            for r in page(t) {
                assert!(slint::StyledText::from_markdown(&r.text).is_ok(), "{t:?} became {:?}", r.text);
            }
        }
        assert!(!page("[x](javascript:alert(1))")[0].text.contains("javascript"));
        let t = "  *ليس* مائلاً <b> `x`\n# ولا عنواناً\n- ولا قائمة\n1. ولا رقماً";
        assert!(slint::StyledText::from_markdown(&plain(t)).is_ok());
        let _ = styled(&painted("if x < 3 { \"a\" } // `b` *c*\n\n\tlet y = &z;", "rs", true));
    }
    #[test]
    fn a_screen_reader_hears_the_words_alone() {
        assert_eq!(
            heard("**مهم**: افتح `a.js` من [هنا](https://x.y/z) ثم \\[توقف\\]"),
            "مهم: افتح a.js من هنا ثم [توقف]"
        );
        let t = "عنوان <b> * نجمة\nو a_b [x](y) < 3";
        assert_eq!(heard(&plain(t)), t);
        assert!(!heard(&painted("let x = 1; // <T>", "rs", false)).contains("font"));
    }
    #[test]
    fn the_side_a_sentence_starts_at() {
        assert!(arabic("Claude يشتغل على الصفحة"));
        assert!(!arabic("Open the file"));
        assert!(!arabic("the word سلام in a long English sentence"));
        assert!(sided("Claude جاهز الآن".into()).starts_with(RIGHT));
        assert!(arabic("كتبت index.html.") && !arabic("Fix the page «قهوة» now please"));
        assert!(!arabic("Starts after “صورة الواجهة”. Can go on with “تنسيق المقهى”") && arabic("“صورة الواجهة”"));
    }
}
