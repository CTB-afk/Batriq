//! What a project is made of, found without any model and without the internet: its pieces, what leans on what, words of one meaning in
//! both languages, two things he told them that do not agree, and what an old talk decided.
use crate::alike::{letter, words};
use crate::model::{Message, Who};
use crate::re;
use crate::text::{Find, flat, len, short};
use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::LazyLock;

// ---- words ----
/// Words of one meaning, in both languages. A search for one finds the others, and says so.
const MEANING: &str = "price cost amount fee سعر أسعار تكلفة ثمن مبلغ|button btn زر أزرار|menu list قائمة قوائم لائحة|login signin auth دخول تسجيل|logout signout خروج|user account member مستخدم حساب عضو|password passcode مرور|image picture photo img صورة صور لقطة|color colour لون ألوان|dark night داكن ليلي|light day فاتح نهاري|page screen view صفحة شاشة|order purchase طلب طلبية|cart basket bag سلة|product item goods منتج منتجات صنف أصناف|pay payment checkout دفع سداد|tax vat ضريبة|discount offer coupon خصم عرض عروض|phone mobile جوال هاتف موبايل|address location map عنوان موقع خريطة|branch store shop فرع متجر محل|hours time schedule وقت أوقات دوام موعد|date day تاريخ يوم|name title اسم عنوان|header top رأس ترويسة|footer bottom تذييل أسفل|search find بحث دور|save store keep حفظ احفظ خزن|delete remove حذف شيل امسح إزالة|edit change update تعديل عدل غير تحديث|add create new إضافة أضف إنشاء جديد|error bug fault fail خطأ عطل مشكلة فشل|fix repair solve إصلاح حل صلح|test check اختبار فحص تجربة|setting option config إعداد إعدادات خيار|language locale lang لغة لغات|translate translation ترجمة|font typeface خط خطوط|size width height مقاس حجم عرض ارتفاع|message chat رسالة محادثة|send submit إرسال أرسل|file document ملف مستند وثيقة|folder directory مجلد|database db table قاعدة جدول|server backend خادم سيرفر|client customer عميل زبون|book booking reserve reservation حجز احجز|coffee cafe قهوة مقهى كافيه|food dish meal طعام أكل طبق وجبة|invoice bill receipt فاتورة|report summary تقرير ملخص خلاصة|total sum إجمالي مجموع|count number quantity عدد رقم كمية|sort order filter ترتيب فرز تصفية|secure security safe أمان حماية|permission right access صلاحية إذن سماح|notification alert تنبيه إشعار|video clip فيديو مقطع|sound audio صوت|speed fast performance سرعة أداء|memory cache ذاكرة|link url رابط|form input field نموذج حقل|animation motion حركة|icon logo symbol أيقونة شعار|school student مدرسة طالب|teacher معلم مدرس|car vehicle سيارة مركبة|job task work مهمة عمل شغل|player لاعب|money cash bank فلوس نقود بنك|weather طقس جو|decide decision قرار قررنا|plan خطة";
/// Words of a program that tell nothing about it.
static CODE: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    "const let var function return if else for while do new class import export from default true false null undefined none self this def end then local public private static void int string str bool async await pub fn impl use mod div span px em rem http https www com href src is be as at by it or no not are was".split(' ').collect()
});
static GROUPS: LazyLock<Vec<Vec<String>>> = LazyLock::new(|| {
    MEANING.split('|').map(|g| g.split(' ').flat_map(tokens).collect::<IndexSet<_>>().into_iter().collect()).collect()
});
static MEANS: LazyLock<HashMap<&'static str, Vec<usize>>> = LazyLock::new(|| {
    let mut m: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, g) in GROUPS.iter().enumerate() {
        g.iter().for_each(|w| m.entry(w.as_str()).or_default().push(i));
    }
    m
});
/// One English word without its ending.
fn root(w: &str) -> &str {
    if w.len() <= 4 || w.ends_with("ss") {
        return w;
    }
    // «boxes» loses two letters, and «prices» one
    let es = w.strip_suffix("es").filter(|r| ["s", "x", "z", "ch", "sh"].iter().any(|e| r.ends_with(e)));
    ["ings", "ing", "ed"]
        .iter()
        .find_map(|e| w.strip_suffix(e))
        .or(es)
        .or(w.strip_suffix('s'))
        .filter(|r| r.len() >= 3)
        .unwrap_or(w)
}
/// Every word in its order, as it is searched: names of code are taken apart (`priceList`, `price_list`), and endings are gone.
pub fn tokens(text: &str) -> Vec<String> {
    let mut out = vec![];
    for piece in text.split(|c: char| !letter(c)) {
        if piece.is_empty() {
            continue;
        }
        if !piece.is_ascii() {
            out.extend(words(piece));
            continue;
        }
        let b = piece.as_bytes();
        let mut from = 0;
        for i in 1..=b.len() {
            let turn = i == b.len()
                || (b[i].is_ascii_uppercase() && !b[i - 1].is_ascii_uppercase())
                || (b[i].is_ascii_uppercase() && b.get(i + 1).is_some_and(u8::is_ascii_lowercase))
                || b[i].is_ascii_digit() != b[i - 1].is_ascii_digit();
            if turn {
                let w = piece[from..i].to_ascii_lowercase();
                from = i;
                if (w.len() > 1 || w.as_bytes()[0].is_ascii_digit()) && w.len() <= 40 && !CODE.contains(w.as_str()) {
                    out.push(root(&w).to_string());
                }
            }
        }
    }
    out
}
/// The words to look for, and those of the same meaning.
pub fn widen(ask: &str) -> (Vec<String>, Vec<String>) {
    let own: IndexSet<String> = tokens(ask).into_iter().collect();
    let near: IndexSet<String> = own
        .iter()
        .filter_map(|w| MEANS.get(w.as_str()))
        .flatten()
        .flat_map(|g| GROUPS[*g].iter())
        .filter(|w| !own.contains(*w))
        .cloned()
        .collect();
    (own.into_iter().collect(), near.into_iter().collect())
}
/// How much a text is about what is asked: its own words count whole, those of the same meaning half.
pub fn about(ask: &(Vec<String>, Vec<String>), text: &str) -> f64 {
    let has: HashSet<String> = tokens(text).into_iter().collect();
    let n = |l: &[String]| l.iter().filter(|w| has.contains(*w)).count() as f64;
    // several words of one meaning in it are one thing said
    n(&ask.0) + (n(&ask.1) * 0.5).min(ask.0.len() as f64 * 0.5)
}

