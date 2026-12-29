//! What happened while he looked elsewhere, kept so that a notice that went by can be read later.
use crate::pages::Ctx;
use crate::rows::{Sheet, act, cmd};
use crate::{names, say};
use batriq_core::Read;
use serde_json::{Value, json};
use std::collections::HashMap;

const MOST: usize = 80;
/// Where they are kept, and until when he has read them.
pub const NEWS: &str = "news";
pub const READ: &str = "news-read";

/// How a project stands, in one word that says whether something is new.
fn mark(r: &Value) -> &'static str {
    let ended = r.n("total") > 0.0 && r.n("done") == r.n("total");
    match r.s("state") {
        "yours" if r.b("paused") => "paused",
        "yours" => "yours",
        "working" => "working",
        "scheduled" | "renewal" => "later",
        _ if r.b("spoken") => "spoken",
        _ if ended => "done",
        _ => "",
    }
}
pub fn marks(rooms: &[Value]) -> HashMap<String, &'static str> {
    rooms.iter().map(|r| (r.s("id").to_string(), mark(r))).collect()
}
/// The projects that ended or need him since the last look, each with what it came to.
pub fn since(old: &HashMap<String, &'static str>, rooms: &[Value]) -> Vec<(String, &'static str)> {
    let new = |r: &Value| {
        let (now, was) = (mark(r), old.get(r.s("id"))?);
        (*was != now && ["yours", "paused", "done", "spoken"].contains(&now)).then(|| (r.s("id").to_string(), now))
    };
    rooms.iter().filter_map(new).collect()
}
/// The list with these on it. The oldest go when there are many.
pub fn with(list: &Value, more: Vec<Value>) -> Value {
    let mut l = list.as_array().cloned().unwrap_or_default();
    for m in more {
        // the same thing told twice is one thing
        let same =
            |x: &Value| ["room", "kind", "text"].iter().all(|k| x.s(k) == m.s(k)) && m.n("at") - x.n("at") < 5000.0;
        if !l.last().is_some_and(same) {
            l.push(m);
        }
    }
    let over = l.len().saturating_sub(MOST);
    l.drain(..over);
    json!(l)
}
pub fn unread(list: &Value, read: i64) -> usize {
    list.as_array().map_or(0, |l| l.iter().filter(|x| x.n("at") as i64 > read).count())
}
pub fn page(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let list = c.prefs.get(NEWS);
    let all = list.as_array().cloned().unwrap_or_default();
    s.lead(
        l.t("Notices", "الإشعارات"),
        l.t("What ended or needed you, and what did not work.", "اللي خلص أو احتاجك، واللي ما ضبط."),
    );
    if all.is_empty() {
        return s.empty(
            "gemini",
            "idle",
            l.t("Nothing yet", "ما فيه شيء بعد"),
            l.t("When a project ends or waits for you, it is written here.", "إذا خلص مشروع أو احتاجك، ينكتب هنا."),
            vec![],
        );
    }
    for x in all.iter().rev() {
        let when = names::ago(l, c.k.now, x.at("at"));
        let new = x.n("at") as i64 > c.ui.news_from;
        if x.s("kind") == "bad" {
            let r = s.row("bad", x.s("text"), when);
            if new {
                r.side(l.t("New", "جديد"), "on");
            }
            continue;
        }
        let (icon, words) = match x.s("kind") {
            "yours" => ("you", l.t("Waits for your decision", "ينتظر قرارك")),
            "paused" => ("pause", l.t("Paused", "متوقف مؤقتاً")),
            "spoken" => ("talk", l.t("The talk is over", "خلص النقاش")),
            _ => ("ok", l.t("Done", "اكتمل")),
        };
        let id = x.s("room");
        // a project that was deleted keeps only its name here
        let here = c.k.home.l("rooms").iter().find(|r| r.s("id") == id);
        let name = here.map_or_else(|| x.s("title").to_string(), |r| c.named(r).0);
        let r = s.row(icon, name, say!(l, "{words}, {when}", "{words}، {when}"));
        if new {
            r.side(l.t("New", "جديد"), "on");
        }
        if here.is_some() {
            r.act(act(l.t("Open", "افتحه"), cmd(&["room", id])));
        }
    }
    s.gap(8.0);
    s.acts([act(l.t("Clear the list", "امسح القائمة"), "news-clear")]);
}

