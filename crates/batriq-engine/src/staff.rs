//! The specialists he wrote: who of them works in a project and on what, and the meetings he calls.
//! A specialist has no mind of its own: a member thinks for it, and another when he is out. It may do less than he may, and never more.
use crate::project::{find_task, text as words_in};
use crate::rights::For;
use crate::step::of;
use crate::*;
use batriq_core::clock::hold;
use batriq_core::errors::need;
use batriq_core::model::{Goal, GoalState, GoalType, Op};
use batriq_core::project::picture;
use batriq_core::prompts::{self, Files, MAX_TRIES, Table, Word, adds};
use batriq_core::staff::{Crew, Line, MOST, Meet, ROUNDS, Ready, Seat, Staff, TEAMS};

const GONE: &str = "هذا الموظف غير موجود.";
const SEATS: usize = 8;

impl Rooms {
    pub fn staff(&self) -> &[Staff] {
        &self.set.staff
    }
    pub fn one_of(&self, id: &str) -> Option<&Staff> {
        self.set.staff.iter().find(|s| s.id == id)
    }
    pub fn staff_in(&self, room: &Room) -> Vec<&Staff> {
        room.staff.iter().filter_map(|id| self.one_of(id)).collect()
    }
    /// Whose mind it takes in this project now: its own, or the second when that one is out. None: neither of them is in the team.
    pub fn mind(&self, room: &Room, s: &Staff) -> Option<Who> {
        let l: Vec<Who> = [s.by, s.other].into_iter().flatten().filter(|m| room.team.contains(m)).collect();
        l.iter().copied().find(|m| self.free(*m)).or(l.first().copied())
    }
    /// He who leads, when the owner said who.
    pub(crate) fn chief(&self, room: &Room) -> Option<Who> {
        let id = room.chief.as_deref()?;
        match self.one_of(id) {
            Some(s) => self.mind(room, s),
            None => Who::read(id).filter(|m| room.team.contains(m)),
        }
    }
    /// How often a piece is sent back before the owner is asked.
    pub(crate) fn looks(room: &Room) -> u32 {
        if room.looks > 0 { room.looks.min(6) } else { MAX_TRIES }
    }
    /// Does one of the reviewers think with him here?
    pub(crate) fn reviews(&self, room: &Room, m: Who) -> bool {
        self.staff_in(room).iter().any(|s| s.checks && self.mind(room, s) == Some(m))
    }
    /// The specialist this goal was given to may not do this.
    pub(crate) fn bound(&self, room: &Room, op: Op, f: For) -> bool {
        let Some(id) = f.goal else { return false };
        let g = room.tasks.iter().filter(|t| Some(t.id.as_str()) == f.task).find_map(|t| t.goal(id));
        g.and_then(|g| g.staff.as_deref()).and_then(|s| self.one_of(s)).is_some_and(|s| s.never(op))
    }

    // ---- as whom a member speaks ----
    pub(crate) fn role_for(&self, room: &Room, kind: Kind, at: Option<(usize, usize)>, who: Who) -> Option<String> {
        if room.staff.is_empty() {
            return None;
        }
        let l = self.staff_in(room);
        let his = |s: &&&Staff| self.mind(room, s) == Some(who);
        let one = match kind {
            Kind::Work => return at.and_then(|(t, g)| room.tasks[t].goals[g].staff.clone()),
            Kind::Check | Kind::Report => l.iter().filter(|s| s.checks).find(his),
            Kind::Spec | Kind::Plan | Kind::Sum | Kind::Decide => {
                let chief = l.iter().filter(|s| room.chief.as_ref() == Some(&s.id)).find(his);
                chief.or_else(|| l.iter().filter(|s| s.trade == "lead").find(his))
            }
            _ => None,
        };
        one.map(|s| s.id.clone())
    }
    pub(crate) fn with_role(&self, room: &Room, q: &Turn, who: Who) -> String {
        let prompt = q.prompt.clone();
        if q.kind == Kind::Draw {
            return prompt;
        }
        if let Some(s) = q.staff.as_deref().and_then(|id| self.one_of(id)) {
            return prompts::with_role(prompt, &s.role());
        }
        // in the talk before a plan he also looks from where they stand
        if !matches!(q.kind, Kind::Opinion | Kind::Debate | Kind::Review) || q.seat.is_some() {
            return prompt;
        }
        let l = self.staff_in(room).into_iter().filter(|s| self.mind(room, s) == Some(who));
        let l: Vec<String> = l.map(|s| format!("- {}: {}", s.name, s.about)).collect();
        if l.is_empty() {
            return prompt;
        }
        prompts::with_role(
            prompt,
            &format!("في هذا المشروع تشتغل أيضاً بصفة هؤلاء، فانظر للطلب من زواياهم:\n{}", l.join("\n")),
        )
    }
    /// The model he chose for this specialist, while its first mind thinks for it.
    pub(crate) fn model_of(&self, staff: &Option<String>, who: Who) -> Option<String> {
        let s = self.one_of(staff.as_deref()?).filter(|s| s.by == Some(who))?;
        s.model.clone().filter(|m| self.offered(who, m))
    }

