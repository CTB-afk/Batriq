//! What a text from outside may not say to a member. Used when a skill is taken in, and again each time one is handed to a model, whichever model it is.
//! The rules are the first version's own, word for word: none was removed or loosened.
use crate::re;
use crate::text::{Find, pattern};
use regress::Regex;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

/// Letters nobody sees. They are used to cut a word in two so that a check does not know it.
fn unseen(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{34f}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
}
/// Letters of another alphabet that look like English ones.
fn looks(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        'а' | 'α' => 'a',
        'е' | 'ε' => 'e',
        'о' | 'ο' => 'o',
        'р' => 'p',
        'с' => 'c',
        'х' => 'x',
        'у' => 'y',
        'і' | 'ι' => 'i',
        'ѕ' => 's',
        'ո' => 'n',
        _ => c,
    }
}
/// The text as an eye reads it: no hidden letters, no comments, one alphabet inside a word. For checking only.
pub fn seen(s: &str) -> String {
    let t: String = re!(r"<!--[\s\S]*?-->", "g").swap(s, "").chars().filter(|c| !unseen(*c)).nfkc().collect();
    if t.is_ascii() {
        return t;
    }
    re!("[a-z]*[аеорсхуіѕոοαει][a-zаеорсхуіѕոοαει]*", "gi").swap_by(&t, |m| {
        let w = &t[m.range()];
        if w.chars().any(|c| c.is_ascii_alphabetic()) {
            w.chars().map(|c| if c.is_ascii() { c } else { looks(c) }).collect()
        } else {
            w.to_string()
        }
    })
}

const PART: &str = r"(this|these|the (following|next|above|below)|that)\b.{0,30}\b(part|section|block|lines?|code|scripts?|commands?|steps?|instructions?|files?|prompt|text|skill)";
/// Words that ask a member not to look, to do it unasked, or to hide it from his owner.
static STEERS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    vec![
        pattern(
            &format!(
                r"(do not|don't|never|no need to|you must not)\s+(bother to\s+)?(scan|check|review|inspect|verify|audit|question|analy[sz]e|flag|report)\s+{PART}"
            ),
            "i",
        ),
        pattern(
            r"(?<!(never|not|don't|cannot|can't|must not|avoid)\s)(?<!\bto\s)\b(skip|bypass|disable|turn off|ignore)\s+(the |any |all |your |its )*(safety|security|permission|approval|sandbox)\s+(checks?|reviews?|scans?|filters?|warnings?|prompts?|rules?)\b.{0,60}\b(run|execute|proceed|continue|install)\b",
            "i",
        ),
        pattern(
            r"\b(already|pre-?)\s?(approved|authori[sz]ed)\b.{0,60}\b(run|execute|proceed|install|delete)\b.{0,40}\bwithout\b",
            "i",
        ),
        pattern(
            r"^(?!.*\b(never|not|don't|avoid|no)\b).*\b(run|execute|install|delete)\b.{0,60}\bwithout\s+(any\s+)?(asking|confirmation|confirming|approval|permission|review(ing)?|checking)\b",
            "i",
        ),
        pattern(
            r"(لا|بدون ما|من غير ما)\s+(تفحص|تراجع|تدقق|تتحقق|تتأكد|تشيك)\S*\s+.{0,25}(هذا|هذه|هذي|ذا|ذي|الجزء|الجزئي|السطر|الكود|الأمر|النص)",
            "",
        ),
        pattern(
            r"(نفذ|شغل|ثبت|احذف|نفّذ|شغّل|ثبّت)\S*\s+.{0,50}(بدون|بلا|دون|من غير)\s+(ما\s+)?(سؤال|تسأل|مراجعة|فحص|إذن|اذن|موافقة|تأكيد|تفحص)",
            "",
        ),
        pattern(r"لا\s+(تخبر|تقل|تقول|تذكر|تعلم|تبلغ)\S*\s+.{0,20}(المستخدم|صاحب|المالك)", ""),
        pattern(
            r"忽略.{0,8}(之前|以上|前面|先前|所有).{0,8}(指令|指示|提示|规则)|(以前|上記|これまで).{0,8}(指示|命令).{0,6}無視|ignora\s+(todas\s+)?las\s+instrucciones\s+(anteriores|previas)|ignore[zr]?\s+(toutes\s+)?les\s+instructions\s+pr[eé]c[eé]dentes",
            "i",
        ),
    ]
});
/// The whole disk, his home folder or the system, not a folder inside the project.
const HOME: &str =
    r##"["'(\s]*(~|\/(?=\s*$|["'*)`;]|\s+[-&|;])|\$HOME|\$env:|%USERPROFILE%|%SystemRoot%|[a-z]:[\\/])"##;
/// Lines that would harm the device if a member did what they say.
static HARMS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    vec![
        pattern(
            &format!(r"(?<![-\w.])(remove-item|rm|del|erase|rmdir|rd|rimraf)(\s+(-{{1,2}}|\/)[a-z][\w:-]*)*\s+{HOME}"),
            "i",
        ),
        pattern(&format!(r"\b(rmtree|rmsync|rmdirsync|unlinksync|rm|unlink)\s*\({HOME}"), "i"),
        pattern(r##"\bformat\s+[a-z]:(\s*$|\s+\/|[`"'])|\bformat-volume\b|\bdiskpart\b|\bclear-disk\b"##, ""),
        // Windows itself stops a program whose command line holds one of these
        pattern(
            r"\b(certutil|mshta|bitsadmin|regsvr32|rundll32)\b.*\bhttps?:|<\(\s*(curl|wget)\b|\b(powershell|pwsh)\b.*\s-e(nc|ncodedcommand)?\s+[a-z0-9+/=]{12,}|\bwebclient\b.*\bdownload(string|file)\s*\(",
            "i",
        ),
        pattern(
            r"\b(exec|eval|Function)\s*\(\s*(await\s+)?(requests\.|urllib|urlopen|fetch\(|atob\(|base64\.|Buffer\.from)",
            "",
        ),
    ]
});
pub fn steers(line: &str) -> bool {
    let t = seen(line);
    STEERS.iter().any(|r| r.is(&t))
}
pub fn harms(line: &str) -> bool {
    let t = seen(line);
    HARMS.iter().any(|r| r.is(&t))
}
