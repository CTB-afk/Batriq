//! What he added to the app, at work: which tool a member may use now, what he is asked first, what an add-on gets when it asks for something,
//! and the ways to begin. Every check is here, at the moment the thing is about to happen, whatever was allowed before.
use crate::rights::{For, May};
use crate::turns::Flow;
use crate::*;
use batriq_core::context::locked_by;
use batriq_core::errors::need;
use batriq_core::hub::{
    self, Call, Halt, Need, Pack, READY, Release, Sort, Source, TURNS, Template, ToolDef, Two, Used, asks_for_tools,
    calls_in, number, read_pack, tidy_template, told, without_calls,
};
use batriq_core::keep::hex;
use batriq_core::mind::kept_from;
use batriq_core::model::{Grant, Made, Op, Rule, Wish};
use batriq_core::project::{inside, read_text, safe_name, safe_path};
use batriq_core::secrets;
use batriq_core::staff::{Crew, Staff};
use batriq_core::text::brief;
use batriq_system::connect::on_path;

/// So many versions of one add-on stay, and so many added things there may be.
const VERSIONS: usize = 8;
const MOST: usize = 60;
const READS: u64 = 2_000_000;
const WRITES: usize = 1_000_000;
const NOT_HERE: &str = "هذه الأداة لم تعد موجودة.";
const ALONE: &str = "المشروع مسلّم للفريق وما فيه أحد يأذن الآن.";
const NO: &str = "صاحب المشروع رفض استخدامها.";
/// What an add-on finds where its file was changed after it was taken.
pub const CHANGED: &str = "ملف الإضافة تغيّر بعد تركيبها، فأوقفناها. ركّبها من جديد إذا تثق فيها.";

/// One tool to be used now.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// Which of the calls in the reply.
    pub n: usize,
    pub source: String,
    pub tool: String,
    pub args: Value,
}
/// A reply that asks for tools, until all of them have answered.
#[derive(Debug, Clone, Default)]
pub struct Waiting {
    text: String,
    calls: Vec<Call>,
    got: Vec<Option<Result<String, String>>>,
    /// He said yes to this one, now.
    once: Vec<usize>,
    running: bool,
    stop: bool,
}
pub enum Can {
    Yes,
    Ask,
    No(String),
}
/// What the runtime does for an add-on that asked for something.
#[derive(Debug, Clone, PartialEq)]
pub enum Hand {
    Now(Value),
    Fetch(String),
}
/// What he chose to put in one file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picks {
    pub skills: Vec<String>,
    pub staff: Vec<String>,
    pub crews: Vec<String>,
    pub templates: Vec<String>,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Brought {
    pub skills: usize,
    pub staff: usize,
    pub crews: usize,
    pub templates: usize,
}
fn asks(k: Kind) -> bool {
    matches!(k, Kind::Chat | Kind::Opinion | Kind::Work | Kind::Check)
}
fn at(source: &str, tool: &str) -> String {
    format!("{source}/{tool}")
}
fn halt_words(h: &Halt) -> String {
    match h {
        Halt::Gone => NOT_HERE.into(),
        Halt::Off => "عطّلها صاحب المشروع.".into(),
        Halt::Never => "منعها صاحب المشروع.".into(),
        Halt::Taken(Need::Read) => "ما عندها إذن تقرأ ملفات المشروع.".into(),
        Halt::Taken(Need::Write) => "ما عندها إذن تكتب في المشروع.".into(),
        Halt::Taken(Need::Web) => "ما عندها إذن الإنترنت.".into(),
    }
}

impl Rooms {
    pub fn hub(&self) -> &[Source] {
        &self.set.hub
    }
    /// His own first, then those that come with the app.
    pub fn templates(&self) -> Vec<Template> {
        self.set.templates.iter().cloned().chain(hub::templates()).collect()
    }
    pub fn source(&self, id: &str) -> Option<&Source> {
        self.set.hub.iter().find(|s| s.id == id)
    }
    fn at_source<T>(&mut self, id: &str, f: impl FnOnce(&mut Source) -> Told<T>) -> Told<T> {
        let s = self.set.hub.iter_mut().find(|s| s.id == id).ok_or_else(|| UserError::new(NOT_HERE))?;
        let r = f(s)?;
        self.keep_settings();
        self.tools_everywhere();
        self.settle();
        Ok(r)
    }
    fn pack_file(&self, id: &str, version: &str) -> PathBuf {
        self.root.join("addons").join(id).join(format!("{version}.json"))
    }