    // ---- a piece goes to a specialist ----
    /// A piece nobody has begun goes to the first specialist of its kind. What the owner said stays.
    pub(crate) fn staffed(&self, room: &mut Room, t: usize, at: usize) {
        let g = &room.tasks[t].goals[at];
        if g.what != GoalType::File || picture(g.path()) {
            return;
        }
        let fits = |s: &&Staff| s.makes(g) && self.mind(room, s).is_some_and(|m| !g.avoid.contains(&m));
        let fresh = g.staff.is_none() && !g.named && g.tries == 0 && g.errors == 0;
        let s = match &g.staff {
            Some(id) => self.one_of(id),
            None if fresh => self.staff_in(room).into_iter().find(fits),
            None => None,
        };
        let Some(s) = s else { return };
        let mind = self.mind(room, s).filter(|m| self.free(*m) && !g.avoid.contains(m));
        let (id, why) = (s.id.clone(), format!("هذه من شغل {}", s.name));
        let g = &mut room.tasks[t].goals[at];
        if g.staff.is_none() {
            (g.staff, g.why) = (Some(id), why);
        }
        g.member = mind.or(g.member);
    }
    /// He gives a piece to a specialist himself, also one they are stuck at.
    pub(crate) fn give(&mut self, room: &mut Room, t: usize, goal: &str, staff: Option<String>) -> Act {
        need(!matches!(room.tasks[t].status, TaskState::Done | TaskState::Cancelled), "انتهت هذه المهمة.")?;
        let on = turns_of(room).any(|q| q.goal.as_deref() == Some(goal));
        need(!on, "يشتغلون عليها الآن. انتظر لين يخلص هذا الدور.")?;
        // a member by himself, and not as one of the specialists
        let bare = staff.as_deref().and_then(Who::read).filter(|m| m.member());
        need(bare.is_none_or(|m| room.team.contains(&m)), crate::desk::UNKNOWN)?;
        let s = match staff.as_ref().filter(|_| bare.is_none()) {
            Some(id) => Some(self.one_of(id).cloned().ok_or_else(|| UserError::new(GONE))?),
            None => None,
        };
        let mind = s.as_ref().map_or(bare, |s| self.mind(room, s));
        if let Some(s) = &s {
            need(!s.never(Op::Write), &format!("{} يراجع فقط وما يكتب ملفات.", s.name))?;
            need(mind.is_some(), &absent(s))?;
        }
        let g = room.tasks[t].goals.iter_mut().find(|g| g.id == goal && !g.done());
        let g = g.ok_or_else(|| UserError::new("تغيّرت الخطة. حدّث الصفحة."))?;
        need(!g.image() && !picture(g.path()), "هذه المهمة ما يقدر عليها إلا اللي اختاروه.")?;
        g.named = true;
        g.staff = s.as_ref().map(|s| s.id.clone());
        g.member = mind.or(g.member);
        if g.status == GoalState::NeedsYou {
            // somebody new looks at it: it is not held against him what the others tried
            (g.status, g.tries, g.errors) = (GoalState::Todo, 0, 0);
            g.avoid.clear();
            if room.tasks[t].status == TaskState::Attention {
                project::reopen(&mut room.tasks[t]);
            }
        }
        let g = room.tasks[t].goals.iter_mut().find(|g| g.id == goal);
        if let (Some(m), Some(g)) = (bare, g.as_deref()) {
            let text = format!("أسندت «{}» إلى {}.", g.title, m.name());
            let id = room.tasks[t].id.clone();
            self.say(room, Who::User, text, json!({ "task": id }));
            return Ok(());
        }
        if let (Some(s), Some(g)) = (s, g) {
            g.why = format!("أسندتها أنت إلى {}", s.name);
            let text = format!("أسندت «{}» إلى {}.", g.title, s.name);
            if !room.staff.contains(&s.id) {
                room.staff.push(s.id.clone());
            }
            let id = room.tasks[t].id.clone();
            self.say(room, Who::User, text, json!({ "task": id }));
        }
        Ok(())
    }

