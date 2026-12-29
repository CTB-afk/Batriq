//! Turns the owner, or the browser extension, carries to a website, and turns that wait for his decision.
use crate::looking::{Got, to_open};
use crate::turns::{Flow, whose};
use crate::*;
use batriq_core::answers::{self, Studied};
use batriq_core::errors::need;
use batriq_core::model::GoalType;
use batriq_core::project::image_type;
use batriq_system::inbox::arrived;

const TURNED: &str = "تغيّر هذا الدور. حدّث الصفحة.";

/// The turn, when it is still in one of these states.
fn turn(room: &Room, id: &str, l: &[TurnState]) -> Told<Turn> {
    let q = turns_of(room).chain(&room.waiting).find(|q| q.id == id && l.contains(&q.status));
    q.cloned().ok_or_else(|| UserError::new(TURNED))
}
impl Rooms {
    /// The turns a browser may carry: he works on his website by himself, and his picture has not been found among the downloads.
    pub fn for_sites(&self) -> impl Iterator<Item = (&Room, &Turn)> {
        let his = |q: &&Turn| q.member.is_some_and(|m| self.site(m) && !self.auto(m)) && q.found.is_none();
        self.rooms.values().flat_map(move |r| r.waiting.iter().filter(his).map(move |q| (r, q)))
    }
    /// The whole paths of the pictures that go with a turn, those of them that are there.
    pub fn pictures(&self, room: &Room, q: &Turn) -> Vec<PathBuf> {
        q.images.iter().map(|f| self.dir(room, f)).filter(|p| p.exists()).collect()
    }
    /// The owner is not there: nobody presses anything for this turn.
    pub fn away(room: &Room, q: &Turn) -> bool {
        room.auto || q.task.as_ref().is_some_and(|t| room.tasks.iter().any(|x| x.id == *t && x.solo))
    }
    /// The conversation on a website this work goes on in, or None to begin another.
    pub fn set_thread(&mut self, id: &str, key: &str, at: Option<&str>) {
        self.with(id, |s, room| {
            if room.threads.get(key).map(String::as_str) == at {
                return;
            }
            match at {
                Some(at) => drop(room.threads.insert(key.into(), at.into())),
                None => drop(room.threads.shift_remove(key)),
            }
            s.save(room);
        });
        self.settle();
    }
    /// A message can be lost on the way: it is sent once more before anybody is told. False when it already was.
    pub fn resend(&mut self, id: &str, tid: &str) -> bool {
        let first = self.with(id, |s, room| {
            let q = room.waiting.iter_mut().find(|q| q.id == tid && !q.resent);
            let first = q.map(|q| q.resent = true).is_some();
            if first {
                s.save(room);
            }
            first
        });
        self.settle();
        first == Some(true)
    }
    /// What the website answered. When something of it has to be looked at first, the end of it comes as `Do::Settled`; an error here ends it at once.
    pub fn reply(&mut self, id: &str, tid: &str, text: &str) -> Told<()> {
        self.go(id, |s, room| {
            let q = turn(room, tid, &[TurnState::Browser])?;
            need(q.kind != Kind::Draw, "هذا الدور ينتظر صورة، لا نصاً.")?;
            let text = project::text(text, 200_000)?.replace("\r\n", "\n").replace('\r', "\n"); // Windows copies lines with \r
            if s.pending.contains_key(tid) {
                let sources = matches!(q.kind, Kind::Opinion | Kind::Study);
                let what = if sources { "نفتح مصادر هذا الرد" } else { "نفحص هذا الرد" };
                return Err(UserError::new(format!("{what} الآن. لحظة.")).into());
            }
            let talk = matches!(q.kind, Kind::Chat | Kind::Opinion | Kind::Debate);
            let tidy = if talk { answers::tidy_talk(&text) } else { String::new() };
            let text = s.own_words(room, if tidy.is_empty() { text } else { tidy });
            let r = s.brought(room, &q, text.clone());
            if let Err(Bad::Reply(why)) = &r {
                let ask = if q.kind == Kind::Study {
                    ""
                } else {
                    " اطلب منه الرد بالشكل المكتوب في الرسالة."
                };
                return Err(UserError::form(format!("{why}{ask}")).into());
            }
            s.after(room, &q, Way::Owner, &text, r);
            Ok(())
        })
    }
    fn brought(&mut self, room: &mut Room, q: &Turn, text: String) -> Act<Flow> {
        let (t, _) = whose(room, q);
        let who = q.member.unwrap_or(Who::App);
        if let Some(t) = t.filter(|t| q.kind == Kind::Opinion && self.site_web(room, &room.tasks[*t], who)) {
            let (rest, found, lost) = answers::cited(&text);
            if !found.is_empty() || lost > 0 {
                let said = Studied { found, lost, ..Default::default() };
                if said.found.is_empty() {
                    self.cited(room, t, who, Got::new(said, vec![]));
                    let rest = if rest.is_empty() { "أرسلت مصادري فقط.".into() } else { rest };
                    return self.finish(room, q, rest, None);
                }
                let what = Do::Sources { turn: q.id.clone(), facts: to_open(&said.found) };
                return Ok(self.wait(room, q, Way::Owner, text, Stage::Cited(said, rest), what));
            }
        }
        self.take_reply(room, q, Way::Owner, text)
    }
    /// The picture the website made.
    pub fn image(&mut self, id: &str, tid: &str, bytes: Vec<u8>) -> Told<()> {
        self.go(id, |s, room| {
            let q = turn(room, tid, &[TurnState::Browser])?;
            need(q.kind == Kind::Draw, "هذا الدور لا ينتظر صورة.")?;
            need(!s.pending.contains_key(tid), "نفحص هذا الرد الآن. لحظة.")?;
            if let (Some(t), Some(g)) = whose(room, &q)
                && room.tasks[t].goals[g].art.is_some()
                && image_type(&bytes).is_some()
            {
                room.tasks[t].goals[g].original = Some(s.keep_picture(&room.id, &bytes)?);
            }
            let r = s.take_picture(room, &q, Way::Owner, bytes);
            if let Err(Bad::Reply(why)) = r {
                return Err(UserError::new(why).into());
            }
            s.after(room, &q, Way::Owner, "", r);
            Ok(())
        })
    }
    /// The owner opened the website for this turn: from now on its downloaded picture is expected.
    pub fn opened(&mut self, id: &str, tid: &str) {
        self.with(id, |s, room| {
            if let Some(q) = room.waiting.iter_mut().find(|q| q.id == tid && q.kind == Kind::Draw) {
                q.opened = Some(now_ms());
                q.wrong = None;
                s.save(room);
            }
        });
        self.settle();
    }
    /// Pictures the owner downloaded go into the project by themselves. Called every two seconds.
    pub fn collect(&mut self, downloads: &Path) {
        struct Open {
            room: String,
            turn: String,
            member: Who,
            at: i64,
        }
        let mut open: Vec<Open> = vec![];
        for r in self.rooms.values() {
            for q in r.waiting.iter().filter(|q| q.kind == Kind::Draw && q.found.is_none()) {
                if let (Some(at), Some(member)) = (q.opened, q.member) {
                    open.push(Open { room: r.id.clone(), turn: q.id.clone(), member, at });
                }
            }
        }
        open.sort_by_key(|x| -x.at);
        for m in unique(open.iter().map(|x| x.member)) {
            let mut mine: Vec<&Open> = open.iter().filter(|x| x.member == m).collect();
            let since = mine.last().map_or(0, |x| x.at);
            for f in arrived(m, since, downloads) {
                if self.taken.contains(&f.key) {
                    continue;
                }
                // the website opened last before the picture was saved
                let Some(i) = mine.iter().position(|x| x.at < f.at) else { continue };
                let hit = mine.remove(i);
                self.taken.insert(f.key);
                self.with(&hit.room, |s, room| s.downloaded(room, &hit.turn, &f.path));
            }
        }
        self.settle();
    }
    fn downloaded(&mut self, room: &mut Room, tid: &str, path: &Path) {
        let Ok(q) = turn(room, tid, &[TurnState::Browser]) else { return };
        let r = match std::fs::read(path) {
            Err(_) => Err(UserError::new("تعذرت قراءة الصورة التي نزّلتها.").into()),
            Ok(b) => {
                let awaited = match whose(room, &q) {
                    (Some(t), Some(g)) => room.tasks[t].goals[g].awaited.is_some(),
                    _ => false,
                };
                let found = if awaited && image_type(&b) != Some("png") {
                    self.keep_picture(&room.id, &b).map(Some) // the window turns it into PNG
                } else {
                    Ok(None)
                };
                match found {
                    Ok(None) => self.take_picture(room, &q, Way::Inbox, b),
                    Ok(found) => {
                        self.find(room, tid, found);
                        return self.save(room);
                    }
                    Err(e) => Err(e),
                }
            }
        };
        if matches!(r, Ok(Flow::Waits)) {
            self.find(room, tid, Some("…".into()));
        }
        self.after(room, &q, Way::Inbox, "", r);
    }
    fn find(&self, room: &mut Room, tid: &str, found: Option<String>) {
        if let Some(q) = room.waiting.iter_mut().find(|q| q.id == tid) {
            q.found = found;
        }
    }
    /// A reply to the owner that failed is asked for again, on the website when he wants that.
    pub fn retry(&mut self, id: &str, tid: &str, via_browser: bool) -> Told<()> {
        self.go(id, |s, room| {
            let q = turn(room, tid, &[TurnState::Failed])?;
            s.over(room, tid);
            if !s.start(room, Turn { via_browser, ..q })? {
                s.next(room);
            }
            Ok(())
        })
    }
    pub fn skip(&mut self, id: &str, tid: &str) -> Told<()> {
        self.go(id, |s, room| {
            let q = turn(room, tid, &[TurnState::Failed, TurnState::Browser])?;
            let may = matches!(q.kind, Kind::Chat | Kind::Opinion);
            need(may, "أوقف المهمة بدلاً من تخطي الدور.")?;
            if let (Kind::Opinion, (Some(t), _), Some(m)) = (q.kind, whose(room, &q), q.member) {
                room.tasks[t].heard.push(m);
            }
            s.over(room, tid);
            if q.kind == Kind::Chat && !q.back {
                s.answer_back(room, q.ask.as_deref());
            }
            s.save(room);
            s.next(room);
            Ok(())
        })
    }
    /// The team stops waiting for an opinion from a website.
    pub fn later(&mut self, id: &str, tid: &str) -> Told<()> {
        self.go(id, |s, room| {
            let q = turn(room, tid, &[TurnState::Browser])?;
            need(q.kind == Kind::Opinion && !q.late, TURNED)?;
            s.go_on(room, tid);
            Ok(())
        })
    }
    /// Gives a waiting website turn to a member whose program can do it.
    pub fn hand(&mut self, id: &str, tid: &str) -> Told<()> {
        self.go(id, |s, room| {
            let q = turn(room, tid, &[TurnState::Browser])?;
            let able = |m: &Who| s.auto(*m) && s.free(*m) && (q.kind != Kind::Draw || s.draws(*m));
            let who = room.team.iter().copied().find(able);
            let ((Some(t), Some(g)), Some(who)) = (whose(room, &q), who) else {
                return Err(UserError::new("لا يوجد عضو آخر يستطيع هذا الدور الآن.").into());
            };
            let goal = &mut room.tasks[t].goals[g];
            if q.kind == Kind::Check {
                goal.skip.extend(q.member);
            } else {
                goal.member = Some(who);
            }
            s.over(room, tid);
            s.save(room);
            s.next(room);
            Ok(())
        })
    }
    pub fn stop(&mut self, id: &str, tid: &str) -> Told<()> {
        self.go(id, |s, room| {
            turn(room, tid, &[TurnState::Running])?;
            s.abort(tid);
            Ok(())
        })
    }
    /// A website stopped in the middle of this turn. True when somebody else goes on, or when the turn was not worth waiting for.
    pub fn reroute(&mut self, id: &str, tid: &str, why: &str) -> bool {
        let r = self.with(id, |s, room| s.reroute_in(room, tid, why)).unwrap_or(false);
        self.settle();
        r
    }
    fn reroute_in(&mut self, room: &mut Room, tid: &str, why: &str) -> bool {
        let known = ["limit", "login", "check", "nopicture", "page", "silent", "closed", "reply"].contains(&why);
        let q = room.waiting.iter().find(|q| q.id == tid).cloned();
        let (Some(q), true) = (q, known) else { return false };
        let ((Some(t), g), Some(who)) = (whose(room, &q), q.member) else { return false };
        if room.tasks[t].status != TaskState::Running {
            return false;
        }
        let crew = self.crew(room, room.tasks[t].solo).into_iter();
        let others: Vec<Who> = crew.filter(|m| *m != who && self.autonomous(*m) && self.free(*m)).collect();
        if others.is_empty() {
            return false; // he is the only one: it waits for him, and the owner is told
        }
        let n = who.name();
        let shut = matches!(why, "login" | "check") || (why == "limit" && q.kind != Kind::Draw);
        let mut rest = shut.then_some(30 * MIN);
        let task = &mut room.tasks[t];
        let said = match (q.kind, g) {
            (Kind::Opinion, _) => {
                task.heard.push(who);
                format!("ما وصل رأي {n} من موقعه، فكمّل الباقون.")
            }
            (Kind::Study, _) => {
                task.study.get_or_insert_default().heard.push(who);
                format!("ما وصل بحث {n} من موقعه، فكمّل الباقون.")
            }
            (Kind::Debate, _) => {
                task.said.push(format!("{}:{}", q.round, who.id()));
                format!("ما وصل رد {n} من موقعه، فكمّل الباقون.")
            }
            (Kind::Review, _) => {
                task.reviewed.push(who);
                format!("ما وصلت مراجعة {n} للخطة من موقعه، فكمّل الباقون.")
            }
            (Kind::Spec | Kind::Plan | Kind::Report | Kind::Decide | Kind::Sum, _) => {
                rest = rest.or(Some(10 * MIN));
                format!("توقف موقع {n}، فيكمل زميله بدله.")
            }
            (Kind::Draw | Kind::Work | Kind::Check, Some(g)) => {
                let g = &mut task.goals[g];
                let check = q.kind == Kind::Check;
                let sees = |m: Who| g.what == GoalType::File || self.sees(m);
                let next = others.into_iter().find(|m| {
                    !(if check { &g.skip } else { &g.avoid }).contains(m)
                        && (q.kind != Kind::Draw || self.draws(*m))
                        && (!check || (Some(*m) != g.by && sees(*m)))
                });
                let Some(next) = next else { return false };
                if check {
                    g.skip.push(who);
                } else {
                    g.avoid.push(who);
                    g.member = Some(next);
                }
                format!("تعذّر إكمال «{}» لدى {n}، حوّلنا الدور إلى {}.", g.title, next.name())
            }
            _ => return false,
        };
        let id = task.id.clone();
        if let Some(ms) = rest {
            let why = format!("توقف موقع {n}.");
            self.out(who, Block { until: now_ms() + ms, why, cause: Cause::Site, known: false });
        }
        self.over(room, tid);
        self.say(room, Who::App, said, json!({ "task": id }));
        self.save(room);
        self.next(room);
        true
    }
}
