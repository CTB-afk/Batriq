//! Passwords and keys inside what a member would be sent, or inside what is written down. Each is replaced by a name made from it,
//! so a file he sends back with that name in it gets its own value again, and nobody but this computer ever sees the value.
use crate::keep::hex;
use crate::re;
use std::collections::BTreeMap;
use std::ops::Range;

const NAME: &str = "HIDDEN_SECRET_";
fn name_of(value: &str) -> String {
    format!("{NAME}{}", &hex(format!("batriq:{value}").as_bytes())[..10])
}
/// Words that stand where a secret would, in examples and in code.
fn made_up(v: &str) -> bool {
    let low = v.to_lowercase();
    let example = [
        "example",
        "your",
        "changeme",
        "change_me",
        "placeholder",
        "xxxx",
        "****",
        "....",
        "<",
        "{",
        "$",
        "%",
        "process.env",
        "env.",
        "hidden_secret",
        "‹",
        "dummy",
        "sample",
    ];
    example.iter().any(|x| low.contains(x)) || low.chars().collect::<std::collections::BTreeSet<_>>().len() < 5
}
/// Letters and digits, or signs, mixed: a word of a language is not a password.
fn mixed(v: &str) -> bool {
    let (mut letter, mut digit, mut sign) = (false, false, false);
    for c in v.chars() {
        letter |= c.is_alphabetic();
        digit |= c.is_numeric();
        sign |= !c.is_alphanumeric() && c != '_' && c != '-' && c != '.' && c != '/';
    }
    (letter && digit) || (sign && (letter || digit))
}
/// Where each one is, in order and never one over another.
pub fn find(text: &str) -> Vec<Range<usize>> {
    let mut l: Vec<Range<usize>> = vec![];
    // what is a key by its own form
    let sure = re!(
        r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?(?:-----END [A-Z ]*PRIVATE KEY-----|$)|\b(?:sk|pk|rk)[-_](?:live|test|proj|ant|or)?[-_A-Za-z0-9]{16,}|\bgh[pousr]_[A-Za-z0-9]{20,}|\bgithub_pat_[A-Za-z0-9_]{20,}|\bxox[abeprs]-[-A-Za-z0-9]{10,}|\b(?:AKIA|ASIA)[A-Z0-9]{16}\b|\bAIza[-_A-Za-z0-9]{30,}|\bglpat-[-_A-Za-z0-9]{16,}|\bnpm_[A-Za-z0-9]{30,}|\beyJ[-_A-Za-z0-9]{8,}\.[-_A-Za-z0-9]{8,}\.[-_A-Za-z0-9]{8,}|\b\d{8,10}:AA[-_A-Za-z0-9]{30,}"
    );
    l.extend(sure.find_iter(text).map(|m| m.range()));
    // a value given to a name that says what it is
    let named = re!(
        r#"(?:pass(?:word|wd|phrase)?|pwd|secret|api[_-]?key|access[_-]?key|private[_-]?key|(?:access|auth|refresh|bearer|bot)?[_-]?token|client[_-]?secret|credentials?|كلمة (?:السر|المرور)|الرقم السري|المفتاح السري)["'`]?\s*(?:[:=：]|=>|هي|هو)\s*(?:["'`]([^"'`\r\n]{6,200})["'`]|([^\s"'`,;()\[\]{}<>]{6,200}))"#,
        "i"
    );
    for m in named.find_iter(text) {
        let (Some(r), bare) = (m.group(1).or(m.group(2)), m.group(1).is_none()) else { continue };
        let v = &text[r.clone()];
        // a call, a type or another name is not a value
        let code = bare && (text[r.end..].starts_with('(') || (v.contains('.') && !mixed(v)));
        if !code && mixed(v) && !made_up(v) {
            l.push(r);
        }
    }
    // the password inside an address
    for m in re!(r"\b[a-z][a-z0-9+.-]{1,20}:\/\/[^\s:/@]{1,80}:([^\s:/@]{3,120})@", "i").find_iter(text) {
        if let Some(r) = m.group(1).filter(|r| !made_up(&text[r.clone()])) {
            l.push(r);
        }
    }
    l.sort_by_key(|r| (r.start, std::cmp::Reverse(r.end)));
    let mut out: Vec<Range<usize>> = vec![];
    for r in l {
        if out.last().is_none_or(|x| r.start >= x.end) {
            out.push(r);
        }
    }
    out
}
/// The text without them, and how many different ones there were.
pub fn hide(text: &str) -> (String, usize) {
    let l = find(text);
    if l.is_empty() {
        return (text.into(), 0);
    }
    let (mut out, mut at, mut seen) = (String::with_capacity(text.len()), 0, std::collections::BTreeSet::new());
    for r in l {
        let n = name_of(&text[r.clone()]);
        out += &text[at..r.start];
        out += &n;
        seen.insert(n);
        at = r.end;
    }
    out += &text[at..];
    (out, seen.len())
}
/// Where each of the words he keeps to himself is, however its letters are written.
fn kept(text: &str, words: &[String]) -> Vec<Range<usize>> {
    let mut l: Vec<Range<usize>> = vec![];
    let low = text.to_lowercase();
    // a letter that changes its length when it is made small would move every place after it
    let (hay, small) = if low.len() == text.len() { (low.as_str(), true) } else { (text, false) };
    for w in words.iter().filter(|w| !w.trim().is_empty()) {
        let w = if small { w.to_lowercase() } else { w.clone() };
        l.extend(hay.match_indices(&w).map(|(i, m)| i..i + m.len()));
    }
    l.retain(|r| text.is_char_boundary(r.start) && text.is_char_boundary(r.end));
    l.sort_by_key(|r| (r.start, std::cmp::Reverse(r.end)));
    let mut end = 0;
    l.retain(|r| {
        r.start >= end && {
            end = r.end;
            true
        }
    });
    l
}
/// The text without the words he keeps to himself, and how many places they stood in.
pub fn mask(text: &str, words: &[String]) -> (String, usize) {
    let l = kept(text, words);
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    for r in &l {
        out += &text[at..r.start];
        out += &name_of(&text[r.clone()]);
        at = r.end;
    }
    out += &text[at..];
    (out, l.len())
}
/// Those words under their names, as he wrote them and as they stand in these texts.
pub fn masked<'a>(texts: impl IntoIterator<Item = &'a str>, words: &[String]) -> BTreeMap<String, String> {
    let own = words.iter().map(|w| (name_of(w), w.clone()));
    let there = texts
        .into_iter()
        .flat_map(|t| kept(t, words).into_iter().map(move |r| (name_of(&t[r.clone()]), t[r].to_string())));
    own.chain(there).collect()
}
/// Is one of the names in it?
pub fn has_name(text: &str) -> bool {
    text.contains(NAME)
}
/// Every value in these texts under its name.
pub fn known<'a>(texts: impl IntoIterator<Item = &'a str>) -> BTreeMap<String, String> {
    texts
        .into_iter()
        .flat_map(|t| find(t).into_iter().map(move |r| (name_of(&t[r.clone()]), t[r].to_string())))
        .collect()
}
/// The values stand in their places again. What is not known stays a name.
pub fn show(text: &str, known: &BTreeMap<String, String>) -> String {
    known.iter().fold(text.to_string(), |t, (n, v)| t.replace(n, v))
}

