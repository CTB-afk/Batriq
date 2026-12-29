//! Numbers, times and names in the two languages.
use chrono::{DateTime, Datelike, Local, TimeZone, Timelike};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lang {
    #[default]
    En,
    Ar,
}
impl Lang {
    pub fn t<'a>(self, en: &'a str, ar: &'a str) -> &'a str {
        if self == Lang::Ar { ar } else { en }
    }
}

pub const IDS: [&str; 3] = ["claude", "chatgpt", "gemini"];

pub fn name(l: Lang, id: &str) -> &'static str {
    match (id, l) {
        ("claude", _) => "Claude",
        ("chatgpt", _) => "ChatGPT",
        ("gemini", _) => "Gemini",
        ("user", Lang::En) => "You",
        ("user", Lang::Ar) => "أنت",
        ("app", Lang::En) => "Batriq",
        ("app", Lang::Ar) => "التطبيق",
        (_, Lang::En) => "A member",
        (_, Lang::Ar) => "عضو",
    }
}
/// Arabic counts one, two, a few and many differently.
pub fn nof(n: usize, one: &str, two: &str, few: &str, many: &str) -> String {
    match n {
        1 => one.into(),
        2 => two.into(),
        0..=10 => format!("{n} {few}"),
        _ => format!("{n} {many}"),
    }
}
pub fn count(n: usize, one: &str, more: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {more}") }
}
pub fn tasks(l: Lang, n: usize) -> String {
    match l {
        Lang::En => count(n, "task", "tasks"),
        Lang::Ar if n == 0 => "0 مهام".into(),
        Lang::Ar => nof(n, "مهمة واحدة", "مهمتين", "مهام", "مهمة"),
    }
}
pub fn errors(l: Lang, n: usize) -> String {
    match l {
        Lang::En => count(n, "error", "errors"),
        Lang::Ar => nof(n, "خطأ واحد", "خطأين", "أخطاء", "خطأ"),
    }
}

fn local(ms: i64) -> DateTime<Local> {
    Local.timestamp_millis_opt(ms).single().unwrap_or_else(Local::now)
}
/// Milliseconds from a number, or from a date written as text.
pub fn moment(v: &serde_json::Value) -> Option<i64> {
    v.as_f64()
        .map(|n| n as i64)
        .or_else(|| DateTime::parse_from_rfc3339(v.as_str()?).ok().map(|d| d.timestamp_millis()))
}
pub fn now() -> i64 {
    Local::now().timestamp_millis()
}
pub fn time(l: Lang, ms: i64) -> String {
    let d = local(ms);
    let (pm, h) = d.hour12();
    match l {
        Lang::En => format!("{h}:{:02} {}", d.minute(), if pm { "PM" } else { "AM" }),
        Lang::Ar => format!("{h}:{:02} {}", d.minute(), if pm { "م" } else { "ص" }),
    }
}
const DAYS: [(&str, &str); 7] = [
    ("Monday", "الاثنين"),
    ("Tuesday", "الثلاثاء"),
    ("Wednesday", "الأربعاء"),
    ("Thursday", "الخميس"),
    ("Friday", "الجمعة"),
    ("Saturday", "السبت"),
    ("Sunday", "الأحد"),
];
const MONTHS: [(&str, &str); 12] = [
    ("January", "يناير"),
    ("February", "فبراير"),
    ("March", "مارس"),
    ("April", "أبريل"),
    ("May", "مايو"),
    ("June", "يونيو"),
    ("July", "يوليو"),
    ("August", "أغسطس"),
    ("September", "سبتمبر"),
    ("October", "أكتوبر"),
    ("November", "نوفمبر"),
    ("December", "ديسمبر"),
];
/// Today: the hour. This week: the day and the hour. Otherwise the date.
pub fn when(l: Lang, ms: i64) -> String {
    let (d, today) = (local(ms), Local::now());
    if d.date_naive() == today.date_naive() {
        return time(l, ms);
    }
    if (ms - today.timestamp_millis()).abs() < 6 * 86_400_000 {
        let day = DAYS[d.weekday().num_days_from_monday() as usize];
        return match l {
            Lang::En => format!("{} {}", day.0, time(l, ms)),
            Lang::Ar => format!("{} في {}", day.1, time(l, ms)),
        };
    }
    let m = MONTHS[d.month0() as usize];
    match l {
        Lang::En => format!("{} {}", m.0, d.day()),
        Lang::Ar => format!("{} {}", d.day(), m.1),
    }
}

/// The whole of it, for what is read long after: the day, the month, the year and the hour.
pub fn dated(l: Lang, ms: i64) -> String {
    let d = local(ms);
    let m = MONTHS[d.month0() as usize];
    match l {
        Lang::En => format!("{} {} {}, {}", d.day(), m.0, d.year(), time(l, ms)),
        Lang::Ar => format!("{} {} {}، {}", d.day(), m.1, d.year(), time(l, ms)),
    }
}
/// The same as the end of a file's name.
pub fn stamp(ms: i64) -> String {
    local(ms).format("%Y-%m-%d %H-%M-%S").to_string()
}

/// The first words of what somebody said, without its marks.
pub fn brief(s: &str, n: usize) -> String {
    let mut out = String::new();
    let mut code = false;
    for part in s.split("```") {
        if !code {
            out.push_str(part);
        }
        out.push(' ');
        code = !code;
    }
    let line = out
        .split('\n')
        .map(|l| {
            l.trim_start_matches(|c: char| c.is_whitespace() || c.is_ascii_digit() || "#>*-.)".contains(c))
                .replace(['*', '`', '_'], "")
                .trim()
                .to_string()
        })
        .find(|l| !l.is_empty() && !l.starts_with("فهمت من "))
        .unwrap_or_default();
    let chars: Vec<char> = line.chars().collect();
    let end = (12..chars.len())
        .find(|&i| ".؟!".contains(chars[i]) && chars.get(i + 1).is_none_or(|c| c.is_whitespace()))
        .map_or(chars.len(), |i| i + 1);
    if end <= n {
        return chars[..end].iter().collect();
    }
    let cut: String = chars[..n].iter().collect();
    let kept = match cut.rfind(char::is_whitespace) {
        Some(i) if !cut[i..].trim().is_empty() => cut[..i].trim_end(),
        _ => &cut,
    };
    format!("{kept}…")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arabic_counts() {
        assert_eq!(tasks(Lang::Ar, 1), "مهمة واحدة");
        assert_eq!(tasks(Lang::Ar, 2), "مهمتين");
        assert_eq!(tasks(Lang::Ar, 5), "5 مهام");
        assert_eq!(tasks(Lang::Ar, 12), "12 مهمة");
        assert_eq!(tasks(Lang::En, 1), "1 task");
    }
    #[test]
    fn brief_keeps_the_first_sentence() {
        assert_eq!(brief("## **صفحة** للمقهى الجديد. ثم الباقي", 84), "صفحة للمقهى الجديد.");
        assert_eq!(brief("```js\nx\n```\n- one two three four", 9), "one two…");
        assert_eq!(brief("", 9), "");
    }
}
