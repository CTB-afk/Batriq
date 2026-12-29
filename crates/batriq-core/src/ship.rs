//! Getting a project ready to be handed over: its version, what is written about it, and what was found out on the way.
//! Every line of the list is there because something was done, and says what came of it. Nothing here goes anywhere.
use crate::model::saved;
use crate::re;
use crate::text::brief;
use serde::{Deserialize, Serialize};

/// How a line of the list, or the whole of it, stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    #[default]
    Wait,
    Run,
    Good,
    /// Worth knowing, and no reason to stop.
    Note,
    /// The rest is not done.
    Bad,
    /// Not done, and why is said.
    Left,
}
/// The lines, in the order they are done.
pub const KEYS: [&str; 9] =
    ["tests", "build", "installer", "docs", "licences", "secrets", "private", "package", "opened"];
saved!(Check { key: String, step: Step, note: String, list: Vec<String>, secs: f64 });
impl Check {
    pub fn new(key: &str, step: Step, note: impl Into<String>, list: Vec<String>) -> Check {
        Check { key: key.into(), step, note: note.into(), list, ..Default::default() }
    }
}
saved!(
    /// Something in a file that looks like a key. Its value is never written here.
    Leak {
        file: String,
        line: usize,
        start: String,
        mark: String,
        /// The file goes into the package as it is, so it can be left out of it.
        whole: bool,
    }
);
saved!(Parcel { file: String, bytes: u64, files: usize, sum: String });
saved!(
    /// What he chose before it begins.
    Wants {
        /// `fix`, `add`, `big` or `same`.
        bump: String,
        /// He goes on without the project's own tests, and it is written in the report.
        untested: bool,
        /// Files he leaves out.
        out: Vec<String>,
        /// Marks of what looks like a key and, he says, is none.
        fine: Vec<String>,
        /// What the plan he saw was made of. Another mark needs another look.
        mark: String,
    }
);
saved!(Ship {
    id: String,
    at: String,
    was: String,
    version: String,
    state: Step,
    stopped: bool,
    checks: Vec<Check>,
    leaks: Vec<Leak>,
    parcel: Option<Parcel>,
    /// Where it is, inside what the app keeps of this project.
    folder: String,
    /// The tasks whose work it is the first to carry.
    tasks: Vec<String>,
    /// Files of the project the app wrote for this: the version and the changes.
    wrote: Vec<String>,
    wants: Wants,
});
impl Ship {
    pub fn good(&self) -> bool {
        matches!(self.state, Step::Good | Step::Note)
    }
    /// Puts a line in its place.
    pub fn put(&mut self, c: Check) {
        match self.checks.iter_mut().find(|x| x.key == c.key) {
            Some(x) => *x = c,
            None => self.checks.push(c),
        }
    }
    /// It ended: what was never reached says so, and one bad line makes all of it bad.
    pub fn close(&mut self) {
        for c in &mut self.checks {
            match c.step {
                Step::Wait => (c.step, c.note) = (Step::Left, "ما وصلنا لها.".into()),
                Step::Run => (c.step, c.note) = (Step::Left, "وقفت قبل ما تخلص.".into()),
                _ => {}
            }
        }
        let has = |s: Step| self.checks.iter().any(|c| c.step == s);
        let whole = self.parcel.is_some()
            && self.checks.iter().any(|c| c.key == "opened" && matches!(c.step, Step::Good | Step::Note));
        self.state = if self.stopped || has(Step::Bad) || !whole {
            Step::Bad
        } else if has(Step::Note) || has(Step::Left) {
            Step::Note
        } else {
            Step::Good
        };
        if self.state == Step::Bad {
            self.parcel = None;
        }
    }
}

