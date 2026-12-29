//! One turn of a member: what he is sent, what comes back, and what follows from it.
use crate::looking::{Got, known, to_open};
use crate::rights::{For, May};
use crate::step::{USUAL, of};
use crate::who::LOW;
use crate::*;
use batriq_core::answers::{self, LACKING, Studied, Written, local_problems};
use batriq_core::clock::{note, note_as};
use batriq_core::effort::{Case, effort_for};
use batriq_core::experts::{self_text, standing};
use batriq_core::keep::{keep, line_diff};
use batriq_core::live::{Live, program_in, with_result};
use batriq_core::model::{Art, Goal, GoalState, GoalType, Op, Part, Req, Said, Size, Stuck, Wrong};
use batriq_core::project::{has, image_type, picture, read_text};
use batriq_core::prompts;
use batriq_core::re;
use batriq_core::reply::{arrived_part, cut_off, join_parts, json as read_json};
use batriq_core::sources::{bad_cites, cites_of, dois_in, isbns_in};
use batriq_core::studio::{self, SYSTEM, winner};
use batriq_core::text::{Find, head, len, tail, trim};
use batriq_core::usage::Pace;

/// A file that breaks off is gone on with this many times, instead of being written again.
const PARTS: u32 = 4;
const WHOLE: u64 = 2_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flow {
    Done,
    /// Something outside is looked at first.
    Waits,
}
/// What goes wrong is counted on the goal, or on the task when it has none.
struct Unit<'a> {
    errors: &'a mut u32,
    slow: &'a mut Option<Kind>,
    wrong: &'a mut Option<Wrong>,
}
fn unit(t: &mut Task, g: Option<usize>) -> Unit<'_> {
    match g {
        Some(g) => {
            let g = &mut t.goals[g];
            Unit { errors: &mut g.errors, slow: &mut g.slow, wrong: &mut g.wrong }
        }
        None => Unit { errors: &mut t.errors, slow: &mut t.slow, wrong: &mut t.wrong },
    }
}
/// The task and the goal a turn belongs to.
pub(crate) fn whose(room: &Room, q: &Turn) -> (Option<usize>, Option<usize>) {
    let t = room.tasks.iter().position(|t| Some(&t.id) == q.task.as_ref());
    let g = t.and_then(|t| room.tasks[t].goals.iter().position(|g| Some(&g.id) == q.goal.as_ref()));
    (t, g)
}
fn ran(what: &str) -> bool {
    ["run", "test", "types", "build", "install", "git"].contains(&what)
}
fn edit(s: &str) -> bool {
    s.contains("<<<EDIT ")
}

