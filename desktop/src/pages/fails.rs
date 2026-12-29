//! Turns that brought nothing, each kind of them said once: who, at what, how often, why, and when it is tried again.
//! The talk keeps every one of its messages. They are matched with the record of the turns, and nothing is guessed.
use super::*;
use batriq_core::text::len;
use batriq_core::words::{IDS, brief, moment, time};

/// One try that failed: its message, the reason in it, how long it took and when it ended.
struct Try<'a> {
    message: &'a Value,
    why: &'a str,
    ms: i64,
    end: i64,
}
/// The same member at the same step, with no success of anybody in between.
pub struct Fail<'a> {
    task: &'a Value,
    kind: &'a str,
    goal: &'a str,
    who: &'a str,
    all: Vec<Try<'a>>,
}
fn end_of(x: &Value) -> i64 {
    moment(x.at("at")).unwrap_or(0) + x.n("ms") as i64
}
/// The reason, when the message says this one and nothing after it. The record keeps only the beginning of a long one.
fn reason<'a>(text: &'a str, why: &str) -> Option<&'a str> {
    let at = text.find(why).filter(|_| !why.is_empty())?;
    let (head, own) = text.split_at(at);
    ((head.is_empty() || head.ends_with(": ")) && (own == why || len(why) >= 199)).then_some(own)
}
/// Every failure the talk tells of and the record of its turns knows.
pub fn all(room: &Value) -> Vec<Fail<'_>> {
    let failed = |t: &Value| t.l("clock").iter().any(|x| !x.b("ok"));
    if !room.l("tasks").iter().any(failed) {
        return vec![];
    }
    let mut said: Vec<(i64, &Value)> = (room.l("messages").iter())
        .filter(|m| !IDS.contains(&m.s("from")) && m.s("from") != "user")
        .filter_map(|m| Some((moment(m.at("at"))?, m)))
        .collect();
    let mut out: Vec<Fail> = vec![];
    for task in room.l("tasks") {
        // the failures that a success has not closed yet
        let mut open: Vec<usize> = vec![];
        for x in task.l("clock") {
            let (kind, goal, who, end) = (x.s("k"), x.s("g"), x.s("m"), end_of(x));
            if x.b("ok") {
                open.retain(|i| (out[*i].kind, out[*i].goal) != (kind, goal));
                continue;
            }
            // the message is written the moment the turn ends
            let mine = |(at, m): &(i64, &Value)| (at - end).abs() < 3000 && reason(m.s("text"), x.s("why")).is_some();
            let Some(i) = said.iter().position(mine).filter(|_| IDS.contains(&who)) else { continue };
            let message = said.remove(i).1;
            let why = reason(message.s("text"), x.s("why")).unwrap_or_default();
            let one = Try { message, why, ms: x.n("ms") as i64, end };
            match open.iter().find(|i| (out[**i].kind, out[**i].goal, out[**i].who) == (kind, goal, who)) {
                Some(i) => out[*i].all.push(one),
                None => {
                    open.push(out.len());
                    out.push(Fail { task, kind, goal, who, all: vec![one] });
                }
            }
        }
    }
    out
}
/// What the last turn of this member failed at, when nothing came from him since.
pub fn stuck_at<'a>(task: &'a Value, who: &str) -> Option<(&'a str, &'a str)> {
    let last = task.l("clock").iter().filter(|x| x.s("m") == who).max_by_key(|x| end_of(x))?;
    (!last.b("ok")).then(|| (last.s("k"), last.s("g")))
}
/// The step, as it is said after «failed at».
pub fn step(l: Lang, task: &Value, kind: &str, goal: &str) -> String {
    let title = task.l("goals").iter().find(|g| !goal.is_empty() && g.s("id") == goal).map(|g| brief(g.s("title"), 44));
    if let Some(b) = title {
        return match kind {
            "check" => say!(l, "reviewing “{b}”", "مراجعة «{b}»"),
            "draw" => say!(l, "drawing “{b}”", "رسم «{b}»"),
            "decide" => say!(l, "deciding “{b}”", "حسم «{b}»"),
            _ => say!(l, "“{b}”", "«{b}»"),
        };
    }
    match kind {
        "study" => l.t("the research", "البحث"),
        "opinion" => l.t("its opinion", "إعطاء رأيه"),
        "debate" => l.t("the discussion", "النقاش"),
        "spec" => l.t("writing down what you asked for", "كتابة متطلباتك"),
        "kit" => l.t("checking the skills", "فحص المهارات"),
        "plan" => l.t("dividing the work", "توزيع المهام"),
        "review" => l.t("reviewing the plan", "مراجعة الخطة"),
        "report" => l.t("the final audit", "التدقيق الأخير"),
        "sum" => l.t("writing the summary", "كتابة الخلاصة"),
        _ => l.t("its turn", "دوره"),
    }
    .into()
}
impl<'a> Fail<'a> {
    pub fn messages(&self) -> impl Iterator<Item = &'a Value> + '_ {
        self.all.iter().map(|x| x.message)
    }
    /// The message whose place in the talk the line takes: the newest.
    pub fn place(&self) -> &'a str {
        self.all.last().map_or("", |x| x.message.s("id"))
    }
    /// It keeps its name while more of them come.
    pub fn key(&self) -> String {
        format!("fail-{}", self.all.first().map_or("", |x| x.message.s("id")))
    }
    fn last(&self) -> i64 {
        self.all.last().map_or(0, |x| x.end)
    }
    pub fn title(&self, l: Lang) -> String {
        let (who, n) = (name(l, self.who), self.all.len());
        let at = step(l, self.task, self.kind, self.goal);
        match n {
            1 => say!(l, "{who} failed at {at}", "تعثّر {who} في {at}"),
            2 => say!(l, "{who} failed twice at {at}", "تعثّر {who} مرتين في {at}"),
            3..=10 => say!(l, "{who} failed {n} times at {at}", "تعثّر {who} {n} مرات في {at}"),
            _ => say!(l, "{who} failed {n} times at {at}", "تعثّر {who} {n} مرة في {at}"),
        }
    }
    /// Why, how long it took, and when it is tried again. Of the last, only what is known is said.
    pub fn note(&self, k: &Known) -> String {
        let l = k.lang;
        let why = self.all.last().map_or("", |x| x.why);
        let why = said(l, talk::opening(why).as_deref().unwrap_or(why).trim());
        let same = self.all.iter().all(|x| x.why == self.all[0].why);
        let mut out = if same { why } else { say!(l, "The last reason: {why}", "آخر سبب: {why}") };
        let ms: i64 = self.all.iter().map(|x| x.ms).sum();
        let mut more = vec![];
        if ms > 5000 {
            let t = crate::rows::clock(ms);
            more.push(say!(l, "Took {t}", "أخذ {t}"));
        }
        more.extend(self.again(k));
        if !more.is_empty() {
            out += &format!("\n{}", more.join(" · "));
        }
        out
    }
    fn again(&self, k: &Known) -> Option<String> {
        let (l, now, last) = (k.lang, k.now, self.last());
        let him = |who: &str| who == self.who;
        let busy = k
            .working()
            .into_iter()
            .find(|q| (q.s("task"), q.s("kind"), q.s("goal")) == (self.task.s("id"), self.kind, self.goal));
        if let Some(q) = busy {
            let n = name(l, q.s("member"));
            return Some(if him(q.s("member")) {
                l.t("It is being tried again now", "يُعاد الآن").into()
            } else {
                say!(l, "{n} is trying it now", "يحاولها {n} الآن")
            });
        }
        let next = self.task.l("clock").iter().find(|x| {
            (x.s("k"), x.s("g")) == (self.kind, self.goal) && moment(x.at("at")).is_some_and(|at| at >= last - 1000)
        });
        if let Some(x) = next {
            let (n, at) = (name(l, x.s("m")), time(l, moment(x.at("at"))?));
            return Some(if him(x.s("m")) {
                say!(l, "Tried again at {at}", "أُعيد {at}")
            } else {
                say!(l, "{n} took it over at {at}", "تولّاها {n} {at}")
            });
        }
        let t = self.task;
        if t.s("status") == "paused" && t.n("resumeAt") > now as f64 {
            let at = when(l, t.n("resumeAt") as i64);
            return Some(say!(l, "Tried again {at}", "يُعاد {at}"));
        }
        let out = k.home.at("members").at(self.who).at("out");
        if ["running", "paused"].contains(&t.s("status")) && out.n("until") > now as f64 {
            let (n, at) = (name(l, self.who), when(l, out.n("until") as i64));
            return Some(say!(l, "{n} can be asked again {at}", "يُطلب من {n} مرة ثانية {at}"));
        }
        None
    }
    /// One line. A press opens every one of them, as it was said.
    pub fn line(&self, s: &mut Sheet, c: &Ctx) {
        let from = s.rows.len();
        s.fold_with(&self.key(), self.title(c.l), self.note(c.k), false, |s| {
            self.messages().for_each(|m| talk::message(s, c, m));
        });
        s.rows[from].side(time(c.l, self.last()), "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(s: i64) -> String {
        batriq_core::when::iso(1_800_000_000_000 + s * 1000)
    }
    fn turn(who: &str, kind: &str, from: i64, took: i64, why: &str) -> Value {
        json!({ "k": kind, "m": who, "at": at(from), "ms": took * 1000, "ok": why.is_empty(), "why": batriq_core::text::head(why, 200) })
    }
    fn says(id: &str, when: i64, text: &str) -> Value {
        json!({ "id": id, "from": "app", "text": text, "at": at(when) })
    }
    fn known(room: Value) -> Known {
        let (home, status, usage) = (json!({}), json!({}), json!({}));
        Known { home, status, usage, room, lang: Lang::Ar, offline: false, now: 1_800_000_900_000 }
    }
    fn room(clock: &[Value], messages: &[Value]) -> Value {
        json!({ "tasks": [{ "id": "t", "status": "running", "clock": clock }], "messages": messages })
    }

    #[test]
    fn the_same_step_that_fails_again_is_one_line() {
        let long = format!("في الخطة هدف ناقص. {}.", "الهدف 7 بلا ملف؛ ".repeat(30));
        let r = room(
            &[
                turn("claude", "plan", 0, 100, "في الخطة هدف ناقص."),
                turn("claude", "plan", 105, 60, &long),
                turn("chatgpt", "plan", 170, 30, "لم يرد ChatGPT خلال الوقت المحدد."),
            ],
            &[
                says("a", 100, "تعثّر دور Claude: في الخطة هدف ناقص."),
                says("x", 101, "كلام ثانٍ."),
                says("b", 165, &format!("تعثّر دور Claude: {long}")),
                says("c", 200, "تعثّر دور ChatGPT: لم يرد ChatGPT خلال الوقت المحدد."),
            ],
        );
        let l = all(&r);
        let ids: Vec<Vec<&str>> = l.iter().map(|f| f.messages().map(|m| m.s("id")).collect()).collect();
        assert_eq!(ids, [vec!["a", "b"], vec!["c"]], "nothing that failed is left out, and nothing else is taken");
        assert_eq!((l[0].place(), l[0].key().as_str()), ("b", "fail-a"));
        assert_eq!(l[0].title(Lang::Ar), "تعثّر Claude مرتين في توزيع المهام");
        assert_eq!(l[1].title(Lang::En), "ChatGPT failed at dividing the work");
        let k = known(r.clone());
        let note = l[0].note(&k);
        assert!(note.starts_with("آخر سبب: في الخطة هدف ناقص."), "{note}");
        assert!(note.contains("أخذ 2:40 · تولّاها ChatGPT"), "{note}");
        assert!(note.chars().count() < 300, "a long reason is begun, not written whole: {note}");
    }
    #[test]
    fn a_success_or_another_step_begins_a_new_line() {
        let why = "الرد ليس بالصيغة المطلوبة.";
        let r = room(
            &[
                turn("gemini", "work", 0, 10, why),
                turn("gemini", "work", 20, 10, ""),
                turn("gemini", "work", 40, 10, why),
                turn("gemini", "check", 60, 10, why),
            ],
            &[10, 50, 70].map(|n| says(&n.to_string(), n, &format!("تعثّر دور Gemini: {why}"))),
        );
        assert_eq!(all(&r).iter().map(Fail::place).collect::<Vec<_>>(), ["10", "50", "70"]);
    }
    #[test]
    fn what_the_record_does_not_know_stays_as_it_was_said() {
        let why = "انقطع الاتصال.";
        // another reason, words after the reason, and another time
        let r = room(
            &[turn("claude", "plan", 0, 10, why)],
            &[
                says("a", 10, "تعثّر دور Claude: سبب ثانٍ."),
                says("b", 10, "لم ينشئ Claude الصورة هنا: انقطع الاتصال. صارت تنتظرك في الموقع."),
                says("c", 90, "تعثّر دور Claude: انقطع الاتصال."),
            ],
        );
        assert!(all(&r).is_empty());
        assert!(all(&json!({ "messages": [says("a", 1, "أهلاً")] })).is_empty());
    }
    #[test]
    fn when_it_is_tried_again_is_said_only_when_it_is_known() {
        let why = "انقطع الاتصال.";
        let r = room(&[turn("claude", "plan", 0, 10, why)], &[says("a", 10, &format!("تعثّر دور Claude: {why}"))]);
        let note = |r: &Value, home: Value| {
            let k = Known { home, ..known(r.clone()) };
            all(&k.room)[0].note(&k)
        };
        assert_eq!(note(&r, json!({})), "انقطع الاتصال.\nأخذ 0:10", "nothing is made up");
        let mut now = r.clone();
        now["turn"] = json!({ "id": "q", "status": "running", "kind": "plan", "task": "t", "member": "claude" });
        assert!(note(&now, json!({})).ends_with("يُعاد الآن"));
        now["turn"]["member"] = json!("gemini");
        assert!(note(&now, json!({})).ends_with("يحاولها Gemini الآن"));
        let out = json!({ "members": { "claude": { "out": { "until": 1_800_001_800_000_i64 } } } });
        assert!(note(&r, out).contains("يُطلب من Claude مرة ثانية"));
        let mut later = r;
        later["tasks"][0]["status"] = json!("paused");
        later["tasks"][0]["resumeAt"] = json!(1_800_001_800_000_i64);
        assert!(note(&later, json!({})).contains(" · يُعاد "));
    }
    #[test]
    fn only_the_last_turn_says_that_he_is_stuck() {
        let mut t = json!({ "clock": [turn("claude", "debate", 0, 10, ""), turn("claude", "plan", 20, 10, "سبب.")] });
        assert_eq!(stuck_at(&t, "claude"), Some(("plan", "")));
        assert_eq!(stuck_at(&t, "gemini"), None);
        t["clock"].as_array_mut().unwrap().push(turn("claude", "plan", 40, 10, ""));
        assert_eq!(stuck_at(&t, "claude"), None);
    }
}
