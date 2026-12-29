//! One sentence for the whole project, and what each member really does now. It comes from the saved room and the members' programs, and nothing else.
use crate::Read;
use crate::words::{self, IDS, Lang, brief, errors, name, nof, tasks, time, when};
use serde_json::Value;

/// Everything known at one moment.
#[derive(Clone, Default, Debug)]
pub struct Known {
    pub home: Value,
    pub status: Value,
    pub usage: Value,
    pub room: Value,
    pub lang: Lang,
    pub offline: bool,
    pub now: i64,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Seat {
    pub mood: &'static str,
    pub what: String,
    pub off: bool,
    pub live: bool,
    pub you: bool,
    pub left: Option<f64>,
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Scene {
    pub head: String,
    pub text: String,
    pub phase: u8,
    pub you: bool,
    pub stop: bool,
    pub rest: bool,
    pub good: bool,
    pub off: bool,
    pub card: &'static str,
    /// What nobody in the team can go on without: usage | login | missing | site. Empty when somebody can.
    pub halt: &'static str,
    /// Who it is about.
    pub who: Vec<String>,
    /// He may be asked again, and it may help.
    pub again: bool,
}
/// Why nobody can go on at this moment.
struct Halt {
    kind: &'static str,
    who: Vec<&'static str>,
    again: bool,
    back: i64,
    known: bool,
}

macro_rules! say {
    ($k:expr, $en:expr, $ar:expr) => {
        if $k.lang == Lang::Ar { $ar.to_string() } else { $en.to_string() }
    };
}

pub fn current(r: &Value) -> Option<&Value> {
    let t = r.l("tasks");
    t.iter()
        .find(|x| x.s("status") == "running")
        .or_else(|| t.iter().find(|x| ["approve", "paused", "queued"].contains(&x.s("status"))))
        .or(t.last())
}
pub fn is_done(g: &Value) -> bool {
    g.s("status") == "done"
}
/// Nobody took it yet. The saved form leaves out a state that is still the first one.
pub fn is_todo(g: &Value) -> bool {
    ["", "todo"].contains(&g.s("status"))
}
pub fn owner(g: &Value) -> &str {
    if g.b("by") { g.s("by") } else { g.s("member") }
}

impl Known {
    fn team(&self, id: &str) -> bool {
        self.room.l("team").iter().any(|m| m == id)
    }
    fn member(&self, id: &str) -> &Value {
        self.home.at("members").at(id)
    }
    pub fn mine(&self) -> bool {
        self.home.at("site").s("way") == "mine"
    }
    /// Can his website be reached without the owner?
    pub fn reach(&self, id: &str) -> bool {
        let s = self.home.at("site");
        (!self.mine() && s.at("inside").at(id).b("signed")) || s.b("here")
    }
    pub fn missing(&self, id: &str) -> String {
        let n = name(self.lang, id);
        if self.mine() {
            say!(self, format!("Open your browser so {n} can go on"), format!("افتح متصفحك عشان يكمل {n}"))
        } else {
            say!(self, format!("Sign in to {n} inside the app"), format!("سجّل دخولك في {n} داخل التطبيق"))
        }
    }
    fn job(&self, q: &Value) -> &Value {
        self.home.at("site").at("jobs").at(q.s("id"))
    }
    pub fn carried(&self, q: &Value) -> bool {
        let m = q.s("member");
        self.member(m).b("alone") && self.reach(m) && self.job(q).s("state") != "stopped" && !q.b("found")
    }
    pub fn working(&self) -> Vec<&Value> {
        let r = &self.room;
        r.at("turn")
            .some()
            .into_iter()
            .chain(r.l("side"))
            .filter(|q| q.s("status") == "running" && !q.b("dropped"))
            .chain(r.l("waiting").iter().filter(|q| self.carried(q)))
            .collect()
    }
    pub fn waits_for(&self) -> Vec<&Value> {
        self.room.l("waiting").iter().filter(|q| !q.b("late") && !self.carried(q)).collect()
    }
    /// What a member may not do before he says yes.
    pub fn wishes(&self, t: Option<&Value>) -> Vec<&Value> {
        if self.room.b("auto") {
            return vec![];
        }
        let id = t.filter(|t| t.s("status") == "running").map(|t| t.s("id"));
        // one for a tool may come from the talk, where there is no task
        self.room.at("rights").l("asks").iter().filter(|w| w.b("tool") || Some(w.s("task")) == id).collect()
    }
    pub fn asking(&self, t: Option<&Value>) -> bool {
        t.is_some_and(|t| {
            t.s("status") == "running"
                && !t.l("questions").is_empty()
                && !t.b("answered")
                && !t.b("solo")
                && !self.room.b("auto")
                && t.n("askUntil") > self.now as f64
        })
    }
    pub fn goal_of(&self, q: &Value) -> Option<&Value> {
        self.room
            .l("tasks")
            .iter()
            .find(|t| t.s("id") == q.s("task"))?
            .l("goals")
            .iter()
            .find(|g| g.s("id") == q.s("goal"))
    }
    fn talking(&self, t: &Value) -> bool {
        t.l("goals").is_empty()
            && (self.working().iter().any(|q| ["study", "opinion", "debate"].contains(&q.s("kind")))
                || self.room.l("waiting").iter().any(|q| q.s("kind") == "opinion" && !q.b("late")))
    }
    /// 0 talk, 1 what he asked for, 2 plan, 3 work, 4 audit, 5 ready.
    pub fn phase(&self, t: Option<&Value>) -> u8 {
        let Some(t) = t else { return 0 };
        let (r, turn, goals) = (&self.room, self.room.at("turn").s("kind"), t.l("goals"));
        match t.s("status") {
            "done" => return 5,
            "approve" => return 2,
            _ => {}
        }
        if t.b("mode") {
            return 0; // they only talk: there is no plan and no work after it
        }
        if t.s("status") == "attention" || t.b("report") || turn == "try" || turn == "test" {
            return 4;
        }
        if goals.is_empty() {
            let reqs = t.b("reqs");
            return if self.talking(t) || (!reqs && turn != "spec" && r.l("team").len() > 1) {
                0
            } else if reqs && turn != "spec" {
                2
            } else {
                1
            };
        }
        if !t.b("planOk") {
            2
        } else if goals.iter().all(|g| is_done(g) || g.s("status") == "needs_you" || (t.b("solo") && g.b("awaited"))) {
            4
        } else {
            3
        }
    }
    fn job_words(&self, kind: &str) -> String {
        let (en, ar) = match kind {
            "chat" => ("is writing an answer", "يكتب رده"),
            "study" => ("is searching the web for sources", "يبحث في الإنترنت ويجمع مصادر"),
            "opinion" => ("is giving an opinion", "يعطي رأيه"),
            "debate" => ("is answering the others", "يرد على زملائه"),
            "review" => ("is reviewing the plan", "يراجع الخطة"),
            "spec" => ("is writing down what you asked for", "يكتب متطلباتك وما اتفقوا عليه"),
            "kit" => ("is checking the right skills for your project", "يفحص المهارات المناسبة لمشروعك"),
            "plan" => ("is dividing the work", "يوزع المهام"),
            "work" => ("is working on the task", "يشتغل على المهمة"),
            "draw" => ("is drawing the picture", "يرسم الصورة"),
            "check" => ("is checking the work", "يراجع العمل"),
            "report" => ("is checking what you asked for, one by one", "يدقق المتطلبات واحداً واحداً"),
            "sum" => ("is writing the summary", "يكتب الخلاصة"),
            "next" => ("is looking for what is left", "يشوف وش باقي في المشروع"),
            "decide" => ("is deciding for you", "يحسم القرار بدلك"),
            "try" => ("is opening the page and trying it", "يفتح الصفحة ويجرّبها"),
            "test" => ("is running the project's tests", "يشغّل اختبارات المشروع"),
            _ => ("is working", "يشتغل"),
        };
        self.lang.t(en, ar).into()
    }
    /// What one working member is doing, with the task's own name.
    pub fn doing(&self, q: &Value) -> String {
        let Some(g) = self.goal_of(q) else {
            return if q.b("size") {
                say!(self, "is reading your request to size it", "يقرأ طلبك ويحدد حجمه")
            } else {
                self.job_words(q.s("kind"))
            };
        };
        let b = brief(g.s("title"), 44);
        match q.s("kind") {
            "check" => say!(self, format!("is checking “{b}”"), format!("يراجع «{b}»")),
            "decide" => say!(self, format!("is deciding “{b}”"), format!("يحسم «{b}»")),
            _ if g.b("tries") => say!(self, format!("is fixing “{b}”"), format!("يصلح «{b}»")),
            "draw" => say!(self, format!("is drawing “{b}”"), format!("يرسم «{b}»")),
            _ => say!(self, format!("is making “{b}”"), format!("يجهّز «{b}»")),
        }
    }

    // ---- accounts ----
    /// What is left of a subscription, as its own program says. None when it did not say.
    pub fn left_of(&self, id: &str) -> Option<f64> {
        if self.member(id).s("mode") != "account" {
            return None;
        }
        self.usage
            .at(id)
            .l("windows")
            .iter()
            .filter(|w| !w.at("left").is_null() && !(w.b("resets") && w.n("resets") < self.now as f64))
            .map(|w| w.n("left"))
            .min_by(f64::total_cmp)
    }
    /// Why the engine does not give him a turn now. Null when it does.
    fn out(&self, id: &str) -> &Value {
        static NIL: Value = Value::Null;
        let o = self.member(id).at("out");
        if o.n("until") > self.now as f64 { o } else { &NIL }
    }
    /// It is the connection, and not his share.
    pub fn no_way(&self, id: &str) -> bool {
        self.out(id).s("cause") == "net"
    }
    /// The whole computer is without internet.
    pub fn cut(&self) -> bool {
        self.home.at("online") == false
    }
    /// ready | login | missing | site | out | busy | unknown
    pub fn stands(&self, id: &str) -> &'static str {
        let s = self.status.at(id);
        if self.member(id).s("mode") == "browser" {
            "site"
        } else if s.is_null() {
            "unknown"
        } else if s.b("busy") {
            "busy"
        } else if !s.b("installed") {
            "missing"
        } else if !s.b("ready") || self.out(id).s("cause") == "login" {
            "login"
        } else if !self.out(id).is_null() || self.left_of(id) == Some(0.0) {
            "out"
        } else {
            "ready"
        }
    }
    /// Does the engine have somebody to give the work to? It decides, and what the members' programs say comes on top.
    fn halt(&self) -> Option<Halt> {
        let (r, now) = (&self.room, self.room.at("now"));
        let team: Vec<&'static str> = IDS.into_iter().filter(|m| r.l("team").iter().any(|x| x == m)).collect();
        let own: Vec<&'static str> = team
            .iter()
            .copied()
            .filter(|m| self.member(m).s("mode") == "account" || self.member(m).b("alone"))
            .collect();
        let why = |m: &'static str| match self.stands(m) {
            "out" | "site" if self.no_way(m) => "net",
            "out" => "usage",
            s @ ("login" | "missing") => s,
            "site" if self.out(m).is_null() => "",
            "site" => "site",
            _ => "",
        };
        // somebody he carries the answers of is always there
        if own.is_empty() || (own.len() < team.len() && now.b("can")) || own.iter().any(|m| why(m).is_empty()) {
            return None;
        }
        // what he can do something about comes first
        let kind =
            ["login", "missing", "net", "site", "usage"].into_iter().find(|k| own.iter().any(|m| why(m) == *k))?;
        Some(Halt {
            kind,
            who: own.into_iter().filter(|m| why(m) == kind).collect(),
            again: now.b("again"),
            back: now.n("back") as i64,
            known: now.b("known"),
        })
    }
    fn list(&self, l: &[&str]) -> String {
        let all: Vec<&str> = l.iter().map(|m| name(self.lang, m)).collect();
        match (self.lang, all.split_last()) {
            (Lang::En, Some((last, before))) if before.len() > 1 => format!("{} and {last}", before.join(", ")),
            _ => all.join(self.lang.t(" and ", " و")),
        }
    }
    /// Some of them are out, and the others take what was theirs.
    fn some_out(&self) -> String {
        let team = self.room.l("team");
        let out: Vec<&'static str> =
            IDS.into_iter().filter(|m| team.iter().any(|x| x == m) && self.stands(m) == "out").collect();
        if out.is_empty() || out.len() >= team.len() {
            return String::new();
        }
        let who = self.list(&out);
        let net = out.iter().all(|m| self.no_way(m));
        say!(
            self,
            format!(" {who} cannot work for now, so the others take over."),
            if net {
                format!(" ما نقدر نوصل لـ {who} الآن، والباقي يكملون عنه.")
            } else if out.len() == 1 {
                format!(" {who} خلصت حصته، ومهامه ينفذها الباقون.")
            } else {
                format!(" {who} خلصت حصتهم، ومهامهم ينفذها الباقي.")
            }
        )
    }
    /// The head and the words for what stops everybody now.
    fn halted(&self, h: &Halt) -> (String, String) {
        let (l, who, one) = (self.lang, self.list(&h.who), h.who.len() == 1);
        match h.kind {
            "login" => (
                match l {
                    Lang::En => format!("{who} {} signing in", if one { "needs" } else { "need" }),
                    Lang::Ar if one => format!("{who} يحتاج تسجيل دخول"),
                    Lang::Ar => format!("{who} يحتاجون تسجيل دخول"),
                },
                say!(self, "Nobody in the team can go on before that.", "ما فيه أحد في الفريق يقدر يكمل قبلها."),
            ),
            "missing" => (
                match l {
                    Lang::En if one => format!("{who}'s program is not on this computer"),
                    Lang::En => format!("The programs of {who} are not on this computer"),
                    Lang::Ar if one => format!("برنامج {who} غير مثبّت"),
                    Lang::Ar => format!("برامج {who} غير مثبّتة"),
                },
                say!(self, "Nobody in the team can go on before that.", "ما فيه أحد في الفريق يقدر يكمل قبلها."),
            ),
            "net" if self.cut() => (
                say!(self, "The internet is down", "انقطع الإنترنت"),
                say!(self, "This computer has no connection. Nothing was lost.", "جهازك بدون اتصال. ما ضاع شيء."),
            ),
            "net" => (
                say!(self, format!("{who} cannot be reached"), format!("ما نقدر نوصل لـ {who}")),
                say!(
                    self,
                    "The connection to the service is down. Nothing was lost.",
                    "الاتصال بالخدمة مقطوع. ما ضاع شيء."
                ),
            ),
            _ => {
                let site = h.kind == "site";
                let floor = h.who.iter().all(|m| self.out(m).s("cause") == "floor");
                let back = when(l, h.back);
                (
                    if site {
                        say!(self, "Waiting for the website", "بانتظار الموقع")
                    } else {
                        say!(self, "Waiting for the usage to renew", "بانتظار تجدد الحصة")
                    },
                    format!(
                        "{} {}",
                        match (l, site) {
                            (Lang::En, _) if floor =>
                                format!("{who} reached the limit you set, so the rest of the usage stays yours."),
                            (Lang::Ar, _) if floor && one => format!("{who} وصل الحد اللي وضعته، والباقي من الحصة لك."),
                            (Lang::Ar, _) if floor => format!("{who} وصلوا الحد اللي وضعته، والباقي من الحصة لك."),
                            (Lang::En, false) => format!("{who} reached the usage limit."),
                            (Lang::En, true) => format!("The website of {who} stopped answering."),
                            (Lang::Ar, false) if one => format!("{who} وصل حد الاستخدام."),
                            (Lang::Ar, false) => format!("{who} وصلوا حد الاستخدام."),
                            (Lang::Ar, true) => format!("توقف موقع {who}."),
                        },
                        if h.known {
                            say!(self, format!("It renews {back}."), format!("تتجدد {back}."))
                        } else if site {
                            String::new()
                        } else {
                            say!(self, "When it renews is not known.", "موعد التجدد غير متاح.")
                        }
                    ),
                )
            }
        }
    }
    pub fn back_at(&self, id: &str) -> String {
        let o = self.out(id);
        if o.b("known") {
            return when(self.lang, o.n("until") as i64);
        }
        self.usage
            .at(id)
            .l("windows")
            .iter()
            .filter(|w| !w.at("left").is_null() && w.n("left") == 0.0 && w.n("resets") > self.now as f64)
            .map(|w| w.n("resets") as i64)
            .max()
            .map_or(String::new(), |t| when(self.lang, t))
    }

