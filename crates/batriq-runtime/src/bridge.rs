//! Which messages wait for a website, who carries them, and what stopped them.
//! A browser carries them: the one he already uses, through its extension, or the app's own ones (`sites`). Nothing here opens a website.
use crate::{Engine, Event, lock};
use batriq_core::errors::{Told, UserError, need};
use batriq_core::model::{Kind, Who};
use batriq_core::text::{Pattern, head};
use batriq_core::when::now_ms;
use batriq_engine::Rooms;
use batriq_system::programs::{MemberError, Trouble};
use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

const LEASE: i64 = 90_000;
const AGAIN: u32 = 2;
const LATER: i64 = 30 * 60_000;
const SOON: i64 = 60_000;
const PROOF: i64 = 12 * 3_600_000;
const HERE: i64 = 45_000;
const UNKNOWN: &str = "اختيار غير معروف.";

/// A website he has a member on.
pub struct Site {
    pub home: &'static str,
    thread: Pattern,
}
impl Site {
    /// The address of one conversation there.
    pub fn is_thread(&self, url: &str) -> bool {
        self.thread.find(url).is_some()
    }
}
pub fn site(m: Who) -> Option<&'static Site> {
    static ALL: LazyLock<[Site; 3]> = LazyLock::new(|| {
        let one = |home, thread| Site { home, thread: batriq_core::text::pattern(thread, "") };
        [
            one("https://claude.ai/new", r"^https:\/\/claude\.ai\/chat\/[\w-]+$"),
            one("https://chatgpt.com/", r"^https:\/\/chatgpt\.com\/(g\/[\w-]+\/)?c\/[\w-]+$"),
            one("https://gemini.google.com/app", r"^https:\/\/gemini\.google\.com\/(u\/\d+\/)?app\/[\w-]+$"),
        ]
    });
    match m {
        Who::Claude => Some(&ALL[0]),
        Who::Chatgpt => Some(&ALL[1]),
        Who::Gemini => Some(&ALL[2]),
        _ => None,
    }
}

/// Why a website stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// It wants to know that he is not a robot.
    Check,
    Login,
    Limit,
    /// Something he wrote himself is in the box.
    Draft,
    Closed,
    Silent,
    NoPicture,
    Offline,
    Page,
    Reply,
}
impl Why {
    pub fn read(s: &str) -> Why {
        use Why::*;
        let all = [Check, Login, Limit, Draft, Closed, Silent, NoPicture, Offline, Reply];
        all.into_iter().find(|w| w.id() == s).unwrap_or(Page)
    }
    pub fn id(self) -> &'static str {
        match self {
            Why::Check => "check",
            Why::Login => "login",
            Why::Limit => "limit",
            Why::Draft => "draft",
            Why::Closed => "closed",
            Why::Silent => "silent",
            Why::NoPicture => "nopicture",
            Why::Offline => "offline",
            Why::Page => "page",
            Why::Reply => "reply",
        }
    }
    fn says(self) -> &'static str {
        match self {
            Why::Check => "الموقع يطلب تتأكد إنك مو روبوت. سوّها في نافذة الموقع، ثم اضغط «كمّل».",
            Why::Login => "الموقع يطلب تسجّل دخولك. سجّل في نافذة الموقع، ثم اضغط «كمّل».",
            Why::Limit => "الموقع يقول وصلت حد استخدامك. انتظر لين يتجدد، أو حوّله لبرنامجه.",
            Why::Draft => "فيه كلام مكتوب في خانة الموقع وما نبي نمسحه. أرسله أو امسحه، ثم اضغط «كمّل».",
            Why::Closed => "انقفل الموقع قبل ما يوصل الرد.",
            Why::Silent => "الموقع ما رد من 8 دقائق.",
            Why::NoPicture => "الموقع رد بكلام بدون صورة.",
            Why::Offline => "ما فيه إنترنت. شغلهم محفوظ، ويكملون وحدهم أول ما يرجع.",
            Why::Page | Why::Reply => "ما قدرنا نكتب في صفحة الموقع. يمكن تغيّر شكلها.",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Opening,
    Writing,
    Stopped,
}
/// A message on its way.
#[derive(Debug, Clone, PartialEq)]
pub struct Carried {
    pub member: Who,
    pub step: Step,
    pub why: String,
    at: i64,
    again: u32,
    /// When it is tried again by itself.
    later: Option<i64>,
}
/// Is he signed in on this website, in his own browser?
#[derive(Debug, Clone, PartialEq)]
pub struct Proof {
    pub ok: bool,
    pub why: String,
    at: i64,
}
/// One message for a website.
#[derive(Debug, Clone, PartialEq)]
pub struct Letter {
    pub id: String,
    pub member: Who,
    pub draw: bool,
    pub text: String,
    pub images: Vec<PathBuf>,
    /// The conversation it goes on in.
    pub thread: Option<String>,
}
#[derive(Default)]
pub(crate) struct Bridge {
    jobs: IndexMap<String, Carried>,
    /// When the extension was last heard from.
    seen: i64,
    asked: IndexMap<Who, i64>,
    /// Asked for, and not yet passed on.
    probes: Vec<Who>,
    proof: IndexMap<Who, Proof>,
    /// The conversations of the work on skills. They last as long as the app is open.
    threads: HashMap<String, String>,
    /// An older extension is in his browser.
    old: bool,
}
/// What the pages show of all this.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Links {
    /// The extension in his browser is there.
    pub here: bool,
    pub old: bool,
    pub proof: IndexMap<Who, Proof>,
    pub asking: Vec<Who>,
    pub jobs: IndexMap<String, Carried>,
}
/// Where a message came from.
enum Of {
    Room { id: String, key: String },
    Skills { key: String },
}
struct Found {
    of: Of,
    member: Who,
    away: bool,
    resent: bool,
}
fn key(m: Who, lane: Option<&str>) -> String {
    lane.map_or_else(|| m.id().to_string(), |l| format!("{}/{l}", m.id()))
}
impl Bridge {
    pub(crate) fn here(&self) -> bool {
        now_ms() - self.seen < HERE
    }
    fn begin(&mut self, id: &str, member: Who) {
        let j = Carried { member, step: Step::Opening, why: String::new(), at: now_ms(), again: 0, later: None };
        self.jobs.insert(id.into(), j);
    }
    fn sweep(&mut self, live: &HashSet<String>) {
        let now = now_ms();
        self.jobs.retain(|id, j| {
            let late = j.later.is_some_and(|l| l < now) || (j.step != Step::Stopped && now - j.at > LEASE);
            live.contains(id) && !late
        });
    }
}

