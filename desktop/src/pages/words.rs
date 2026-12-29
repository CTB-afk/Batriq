//! Ways of saying things that several pages share, in both languages.
use batriq_core::Read;
use batriq_core::words::{IDS, Lang, count, name, nof};
use serde_json::Value;

/// One sentence in two languages.
#[macro_export]
macro_rules! told {
    ($d:expr, $en:expr, $ar:expr) => {
        Ok(Some($d.t($en, $ar)))
    };
}
/// The same with what changes in it.
#[macro_export]
macro_rules! say {
    ($l:expr, $en:literal, $ar:literal, $($x:expr),+) => {
        if $l == batriq_core::words::Lang::Ar { format!($ar, $($x),+) } else { format!($en, $($x),+) }
    };
    ($l:expr, $en:literal, $ar:literal) => {
        if $l == batriq_core::words::Lang::Ar { format!($ar) } else { format!($en) }
    };
}
pub fn names(l: Lang, ids: &[&str]) -> String {
    let all: Vec<&str> = ids.iter().map(|m| name(l, m)).collect();
    match (l, all.split_last()) {
        (Lang::En, Some((last, before))) if before.len() > 1 => format!("{} and {last}", before.join(", ")),
        _ => all.join(l.t(" and ", " و")),
    }
}
/// The name of a usage window: the engine keeps it in Arabic.
pub fn window_name(l: Lang, s: &str) -> String {
    if l == Lang::Ar {
        return s.into();
    }
    match s.split_once(' ') {
        _ if s == "الأسبوع" => "This week".into(),
        Some((n, "ساعات" | "ساعة")) => format!("{n} hours"),
        Some((n, "أيام" | "يوم")) => format!("{n} days"),
        _ => s.into(),
    }
}
/// A number of things: English one and more, Arabic one, two, few and many.
pub fn many(l: Lang, n: usize, en: (&str, &str), ar: (&str, &str, &str, &str)) -> String {
    match l {
        Lang::En => count(n, en.0, en.1),
        Lang::Ar => nof(n, ar.0, ar.1, ar.2, ar.3),
    }
}
pub fn steps_n(l: Lang, n: usize) -> String {
    many(l, n, ("step", "steps"), ("خطوة واحدة", "خطوتين", "خطوات", "خطوة"))
}
pub fn projects_n(l: Lang, n: usize) -> String {
    many(l, n, ("project", "projects"), ("مشروع واحد", "مشروعان", "مشاريع", "مشروعاً"))
}
pub fn skills_n(l: Lang, n: usize) -> String {
    many(l, n, ("skill", "skills"), ("مهارة واحدة", "مهارتان", "مهارات", "مهارة"))
}
pub fn files_n(l: Lang, n: usize) -> String {
    many(l, n, ("file", "files"), ("ملف واحد", "ملفان", "ملفات", "ملفاً"))
}
pub fn facts_n(l: Lang, n: usize) -> String {
    many(l, n, ("fact", "facts"), ("معلومة واحدة", "معلومتان", "معلومات", "معلومة"))
}
/// Seconds as people say them.
pub fn span(l: Lang, ms: f64) -> String {
    let s = (ms / 1000.0).round().max(0.0) as usize;
    let (m, h) = (s / 60, s / 3600);
    let sec = |n| many(l, n, ("second", "seconds"), ("ثانية", "ثانيتين", "ثوانٍ", "ثانية"));
    let min = |n| many(l, n, ("minute", "minutes"), ("دقيقة", "دقيقتين", "دقائق", "دقيقة"));
    let hour = |n| many(l, n, ("hour", "hours"), ("ساعة", "ساعتين", "ساعات", "ساعة"));
    let and = l.t(" and ", " و");
    if h > 0 {
        if m % 60 > 0 { format!("{}{and}{}", hour(h), min(m % 60)) } else { hour(h) }
    } else if m > 0 {
        if m < 10 && !s.is_multiple_of(60) { format!("{}{and}{}", min(m), sec(s % 60)) } else { min(m) }
    } else {
        sec(s.max(1))
    }
}
/// A number with its thousands apart.
pub fn thousands(n: f64) -> String {
    let s = format!("{n:.0}");
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}
pub fn status(l: Lang, s: &str) -> &'static str {
    let (en, ar) = match s {
        "queued" => ("In line", "في الانتظار"),
        "running" => ("They are on it", "يعملون عليها"),
        "paused" => ("Paused", "متوقفة"),
        "approve" => ("The plan waits for you", "الخطة بانتظارك"),
        "attention" => ("Needs a look from you", "تحتاج نظرك"),
        "done" => ("Done", "اكتملت"),
        _ => ("Cancelled", "ملغاة"),
    };
    if l == Lang::Ar { ar } else { en }
}
/// How a project stands: the words, and their colour.
pub fn standing(l: Lang, r: &Value) -> (&'static str, &'static str) {
    let (en, ar, tone) = match r.s("state") {
        "yours" => ("Waiting for you", "ينتظرك", "you"),
        "working" => ("Working", "يعملون", "on"),
        "scheduled" if r.b("after") => ("Waits for a task", "ينتظر مهمة", ""),
        "scheduled" => ("Has a time", "له موعد", ""),
        "renewal" => ("Goes on by itself later", "يكمل وحده لاحقاً", ""),
        _ if r.b("spoken") => ("Discussed", "انتهى النقاش", "good"),
        _ if r.n("total") > 0.0 && r.n("done") == r.n("total") => ("Done", "اكتمل", "good"),
        _ if r.n("total") > 0.0 => ("Stopped", "متوقف", ""),
        _ => ("Not started", "ما بدأ", ""),
    };
    (if l == Lang::Ar { ar } else { en }, tone)
}
/// Text without a full stop or a comma at its end.
pub fn open_end(s: &str) -> &str {
    s.trim_end_matches(|c: char| c == '.' || c == '،' || c.is_whitespace())
}
pub fn order(id: &str) -> usize {
    IDS.iter().position(|x| *x == id).unwrap_or(9)
}
/// The kind of a finished piece: the engine keeps it in Arabic.
pub fn piece_kind(l: Lang, k: &str) -> &str {
    if l == Lang::Ar {
        return k;
    }
    match k {
        "تصاميم الواجهات" => "Interface designs",
        "شعارات" => "Logos",
        "خلفيات" => "Backgrounds",
        "صور" => "Pictures",
        "أيقونات" => "Icons",
        "صفحات" => "Pages",
        "تنسيق" => "Styles",
        "برمجة" => "Code",
        "مستندات وبيانات" => "Documents and data",
        k => k,
    }
}