    pub fn seat(&self, id: &str, x: &Scene) -> Seat {
        let (r, t) = (&self.room, current(&self.room));
        let l = self.lang;
        let none: &[Value] = &[];
        let goals = t.map_or(none, |t| t.l("goals"));
        let own: Vec<&Value> = goals.iter().filter(|g| owner(g) == id).collect();
        let mine = own.iter().filter(|g| is_done(g)).count();
        let left = self.left_of(id).filter(|v| *v > 0.0);
        let alone = self.member(id).b("alone");
        let seat = |mood: &'static str, what: String| Seat { mood, what, left, ..Seat::default() };
        if self.offline {
            return Seat { left: None, off: true, ..seat("idle", say!(self, "Not known", "غير معروف")) };
        }
        if !self.team(id) {
            return Seat {
                left: None, off: true, ..seat("idle", say!(self, "Not on this team", "خارج الفريق"))
            };
        }
        let debate = t.map_or(none, |t| t.l("debate"));
        let opinions = t.map_or(none, |t| t.l("opinions"));
        let last = debate.iter().rev().find(|d| d.s("member") == id);
        if let Some(q) = self.working().into_iter().find(|w| w.s("member") == id) {
            let kind = q.s("kind");
            let mood = match kind {
                "debate" if last.is_some_and(|d| d.at("ok") == false) => "object",
                "chat" | "opinion" | "debate" => "talk",
                "study" | "review" | "check" | "report" => "review",
                "spec" | "plan" | "next" | "decide" | "sum" => "think",
                _ => "work",
            };
            return Seat { live: true, ..seat(mood, capital(l, self.doing(q))) };
        }
        let turn = r.at("turn");
        if turn.s("member") == id && turn.s("status") == "failed" {
            let lim = turn.b("limit");
            return Seat {
                you: true,
                off: !lim,
                ..if lim {
                    seat("sleep", say!(self, "Used up for now", "خلصت حصته"))
                } else {
                    seat("worry", say!(self, "No answer came", "ما وصل رده"))
                }
            };
        }
        if self.waits_for().iter().any(|w| w.s("member") == id) {
            return Seat {
                you: true,
                ..seat(
                    "wait",
                    if alone {
                        say!(self, "Waiting for the website", "ينتظر موقعه")
                    } else {
                        say!(self, "Waiting for you to bring the answer", "ينتظر تنقل رده")
                    },
                )
            };
        }
        match self.stands(id) {
            "out" | "site" if self.no_way(id) => {
                return seat("sleep", say!(self, "No connection", "ما فيه اتصال"));
            }
            "out" => {
                let b = self.back_at(id);
                let floor = self.out(id).s("cause") == "floor";
                // a share beside «used up» would say the opposite. What he keeps for himself is still his to see
                let seat = |mood, what| Seat { left: left.filter(|_| floor), ..seat(mood, what) };
                if floor && b.is_empty() {
                    return seat("sleep", say!(self, "At the limit you set", "وصل الحد اللي وضعته"));
                }
                return seat(
                    "sleep",
                    if b.is_empty() {
                        say!(self, "Used up for now", "خلصت حصته")
                    } else {
                        say!(self, format!("Back {b}"), format!("حصته ترجع {b}"))
                    },
                );
            }
            s @ ("login" | "missing") => {
                return Seat {
                    you: true,
                    off: true,
                    left: None,
                    ..seat(
                        "worry",
                        if s == "login" {
                            say!(self, "Needs signing in", "باقي تسجيل دخوله")
                        } else {
                            say!(self, "Program not installed", "برنامجه غير مثبّت")
                        },
                    )
                };
            }
            "site" if !self.out(id).is_null() => {
                return seat("sleep", say!(self, "The website stopped for now", "موقعه متوقف الآن"));
            }
            "unknown" if t.is_some_and(|t| ["paused", "approve"].contains(&t.s("status"))) => {
                return seat("idle", say!(self, "Checking the sign-in…", "نتأكد من دخوله…"));
            }
            _ => {}
        }
        let Some(t) = t else { return seat("idle", say!(self, "Ready", "جاهز")) };
        let ready = || say!(self, "Ready", "جاهز");
        let part = || {
            if mine == own.len() {
                return say!(self, "Finished its part", if mine == 1 { "خلص مهمته" } else { "خلص مهامه" });
            }
            say!(
                self,
                format!("Finished {mine} of {}", tasks(l, own.len())),
                if own.len() == 1 {
                    "مهمته باقية".into()
                } else {
                    format!("خلص {mine} من {}", tasks(l, own.len()))
                }
            )
        };
        let auditor = t.at("gate").s("auditor") == id;
        match t.s("status") {
            "paused" => {
                return if t.b("shut") && own.is_empty() {
                    seat("sleep", say!(self, "Outside the work hours", "خارج ساعات العمل"))
                } else if t.b("startAt") && own.is_empty() {
                    seat("sleep", say!(self, "Resting until the time you chose", "يرتاح لين الموعد"))
                } else if t.b("resumeAt") && own.is_empty() {
                    // it may be the usage or a sign-in: the card says which, here only when
                    let w = when(l, t.n("resumeAt") as i64);
                    seat("sleep", say!(self, format!("Goes on {w}"), format!("يكمل {w}")))
                } else {
                    seat(
                        if x.you { "wait" } else { "idle" },
                        if own.is_empty() { say!(self, "Ready to go on", "جاهز يكمل") } else { part() },
                    )
                };
            }
            "approve" => {
                return seat(
                    "wait",
                    if own.is_empty() {
                        say!(self, "Reviews the others' work", "يراجع شغل زملائه")
                    } else {
                        tasks(l, own.len())
                    },
                );
            }
            _ => {}
        }
        if self.asking(Some(t)) {
            let by =
                r.l("messages").iter().rev().find(|m| m.b("reqs") && m.s("task") == t.s("id")).map(|m| m.s("from"));
            return if by == Some(id) {
                seat("talk", say!(self, "Is asking you", "يسألك"))
            } else {
                seat("listen", say!(self, "Waiting for your answer", "ينتظر جوابك"))
            };
        }
        if own.iter().any(|g| g.s("status") == "needs_you") {
            return Seat {
                you: true, ..seat("wait", say!(self, "Waiting for your decision", "ينتظر قرارك"))
            };
        }
        match t.s("status") {
            "done" if t.b("mode") => return seat("happy", say!(self, "Gave an opinion", "قال رأيه")),
            "done" => {
                let mut w = vec![];
                if !own.is_empty() {
                    w.push(tasks(l, mine));
                }
                if auditor {
                    w.push(say!(self, "the final audit", "التدقيق الأخير"));
                }
                return seat(
                    if auditor {
                        "proud"
                    } else if !own.is_empty() {
                        "happy"
                    } else {
                        "idle"
                    },
                    if w.is_empty() {
                        say!(self, "Was on the team", "كان ضمن الفريق")
                    } else {
                        capital(l, w.join(l.t(" and ", "، و")))
                    },
                );
            }
            "attention" => {
                return seat(
                    if auditor && !t.at("gate").is_null() && !t.at("gate").b("pass") { "object" } else { "wait" },
                    if auditor {
                        say!(self, "Audited the work", "دقق العمل")
                    } else if !own.is_empty() {
                        part()
                    } else {
                        ready()
                    },
                );
            }
            "running" => {}
            _ => return seat("idle", say!(self, "Waiting for a turn", "ينتظر دوره")),
        }
        if turn.s("kind") == "test" {
            return seat("listen", say!(self, "Waiting for the tests", "ينتظر نتيجة الاختبارات"));
        }
        if turn.s("kind") == "try" {
            return seat("listen", say!(self, "Waiting for the trial", "ينتظر نتيجة التجربة"));
        }
        if goals.is_empty() {
            let said = opinions.iter().any(|o| o.s("member") == id);
            let gave = || say!(self, "Gave an opinion", "قال رأيه");
            return match last.map(|d| d.at("ok")) {
                Some(ok) if ok == false => seat("object", say!(self, "Disagrees", "معترض")),
                Some(ok) if ok == true => seat("agree", say!(self, "Agrees", "موافق")),
                Some(_) => seat("listen", gave()),
                None if said => seat("listen", gave()),
                None => seat("idle", ready()),
            };
        }
        if left.is_some_and(|v| v <= 10.0) {
            return seat("yawn", say!(self, "Almost used up", "حصته قربت تخلص"));
        }
        if !own.is_empty() && mine == own.len() {
            return seat(
                "happy",
                match l {
                    Lang::En => format!("Finished {}", tasks(l, mine)),
                    Lang::Ar => match mine {
                        1 => "خلص مهمته".into(),
                        2 => "خلص مهمتيه".into(),
                        n => format!("خلص مهامه ({n})"),
                    },
                },
            );
        }
        if own.iter().any(|g| g.s("status") == "check") {
            return seat("listen", say!(self, "Waiting for the review", "ينتظر نتيجة المراجعة"));
        }
        let next = own.iter().find(|g| is_todo(g));
        let wait = next.and_then(|n| goals.iter().find(|g| n.l("needs").contains(g.at("id")) && !is_done(g)));
        seat(
            "idle",
            match (wait, next) {
                (Some(w), _) => {
                    let n = name(l, owner(w));
                    say!(self, format!("Waiting for {n}'s part"), format!("ينتظر شغل {n}"))
                }
                (_, Some(_)) => say!(self, "Next in line", "دوره جاي"),
                _ => say!(self, "Ready to review", "جاهز يراجع"),
            },
        )
    }