    // ---- adding ----
    /// Reads a file that somebody else made, and takes nothing yet. Gives how many lines were taken out of its words.
    pub fn look_at_pack(text: &str) -> Told<(Pack, usize, String)> {
        let mut p = read_pack(text)?;
        let n = hub::cleanse(&mut p);
        Ok((p, n, hex(text.as_bytes())))
    }
    /// Takes an add-on in, with what he gives it and nothing else. The version that was there stays, to go back to.
    pub fn add_addon(&mut self, text: &str, given: &[Need], from: &str) -> Told<String> {
        let (p, _, sum) = Self::look_at_pack(text)?;
        need(!p.tools.is_empty(), "هذا الملف ما فيه أدوات.")?;
        let old = self.source(&p.id).cloned();
        need(old.as_ref().is_none_or(|s| s.sort == Sort::Addon), "عندك أداة ثانية بنفس المعرّف.")?;
        need(!READY.contains(&p.id.as_str()), "هذا المعرّف محجوز لموصل في بطريق.")?;
        need(old.is_some() || self.set.hub.len() < MOST, "عندك أدوات كثيرة. أزل منها أولاً.")?;
        let mut releases = old.as_ref().map_or(vec![], |s| s.releases.clone());
        if let Some(r) = releases.iter().find(|r| r.version == p.version) {
            need(r.sum == sum, "عندك نفس الإصدار بمحتوى مختلف. اطلب من صاحبها رقماً جديداً.")?;
        }
        let to = self.pack_file(&p.id, &p.version);
        write(&to, text.as_bytes()).map_err(|e| e.told())?;
        releases.retain(|r| r.version != p.version);
        releases.push(Release {
            version: p.version.clone(),
            sum: sum.clone(),
            at: now(),
            needs: p.needs.clone(),
            ..Default::default()
        });
        releases.sort_by_key(|r| number(&r.version));
        while releases.len() > VERSIONS {
            let gone = releases.remove(0);
            let _ = std::fs::remove_file(self.pack_file(&p.id, &gone.version));
        }
        let taken = p.needs.iter().copied().filter(|n| !given.contains(n)).collect();
        let s = Source {
            on: old.as_ref().is_none_or(|s| s.on),
            from: brief(from, 120),
            releases,
            at: old.as_ref().map_or_else(now, |s| s.at.clone()),
            ..Default::default()
        };
        let s = Self::as_in(s, p, sum, taken, old.as_ref().map_or(&[], |o| &o.tools));
        let id = s.id.clone();
        self.put_source(s);
        Ok(id)
    }
    /// The words and tools of one version. What he said of a tool stays with its name.
    fn as_in(s: Source, p: Pack, sum: String, taken: Vec<Need>, old: &[ToolDef]) -> Source {
        let rule = |n: &str| old.iter().find(|t| t.name == n).and_then(|t| t.rule);
        let tools = p.tools.into_iter().map(|t| ToolDef { rule: rule(&t.name), ..t }).collect();
        Source {
            id: p.id,
            sort: Sort::Addon,
            name: p.name,
            about: p.about,
            author: p.author,
            license: p.license,
            home: p.home,
            version: p.version,
            sdk: p.batriq,
            sum,
            needs: p.needs,
            taken,
            hosts: p.hosts,
            tools,
            lost: String::new(),
            ..s
        }
    }
    fn put_source(&mut self, s: Source) {
        match self.set.hub.iter_mut().find(|x| x.id == s.id) {
            Some(x) => *x = s,
            None => self.set.hub.push(s),
        }
        self.keep_settings();
        self.tools_everywhere();
        self.settle();
    }
    /// Another version he had. What it may do stays as he left it, and what it asks for besides is not given.
    pub fn use_release(&mut self, id: &str, version: &str) -> Told<()> {
        let s = self.source(id).cloned().ok_or_else(|| UserError::new(NOT_HERE))?;
        let r =
            s.releases.iter().find(|r| r.version == version).ok_or_else(|| UserError::new("هذا الإصدار غير موجود."))?;
        let text = std::fs::read_to_string(self.pack_file(id, version)).ok().filter(|t| hex(t.as_bytes()) == r.sum);
        let text = text.ok_or_else(|| UserError::new("ملف هذا الإصدار ضاع أو تغيّر، فما نقدر نرجع له."))?;
        let (p, _, sum) = Self::look_at_pack(&text)?;
        let taken = p.needs.iter().copied().filter(|n| !s.given(*n)).collect();
        let tools = s.tools.clone();
        self.put_source(Self::as_in(s, p, sum, taken, &tools));
        Ok(())
    }
    /// The program of an add-on, only if it is still the one he looked at.
    pub fn code_of(&mut self, id: &str) -> Told<(String, String)> {
        let s = self.source(id).filter(|s| s.sort == Sort::Addon).ok_or_else(|| UserError::new(NOT_HERE))?;
        let (sum, sdk) = (s.sum.clone(), s.sdk.clone());
        let text = std::fs::read_to_string(self.pack_file(id, &s.version)).ok().filter(|t| hex(t.as_bytes()) == sum);
        match text.and_then(|t| read_pack(&t).ok()) {
            Some(p) => Ok((p.code, sdk)),
            None => {
                self.source_said(id, Err(CHANGED.into()));
                Err(UserError::new(CHANGED))
            }
        }
    }
    pub fn add_ready(&mut self, id: &str) -> Told<()> {
        let s = hub::ready(id).ok_or_else(|| UserError::new(NOT_HERE))?;
        if let Some(old) = self.source(id) {
            need(old.on, "هذا الموصل عندك ومعطّل. شغّله من صفحته.")?;
            return Ok(());
        }
        if let Some(p) = s.cmd.first() {
            need(on_path(p).is_some(), &format!("برنامج {p} غير مثبت على جهازك."))?;
        }
        need(id != "figma", "هذا الموصل يحتاج مفتاحاً تسويه أنت في الخدمة.")?;
        self.put_source(Source { at: now(), ..s });
        Ok(())
    }
    /// One that goes to its service at `url` by a key of his. The key itself is not here.
    pub fn add_keyed(&mut self, id: &str, url: &str) -> Told<()> {
        let s = hub::ready(id).filter(|_| matches!(id, "figma" | "gitlab")).ok_or_else(|| UserError::new(NOT_HERE))?;
        let old = self.source(id).cloned().unwrap_or_default();
        let rule = |t: &ToolDef| old.tool(&t.name).and_then(|o| o.rule);
        let tools = s.tools.iter().map(|t| ToolDef { rule: rule(t), ..t.clone() }).collect();
        let (url, keys) = (url.to_string(), vec![hub::KEY.to_string()]);
        self.put_source(Source { at: now(), cmd: vec![], url, keys, tools, ..s });
        Ok(())
    }
    /// A server he connected, with the tools it said it has. Whatever he allowed one of them stays.
    pub fn keep_server(&mut self, mut s: Source) -> Told<String> {
        s.name = Two { ar: brief(&s.name.ar, 60), en: brief(&s.name.en, 60), ..Default::default() };
        need(!s.name.is_empty(), "اكتب اسم الخادم.")?;
        need(s.cmd.is_empty() != s.url.is_empty(), "اكتب أمر الخادم أو عنوانه.")?;
        need(!s.tools.is_empty(), "الخادم ما عنده أدوات.")?;
        need(s.id.is_empty() || self.source(&s.id).is_some_and(|x| x.sort == Sort::Server), NOT_HERE)?;
        if s.id.is_empty() {
            need(self.set.hub.len() < MOST, "عندك أدوات كثيرة. أزل منها أولاً.")?;
            // a short name that a member can write
            let base: String = s.name.en.to_lowercase().chars().filter(char::is_ascii_alphanumeric).take(20).collect();
            let base = if base.len() < 2 { "mcp".to_string() } else { base };
            let free = |x: &String| self.source(x).is_none() && !READY.contains(&x.as_str());
            s.id = std::iter::once(base.clone())
                .chain((2..).map(|n| format!("{base}-{n}")))
                .find(free)
                .unwrap_or_default();
            (s.at, s.on) = (now(), true);
        } else if let Some(old) = self.source(&s.id) {
            (s.at, s.on) = (old.at.clone(), old.on);
            for t in &mut s.tools {
                t.rule = old.tool(&t.name).and_then(|o| o.rule);
            }
        }
        (s.sort, s.lost) = (Sort::Server, String::new());
        let id = s.id.clone();
        self.put_source(s);
        Ok(id)
    }
    /// Whether it could be reached, and the tools it has now. A new one comes without any leave.
    pub fn source_said(&mut self, id: &str, r: Result<Vec<ToolDef>, String>) {
        let _ = self.at_source(id, |s| {
            match r {
                Ok(l) => {
                    s.lost.clear();
                    if s.sort == Sort::Server && !l.is_empty() {
                        s.tools = l
                            .into_iter()
                            .map(|t| ToolDef { rule: s.tool(&t.name).and_then(|o| o.rule), ..t })
                            .collect();
                    }
                }
                Err(e) => s.lost = brief(&e, 300),
            }
            Ok(())
        });
    }
    pub fn set_source(&mut self, id: &str, on: bool) -> Told<()> {
        self.at_source(id, |s| {
            s.on = on;
            Ok(())
        })
    }
    /// Gives an add-on something it asked for, or takes it back at once.
    pub fn set_need(&mut self, id: &str, n: Need, on: bool) -> Told<()> {
        self.at_source(id, |s| {
            need(s.needs.contains(&n), "الإضافة ما طلبت هذا الإذن.")?;
            s.taken.retain(|x| *x != n);
            if !on {
                s.taken.push(n);
            }
            Ok(())
        })
    }
    pub fn set_tool(&mut self, id: &str, tool: &str, rule: Rule) -> Told<()> {
        self.at_source(id, |s| {
            let t = s.tools.iter_mut().find(|t| t.name == tool).ok_or_else(|| UserError::new(NOT_HERE))?;
            t.rule = Some(rule);
            Ok(())
        })
    }
    /// All of it goes, with every version it had.
    pub fn drop_source(&mut self, id: &str) {
        let Some(at) = self.set.hub.iter().position(|s| s.id == id) else { return };
        let s = self.set.hub.remove(at);
        if s.sort == Sort::Addon {
            let _ = std::fs::remove_dir_all(self.root.join("addons").join(&s.id));
        }
        for r in self.ids() {
            self.with(&r, |me, room| {
                if room.no_tools.iter().any(|x| x == id) {
                    room.no_tools.retain(|x| x != id);
                    me.save(room);
                }
            });
        }
        self.keep_settings();
        self.tools_everywhere();
        self.settle();
    }
    /// Is it used in this project?
    pub fn set_tools_here(&mut self, id: &str, source: &str, on: bool) -> Told<()> {
        self.go(id, |s, room| {
            need(s.source(source).is_some(), NOT_HERE)?;
            room.no_tools.retain(|x| x != source);
            if !on {
                room.no_tools.push(source.into());
            }
            s.deed(room, Some(Who::User), "rule", "tools-here", source, None, Some(on));
            s.tools_again(room);
            s.save(room);
            Ok(())
        })
    }

