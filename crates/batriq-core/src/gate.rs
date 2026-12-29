//! The last door before a project is called finished. The app decides from what it can check itself: files on disk, who wrote and who judged,
//! and what the browser saw. A member's opinion alone never opens it. `ok`: true passed, false stops the delivery, None is said to the owner but does not stop it.
use crate::context::locked_by;
use crate::model::{Gate, GateItem, Goal, Limit, Task, Who};
use crate::project::{any_picture, inside};
use crate::re;
use crate::text::{Find, flat, len};
use std::path::Path;

/// Code that has to be run to be believed.
pub fn runs(file: &str) -> bool {
    re!(r"\.(m?js|cjs|tsx?|jsx|vue|svelte|py|ps1|bat|cmd|sh|cs|java|go|rs|php|rb)$", "i").is(file)
}
/// What is missing is pictures: no change to a server or a page brings them.
pub fn lacks_pictures(c: &crate::model::Req) -> bool {
    let about = re!(r"صور|image|photo|picture|\b(?:png|webp|jpe?g)\b", "i").is(&c.text);
    let gone = re!(
        r"(?:لا|ما|لم|غير|بلا|بدون|ناقص|ينقص|تنقص)[^.؛\n]{0,40}(?:صور|png|webp|jpe?g)|(?:صور|png|webp|jpe?g)[^.؛\n]{0,40}(?:ناقص|غير موجود|لا توجد|لم ت)|(?:no|missing|without|lacks?)\b[^.;\n]{0,40}(?:image|photo|picture|png|webp|jpe?g)|(?:images?|photos?|pictures?|png)[^.;\n]{0,40}(?:missing|not (?:there|found|made|created))",
        "i"
    );
    c.ok != Some(true) && about && gone.is(&c.note)
}
pub fn page(file: &str) -> bool {
    re!(r"\.html?$", "i").is(file)
}
fn low(s: &str) -> String {
    flat(s).to_lowercase()
}
/// The signs a page writes by name or by number.
pub fn signs(s: &str, unknown_number: &str) -> String {
    re!(r"&(#x?[0-9a-f]+|[a-z]+);", "i").swap_by(s, |m| {
        let (whole, k) = (&s[m.range()], m.group(1).map_or("", |r| &s[r]));
        if let Some(n) = k.strip_prefix('#') {
            let n =
                n.strip_prefix(['x', 'X']).map_or_else(|| n.parse::<u32>().ok(), |h| u32::from_str_radix(h, 16).ok());
            let c = n.filter(|n| *n > 0).and_then(char::from_u32);
            return c.map_or_else(
                || if unknown_number.is_empty() { whole.to_string() } else { unknown_number.to_string() },
                String::from,
            );
        }
        let sign = match k.to_lowercase().as_str() {
            "amp" => "&",
            "lt" => "<",
            "gt" => ">",
            "quot" => "\"",
            "apos" => "'",
            "nbsp" => " ",
            "copy" => "©",
            "mdash" => "—",
            "ndash" => "–",
            "rsquo" => "’",
            "lsquo" => "‘",
            "ldquo" => "“",
            "rdquo" => "”",
            "hellip" => "…",
            "middot" => "·",
            "times" => "×",
            _ => whole,
        };
        sign.to_string()
    })
}
/// A page as it is read, without its tags: words copied from the picture of a page are in it too.
fn plain(s: &str) -> String {
    let s = re!(r"<(script|style)\b[\s\S]*?<\/\1>", "i").swap(s, " ");
    signs(&re!("<[^>]*>").swap(&s, " "), "")
}
fn tight(s: &str) -> String {
    let s = low(s).replace(['’', '‘'], "'").replace(['“', '”'], "\"");
    re!(" (?=[.,:;!?])").swap(&s, "")
}
/// Are the words given as proof really in the file? None: no words were given, or the file is a picture.
pub fn quoted(root: &Path, file: &str, quote: &str) -> Option<bool> {
    if file.is_empty() || quote.is_empty() || any_picture(file) {
        return None;
    }
    let body = std::fs::read(inside(root, file)?).ok()?;
    let body = String::from_utf8_lossy(&body);
    if low(&body).contains(&low(quote)) {
        return Some(true);
    }
    let mut seen = vec![tight(&body)];
    if page(file) {
        seen.push(tight(&plain(&body)));
    }
    let quote = tight(quote);
    // two pieces joined with dots are both looked for
    let dots = re!(r"\s*(?:…|\.{3})\s*").swap(&quote, "\0");
    let parts: Vec<&str> = dots.split('\0').filter(|p| !p.is_empty()).collect();
    let least = if parts.len() > 1 { 8 } else { 1 };
    Some(!parts.is_empty() && parts.iter().all(|p| len(p) >= least && seen.iter().any(|s| s.contains(p))))
}
/// Empty, or filled with zeros: what a power cut leaves behind.
pub fn hollow(at: &Path) -> bool {
    use std::io::Read;
    let mut b = vec![];
    match std::fs::File::open(at).and_then(|f| f.take(4096).read_to_end(&mut b)) {
        Ok(_) => b.iter().all(|x| *x == 0),
        Err(_) => true,
    }
}
fn unique(l: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for x in l.filter(|x| !x.is_empty()) {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}
pub struct Door<'a> {
    pub root: &'a Path,
    pub limits: &'a [Limit],
    /// Files this task wrote.
    pub late: &'a [String],
    /// Nobody but him can judge in this team.
    pub alone: &'a dyn Fn(Who) -> bool,
    /// What is wrong with a file, from its own text.
    pub bad: &'a dyn Fn(&str) -> Vec<String>,
    /// Pages may be opened in this run of the app.
    pub can_try: bool,
    /// The project's own tests, when it has any.
    pub tests: Option<Tests>,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tests {
    pub names: String,
    /// They ran on the files as they are now.
    pub ran: bool,
    pub passed: u32,
    pub bad: Vec<String>,
    pub idle: Vec<String>,
    pub why: String,
    /// He took the project without them.
    pub waived: bool,
}
pub fn judge(t: &Task, d: &Door) -> Gate {
    let mut items = vec![];
    let mut add = |key: &str, ok: Option<bool>, text: String, note: String, mut list: Vec<String>| {
        list.truncate(8);
        items.push(GateItem { key: key.into(), ok, text, note, list, ..Default::default() });
    };
    let reqs = t.reqs.as_deref().unwrap_or_default();
    let unmet: Vec<_> = reqs.iter().filter(|q| q.ok != Some(true)).collect();
    let (done, open): (Vec<&Goal>, Vec<&Goal>) = t.goals.iter().partition(|g| g.done());
    let files: Vec<&str> = done.iter().filter_map(|g| g.file.as_deref()).collect();
    let short = t.complete == Some(false);
    add(
        "reqs",
        Some(unmet.is_empty() && !short),
        if reqs.is_empty() {
            "المطلوب".into()
        } else {
            format!("تحقق {} من {} متطلباً", reqs.len() - unmet.len(), reqs.len())
        },
        if unmet.is_empty() && short {
            "المدقق يقول إن العمل ما اكتمل.".into()
        } else {
            String::new()
        },
        unmet
            .iter()
            .map(|q| if q.note.is_empty() { q.text.clone() } else { format!("{} ({})", q.text, q.note) })
            .collect(),
    );
    let proofs = reqs.iter().filter(|q| q.ok == Some(true)).filter_map(|q| q.file.clone());
    let gone = |f: &String| {
        inside(d.root, f).is_none_or(|at| hollow(&at))
            && !t.goals.iter().any(|g| g.awaited.as_ref() == Some(f))
            && !t.dropped.contains(f)
    };
    let lost: Vec<String> =
        unique(files.iter().map(|f| f.to_string()).chain(proofs)).into_iter().filter(gone).collect();
    let broken: Vec<String> = files
        .iter()
        .filter(|f| !lost.iter().any(|x| x == *f))
        .flat_map(|f| (d.bad)(f).into_iter().map(move |x| format!("{f}: {x}")))
        .collect();
    add(
        "files",
        Some(lost.is_empty() && broken.is_empty()),
        "الملفات المسلّمة موجودة وسليمة".into(),
        String::new(),
        lost.iter().map(|f| format!("مفقود أو فارغ: {f}")).chain(broken).collect(),
    );
    if !open.is_empty() {
        add(
            "goals",
            Some(false),
            "مهام ما انقبلت".into(),
            String::new(),
            open.iter().map(|g| g.title.clone()).collect(),
        );
    }
    let mine = |g: &&&Goal| {
        g.by.is_some()
            && g.checked_by != Some(Who::User)
            && (g.checked_by.is_none() || g.checked_by == g.by)
            && (t.auditor.is_none() || t.auditor == g.by)
    };
    let own: Vec<&&Goal> = done.iter().filter(mine).collect();
    let helped = own.iter().any(|g| g.by.is_some_and(|m| !(d.alone)(m)));
    let auditor = t.auditor.map_or("", Who::name);
    let note = if own.is_empty() {
        let second = t.helper.map_or(String::new(), |h| format!(" وما كتبه هو دققه {}.", h.name()));
        if t.auditor.is_some() { format!("المدقق الأخير: {auditor}.{second}") } else { String::new() }
    } else if helped {
        format!("ما راجعه إلا كاتبه: {}.", unique(own.iter().filter_map(|g| Some(g.by?.name().to_string()))).join(" و"))
    } else {
        "ما في الفريق عضو آخر يعمل وحده، فالكاتب راجع نفسه.".into()
    };
    let other = if own.is_empty() { Some(true) } else { helped.then_some(false) };
    add("other", other, "راجع العمل غير كاتبه".into(), note, own.iter().map(|g| g.title.clone()).collect());
    if !t.own.is_empty() && own.is_empty() {
        let note = format!("دقق {auditor} ملفات كتبها بنفسه، وما قدر عضو ثاني يدققها بعده. راجعها غيره قبل التدقيق.");
        add("self", None, "جزء من التدقيق الأخير سواه كاتبه".into(), note, t.own.clone());
    }
    let pages = files.iter().any(|f| page(f));
    let opened = t.trial.as_ref().filter(|x| x.skipped.is_none());
    if t.owner_tried.is_some() {
        add("trial", Some(true), "جرّبته أنت".into(), "وقلت إنه يعمل.".into(), vec![]);
    } else if let Some(x) = opened {
        let faults = !x.faults.is_empty();
        let text = match (faults, x.unfinished) {
            (true, _) => "طلعت أخطاء عند فتح الصفحة",
            (_, true) => "التجربة ما اكتملت",
            _ => "انفتحت الصفحة في المتصفح بلا أخطاء",
        };
        let pressed = if x.pressed > 0 { "، وضُغطت أزرارها الظاهرة" } else { "" };
        let note = if faults { String::new() } else { format!("على الجوال والكمبيوتر{pressed}.") };
        add(
            "trial",
            Some(!faults && !x.unfinished),
            text.into(),
            note,
            x.faults.iter().map(|f| f.text.clone()).collect(),
        );
    } else if !t.ran.is_empty() {
        let ok = t.ran.iter().all(|r| r.ok);
        let text = if ok { "انجرّب بالتشغيل" } else { "فشل عند التشغيل" };
        add(
            "trial",
            Some(ok),
            text.into(),
            format!("شغّله {auditor}."),
            t.ran.iter().map(|r| format!("{}: {}", r.what, r.saw)).collect(),
        );
    } else if !d.can_try && t.trial.is_none() && pages {
        add("trial", None, "تجربة الصفحات مقفلة في هذا التشغيل".into(), String::new(), vec![]);
    } else if t.trial.is_some() || pages || files.iter().any(|f| runs(f)) {
        let why = t.trial.as_ref().and_then(|x| x.skipped.clone());
        let why = why.unwrap_or_else(|| "ما قدروا يشغّلونه هنا. قراءة الكود وحدها ما تكفي.".into());
        add("trial", Some(false), "ما انجرّب بالتشغيل".into(), why, vec![]);
    }
    if let Some(x) = &d.tests {
        let (ok, text, note, list) = if x.ran && !x.bad.is_empty() {
            (Some(x.waived).filter(|w| !w), "اختبارات المشروع فشلت", String::new(), x.bad.clone())
        } else if x.ran && x.idle.is_empty() {
            let n = if x.passed > 0 { format!(" ({})", x.passed) } else { String::new() };
            (Some(true), "اختبارات المشروع نجحت", format!("{}{n}، على نسخة مؤقتة.", x.names), vec![])
        } else {
            let why = if x.ran { String::new() } else { format!("{}: {}", x.names, x.why) };
            (Some(x.waived).filter(|w| !w), "اختبارات المشروع ما انشغلت", why, x.idle.clone())
        };
        let note = if x.waived && ok.is_none() {
            format!("{note} سلّمته أنت بدونها.").trim().into()
        } else {
            note
        };
        add("tests", ok, text.into(), note, list);
    }
    if !d.limits.is_empty() {
        let touched = unique(d.late.iter().filter(|f| locked_by(d.limits, f).is_some()).cloned());
        let ok = touched.is_empty() && t.broken.is_empty();
        let list = touched.iter().map(|f| format!("تغيّر: {f}")).chain(t.broken.clone()).collect();
        add("limits", Some(ok), "الممنوعات ما انمسّت".into(), String::new(), list);
    }
    Gate {
        pass: items.iter().all(|i| i.ok != Some(false)),
        at: crate::when::now(),
        auditor: t.auditor,
        helper: t.helper,
        items,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Req;
    #[test]
    fn a_missing_picture_is_known_from_a_missing_feature() {
        let q = |text: &str, note: &str| Req {
            text: text.into(),
            note: note.into(),
            ok: Some(false),
            ..Default::default()
        };
        for (text, note) in [
            ("24 صورة منفصلة للأصناف", "لا توجد ملفات PNG منفصلة، والموجود رسوم داخل الصفحة"),
            ("صورة لكل صنف", "صور الأصناف ناقصة"),
            ("A photo for every product", "12 images are missing"),
        ] {
            assert!(lacks_pictures(&q(text, note)), "{text}: {note}");
        }
        for (text, note) in [
            ("صورة لكل صنف", "النص البديل مكتوب بالإنجليزية"),
            ("زر الطلب يعمل", "لا توجد صورة للزر"),
            ("جدول مصادر الصور", "الجدول غير مكتوب في docs"),
        ] {
            assert!(!lacks_pictures(&q(text, note)), "{text}: {note}");
        }
        assert!(!lacks_pictures(&Req { ok: Some(true), ..q("صور", "لا توجد صور") }));
    }
}
