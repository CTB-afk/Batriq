//! The members at work on skills: they read what he brought, talk a skill out between them, or look a whole subject up.
//! What they are asked and how it is read is in `batriq_core::school`. Here is who is asked when, and what happens if he cannot.
use crate::{Asking, Engine, Event, lock};
use batriq_core::answers::BadReply;
use batriq_core::errors::{Told, UserError, need};
use batriq_core::links::opened;
use batriq_core::model::{Fact, Who};
use batriq_core::orders::orders;
use batriq_core::reply::json;
use batriq_core::school::*;
use batriq_core::skills::{Body, Proposal, Skills};
use batriq_core::text::{brief, head};
use batriq_core::when::{now, now_ms};
use batriq_engine::{Cause, Rooms};
use batriq_system::programs::{MemberError, Trouble};
use futures_util::FutureExt;
use futures_util::future::join_all;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::panic::AssertUnwindSafe;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

/// Text, files or a folder from outside.
#[derive(Debug, Clone, Default)]
pub struct Bring {
    pub name: String,
    pub files: Vec<Brought>,
    pub skipped: Vec<String>,
}
#[derive(Debug, Clone, Default)]
pub struct Build {
    pub topic: String,
    /// Something they lived through before.
    pub past: Option<String>,
    /// A draft to talk about once more.
    pub from: Option<String>,
}
#[derive(Debug, Clone, Default)]
pub struct Gather {
    pub topic: String,
    pub chat: Option<String>,
    /// Go on with what is missing.
    pub go: bool,
}
/// A question that waits for a member's website.
#[derive(Debug, Clone, PartialEq)]
pub struct SiteQuestion {
    pub id: String,
    pub member: Who,
    /// All of one piece of work goes to one conversation.
    pub lane: String,
    pub prompt: String,
    pub since: String,
    pub resent: bool,
}
type Take = Box<dyn FnMut(Result<&str, MemberError>) -> Result<(), BadReply> + Send>;
#[derive(Default)]
pub(crate) struct Desk {
    stop: Mutex<CancellationToken>,
    waiting: Mutex<Vec<(SiteQuestion, Take)>>,
}
enum Off {
    /// He stopped them, or the app is closing.
    Over,
    Why(String),
}
impl From<String> for Off {
    fn from(s: String) -> Off {
        Off::Why(s)
    }
}
type Work<T = ()> = Result<T, Off>;
/// What one member is asked.
struct Turn<'a> {
    by: Who,
    doing: &'a str,
    prompt: String,
    web: bool,
}
const NOBODY: &str = "ما فيه عضو يقدر يكمل الآن. شغلهم محفوظ، اضغط «كمّلوا» لما تتجدد الحصة.";

