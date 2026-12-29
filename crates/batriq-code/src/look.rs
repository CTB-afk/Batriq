//! The colours of code, worked out as far as the eye has come and kept until a line changes.
use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use syntect::highlighting::{FontStyle, HighlightIterator, HighlightState, Highlighter, Theme, ThemeSet};
use syntect::parsing::{ParseState, ScopeStack, SyntaxReference, SyntaxSet};

pub type Ink = [u8; 4];
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub at: Range<usize>,
    pub ink: Ink,
    pub bold: bool,
}
/// What is known of a kind of file: the ending, its name, how a remark is written, and the server that knows its language.
pub struct Tongue {
    pub ends: &'static [&'static str],
    pub name: &'static str,
    pub remark: (&'static str, &'static str),
    /// As language servers call it.
    pub id: &'static str,
}
const fn tongue(
    ends: &'static [&'static str],
    name: &'static str,
    a: &'static str,
    z: &'static str,
    id: &'static str,
) -> Tongue {
    Tongue { ends, name, remark: (a, z), id }
}
const PLAIN: Tongue = tongue(&[], "", "", "", "plaintext");
const TONGUES: &[Tongue] = &[
    tongue(&["rs"], "Rust", "//", "", "rust"),
    tongue(&["js", "mjs", "cjs"], "JavaScript", "//", "", "javascript"),
    tongue(&["jsx"], "JavaScript", "//", "", "javascriptreact"),
    tongue(&["ts", "mts", "cts"], "TypeScript", "//", "", "typescript"),
    tongue(&["tsx"], "TypeScript", "//", "", "typescriptreact"),
    tongue(&["json", "jsonc", "webmanifest"], "JSON", "//", "", "json"),
    tongue(&["html", "htm"], "HTML", "<!--", "-->", "html"),
    tongue(&["vue"], "Vue", "<!--", "-->", "vue"),
    tongue(&["svelte"], "Svelte", "<!--", "-->", "svelte"),
    tongue(&["css"], "CSS", "/*", "*/", "css"),
    tongue(&["scss"], "SCSS", "//", "", "scss"),
    tongue(&["less"], "Less", "//", "", "less"),
    tongue(&["py", "pyw", "pyi"], "Python", "#", "", "python"),
    tongue(&["go"], "Go", "//", "", "go"),
    tongue(&["c", "h"], "C", "//", "", "c"),
    tongue(&["cpp", "cc", "cxx", "hpp", "hh"], "C++", "//", "", "cpp"),
    tongue(&["cs"], "C#", "//", "", "csharp"),
    tongue(&["java"], "Java", "//", "", "java"),
    tongue(&["kt", "kts"], "Kotlin", "//", "", "kotlin"),
    tongue(&["swift"], "Swift", "//", "", "swift"),
    tongue(&["dart"], "Dart", "//", "", "dart"),
    tongue(&["php"], "PHP", "//", "", "php"),
    tongue(&["rb"], "Ruby", "#", "", "ruby"),
    tongue(&["lua"], "Lua", "--", "", "lua"),
    tongue(&["sql"], "SQL", "--", "", "sql"),
    tongue(&["sh", "bash", "zsh"], "Shell", "#", "", "shellscript"),
    tongue(&["ps1", "psm1", "psd1"], "PowerShell", "#", "", "powershell"),
    tongue(&["bat", "cmd"], "Batch", "rem", "", "bat"),
    tongue(&["yml", "yaml"], "YAML", "#", "", "yaml"),
    tongue(&["toml", "lock"], "TOML", "#", "", "toml"),
    tongue(&["ini", "cfg", "conf", "env"], "INI", "#", "", "ini"),
    tongue(&["xml", "svg", "xaml"], "XML", "<!--", "-->", "xml"),
    tongue(&["md", "markdown"], "Markdown", "<!--", "-->", "markdown"),
    tongue(&["slint"], "Slint", "//", "", "slint"),
];
pub fn tongue_of(path: &str) -> &'static Tongue {
    let name = Path::new(path).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let end = name.rsplit_once('.').map_or(name.as_str(), |x| x.1);
    TONGUES.iter().find(|t| t.ends.contains(&end)).unwrap_or(&PLAIN)
}
/// Written for people: a line of it begins from its own side, and goes on under itself.
pub fn prose(path: &str) -> bool {
    let end = path.rsplit_once('.').map_or("", |x| x.1).to_ascii_lowercase();
    matches!(end.as_str(), "md" | "markdown" | "txt" | "text" | "")
}
/// All the languages it knows. Read when the first file is opened, and shared.
pub fn known() -> &'static SyntaxSet {
    static ALL: OnceLock<SyntaxSet> = OnceLock::new();
    ALL.get_or_init(two_face::syntax::extra_newlines)
}
pub fn theme(dark: bool) -> &'static Theme {
    static ALL: OnceLock<ThemeSet> = OnceLock::new();
    &ALL.get_or_init(ThemeSet::load_defaults).themes[if dark { "base16-ocean.dark" } else { "InspiredGitHub" }]
}
fn rule_of(path: &str) -> Option<&'static SyntaxReference> {
    let name = Path::new(path).file_name()?.to_string_lossy().to_lowercase();
    let end = name.rsplit_once('.').map_or(name.as_str(), |x| x.1);
    let end = match end {
        "mjs" | "cjs" | "jsx" => "js",
        "mts" | "cts" => "ts",
        "jsonc" | "webmanifest" => "json",
        "env" | "conf" | "cfg" => "ini",
        "lock" => "toml",
        "slint" => "rs",
        // its own rules need another engine; the words and remarks of this one are near
        "ps1" | "psm1" | "psd1" => "sh",
        e => e,
    };
    known().find_syntax_by_extension(end).or_else(|| known().find_syntax_by_token(&name))
}
/// Larger than this it stays plain.
pub const LARGE: usize = 3 << 20;
const LONG_LINE: usize = 5_000;
const EVERY: usize = 32;

