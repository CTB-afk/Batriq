//! What a member may do in a project: what the owner said, what he is asked, what he takes back, and the record of what was done.
//! Every check is here, at the moment something is about to happen. The window only shows it.
use crate::*;
use batriq_core::errors::need;
use batriq_core::model::{Deed, Goal, Grant, Op, Rule, Wish};
use batriq_core::secrets;

/// So much of the record stays.
const LOG: usize = 500;
pub(crate) const LOCAL: &str =
    "الوضع المحلي مفعّل، فلا يخرج شيء من جهازك. هذا العضو يعمل عبر الإنترنت، فتوقف حتى توقف الوضع المحلي من الإعدادات.";
const READ_ONLY: &str = "هذا المشروع للقراءة فقط، فلا يكتبون في ملفاته. غيّرها من صلاحيات المشروع، ثم اضغط أكمل.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum May {
    Yes,
    /// He is asked first.
    Ask,
    No,
}
/// The task and the goal something is done for.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct For<'a> {
    pub task: Option<&'a str>,
    pub goal: Option<&'a str>,
}
fn covers(g: &Grant, m: Who, op: Op, f: For) -> bool {
    g.op == Some(op)
        && g.tool.is_empty()
        && g.member == Some(m)
        && g.task.as_deref() == f.task
        && (g.goal.is_none() || g.goal.as_deref() == f.goal)
}
pub(crate) fn over(room: &Room, task: Option<&str>, goal: Option<&str>) -> bool {
    let Some(t) = room.tasks.iter().find(|t| Some(t.id.as_str()) == task) else { return true };
    matches!(t.status, TaskState::Done | TaskState::Attention | TaskState::Cancelled)
        || goal.is_some_and(|g| t.goal(g).is_none_or(Goal::done))
}