impl Engine {
    // ---- what he can ask for ----
    /// Text he brought from outside. It is only read.
    pub fn bring(&self, b: Bring) -> Told<()> {
        let s = sort_out(&b.name, &b.files, &b.skipped)?;
        let job = Job {
            kind: "import".into(),
            topic: s.from.clone(),
            read: s.files.len() + s.saved.len(),
            hid: s.hid,
            ignored: s.ignored.clone(),
            ..Default::default()
        };
        let (job, who) = self.act(|r| self.begin(r, job, false, !s.saved.is_empty()))?;
        self.go(job.clone(), async move |me: Engine| me.read(&job, &who, s).await);
        Ok(())
    }
    /// They talk about it, one writes, the others judge, until they agree or three rounds have passed. What stayed open is said.
    pub fn build(&self, b: Build) -> Told<()> {
        let (job, who, name) = self.act(|r| {
            let k = &r.skills;
            let past = b.past.as_ref().map(|id| k.past.iter().find(|p| p.id == *id));
            need(past != Some(None), "هذه الخبرة غير موجودة.")?;
            let past = past.flatten();
            let seed = b.from.as_ref().and_then(|id| k.proposals.iter().find(|p| p.id == *id)).map(|p| p.draft.clone());
            let topic = Some(brief(&b.topic, 2000)).filter(|t| !t.is_empty());
            let topic = topic.or_else(|| past.map(|p| format!("الدرس من «{}»", p.title)));
            let topic = topic.or_else(|| seed.as_ref().map(|d| d.name.clone())).unwrap_or_default();
            need(!topic.is_empty(), "اكتب وش تبيهم يتقنون.")?;
            asked_for(&topic)?;
            let name = past.map(|p| p.title.clone());
            let past = past.map(|p| PastWork {
                title: p.title.clone(),
                errors: p.errors.clone(),
                decisions: p.decisions.clone(),
                ..Default::default()
            });
            let job = Job { kind: "build".into(), topic, past, seed, ..Default::default() };
            let (job, who) = self.begin(r, job, false, false)?;
            Told::Ok((job, who, name))
        })?;
        self.go(job.clone(), async move |me: Engine| me.talk(&job, &who, name).await);
        Ok(())
    }
    /// Starts a subject, or goes on with one.
    pub fn gather(&self, g: Gather) -> Told<()> {
        let text = brief(&g.topic, 4000);
        let began = self.act(|r| {
            let old = g.chat.as_ref().map(|id| r.skills.chats.iter().find(|c| c.id == *id).cloned());
            need(old != Some(None), "هذا الشات غير موجود.")?;
            let old = old.flatten();
            need(!text.is_empty() || (old.is_some() && g.go), "اكتب الموضوع اللي تبيهم يجمعون عنه.")?;
            asked_for(&text)?;
            let on_it = r.skills.job.as_ref().is_some_and(|j| j.running() && j.chat.is_some() && j.chat == g.chat);
            if on_it {
                need(!text.is_empty(), "يشتغلون عليه الآن.")?;
                // heard when this round ends
                r.change_skills(|k| {
                    if let Some(j) = &mut k.job {
                        j.more_said.push(text.clone());
                    }
                    let c = k.chats.iter_mut().find(|c| Some(&c.id) == g.chat.as_ref());
                    c.into_iter().for_each(|c| c.say(Who::User, text.clone(), Said::default()));
                });
                return Ok(None);
            }
            // never one of his, by itself
            let full = old.is_none() && r.skills.chats.len() >= MAX_CHATS;
            need(!full, &format!("عندك {MAX_CHATS} شات. احذف شاتاً ما تحتاجه أولاً."))?;
            let fresh = old.is_none();
            let mut c = old.unwrap_or_else(|| Chat {
                id: uuid::Uuid::new_v4().to_string(),
                title: head(&text, 60).into(),
                at: now(),
                ..Default::default()
            });
            c.parts.iter_mut().filter(|p| p.status == "doing").for_each(|p| p.status = "todo".into());
            let more_said = Some(text.clone()).filter(|t| !t.is_empty()).into_iter().collect();
            let job = Job {
                kind: "gather".into(),
                topic: c.title.clone(),
                chat: Some(c.id.clone()),
                more_said,
                ..Default::default()
            };
            let (job, who) = self.begin(r, job, true, false)?;
            let id = c.id.clone();
            c.say(Who::User, text.clone(), Said::default());
            r.change_skills(|k| match k.chats.iter_mut().find(|x| x.id == c.id) {
                Some(x) if !fresh => *x = c,
                _ => k.chats.insert(0, c),
            });
            Told::Ok(Some((job, id, who)))
        })?;
        if let Some((job, chat, who)) = began {
            self.go(job.clone(), async move |me: Engine| Subject { me: &me, job: &job, chat, team: who }.cover().await);
        }
        Ok(())
    }
    pub fn halt(&self) -> Told<()> {
        self.act(|r| {
            need(r.skills.job.as_ref().is_some_and(Job::running), "وقفوا من قبل.")?;
            r.change_skills(|k| {
                if let Some(j) = &mut k.job {
                    (j.status, j.why) = ("stopped".into(), "أوقفتهم أنت.".into());
                }
            });
            Ok(())
        })?;
        lock(&self.0.school.stop).cancel();
        Ok(())
    }
    /// Takes the last piece of work off the page.
    pub fn clear(&self) -> Told<()> {
        self.act(|r| {
            need(!r.skills.job.as_ref().is_some_and(Job::running), "أوقفهم أولاً.")?;
            r.change_skills(|k| k.job = None);
            Ok(())
        })
    }
    /// The app is closing: what they had gathered stays, and it says that it was cut off.
    pub(crate) fn halt_quietly(&self) {
        if self.school_busy() {
            self.act(|r| r.change_skills(Skills::cut_off));
        }
        lock(&self.0.school.stop).cancel();
    }
    pub(crate) fn school_busy(&self) -> bool {
        self.see(|r| r.skills.job.as_ref().is_some_and(Job::running))
    }