pub struct Colours {
    rule: Option<&'static SyntaxReference>,
    dark: bool,
    /// How it stands before every `EVERY`th line.
    states: Vec<(ParseState, HighlightState)>,
    lines: HashMap<usize, Vec<Part>>,
}
impl Colours {
    pub fn new(path: &str, size: usize, dark: bool) -> Colours {
        let rule = if size > LARGE { None } else { rule_of(path) };
        Colours { rule, dark, states: vec![], lines: HashMap::new() }
    }
    /// They are known already: what a program wrote with its own colours.
    pub fn given(lines: Vec<Vec<Part>>) -> Colours {
        Colours { rule: None, dark: false, states: vec![], lines: lines.into_iter().enumerate().collect() }
    }
    pub fn dark(&self) -> bool {
        self.dark
    }
    /// From this line on it is worked out again.
    pub fn forget(&mut self, line: usize) {
        self.states.truncate(line / EVERY + 1);
        self.lines.retain(|i, _| *i < line);
    }
    /// The colours of these lines, if they are known within that time. The rest comes when it is asked again.
    pub fn ready(&mut self, lines: &[String], want: Range<usize>, most: Duration) -> bool {
        let Some(rule) = self.rule else { return true };
        let want = want.start..want.end.min(lines.len());
        if want.clone().all(|i| self.lines.contains_key(&i)) {
            return true;
        }
        let begun = Instant::now();
        let (set, theme) = (known(), theme(self.dark));
        let h = Highlighter::new(theme);
        if self.states.is_empty() {
            self.states.push((ParseState::new(rule), HighlightState::new(&h, ScopeStack::new())));
        }
        let first = want.clone().find(|i| !self.lines.contains_key(i)).unwrap_or(want.start);
        let k = (first / EVERY).min(self.states.len() - 1);
        let (mut parse, mut high) = self.states[k].clone();
        if self.lines.len() > 6000 {
            self.lines.clear();
        }
        let mut line = String::new();
        for (i, l) in lines.iter().enumerate().take(want.end).skip(k * EVERY) {
            if i % EVERY == 0 && i / EVERY == self.states.len() {
                self.states.push((parse.clone(), high.clone()));
            }
            if i % 8 == 0 && begun.elapsed() > most {
                return false;
            }
            if l.len() > LONG_LINE {
                self.lines.insert(i, vec![]);
                continue;
            }
            line.clear();
            line.push_str(l);
            line.push('\n');
            let Ok(ops) = parse.parse_line(&line, set) else { continue };
            let mut at = 0;
            let mut parts: Vec<Part> = vec![];
            for (style, text) in HighlightIterator::new(&mut high, &ops, &line, &h) {
                let to = (at + text.len()).min(l.len());
                if to > at && i >= want.start {
                    let c = style.foreground;
                    let p = Part {
                        at: at..to,
                        ink: [c.r, c.g, c.b, 255],
                        bold: style.font_style.contains(FontStyle::BOLD),
                    };
                    match parts.last_mut() {
                        Some(q) if q.ink == p.ink && q.bold == p.bold => q.at.end = to,
                        _ => parts.push(p),
                    }
                }
                at = to;
            }
            if i >= want.start {
                self.lines.insert(i, parts);
            }
        }
        true
    }
    pub fn of(&self, line: usize) -> &[Part] {
        self.lines.get(&line).map_or(&[], Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FAR: Duration = Duration::from_secs(20);
    #[test]
    fn the_same_colours_however_it_is_asked() {
        let l: Vec<String> = (0..400)
            .flat_map(|i| [format!("let a{i} = \"س{i}\"; /* open"), "still a remark */ call(1);".to_string()])
            .collect();
        for path in ["a.js", "b.ts", "c.rs"] {
            let mut whole = Colours::new(path, 100, true);
            assert!(whole.ready(&l, 0..l.len(), FAR));
            let mut far = Colours::new(path, 100, true);
            assert!(far.ready(&l, 700..720, FAR));
            assert!((700..720).all(|i| far.of(i) == whole.of(i)), "{path}");
            assert!(whole.of(701).len() > 2 && whole.of(701)[0].at.end >= 14, "{path}: {:?}", whole.of(701));
            far.forget(701);
            assert!(far.of(701).is_empty() && !far.of(700).is_empty());
            assert!(far.ready(&l, 700..720, FAR));
            assert_eq!(far.of(719), whole.of(719));
        }
        let mut none = Colours::new("a.unknown", 5, false);
        assert!(none.ready(&l, 0..5, FAR) && none.of(0).is_empty());
    }
    #[test]
    fn it_knows_what_he_opens() {
        for (f, n) in [
            ("x/App.TSX", "TypeScript"),
            ("Cargo.toml", "TOML"),
            ("run.ps1", "PowerShell"),
            ("a.vue", "Vue"),
            ("LICENSE", ""),
        ] {
            assert_eq!(tongue_of(f).name, n);
        }
        for f in ["a.ts", "a.toml", "a.ps1", "a.py", "a.html", "a.css", "a.vue", "Dockerfile", "a.yml", "a.go"] {
            assert!(rule_of(f).is_some(), "{f}");
        }
    }
}
