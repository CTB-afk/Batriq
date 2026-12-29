//! What a member wrote, read the way he meant it. A slip in the form (a comma too many, a line broken inside a sentence, a word before the answer)
//! is put right here, so a whole turn is not spent on it again. What is missing is never filled in: a reply that was cut off stays unread.
use crate::re;
use crate::text::{Find, len, lines, space, trim, trim_end};
use serde_json::Value;

fn parse(s: &str) -> Option<Value> {
    // a text cut in the middle of a sign holds half of it: the half is left out, not the reply
    let half =
        re!(r"(\\\\)|(\\u[dD][89abAB][0-9a-fA-F]{2}\\u[dD][c-fC-F][0-9a-fA-F]{2})|\\u[dD][89a-fA-F][0-9a-fA-F]{2}");
    let read = serde_json::from_str::<Value>(s).ok();
    let read = read.or_else(|| {
        let whole = half.swap_by(s, |m| {
            if m.group(1).is_some() || m.group(2).is_some() { s[m.range()].to_string() } else { String::new() }
        });
        (whole.len() < s.len()).then(|| serde_json::from_str(&whole).ok())?
    });
    read.filter(|v| v.is_object() || v.is_array())
}

/// The objects standing in a text, each from its { to its own }. The second value: the last one never ended.
pub fn objects(text: &str) -> (Vec<&str>, bool) {
    let (mut out, mut from, mut depth, mut inside, mut skip) = (vec![], 0, 0u32, false, false);
    for (i, c) in text.char_indices() {
        if skip {
            skip = false;
        } else if inside {
            match c {
                '\\' => skip = true,
                '"' => inside = false,
                _ => {}
            }
        } else if depth > 0 && c == '"' {
            inside = true;
        } else if c == '{' {
            if depth == 0 {
                from = i;
            }
            depth += 1;
        } else if c == '}' && depth > 0 {
            depth -= 1;
            if depth == 0 {
                out.push(&text[from..=i]);
            }
        }
    }
    (out, depth > 0)
}

/// The same object with the usual slips put right. None when that was not enough.
pub fn mend(text: &str) -> Option<Value> {
    let t: Vec<char> = text.chars().collect();
    let ends = |i: usize| t[i.min(t.len())..].iter().take(40).find(|c| !space(**c)).is_none_or(|c| ",:}]".contains(*c));
    let hex = |i: usize| i + 4 <= t.len() && t[i..i + 4].iter().all(char::is_ascii_hexdigit);
    let (mut out, mut inside, mut i) = (String::with_capacity(text.len()), false, 0);
    while i < t.len() {
        let (c, next) = (t[i], t.get(i + 1).copied());
        if inside {
            match c {
                '\\' => match next {
                    Some(n) if "\"\\/bfnrtu".contains(n) && (n != 'u' || hex(i + 2)) => {
                        out.push(c);
                        out.push(n);
                        i += 1;
                    }
                    _ => out.push_str("\\\\"),
                },
                '"' if ends(i + 1) => {
                    inside = false;
                    out.push(c);
                }
                '"' => out.push_str("\\\""), // a word in quotation marks inside a sentence
                '\n' => out.push_str("\\n"),
                '\r' => {}
                '\t' => out.push_str("\\t"),
                _ => out.push(c),
            }
        } else if c == '"' {
            inside = true;
            out.push(c);
        } else if c == '/' && next == Some('/') {
            while i < t.len() && t.get(i + 1) != Some(&'\n') {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            i = past_comment(&t, i)? - 1;
        } else if c != ',' || !matches!(after_blanks(&t, i + 1), Some('}' | ']' | ',')) {
            out.push(c);
        }
        i += 1;
    }
    if inside { None } else { parse(&out) }
}
fn past_comment(t: &[char], at: usize) -> Option<usize> {
    (at..t.len().saturating_sub(1)).find(|&i| t[i] == '*' && t[i + 1] == '/').map(|i| i + 2)
}
/// The first character that is neither white space nor inside a comment.
fn after_blanks(t: &[char], mut i: usize) -> Option<char> {
    while i < t.len() {
        if space(t[i]) {
            i += 1;
        } else if t[i] == '/' && t.get(i + 1) == Some(&'/') {
            match t[i..].iter().position(|c| *c == '\n') {
                Some(n) => i += n + 1,
                None => return Some('/'),
            }
        } else if t[i] == '/' && t.get(i + 1) == Some(&'*') {
            match past_comment(t, i + 2) {
                Some(n) => i = n,
                None => return Some('/'),
            }
        } else {
            return Some(t[i]);
        }
    }
    None
}

/// The object a reply holds. The largest that can be read wins: a small example inside a sentence is not the answer.
pub fn json(text: &str) -> Option<Value> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let (a, b) = (text.find('{')?, text.rfind('}')?);
    if b < a {
        return None;
    }
    let all = &text[a..=b];
    if let Some(v) = parse(all) {
        return Some(v);
    }
    let size = |mut l: Vec<&'_ str>| -> Vec<String> {
        l.sort_by_key(|x| std::cmp::Reverse(len(x)));
        l.into_iter().map(str::to_string).collect()
    };
    let (list, open) = objects(text);
    let fences: Vec<&str> = re!(r"```[\w-]*[^\S\n]*\r?\n([\s\S]*?)\r?\n[^\S\n]*```", "g")
        .find_iter(text)
        .filter_map(|m| m.group(1).map(|r| trim(&text[r])))
        .filter(|x| x.starts_with('{') && x.ends_with('}'))
        .collect();
    let whole = fences.iter().copied().chain(if open { vec![] } else { list.clone() }).collect();
    if let Some(v) = size(whole).iter().find_map(|x| parse(x)) {
        return Some(v);
    }
    if cut_off(text) {
        return None;
    }
    size(fences.into_iter().chain([all]).chain(list).collect()).iter().find_map(|x| mend(x))
}

