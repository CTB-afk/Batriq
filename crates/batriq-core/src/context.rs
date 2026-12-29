//! What the team knows about one project, put together from the saved chats of that project every time it is needed. Nothing is stored twice:
//! tasks, requirements, decisions, files and errors stay where the engine wrote them. Only the owner's limits (what must not be touched) are kept here by name.
use crate::model::{GoalState, Limit, Room, Task, TaskState, Who};
use crate::text::short;
use indexmap::IndexMap;
use serde::Serialize;

/// A limit names files or folders (`src/old/`). Returns the limit this file falls under.
pub fn locked_by<'a>(limits: &'a [Limit], file: &str) -> Option<&'a Limit> {
    let f = file.to_lowercase();
    if f.is_empty() {
        return None;
    }
    limits.iter().find(|l| {
        l.files.iter().any(|x| {
            let x = x.to_lowercase();
            if x.ends_with('/') { f.starts_with(&x) } else { f == x || f.starts_with(&format!("{x}/")) }
        })
    })
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Before {
    pub text: String,
    pub status: TaskState,
    pub at: String,
    pub done: usize,
    pub total: usize,
    pub result: String,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Open {
    pub text: String,
    pub note: String,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Decision {
    pub text: String,
    pub why: String,
    pub at: String,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Wrote {
    pub file: String,
    pub by: Option<Who>,
    pub title: String,
    pub at: String,
    pub times: usize,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Problem {
    pub what: String,
    #[serde(rename = "where")]
    pub place: String,
    pub cause: String,
    pub fix: String,
    pub solved: bool,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Context {
    pub limits: Vec<Limit>,
    pub tasks: Vec<Before>,
    pub met: Vec<String>,
    pub open: Vec<Open>,
    pub decisions: Vec<Decision>,
    pub files: Vec<Wrote>,
    pub problems: Vec<Problem>,
}
/// `rooms`: every chat of this project. `now`: the task being worked on, which already knows itself.
pub fn context_of(rooms: &[&Room], now: Option<&str>) -> Context {
    let mut old: Vec<&Task> = rooms.iter().flat_map(|r| &r.tasks).filter(|t| Some(t.id.as_str()) != now).collect();
    old.sort_by(|a, b| a.at.cmp(&b.at));
    let mut made: Vec<_> = rooms.iter().flat_map(|r| &r.made).collect();
    made.sort_by(|a, b| a.at.cmp(&b.at));
    let mut files: IndexMap<&str, Wrote> = IndexMap::new();
    for m in made {
        let times = files.get(m.file.as_str()).map_or(0, |f| f.times) + 1;
        files.insert(
            &m.file,
            Wrote { file: m.file.clone(), by: m.by, title: short(&m.title, 90), at: m.at.clone(), times },
        );
    }
    let mut files: Vec<Wrote> = files.into_values().collect();
    files.sort_by(|a, b| b.at.cmp(&a.at));
    let mut decisions = vec![];
    for t in &old {
        let mut add =
            |text: String, why: &str| decisions.push(Decision { text, why: why.to_string(), at: t.at.clone() });
        t.agreed.iter().flatten().for_each(|x| add(x.clone(), ""));
        t.disputes.iter().flatten().for_each(|d| add(format!("{}: {}", d.point, d.ruling), &d.why));
        t.answered
            .iter()
            .flatten()
            .for_each(|a| add(format!("{} {}", a.text, a.pick), if a.by == "user" { "جواب صاحب المشروع" } else { "" }));
        t.decisions.iter().for_each(|x| add(x.clone(), ""));
    }
    let ended = |t: &Task| matches!(t.status, TaskState::Done | TaskState::Attention);
    Context {
        limits: rooms.iter().flat_map(|r| r.limits.clone()).collect(),
        tasks: old
            .iter()
            .map(|t| Before {
                text: t.text.clone(),
                status: t.status,
                at: t.at.clone(),
                done: t.goals.iter().filter(|g| g.status == GoalState::Done).count(),
                total: t.goals.len(),
                result: short(&t.report, 260),
            })
            .collect(),
        met: old
            .iter()
            .flat_map(|t| t.reqs.iter().flatten().filter(|q| q.ok == Some(true)).map(|q| q.text.clone()))
            .collect(),
        open: old
            .iter()
            .filter(|t| t.status != TaskState::Cancelled)
            .flat_map(|t| {
                t.reqs
                    .iter()
                    .flatten()
                    .filter(|q| q.ok != Some(true) && (q.ok == Some(false) || !ended(t)))
                    .map(|q| Open { text: q.text.clone(), note: q.note.clone() })
            })
            .collect(),
        decisions,
        files,
        problems: old
            .iter()
            .flat_map(|t| &t.slips)
            .map(|s| Problem {
                what: s.what.clone(),
                place: s.place.clone(),
                cause: s.cause.clone(),
                fix: s.fix.clone(),
                solved: s.solved,
            })
            .collect(),
    }
}
fn state(s: TaskState) -> &'static str {
    match s {
        TaskState::Done => "اكتملت",
        TaskState::Attention => "انتهت وبقي فيها نقص",
        TaskState::Paused => "متوقفة",
        TaskState::Cancelled => "ألغاها صاحب المشروع، فلا تكملوها",
        TaskState::Queued => "في الانتظار",
        TaskState::Running => "جارية",
        TaskState::Approve => "تنتظر موافقته على الخطة",
    }
}
pub fn limit_lines(limits: &[Limit]) -> String {
    let line = |(i, l): (usize, &Limit)| {
        let files =
            if l.files.is_empty() { String::new() } else { format!(" (الملفات: {})", l.files.join("، ")) };
        format!("L{}. {}{files}{}", i + 1, l.text, if l.only.is_some() { " (لهذه المهمة فقط)" } else { "" })
    };
    limits.iter().enumerate().map(line).collect::<Vec<_>>().join("\n")
}
fn last<T>(l: &[T], n: usize) -> &[T] {
    &l[l.len().saturating_sub(n)..]
}
fn when(ok: bool, s: impl FnOnce() -> String) -> String {
    if ok { s() } else { String::new() }
}
/// The newest of each kind, within a budget: whoever plans needs all of it, whoever writes one file needs the limits and the errors.
pub fn context_text(c: &Context, brief: bool) -> String {
    let block = |head: &str, lines: Vec<String>| when(!lines.is_empty(), || format!("{head}\n{}", lines.join("\n")));
    let limits = when(!c.limits.is_empty(), || {
        format!(
            "ممنوع تغييره أو فعله، بكلام صاحب المشروع. التطبيق يمنع تعديل الملفات المذكورة:\n{}",
            limit_lines(&c.limits)
        )
    });
    let problem = |p: &Problem| {
        let cause = when(!p.cause.is_empty(), || format!(". السبب: {}", short(&p.cause, 140)));
        let fix = if p.solved {
            format!(". الحل: {}", short(if p.fix.is_empty() { "عُدّل ثم قُبل" } else { &p.fix }, 140))
        } else {
            ". لم يُحل".into()
        };
        format!("- {}{cause}{fix}", short(&p.what, 180))
    };
    let choice = |d: &Decision| {
        format!("- {}{}", short(&d.text, 200), when(!d.why.is_empty(), || format!(". السبب: {}", short(&d.why, 140))))
    };
    let parts = if brief {
        vec![
            limits,
            block("قرارات سابقة في هذا المشروع، حافظ عليها:", last(&c.decisions, 6).iter().map(choice).collect()),
            block("أخطاء ظهرت فيه من قبل:", last(&c.problems, 5).iter().map(problem).collect()),
        ]
    } else {
        let task = |t: &Before| {
            let count = when(t.total > 0, || format!("، {} من {}", t.done, t.total));
            format!(
                "- {} ({}{count}){}",
                short(&t.text, 220),
                state(t.status),
                when(!t.result.is_empty(), || format!(". {}", t.result))
            )
        };
        let open = |x: &Open| {
            format!("- {}{}", short(&x.text, 160), when(!x.note.is_empty(), || format!(" ({})", short(&x.note, 100))))
        };
        let file = |f: &Wrote| {
            format!("- {}: {}{}", f.file, f.title, when(f.times > 1, || format!(" (عُدّل {} مرات)", f.times)))
        };
        vec![
            limits,
            block("المهام السابقة:", last(&c.tasks, 8).iter().map(task).collect()),
            block(
                "القرارات وأسبابها، حافظوا عليها ما لم يغيّرها طلبه الجديد:",
                last(&c.decisions, 14).iter().map(choice).collect(),
            ),
            block(
                "متطلبات تحققت، فلا تكسروها ولا تعيدوا عملها:",
                last(&c.met, 16).iter().map(|x| format!("- {}", short(x, 140))).collect(),
            ),
            block("متطلبات لم تتحقق بعد:", last(&c.open, 12).iter().map(open).collect()),
            block("ملفات كتبها الفريق، الأحدث أولاً:", c.files.iter().take(16).map(file).collect()),
            block("مشاكل ظهرت وكيف حُلت:", last(&c.problems, 8).iter().map(problem).collect()),
        ]
    };
    let text = parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n");
    when(!text.is_empty(), || {
        format!(
            "<project_context>\nسياق هذا المشروع من سجل التطبيق. لا تطلب من صاحبه شرحه من جديد، وطلبه الحالي أهم منه:\n{text}\n</project_context>"
        )
    })
}
