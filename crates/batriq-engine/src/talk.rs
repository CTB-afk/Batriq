//! The talk before the plan, and looking things up before it.
use crate::rights::{For, May};
use crate::step::of;
use crate::*;
use batriq_core::alike::words;
use batriq_core::experts::critic;
use batriq_core::model::{Chat, Op, Said, Size, Study};
use batriq_core::prompts::{self, ANGLES, Choice, Files, First, adds};

/// They answer each other this many times at most.
const TALK: u32 = 6;

impl Rooms {
    /// He asked only for what they think. Everything they said becomes one text, and no file is touched.
    pub(crate) fn sum_up(&mut self, room: &mut Room, t: usize, crew: &[Who], base: &Turn) -> Act {
        let his = of(&room.tasks[t]);
        if at_once(room).chain(&room.waiting).any(|q| his(q) && q.kind == Kind::Sum) {
            return Ok(());
        }
        let task = &room.tasks[t];
        match &task.opinions[..] {
            [] => {
                room.tasks[t].heard.clear(); // they are asked again when he goes on
                self.pause(room, t, "ما وصل رأي أي أحد منهم. اضغط أكمل ونسألهم مرة ثانية.", None);
            }
            // one voice needs no summary
            [one] => {
                let (who, text) = (one.member.unwrap_or(Who::App), one.text.clone());
                self.concluded(room, t, who, text, false);
                self.save(room);
                self.later.push_back(Later::Ended(room.id.clone()));
            }
            _ => {
                let Some(lead) = self.lead(room, task, &task.passed) else {
                    self.wait_for(room, t, crew);
                    return Ok(());
                };
                let prompt = prompts::sum(&self.desk(room), lead, task).map_err(broke)?;
                self.start(room, Turn { kind: Kind::Sum, member: Some(lead), prompt, ..base.clone() })?;
            }
        }
        Ok(())
    }
    pub(crate) fn concluded(&mut self, room: &mut Room, t: usize, who: Who, text: String, say: bool) {
        let task = &mut room.tasks[t];
        if let Some(m) = task.meet.as_mut().filter(|m| say && m.pick.is_none()) {
            let (yes, no) = m.votes();
            m.minutes = Some(batriq_core::staff::Minutes { yes, no, ..batriq_core::staff::Minutes::read(&text) });
        }
        (task.report, task.status, task.ended) = (text.clone(), TaskState::Done, Some(now()));
        task.why.clear();
        let id = task.id.clone();
        if say {
            self.say(room, who, text, json!({ "task": id }));
        }
        self.finished(room, t);
    }
    /// Does this member look things up on his own website, with his opinion?
    pub(crate) fn site_web(&self, room: &Room, t: &Task, m: Who) -> bool {
        self.may(room, m, Op::Web, For { task: Some(&t.id), goal: None }) == May::Yes
            && self.can.source
            && self.set.study
            && !self.auto(m)
            && !t.small
            && t.pace != batriq_core::usage::Pace::Saver
            && t.from.is_none()
    }
    /// Everyone gives a view, then they answer each other, and go on only while somebody still objects.
    /// Programs speak first, so what the owner carries to a website already holds the others' words, and one reply from there is enough.
    /// True while somebody is speaking or is being waited for.
    pub(crate) fn discuss(&mut self, room: &mut Room, t: usize, crew: &[Who], base: &Turn, files: &Files) -> Act<bool> {
        let task = &room.tasks[t];
        let id = task.id.clone();
        let own: Vec<Who> = crew.iter().copied().filter(|m| self.auto(*m)).collect();
        let own = self.ranked(room, &own, None);
        let sites: Vec<Who> = crew.iter().copied().filter(|m| !self.auto(*m)).collect();
        let his = of(task);
        let view = |q: &Turn| his(q) && q.kind == Kind::Opinion;
        // the first to speak says how big it is; what one can lay out alone starts from his reply
        let only = task.mode.clone();
        let size = only.is_empty() && task.opinions.is_empty();
        // a review is of the files, and each one reads them himself
        let sources = if only == "review" { self.sources(room, files)? } else { vec![] };
        let limits = self.limits(room, None);
        let menu: Vec<Choice> = if size {
            let l = self.offer_skills(&task.text, Some(room), &[]);
            self.shown(room, t, &l)
        } else {
            vec![]
        };
        let speak = |s: &mut Self, room: &mut Room, m: Who, aside: bool| -> Act {
            let task = &room.tasks[t];
            let web = !size && s.site_web(room, task, m);
            // on a big request each one writes his view before seeing the others
            let alone = !size && (task.size == Some(Size::Large) || only == "review") && s.autonomous(m);
            let task = if alone { &Task { opinions: vec![], ..task.clone() } } else { task };
            let desk = if size { s.around(room, task) } else { s.desk(room) };
            let o = First { files: files.clone(), size, web, menu: &menu, limits: &limits };
            let prompt = if only.is_empty() {
                prompts::opinion(&desk, m, task, &o)
            } else {
                prompts::view(&desk, m, task, files, &sources)
            };
            let prompt = prompt.map_err(broke)?;
            s.start(room, Turn { kind: Kind::Opinion, member: Some(m), aside, size, prompt, ..base.clone() })?;
            Ok(())
        };
        let asked = |room: &Room, m: Who| {
            room.tasks[t].heard.contains(&m) || live(room).chain(&room.waiting).any(|q| view(q) && q.member == Some(m))
        };
        let mut due: Vec<Who> = own.iter().copied().filter(|m| !asked(room, *m) && self.free(*m)).collect();
        if !due.is_empty() {
            due.truncate(if size { 1 } else { due.len() });
            for (i, m) in due.into_iter().enumerate() {
                speak(self, room, m, i > 0)?;
            }
            return Ok(true);
        }
        if live(room).any(view) {
            return Ok(true);
        }
        let waited = |room: &Room| room.waiting.iter().any(|q| view(q) && !q.late);
        if !size || !waited(room) {
            for m in &sites {
                if !asked(room, *m) && self.free(*m) {
                    speak(self, room, *m, false)?;
                    if size {
                        break;
                    }
                }
            }
        }
        if waited(room) {
            return Ok(true);
        }
        let task = &room.tasks[t];
        if task.mode == "review" || unique(task.opinions.iter().map(|o| o.member)).len() < 2 {
            return Ok(false);
        }
        let quiet = task.debate.is_empty() && task.said.is_empty();
        // Everyone who spoke after the first had read him, and said whether he objects. When nobody does, there is nothing to settle.
        if quiet && task.same.is_none() && task.opinions[1..].iter().all(|o| o.ok == Some(true)) {
            room.tasks[t].same = Some("yes".into());
            let text = if only.is_empty() {
                "ما اعترض أحد على رأي زميله، فانتقلنا للخطة مباشرة."
            } else {
                "ما اعترض أحد على رأي زميله، فانتقلنا للخلاصة مباشرة."
            };
            self.say(room, Who::App, text, json!({ "task": id }));
        }
        // They all said the same thing: another round would only repeat it.
        let task = &room.tasks[t];
        if own.len() > 1 && quiet && sites.is_empty() && task.same.is_none() {
            let full = |x: &Said| words(&x.text).len() > 5;
            let first = [task.opinions[0].text.clone()];
            let same = task.opinions.iter().all(full) && !task.opinions[1..].iter().any(|x| adds(&x.text, &first));
            room.tasks[t].same = Some(if same { "yes" } else { "no" }.into());
            if same {
                let text = if only.is_empty() {
                    "آراؤهم متطابقة، فانتقلنا للخطة بدون جولة نقاش لا تضيف شيئاً."
                } else {
                    "آراؤهم متطابقة، فانتقلنا للخلاصة بدون جولة نقاش لا تضيف شيئاً."
                };
                self.say(room, Who::App, text, json!({ "task": id }));
            }
        }
        let task = &room.tasks[t];
        if task.same.as_deref() == Some("yes") {
            return Ok(false);
        }
        // They go on until nobody objects. It ends earlier only when a whole round brought nothing new: then the lead rules, with his reason, and the work goes on.
        let speakers: Vec<Who> = crew.iter().copied().filter(|m| self.autonomous(*m)).collect();
        if task.size == Some(Size::Large) && speakers.len() > 1 && !task.critic_set {
            let who = critic(&speakers, task.opinions[0].member, &self.past(room));
            (room.tasks[t].critic, room.tasks[t].critic_set) = (who, true);
            if let Some(m) = who {
                let text = format!("{} هو المعارض في هذا النقاش: يبحث عن أسباب فشل الفكرة قبل ما يعتمدونها.", m.name());
                self.say(room, Who::App, text, json!({ "task": id }));
            }
        }
        let most = if room.talks > 0 { room.talks.min(TALK) } else { TALK };
        let mut rounds = 2;
        for round in 2..=most {
            let task = &room.tasks[t];
            let against = if round > 2 { stands(task, &speakers, round) } else { vec![] };
            if round > 2 && (speakers.len() < 2 || against.is_empty()) {
                break;
            }
            let new = |d: &Said| {
                let mine = task.debate.iter().filter(|x| x.member == d.member && x.round < d.round);
                adds(&d.text, &mine.map(|x| x.text.clone()).collect::<Vec<_>>())
            };
            if round > 3 && !task.debate.iter().any(|d| d.round == round - 1 && new(d)) {
                break;
            }
            // whoever objects, and one who answers him; a round is said together
            let answers = speakers.iter().copied().find(|m| !against.contains(m));
            let speaks = |m: &Who| round == 2 || against.contains(m) || Some(*m) == answers;
            let on = |m: Option<Who>| {
                let mut l = at_once(room).chain(&room.waiting);
                l.any(|q| his(q) && q.kind == Kind::Debate && (m.is_none() || q.member == m))
            };
            let said = |m: Who| task.said.contains(&format!("{round}:{}", m.id()));
            let due = speakers.iter().copied().filter(speaks);
            let due: Vec<Who> = due.filter(|m| self.free(*m) && !said(*m) && !on(Some(*m))).collect();
            rounds = round;
            if !due.is_empty() {
                for (i, m) in due.into_iter().enumerate() {
                    let last = round == most;
                    let prompt =
                        prompts::debate(&self.desk(room), m, &room.tasks[t], last, round > 2).map_err(broke)?;
                    let aside = i > 0 || room.turn.is_some();
                    let q = Turn {
                        kind: Kind::Debate,
                        images: vec![],
                        member: Some(m),
                        round,
                        aside,
                        prompt,
                        ..base.clone()
                    };
                    self.start(room, q)?;
                }
                return Ok(true);
            }
            if on(None) {
                return Ok(true);
            }
        }
        let capped = room.talks > 0 && !stands(&room.tasks[t], &speakers, most + 1).is_empty();
        if (rounds > 2 || capped) && room.tasks[t].talked == 0 {
            let task = &mut room.tasks[t];
            task.talked = rounds;
            let left = stands(task, &speakers, TALK + 1);
            let text = if left.is_empty() {
                format!("اختلفوا، ثم اتفقوا بعد {rounds} جولات.")
            } else if !only.is_empty() {
                format!("تناقشوا {rounds} جولات، وبقي {} على رأيه. تلقى الخلاف كما هو في الخلاصة.", names(&left))
            } else if capped && rounds == most {
                task.sides = left.clone();
                format!(
                    "وصلوا لحد الجولات اللي اخترته ({most})، وبقي {} على رأيه. يُحسم الخلاف بالدليل ويُكتب سببه.",
                    names(&left)
                )
            } else {
                task.sides = unique(task.debate.iter().filter(|d| d.round > 2).filter_map(|d| d.member));
                format!(
                    "تناقشوا {rounds} جولات، وبقي {} على رأيه. يُحسم الخلاف بالدليل ويُكتب سببه، والشغل مكمّل.",
                    names(&left)
                )
            };
            self.say(room, Who::App, text, json!({ "task": id }));
        }
        Ok(false)
    }
    /// Before a project: each member who can work by himself looks things up from his own side. The app opens every source, and only then do they talk. True while it goes on.
    pub(crate) fn studying(&mut self, room: &mut Room, t: usize, crew: &[Who], base: &Turn) -> Act<bool> {
        let task = &room.tasks[t];
        if task.studied
            || !self.set.study
            || !self.can.source
            || task.small
            || task.pace == batriq_core::usage::Pace::Saver
            || task.from.is_some()
            || task.mode == "review"
        {
            return Ok(false);
        }
        let own: Vec<Who> =
            crew.iter().copied().filter(|m| self.alone_in(task, *m) && !self.blind_to_web(*m)).collect();
        // the first to speak says whether it is worth this
        let unheard = crew.iter().any(|m| self.free(*m) && !task.heard.contains(m));
        if task.study.is_none() && task.opinions.is_empty() && unheard && task.mode.is_empty() {
            return Ok(false);
        }
        if task.study.is_none() {
            let l: Vec<Who> = own.iter().copied().filter(|m| self.free(*m)).take(3).collect();
            let said: Vec<(Who, May)> = l.into_iter().map(|m| (m, self.wants(room, m, Op::Web, t, None))).collect();
            if said.iter().any(|x| x.1 == May::Ask) {
                return Ok(true);
            }
            let l: Vec<Who> = said.into_iter().filter(|x| x.1 == May::Yes).map(|x| x.0).collect();
            if l.is_empty() && !own.is_empty() {
                room.tasks[t].studied = true;
                return Ok(false);
            }
            let n = l.len();
            let angles = |i: usize| ANGLES.iter().enumerate().filter(move |(a, _)| a % n == i).map(|x| x.1.to_string());
            let share = l.iter().enumerate().map(|(i, m)| (*m, angles(i).collect())).collect();
            room.tasks[t].study = Some(Study { share, ..Default::default() });
        }
        let his = of(&room.tasks[t]);
        let on = |room: &Room, m: Option<Who>| {
            let mut l = live(room).chain(&room.waiting);
            l.any(|q| his(q) && q.kind == Kind::Study && (m.is_none() || q.member == m))
        };
        let study = room.tasks[t].study.clone().unwrap_or_default();
        let due = |m: &Who| own.contains(m) && self.free(*m) && !study.heard.contains(m) && !on(room, Some(*m));
        let due: Vec<Who> = study.share.keys().copied().filter(due).collect();
        if !due.is_empty() {
            for m in due {
                let angles = &study.share[&m];
                let skill = angles.iter().any(|a| a == ANGLES[1]);
                self.look_up(room, t, m, angles, skill, false, base)?;
            }
            return Ok(true);
        }
        if on(room, None) {
            // the slowest does not hold the others: what he brings later still reaches whoever writes
            if study.heard.is_empty() {
                return Ok(true);
            }
            let first = study.first.unwrap_or_else(now_ms);
            if study.first.is_none() {
                room.tasks[t].study.get_or_insert_default().first = Some(first);
                self.out.push(Do::After { ms: self.waits.study + 50, room: room.id.clone() });
            }
            if now_ms() - first < self.waits.study {
                return Ok(true);
            }
        }
        room.tasks[t].studied = true;
        self.studied(room, t);
        self.save(room);
        Ok(false)
    }
    #[allow(clippy::too_many_arguments)]
    fn look_up(
        &mut self,
        room: &mut Room,
        t: usize,
        m: Who,
        angles: &[String],
        skill: bool,
        look: bool,
        base: &Turn,
    ) -> Act {
        let prompt = prompts::study(&self.desk(room), m, &room.tasks[t], angles, skill, look).map_err(broke)?;
        let q = Turn { kind: Kind::Study, images: vec![], member: Some(m), aside: true, prompt, ..base.clone() };
        self.start(room, q)?;
        Ok(())
    }
    /// Facts the plan asked for, and nothing else: one looks them up while pictures are drawn. Files wait for him, up to a limit.
    pub(crate) fn looking(&mut self, room: &mut Room, t: usize, crew: &[Who], base: &Turn) -> Act<bool> {
        let task = &room.tasks[t];
        if task.look.is_empty() || task.studied || !self.set.study || !self.can.source || task.from.is_some() {
            return Ok(false);
        }
        if task.study.as_ref().is_some_and(|s| !s.heard.is_empty()) {
            room.tasks[t].studied = true;
            self.studied(room, t);
            return Ok(false);
        }
        let his = of(task);
        if !at_once(room).any(|q| his(q) && q.kind == Kind::Study) {
            let able: Vec<Who> = crew.iter().copied().filter(|m| self.program(*m) && self.free(*m)).collect();
            let writes = |m: &Who| task.goals.iter().any(|g| g.member == Some(*m) && !g.image());
            let rest: Vec<Who> = able.iter().copied().filter(|m| !writes(m)).collect();
            let one = self.spare(&rest).or(able.first().copied());
            let one = match one.map(|m| (m, self.wants(room, m, Op::Web, t, None))) {
                Some((_, May::Ask)) => return Ok(true),
                Some((m, May::Yes)) => Some(m),
                _ => None,
            };
            let task = &room.tasks[t];
            let Some(m) = one else {
                room.tasks[t].studied = true;
                return Ok(false);
            };
            let look = task.look.clone();
            let study =
                room.tasks[t].study.get_or_insert_with(|| Study { first: Some(now_ms()), ..Default::default() });
            study.share = [(m, look.clone())].into();
            self.look_up(room, t, m, &look, false, true, base)?;
            self.out.push(Do::After { ms: self.waits.look + 50, room: room.id.clone() });
        }
        let first = room.tasks[t].study.as_ref().and_then(|s| s.first);
        Ok(first.is_some_and(|at| now_ms() - at < self.waits.look))
    }
    /// Before anyone writes: who does what, and which file is whose.
    pub(crate) fn share(&self, room: &mut Room, t: usize) {
        let task = &room.tasks[t];
        let who = unique(task.goals.iter().filter_map(|g| g.member));
        if who.len() < 2 {
            return;
        }
        let his = |m: Who| {
            let l = task.goals.iter().filter(|g| g.member == Some(m));
            unique(l.map(|g| g.file.clone().unwrap_or_else(|| g.title.clone()))).join("، ")
        };
        let text = format!("كل واحد عرف شغله:\n{}", dashes(who.iter().map(|m| format!("{}: {}", m.name(), his(*m)))));
        let id = task.id.clone();
        self.say(room, Who::App, text, json!({ "task": id, "shares": true }));
    }
    /// The team stops waiting for an opinion from a website. If it comes later it still reaches them.
    pub(crate) fn go_on(&mut self, room: &mut Room, turn: &str) {
        let Some(q) = room.waiting.iter_mut().find(|q| q.id == turn) else { return };
        q.late = true;
        let name = q.member.map_or("", Who::name);
        self.say(room, Who::App, format!("نكمل النقاش بدون {name}. إن وصل رأيه لاحقاً أخذوا به."), Value::Null);
        self.save(room);
        self.next(room);
    }
    /// Everyone has answered the owner: those who spoke early now read the rest, and speak again only if they have something to add.
    pub(crate) fn answer_back(&self, room: &mut Room, ask: Option<&str>) {
        let Some(ask) = ask else { return };
        let same = |x: &Option<String>| x.as_deref() == Some(ask);
        if room.chat.iter().any(|c| same(&c.ask)) || room.waiting.iter().any(|q| same(&q.ask)) {
            return;
        }
        let said: Vec<Who> = room.messages.iter().filter(|m| same(&m.ask)).filter_map(|m| m.from).collect();
        if unique(said.iter().copied()).len() < 2 {
            return;
        }
        let early = |m: &Who| said.contains(m) && Some(m) != said.last() && self.auto(*m) && self.free(*m);
        let l: Vec<Who> = room.team.iter().copied().filter(early).collect();
        room.chat.extend(l.into_iter().map(|m| Chat {
            member: Some(m),
            ask: Some(ask.into()),
            back: true,
            ..Default::default()
        }));
    }
}
/// Who still objects, as he last said before this round.
fn stands(t: &Task, l: &[Who], round: u32) -> Vec<Who> {
    let last = |m: Who| t.debate.iter().rev().find(|d| d.member == Some(m) && d.round < round);
    l.iter().copied().filter(|m| last(*m).is_some_and(|d| d.ok == Some(false))).collect()
}