    /// What needs the owner comes first, then what stopped, then the work, then the result.
    pub fn scene(&self) -> Scene {
        let (l, r, t, busy, site) = (self.lang, &self.room, current(&self.room), self.working(), self.waits_for());
        let none: &[Value] = &[];
        let goals = t.map_or(none, |t| t.l("goals"));
        let (total, done) = (goals.len(), goals.iter().filter(|g| is_done(g)).count());
        let stuck: Vec<&Value> = goals.iter().filter(|g| g.s("status") == "needs_you").collect();
        let mut x = Scene { phase: self.phase(t), ..Scene::default() };
        let turn = r.at("turn");
        let status = t.map_or("", |t| t.s("status"));
        let nil = Value::Null;
        let tk = t.unwrap_or(&nil);
        let halt = if busy.is_empty() && ["paused", "approve"].contains(&status) { self.halt() } else { None };
        if let Some(h) = &halt {
            (x.halt, x.who, x.again) = (h.kind, h.who.iter().map(|m| m.to_string()).collect(), h.again);
        }
        let part = if total > 0 {
            say!(
                self,
                format!("{done} of {} finished.", tasks(l, total)),
                format!("خلص {done} من {}.", tasks(l, total))
            )
        } else {
            String::new()
        };
        let mut put = |head: String, text: String| {
            x.head = head;
            x.text = text;
        };
        if self.offline {
            put(
                say!(self, "The last we know", "آخر حالة نعرفها"),
                say!(self, "This screen is not updating now.", "هذي الشاشة ما تتحدث الآن."),
            );
            x.stop = true;
            x.off = true;
        } else if turn.s("status") == "failed" {
            let m = turn.s("member");
            let n = name(l, m);
            let lim = turn.b("limit");
            let b = if lim { self.back_at(m) } else { String::new() };
            put(
                if lim {
                    say!(self, format!("{n} is used up for now"), format!("خلصت حصة {n}"))
                } else {
                    say!(self, format!("{n}'s answer did not come"), format!("ما وصل رد {n}"))
                },
                format!(
                    "{}{}",
                    if b.is_empty() {
                        String::new()
                    } else {
                        say!(self, format!("Back {b}. "), format!("ترجع {b}. "))
                    },
                    say!(self, "The others' work is saved.", "شغل الباقين محفوظ.")
                ),
            );
            x.you = true;
            x.card = "lost";
        } else if self.asking(t) {
            let (n, at) = (tk.l("questions").len(), time(l, tk.n("askUntil") as i64));
            put(
                say!(
                    self,
                    if n == 1 {
                        "They have a question for you".to_string()
                    } else {
                        format!("They have {n} questions for you")
                    },
                    nof(n, "عندهم سؤال لك", "عندهم سؤالين لك", "أسئلة لك", "أسئلة لك")
                ),
                say!(
                    self,
                    format!(
                        "They are planning on their own suggestions. If you have not answered by {at}, they start with those."
                    ),
                    format!("يخططون الآن على اقتراحاتهم. إذا ما جاوبت قبل {at} بدؤوا بها.")
                ),
            );
            x.you = true;
            x.card = "questions";
        } else if let Some(one) = self.room.l("clashes").first() {
            let (f, n) = (one.s("file"), self.room.l("clashes").len());
            put(
                if n == 1 {
                    say!(self, format!("{f} was changed from two sides"), format!("{f} تغيّر من جهتين"))
                } else {
                    say!(self, format!("{n} files were changed from two sides"), format!("ملفات تغيّرت من جهتين ({n})"))
                },
                say!(self, "Nothing was written over. You choose.", "ما انكتب فوق أي نسخة. القرار لك."),
            );
            x.you = true;
            x.card = "clash";
        } else if let Some(w) = self.wishes(t).first() {
            let (m, n) = (name(l, w.s("member")), self.wishes(t).len());
            put(
                if n == 1 {
                    say!(self, format!("{m} asks for your permission"), format!("{m} يطلب إذنك"))
                } else {
                    say!(self, format!("{n} permissions are asked for"), format!("أذونات تنتظر ردك ({n})"))
                },
                if busy.is_empty() {
                    say!(self, "This goes on as soon as you answer.", "يكملون أول ما ترد.")
                } else {
                    say!(self, "The others go on meanwhile.", "الباقون مستمرون في شغلهم.")
                },
            );
            x.you = true;
            x.card = "wish";
        } else if !site.is_empty() {
            let alone = site.iter().find(|w| self.member(w.s("member")).b("alone"));
            let n = name(l, alone.unwrap_or(&site[0]).s("member"));
            let head = match alone {
                Some(w) if self.reach(w.s("member")) => {
                    say!(self, format!("{n}'s website needs you"), format!("موقع {n} يحتاجك"))
                }
                Some(w) => self.missing(w.s("member")),
                None => match site.len() {
                    1 => say!(self, format!("{n} is waiting for you on the website"), format!("{n} ينتظرك في الموقع")),
                    2 => say!(self, "2 answers are waiting for you on the websites", "ردّان ينتظرانك في المواقع"),
                    k => say!(
                        self,
                        format!("{k} answers are waiting for you on the websites"),
                        format!("{k} ردود تنتظرك في المواقع")
                    ),
                },
            };
            put(
                head,
                format!(
                    "{}{}",
                    if alone.is_some() {
                        say!(
                            self,
                            "The work is saved and goes on as soon as this is solved.",
                            "شغلهم محفوظ، ويكمل أول ما ينحل اللي تحت."
                        )
                    } else {
                        say!(
                            self,
                            "You chose the website instead of the program, so you bring the answer.",
                            "اخترت له الموقع بدل البرنامج، فالرد تنقله أنت."
                        )
                    },
                    if busy.is_empty() {
                        String::new()
                    } else {
                        say!(self, " The others go on.", " الباقون مستمرون.")
                    }
                ),
            );
            x.you = true;
            x.card = "site";
        } else if status == "approve" && t.is_some_and(|t| t.at("meet").is_object()) {
            put(
                say!(self, "The answers are ready", "الإجابات جاهزة"),
                say!(
                    self,
                    "Compare them, then choose the best or have them made into one.",
                    "قارن بينها، ثم اختر الأفضل أو خلّهم يدمجونها."
                ),
            );
            x.you = true;
        } else if status == "approve" {
            put(
                say!(self, "Their plan is ready. Start?", "خطتهم جاهزة. يبدؤون؟"),
                format!(
                    "{}{}.",
                    tasks(l, total),
                    if halt.is_none() && r.l("team").len() > 1 {
                        say!(
                            self,
                            ", each checked by a member who did not make it",
                            "، وكل مهمة يراجعها عضو غير اللي سواها"
                        )
                    } else {
                        String::new()
                    }
                ),
            );
            x.you = true;
            if let Some(h) = &halt {
                let (head, text) = self.halted(h);
                x.text = match h.kind {
                    "usage" | "site" | "net" => format!(
                        "{} {text} {}",
                        x.text,
                        say!(
                            self,
                            "Once you approve they start as soon as they can.",
                            "إذا اعتمدتها يبدؤون أول ما يقدرون."
                        )
                    ),
                    _ => format!("{} {head}. {text}", x.text),
                };
            }
        } else if !stuck.is_empty() && busy.is_empty() {
            let b = brief(stuck[0].s("title"), 60);
            let many = !stuck[0].l("problems").is_empty();
            put(
                say!(
                    self,
                    if stuck.len() == 1 {
                        "1 task is waiting for your decision".to_string()
                    } else {
                        format!("{} are waiting for your decision", tasks(l, stuck.len()))
                    },
                    if stuck.len() == 1 {
                        "مهمة واحدة تنتظر قرارك".to_string()
                    } else {
                        format!("{} تنتظر قرارك", tasks(l, stuck.len()))
                    }
                ),
                say!(
                    self,
                    format!(
                        "“{b}” {}",
                        if many {
                            "was not accepted after 3 tries, so they stopped repeating it."
                        } else {
                            "stopped. The reason is below."
                        }
                    ),
                    format!(
                        "«{b}» {}",
                        if many {
                            "ما انقبلت بعد 3 محاولات، فوقفوا عن تكرارها."
                        } else {
                            "وقفت، والسبب تحت."
                        }
                    )
                ),
            );
            x.you = true;
            x.card = "stuck";
        } else if status == "attention" {
            let (reqs, faults, gate) = (tk.l("reqs"), tk.at("trial").l("faults").len(), tk.at("gate"));
            let short: Vec<&Value> = reqs.iter().filter(|q| q.at("ok") == false).collect();
            let red = tk.at("tested").l("runs").iter().any(|q| q.at("ok") == false) && !tk.b("untested");
            put(
                if faults > 0 {
                    say!(self, "Something went wrong in the trial", "طلع خطأ عند التجربة")
                } else if !short.is_empty() {
                    say!(self, "Not handed over: something you asked for is missing", "ما سلّموه، لأن فيه متطلباً ناقصاً")
                } else if red {
                    say!(self, "Not handed over: a test failed", "ما سلّموه، لأن فيه اختباراً فشل")
                } else {
                    say!(self, "They finished, and something needs your eye", "انتهوا، وباقي شيء يحتاج نظرك")
                },
                if let Some(q) = short.first() {
                    let (a, b, c) = (reqs.len() - short.len(), reqs.len(), brief(q.s("text"), 70));
                    say!(self, format!("{a} of {b} are met. Missing: “{c}”"), format!("تحقق {a} من {b}. الناقص: {c}"))
                } else if faults > 0 {
                    say!(
                        self,
                        format!("{} they could not fix.", errors(l, faults)),
                        format!("{} ما قدروا يصلحونه.", errors(l, faults))
                    )
                } else if !gate.is_null() && !gate.b("pass") {
                    let w: Vec<&str> =
                        gate.l("items").iter().filter(|i| i.at("ok") == false).map(|i| i.s("text")).collect();
                    say!(
                        self,
                        format!("What holds it back: {}.", w.join(", ")),
                        format!("يمنع التسليم: {}.", w.join("، "))
                    )
                } else {
                    say!(self, "Some tasks were not accepted.", "بعض المهام ما انقبلت.")
                },
            );
            x.you = true;
        } else if status == "paused" && tk.b("shut") && tk.b("resumeAt") {
            let w = when(l, tk.n("resumeAt") as i64);
            put(
                say!(self, "Outside the work hours", "خارج ساعات العمل"),
                say!(
                    self,
                    format!("They go on by themselves {w}. {part} Keep the computer and the app on."),
                    format!("يكملون وحدهم {w}. {part} خلّ الجهاز والتطبيق مفتوحين.")
                ),
            );
            x.rest = true;
            x.stop = true;
        } else if status == "paused" && tk.b("startAt") {
            let w = when(l, tk.n("startAt") as i64);
            put(
                say!(self, format!("They start {w}"), format!("يبدؤون {w}")),
                say!(self, "Keep the computer and the app on.", "خلّ الجهاز والتطبيق مفتوحين."),
            );
            x.rest = true;
        } else if status == "paused" && tk.b("resumeAt") {
            let w = when(l, tk.n("resumeAt") as i64);
            let on = say!(self, "Keep the computer and the app on.", "خلّ الجهاز والتطبيق مفتوحين.");
            match &halt {
                Some(h) => {
                    let (head, text) = self.halted(h);
                    let then = if h.kind == "net" && self.cut() {
                        say!(self, "They go on by themselves as soon as it is back.", "يكملون وحدهم أول ما يرجع.")
                    } else if h.known {
                        say!(self, "Then they go on by themselves.", "وبعدها يكملون وحدهم.")
                    } else {
                        say!(self, format!("They try again by themselves {w}."), format!("يجربون وحدهم مرة ثانية {w}."))
                    };
                    put(head, format!("{text} {then} {on}"));
                    x.you = ["login", "missing"].contains(&h.kind);
                }
                None => put(
                    say!(self, format!("They go on by themselves {w}"), format!("يكملون وحدهم {w}")),
                    format!("{} {on}", if tk.b("was") { tk.s("was") } else { tk.s("why") }),
                ),
            }
            x.rest = !x.you;
            x.stop = true;
        } else if status == "paused" {
            let cut = tk.b("cut");
            let waited = tk.s("cut") == "wait";
            let safe = if total > 0 {
                say!(
                    self,
                    format!("{done} of {} finished, and all of it is saved.", tasks(l, total)),
                    format!("خلص {done} من {}، وكلها محفوظة.", tasks(l, total))
                )
            } else {
                say!(self, "Nothing was lost.", "ما ضاع شيء.")
            };
            // what stopped it then, and apart from it what stops it now
            let then = if waited {
                say!(
                    self,
                    "The app was closed while they waited, so they do not go on before you say so.",
                    "انقفل التطبيق وهم ينتظرون، فما يكملون إلا بأمرك."
                )
            } else if cut {
                say!(self, "The app was closed while they were working.", "انقفل التطبيق وهم يشتغلون.")
            } else {
                tk.s("why").to_string()
            };
            match &halt {
                Some(h) => {
                    let (head, text) = self.halted(h);
                    put(head, format!("{text} {then}"));
                }
                None => put(
                    if cut {
                        say!(self, "Welcome back. Go on?", "رجعت. نكمل؟")
                    } else {
                        say!(self, "The work is paused", "متوقف مؤقتاً")
                    },
                    if waited && tk.b("was") {
                        let now = say!(self, "Nothing known holds them back now.", "ما فيه الآن مانع معروف.");
                        // who is out says it better than that nothing stops them
                        let some = self.some_out();
                        format!("{} {then}{}", tk.s("was"), if some.is_empty() { format!(" {now}") } else { some })
                    } else {
                        format!("{then} {safe}{}", self.some_out())
                    },
                ),
            }
            x.stop = true;
            x.you = cut || halt.is_some();
        } else if status == "queued" && tk.b("after") {
            put(say!(self, "It waits for another task", "تنتظر مهمة ثانية"), {
                let t = tk.at("after").s("title");
                say!(
                    self,
                    format!("It begins by itself once “{t}” is done."),
                    format!("تبدأ وحدها أول ما تكتمل «{t}».")
                )
            });
        } else if status == "queued" {
            put(
                say!(self, "In line", "في الانتظار"),
                if r.b("shared") {
                    say!(
                        self,
                        "Another chat is working on the same project. They start when it finishes.",
                        "فيه شات ثاني يشتغل على نفس المشروع. يبدؤون لما يخلص."
                    )
                } else {
                    say!(self, "They start when the one before it is done.", "يبدؤون بها لما تخلص اللي قبلها.")
                },
            );
        } else if status == "running" {
            let (h, w) = self.at_work(tk, &busy, x.phase, &part);
            x.head = h;
            x.text = w;
        } else if let Some(q) = busy.first() {
            let (n, d) = (name(l, q.s("member")), self.job_words(q.s("kind")));
            put(format!("{n} {d}"), say!(self, "The answer changes no files.", "يرد عليك بدون ما يغيّر ملفات."));
        } else if status == "done" && tk.b("mode") {
            put(
                if tk.s("mode") == "review" {
                    say!(self, "The review is ready", "المراجعة جاهزة")
                } else {
                    say!(self, "They finished the discussion", "خلصوا النقاش")
                },
                say!(self, "The summary is in the talk. No file was changed.", "الخلاصة في المحادثة. ما تغيّر أي ملف."),
            );
            x.good = true;
        } else if status == "done" {
            let reqs = tk.l("reqs");
            let ok = reqs.iter().filter(|q| q.b("ok")).count();
            let tr = tk.at("trial");
            let tried = !tr.is_null() && !tr.b("skipped") && tr.l("faults").is_empty();
            let a = if reqs.is_empty() {
                say!(self, format!("Finished {}", tasks(l, done)), format!("خلص {}", tasks(l, done)))
            } else {
                say!(
                    self,
                    format!("{ok} of {} requirements met", reqs.len()),
                    format!("تحقق {ok} من {} متطلبات", reqs.len())
                )
            };
            put(
                say!(self, "Your project is ready", "مشروعك جاهز"),
                format!(
                    "{a}{}.",
                    if tried {
                        say!(self, ", and the page was tried with no errors", "، وانجرّبت الصفحة بلا أخطاء")
                    } else {
                        String::new()
                    }
                ),
            );
            x.good = true;
        } else if status == "cancelled" {
            put(
                say!(self, "The rest was cancelled", "انلغى الباقي"),
                if total > 0 {
                    say!(
                        self,
                        format!("{part} What was finished stays in your project."),
                        format!("{part} اللي خلص باقٍ في مشروعك.")
                    )
                } else {
                    say!(self, "Write a new request whenever you like.", "اكتب لهم طلباً جديداً متى ما تبي.")
                },
            );
        } else {
            put(
                say!(self, "The team is ready", "الفريق جاهز"),
                say!(
                    self,
                    "Write your first request below. They talk it over, then start.",
                    "اكتب أول طلب تحت، ويتناقشون فيه ثم يبدؤون."
                ),
            );
        }
        x.text = x.text.split_whitespace().collect::<Vec<_>>().join(" ");
        x
    }