impl Rooms {
    /// True when a program started; false when the turn now waits for a website.
    pub(crate) fn start(&mut self, room: &mut Room, mut q: Turn) -> Act<bool> {
        let (t, g) = whose(room, &q);
        let who = q.member.unwrap_or(Who::App);
        q.via = self.way_of(room, &q, who)?;
        q.staff = q.staff.or_else(|| self.role_for(room, q.kind, t.zip(g), who));
        self.hit = self.full(room, q.via.as_deref().map(|id| (id, q.prompt.as_str())));
        if let Some(t) = t.filter(|_| self.hit.is_none()) {
            self.hit = Self::closed_to(&room.tasks[t]);
        }
        if let Some(f) = &self.hit {
            return Err(UserError::new(f.why.clone()).into());
        }
        let wrong = t.and_then(|t| match g {
            Some(g) => room.tasks[t].goals[g].wrong.clone(),
            None => room.tasks[t].wrong.clone(),
        });
        // otherwise the same mistake comes back
        if let Some(w) = wrong.filter(|w| w.kind == Some(q.kind)) {
            let mine = w.reply.as_ref().filter(|_| w.by == q.member && !q.run);
            let form = mine.and_then(|r| Some((r, prompts::shape_of(&q.prompt)?.to_string())));
            if let Some((reply, shape)) = form {
                q.prompt = match read_json(reply) {
                    Some(_) => prompts::mend(reply, &shape, &w.why),
                    None => prompts::reshape(reply, &shape),
                }
                .map_err(broke)?;
                q.images.clear();
                q.reshape = true;
            } else {
                q.prompt +=
                    &format!("\n\nالرد السابق على هذا الطلب لم يُقبل، والسبب: {}\nأصلح هذا بالتحديد في ردك.", w.why);
            }
        }
        // the same words choose what is told of the members and what is looked up in the project
        let mut asked = String::new();
        if !q.reshape {
            if q.kind != Kind::Draw {
                let task = t.map(|t| &room.tasks[t]);
                let leads = matches!(q.kind, Kind::Spec | Kind::Plan | Kind::Opinion | Kind::Decide);
                let mates = room.team.iter().copied().filter(|m| leads && *m != who);
                let mates: Vec<_> = mates.map(|m| (m, self.profile(m, room))).collect();
                let web = q.kind == Kind::Study
                    || (q.kind == Kind::Opinion && task.is_some_and(|t| self.site_web(room, t, who)));
                let about = match (task, g) {
                    (Some(t), Some(g)) => {
                        let g = &t.goals[g];
                        format!("{} {} {} {}", t.text, g.title, g.path(), g.check.join(" "))
                    }
                    (Some(t), None) => t.text.clone(),
                    _ => {
                        let mut l = room.messages.iter().rev();
                        l.find(|m| m.from == Some(Who::User)).map_or(String::new(), |m| m.text.clone())
                    }
                };
                q.prompt =
                    prompts::with_self(q.prompt, &self_text(&self.profile(who, room), &mates, web, Some(&about)));
                asked = about;
            }
            let brief = self.brief(room, &q);
            q.prompt = prompts::with_memory(q.prompt, &self.notes(room, q.member), q.kind == Kind::Draw);
            let found = if asked.is_empty() { String::new() } else { self.looked_for(room, &q, &asked) };
            q.prompt = prompts::with_found(q.prompt, &found);
            q.prompt = prompts::with_context(q.prompt, &brief);
            q.tools = 0;
            let tools = self.tools_told(room, &q, who);
            q.prompt = prompts::with_tools(q.prompt, &tools);
            q.prompt = self.with_role(room, &q, who);
            self.read_again(room);
        }
        if let Some(t) = t {
            if !q.reshape {
                let base = self.base(room)?;
                let known = studio::Known {
                    study: self.set.study
                        && self.can.source
                        && self.may(room, who, Op::Web, For::default()) == May::Yes,
                    standing: standing(&room.team, &self.past(room)),
                    system: has(&base, SYSTEM).then(|| read_text(&base, SYSTEM, 6000)).flatten(),
                };
                studio::guide(&room.tasks[t], &mut q, &known);
                q.prompt += &steer::told(&room.tasks[t], &q);
                if q.kind != Kind::Draw {
                    self.name_pictures(room, t, &mut q);
                }
            }
            room.tasks[t].turns += 1;
        }
        let site = q.via.is_none() && ((!self.auto(who) && !q.here) || q.via_browser);
        q.id = fresh();
        q.since = now();
        q.error.clear();
        q.limit = false;
        if q.images.is_empty() {
            q.images.extend(q.image.clone());
        }
        q.status = if site { TurnState::Browser } else { TurnState::Running };
        if let Some(t) = t {
            steer::carried(&mut room.tasks[t], &q, site);
        }
        self.without_kept(room, &mut q);
        self.without_secrets(room, &mut q);
        let spared = Self::said_once(&mut q);
        q.gave = t.map(|_| batriq_core::net::carried(room, &q));
        self.sent(&room.id, &q, spared);
        let sent = (!site).then(|| q.clone());
        if site {
            room.waiting.push(q);
        } else if q.aside {
            room.side.push(q);
        } else {
            room.turn = Some(q);
        }
        self.save(room);
        if let Some(q) = sent {
            self.run(room, &q);
        }
        Ok(!site)
    }
    /// Each picture that goes with a request is named by the file it really is in: whoever opens files himself cannot find it by its place
    /// in the project, where it may not be yet. One that is not there any more is said to be missing, never passed over.
    fn name_pictures(&self, room: &Room, t: usize, q: &mut Turn) {
        let (there, gone): (Vec<String>, Vec<String>) =
            std::mem::take(&mut q.images).into_iter().partition(|i| self.dir(room, i).is_file());
        let title = |i: &String| {
            let g = room.tasks[t].goals.iter().find(|g| g.draft.as_ref() == Some(i));
            g.map_or(String::new(), |g| format!(": «{}» ({})", g.title, g.path()))
        };
        let new: Vec<String> =
            there.iter().filter(|i| !q.prompt.contains(i.as_str())).map(|i| format!("- {i}{}", title(i))).collect();
        if !new.is_empty() {
            q.prompt += &format!(
                "\n\nالصور المرفقة بهذا الطلب، وهذه ملفاتها. افتحها وانظر إليها قبل أن تجيب، وما لم ينفتح منها فقل ذلك ولا تخمّن ما فيه:\n{}",
                new.join("\n")
            );
        }
        if !gone.is_empty() {
            let l: Vec<String> = gone.iter().map(|i| format!("- {i}{}", title(i))).collect();
            q.prompt += &format!("\n\nصور لم نجد ملفاتها، فلم تصلك. لا تحكم عليها ولا تصفها:\n{}", l.join("\n"));
        }
        q.images = there;
    }
    /// May the small program in his reply be run?
    fn reckons(&self, room: &Room, q: &Turn) -> bool {
        self.can.reckon && self.may(room, q.member.unwrap_or(Who::App), Op::Programs, For::default()) == May::Yes
    }
    /// The turn is over: it leaves the room.
    pub(crate) fn over(&self, room: &mut Room, id: &str) {
        room.turn.take_if(|q| q.id == id);
        room.side.retain(|q| q.id != id);
        room.waiting.retain(|q| q.id != id);
        // work still going on is what the room is doing
        let main = |q: &Turn| !q.dropped && matches!(q.kind, Kind::Work | Kind::Check);
        if room.turn.is_none()
            && let Some(i) = room.side.iter().position(main)
        {
            room.turn = Some(Turn { aside: false, ..room.side.remove(i) });
        }
    }
    pub(crate) fn run(&mut self, room: &mut Room, q: &Turn) {
        let who = q.member.unwrap_or(Who::App);
        self.running.insert(q.id.clone());
        // what an added model writes comes in one form, whoever it stands in for
        let speaks = if q.via.is_some() { Who::Claude } else { who };
        self.traces.insert(
            q.id.clone(),
            Trace {
                follow: Follow::new(speaks),
                told: room.messages.len(),
                began: std::time::Instant::now(),
                first: None,
                words: None,
                back: None,
            },
        );
        let mut job = Job {
            room: room.id.clone(),
            turn: q.id.clone(),
            member: q.member,
            kind: q.kind,
            prompt: q.prompt.clone(),
            images: q.images.clone(),
            via: q.via.clone(),
            stay: room.reach == batriq_core::link::Reach::Here,
            ..Default::default()
        };
        if q.kind == Kind::Draw {
            job.reference = q.images.first().map(|i| self.dir(room, i));
            if let (Some(t), Some(g)) = whose(room, q) {
                let task = &room.tasks[t];
                job.style = self.models(task, &task.goals[g], who).iter().map(|i| self.dir(room, i)).collect();
            }
            self.out.push(Do::Draw(Box::new(job)));
            return;
        }
        if q.via.is_some() {
            // it gets text and gives text: nothing of the computer is open to it
            job.cwd = self.dir(room, "");
            self.out.push(Do::Ask(Box::new(job)));
            return;
        }
        job.model = self.model_of(&q.staff, who).or_else(|| self.model_for(room, who)).or(q.model.clone());
        job.effort = self.effort(room, q);
        if q.full {
            if let Err(e) = self.in_place(room, q, &mut job) {
                e.log();
                self.later.push_back(Later::Failed(
                    room.id.clone(),
                    Box::new(q.clone()),
                    Fail::new(e.told().text, Trouble::Other),
                ));
                return;
            }
        } else {
            job.web = q.kind == Kind::Study || q.opens;
            job.cwd = if job.web { self.empty() } else { self.dir(room, "") };
        }
        self.out.push(Do::Ask(Box::new(job)));
    }
    /// A turn with full access: the program works in the project itself. If the computer goes off now, a note says what was there before.
    fn in_place(&mut self, room: &Room, q: &Turn, job: &mut Job) -> Act {
        let base = self.base(room)?;
        let before = keep(&base, &self.dir(room, "")).map_err(broke)?;
        self.mark(room, q, &before)?;
        let base = self.work_in(room, q, &before, base)?;
        self.places.insert(q.id.clone(), before);
        let at = |i: &String| self.dir(room, i).to_string_lossy().into_owned();
        for i in &q.images {
            job.prompt = job.prompt.replace(i.as_str(), &at(i));
        }
        job.images = q.images.iter().map(at).collect();
        job.cwd = base;
        job.full = true;
        Ok(())
    }
    pub(crate) fn mark_file(&self, room: &Room, id: &str) -> PathBuf {
        self.dir(room, &format!("drafts/open-turn-{id}.json"))
    }
    pub(crate) fn mark(&self, room: &Room, q: &Turn, before: &Copies) -> Act {
        let told = json!({ "task": q.task, "goal": q.goal, "member": q.member, "run": q.run });
        let all: Vec<(&String, &String)> = before.iter().collect();
        write(&self.mark_file(room, &q.id), json!({ "q": told, "before": all }).to_string().as_bytes())
    }
    /// How long he thinks this time: by the piece, how it went before, and what is left of his subscription.
    fn effort(&self, room: &Room, q: &Turn) -> Option<String> {
        if q.reshape {
            return Some("low".into());
        }
        let (t, g) = whose(room, q);
        let t = t.map(|t| &room.tasks[t]);
        let g = t.and_then(|t| Some(&t.goals[g?]));
        let (slow, errors) = match (t, g) {
            (_, Some(g)) => (g.slow, g.errors),
            (Some(t), None) => (t.slow, t.errors),
            _ => (None, 0),
        };
        if q.effort.is_some() && slow.is_none() {
            return q.effort.clone();
        }
        let c = Case {
            t,
            g,
            thin: q.member.is_some_and(|m| self.auto(m) && self.thin(m)),
            slow: slow == Some(q.kind),
            errors,
            round: q.round,
            size: len(&q.prompt),
        };
        let pace = t.map(|t| t.pace).unwrap_or_default();
        // little is left of his subscription: nothing is raised, whatever he chose
        let pace = if (c.thin && pace == Pace::Best) || c.slow || c.errors > 0 { Pace::Usual } else { pace };
        let checks = matches!(q.kind, Kind::Check | Kind::Report | Kind::Decide | Kind::Spec);
        Self::paced(effort_for(q.kind, &c), q.kind, pace, checks).map(str::to_string)
    }

