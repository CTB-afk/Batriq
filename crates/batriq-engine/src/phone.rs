//! What a phone he let in may see and do. It never commands this computer: it looks at the projects, writes to the team, answers one request that he was shown, and stops.
//! Each of these is checked here again when it happens, whatever the phone was told before.
use crate::project::TaskAct;
use crate::*;
use batriq_core::errors::need;
use batriq_core::keep::hex;
use batriq_core::model::{GoalState, Wish as Asked};
use batriq_core::phone::Device;
use batriq_core::text::{brief, head};
use batriq_core::when::ms;
use batriq_remote::{ANSWER_FOR, Card, Goal as Step, Hello, Home, Line, Now as How, Page, Quota, Right, Wish, tidy};
use sha2::{Digest, Sha256};

/// So many phones, and so many presses remembered.
const MOST: usize = 8;
const PRESSES: usize = 400;
const LINES: usize = 60;
const UNKNOWN: &str = "هذا الجوال ما له وصول.";
const OVER: &str = "انتهى هذا الطلب قبل ما توصل إجابتك.";
const LATE: &str = "انتهت صلاحية الطلب. حدّث وشوفه من جديد.";
const OTHER: &str = "الطلب تغيّر بعد ما شفته. حدّث وشوفه من جديد.";

/// What stands behind the phones and is not kept: until when each request may be answered, and what was pressed already.
#[derive(Default)]
pub struct Phones {
    shown: HashMap<(String, String), (String, i64)>,
    pressed: VecDeque<String>,
}
fn mark(room: &Room, w: &Asked) -> String {
    let all = json!([room.id, room.title, w]);
    hex(&Sha256::digest(all.to_string().as_bytes())[..8])
}
/// A plan that waits is a request too, with a name of its own.
fn plan_of(t: &Task) -> String {
    format!("plan-{}", t.id)
}
impl Rooms {
    pub fn phones(&self) -> &[Device] {
        &self.set.phones
    }
    pub fn set_phone(&mut self, on: bool) {
        self.set.phone = on;
        self.keep_settings();
        self.settle();
    }
    pub fn phone_by_key(&self, key: &str) -> Option<&Device> {
        self.set.phones.iter().find(|d| d.key == key)
    }
    /// He accepted it on this computer. The same phone paired again keeps one place.
    pub fn let_phone_in(&mut self, key: &str, hello: &Hello, rights: &[Right]) -> Told<String> {
        need(!key.is_empty(), UNKNOWN)?;
        self.set.phones.retain(|d| d.key != key);
        need(self.set.phones.len() < MOST, "وصلت أقصى عدد من الأجهزة. ألغِ واحداً أولاً.")?;
        let name = tidy(&hello.name, 40);
        let kind = ["android", "ios", "windows"].into_iter().find(|k| *k == hello.kind).unwrap_or("");
        let d = Device {
            id: fresh(),
            key: key.into(),
            name: if name.is_empty() { "جوال".into() } else { name },
            kind: kind.into(),
            rights: rights.iter().map(|r| r.id().to_string()).collect(),
            added: now(),
            seen: Some(now_ms()),
            ..Default::default()
        };
        let id = d.id.clone();
        self.set.phones.push(d);
        self.keep_settings();
        self.settle();
        Ok(id)
    }
    pub fn set_phone_right(&mut self, id: &str, r: Right, on: bool) -> Told<()> {
        let d = self.set.phones.iter_mut().find(|d| d.id == id).ok_or_else(|| UserError::new(UNKNOWN))?;
        d.rights.retain(|x| x != r.id());
        if on {
            d.rights.push(r.id().into());
        }
        self.keep_settings();
        self.settle();
        Ok(())
    }
    /// Nothing it says counts from now on.
    pub fn put_phone_out(&mut self, id: &str) -> bool {
        let n = self.set.phones.len();
        self.set.phones.retain(|d| d.id != id);
        self.phone.shown.retain(|k, _| k.0 != id);
        self.keep_settings();
        self.settle();
        n > self.set.phones.len()
    }
    pub fn saw_phone(&mut self, id: &str) {
        if let Some(d) = self.set.phones.iter_mut().find(|d| d.id == id) {
            d.seen = Some(now_ms());
            self.keep_settings();
            self.settle();
        }
    }
    fn phone_may(&self, id: &str, r: Option<Right>) -> Told<&Device> {
        let d = self.set.phones.iter().find(|d| d.id == id).ok_or_else(|| UserError::new(UNKNOWN))?;
        let why = match r {
            Some(Right::Write) => "ما عطيت هذا الجوال صلاحية الكتابة.",
            Some(Right::Answer) => "ما عطيت هذا الجوال صلاحية الموافقة.",
            _ => "ما عطيت هذا الجوال صلاحية الإيقاف.",
        };
        if r.is_none_or(|r| d.rights.iter().any(|x| x == r.id())) { Ok(d) } else { Err(UserError::new(why)) }
    }
    /// The same press, sent again because the answer was lost, is done once.
    fn pressed(&mut self, phone: &str, key: &str) -> bool {
        let k = format!("{phone} {}", head(key, 60));
        if self.phone.pressed.contains(&k) {
            return true;
        }
        if self.phone.pressed.len() >= PRESSES {
            self.phone.pressed.pop_front();
        }
        self.phone.pressed.push_back(k);
        false
    }
    fn unpress(&mut self) {
        self.phone.pressed.pop_back();
    }
    /// The projects a phone sees: neither removed nor put away.
    fn seen_by_phone(&self, id: &str) -> Told<&Room> {
        self.get(id).filter(|r| !r.gone && !r.archived).ok_or_else(|| UserError::new("المشروع غير موجود."))
    }
    fn card(&self, r: &Room) -> Card {
        let g = self.glance(r);
        Card {
            now: match g.state {
                Standing::Yours if g.paused => How::Later,
                Standing::Yours => How::Yours,
                Standing::Working => How::Working,
                Standing::Scheduled | Standing::Renewal => How::Later,
                Standing::Quiet => How::Quiet,
            },
            title: self.covered(&r.id, &g.title),
            need: brief(&self.covered(&r.id, &g.need), 200),
            done: g.done,
            total: g.total,
            updated: ms(&g.updated).unwrap_or(0),
            id: g.id,
        }
    }
    /// What waits for his answer in this project, whoever looks.
    fn waits_in(&self, room: &Room) -> Vec<Asked> {
        let task = |id: &Option<String>| {
            id.as_ref().is_none_or(|id| room.tasks.iter().any(|t| t.id == *id && !t.status.over()))
        };
        let mut l: Vec<Asked> = room.rights.asks.iter().filter(|w| task(&w.task)).cloned().collect();
        for t in room.tasks.iter().filter(|t| t.status == TaskState::Approve) {
            let steps: Vec<&str> = t.goals.iter().map(|g| g.title.as_str()).collect();
            l.push(Asked {
                id: plan_of(t),
                task: Some(t.id.clone()),
                title: brief(&t.text, 120),
                note: steps.join("\n"),
                at: t.at.clone(),
                ..Default::default()
            });
        }
        l
    }
    /// Everything the first screen shows. A request may be answered for a while after it was shown, and longer only when he looks again himself.
    pub fn phone_home(&mut self, phone: &str, renew: bool) -> Told<Home> {
        let rights = self.phone_may(phone, None)?.rights.clone();
        let at = now_ms();
        let (mut cards, mut wishes, mut shown) = (vec![], vec![], vec![]);
        for r in self.rooms.values().filter(|r| !r.gone && !r.archived) {
            cards.push(self.card(r));
            for w in self.waits_in(r) {
                let (key, m) = ((phone.to_string(), w.id.clone()), mark(r, &w));
                let until = match self.phone.shown.get(&key) {
                    Some((was, until)) if *was == m && (*until > at || !renew) => *until,
                    _ => at + ANSWER_FOR,
                };
                shown.push((key, (m.clone(), until)));
                let tool = w.tool.split_once('/').map(|(s, t)| {
                    let of = self.source(s).map_or(s, |s| s.name.ar.as_str());
                    format!("{of} · {t}")
                });
                let op = if w.id.starts_with("plan-") {
                    "plan"
                } else if tool.is_some() {
                    "tool"
                } else {
                    w.op.map_or("", |o| o.id())
                };
                wishes.push(Wish {
                    room: r.id.clone(),
                    title: self.covered(&r.id, &r.title),
                    who: w.member.map_or(String::new(), |m| m.name().into()),
                    op: op.into(),
                    what: brief(&self.covered(&r.id, &tool.unwrap_or_else(|| w.title.clone())), 200),
                    file: self.covered(&r.id, &w.file),
                    note: head(&self.covered(&r.id, &w.note), 1200).into(),
                    until,
                    mark: m,
                    id: w.id,
                });
            }
        }
        self.phone.shown.retain(|k, _| k.0 != phone);
        self.phone.shown.extend(shown);
        cards.sort_by_key(|c| (c.now != How::Yours, c.now != How::Working, std::cmp::Reverse(c.updated)));
        cards.truncate(100);
        let quotas = Who::MEMBERS
            .into_iter()
            .filter_map(|m| {
                let (left, w) =
                    self.usage.get(&m)?.iter().filter_map(|w| Some((w.left?, w))).min_by(|a, b| a.0.total_cmp(&b.0))?;
                Some(Quota {
                    who: m.id().into(),
                    name: m.name().into(),
                    left: left.clamp(0.0, 100.0).round() as u32,
                    back: w.resets.unwrap_or(0),
                })
            })
            .collect();
        Ok(Home { cards, wishes, quotas, rights, at })
    }
    pub fn phone_page(&self, phone: &str, id: &str) -> Told<Page> {
        self.phone_may(phone, None)?;
        let room = self.seen_by_phone(id)?;
        let open = |t: &&Task| !t.status.over();
        let t = room
            .tasks
            .iter()
            .find(|t| t.status == TaskState::Running)
            .or_else(|| room.tasks.iter().find(open))
            .or(room.tasks.last());
        let busy: Vec<&String> = at_once(room).filter_map(|q| q.goal.as_ref()).collect();
        let goals = t.map_or(vec![], |t| {
            t.goals
                .iter()
                .map(|g| Step {
                    title: brief(&self.covered(id, &g.title), 200),
                    who: g.by.or(g.member).map_or("", |m| m.name()).into(),
                    state: match g.status {
                        GoalState::Done => "done",
                        GoalState::NeedsYou => "bad",
                        _ if busy.contains(&&g.id) => "now",
                        _ => "wait",
                    }
                    .into(),
                })
                .collect()
        });
        let from = room.messages.len().saturating_sub(LINES);
        let lines = room.messages[from..]
            .iter()
            .filter(|m| m.code.is_none() && !(m.text.trim().is_empty() && m.image.is_none()))
            .map(|m| Line {
                who: m.from.map_or("", |w| w.id()).into(),
                name: m.from.map_or("", |w| w.name()).into(),
                text: head(&self.covered(id, &m.text), 6000).into(),
                at: ms(&m.at).unwrap_or(0),
                pictures: m.image.iter().map(|_| format!("said-{}", m.id)).collect(),
            });
        Ok(Page {
            card: self.card(room),
            lines: lines.collect(),
            goals,
            pictures: t
                .and_then(|t| t.trial.as_ref())
                .map_or(vec![], |x| x.shots.keys().map(|k| format!("try-{k}")).collect()),
            running: room.tasks.iter().any(|t| open(&t) && t.status != TaskState::Paused)
                || at_once(room).next().is_some(),
        })
    }
    /// Only a picture that its page named: of a message, or of the last trial.
    pub fn phone_picture(&self, phone: &str, id: &str, name: &str) -> Told<PathBuf> {
        self.phone_may(phone, None)?;
        let room = self.seen_by_phone(id)?;
        let file = if let Some(m) = name.strip_prefix("said-") {
            room.messages.iter().find(|x| x.id == m).and_then(|m| m.image.clone())
        } else {
            let size = name.strip_prefix("try-").unwrap_or("");
            let t = room.tasks.iter().rev().find_map(|t| t.trial.as_ref()?.shots.get(size));
            t.cloned()
        };
        let at = file.map(|f| self.dir(room, &f)).filter(|p| p.is_file());
        at.ok_or_else(|| UserError::new("الصورة غير موجودة."))
    }
    pub fn phone_say(&mut self, phone: &str, id: &str, text: &str, key: &str) -> Told<()> {
        self.phone_may(phone, Some(Right::Write))?;
        let to = self.seen_by_phone(id)?.team.clone();
        let text = head(text.trim(), 4000).to_string();
        need(!text.is_empty(), "اكتب رسالتك أولاً.")?;
        if self.pressed(phone, key) {
            return Ok(());
        }
        let r = self.send(id, &text, &to, None);
        if r.is_err() {
            self.unpress();
        }
        r.map(|()| self.note_phone(phone, id, "send", ""))
    }
    /// His answer to what he saw, and to nothing else.
    pub fn phone_answer(&mut self, phone: &str, id: &str, wish: &str, mark_: &str, yes: bool, key: &str) -> Told<()> {
        self.phone_may(phone, Some(Right::Answer))?;
        let room = self.seen_by_phone(id)?;
        if self.phone.pressed.contains(&format!("{phone} {}", head(key, 60))) {
            return Ok(());
        }
        let w = self.waits_in(room).into_iter().find(|w| w.id == wish).ok_or_else(|| UserError::new(OVER))?;
        need(mark(room, &w) == mark_, OTHER)?;
        let shown = self.phone.shown.get(&(phone.to_string(), wish.to_string()));
        need(shown.is_some_and(|(m, until)| m == mark_ && *until > now_ms()), LATE)?;
        let plan = w.id.strip_prefix("plan-").map(String::from);
        let title = w.title.clone();
        match plan {
            Some(t) => self.act(id, &t, if yes { TaskAct::Approve } else { TaskAct::Stop })?,
            None => self.answer_wish(id, wish, yes, false)?,
        }
        self.pressed(phone, key);
        self.note_phone(phone, id, if yes { "yes" } else { "no" }, &title);
        Ok(())
    }
    pub fn phone_stop(&mut self, phone: &str, id: &str, key: &str) -> Told<usize> {
        self.phone_may(phone, Some(Right::Stop))?;
        let room = self.seen_by_phone(id)?;
        let on: Vec<String> = room
            .tasks
            .iter()
            .filter(|t| matches!(t.status, TaskState::Running | TaskState::Queued | TaskState::Approve))
            .map(|t| t.id.clone())
            .collect();
        let turns: Vec<String> = at_once(room).filter(|q| q.task.is_none()).map(|q| q.id.clone()).collect();
        if self.pressed(phone, key) {
            return Ok(0);
        }
        let mut n = 0;
        for t in &on {
            n += usize::from(self.act(id, t, TaskAct::Stop).is_ok());
        }
        for q in &turns {
            n += usize::from(self.stop(id, q).is_ok());
        }
        if n > 0 {
            self.note_phone(phone, id, "stop", "");
        }
        Ok(n)
    }
    pub fn phone_stop_all(&mut self, phone: &str, key: &str) -> Told<usize> {
        self.phone_may(phone, Some(Right::Stop))?;
        if self.pressed(phone, key) {
            return Ok(0);
        }
        Ok(self.stop_all())
    }
    /// The project's record says that it came from there.
    fn note_phone(&mut self, phone: &str, id: &str, what: &str, note: &str) {
        let name = self.set.phones.iter().find(|d| d.id == phone).map_or(String::new(), |d| d.name.clone());
        self.with(id, |s, room| {
            s.deed(room, Some(Who::User), "phone", what, &format!("{name} {note}"), None, None);
            s.save(room);
        });
        self.settle();
    }
    /// For a test: the time to answer goes by.
    #[doc(hidden)]
    pub fn age_phone_wishes(&mut self) {
        self.phone.shown.values_mut().for_each(|x| x.1 = now_ms() - 1);
    }
}