#[cfg(test)]
mod tests {
    use super::*;
    // made up here, and put together so that no scanner takes this file for a leak
    fn key() -> String {
        ["sk", "live", "4fK9xQ2mZ7pL1vB8nR3t"].join("_")
    }
    #[test]
    fn a_word_he_keeps_is_hidden_however_it_is_written() {
        let words = vec!["Horizon Co".to_string(), "شركة الأفق".to_string()];
        let said = "العقد مع شركة الأفق، و HORIZON CO توقع معها Horizon Co";
        let (t, n) = mask(said, &words);
        assert!(n == 3 && !t.to_lowercase().contains("horizon") && !t.contains("الأفق"), "{t}");
        assert_eq!(show(&t, &masked([said], &words)), said);
        assert_eq!(mask("لا شيء", &words), ("لا شيء".into(), 0));
        assert_eq!(mask("İ Horizon Co", &words).1, 1);
    }
    #[test]
    fn a_secret_never_leaves_and_comes_back_only_here() {
        let k = key();
        let text = format!(
            "const apiKey = \"{k}\";\npassword: Qahwa#2291x\nDB=postgres://noor:hunter77@db.local/x\nكلمة السر: Ab12cd!9"
        );
        let (out, n) = hide(&text);
        assert_eq!(n, 4, "{out}");
        for s in [k.as_str(), "Qahwa#2291x", "hunter77", "Ab12cd!9"] {
            assert!(!out.contains(s), "{s} in {out}");
        }
        assert_eq!(show(&out, &known([text.as_str()])), text);
        assert_eq!(hide(&out), (out.clone(), 0), "hidden once is enough");
        assert_eq!(show(&out, &BTreeMap::new()), out, "elsewhere it stays a name");
    }
    #[test]
    fn code_and_plain_words_stay() {
        for s in [
            "password: string",
            "const token = getToken();",
            "token = req.headers.authorization",
            "secret: process.env.SECRET_KEY",
            "api_key: \"your-api-key-here\"",
            "<input type=\"password\" placeholder=\"كلمة السر\">",
            "color: #ff00aa; --token-size: 12px",
            "commit 9fceb02d0ae598e95dc970b74767f19372d61af8",
            "كلمة السر: ثمانية حروف على الأقل",
            "https://example.com:8080/a@b",
        ] {
            assert_eq!(hide(s), (s.into(), 0), "{s}");
        }
    }
    #[test]
    fn a_private_key_goes_whole() {
        let k = format!("-----BEGIN {} KEY-----\nMIIabc\ndef\n-----END {0} KEY-----", "PRIVATE");
        let (out, n) = hide(&format!("before\n{k}\nafter"));
        assert!(n == 1 && !out.contains("MIIabc") && out.starts_with("before\n") && out.ends_with("\nafter"), "{out}");
    }
}