// ---- versions ----
fn numbers(v: &str) -> Option<[u64; 3]> {
    let core = v.trim().trim_start_matches('v').split(['-', '+']).next()?;
    let mut l = core.split('.').map(|x| x.parse::<u64>().ok());
    let out = [l.next()??, l.next().unwrap_or(Some(0))?, l.next().unwrap_or(Some(0))?];
    l.next().is_none().then_some(out)
}
/// The next one. A version that is no three numbers begins again from 1.0.0.
pub fn next(v: &str, how: &str) -> String {
    let Some([a, b, c]) = numbers(v) else { return "1.0.0".into() };
    match how {
        "big" => format!("{}.0.0", a + 1),
        "add" => format!("{a}.{}.0", b + 1),
        "fix" => format!("{a}.{b}.{}", c + 1),
        _ => format!("{a}.{b}.{c}"),
    }
}
/// The files a version is written in, the first that is there counts.
pub const VERSIONED: [&str; 4] = ["package.json", "Cargo.toml", "pyproject.toml", "VERSION"];
fn place(file: &str, text: &str) -> Option<std::ops::Range<usize>> {
    match file {
        // the first one that is not inside another object is the package's own
        "package.json" => {
            let (mut deep, mut quoted, mut skip) = (0, false, false);
            for (i, c) in text.char_indices() {
                if std::mem::take(&mut skip) {
                    continue;
                }
                match c {
                    '\\' if quoted => skip = true,
                    '"' => {
                        if !quoted
                            && deep == 1
                            && let Some(m) = re!(r#"^"version"\s*:\s*"([^"]*)""#).find_iter(&text[i..]).next()
                        {
                            return m.group(1).map(|r| i + r.start..i + r.end);
                        }
                        quoted = !quoted;
                    }
                    '{' | '[' if !quoted => deep += 1,
                    '}' | ']' if !quoted => deep -= 1,
                    _ => {}
                }
            }
            None
        }
        "Cargo.toml" | "pyproject.toml" => {
            let (mut at, mut inside) = (0, false);
            for l in text.split_inclusive('\n') {
                let t = l.trim();
                if t.starts_with('[') {
                    inside = ["[package]", "[project]", "[workspace.package]", "[tool.poetry]"].contains(&t);
                } else if inside && let Some(m) = re!(r#"^\s*version\s*=\s*"([^"]*)""#).find_iter(l).next() {
                    return m.group(1).map(|r| at + r.start..at + r.end);
                }
                at += l.len();
            }
            None
        }
        _ => {
            let t = text.trim();
            let at = text.find(t)?;
            (!t.is_empty() && !t.contains('\n')).then_some(at..at + t.len())
        }
    }
}
pub fn version_in(file: &str, text: &str) -> Option<String> {
    place(file, text).map(|r| text[r].to_string())
}
/// The same file with another version, and not a letter more.
pub fn with_version(file: &str, text: &str, v: &str) -> Option<String> {
    if file == "VERSION" && text.trim().is_empty() {
        return Some(format!("{v}\n"));
    }
    place(file, text).map(|r| format!("{}{v}{}", &text[..r.start], &text[r.end..]))
}

// ---- what is written about it ----
/// What was done since the last time, above what was there.
pub fn changes(old: &str, v: &str, day: &str, done: &[String]) -> String {
    let mut out = format!("## {v} ({day})\n\n");
    if done.is_empty() {
        out += "- تجهيز النسخة للتسليم.\n";
    }
    for d in done {
        out += &format!("- {}\n", brief(d, 160));
    }
    let old = old.trim_start_matches('\u{feff}');
    // it goes under the title when there is one
    let (title, rest) = match old.split_once('\n') {
        Some((t, rest)) if t.starts_with("# ") => (t.trim_end().to_string(), rest.trim_start()),
        None if old.starts_with("# ") => (old.trim_end().to_string(), ""),
        _ => ("# سجل التغييرات".into(), old.trim_start()),
    };
    format!("{title}\n\n{out}{}{rest}", if rest.is_empty() { "" } else { "\n" })
}
/// What is known of the project, for one that says nothing about itself.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub name: String,
    pub version: String,
    pub asked: String,
    /// How it is opened or run, one command a line.
    pub run: Vec<String>,
    pub build: Vec<String>,
    pub tests: Vec<String>,
    pub files: Vec<String>,
}
fn block(l: &[String]) -> String {
    format!("```\n{}\n```\n", l.join("\n"))
}
pub fn readme(f: &Facts) -> String {
    let mut s = format!("# {}\n\nالإصدار {}\n", f.name, f.version);
    if !f.asked.is_empty() {
        s += &format!("\n{}\n", brief(&f.asked, 600));
    }
    if !f.run.is_empty() {
        s += &format!("\n## التشغيل\n\n{}", f.run.iter().map(|x| format!("{x}\n")).collect::<String>());
    }
    if !f.build.is_empty() || !f.tests.is_empty() {
        s += "\n## للمطور\n";
        if !f.build.is_empty() {
            s += &format!("\nالبناء:\n\n{}", block(&f.build));
        }
        if !f.tests.is_empty() {
            s += &format!("\nالاختبارات:\n\n{}", block(&f.tests));
        }
    }
    if !f.files.is_empty() {
        s += &format!("\n## الملفات\n\n{}", f.files.iter().take(30).map(|x| format!("- `{x}`\n")).collect::<String>());
    }
    s + "\nكتب بطريق هذا الملف من بيانات المشروع لأنه بدون README.\n"
}
pub fn name_of(key: &str) -> &'static str {
    match key {
        "tests" => "الاختبارات",
        "build" => "بناء النسخة النهائية",
        "installer" => "المثبّت",
        "docs" => "المستندات",
        "licences" => "رخص الحزم",
        "secrets" => "الأسرار",
        "private" => "الملفات الخاصة",
        "package" => "الحزمة",
        _ => "تجربة الحزمة بعد فكها",
    }
}
fn word(s: Step) -> &'static str {
    match s {
        Step::Good => "نجح",
        Step::Note => "ملاحظة",
        Step::Bad => "فشل",
        _ => "ما انعمل",
    }
}
/// All of it on one page, with what is still open.
pub fn report(name: &str, x: &Ship) -> String {
    let mut s = format!("# تقرير التسليم: {name} {}\n\n", x.version);
    s += &match (&x.parcel, x.state) {
        (Some(p), Step::Good) => format!("جاهزة. الحزمة {} ({} ملفات).\nSHA-256: `{}`\n", p.file, p.files, p.sum),
        (Some(p), _) => format!("جاهزة مع ملاحظات. الحزمة {} ({} ملفات).\nSHA-256: `{}`\n", p.file, p.files, p.sum),
        _ => "ما تجهزت.\n".into(),
    };
    s += "\n| الفحص | النتيجة | الدليل |\n|---|---|---|\n";
    for c in &x.checks {
        s += &format!(
            "| {} | {} | {} |\n",
            name_of(&c.key),
            word(c.step),
            c.note.replace('|', "\\|").replace('\n', " ")
        );
    }
    let open: Vec<&Check> = x.checks.iter().filter(|c| matches!(c.step, Step::Note | Step::Bad | Step::Left)).collect();
    s += "\n## باقي\n\n";
    if open.is_empty() {
        s += "ما فيه ملاحظات مفتوحة.\n";
    }
    for c in open {
        s += &format!("- {}: {}\n", name_of(&c.key), c.note);
        s += &c.list.iter().take(40).map(|l| format!("  - {l}\n")).collect::<String>();
    }
    s + "\nما انرفع شيء ولا انتشر. الحزمة غير موقّعة رقمياً.\n"
}
/// The words of a commit. The first line is short, as git wants it.
pub fn commit_words(v: &str, done: &[String]) -> String {
    let mut s = format!("الإصدار {v}");
    if !done.is_empty() {
        s += "\n\n";
        s += &done.iter().take(20).map(|d| format!("- {}\n", brief(d, 160))).collect::<String>();
    }
    s.trim_end().into()
}
/// A pull request as a text to copy. Nobody is sent it.
pub fn pull_words(name: &str, x: &Ship, done: &[String]) -> String {
    let mut s = format!("# {name} {}\n\n## وش تغيّر\n\n", x.version);
    s += &if done.is_empty() {
        "- تجهيز النسخة.\n".into()
    } else {
        done.iter().map(|d| format!("- {}\n", brief(d, 200))).collect::<String>()
    };
    s += "\n## كيف تأكدنا\n\n";
    for c in &x.checks {
        s += &format!(
            "- {} {}: {}\n",
            if c.step == Step::Good { "[x]" } else { "[ ]" },
            name_of(&c.key),
            c.note.replace('\n', " ")
        );
    }
    s
}
/// A name for files and folders: letters of any language, numbers and dashes.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_alphanumeric() || c == '_' {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let s: String = out.chars().take(48).collect();
    let s = s.trim_matches('-');
    if s.is_empty() { "project".into() } else { s.into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_next_version() {
        let l: Vec<String> = ["fix", "add", "big", "same"].iter().map(|h| next("1.2.3", h)).collect();
        assert_eq!(l, ["1.2.4", "1.3.0", "2.0.0", "1.2.3"]);
        assert_eq!(
            (next("v0.9", "add").as_str(), next("", "fix").as_str(), next("beta", "big").as_str()),
            ("0.10.0", "1.0.0", "1.0.0")
        );
        assert_eq!(next("1.2.3-beta.1", "fix"), "1.2.4");
    }
    #[test]
    fn only_the_version_changes() {
        let j = "{\n  \"config\": { \"version\": \"9\" },\n  \"name\": \"a \\\"version\\\": \",\n  \"version\": \"1.0.0\",\n  \"dependencies\": {}\n}\n";
        assert_eq!(version_in("package.json", j).as_deref(), Some("1.0.0"));
        assert_eq!(with_version("package.json", j, "1.1.0").unwrap(), j.replace("1.0.0", "1.1.0"));
        let t = "[dependencies]\nx = { version = \"3\" }\n\n[package]\nname = \"a\"\nversion = \"0.1.0\"\n";
        assert_eq!(with_version("Cargo.toml", t, "0.2.0").unwrap(), t.replace("0.1.0", "0.2.0"));
        assert_eq!(version_in("Cargo.toml", "[dependencies]\nversion = \"3\"\n"), None);
        assert_eq!(with_version("VERSION", "1.0.0\n", "1.0.1").as_deref(), Some("1.0.1\n"));
        assert_eq!(with_version("VERSION", "", "1.0.0").as_deref(), Some("1.0.0\n"));
    }
    #[test]
    fn the_changes_go_above_what_was_there() {
        let a = changes("", "1.0.0", "2026-12-25", &["صفحة المتجر".into()]);
        assert_eq!(a, "# سجل التغييرات\n\n## 1.0.0 (2026-12-25)\n\n- صفحة المتجر\n");
        let b = changes(&a, "1.1.0", "2026-12-26", &[]);
        assert!(
            b.starts_with("# سجل التغييرات\n\n## 1.1.0 (2026-12-26)\n")
                && b.ends_with("## 1.0.0 (2026-12-25)\n\n- صفحة المتجر\n"),
            "{b}"
        );
        assert!(changes("# Changes\n\nold", "2.0.0", "d", &[]).starts_with("# Changes\n\n## 2.0.0 (d)"));
    }
    #[test]
    fn it_is_ready_only_when_the_package_was_made_and_opened() {
        let c = |k: &str, s| Check::new(k, s, "", vec![]);
        let mut x = Ship {
            parcel: Some(Parcel::default()),
            checks: vec![c("tests", Step::Good), c("opened", Step::Good)],
            ..Default::default()
        };
        x.close();
        assert_eq!(x.state, Step::Good);
        x.put(c("licences", Step::Note));
        x.close();
        assert!(x.state == Step::Note && x.good());
        // a build that failed takes the package with it
        x.put(c("build", Step::Bad));
        x.close();
        assert!(x.state == Step::Bad && x.parcel.is_none());
        let mut y = Ship { checks: vec![c("tests", Step::Good), c("package", Step::Wait)], ..Default::default() };
        y.close();
        assert!(!y.good() && y.checks[1].step == Step::Left);
        assert!(report("متجر", &y).contains("ما تجهزت") && !pull_words("متجر", &y, &[]).contains("[x] الحزمة"));
    }
    #[test]
    fn names_for_files() {
        assert_eq!(
            (slug("متجر تمور  النخلة!").as_str(), slug("My App (2)").as_str(), slug("…").as_str()),
            ("متجر-تمور-النخلة", "my-app-2", "project")
        );
    }
}
