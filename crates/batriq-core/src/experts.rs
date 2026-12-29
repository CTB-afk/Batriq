//! What each member knows about himself: what he is good at, what he can and cannot do in this app today, and how his work here really went.
//! The first is written here. The second follows the owner's settings. The third is counted from finished goals, so nobody praises himself.
use crate::alike::{shared, words};
use crate::model::{Art, Goal, Kind, Slip, Task, Who};
use crate::re;
use crate::text::{Find, brief, flat, head};
use indexmap::IndexMap;
use serde::Serialize;

pub fn strong(m: Who) -> &'static [&'static str] {
    match m {
        Who::Claude => &[
            "بناء الصفحات والبرامج وربط أجزائها",
            "التخطيط للمشاريع الطويلة",
            "الكتابة العربية الطويلة والمتماسكة",
            "اكتشاف التناقض بين الملفات",
        ],
        Who::Chatgpt => &[
            "القطع البرمجية المستقلة والمنطق الصعب",
            "الحالات النادرة ومعالجة الأخطاء",
            "الرأي الثاني ونقد الخطط",
            "الحسابات وهيكلة البيانات",
        ],
        Who::Gemini => &[
            "التصميم البصري والألوان وترتيب الشاشة",
            "رسم الصور والأيقونات",
            "البحث الواسع ومقارنة الخيارات",
            "فهم الصور",
        ],
        _ => &[],
    }
}
pub fn kind_of(g: &Goal) -> &'static str {
    let at = format!("{} {}", g.stem.as_deref().unwrap_or(""), g.path());
    let ends = |r: &regress::Regex| r.is(g.path());
    if g.art == Some(Art::Reference) {
        "تصاميم الواجهات"
    } else if re!("logo", "i").is(&at) && (g.image() || ends(re!(r"\.svg$", "i"))) {
        "شعارات"
    } else if g.image() && re!(r"background|hero|cover|(^|[/ _-])bg", "i").is(&at) {
        "خلفيات"
    } else if g.image() {
        "صور"
    } else if ends(re!(r"\.svg$", "i")) {
        "أيقونات"
    } else if ends(re!(r"\.html?$", "i")) {
        "صفحات"
    } else if ends(re!(r"\.css$", "i")) {
        "تنسيق"
    } else if ends(re!(r"\.(m?js|ts|jsx|tsx|py|php|cs|java|sql)$", "i")) {
        "برمجة"
    } else {
        "مستندات وبيانات"
    }
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct KindCount {
    pub name: String,
    pub done: usize,
    pub first: usize,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Record {
    pub caught: usize,
    pub mean: Option<i64>,
    pub done: usize,
    pub first: usize,
    pub checked: usize,
    pub kinds: Vec<KindCount>,
    pub back: Vec<String>,
}
/// Counted from the goals themselves: what he finished, what was accepted the first time, and what came back to him.
pub fn record_of(m: Who, tasks: &[&Task]) -> Record {
    let goals = || tasks.iter().flat_map(|t| &t.goals);
    let slips = || tasks.iter().flat_map(|t| &t.slips);
    let mine: Vec<&Goal> = goals().filter(|g| g.done() && g.by == Some(m)).collect();
    let mut kinds: IndexMap<&str, KindCount> = IndexMap::new();
    for g in &mine {
        let name = kind_of(g);
        let k = kinds.entry(name).or_insert_with(|| KindCount { name: name.into(), ..Default::default() });
        k.done += 1;
        k.first += usize::from(g.tries == 0);
    }
    let mut kinds: Vec<_> = kinds.into_values().collect();
    kinds.sort_by_key(|k| std::cmp::Reverse(k.done));
    let line = |s: &Slip| {
        let cause = if s.cause.is_empty() { String::new() } else { format!(" (السبب: {})", head(&s.cause, 120)) };
        // white space is joined here and not trimmed, as the first version did
        format!("{}{cause}", head(&re!(r"\s+", "g").swap(&s.what, " "), 160))
    };
    let back: Vec<String> = slips().filter(|s| s.by == Some(m) && !s.what.is_empty()).map(line).collect();
    let spans: Vec<i64> = tasks
        .iter()
        .flat_map(|t| t.clock.iter().flatten())
        .filter(|x| x.m == Some(m) && x.ok && matches!(x.k, Some(Kind::Work | Kind::Draw)))
        .map(|x| x.ms)
        .collect();
    Record {
        caught: slips()
            .filter(|s| s.kind == "review" && s.from == Some(m) && s.by.is_some_and(|b| b != m) && s.solved)
            .count(),
        mean: (!spans.is_empty()).then(|| (spans.iter().sum::<i64>() as f64 / spans.len() as f64 + 0.5).floor() as i64),
        done: mine.len(),
        first: mine.iter().filter(|g| g.tries == 0).count(),
        checked: goals().filter(|g| g.checked_by == Some(m) && g.by != Some(m)).count(),
        kinds,
        back: back[back.len().saturating_sub(60)..].to_vec(),
    }
}
/// What follows the settings: `auto` his own program, `alone` his website by himself, `full` the whole computer, `draws` makes pictures here, `study` looks things up before a project.
#[derive(Debug, Clone, Copy, Default)]
pub struct Means {
    pub auto: bool,
    pub alone: bool,
    pub full: bool,
    pub draws: bool,
    pub study: bool,
    /// A model beside the subscriptions stands in for him: it gets text and answers with text.
    pub link: bool,
    pub sees: bool,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Profile {
    pub strong: Vec<String>,
    pub can: Vec<String>,
    pub cannot: Vec<String>,
    pub record: Record,
}
pub fn profile(m: Who, o: Means, tasks: &[&Task]) -> Profile {
    let (own, some) = (o.full && o.auto && !o.link, |l: Vec<(bool, &str)>| {
        l.into_iter().filter(|x| x.0).map(|x| x.1.to_string()).collect()
    });
    let pick = |a: &'static str, b: &'static str| if o.auto { a } else { b };
    Profile {
        strong: strong(m).iter().map(|s| s.to_string()).collect(),
        can: some(vec![
            (!o.link || o.sees, "يقرأ ملفات المشروع التي يرسلها التطبيق، ويرى الصور"),
            (o.link && !o.sees, "يقرأ ملفات المشروع التي يرسلها التطبيق"),
            (own, "يكتب في مجلد المشروع ويشغّل الأوامر ويجرّب شغله"),
            (!own, "يكتب ملفات كاملة، والتطبيق يحفظها في المشروع"),
            (o.study, pick("يبحث في الإنترنت قبل المشروع", "يبحث في الإنترنت من موقعه")),
            (o.draws, pick("يرسم الصور", "يرسم الصور في موقعه")),
        ]),
        cannot: some(vec![
            (!o.auto && !o.alone, "العمل وحده: ينقل صاحب المشروع رسائله من الموقع"),
            (!own, "تشغيل الأوامر أو تجربة شغله بنفسه"),
            (o.link && !o.sees, "رؤية الصور"),
            (o.link, "البحث في الإنترنت أو فتح مجلد المشروع بنفسه"),
            (!o.draws, "رسم الصور"),
            (true, "النشر أو الشراء أو إرسال شيء باسم صاحب المشروع"),
        ]),
        record: record_of(m, tasks),
    }
}
fn counted(r: &Record) -> String {
    let kinds = r.kinds.iter().map(|k| format!("{} {} من {}", k.name, k.first, k.done)).collect::<Vec<_>>().join("، ");
    let kinds = if kinds.is_empty() { kinds } else { format!(" ({kinds})") };
    let caught = if r.caught > 0 {
        format!("، واكتشف {} عيوب حقيقية عند زملائه", r.caught)
    } else {
        String::new()
    };
    format!("{} أعمال مقبولة، منها {} من أول مراجعة{kinds}{caught}", r.done, r.first)
}
/// Of what came back to him, only what is about work like this: a note on another project's prices would only take his mind off it.
fn like(list: &[String], about: &str) -> Vec<String> {
    let w = words(about);
    let mut l: Vec<_> =
        list.iter().enumerate().map(|(i, x)| (shared(&words(x), &w), i, x)).filter(|x| x.0 > 1).collect();
    l.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    l.into_iter().take(3).map(|x| x.2.clone()).collect()
}
/// What he is told about himself, and in one line about each teammate when the work is being shared out.
pub fn self_text(p: &Profile, mates: &[(Who, Profile)], web: bool, about: Option<&str>) -> String {
    let r = &p.record;
    let back = about.map_or_else(|| r.back[r.back.len().saturating_sub(3)..].to_vec(), |a| like(&r.back, a));
    let web = if web {
        "في هذا الدور البحث في الإنترنت مفتوح لك."
    } else {
        "في هذا الدور لا تقل إنك بحثت أو فتحت موقعاً إلا إن فعلت ذلك حقاً."
    };
    let back = if back.is_empty() {
        String::new()
    } else {
        format!("\n- ملاحظات رجعت لك من قبل في شغل يشبه هذا، فلا تكررها: {}.", back.join("؛ "))
    };
    let line = |(m, x): &(Who, Profile)| {
        format!("{}: {}", m.name(), if x.record.done > 0 { counted(&x.record) } else { "لا أعمال بعد".into() })
    };
    let mates = if mates.is_empty() {
        String::new()
    } else {
        format!("\nسجل زملائك: {}.", mates.iter().map(line).collect::<Vec<_>>().join(". "))
    };
    format!(
        "ملفك كما يعرفه التطبيق:\n- تتقن: {}.\n- ما يقدر عليه عضو مثلك هنا: {}.\n- ما لا يقدر عليه هنا: {}.\n- {web}\n- سجلك الحقيقي هنا: {}.{back}{mates}\nلا تعد بما لا تقدر عليه. وإن كان زميلك أقدر فقل ذلك.",
        p.strong.join("، "),
        p.can.join("، "),
        p.cannot.join("، "),
        if r.done > 0 { counted(r) } else { "لا أعمال مسجلة بعد".into() }
    )
}

// ---- learning from what really happened: who is picked for what, who leads, and who argues the other side. Counted from finished work only ----
/// Fewer than three finished pieces prove nothing; a small difference changes nothing.
const ENOUGH: usize = 3;
const GAP: f64 = 0.15;
const NEUTRAL: f64 = 0.6;
/// From 0 to 1, or None while there is too little to judge by.
pub fn score(m: Who, tasks: &[&Task], kind: Option<&str>) -> Option<f64> {
    let mine: Vec<&Goal> = tasks
        .iter()
        .flat_map(|t| &t.goals)
        .filter(|g| {
            g.done() && g.by == Some(m) && g.checked_by.is_some_and(|c| c != m) && kind.is_none_or(|k| kind_of(g) == k)
        })
        .collect();
    let n = mine.len() as f64;
    (mine.len() >= ENOUGH).then(|| {
        let first = mine.iter().filter(|g| g.tries == 0).count() as f64;
        (first / n - 0.05 * (mine.iter().map(|g| f64::from(g.tries)).sum::<f64>() / n)).max(0.0)
    })
}
/// The same members, the proven one first. Whoever has no record keeps his place.
pub fn rank(list: &[Who], tasks: &[&Task], kind: Option<&str>) -> Vec<Who> {
    let mut out: Vec<(Who, f64)> = list.iter().map(|m| (*m, score(*m, tasks, kind).unwrap_or(NEUTRAL))).collect();
    for i in 1..out.len() {
        let mut j = i;
        while j > 0 && out[j].1 - out[j - 1].1 > GAP {
            out.swap(j, j - 1);
            j -= 1;
        }
    }
    out.into_iter().map(|x| x.0).collect()
}
/// Who is best at each kind, for whoever shares out the work.
pub fn standing(team: &[Who], tasks: &[&Task]) -> String {
    let mut kinds: Vec<&str> = vec![];
    for k in tasks.iter().flat_map(|t| &t.goals).filter(|g| g.done()).map(kind_of) {
        if !kinds.contains(&k) {
            kinds.push(k);
        }
    }
    let mut out = vec![];
    for k in kinds {
        let mut l: Vec<_> = team.iter().filter_map(|m| Some((m, score(*m, tasks, Some(k))?))).collect();
        l.sort_by(|a, b| b.1.total_cmp(&a.1));
        if !l.is_empty() {
            let one = |(m, v): &(&Who, f64)| format!("{} {}%", m.name(), (v * 100.0 + 0.5).floor());
            out.push(format!("{k}: {}", l.iter().map(one).collect::<Vec<_>>().join("، ")));
        }
    }
    if out.is_empty() {
        return String::new();
    }
    format!(
        "نتائجهم الفعلية في كل مشاريع صاحب المشروع (نسبة القبول من أول مراجعة، بعد 3 أعمال على الأقل): {}. وزّع حسبها ما لم يكن هناك سبب أقوى، واذكره.",
        out.join(". ")
    )
}
/// Whoever finds the most real faults argues the other side; never the one whose idea it was.
pub fn critic(speakers: &[Who], first: Option<Who>, tasks: &[&Task]) -> Option<Who> {
    let mut l: Vec<Who> = speakers.iter().copied().filter(|m| Some(*m) != first).collect();
    l.sort_by_key(|m| std::cmp::Reverse(record_of(*m, tasks).caught));
    l.first().copied()
}
/// One line of a title or a note, for whoever reads many of them.
pub fn one(s: &str, n: usize) -> String {
    if n == 0 { flat(s) } else { brief(s, n) }
}