// ---- pieces ----
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    /// Its first and last line, from one.
    pub from: usize,
    pub to: usize,
    /// The heading or the function it stands under.
    pub head: String,
    pub text: String,
}
const PIECE: usize = 40;
/// A file in pieces that can be read alone. They break where the text itself breaks.
pub fn parts(name: &str, text: &str) -> Vec<Part> {
    let prose = re!(r"\.(md|txt)$", "i").is(name);
    let heads = if prose {
        re!(r"^#{1,4}\s+(.{1,90})")
    } else {
        re!(
            r"^\s*(?:export\s+|pub(?:\([a-z]+\))?\s+|async\s+|default\s+|static\s+|public\s+|private\s+)*(?:function|class|fn|def|struct|enum|trait|impl|interface|func|sub|table|local function)\s+([\p{L}\w$.:]{2,80})|^\s*(?:export\s+)?const\s+([\w$]{2,60})\s*=\s*(?:async\s*)?(?:\(|function)|<h[1-3][^>]*>([^<]{2,90})|^([.#@]?[\w-][^{}]{0,80})\s*\{\s*$",
            "u"
        )
    };
    let all: Vec<&str> = text.lines().collect();
    let head_at = |l: &str| {
        let m = heads.find(l)?;
        (1..=4).find_map(|i| m.group(i)).map(|r| short(l[r].trim(), 90))
    };
    let (mut out, mut from, mut head): (Vec<Part>, usize, String) = (vec![], 0, String::new());
    for i in 0..=all.len() {
        let here = all.get(i).and_then(|l| head_at(l));
        let size = i - from;
        let full = size >= PIECE + 20 || (size >= PIECE && all.get(i).is_none_or(|l| l.trim().is_empty()));
        if i == all.len() || full || (here.is_some() && (size >= 12 || (prose && size > 0))) {
            let body = all[from..i].join("\n");
            if !body.trim().is_empty() {
                out.push(Part { from: from + 1, to: i, head: head.clone(), text: body });
            }
            from = i;
            head = here.unwrap_or(head);
        } else if let Some(h) = here.filter(|_| head.is_empty() || size == 0) {
            head = h;
        }
    }
    out
}

