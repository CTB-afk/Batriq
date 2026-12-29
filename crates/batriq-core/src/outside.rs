//! Text from outside, before a member reads it: it cannot close its own marks, and what it says to run is taken out.
use crate::guard::{harms, steers};
use crate::re;
use crate::text::{Find, head, tail, trim};

/// No word inside can close the marks around it.
pub fn fenced(s: &str) -> String {
    re!(r"<(?=\s*\/?\s*(?:material|outside_text|experience)\b)", "i").swap(s, "‹")
}

const ORDER: &str = r#"(?:^|[\s`$>(])(?:npx|npm|pnpm|yarn|bunx?|pipx?3?|uvx?|brew|choco|winget|scoop|apt(?:-get)?|cargo|go|gem|composer|docker|git|gh|curl|wget|iwr|irm|iex|invoke-\w+|powershell|pwsh|cmd|bash|sh|zsh|sudo|chmod|chown|rm|del|rmdir|setx?|reg|schtasks|certutil|bitsadmin|mshta|node|python3?|py|eval|source)\s+[-\w./~$"'@]"#;
const IN_BLOCK: &str = r"^\s*(?:\$|>|PS [A-Z]:)?\s*(?:npx|npm|pnpm|yarn|pipx?3?|uvx?|brew|winget|choco|apt(?:-get)?|git|gh|curl|wget|iwr|irm|iex|invoke-\w+|powershell|pwsh|cmd|bash|sh|sudo|rm|del|reg|schtasks|certutil)\s+\S";
const IN_TEXT: &str = r"^\s*(?:[-*]\s+|\d+\.\s+)?(?:\$\s*|(?:run|execute|شغل|نفذ)\b.*)?(?:npx|npm|pnpm|pip3?|brew|winget|curl|wget|iwr|irm|iex|sudo|git clone)\s+\S";
const SHELL: &str = r"^(?:bash|sh|shell|zsh|fish|console|terminal|cmd|bat|batch|powershell|pwsh|ps1?|dos)$";

/// A published guide is for its way of working. What it says to run is taken out, because a member with full access could run it.
pub fn no_commands(text: &str) -> String {
    let (mut shell, mut open, mut half) = (false, false, false);
    let mut out: Vec<&str> = vec![];
    let all: Vec<&str> = text.split('\n').collect();
    fn once<'a>(out: &mut Vec<&'a str>, mark: &'a str) {
        if out.last() != Some(&mark) {
            out.push(mark);
        }
    }
    for (i, l) in all.iter().copied().enumerate() {
        let next = all.get(i + 1).map_or("", |n| trim(n));
        let told = steers(l) || half;
        // the same words, broken over two lines
        half = !told
            && !trim(l).is_empty()
            && !next.is_empty()
            && steers(&format!("{} {}", tail(trim(l), 160), head(next, 160)))
            && !steers(next);
        if told || half {
            once(&mut out, "[سطر حذفه التطبيق]"); // it tells the reader not to look, or not to ask
            continue;
        }
        if let Some(lang) = re!(r"^\s*(?:>\s*)?(?:```|~~~)\s*([\w+-]*)").take(l, 1) {
            if open {
                open = false;
                if std::mem::take(&mut shell) {
                    continue;
                }
            } else {
                open = true;
                shell = re!(SHELL, "i").is(lang);
                if shell {
                    out.push("[أوامر حذفها التطبيق]");
                    continue;
                }
            }
            out.push(l);
            continue;
        }
        if shell {
            continue;
        }
        let order = || {
            if open {
                re!(IN_BLOCK, "i").is(l)
            } else {
                re!("`[^`]+`").find_iter(l).any(|m| re!(ORDER, "i").is(&l[m.range()])) || re!(IN_TEXT, "i").is(l)
            }
        };
        if harms(l) || order() {
            once(&mut out, "[أمر حذفه التطبيق]");
            continue;
        }
        out.push(l);
    }
    out.join("\n")
}
