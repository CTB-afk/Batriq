//! What the owner says to the team while it works: kept at once, carried by the next request that goes out, and what became of it.
//! Nothing here claims that somebody read it. It is known that it was kept, that a request carried it, and that this request was answered.
use crate::project::find_task;
use crate::*;
use batriq_core::errors::need;
use batriq_core::model::{Reached, Req, Steer};
use batriq_core::text::{flat, len, trim};

/// Longer than this is work of its own, and is never cut short without a word.
pub const LONGEST: usize = 2000;
const MOST: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Only here, on his computer.
    Kept,
    /// In a request that waits for a website, or for him to carry it there.
    Ready,
    /// In a request that went out and is not answered yet.
    Sent,
    /// A request that carried it was answered.
    Answered,
    /// The work ended before any request could carry it.
    Missed,
    Dropped,
}
pub fn stage(t: &Task, s: &Steer) -> Stage {
    if s.dropped {
        return Stage::Dropped;
    }
    if s.reached.iter().any(|r| r.back.is_some()) {
        return Stage::Answered;
    }
    match s.reached.iter().rev().find(|r| !r.lost) {
        Some(r) if r.site => Stage::Ready,
        Some(_) => Stage::Sent,
        None if t.status.over() => Stage::Missed,
        None => Stage::Kept,
    }
}
fn waits(s: &Steer) -> bool {
    !s.dropped && !s.reached.iter().any(|r| !r.lost)
}
/// Whose turn this is about: what he writes, and what is being judged of his.
fn about(t: &Task, q: &Turn, m: Who) -> bool {
    let of = || q.goal.as_ref().and_then(|g| t.goal(g)).and_then(|g| g.by.or(g.member));
    q.member == Some(m) || (q.kind == Kind::Check && of() == Some(m))
}
/// What was said to one member goes only into what is his. What was said to all is in the task's notes already.
pub(crate) fn told(t: &Task, q: &Turn) -> String {
    if q.reshape {
        return String::new();
    }
    let l = t.steers.iter().filter(|s| !s.dropped).filter_map(|s| {
        let m = s.to.filter(|m| about(t, q, *m))?;
        let whom = if q.member == Some(m) { "لك".to_string() } else { format!("لـ{}", m.name()) };
        Some(format!("- ({whom}) {}", s.text))
    });
    let l: Vec<String> = l.collect();
    if l.is_empty() {
        return String::new();
    }
    format!(
        "\n\nتوجيه من صاحب المشروع أثناء العمل، وله الأولوية على ما يخالفه، وما لا يخالفه يبقى كما هو:\n{}",
        l.join("\n")
    )
}
/// This request is about to go: which of his words are really in it.
pub(crate) fn carried(t: &mut Task, q: &Turn, site: bool) {
    for s in t.steers.iter_mut().filter(|s| !s.dropped && q.prompt.contains(&s.text)) {
        s.reached.retain(|r| !r.lost);
        if s.reached.len() < 12 {
            s.reached.push(Reached {
                turn: q.id.clone(),
                member: q.member,
                kind: Some(q.kind),
                at: now(),
                site,
                ..Default::default()
            });
        }
    }
}
/// A request ended. Answered: that is known now. Lost: whatever it carried still has to be said.
pub(crate) fn came(t: &mut Task, q: &Turn, ok: bool) {
    for r in t.steers.iter_mut().flat_map(|s| &mut s.reached).filter(|r| r.turn == q.id && r.back.is_none()) {
        r.site = false;
        if ok {
            (r.back, r.lost) = (Some(now()), false);
        } else {
            r.lost = true;
        }
    }
}
/// What he said to all becomes something the end is judged by. Whoever writes the requirements down with it in front of him has it already.
pub(crate) fn into_reqs(t: &mut Task) {
    let Some(reqs) = &mut t.reqs else { return };
    for s in t.steers.iter_mut().filter(|s| !s.dropped && s.to.is_none()) {
        if s.reached.iter().any(|r| r.kind == Some(Kind::Spec) && r.back.is_some()) {
            continue;
        }
        if s.req.is_some_and(|n| reqs.iter().any(|r| r.id == n)) {
            continue;
        }
        let id = reqs.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        s.req = Some(id);
        reqs.push(Req {
            id,
            text: format!(
                "{} (قالها أثناء العمل، وتغلب ما يخالفها قبلها. وما كان عن طريقة العمل نفسها يُعد محققاً)",
                s.text
            ),
            from: Some(Who::User),
            ..Default::default()
        });
    }
}
/// He said something that no request has carried, and the work is about to be judged without it.
pub(crate) fn unheard(t: &Task) -> bool {
    t.steers.iter().any(|s| s.to.is_none() && !s.again && waits(s))
}