    fn at_work(&self, t: &Value, busy: &[&Value], phase: u8, part: &str) -> (String, String) {
        let (l, r) = (self.lang, &self.room);
        let nil = Value::Null;
        let one = busy.first().copied().unwrap_or(&nil);
        let g = if busy.is_empty() { None } else { self.goal_of(one) };
        let goals = t.l("goals");
        let kind = one.s("kind");
        let n = name(l, one.s("member"));
        let two = |a: String, b: String| (a, b);
        let passed = ["spec", "plan"].contains(&kind)
            && !t.l("passed").is_empty()
            && !t.l("passed").iter().any(|m| m == one.s("member"));
        if r.at("turn").s("kind") == "test" {
            return two(
                say!(self, "The project's tests are running", "اختبارات المشروع شغالة"),
                say!(self, "On a temporary copy, for 5 minutes at most.", "على نسخة مؤقتة، وبحد 5 دقائق."),
            );
        }
        if r.at("turn").s("kind") == "try" {
            return two(
                say!(self, "They are trying the page", "يجرّبون الصفحة"),
                say!(
                    self,
                    "It opens in a hidden browser, as on a phone and a computer, and its buttons are pressed.",
                    "تنفتح في متصفح مخفي على الجوال والكمبيوتر، وتنضغط أزرارها."
                ),
            );
        }
        if passed {
            let p = name(l, t.l("passed").last().and_then(Value::as_str).unwrap_or(""));
            return two(
                if kind == "plan" {
                    say!(self, format!("{n} is writing the plan instead of {p}"), format!("{n} يكتب الخطة بدل {p}"))
                } else {
                    say!(
                        self,
                        format!("{n} is writing the requirements instead of {p}"),
                        format!("{n} يكتب المتطلبات بدل {p}")
                    )
                },
                say!(
                    self,
                    format!("{p} failed twice, so a teammate went on and nothing stopped."),
                    format!("تعثّر {p} مرتين، فكمّلها زميله بدون ما يوقف الشغل.")
                ),
            );
        }
        if r.b("auto") {
            return two(
                say!(self, "They have the project. Rest easy", "مستلمين المشروع، نم وأنت مرتاح"),
                say!(
                    self,
                    format!("They decide and go on alone, up to 6 tasks or until usage runs out. {part}"),
                    format!("يقررون ويكملون وحدهم، حتى 6 مهام أو لين تخلص الحصة. {part}")
                ),
            );
        }
        if busy.iter().any(|w| w.s("kind") == "study") {
            return two(
                say!(self, "They research before they start", "يبحثون قبل ما يبدؤون"),
                say!(
                    self,
                    "Each looks from another side, and the app opens every source itself to be sure.",
                    "كل واحد يبحث من زاوية، وبطريق يفتح كل مصدر بنفسه ويتأكد منه."
                ),
            );
        }
        if kind == "kit" {
            return two(
                say!(self, format!("{n} is checking the skills"), format!("{n} يفحص المهارات")),
                say!(
                    self,
                    "What suits your project was gathered, and it is read before anyone works with it. Anything wrong is taken out.",
                    "جمعوا المناسب لمشروعك، ويقرأها قبل ما يشتغل بها أحد. اللي فيها مشكلة تنشال."
                ),
            );
        }
        if let (Some(round), 0) = (self.clash(t), phase) {
            return two(
                say!(self, "They are working through a disagreement", "يناقشون اختلافهم"),
                if round > 2 {
                    say!(
                        self,
                        "Each explains the other's view before answering. They need nothing from you.",
                        "كل واحد يشرح رأي الثاني قبل ما يرد. ما يحتاجون منك شيئاً."
                    )
                } else {
                    say!(
                        self,
                        "They answer each other's objections. Nothing is written in the project yet.",
                        "يردون على اعتراض بعض. ما كتبوا شيئاً في المشروع بعد."
                    )
                },
            );
        }
        if kind == "sum" {
            return two(
                say!(self, format!("{n} is writing the summary"), format!("{n} يكتب الخلاصة")),
                say!(
                    self,
                    "What they agreed on, what they did not, and what they suggest.",
                    "وش اتفقوا عليه، ووش اختلفوا فيه، ووش يقترحون."
                ),
            );
        }
        if t.s("mode") == "review" && phase == 0 {
            return two(
                say!(self, "They are reviewing your project", "يراجعون مشروعك"),
                say!(
                    self,
                    "Each reads the files and writes what they find. No file is changed.",
                    "كل واحد يقرأ الملفات ويكتب ملاحظاته. ما يغيّرون أي ملف."
                ),
            );
        }
        if one.b("size") && t.l("opinions").is_empty() {
            return two(
                say!(self, format!("{n} is reading your request"), format!("{n} يقرأ طلبك")),
                say!(
                    self,
                    "First its size. What is clear starts at once, what is big gets talked over.",
                    "يحدد حجمه أول. الواضح يبدأ على طول، والكبير يتناقشون فيه."
                ),
            );
        }
        match phase {
            0 => {
                return two(
                    say!(self, "They are talking your idea over", "يتناقشون في فكرتك"),
                    say!(
                        self,
                        "Each gives an opinion, then they answer each other. Nothing is written in the project yet.",
                        "كل واحد يقول رأيه، ثم يردون على بعض. ما كتبوا شيئاً في المشروع بعد."
                    ),
                );
            }
            1 => {
                return two(
                    say!(self, "They are writing down what you asked for", "يسجلون تفاصيل طلبك"),
                    say!(
                        self,
                        "Every detail you wrote becomes a requirement, and is checked at the end.",
                        "كل تفصيل كتبته يصير متطلباً، ويُدقق في النهاية."
                    ),
                );
            }
            2 if !goals.is_empty() => {
                return two(
                    say!(self, "They are reviewing the plan", "يراجعون الخطة"),
                    say!(
                        self,
                        format!("{}, checked before anyone starts.", tasks(l, goals.len())),
                        format!("{}، ويتأكدون منها قبل ما يبدأ أحد.", tasks(l, goals.len()))
                    ),
                );
            }
            2 => {
                let k = t.l("reqs").len();
                return two(
                    say!(self, "They are dividing the work", "يوزعون المهام بينهم"),
                    say!(
                        self,
                        format!(
                            "{} taken from your words. They choose the best member for each task.",
                            words::count(k, "requirement was", "requirements were")
                        ),
                        format!(
                            "سجلوا {} من كلامك، ويختارون الأنسب لكل مهمة.",
                            nof(k, "متطلباً واحداً", "متطلبين", "متطلبات", "متطلباً")
                        )
                    ),
                );
            }
            4 if t.b("usable") => {
                return two(
                    say!(self, "The first version is ready", "النسخة الأولى جاهزة"),
                    say!(
                        self,
                        "You can open it now. They are checking what you asked for one by one, and fix what they find.",
                        "تقدر تفتحها الآن. يدققون متطلباتك واحداً واحداً، وإن طلع عيب يصلحونه."
                    ),
                );
            }
            4 => {
                return two(
                    say!(self, "They are checking what you asked for, one by one", "يدققون متطلباتك واحداً واحداً"),
                    say!(self, "Each needs proof from the file itself.", "كل متطلب يحتاج دليلاً من الملف نفسه."),
                );
            }
            _ => {}
        }
        let many = busy.iter().filter(|w| ["work", "draw", "check"].contains(&w.s("kind"))).count();
        let title = |n| g.map_or(String::new(), |g| brief(g.s("title"), n));
        if g.is_some_and(|g| g.b("fix")) && kind != "check" {
            let b = title(60);
            return two(
                say!(self, "The audit found a fault, and they are fixing it", "لقى التدقيق عيباً، ويصلحونه"),
                if t.b("usable") {
                    say!(
                        self,
                        format!("“{b}”. The first version still opens as it is."),
                        format!("«{b}». النسخة الأولى تنفتح كما هي.")
                    )
                } else {
                    say!(self, format!("“{b}”."), format!("«{b}»."))
                },
            );
        }
        if many > 1 {
            return two(
                say!(
                    self,
                    format!("They are working on {} at once", tasks(l, many)),
                    format!("يشتغلون على {} مع بعض", tasks(l, many))
                ),
                say!(self, format!("{part} Each in a file of their own."), format!("{part} كل واحد في ملفه.")),
            );
        }
        if let Some(g) = g.filter(|g| g.b("tries") && kind != "check") {
            let (b, k) = (title(40), g.n("tries") as i64 + 1);
            return two(
                say!(
                    self,
                    format!("“{b}” had remarks, and they are fixing them"),
                    format!("لقوا ملاحظات في «{b}»، ويصلحونها")
                ),
                say!(self, format!("Try {k} of 3. {part}"), format!("المحاولة {k} من 3. {part}")),
            );
        }
        if kind == "check" {
            let b = title(44);
            let other = g.map_or("", owner) != one.s("member");
            return two(
                say!(self, format!("They are checking “{b}”"), format!("يراجعون «{b}»")),
                format!(
                    "{part} {}",
                    if other {
                        say!(self, "Nobody checks their own work.", "ولا أحد يراجع شغله بنفسه.")
                    } else {
                        String::new()
                    }
                ),
            );
        }
        two(
            if g.is_some() {
                let b = title(48);
                say!(self, format!("They are making “{b}”"), format!("يجهّزون «{b}»"))
            } else {
                say!(self, "They are working", "ينفذون")
            },
            say!(self, format!("{part} The rest goes on."), format!("{part} والباقي ماشي.")),
        )
    }
    /// The round of a disagreement that is still open.
    fn clash(&self, t: &Value) -> Option<i64> {
        let d = t.l("debate");
        if !t.l("goals").is_empty() || d.is_empty() {
            return None;
        }
        let no: Vec<&str> = IDS
            .into_iter()
            .filter(|id| d.iter().rev().find(|x| x.s("member") == *id).is_some_and(|x| x.at("ok") == false))
            .collect();
        let a = d.iter().rev().find(|x| no.contains(&x.s("member")))?;
        if !d.iter().chain(t.l("opinions")).any(|x| x.s("member") != a.s("member")) {
            return None;
        }
        d.iter().map(|x| x.n("round") as i64).max()
    }
}
/// English starts a line with a capital letter.
pub fn capital(l: Lang, s: String) -> String {
    let s = if l == Lang::En { s.strip_prefix("is ").map(String::from).unwrap_or(s) } else { s };
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const NOW: i64 = 1_766_620_800_000;
    const HOUR: i64 = 3_600_000;

    /// A project all three work in, with the task as it is saved.
    fn known(lang: Lang, task: Value, now: Value, out: &[(&str, Value)]) -> Known {
        let member = |m: &str| {
            let o = out.iter().find(|x| x.0 == m).map_or(Value::Null, |x| x.1.clone());
            json!({ "mode": "account", "out": o })
        };
        Known {
            home: json!({ "members": IDS.map(|m| (m, member(m))).into_iter().collect::<std::collections::HashMap<_, _>>() }),
            status: json!(
                IDS.map(|m| (m, json!({ "installed": true, "ready": true })))
                    .into_iter()
                    .collect::<std::collections::HashMap<_, _>>()
            ),
            usage: json!({}),
            room: json!({ "id": "r", "team": IDS, "tasks": [task], "now": now }),
            lang,
            offline: false,
            now: NOW,
        }
    }
    fn paused(more: Value) -> Value {
        let mut t = json!({ "id": "t", "status": "paused", "goals": [{ "id": "g", "status": "done" }, { "id": "h", "status": "todo" }] });
        t.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        t
    }
    fn used(known: bool) -> Vec<(&'static str, Value)> {
        IDS.map(|m| (m, json!({ "until": NOW + 2 * HOUR, "cause": "usage", "known": known, "sure": known }))).to_vec()
    }
    fn nobody(known: bool) -> Value {
        json!({ "can": false, "again": !known, "back": NOW + 2 * HOUR, "known": known })
    }

    #[test]
    fn nobody_is_called_ready_while_all_are_out_of_usage() {
        for l in [Lang::Ar, Lang::En] {
            for cut in ["wait", "work"] {
                let k = known(l, paused(json!({ "cut": cut, "was": "وصل إلى الحد." })), nobody(false), &used(false));
                let x = k.scene();
                assert_eq!((x.halt, x.again, x.you), ("usage", true, true));
                assert!(!x.text.contains(l.t("Nothing known holds", "مانع معروف")), "{}", x.text);
                assert!(x.text.contains(l.t("When it renews is not known", "موعد التجدد غير متاح")), "{}", x.text);
                let then = if cut == "wait" {
                    l.t("while they waited", "وهم ينتظرون")
                } else {
                    l.t("while they were working", "وهم يشتغلون")
                };
                assert!(x.text.contains(then), "{}", x.text);
                for m in IDS {
                    assert_eq!(k.stands(m), "out");
                    assert_eq!(k.seat(m, &x).mood, "sleep");
                }
            }
        }
    }
    #[test]
    fn a_known_renewal_is_told_and_offers_no_useless_try() {
        for l in [Lang::Ar, Lang::En] {
            let x = known(l, paused(json!({ "cut": "work" })), nobody(true), &used(true)).scene();
            assert!(x.text.contains(&when(l, NOW + 2 * HOUR)), "{}", x.text);
            assert_eq!((x.halt, x.again), ("usage", false));
        }
    }
    #[test]
    fn usage_that_came_back_keeps_what_happened_and_can_go_on() {
        for l in [Lang::Ar, Lang::En] {
            let k = known(l, paused(json!({ "cut": "wait", "was": "وصل إلى الحد." })), json!({ "can": true }), &[]);
            let x = k.scene();
            assert_eq!(x.halt, "");
            assert!(
                x.text.contains("وصل إلى الحد.")
                    && x.text.contains(l.t("Nothing known holds them back", "ما فيه الآن مانع معروف")),
                "{}",
                x.text
            );
            assert_ne!(k.stands("claude"), "out");
        }
    }
    #[test]
    fn one_that_is_out_leaves_the_work_to_the_others() {
        for l in [Lang::Ar, Lang::En] {
            let k = known(l, paused(json!({ "why": "أوقفته أنت." })), json!({ "can": true }), &used(false)[..1]);
            let x = k.scene();
            assert_eq!(x.halt, "");
            assert_eq!((k.stands(IDS[0]), k.stands(IDS[1])), ("out", "ready"));
            assert!(x.text.contains(l.t("the others take over", "ينفذها الباقون")), "{}", x.text);
            assert!(k.seat(IDS[0], &x).mood == "sleep" && k.seat(IDS[1], &x).mood != "sleep");
        }
    }
    #[test]
    fn a_sign_in_that_is_missing_comes_before_the_usage() {
        for l in [Lang::Ar, Lang::En] {
            let mut out = used(false);
            out[1].1["cause"] = json!("login");
            let k = known(l, paused(json!({})), nobody(false), &out);
            let x = k.scene();
            assert_eq!((x.halt, x.who.as_slice()), ("login", &[IDS[1].to_string()][..]));
            assert_eq!(k.stands(IDS[1]), "login");
        }
    }
    #[test]
    fn a_share_is_not_shown_beside_used_up() {
        for l in [Lang::Ar, Lang::En] {
            let mut out = used(true);
            out[1].1["cause"] = json!("floor");
            let mut k = known(l, paused(json!({})), nobody(true), &out);
            let w = json!({ "windows": [{ "name": "5 ساعات", "left": 20.0, "resets": NOW + 2 * HOUR }] });
            k.usage = json!(IDS.map(|m| (m, w.clone())).into_iter().collect::<std::collections::HashMap<_, _>>());
            let x = k.scene();
            assert_eq!(k.seat(IDS[0], &x).left, None);
            assert_eq!(k.seat(IDS[1], &x).left, Some(20.0));
            for m in &mut out {
                m.1["cause"] = json!("floor");
            }
            let x = known(l, paused(json!({})), nobody(true), &out).scene();
            assert!(x.text.contains(l.t("the limit you set", "الحد اللي وضعته")), "{}", x.text);
        }
    }
    #[test]
    fn a_plan_that_waits_says_when_nobody_can_begin_it() {
        for l in [Lang::Ar, Lang::En] {
            let mut t = paused(json!({}));
            t["status"] = json!("approve");
            let x = known(l, t, nobody(true), &used(true)).scene();
            assert_eq!(x.halt, "usage");
            assert!(x.text.contains(&when(l, NOW + 2 * HOUR)), "{}", x.text);
        }
    }
    #[test]
    fn an_answer_that_is_out_of_date_holds_nobody() {
        let mut out = used(true);
        out.iter_mut().for_each(|o| o.1["until"] = json!(NOW - 1));
        let k = known(Lang::En, paused(json!({})), json!({ "can": true }), &out);
        assert!(IDS.iter().all(|m| k.stands(m) == "ready"));
    }
}
