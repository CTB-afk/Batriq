//! The project's own tests, and what changed in its look since the last trial.
//! A test that failed, or that he did not let run, keeps the project from being called ready until it passes or he takes it without it.
use crate::project::find_task;
use crate::*;
use batriq_core::clock::note;
use batriq_core::errors::need;
use batriq_core::gate;
use batriq_core::model::{DevMark, Op, Rule, Shift, Slip, TestRun, Tested, Trial};
use batriq_system::suites::suites_of;
use serde::Serialize;

/// Smaller than this is a clock on the page, or the noise of a picture.
const SAME: f64 = 0.002;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TestsState {
    pub commands: Vec<String>,
    /// Why each of those that cannot run cannot.
    pub missing: Vec<String>,
    pub on: bool,
    /// He allowed it, and what decides the commands changed since.
    pub changed: bool,
    pub can: bool,
    pub full: bool,
}
pub(crate) fn failed(t: &Task) -> Vec<&TestRun> {
    t.tested.iter().flat_map(|x| &x.runs).filter(|r| r.ok == Some(false)).collect()
}
pub(crate) fn told(r: &TestRun) -> String {
    let n = r.passed + r.failed;
    let count = if n > 0 { format!("فشل {} من {n}", r.failed) } else { "فشلت".into() };
    let words = r.said.lines().take(4).collect::<Vec<_>>().join("، ");
    if words.is_empty() { format!("{}: {count}", r.command) } else { format!("{}: {count}. {words}", r.command) }
}
impl Rooms {
    pub(crate) fn tests_state(&self, room: &Room) -> Option<TestsState> {
        if !self.can.tests {
            return None;
        }
        let s = suites_of(&self.base(room).ok()?);
        if s.list.is_empty() {
            return None;
        }
        let rule = self.rule_of(room, Who::App, Op::Commands);
        let (full, same) = (rule == Rule::Allow, room.tests.as_ref().is_some_and(|x| x.mark == s.mark));
        // saying nothing is not a no: he may allow these alone. A no he said himself is.
        let no = room.rights.read_only || room.rights.rules.get(&Op::Commands) == Some(&Rule::Never);
        let can = !no && s.list.iter().any(|x| x.missing.is_none());
        Some(TestsState {
            missing: s.list.iter().filter_map(|x| x.missing.clone()).collect(),
            commands: s.list.into_iter().map(|x| x.command).collect(),
            on: can && (full || same),
            changed: !full && room.tests.is_some() && !same,
            can,
            full,
        })
    }
    /// What the door is told of them.
    pub(crate) fn tests_at_the_door(&self, room: &Room, t: &Task) -> Option<gate::Tests> {
        let s = self.tests_state(room)?;
        let now = t.tested.as_ref().filter(|x| x.made == room.made.len() && x.skipped.is_none());
        let bad: Vec<String> = now.iter().flat_map(|x| &x.runs).filter(|r| r.ok == Some(false)).map(told).collect();
        let idle = |r: &&TestRun| r.ok.is_none();
        let idle: Vec<String> =
            now.iter().flat_map(|x| &x.runs).filter(idle).map(|r| format!("{}: {}", r.command, r.said)).collect();
        let reason = if let Some(x) = t.tested.as_ref().and_then(|x| x.skipped.clone()) {
            x
        } else if !s.can {
            // the reason of the project itself, and only then his own rule
            s.missing.first().cloned().unwrap_or_else(|| "صلاحيات المشروع تمنع تشغيل الأوامر.".into())
        } else if s.changed {
            "تغيّرت ملفاتها بعد أن سمحت بها. راجع التغيير واسمح بها من جديد.".into()
        } else if !s.on {
            "تحتاج إذنك لأنها تشغّل كود المشروع على جهازك.".into()
        } else {
            "تغيّرت الملفات بعد آخر مرة.".into()
        };
        Some(gate::Tests {
            names: s.commands.join("، "),
            ran: now.is_some(),
            passed: now.iter().flat_map(|x| &x.runs).map(|r| r.passed).sum(),
            bad,
            idle,
            why: reason,
            waived: t.untested.is_some() || off(t),
        })
    }
    pub(crate) fn due_tests(&self, room: &Room, t: usize) -> bool {
        let task = &room.tasks[t];
        let fresh = task.tested.as_ref().is_some_and(|x| x.made == room.made.len());
        !fresh
            && !off(task)
            && task.untested.is_none()
            && task.goals.iter().any(|g| g.done())
            && self.tests_state(room).is_some_and(|s| s.on)
    }
    pub(crate) fn test_out(&mut self, room: &mut Room, t: usize) -> Act {
        let root = self.base(room)?;
        let mut q = Turn {
            id: fresh(),
            since: now(),
            kind: Kind::Test,
            member: Some(Who::App),
            task: Some(room.tasks[t].id.clone()),
            ..Default::default()
        };
        q.more.insert("made".into(), room.made.len().into());
        self.running.insert(q.id.clone());
        let s = suites_of(&root);
        let what = s.list.iter().map(|x| x.command.as_str()).collect::<Vec<_>>().join("، ");
        self.deed(room, Some(Who::App), "run", &what, "", q.task.as_deref(), None);
        self.out.push(Do::Test { turn: q.id.clone(), root, mark: s.mark, shut: room.rights.shut });
        room.turn = Some(q);
        self.save(room);
        Ok(())
    }
    /// The tests ran, or could not.
    pub fn tested(&mut self, turn: &str, r: Result<Vec<TestRun>, Fail>) {
        self.running.remove(turn);
        let Some(id) = self.room_of(turn) else { return };
        self.with(&id, |s, room| {
            let q = room.turn.take_if(|q| q.id == turn);
            let task = q.as_ref().and_then(|q| room.tasks.iter().position(|t| Some(&t.id) == q.task.as_ref()));
            if let (Some(q), Some(t)) = (q, task) {
                let r = match r {
                    Ok(runs) => Some(Tested { runs, ..Default::default() }),
                    Err(e) if e.kind == Trouble::Stopped || q.dropped => None,
                    Err(e) => Some(Tested { skipped: Some(e.text), ..Default::default() }),
                };
                if let Some(x) = r
                    && let Err(e) = s.take_tests(room, t, &q, x)
                {
                    e.log();
                    let text = e.told().text;
                    s.say(room, Who::App, text, Value::Null);
                }
            }
            s.save(room);
        });
        self.later.push_back(Later::Next(id));
        self.settle();
    }
    fn take_tests(&mut self, room: &mut Room, t: usize, q: &Turn, mut x: Tested) -> Act {
        x.made = q.more.get("made").and_then(Value::as_u64).unwrap_or(0) as usize;
        x.at = now();
        let names = x.runs.iter().map(|r| r.command.as_str()).collect::<Vec<_>>().join("، ");
        let text = if let Some(why) = &x.skipped {
            format!("ما انشغلت اختبارات المشروع: {why}")
        } else if x.runs.iter().any(|r| r.ok == Some(false)) {
            let bad = x.runs.iter().filter(|r| r.ok == Some(false)).map(told);
            format!("شغّلنا اختبارات المشروع على نسخة مؤقتة، وفشل منها:\n{}", dashes(bad))
        } else if x.runs.iter().all(|r| r.ok == Some(true)) {
            let n: u32 = x.runs.iter().map(|r| r.passed).sum();
            let n = if n > 0 { format!(" ({n})") } else { String::new() };
            format!("شغّلنا اختبارات المشروع على نسخة مؤقتة ({names}). نجحت كلها{n}.")
        } else {
            let idle = x.runs.iter().filter(|r| r.ok.is_none()).map(|r| format!("{}: {}", r.command, r.said));
            format!("اختبارات من المشروع ما انشغلت:\n{}", dashes(idle))
        };
        let task = &mut room.tasks[t];
        if task.status == TaskState::Running {
            for r in x.runs.iter().filter(|r| r.ok == Some(false)) {
                kit::slip(
                    task,
                    Slip {
                        what: told(r),
                        place: r.command.clone(),
                        from: Some(Who::App),
                        kind: "tests".into(),
                        ..Default::default()
                    },
                );
            }
        }
        let good = x.skipped.is_none();
        note(task, q, good, "");
        let told = json!({ "task": task.id, "tests": true });
        if let Some(old) = task.tested.replace(x).filter(|x| x.skipped.is_none()) {
            task.tested_before.push(old);
            let most = task.tested_before.len().saturating_sub(5);
            task.tested_before.drain(..most);
        }
        let again = task.status == TaskState::Attention && task.gate.is_some();
        self.say(room, Who::App, text, told);
        if again {
            self.end(room, t)?;
        }
        Ok(())
    }
    /// The owner lets them run, or takes it back. What waited only for this is tried at once.
    pub fn allow_tests(&mut self, id: &str, on: bool) -> Told<()> {
        self.go(id, |s, room| {
            let x = s.tests_state(room);
            need(!on || x.as_ref().is_some_and(|x| x.can), "ما فيه اختبارات تقدر تشتغل هنا.")?;
            let names = x.map_or(String::new(), |x| x.commands.join("، "));
            let mark = suites_of(&s.base(room)?).mark;
            room.tests = on.then(|| DevMark { mark, at: now(), ..Default::default() });
            let text = if on {
                format!("سمحت بتشغيل اختبارات المشروع ({names}) على نسخة مؤقتة. إن تغيّرت ملفاتها أطلب إذنك من جديد.")
            } else {
                "ألغيت السماح بتشغيل اختبارات المشروع.".into()
            };
            s.say(room, Who::App, text, Value::Null);
            if !on && room.turn.as_ref().is_some_and(|q| q.kind == Kind::Test) {
                let q = room.turn.as_ref().map(|q| q.id.clone()).unwrap_or_default();
                s.abort(&q);
            }
            s.save(room);
            if on
                && !s.busy_here(room)
                && let Some(t) = room.tasks.iter().rposition(waits_to_end)
                && s.due_tests(room, t)
            {
                s.test_out(room, t)?;
            }
            Ok(())
        })
    }
    pub(crate) fn busy_here(&self, room: &Room) -> bool {
        room.turn.is_some() || room.tasks.iter().any(|t| matches!(t.status, TaskState::Running | TaskState::Queued))
    }
    /// Run them now, for example after he changed something himself.
    pub fn test_now(&mut self, id: &str) -> Told<()> {
        self.go(id, |s, room| {
            let over = |t: &Task| matches!(t.status, TaskState::Done | TaskState::Attention);
            let t = room.tasks.iter().rposition(over);
            let t = t.ok_or_else(|| UserError::new("ما فيه شغل مخلّص نختبره بعد."))?;
            need(!s.busy_here(room), "الفريق يعمل الآن. جرّبها بعد أن ينتهوا.")?;
            need(s.tests_state(room).is_some_and(|x| x.on), "اسمح بتشغيل اختبارات المشروع أولاً.")?;
            s.test_out(room, t)
        })
    }
    /// The quality report as a page of its own, beside the drafts of the project.
    pub fn keep_paper(&mut self, id: &str, task: &str, page: &str) -> Told<String> {
        self.go(id, |s, room| {
            let t = find_task(room, task)?;
            let rel = format!("drafts/quality-{}.html", now_ms());
            write(&s.dir(room, &rel), page.as_bytes())?;
            room.tasks[t].paper = Some(rel.clone());
            s.save(room);
            Ok(rel)
        })
    }
    /// The look changed and he meant it, or the team did.
    pub fn meant(&mut self, id: &str, task: &str) -> Told<()> {
        self.go(id, |s, room| {
            let t = find_task(room, task)?;
            for d in room.tasks[t].trial.iter_mut().flat_map(|x| x.diffs.values_mut()) {
                d.meant = true;
            }
            s.save(room);
            Ok(())
        })
    }
    /// Against the pictures of the last trial of this project, whichever task it was in.
    pub(crate) fn compare_looks(&self, room: &Room, x: &mut Trial, stamp: i64) {
        let past = room.tasks.iter().flat_map(|t| t.trials.iter().chain(&t.trial));
        let Some(was) = past.filter(|p| !p.shots.is_empty() && p.page == x.page).max_by(|a, b| a.at.cmp(&b.at)) else {
            return;
        };
        for (size, new) in &x.shots {
            let Some(old) = was.shots.get(size) else { continue };
            let d = match batriq_system::picture::differ(&self.dir(room, old), &self.dir(room, new)) {
                Ok(d) => d,
                Err(e) => {
                    tracing::warn!("two pictures were not compared: {e}");
                    continue;
                }
            };
            if d.share < SAME {
                continue;
            }
            let rel = format!("drafts/try-{stamp}-{size}-changed.png");
            if write(&self.dir(room, &rel), &d.picture).is_ok() {
                let calm = was.made == x.made;
                x.diffs.insert(
                    size.clone(),
                    Shift { share: d.share, was: old.clone(), picture: rel, calm, ..Default::default() },
                );
            }
        }
    }
}
/// He turned them off for this project. The end says so.
fn off(t: &Task) -> bool {
    t.drive.as_ref().is_some_and(|d| !d.orders.on("tests"))
}
fn waits_to_end(t: &Task) -> bool {
    t.status == TaskState::Attention && t.gate.is_some()
}