    // ---- what he writes ----
    pub fn keep_staff(&mut self, s: Staff) -> Told<String> {
        let mut s = s.tidy();
        need(!s.name.is_empty(), "اكتب اسم الموظف.")?;
        need(s.by.is_some_and(Who::member), "اختر بعقل مين يشتغل.")?;
        let same = |x: &&Staff| x.id != s.id && x.name == s.name;
        need(!self.set.staff.iter().any(|x| same(&x)), "عندك موظف بهذا الاسم.")?;
        let at = self.set.staff.iter().position(|x| x.id == s.id && !s.id.is_empty());
        let id = match at {
            Some(i) => {
                s.at = self.set.staff[i].at.clone();
                let id = s.id.clone();
                self.set.staff[i] = s;
                id
            }
            None => {
                need(self.set.staff.len() < MOST, "عندك موظفون كثير. احذف منهم أولاً.")?;
                (s.id, s.at) = (fresh(), now());
                let id = s.id.clone();
                self.set.staff.push(s);
                id
            }
        };
        self.keep_settings();
        self.settle();
        Ok(id)
    }
    /// It leaves the teams and the projects. What it made stays, with the member who wrote it.
    pub fn drop_staff(&mut self, id: &str) {
        self.set.staff.retain(|s| s.id != id);
        for c in &mut self.set.crews {
            c.staff.retain(|s| s != id);
            c.lead.take_if(|l| l == id);
        }
        self.set.crews.retain(|c| !c.staff.is_empty());
        self.keep_settings();
        for r in self.ids() {
            self.with(&r, |s, room| {
                if room.staff.iter().any(|x| x == id) {
                    room.staff.retain(|x| x != id);
                    room.chief.take_if(|c| c == id);
                    s.save(room);
                }
            });
        }
        self.settle();
    }
    /// One of the ready ones becomes his, to change as he likes.
    pub fn take_ready(&mut self, trade: &str, arabic: bool) -> Told<String> {
        let s = Ready::of(trade).ok_or_else(|| UserError::new(GONE))?.staff(arabic);
        match self.set.staff.iter().find(|x| x.trade == s.trade && x.name == s.name) {
            Some(x) => Ok(x.id.clone()),
            None => self.keep_staff(s),
        }
    }
    pub fn take_team(&mut self, at: usize, arabic: bool) -> Told<String> {
        let (name, trades) = TEAMS.get(at).ok_or_else(|| UserError::new("هذا الفريق غير موجود."))?;
        let staff = trades.iter().map(|t| self.take_ready(t, arabic)).collect::<Told<Vec<String>>>()?;
        let lead = staff.first().cloned();
        let name = if arabic { name.1 } else { name.0 }.to_string();
        self.keep_crew(Crew { name, staff, lead, ..Default::default() })
    }
    pub fn keep_crew(&mut self, mut c: Crew) -> Told<String> {
        c.name = words_in(&c.name, 60).map_err(|_| UserError::new("اكتب اسم الفريق."))?.replace('\n', " ");
        c.staff.retain(|s| self.set.staff.iter().any(|x| x.id == *s));
        c.staff = unique(c.staff);
        need(!c.staff.is_empty(), "اختر موظفاً واحداً على الأقل.")?;
        c.lead = c.lead.filter(|l| c.staff.contains(l));
        if c.id.is_empty() {
            // the same name is the same team
            c.id = self.set.crews.iter().find(|x| x.name == c.name).map_or_else(fresh, |x| x.id.clone());
        }
        let id = c.id.clone();
        match self.set.crews.iter().position(|x| x.id == id) {
            Some(i) => self.set.crews[i] = c,
            None => {
                need(self.set.crews.len() < MOST, "عندك فرق كثيرة. احذف منها أولاً.")?;
                self.set.crews.push(c);
            }
        }
        self.keep_settings();
        self.settle();
        Ok(id)
    }
    pub fn drop_crew(&mut self, id: &str) {
        self.set.crews.retain(|c| c.id != id);
        self.keep_settings();
        self.settle();
    }