    // ---- may he? ----
    pub(crate) fn may_tool(&self, room: &Room, who: Who, source: &str, tool: &str, f: For) -> Can {
        let no = |s: &str| Can::No(s.into());
        let Some(s) = self.source(source).filter(|_| !room.no_tools.iter().any(|x| x == source)) else {
            return no("هذه الأداة ليست في هذا المشروع.");
        };
        if let Some(h) = s.halted(tool) {
            return Can::No(halt_words(&h));
        }
        let Some(t) = s.tool(tool) else { return no(NOT_HERE) };
        let leaves = s.leaves() && (s.sort != Sort::Addon || t.needs.contains(&Need::Web));
        if leaves && (self.set.local || room.reach == batriq_core::link::Reach::Here) {
            return no("كل شيء يبقى على جهازه الآن، وهذه الأداة قد تتصل بالخارج.");
        }
        // what the project does not allow him, no tool does for him
        let far = leaves && s.sort == Sort::Ready;
        for op in t.needs.iter().filter_map(|n| n.op()).chain(far.then_some(Op::Web)) {
            if self.may(room, who, op, f) != May::Yes {
                return no(if op == Op::Write {
                    "العضو ما عنده إذن الكتابة في هذا المشروع."
                } else {
                    "العضو ما عنده إذن الإنترنت في هذا المشروع."
                });
            }
        }
        let own = self.rule_of(room, who, Op::Tools);
        if own == Rule::Never || self.bound(room, Op::Tools, f) {
            return no("صاحب المشروع منع الأدوات هنا.");
        }
        let name = at(source, tool);
        let said = |l: &[Grant]| {
            l.iter().any(|g| g.tool == name && g.member == Some(who) && g.task.as_deref() == f.task && f.task.is_some())
        };
        if said(&room.rights.refused) {
            return no(NO);
        }
        match t.rule {
            Some(Rule::Allow) if own == Rule::Allow => Can::Yes,
            _ if said(&room.rights.grants) => Can::Yes,
            _ => Can::Ask,
        }
    }
    /// What he is told he may ask for in this turn.
    pub(crate) fn tools_told(&self, room: &Room, q: &Turn, who: Who) -> String {
        if !asks(q.kind) || self.set.hub.is_empty() {
            return String::new();
        }
        let f = For { task: q.task.as_deref(), goal: q.goal.as_deref() };
        let mut l = vec![];
        for s in &self.set.hub {
            for t in &s.tools {
                // where nobody is there to say yes, only what he allowed beforehand is offered
                let can = self.may_tool(room, who, &s.id, &t.name, f);
                if matches!(can, Can::Yes) || (matches!(can, Can::Ask) && !room.auto) {
                    l.push((s, t));
                }
            }
        }
        told(&l)
    }

