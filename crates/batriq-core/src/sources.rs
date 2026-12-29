//! What a page or a public register says, read by the app itself before anyone relies on it. How it is fetched is somewhere else; here it is judged.
use crate::alike::words;
use crate::answers::Studied;
use crate::gate::signs;
use crate::model::{Cite, Fact};
use crate::re;
use crate::text::{Find, brief, flat, len, trim};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;
use url::Url;

/// Only letters and numbers, so the same words are found however they are written.
fn bones(s: &str) -> String {
    let s: String = s.nfkc().collect::<String>().to_lowercase();
    let s: String = s.chars().filter(|c| !matches!(c, '\u{64b}'..='\u{652}' | '\u{640}')).collect();
    trim(&re!(r"[^\p{L}\p{N}]+", "u").swap(&s, " ")).to_string()
}
fn decode(s: &str) -> String {
    signs(s, " ")
}
/// Are these words on the page, in this order?
pub fn has_quote(html: &str, quote: &str) -> bool {
    let q = bones(quote);
    let page = re!(r"<(script|style|noscript)\b[\s\S]*?<\/\1>", "i").swap(html, " ");
    let page = bones(&decode(&re!("<[^>]+>").swap(&page, " ")));
    len(&q) >= 12 && format!(" {page} ").contains(&format!(" {q} "))
}
/// How far a source could be checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Seen {
    /// Opened, and the quoted words are there.
    Read,
    /// Opened, the words were not found.
    Open,
    /// It would not let the app in.
    Closed,
    /// No such page.
    #[default]
    Dead,
}
impl Seen {
    pub fn id(self) -> &'static str {
        match self {
            Seen::Read => "read",
            Seen::Open => "open",
            Seen::Closed => "closed",
            Seen::Dead => "dead",
        }
    }
}
/// What came back for an address. `text`: None when it could not be unpacked. `whole`: it was not cut for its length.
#[derive(Debug, Clone, Default)]
pub struct Page {
    pub status: u16,
    pub kind: String,
    pub text: Option<String>,
    pub whole: bool,
}
pub fn judge_page(p: &Page, quote: &str) -> (Seen, String) {
    match p.status {
        200 => {}
        401 | 403 | 405 | 406 | 429 | 451 | 503 => return (Seen::Closed, String::new()),
        _ => return (Seen::Dead, String::new()),
    }
    let Some(text) = p.text.as_ref().filter(|_| re!("text|json|xml", "i").is(&p.kind)) else {
        return (Seen::Open, String::new());
    };
    let title = re!(r"<title[^>]*>([\s\S]{1,300}?)<\/title>", "i").take(text, 1).unwrap_or("");
    (if has_quote(text, quote) { Seen::Read } else { Seen::Open }, brief(&decode(title), 140))
}
/// Where a published guide is kept: the page of its repository, and its text at one fixed version.
#[derive(Debug, Clone, PartialEq)]
pub struct Repository {
    pub home: String,
    pub raw: String,
}
/// Source discovery only: a repository never gets installed or run. None: it is not the address of a guide. An error: it is one we do not trust.
pub fn repository(url: &str) -> Option<Result<Repository, ()>> {
    let u = Url::parse(url).ok()?;
    let host = u.host_str()?;
    if !["github.com", "raw.githubusercontent.com"].contains(&host) || !re!(r"\/skill\.md$", "i").is(u.path()) {
        return None;
    }
    let mut p: Vec<&str> = u.path().split('/').collect();
    if host == "github.com" && (p.len() < 4 || p.remove(3) != "blob") {
        return Some(Err(()));
    }
    let plain = |x: &&str| re!(r"^[\w-][\w.-]*$").is(x);
    let good = p.len() > 4
        && re!("^[a-f0-9]{40}$", "i").is(p[3])
        && p[1..3].iter().chain(&p[4..]).all(plain)
        && p.last() == Some(&"SKILL.md")
        && u.query().is_none_or(str::is_empty);
    Some(
        good.then(|| Repository {
            home: format!("https://github.com/{}/{}", p[1], p[2]),
            raw: format!("https://raw.githubusercontent.com{}", p.join("/")),
        })
        .ok_or(()),
    )
}
/// What the researchers made of what they read, as rules for this task alone. Only from two places that were really read, and never anything to run.
pub fn field_guide(s: &Studied, found: &[Fact], unsafe_words: impl Fn(&str) -> bool) -> Vec<String> {
    let Some(skill) = &s.skill else { return vec![] };
    let mut sites: Vec<&str> = found
        .iter()
        .filter(|f| f.state == "read")
        .map(|f| if f.more.contains_key("repository") { "github.com" } else { f.site.as_str() })
        .collect();
    sites.sort_unstable();
    sites.dedup();
    if sites.len() < 2 {
        return vec![];
    }
    let clean = |x: &&str| {
        !trim(x).is_empty()
            && len(x) <= 300
            && !unsafe_words(x)
            && !re!(r"[\r\n`<>]|https?:|\b(?:sudo|npm|curl|powershell|eval|install|exec|token|password)\b", "i").is(x)
    };
    let of = |v: &Value, n: usize| -> Vec<String> {
        v.as_array().into_iter().flatten().filter_map(Value::as_str).filter(clean).take(n).map(str::to_string).collect()
    };
    let steps = of(&skill["steps"], 8);
    if steps.len() < 2 {
        return vec![];
    }
    steps.into_iter().chain(of(&skill["avoid"], 4).into_iter().map(|x| format!("تجنب {x}"))).collect()
}

