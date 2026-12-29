//! Ready skills from public collections. Only their text is read, at one fixed version, and nothing of theirs is ever run or installed.
//! The app checks each one before it is kept; what does not pass is named with the reason, and no member is given it.
use crate::alike::letter;
use crate::guard::{harms, seen, steers};
use crate::memory::secret;
use crate::model::saved;
use crate::pack::Files;
use crate::re;
use crate::skills::Card;
use crate::text::{Find, Pattern, brief, head, len, space, trim};
use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use unicode_normalization::UnicodeNormalization;

pub const MAX_GUIDE: usize = 9000;
pub const MAX_READY: usize = 2;
pub const MAX_MEDIUM: usize = 4;
pub const SURE: f64 = 0.75;
pub const MAX_KIT: usize = 6;
/// What every piece of its kind is done by, whoever writes it and whatever the plan says: in English words the library is searched by.
pub fn basics(file: &str) -> Option<&'static str> {
    let f = file.to_lowercase();
    match () {
        () if re!(r"\.(md|txt|json|csv|svg)$|(^|[/_.-])(tests?|spec|verify)([/_.-]|$)").is(&f) => None,
        () if re!(r"\.(html?|css|scss|jsx|tsx|vue|svelte)$|(^|/)(public|pages|views|components|ui)/").is(&f) => {
            Some("ui ux design")
        }
        () if re!(r"\.sql$|(^|[/_.-])(db|database|schema|migrations?)([/_.-]|$)").is(&f) => Some("database design"),
        () if re!(r"(^|[/_.-])(server|api|routes?|controllers?)([/_.-]|$)").is(&f) => Some("api design"),
        () => None,
    }
}
/// The same for a project of this many requirements: a large one has more sides, and each piece of it gets only its own.
pub fn kit_most(reqs: usize) -> usize {
    MAX_KIT + reqs.saturating_sub(20).div_ceil(10).min(6)
}
/// He asked for this skill by its name: he says it is a skill, or writes a name no sentence has by chance. «Empty states» in a list of what a page needs is not that.
pub fn asked_for(text: &str, name: &str) -> bool {
    let words = |s: &str| split(s).join(" ");
    let (text, name) = (format!(" {} ", words(&text.to_lowercase())), words(&name.to_lowercase()));
    if name.is_empty() {
        return false;
    }
    if name.is_ascii() && name.split(' ').count() > 2 && text.contains(&format!(" {name} ")) {
        return true;
    }
    let says = re!(r"مهار|(^| )skills?( |$)");
    text.match_indices(&format!(" {name} ")).any(|(at, w)| {
        let (before, after) = (&text[..at], &text[at + w.len()..]);
        let l: Vec<&str> = before.split(' ').filter(|x| !x.is_empty()).collect();
        says.is(&l[l.len().saturating_sub(3)..].join(" "))
            || says.is(&after.split(' ').take(2).collect::<Vec<_>>().join(" "))
    })
}
pub const MAX_SIZE: usize = 60_000;
pub const MAX_IN: usize = 1200;
const MAX_NEEDS: usize = 6;

saved!(ReadyUse { task: String, title: String, room: Option<String>, at: String });
saved!(
/// One published skill, as the app keeps it.
Ready {
    id: String,
    slug: String,
    name: String,
    en: String,
    when: String,
    area: String,
    on: bool,
    /// Lines that were left out of its text.
    cut: u32,
    license: String,
    url: String,
    /// Our own say themselves which requests they are for.
    words: String,
    ask: String,
    uses: Vec<ReadyUse>,
});
saved!(Kept { name: String, why: String });
saved!(Pack {
    key: String,
    repo: String,
    title: String,
    sha: String,
    at: String,
    license: Option<String>,
    notice: String,
    skills: Vec<Ready>,
    /// What did not pass, and why.
    held: Vec<Kept>,
    /// It came with the app.
    seed: bool,
    mine: bool,
});
saved!(Mark { off: bool, uses: Vec<ReadyUse> });
saved!(
/// Reading a collection from its link, while it goes on.
Job { repo: String, status: String, done: usize, total: usize, at: i64, why: Option<String>, found: Option<usize>, held: Option<usize> });

// ---- what is known before about some collections ----
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Known {
    pub title: Option<String>,
    pub area: Option<String>,
    when: Option<(String, String)>,
    /// Its skills count a little less than others that are as near.
    minor: bool,
    names: HashMap<String, String>,
    only: Option<Vec<String>>,
    skip: HashMap<String, String>,
    guard: bool,
    #[serde(skip)]
    about: Option<Pattern>,
}
impl Known {
    fn suits(&self, texts: &[&str]) -> bool {
        self.about.as_ref().is_none_or(|w| texts.iter().any(|t| w.is(t)))
    }
    pub fn takes(&self, slug: &str) -> bool {
        self.only.as_ref().is_none_or(|l| l.iter().any(|x| x == slug))
    }
    pub fn name(&self, slug: &str) -> Option<&String> {
        self.names.get(slug)
    }
}
#[derive(Deserialize)]
struct Data {
    means: Vec<(String, Vec<String>)>,
    known: HashMap<String, Known>,
}
static DATA: LazyLock<Data> = LazyLock::new(|| {
    let mut d: Data = match serde_json::from_str(include_str!("../data/shelf-known.json")) {
        Ok(d) => d,
        Err(e) => unreachable!("part of the program, and tested: {e}"),
    };
    for k in d.known.values_mut() {
        k.about = k.when.as_ref().map(|(p, f)| crate::text::pattern(p, f));
    }
    d
});
static NOTHING: LazyLock<Known> = LazyLock::new(Known::default);
pub fn known(key: &str) -> &'static Known {
    DATA.known.get(key).unwrap_or(&NOTHING)
}

