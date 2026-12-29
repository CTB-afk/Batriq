//! Models beside the subscriptions: who stands in for whom, and which project's words may go where.
//! The check is here and again at the last door (`batriq-runtime`), never only in the window.
use crate::*;
use batriq_core::errors::need;
use batriq_core::link::{Caps, Link, Place, Reach};
use indexmap::IndexMap;

/// How a member's turns are done now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Via {
    /// His own program on this computer.
    Program,
    /// His website.
    Site,
    /// A model beside the subscriptions, by its id.
    Link(String),
}
pub(crate) const HERE_ONLY: &str =
    "هذا المشروع على جهازك فقط، وما فيه نموذج على جهازك جاهز الآن. شغّل نموذجك أو غيّر المسموح لهم من صفحة الخطة.";
const GONE: &str = "هذا النموذج غير موجود في قائمتك.";
const MOST: usize = 20;

impl Rooms {
    pub fn link(&self, id: &str) -> Option<&Link> {
        self.set.links.iter().find(|l| l.id == id)
    }
    /// How many projects allow the services that were added.
    pub fn wide(&self) -> usize {
        self.rooms.values().filter(|r| r.reach == Reach::Wide).count()
    }
    /// May the words of a project with this rule go there? The local mode is stronger than any project's own rule.
    pub fn may_reach(&self, reach: Reach, v: &Via) -> bool {
        let place = match v {
            Via::Link(id) => self.link(id).map(Link::place),
            _ => None,
        };
        if place == Some(Place::Here) {
            return true;
        }
        !self.set.local
            && reach != Reach::Here
            && (matches!(v, Via::Program | Via::Site) || (place.is_some() && reach == Reach::Wide))
    }
    /// Until when it is not asked again, or 0.
    pub fn tired(&self, id: &str) -> i64 {
        self.tired.get(id).map(|b| b.until).filter(|u| *u > now_ms()).unwrap_or(0)
    }
    /// Why it is not asked now.
    pub fn tired_of(&self, id: &str) -> Option<&Block> {
        self.tired.get(id).filter(|b| b.until > now_ms())
    }
    /// What he works with when nothing is in the way.
    pub fn seat(&self, m: Who) -> Via {
        self.seat_by(&self.here, m)
    }
    fn seat_by(&self, here: &IndexMap<Who, String>, m: Who) -> Via {
        let own = here.get(&m).filter(|id| id.is_empty() || self.link(id).is_some());
        match own.or(self.set.seats.get(&m)).filter(|id| self.link(id).is_some()) {
            Some(id) => Via::Link(id.clone()),
            None => self.himself(m),
        }
    }
    fn himself(&self, m: Who) -> Via {
        if self.set.account(m) { Via::Program } else { Via::Site }
    }
    pub(crate) fn seat_until(&self, m: Who, v: &Via) -> i64 {
        match v {
            Via::Link(id) => self.tired(id),
            Via::Program => self.program_until(m),
            Via::Site => self.site_until(m),
        }
    }
    /// How he works now, in the project that is being looked at: his own way, or the first stand-in that is allowed there and answers.
    pub fn by(&self, m: Who) -> Via {
        self.by_in(self.reach, m)
    }
    pub fn by_in(&self, reach: Reach, m: Who) -> Via {
        self.by_with(reach, &self.here, m)
    }
    /// The same for a project that nobody is at now.
    pub fn by_room(&self, room: &Room, m: Who) -> Via {
        self.by_with(room.reach, &room.seats, m)
    }
    fn by_with(&self, reach: Reach, here: &IndexMap<Who, String>, m: Who) -> Via {
        // a service that is not allowed here sits in nobody's place: he works himself
        let own = match self.seat_by(here, m) {
            v @ Via::Link(_) if !self.may_reach(reach, &v) => self.himself(m),
            v => v,
        };
        if self.set.standby.is_empty() || !m.member() {
            return own;
        }
        let good = |v: &Via| self.may_reach(reach, v) && self.seat_until(m, v) == 0;
        if good(&own) {
            return own;
        }
        let next = self.set.standby.iter().map(|id| Via::Link(id.clone())).find(good);
        next.unwrap_or(own)
    }
    /// The model that stands in for him now, with what it is.
    pub fn stand_in(&self, reach: Reach, m: Who) -> Option<&Link> {
        match self.by_in(reach, m) {
            Via::Link(id) => self.link(&id),
            _ => None,
        }
    }
    /// Can he look at a picture?
    pub(crate) fn sees(&self, m: Who) -> bool {
        match self.by(m) {
            Via::Link(id) => self.link(&id).is_some_and(|l| l.caps.images == Some(true)),
            _ => m.card().is_some_and(|c| c.sees_images),
        }
    }
    /// The model for light pieces of work, when it may be used here and answers.
    pub(crate) fn light(&self) -> Option<&Link> {
        let id = self.set.light.as_ref()?;
        let v = Via::Link(id.clone());
        (self.may_reach(self.reach, &v) && self.tired(id) == 0).then(|| self.link(id)).flatten()
    }
    /// Which model answers this turn, if not he himself. An error when nobody may.
    pub(crate) fn way_of(&self, room: &Room, q: &Turn, who: Who) -> Told<Option<String>> {
        if who.here() {
            return Ok(None);
        }
        let chosen = q.via.clone().map(Via::Link);
        let chosen = chosen.filter(|v| self.may_reach(room.reach, v) && self.seat_until(who, v) == 0);
        let v = match chosen {
            // an added model writes, and draws nothing
            _ if q.kind == Kind::Draw => match self.by_in(room.reach, who) {
                Via::Link(_) if self.set.account(who) => Via::Program,
                Via::Link(_) => Via::Site,
                v => v,
            },
            Some(v) => v,
            None => self.by_in(room.reach, who),
        };
        if self.may_reach(room.reach, &v) {
            return Ok(match v {
                Via::Link(id) => Some(id),
                _ => None,
            });
        }
        Err(UserError::new(if self.set.local { rights::LOCAL } else { HERE_ONLY }))
    }
    /// It did not answer: it rests, and the next one takes its place. Each time a little longer, so that a program that was closed is not asked all day.
    pub(crate) fn tire(&mut self, id: &str, why: &str, cause: Cause) {
        let n = self.tries.entry(id.to_string()).or_default();
        *n += 1;
        let ms = match cause {
            Cause::Net => [1, 2, 5, 15][(*n).min(4) - 1] * MIN,
            _ => 30 * MIN,
        };
        self.tired.insert(id.into(), Block { until: now_ms() + ms, why: why.into(), cause, known: false });
        self.dirty.settings = true;
    }
    pub(crate) fn answered(&mut self, id: &str) {
        self.tries.remove(id);
        self.dirty.settings |= self.tired.remove(id).is_some();
    }