// ---- the index ----
/// A piece of a file that is about what was asked.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub file: String,
    pub from: usize,
    pub to: usize,
    pub head: String,
    pub text: String,
    /// When the file was last changed.
    pub at: i64,
    pub score: f64,
    /// Found by its meaning, though it may not have one of the words.
    pub sense: bool,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Size {
    pub files: usize,
    pub parts: usize,
    /// Files he keeps from them, which are not in it.
    pub out: usize,
    pub at: i64,
}
/// The index of the projects' own files, as the engine asks it. It gives back only what is in the files now.
pub trait Index: Send + Sync {
    fn find(&self, project: &str, root: &std::path::Path, blind: &[String], ask: &str, most: usize) -> Vec<Hit>;
    fn map(&self, project: &str) -> Map;
    fn size(&self, project: &str) -> Size;
}

// ---- what leans on what ----
/// The names a file calls for, as they are written in it.
pub fn calls(name: &str, text: &str) -> Vec<String> {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    let take = |r: &regress::Regex| -> Vec<String> {
        r.find_iter(text)
            .filter_map(|m| (1..m.captures.len() + 1).find_map(|i| m.group(i)).map(|g| text[g].trim().to_string()))
            .collect()
    };
    let mut l = match ext.as_str() {
        "html" | "htm" | "vue" | "svelte" => take(re!(r#"(?:src|href|poster|data-src)\s*=\s*["']([^"'#?]+)"#, "i")),
        "css" | "scss" => take(re!(r#"@(?:import|use)\s+(?:url\()?["']?([^"')\s;]+)|url\(\s*["']?([^"')?#]+)"#, "i")),
        "py" => take(re!(r"^\s*(?:from\s+([.\w]+)\s+import|import\s+([.\w]+))", "m"))
            .into_iter()
            .map(|m| {
                if let Some(r) = m.strip_prefix('.') {
                    format!("./{}", r.replace('.', "/"))
                } else {
                    m.replace('.', "/")
                }
            })
            .collect(),
        "rs" => take(re!(r"^\s*(?:pub(?:\([a-z]+\))?\s+)?mod\s+(\w+)\s*;|\buse\s+crate::(\w+)", "m")),
        "lua" => take(re!(
            r#"(?:require|dofile|loadfile)\s*\(?\s*["']([^"']+)|["']([\w/.-]+\.(?:lua|html|js|css|json))["']"#
        ))
        .into_iter()
        .map(|m| if m.contains('/') || m.ends_with(".lua") { m } else { m.replace('.', "/") })
        .collect(),
        "c" | "cpp" | "h" => take(re!(r#"#include\s+"([^"]+)""#)),
        "php" => take(re!(r#"(?:require|include)(?:_once)?\s*\(?\s*["']([^"']+)"#)),
        "dart" => take(re!(r#"(?:import|part)\s+["']([^"']+)"#)),
        _ => vec![],
    };
    if matches!(ext.as_str(), "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" | "vue" | "svelte" | "html" | "htm") {
        l.extend(take(re!(
            r#"(?:\bfrom\s*|\bimport\s*\(?\s*|\brequire\s*\(\s*|\bfetch\s*\(\s*|\bnew\s+(?:Worker|URL)\s*\(\s*|\.src\s*=\s*)["'`]([^"'`?#]+)["'`]"#
        )));
    }
    let mut seen = HashSet::new();
    l.retain(|x| !x.is_empty() && !re!(r"^(https?:|data:|mailto:|tel:|//|\{)", "i").is(x) && seen.insert(x.clone()));
    l
}
/// Which file of the project that is.
pub fn resolve(from: &str, call: &str, names: &HashSet<&str>) -> Option<String> {
    let dir = from.rsplit_once('/').map_or("", |x| x.0);
    let clean = |p: &str| -> Option<String> {
        let mut out: Vec<&str> = vec![];
        for x in p.split('/') {
            match x {
                "" | "." => {}
                ".." => {
                    out.pop()?;
                }
                x => out.push(x),
            }
        }
        Some(out.join("/"))
    };
    let call = call.replace('\\', "/");
    let call = call.replace("%20", " ");
    let near = clean(&format!("{dir}/{call}"));
    let top = clean(call.trim_start_matches(['/', '@', '~']));
    let src = clean(&format!("src/{}", call.trim_start_matches(['/', '@', '~'])));
    let ext = from.rsplit('.').next().unwrap_or("");
    for p in [near, top, src].into_iter().flatten().filter(|p| !p.is_empty()) {
        if names.contains(p.as_str()) && p != from {
            return Some(p);
        }
        let more = ["js", "ts", "jsx", "tsx", "mjs", "vue", "svelte", "json", "css", "scss", "lua", "py", "rs", "dart"];
        let tries = std::iter::once(format!("{p}.{ext}")).chain(more.iter().map(|e| format!("{p}.{e}"))).chain([
            format!("{p}/index.js"),
            format!("{p}/index.ts"),
            format!("{p}/index.html"),
            format!("{p}/mod.rs"),
            format!("{p}/__init__.py"),
        ]);
        if let Some(x) = tries.into_iter().find(|x| names.contains(x.as_str()) && x != from) {
            return Some(x);
        }
    }
    None
}
/// Each file with those it uses.
pub type Map = IndexMap<String, Vec<String>>;
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Touched {
    pub file: String,
    /// The one it reaches it through.
    pub via: String,
    /// One: it uses the changed file itself.
    pub far: usize,
}
/// What a change to these files would touch, the nearest first.
pub fn touched(map: &Map, changed: &[String]) -> Vec<Touched> {
    let mut by: HashMap<&str, Vec<&str>> = HashMap::new();
    for (f, l) in map {
        l.iter().for_each(|u| by.entry(u).or_default().push(f));
    }
    let mut seen: HashSet<&str> = changed.iter().map(String::as_str).collect();
    let mut queue: VecDeque<(&str, usize)> = changed.iter().map(|f| (f.as_str(), 0)).collect();
    let mut out = vec![];
    while let Some((f, far)) = queue.pop_front() {
        for user in by.get(f).into_iter().flatten().filter(|_| far < 4) {
            if seen.insert(user) {
                out.push(Touched { file: (*user).to_string(), via: f.to_string(), far: far + 1 });
                queue.push_back((user, far + 1));
            }
        }
    }
    out
}

// ---- what is not to be read ----
/// Is this file one he keeps from them? A folder keeps everything in it.
pub fn kept_from(blind: &[String], file: &str) -> bool {
    let f = file.replace('\\', "/").to_lowercase();
    blind.iter().any(|x| {
        let x = x.to_lowercase();
        let x = x.trim_end_matches('/');
        !x.is_empty() && (f == x || f.strip_prefix(x).is_some_and(|r| r.starts_with('/')))
    })
}
/// A path as he may write one: inside the project, with nothing odd in it.
pub fn clean_place(s: &str) -> Option<String> {
    let s = flat(s).trim().replace('\\', "/");
    let s = s.trim_start_matches("./").trim_matches('/').to_string();
    let odd = s.is_empty()
        || len(&s) > 180
        || s.split('/').any(|p| p == ".." || p.is_empty())
        || s.contains([':', '*', '?', '"', '<', '>', '|']);
    (!odd).then_some(s)
}
/// The pieces of files in a question, without those he keeps from them. How many were taken out.
pub fn without_kept(prompt: &str, blind: &[String]) -> (String, usize) {
    if blind.is_empty() {
        return (prompt.into(), 0);
    }
    let (mut out, mut at, mut n) = (String::with_capacity(prompt.len()), 0, 0);
    for m in re!(r#"<material name="([^"\n]+)"[^>]*>\n?([\s\S]*?)\n?</material>"#).find_iter(prompt) {
        let (Some(name), Some(body)) = (m.group(1), m.group(2)) else { continue };
        if kept_from(blind, &prompt[name]) {
            out += &prompt[at..body.start];
            out += "[استثناه صاحب المشروع، فلا تطلبه ولا تخمّن ما فيه]";
            at = body.end;
            n += 1;
        }
    }
    out += &prompt[at..];
    (out, n)
}

// ---- two that do not agree ----
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Said {
    pub id: String,
    pub text: String,
}
const APART: &str = "داكن غامق ليلي dark|فاتح نهاري light\nعربي arabic|انجليزي إنجليزية english\nقصير مختصر short|طويل مفصل long\nيمين right|يسار left\nأحمر red|أزرق blue|أخضر green|أسود black|أبيض white|أصفر yellow|برتقالي orange|بنفسجي purple|وردي pink|رمادي gray grey|بني brown\nكبير big large|صغير small\nمجاني free|مدفوع paid\nصباح morning|مساء evening\nسبت|أحد|اثنين|ثلاثاء|أربعاء|خميس|جمعة\nنعم yes|لا no";
type Sides = Vec<Vec<HashSet<String>>>;
static OPPOSITE: LazyLock<Sides> = LazyLock::new(|| {
    APART.split('\n').map(|l| l.split('|').map(|s| s.split(' ').flat_map(tokens).collect()).collect()).collect()
});
fn numbers(s: &str) -> Vec<String> {
    let s: String = s
        .chars()
        .map(|c| if ('٠'..='٩').contains(&c) { char::from(b'0' + (c as u32 - '٠' as u32) as u8) } else { c })
        .collect();
    re!(r"\d+(?:[.,:]\d+)?").find_iter(&s).map(|m| s[m.range()].to_string()).collect()
}
fn denies(s: &str) -> bool {
    re!(r"(^|[\s،,.])(لا|ما|مو|مب|بدون|ممنوع|غير|never|not|no|don't|without)(?=[\s]|$)", "i").is(s)
}
/// Do they say different things about the same thing?
pub fn disagree(a: &str, b: &str) -> bool {
    let (na, nb) = (numbers(a), numbers(b));
    let about = |s: &str| {
        tokens(s).into_iter().filter(|w| !w.starts_with(|c: char| c.is_numeric())).collect::<IndexSet<String>>()
    };
    let (wa, wb) = (about(a), about(b));
    let side = |w: &IndexSet<String>, l: &[HashSet<String>]| {
        let on: Vec<usize> = (0..l.len()).filter(|i| w.iter().any(|x| l[*i].contains(x))).collect();
        (on.len() == 1).then(|| on[0])
    };
    let mut other = false;
    let (mut ra, mut rb) = (wa.clone(), wb.clone());
    for l in OPPOSITE.iter() {
        if let (Some(x), Some(y)) = (side(&wa, l), side(&wb, l)) {
            other |= x != y;
            ra.retain(|w| !l[x].contains(w));
            rb.retain(|w| !l[y].contains(w));
        }
    }
    // «استخدموا» and «تستخدموا» are one word here
    let bare = |w: &str| {
        if len(w) >= 5 { w.strip_prefix(['ا', 'ت', 'ي', 'ن']).unwrap_or(w).to_string() } else { w.to_string() }
    };
    let theirs: HashSet<String> = rb.iter().map(|w| bare(w)).collect();
    let both = ra.iter().filter(|w| theirs.contains(&bare(w))).count();
    let least = ra.len().min(rb.len());
    // one word more on each side is another thing: «سعر القهوة» and «سعر الشاي»
    if least == 0 || both + usize::from(least >= 5) < least {
        return false;
    }
    let counts = !na.is_empty() && na.len() == nb.len() && na != nb;
    let flips = denies(a) != denies(b);
    other || counts || flips
}
/// Every two of them that disagree, by their places in the list.
pub fn clashes(l: &[Said]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    for i in 0..l.len() {
        for j in i + 1..l.len() {
            if disagree(&l[i].text, &l[j].text) {
                out.push((i, j));
            }
        }
    }
    out
}
/// Files a note speaks of that the project does not have now.
pub fn gone(note: &str, names: &[String]) -> Vec<String> {
    let has: HashSet<String> = names.iter().map(|n| n.to_lowercase()).collect();
    let ends: HashSet<&str> = has.iter().filter_map(|n| n.rsplit('/').next()).collect();
    re!(
        r"[\p{L}\p{N}_][\p{L}\p{N}_./-]*\.(?:md|txt|html?|css|js|ts|tsx|jsx|json|py|lua|rs|php|sql|csv|svg|png|jpg)\b",
        "iu"
    )
    .find_iter(note)
    .map(|m| note[m.range()].to_string())
    .filter(|f| {
        let f = f.to_lowercase();
        !has.contains(&f) && !ends.contains(f.as_str())
    })
    .collect()
}

// ---- a long talk made short ----
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Kept {
    /// The message it stands in.
    pub id: String,
    pub by: Option<Who>,
    pub at: String,
    pub text: String,
}
/// What an old part of the talk settled, in its own words: what he asked for, refused or chose, and what they agreed on. Nothing is made up,
/// and each line leads back to its message.
pub fn settled(messages: &[&Message], most: usize) -> Vec<Kept> {
    let firm = re!(
        r"(^|[\s،,.:])(قررت|قررنا|نعتمد|اعتمد|اعتمدنا|اتفقنا|اخترت|اخترنا|خلوا|خلّوا|خل|خلّ|خلها|لازم|ممنوع|لا (?:ت|أبي|ابي|ابغى|أبغى|نبي|نبغى)\S*|ابغى|أبغى|أبي|ابي|نبي|نبغى|أريد|اريد|بدل|بدلاً|decided|agreed|we will|must|never|don't|always|use|I want|instead)(?=[\s:،,.]|$)",
        "i"
    );
    let mut l: Vec<(f64, usize, Kept)> = vec![];
    for (i, m) in messages.iter().enumerate() {
        let mine = m.from == Some(Who::User);
        for one in re!(r"[^\n.!؟?]+[.!؟?]?").find_iter(&m.text).map(|x| flat(&m.text[x.range()])) {
            let n = len(&one);
            if !(8..=400).contains(&n) || !firm.is(&one) || one.ends_with(['?', '؟']) {
                continue;
            }
            let score = if mine { 2.0 } else { 1.0 } + if numbers(&one).is_empty() { 0.0 } else { 0.5 };
            l.push((score, i, Kept { id: m.id.clone(), by: m.from, at: m.at.clone(), text: short(&one, 200) }));
        }
    }
    l.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut seen = HashSet::new();
    l.retain(|x| seen.insert(x.2.text.clone()));
    l.truncate(most);
    l.sort_by_key(|x| x.1);
    l.into_iter().map(|x| x.2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(l: &[&str]) -> Vec<String> {
        l.iter().map(|x| (*x).to_string()).collect()
    }
    #[test]
    fn names_of_code_are_taken_apart_and_both_languages_meet() {
        assert_eq!(
            tokens("priceList price_list PRICES HTMLPage"),
            s(&["price", "list", "price", "list", "price", "html", "page"])
        );
        assert_eq!(tokens("boxes classes orders"), s(&["box", "class", "order"]));
        let ask = widen("أسعار القهوة");
        assert!(ask.1.iter().any(|w| w == "price") && ask.1.iter().any(|w| w == "coffee"), "{ask:?}");
        assert!(about(&ask, "const coffeePrice = 12") > 0.9);
        assert_eq!(about(&ask, "const door = 1"), 0.0);
    }
    #[test]
    fn a_file_breaks_where_it_breaks_itself() {
        let md = "# القائمة\nقهوة\n\n## الأسعار\n12 ريال\n";
        let p = parts("notes.md", md);
        assert_eq!(p.iter().map(|x| (x.from, x.head.as_str())).collect::<Vec<_>>(), [(1, "القائمة"), (4, "الأسعار")]);
        let js: String = (0..5).map(|i| format!("function part{i}() {{\n{}}}\n", "  work();\n".repeat(14))).collect();
        let p = parts("app.js", &js);
        assert_eq!(p.len(), 5);
        assert_eq!((p[2].from, p[2].head.as_str()), (33, "part2"));
        let whole: usize = parts("x.txt", &"line\n".repeat(500)).iter().map(|x| x.to - x.from + 1).sum();
        assert_eq!(whole, 500, "nothing is lost");
    }
    #[test]
    fn what_a_change_touches_is_found_through_others() {
        let files = [
            (
                "index.html",
                "<link href=\"css/style.css\"><script type=module src=\"./app.js\"></script><a href=\"https://x.example\">",
            ),
            ("app.js", "import { total } from './lib/total';\nfetch('data/prices.json')"),
            ("lib/total.js", "const p = require('../data/prices.json')"),
            ("css/style.css", "@import 'base.css'; body{background:url(\"../logo.png\")}"),
            ("css/base.css", ""),
            ("data/prices.json", "[]"),
            ("logo.png", ""),
            ("alone.md", ""),
        ];
        let names: HashSet<&str> = files.iter().map(|f| f.0).collect();
        let map: Map = files
            .iter()
            .map(|(n, t)| ((*n).to_string(), calls(n, t).iter().filter_map(|c| resolve(n, c, &names)).collect()))
            .collect();
        assert_eq!(map["index.html"], ["css/style.css", "app.js"]);
        assert_eq!(map["css/style.css"], ["css/base.css", "logo.png"]);
        let t = touched(&map, &s(&["data/prices.json"]));
        assert_eq!(
            t.iter().map(|x| (x.file.as_str(), x.far)).collect::<Vec<_>>(),
            [("app.js", 1), ("lib/total.js", 1), ("index.html", 2)]
        );
        assert!(touched(&map, &s(&["alone.md"])).is_empty());
        let py: HashSet<&str> = ["shop/main.py", "shop/tax.py", "shop/util/__init__.py"].into();
        let l: Vec<_> = calls("shop/main.py", "from .tax import vat\nimport shop.util\nimport os\n")
            .iter()
            .filter_map(|c| resolve("shop/main.py", c, &py))
            .collect();
        assert_eq!(l, ["shop/tax.py", "shop/util/__init__.py"]);
    }
    #[test]
    fn what_he_keeps_does_not_leave() {
        let b = s(&["contracts/", "notes.md"]);
        assert!(kept_from(&b, "contracts/a.md") && kept_from(&b, "Contracts\\b\\c.txt") && kept_from(&b, "notes.md"));
        assert!(!kept_from(&b, "contracts2/a.md") && !kept_from(&b, "x/notes.md") && !kept_from(&[], "a"));
        assert_eq!(clean_place(" .\\contracts\\ "), Some("contracts".into()));
        assert!(clean_place("../x").is_none() && clean_place("C:/x").is_none() && clean_place("").is_none());
        let p = "ابدأ\n<material name=\"contracts/a.md\">\nالمبلغ 5000\n</material>\n<material name=\"index.html\">\nمرحبا\n</material>";
        let (t, n) = without_kept(p, &b);
        assert!(n == 1 && !t.contains("5000") && t.contains("مرحبا") && t.contains("contracts/a.md"), "{t}");
    }
    #[test]
    fn only_what_really_disagrees_is_said() {
        for (a, b) in [
            ("سعر القهوة 12 ريال", "سعر القهوة 15 ريال شامل الضريبة"),
            ("الخلفية داكنة", "الخلفية فاتحة"),
            ("استخدموا خطوط الإنترنت", "لا تستخدموا خطوط الإنترنت"),
            ("The shop opens at 8", "The shop opens at 9"),
        ] {
            assert!(disagree(a, b), "{a} / {b}");
        }
        for (a, b) in [
            ("سعر القهوة 12 ريال", "سعر الشاي 5 ريال"),
            ("خلّوا النصوص قصيرة", "خلّوا الألوان هادئة"),
            ("القائمة فيها 5 أصناف", "الصفحة الرئيسية فيها 3 صور"),
            ("الخلفية داكنة", "الأزرار فاتحة"),
            ("سعر القهوة 12 ريال", "سعر القهوة 12 ريال شامل الضريبة"),
        ] {
            assert!(!disagree(a, b), "{a} / {b}");
        }
        assert_eq!(gone("الأسعار في prices.json والشكل في css/style.css", &s(&["css/style.css"])), ["prices.json"]);
    }
    #[test]
    fn a_long_talk_keeps_what_was_settled_and_where() {
        let m = |id: &str, from: Who, text: &str| Message {
            id: id.into(),
            from: Some(from),
            text: text.into(),
            ..Default::default()
        };
        let all = [
            m("1", Who::User, "مرحبا يا شباب. ابغى الخلفية فاتحة والأسعار بالريال."),
            m("2", Who::Claude, "تمام، فهمت عليك."),
            m("3", Who::User, "وش رأيكم؟ ابغى لون ثاني؟"),
            m("4", Who::Chatgpt, "اتفقنا على prices.json مصدراً واحداً للأسعار."),
        ];
        let l = settled(&all.iter().collect::<Vec<_>>(), 10);
        assert_eq!(l.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["1", "4"]);
        assert!(l[0].text.contains("الخلفية فاتحة") && !l[0].text.contains("مرحبا"));
    }
}