impl Rooms {
    /// The project's rule and the member's own: the stricter one holds. What he said for commands is stronger than handing the project over.
    pub fn rule_of(&self, room: &Room, m: Who, op: Op) -> Rule {
        let r = &room.rights;
        if r.read_only && matches!(op, Op::Write | Op::Commands) {
            return Rule::Never;
        }
        // a member's own commands cannot be shut in, so in such a project he has none
        if r.shut && op == Op::Commands && m != Who::App {
            return Rule::Never;
        }
        let usual = if op == Op::Commands && !self.set.full && !room.auto { Rule::Never } else { Rule::Allow };
        let mine = r.members.get(&m).and_then(|l| l.get(&op)).copied();
        let base = r.rules.get(&op).copied().unwrap_or(usual);
        match (base, mine) {
            (Rule::Never, _) | (_, Some(Rule::Never)) => Rule::Never,
            (Rule::Ask, _) | (_, Some(Rule::Ask)) => Rule::Ask,
            _ => Rule::Allow,
        }
    }
    pub(crate) fn may(&self, room: &Room, m: Who, op: Op, f: For) -> May {
        if op == Op::Web && (self.set.local || room.reach == batriq_core::link::Reach::Here) {
            return May::No;
        }
        // a specialist may do less than the member he thinks with, and never more
        if self.bound(room, op, f) {
            return May::No;
        }
        match self.rule_of(room, m, op) {
            Rule::Allow => May::Yes,
            Rule::Never => May::No,
            Rule::Ask if room.rights.grants.iter().any(|g| covers(g, m, op, f)) => May::Yes,
            Rule::Ask if room.rights.refused.iter().any(|g| covers(g, m, op, f)) => May::No,
            Rule::Ask => May::Ask,
        }
    }
    /// The same, and the question is put to him when it is his to say. When he handed the project over nobody is there to answer, and that is never a yes.
    pub(crate) fn wants(&mut self, room: &mut Room, m: Who, op: Op, t: usize, g: Option<usize>) -> May {
        let task = room.tasks[t].id.clone();
        let goal = g.map(|g| room.tasks[t].goals[g].id.clone());
        let f = For { task: Some(&task), goal: goal.as_deref() };
        let may = self.may(room, m, op, f);
        if may != May::Ask {
            return may;
        }
        if room.auto {
            return May::No;
        }
        let same =
            |w: &Wish| w.op == Some(op) && w.member == Some(m) && w.task.as_ref() == Some(&task) && w.goal == goal;
        if !room.rights.asks.iter().any(same) {
            let (title, file) = g.map_or_else(
                || (batriq_core::text::brief(&room.tasks[t].text, 80), String::new()),
                |g| {
                    let g = &room.tasks[t].goals[g];
                    (g.title.clone(), g.path().to_string())
                },
            );
            self.deed(room, Some(m), "ask", op.id(), &title, Some(&task), None);
            let w = Wish {
                id: fresh(),
                op: Some(op),
                member: Some(m),
                task: Some(task),
                goal,
                title,
                file,
                at: now(),
                ..Default::default()
            };
            room.rights.asks.push(w);
            self.save(room);
        }
        May::Ask
    }
    /// Does this project wait for a yes?
    pub(crate) fn wishes(room: &Room, t: &Task) -> bool {
        !room.auto && room.rights.asks.iter().any(|w| w.task.as_ref() == Some(&t.id))
    }
    /// Work goes into the project only while its author may write there. This is the last door, whatever was asked before. False: two changed the same place, and he chooses.
    pub(crate) fn put_in(&mut self, room: &mut Room, t: usize, g: usize) -> Act<bool> {
        let (task, goal) = (&room.tasks[t], &room.tasks[t].goals[g]);
        let by = goal.by.or(goal.member).unwrap_or(Who::App);
        let f = For { task: Some(&task.id), goal: Some(&goal.id) };
        if self.may(room, by, Op::Write, f) != May::Yes {
            let why = if room.rights.read_only {
                READ_ONLY.to_string()
            } else {
                format!("سحبت من {} إذن الكتابة، فبقي عمله في المسودات ولم يدخل المشروع.", by.name())
            };
            return Err(UserError::new(why).into());
        }
        if let Some(why) = self.promote(room, t, g)? {
            let goal = &mut room.tasks[t].goals[g];
            (goal.status, goal.why) = (batriq_core::model::GoalState::NeedsYou, why);
            goal.problems.clear();
            return Ok(false);
        }
        let (task, goal) = (&room.tasks[t], &room.tasks[t].goals[g]);
        let (task, file) = (task.id.clone(), goal.path().to_string());
        self.deed(room, Some(by), "file", &file, "", Some(&task), Some(true));
        Ok(true)
    }
    /// Nobody in this team may write here: the task stops before anything is spent on it.
    pub(crate) fn nobody_writes(&self, room: &Room, crew: &[Who]) -> Option<String> {
        let none = !crew.is_empty() && crew.iter().all(|m| self.rule_of(room, *m, Op::Write) == Rule::Never);
        none.then(|| {
            if room.rights.read_only {
                READ_ONLY.into()
            } else {
                "ما فيه عضو مسموح له يكتب في هذا المشروع. غيّرها من صلاحيات المشروع، ثم اضغط أكمل.".into()
            }
        })
    }
    /// A yes ends with what it was for, and a question about something that is over is not asked any more.
    pub(crate) fn expire(&self, room: &mut Room) {
        let r = std::mem::take(&mut room.rights);
        let gone = |g: &Grant| over(room, g.task.as_deref(), g.goal.as_deref());
        let (ended, grants): (Vec<Grant>, Vec<Grant>) = r.grants.into_iter().partition(gone);
        let refused = r.refused.into_iter().filter(|g| !gone(g)).collect();
        let still = |w: &Wish| {
            // one for a tool goes with the reply that asked for it, also where there is no task at all
            if w.tool.is_empty() {
                !over(room, w.task.as_deref(), w.goal.as_deref())
            } else {
                self.pending.contains_key(&w.turn)
            }
        };
        let asks = r.asks.into_iter().filter(still).collect();
        room.rights = batriq_core::model::Rights { grants, refused, asks, ..r };
        for g in ended {
            self.deed(room, g.member, "ended", g.op.map_or("", Op::id), "", g.task.as_deref(), None);
        }
    }

