//! A whole talk as one text: to read it again anywhere, or to begin another one with what came of it.
use crate::context::Context;
use crate::model::{GoalState, Message, Room, TaskState, Who};
use crate::re;
use crate::text::{Find, head, short, trim};
use crate::words::{Lang, brief, dated, name};
use indexmap::IndexMap;

/// A talk, ready to be written to a file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Paper {
    pub title: String,
    pub about: Vec<String>,
    pub said: Vec<Line>,
    /// The files that go beside it: how the records name them, and how they are named there.
    pub files: IndexMap<String, String>,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    pub who: String,
    pub at: String,
    /// Whom it answers and what was said there.
    pub of: String,
    pub text: String,
    pub pinned: bool,
    pub pictures: Vec<String>,
}
fn called(l: Lang, m: &Message) -> String {
    match m.from {
        Some(Who::User) => l.t("You", "أنت").into(),
        Some(Who::App) | None => l.t("Batriq", "بطريق").into(),
        Some(w) => name(l, w.id()).into(),
    }
}
fn is_picture(f: &str) -> bool {
    let f = f.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".webp"].iter().any(|x| f.ends_with(x))
}
/// Everything that was said, in order. `cover` takes out what may not leave.
pub fn paper(l: Lang, r: &Room, title: &str, notes: bool, cover: impl Fn(&str) -> String) -> Paper {
    let mut p = Paper { title: cover(title), ..Default::default() };
    let told: Vec<&Message> = r.messages.iter().filter(|m| notes || !matches!(m.from, Some(Who::App) | None)).collect();
    let n = told.len();
    p.about.push(match l {
        Lang::En => format!("{n} messages"),
        Lang::Ar => format!("عدد الرسائل: {n}"),
    });
    if let Some(o) = &r.origin {
        let t = cover(&o.title);
        p.about.push(match l {
            Lang::En => format!("Went its own way from “{t}”"),
            Lang::Ar => format!("متفرعة من «{t}»"),
        });
    }
    for m in told {
        let of = m.reply.as_ref().and_then(|id| r.messages.iter().find(|x| x.id == *id));
        let mut x = Line {
            who: called(l, m),
            at: crate::when::ms(&m.at).map_or(String::new(), |t| dated(l, t)),
            of: of.map_or(String::new(), |o| format!("{}: {}", called(l, o), short(&cover(&o.text), 160))),
            text: cover(trim(&m.text)),
            pinned: r.pins.contains(&m.id),
            ..Default::default()
        };
        let drawn = m.more.get("shots").and_then(|s| s.as_object());
        let shots = drawn.into_iter().flat_map(|s| s.values()).filter_map(|v| v.as_str());
        let made = m.more.get("files").and_then(|v| v.as_array());
        let made = made.into_iter().flatten().filter_map(|f| Some(format!("output/{}", f.as_str()?)));
        for f in m.image.iter().cloned().chain(shots.map(String::from)).chain(made) {
            if is_picture(&f) {
                let next = p.files.len() + 1;
                let end = f.rsplit('.').next().unwrap_or("png").to_ascii_lowercase();
                let to = p.files.entry(f).or_insert_with(|| format!("{next:02}.{end}"));
                x.pictures.push(to.clone());
            }
        }
        p.said.push(x);
    }
    p
}
impl Paper {
    /// `folder`: where its pictures stand beside it.
    pub fn markdown(&self, l: Lang, folder: &str) -> String {
        let mut out = format!("# {}\n\n", flat(&self.title));
        self.about.iter().for_each(|a| out += &format!("- {}\n", flat(a)));
        for x in &self.said {
            let pin = if x.pinned { l.t(" · pinned", " · مثبّتة") } else { "" };
            out += &format!("\n---\n\n**{}** · {}{pin}\n\n", x.who, x.at);
            if !x.of.is_empty() {
                out += &format!("> {}\n\n", flat(&x.of));
            }
            out += trim(&x.text);
            out.push('\n');
            for f in &x.pictures {
                out += &format!("\n![{f}]({folder}/{f})\n");
            }
        }
        out
    }
}
/// One line that begins nothing of its own.
fn flat(s: &str) -> String {
    re!(r"\s+").swap(s, " ").trim().to_string()
}
/// What another chat has to know of this one, from the records alone: what he asked, what was settled, what he pinned
/// and what is left. No member is asked for it.
pub fn digest(l: Lang, r: &Room, c: &Context) -> String {
    let mut out = vec![];
    let mut part = |head: &str, all: Vec<String>| {
        if !all.is_empty() {
            out.push(format!("{head}\n{}", all.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n")));
        }
    };
    let his = |m: &&Message| m.from == Some(Who::User) && m.wants.is_empty();
    let mut asked: Vec<String> = r.messages.iter().filter(his).map(|m| brief(&m.text, 240)).collect();
    // the first says what all of it is for
    if asked.len() > 10 {
        asked.drain(1..asked.len() - 9);
    }
    part(l.t("What I asked for:", "اللي طلبته:"), asked);
    let done = r.tasks.iter().filter(|t| matches!(t.status, TaskState::Done | TaskState::Attention));
    let done = done.flat_map(|t| t.goals.iter().filter(|g| g.status == GoalState::Done));
    let done = done.map(|g| match g.path() {
        "" => g.title.clone(),
        f => format!("{} ({f})", g.title),
    });
    part(l.t("What is done:", "اللي خلص:"), done.take(20).collect());
    part(l.t("What was decided:", "اللي تقرر:"), c.decisions.iter().take(12).map(|d| short(&d.text, 240)).collect());
    let pinned = r.pins.iter().filter_map(|p| r.messages.iter().find(|m| m.id == *p));
    part(
        l.t("Messages I pinned:", "رسائل ثبّتّها:"),
        pinned.map(|m| format!("{}: {}", called(l, m), short(&m.text, 500))).collect(),
    );
    part(l.t("What is still missing:", "الناقص:"), c.open.iter().take(12).map(|q| short(&q.text, 240)).collect());
    if let Some(m) = r.messages.iter().rev().find(|m| !matches!(m.from, Some(Who::User | Who::App) | None)) {
        part(
            l.t("The last thing said:", "آخر كلام:"),
            vec![format!("{}: {}", called(l, m), short(&m.text.replace("**", ""), 700))],
        );
    }
    head(&out.join("\n\n"), 12_000).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Origin;
    use serde_json::json;

    fn room() -> Room {
        let say = |id: &str, from: Who, text: &str| Message {
            id: id.into(),
            from: Some(from),
            text: text.into(),
            at: "2026-12-25T10:00:00.000Z".into(),
            ..Default::default()
        };
        let mut r = Room { title: "صفحة المقهى".into(), ..Default::default() };
        r.messages = vec![
            Message { image: Some("assets/a.png".into()), ..say("1", Who::User, "أبي صفحة، and keep it fast") },
            Message { reply: Some("1".into()), ..say("2", Who::Claude, "جاهز:\n\n```js\nlet x = 1;\n```") },
            say("3", Who::App, "انتهت المهمة."),
            say("4", Who::User, "key sk-ant-api03-aaaaaaaaaaaaaaaaaaaaaaaa"),
        ];
        r.messages[1].more.insert("shots".into(), json!({ "phone": "drafts/p.png" }));
        r.pins = vec!["2".into()];
        r.origin = Some(Origin { title: "الأولى".into(), ..Default::default() });
        r
    }
    #[test]
    fn a_talk_is_written_whole() {
        let r = room();
        let p = paper(Lang::Ar, &r, &r.title, true, |s| s.replace("sk-ant-api03-aaaaaaaaaaaaaaaaaaaaaaaa", "•••"));
        assert_eq!(p.said.len(), 4);
        assert_eq!(p.files.values().collect::<Vec<_>>(), ["01.png", "02.png"]);
        let t = p.markdown(Lang::Ar, "مرفقات");
        for has in [
            "# صفحة المقهى",
            "متفرعة من «الأولى»",
            "أبي صفحة، and keep it fast",
            "```js\nlet x = 1;\n```",
            "> أنت: أبي صفحة",
            "![02.png](مرفقات/02.png)",
            "مثبّتة",
            "key •••",
        ] {
            assert!(t.contains(has), "{has} is not in\n{t}");
        }
        assert_eq!(paper(Lang::En, &r, "x", false, |t| t.to_string()).said.len(), 3);
    }
    #[test]
    fn what_goes_on_is_what_was_said() {
        let t = digest(Lang::Ar, &room(), &Context::default());
        assert!(t.contains("- أبي صفحة، and keep it fast") && t.contains("رسائل ثبّتّها:\n- Claude: جاهز"));
        assert!(!t.contains("الناقص"), "nothing is made up");
        assert_eq!(digest(Lang::En, &Room::default(), &Context::default()), "");
    }
}