    // ---- while it runs ----
    /// One line of what his program reports. True when there is something new to show.
    pub fn line(&mut self, turn: &str, text: &str) -> bool {
        self.traces.get_mut(turn).is_some_and(|t| {
            t.follow.line(text);
            t.first.get_or_insert_with(|| t.began.elapsed());
            if t.words.is_none() && t.follow.spoke() {
                t.words = Some(t.began.elapsed());
            }
            t.follow.changed()
        })
    }
    /// What each turn of this room is doing now.
    pub fn steps(&self, id: &str) -> IndexMap<String, Live> {
        let l = self.rooms.get(id).into_iter().flat_map(|r| r.turn.iter().chain(live(r)));
        l.filter_map(|q| Some((q.id.clone(), self.traces.get(&q.id)?.follow.view()))).collect()
    }
    pub(crate) fn room_of(&self, turn: &str) -> Option<String> {
        let has = |r: &&Room| turns_of(r).chain(&r.waiting).any(|q| q.id == turn);
        self.rooms.values().chain(self.leaving.values()).find(has).map(|r| r.id.clone())
    }
    /// The room and the turn as it is now, or nothing when it is gone; then what had to be known of it is let go.
    pub(crate) fn at_turn(&mut self, turn: &str, f: impl FnOnce(&mut Self, &mut Room, Turn)) {
        match self.room_of(turn) {
            Some(id) => {
                self.with(&id, |s, room| {
                    let q = turns_of(room).chain(&room.waiting).find(|q| q.id == turn).cloned();
                    if let Some(q) = q {
                        f(s, room, q);
                    }
                });
            }
            None => {
                self.running.remove(turn);
                self.traces.remove(turn);
                self.places.remove(turn);
                self.works.remove(turn);
            }
        }
        self.settle();
    }
    /// A member's program ended.
    pub fn asked(&mut self, turn: &str, r: Result<Reply, Fail>) {
        if let Some(t) = self.traces.get_mut(turn) {
            t.back = Some(std::time::Instant::now());
        }
        self.at_turn(turn, |s, room, q| {
            let mut r = r.map(|r| Reply { text: s.own_words(room, r.text), ..r });
            // what it changed in the project is recorded, however it ended
            let mut waits = None;
            if let Some(before) = s.places.remove(&q.id) {
                let brought = match s.works.remove(&q.id) {
                    Some(work) => s.bring_back(room, &q, &before, &work).map(|(now, why)| {
                        waits = why;
                        now
                    }),
                    None => Ok(before),
                };
                match brought.and_then(|before| s.record(room, &q, &before, None)) {
                    Ok(n) => {
                        if let (Some(t), Some(g)) = whose(room, &q)
                            && r.is_err()
                            && !n.is_empty()
                        {
                            let cut = &mut room.tasks[t].goals[g].cut;
                            *cut = unique(cut.drain(..).chain(n));
                            cut.truncate(20);
                        }
                        let _ = std::fs::remove_file(s.mark_file(room, &q.id));
                    }
                    Err(e) => {
                        e.log();
                        r = Err(Fail::new(e.told().text, Trouble::Other));
                    }
                }
            }
            s.came(&room.id, &q, r.as_ref().ok().and_then(|r| r.spent.as_ref()), r.is_ok());
            match r {
                Err(e) => s.lost(room, &q, e),
                Ok(r) => {
                    s.ended(&q, r.windows);
                    q.via.iter().for_each(|id| s.answered(id));
                    spend(room, &q, r.spent);
                    let done = if q.dropped {
                        s.over(room, &q.id);
                        Ok(Flow::Done)
                    } else {
                        s.take_reply(room, &q, Way::Program, r.text.clone())
                    };
                    if let (Some(why), (Some(t), Some(g))) = (waits, whose(room, &q)) {
                        let goal = &mut room.tasks[t].goals[g];
                        (goal.status, goal.why) = (GoalState::NeedsYou, why);
                    }
                    s.after(room, &q, Way::Program, &r.text, done);
                }
            }
        });
    }
    fn ended(&mut self, q: &Turn, windows: Vec<Window>) {
        if let Some(member) = q.member.filter(|_| q.via.is_none()) {
            self.out.push(Do::Ended { member, windows });
        }
    }
    fn timed(&self, turn: &str) -> batriq_core::clock::Took {
        self.traces.get(turn).map(Trace::took).unwrap_or_default()
    }
    /// A turn brought nothing that can be used.
    pub(crate) fn lost(&mut self, room: &mut Room, q: &Turn, e: Fail) {
        self.ended(q, e.windows.clone());
        let (t, _) = whose(room, q);
        if let Some(t) = t {
            steer::came(&mut room.tasks[t], q, false);
            if !q.dropped {
                note_as(&mut room.tasks[t], q, false, &e.text, self.timed(&q.id));
            }
        }
        self.failed(room, q, &e);
        self.conclude(room, q);
    }
    /// What was done stays with the words it led to, or with the note that it failed. Then the next step is looked for.
    pub(crate) fn conclude(&mut self, room: &mut Room, q: &Turn) {
        self.running.remove(&q.id);
        if let Some(x) = self.traces.remove(&q.id) {
            // the commands he ran are in the record, however his turn ended
            let steps = x.follow.sum().steps;
            for s in steps.iter().filter(|s| ran(&s.what)) {
                self.deed(room, q.member, "command", &s.name, "", q.task.as_deref(), s.ok);
            }
            // looking, testing and building can be done twice without harm
            let acted = steps.iter().filter(|s| ["run", "install", "git"].contains(&s.what.as_str()));
            self.ran_before(room, q, &acted.map(|s| s.name.clone()).collect::<Vec<_>>());
            if q.dropped {
                self.save(room);
                self.later.push_back(Later::Ended(room.id.clone()));
                return;
            }
            let his = |m: &Message| {
                m.work.is_none()
                    && (m.from == Some(Who::App) || (m.from == q.member && (q.task.is_none() || m.task == q.task)))
            };
            if let Some(m) = room.messages.iter_mut().skip(x.told).rev().find(|m| his(m)) {
                let mut work = json!(x.follow.sum());
                work["by"] = json!(q.member);
                if !q.used.is_empty() {
                    work["tools"] = json!(q.used);
                }
                if let Some(l) = q.via.as_ref().and_then(|id| self.link(id)) {
                    work["via"] = json!(l.label());
                    work["here"] = json!(l.here());
                }
                m.work = Some(work);
            }
        }
        self.save(room);
        self.later.push_back(Later::Ended(room.id.clone()));
    }
    /// The end of a turn whose reply was taken in, or could not be.
    pub(crate) fn after(&mut self, room: &mut Room, q: &Turn, from: Way, raw: &str, r: Act<Flow>) {
        if let Err(e) = &r {
            e.log();
        }
        let took = self.timed(&q.id);
        let good = |room: &mut Room| {
            if let (Some(t), _) = whose(room, q)
                && !q.dropped
            {
                note_as(&mut room.tasks[t], q, true, "", took);
                steer::came(&mut room.tasks[t], q, true);
            } else if let (Some(t), _) = whose(room, q) {
                // it was answered after he had stopped it: nothing of it is used
                steer::came(&mut room.tasks[t], q, false);
            }
        };
        match (from, r) {
            (_, Ok(Flow::Waits)) => {}
            (Way::Program, Ok(Flow::Done)) => {
                good(room);
                self.conclude(room, q);
            }
            (Way::Program, Err(e)) => {
                let bad = matches!(e, Bad::Reply(_));
                let reply = bad.then(|| raw.to_string()).filter(|_| q.kind != Kind::Draw);
                self.lost(room, q, Fail { text: e.told().text, bad, reply, ..Default::default() });
            }
            (Way::Owner, Ok(Flow::Done)) => {
                if q.kind != Kind::Draw {
                    good(room); // a picture notes it by itself
                }
                self.save(room);
                self.next(room);
                self.out.push(Do::Settled { turn: q.id.clone(), result: Ok(()) });
            }
            (Way::Owner, Err(e)) => {
                let mut e = e.told();
                e.form &= q.kind != Kind::Draw;
                self.out.push(Do::Settled { turn: q.id.clone(), result: Err(e) });
            }
            (Way::Inbox, r) => {
                if let Err(e) = r
                    && let Some(q) = room.waiting.iter_mut().find(|x| x.id == q.id)
                {
                    q.found = None;
                    q.wrong = Some(e.told().text);
                }
                self.save(room);
                self.next(room);
            }
        }
    }

