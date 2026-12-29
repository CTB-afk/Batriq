//! What a project is called in the list. The name he gave always comes first; what he asked for is never changed, only shown shorter.
use crate::prefs::Prefs;
use batriq_core::Read;
use batriq_core::words::{Lang, moment};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

/// The longest name that is made from a request.
const SHORT: usize = 30;
/// How people begin when they ask for something. It says nothing about the project.
const ASKING: [&str; 41] = [
    "ابغاكم",
    "أبغاكم",
    "ابغى",
    "أبغى",
    "أبي",
    "ابي",
    "نبي",
    "نبغى",
    "أريد",
    "اريد",
    "ممكن",
    "لو سمحتوا",
    "سووا",
    "سوّوا",
    "سوو",
    "صمموا",
    "صمّموا",
    "اكتبوا",
    "ابنوا",
    "اعملوا",
    "جهزوا",
    "جهّزوا",
    "نفذوا",
    "نفّذوا",
    "تسوون",
    "لي",
    "لنا",
    "please",
    "can you",
    "could you",
    "i want",
    "i need",
    "make",
    "build",
    "create",
    "design",
    "write",
    "draw",
    "me",
    "a",
    "an",
];

fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.into();
    }
    let part: String = s.chars().take(n + 1).collect();
    let whole = part.rsplit_once(char::is_whitespace).map(|x| x.0).filter(|x| x.chars().count() > n / 2);
    format!("{}…", whole.map_or_else(|| s.chars().take(n).collect(), String::from).trim_end_matches(['،', ',', ':']))
}
/// A request as a short name: without the asking, and only to where its first thought ends.
pub fn short(request: &str) -> String {
    let line = request.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let mut s = line;
    'more: loop {
        for w in ASKING {
            // the lengths of the letters may differ, so what is cut is counted in letters
            let n = w.chars().count();
            let head: String = s.chars().take(n).collect();
            let rest = s.char_indices().nth(n).map_or("", |x| &s[x.0..]);
            if head.to_lowercase() == w && rest.starts_with(char::is_whitespace) && !rest.trim().is_empty() {
                s = rest.trim_start();
                continue 'more;
            }
        }
        break;
    }
    // a dot inside a file's name is not an end
    let ends = |i: usize, c: char| match c {
        ':' | '،' | ',' | '؛' | ';' | '؟' | '?' | '!' | '\n' => true,
        '.' => s[i + 1..].chars().next().is_none_or(char::is_whitespace),
        _ => false,
    };
    let to = s.char_indices().find(|(i, c)| *i > 0 && ends(*i, *c)).map_or(s.len(), |x| x.0);
    let first = s[..to].trim();
    // what it shows or does is told in the request, not in its name
    let more = ["تعرض", "يعرض", "فيها", "فيه", "اللي", "تكون", "يكون", "وتكون", "that", "which", "with", "showing"];
    let said = first.split_whitespace().skip(2).position(|w| more.contains(&w.to_lowercase().as_str()));
    let words: Vec<&str> = first.split_whitespace().take(said.map_or(usize::MAX, |n| n + 2)).collect();
    let first = words.join(" ");
    let name = cut(if first.chars().count() < 4 { s } else { &first }, SHORT);
    let mut l = name.chars();
    l.next().map_or(name.clone(), |c| c.to_uppercase().chain(l).collect())
}
/// All of what he asked first, when the project's title was only its beginning.
fn asked(r: &Value) -> Option<&str> {
    if r.b("folder") {
        return None;
    }
    let title = r.s("title");
    r.s("words").split_once(title)?.1.split('\n').find(|l| !title.is_empty() && l.trim().starts_with(title.trim()))
}
/// A short name, all of what he asked, and whether he gave the name himself.
fn of(prefs: &Prefs, r: &Value) -> (String, String, bool) {
    let full = asked(r).unwrap_or(r.s("title"));
    let own = prefs.get("names").s(r.s("id")).to_string();
    let his = !own.is_empty();
    let name = if his {
        own
    } else if asked(r).is_some() {
        short(full)
    } else {
        r.s("title").into()
    };
    (name, cut(full, 240), his)
}
/// The name in the list and all of it for when he rests on it, by the project's number.
pub type Names = HashMap<String, (String, String)>;
/// Every project's name. Of those that would read the same, all but the first that was made carry a number.
pub fn all(prefs: &Prefs, rooms: &[Value]) -> Names {
    let mut l: Vec<(&Value, (String, String, bool))> = rooms.iter().map(|r| (r, of(prefs, r))).collect();
    // what he named himself is never touched, so it is taken before the rest
    l.sort_by(|(a, x), (b, y)| {
        y.2.cmp(&x.2).then_with(|| (a.s("created"), a.s("id")).cmp(&(b.s("created"), b.s("id"))))
    });
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Names::new();
    for (r, (name, full, his)) in l {
        let mut it = name.clone();
        let mut n = 1;
        while !his && seen.contains(&it) {
            n += 1;
            // the number has to stay in sight in a narrow list
            it = format!("{} ({n})", cut(&name, SHORT - 6));
        }
        seen.insert(it.clone());
        let full = if n > 1 { format!("{full} ({n})") } else { full };
        out.insert(r.s("id").into(), (it, full));
    }
    out
}
pub fn rename(prefs: &Prefs, id: &str, name: &str) {
    let mut all = prefs.get("names");
    if !all.is_object() {
        all = json!({});
    }
    let name: String = name.trim().chars().take(80).collect();
    if name.is_empty() {
        if let Some(o) = all.as_object_mut() {
            o.remove(id);
        }
    } else {
        all[id] = json!(name);
    }
    prefs.set("names", all);
}
pub fn pins(prefs: &Prefs) -> Vec<String> {
    prefs.get("pins").as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}