    // ---- what the owner does ----
    fn stop_what_may_not(&mut self, room: &mut Room) -> usize {
        let running: Vec<Turn> = at_once(room).cloned().collect();
        let mut n = 0;
        for q in running {
            let m = q.member.unwrap_or(Who::App);
            let f = For { task: q.task.as_deref(), goal: q.goal.as_deref() };
            let no = |op| self.may(room, m, op, f) != May::Yes;
            let writes = q.kind == Kind::Work && no(Op::Write);
            let looks = (q.kind == Kind::Study || q.opens) && no(Op::Web);
            let tries = q.kind == Kind::Try && no(Op::Pages)
                || q.kind == Kind::Walk && (room.rights.read_only || no(Op::Pages))
                || q.kind == Kind::Test && !self.tests_state(room).is_some_and(|s| s.on);
            if (q.full && no(Op::Commands)) || writes || looks || tries {
                self.abort(&q.id);
                n += 1;
            }
        }
        n
    }
    fn after_a_change(&mut self, room: &mut Room) {
        // asked again only if it still has to be
        let asks = std::mem::take(&mut room.rights.asks);
        room.rights.asks = asks
            .into_iter()
            .filter(|w| {
                if !w.tool.is_empty() {
                    return true; // looked at below, with its turn
                }
                let f = For { task: w.task.as_deref(), goal: w.goal.as_deref() };
                w.member.zip(w.op).is_some_and(|(m, op)| self.may(room, m, op, f) == May::Ask)
            })
            .collect();
        self.stop_what_may_not(room);
        self.tools_again(room);
        self.save(room);
        self.next(room);
    }
    /// `member` none: the whole project. `rule` none: as it is for the project, or for the app.
    pub fn set_rule(&mut self, id: &str, member: Option<Who>, op: Op, rule: Option<Rule>) -> Told<()> {
        self.go(id, |s, room| {
            need(member.is_none_or(|m| room.team.contains(&m)), desk::UNKNOWN)?;
            need(op != Op::Programs || rule != Some(Rule::Ask), desk::UNKNOWN)?;
            let l = match member {
                Some(m) => room.rights.members.entry(m).or_default(),
                None => &mut room.rights.rules,
            };
            match rule {
                Some(r) => l.insert(op, r),
                None => l.shift_remove(&op),
            };
            room.rights.members.retain(|_, l| !l.is_empty());
            // a new rule is a new answer
            let about = |g: &Grant| g.op == Some(op) && (member.is_none() || g.member == member);
            room.rights.refused.retain(|g| !about(g));
            if rule == Some(Rule::Never) {
                room.rights.grants.retain(|g| !about(g));
            }
            let said = rule.map_or("usual", |r| match r {
                Rule::Allow => "allow",
                Rule::Ask => "ask",
                Rule::Never => "never",
            });
            s.deed(
                room,
                Some(Who::User),
                "rule",
                op.id(),
                &parts([member.map(|m| m.id().to_string()), Some(said.into())], " "),
                None,
                None,
            );
            s.after_a_change(room);
            Ok(())
        })
    }
    pub fn set_read_only(&mut self, id: &str, on: bool) -> Told<()> {
        self.go(id, |s, room| {
            if room.rights.read_only == on {
                return Ok(());
            }
            room.rights.read_only = on;
            s.deed(room, Some(Who::User), "rule", "readonly", if on { "on" } else { "off" }, None, None);
            s.after_a_change(room);
            Ok(())
        })
    }
    /// Its code is shut in from now on, or no longer. What is running stops: it began under the other rule.
    pub fn set_shut(&mut self, id: &str, on: bool) -> Told<()> {
        self.go(id, |s, room| {
            if room.rights.shut == on {
                return Ok(());
            }
            room.rights.shut = on;
            // a yes for its server or its tests was a yes to run them outside
            (room.dev, room.tests) = (None, None);
            s.deed(room, Some(Who::User), "rule", "shut", if on { "on" } else { "off" }, None, None);
            s.after_a_change(room);
            Ok(())
        })
    }
    /// His answer. `whole`: for the task, not only for this goal. Said twice it is one answer.
    pub fn answer_wish(&mut self, id: &str, wish: &str, yes: bool, whole: bool) -> Told<()> {
        self.go(id, |s, room| {
            let Some(at) = room.rights.asks.iter().position(|w| w.id == wish) else { return Ok(()) };
            let w = room.rights.asks.remove(at);
            let (Some(op), Some(m)) = (w.op, w.member) else { return Ok(()) };
            if !w.tool.is_empty() {
                s.answer_tool(room, w, yes, whole);
                s.save(room);
                return Ok(());
            }
            let g = Grant {
                id: fresh(),
                op: Some(op),
                member: Some(m),
                task: w.task.clone(),
                goal: w.goal.clone().filter(|_| !whole),
                at: now(),
                ..Default::default()
            };
            s.deed(
                room,
                Some(Who::User),
                if yes { "yes" } else { "no" },
                op.id(),
                &format!("{} {}", m.id(), w.title),
                w.task.as_deref(),
                None,
            );
            if yes {
                if whole {
                    room.rights.asks.retain(|x| !(x.op == g.op && x.member == g.member && x.task == g.task));
                }
                room.rights.grants.push(g);
            } else {
                room.rights.refused.push(g);
            }
            s.save(room);
            s.next(room);
            Ok(())
        })
    }
    /// Taken back means now: whoever is using it stops, and what he did is kept.
    pub fn take_back(&mut self, id: &str, grant: &str) -> Told<()> {
        self.go(id, |s, room| {
            let Some(at) = room.rights.grants.iter().position(|g| g.id == grant) else { return Ok(()) };
            let g = room.rights.grants.remove(at);
            let (op, name) = (g.op.map_or("", Op::id), g.member.map_or("", Who::name));
            s.deed(room, Some(Who::User), "back", op, g.member.map_or("", Who::id), g.task.as_deref(), None);
            // it is a no until he says otherwise, not another question at once
            room.rights.refused.push(g);
            let text = if s.stop_what_may_not(room) > 0 {
                format!("سحبت الإذن من {name}، فتوقف دوره الآن. ما عمله محفوظ.")
            } else {
                format!("سحبت الإذن من {name}.")
            };
            s.say(room, Who::App, text, Value::Null);
            s.save(room);
            s.next(room);
            Ok(())
        })
    }
    /// Nothing leaves this computer: whoever works over the internet stops now.
    pub fn set_local(&mut self, on: bool) {
        if self.set.local == on {
            return;
        }
        self.set.local = on;
        self.keep_settings();
        for id in self.ids() {
            self.with(&id, |s, room| {
                if on {
                    s.stop_what_may_not_leave(room);
                } else {
                    for t in room
                        .tasks
                        .iter_mut()
                        .filter(|t| t.status == TaskState::Paused && t.why.starts_with("الوضع المحلي"))
                    {
                        t.resume_at = Some(now_ms());
                    }
                    s.save(room);
                }
            });
        }
        self.wake();
        self.settle();
    }
    /// Passwords and keys are taken out of what members are sent.
    pub fn set_hide(&mut self, on: bool) {
        self.set.hide = on;
        self.keep_settings();
        self.settle();
    }