impl Rooms {
    /// Can he be stopped in the middle, on this computer? What runs at a website is only stopped here, and is told so.
    pub fn can_cut(&self, m: Who) -> bool {
        self.auto(m) || self.site(m)
    }
    /// `to`: one member, or all of them. `cut`: what runs now is stopped and begins again with it.
    pub fn steer(&mut self, id: &str, task: &str, words: &str, to: Option<Who>, cut: bool) -> Told<String> {
        self.go(id, |s, room| {
            let words = trim(words).to_string();
            need(!words.is_empty(), "اكتب التوجيه أولاً.")?;
            need(len(&words) <= LONGEST, "التوجيه طويل. اختصره، أو اطلبه كمهمة بعد هذه.")?;
            let t = find_task(room, task)?;
            need(!room.tasks[t].status.over(), "انتهت هذه المهمة. اكتب ما تريد كمهمة جديدة.")?;
            need(to.is_none_or(|m| room.team.contains(&m)), "هذا العضو ليس في فريق المشروع.")?;
            let x = &room.tasks[t];
            let twice = x.steers.iter().any(|s| s.to == to && waits(s) && flat(&s.text) == flat(&words));
            need(!twice, "هذا التوجيه محفوظ عندهم من قبل، ويصل مع أول طلب.")?;
            need(
                x.steers.iter().filter(|s| !s.dropped).count() < MOST,
                "التوجيهات كثيرة على مهمة واحدة. اطلب الباقي كمهمة بعدها.",
            )?;
            let new = Steer { id: fresh(), text: words.clone(), to, cut, at: now(), ..Default::default() };
            let (sid, tid) = (new.id.clone(), x.id.clone());
            let x = &mut room.tasks[t];
            if to.is_none() {
                x.notes.push(words.clone());
            }
            x.steers.push(new);
            into_reqs(x);
            let whom: Vec<Who> = to.into_iter().collect();
            s.say(room, Who::User, words, json!({ "to": whom, "task": tid, "steer": sid }));
            if cut {
                s.cut_in(room, t, to);
            }
            s.save(room);
            s.next(room);
            Ok(sid)
        })
    }
    /// What runs now for this task is stopped here. It begins again by itself, unless a command of his already ran.
    fn cut_in(&mut self, room: &mut Room, t: usize, to: Option<Who>) {
        let id = room.tasks[t].id.clone();
        let his =
            |q: &Turn| q.task.as_ref() == Some(&id) && q.kind != Kind::Chat && to.is_none_or(|m| q.member == Some(m));
        let mut l: Vec<(String, Option<Who>)> = vec![];
        for q in room.turn.iter_mut().chain(&mut room.side).filter(|q| his(q) && !q.dropped) {
            q.cut_in = true;
            l.push((q.id.clone(), q.member));
        }
        l.extend(room.waiting.iter().filter(|q| his(q)).map(|q| (q.id.clone(), q.member)));
        for q in room.waiting.iter().filter(|q| his(q)).cloned().collect::<Vec<_>>() {
            came(&mut room.tasks[t], &q, false);
        }
        room.waiting.retain(|q| !his(q));
        self.drop_turns(room, his);
        let text = if l.is_empty() {
            "ما كان فيه دور شغال نوقفه. التوجيه يصل مع أول طلب.".to_string()
        } else {
            let who = names(&unique(l.iter().filter_map(|x| x.1)));
            format!(
                "أوقفنا دور {who} على جهازك، ويبدأ من جديد وفيه توجيهك. ما عندنا تأكيد أن الخدمة نفسها أوقفته، فقد ينحسب من حصتك."
            )
        };
        self.say(room, Who::App, text, json!({ "task": id }));
    }
    /// He stopped somebody who had already run something: running it a second time is his to decide.
    pub(crate) fn ran_before(&mut self, room: &mut Room, q: &Turn, ran: &[String]) {
        let (Some(t), _) = crate::turns::whose(room, q) else { return };
        if !q.cut_in || ran.is_empty() || room.tasks[t].status != TaskState::Running {
            return;
        }
        let l: Vec<&str> = ran.iter().take(3).map(String::as_str).collect();
        let why = format!(
            "قاطعت {} بعد ما شغّل: {}. ما نعيده وحدنا حتى لا يتكرر أثره. شف النتيجة، ثم اضغط أكمل.",
            q.member.map_or("", Who::name),
            l.join("، ")
        );
        self.pause(room, t, &why, None);
    }
    /// What became of it, and all that is known of its way.
    pub fn steered(&self, id: &str, task: &str, steer: &str) -> Option<(Stage, Steer)> {
        let t = self.get(id)?.tasks.iter().find(|t| t.id == task)?;
        let s = t.steers.iter().find(|s| s.id == steer)?;
        Some((stage(t, s), s.clone()))
    }
    /// He clears what was written down of the files that went to each member. The project, its files, the talk and the times stay; what runs now is still being written down.
    pub fn forget_moves(&mut self, id: &str) -> Told<()> {
        self.go(id, |s, room| {
            room.tasks.iter_mut().filter_map(|t| t.clock.as_mut()).flatten().for_each(|c| c.gave = None);
            s.save(room);
            Ok(())
        })
    }
    /// He takes it back, while nobody has been told.
    pub fn unsteer(&mut self, id: &str, task: &str, steer: &str) -> Told<()> {
        self.go(id, |s, room| {
            let t = find_task(room, task)?;
            let x = &mut room.tasks[t];
            let i =
                x.steers.iter().position(|s| s.id == steer).ok_or_else(|| UserError::new("هذا التوجيه غير موجود."))?;
            need(waits(&x.steers[i]), "خرج مع طلب من قبل. اكتب توجيهاً جديداً يغيّره.")?;
            x.steers[i].dropped = true;
            let (text, req) = (x.steers[i].text.clone(), x.steers[i].req.take());
            if let Some(at) = x.notes.iter().rposition(|n| *n == text).filter(|_| x.steers[i].to.is_none()) {
                x.notes.remove(at);
            }
            if let Some(l) = &mut x.reqs {
                l.retain(|r| Some(r.id) != req);
            }
            s.save(room);
            Ok(())
        })
    }
}
