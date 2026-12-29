//! What was agreed, the plan, and the last look at the whole.
use crate::*;
use batriq_core::alike::words;
use batriq_core::answers::{self, Plan, Spec, Step};
use batriq_core::context::locked_by;
use batriq_core::gate;
use batriq_core::gate::quoted;
use batriq_core::memory::secret;
use batriq_core::model::{Advice, Art, Goal, GoalType, Hint, Limit, Owned, Ran, Req, Second};
use batriq_core::project::{has, safe_name};
use batriq_core::prompts::MAX_MISSING;
use batriq_core::re;
use batriq_core::studio::{Studio, arrange, fresh as new_goal};
use batriq_core::text::{Find, head};

/// The same requirement still wrong after this many repairs is not a matter of another try.
const STUBBORN: u32 = 2;
const NO_PROOF: &str = "الدليل المذكور غير موجود في الملف.";

/// Goals as they start. `needs` came as positions in the same list.
fn goals(l: &[Step]) -> Vec<Goal> {
    let mut made: Vec<Goal> = l.iter().map(|x| new_goal(x.goal.clone())).collect();
    let ids: Vec<String> = made.iter().map(|g| g.id.clone()).collect();
    for (g, x) in made.iter_mut().zip(l) {
        g.needs = x.needs.iter().filter_map(|n| ids.get(*n).cloned()).collect();
    }
    made
}
/// The same piece of work given twice stays with the first. Gives what was left out.
fn once(plan: &mut Plan) -> Vec<String> {
    let key = |x: &Step| {
        let mut w: Vec<String> = words(&x.goal.title).iter().map(|w| w.to_string()).collect();
        w.sort();
        let mut c: Vec<String> = x.goal.covers.iter().map(u32::to_string).collect();
        c.sort();
        (x.goal.image(), w.join(" "), c.join(","))
    };
    let mut first = HashMap::new();
    let to: Vec<usize> = plan.goals.iter().enumerate().map(|(i, g)| *first.entry(key(g)).or_insert(i)).collect();
    let kept = |i: usize| to[i] == i;
    let out: Vec<String> =
        plan.goals.iter().enumerate().filter(|(i, _)| !kept(*i)).map(|(_, g)| g.goal.title.clone()).collect();
    if !out.is_empty() {
        let place = |n: usize| (0..to[n]).filter(|i| kept(*i)).count();
        let l = std::mem::take(&mut plan.goals);
        let l: Vec<Step> = l.into_iter().enumerate().filter(|(i, _)| kept(*i)).map(|(_, g)| g).collect();
        let n = l.len();
        let moved = |g: Step| {
            let needs = unique(g.needs.iter().filter(|n| **n < to.len()).map(|n| place(*n)));
            Step { needs: needs.into_iter().filter(|i| *i < n).collect(), ..g }
        };
        plan.goals = l.into_iter().map(moved).collect();
    }
    out
}
fn last_file(t: &Task, f: impl Fn(&Goal) -> bool) -> Option<&Goal> {
    t.goals.iter().rev().find(|g| g.done() && g.what == GoalType::File && f(g))
}