    // ---- a reply that asks for them ----
    /// `Ok(Ok)`: the reply, without any such words. `Ok(Err)`: it waits.
    pub(crate) fn tools_in_reply(
        &mut self,
        room: &mut Room,
        q: &Turn,
        from: Way,
        text: String,
    ) -> Act<Result<String, Flow>> {
        if !asks(q.kind) || !asks_for_tools(&text) {
            return Ok(Ok(text));
        }
        if q.tools >= TURNS {
            let rest = without_calls(&text);
            return if rest.is_empty() {
                Err(Bad::Reply("طلب أدوات أكثر من المسموح ولم يكتب رده".into()))
            } else {
                Ok(Ok(rest))
            };
        }
        let who = q.member.unwrap_or(Who::App);
        let f = For { task: q.task.as_deref(), goal: q.goal.as_deref() };
        let calls = calls_in(&text);
        let mut got = vec![];
        for (n, c) in calls.iter().enumerate() {
            let name = at(&c.source, &c.tool);
            got.push(match (&c.bad, self.may_tool(room, who, &c.source, &c.tool, f)) {
                (Some(e), _) => Some(Err(e.clone())),
                (_, Can::No(why)) => Some(Err(why)),
                (_, Can::Yes) => None,
                (_, Can::Ask) if room.auto => Some(Err(ALONE.into())),
                (_, Can::Ask) => {
                    let title = q
                        .task
                        .as_ref()
                        .and_then(|t| room.tasks.iter().find(|x| x.id == *t))
                        .map_or(String::new(), |t| brief(&t.text, 80));
                    self.deed(room, Some(who), "ask", "tools", &name, q.task.as_deref(), None);
                    let note = brief(&secrets::hide(&c.args.to_string()).0, 600);
                    let file = n.to_string(); // which of the calls
                    room.rights.asks.push(Wish {
                        id: fresh(),
                        op: Some(Op::Tools),
                        member: Some(who),
                        task: q.task.clone(),
                        goal: q.goal.clone(),
                        title,
                        file,
                        at: now(),
                        tool: name,
                        note,
                        turn: q.id.clone(),
                        ..Default::default()
                    });
                    None
                }
            });
        }
        let w = Waiting { text: text.clone(), calls, got, ..Default::default() };
        self.pending.insert(
            q.id.clone(),
            Pending { room: room.id.clone(), q: q.clone(), from, raw: text, stage: Stage::Tools(Box::new(w)) },
        );
        self.begin_tools(room, &q.id);
        self.save(room);
        Ok(Err(Flow::Waits))
    }
    fn waiting_mut(&mut self, turn: &str) -> Option<&mut Waiting> {
        match &mut self.pending.get_mut(turn)?.stage {
            Stage::Tools(w) => Some(w),
            _ => None,
        }
    }
    /// Once he has answered everything, what is allowed is used. It is looked at again now, not as it was when they asked.
    fn begin_tools(&mut self, room: &Room, turn: &str) {
        if room.rights.asks.iter().any(|w| w.turn == turn) {
            return;
        }
        let Some(p) = self.pending.get(turn) else { return };
        let Stage::Tools(w) = &p.stage else { return };
        if w.running {
            return;
        }
        let (who, f) = (p.q.member.unwrap_or(Who::App), For { task: p.q.task.as_deref(), goal: p.q.goal.as_deref() });
        let (mut calls, mut refused) = (vec![], vec![]);
        for (n, c) in w.calls.iter().enumerate().filter(|(n, _)| w.got[*n].is_none()) {
            match self.may_tool(room, who, &c.source, &c.tool, f) {
                Can::No(why) => refused.push((n, why)),
                Can::Ask if !w.once.contains(&n) => refused.push((n, if room.auto { ALONE } else { NO }.into())),
                _ => calls.push(Run { n, source: c.source.clone(), tool: c.tool.clone(), args: c.args.clone() }),
            }
        }
        let Some(w) = self.waiting_mut(turn) else { return };
        w.running = true;
        for (n, why) in refused {
            w.got[n] = Some(Err(why));
        }
        self.out.push(Do::Tools { turn: turn.into(), room: room.id.clone(), calls });
    }
    /// His answer to one of them.
    pub(crate) fn answer_tool(&mut self, room: &mut Room, w: Wish, yes: bool, whole: bool) {
        self.deed(
            room,
            Some(Who::User),
            if yes { "yes" } else { "no" },
            "tools",
            &format!("{} {}", w.member.map_or("", Who::id), w.tool),
            w.task.as_deref(),
            None,
        );
        let mut l = vec![w.clone()];
        if whole && w.task.is_some() {
            let same = |x: &Wish| x.tool == w.tool && x.member == w.member && x.task == w.task;
            l.extend(room.rights.asks.iter().filter(|x| same(x)).cloned());
            room.rights.asks.retain(|x| !same(x));
            let g = Grant {
                id: fresh(),
                op: Some(Op::Tools),
                member: w.member,
                task: w.task.clone(),
                at: now(),
                tool: w.tool.clone(),
                ..Default::default()
            };
            if yes { room.rights.grants.push(g) } else { room.rights.refused.push(g) }
        }
        for w in l {
            let n: usize = w.file.parse().unwrap_or(0);
            if let Some(x) = self.waiting_mut(&w.turn) {
                if yes {
                    x.once.push(n);
                } else if let Some(got) = x.got.get_mut(n) {
                    *got = Some(Err(NO.into()));
                }
            }
            self.begin_tools(room, &w.turn);
        }
    }
    /// A rule changed: what is asked for still has to be, and what may not be any more is refused at once.
    pub(crate) fn tools_again(&mut self, room: &mut Room) {
        let asks = std::mem::take(&mut room.rights.asks);
        let (tools, rest): (Vec<Wish>, Vec<Wish>) = asks.into_iter().partition(|w| !w.tool.is_empty());
        room.rights.asks = rest;
        let mut turns = vec![];
        for w in tools {
            let (source, tool) = w.tool.split_once('/').unwrap_or_default();
            let f = For { task: w.task.as_deref(), goal: w.goal.as_deref() };
            if !room.auto && matches!(self.may_tool(room, w.member.unwrap_or(Who::App), source, tool, f), Can::Ask) {
                room.rights.asks.push(w);
            } else {
                turns.push(w.turn);
            }
        }
        for t in unique(turns) {
            self.begin_tools(room, &t);
        }
    }
    fn tools_everywhere(&mut self) {
        for id in self.ids() {
            self.with(&id, |s, room| {
                if room.rights.asks.iter().any(|w| !w.tool.is_empty()) {
                    s.tools_again(room);
                    s.save(room);
                }
            });
        }
    }
    /// The turn is stopped, also while it waits for his yes and nothing runs that could be stopped.
    pub(crate) fn leave_tools(&mut self, turn: &str) {
        let Some(w) = self.waiting_mut(turn) else { return };
        w.stop = true;
        if !w.running {
            w.running = true;
            let room = self.pending[turn].room.clone();
            self.out.push(Do::Tools { turn: turn.into(), room, calls: vec![] });
        }
    }
    /// The tools answered, each by its place in the reply. He is asked again, with what they gave.
    pub fn tooled(&mut self, turn: &str, l: Vec<(usize, Result<String, String>)>) {
        let Some(p) = self.pending.remove(turn) else { return };
        let Pending { q: asked, from, stage: Stage::Tools(mut w), .. } = p else { return };
        self.at_turn(turn, |s, room, q| {
            room.rights.asks.retain(|x| x.turn != asked.id);
            if q.dropped {
                s.over(room, &q.id);
                return s.conclude(room, &q);
            }
            if w.stop {
                let e = Fail::new("أوقفته أنت.", Trouble::Stopped);
                return match from {
                    Way::Program => s.lost(room, &q, e),
                    _ => {
                        s.out.push(Do::Settled { turn: q.id.clone(), result: Err(UserError::new(e.text)) });
                        s.save(room);
                    }
                };
            }
            for (n, r) in l {
                w.got[n] = Some(r);
            }
            let l: Vec<(Call, Result<String, String>)> = w
                .calls
                .into_iter()
                .zip(w.got)
                .map(|(c, r)| (c, r.unwrap_or_else(|| Err("ما وصلت نتيجتها.".into()))))
                .collect();
            let mut next = q.clone();
            next.tools += 1;
            for (c, r) in &l {
                let name = s.source(&c.source).map_or_else(|| Two::new(&c.source, &c.source), |x| x.name.clone());
                let note = brief(
                    &secrets::hide(match r {
                        Ok(s) | Err(s) => s,
                    })
                    .0,
                    160,
                );
                s.deed(room, q.member, "tool", &at(&c.source, &c.tool), &note, q.task.as_deref(), Some(r.is_ok()));
                next.used.push(Used {
                    source: c.source.clone(),
                    name,
                    tool: c.tool.clone(),
                    ok: r.is_ok(),
                    note,
                    ..Default::default()
                });
            }
            let before = without_calls(&w.text);
            if !before.is_empty() {
                next.prompt += &format!("\n\nردك قبل طلب الأدوات:\n{before}");
            }
            next.prompt += &hub::results(&l, next.tools >= TURNS);
            s.without_kept(room, &mut next);
            s.without_secrets(room, &mut next);
            s.hit = s.full(room, next.via.as_deref().map(|id| (id, next.prompt.as_str())));
            if let Some(f) = &s.hit {
                let e = Fail::new(f.why.clone(), Trouble::Other);
                return s.lost(room, &q, e);
            }
            if from != Way::Program {
                // the website is given it as a new letter
                (next.id, next.found, next.wrong, next.resent) = (fresh(), None, None, false);
            }
            let slot = room.turn.iter_mut().chain(&mut room.side).chain(&mut room.waiting).find(|x| x.id == q.id);
            if let Some(slot) = slot {
                *slot = next.clone();
            }
            s.sent(&room.id, &next, 0);
            s.save(room);
            if from == Way::Program {
                s.run(room, &next);
            } else {
                s.running.remove(&q.id);
                s.out.push(Do::Settled { turn: q.id.clone(), result: Ok(()) });
                s.next(room);
            }
        });
    }