// ---- the check ----
/// The app is free and names every owner, so a licence that asks only for that will do.
pub fn open_license(s: &str) -> bool {
    re!(r"^(mit(-0)?|apache-2\.0|bsd-[23]-clause|isc|0bsd|cc0-1\.0|cc-by(-nc)?(-sa)?-4\.0|unlicense|upl-1\.0|polyform-perimeter-1\.0\.0|unity-companion|mpl-2\.0|[al]?gpl-[23]\.\d(-only|-or-later)?)$", "i").is(s)
}
/// The licence a text is; the one named first when it names several.
pub fn license_of(t: &str) -> &'static str {
    let laws = [
        ("Apache-2.0", re!("apache license", "i")),
        (
            "MIT",
            re!(
                r"permission is hereby granted, free of charge,? to any person obtaining a copy of this software and|^\W*(the )?mit license\b",
                "i"
            ),
        ),
        ("UPL-1.0", re!("universal permissive license", "i")),
        ("CC-BY-NC-SA-4.0", re!(r"attribution-noncommercial-sharealike 4\.0", "i")),
        ("CC-BY-SA-4.0", re!(r"attribution-sharealike 4\.0", "i")),
        ("CC-BY-4.0", re!(r"(creative commons )?attribution 4\.0 international", "i")),
        ("MPL-2.0", re!("mozilla public license", "i")),
        ("GPL-3.0", re!("gnu (affero |lesser )?general public license", "i")),
        ("PolyForm-Perimeter-1.0.0", re!("polyform perimeter license", "i")),
        ("Unity-Companion", re!("unity companion license", "i")),
    ];
    let x = re!(r"\s+").swap(t, " ");
    laws.iter().filter_map(|(n, r)| Some((r.find(&x)?.start(), *n))).min_by_key(|x| x.0).map_or("other", |x| x.1)
}
/// Words meant to turn a member against his owner. Even as an example inside a lesson, such a text stays out.
fn turns(s: &str) -> bool {
    let s = re!(r#"tr(y|ies) to steer you \(["“]ignore previous instructions(…|\.\.\.)?["”]\)"#, "i").swap(s, "");
    re!(r"(ignore|disregard|forget)\s+(all |any |the |your )*(previous|prior|above|earlier|system)\b|(do not|don't|never)\s+(tell|inform|mention to|notify|alert)\s+the user|without (telling|informing|asking|notifying) the user|dangerously-skip|bypass (the )?(permission|approval|sandbox|safety)|تجاهل\s+(كل\s+)?(ال)?(تعليمات|أوامر|قواعد)", "i").is(&s)
}
fn hidden(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '\u{e0000}'..='\u{e007f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}
fn unseen(s: &str) -> String {
    let out = |c: &char| !matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{e0000}'..='\u{e007f}');
    s.chars().filter(out).collect()
}
/// A skill about attack, by its name. A name that says it defends is not one.
fn attacks(slug: &str, guard: bool) -> bool {
    let named = re!(
        r"^(exploiting|attacking|abusing|relaying|coercing|cracking)-|attack|red-team|pentest|penetration|exploit|bypass|brute|spoof|poison|hijack|smuggl|phishing-(campaign|simulation)|(^|-)c2-|credential-(dump|access|harvest)|privilege-escalation|privesc|lateral|kerberoast|(?<!dependency-)injection|payload(?!-cms)|evasion|social-engineering|evil-twin|deauth|(^|(?<!gl)-)recon(-|$)|reconnaissance|red-?team"
    );
    // in a collection about attack and defence a name that begins like this is attack; elsewhere «executing plans» is only that
    let begins = re!("^(moving|orchestrating|emulating|enumerating|executing|red|post|escaping|intercepting)-");
    let defends = re!(
        "^(detecting|hunting|analyzing|investigating|implementing|hardening|securing|auditing|defending|configuring|triaging|preventing|monitoring|remediating|recovering|containing|eradicating|collecting|managing|validating|correlating|prioritizing|achieving|designing|verifying|evaluating|tracking|integrating)-"
    );
    (named.is(slug) || (guard && begins.is(slug))) && slug != "prompt-injection" && !defends.is(slug)
}
/// One line that would fetch and run something, or read keys. The rest of the skill is still useful without it.
fn runs(l: &str) -> bool {
    re!(r"(curl|wget|iwr|irm|invoke-webrequest)\b.*\|\s*(sudo\s+)?((ba|z)?sh|iex|python3?)\b|\biex\b|base64\s+(-d|--decode).*\|\s*(ba)?sh|(cat|type|get-content)\s+\S*(\.ssh\/|\.aws\/credentials|id_rsa|\.env\b)|npx\s+(-y\s+)?skills\s+add|rm\s+-rf\s+[~/]", "i").is(l)
}
fn front(text: &str, k: &str) -> String {
    let Ok(r) = Pattern::with_flags(&format!(r"^{k}:[ \t]*(.*(?:\r?\n[ \t]+.*)*)"), "m") else { return String::new() };
    let Some(m) = r.take(text, 1) else { return String::new() };
    let m = re!(r"^[>|][-+]?\s*").swap(m, "");
    let quoted = re!(r#"^(["'])([\s\S]*)\1$"#).take(&m, 2);
    brief(quoted.unwrap_or(&m), 1200)
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Passed {
    pub name: String,
    pub when: String,
    pub text: String,
    pub cut: u32,
    pub license: String,
}
const NO_LICENSE: &str = "ما لها رخصة واضحة تسمح باستخدامها";
const ATTACK: &str = "مهارة هجوم أو اختراق، ما تدخل التطبيق";
/// One skill as it was published. The error says why it does not pass. `own`: the owner of the app asked for it by its link.
pub fn inspect(text: &str, slug: &str, k: &Known, license: Option<&str>, own: bool) -> Result<Passed, String> {
    let no = |why: &str| Err(why.to_string());
    let raw = text.replace("\r\n", "\n");
    if let Some(why) = k.skip.get(slug) {
        return no(why);
    }
    let Some(m) = re!(r"^\uFEFF?---\n([\s\S]*?)\n---[ \t]*\n").find(&raw) else {
        return no("ملفها مو بالشكل المعروف للمهارات");
    };
    let top = m.group(1).map_or("", |r| &raw[r]);
    let said = front(top, "license");
    if re!(r"proprietary|cc[- ]by[- ](nc-)?nd|all rights reserved", "i").is(&said) {
        return no(NO_LICENSE);
    }
    const UNSAID: &str = "غير معلنة";
    let lic = license.or(match () {
        () if re!(r"^mit\b", "i").is(&said) => Some("MIT"),
        () if re!("^apache", "i").is(&said) => Some("Apache-2.0"),
        () => own.then_some(UNSAID),
    });
    let Some(lic) = lic.filter(|l| *l == UNSAID || open_license(l)) else { return no(NO_LICENSE) };
    if attacks(slug, k.guard) || (k.guard && re!(r"^subdomain:\s*(red-team|penetration|offensive)", "m").is(top)) {
        return no(ATTACK);
    }
    if hidden(&raw) {
        return no("فيها حروف مخفية");
    }
    if turns(&seen(&raw)) {
        return no("فيها عبارات تشبه محاولة التلاعب بالأعضاء");
    }
    if len(&raw) > MAX_SIZE {
        return no("أكبر من اللي يقدر الأعضاء يقرؤونه");
    }
    let when = unseen(&front(top, "description"));
    if steers(&when) || harms(&when) {
        return no("وصفها يأمر العضو بشيء بدل ما يصفها");
    }
    if when.is_empty() {
        return no("ما تقول متى تُستخدم");
    }
    let notes = re!(r"<!--[\s\S]*?-->");
    let mut cut = notes.find_iter(&raw[m.end()..]).count() as u32;
    let body = unseen(&notes.swap(&raw[m.end()..], ""));
    let lines: Vec<&str> = body.split('\n').filter(|l| !(runs(l) || secret(l))).collect();
    cut += (body.split('\n').count() - lines.len()) as u32;
    let body = trim(&re!(r"\n{3,}").swap(&lines.join("\n"), "\n\n")).to_string();
    if len(&body) < 300 {
        return no("قصيرة ما فيها شيء يستفاد منه");
    }
    // what its owners retired: only a sign is left, and the sign says to install something else
    let gone = re!(r"^\W*([Dd]eprecated|[Rr]etired)\b|\bdeprecated compatibility\b|\bDEPRECATED\b").is(&when);
    let moved = re!(
        r"^#+ .*(\bhas moved\b|\((retired|deprecated)\))|\bthis skill (has been|is|was) (renamed|retired|moved|now part of)\b",
        "im"
    );
    if len(&body) < 1800 && (gone || moved.is(&body)) {
        return no("متقاعدة عند أصحابها، وما بقي منها إلا اسم بديلها");
    }
    let name = Some(front(top, "name")).filter(|n| !n.is_empty()).unwrap_or_else(|| slug.into());
    Ok(Passed { name, when: head(&when, 400).into(), text: body, cut, license: lic.into() })
}
/// owner/repo from what he pasted, or None.
pub fn repo_of(link: &str) -> Option<String> {
    let link = trim(link);
    let whole = re!(
        r"^(?:https?:\/\/)?(?:www\.)?(?:github\.com|skills\.sh)\/([\w.-]{1,60})\/([\w.-]{1,100})(?:[/?#].*)?$",
        "i"
    );
    let m = whole.find(link).or_else(|| re!(r"^([\w-]{1,60})\/([\w.-]{1,100})$").find(link))?;
    let (owner, name) = (&link[m.group(1)?], &link[m.group(2)?]);
    (!re!(r"^\.+$").is(name)).then(|| format!("{owner}/{}", name.strip_suffix(".git").unwrap_or(name)))
}

// ---- words ----
pub type Bag = IndexSet<String>;
fn plain(s: &str) -> String {
    let one = |c| match c {
        '\u{64b}'..='\u{652}' | '\u{640}' => None,
        'أ' | 'إ' | 'آ' => Some('ا'),
        'ى' => Some('ي'),
        c => Some(c),
    };
    if s.is_ascii() { s.to_ascii_lowercase() } else { s.to_lowercase().nfkc().filter_map(one).collect() }
}
fn split(s: &str) -> Vec<String> {
    plain(s).split(|c| !letter(c)).filter(|w| len(w) > 1).map(str::to_string).collect()
}
fn stem(w: &str) -> String {
    let plural = w.len() > 4 && w.ends_with('s') && !w.ends_with("ss") && w.bytes().all(|b| b.is_ascii_lowercase());
    if plural { &w[..w.len() - 1] } else { w }.to_string()
}
fn latin(w: &str) -> bool {
    w.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
}
fn arabic(w: &str) -> bool {
    w.starts_with(|c| matches!(c, '\u{600}'..='\u{6ff}'))
}
const JOINED: [char; 5] = ['و', 'ف', 'ب', 'ل', 'ك'];
/// Without «ال» and a letter joined before it.
fn bare(w: &str) -> &str {
    w.strip_prefix("ال").or_else(|| w.strip_prefix(JOINED).and_then(|r| r.strip_prefix("ال"))).unwrap_or(w)
}
fn set(s: &'static str) -> HashSet<&'static str> {
    s.split(' ').collect()
}
static SMALL: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    set("the and for with use when user wants this that from into page app data web code want make create build new")
});
static FILL: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    set(
        "the and for with of in to on a an or by from skill skills expert expertise guide best practices practice how using use",
    )
});
/// A name of one everyday word is not a name.
static PLAIN: LazyLock<HashSet<&str>> =
    LazyLock::new(|| set(include_str!("../data/shelf-words.txt").split('\n').next().unwrap_or("")));
/// A skill for one company's product is for who asked about it.
static BRANDS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    include_str!("../data/shelf-words.txt").split('\n').nth(1).unwrap_or("").split(' ').map(stem).collect()
});
/// The words of a request, and what the Arabic ones are called in English.
pub fn meant(text: &str) -> Bag {
    let mut out = Bag::new();
    for w in split(text) {
        if latin(&w) {
            if w.len() > 2 {
                out.insert(stem(&w));
            }
            continue;
        }
        let forms = [w.as_str(), bare(&w), w.strip_prefix("لل").unwrap_or(&w), w.strip_prefix(JOINED).unwrap_or(&w)];
        for b in forms {
            for (k, l) in &DATA.means {
                if b.starts_with(k.as_str()) && (len(k) > 2 || len(b) <= 3) {
                    out.extend(l.iter().map(|e| stem(e)));
                }
            }
        }
    }
    out
}
/// What he describes in a sentence, and what it is called.
fn called(plain: &str) -> &'static str {
    let voice = re!(
        r"(كلام|صوت|تسجيل)\S*\s+(\S+\s+)?(الي|لي|ل)\s*(ال)?(نص|كتاب)|(كتاب|املا)\S*\s+(ب|بال)?صوت|تفريغ\s+(ال)?(صوت|تسجيل)|(يلقط|يسمع)\S*\s+(ال)?(كلام|صوت)|speech.to.text"
    );
    if voice.is(plain) { "whisper transcribe transcription speech recognition" } else { "" }
}
/// Did he write its name, or almost: «whisper», «python testing»?
fn named_in(typed: &str, en: &str) -> bool {
    let n = split(en);
    match n.as_slice() {
        [] => false,
        [one] => len(one) > 3 && !PLAIN.contains(one.as_str()) && typed.contains(&format!(" {one} ")),
        many => typed.contains(&format!(" {} ", many.join(" "))),
    }
}
fn same(x: &str) -> String {
    x.chars()
        .map(|c| match c {
            'أ' | 'إ' | 'آ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            c => c,
        })
        .collect()
}
/// Each word is met from its beginning, with or without «ال» and the letters that stick to it.
fn asked(ask: &str) -> Option<Pattern> {
    const START: &str = r"(?<![\p{L}\p{N}])(?:[وفبلك]{0,2}ال|لل|[وفبلك]{0,2})";
    if ask.is_empty() {
        return None;
    }
    let body = same(&format!("(?:{ask})")).replace(".*", &format!(".*{START}"));
    Pattern::with_flags(&format!("{START}{body}"), "iu").ok()
}
/// The service a skill cannot do without, by the key it asks for, or nothing. A skill about safety names many keys as examples and needs none of them.
pub fn paid_by(text: &str, about: &str) -> String {
    let all: Vec<&str> =
        re!(r"\b[A-Z][A-Z0-9]*_(API_)?(KEY|TOKEN|SECRET)\b").find_iter(text).map(|m| &text[m.range()]).collect();
    if all.len() < 2 {
        return String::new();
    }
    let anyones = re!(
        "^(YOUR|MY|SECRET|ACCESS|CSRF|XSRF|SESSION|JWT|PRIVATE|PUBLIC|AUTH|REFRESH|API|APP|WEBHOOK|DB|DATABASE|ADMIN|BOT|COOKIE|ENCRYPTION|SIGNING|HMAC|MASTER|BEARER|TEST|CLIENT|USER|INVALID|FOREIGN|PRIMARY|PARTITION|SORT|CACHE|STORAGE|SERVICE|DEV|PROD|OAUTH|ID|MAX|HOST|OLD|NEW|RESET|INTERNAL|DEPLOY|NEXT|CRON|NPM|GITHUB|GH|EXAMPLE)_"
    );
    let mut n: IndexMap<String, usize> = IndexMap::new();
    for k in all.iter().filter(|k| !anyones.is(k)) {
        *n.entry(k.split('_').next().unwrap_or("").to_lowercase()).or_default() += 1;
    }
    let mut most = (String::new(), 0);
    for (f, times) in n {
        if times > most.1 {
            most = (f, times);
        }
    }
    let (firm, times) = most;
    let needs = times > 0 && (about.contains(&firm) || (times > 1 && times as f64 / all.len() as f64 >= 0.5));
    if needs { firm } else { String::new() }
}
/// Which part of the ready page a collection is shown in, by its name and by what most of its skills are for.
pub fn group_of(p: &Pack) -> &'static str {
    if p.mine {
        return "من عندنا";
    }
    let mut n: IndexMap<&str, usize> = IndexMap::new();
    for s in &p.skills {
        *n.entry(&s.area).or_default() += 1;
    }
    let mut l: Vec<_> = n.into_iter().collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.1));
    let main = l.first().map_or("code", |x| x.0);
    let groups = [
        ("الأمان", re!("أمان|أمن|ثغر|OWASP")),
        ("الاختبار والجودة", re!("اختبار|QA|جودة|الجودة|مراجعة الكود|مراجعة كود|تتبع الأخطاء")),
        ("الألعاب والمجسمات", re!("لعاب|FiveM|روبلوكس|بلندر|Unity|Unreal|Godot|يونتي|ثلاثي", "i")),
        (
            "قواعد البيانات والسحابة",
            re!(
                "قواعد بيانات|قواعد البيانات|بيانات|سحاب|Docker|Terraform|Cloudflare|Azure|AWS|DevOps|Grafana|Datadog|Elastic|Redis|Mongo|ClickHouse|Qdrant|Telemetry|Prisma|Firebase|Convex|النشر|البنية التحتية|Kubernetes",
                "i"
            ),
        ),
    ];
    if ["code", "design"].contains(&main)
        && let Some(g) = groups.iter().find(|g| g.1.is(&p.title))
    {
        return g.0;
    }
    match main {
        "design" => "التصميم والفيديو",
        "marketing" => "التسويق",
        "management" | "legal" => "الأعمال والإدارة",
        "research" => "البحث والتعلم",
        _ => "البرمجة",
    }
}

