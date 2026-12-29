//! Who can take a turn, and who should.
use crate::desk::{Now, Out};
use crate::links::Via;
use crate::{Cause, MIN, Rooms, at_once, unique};
use batriq_core::experts::{Means, Profile, profile, rank};
use batriq_core::model::{Goal, GoalState, GoalType, Kind, Owned, Room, Task, Who};
use batriq_core::prompts::Desk;
use batriq_core::when::now_ms;

pub(crate) const LOW: f64 = 3.0;
const THIN: f64 = 15.0;
const RICHER: f64 = 30.0;
const SOON: i64 = 360 * MIN;

/// Who takes the last look.
pub(crate) enum Auditor {
    Him(Option<Who>),
    /// Only authors who judged themselves are free, and these come back soon.
    Wait(Vec<Who>),
}
impl Rooms {
    /// He works without the owner carrying his messages: through his program, or a model that stands in for him.
    pub fn auto(&self, m: Who) -> bool {
        !matches!(self.by(m), Via::Site)
    }
    /// It is his own program on this computer, which can also open files, run commands and look things up.
    pub fn program(&self, m: Who) -> bool {
        matches!(self.by(m), Via::Program)
    }
    /// He works on his website by himself, through the browser extension.
    pub fn site(&self, m: Who) -> bool {
        self.set.sites.get(&m) == Some(&true) && matches!(self.by(m), Via::Site)
    }
    pub fn autonomous(&self, m: Who) -> bool {
        self.auto(m) || self.site(m)
    }
    pub(crate) fn draws(&self, m: Who) -> bool {
        m.card().is_some_and(|c| match self.by(m) {
            Via::Program => c.makes_images,
            Via::Site => c.site_images,
            Via::Link(_) => false,
        })
    }
    pub(crate) fn makers(&self, room: &Room) -> Vec<Who> {
        room.team.iter().copied().filter(|m| self.draws(*m)).collect()
    }
    /// The least that is left in any window his program reported, or None when it reported none. Never estimated.
    pub fn left(&self, m: Who) -> Option<f64> {
        let l = self.usage.get(&m).filter(|_| self.program(m))?;
        l.iter().filter(|w| w.resets.is_some_and(|r| r > now_ms())).filter_map(|w| w.left).min_by(f64::total_cmp)
    }
    pub(crate) fn thin(&self, m: Who) -> bool {
        self.left(m).is_some_and(|n| n - f64::from(self.set.floor) < THIN)
    }
    /// The first in the list, unless he is nearly out and somebody after him is not.
    pub(crate) fn spare(&self, l: &[Who]) -> Option<Who> {
        l.iter().find(|m| !self.thin(**m)).or(l.first()).copied()
    }
    /// Somebody with clearly more left, when the one the plan chose is nearly out.
    pub(crate) fn richer(&self, m: Who, able: &[Who]) -> Option<Who> {
        let n = self.left(m).filter(|_| self.thin(m))?;
        let has = |x: &Who| self.left(*x).filter(|l| *x != m && self.auto(*x) && self.free(*x) && l - n >= RICHER);
        let mut l: Vec<(Who, f64)> = able.iter().filter_map(|x| Some((*x, has(x)?))).collect();
        l.sort_by(|a, b| b.1.total_cmp(&a.1));
        l.first().map(|x| x.0)
    }
    /// Time until which this member should not be used, or 0. A website's own limits are not known: only that it has just stopped.
    pub(crate) fn until(&self, m: Who) -> i64 {
        self.seat_until(m, &self.by(m))
    }
    fn blocked_until(&self, m: Who) -> i64 {
        self.blocked.get(&m).map(|b| b.until).filter(|u| *u > now_ms()).unwrap_or(0)
    }
    pub(crate) fn site_until(&self, m: Who) -> i64 {
        if self.set.sites.get(&m) == Some(&true) { self.blocked_until(m) } else { 0 }
    }
    pub(crate) fn program_until(&self, m: Who) -> i64 {
        let (now, blocked) = (now_ms(), self.blocked_until(m));
        let least = LOW.max(f64::from(self.set.floor));
        let used = self.usage.get(&m).into_iter().flatten().filter(|w| w.left.is_some_and(|l| l <= least));
        used.filter_map(|w| w.resets).filter(|r| *r > now).fold(blocked, i64::max)
    }
    pub fn free(&self, m: Who) -> bool {
        self.until(m) == 0
    }
    /// Why he cannot be used now. None when he can.
    pub fn out_of(&self, m: Who) -> Option<Out> {
        let (until, now) = (Some(self.until(m)).filter(|u| *u > 0)?, now_ms());
        if let Via::Link(id) = self.by(m) {
            let cause = self.tired_of(&id).map_or(Cause::Net, |b| b.cause);
            return Some(Out { until, cause, known: false, sure: false });
        }
        let said = self.blocked.get(&m).filter(|b| b.until > now);
        let counted = self.left(m).filter(|n| *n <= LOW.max(f64::from(self.set.floor)));
        let cause = match said {
            Some(b) if counted.is_none() || matches!(b.cause, Cause::Login | Cause::Net) => b.cause,
            _ if counted.is_some_and(|n| n > LOW) => Cause::Floor,
            _ => Cause::Usage,
        };
        Some(Out { until, cause, known: counted.is_some() || said.is_some_and(|b| b.known), sure: counted.is_some() })
    }
    /// Can the task he looks at go on now?
    pub(crate) fn now_in(&self, room: &Room) -> Now {
        use batriq_core::model::TaskState::*;
        let first = |l: &[_]| room.tasks.iter().find(|t| l.contains(&t.status));
        let t = first(&[Running]).or_else(|| first(&[Approve, Paused, Queued])).or(room.tasks.last());
        let crew = self.crew(room, t.is_some_and(|t| t.solo));
        let out: Vec<Out> = crew.iter().filter_map(|m| self.out_of(*m)).collect();
        if out.len() < crew.len() || crew.is_empty() {
            return Now { can: !crew.is_empty(), ..Default::default() };
        }
        let near = out.iter().min_by_key(|o| o.until);
        Now {
            can: false,
            again: out.iter().any(|o| !o.sure),
            back: near.map_or(0, |o| o.until),
            known: near.is_some_and(|o| o.known),
            cut: !self.online,
        }
    }
    /// Who takes turns in this task: everyone, or only those who work alone while the owner is away.
    pub(crate) fn crew(&self, room: &Room, solo: bool) -> Vec<Who> {
        let own: Vec<Who> = room.team.iter().copied().filter(|m| self.autonomous(*m)).collect();
        if solo && !own.is_empty() { own } else { room.team.clone() }
    }
    /// Can he be given a turn without the owner carrying it?
    pub(crate) fn alone_in(&self, t: &Task, m: Who) -> bool {
        self.auto(m) || (t.solo && self.site(m))
    }
    pub(crate) fn desk(&self, room: &Room) -> Desk {
        Desk {
            title: room.title.clone(),
            team: room.team.clone(),
            auto: room.auto,
            node: self.can.node,
            ..Default::default()
        }
    }
    /// The room as the planner sees it: no goals for someone who is out for long.
    pub(crate) fn around(&self, room: &Room, t: &Task) -> Desk {
        let crew = self.crew(room, t.solo);
        let soon = now_ms() + 60 * MIN;
        let team = room.team.iter().copied();
        let team: Vec<Who> = team.filter(|m| (crew.contains(m) || self.draws(*m)) && self.until(*m) < soon).collect();
        let left = team.iter().filter_map(|m| Some(format!("{} {}%", m.name(), self.left(*m)?)));
        Desk {
            solo: t.solo,
            left: left.collect::<Vec<_>>().join("، "),
            makers: team.iter().copied().filter(|m| self.draws(*m)).collect(),
            manual: team.iter().copied().filter(|m| !self.autonomous(*m)).collect(),
            team,
            ..self.desk(room)
        }
    }
    /// The same members, the proven one first.
    pub(crate) fn ranked(&self, room: &Room, l: &[Who], kind: Option<&str>) -> Vec<Who> {
        rank(l, &self.past(room), kind)
    }
    /// Whoever can work without the owner comes first. `not`: they tried already, or took a side.
    pub(crate) fn lead(&self, room: &Room, t: &Task, not: &[Who]) -> Option<Who> {
        let all = self.crew(room, t.solo);
        let rest: Vec<Who> = all.iter().copied().filter(|m| !not.contains(m)).collect();
        let able = |m: &Who| self.auto(*m) && self.free(*m);
        if let Some(m) = self.chief(room).filter(|m| rest.contains(m) && able(m)) {
            return Some(m);
        }
        let crew = if rest.iter().any(able) { rest } else { all };
        let own: Vec<Who> = crew.iter().copied().filter(able).collect();
        let free: Vec<Who> = crew.iter().copied().filter(|m| self.free(*m)).collect();
        self.spare(&self.ranked(room, &own, None)).or_else(|| self.ranked(room, &free, None).first().copied())
    }
    /// The last look belongs to somebody who did not write it.
    pub(crate) fn auditor(&self, room: &Room, t: &Task) -> Auditor {
        let crew: Vec<Who> = self.crew(room, t.solo).into_iter().filter(|m| self.autonomous(*m)).collect();
        let done = || t.goals.iter().filter(|g| g.done());
        let own = |m: Who| done().any(|g| g.by == Some(m) && g.checked_by.is_none_or(|c| c == m));
        let wrote = |m: Who| done().filter(|g| g.by == Some(m) && g.what == GoalType::File).count();
        let who = crew.iter().copied().filter(|m| self.free(*m)).min_by_key(|m| (own(*m), wrote(*m), self.thin(*m)));
        if let Some(w) = who.filter(|w| own(*w)) {
            let soon = now_ms() + SOON;
            // a member with no program or no sign-in does not come back by himself
            let back = |m: &Who| self.out_of(*m).is_some_and(|o| o.cause != Cause::Login && o.until < soon);
            let l: Vec<Who> = crew.into_iter().filter(|m| *m != w && back(m)).collect();
            if !l.is_empty() {
                return Auditor::Wait(l);
            }
        }
        Auditor::Him(who.or_else(|| self.lead(room, t, &[])))
    }
    /// Somebody who can judge now what `lead` judged of his own work, and which of those requirements he may judge.
    pub(crate) fn other(&self, room: &Room, t: &Task, lead: Option<Who>, own: &[Owned]) -> Option<(Who, Vec<u32>)> {
        let crew = self.crew(room, t.solo).into_iter();
        let can: Vec<(Who, Vec<u32>)> = crew
            .filter(|m| Some(*m) != lead && self.alone_in(t, *m) && self.free(*m))
            .map(|m| {
                let mine = own.iter().filter(|c| !authors(t, c.file.as_deref()).contains(&m));
                (m, mine.map(|c| c.id).collect())
            })
            .collect();
        let most = can.iter().map(|c| c.1.len()).max().filter(|n| *n > 0)?;
        let best: Vec<Who> = can.iter().filter(|c| c.1.len() == most).map(|c| c.0).collect();
        let who = self.spare(&best)?;
        can.into_iter().find(|c| c.0 == who)
    }
    /// Has a piece of work in his hands. A drawing, a look at the internet or a word in the chat does not keep him from one.
    pub(crate) fn busy_with(&self, room: &Room, m: Who) -> bool {
        at_once(room).any(|q| q.member == Some(m) && !matches!(q.kind, Kind::Draw | Kind::Study | Kind::Chat))
    }
    /// Until when his program draws nothing, or 0. He may be free for everything else.
    pub(crate) fn dry(&self, m: Who) -> i64 {
        let at = self.set.dry.get(&m).copied().filter(|at| *at > now_ms());
        at.filter(|_| matches!(self.by(m), Via::Program)).unwrap_or(0)
    }
    /// Who can make this picture without the owner. After a failure the picture goes to the website instead (`site`).
    pub(crate) fn painters(&self, room: &Room, g: Option<&Goal>) -> Vec<Who> {
        let here = self.set.paint && !g.is_some_and(|g| g.site);
        let can = |m: &Who| {
            m.card().is_some_and(|c| c.makes_images)
                && match self.by(*m) {
                    Via::Program => self.free(*m) && self.dry(*m) == 0,
                    Via::Site => here,
                    Via::Link(_) => false,
                }
        };
        room.team.iter().copied().filter(can).collect()
    }
    /// A model beside the subscriptions cannot look anything up.
    pub(crate) fn blind_to_web(&self, m: Who) -> bool {
        matches!(self.by(m), Via::Link(_))
    }
    fn means(&self, m: Who, full: bool) -> Means {
        Means {
            auto: self.auto(m),
            link: matches!(self.by(m), Via::Link(_)),
            sees: self.sees(m),
            alone: self.site(m),
            full,
            draws: self.draws(m),
            study: self.set.study && self.can.source && !matches!(self.by(m), Via::Link(_)),
        }
    }
    /// What a member is and can do now, and how his work here went.
    pub(crate) fn profile(&self, m: Who, room: &Room) -> Profile {
        profile(
            m,
            self.means(
                m,
                self.set.full
                    && self.rule_of(room, m, batriq_core::model::Op::Commands) == batriq_core::model::Rule::Allow,
            ),
            &self.past(room),
        )
    }
    /// When he last truly answered in any project here. Nothing is asked of him to know it.
    pub fn last_answer(&self, m: Who) -> Option<String> {
        let last = |r: &Room| r.messages.iter().rev().find(|x| x.from == Some(m)).map(|x| x.at.clone());
        self.rooms.values().filter_map(last).max()
    }
    pub fn profile_of(&self, m: Who) -> Profile {
        let tasks: Vec<&Task> = self.rooms.values().flat_map(|r| &r.tasks).collect();
        profile(m, self.means(m, self.set.full), &tasks)
    }
}
/// Who wrote this file in this task.
pub(crate) fn authors(t: &Task, file: Option<&str>) -> Vec<Who> {
    let his = |g: &&Goal| {
        g.status == GoalState::Done
            && (g.file.as_deref() == file || file.is_some_and(|f| g.also.iter().any(|a| a == f)))
    };
    unique(t.goals.iter().filter(his).filter_map(|g| g.by))
}
