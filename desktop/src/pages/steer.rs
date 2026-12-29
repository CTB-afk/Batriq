//! Saying something to the team while it works: how it reaches them, whom it is for, and what became of it.
use super::*;
use batriq_core::model::Who;
use batriq_core::words::moment;
use batriq_engine::steer::Stage;

pub const WAY: &str = "steer-way";
pub const TO: &str = "steer-to";
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// With the next request that goes out: nothing that runs is lost.
    Now,
    /// A task of its own, behind this one.
    After,
    /// What runs is stopped here, and begins again with it.
    Cut,
}
/// The task he can speak to while it goes on.
pub fn task(room: &Value) -> Option<&Value> {
    let l = room.l("tasks");
    let waits = |t: &&Value| t.s("status") == "paused" && t.b("resumeAt") && !t.b("startAt");
    l.iter().find(|t| t.s("status") == "running").or_else(|| l.iter().find(waits))
}
/// One member, or empty for all of them.
pub fn whom(kept: &Kept, room: &Value) -> String {
    let to = kept.text(TO);
    if room.l("team").iter().any(|m| *m == *to) { to } else { String::new() }
}
/// How it was sent to him the last time. Stopping somebody is chosen each time anew.
pub fn way(kept: &Kept, to: &str) -> Way {
    match kept.text(&format!("{WAY}-{to}")).as_str() {
        "after" => Way::After,
        "cut" => Way::Cut,
        _ => Way::Now,
    }
}
/// What sending does now: the task, whom it is for, and how. What only a task of its own can carry goes behind this one.
pub fn goes(kept: &Kept, ui: &Ui, room: &Value) -> Option<(String, String, Way, bool)> {
    let t = task(room)?;
    let own =
        ui.image.is_some() || ui.reply.is_some() || AHEAD.iter().any(|k| !kept.text(&format!("task-{k}")).is_empty());
    let to = whom(kept, room);
    let w = if own { Way::After } else { way(kept, &to) };
    Some((t.s("id").into(), to, w, own))
}
/// What he may set in the options of a task and a word to those who work cannot carry.
const AHEAD: [&str; 8] = ["accept", "due", "repeat", "after", "frame", "mode", "limit", "when"];
pub fn set_way(kept: &Kept, to: &str, i: &str) {
    let key = format!("{WAY}-{to}");
    match i {
        "1" => kept.typed(&key, "after"),
        "2" => kept.typed(&key, "cut"),
        _ => kept.clean(&[&key]),
    }
}
pub fn sent(kept: &Kept, to: &str) {
    if way(kept, to) == Way::Cut {
        set_way(kept, to, "0");
    }
}
pub fn word(l: Lang, w: Way) -> &'static str {
    match w {
        Way::Now => l.t("Tell them", "وجّههم"),
        Way::After => l.t("After this", "بعد ما يخلصون"),
        Way::Cut => l.t("Stop and tell", "قاطع ووجّه"),
    }
}
/// Over the box, while he writes and they work.
pub fn rows(s: &mut Sheet, c: &Ctx) {
    let r = c.room();
    let Some((_, to, w, own)) = goes(&s.kept, c.ui, r) else { return };
    let l = c.l;
    if own {
        s.dim(l.t(
            "They are working. With what you attached or chose, this is a task of its own and begins when this one ends.",
            "هم يشتغلون. ومع اللي أرفقته أو اخترته، هذي مهمة لحالها تبدأ إذا خلصوا.",
        ));
        return;
    }
    let site = Who::read(&to).is_some_and(|m| c.e.see(|r| !r.auto(m)));
    let note = match w {
        Way::Now if site => l.t(
            "It goes with the next request to the website. It costs nothing by itself.",
            "يوصل مع أول طلب يروح للموقع. ما يصرف شيء لحاله.",
        ),
        Way::Now => l.t(
            "It goes with the next request to them. What is being written now is not lost, and it costs nothing by itself.",
            "يوصل مع أول طلب يروح لهم. اللي ينكتب الآن ما يضيع، وما يصرف شيء لحاله.",
        ),
        Way::After => l.t("A task of its own. It begins when this one ends.", "مهمة لحالها، تبدأ إذا خلصت هذي."),
        Way::Cut if site => l.t(
            "The app stops following it here. The website may go on by itself.",
            "التطبيق يوقف متابعته هنا، والموقع ممكن يكمل لحاله.",
        ),
        Way::Cut => l.t(
            "It stops on your computer and begins again with this. What it already used may count from the share.",
            "يوقف على جهازك ويبدأ من جديد وفيه كلامك. اللي انصرف ممكن ينحسب من الحصة.",
        ),
    };
    let names = vec![
        c.t("With the next request", "مع أول طلب"),
        c.t("After they finish", "بعد ما يخلصون"),
        c.t("Stop them now", "قاطعهم الآن"),
    ];
    s.choice(&cmd(&[WAY, &to]), l.t("When?", "متى؟"), "", names, w as i32);
    let team = c.team();
    if team.len() > 1 && w != Way::After {
        let mut names = vec![c.t("All of them", "الكل")];
        names.extend(team.iter().map(|m| c.name(m).to_string()));
        let now = team.iter().position(|m| *m == to).map_or(0, |i| i as i32 + 1);
        s.choice(&cmd(&[TO]), l.t("For whom?", "لمين؟"), "", names, now);
    }
    s.dim(note);
}
/// In the card that stays in sight: the last thing he told them, since the talk moves on over it.
pub fn last(s: &mut Sheet, c: &Ctx) {
    let r = c.room();
    let Some(t) = task(r) else { return };
    let his = |m: &&Value| !m.s("steer").is_empty() && m.s("task") == t.s("id");
    let Some(m) = r.l("messages").iter().rev().find(his) else { return };
    let Some((_, _, text, _)) = state(c, m).filter(|x| x.0 != Stage::Dropped) else { return };
    let said = batriq_core::text::brief(m.s("text"), 60);
    s.dim(&say!(c.l, "You told them “{said}”: {text}", "توجيهك «{said}»: {text}"));
}
/// What is really known of it: its stage, a sign, the words and the time.
fn state(c: &Ctx, m: &Value) -> Option<(Stage, &'static str, String, String)> {
    let (l, id) = (c.l, m.s("steer"));
    let (room, task) = (c.room().s("id").to_string(), m.s("task").to_string());
    let (stage, x) = c.e.see(|r| r.steered(&room, &task, id))?;
    let last = x.reached.iter().rev().find(|r| if stage == Stage::Answered { r.back.is_some() } else { !r.lost });
    let who = last.and_then(|r| r.member).map_or(String::new(), |m| c.name(m.id()).to_string());
    let at = last
        .map(|r| r.back.clone().unwrap_or(r.at.clone()))
        .and_then(|t| moment(&json!(t)))
        .map_or(String::new(), |t| when(l, t));
    let whom = x.to.map_or(c.t("all of them", "الكل"), |m| c.name(m.id()).to_string());
    let (sign, text) = match stage {
        Stage::Kept => (
            "ring",
            say!(
                l,
                "For {whom}. Kept here, and goes with the next request.",
                "إلى {whom}. محفوظ هنا، ويروح مع أول طلب."
            ),
        ),
        Stage::Ready => {
            ("ring", say!(l, "In the request that waits for {who}'s website.", "داخل الطلب اللي ينتظر موقع {who}."))
        }
        Stage::Sent => (
            "dot",
            say!(l, "Sent with a request to {who}, not answered yet.", "انرسل ضمن طلب لـ{who}، وما رد عليه للحين."),
        ),
        Stage::Answered => {
            ("ok", say!(l, "{who} answered a request that had it in it.", "{who} رد على طلب فيه هذا التوجيه."))
        }
        Stage::Missed => (
            "bad",
            c.t(
                "The work ended before it could be sent. Ask for it as a new task.",
                "انتهى الشغل قبل ما ينرسل. اطلبه كمهمة جديدة.",
            ),
        ),
        Stage::Dropped => ("dot", c.t("You took it back before it was sent.", "سحبته قبل ما ينرسل.")),
    };
    Some((stage, sign, text.to_string(), at))
}
/// Under his own words in the talk.
pub fn became(s: &mut Sheet, c: &Ctx, m: &Value) {
    let Some((stage, sign, text, at)) = state(c, m) else { return };
    let (l, id) = (c.l, m.s("steer"));
    let (room, task) = (c.room().s("id").to_string(), m.s("task").to_string());
    let r = s.row(sign, text, at);
    match stage {
        Stage::Kept => {
            r.act(act(l.t("Take it back", "اسحبه"), cmd(&["unsteer", &room, &task, id])));
        }
        Stage::Missed => {
            r.act(act(l.t("Write it as a task", "اكتبه كمهمة"), cmd(&["write", m.s("text"), ""])));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stopping_somebody_is_never_the_usual_way() {
        let k = Kept::default();
        assert_eq!(way(&k, "claude"), Way::Now);
        set_way(&k, "claude", "1");
        assert_eq!((way(&k, "claude"), way(&k, "")), (Way::After, Way::Now));
        sent(&k, "claude");
        assert_eq!(way(&k, "claude"), Way::After);
        set_way(&k, "claude", "2");
        sent(&k, "claude");
        assert_eq!(way(&k, "claude"), Way::Now);
    }
    #[test]
    fn a_task_that_waits_for_a_share_can_be_spoken_to_and_a_finished_one_cannot() {
        let room = |t: Value| json!({ "tasks": [t], "team": ["claude"] });
        assert!(task(&room(json!({ "status": "running" }))).is_some());
        assert!(task(&room(json!({ "status": "paused", "resumeAt": 5 }))).is_some());
        assert!(task(&room(json!({ "status": "paused" }))).is_none());
        assert!(task(&room(json!({ "status": "paused", "resumeAt": 5, "startAt": 5 }))).is_none());
        assert!(task(&room(json!({ "status": "done" }))).is_none());
    }
}