    // ---- a reply, before it is taken in ----
    pub(crate) fn wait(&mut self, room: &Room, q: &Turn, from: Way, raw: String, stage: Stage, what: Do) -> Flow {
        self.pending.insert(q.id.clone(), Pending { room: room.id.clone(), q: q.clone(), from, raw, stage });
        self.out.push(what);
        Flow::Waits
    }
    /// Sources are opened, a program that works out a file is run, and references are looked up before anything is taken in.
    pub(crate) fn take_reply(&mut self, room: &mut Room, q: &Turn, from: Way, text: String) -> Act<Flow> {
        let text = match self.tools_in_reply(room, q, from, text)? {
            Ok(text) => text,
            Err(flow) => return Ok(flow),
        };
        if q.kind == Kind::Study {
            let said = answers::study(&text)?;
            if said.found.is_empty() {
                return self.finish(room, q, text, Some(Got::new(said, vec![])));
            }
            let what = Do::Sources { turn: q.id.clone(), facts: to_open(&said.found) };
            return Ok(self.wait(room, q, from, text, Stage::Study(said), what));
        }
        let (Some(t), Some(g)) = whose(room, q) else { return self.finish(room, q, text, None) };
        if q.kind != Kind::Work {
            return self.finish(room, q, text, None);
        }
        let text = if q.kind == Kind::Work { self.with_secrets(room, text) } else { text };
        let Some(code) = program_in(&text).filter(|_| !q.full && self.reckons(room, q)) else {
            room.tasks[t].goals[g].code = None;
            return self.references(room, q, from, text.clone(), text);
        };
        let root = self.base(room)?;
        let goal = &room.tasks[t].goals[g];
        let (mut inputs, mut left) = (Map::new(), 1_000_000);
        let blind = self.withheld(room);
        let reads = goal.reads.iter().cloned().chain(self.outputs(room));
        for f in unique(reads.filter(|f| !batriq_core::mind::kept_from(&blind, f))) {
            let x = if picture(&f) { None } else { read_text(&root, &f, USUAL) };
            if let Some(x) = x.filter(|x| !x.is_empty() && len(x) <= left) {
                left -= len(&x);
                inputs.insert(f, x.into());
            }
        }
        // a repair changes the version before it, which is not in the project yet
        let mine = goal.draft.as_deref().and_then(|d| read_text(&self.dir(room, ""), d, USUAL));
        if let Some(x) = mine.or_else(|| read_text(&root, goal.path(), USUAL)) {
            inputs.insert(goal.path().into(), x.into());
        }
        let what = Do::Reckon { turn: q.id.clone(), code: code.clone(), inputs };
        Ok(self.wait(room, q, from, text.clone(), Stage::Reckon(text, code), what))
    }
    /// The references of a file, asked of their public registers.
    fn references(&mut self, room: &mut Room, q: &Turn, from: Way, raw: String, text: String) -> Act<Flow> {
        let (Some(t), Some(g)) = whose(room, q) else { return self.finish(room, q, text, None) };
        let goal = &room.tasks[t].goals[g];
        if !self.can.cites
            || self.may(
                room,
                q.member.unwrap_or(Who::App),
                Op::Web,
                For { task: q.task.as_deref(), goal: q.goal.as_deref() },
            ) != May::Yes
            || !re!(r"\.(md|txt|html?|bib|csv|docx?)$", "i").is(goal.path())
        {
            return self.finish(room, q, text, None);
        }
        // what the owner brings is looked at only when it names something: he is waiting for it
        let names = |s: &str| !dois_in(s).is_empty() || !isbns_in(s).is_empty();
        let ran = self.reckons(room, q) && program_in(&raw).is_some();
        if from != Way::Program && !ran && !names(&raw) {
            return self.finish(room, q, text, None);
        }
        let now = |s: &Self| s.base(room).map(|b| read_text(&b, goal.path(), WHOLE).unwrap_or_default());
        let said = if q.full {
            now(self)?
        } else {
            let new = re!(r"<<<OLD>>>[\s\S]*?<<<NEW>>>").swap(&text, "");
            if edit(&text) { format!("{new}\n{}", now(self)?) } else { new }
        };
        // a repair sends only what changes: the references of the rest still count
        let others = room.tasks.iter().flat_map(|t| &t.goals).filter(|x| x.id != goal.id && x.file == goal.file);
        let mut had: IndexMap<String, Cite> = IndexMap::new();
        for c in others.flat_map(|x| &x.looked).chain(&goal.looked) {
            had.insert(c.id.clone(), c.clone());
        }
        let had: Vec<Cite> = had.into_values().collect();
        if had.is_empty() && !names(&said) {
            return self.finish(room, q, text, None);
        }
        let what = Do::Cites { turn: q.id.clone(), text: said, known: had.clone() };
        Ok(self.wait(room, q, from, raw, Stage::Cites(text, had), what))
    }
    /// Goes on with a reply something outside was looked at for.
    fn go_on_with(&mut self, turn: &str, f: impl FnOnce(&mut Self, &mut Room, &Pending) -> Act<Flow>) {
        let Some(p) = self.pending.remove(turn) else { return };
        if let Way::Owner | Way::Inbox = p.from {
            let there = self.saved_room(&p.room).is_some_and(|r| r.waiting.iter().any(|q| q.id == turn));
            if !there {
                if p.from == Way::Owner {
                    let e = UserError::new("تغيّر هذا الدور. حدّث الصفحة.");
                    self.out.push(Do::Settled { turn: turn.into(), result: Err(e) });
                }
                return self.settle();
            }
        }
        self.at_turn(turn, |s, room, q| {
            if q.dropped {
                s.over(room, &q.id);
                return s.conclude(room, &q);
            }
            let r = f(s, room, &p);
            s.after(room, &p.q, p.from, &p.raw, r);
        });
    }
    /// The pages were opened; each fact has its state, and the title of its page.
    pub fn opened_pages(&mut self, turn: &str, facts: Vec<Fact>) {
        self.go_on_with(turn, |s, room, p| match &p.stage {
            Stage::Study(said) => s.finish(room, &p.q, p.raw.clone(), Some(Got::new(said.clone(), facts))),
            Stage::Cited(said, text) => {
                if let (Some(t), _) = whose(room, &p.q) {
                    s.cited(room, t, p.q.member.unwrap_or(Who::App), Got::new(said.clone(), facts));
                }
                let text = if text.is_empty() { "أرسلت مصادري فقط.".into() } else { text.clone() };
                s.finish(room, &p.q, text, None)
            }
            _ => Err(broke("sources nobody asked for")),
        });
    }
    /// The program that works out a file was run.
    pub fn reckoned(&mut self, turn: &str, r: Result<String, String>) {
        self.go_on_with(turn, |s, room, p| {
            let (Stage::Reckon(text, code), (Some(t), Some(g))) = (&p.stage, whose(room, &p.q)) else {
                return Err(broke("a result nobody asked for"));
            };
            let body = match r {
                Ok(b) => b,
                Err(e) => return wrong(format!("كود الحساب ما اشتغل: {e}.")),
            };
            let goal = &room.tasks[t].goals[g];
            let rel = format!("drafts/{}-v{}-code.js", short(&goal.id), goal.tries + 1);
            // kept for whoever reviews
            write(&s.dir(room, &rel), code.as_bytes())?;
            let text = with_result(text, goal.path(), &body);
            room.tasks[t].goals[g].code = Some(rel);
            s.references(room, &p.q, p.from, p.raw.clone(), text)
        });
    }
    /// The references of a text were looked up. An error means nothing is known of them, and stops nobody.
    pub fn looked_up(&mut self, turn: &str, got: Vec<Cite>) {
        self.go_on_with(turn, |s, room, p| {
            let (Stage::Cites(text, had), (Some(t), Some(g))) = (&p.stage, whose(room, &p.q)) else {
                return Err(broke("references nobody asked for"));
            };
            let rest = had.iter().filter(|c| !got.iter().any(|x| x.id == c.id)).cloned();
            let l: Vec<Cite> = got.iter().cloned().chain(rest).take(80).collect();
            room.tasks[t].goals[g].looked = l;
            s.finish(room, &p.q, text.clone(), None)
        });
    }

    // ---- pictures ----
    /// A drawing arrived from a program, or did not.
    pub fn painted(&mut self, turn: &str, r: Result<Vec<u8>, Fail>) {
        let ok = r.is_ok();
        self.at_turn(turn, |s, room, q| match r {
            Err(e) => {
                s.came(&room.id, &q, None, ok);
                s.lost(room, &q, e);
            }
            Ok(_) if q.dropped => {
                s.came(&room.id, &q, None, ok);
                s.over(room, &q.id);
                s.conclude(room, &q);
            }
            Ok(b) => {
                s.came(&room.id, &q, None, ok);
                let done = s.take_picture(room, &q, Way::Program, b);
                s.after(room, &q, Way::Program, "", done);
            }
        });
    }
    /// The size that was asked for, exactly. When that is not possible the picture is used as it came, and nobody claims otherwise.
    pub(crate) fn take_picture(&mut self, room: &mut Room, q: &Turn, from: Way, bytes: Vec<u8>) -> Act<Flow> {
        if let (Some(t), Some(g)) = whose(room, q) {
            let g = &mut room.tasks[t].goals[g];
            g.fitted = false;
            let kind = image_type(&bytes);
            let early = from == Way::Program && g.early && kind != Some("png");
            if kind.is_some() && self.can.fit && (g.size.is_some() || early) {
                let what = Do::Fit { turn: q.id.clone(), bytes: bytes.clone(), size: g.size };
                return Ok(self.wait(room, q, from, String::new(), Stage::Picture(bytes), what));
            }
        }
        self.drawn(room, q, &bytes)?;
        Ok(Flow::Done)
    }
    /// The picture in the size that was asked for, and how much it had to be enlarged. An error: it stays as it came.
    pub fn sized(&mut self, turn: &str, r: Result<(Vec<u8>, f64), String>) {
        self.go_on_with(turn, |s, room, p| {
            let (Stage::Picture(own), (Some(t), Some(g))) = (&p.stage, whose(room, &p.q)) else {
                return Err(broke("a picture nobody asked for"));
            };
            let bytes = match r {
                Ok((b, times)) => {
                    let g = &mut room.tasks[t].goals[g];
                    g.fitted = g.size.is_some();
                    g.enlarged = (times > 1.05).then(|| (times * 10.0 + 0.5).floor() / 10.0);
                    b
                }
                Err(e) => {
                    tracing::warn!("{e}");
                    own.clone()
                }
            };
            s.drawn(room, &p.q, &bytes)?;
            Ok(Flow::Done)
        });
    }
    fn drawn(&mut self, room: &mut Room, q: &Turn, bytes: &[u8]) -> Act {
        let (Some(t), Some(g)) = whose(room, q) else { return Err(broke("a drawing without its goal")) };
        let Some(ext) = image_type(bytes) else {
            return wrong("الملف الناتج ليس صورة PNG أو JPG أو WebP.");
        };
        let goal = &mut room.tasks[t].goals[g];
        if goal.early && ext != "png" {
            // it could not be made a PNG: it keeps its own kind, and a page that points at the other name is caught when it is tried
            goal.awaited = None;
            goal.early = false;
        }
        if goal.awaited.is_some() && ext != "png" {
            if q.here {
                // the window turns it into PNG
                self.over(room, &q.id);
                let found = Some(self.keep_picture(&room.id, bytes)?);
                room.waiting.push(Turn { here: false, status: TurnState::Browser, found, ..q.clone() });
                return Ok(());
            }
            return wrong("الصفحات تنتظر هذه الصورة بصيغة PNG.");
        }
        let stem = match &goal.awaited {
            Some(a) => a.strip_suffix(".png").unwrap_or(a).to_string(),
            None => self.picture_name(room, t, g)?,
        };
        let goal = &mut room.tasks[t].goals[g];
        let draft = format!("drafts/{}-v{}.{ext}", short(&goal.id), goal.tries + 1);
        write(&self.home(&room.id, &draft), bytes)?;
        goal.file = Some(format!("{stem}.{ext}"));
        goal.draft = Some(draft.clone());
        goal.by = q.member;
        goal.status = GoalState::Check;
        let by = q.member.unwrap_or(Who::App);
        let (text, re) = files::deliver(goal, by, "");
        let task = &mut room.tasks[t];
        if q.status == TurnState::Browser {
            note(task, q, true, "");
        }
        let told = json!({ "task": task.id, "image": draft, "re": re });
        self.say(room, by, text, told);
        self.over(room, &q.id);
        Ok(())
    }

