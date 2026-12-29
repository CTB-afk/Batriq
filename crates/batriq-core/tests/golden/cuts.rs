/// What the members are told since the first version was recorded: where it begins, where it ends, and whether the end is part of it.
const SINCE: [(&str, &str, bool); 9] = [
    // what the app cannot write
    ("لا يكتب التطبيق ملفاً يبدأ بنقطة", "إن لم يكن للمشروع هيكل قائم", false),
    // what a picture was drawn from, which its reviewer now has
    ("\nوهذا ما بُنيت عليه", "\n\nاحكم على كل شرط وحده", false),
    // whoever writes a file is not asked to run it
    ("لا يُطلب منك تشغيل الملف", "ليبني عليه من بعدك. ", true),
    // what is there already is asked of the app
    ("ومحتوى ملف موجود في المشروع", "في دورك التالي. ", true),
    // the plan names the skill a piece needs
    ("\"expert\":\"لملف", "فاتركه فارغاً\",", true),
    // what only he can decide is not repaired
    ("أصلح الناقص من مكانه: صورة", "ولا تفتح له هدفاً.\n", true),
    // everybody begins from a short agreement
    (" وإن كان المشروع من ملفات كود كثيرة", "أثقل الملفات بينهم بالتساوي.", true),
    // pictures are counted by themselves
    (" الصور لا تُحسب من حد الأهداف", "ولا تكتفِ ببعضها.", true),
    // no code is changed for a picture that is not there
    (" الصور الناقصة تُطلب بأهداف image", "تعديل خادم أو صفحة.", true),
];
/// The same words without that.
pub fn before(mut text: String) -> String {
    for (from, to, whole) in SINCE {
        if let (Some(a), Some(b)) = (text.find(from), text.find(to))
            && a < b
        {
            text = format!("{}{}", &text[..a], &text[b + if whole { to.len() } else { 0 }..]);
        }
    }
    text
}
