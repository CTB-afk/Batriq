//! Finding what is alike, by words: no model and no quota.
use crate::text::len;
use indexmap::IndexSet;
use std::collections::HashSet;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

pub type Words = IndexSet<String>;
static STOP: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    "من في على عن الى مع ثم او ان هذا هذه ذلك التي الذي كل بعض غير بدون هو هي ما لا لم لن قد كان يكون تكون اريد ابغى ابي نبي سوي سو سوا لي لنا له لها فيه فيها وش اللي عشان حق مثل بحيث عند بعد قبل بين اكثر جدا فقط يعني كمان the a an of to for and with in on".split(' ').collect()
});
static COMMON: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    "صفح موقع تطبيق مشروع واجه عربي نظام برنامج ملف زر صور شاش واحد جديد كامل واضح هادي بسيط".split(' ').collect()
});
/// A letter or a number, and not a mark that sits on one.
pub fn letter(c: char) -> bool {
    c.is_alphanumeric()
        && !matches!(c, '\u{300}'..='\u{36f}' | '\u{610}'..='\u{61a}' | '\u{653}'..='\u{65f}' | '\u{670}' | '\u{6d6}'..='\u{6dc}' | '\u{6e1}'..='\u{6e4}' | '\u{6e7}'..='\u{6ed}' | '\u{24b6}'..='\u{24e9}')
}
fn plain(c: char) -> Option<char> {
    Some(match c {
        '\u{64b}'..='\u{652}' | '\u{640}' => return None,
        'أ' | 'إ' | 'آ' => 'ا',
        'ى' | 'ئ' => 'ي',
        'ؤ' => 'و',
        c => c,
    })
}
/// The word without what Arabic joins to its two ends.
fn stem(w: &str) -> &str {
    let rest = w.strip_prefix(['و', 'ف']).unwrap_or(w);
    let mut w = ["ال", "بال", "كال", "لل"]
        .iter()
        .find_map(|p| rest.strip_prefix(p).or_else(|| w.strip_prefix(p)))
        .or_else(|| w.strip_prefix('و').filter(|r| r.chars().count() >= 4))
        .unwrap_or(w);
    w = w.strip_suffix('ة').unwrap_or(w);
    let long = |r: &&str| r.chars().count() >= 3;
    w = ["ات", "ين", "ون", "يه", "ها", "هم"].iter().find_map(|s| w.strip_suffix(s)).filter(long).unwrap_or(w);
    w.strip_suffix('ه').filter(long).unwrap_or(w)
}
pub fn words(text: &str) -> Words {
    let t: String = text.to_lowercase().nfkc().filter_map(plain).collect();
    let mut out = Words::new();
    for mut w in t.split(|c| !letter(c)) {
        if len(w) < 2 || STOP.contains(w) {
            continue;
        }
        if w.starts_with(|c| matches!(c, '\u{600}'..='\u{6ff}')) {
            w = stem(w);
            if len(w) < 2 || STOP.contains(w) {
                continue;
            }
        }
        out.insert(w.to_string());
    }
    out
}
/// A joined letter (لمتجر، بسلة) is taken off only when that makes the word one the other text has.
fn bare(w: &str) -> &str {
    if len(w) > 2 { w.strip_prefix(['ل', 'ب', 'ك', 'ف']).unwrap_or(w) } else { w }
}
pub fn alike(a: &Words, b: &Words) -> f64 {
    let loose: HashSet<&str> = b.iter().map(|w| bare(w)).collect();
    a.iter()
        .filter(|w| b.contains(*w) || b.contains(bare(w)) || loose.contains(w.as_str()))
        .map(|w| if COMMON.contains(w.as_str()) || COMMON.contains(bare(w)) { 0.5 } else { 1.0 })
        .sum()
}
/// How many words of `a` are in `b`.
pub fn shared(a: &Words, b: &Words) -> usize {
    a.iter().filter(|w| b.contains(*w)).count()
}