    // ---- when it failed ----
    fn failed(&mut self, room: &mut Room, q: &Turn, e: &Fail) {
        let who = q.member.unwrap_or(Who::App);
        let name = who.name();
        let half_an_hour = now_ms() + 30 * MIN;
        if q.dropped {
            return self.over(room, &q.id);
        }
        let out = matches!(e.kind, Trouble::Limit | Trouble::Login | Trouble::Net);
        let cause = match e.kind {
            Trouble::Login => Cause::Login,
            Trouble::Net => Cause::Net,
            _ => Cause::Usage,
        };
        let half_an_hour = if cause == Cause::Net { now_ms() + self.cut_again(who) } else { half_an_hour };
        let stopped = e.kind == Trouble::Stopped;
        let via = q.via.is_some();
        if let Some(id) = q.via.as_ref().filter(|_| out) {
            self.tire(id, &e.text, cause);
        }
        if q.kind == Kind::Next {
            room.turn = None;
            if !room.auto {
                return;
            }
            if stopped {
                room.auto = false;
                self.say(room, Who::App, "أوقفتهم، ورجع القرار لك.", Value::Null);
            } else if out && !via {
                self.out(who, Block { until: half_an_hour, why: e.text.clone(), cause, known: false });
            } else {
                room.slips += u32::from(!out);
                if room.slips >= 3 {
                    room.rounds = ROUNDS;
                    self.say(room, Who::App, format!("لم يحددوا الخطوة التالية: {}", e.text), Value::Null);
                }
            }
            return;
        }
        if q.kind == Kind::Chat {
            if q.back || (q.aside && stopped) {
                return self.over(room, &q.id); // everyone had already answered
            }
            // Nobody may be here to answer a question about one missing reply, so it never holds up the others.
            let on = |t: &Task| matches!(t.status, TaskState::Running | TaskState::Queued);
            if !stopped && (!room.chat.is_empty() || room.tasks.iter().any(on) || q.aside) {
                self.over(room, &q.id);
                self.say(room, Who::App, format!("لم يرد {name}: {}", e.text), Value::Null);
                self.answer_back(room, q.ask.as_deref());
            } else if let Some(x) = room.turn.iter_mut().chain(&mut room.side).find(|x| x.id == q.id) {
                x.status = TurnState::Failed;
                x.error = e.text.clone();
                x.limit = e.kind == Trouble::Limit;
                x.via = None;
                let ask = x.ask.clone();
                // a model he chose by himself: asked again only when he says so
                if let Some(id) = self.only_by(room, ask.as_deref()) {
                    self.over(room, &q.id);
                    let label = self.link(&id).map_or(String::new(), |l| l.label().to_string());
                    let text = format!("لم يرد {label}: {} سؤالك ما راح لغيره.", e.text);
                    self.say(room, Who::App, text, json!({ "ask": ask, "code": { "mode": "lost" } }));
                }
            }
            return;
        }
        self.over(room, &q.id);
        let (Some(t), g) = whose(room, q) else { return };
        let id = room.tasks[t].id.clone();
        let told = || json!({ "task": id });
        // looking things up is not worth stopping for
        if q.kind == Kind::Study && !out {
            room.tasks[t].study.get_or_insert_default().heard.push(who);
            if !stopped {
                self.say(room, Who::App, format!("ما اكتمل بحث {name}: {}", e.text), told());
            }
            return;
        }
        if stopped || room.tasks[t].status != TaskState::Running {
            return;
        }
        if e.kind == Trouble::Paint {
            // the others draw, and what does not wait for a picture goes on
            let until = e.again.filter(|at| *at > now_ms()).unwrap_or(now_ms() + 60 * MIN);
            let new = self.dry(who) == 0;
            self.set.dry.insert(who, until);
            self.dirty.settings = true;
            if new {
                let when = batriq_core::when::spoken(until);
                let text = format!("{} يرجع يرسم {when}، ويكمل باقي شغله عادي.", e.text);
                self.say(room, Who::App, text, told());
            }
            return;
        }
        if let Some(g) = g.filter(|_| q.here) {
            // one try, then the way that always works
            room.tasks[t].goals[g].site = true;
            let text = format!("لم ينشئ {name} الصورة هنا: {} صارت تنتظرك في الموقع.", e.text);
            return self.say(room, Who::App, text, Value::Null);
        }
        if out && via {
            // somebody else is found for it at once
            return self.say(room, Who::App, e.text.clone(), told());
        }
        if out {
            let l = self.usage.get(&who).into_iter().flatten().filter(|w| w.left.is_none_or(|n| n <= LOW));
            let known = l.filter_map(|w| w.resets).filter(|r| *r > now_ms()).max().filter(|_| cause != Cause::Net);
            let until = known.unwrap_or(half_an_hour);
            self.out(who, Block { until, why: e.text.clone(), cause, known: known.is_some() });
            return self.say(room, Who::App, e.text.clone(), Value::Null);
        }
        if q.kind == Kind::Kit {
            // the app's own check stands, and the work goes on
            room.tasks[t].kit.get_or_insert_default().tried.push(who);
            return self.say(room, Who::App, format!("ما اكتمل فحص {name} للمهارات: {}", e.text), told());
        }
        if let Some(g) = g.filter(|_| q.kind == Kind::Work && !q.full && e.bad)
            && let Some(part) = e.reply.as_deref().and_then(|r| arrived_part(r, 1500))
            && room.tasks[t].goals[g].part.as_ref().map_or(0, |p| p.times) < PARTS
        {
            match self.keep_part(room, t, g, &part) {
                Ok(()) => {
                    let file = room.tasks[t].goals[g].path();
                    let text = format!("ردّ {name} انقطع قبل نهاية {file}. حفظنا ما وصل، ويكمل من مكانه بدل ما يعيده.");
                    return self.say(room, Who::App, text, told());
                }
                Err(e) => e.log(), // it is written again from the start
            }
        }
        let u = unit(&mut room.tasks[t], g);
        *u.errors += 1;
        *u.slow = (e.kind == Trouble::Slow).then_some(q.kind);
        let before = u.wrong.take();
        if let Some(r) = e.reply.as_ref().filter(|_| e.bad) {
            // the last one only: enough to see what was wrong with it
            let (text, _) = batriq_core::secrets::hide(&format!("{name}: {}\n\n{}", e.text, head(r, 60_000)));
            let _ = std::fs::write(self.dir(room, REFUSED), text);
        }
        let task = &mut room.tasks[t];
        let u = unit(task, g);
        if e.bad && q.kind != Kind::Draw {
            let marks = |r: &str| re!(r"<<<(?:FILE|EDIT|START)").is(r);
            let form = |r: &&String| {
                let few = q.kind == Kind::Plan && e.text.starts_with(LACKING);
                let broken = few || read_json(r).is_none();
                !q.reshape && len(r) > 40 && len(r) < 120_000 && r.contains('{') && broken && !marks(r)
            };
            let form = e.reply.as_ref().filter(form);
            let cut = form.is_some_and(|r| cut_off(r));
            *u.wrong = Some(Wrong {
                kind: Some(q.kind),
                why: if cut {
                    "انقطع ردك قبل أن يكتمل. اكتبه أقصر: جمل قصيرة، وبلا كلام خارج JSON".into()
                } else {
                    e.text.clone()
                },
                reply: form.filter(|_| !cut).cloned(),
                by: form.filter(|_| !cut).map(|_| who),
                ..Default::default()
            });
        }
        // refused twice for the same reason: a third time would only be paid for again
        let now = unit(&mut room.tasks[t], g).wrong.as_ref();
        let same = now.is_some_and(|n| before.is_some_and(|w| w.kind == n.kind && w.why == n.why));
        let errors = *unit(&mut room.tasks[t], g).errors;
        self.say(room, Who::App, format!("تعثّر دور {name}: {}", e.text), Value::Null);
        let task = &mut room.tasks[t];
        match q.kind {
            Kind::Decide => {
                if let Some(g) = g {
                    task.goals[g].ruled = errors >= 2;
                }
                return;
            }
            Kind::Opinion if q.seat.is_some() => return self.no_word(room, t, q),
            Kind::Opinion => return task.heard.push(who), // an opinion is not worth stopping for
            Kind::Debate => return task.said.push(format!("{}:{}", q.round, who.id())),
            Kind::Review => return task.reviewed.push(who),
            _ => {}
        }
        if !e.bad && e.kind == Trouble::Other && self.waits.retry > 0 && errors < 8 {
            // the same thing at once would most likely fail the same way
            let ms = (self.waits.retry * 4i64.pow(errors.min(4) - 1)).min(5 * MIN);
            self.rests.insert(room.id.clone(), now_ms() + ms);
            self.out.push(Do::After { ms: ms + 20, room: room.id.clone() });
        }
        let task = &mut room.tasks[t];
        // one field to put right is asked for once, and only that
        if q.revise && !same && errors < 3 && task.wrong.as_ref().is_some_and(|w| w.reply.is_some()) {
            return;
        }
        if q.revise {
            task.revised = true;
            let l = task.reviews.iter().filter(|x| x.ok == Some(false));
            let l = l.map(|x| format!("{}: {}", x.member.map_or("", Who::name), head(&x.text, 1000)));
            let l: Vec<String> = l.collect();
            task.late.extend(l);
            let text = "بقيت الخطة الأولى كما هي، واعتراضات الفريق عليها وصلت لمن ينفذ.";
            return self.say(room, Who::App, text, Value::Null);
        }
        let task = &room.tasks[t];
        let crew = self.crew(room, task.solo);
        if let Some(g) = g.filter(|_| errors == 2) {
            // the third try is somebody else's
            let other = crew.iter().any(|m| *m != who && self.auto(*m));
            let goal = &mut room.tasks[t].goals[g];
            match q.kind {
                Kind::Check => goal.skip.push(who),
                Kind::Work if other => goal.avoid.push(who),
                _ => {}
            }
        }
        let leads = matches!(q.kind, Kind::Spec | Kind::Plan | Kind::Sum);
        let others = crew.iter().filter(|m| leads && self.auto(**m)).count() as u32;
        if others > 1 && errors < others * 2 {
            // two tries each, then a teammate leads
            if errors.is_multiple_of(2) {
                room.tasks[t].passed.push(who);
                let task = &room.tasks[t];
                if let Some(to) = self.lead(room, task, &task.passed).filter(|to| *to != who) {
                    let text = format!("تعثّر {name} مرتين، فيكمل {} مكانه.", to.name());
                    self.say(room, Who::App, text, told());
                }
            }
            return;
        }
        let last = same
            && others < 2
            && g.is_none_or(|g| {
                !crew.iter().any(|m| !room.tasks[t].goals[g].avoid.contains(m) && self.auto(*m) && *m != who)
            });
        if errors < 3 && !(last && errors == 2) {
            return;
        }
        if let Some(g) = g {
            let g = &mut room.tasks[t].goals[g];
            g.status = GoalState::NeedsYou;
            g.why = e.text.clone();
            g.errors = 0;
        } else {
            room.tasks[t].passed.clear();
            let all = match errors {
                _ if others > 1 => "بعد أن جرّبها كل من يستطيع",
                2 => "مرتين، وبنفس السبب",
                _ => "ثلاث مرات",
            };
            self.pause(room, t, &format!("لم تنجح هذه الخطوة {all}. آخر سبب: {}", e.text), None);
            room.tasks[t].stuck =
                Some(Stuck { kind: Some(q.kind), tries: errors, by: Some(who), ..Default::default() });
        }
    }
    /// How long until he is asked again, when his service could not be reached: longer each time.
    fn cut_again(&mut self, m: Who) -> i64 {
        let n = self.cuts.entry(m).or_default();
        *n += 1;
        [1, 2, 5, 10, 30][(*n - 1).min(4)] * MIN
    }
    /// The beginning of a file that did arrive, kept beside the drafts until the rest comes.
    fn keep_part(&self, room: &mut Room, t: usize, g: usize, part: &str) -> Act {
        let goal = &room.tasks[t].goals[g];
        let all = match &goal.part {
            Some(p) => join_parts(&read_string(&self.dir(room, &p.file))?, part),
            None => part.to_string(),
        };
        let file = format!("drafts/{}-part.txt", short(&goal.id));
        write(&self.dir(room, &file), all.as_bytes())?;
        let l: Vec<&str> = all.split('\n').collect();
        let last = l[l.len().saturating_sub(40)..].join("\n");
        let times = goal.part.as_ref().map_or(0, |p| p.times) + 1;
        let part = Part { file, lines: l.len(), tail: tail(&last, 6000).into(), times, ..Default::default() };
        room.tasks[t].goals[g].part = Some(part);
        Ok(())
    }