impl Rooms {
    /// The requirements are written down.
    pub(crate) fn specified(&mut self, room: &mut Room, t: usize, who: Who, mut spec: Spec) {
        // only what he asked for; a ban in words that are not his holds for this task and is never made the rule of the project
        let (reqs, out) = answers::grounded(&spec.reqs, &room.tasks[t]);
        if !out.is_empty() {
            tracing::info!("{} left {} out of the requirements", who.id(), out.len());
        }
        for l in &mut spec.limits {
            l.once |= !answers::said_by(&l.text, &room.tasks[t]);
        }
        let had = self.limits(room, None);
        let lifted: Vec<Limit> = spec.lifted.iter().filter_map(|i| had.get(*i).cloned()).collect();
        let id = room.tasks[t].id.clone();
        room.tasks[t].lifted = lifted.iter().map(|l| l.id.clone()).collect();
        room.limits.retain(|l| l.only.as_ref() != Some(&id));
        let all = self.forbid(room, spec.limits, Some(&id));
        let line = |l: &&Limit| {
            let files = if l.files.is_empty() { String::new() } else { format!(" ({})", l.files.join("، ")) };
            format!("{}{files}", l.text)
        };
        let (once, shut): (Vec<&Limit>, Vec<&Limit>) = all.iter().partition(|l| l.only.is_some());
        if !all.is_empty() || !lifted.is_empty() {
            let part = |some: bool, title: &str, l: String| some.then(|| format!("{title}\n{l}"));
            let text = parts(
                [
                    part(
                        !shut.is_empty(),
                        "سجلنا ما منعته، ويبقى ممنوعاً في كل مهام المشروع:",
                        dashes(shut.iter().map(line)),
                    ),
                    part(!once.is_empty(), "منعته في هذه المهمة فقط، وينتهي معها:", dashes(once.iter().map(line))),
                    part(
                        !lifted.is_empty(),
                        "سمحت بتغييره في هذه المهمة فقط:",
                        dashes(lifted.iter().map(|l| l.text.clone())),
                    ),
                ],
                "\n\n",
            );
            self.say(room, Who::App, text, json!({ "task": id }));
        }
        if room.tasks[t].skills.is_none() {
            self.equip(room, t, spec.picked.as_deref());
            let small = room.tasks[t].small;
            if let Some(k) = &mut room.tasks[t].kit {
                k.from = Some(who);
                if small {
                    k.done = true;
                    self.keep_kit(room, t);
                }
            }
        }
        let auto = room.auto;
        let reqs = board::with_his(reqs, &room.tasks[t].accept);
        let task = &mut room.tasks[t];
        task.decisions = spec.decisions.clone();
        task.reqs = Some(reqs.clone());
        crate::steer::into_reqs(task);
        task.agreed = Some(spec.agreed.clone());
        task.disputes = Some(spec.disputes.clone());
        if !spec.questions.is_empty() && task.questions.is_empty() && !task.solo && !auto {
            task.questions = spec.questions;
            task.ask_until = Some(now_ms() + self.waits.answer);
            self.out.push(Do::After { ms: self.waits.answer + 50, room: room.id.clone() });
        }
        if !spec.agreed.is_empty() || !spec.disputes.is_empty() {
            let one = |d: &batriq_core::model::Dispute| {
                let by = if d.by.is_empty() { String::new() } else { format!(" (اعترض {})", names(&d.by)) };
                let why = if d.why.is_empty() { String::new() } else { format!(". السبب: {}", d.why) };
                format!("{}{by}: {}{why}", d.point, d.ruling)
            };
            let agreed =
                (!spec.agreed.is_empty()).then(|| format!("اتفقنا على:\n{}", dashes(spec.agreed.iter().cloned())));
            let disputes = (!spec.disputes.is_empty())
                .then(|| format!("اختلفنا، وحُسم هكذا:\n{}", dashes(spec.disputes.iter().map(one))));
            let text = parts([agreed, disputes], "\n\n");
            self.say(room, who, text, json!({ "task": id, "deal": true }));
        }
        let mine = reqs.iter().filter(|r| r.from == Some(Who::User)).count();
        let more = match reqs.len() - mine {
            0 => String::new(),
            n => format!("، وأضفت {n} يحتاجها المشروع ليكتمل"),
        };
        let decided = if spec.decisions.is_empty() {
            String::new()
        } else {
            format!("\n\nقررت بدل أن أسألك:\n{}", dashes(spec.decisions))
        };
        let text = format!("سجلت {mine} من تفاصيل طلبك{more}. لن أعتبره مكتملاً حتى يثبت كل واحد منها.{decided}");
        let l: Vec<Value> = reqs.iter().map(|r| json!({ "text": r.text, "from": r.from })).collect();
        self.say(room, who, text, json!({ "task": id, "reqs": l }));
    }
    /// The plan is taken in. `menu`: the skills it numbered, when it was written before the list of this task was made. True when it has to be asked for again.
    pub(crate) fn planned(&mut self, room: &mut Room, t: usize, q: &Turn, text: &str, menu: &[String]) -> Act<bool> {
        let makers = self.makers(room);
        let told = room.tasks[t].wrong.as_ref().is_some_and(|w| w.why.starts_with(answers::LACKING));
        let whole = if q.revise { answers::changed(text, &room.tasks[t].goals) } else { None };
        let mut plan = answers::plan(whole.as_deref().unwrap_or(text), &room.team, &makers, told)?;
        room.tasks[t].wrong = None; // it reads well: asked again for something else, it is not the old reply that is repaired
        let who = q.member.unwrap_or(Who::App);
        let id = room.tasks[t].id.clone();
        let covered = |n: &u32| plan.goals.iter().any(|g| g.goal.covers.contains(n));
        let gaps: Vec<u32> = room.tasks[t].reqs.iter().flatten().map(|r| r.id).filter(|n| !covered(n)).collect();
        // what the app itself left out is not asked for again
        if !gaps.is_empty() && room.tasks[t].gaps.is_none() && plan.left.is_empty() {
            let text = format!("الخطة نسيت {} من المتطلبات، فأعدتها ليكملها.", gaps.len());
            room.tasks[t].gaps = Some(gaps);
            self.say(room, Who::App, text, Value::Null);
            return Ok(true);
        }
        let closed = self.closed(room, Some(&room.tasks[t]));
        let shut = plan.goals.iter().filter_map(|g| g.goal.file.as_deref());
        let shut: Vec<&str> = shut.filter(|f| locked_by(&closed, f).is_some()).collect();
        if !shut.is_empty() && !room.tasks[t].locked {
            let shut = shut.join("، ");
            let task = &mut room.tasks[t];
            task.locked = true;
            task.notes.push(format!("الخطة لا تغيّر هذه الملفات لأن صاحب المشروع منعها: {shut}"));
            let text = format!("الخطة لمست ملفات منعتها أنت ({shut})، فأعدتها ليغيّروها.");
            self.say(room, Who::App, text, json!({ "task": id }));
            return Ok(true);
        }
        let cut = once(&mut plan);
        if !cut.is_empty() {
            let l = join(cut.iter().map(|x| format!("«{x}»")), "، ");
            self.say(room, Who::App, format!("شلنا من الخطة عملاً مكرراً: {l}."), json!({ "task": id }));
        }
        if !plan.left.is_empty() {
            let l = dashes(plan.left.iter().cloned());
            self.say(
                room,
                Who::App,
                format!("شلت من الخطة ما لا يقدر التطبيق أن يكتبه، والباقي كما هو:\n{l}"),
                json!({ "task": id }),
            );
            room.tasks[t].notes.push(format!(
                "هذه الأهداف حُذفت من الخطة لأن التطبيق لا يكتب ملفاتها، فأدّوا غرضها في ملفاتكم إن لزم:\n{l}"
            ));
        }
        let base = self.base(room)?;
        let solo = room.tasks[t].solo;
        let draw: Vec<Who> = makers.into_iter().filter(|m| self.autonomous(*m) || !solo).collect();
        // nobody is made to draw by hand what he did not ask for
        let refer = room.tasks[t].drive.as_ref().is_some_and(batriq_core::drive::seen_first)
            && draw.first().is_some_and(|m| self.autonomous(*m));
        let team = room.team.clone();
        let task = &mut room.tasks[t];
        if q.revise {
            task.revised = true;
            let one = |(to, text): &(Who, String)| Advice { to: Some(*to), text: text.clone(), ..Default::default() };
            task.answers = plan.answers.iter().map(one).collect();
        } else {
            task.planner = Some(who);
        }
        task.studio = false;
        // a plan put right by its changes may leave out what stayed true
        if whole.is_none() || !plan.summary.is_empty() {
            task.summary = plan.summary.clone();
        }
        task.goals = goals(&plan.goals);
        if !menu.is_empty() {
            let place = |l: &String| {
                let id = menu.get(l.get(1..)?.parse::<usize>().ok()?.checked_sub(1)?)?;
                Some(format!("S{}", task.skills.iter().flatten().position(|s| s.id == *id)? + 1))
            };
            for g in &mut task.goals {
                g.skills = unique(g.skills.iter().filter_map(place));
            }
        }
        let there = |f: &str| has(&base, f);
        arrange(task, &Studio { team: &team, makers: &draw, make: true, has: Some(&there), refer });
        let undrawn = task.contest && task.drive.is_some() && draw.is_empty();
        task.cap = task.cap.max(task.turns + task.goals.len() as u32 * 8);
        let changed = if q.revise {
            let l = plan.answers.iter().map(|(to, x)| format!("{}: {x}", to.name()));
            format!("عدّلت الخطة بعد كلامكم.\n{}\n\n", dashes(l))
        } else {
            String::new()
        };
        let text = format!("{changed}{}", if plan.summary.is_empty() { "وضعت الخطة." } else { &plan.summary });
        if undrawn {
            let why = "طلبت تصاميم تختار منها، وما في الفريق عضو يرسم. يكملون بلا تصاميم.";
            self.say(room, Who::App, why, json!({ "task": id }));
        }
        let l = plan.goals.iter().map(|x| json!({ "member": x.goal.member, "title": x.goal.title }));
        self.say(room, who, text, json!({ "task": id, "plan": l.collect::<Vec<_>>() }));
        self.fit_pieces(room, t, None);
        Ok(false)
    }
    /// Requirements and plan came with the first opinion. Whatever of it cannot be used is asked for the longer way.
    pub(crate) fn begin(&mut self, room: &mut Room, t: usize, q: &Turn, text: &str) -> Act {
        let Ok(mut spec) = answers::spec(text) else { return Ok(()) };
        // what the same request asks to change is not what it forbids
        let named = re!(r#""file"\s*:\s*"([^"]+)""#).find_iter(text);
        let named = named.filter_map(|m| safe_name(&text[m.group(1)?])).map(|f| f.to_lowercase());
        let mine: HashSet<String> = named.collect();
        for l in &mut spec.limits {
            l.files.retain(|f| !mine.contains(&f.to_lowercase()));
        }
        spec.agreed.clear();
        spec.disputes.clear();
        spec.questions.clear();
        let menu: Vec<String> = room.tasks[t].menu.iter().flatten().map(|m| m.id.clone()).collect();
        self.specified(room, t, q.member.unwrap_or(Who::App), spec);
        room.tasks[t].look = answers::look(text);
        match self.planned(room, t, q, text, &menu) {
            Ok(false) => {
                room.tasks[t].direct = true;
                self.share(room, t);
                Ok(())
            }
            Ok(true) | Err(Bad::Reply(_)) => Ok(()),
            Err(e) => Err(e),
        }
    }
    /// Nobody looks at this file alone: whoever audits the whole judges its conditions too, as long as one who wrote nothing unread is left to do it.
    pub(crate) fn blind(&self, room: &Room, t: usize, g: usize) -> bool {
        let (task, g) = (&room.tasks[t], &room.tasks[t].goals[g]);
        if (!task.direct && !g.fix) || g.asked_by.is_some() || g.art == Some(Art::Pick) || g.image() {
            return false;
        }
        // begun from a draft that is still changing: somebody compares the two
        if !g.needs.iter().all(|n| step::settled(task, n)) {
            return false;
        }
        let crew = self.crew(room, task.solo);
        let unread = task.goals.iter().filter(|x| x.unseen && x.done()).filter_map(|x| x.by);
        let wrote: Vec<Who> = g.by.into_iter().chain(unread).collect();
        let mut own = crew.iter().filter(|m| self.auto(**m)).peekable();
        own.peek().is_some() && (crew.len() == 1 || own.any(|m| !wrote.contains(m)))
    }
    /// The second look came back. A quote that is not in the file is asked for once more, then it does not count. True when something is asked for again.
    pub(crate) fn seconded(&mut self, room: &mut Room, t: usize, who: Who, ids: &[u32], text: &str) -> Act<bool> {
        let root = self.base(room)?;
        let task = &mut room.tasks[t];
        let Some(s) = &mut task.second else { return Ok(true) };
        let reqs = task.reqs.iter().flatten().filter(|r| ids.contains(&r.id));
        let reqs: Vec<Req> = reqs.cloned().collect();
        let mut checks = answers::second(text, &reqs, &|f| has(&root, f))?;
        let bad: Vec<u32> = checks.iter().filter(|c| no_proof(&root, c)).map(|c| c.id).collect();
        if !bad.is_empty() && s.again.is_empty() {
            s.again = bad;
            return Ok(true);
        }
        for c in checks.iter_mut().filter(|c| bad.contains(&c.id)) {
            c.ok = Some(false);
            c.note = NO_PROOF.into();
        }
        s.helper = Some(who);
        s.checks = Some(checks.clone());
        let (member, said) = (s.member, s.text.clone());
        let id = task.id.clone();
        let met = turns::met(&checks);
        let left = checks.iter().filter(|c| c.ok != Some(true)).map(|c| noted(&c.text, &c.note));
        let left = if met < checks.len() { format!("\n{}", dashes(left)) } else { String::new() };
        let text = format!(
            "دققت ما كتبه {}، لأنه لا يكفي أن يدقق شغله بنفسه: تحقق {met} من {}.{left}",
            member.map_or("", Who::name),
            checks.len()
        );
        self.say(room, who, text, json!({ "task": id }));
        self.audited(room, t, &Turn { member, ..Default::default() }, &said)
    }
    /// The final audit. True when it has to be asked for again, or when somebody else must look first.
    pub(crate) fn audited(&mut self, room: &mut Room, t: usize, q: &Turn, text: &str) -> Act<bool> {
        let who = q.member.unwrap_or(Who::App);
        if self.mended(room, t, who, text) {
            return Ok(true);
        }
        let root = self.base(room)?;
        let second = room.tasks[t].second.clone();
        let id = room.tasks[t].id.clone();
        let task = &room.tasks[t];
        let there = |f: &str| has(&root, f) || task.goals.iter().any(|x| x.awaited.as_deref() == Some(f));
        let reqs = task.reqs.clone().unwrap_or_default();
        let mut r = answers::report(text, &room.team, &self.makers(room), &reqs, &there)?;
        // asked only for what is already delivered
        let whole = r.coverage.iter().all(|c| c.ok == Some(true));
        let same = |x: &Step| {
            (x.goal.image() || whole)
                && task.goals.iter().any(|y| y.done() && y.title == x.goal.title && y.what == x.goal.what)
        };
        if !r.missing.is_empty() && r.missing.iter().all(same) {
            r.complete = whole && task.goals.iter().all(Goal::done);
        }
        r.missing.retain(|x| !same(x));
        // The proof is looked up: words quoted from a file must really be in it. What the owner accepted as it is counts as met.
        let bad: Vec<u32> = r.coverage.iter().filter(|c| no_proof(&root, c)).map(|c| c.id).collect();
        if !bad.is_empty() && task.requote.is_none() && second.is_none() {
            let what = if bad.len() == 1 { "متطلب".to_string() } else { format!("{} متطلبات", bad.len()) };
            let text = format!("{} استشهد بنص غير موجود في الملف لإثبات {what}، فأعدت إليه التدقيق.", who.name());
            room.tasks[t].requote = Some(bad);
            self.say(room, Who::App, text, json!({ "task": id }));
            return Ok(true);
        }
        for c in r.coverage.iter_mut().filter(|c| bad.contains(&c.id)) {
            c.ok = Some(false);
            c.note = NO_PROOF.into();
        }
        let mut settled = vec![];
        for c in r.coverage.iter_mut().filter(|c| c.ok != Some(true)) {
            let his = |x: &&Goal| x.checked_by == Some(Who::User) && x.covers.contains(&c.id);
            if task.goals.iter().any(|x| x.done() && his(&x)) {
                c.file = task.goals.iter().find(his).and_then(|x| x.file.clone());
                c.ok = Some(true);
                c.note = "قبلته أنت كما هو.".into();
                c.quote.clear();
                settled.push(c.id);
            }
        }
        // said to have run something, but its program never started a command: not counted
        let ran: Vec<Ran> = match &second {
            Some(s) => s.ran.clone(),
            None => {
                let runs = |x: &Trace| {
                    let l = x.follow.sum().steps;
                    l.iter().any(|y| ["run", "test", "build", "types"].contains(&y.what.as_str()))
                };
                if q.run && self.traces.get(&q.id).is_some_and(runs) { std::mem::take(&mut r.ran) } else { vec![] }
            }
        };
        // Nobody has the last word on his own file: those requirements are judged again by whoever did not write it.
        let own = r.coverage.iter().filter(|c| {
            c.ok == Some(true) && !settled.contains(&c.id) && who::authors(task, c.file.as_deref()).contains(&who)
        });
        let own: Vec<Owned> = own.map(|c| Owned { id: c.id, file: c.file.clone(), ..Default::default() }).collect();
        let twice = task.drive.as_ref().is_none_or(|d| d.orders.on("reviewer"));
        if !own.is_empty() && twice && second.is_none() && self.other(room, task, q.member, &own).is_some() {
            let s = Second { member: q.member, text: text.into(), own, ran, ..Default::default() };
            let task = &mut room.tasks[t];
            task.second = Some(s);
            task.errors = 0;
            task.requote = None;
            return Ok(true);
        }
        let checks = second.as_ref().and_then(|s| s.checks.clone());
        let mut ours = false;
        for v in checks.iter().flatten() {
            let Some(c) = r.coverage.iter_mut().find(|y| y.id == v.id && y.ok == Some(true)) else { continue };
            ours |= v.ok != Some(true);
            c.ok = v.ok;
            c.file = v.file.clone();
            c.quote = v.quote.clone();
            for (to, from) in [(&mut c.note, &v.note), (&mut c.how, &v.how)] {
                if !from.is_empty() {
                    *to = from.clone();
                }
            }
        }
        if !r.coverage.is_empty() {
            r.complete &= r.coverage.iter().all(|c| c.ok == Some(true));
        }
        let closed = self.closed(room, Some(&room.tasks[t]));
        let judged = |id: u32| checks.iter().flatten().any(|v| v.id == id);
        let task = &mut room.tasks[t];
        task.own = unique(own.iter().filter(|c| !judged(c.id)).filter_map(|c| c.file.clone()));
        task.helper = second.as_ref().filter(|s| s.checks.is_some()).and_then(|s| s.helper);
        task.second = None;
        task.requote = None;
        task.auditor = q.member;
        for x in task.goals.iter_mut().filter(|x| x.unseen && x.done()) {
            x.checked_by = q.member;
            x.unseen = false;
        }
        task.broken = r.broken.iter().filter_map(|i| Some(closed.get(*i)?.text.clone())).collect();
        task.ran = ran;
        if task.reqs.is_some() {
            task.reqs = Some(r.coverage.clone());
            // what he said while it was being judged
            crate::steer::into_reqs(task);
        }
        let place = self.at(room);
        for (text, all) in std::mem::take(&mut r.remember) {
            let known = self.memory.knows(None, &text)
                || self.memory.knows(Some(&place), &text)
                || room.hints.iter().any(|x| x.text == text);
            if !secret(&text) && !known {
                room.hints.push(Hint { id: fresh(), text, all, by: q.member, ..Default::default() });
                keep_last(&mut room.hints, 6);
            }
        }
        // The same thing still wrong after two repairs is not a matter of another try: the owner is told instead.
        let task = &mut room.tasks[t];
        let mut spent = vec![];
        for c in r.coverage.iter().filter(|c| c.ok != Some(true)) {
            let n = task.missed.entry(c.id.to_string()).or_default();
            *n += 1;
            if *n > STUBBORN || c.owner {
                spent.push(c.id);
            }
        }
        // nor is what waits for a decision of his
        let waits = task.drive.iter().flat_map(|d| &d.open).filter(|o| o.waits()).flat_map(|o| &o.covers);
        spent.extend(waits.copied());
        r.missing.retain(|x| x.goal.covers.is_empty() || !x.goal.covers.iter().all(|c| spent.contains(c)));
        let last = drive::last(&room.tasks[t]);
        ours |= self.repair_page(room, t, who, &mut r, last);
        ours |= self.repair_tests(room, t, who, &mut r, last);
        self.repair_walks(room, t, who, &mut r, last);
        self.repair_files(room, t, who, &mut r, ours, last, &spent);
        let met = turns::met(&r.coverage);
        if !r.complete && !r.missing.is_empty() && !last {
            let new = goals(&r.missing).into_iter().map(|x| Goal { fix: true, ..x });
            let task = &mut room.tasks[t];
            task.round += 1;
            task.goals.extend(new);
            task.cap += r.missing.len() as u32 * 8;
            let count = match r.coverage.len() {
                0 => String::new(),
                n => format!("تحقق {met} من {n} متطلباً. "),
            };
            let l = dashes(r.missing.iter().map(|x| x.goal.title.clone()));
            self.say(room, who, format!("{count}وما زال ينقصه:\n{l}"), json!({ "task": id }));
            return Ok(false);
        }
        let task = &mut room.tasks[t];
        task.report = r.summary.clone();
        task.complete = Some(r.complete);
        for l in &r.lessons {
            if let Some(s) = task.slips.get_mut(l.at) {
                s.cause = l.cause.clone();
                s.fix = l.fix.clone();
            }
        }
        if let Some(k) = &r.skill {
            self.suggest(room, t, k, who);
        }
        let files: Vec<&Option<String>> = room.tasks[t].goals.iter().filter(|g| g.done()).map(|g| &g.file).collect();
        let told = json!({ "task": id, "report": true, "coverage": r.coverage, "files": files });
        self.say(room, who, r.summary, told);
        Ok(false)
    }
    /// What the browser saw is not up for debate: the auditor orders the repair, or the app does. True when he ordered nothing.
    fn repair_page(&self, room: &Room, t: usize, who: Who, r: &mut answers::Report, last: bool) -> bool {
        let task = &room.tasks[t];
        let Some(trial) = task.trial.as_ref().filter(|x| !x.faults.is_empty()) else { return false };
        r.complete = false;
        if !r.missing.is_empty() {
            return false;
        }
        let source = |g: &&Goal| g.done() && re!(r"\.(tsx?|jsx?|vue|svelte|css)$", "i").is(g.path());
        let page = if trial.dev {
            task.goals.iter().rev().find(source).and_then(|g| g.file.clone())
        } else {
            trial.page.clone()
        };
        if let Some(page) = page.filter(|p| !p.is_empty() && !last) {
            let near = |f: &String| *f != page && re!(r"\.(css|m?js|jsx|tsx?|vue|svelte|html?)$", "i").is(f);
            let goal = Goal {
                member: self.lead(room, task, &[]).or(Some(who)),
                title: format!("إصلاح ما ظهر عند تجربة الصفحة ({})", task.round + 1),
                reads: self.outputs(room).into_iter().filter(near).take(6).collect(),
                why: "ظهر عند التجربة".into(),
                check: trial.faults.iter().take(5).map(|f| format!("أُصلح: {}", f.text)).collect(),
                file: Some(page),
                ..Default::default()
            };
            r.missing = vec![Step { goal, needs: vec![] }];
        }
        true
    }
    /// Nor is what the project's own tests said.
    fn repair_tests(&self, room: &Room, t: usize, who: Who, r: &mut answers::Report, last: bool) -> bool {
        let task = &room.tasks[t];
        let bad = crate::lab::failed(task);
        if bad.is_empty() || task.untested.is_some() {
            return false;
        }
        // the door keeps it by itself; here it is only sent to be mended
        if !r.missing.is_empty() || last {
            return false;
        }
        // the code is mended, not the test that caught it
        let code = |g: &&Goal| {
            g.done() && gate::runs(g.path()) && !re!(r"(^|[\/_.-])(test|tests|spec)([\/_.-]|$)", "i").is(g.path())
        };
        let file = task.goals.iter().rev().find(code).and_then(|g| g.file.clone());
        let Some(file) = file else { return false };
        let goal = Goal {
            member: self.lead(room, task, &[]).or(Some(who)),
            title: format!("إصلاح ما كشفته اختبارات المشروع ({})", task.round + 1),
            reads: self.outputs(room).into_iter().filter(|f| *f != file && gate::runs(f)).take(6).collect(),
            why: "فشل عند التشغيل".into(),
            check: bad.iter().take(5).map(|x| format!("ينجح: {}", crate::lab::told(x))).collect(),
            file: Some(file),
            ..Default::default()
        };
        r.complete = false;
        r.missing = vec![Step { goal, needs: vec![] }];
        true
    }
    /// Something is still wrong and the auditor ordered nothing: it goes back to whoever wrote it.
    #[allow(clippy::too_many_arguments)]
    fn repair_files(
        &self,
        room: &Room,
        t: usize,
        who: Who,
        r: &mut answers::Report,
        ours: bool,
        last: bool,
        spent: &[u32],
    ) {
        let task = &room.tasks[t];
        let failed: Vec<&Ran> = task.ran.iter().filter(|x| !x.ok).collect();
        if !failed.is_empty() {
            r.complete = false;
        }
        let broken = r.coverage.iter().filter(|c| c.ok != Some(true) && !spent.contains(&c.id));
        let (pictures, broken): (Vec<Req>, Vec<Req>) = broken.cloned().partition(gate::lacks_pictures);
        if !pictures.is_empty() {
            let for_them =
                |g: &Goal| !g.covers.is_empty() && g.covers.iter().all(|id| pictures.iter().any(|c| c.id == *id));
            r.missing.retain(|x| x.goal.image() || !gate::runs(x.goal.path()) || !for_them(&x.goal));
            let drawn = |c: &Req| r.missing.iter().any(|x| x.goal.image() && x.goal.covers.contains(&c.id));
            let painter = self.makers(room).first().copied();
            let left: Vec<&Req> = pictures.iter().filter(|c| !drawn(c)).collect();
            if let Some(m) = painter.filter(|_| !last && r.missing.is_empty()) {
                let new = left.into_iter().take(MAX_MISSING).map(|c| Step {
                    goal: Goal {
                        member: Some(m),
                        what: GoalType::Image,
                        title: head(&c.text, 120).to_string(),
                        covers: vec![c.id],
                        why: "أعاده التدقيق".into(),
                        check: vec![cut(&noted(&c.text, &c.note))],
                        ..Default::default()
                    },
                    needs: vec![],
                });
                r.missing.extend(new);
            }
        }
        if !(ours || r.missing.is_empty()) || (failed.is_empty() && broken.is_empty()) || last {
            return;
        }
        let mut by: IndexMap<String, (&Goal, Vec<String>)> = IndexMap::new();
        let mut add = |g: Option<&'_ Goal>, line: String| {
            let Some(g) = g.and_then(|g| task.goal(&g.id)) else { return };
            let x = by.entry(g.path().to_string()).or_insert((g, vec![]));
            x.0 = g;
            x.1.push(cut(&line));
        };
        let main = last_file(task, |_| true);
        for c in &broken {
            add(last_file(task, |g| g.covers.contains(&c.id)).or(main), noted(&c.text, &c.note));
        }
        for f in failed {
            add(main, format!("أُصلح ما ظهر عند التشغيل: {}: {}", f.what, f.saw));
        }
        // one round for one file, whatever is wrong with it
        let mut first = true;
        for x in r.missing.iter_mut() {
            let Some((g, lines)) = by.shift_remove(x.goal.path()) else { continue };
            x.goal.check.extend(lines);
            x.goal.check.truncate(6);
            // the first answers for all that was found, each of the others for its own
            x.goal.covers = broken.iter().map(|c| c.id).filter(|id| first || g.covers.contains(id)).collect();
            first = false;
        }
        let crew = self.crew(room, task.solo);
        for (g, mut check) in by.into_values().take(MAX_MISSING) {
            check.truncate(5);
            let goal = Goal {
                member: g.by.filter(|m| crew.contains(m)).or(Some(who)),
                title: format!("إصلاح ما وجده التدقيق في {} ({})", g.path(), task.round + 1),
                file: g.file.clone(),
                covers: broken.iter().map(|c| c.id).filter(|id| g.covers.contains(id)).collect(),
                why: "أعاده التدقيق".into(),
                check,
                ..Default::default()
            };
            r.missing.push(Step { goal, needs: vec![] });
        }
    }
}
/// Words that are said to be in a file, and are not.
fn no_proof(root: &Path, c: &Req) -> bool {
    c.ok == Some(true) && quoted(root, c.file.as_deref().unwrap_or(""), &c.quote) == Some(false)
}
fn noted(text: &str, note: &str) -> String {
    if note.is_empty() { text.to_string() } else { format!("{text} ({note})") }
}
fn cut(s: &str) -> String {
    head(s, 400).to_string()
}