    // ---- secrets ----
    /// What he is sent, without the secrets in it.
    pub(crate) fn without_secrets(&self, room: &mut Room, q: &mut Turn) {
        if !self.set.hide {
            return;
        }
        let (text, n) = secrets::hide(&q.prompt);
        if n == 0 {
            return;
        }
        q.prompt = text;
        let first = !room.log.iter().any(|d| d.kind == "secret" && d.task == q.task);
        // once for each who would have got it, not once for every question
        if !room.log.iter().any(|d| d.kind == "secret" && d.task == q.task && d.by == q.member) {
            self.deed(room, q.member, "secret", &n.to_string(), "", q.task.as_deref(), None);
        }
        if first {
            let text = "حجبنا كلمات سر أو مفاتيح قبل ما توصل للأعضاء. مكانها رمز، وترجع قيمتها في ملفاتك وحدها.";
            self.say(room, Who::App, text, json!({ "task": q.task }));
        }
    }
    /// A file he wrote gets the owner's values back where he left their names. They come from the project and the talk, never from him.
    pub(crate) fn with_secrets(&self, room: &Room, text: String) -> String {
        if !secrets::has_name(&text) {
            return text;
        }
        let from = self.own_texts(room);
        secrets::show(&text, &secrets::known(from.iter().map(String::as_str)))
    }

    // ---- the record ----
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn deed(
        &self,
        room: &mut Room,
        by: Option<Who>,
        kind: &str,
        what: &str,
        note: &str,
        task: Option<&str>,
        ok: Option<bool>,
    ) {
        let clean =
            |s: &str, n: usize| batriq_core::text::brief(&secrets::hide(&batriq_core::live::plain_words(s)).0, n);
        room.log.push(Deed {
            at: now(),
            by,
            kind: kind.into(),
            what: clean(what, 200),
            note: clean(note, 200),
            task: task.map(Into::into),
            ok,
            ..Default::default()
        });
        keep_last(&mut room.log, LOG);
    }
}