    // ---- what the owner says ----
    /// Adds one, or puts it in the place of the one with its id.
    pub fn keep_link(&mut self, mut l: Link) -> Told<String> {
        need(!l.model.trim().is_empty(), "اختر النموذج أول.")?;
        l.url = if l.maker.cli() { String::new() } else { batriq_core::link::clean_url(&l.url)? };
        l.key &= !l.maker.cli();
        l.name = batriq_core::text::brief(&l.name, 60);
        need(!l.maker.own() || l.place() != Place::Far, "هذا برنامج على جهاز، وعنوانه خارج شبكتك.")?;
        if l.id.is_empty() {
            l.id = fresh();
        }
        let id = l.id.clone();
        match self.set.links.iter().position(|x| x.id == id) {
            Some(i) => self.set.links[i] = l,
            None => {
                need(self.set.links.len() < MOST, "وصلت إلى 20 نموذجاً. شيل ما لا تستخدمه.")?;
                self.set.links.push(l);
            }
        }
        self.tired.remove(&id);
        self.links_changed();
        Ok(id)
    }
    pub fn drop_link(&mut self, id: &str) {
        let using = |q: &&Turn| q.via.as_deref() == Some(id);
        let l: Vec<String> =
            self.rooms.values().flat_map(|r| turns_of(r).filter(using)).map(|q| q.id.clone()).collect();
        self.set.links.retain(|l| l.id != id);
        self.set.standby.retain(|x| x != id);
        self.set.seats.retain(|_, x| x != id);
        self.set.light.take_if(|x| x == id);
        self.set.sense.take_if(|x| x.link == id);
        self.tired.remove(id);
        l.iter().for_each(|q| self.abort(q));
        self.links_changed();
    }
    /// What it said when it was asked.
    pub fn link_said(&mut self, id: &str, caps: Caps) {
        let Some(l) = self.set.links.iter_mut().find(|l| l.id == id) else { return };
        let ok = caps.ok == Some(true);
        l.caps = Caps { at: Some(now_ms()), ..caps };
        if ok {
            self.answered(id);
        }
        self.links_changed();
    }
    /// Who sits in his place all the time. None: he himself.
    pub fn set_seat(&mut self, m: Who, id: Option<&str>) -> Told<()> {
        need(m.member(), "هذا العضو غير معروف.")?;
        match id {
            Some(id) => {
                need(self.link(id).is_some(), GONE)?;
                self.set.seats.insert(m, id.into());
            }
            None => drop(self.set.seats.shift_remove(&m)),
        }
        self.links_changed();
        Ok(())
    }
    /// The same for one project. None: as it is everywhere. An empty one: he himself. It holds from the next turn, and what is being written goes on.
    pub fn set_room_seat(&mut self, id: &str, m: Who, link: Option<&str>) -> Told<()> {
        need(m.member(), "هذا العضو غير معروف.")?;
        need(link.is_none_or(|x| x.is_empty() || self.link(x).is_some()), GONE)?;
        let name = link.and_then(|x| self.link(x)).map_or(String::new(), |x| x.label().to_string());
        self.go(id, |s, room| {
            if room.seats.get(&m).map(String::as_str) == link {
                return Ok(());
            }
            match link {
                Some(x) => drop(room.seats.insert(m, x.into())),
                None => drop(room.seats.shift_remove(&m)),
            }
            s.here.clone_from(&room.seats);
            let how = match link {
                None => "usual",
                Some("") => "own",
                Some(_) => "model",
            };
            s.deed(room, Some(Who::User), "seat", how, &format!("{}: {name}", m.name()), None, None);
            s.look_once_more(room);
            s.save(room);
            Ok(())
        })?;
        self.wake();
        self.settle();
        Ok(())
    }
    pub fn link_quizzed(&mut self, id: &str, q: batriq_core::link::Quiz) {
        let Some(l) = self.set.links.iter_mut().find(|l| l.id == id) else { return };
        l.quiz = q;
        self.answered(id);
        self.links_changed();
    }
    /// In this order they are asked when a member cannot go on.
    pub fn set_standby(&mut self, l: Vec<String>) -> Told<()> {
        need(l.iter().all(|id| self.link(id).is_some()), GONE)?;
        self.set.standby = unique(l);
        self.links_changed();
        Ok(())
    }
    pub fn set_light(&mut self, id: Option<&str>) -> Told<()> {
        need(id.is_none_or(|id| self.link(id).is_some()), GONE)?;
        self.set.light = id.map(String::from);
        self.links_changed();
        Ok(())
    }
    /// Which models this project's words may be given to. What is being written against the new rule stops now.
    pub fn set_reach(&mut self, id: &str, reach: Reach) -> Told<()> {
        self.go(id, |s, room| {
            if room.reach == reach {
                return Ok(());
            }
            room.reach = reach;
            s.reach = reach;
            let word = match reach {
                Reach::Here => "here",
                Reach::Usual => "usual",
                Reach::Wide => "wide",
            };
            s.deed(room, Some(Who::User), "reach", word, "", None, None);
            s.stop_what_may_not_leave(room);
            s.look_once_more(room);
            s.save(room);
            Ok(())
        })?;
        self.wake();
        self.settle();
        Ok(())
    }
    pub(crate) fn stop_what_may_not_leave(&mut self, room: &Room) {
        let out = |q: &&Turn| {
            let inner = matches!(q.kind, Kind::Try | Kind::Test | Kind::Walk) || q.member.is_none_or(Who::here);
            let v = q.via.clone().map_or(Via::Program, Via::Link);
            !inner && !self.may_reach(room.reach, &v)
        };
        let l: Vec<String> = at_once(room).filter(out).map(|q| q.id.clone()).collect();
        l.iter().for_each(|q| self.abort(q));
    }
    /// Tasks that stopped because nobody was allowed, or nobody answered, look again.
    fn look_once_more(&self, room: &mut Room) {
        for t in room.tasks.iter_mut().filter(|t| t.status == TaskState::Paused) {
            if t.why.starts_with("الوضع المحلي")
                || t.why.starts_with("هذا المشروع على جهازك فقط")
                || (t.held && t.resume_at.is_some())
            {
                t.resume_at = Some(now_ms());
            }
        }
    }
    pub(crate) fn links_changed(&mut self) {
        self.keep_settings();
        for id in self.ids() {
            self.with(&id, |s, room| s.look_once_more(room));
        }
        self.wake();
        self.settle();
    }
}