    // ---- in a project ----
    pub fn set_works_here(&mut self, id: &str, staff: &str, on: bool) -> Told<()> {
        self.go(id, |s, room| {
            let x = s.one_of(staff).ok_or_else(|| UserError::new(GONE))?;
            need(!on || s.mind(room, x).is_some(), &absent(x))?;
            room.staff.retain(|x| x != staff);
            if on {
                room.staff.push(staff.into());
            } else {
                room.chief.take_if(|c| c == staff);
            }
            s.save(room);
            Ok(())
        })
    }
    /// A whole team of his comes to this project in place of those who were there.
    pub fn use_crew(&mut self, id: &str, crew: &str) -> Told<()> {
        self.go(id, |s, room| {
            let c = s.set.crews.iter().find(|c| c.id == crew).cloned();
            let c = c.ok_or_else(|| UserError::new("هذا الفريق غير موجود."))?;
            let can = |x: &String| s.one_of(x).is_some_and(|x| s.mind(room, x).is_some());
            let staff: Vec<String> = c.staff.into_iter().filter(can).collect();
            need(!staff.is_empty(), "ما فيه أحد من هذا الفريق يشتغل بعقل عضو موجود في المشروع.")?;
            room.chief = c.lead.filter(|l| staff.contains(l));
            room.staff = staff;
            s.save(room);
            Ok(())
        })
    }
    /// `None`: whoever has the best record.
    pub fn set_chief(&mut self, id: &str, chief: Option<String>) -> Told<()> {
        self.go(id, |s, room| {
            if let Some(c) = &chief {
                let member = Who::read(c).is_some_and(|m| room.team.contains(&m));
                need(member || room.staff.contains(c), GONE)?;
            }
            room.chief = chief;
            s.save(room);
            Ok(())
        })
    }
    /// How long they talk, and how often a piece is sent back. 0: as usual.
    pub fn set_rounds(&mut self, id: &str, talks: u32, looks: u32) -> Told<()> {
        self.go(id, |s, room| {
            (room.talks, room.looks) = (talks.min(6), looks.min(6));
            s.save(room);
            s.next(room);
            Ok(())
        })
    }

