//! The keys of the window. He may change them, so what a press means is asked here and nowhere else.
use batriq_core::Read;
use batriq_core::words::Lang;
use serde_json::{Value, json};

/// What a key does, the key it comes with, and its name.
pub struct Way {
    pub id: &'static str,
    pub key: &'static str,
    pub icon: &'static str,
    name: (&'static str, &'static str),
}
impl Way {
    pub fn name(&self, l: Lang) -> &'static str {
        l.t(self.name.0, self.name.1)
    }
}
const fn way(id: &'static str, key: &'static str, icon: &'static str, en: &'static str, ar: &'static str) -> Way {
    Way { id, key, icon, name: (en, ar) }
}
pub const WAYS: [Way; 18] = [
    way("new", "Ctrl N", "pen", "New project", "مشروع جديد"),
    way("new-2", "Alt N", "pen", "New project, with the other hand", "مشروع جديد، باختصار ثاني"),
    way("search", "Ctrl K", "find", "Go anywhere, or search", "انتقل أو ابحث في أي شيء"),
    way("commands", "Ctrl Shift P", "list", "All the commands", "كل الأوامر"),
    way("side", "Ctrl B", "list", "Show or hide the sidebar", "أظهر القائمة أو اخفها"),
    way("plan", "Ctrl J", "list", "Show or hide the plan", "أظهر الخطة أو اخفها"),
    way("apart", "Ctrl Shift O", "out", "The plan in its own window", "الخطة في نافذة مستقلة"),
    way("focus", "Ctrl Shift F", "eye", "Focus on the talk", "ركّز على المحادثة"),
    way("find", "Ctrl F", "find", "Search in the talk", "ابحث في المحادثة"),
    way("news", "Ctrl Shift N", "clock", "Notices", "الإشعارات"),
    way("settings", "Ctrl ,", "gear", "Settings", "الإعدادات"),
    way("stop", "Ctrl .", "stop", "Stop everything", "أوقف الكل"),
    way("tab-0", "Alt 1", "list", "The plan", "الخطة"),
    way("tab-1", "Alt 2", "talk", "The minutes", "المحضر"),
    way("tab-2", "Alt 3", "ok", "The result", "النتيجة"),
    way("tab-3", "Alt 4", "file", "The files", "الملفات"),
    way("map", "Alt 5", "people", "The map of the work", "خريطة العمل"),
    way(
        "space",
        "Alt 6",
        "pen",
        "Between the council, the editor, the studio and the network",
        "بين المجلس والمحرر والاستوديو والشبكة",
    ),
];
/// The keys of the editor, as VS Code has them where there is one. While it is open they come before those of the window.
pub const EDITOR: [Way; 47] = [
    way("save", "Ctrl S", "save", "Save the file", "احفظ الملف"),
    way("save-all", "Ctrl Alt S", "save", "Save all the files", "احفظ كل الملفات"),
    way("open-file", "Ctrl P", "file", "Open a file by its name", "افتح ملفاً باسمه"),
    way("new-file", "Ctrl Alt N", "plus", "A new file", "ملف جديد"),
    way("close", "Ctrl W", "x", "Close the file", "اقفل الملف"),
    way("reopen", "Ctrl Shift T", "back", "Open the last closed file again", "رجّع آخر ملف قفلته"),
    way("find", "Ctrl F", "find", "Find in the file", "ابحث في الملف"),
    way("replace", "Ctrl H", "find", "Find and replace in the file", "ابحث واستبدل في الملف"),
    way("find-next", "F3", "find", "The next one found", "النتيجة التالية"),
    way("find-back", "Shift F3", "find", "The one found before", "النتيجة السابقة"),
    way("look-all", "Ctrl Shift F", "find", "Find in the project", "ابحث في المشروع"),
    way("line", "Ctrl G", "list", "Go to a line", "انتقل إلى سطر"),
    way("symbol", "Ctrl Shift O", "list", "Go to a name in the file", "انتقل إلى اسم في الملف"),
    way("definition", "F12", "out", "Where it is written", "وين مكتوب أصله"),
    way("uses", "Shift F12", "list", "Where it is used", "وين مستخدم"),
    way("rename", "F2", "pen", "Rename it everywhere", "غيّر اسمه في كل مكان"),
    way("format", "Shift Alt F", "ok", "Tidy up the file", "رتّب الملف"),
    way("remark", "Ctrl /", "talk", "Make it a remark, or not", "حوّله إلى ملاحظة أو رجّعه"),
    way("next-same", "Ctrl D", "plus", "Choose the next one like it", "حدّد اللي يشبهه بعده"),
    way("drop-line", "Ctrl Shift K", "x", "Take the line away", "احذف السطر"),
    way("fold", "Ctrl Alt -", "list", "Close or open the block", "اطوِ الجزء أو افتحه"),
    way("fold-all", "Ctrl Alt 0", "list", "Close all the blocks", "اطوِ كل الأجزاء"),
    way("open-all", "Ctrl Alt =", "list", "Open all the blocks", "افتح كل الأجزاء"),
    way("wrap", "Alt Z", "list", "Long lines go on under themselves, or not", "لف الأسطر الطويلة أو لا"),
    way("split", "Ctrl \\", "list", "Split in two", "قسّم المحرر"),
    way("files", "Ctrl Shift E", "folder", "The files", "الملفات"),
    way("git", "Ctrl Shift G", "sum", "Git", "Git"),
    way("bug", "Ctrl Shift D", "play", "Run and stop at a line", "التشغيل والتوقف عند سطر"),
    way("beside", "Ctrl B", "list", "Show or hide the list beside the code", "أظهر القائمة بجنب الكود أو اخفها"),
    way("low", "Ctrl J", "list", "Show or hide the terminal and the rest", "أظهر الطرفية وما معها أو اخفها"),
    way("terminal", "Ctrl `", "pen", "The terminal", "الطرفية"),
    way("faults", "Ctrl Shift M", "warn", "The problems", "المشكلات"),
    way("output", "Ctrl Shift U", "list", "The output", "المخرجات"),
    way("run", "Ctrl Shift B", "play", "Run or test", "شغّل أو اختبر"),
    way("debug", "F5", "play", "Run and stop at the marks, or go on", "شغّل وتوقف عند النقاط، أو كمّل"),
    way("debug-end", "Shift F5", "stop", "End the run", "أنهِ التشغيل"),
    way("stop-at", "F9", "dot", "Stop at this line, or not", "توقف عند هذا السطر أو لا"),
    way("over", "F10", "play", "The next line", "السطر التالي"),
    way("into", "F11", "play", "Into what is called", "ادخل فيما يُستدعى"),
    way("outof", "Shift F11", "play", "Out of it", "اخرج منه"),
    way("aide", "Ctrl Alt I", "talk", "The assistant", "المساعد"),
    way("aide-do", "Ctrl I", "talk", "Ask the assistant about what is chosen", "اسأل المساعد عن المحدد"),
    way("compare", "Ctrl Alt D", "eye", "Compare with the last commit", "قارنه بآخر حفظ في Git"),
    way("outside", "Ctrl Alt O", "out", "Open it in another editor", "افتحه في محرر ثاني"),
    way("bigger", "Ctrl =", "plus", "Larger letters", "كبّر الخط"),
    way("smaller", "Ctrl -", "dot", "Smaller letters", "صغّر الخط"),
    way("quiet", "Ctrl Alt Z", "eye", "Nothing but the code", "الكود وحده"),
];
/// These belong to writing and to Windows: nothing of his is put on them.
const TAKEN: [&str; 12] = [
    "Ctrl A",
    "Ctrl C",
    "Ctrl V",
    "Ctrl X",
    "Ctrl Z",
    "Ctrl Y",
    "Ctrl Shift Z",
    "Ctrl Shift V",
    "Alt F4",
    "F11",
    "Ctrl H",
    "Ctrl Alt Delete",
];
/// The same place of the keyboard gives another letter when it writes Arabic, with Shift and without.
const ARABIC: [(&str, &str); 65] = [
    ("ض", "Q"),
    ("ص", "W"),
    ("ث", "E"),
    ("ق", "R"),
    ("ف", "T"),
    ("غ", "Y"),
    ("ع", "U"),
    ("ه", "I"),
    ("خ", "O"),
    ("ح", "P"),
    ("ش", "A"),
    ("س", "S"),
    ("ي", "D"),
    ("ب", "F"),
    ("ل", "G"),
    ("ا", "H"),
    ("ت", "J"),
    ("ن", "K"),
    ("م", "L"),
    ("ئ", "Z"),
    ("ء", "X"),
    ("ؤ", "C"),
    ("ر", "V"),
    ("لا", "B"),
    ("ى", "N"),
    ("ة", "M"),
    ("و", ","),
    ("ز", "."),
    ("\u{64e}", "Q"),
    ("\u{64b}", "W"),
    ("\u{64f}", "E"),
    ("\u{64c}", "R"),
    ("لإ", "T"),
    ("إ", "Y"),
    ("‘", "U"),
    ("÷", "I"),
    ("×", "O"),
    ("؛", "P"),
    ("\u{650}", "A"),
    ("\u{64d}", "S"),
    ("]", "D"),
    ("[", "F"),
    ("لأ", "G"),
    ("أ", "H"),
    ("ـ", "J"),
    ("،", "K"),
    ("~", "Z"),
    ("\u{652}", "X"),
    ("}", "C"),
    ("{", "V"),
    ("لآ", "B"),
    ("آ", "N"),
    ("’", "M"),
    ("<", ","),
    (">", "."),
    ("١", "1"),
    ("٢", "2"),
    ("٣", "3"),
    ("٤", "4"),
    ("٥", "5"),
    ("٦", "6"),
    ("٧", "7"),
    ("٨", "8"),
    ("٩", "9"),
    ("٠", "0"),
];
/// A press in words, as in `Ctrl Shift P`. Empty when it is no key of a window: a letter alone is what he writes.
pub fn said(text: &str, ctrl: bool, shift: bool, alt: bool) -> String {
    let mut c = text.chars();
    let (Some(first), more) = (c.next(), c.next()) else { return String::new() };
    let f = (first as u32).wrapping_sub(0xF704);
    let own = more.is_none() && f < 12;
    let key = if own {
        format!("F{}", f + 1)
    } else if let Some(x) = ARABIC.iter().find(|x| x.0 == text) {
        x.1.into()
    } else if more.is_none() && (first.is_ascii_alphanumeric() || ",./;'-=`\\".contains(first)) {
        first.to_ascii_uppercase().to_string()
    } else {
        return String::new();
    };
    if !ctrl && !alt && !own {
        return String::new();
    }
    let held = [(ctrl, "Ctrl "), (shift, "Shift "), (alt, "Alt ")];
    held.iter().filter(|h| h.0).map(|h| h.1).chain([key.as_str()]).collect()
}
/// The key of each, with his own over those it came with. Empty: he took it off.
pub fn key_of(his: &Value, w: &Way) -> String {
    his.at(w.id).as_str().unwrap_or(w.key).into()
}
/// The same by its name, the editor's own among them.
pub fn key_at(his: &Value, id: &str) -> String {
    by_id(id).map_or(String::new(), |w| his.at(id).as_str().unwrap_or(w.key).into())
}
pub fn way_of(his: &Value, key: &str) -> Option<&'static Way> {
    WAYS.iter().find(|w| !key.is_empty() && key_of(his, w) == key)
}
pub fn editor_of(his: &Value, key: &str) -> Option<&'static Way> {
    EDITOR.iter().find(|w| !key.is_empty() && his.at(&code(w.id)).as_str().unwrap_or(w.key) == key)
}
/// The editor has a file to close and a word to find of its own, so its names are kept apart.
pub fn code(id: &str) -> String {
    format!("code-{id}")
}
pub fn by_id(id: &str) -> Option<&'static Way> {
    match id.strip_prefix("code-") {
        Some(k) => EDITOR.iter().find(|w| w.id == k),
        None => WAYS.iter().find(|w| w.id == id),
    }
}
/// Why a key cannot be given to this.
pub enum No {
    NotOne,
    Windows,
    Has(&'static Way),
}
pub fn give(his: &Value, id: &str, key: &str) -> Result<Value, No> {
    if key.is_empty() {
        return Err(No::NotOne);
    }
    if TAKEN.contains(&key) {
        return Err(No::Windows);
    }
    let (has, own) = match id.strip_prefix("code-") {
        Some(own) => (editor_of(his, key), own),
        None => (way_of(his, key), id),
    };
    if let Some(w) = has.filter(|w| w.id != own) {
        return Err(No::Has(w));
    }
    Ok(with(his, id, Some(key)))
}
/// None: back to the one it came with.
pub fn with(his: &Value, id: &str, key: Option<&str>) -> Value {
    let mut l = his.as_object().cloned().unwrap_or_default();
    match key.filter(|k| by_id(id).is_none_or(|w| w.key != *k)) {
        Some(k) => l.insert(id.into(), json!(k)),
        None => l.remove(id),
    };
    Value::Object(l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_is_the_same_in_both_keyboards() {
        assert_eq!(said("k", true, false, false), "Ctrl K");
        assert_eq!(said("ن", true, false, false), "Ctrl K");
        assert_eq!(said("P", true, true, false), "Ctrl Shift P");
        assert_eq!(said("؛", true, true, false), "Ctrl Shift P");
        assert_eq!(said("١", false, false, true), "Alt 1");
        assert_eq!(said("\u{F705}", false, false, false), "F2");
        // Ctrl alone, on its way to the whole key
        assert_eq!(said("\u{11}", true, false, false), "");
        // what he writes, and a held key alone
        for t in ["k", "ن", "f", "\u{11}", "\n", ""] {
            assert!(said(t, false, false, false).is_empty(), "{t:?}");
        }
    }
    #[test]
    fn no_key_does_two_things_and_his_own_are_kept() {
        let none = json!({});
        for w in &WAYS {
            assert_eq!(way_of(&none, w.key).unwrap().id, w.id);
            assert!(!TAKEN.contains(&w.key));
        }
        for w in &EDITOR {
            assert_eq!(editor_of(&none, w.key).unwrap().id, w.id);
        }
        let own = give(&none, "code-save", "Ctrl Alt W").ok().unwrap();
        assert_eq!(editor_of(&own, "Ctrl Alt W").unwrap().id, "save");
        assert!(editor_of(&own, "Ctrl S").is_none());
        assert!(matches!(give(&none, "code-save", "Ctrl P"), Err(No::Has(w)) if w.id == "open-file"));
        assert!(matches!(give(&none, "side", "Ctrl K"), Err(No::Has(w)) if w.id == "search"));
        assert!(matches!(give(&none, "side", "Ctrl C"), Err(No::Windows)));
        assert!(matches!(give(&none, "side", ""), Err(No::NotOne)));
        let his = give(&none, "side", "Ctrl Shift B").ok().unwrap();
        assert_eq!(way_of(&his, "Ctrl Shift B").unwrap().id, "side");
        assert!(way_of(&his, "Ctrl B").is_none(), "the old one is free");
        let two = give(&his, "find", "Ctrl B").ok().unwrap();
        assert_eq!(way_of(&two, "Ctrl B").unwrap().id, "find");
        assert_eq!(with(&his, "side", None), none);
        assert!(way_of(&with(&none, "stop", Some("")), "Ctrl .").is_none(), "he took it off");
    }
}