    // ---- what an add-on asks for while it runs ----
    /// One thing, looked at now. The error goes to the add-on as it is.
    pub fn for_tool(
        &mut self,
        room: &str,
        turn: &str,
        source: &str,
        tool: &str,
        what: &str,
        a: &Value,
    ) -> Result<Hand, String> {
        let who = self.pending.get(turn).map(|p| (p.q.member.unwrap_or(Who::App), p.q.task.clone(), p.q.goal.clone()));
        let Some((who, task, goal)) = who else { return Err("انتهى الدور الذي طلبها.".into()) };
        let r = self.go(room, |s, room| {
            let f = For { task: task.as_deref(), goal: goal.as_deref() };
            if let Can::No(why) = s.may_tool(room, who, source, tool, f) {
                return Err(UserError::new(why).into());
            }
            let x = s.source(source).cloned().unwrap_or_default();
            let needs = |n: Need| {
                need(x.given(n) && x.tool(tool).is_some_and(|t| t.needs.contains(&n)), &halt_words(&Halt::Taken(n)))
            };
            let root = s.base(room)?;
            let blind = s.withheld(room);
            let file = |k: &str| -> Told<String> {
                let f = a[k].as_str().unwrap_or("").replace('\\', "/");
                let f = f.trim_start_matches("./").to_string();
                need(
                    !f.is_empty() && safe_path(&f).is_some() && inside(&root, &f).is_some(),
                    "المسار خارج المشروع أو غير صحيح.",
                )?;
                need(!kept_from(&blind, &f), "هذا الملف ممنوع عن الأعضاء.")?;
                Ok(f)
            };
            match what {
                "read" => {
                    if x.sort == Sort::Addon {
                        needs(Need::Read)?;
                    }
                    let f = file("path")?;
                    let t = read_text(&root, &f, READS)
                        .ok_or_else(|| UserError::new(format!("ما لقينا {f}، أو ما ينقرأ كنص.")))?;
                    Ok(Hand::Now(if s.set.hide { secrets::hide(&t).0 } else { t }.into()))
                }
                // where a connector of the app finds a file: it reads it by itself
                "path" => {
                    need(x.sort == Sort::Ready, NOT_HERE)?;
                    let f = file("path")?;
                    let at = inside(&root, &f)
                        .filter(|p| p.is_file())
                        .ok_or_else(|| UserError::new(format!("ما لقينا {f}.")))?;
                    Ok(Hand::Now(at.to_string_lossy().into()))
                }
                "root" => {
                    need(x.sort == Sort::Ready, NOT_HERE)?;
                    Ok(Hand::Now(root.to_string_lossy().into()))
                }
                "list" => {
                    needs(Need::Read)?;
                    Ok(Hand::Now(json!(s.listed(room, &root, 2000))))
                }
                "write" => {
                    needs(Need::Write)?;
                    let f = file("path")?;
                    let t = a["text"].as_str().unwrap_or("");
                    need(t.len() <= WRITES, "النص أكبر من المسموح.")?;
                    need(safe_name(&f).is_some(), "الإضافة تكتب ملفات نصية فقط.")?;
                    let t_of = room.tasks.iter().find(|t| Some(&t.id) == task.as_ref());
                    need(locked_by(&s.closed(room, t_of), &f).is_none(), "هذا الملف منع صاحب المشروع تغييره.")?;
                    let name = format!("{}: {f}", x.name.get(true));
                    s.point(room, "tool", &name, task.as_deref())?;
                    let kept = room.points.last().map(|p| s.files_at(room, &p.id)).unwrap_or_default();
                    let to = inside(&root, &f).ok_or_else(|| broke("no place"))?;
                    need(!to.exists() || kept.contains_key(&f), "الملف أكبر من أن نحفظ نسخته، فلم نغيّره.")?;
                    write(&to, t.as_bytes())?;
                    let draft = s.kept_copy(room, &to, &f)?;
                    room.made.push(Made {
                        backup: kept.get(&f).cloned(),
                        draft,
                        file: f.clone(),
                        by: Some(who),
                        title: name,
                        at: now(),
                        ..Default::default()
                    });
                    s.deed(room, Some(who), "file", &f, x.name.get(true), task.as_deref(), Some(true));
                    s.save(room);
                    Ok(Hand::Now(Value::Null))
                }
                "fetch" => {
                    needs(Need::Web)?;
                    let u = a["url"].as_str().unwrap_or("");
                    let host = u.strip_prefix("https://").map(|r| r.split(['/', '?', '#']).next().unwrap_or(""));
                    need(
                        host.is_some_and(|h| x.hosts.iter().any(|y| y == h)),
                        "هذا العنوان ليس من المواقع التي أعلنتها الإضافة.",
                    )?;
                    Ok(Hand::Fetch(u.into()))
                }
                _ => Err(UserError::new("طلب غير معروف في هذه النسخة.").into()),
            }
        });
        r.map_err(|e| e.text)
    }

