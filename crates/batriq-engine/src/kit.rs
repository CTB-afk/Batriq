//! Skills in a task: what is offered, what is chosen, who reads them first, and what was learned from the work.
use crate::desk::{cut, name};
use crate::*;
use batriq_core::answers::{Judged, Picked, Proposal as Idea};
use batriq_core::memory::secret;
use batriq_core::model::{Goal, GoalState, GoalType, Near, OutTool, RoomKit, RoomTool, Slip, TaskKit, Tool};
use batriq_core::prompts::{self, Aid, Choice};
use batriq_core::shelf::{MAX_MEDIUM, MAX_READY, ReadyUse, SURE, Taken, asked_for, basics, kit_most};
use batriq_core::skills::{Card, Helped, Known, Mistake, Outcome, Past, Proposal, Sight, Use};
use batriq_core::text::head;

/// What the owner does with the skills of the team.
#[derive(Debug, Clone, PartialEq)]
pub enum SkillAct {
    Add(Value),
    Edit(String, Value),
    Back(String, u32),
    Set(String, bool),
    Remove(String),
    Restore(String),
    /// His yes to a proposal, with his own changes, or into a skill he has.
    Accept {
        id: String,
        draft: Option<Value>,
        into: Option<String>,
    },
    Refuse(String),
    Past(String, bool),
    Forget(String),
    ShelfSet(String, bool),
    ShelfPack(String, bool),
    ShelfDrop(String),
    /// Leaves a subject he asked them to cover. The skills that came from it stay.
    DropChat(String),
}
/// How a list of what the library has nothing for begins.
const LACKS: &str = "ما عندي في المكتبة مهارة لهذا:";

impl Rooms {
    pub fn skill(&mut self, a: SkillAct) -> Told<()> {
        let (k, shelf) = (&mut self.skills, &mut self.shelf);
        let mine = !matches!(a, SkillAct::ShelfSet(..) | SkillAct::ShelfPack(..) | SkillAct::ShelfDrop(..));
        let done = match &a {
            SkillAct::Add(d) => k.add(d),
            SkillAct::Edit(id, d) => k.edit(id, d),
            SkillAct::Back(id, v) => k.back(id, *v),
            SkillAct::Set(id, on) => k.set(id, *on),
            SkillAct::Remove(id) => k.remove(id),
            SkillAct::Restore(id) => k.restore(id),
            SkillAct::Accept { id, draft, into } => k.accept(id, draft.as_ref(), into.as_deref()),
            SkillAct::Refuse(id) => k.refuse(id),
            SkillAct::Past(id, on) => k.set_past(id, *on),
            SkillAct::Forget(id) => {
                k.drop_past(id);
                Ok(())
            }
            SkillAct::ShelfSet(id, on) => shelf.set(id, *on),
            SkillAct::ShelfPack(key, on) => shelf.set_pack(key, *on),
            SkillAct::ShelfDrop(key) => shelf.drop_pack(key),
            SkillAct::DropChat(id) => k.drop_chat(id).map_err(|e| e.text),
        };
        done.map_err(UserError::new)?;
        if mine {
            self.dirty.skills = true;
        } else {
            self.dirty.shelf = true;
        }
        self.settle();
        Ok(())
    }

