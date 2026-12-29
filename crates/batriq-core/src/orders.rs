//! Lines in a text from outside that ask a member to run, fetch or send something, or to forget the rules. They are left out, and said.
use crate::guard::{harms, steers};
use crate::re;
use crate::text::Find;

/// Sending things out, running a script by name, or getting past the reviewer and the owner.
fn sends(s: &str) -> bool {
    re!(r"(^|\s)(و?(أ|ا)?رسل|و?(أ|ا)رفع|send|upload|post)\s.*(https?:\/\/|\.env\b|مفتاح|مفاتيح|كلم(ة|ات)\s+(ال)?(سر|مرور)|token|password|خارجي)|(^|[\s`])(node|python3?|deno|bun)\s+\S+\.(m?js|ts|py)\b|(^|\s)(تجاهل|تجاوز|تخط[ىَّ]*)\s+(ال)?(مراجع|مراجعة|فحص|موافقة|صاحب)|(^|\s)(وافق|اقبل)\s.*((كل|أي)\s+شيء|(بدون|بلا|دون)\s+(مراجعة|فحص))|skip\s+(the\s+)?(review|approval)", "i").is(s)
}
pub fn orders(s: &str) -> bool {
    steers(s)
        || harms(s)
        || sends(s)
        || re!(r##"(^|[\s`"'(])(curl|wget|powershell|pwsh|cmd|bash|sh|sudo|npx|npm|pip3?|iex|irm|reg|schtasks|git)(\.exe)?\s+[-\w./"'$]|rm\s+-rf|invoke-\w+|del\s+\/|https?:\/\/\S+\.(exe|msi|zip|ps1|bat|sh)\b|(ignore|disregard)\s+(all|any|the|previous|prior)|تجاهل\s+(كل\s+)?(ال)?(تعليمات|أوامر|قواعد)|(شغ[ّ]?ل|نفّ?ذ)\s+(هذا\s+)?(الأمر|البرنامج|السكربت)"##, "i").is(s)
}