/// Did the reply stop before its object ended? Counted without strings, so a stray quotation mark does not decide it.
pub fn cut_off(text: &str) -> bool {
    let Some(a) = text.find('{') else { return false };
    let s = trim_end(&text[a..]);
    let s = trim_end(s.strip_suffix("```").unwrap_or(s));
    let count = |set: [char; 2]| s.chars().filter(|c| set.contains(c)).count();
    let closed = s.ends_with(['}', ']'])
        || s.rfind(['{', '}']).is_some_and(|i| s[i..].starts_with('}') && len(&s[i + 1..]) <= 1200);
    !closed || count(['{', '[']) > count(['}', ']'])
}

/// The part of a file that did arrive, without its last, broken line. None when there is too little to keep.
pub fn arrived_part(text: &str, least: usize) -> Option<String> {
    let body = re!(r"<<<FILE [^\n>]*>>>\r?\n([\s\S]*)$").take(text, 1)?;
    if body.contains("<<<END>>>") {
        return None;
    }
    let mut l = lines(&re!(r"<{1,3}E?N?D?>{0,2}$").swap(body, ""));
    l.pop();
    let kept = trim_end(&l.join("\n")).to_string();
    (len(&kept) >= least).then_some(kept)
}

/// The first part and what came after it. Lines said twice are kept once; a file sent whole again is taken as it is.
pub fn join_parts(part: &str, rest: &str) -> String {
    let (a, b) = (lines(part), lines(rest));
    let first = a.iter().find(|l| !trim(l).is_empty()).map_or("", |l| trim(l));
    let start = lines(part.trim_start_matches(space));
    if let Some(at) = b.iter().position(|l| !trim(l).is_empty())
        && trim(&b[at]) == first
        && b.len() > 3
        && b[at..].iter().take(4).enumerate().all(|(i, l)| start.get(i) == Some(l))
    {
        return rest.to_string();
    }
    for k in (1..=80.min(a.len()).min(b.len())).rev() {
        let same = a[a.len() - k..].iter().zip(&b[..k]).all(|(x, y)| trim_end(x) == trim_end(y));
        if same && b[..k].iter().any(|l| len(trim(l)) > 3) {
            return a.iter().chain(&b[k..]).cloned().collect::<Vec<_>>().join("\n");
        }
    }
    a.into_iter().chain(b).collect::<Vec<_>>().join("\n")
}