    // ---- when it came ----
    /// Takes a reply in. Whatever cannot be used is an error, and then nothing of it counts.
    pub(crate) fn finish(&mut self, room: &mut Room, q: &Turn, text: String, got: Option<Got>) -> Act<Flow> {
        let who = q.member.unwrap_or(Who::App);
        self.cuts.remove(&who);
        let (t, g) = whose(room, q);
        let mut again = false;
        match (q.kind, t, g) {
            (Kind::Next, ..) => {
                self.what_next(room, q, who, &text)?;
                return Ok(Flow::Done);
            }
            (Kind::Chat, ..) => {
                if !(q.back && answers::silent(&text)) {
                    let from =
                        room.messages.iter().position(|m| Some(&m.id) == q.ask.as_ref()).unwrap_or(room.messages.len());
                    let after = room.messages[from..].iter().filter(|m| m.ask.is_some() && m.from != Some(who));
                    let re = q.back.then(|| unique(after.filter_map(|m| m.from)));
                    let ask = q.ask.as_ref().filter(|_| !q.back);
                    let code = self.offered_in(room, q, &text);
                    self.say(room, who, text, json!({ "about": q.image, "ask": ask, "re": re, "code": code }));
                }
            }
            (Kind::Study, Some(t), _) => {
                if let Some(got) = got {
                    self.found(room, t, who, got);
                }
            }
            (Kind::Kit, Some(t), _) => {
                let n = room.tasks[t].skills.as_ref().map_or(0, Vec::len);
                self.skills_read(room, t, who, &answers::kit(&text, n)?);
            }
            (Kind::Debate, Some(t), _) => {
                let s = answers::stance(&text);
                let task = &mut room.tasks[t];
                task.said.push(format!("{}:{}", q.round, who.id()));
                task.debate.push(Said { round: q.round, ..stood(who, &s) });
                let re = task.opinions.iter().chain(&task.debate).filter_map(|o| o.member).filter(|m| *m != who);
                let told = json!({ "task": task.id, "ok": s.ok, "re": unique(re) });
                self.say(room, who, s.text, told);
            }
            (Kind::Review, Some(t), _) => {
                let s = answers::stance(&text);
                let task = &mut room.tasks[t];
                task.reviewed.push(who);
                task.reviews.push(stood(who, &s));
                let re: Vec<Who> = task.planner.into_iter().collect();
                let told = json!({ "task": task.id, "ok": s.ok, "about": "plan", "re": re });
                self.say(room, who, s.text, told);
            }
            (Kind::Opinion, Some(t), _) if q.seat.is_some() => self.take_word(room, t, q, who, text),
            (Kind::Opinion, Some(t), _) => self.take_opinion(room, t, q, who, text)?,
            (Kind::Sum, Some(t), _) => self.concluded(room, t, who, text, true),
            (Kind::Spec, Some(t), _) => again = self.take_spec(room, t, who, &text)?,
            (Kind::Plan, Some(t), _) => again = self.planned(room, t, q, &text, &[])?,
            (Kind::Work, Some(t), Some(g)) => again = self.take_work(room, t, g, q, who, &text)?,
            (Kind::Decide, Some(t), Some(g)) => self.take_ruling(room, t, g, who, &text)?,
            (Kind::Check, Some(t), Some(g)) => self.take_check(room, t, g, who, &text)?,
            (Kind::Report, Some(t), _) => {
                again = match &q.second {
                    Some(ids) => self.seconded(room, t, who, ids, &text)?,
                    None => self.audited(room, t, q, &text)?,
                }
            }
            _ => {}
        }
        // `again`: it is asked for once more, or something of it is waited for
        if !again && let Some(t) = t {
            let task = &mut room.tasks[t];
            (task.errors, task.wrong, task.slow) = (0, None, None);
            if let Some(g) = g.and_then(|g| task.goals.get_mut(g)) {
                (g.wrong, g.slow) = (None, None);
            }
        }
        self.over(room, &q.id);
        if q.kind == Kind::Chat && !q.back {
            self.answer_back(room, q.ask.as_deref());
        }
        Ok(Flow::Done)
    }
    fn what_next(&mut self, room: &mut Room, q: &Turn, who: Who, text: &str) -> Act {
        let (task, why) = answers::next(text)?;
        self.over(room, &q.id);
        room.slips = 0;
        if !room.auto {
            return Ok(());
        }
        let Some(task) = task else {
            room.rounds = ROUNDS;
            let text = format!("راجعت المشروع كاملاً، وما بقي شيء يستاهل نكمل عليه. {why}");
            self.say(room, who, trim(&text), Value::Null);
            return Ok(());
        };
        room.rounds += 1;
        if let Some((state, old)) = self.twin(room, &task) {
            let was = match state {
                TaskState::Done => "خلصت من قبل",
                TaskState::Cancelled => "ألغيتها أنت",
                _ => "أوقفتها أنت",
            };
            let text = format!("اقترح {} مهمة {was}، فما كررناها: «{}»", who.name(), head(&old, 120));
            self.say(room, Who::App, text, Value::Null);
            return Ok(());
        }
        let said = room.messages.len();
        self.take_task(room, project::NewTask { text: task.clone(), ..Default::default() }, Some(who))?;
        if let Some(m) = room.messages.get_mut(said).filter(|_| !why.is_empty()) {
            m.text = format!("{task}\n\nالسبب: {why}");
        }
        Ok(())
    }
    fn take_opinion(&mut self, room: &mut Room, t: usize, q: &Turn, who: Who, mut text: String) -> Act {
        let mut begun = None;
        if q.size {
            let (rest, start) = answers::start(&text);
            let (rest, needs) = answers::needs(&rest);
            let (size, rest) = answers::size(&rest);
            text = rest;
            let task = &mut room.tasks[t];
            if !needs.is_empty() {
                task.needs = needs;
            }
            task.size = Some(size);
            if size != Size::Large {
                (task.small, task.plan_ok) = (true, true);
                begun = start;
            }
        }
        let planning = room.turn.as_ref().is_some_and(|q| matches!(q.kind, Kind::Spec | Kind::Plan));
        let task = &mut room.tasks[t];
        let mut ok = None;
        if !q.size && !task.opinions.is_empty() {
            let s = answers::stance(&text);
            if s.ok.is_some() {
                (ok, text) = (s.ok, s.text);
            }
        }
        if !task.goals.is_empty() || planning {
            task.late.push(format!("{}: {}", who.name(), head(&text, 2000)));
        }
        task.opinions.push(Said { member: Some(who), text: text.clone(), ok, ..Default::default() });
        task.heard.push(who);
        let (id, small, size) = (task.id.clone(), q.size && task.small, task.size);
        self.say(room, who, text, json!({ "task": id, "ok": ok }));
        if small {
            let text = if size == Some(Size::Small) {
                "طلب صغير: ينفذه واحد ويراجعه غيره، بدون نقاش طويل."
            } else {
                "طلب واضح: يبدؤون التنفيذ مباشرة، كل واحد في جزئه، ثم يدققه من لم يكتبه."
            };
            self.say(room, Who::App, text, json!({ "task": id }));
        }
        match begun {
            Some(b) => self.begin(room, t, q, &b),
            None => Ok(()),
        }
    }
    /// True when it is asked for again.
    fn take_spec(&mut self, room: &mut Room, t: usize, who: Who, text: &str) -> Act<bool> {
        let mut spec = answers::spec(text)?;
        let task = &mut room.tasks[t];
        let last = |m: Who| task.debate.iter().rev().find(|d| d.member == Some(m)).and_then(|d| d.ok);
        let against = unique(task.debate.iter().filter_map(|d| d.member));
        let ruled = |m: &Who| spec.disputes.iter().any(|d| d.by.contains(m));
        let against: Vec<Who> =
            against.into_iter().filter(|m| *m != who && last(*m) == Some(false) && !ruled(m)).collect();
        if task.debate.is_empty() {
            // no talk, so nothing was agreed
            spec.agreed.clear();
            spec.disputes.clear();
        }
        let names = names(&against);
        if !against.is_empty() && task.unanswered.is_none() {
            task.unanswered = Some(against);
            let text = format!("{} لم يذكر كيف حسم اعتراض {names}، فأعدت الخلاصة إليه.", who.name());
            self.say(room, Who::App, text, Value::Null);
            return Ok(true);
        }
        if !against.is_empty() {
            self.say(room, Who::App, format!("بقي اعتراض {names} بلا رد. راجعه في المحادثة."), Value::Null);
        }
        if self.understood(room, t, who, text) {
            return Ok(true);
        }
        self.specified(room, t, who, spec);
        Ok(false)
    }
    /// True when he waits for something he asked a teammate for.
    fn take_work(&mut self, room: &mut Room, t: usize, g: usize, q: &Turn, who: Who, text: &str) -> Act<bool> {
        let base = self.base(room)?;
        let goal = &room.tasks[t].goals[g];
        let file = goal.path().to_string();
        let mut work = if q.full {
            let (asks, rest) = answers::ask_blocks(text);
            let body = read_text(&base, &file, WHOLE);
            if body.is_none() && asks.is_empty() {
                return wrong(format!("لم يكتب {file} في المشروع."));
            }
            Written { body, note: head(&rest, 3000).into(), asks }
        } else {
            let site = q.status == TurnState::Browser;
            let prior = match &goal.draft {
                _ if site || !edit(text) => None,
                Some(d) => Some(read_string(&self.dir(room, d))?),
                None => read_text(&base, &file, WHOLE),
            };
            let prior = prior.filter(|p| !p.is_empty());
            let parts = match &prior {
                Some(p) => answers::edits(text, p),
                None => Ok(None),
            };
            let read = parts.and_then(|w| w.map_or_else(|| answers::work(text, &file, site), Ok));
            // parts that did not fit: next time he sends it whole
            room.tasks[t].goals[g].whole = read.is_err() && (prior.is_some() || room.tasks[t].goals[g].whole);
            read?
        };
        let goal = &mut room.tasks[t].goals[g];
        if let Some(p) = goal.part.clone().filter(|_| !q.full && work.body.is_some() && !edit(text)) {
            let first = read_string(&self.home(&room.id, &p.file))?;
            work.body = work.body.map(|b| join_parts(&first, &b));
            goal.part = None;
        }
        let asked = self.request(room, t, g, who, &work.asks)?; // the goal goes on when they arrive
        let Some(body) = work.body else {
            if !asked {
                return wrong(
                    "طلب ما وصله من قبل أو ما لا يمكن تنفيذه، ولم يكتب الملف. ما في رسالته هو كل ما سيصله: يكتب الملف به، ويذكر ما قرره بنفسه.",
                );
            }
            room.tasks[t].errors = 0;
            return Ok(true);
        };
        let goal = &mut room.tasks[t].goals[g];
        let draft = format!("drafts/{}-v{}-{}", short(&goal.id), goal.tries + 1, flat_name(&file));
        write(&self.home(&room.id, &draft), body.as_bytes())?;
        goal.draft = Some(draft.clone());
        goal.by = Some(who);
        let id = room.tasks[t].id.clone();
        if asked {
            if !work.note.is_empty() {
                self.say(room, who, work.note, json!({ "task": id, "file": draft }));
            }
            room.tasks[t].errors = 0;
            return Ok(true);
        }
        let (said, re) = files::deliver(&room.tasks[t].goals[g], who, &work.note);
        self.say(room, who, said, json!({ "task": id, "file": draft, "re": re }));
        let dir = self.dir(room, "");
        let task = &mut room.tasks[t];
        let goal = &mut task.goals[g];
        if let Some(r) = goal.rounds.last_mut() {
            r.answer = head(&work.note, 1500).into();
            let old = r.draft.as_ref().filter(|d| **d != draft).and_then(|d| read_string(&dir.join(d)).ok());
            r.diff = old.and_then(|o| line_diff(&o, &body, prompts::DIFF)).map_or(String::new(), |d| d.text);
        }
        goal.note = work.note;
        goal.wanted.clear(); // read: a repair asks again for what it still needs
        goal.slow = None;
        goal.cut.clear();
        goal.unseen = false;
        let pick = goal.art == Some(Art::Pick);
        let mut bad = local_problems(&file, &body, known(Some(&base), &room.tasks[t]));
        let task = &mut room.tasks[t];
        if task.drive.is_some() && task.goals[g].tries > 0 {
            // told once already: the work goes on without the picture, and the list of pictures says it is missing
            bad.retain(|b| !answers::lacks_picture(b));
        }
        if pick {
            task.winner = winner(task, &body);
            if task.winner.is_none() {
                bad.push("لم يحدد الفائز. ابدأ بسطر «الفائز: اسم الملف» باسم أحد التصاميم المرفقة.".into());
            }
        }
        let goal = &mut task.goals[g];
        goal.cites = cites_of(&goal.looked, &body);
        let faults = bad_cites(&goal.cites);
        if !faults.is_empty() && !goal.recited {
            // sent back once by the app; after that the reviewer sees the list
            goal.recited = true;
            bad.extend(faults.into_iter().take(8));
        }
        if !bad.is_empty() {
            self.reject(room, t, g, Who::App, bad, &[], "");
        } else if self.blind(room, t, g) {
            if !self.put_in(room, t, g)? {
                return Ok(false);
            }
            let goal = &mut room.tasks[t].goals[g];
            goal.status = GoalState::Done;
            goal.problems.clear();
            goal.checked_by = None;
            goal.unseen = true;
        } else {
            room.tasks[t].goals[g].status = GoalState::Check;
        }
        Ok(false)
    }
    fn take_ruling(&mut self, room: &mut Room, t: usize, g: usize, who: Who, text: &str) -> Act {
        let goal = &room.tasks[t].goals[g];
        let d = answers::decision(text, goal, goal.rulings == 0, room.auto)?;
        let old = goal.by.or(goal.member);
        let image = goal.image();
        let alone = room.auto || room.tasks[t].solo;
        if d.choice == "accept" && !self.put_in(room, t, g)? {
            return Ok(());
        }
        let to = d
            .member
            .filter(|m| Some(*m) != old && room.team.contains(m) && self.autonomous(*m) && (!image || self.draws(*m)));
        let most = Rooms::looks(room);
        let goal = &mut room.tasks[t].goals[g];
        goal.rulings += 1;
        goal.errors = 0;
        let said = match d.choice.as_str() {
            "accept" => {
                goal.status = GoalState::Done;
                goal.problems.clear();
                goal.checked_by = Some(who);
                goal.settled = d.note.clone();
                "نقبله كما هو"
            }
            "retry" => {
                let mut saved = json!({ "by": who, "note": d.note });
                if let (Some(to), Some(old)) = (to, old) {
                    if !goal.avoid.contains(&old) {
                        goal.avoid.push(old);
                    }
                    goal.member = Some(to);
                    goal.why = format!("اجتماع الطوارئ نقلها من {}", old.name());
                    saved["from"] = json!(old);
                    saved["to"] = json!(to);
                }
                if d.fresh {
                    goal.draft = None;
                    saved["fresh"] = true.into();
                }
                let first = goal.problems.first().cloned().unwrap_or_else(|| "أصلح ما رُفض.".into());
                goal.status = GoalState::Todo;
                goal.tries = most - 1;
                goal.problems = vec![if d.note.is_empty() { first } else { d.note.clone() }];
                goal.rescued = Some(saved);
                "نغيّر الطريقة"
            }
            _ => {
                goal.ruled = true;
                goal.why = if alone {
                    format!("استُغني عنه: {}", d.note)
                } else {
                    format!("ما قدرنا نحسمها، والقرار لك. {}", d.note)
                };
                if alone { "نكمل بدونه" } else { "نتركه لصاحب المشروع" }
            }
        };
        let text = format!("قراري في «{}»: {said}. {}", goal.title, d.note);
        let id = room.tasks[t].id.clone();
        self.say(room, who, trim(&text), json!({ "task": id }));
        Ok(())
    }
    fn take_check(&mut self, room: &mut Room, t: usize, g: usize, who: Who, text: &str) -> Act {
        let goal = &mut room.tasks[t].goals[g];
        let v = answers::check(text, goal)?;
        goal.kept = v.kept;
        goal.checks = v.checks.clone();
        goal.checked_by = Some(who);
        goal.errors = 0;
        if !v.ok {
            self.reject(room, t, g, who, v.problems, &v.checks, &v.comment);
            return Ok(());
        }
        if !self.put_in(room, t, g)? {
            return Ok(());
        }
        let task = &mut room.tasks[t];
        let goal = &mut task.goals[g];
        goal.status = GoalState::Done;
        goal.problems.clear();
        let by = goal.by.filter(|by| *by != who && goal.asked_by == Some(who));
        let (title, parent) = (goal.title.clone(), goal.ask_for.clone());
        let parent = task.goals.iter().position(|x| Some(&x.id) == parent.as_ref() && x.status == GoalState::Todo);
        let told = json!({ "task": task.id, "checks": v.checks, "re": by.map(|b| vec![b]) });
        let said = room.messages.len();
        self.say(room, who, "", told);
        let comment = if v.comment.is_empty() { String::new() } else { format!(" {}", v.comment) };
        let text = if let Some(by) = by {
            let more = match parent {
                Some(p) => self.request(room, t, p, who, &v.more)?,
                None => false,
            };
            let more =
                if more { " وأحتاج شيء ثاني." } else { " ما أحتاج شيء ثاني الآن." };
            format!("وصلني يا {}، قبلته.{comment}{more}", by.name())
        } else {
            format!("قبلت «{title}».{comment}")
        };
        if let Some(m) = room.messages.get_mut(said) {
            m.text = text;
        }
        Ok(())
    }
}
/// What the programs say they used in this task. What one of them does not say stays unknown.
fn spend(room: &mut Room, q: &Turn, s: Option<Spent>) {
    let ((Some(t), g), Some(m)) = (whose(room, q), q.member) else { return };
    if let (Some(g), Kind::Work, Some(s)) = (g, q.kind, &s) {
        room.tasks[t].goals[g].models = s.models.clone();
    }
    let x = room.tasks[t].spent.entry(m).or_default();
    x.turns += 1;
    let Some(s) = s else { return };
    let add = |to: &mut Option<f64>, n: Option<f64>| {
        if let Some(n) = n {
            *to = Some(to.unwrap_or(0.0) + n);
        }
    };
    add(&mut x.read, s.read);
    add(&mut x.wrote, s.wrote);
    add(&mut x.again, s.again);
    add(&mut x.cost, s.cost);
    x.models = unique(x.models.drain(..).chain(s.models));
    x.models.truncate(6);
}
/// Where a member stands, as it is kept.
fn stood(who: Who, s: &answers::Stance) -> Said {
    let mut d = Said { member: Some(who), ok: s.ok, text: s.text.clone(), ..Default::default() };
    if let Some((from, words)) = &s.got {
        d.more.insert("got".into(), json!({ "from": from, "text": words }));
    }
    d
}
/// Requirements that are proven.
pub(crate) fn met(l: &[Req]) -> usize {
    l.iter().filter(|r| r.ok == Some(true)).count()
}
#[allow(unused)]
fn _keep(_: &Goal, _: GoalType, _: Studied) {
    let _ = of;
}