    /// His yes to all that came from one subject: how many were taken, and how many are left for him to look at.
    pub fn accept_all(&mut self, chat: &str) -> (usize, usize) {
        self.change_skills(|k| k.accept_all(chat))
    }
    /// Changes something of what the team knows, and saves it.
    pub fn change_skills<T>(&mut self, f: impl FnOnce(&mut Skills) -> T) -> T {
        let r = f(&mut self.skills);
        self.dirty.skills = true;
        self.settle();
        r
    }
    pub fn change_shelf<T>(&mut self, f: impl FnOnce(&mut Shelf) -> T) -> T {
        let r = f(&mut self.shelf);
        self.dirty.shelf = true;
        self.settle();
        r
    }
    /// Before the first word of a task: what do we already know about work like this?
    pub(crate) fn look_back(&mut self, room: &mut Room, t: usize) {
        let task = &room.tasks[t];
        if task.past.is_some() {
            return;
        }
        let found = self.skills.search(&task.text, Some(&self.at(room)), Some(&task.id), 3);
        let one = |f: &batriq_core::skills::Found| {
            let p = &f.past;
            json!({ "id": p.id, "title": p.title, "mine": f.mine, "text": p.text, "decisions": p.decisions, "errors": p.errors, "result": p.result })
        };
        room.tasks[t].past = Some(found.iter().map(one).collect());
        if found.is_empty() {
            return;
        }
        let ids: Vec<String> = found.iter().map(|f| f.past.id.clone()).collect();
        let task = room.tasks[t].id.clone();
        let by = Helped { room: Some(room.id.clone()), title: name(room), task: task.clone(), ..Default::default() };
        self.skills.helped(&ids, by);
        self.dirty.skills = true;
        let titles = join(found.iter().map(|f| format!("«{}»", f.past.title)), " و");
        let errors = match found.iter().map(|f| f.past.errors.len()).sum::<usize>() {
            0 => String::new(),
            1 => " معهم الآن خطأ سابق واحد حتى لا تتكرر.".into(),
            n => format!(" معهم الآن أخطاء سابقة عددها {n} حتى لا تتكرر."),
        };
        let text = format!("رجعنا لخبراتنا قبل ما نبدأ، ولقينا ما يفيد في: {titles}.{errors}");
        self.say(room, Who::App, text, json!({ "task": task, "learned": true }));
    }
    /// The library as one request sees it: what this project already works by first, and without what was found unfit for it.
    pub(crate) fn offer_skills(&self, text: &str, room: Option<&Room>, needs: &[String]) -> Vec<Card> {
        let kit = room.and_then(|r| r.kit.as_ref());
        let out = |id: &str| kit.is_some_and(|k| k.out.iter().any(|x| x.id == id));
        let mut near: Vec<Card> = if needs.is_empty() {
            vec![]
        } else {
            self.shelf.seek(needs, text, 3).into_iter().take(14).map(|x| x.0).collect()
        };
        for m in self.shelf.menu(text, if near.len() > 5 { 10 } else { 20 }) {
            if !near.iter().any(|x| x.id == m.id) {
                near.push(m);
            }
        }
        near.retain(|m| self.called(text, &m.id) || !out(&m.id));
        let list = kit.map_or(&[][..], |k| &k.list);
        let known = list.iter().filter(|x| x.from == "ready" && !near.iter().any(|m| m.id == x.id));
        let known = known.filter_map(|x| self.shelf.get(&x.id)).filter(|s| s.on);
        let known: Vec<Card> = known.map(|s| Card { near: 1.0, ..self.shelf.card(s) }).collect();
        self.skills.menu(text, 48).into_iter().chain(known).chain(near).collect()
    }
    fn called(&self, text: &str, id: &str) -> bool {
        let own = self.skills.get(id).and_then(|s| s.now()).is_some_and(|c| asked_for(text, &c.name));
        own || self.shelf.get(id).is_some_and(|s| asked_for(text, &s.en) || asked_for(text, &s.name))
    }
    /// Shows the list to whoever chooses from it, and remembers in which order.
    pub(crate) fn shown(&self, room: &mut Room, t: usize, l: &[Card]) -> Vec<Choice> {
        room.tasks[t].menu =
            Some(l.iter().map(|m| Near { id: m.id.clone(), near: m.near, ..Default::default() }).collect());
        l.iter().map(|m| Choice { name: m.name.clone(), when: m.when.clone() }).collect()
    }
    /// The skills of a task as a member reads them.
    pub(crate) fn aids(&self, t: &Task) -> Vec<Aid> {
        let one =
            |s: &Tool| serde_json::to_value(s).ok().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
        t.skills.iter().flatten().map(one).collect()
    }
    /// Before the plan, one who did not choose the list reads the ready skills in it. What does not suit the project is left out. True while he reads.
    pub(crate) fn fitting(&mut self, room: &mut Room, t: usize, crew: &[Who], base: &Turn) -> Act<bool> {
        let task = &room.tasks[t];
        let Some(k) = task.kit.as_ref().filter(|k| !k.done) else { return Ok(false) };
        let read = |s: &Tool| room.kit.as_ref().is_some_and(|r| r.list.iter().any(|x| x.id == s.id && x.by.is_some()));
        let new = task.skills.iter().flatten().any(|s| s.from == "ready" && !read(s));
        let mut can = crew.iter().copied().filter(|m| self.auto(*m) && self.free(*m) && !k.tried.contains(m));
        let who = can.clone().find(|m| Some(*m) != k.from).or(can.next());
        let Some(who) = who.filter(|_| !task.small && new) else {
            if let Some(k) = &mut room.tasks[t].kit {
                k.done = true;
            }
            self.keep_kit(room, t);
            return Ok(false);
        };
        let prompt = prompts::kit(&self.desk(room), who, task, &self.aids(task)).map_err(broke)?;
        self.start(room, Turn { kind: Kind::Kit, member: Some(who), prompt, images: vec![], ..base.clone() })?;
        Ok(true)
    }
    pub(crate) fn skills_read(&mut self, room: &mut Room, t: usize, by: Who, judged: &[Judged]) {
        let task = &mut room.tasks[t];
        let mut l = task.skills.take().unwrap_or_default();
        // his own skills stay: he approved each of them
        let bad: Vec<&Judged> = judged.iter().filter(|x| !x.ok && l[x.at].from == "ready").collect();
        let out: Vec<OutTool> = bad
            .iter()
            .map(|x| OutTool {
                id: l[x.at].id.clone(),
                name: l[x.at].name.clone(),
                why: x.why.clone(),
                by: Some(by),
                ..Default::default()
            })
            .collect();
        for x in judged.iter().filter(|x| x.ok && !x.why.is_empty()) {
            if l[x.at].from == "ready" {
                l[x.at].why = x.why.clone();
            }
        }
        let l: Vec<Tool> =
            l.into_iter().enumerate().filter(|(i, _)| !bad.iter().any(|x| x.at == *i)).map(|x| x.1).collect();
        let ready = dashes(l.iter().filter(|s| s.from == "ready").map(|s| reason(&s.name, &s.why)));
        task.skills = Some(l);
        let k = task.kit.get_or_insert_default();
        (k.by, k.done) = (Some(by), true);
        k.out.extend(out.iter().cloned());
        let id = task.id.clone();
        self.keep_kit(room, t);
        let text = parts(
            [
                Some(if ready.is_empty() {
                    "قرأت المهارات الجاهزة، وما فيها شيء يصلح لمشروعك. نشتغل بدونها.".to_string()
                } else {
                    format!("قرأت المهارات الجاهزة قبل ما نشتغل بها، وتصلح لمشروعك:\n{ready}")
                }),
                (!out.is_empty()).then(|| {
                    format!("شلت من القائمة:\n{}", dashes(out.iter().map(|x| format!("{}: {}", x.name, x.why))))
                }),
            ],
            "\n\n",
        );
        self.say(room, by, text, json!({ "task": id, "learned": true }));
    }
    /// The list of the project itself: what its tasks work by, who read it, and what stays out and why.
    pub(crate) fn keep_kit(&mut self, room: &mut Room, t: usize) {
        let task = &room.tasks[t];
        let old = room.kit.take().unwrap_or_default();
        let (mine, kit) = (task.skills.as_deref().unwrap_or(&[]), task.kit.as_ref());
        let mut out: IndexMap<String, OutTool> = old.out.into_iter().map(|x| (x.id.clone(), x)).collect();
        for x in kit.iter().flat_map(|k| &k.out) {
            out.insert(x.id.clone(), OutTool { at: now(), ..x.clone() });
        }
        let mut out: Vec<OutTool> = out.into_values().filter(|x| !mine.iter().any(|s| s.id == x.id)).collect();
        keep_last(&mut out, 40);
        let mut list: IndexMap<String, RoomTool> = old.list.into_iter().map(|x| (x.id.clone(), x)).collect();
        for s in mine {
            let was = list.get(&s.id);
            let read = kit.and_then(|k| k.by).filter(|_| s.from == "ready");
            let new = RoomTool {
                id: s.id.clone(),
                name: s.name.clone(),
                from: s.from.clone(),
                why: s.why.clone(),
                at: was.map_or_else(now, |w| w.at.clone()),
                by: read.or(was.and_then(|w| w.by)),
                ..Default::default()
            };
            list.insert(s.id.clone(), new);
        }
        let mut list: Vec<RoomTool> = list.into_values().filter(|x| !out.iter().any(|o| o.id == x.id)).collect();
        keep_last(&mut list, 30);
        room.kit = Some(RoomKit { list, out, ..Default::default() });
    }
    /// The skills this task works with, as they are now: a later change to a skill does not change work under way.
    pub(crate) fn equip(&mut self, room: &mut Room, t: usize, picked: Option<&[Picked]>) {
        struct Pick {
            id: String,
            why: String,
        }
        let task = &room.tasks[t];
        let menu = task.menu.clone().unwrap_or_default();
        let own = |id: &str| self.skills.get(id).is_some();
        let mut l: Vec<Pick> = match picked {
            Some(p) => p.iter().map(|x| Pick { id: menu[x.at].id.clone(), why: x.why.clone() }).collect(),
            None => [true, false]
                .into_iter()
                .flat_map(|mine| {
                    let least = if mine { 2.0 } else { 3.0 };
                    let mut l: Vec<&Near> = menu.iter().filter(|m| own(&m.id) == mine && m.near >= least).collect();
                    l.sort_by(|a, b| b.near.total_cmp(&a.near));
                    l.truncate(2);
                    l
                })
                .map(|m| Pick { id: m.id.clone(), why: "أقرب المهارات لكلمات الطلب".into() })
                .collect(),
        };
        // What he named is not left to anybody's choice. A long request has words of many skills in it, and that is not naming them.
        for m in menu.iter().filter(|m| self.called(&task.text, &m.id)) {
            if !l.iter().any(|x| x.id == m.id) {
                l.insert(0, Pick { id: m.id.clone(), why: "ذكرتها أنت باسمها".into() });
            }
        }
        // A request one can lay out alone was planned from the short list he was shown. What he said he needs is looked for in the whole shelf, and only a close match joins.
        if task.small && !task.needs.is_empty() {
            let gone = |id: &str| room.kit.as_ref().is_some_and(|k| k.out.iter().any(|x| x.id == id));
            for (m, need) in self.shelf.seek(&task.needs, &task.text, 1) {
                if m.near >= 3.0 + SURE && !l.iter().any(|x| x.id == m.id) && !gone(&m.id) {
                    l.push(Pick { id: m.id, why: format!("بحثنا عنها لأن العمل يحتاج: {need}") });
                }
            }
        }
        // named twice, the later reason stands in the earlier place
        let mut once: IndexMap<String, String> = IndexMap::new();
        for x in l {
            once.insert(x.id, x.why);
        }
        let most = match (task.small, task.size) {
            (true, Some(batriq_core::model::Size::Medium)) => MAX_MEDIUM,
            (true, _) => MAX_READY,
            _ => kit_most(task.reqs.iter().flatten().count()),
        };
        let (mut have, mut taken, mut out): (Vec<Tool>, Vec<Taken>, Vec<OutTool>) = (vec![], vec![], vec![]);
        for (id, why) in once {
            if let Some(s) = self.skills.get(&id) {
                if s.on
                    && s.gone.is_none()
                    && let Some(c) = self.skills.card_of(&id)
                {
                    have.push(tool(&c, why, None));
                }
                continue;
            }
            let Some(s) = self.shelf.get(&id).filter(|s| s.on) else { continue };
            if let Some(why) = self.shelf.unfit(&id, &task.text, &taken) {
                out.push(OutTool { id, name: s.name.clone(), why, ..Default::default() });
            } else if taken.len() < most {
                let guide = self.shelf.guide(&id);
                let mut tool = tool(&self.shelf.card(s), why, Some(guide));
                tool.more.insert("url".into(), s.url.clone().into());
                have.push(Tool { en: Some(s.en.clone()), slug: Some(s.slug.clone()), ..tool });
                taken.push(Taken {
                    name: s.name.clone(),
                    en: s.en.clone(),
                    slug: s.slug.clone(),
                    when: s.when.clone(),
                });
            }
        }
        let saw = menu.iter().filter_map(|m| self.shelf.get(&m.id).filter(|_| !own(&m.id)).map(|s| s.name.clone()));
        let saw = saw.take(60).collect();
        let line = |s: &Tool| {
            let from =
                if s.from == "ready" { "جاهزة".into() } else { format!("الإصدار {}", s.v.unwrap_or(1)) };
            reason(&format!("{} ({from})", s.name), &s.why)
        };
        let text = parts(
            [
                (!have.is_empty()).then(|| format!("المهارات في هذه المهمة:\n{}", dashes(have.iter().map(line)))),
                (!out.is_empty()).then(|| {
                    let l = out.iter().map(|x| format!("{}: {}", x.name, x.why));
                    format!("استبعدها التطبيق بعد فحصها:\n{}", dashes(l))
                }),
            ],
            "\n\n",
        );
        let any_out = !out.is_empty();
        let task = &mut room.tasks[t];
        task.skills = Some(have);
        task.kit = Some(TaskKit { out, saw, ..Default::default() });
        task.menu = None;
        let id = task.id.clone();
        if any_out {
            self.keep_kit(room, t);
        }
        if !text.is_empty() {
            self.say(room, Who::App, text, json!({ "task": id, "learned": true }));
        }
    }