    // ---- the websites ----
    /// It was lost on the way, and goes once more. False when it already did.
    pub(crate) fn resend_question(&self, id: &str) -> bool {
        let mut l = lock(&self.0.school.waiting);
        l.iter_mut().find(|w| w.0.id == id && !w.0.resent).map(|w| w.0.resent = true).is_some()
    }
    pub fn questions(&self) -> Vec<SiteQuestion> {
        lock(&self.0.school.waiting).iter().map(|w| w.0.clone()).collect()
    }
    /// What the website answered. An error in its form can be put to him again.
    pub fn took(&self, id: &str, text: &str) -> Told<()> {
        self.close_question(id, |take| take(Ok(text))).map_err(|e| UserError::form(e.0))
    }
    pub fn lost(&self, id: &str, e: MemberError) {
        let _ = self.close_question(id, |take| take(Err(e)));
    }
    fn close_question(&self, id: &str, f: impl FnOnce(&mut Take) -> Result<(), BadReply>) -> Result<(), BadReply> {
        let mut l = lock(&self.0.school.waiting);
        let Some(at) = l.iter().position(|w| w.0.id == id) else { return Ok(()) };
        f(&mut l[at].1)?;
        drop(l.remove(at));
        Ok(())
    }
    /// One question to a member on his website: carried by a browser, and answered here.
    async fn site_ask<T: Send + 'static>(
        &self,
        job: &str,
        by: Who,
        prompt: String,
        read: impl Fn(&Value) -> Result<T, BadReply> + Send + Sync + 'static,
        stop: &CancellationToken,
    ) -> Result<T, MemberError> {
        let (tell, mut hear) = oneshot::channel();
        let mut tell = Some(tell);
        let take: Take = Box::new(move |said| {
            let v = match said {
                Ok(text) => Ok(read(&json(text).unwrap_or_else(|| json!({})))?),
                Err(e) => Err(e),
            };
            if let Some(t) = tell.take() {
                let _ = t.send(v);
            }
            Ok(())
        });
        let id = uuid::Uuid::new_v4().to_string();
        let q = SiteQuestion { id: id.clone(), member: by, lane: job.into(), prompt, since: now(), resent: false };
        lock(&self.0.school.waiting).push((q, take));
        self.tell(Event::Sites);
        let mut away = 0;
        let end = loop {
            tokio::select! {
                () = stop.cancelled() => break Err(MemberError::new("stopped", Trouble::Stopped)),
                r = &mut hear => break r.unwrap_or_else(|_| Err(MemberError::new("stopped", Trouble::Stopped))),
                () = tokio::time::sleep(Duration::from_secs(15)) => {
                    away = if self.reaches(by) { 0 } else { away + 1 };
                    if away >= 12 {
                        break Err(MemberError::new(format!("انقفل المتصفح اللي يشتغل منه {}.", by.name()), Trouble::Other));
                    }
                }
            }
        };
        lock(&self.0.school.waiting).retain(|w| w.0.id != id);
        end
    }

    // ---- one piece of work ----
    /// Members who can answer by themselves now. The one without any tool comes first: he reads what came from outside.
    fn able(&self, r: &Rooms, sites: bool) -> Vec<Who> {
        let can = |m: &Who| (r.auto(*m) || (sites && r.site(*m) && self.reaches(*m))) && r.free(*m);
        Who::MEMBERS.into_iter().filter(can).collect()
    }
    /// `alone`: some of it needs nobody.
    fn begin(&self, r: &mut Rooms, job: Job, sites: bool, alone: bool) -> Told<(String, Vec<Who>)> {
        need(!r.skills.job.as_ref().is_some_and(Job::running), "يشتغلون على مهارة الآن. انتظر تخلص أو أوقفها.")?;
        need(r.skills.proposals.len() < MAX_WAIT, "عندك مهارات كثيرة تنتظر موافقتك. راجعها أولاً.")?;
        let who = self.able(r, sites);
        let nobody = if sites {
            "ما فيه عضو يقدر يشتغل الآن. لازم واحد له حصة باقية، أو متصفحك مفتوح ومتصل."
        } else {
            "ما فيه عضو يقدر يشتغل الآن. لازم عضو واحد يعمل ببرنامجه وله حصة باقية."
        };
        need(!who.is_empty() || alone, nobody)?;
        let id = uuid::Uuid::new_v4().to_string();
        *lock(&self.0.school.stop) = self.0.over.child_token();
        r.change_skills(|k| k.job = Some(Job { id: id.clone(), status: "running".into(), at: now_ms(), ..job }));
        Ok((id, who))
    }
    fn go<F: Future<Output = Work> + Send + 'static>(&self, job: String, work: impl FnOnce(Engine) -> F) {
        let (me, work) = (self.clone(), work(self.clone()));
        self.0.run.spawn(async move {
            let r = AssertUnwindSafe(work).catch_unwind().await.unwrap_or_else(|_| {
                tracing::error!("work on a skill broke");
                Err(Off::Why("صار خطأ داخل التطبيق، وتفاصيله في سجل الأخطاء.".into()))
            });
            me.job(&job, |j, _| {
                if j.running() {
                    match r {
                        Ok(()) => j.status = "done".into(),
                        Err(Off::Over) => j.status = "stopped".into(),
                        Err(Off::Why(why)) => (j.status, j.why) = ("failed".into(), why),
                    }
                }
                j.more_said.clear();
            });
            me.tell(Event::Home);
        });
    }
    /// Changes the piece of work, and what the team knows, if it is still the same one.
    fn job<T>(&self, id: &str, f: impl FnOnce(&mut Job, &mut Skills) -> T) -> Option<T> {
        self.act(|r| {
            r.change_skills(|k| {
                let mut j = k.job.take()?;
                let out = (j.id == id).then(|| f(&mut j, k));
                k.job = Some(j);
                out
            })
        })
    }
    fn look(&self, id: &str) -> Work<Job> {
        self.see(|r| r.skills.job.clone()).filter(|j| j.id == id && j.running()).ok_or(Off::Over)
    }
    async fn turn<T: Spoken + Send + 'static>(
        &self,
        job: &str,
        t: Turn<'_>,
        read: impl Fn(&Value) -> Result<T, BadReply> + Clone + Send + Sync + 'static,
    ) -> Work<T> {
        let row = Row { by: Some(t.by), doing: t.doing.into(), at: now_ms(), ..Default::default() };
        let began = self.job(job, |j, _| {
            j.log.push(row);
            j.log.len() - 1
        });
        let (at, start) = (began.ok_or(Off::Over)?, now_ms());
        let by = t.by;
        let got = self.answer(job, t, read).await;
        let live = self.job(job, |j, _| {
            let live = j.running();
            if let Some(row) = j.log.get_mut(at) {
                row.ms = Some(now_ms() - start);
                match &got {
                    Ok(v) if live => (row.ok, row.say) = (Some(v.ok()), brief(v.say(), 400)),
                    Ok(_) => (row.ok, row.bad) = (Some(false), true),
                    Err(e) => (row.ok, row.bad, row.say) = (Some(false), true, brief(&e.text, 300)),
                }
            }
            live
        });
        if let Err(e) = &got
            && matches!(e.kind, Trouble::Limit | Trouble::Login)
        {
            let cause = if e.kind == Trouble::Login { Cause::Login } else { Cause::Usage };
            self.act(|r| r.rest(by, 30 * 60_000, &e.text, cause));
            self.turn_ended(by, e.windows.clone());
        }
        if live != Some(true) {
            return Err(Off::Over);
        }
        got.map_err(|e| Off::Why(e.text))
    }
    async fn answer<T: Send + 'static>(
        &self,
        job: &str,
        t: Turn<'_>,
        read: impl Fn(&Value) -> Result<T, BadReply> + Clone + Send + Sync + 'static,
    ) -> Result<T, MemberError> {
        let stop = lock(&self.0.school.stop).clone();
        let (auto, model) = self.see(|r| (r.auto(t.by), r.choice_of(t.by)));
        if !auto {
            return self.site_ask(job, t.by, t.prompt, read, &stop).await;
        }
        // in an empty folder of its own
        let cwd = self.0.data.join(if t.web { "study" } else { "workshop" });
        if let Err(e) = std::fs::create_dir_all(&cwd) {
            tracing::error!("{}: {e}", cwd.display());
        }
        let mut more = String::new();
        loop {
            let a = Asking {
                who: t.by,
                prompt: format!("{}{more}", t.prompt),
                cwd: cwd.clone(),
                images: vec![],
                stop: stop.clone(),
                full: false,
                web: t.web,
                effort: Some("medium".into()),
                model: model.clone(),
                ear: None,
                served: None,
                stay: false,
            };
            if let Some(f) = self.see(batriq_engine::Rooms::full_now) {
                return Err(MemberError::new(f.why, Trouble::Limit));
            }
            self.act(|r| r.sent_alone(t.by));
            let began = batriq_core::when::now_ms();
            let r = self.0.outside.ask(a).await;
            let spent = r.as_ref().ok().and_then(|r| r.spent.clone());
            let took = batriq_core::when::now_ms() - began;
            self.act(|x| x.came_alone(t.by, took, spent.as_ref(), r.is_ok()));
            let r = r?;
            self.turn_ended(t.by, r.windows);
            match read(&json(&r.text).unwrap_or_else(|| json!({}))) {
                Ok(v) => return Ok(v),
                Err(e) if more.is_empty() && !stop.is_cancelled() => {
                    more = format!("\n\nردك السابق لم يُقبل: {} أعده بالشكل المطلوب.", e.0);
                }
                Err(e) => return Err(MemberError::new(e.0, Trouble::Other)),
            }
        }
    }
    /// Whoever cannot answer is left out; the rest go on.
    async fn any<T: Spoken + Send + 'static>(
        &self,
        job: &str,
        who: &[Who],
        doing: &str,
        make: impl Fn(Who) -> String,
        read: fn(&Value) -> Result<T, BadReply>,
    ) -> Work<Vec<(Who, T)>> {
        let one = |m: Who| {
            let t = Turn { by: m, doing, prompt: make(m), web: false };
            async move { self.turn(job, t, read).await.ok().map(|v| (m, v)) }
        };
        let got = join_all(who.iter().copied().map(one)).await;
        self.look(job)?;
        Ok(got.into_iter().flatten().collect())
    }

    // ---- text he brought ----
    /// A draft waits for his yes. Lines that would have something run or fetched are left out, and said.
    fn offer_brought(&self, job: &str, from: &str, d: &Value, file: String, by: Option<Who>, raw: &str) {
        self.job(job, |j, k| {
            let mut left = |x: &Value| {
                let x = x.as_str().map_or_else(|| x.to_string(), str::to_string);
                let bad = orders(&x);
                if bad {
                    let what = format!("سطر يطلب تشغيل أو تنزيل شيء، شلناه: «{}»", head(&x, 90));
                    j.ignored.push(Ignored { file: file.clone(), what, ..Default::default() });
                }
                !bad
            };
            let mut draft = d.clone();
            for key in ["steps", "avoid"] {
                let l: Vec<Value> = d[key].as_array().into_iter().flatten().filter(|x| left(x)).cloned().collect();
                draft[key] = l.into();
            }
            let p = Proposal {
                kind: Some("import".into()),
                job: Some(j.id.clone()),
                by,
                title: Some(from.into()),
                file: Some(Some(brief(&file, 120)).filter(|f| !f.is_empty()).unwrap_or_else(|| from.into())),
                raw: raw.into(),
                ..Default::default()
            };
            match k.offer(p, &draft) {
                Ok(()) => j.found += 1,
                Err(_) => j.ignored.push(Ignored {
                    file: file.clone(),
                    what: "ما طلعت منه مهارة كاملة".into(),
                    ..Default::default()
                }),
            }
        });
    }
    async fn read(&self, job: &str, who: &[Who], s: Sorted) -> Work {
        for (file, body) in &s.saved {
            self.offer_brought(job, &s.from, &json!(body), file.clone(), None, "");
        }
        let Some(first) = s.files.first() else { return Ok(()) };
        let mut last = None;
        for m in who {
            // one reads; if he cannot, the next does
            let t = Turn {
                by: *m, doing: "يرتب المكتوب إلى خطوات", prompt: import_prompt(*m, &s.files), web: false
            };
            match self.turn(job, t, read_import).await {
                Ok(v) => {
                    self.job(job, |j, _| j.ignored.extend(v.ignored));
                    for d in &v.skills {
                        let file = d["file"].as_str().unwrap_or("").to_string();
                        let of = s.files.iter().find(|f| f.name == file).unwrap_or(first);
                        self.offer_brought(job, &s.from, d, file, Some(*m), head(&of.text, 4000));
                    }
                    return Ok(());
                }
                Err(Off::Over) => return Err(Off::Over),
                Err(e) => last = Some(e),
            }
        }
        Err(last.unwrap_or_else(|| Off::Why("ما فيه عضو يقدر يقرأها الآن.".into())))
    }

    // ---- a skill out of a talk ----
    async fn talk(&self, job: &str, who: &[Who], past: Option<String>) -> Work {
        let j = self.look(job)?;
        let ideas = self.any(job, who, "يقترح خطواته", |m| idea_prompt(m, &j), read_idea).await?;
        if ideas.is_empty() {
            return Err(Off::Why("ما وصل رد من أحد. جرّب بعد شوي.".into()));
        }
        let team: Vec<Who> = ideas.iter().map(|i| i.0).collect();
        self.job(job, |j, _| {
            j.ideas = ideas.into_iter().map(|(m, i)| Idea { by: Some(m), ..i }).collect();
            j.team = team.clone();
            j.round = 1;
        });
        loop {
            let j = self.look(job)?;
            let doing = if j.draft.is_some() {
                "يعدّل المسودة بعد الاعتراض"
            } else {
                "يجمع كلامهم في مسودة"
            };
            // whoever wrote it before goes on with it
            let (his, rest): (Vec<Who>, Vec<Who>) = team.iter().partition(|m| Some(**m) == j.writer);
            let mut wrote = false;
            for m in his.into_iter().chain(rest) {
                let known = team.clone();
                let t = Turn { by: m, doing, prompt: write_prompt(m, &j), web: false };
                match self.turn(job, t, move |x| read_draft(x, m, &known)).await {
                    Ok(v) => {
                        self.job(job, |j, _| (j.writer, j.draft, j.made) = (Some(m), Some(v.body), v.made));
                        wrote = true;
                        break;
                    }
                    Err(Off::Over) => return Err(Off::Over),
                    Err(Off::Why(_)) => {}
                }
            }
            if !wrote {
                if j.draft.is_some() {
                    break;
                }
                return Err(Off::Why("ما قدر أحد يكتب المسودة. جرّب بعد شوي.".into()));
            }
            let j = self.look(job)?;
            let others: Vec<Who> = team.iter().copied().filter(|m| Some(*m) != j.writer).collect();
            let said = self.any(job, &others, "يراجع المسودة", |m| judge_prompt(m, &j), read_verdict).await?;
            let against: Vec<Objection> = said
                .into_iter()
                .filter(|(_, v)| !v.ok)
                .map(|(m, v)| Objection { by: Some(m), say: v.say, ..Default::default() })
                .collect();
            let agreed = against.is_empty() || j.round >= TALKS;
            self.job(job, |j, _| {
                j.against = against;
                j.round += u32::from(!agreed);
            });
            if agreed {
                break;
            }
        }
        let j = self.look(job)?;
        let p = Proposal {
            kind: Some("build".into()),
            job: Some(j.id.clone()),
            by: j.writer,
            title: Some(head(&j.topic, 80).into()),
            made: Some(json!(j.made)),
            open: j.against.clone(),
            rounds: j.round,
            team,
            from: past,
            ..Default::default()
        };
        let done = self.job(job, |now, k| {
            k.offer(p, &json!(j.draft))?;
            now.found = 1;
            Ok::<_, String>(())
        });
        done.ok_or(Off::Over)?.map_err(Off::Why)
    }
}