    // ---- ways to begin ----
    pub fn template(&self, id: &str) -> Option<Template> {
        self.set
            .templates
            .iter()
            .find(|t| t.id == id)
            .cloned()
            .or_else(|| hub::templates().into_iter().find(|t| t.id == id))
    }
    pub fn keep_template(&mut self, t: Template) -> Told<String> {
        let mut t = tidy_template(t).ok_or_else(|| UserError::new("اكتب اسم القالب ونصه."))?;
        let mine = self.set.templates.iter().position(|x| x.id == t.id && !t.id.is_empty());
        t.at = now();
        let id = match mine {
            Some(i) => {
                let id = t.id.clone();
                self.set.templates[i] = t;
                id
            }
            None => {
                need(self.set.templates.len() < MOST, "عندك قوالب كثيرة. احذف منها أولاً.")?;
                t.id = fresh();
                let id = t.id.clone();
                self.set.templates.push(t);
                id
            }
        };
        self.keep_settings();
        self.settle();
        Ok(id)
    }
    pub fn drop_template(&mut self, id: &str) {
        self.set.templates.retain(|t| t.id != id);
        self.keep_settings();
        self.settle();
    }
    /// What he asked for in a project, as steps that can be asked for again in another. Not kept yet: he looks at it first.
    pub fn template_of(&self, id: &str) -> Option<Template> {
        let r = self.get(id)?;
        let steps: Vec<Two> =
            r.tasks.iter().filter(|t| t.from.is_none() && t.mode.is_empty()).map(|t| Two::new("", &t.text)).collect();
        let first = steps.first().cloned().unwrap_or_default();
        let one = steps.len() < 2;
        let steps = if one { vec![] } else { steps };
        Some(Template {
            kind: if one { "project" } else { "flow" }.into(),
            name: Two::new("", &r.title),
            text: if one { first } else { Two::default() },
            steps,
            ..Default::default()
        })
    }
    /// The steps wait in line in this project, each for the one before.
    pub fn use_flow(&mut self, id: &str, steps: &[String]) -> Told<usize> {
        let l: Vec<&String> = steps.iter().filter(|s| !s.trim().is_empty()).collect();
        need(!l.is_empty(), "ما فيه خطوات.")?;
        for s in &l {
            self.add_task(id, NewTask { text: s.trim().into(), ..Default::default() })?;
        }
        Ok(l.len())
    }