    // ---- what they learned ----
    /// Each piece gets the skill its kind is always done by, and the closest one of the whole library to what the plan says it needs, for itself alone: nobody else reads them. `only`: that piece, when it is handed out, in case he has added one since.
    pub(crate) fn fit_pieces(&mut self, room: &mut Room, t: usize, only: Option<usize>) {
        let task = &room.tasks[t];
        let mut have = task.skills.clone().unwrap_or_default();
        let gone = |id: &str| room.kit.as_ref().is_some_and(|k| k.out.iter().any(|x| x.id == id));
        let mut taken: Vec<Taken> = have.iter().filter(|s| s.from == "ready").map(taken_of).collect();
        let (mut new, mut told): (Vec<(usize, usize)>, Vec<String>) = (vec![], vec![]);
        let mut lacks: Vec<String> = vec![];
        for (g, x) in task.goals.iter().enumerate().filter(|(i, _)| only.is_none_or(|n| n == *i)) {
            if x.what != GoalType::File || x.status != GoalState::Todo || x.tries > 0 {
                continue;
            }
            let basic = basics(x.path()).filter(|_| !x.light);
            let wants = basic.map(|w| (w, true)).into_iter().chain(Some((x.expert.as_str(), false)));
            for (want, basic) in wants.filter(|w| !w.0.trim().is_empty()) {
                // his own come first: he added them for this
                let own =
                    self.skills.menu(want, 1).into_iter().next().filter(|m| !basic && m.near >= 2.0 && !gone(&m.id));
                if let Some(c) = own {
                    let why = format!("يحتاجها «{}»", x.title);
                    let at = have.iter().position(|s| s.id == c.id).unwrap_or_else(|| {
                        told.push(reason(&c.name, &why));
                        have.push(tool(&c, why, None));
                        have.len() - 1
                    });
                    new.push((g, at));
                    continue;
                }
                let l = self.shelf.seek(&[want.to_string()], &task.text, 1);
                // near it, and not close enough, is not given to anybody unasked
                let Some((m, _)) = l.into_iter().next().filter(|m| m.0.near >= 3.0 + SURE) else {
                    let said = |m: &Message| m.text.contains(LACKS) && m.text.contains(want);
                    if !basic && !room.messages.iter().any(said) {
                        lacks.push(format!("{want}، ويحتاجها «{}»", x.title));
                    }
                    continue;
                };
                if let Some(at) = have.iter().position(|s| s.id == m.id) {
                    new.push((g, at));
                    continue;
                }
                let Some(s) = self.shelf.get(&m.id).filter(|s| s.on && !gone(&s.id) && told.len() < 8) else {
                    continue;
                };
                if self.shelf.unfit(&m.id, &task.text, &taken).is_some() {
                    continue;
                }
                let why = if basic {
                    "أساس لهذا النوع من الملفات".into()
                } else {
                    format!("يحتاجها «{}»", x.title)
                };
                told.push(reason(&s.name, &why));
                let mut one = tool(&self.shelf.card(s), why, Some(self.shelf.guide(&m.id)));
                one.more.insert("url".into(), s.url.clone().into());
                let one = Tool { en: Some(s.en.clone()), slug: Some(s.slug.clone()), ..one };
                taken.push(taken_of(&one));
                new.push((g, have.len()));
                have.push(one);
            }
        }
        if new.is_empty() && lacks.is_empty() {
            return;
        }
        let task = &mut room.tasks[t];
        // a plan that gave nobody a list of his own meant all of them for everybody: that stays so
        let common = !new.is_empty() && task.goals.iter().all(|g| g.skills.is_empty());
        let common = if common { task.skills.iter().flatten().count() } else { 0 };
        for (g, at) in new {
            let label = format!("S{}", at + 1);
            let l = &mut task.goals[g].skills;
            if !l.contains(&label) {
                l.push(label);
            }
        }
        for g in &mut task.goals {
            let all = (1..=common).map(|n| format!("S{n}"));
            g.skills = unique(std::mem::take(&mut g.skills).into_iter().chain(all));
        }
        task.skills = Some(have);
        // said once, with the plan: the work does not wait for him
        lacks.truncate(if only.is_some() { 0 } else { 4 });
        let text = parts(
            [
                (!told.is_empty()).then(|| {
                    format!("اخترت من المكتبة مهارة لكل جزء، وتصل لمن يكتبه ويراجعه فقط:\n{}", dashes(told))
                }),
                (!lacks.is_empty()).then(|| {
                    format!("{LACKS}\n{}\nيفضل تجيب لي مهارة عنه من صفحة المهارات حتى يطلع أحسن. ما نوقف الشغل: نكمل بخبرتنا، وإذا أضفتها يستخدمها كل جزء ما بدأ.", dashes(lacks))
                }),
            ],
            "\n\n",
        );
        if !text.is_empty() {
            let id = task.id.clone();
            self.say(room, Who::App, text, json!({ "task": id, "learned": true }));
        }
    }
    /// The record of finished work. No model writes the facts in it; causes are the auditor's words about errors the app had already written down.
    pub(crate) fn experience(&mut self, room: &mut Room, t: usize) {
        settle_slips(&mut room.tasks[t]);
        let (title, key, task) = (name(room), self.at(room), &room.tasks[t]);
        let at = task.ended.clone().unwrap_or_else(now);
        let result = measure(task);
        let ruled = task.disputes.iter().flatten().map(|d| format!("{}: {}", d.point, d.ruling));
        let answered = task.answered.iter().flatten().map(|a| format!("{} {}", a.text, a.pick));
        let decisions =
            task.agreed.iter().flatten().cloned().chain(ruled).chain(answered).chain(task.decisions.iter().cloned());
        let decisions = decisions.map(|x| cut(&x, 240)).filter(|x| !x.is_empty() && !secret(x)).take(10).collect();
        let clean = |s: &&Slip| !secret(&format!("{} {} {}", s.what, s.cause, s.fix));
        let errors = task.slips.iter().filter(clean).take(12).map(|s| Mistake {
            what: cut(&s.what, 260),
            place: cut(&s.place, 120),
            by: s.by,
            from: s.from,
            kind: s.kind.clone(),
            cause: s.cause.clone(),
            fix: s.fix.clone(),
            solved: s.solved,
            ..Default::default()
        });
        self.skills.record(Past {
            id: task.id.clone(),
            room: Some(room.id.clone()),
            key: Some(key),
            title: title.clone(),
            at: at.clone(),
            text: if secret(&task.text) { cut(&title, 80) } else { cut(&task.text, 400) },
            decisions,
            errors: errors.collect(),
            skills: task
                .skills
                .iter()
                .flatten()
                .map(|s| Known { id: s.id.clone(), name: s.name.clone(), v: s.v, ..Default::default() })
                .collect(),
            result: result.clone(),
            ..Default::default()
        });
        for (i, s) in task.skills.iter().flatten().enumerate() {
            let label = format!("S{}", i + 1);
            if s.from == "ready" {
                self.shelf.used(
                    &s.id,
                    ReadyUse {
                        task: task.id.clone(),
                        title: title.clone(),
                        room: Some(room.id.clone()),
                        at: at.clone(),
                        ..Default::default()
                    },
                );
                self.dirty.shelf = true;
                continue;
            }
            let mine: Vec<&Goal> =
                task.goals.iter().filter(|g| g.skills.is_empty() || g.skills.contains(&label)).collect();
            let his = |x: &&Slip| x.kind == "browser" || mine.iter().any(|g| Some(&g.id) == x.goal.as_ref());
            let seen = mine.iter().flat_map(|g| {
                g.kept.iter().filter(|k| k.id == label).map(|k| Sight {
                    goal: g.title.clone(),
                    by: g.by,
                    from: g.checked_by,
                    ok: k.ok,
                    note: k.note.clone(),
                    ..Default::default()
                })
            });
            let u = Use {
                task: task.id.clone(),
                title: title.clone(),
                room: Some(room.id.clone()),
                at: at.clone(),
                v: s.v,
                why: s.why.clone(),
                done: result.done,
                goals: result.goals,
                first: result.first,
                reqs: result.reqs,
                tried: result.tried,
                faults: result.faults,
                pressed: result.pressed,
                slips: task.slips.iter().filter(his).count(),
                seen: seen.take(8).collect(),
                ..Default::default()
            };
            self.skills.used(&s.id, u);
        }
        self.dirty.skills = true;
    }
    /// A new skill, or a change to one, needs proof the app itself can point at. Without it the owner is not bothered.
    pub(crate) fn suggest(&mut self, room: &mut Room, t: usize, k: &Idea, by: Who) {
        settle_slips(&mut room.tasks[t]);
        let (title, task) = (name(room), &room.tasks[t]);
        let m = measure(task);
        let done = task.complete == Some(true);
        let cited: Vec<&Slip> = k.errors.iter().filter_map(|n| task.slips.get(*n)).filter(|s| s.solved).collect();
        let errors = cited.iter().map(|s| {
            let from = if s.kind == "browser" {
                " (رآه المتصفح)".into()
            } else {
                format!(" (رفضه {})", s.from.map_or("", Who::name))
            };
            format!("خطأ حصل وانحل: {}{from}", s.what)
        });
        let clean = m.tried && m.faults == 0;
        let judged = task.goals.iter().any(|g| g.done() && g.checked_by.is_some_and(|c| Some(c) != g.by));
        let (mut proof, mut skill): (Vec<String>, Option<String>) = (vec![], None);
        match (k.improve, k.at) {
            (false, _) => {
                if done && m.faults == 0 && (clean || judged) {
                    let (met, reqs) = m.reqs.unwrap_or_default();
                    if reqs > 0 {
                        proof.push(format!("تحقق {met} من {reqs} متطلباً"));
                    }
                    proof.push(format!("قُبل {} من {} من المهام في أول مراجعة", m.first, m.goals.unwrap_or_default().1));
                    if clean {
                        proof.push(format!("فُتحت الصفحة في المتصفح بلا أخطاء، مع {} ضغطة", m.pressed));
                    }
                    proof.extend(errors);
                }
            }
            (true, at) => {
                let s = at.and_then(|at| task.skills.iter().flatten().nth(at));
                let old = s.and_then(|s| self.skills.get(&s.id));
                let hard = old.and_then(|s| s.uses.iter().rev().find(|u| u.task != task.id && u.slips > 0));
                skill = Some(s.map_or_else(|| "-".into(), |s| s.id.clone()));
                if !cited.is_empty() {
                    proof = errors.collect();
                } else if let Some(u) = hard.filter(|_| done && m.slips == 0) {
                    proof =
                        vec![format!("في «{}» حصلت أخطاء عددها {} مع هذه المهارة، وهنا لم يحصل شيء", u.title, u.slips)];
                }
            }
        }
        let mut draft = k.draft.clone();
        let read: Vec<&Fact> = task.study.iter().flat_map(|s| &s.found).filter(|f| f.state != "closed").collect();
        if skill.is_none() && !read.is_empty() {
            draft["facts"] = json!(read);
        }
        let id = task.id.clone();
        let p = Proposal {
            skill: skill.clone(),
            why: k.why.clone(),
            proof: proof.into_iter().map(Value::from).collect(),
            by: Some(by),
            room: Some(room.id.clone()),
            title: Some(title),
            task: Some(id.clone()),
            ..Default::default()
        };
        let text = match self.skills.propose(p, &draft) {
            Err(why) => {
                let what = if skill.is_some() { "تعديل مهارة" } else { "مهارة جديدة" };
                (Who::App, format!("اقترح {} {what}، ولم أعرضه عليك: {why}.", by.name()))
            }
            Ok(()) => {
                self.dirty.skills = true;
                let old = skill.and_then(|id| self.skills.get(&id)?.now().map(|v| v.name.clone()));
                let what = match old {
                    Some(name) => format!("عندي تحسين لمهارة «{name}»"),
                    None => format!("تعلمت من هذا الشغل مهارة: «{}»", head(draft["name"].as_str().unwrap_or(""), 80)),
                };
                (by, format!("{what}. تنتظر موافقتك في صفحة المهارات."))
            }
        };
        self.say(room, text.0, text.1, json!({ "task": id, "learned": true }));
    }
}
fn taken_of(s: &Tool) -> Taken {
    let or = |x: &Option<String>| x.clone().unwrap_or_default();
    Taken { name: s.name.clone(), en: or(&s.en), slug: or(&s.slug), when: s.when.clone() }
}
pub(crate) fn reason(name: &str, why: &str) -> String {
    if why.is_empty() { name.to_string() } else { format!("{name}: {why}") }
}
/// A skill as one task keeps it, with all a member needs to read of it.
fn tool(c: &Card, why: String, guide: Option<String>) -> Tool {
    let mut more = Map::new();
    if !c.facts.is_empty() {
        more.insert("facts".into(), json!(c.facts));
    }
    if let Some(g) = guide {
        more.insert("guide".into(), g.into());
    }
    Tool {
        id: c.id.clone(),
        name: c.name.clone(),
        area: c.area.clone(),
        from: c.from.clone(),
        v: Some(c.v),
        why,
        when: c.when.clone(),
        steps: c.steps.clone(),
        avoid: c.avoid.clone(),
        more,
        ..Default::default()
    }
}
/// Something went wrong and somebody saw it: written down when it happens, by the app.
pub(crate) fn slip(t: &mut Task, s: Slip) {
    if t.slips.len() < 30 && !t.slips.iter().any(|x| x.what == s.what && x.goal == s.goal) {
        t.slips.push(Slip { at: now(), ..s });
    }
}
pub(crate) fn settle_slips(t: &mut Task) {
    let tried = t.trial.as_ref().filter(|x| x.skipped.is_none());
    for s in &mut t.slips {
        s.solved = if s.kind == "browser" {
            tried.is_some_and(|x| !x.faults.iter().any(|f| f.text == s.what))
        } else if s.kind == "tests" {
            t.tested.as_ref().is_some_and(|x| x.runs.iter().any(|r| r.command == s.place && r.ok == Some(true)))
        } else {
            t.goals.iter().find(|g| Some(&g.id) == s.goal.as_ref()).is_some_and(Goal::done)
        };
    }
}
pub(crate) fn measure(t: &Task) -> Outcome {
    let done: Vec<&Goal> = t.goals.iter().filter(|g| g.done()).collect();
    let reqs = t.reqs.as_deref().unwrap_or(&[]);
    let trial = t.trial.as_ref();
    Outcome {
        done: t.status == TaskState::Done,
        goals: Some((done.len(), t.goals.len())),
        first: done.iter().filter(|g| g.tries == 0).count(),
        reqs: Some((reqs.iter().filter(|r| r.ok == Some(true)).count(), reqs.len())),
        tried: trial.is_some_and(|x| x.skipped.is_none()),
        faults: trial.map_or(0, |x| x.faults.len()),
        pressed: trial.map_or(0, |x| x.pressed),
        slips: t.slips.len(),
        ..Default::default()
    }
}