impl Engine {
    /// His own browser answers, or the app's own does.
    pub(crate) fn reaches(&self, m: Who) -> bool {
        lock(&self.0.bridge).here() || self.carries(m)
    }
    fn live(&self, r: &Rooms) -> HashSet<String> {
        r.for_sites().map(|(_, q)| q.id.clone()).chain(self.questions().into_iter().map(|q| q.id)).collect()
    }
    fn find(&self, r: &Rooms, id: &str) -> Option<Found> {
        if let Some((room, q)) = r.for_sites().find(|(_, q)| q.id == id) {
            let member = q.member?;
            let of = Of::Room { id: room.id.clone(), key: key(member, q.lane.as_deref()) };
            return Some(Found { of, member, away: Rooms::away(room, q), resent: q.resent });
        }
        let q = self.questions().into_iter().find(|q| q.id == id)?;
        Some(Found {
            of: Of::Skills { key: key(q.member, Some(&q.lane)) },
            member: q.member,
            away: true,
            resent: q.resent,
        })
    }
    /// Is the extension there, and how is each message?
    pub fn links(&self) -> Links {
        self.see(|r| {
            let live = self.live(r);
            let mut b = lock(&self.0.bridge);
            b.sweep(&live);
            let now = now_ms();
            Links {
                here: b.here(),
                old: b.old && b.here(),
                proof: b.proof.iter().filter(|(_, p)| now - p.at < PROOF).map(|(m, p)| (*m, p.clone())).collect(),
                asking: b.asked.iter().filter(|(_, at)| now - **at < 60_000).map(|(m, _)| *m).collect(),
                jobs: b.jobs.clone(),
            }
        })
    }
    /// The next messages, one at a time for each website. `mine`: whose messages the asker carries.
    pub(crate) fn letters(&self, mine: impl Fn(Who) -> bool) -> Vec<Letter> {
        if self.may_leave().is_err() {
            return vec![];
        }
        let out = self.see(|r| {
            let live = self.live(r);
            let mut b = lock(&self.0.bridge);
            b.sweep(&live);
            let mut busy: HashSet<Who> =
                b.jobs.values().filter(|j| j.step != Step::Stopped).map(|j| j.member).collect();
            let mut out = vec![];
            for (room, q) in r.for_sites() {
                let Some(m) = q.member.filter(|m| mine(*m) && !b.jobs.contains_key(&q.id) && busy.insert(*m)) else {
                    continue;
                };
                b.begin(&q.id, m);
                out.push(Letter {
                    id: q.id.clone(),
                    member: m,
                    draw: q.kind == Kind::Draw,
                    text: q.prompt.clone(),
                    images: r.pictures(room, q),
                    thread: room.threads.get(&key(m, q.lane.as_deref())).cloned(),
                });
            }
            for q in self.questions() {
                if !mine(q.member) || b.jobs.contains_key(&q.id) || !busy.insert(q.member) {
                    continue;
                }
                b.begin(&q.id, q.member);
                let thread = b.threads.get(&key(q.member, Some(&q.lane))).cloned();
                out.push(Letter { id: q.id, member: q.member, draw: false, text: q.prompt, images: vec![], thread });
            }
            out
        });
        if !out.is_empty() {
            self.tell(Event::Sites);
        }
        out
    }
    /// How far a message is. False: whoever carries it lets it go.
    pub(crate) fn reported(&self, id: &str, step: Step, why: Option<(Why, String)>, thread: Option<&str>) -> bool {
        let (go, changed) = self.act(|r| {
            let Some(f) = self.find(r, id) else {
                lock(&self.0.bridge).jobs.shift_remove(id);
                return (false, false);
            };
            let mut b = lock(&self.0.bridge);
            let fresh =
                Carried { member: f.member, step: Step::Writing, why: String::new(), at: 0, again: 0, later: None };
            let j = b.jobs.entry(id.into()).or_insert(fresh);
            if j.step == Step::Stopped {
                return (false, false);
            }
            j.at = now_ms();
            let changed = j.step != step;
            j.step = step;
            let thread = thread.filter(|t| site(f.member).is_some_and(|s| s.is_thread(t)));
            let Some((why, said)) = why.filter(|_| step == Step::Stopped) else {
                j.why.clear();
                self.on_thread(r, &mut b, &f.of, thread.map(Some));
                return (true, changed);
            };
            let said = if said.is_empty() { why.says().to_string() } else { head(&said, 300).to_string() };
            j.why = said.clone();
            if let Why::Offline = why {
                // nobody else is online either: the same message goes again by itself
                j.later = Some(now_ms() + SOON);
                return (false, true);
            }
            // a conversation that is full or broken is not gone on with
            let end = matches!(why, Why::Limit | Why::Page).then_some(None);
            self.on_thread(r, &mut b, &f.of, end.or(thread.map(Some)));
            let lost = matches!(why, Why::Silent | Why::Page | Why::Closed);
            let alone = self.carries(f.member) || (why != Why::Closed && f.away);
            let first = !f.resent
                && match &f.of {
                    Of::Room { id: room, .. } => lost && alone && r.resend(room, id),
                    Of::Skills { .. } => lost && alone && self.resend_question(id),
                };
            if first {
                b.jobs.shift_remove(id);
                return (false, true);
            }
            match &f.of {
                Of::Skills { .. } => {
                    b.jobs.shift_remove(id);
                    let kind = match why {
                        Why::Limit => Trouble::Limit,
                        Why::Login | Why::Check => Trouble::Login,
                        _ => Trouble::Other,
                    };
                    self.lost(id, MemberError::new(said, kind));
                }
                Of::Room { id: room, .. } => {
                    if r.reroute(room, id, why.id()) {
                        b.jobs.shift_remove(id);
                    } else if why == Why::Limit || ((lost || why == Why::NoPicture) && f.away) {
                        // nobody else can: asked again when it may have been renewed
                        if let Some(j) = b.jobs.get_mut(id) {
                            j.later = Some(now_ms() + LATER);
                        }
                    }
                }
            }
            (false, true)
        });
        if changed {
            self.tell(Event::Sites);
        }
        go
    }
    fn on_thread(&self, r: &mut Rooms, b: &mut Bridge, of: &Of, to: Option<Option<&str>>) {
        let Some(to) = to else { return };
        match (of, to) {
            (Of::Room { id, key }, to) => r.set_thread(id, key, to),
            (Of::Skills { key }, Some(t)) => drop(b.threads.insert(key.clone(), t.into())),
            (Of::Skills { key }, None) => drop(b.threads.remove(key)),
        }
    }
    /// A reply in the wrong form goes back to the same conversation, twice at most, in the app's own words.
    pub(crate) async fn letter_answered(&self, id: &str, text: &str) -> Told<Option<String>> {
        let Some(f) = self.see(|r| self.find(r, id)) else { return Ok(None) };
        self.beat(id);
        let r = match &f.of {
            Of::Room { id: room, .. } => self.reply(room, id, text).await,
            Of::Skills { .. } => self.took(id, text),
        };
        let Err(e) = r else {
            self.landed(id);
            return Ok(None);
        };
        let more = {
            let mut b = lock(&self.0.bridge);
            let j = b.jobs.get_mut(id).filter(|j| e.form && j.again < AGAIN);
            j.map(|j| j.again += 1).is_some()
        };
        if more {
            return Ok(Some(format!(
                "ردك السابق لم يقبله التطبيق: {}\nأعد الرد كاملاً بالشكل المطلوب في رسالتي السابقة، دون أي كلام قبله أو بعده.",
                e.text
            )));
        }
        self.halted(id, &e.text);
        Err(e)
    }
    pub(crate) async fn letter_drawn(&self, id: &str, bytes: Vec<u8>) -> Told<()> {
        let Some(Found { of: Of::Room { id: room, .. }, .. }) = self.see(|r| self.find(r, id)) else { return Ok(()) };
        self.beat(id);
        match self.image(&room, id, bytes).await {
            Ok(()) => self.landed(id),
            Err(e) => {
                self.halted(id, &e.text);
                return Err(e);
            }
        }
        Ok(())
    }
    fn beat(&self, id: &str) {
        if let Some(j) = lock(&self.0.bridge).jobs.get_mut(id) {
            j.at = now_ms();
        }
    }
    fn landed(&self, id: &str) {
        lock(&self.0.bridge).jobs.shift_remove(id);
        self.tell(Event::Sites);
    }
    fn halted(&self, id: &str, why: &str) {
        if let Some(j) = lock(&self.0.bridge).jobs.get_mut(id) {
            (j.step, j.why) = (Step::Stopped, why.into());
        }
        self.tell(Event::Sites);
    }
    /// He pressed «go on» after settling what stopped it.
    pub fn go_on(&self, id: &str) {
        self.landed(id);
    }
    /// He signed in again: whatever waited for that goes on at once.
    pub(crate) fn site_back(&self, m: Who) {
        self.act(|r| {
            lock(&self.0.bridge).jobs.retain(|_, j| j.member != m || j.step != Step::Stopped);
            r.back_to_work(m);
        });
        self.tell(Event::Sites);
    }