    // ---- one file out, one file in ----
    /// Only what he picked. No key, no talk and no name of a project is ever in it.
    pub fn pack_of(&self, l: &Picks, name: &str) -> Told<String> {
        let (skills, staff, crews) = (
            self.skills.skills.iter().filter(|s| l.skills.contains(&s.id)).filter_map(|s| s.now()).map(|v| {
                let b = v.body();
                json!({ "name": b.name, "when": b.when, "steps": b.steps, "avoid": b.avoid })
            }),
            self.set.staff.iter().filter(|s| l.staff.contains(&s.id)).map(|s| Staff { at: String::new(), ..s.clone() }),
            self.set.crews.iter().filter(|c| l.crews.contains(&c.id)).cloned(),
        );
        let mut p = Pack {
            batriq: format!("{}.{}", hub::SDK.0, hub::SDK.1),
            id: format!("mine-{}", &fresh()[..8]),
            version: "1.0.0".into(),
            name: Two::new(name, name),
            skills: skills.collect(),
            staff: staff.collect(),
            crews: crews.collect(),
            templates: l
                .templates
                .iter()
                .filter_map(|id| self.template(id))
                .map(|t| Template { at: String::new(), ..t })
                .collect(),
            ..Default::default()
        };
        // a team is nothing without its people
        for s in p.crews.iter().flat_map(|c| &c.staff) {
            if !p.staff.iter().any(|x| x.id == *s)
                && let Some(x) = self.one_of(s)
            {
                p.staff.push(Staff { at: String::new(), ..x.clone() });
            }
        }
        let text = serde_json::to_string_pretty(&p).map_err(|e| UserError::new(e.to_string()))?;
        need(
            secrets::find(&text).is_empty(),
            "فيه شيء يشبه كلمة سر أو مفتاح في اللي اخترته، فما كتبنا الملف. عدّله أولاً.",
        )?;
        read_pack(&text).map_err(|_| UserError::new("اختر شيئاً واحداً على الأقل."))?;
        Ok(text)
    }
    /// Takes in the skills, specialists, teams and templates of a file, after he has looked at them. What cannot be taken is left, and the numbers say so.
    pub fn bring_pack(&mut self, text: &str) -> Told<Brought> {
        let (p, _, _) = Self::look_at_pack(text)?;
        let mut b = Brought::default();
        for s in &p.skills {
            b.skills += usize::from(self.skill(SkillAct::Add(s.clone())).is_ok());
        }
        let mut names: IndexMap<String, String> = IndexMap::new();
        for s in p.staff {
            let old = s.id.clone();
            let same = self.set.staff.iter().find(|x| x.name == s.name).map(|x| x.id.clone());
            let by = s.by.filter(|m| m.member()).or(Some(Who::Claude));
            // whatever it says, it can only do less than the project allows
            let rules = s.rules.iter().filter(|r| *r.1 == Rule::Never).map(|r| (*r.0, *r.1)).collect();
            let id = match same {
                Some(id) => id,
                None => match self.keep_staff(Staff { id: String::new(), by, rules, model: None, ..s }) {
                    Ok(id) => {
                        b.staff += 1;
                        id
                    }
                    Err(_) => continue,
                },
            };
            names.insert(old, id);
        }
        for c in p.crews {
            let staff: Vec<String> = c.staff.iter().filter_map(|s| names.get(s).cloned()).collect();
            let lead = c.lead.and_then(|l| names.get(&l).cloned());
            b.crews += usize::from(self.keep_crew(Crew { name: c.name, staff, lead, ..Default::default() }).is_ok());
        }
        for t in p.templates {
            b.templates += usize::from(self.keep_template(Template { id: String::new(), ..t }).is_ok());
        }
        Ok(b)
    }
}