pub fn pin(prefs: &Prefs, id: &str, on: bool) {
    let mut l = pins(prefs);
    l.retain(|x| x != id);
    if on {
        l.insert(0, id.into());
    }
    prefs.set("pins", json!(l));
}
/// How long ago, in as few letters as the list has room for.
pub fn ago(l: Lang, now: i64, at: &Value) -> String {
    use chrono::{Datelike, Local, TimeZone};
    let Some(t) = moment(at) else { return String::new() };
    let (Some(d), Some(today)) = (Local.timestamp_millis_opt(t).single(), Local.timestamp_millis_opt(now).single())
    else {
        return String::new();
    };
    let m = (now - t).max(0) / 60_000;
    let days = (today.date_naive() - d.date_naive()).num_days();
    match (m, days) {
        (0, _) => l.t("now", "الآن").into(),
        (1..60, _) => crate::say!(l, "{m} min", "{m} د"),
        (_, 0) => {
            let h = m / 60;
            crate::say!(l, "{h} h", "{h} س")
        }
        (_, 1) => l.t("yesterday", "أمس").into(),
        _ => format!("{}/{}", d.day(), d.month()),
    }
}

/// A file as he knows it. A draft is kept under a number of its own, and that number is nobody's business.
pub fn file(path: &str) -> String {
    let f = path.rsplit('/').next().unwrap_or(path);
    let own = f.split_once("-v").filter(|(id, _)| id.len() == 8 && id.bytes().all(|b| b.is_ascii_hexdigit()));
    let real = own
        .and_then(|(_, rest)| rest.split_once('-'))
        .filter(|(n, name)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && !name.is_empty());
    real.map_or(f, |(_, name)| name).replace("__", "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_has_the_name_of_its_file() {
        for (path, name) in [
            ("drafts/9c129382-v1-index.html", "index.html"),
            ("drafts/9c129382-v12-css__style.css", "css/style.css"),
            ("drafts/9c129382-v2.png", "9c129382-v2.png"),
            ("uploads/my-v1-plan.pdf", "my-v1-plan.pdf"),
            ("menu.js", "menu.js"),
        ] {
            assert_eq!(file(path), name);
        }
    }

    #[test]
    fn a_request_becomes_a_short_name() {
        for (ask, name) in [
            ("أبغى صفحة لمقهى النخلة: القائمة والأسعار وأوقات الدوام", "صفحة لمقهى النخلة"),
            ("صمّموا لي موقع مخبز، وفيه index.html", "موقع مخبز"),
            ("A landing page for Palm Bakery. With prices", "Landing page for Palm Bakery"),
            ("عدّلوا index.html وخلوا القائمة أول شيء", "عدّلوا index.html وخلوا…"),
            ("صفحة لمقهى النخلة تعرض القائمة والأسعار", "صفحة لمقهى النخلة"),
            ("موقع", "موقع"),
            ("", ""),
        ] {
            assert_eq!(short(ask), name, "{ask}");
            assert!(short(ask).chars().count() <= SHORT + 1);
        }
    }
    #[test]
    fn his_own_name_stays() {
        let d = std::env::temp_dir().join(format!("batriq-names-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = Prefs::open(&d);
        let title: String = "أبغى صفحة لمقهى النخلة: القائمة والأسعار وأوقات الدوام".chars().take(40).collect();
        let r = json!({ "id": "1", "title": title, "words": format!("{title}\n\nأبغى صفحة لمقهى النخلة: القائمة والأسعار وأوقات الدوام\nصورة") });
        assert_eq!(
            of(&p, &r),
            ("صفحة لمقهى النخلة".into(), "أبغى صفحة لمقهى النخلة: القائمة والأسعار وأوقات الدوام".into(), false)
        );
        // a folder's name is his
        let f = json!({ "id": "2", "title": "make a cafe", "folder": "F:/make a cafe", "words": "make a cafe" });
        assert_eq!(of(&p, &f).0, "make a cafe");
        rename(&p, "1", " مقهاي ");
        assert_eq!(of(&p, &r).0, "مقهاي");
        rename(&p, "1", "");
        assert_eq!(of(&p, &r).0, "صفحة لمقهى النخلة");
        // three that would read the same are told apart, by when they were made and whatever the order of the list
        let one = |id: &str, made: &str| {
            let mut x = r.clone();
            (x["id"], x["created"]) = (json!(id), json!(made));
            x
        };
        let mut l = vec![one("c", "2026-03"), one("a", "2026-01"), one("b", "2026-02")];
        let names = all(&p, &l);
        assert_eq!(
            ["a", "b", "c"].map(|i| &*names[i].0),
            ["صفحة لمقهى النخلة", "صفحة لمقهى النخلة (2)", "صفحة لمقهى النخلة (3)"]
        );
        l.reverse();
        assert_eq!(names, all(&p, &l));
        // and a name he gave is never given a number
        rename(&p, "c", "صفحة لمقهى النخلة");
        assert_eq!(all(&p, &l)["c"].0, "صفحة لمقهى النخلة");
        assert_eq!(all(&p, &l)["a"].0, "صفحة لمقهى النخلة (2)");
        pin(&p, "1", true);
        pin(&p, "2", true);
        pin(&p, "1", false);
        assert_eq!(pins(&p), ["2"]);
        let _ = std::fs::remove_dir_all(d);
    }
}