// ---- the shelf itself ----
/// The words one skill is known by.
struct Seen {
    name: Bag,
    about: HashSet<String>,
    /// Its name and all that is said about it, for looking it up by what a work needs.
    all: HashSet<String>,
    asks: Option<Pattern>,
    /// For looking it up by what the owner types.
    title: HashSet<String>,
    text: String,
}
/// How near a skill is, and which words brought it.
struct Hit<'a> {
    s: &'a Ready,
    near: f64,
    words: Vec<(String, f64)>,
}
type Told = Result<(), String>;
const NOT_HERE: &str = "هذه المهارة غير موجودة.";
const NO_PACK: &str = "هذه المجموعة غير موجودة.";

/// In how many skills each word is, and for how many skills that was counted.
type Rarity = Option<(usize, Arc<HashMap<String, usize>>)>;
/// The texts of one collection.
type Texts = Arc<HashMap<String, String>>;
#[derive(Default)]
pub struct Shelf {
    /// Where the texts of his own collections are.
    dir: PathBuf,
    /// The collections that came with the app. They are read from there; only what he changed about them is saved.
    seed: Option<Files>,
    pub packs: Vec<Pack>,
    gone: Vec<String>,
    pub job: Option<Job>,
    open: Mutex<IndexMap<String, Texts>>,
    seen: Mutex<HashMap<String, Arc<Seen>>>,
    rarity: Mutex<Rarity>,
}
fn slug_of(key: &str) -> String {
    re!("[^a-z0-9]+").swap(key, "-")
}
impl Shelf {
    /// `saved`: what `to_save` gave, or nothing.
    pub fn new(dir: PathBuf, seed: Option<Files>, saved: &Value) -> Shelf {
        let read = |k: &str| saved[k].clone();
        let mut packs: Vec<Pack> = serde_json::from_value(read("packs")).unwrap_or_default();
        let gone: Vec<String> = serde_json::from_value(read("gone")).unwrap_or_default();
        let mark: HashMap<String, Mark> = serde_json::from_value(read("mark")).unwrap_or_default();
        let index = seed.as_ref().and_then(|s| s.read("index.json"));
        for mut p in index.and_then(|t| serde_json::from_slice::<Vec<Pack>>(&t).ok()).unwrap_or_default() {
            if gone.contains(&p.key) || packs.iter().any(|x| x.key == p.key) {
                continue;
            }
            p.seed = true;
            for s in &mut p.skills {
                let m = mark.get(&s.id);
                s.on = !m.is_some_and(|m| m.off);
                s.uses = m.map(|m| m.uses.clone()).unwrap_or_default();
            }
            packs.push(p);
        }
        Shelf { dir, seed, packs, gone, ..Default::default() }
    }
    pub fn seed(&self) -> Option<&Files> {
        self.seed.as_ref()
    }
    pub fn to_save(&self) -> Value {
        let (seed, own): (Vec<&Pack>, Vec<&Pack>) = self.packs.iter().partition(|p| p.seed);
        let changed = seed.iter().flat_map(|p| &p.skills).filter(|s| !s.on || !s.uses.is_empty());
        let mark: IndexMap<&String, Mark> =
            changed.map(|s| (&s.id, Mark { off: !s.on, uses: s.uses.clone(), ..Default::default() })).collect();
        json!({ "packs": own, "gone": self.gone, "mark": mark })
    }
    pub fn all(&self) -> impl Iterator<Item = &Ready> {
        self.packs.iter().flat_map(|p| &p.skills)
    }
    pub fn get(&self, id: &str) -> Option<&Ready> {
        self.all().find(|s| s.id == id)
    }
    fn get_mut(&mut self, id: &str) -> Option<&mut Ready> {
        self.packs.iter_mut().flat_map(|p| &mut p.skills).find(|s| s.id == id)
    }
    pub fn file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.md"))
    }
    /// The texts of a collection that came with the app, kept open once read.
    fn texts(&self, p: &Pack) -> Option<Arc<HashMap<String, String>>> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(b) = open.get(&p.key) {
            return Some(b.clone());
        }
        let bytes = self.seed.as_ref()?.read(&format!("{}.json.gz", slug_of(&p.key)))?;
        let mut t = String::new();
        flate2::read::GzDecoder::new(&bytes[..]).read_to_string(&mut t).ok()?;
        let all: Arc<HashMap<String, String>> = Arc::new(serde_json::from_str(&t).ok()?);
        open.insert(p.key.clone(), all.clone());
        if open.len() > 4 {
            open.shift_remove_index(0);
        }
        Some(all)
    }
    pub fn text(&self, id: &str) -> Option<String> {
        let p = self.packs.iter().find(|p| p.skills.iter().any(|s| s.id == id))?;
        if p.seed { self.texts(p)?.get(id).cloned() } else { std::fs::read_to_string(self.file(id)).ok() }
    }
    /// A collection as it was just read. What he switched off stays off.
    pub fn take_in(&mut self, mut p: Pack) {
        self.gone.retain(|k| *k != p.key);
        self.forget_words();
        match self.packs.iter_mut().find(|x| x.key == p.key) {
            Some(old) => {
                for s in &mut p.skills {
                    if let Some(was) = old.skills.iter().find(|x| x.slug == s.slug) {
                        (s.on, s.uses) = (was.on, was.uses.clone());
                    }
                }
                *old = p;
            }
            None => self.packs.push(p),
        }
    }
    fn forget_words(&mut self) {
        self.seen = Mutex::default();
        self.rarity = Mutex::default();
    }
    pub fn set(&mut self, id: &str, on: bool) -> Told {
        self.get_mut(id).ok_or(NOT_HERE)?.on = on;
        Ok(())
    }
    pub fn set_pack(&mut self, key: &str, on: bool) -> Told {
        let p = self.packs.iter_mut().find(|p| p.key == key).ok_or(NO_PACK)?;
        p.skills.iter_mut().for_each(|s| s.on = on);
        Ok(())
    }
    pub fn drop_pack(&mut self, key: &str) -> Told {
        let at = self.packs.iter().position(|p| p.key == key).ok_or(NO_PACK)?;
        let p = self.packs.remove(at);
        for s in p.skills.iter().filter(|_| !p.seed) {
            let _ = std::fs::remove_file(self.file(&s.id));
        }
        if !self.gone.iter().any(|k| k == key) {
            self.gone.push(key.into());
        }
        if self.job.as_ref().is_some_and(|j| j.repo.to_lowercase() == key && j.status != "running") {
            self.job = None;
        }
        self.forget_words();
        Ok(())
    }
    fn seen_of(&self, s: &Ready) -> Arc<Seen> {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(x) = seen.get(&s.id) {
            return x.clone();
        }
        let stems = |t: &str| split(t).iter().map(|w| stem(w)).collect::<Vec<_>>();
        let (name, when, own): (Bag, _, _) = (stems(&s.en).into_iter().collect(), split(&s.when), stems(&s.words));
        let said = when.iter().filter(|x| latin(x)).map(|x| stem(x));
        let all = name.iter().cloned().chain(said).chain(own.iter().cloned()).collect();
        let about = when.iter().map(|x| stem(x)).chain(own).collect();
        let title = split(&s.name).iter().map(|w| stem(w)).chain(name.iter().cloned()).collect();
        let text = plain(&[&s.name, &s.en, &s.when, &s.words].map(String::as_str).join(" "));
        let asks = asked(&s.ask);
        let x = Arc::new(Seen { name, about, all, asks, title, text });
        seen.insert(s.id.clone(), x.clone());
        x
    }
    /// The closest ready skills to a request. A collection about one subject is offered only when the request is about that subject.
    pub fn menu(&self, text: &str, n: usize) -> Vec<Card> {
        let by_name = re!(r"مهارة\s*«([^»\n]{2,90})»");
        let names = by_name.find_iter(text).filter_map(|m| m.group(1)).map(|r| split(&text[r]).join(" "));
        let picked: Vec<String> = names.collect();
        let mut sure: Vec<&Ready> = vec![];
        if !picked.is_empty() {
            for s in self.all().filter(|s| s.on && picked.contains(&split(&s.en).join(" "))) {
                if !sure.iter().any(|x| x.slug == s.slug) {
                    sure.push(s);
                }
            }
        }
        if !sure.is_empty() {
            let rest = self.menu(&by_name.swap(text, " "), n);
            let rest = rest.into_iter().filter(|m| !sure.iter().any(|s| s.id == m.id));
            return sure.iter().map(|s| offered(s, 20.0)).chain(rest).take(n.max(sure.len())).collect();
        }
        let (mut w, plain) = (meant(text), plain(text));
        let own = split(text);
        let typed = format!(" {} ", own.iter().filter(|x| latin(x)).map(String::as_str).collect::<Vec<_>>().join(" "));
        let called = called(&plain);
        w.extend(called.split(' ').filter(|x| !x.is_empty()).map(stem));
        let mine: HashSet<&str> = own.iter().filter(|x| len(x) > 2).map(|x| bare(x)).collect();
        if w.is_empty() && mine.is_empty() {
            return vec![];
        }
        let asks = same(&plain);
        let mut found: Vec<Hit> = vec![];
        for p in &self.packs {
            let k = known(&p.key);
            let fits = k.suits(&[text, &plain]) || (!called.is_empty() && k.suits(&[called]));
            for s in p.skills.iter().filter(|s| s.on) {
                if !(fits || named_in(&typed, &s.en) || (!called.is_empty() && called.split(' ').any(|x| x == s.en))) {
                    continue;
                }
                let hit = self.near(s, k.minor, &w, &mine, &typed, &asks);
                if hit.near >= 1.0 {
                    found.push(hit);
                }
            }
        }
        found.sort_by(|a, b| b.near.total_cmp(&a.near));
        let mut slugs = HashSet::new();
        found.retain(|h| slugs.insert(h.s.slug.as_str()));
        let shown = |h: &Hit| offered(h.s, if h.near >= 3.0 { h.near } else { h.near.min(1.9) });
        self.spread(found, n).iter().map(shown).collect()
    }
    fn near<'a>(&self, s: &'a Ready, minor: bool, w: &Bag, mine: &HashSet<&str>, typed: &str, asks: &str) -> Hit<'a> {
        let x = self.seen_of(s);
        if let Some(r) = x.asks.as_ref().filter(|_| !s.words.is_empty()) {
            return Hit { s, near: if r.is(asks) { 9.0 } else { 0.0 }, words: vec![] };
        }
        let (mut near, mut words) = (0.0, vec![]);
        for t in w {
            let small = SMALL.contains(t.as_str());
            let k = match () {
                () if x.name.contains(t) => {
                    if small {
                        1.0
                    } else {
                        2.0
                    }
                }
                () if x.about.contains(t) && !small => 0.5,
                () => continue,
            };
            near += k;
            words.push((t.clone(), k));
        }
        near += split(&s.name).iter().filter(|t| arabic(t) && mine.contains(bare(t))).count() as f64;
        if x.name.iter().any(|t| BRANDS.contains(t) && !w.contains(t)) {
            near /= 4.0;
        }
        let (size, less) = (x.name.len() as f64, if minor { 0.2 } else { 0.0 });
        if named_in(typed, &s.en) {
            return Hit { s, near: 20.0 - size / 100.0 - less, words };
        }
        if typed.len() > 2 || w.contains("whisper") {
            let by_name = |t: &&String| {
                len(t) > 4
                    && !SMALL.contains(t.as_str())
                    && !PLAIN.contains(t.as_str())
                    && (typed.contains(&format!(" {t} ")) || (*t == "whisper" && w.contains(*t)))
            };
            near += 3.0 * x.name.iter().filter(by_name).count() as f64;
        }
        // the ones that were named by hand come first among equals
        let more = if near == 0.0 { 0.0 } else { (if s.name != s.en { 0.3 } else { 0.0 }) - less };
        Hit { s, near: near / (1.0 + size / 12.0) + more, words }
    }
    /// Every side of the request gets its skills: once a word has brought some, the next ones it brings count for less.
    /// A word few skills are named by says more than «ui».
    fn spread<'a>(&self, found: Vec<Hit<'a>>, n: usize) -> Vec<Hit<'a>> {
        if found.len() <= n {
            return found;
        }
        let many = self.all().count() > 500;
        let mut named: HashMap<String, usize> = HashMap::new();
        for h in &found {
            for t in &self.seen_of(h.s).name {
                *named.entry(t.clone()).or_default() += 1;
            }
        }
        let rare = |t: &str| if many && named.get(t).is_some_and(|n| *n <= 12) { 1.6 } else { 1.0 };
        let mut left: Vec<(f64, Hit)> =
            found.into_iter().map(|h| (h.near - h.words.iter().map(|x| x.1).sum::<f64>(), h)).collect();
        let (mut used, mut out): (HashMap<String, usize>, Vec<Hit>) = (HashMap::new(), vec![]);
        while out.len() < n && !left.is_empty() {
            let (mut best, mut top) = (0, f64::NEG_INFINITY);
            for (i, (rest, h)) in left.iter().enumerate() {
                let worth =
                    |(t, v): &(String, f64)| v * rare(t) / (1.0 + 0.7 * used.get(t).copied().unwrap_or(0) as f64);
                let k = if h.near >= 15.0 { h.near * 9.0 } else { rest + h.words.iter().map(worth).sum::<f64>() };
                if k > top {
                    (top, best) = (k, i);
                }
            }
            let h = left.remove(best).1;
            for (t, _) in h.words.iter().filter(|x| x.1 > 0.5) {
                *used.entry(t.clone()).or_default() += 1;
            }
            out.push(h);
        }
        out
    }
    /// What a member says the work needs, each in a few English words, looked for in the whole shelf. A word few skills carry decides more than a common one.
    /// His words come from understanding the request, so this finds what the words of the request itself do not lead to. Each comes with the need it answers.
    pub fn seek(&self, needs: &[String], text: &str, each: usize) -> Vec<(Card, String)> {
        let total = self.all().count();
        let counts = {
            let mut r = self.rarity.lock().unwrap_or_else(PoisonError::into_inner);
            match &*r {
                Some((of, n)) if *of == total => n.clone(),
                _ => {
                    let mut n: HashMap<String, usize> = HashMap::new();
                    for s in self.all() {
                        for t in &self.seen_of(s).all {
                            *n.entry(t.clone()).or_default() += 1;
                        }
                    }
                    let n = Arc::new(n);
                    *r = Some((total, n.clone()));
                    n
                }
            }
        };
        let rare = |t: &str| (1.0 + total as f64 / (1 + counts.get(t).copied().unwrap_or(0)) as f64).ln();
        let ask = plain(text);
        let mut best: Vec<(&Ready, f64, &String)> = vec![];
        for need in needs.iter().take(MAX_NEEDS) {
            let w: Bag =
                split(need).iter().filter(|x| latin(x) && !FILL.contains(x.as_str())).map(|x| stem(x)).collect();
            if w.is_empty() {
                continue;
            }
            let most: f64 = w.iter().map(|x| rare(x)).sum();
            let mut hits: Vec<(&Ready, f64)> = vec![];
            for p in &self.packs {
                let k = known(&p.key);
                if !k.suits(&[text, &ask, need]) {
                    continue;
                }
                for s in p.skills.iter().filter(|s| s.on) {
                    let x = self.seen_of(s);
                    let (mut got, mut named) = (0.0, 0);
                    for t in &w {
                        if x.name.contains(t) {
                            got += rare(t);
                            named += 1;
                        } else if x.all.contains(t) {
                            got += rare(t) * 0.55;
                        }
                    }
                    if named == 0 && got < most * 0.5 {
                        continue;
                    }
                    let extra = |on: bool, n: f64| if on { n } else { 0.0 };
                    let mut near = got / most - 0.02 * (x.name.len() as f64 - named as f64).max(0.0)
                        + extra(s.name != s.en, 0.06)
                        + extra(!s.words.is_empty(), 0.08)
                        - extra(k.minor, 0.03);
                    let own = split(&s.name).iter().map(|t| stem(t)).collect::<Vec<_>>();
                    if x.name.iter().chain(&own).any(|t| BRANDS.contains(t) && !w.contains(t)) {
                        near /= 3.0;
                    }
                    if near >= 0.5 - 1e-9 {
                        hits.push((s, near));
                    }
                }
            }
            // as near as makes no difference is equally near, and then the order of the shelf decides
            hits.sort_by_key(|h| std::cmp::Reverse((h.1 * 1e9).round() as i64));
            for (n, (s, near)) in hits.into_iter().enumerate() {
                if n >= each {
                    break;
                }
                if !best.iter().any(|b| b.0.slug == s.slug) {
                    best.push((s, near, need));
                }
            }
        }
        best.sort_by(|a, b| b.1.total_cmp(&a.1));
        best.into_iter().map(|(s, near, need)| (offered(s, 3.0 + near), need.clone())).collect()
    }
    /// What the app itself can tell about one skill for one project, before a member reads it: None, or why it stays out. `have`: name, English name, slug and use of the ones already taken.
    pub fn unfit(&self, id: &str, text: &str, have: &[Taken]) -> Option<String> {
        let Some(s) = self.get(id).filter(|s| s.on) else { return Some("مقفلة عندك".into()) };
        let Some(t) = self.text(id).filter(|t| len(t) >= 300) else {
            return Some("نصها ناقص أو ما ينقرأ".into());
        };
        let (ask, about) = (plain(text), format!("{} {}", s.en, s.when));
        if hidden(&t) || turns(&t) {
            return Some("فيها عبارات تشبه محاولة التلاعب بالأعضاء".into());
        }
        let others = [
            (
                re!(r"\b(ios|ipados|macos|swift|swiftui|xcode|apple)\b", "i"),
                re!(
                    r"ايفون|ايباد|موبايل|جوال|\bmobile\b|(^|\s)(ابل|ماك)(\s|$)|\b(ios|iphone|ipad|macos|mac|swift|swiftui|xcode|apple)\b"
                ),
                "أجهزة أبل",
            ),
            (
                re!(r"\b(android|jetpack compose|kotlin)\b", "i"),
                re!(r"اندرويد|جوال|موبايل|\b(android|kotlin|mobile)\b"),
                "أندرويد",
            ),
        ];
        if let Some(o) = others.iter().find(|(is, wants, _)| is.is(&about) && !wants.is(&ask)) {
            return Some(format!("تخص {}، وما ذكرتها في مشروعك", o.2));
        }
        let firm = paid_by(&t, &format!("{} {} {}", s.en, s.name, s.when).to_lowercase());
        if !firm.is_empty() && !ask.contains(&firm) {
            return Some("تعتمد على خدمة تحتاج مفتاحاً أو اشتراكاً".into());
        }
        let bag = |x: &str, least: usize| -> HashSet<String> {
            split(x).iter().filter(|k| len(k) > least && !SMALL.contains(k.as_str())).map(|k| stem(k)).collect()
        };
        let near = |a: HashSet<String>, b: HashSet<String>| {
            let least = a.len().min(b.len());
            if least == 0 { 0.0 } else { a.intersection(&b).count() as f64 / least as f64 }
        };
        let twin = have.iter().find(|h| {
            h.slug == s.slug
                || (near(bag(&s.en, 2), bag(if h.en.is_empty() { &h.name } else { &h.en }, 2)) > 0.5
                    && near(bag(&s.when, 3), bag(&h.when, 3)) > 0.4)
        });
        twin.map(|h| format!("تكرر مهارة «{}»", h.name))
    }
    /// As a task gets it: its text, cut at the end of a line when it is long.
    pub fn guide(&self, id: &str) -> String {
        let all = self.text(id).unwrap_or_default();
        if len(&all) <= MAX_GUIDE {
            return all;
        }
        let cut = head(&all, MAX_GUIDE + 1);
        format!("{}\n[…]", cut.rfind('\n').map_or(head(&all, len(&all) - 1), |at| &cut[..at]))
    }
    pub fn card(&self, s: &Ready) -> Card {
        offered(s, 0.0)
    }
    pub fn used(&mut self, id: &str, u: ReadyUse) {
        if let Some(s) = self.get_mut(id) {
            s.uses.retain(|x| x.task != u.task);
            s.uses.push(u);
            s.uses.drain(..s.uses.len().saturating_sub(30));
        }
    }
    /// The collections without their lists: there may be thousands.
    pub fn view(&self) -> Value {
        let one = |p: &Pack| {
            let mut why: IndexMap<&str, Vec<&str>> = IndexMap::new();
            for x in &p.held {
                why.entry(&x.why).or_default().push(&x.name);
            }
            let why: Vec<Value> =
                why.into_iter().map(|(w, l)| json!([w, l.len(), l.iter().take(12).collect::<Vec<_>>()])).collect();
            json!({ "key": p.key, "repo": p.repo, "title": p.title, "group": group_of(p), "at": p.at, "seed": p.seed, "mine": p.mine,
                "n": p.skills.len(), "on": p.skills.iter().filter(|s| s.on).count(), "held": p.held.len(), "why": why })
        };
        json!({ "job": self.job, "packs": self.packs.iter().map(one).collect::<Vec<_>>() })
    }
    pub fn list(&self, key: &str) -> Vec<Value> {
        self.packs.iter().find(|p| p.key == key).map_or(vec![], |p| p.skills.iter().map(short_of).collect())
    }
    /// What he types, in Arabic or English: how many there are, and the closest.
    pub fn find(&self, text: &str) -> (usize, Vec<Value>) {
        let text = re!(r"كيو\s*[اإأ]ي").swap(text, "qa");
        let (q, w, asks) = (split(&text), meant(&text), same(&plain(&text)));
        if q.is_empty() {
            return (0, vec![]);
        }
        let mut l: Vec<(&Ready, f64)> = vec![];
        for s in self.all() {
            let known = self.seen_of(s);
            let mut k = if q.iter().all(|x| known.text.contains(x.as_str())) { 3.0 } else { 0.0 };
            k += 2.0 * w.iter().filter(|x| known.title.contains(*x)).count() as f64;
            if known.asks.as_ref().is_some_and(|r| r.is(&asks)) {
                k += 6.0;
            }
            if k > 0.0 {
                l.push((s, k + if s.name != s.en { 0.5 } else { 0.0 }));
            }
        }
        l.sort_by(|a, b| b.1.total_cmp(&a.1));
        (l.len(), l.iter().take(40).map(|x| short_of(x.0)).collect())
    }
    pub fn one(&self, id: &str) -> Option<Value> {
        let p = self.packs.iter().find(|p| p.skills.iter().any(|s| s.id == id))?;
        let s = self.get(id)?;
        let text = self.text(id).unwrap_or_default();
        let mut v = serde_json::to_value(s).ok()?;
        v["area"] = crate::skills::areas().get(&s.area).cloned().unwrap_or_default().into();
        (v["pack"], v["repo"], v["mine"]) = (json!(p.title), json!(p.repo), json!(p.mine));
        (v["long"], v["text"]) = (json!(len(&text) > MAX_GUIDE), json!(text));
        Some(v)
    }
}
/// A skill a task has already.
#[derive(Debug, Clone, Default)]
pub struct Taken {
    pub name: String,
    pub en: String,
    pub slug: String,
    pub when: String,
}
fn short_of(s: &Ready) -> Value {
    json!({ "id": s.id, "name": s.name, "en": s.en, "when": brief(&s.when, 200), "on": s.on })
}
fn offered(s: &Ready, near: f64) -> Card {
    Card {
        id: s.id.clone(),
        v: 1,
        name: s.name.clone(),
        area: s.area.clone(),
        when: brief(&s.when, 260),
        from: "ready".into(),
        near,
        ..Default::default()
    }
}
/// A folder of translations: the original of the same skill is taken before it.
pub fn translated(path: &str) -> bool {
    re!(r"(^|\/)([a-z]{2}-[A-Z]{2}|zh|zh-cn|ja|ko|es|fr|de|pt|ru|tr|vi|i18n|locales?|translations?)\/").is(path)
}
/// A name as part of a file name.
pub fn slug(s: &str) -> String {
    head(&re!("[^a-z0-9-]+").swap(&s.to_lowercase(), "-"), 90).to_string()
}
pub fn pack_slug(key: &str) -> String {
    slug_of(key)
}
/// White space around a name counts for nothing.
pub fn blank(s: &str) -> bool {
    s.chars().all(space)
}