// ---- references ----
/// How many of them the app looks up for one file.
pub const MOST_CITES: usize = 40;
pub fn dois_in(text: &str) -> Vec<String> {
    let mut out = vec![];
    for m in re!(r#"\b10\.\d{4,9}\/[^\s"'<>|،؛«»`\]}]+"#).find_iter(text) {
        let end = |s: &str| s.trim_end_matches(['.', ',', ';', ':', '*', '_']).to_string();
        let mut d = end(&text[m.range()]);
        while d.ends_with(')') && d.matches(')').count() > d.matches('(').count() {
            d.pop();
            d = end(&d);
        }
        let d = re!(r"\/(?:full|abstract|pdf|epdf|html|meta)$").swap(&d.to_lowercase(), "");
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}
/// Is the last digit of the number the one the others lead to?
pub fn good_isbn(n: &str) -> bool {
    let digit = |c: u8| if c == b'X' { 10 } else { u32::from(c - b'0') };
    let b = n.as_bytes();
    if re!(r"^\d{9}[\dX]$").is(n) {
        return b.iter().zip((1..=10).rev()).map(|(c, w)| digit(*c) * w).sum::<u32>().is_multiple_of(11);
    }
    re!(r"^97[89]\d{10}$").is(n)
        && b.iter().zip([1, 3].into_iter().cycle()).map(|(c, w)| digit(*c) * w).sum::<u32>().is_multiple_of(10)
}
pub fn isbns_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for m in re!(r"ISBN(?:-1[03])?[\s:*_\u200e\u200f|()]*((?:97[89][-\s]?)?\d[\d\s-]{7,14}[\dXx])", "i").find_iter(text)
    {
        let n = m.group(1).map_or("", |r| &text[r]);
        let n = re!(r"[\s-]").swap(n, "").to_uppercase();
        if (n.len() == 10 || n.len() == 13) && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}
/// The references of a text, each with what is known of it from before. One without a `state` has to be looked up.
pub fn cites_in(text: &str, known: &[Cite]) -> Vec<Cite> {
    let sure = |c: &&Cite| c.state != "unknown" && !(c.kind == "DOI" && c.state == "found" && c.title.is_empty());
    let one = |id: String, kind: &str| {
        known.iter().filter(sure).find(|c| c.id == id).cloned().unwrap_or_else(|| Cite {
            id,
            kind: kind.into(),
            ..Default::default()
        })
    };
    dois_in(text)
        .into_iter()
        .map(|d| one(d, "DOI"))
        .chain(isbns_in(text).into_iter().map(|n| one(n, "ISBN")))
        .take(MOST_CITES)
        .collect()
}
fn put(c: &mut Cite, state: &str) {
    c.state = state.into();
}
/// What Crossref says of a paper. False: it does not know it, so another register is asked.
pub fn from_crossref(c: &mut Cite, j: &Value) -> bool {
    let m = &j["message"];
    if !m.is_object() {
        return false;
    }
    let or = |a: &'static str, b: &'static str| if m[a].is_null() { &m[b] } else { &m[a] };
    let who = &or("author", "editor")[0];
    let word = |v: &Value| v.as_str().unwrap_or("").to_string();
    put(c, "found");
    c.title = flat(&re!("<[^>]+>").swap(m["title"][0].as_str().unwrap_or(""), ""));
    c.who = if who["family"].is_null() { word(&who["name"]) } else { word(&who["family"]) };
    c.year = or("issued", "published")["date-parts"][0][0].as_i64();
    c.place = word(&m["container-title"][0]);
    let changes = or("update-to", "updated-by").as_array();
    c.taken = changes.into_iter().flatten().any(|u| re!("retract", "i").is(u["type"].as_str().unwrap_or("")));
    true
}
/// Other registers than Crossref.
pub fn from_handles(c: &mut Cite, status: u16, j: &Value) {
    put(
        c,
        if j["responseCode"] == 1 {
            "found"
        } else if status == 404 || j["responseCode"] == 100 {
            "none"
        } else {
            "unknown"
        },
    );
}
pub fn from_library(c: &mut Cite, j: &Value) {
    let word = |k: &str| j[k].as_str().filter(|s| !s.is_empty());
    let Some(title) = word("title") else { return put(c, "unknown") };
    put(c, "found");
    c.title = [Some(title), word("subtitle")].into_iter().flatten().collect::<Vec<_>>().join(": ");
    c.year = re!(r"\d{4}").take(word("publish_date").unwrap_or(""), 0).and_then(|y| y.parse().ok()).filter(|y| *y != 0);
}
/// Those of them that are in the finished file.
pub fn cites_of(list: &[Cite], body: &str) -> Vec<Cite> {
    let here: Vec<String> = dois_in(body).into_iter().chain(isbns_in(body)).collect();
    let has = words(body);
    let one = |c: &Cite| {
        let w = words(&c.title);
        let part = w.iter().filter(|y| has.contains(*y)).count() as f64 / w.len() as f64;
        Cite { same: if w.len() > 1 { Some(part >= 0.6) } else { c.same }, ..c.clone() }
    };
    list.iter().filter(|c| here.contains(&c.id)).map(one).collect()
}
pub fn cite_list(list: &[Cite]) -> String {
    let line = |c: &Cite| {
        let what = match c.state.as_str() {
            "none" => "غير موجود في السجل الرسمي".to_string(),
            "unknown" => "ما قدر التطبيق يتأكد منه".to_string(),
            _ if c.title.is_empty() => "موجود".to_string(),
            _ => {
                let year = c.year.map_or(String::new(), |y| y.to_string());
                let all: Vec<&str> = [&c.title, &c.who, &year, &c.place]
                    .into_iter()
                    .map(String::as_str)
                    .filter(|x| !x.is_empty())
                    .collect();
                let taken = if c.taken { ". تنبيه: الورقة مسحوبة" } else { "" };
                let other = if c.same == Some(false) {
                    ". هذا العنوان غير مكتوب في الملف، فتأكد أن الرقم للمرجع الصحيح"
                } else {
                    ""
                };
                format!("موجود، وعنوانه في السجل: {}{taken}{other}", all.join("، "))
            }
        };
        format!("- {} {}: {what}", c.kind, c.id)
    };
    list.iter().map(line).collect::<Vec<_>>().join("\n")
}
/// What is wrong for certain. Nobody needs to be asked about it.
pub fn bad_cites(list: &[Cite]) -> Vec<String> {
    let one = |c: &Cite| match (c.taken, c.kind.as_str()) {
        (true, _) => format!("المرجع {} ورقة مسحوبة. استبدله.", c.id),
        (_, "ISBN") => format!("رقم ISBN {} غير صحيح: خانة التحقق لا تنطبق. صحّحه من صفحة الناشر.", c.id),
        _ => format!("رقم DOI {} غير موجود في السجل الرسمي. صحّحه من صفحة الناشر أو احذف المرجع.", c.id),
    };
    list.iter().filter(|c| c.state == "none" || c.taken).map(one).collect()
}