    // ---- a meeting ----
    /// Who sits in it, checked before it begins.
    pub(crate) fn seated(&self, room: &Room, m: Meet) -> Told<Meet> {
        let mut seats: Vec<Seat> = vec![];
        for x in m.seats {
            let seat = match &x.staff {
                Some(id) => {
                    let s = self.one_of(id).ok_or_else(|| UserError::new(GONE))?;
                    need(self.mind(room, s).is_some(), &absent(s))?;
                    Seat { staff: Some(s.id.clone()), name: s.name.clone(), ..Default::default() }
                }
                None => {
                    let by = x.by.filter(|m| room.team.contains(m));
                    let by = by.ok_or_else(|| UserError::new(crate::desk::UNKNOWN))?;
                    Seat { by: Some(by), name: by.name().into(), ..Default::default() }
                }
            };
            if !seats.contains(&seat) {
                seats.push(seat);
            }
        }
        need(seats.len() > 1, "اختر اثنين على الأقل.")?;
        need(seats.len() <= SEATS, "ثمانية يكفون. شيل واحداً منهم.")?;
        let rounds = if m.rival { 1 } else { m.rounds.clamp(1, ROUNDS) };
        Ok(Meet { seats, rounds, rival: m.rival, blind: m.rival && m.blind, ..Default::default() })
    }
    fn sits(&self, room: &Room, s: &Seat) -> Option<Who> {
        match &s.staff {
            Some(id) => self.one_of(id).and_then(|s| self.mind(room, s)),
            None => s.by,
        }
        .filter(|m| self.free(*m) && room.team.contains(m))
    }
    /// The project's own tests, as they last ended: what failed.
    fn failures(&self, room: &Room) -> Vec<String> {
        let t = room.tasks.iter().rev().find(|t| t.tested.as_ref().is_some_and(|x| !x.runs.is_empty()));
        t.map_or(vec![], |t| lab::failed(t).into_iter().map(lab::told).collect())
    }
    /// They speak together, round after round, up to the one he set. Then one of them writes what came of it, or he chooses an answer.
    pub(crate) fn meeting(&mut self, room: &mut Room, t: usize, crew: &[Who], base: &Turn) -> Act {
        let his = of(&room.tasks[t]);
        let on = |room: &Room, seat: Option<usize>| {
            let mut l = at_once(room).chain(&room.waiting);
            l.any(|q| his(q) && q.kind == Kind::Opinion && q.seat.is_some() && (seat.is_none() || q.seat == seat))
        };
        if room.tasks[t].meet.as_ref().is_some_and(|m| m.lines.is_empty() && m.facts.is_empty()) {
            let facts = self.failures(room);
            if let Some(m) = &mut room.tasks[t].meet {
                m.facts = facts;
            }
        }
        loop {
            let Some(m) = room.tasks[t].meet.clone() else { return Ok(()) };
            let Some(round) = due_round(&m).filter(|_| !m.merge) else { break };
            let said = |i: usize| m.said(round).any(|l| l.seat == i);
            let left: Vec<usize> = (0..m.seats.len()).filter(|i| !said(*i) && !on(room, Some(*i))).collect();
            let files = match &room.folder {
                Some(_) => Files { names: self.listed(room, &self.base(room)?, 60), ..Default::default() },
                None => Files { names: self.outputs(room), ..Default::default() },
            };
            // they speak at once, so nobody of this round is heard yet
            let words = words_of(&m, |l| l.round < round);
            let table =
                Table { words: &words, facts: &m.facts, files: &files, round, last: round == m.rounds, rival: m.rival };
            let mut went = false;
            for i in &left {
                let Some(who) = self.sits(room, &m.seats[*i]) else { continue };
                let prompt = prompts::meet(&self.desk(room), who, m.name(*i), &room.tasks[t], &table).map_err(broke)?;
                let q = Turn {
                    kind: Kind::Opinion,
                    member: Some(who),
                    seat: Some(*i),
                    staff: m.seats[*i].staff.clone(),
                    round,
                    aside: room.turn.is_some(),
                    prompt,
                    ..base.clone()
                };
                self.start(room, q)?;
                went = true;
            }
            if went || on(room, None) {
                return Ok(());
            }
            if !m.lines.iter().any(|l| !l.lost) {
                self.wait_for(room, t, crew);
                return Ok(());
            }
            // it goes on without whoever cannot come
            for i in left {
                self.absent(room, t, i, round);
            }
        }
        self.closing(room, t, crew, base)
    }
    fn absent(&mut self, room: &mut Room, t: usize, seat: usize, round: u32) {
        let id = room.tasks[t].id.clone();
        let Some(m) = &mut room.tasks[t].meet else { return };
        let name = m.name(seat).to_string();
        m.lines.push(Line { seat, round, lost: true, ..Default::default() });
        self.say(room, Who::App, format!("ما قدر {name} يحضر هذه الجولة، فكمّلوا بدونه."), json!({ "task": id }));
        self.save(room);
    }
    pub(crate) fn no_word(&mut self, room: &mut Room, t: usize, q: &Turn) {
        self.absent(room, t, q.seat.unwrap_or(0), q.round);
    }
    pub(crate) fn take_word(&mut self, room: &mut Room, t: usize, q: &Turn, who: Who, text: String) {
        let id = room.tasks[t].id.clone();
        let seat = q.seat.unwrap_or(0);
        let Some(m) = &mut room.tasks[t].meet else { return };
        if m.lines.iter().any(|l| l.seat == seat && l.round == q.round) {
            return;
        }
        let s = batriq_core::answers::stance(&text);
        // in the first round nobody has heard anyone he could agree with
        let ok = s.ok.filter(|_| !m.rival && q.round > 1);
        let text = if m.rival { text } else { s.text };
        m.lines.push(Line { seat, round: q.round, text: text.clone(), ok, by: Some(who), ..Default::default() });
        let (name, n, all) = (m.name(seat).to_string(), m.lines.len(), m.seats.len());
        if m.rival {
            let text = format!("وصلت إجابة: {n} من {all}.");
            return self.say(room, Who::App, text, json!({ "task": id }));
        }
        let called = q.staff.is_some().then_some(name);
        self.say(room, who, text, json!({ "task": id, "ok": ok, "as": called }));
    }
    /// Everybody spoke.
    fn closing(&mut self, room: &mut Room, t: usize, crew: &[Who], base: &Turn) -> Act {
        let his = of(&room.tasks[t]);
        if at_once(room).chain(&room.waiting).any(|q| his(q) && q.kind == Kind::Sum) {
            return Ok(());
        }
        let Some(m) = room.tasks[t].meet.clone() else { return Ok(()) };
        let last = m.last();
        match &last[..] {
            [] => {
                if let Some(m) = &mut room.tasks[t].meet {
                    m.lines.clear(); // they are asked again when he goes on
                }
                self.pause(room, t, "ما وصل رد أي أحد منهم. اضغط أكمل ونسألهم مرة ثانية.", None);
                return Ok(());
            }
            [one] => {
                let (who, text) = (one.by.unwrap_or(Who::App), one.text.clone());
                if let Some(x) = room.tasks[t].meet.as_mut().filter(|x| x.rival) {
                    (x.pick, x.shown) = (Some(one.seat), true);
                }
                self.concluded(room, t, who, text, m.rival);
                self.save(room);
                self.later.push_back(Later::Ended(room.id.clone()));
                return Ok(());
            }
            _ => {}
        }
        if m.rival && !m.merge {
            let alone = room.auto || room.tasks[t].solo;
            let x = &mut room.tasks[t];
            if let Some(m) = &mut x.meet {
                if m.order.is_empty() {
                    m.order = shuffled(last.iter().map(|l| l.seat).collect(), &fresh());
                }
                m.merge = alone;
            }
            if !alone {
                x.status = TaskState::Approve;
                hold(x, "الإجابات جاهزة، وتنتظر اختيارك.");
                self.save(room);
                return Ok(());
            }
        }
        let task = &room.tasks[t];
        let Some(lead) = self.lead(room, task, &task.passed) else {
            self.wait_for(room, t, crew);
            return Ok(());
        };
        let words = words_of(&m, |_| true);
        let table =
            Table { words: &words, facts: &m.facts, rival: m.rival, files: &Files::default(), round: 0, last: true };
        let prompt = prompts::minutes(&self.desk(room), lead, task, &table).map_err(broke)?;
        self.start(room, Turn { kind: Kind::Sum, member: Some(lead), prompt, ..base.clone() })?;
        Ok(())
    }
    /// The answer he chose becomes the outcome, or they make one of them all.
    pub(crate) fn picked(&mut self, room: &mut Room, t: usize, which: Option<usize>) -> Act {
        let x = &mut room.tasks[t];
        let open = x.status == TaskState::Approve;
        let m = x.meet.as_mut().filter(|m| open && m.rival && m.pick.is_none() && !m.merge);
        let m = m.ok_or_else(|| UserError::new(crate::project::MOVED))?;
        m.shown = true;
        let Some(seat) = which else {
            m.merge = true;
            (x.status, x.why) = (TaskState::Queued, String::new());
            return Ok(());
        };
        let l = m.answers().into_iter().find(|l| l.seat == seat).cloned();
        let l = l.ok_or_else(|| UserError::new(crate::project::MOVED))?;
        m.pick = Some(seat);
        let (id, text) = (x.id.clone(), format!("اخترت إجابة {}.", m.name(seat)));
        self.say(room, Who::User, text, json!({ "task": id }));
        self.concluded(room, t, l.by.unwrap_or(Who::App), l.text, true);
        Ok(())
    }
    pub fn meet_of(&self, room: &str, task: &str) -> Option<&Meet> {
        let r = self.get(room)?;
        r.tasks[find_task(r, task).ok()?].meet.as_ref()
    }
}
fn absent(s: &Staff) -> String {
    let l: Vec<&str> = [s.by, s.other].into_iter().flatten().map(Who::name).collect();
    format!("{} يشتغل بعقل {}، وما هو في فريق هذا المشروع.", s.name, l.join(" أو "))
}
fn words_of(m: &Meet, keep: impl Fn(&Line) -> bool) -> Vec<Word> {
    let l = m.lines.iter().filter(|l| !l.lost && keep(l));
    l.map(|l| Word { name: m.name(l.seat).into(), round: l.round, text: l.text.clone() }).collect()
}
/// The round that is not over yet. None: they are done, because he set no more, nobody objects, or a round brought nothing new.
fn due_round(m: &Meet) -> Option<u32> {
    for r in 1..=m.rounds.max(1) {
        let l: Vec<&Line> = m.said(r).collect();
        if l.len() < m.seats.len() {
            return Some(r);
        }
        if r < 2 {
            continue;
        }
        let before: Vec<String> = m.lines.iter().filter(|x| x.round < r).map(|x| x.text.clone()).collect();
        let against = l.iter().any(|x| x.ok == Some(false));
        if !against || !l.iter().any(|x| adds(&x.text, &before)) {
            return None;
        }
    }
    None
}
/// Another order each time, so the place of an answer does not tell whose it is.
fn shuffled(mut l: Vec<usize>, seed: &str) -> Vec<usize> {
    let mut n = seed.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |a, b| (a ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    for i in (1..l.len()).rev() {
        n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        l.swap(i, (n >> 33) as usize % (i + 1));
    }
    l
}

/// How the pieces of one kind went, by who wrote them and with which model. Only what another looked at is counted.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mark {
    pub by: Option<Who>,
    /// The model as his program names it, or the added one. Empty: it was not told.
    pub model: String,
    pub staff: Option<String>,
    pub kind: &'static str,
    pub all: u32,
    pub first: u32,
    /// What was found wrong in them.
    pub faults: u32,
    /// Requests that failed altogether are not in it: only the time of work.
    pub ms: i64,
    pub timed: u32,
    /// Of the tasks they were in: whose tests failed at some time, and what he said of them.
    pub broke: u32,
    pub good: u32,
    pub bad: u32,
    /// Dollars, only when all he did in the task was of this kind. None: not known.
    pub cost: Option<f64>,
}
impl Rooms {
    pub fn marks(&self) -> Vec<Mark> {
        let mut l: Vec<Mark> = vec![];
        for t in self.rooms.values().flat_map(|r| &r.tasks) {
            let judged = |g: &&Goal| g.done() && g.by.is_some() && g.checked_by.is_some_and(|c| Some(c) != g.by);
            let mut seen = vec![];
            for g in t.goals.iter().filter(judged) {
                let via = g.how.as_ref().and_then(|h| h.via.clone());
                let model = via.unwrap_or_else(|| g.models.join("، "));
                let kind = batriq_core::experts::kind_of(g);
                let same = |x: &Mark| x.by == g.by && x.model == model && x.staff == g.staff && x.kind == kind;
                let i = l.iter().position(same).unwrap_or_else(|| {
                    l.push(Mark { by: g.by, model, staff: g.staff.clone(), kind, ..Default::default() });
                    l.len() - 1
                });
                let m = &mut l[i];
                m.all += 1;
                m.first += u32::from(g.tries == 0);
                m.faults += t.slips.iter().filter(|s| s.goal.as_ref() == Some(&g.id)).count() as u32;
                let work = |c: &&batriq_core::model::Clock| {
                    c.g.as_ref() == Some(&g.id) && c.ok && matches!(c.k, Some(Kind::Work | Kind::Draw))
                };
                let spans: Vec<i64> = t.clock.iter().flatten().filter(work).map(|c| c.ms).collect();
                m.timed += u32::from(!spans.is_empty());
                m.ms += spans.iter().sum::<i64>();
                if seen.contains(&i) {
                    continue; // the rest belongs to the task, and counts once
                }
                seen.push(i);
                let failed = |x: &batriq_core::model::Tested| x.runs.iter().any(|r| r.ok == Some(false));
                m.broke += u32::from(t.tested.iter().chain(&t.tested_before).any(failed));
                m.good += u32::from(t.liked == Some(true));
                m.bad += u32::from(t.liked == Some(false));
                let one =
                    t.goals.iter().filter(|x| x.by == g.by).all(|x| {
                        batriq_core::experts::kind_of(x) == kind && x.staff == g.staff && x.models == g.models
                    });
                let cost = g.by.and_then(|b| t.spent.get(&b)).and_then(|s| s.cost).filter(|_| one);
                if let Some(c) = cost {
                    m.cost = Some(m.cost.unwrap_or(0.0) + c);
                }
            }
        }
        l.sort_by_key(|m| std::cmp::Reverse(m.all));
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(seat: usize, round: u32, ok: Option<bool>, text: &str) -> Line {
        Line { seat, round, ok, text: text.into(), by: Some(Who::Claude), ..Default::default() }
    }
    #[test]
    fn they_stop_at_his_round_or_when_nothing_is_left_to_say() {
        let seats =
            vec![Seat { name: "أ".into(), ..Default::default() }, Seat { name: "ب".into(), ..Default::default() }];
        let mut m = Meet { seats, rounds: 3, ..Default::default() };
        assert_eq!(due_round(&m), Some(1));
        m.lines = vec![
            line(0, 1, None, "نطلق المتجر الآن لأن السوق جاهز ولا ينتظر"),
            line(1, 1, None, "نؤجل الإطلاق حتى ينتهي حساب الضريبة ويثبت"),
        ];
        assert_eq!(due_round(&m), Some(2));
        let mut agreed = m.clone();
        agreed.lines.extend([line(0, 2, Some(true), "أوافق على التأجيل"), line(1, 2, Some(true), "تمام")]);
        assert_eq!((due_round(&agreed), agreed.votes()), (None, (2, 0)));
        m.lines.extend([
            line(0, 2, Some(false), "العملاء ينتظرون عروض رمضان وكل يوم تأخير يكلف مبيعات كثيرة"),
            line(1, 2, Some(true), "رأيي كما هو"),
        ]);
        assert_eq!(due_round(&m), Some(3));
        // one of them had nothing new and the other repeats himself: a third round is the last in any case
        m.lines.extend([
            line(0, 3, Some(false), "ما زلت أعترض بسبب ميزانية الإعلانات المحجوزة مسبقاً لهذا الأسبوع"),
            line(1, 3, Some(true), "كما هو"),
        ]);
        assert_eq!((due_round(&m), m.votes()), (None, (1, 1)));
    }
    #[test]
    fn the_place_of_an_answer_tells_nothing() {
        let l: Vec<Vec<usize>> = (0..40).map(|i| shuffled(vec![0, 1, 2], &format!("s{i}"))).collect();
        for first in 0..3 {
            assert!(l.iter().filter(|x| x[0] == first).count() > 4);
        }
        assert!(l.iter().all(|x| x.len() == 3 && (0..3).all(|i| x.contains(&i))));
    }
}