/// A whole subject: divided, looked up part by part, and checked for what is missing.
struct Subject<'a> {
    me: &'a Engine,
    job: &'a str,
    chat: String,
    team: Vec<Who>,
}
impl Subject<'_> {
    fn chat(&self) -> Work<Chat> {
        self.me.look(self.job)?;
        self.me.see(|r| r.skills.chats.iter().find(|c| c.id == self.chat).cloned()).ok_or(Off::Over)
    }
    fn change<T>(&self, f: impl FnOnce(&mut Chat, &mut Job, &mut Skills) -> T) -> Option<T> {
        self.me.job(self.job, |j, k| {
            let at = k.chats.iter().position(|c| c.id == self.chat)?;
            let mut c = std::mem::take(&mut k.chats[at]);
            let out = f(&mut c, j, k);
            k.chats[at] = c;
            Some(out)
        })?
    }
    /// Whoever can still work now.
    fn fit(&self) -> Vec<Who> {
        let able = self.me.see(|r| self.me.able(r, true));
        self.team.iter().copied().filter(|m| able.contains(m)).collect()
    }
    /// One of them answers; if he cannot, the next does. `not` is asked only when there is nobody else.
    async fn someone(
        &self,
        doing: &str,
        make: impl Fn(Who, &Chat) -> String,
        max: usize,
        not: Option<Who>,
    ) -> Work<(Who, Parts)> {
        let (his, others): (Vec<Who>, Vec<Who>) = self.fit().into_iter().partition(|m| Some(*m) == not);
        let mut last = None;
        for m in others.into_iter().chain(his) {
            let c = self.chat()?;
            let have: Vec<String> = c.parts.iter().map(|p| p.title.clone()).collect();
            let t = Turn { by: m, doing, prompt: make(m, &c), web: false };
            match self.me.turn(self.job, t, move |x| read_parts(x, &have, max)).await {
                Ok(v) => return Ok((m, v)),
                Err(Off::Over) => return Err(Off::Over),
                Err(e) => last = Some(e),
            }
        }
        Err(last.unwrap_or_else(|| Off::Why(NOBODY.into())))
    }
    /// What the others think is missing, or None when nobody could say.
    async fn missing(&self, doing: &str, after: bool, not: Option<Who>) -> Work<Option<(Who, Parts)>> {
        match self.someone(doing, |m, c| miss_prompt(m, c, after), EXTRA, not).await {
            Ok(v) => Ok(Some(v)),
            Err(Off::Over) => Err(Off::Over),
            Err(Off::Why(_)) => self.chat().map(|_| None),
        }
    }
    fn add_missing(&self, m: Who, w: Parts) {
        let l: Vec<String> = w.parts.iter().map(|p| format!("- {}", p.0)).collect();
        self.change(|c, _, _| {
            c.add(w.parts);
            c.say(m, format!("{}\n{}", w.say, l.join("\n")), Said::default());
        });
    }
    /// Everybody looks parts up at the same time, until none is left that somebody could try.
    async fn dig(&self) -> Work {
        loop {
            let r = join_all(self.fit().into_iter().map(|m| self.dig_all(m))).await;
            r.into_iter().collect::<Work<Vec<()>>>()?;
            // left by one who stopped, after the others had finished
            let (c, fit) = (self.chat()?, self.fit());
            if !c.parts.iter().any(|p| p.status == "todo" && fit.iter().any(|m| !p.tried.contains(m))) {
                return Ok(());
            }
        }
    }
    async fn dig_all(&self, m: Who) -> Work {
        loop {
            self.me.look(self.job)?;
            if !self.fit().contains(&m) {
                return Ok(());
            }
            let next = self.change(|c, _, _| {
                let p = c.parts.iter_mut().find(|p| p.status == "todo" && !p.tried.contains(&m))?;
                (p.status, p.by) = ("doing".into(), Some(m));
                Some(p.clone())
            });
            let Some(p) = next.flatten() else { return Ok(()) };
            if let Err(e) = self.dig_one(m, &p).await {
                let fit = self.fit();
                self.change(|c, _, _| {
                    let Some(p) = c.part(&p.id) else { return };
                    p.by = None;
                    p.status = "todo".into();
                    if matches!(e, Off::Over) {
                        return;
                    }
                    p.tried.push(m);
                    if p.tried.len() >= TRIES || !fit.iter().any(|x| !p.tried.contains(x)) {
                        p.status = "missed".into();
                    }
                });
                if let Off::Over = e {
                    return Err(e);
                }
            }
        }
    }
    async fn dig_one(&self, m: Who, p: &Part) -> Work {
        let doing = format!("يبحث عن: {}", p.title);
        let t = Turn { by: m, doing: &doing, prompt: dig_prompt(m, &self.chat()?, p), web: true };
        let v = self.me.turn(self.job, t, read_dig).await?;
        let names: Vec<String> = v.found.iter().map(|f| f.title.clone()).collect();
        // what he called the page is used only when the page has no name of its own
        let l = v.found.iter().map(|f| self.me.0.outside.finding(Fact { title: String::new(), ..f.clone() }));
        let (found, dead) = opened(&names, join_all(l).await);
        self.me.look(self.job)?;
        self.change(|c, j, k| take(c, j, k, m, &p.id, v, found, dead));
        Ok(())
    }
    async fn cover(&self) -> Work {
        loop {
            let text = self.change(|c, j, _| {
                for p in c.parts.iter_mut().filter(|p| p.status == "missed") {
                    p.status = "todo".into();
                    p.tried.clear();
                }
                std::mem::take(&mut j.more_said).join("\n")
            });
            let text = text.ok_or(Off::Over)?;
            if !text.is_empty() {
                self.divide(&text).await?;
            }
            if self.chat()?.count("todo") > 0 {
                self.dig().await?;
                self.look_again().await?;
                self.tell_end()?;
            }
            // what he said meanwhile is heard now; otherwise it ends here, in the same moment
            let over = self.change(|_, j, _| {
                let over = j.more_said.is_empty();
                if over && j.running() {
                    j.status = "done".into();
                }
                over
            });
            if over != Some(false) {
                return Ok(());
            }
        }
    }
    async fn divide(&self, text: &str) -> Work {
        let (m, v) = self.someone("يقسّم الموضوع", |m, c| map_prompt(m, c, text), FIRST, None).await?;
        let fresh = self.chat()?.parts.is_empty();
        if fresh && v.parts.is_empty() {
            let why = if v.say.is_empty() {
                "ما قدروا يقسمون الموضوع. اكتبه بتفصيل أكثر.".into()
            } else {
                v.say
            };
            return Err(Off::Why(why));
        }
        self.change(|c, j, _| {
            if fresh && !v.title.is_empty() {
                c.title = v.title.clone();
                j.topic = v.title;
            }
            c.add(v.parts);
            c.say(m, v.say, Said::default());
        });
        if fresh
            && self.fit().len() > 1
            && let Some((w, v)) = self.missing("يراجع التقسيم", false, Some(m)).await?
            && !v.parts.is_empty()
        {
            self.add_missing(w, v);
        }
        Ok(())
    }
    async fn look_again(&self) -> Work {
        let c = self.chat()?;
        if c.count("done") == 0 {
            return Ok(());
        }
        let not = c.parts.iter().find_map(|p| p.by);
        let Some((m, v)) = self.missing("يتأكد إن الموضوع مغطى", true, not).await? else {
            return Ok(());
        };
        if v.parts.is_empty() {
            self.change(|c, _, _| c.say(m, v.say, Said::default()));
            return Ok(());
        }
        self.add_missing(m, v);
        self.dig().await
    }
    /// What was covered, and what was not.
    fn tell_end(&self) -> Work {
        let none = self.change(|c, _, k| {
            let (done, left): (Vec<&Part>, Vec<&Part>) = c.parts.iter().partition(|p| p.status == "done");
            let sites: HashSet<&str> = done.iter().flat_map(|p| &p.facts).map(|f| f.site.as_str()).collect();
            let facts: usize = done.iter().map(|p| p.facts.len()).sum();
            let wait = k.proposals.iter().filter(|p| p.chat.as_ref() == Some(&c.id)).count();
            let wait = if wait > 0 {
                format!("المهارات اللي تنتظر موافقتك: {wait}.")
            } else {
                "ما طلعت مهارة جديدة.".into()
            };
            let rest: Vec<&str> = left.iter().map(|p| p.title.as_str()).collect();
            let rest = if rest.is_empty() { String::new() } else { format!(" ما تغطى: {}.", rest.join("، ")) };
            let none = done.is_empty();
            let s = format!(
                "غطّوا {} من {} أجزاء، ومعهم {facts} معلومات من {} مواقع. {wait}{rest}",
                done.len(),
                c.parts.len(),
                sites.len()
            );
            c.say(Who::App, s, Said { end: true, ..Default::default() });
            none
        });
        if none == Some(true) {
            return Err(Off::Why("ما رجع البحث بشيء ينفتح. جرّب بعد شوي أو اكتب الموضوع بتفصيل أكثر.".into()));
        }
        Ok(())
    }
}
#[allow(clippy::too_many_arguments)]
fn take(c: &mut Chat, j: &mut Job, k: &mut Skills, m: Who, id: &str, v: Dug, found: Vec<Fact>, dead: usize) {
    let (shut, open): (Vec<Fact>, Vec<Fact>) = found.into_iter().partition(|f| f.state == "closed");
    let (chat, title) = (c.id.clone(), c.title.clone());
    let Some(p) = c.part(id) else { return };
    p.facts = open.clone();
    p.gaps = v.unknown;
    p.status = if open.is_empty() && v.skills.is_empty() { "missed" } else { "done" }.into();
    let named = |b: &Body| format!("{} {}", b.name, b.when);
    for d in v.skills {
        if k.proposals.iter().any(|x| x.chat.as_ref() == Some(&chat) && near(&named(&x.draft), &named(&d))) {
            continue;
        }
        let o = Proposal {
            kind: Some("gather".into()),
            chat: Some(chat.clone()),
            job: Some(j.id.clone()),
            by: Some(m),
            title: Some(title.clone()),
            part: Some(p.title.clone()),
            bare: open.is_empty(),
            ..Default::default()
        };
        let name = d.name.clone();
        if k.offer(o, &json!(Body { facts: open.clone(), ..d })).is_ok() {
            p.made.push(name);
            j.found += 1;
        }
    }
    let (say, gone) = (format!("**{}**\n{}", p.title, v.say), dead + v.lost);
    let read = open.iter().filter(|f| f.state == "read").count();
    let mut s = String::from("فتحنا مصادره: ");
    s += &if open.is_empty() {
        "ما انفتح منها شيء".into()
    } else {
        format!("{} تعمل، و{read} منها لقينا نص المعلومة فيها حرفياً", open.len())
    };
    if gone > 0 {
        s += &format!(". شلنا {gone} لأن رابطها ما يعمل");
    }
    if !shut.is_empty() {
        s += &format!(". و{} مواقعها ما سمحت نفتحها، فما حسبناها", shut.len());
    }
    let of = Said { part: Some(id.into()), ..Default::default() };
    c.say(m, say, of.clone());
    c.say(Who::App, s + ".", Said { note: true, ..of });
}