    // ---- the extension in his browser ----
    /// Asks the extension whether he is signed in there. It looks, and sends nothing.
    pub fn ask_site(&self, m: Who) -> Told<()> {
        need(site(m).is_some(), UNKNOWN)?;
        {
            let mut b = lock(&self.0.bridge);
            need(b.here(), "متصفحك غير متصل. افتحه، ثم جرّب.")?;
            b.proof.shift_remove(&m);
            b.asked.insert(m, now_ms());
            b.probes.push(m);
        }
        self.tell(Event::Sites);
        Ok(())
    }
    pub(crate) fn probed(&self, m: Who, ok: bool, why: Why) {
        {
            let mut b = lock(&self.0.bridge);
            if b.asked.shift_remove(&m).is_none() {
                return; // nobody asked
            }
            let why = match why {
                _ if ok => "",
                Why::Login => "ما أنت مسجّل فيه داخل متصفحك. سجّل في التبويب اللي انفتح، ثم تأكد مرة ثانية.",
                Why::Check => "الموقع يطلب تحققاً منك. سوّه في التبويب اللي انفتح، ثم تأكد مرة ثانية.",
                _ => "الموقع تأخر أو ما فتح. تأكد من الإنترنت وجرّب مرة ثانية.",
            };
            b.proof.insert(m, Proof { ok, why: why.into(), at: now_ms() });
        }
        if ok { self.site_back(m) } else { self.tell(Event::Sites) }
    }
    /// The extension was heard from. What the app itself carries says nothing about it.
    pub(crate) fn heard_extension(&self, old: bool) {
        let was = {
            let mut b = lock(&self.0.bridge);
            let was = b.here() && b.old == old;
            (b.seen, b.old) = (now_ms(), old);
            was
        };
        if !was {
            self.tell(Event::Sites);
        }
    }
    pub(crate) fn lost_extension(&self) {
        lock(&self.0.bridge).seen = 0;
        self.tell(Event::Sites);
    }
    /// What the extension should do next. Waits a little for something, so that it does not ask all the time.
    pub(crate) async fn next_letters(&self, wait: Duration) -> (Vec<Letter>, Vec<Who>) {
        let end = tokio::time::Instant::now() + wait;
        let mut events = self.events();
        loop {
            self.heard_extension(false);
            let l = self.letters(|m| !self.carries(m));
            let probes = std::mem::take(&mut lock(&self.0.bridge).probes);
            if !l.is_empty() || !probes.is_empty() {
                return (l, probes);
            }
            tokio::select! {
                () = tokio::time::sleep_until(end) => return (vec![], vec![]),
                _ = events.recv() => tokio::time::sleep(Duration::from_millis(50)).await,
            }
        }
    }
    /// The text he sees when a member's website is not known.
    pub(crate) fn known_site(m: Who) -> Told<&'static Site> {
        site(m).ok_or_else(|| UserError::new(UNKNOWN))
    }
}
#[cfg(test)]
impl Bridge {
    pub(crate) fn make_due(&mut self, id: &str) {
        let j = self.jobs.get_mut(id).unwrap();
        assert!(j.later.take_if(|l| *l > now_ms()).is_some(), "it waits for nothing");
        j.later = Some(now_ms() - 1);
    }
}