/// Something to try, with the press that does it for real.
struct Lesson {
    id: &'static str,
    name: (&'static str, &'static str),
    text: (&'static str, &'static str),
    does: &'static [&'static str],
}
const LESSONS: [Lesson; 8] = [
    Lesson {
        id: "idea",
        name: ("Begin with a ready example", "ابدأ بمثال جاهز"),
        text: (
            "It is put in the box. Fill its blanks, and nothing starts before you press.",
            "ينحط في الصندوق. عبّ الفراغات، وما يبدأ شيء قبل ما تضغط.",
        ),
        does: &["example", "0"],
    },
    Lesson {
        id: "commands",
        name: ("All the commands in one place", "كل الأوامر في مكان واحد"),
        text: ("Write a word of what you want, and press Enter.", "اكتب كلمة من اللي تبيه، واضغط Enter."),
        does: &["key", "commands"],
    },
    Lesson {
        id: "team",
        name: ("Who works for you, and what is left", "مين يشتغل لك، وكم باقي"),
        text: (
            "How each member works, its model and what is left of its usage.",
            "طريقة كل عضو وموديله والباقي من حصته.",
        ),
        does: &["go", "team"],
    },
    Lesson {
        id: "staff",
        name: ("Specialists of your own", "موظفون من عندك"),
        text: ("A tester or a designer you write yourself. You need none.", "مختبِر أو مصمم تكتبه بنفسك. ومو لازم."),
        does: &["go", "staff"],
    },
    Lesson {
        id: "memory",
        name: ("What they remember about you", "وش يتذكرون عنك"),
        text: ("Write once what every project should know.", "اكتب مرة وحدة اللي يعرفه كل مشروع."),
        does: &["go", "memory"],
    },
    Lesson {
        id: "skills",
        name: ("Skills that make their work better", "مهارات تحسّن شغلهم"),
        text: (
            "They take what fits by themselves, and nothing new is kept without your yes.",
            "ياخذون المناسب وحدهم، وما ينحفظ جديد بدون موافقتك.",
        ),
        does: &["go", "skills"],
    },
    Lesson {
        id: "keys",
        name: ("Your own shortcuts", "اختصارات على كيفك"),
        text: ("Change any key to what your hand knows.", "غيّر أي اختصار للي تعودت عليه."),
        does: &["to-keys"],
    },
    Lesson {
        id: "look",
        name: ("How the app looks", "شكل التطبيق"),
        text: ("Light or dark, the font, its size, and simple or full.", "فاتح أو داكن، والخط وحجمه، ومبسط أو كامل."),
        does: &["to-look"],
    },
];
pub const TRIED: &str = "learned";
/// What a lesson presses for him.
pub fn does(id: &str) -> Option<String> {
    LESSONS.iter().find(|x| x.id == id).map(|x| cmd(x.does))
}
pub fn learn(s: &mut Sheet, c: &Ctx) {
    let l = c.l;
    let done = c.prefs.get(TRIED);
    let tried = |x: &Lesson| done.as_array().is_some_and(|l| l.iter().any(|y| y == x.id));
    let (n, all) = (LESSONS.iter().filter(|x| tried(x)).count(), LESSONS.len());
    s.lead(
        l.t("Learn Batriq", "تعلّم بطريق"),
        say!(
            l,
            "You tried {n} of {all}. Each button opens the real thing.",
            "جرّبت {n} من {all}. كل زر يفتح لك الشيء نفسه."
        ),
    );
    for x in &LESSONS {
        let r = s.row(if tried(x) { "ok" } else { "ring" }, l.t(x.name.0, x.name.1), l.t(x.text.0, x.text.1));
        r.act(act(l.t("Try it", "جرّبها"), cmd(&["learn", x.id])));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_changed_is_new_and_the_first_look_tells_nothing() {
        let r = |id: &str, state: &str, done: u32| json!({"id": id, "state": state, "done": done, "total": 2});
        let first = [r("a", "working", 0), r("b", "yours", 1)];
        assert!(since(&HashMap::new(), &first).is_empty(), "a project seen for the first time is not news");
        let old = marks(&first);
        let now = [r("a", "", 2), r("b", "yours", 1), r("c", "yours", 0)];
        assert_eq!(since(&old, &now), [("a".to_string(), "done")]);
        assert!(since(&marks(&now), &now).is_empty());
        // back to work is not something to tell
        assert!(since(&marks(&now), &[r("a", "working", 0)]).is_empty());
    }
    #[test]
    fn the_list_keeps_the_newest_and_counts_the_unread() {
        let one = |at: i64| json!({"at": at, "room": "a", "kind": "done"});
        let l = (0..100).fold(json!([]), |l, i| with(&l, vec![one(i * 10_000)]));
        assert_eq!((l.as_array().unwrap().len(), unread(&l, 97 * 10_000)), (MOST, 2));
        assert_eq!(with(&l, vec![one(99 * 10_000 + 5)]).as_array().unwrap().len(), MOST, "told twice is once");
        assert_eq!(unread(&Value::Null, 0), 0);
    }
}
