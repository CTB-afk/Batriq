//! What is saved about a project: the room, its tasks, their goals, and each turn of a member.
//! Every name is the one the first version wrote, so its data is read as it is. A field this program does not know is kept in `more`, never dropped.
use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

pub type More = Map<String, Value>;

/// Left out when it says nothing.
pub(crate) fn bare<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}
/// The first version sometimes wrote `null` where a list or a word belongs.
pub(crate) fn soft<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    match Value::deserialize(d)? {
        Value::Null => Ok(T::default()),
        v => serde_json::from_value(v).map_err(serde::de::Error::custom),
    }
}

/// Who did something: a member, the owner, or the app itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Who {
    Claude,
    Chatgpt,
    Gemini,
    User,
    App,
    /// All of them together.
    Team,
}
impl Who {
    pub const MEMBERS: [Who; 3] = [Who::Claude, Who::Chatgpt, Who::Gemini];
    pub fn id(self) -> &'static str {
        match self {
            Who::Claude => "claude",
            Who::Chatgpt => "chatgpt",
            Who::Gemini => "gemini",
            Who::User => "user",
            Who::App => "app",
            Who::Team => "team",
        }
    }
    pub fn member(self) -> bool {
        Self::MEMBERS.contains(&self)
    }
    /// He works on this computer and sends nothing out.
    pub fn here(self) -> bool {
        matches!(self, Who::User | Who::App | Who::Team)
    }
    /// A member by his id. Anything else is nobody.
    pub fn read(id: &str) -> Option<Who> {
        Self::MEMBERS.into_iter().find(|m| m.id() == id)
    }
}

/// Where a task is. The ways from one to another are in `may_become`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskState {
    #[default]
    Queued,
    Running,
    /// The plan waits for the owner's yes.
    Approve,
    Paused,
    Done,
    /// Finished, and something needs the owner's eyes.
    Attention,
    Cancelled,
}
impl TaskState {
    /// Every change the engine makes, and no other.
    pub fn may_become(self, to: TaskState) -> bool {
        use TaskState::*;
        self == to
            || match self {
                Queued => matches!(to, Running | Paused | Cancelled),
                Running => matches!(to, Paused | Approve | Done | Attention | Queued),
                Approve => matches!(to, Queued | Paused | Cancelled),
                Paused => matches!(to, Queued | Cancelled),
                Done => matches!(to, Attention),
                Attention => matches!(to, Queued | Done | Cancelled),
                Cancelled => false,
            }
    }
    pub fn over(self) -> bool {
        matches!(self, TaskState::Done | TaskState::Attention | TaskState::Cancelled)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalState {
    #[default]
    Todo,
    Check,
    Done,
    NeedsYou,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Chat,
    Opinion,
    Study,
    Debate,
    Spec,
    Kit,
    Plan,
    Review,
    Work,
    Draw,
    Check,
    Report,
    Decide,
    Next,
    Try,
    /// The project's own tests are running.
    Test,
    /// The app walks what is handed over.
    Walk,
    /// What a talk or a review came to, in one text.
    Sum,
}
impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::Chat => "chat",
            Kind::Opinion => "opinion",
            Kind::Study => "study",
            Kind::Debate => "debate",
            Kind::Spec => "spec",
            Kind::Kit => "kit",
            Kind::Plan => "plan",
            Kind::Review => "review",
            Kind::Work => "work",
            Kind::Draw => "draw",
            Kind::Check => "check",
            Kind::Report => "report",
            Kind::Decide => "decide",
            Kind::Sum => "sum",
            Kind::Next => "next",
            Kind::Try => "try",
            Kind::Walk => "walk",
            Kind::Test => "test",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TurnState {
    #[default]
    Running,
    /// Waiting for a reply from a website.
    Browser,
    Failed,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GoalType {
    #[default]
    File,
    Image,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Art {
    Reference,
    Pick,
    System,
    Asset,
    Layout,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Small,
    Medium,
    Large,
}

/// A saved record: every part may be missing, and what is empty is not written.
macro_rules! saved {
    ($(#[$m:meta])* $name:ident { $($(#[$fm:meta])* $f:ident : $t:ty),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase", default)]
        pub struct $name {
            $($(#[$fm])* #[serde(deserialize_with = "crate::model::soft", skip_serializing_if = "crate::model::bare")] pub $f: $t,)*
            #[serde(flatten)]
            pub more: $crate::model::More,
        }
    };
}

pub(crate) use saved;

/// What the closing of the app cut off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cut {
    Work,
    Wait,
}

saved!(Message {
    id: String,
    from: Option<Who>,
    text: String,
    at: String,
    to: Vec<Who>,
    image: Option<String>,
    task: Option<String>,
    ask: Option<String>,
    re: Vec<Who>,
    ok: Option<bool>,
    work: Option<Value>,
    /// The message it is about, when he answers one of them.
    reply: Option<String>,
    /// What he wants back: `better`, his request written better, or `digest`, the talk in short.
    wants: String,
    /// It was asked in the editor, or answers such a question.
    code: Option<crate::aide::Aside>,
});
saved!(
    /// Where a chat went its own way from.
    Origin { room: String, message: String, title: String, at: String }
);
saved!(Said { member: Option<Who>, text: String, ok: Option<bool>, round: u32 });
saved!(Req {
    id: u32,
    text: String,
    from: Option<Who>,
    ok: Option<bool>,
    file: Option<String>,
    note: String,
    #[serde(rename = "try")]
    how: String,
    quote: String,
    /// Why it is needed, when he did not ask for it.
    why: String,
    /// No change to a file can meet it: it waits for a decision of his, or for something the team's tools cannot make.
    owner: bool,
});
saved!(Round { by: Option<Who>, problems: Vec<String>, draft: Option<String>, answer: String, diff: String });
saved!(Part { file: String, lines: usize, tail: String, times: u32 });
saved!(
    /// A reply that could not be read: said again, so the same mistake does not come back.
    Wrong { kind: Option<Kind>, why: String, reply: Option<String>, by: Option<Who> });
saved!(Checked { need: String, ok: bool, note: String });
saved!(Kept { id: String, ok: bool, note: String });
saved!(How { member: Option<Who>, via: Option<String>, left: Option<f64>, effort: Option<String>, model: Option<String>, chosen: Option<String>, why: String });

saved!(
/// A reference in a file, and what its public register says of it.
Cite {
    id: String,
    kind: String,
    /// `found`, `none` or `unknown`.
    state: String,
    title: String,
    who: String,
    year: Option<i64>,
    #[serde(rename = "where")]
    place: String,
    /// The paper was withdrawn.
    taken: bool,
    /// Is the title of the register the one written in the file?
    same: Option<bool>,
});

saved!(Goal {
    id: String,
    member: Option<Who>,
    title: String,
    #[serde(rename = "type")]
    what: GoalType,
    file: Option<String>,
    /// The file as its author was given it, in the room's records. Empty: it was not there.
    base: Option<String>,
    stem: Option<String>,
    size: Option<(u32, u32)>,
    reads: Vec<String>,
    /// Files he asked the app for by name: these reach him whole, however long the rest is.
    wanted: Vec<String>,
    covers: Vec<u32>,
    skills: Vec<String>,
    needs: Vec<String>,
    why: String,
    check: Vec<String>,
    light: bool,
    /// The skill it needs, in a few English words: the app looks for it in the whole library.
    expert: String,
    by: Option<Who>,
    status: GoalState,
    tries: u32,
    errors: u32,
    problems: Vec<String>,
    draft: Option<String>,
    checks: Vec<Checked>,
    checked_by: Option<Who>,
    kept: Vec<Kept>,
    note: String,
    how: Option<How>,
    /// Files he changed beside his own.
    also: Vec<String>,
    /// Files left half done when his turn ended early.
    cut: Vec<String>,
    /// Members this goal is kept from, and members who do not judge it.
    avoid: Vec<Who>,
    skip: Vec<Who>,
    rounds: Vec<Round>,
    rulings: u32,
    ruled: bool,
    rescued: Option<Value>,
    settled: String,
    part: Option<Part>,
    /// His last changes did not fit: next time the file comes whole.
    whole: bool,
    wrong: Option<Wrong>,
    slow: Option<Kind>,
    fix: bool,
    unseen: bool,
    // pictures
    art: Option<Art>,
    awaited: Option<String>,
    early: bool,
    site: bool,
    fitted: bool,
    enlarged: Option<f64>,
    original: Option<String>,
    // what teammates asked of each other
    asked_by: Option<Who>,
    ask_for: Option<String>,
    asks: u32,
    depth: u32,
    have: Vec<String>,
    // sources and worked-out files
    code: Option<String>,
    looked: Vec<Cite>,
    cites: Vec<Cite>,
    recited: bool,
    /// The specialist it was given to, whoever's mind he takes, and that the owner chose him.
    staff: Option<String>,
    named: bool,
    /// The models his program says wrote it.
    models: Vec<String>,
});

saved!(Slip {
    goal: Option<String>,
    what: String,
    #[serde(rename = "where")]
    place: String,
    by: Option<Who>,
    from: Option<Who>,
    kind: String,
    cause: String,
    fix: String,
    solved: bool,
    at: String,
});
saved!(
/// A file of the project that was in a request: which version it was, who wrote it, how many letters of it went, and whether that was all of it. Read from the request itself as it left.
Gave { file: String, by: Option<Who>, v: String, size: usize, whole: bool });
saved!(Clock {
    k: Option<Kind>,
    m: Option<Who>,
    at: String,
    ms: i64,
    ok: bool,
    g: Option<String>,
    redo: bool,
    site: bool,
    why: String,
    size: usize,
    /// The turn itself, and which try it was at this step.
    turn: String,
    n: u32,
    /// Until his program said its first line, and until the first words of his answer. Nothing when the service does not tell them as they come.
    first: Option<i64>,
    words: Option<i64>,
    /// How long the app took to check the answer and take it in.
    take: Option<i64>,
    /// The files that went with it. None: it was written down before this was kept.
    gave: Option<Vec<Gave>>,
});
saved!(Held { at: String, why: String, ms: i64 });
saved!(Question { text: String, options: Vec<String>, why: String });
saved!(Answer { text: String, pick: String, by: String });
saved!(Dispute { point: String, by: Vec<Who>, ruling: String, why: String });
saved!(
    /// One thing somebody read on the internet, and what the app found when it opened the page itself.
    Fact { text: String, url: String, title: String, quote: String, site: String, state: String, by: Option<Who>, at: String });
saved!(Advice { by: Option<Who>, text: String, to: Option<Who> });
saved!(Study {
    heard: Vec<Who>,
    found: Vec<Fact>,
    advice: Vec<Advice>,
    unknown: Vec<String>,
    lost: u32,
    dead: u32,
    skill: Option<Value>,
    share: IndexMap<Who, Vec<String>>,
    first: Option<i64>,
});
saved!(Fault { page: String, on: Vec<String>, text: String });
saved!(Trial {
    made: usize,
    at: String,
    since: Option<String>,
    page: Option<String>,
    faults: Vec<Fault>,
    doubts: Vec<Fault>,
    pressed: u32,
    pages: u32,
    shots: IndexMap<String, String>,
    skipped: Option<String>,
    unfinished: bool,
    dev: bool,
    marks: Option<String>,
    /// What else was looked at, each passed, failed, or not checked and why.
    lab: Vec<GateItem>,
    /// Against the pictures of the trial before it, by screen.
    diffs: IndexMap<String, Shift>,
});
saved!(
    /// How far a picture is from the one before it. `calm`: no file was written between the two, so nobody meant it.
    Shift { share: f64, was: String, picture: String, calm: bool, meant: bool }
);
saved!(
    /// One run of the project's own tests. `ok` is None when no test ran.
    TestRun { command: String, ok: Option<bool>, passed: u32, failed: u32, secs: f64, said: String });
saved!(Tested { made: usize, at: String, runs: Vec<TestRun>, skipped: Option<String> });
saved!(Ran { what: String, saw: String, ok: bool });
saved!(GateItem { key: String, ok: Option<bool>, text: String, note: String, list: Vec<String> });
saved!(Gate { pass: bool, at: String, auditor: Option<Who>, helper: Option<Who>, items: Vec<GateItem> });
saved!(
    /// A skill as one task uses it.
    Tool { id: String, name: String, area: String, from: String, v: Option<u32>, why: String, en: Option<String>, slug: Option<String>, when: String, steps: Vec<String>, avoid: Vec<String> });
saved!(OutTool { id: String, name: String, why: String, by: Option<Who>, at: String });
saved!(TaskKit { by: Option<Who>, from: Option<Who>, done: bool, tried: Vec<Who>, out: Vec<OutTool>, saw: Vec<String> });
saved!(Near { id: String, near: f64 });
saved!(Spent {
    turns: u32,
    #[serde(rename = "in")]
    read: Option<f64>,
    #[serde(rename = "out")]
    wrote: Option<f64>,
    again: Option<f64>,
    models: Vec<String>,
    /// Dollars, where the service says what it took.
    cost: Option<f64>,
});
saved!(Owned { id: u32, file: Option<String> });
saved!(Second { member: Option<Who>, text: String, own: Vec<Owned>, ran: Vec<Ran>, tries: u32, again: Vec<u32>, checks: Option<Vec<Req>>, helper: Option<Who> });
saved!(Led { member: Option<Who>, why: String });

saved!(
    /// A task that has to be done first, here or in another project.
    After { room: String, task: String, title: String }
);
saved!(
    /// A way of working he kept to begin others from.
    Frame { id: String, name: String, text: String, accept: Vec<String>, at: String });
saved!(
    /// He stopped everything at once: how this one stood before, so that one press puts it back.
    Halt { status: TaskState, start_at: Option<i64>, resume_at: Option<i64>, held: bool, why: String });
saved!(
    /// A request that carried his words: to whom, and whether it was answered or lost.
    Reached { turn: String, member: Option<Who>, kind: Option<Kind>, at: String, site: bool, back: Option<String>, lost: bool }
);
saved!(
    /// What he said to them while they worked. `req`: the requirement it became. `again`: the end was put off for it once.
    Steer { id: String, text: String, to: Option<Who>, cut: bool, at: String, reached: Vec<Reached>, req: Option<u32>, again: bool, dropped: bool }
);
saved!(
    /// The step it stopped at because nothing usable came of it.
    Stuck { kind: Option<Kind>, tries: u32, by: Option<Who> }
);
saved!(Task {
    id: String,
    text: String,
    /// `talk`: only what they think. `review`: what they find in the project. No file is changed in either. Empty: the work itself.
    mode: String,
    /// Minutes of work it may take before he is asked. 0: as long as it needs.
    limit: i64,
    /// How often he gave it as much again.
    gave: i64,
    halted: Option<Halt>,
    /// It waits for the hours they may work in.
    shut: bool,
    image: Option<String>,
    from: Option<Who>,
    preview: bool,
    contest: bool,
    /// A meeting he called, or answers written apart.
    meet: Option<crate::staff::Meet>,
    /// Was it good? What he pressed when it was over.
    liked: Option<bool>,
    solo: bool,
    /// 1 before the others, -1 after them.
    rank: i32,
    due: Option<i64>,
    after: Option<After>,
    /// `day`, `week` or `month`: another one like it begins after this.
    repeat: String,
    /// What has to be true for him to call it done, in his words.
    accept: Vec<String>,
    at: String,
    status: TaskState,
    why: String,
    resume_at: Option<i64>,
    start_at: Option<i64>,
    held: bool,
    /// What it stopped for, without when it goes on: it is told apart from what stops it now.
    was: String,
    /// The app was closed while they worked, or while they waited.
    cut: Option<Cut>,
    resumed: bool,
    summary: String,
    report: String,
    notes: Vec<String>,
    steers: Vec<Steer>,
    stuck: Option<Stuck>,
    // the talk
    opinions: Vec<Said>,
    heard: Vec<Who>,
    debate: Vec<Said>,
    said: Vec<String>,
    reviews: Vec<Said>,
    reviewed: Vec<Who>,
    late: Vec<String>,
    same: Option<String>,
    /// The one who argues the other side. Decided once, and it may be nobody.
    critic: Option<Who>,
    critic_set: bool,
    talked: u32,
    sides: Vec<Who>,
    unanswered: Option<Vec<Who>>,
    questions: Vec<Question>,
    answered: Option<Vec<Answer>>,
    ask_until: Option<i64>,
    // the plan
    size: Option<Size>,
    small: bool,
    needs: Vec<String>,
    menu: Option<Vec<Near>>,
    past: Option<Vec<Value>>,
    led: Option<Led>,
    passed: Vec<Who>,
    reqs: Option<Vec<Req>>,
    agreed: Option<Vec<String>>,
    disputes: Option<Vec<Dispute>>,
    decisions: Vec<String>,
    lifted: Vec<String>,
    gaps: Option<Vec<u32>>,
    locked: bool,
    planner: Option<Who>,
    revised: bool,
    revisions: Option<Value>,
    answers: Vec<Advice>,
    plan_ok: bool,
    direct: bool,
    look: Vec<String>,
    goals: Vec<Goal>,
    skills: Option<Vec<Tool>>,
    kit: Option<TaskKit>,
    study: Option<Study>,
    studied: bool,
    field_guide: Vec<String>,
    // competing designs
    studio: bool,
    winner: Option<String>,
    chosen: Option<String>,
    // the audit
    round: u32,
    turns: u32,
    cap: u32,
    errors: u32,
    wrong: Option<Wrong>,
    slow: Option<Kind>,
    trial: Option<Trial>,
    usable: Option<String>,
    second: Option<Second>,
    requote: Option<Vec<u32>>,
    #[serde(rename = "self")]
    own: Vec<String>,
    auditor: Option<Who>,
    helper: Option<Who>,
    ran: Vec<Ran>,
    broken: Vec<String>,
    dropped: Vec<String>,
    missed: IndexMap<String, u32>,
    complete: Option<bool>,
    gate: Option<Gate>,
    /// The trials before the last one, the newest last.
    trials: Vec<Trial>,
    tested: Option<Tested>,
    /// What the project's tests said before that, so a repair stands beside what it repaired.
    tested_before: Vec<Tested>,
    /// The last quality report he kept, in the drafts.
    paper: Option<String>,
    /// He took it without its tests, and when.
    untested: Option<String>,
    owner_tried: Option<String>,
    slips: Vec<Slip>,
    again: u32,
    base: Option<usize>,
    ended: Option<String>,
    // where the time and the subscription went
    began: Option<String>,
    clock: Option<Vec<Clock>>,
    holds: Vec<Held>,
    held_at: Option<Held>,
    spent: IndexMap<Who, Spent>,
    /// How much is put into it.
    pace: crate::usage::Pace,
    /// He handed it over whole: what he chose, and what is received.
    drive: Option<crate::drive::Drive>,
});

saved!(Turn {
    id: String,
    since: String,
    kind: Kind,
    member: Option<Who>,
    status: TurnState,
    error: String,
    limit: bool,
    task: Option<String>,
    goal: Option<String>,
    prompt: String,
    images: Vec<String>,
    image: Option<String>,
    /// The message of the owner it answers; `back`: everyone had answered, and he may add a word.
    ask: Option<String>,
    back: bool,
    aside: bool,
    round: u32,
    /// The first to speak, who says how big the request is.
    size: bool,
    revise: bool,
    second: Option<Vec<u32>>,
    full: bool,
    run: bool,
    opens: bool,
    redo: bool,
    reshape: bool,
    here: bool,
    via_browser: bool,
    late: bool,
    effort: Option<String>,
    model: Option<String>,
    lane: Option<String>,
    opened: Option<i64>,
    found: Option<String>,
    wrong: Option<String>,
    dropped: bool,
    /// He stopped it to say something, and it begins again.
    cut_in: bool,
    /// It was lost on the way to the website once, and went again.
    resent: bool,
    /// A model beside the subscriptions answers in his place.
    via: Option<String>,
    /// As which of the specialists he speaks, and his place in a meeting.
    staff: Option<String>,
    seat: Option<usize>,
    /// The files that went with it.
    gave: Option<Vec<Gave>>,
    /// The tools that were used for it, and how often it was asked again with what they gave.
    used: Vec<crate::hub::Used>,
    tools: u32,
});
saved!(Chat { member: Option<Who>, image: Option<String>, ask: Option<String>, back: bool, via: Option<String> });
saved!(Made { file: String, draft: String, backup: Option<String>, by: Option<Who>, title: String, at: String });
saved!(Limit { id: String, text: String, files: Vec<String>, at: String, task: Option<String>, only: Option<String> });
saved!(Hint { id: String, text: String, all: bool, by: Option<Who> });
saved!(
    /// How all the files were at one moment. The files themselves are named beside it, in the room's records.
    Point { id: String, kind: String, name: String, at: String, task: Option<String>, files: usize });
saved!(
    /// Two changed one file in the same place, and nothing is written over until he chooses.
    Clash { id: String, task: Option<String>, goal: Option<String>, file: String, title: String, base: String, mine: String, theirs: String, by: Option<Who>, other: Option<Who>, at: String });
saved!(Good { made: usize, at: String, kind: String });
saved!(DevMark { mark: String, at: String });
saved!(RoomTool { id: String, name: String, from: String, why: String, at: String, by: Option<Who> });
saved!(RoomKit { list: Vec<RoomTool>, out: Vec<OutTool> });

/// What a member may do in a project, each by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Op {
    /// Write in the project's files.
    Write,
    /// Any command on this computer, in the project's folder.
    Commands,
    /// Look things up on the internet.
    Web,
    /// The small shut-in program that works a file out.
    Programs,
    /// The page is opened in a hidden browser and tried.
    Pages,
    /// The tools that were added. Each has its own rule besides.
    Tools,
}
impl Op {
    pub const ALL: [Op; 6] = [Op::Write, Op::Commands, Op::Web, Op::Programs, Op::Pages, Op::Tools];
    pub fn id(self) -> &'static str {
        ["write", "commands", "web", "programs", "pages", "tools"][self as usize]
    }
    pub fn read(id: &str) -> Option<Op> {
        Self::ALL.into_iter().find(|o| o.id() == id)
    }
}
/// What the owner said about it. Saying nothing is `Allow` for everything but commands, which follow what he set for the whole app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rule {
    Allow,
    Ask,
    Never,
}
saved!(
    /// He said yes, for a task or for one goal of it. It ends with that. The same shape says what he refused.
    Grant { id: String, op: Option<Op>, member: Option<Who>, task: Option<String>, goal: Option<String>, at: String, /// For one tool only, as `source/tool`.
        tool: String });
saved!(
    /// A member waits for his yes.
    Wish { id: String, op: Option<Op>, member: Option<Who>, task: Option<String>, goal: Option<String>, title: String, file: String, at: String,
        /// One tool, as `source/tool`, with what it would be given, and the turn that waits for it.
        tool: String, note: String, turn: String });
saved!(Rights {
    read_only: bool,
    /// The project is not trusted: its code runs only where Windows shuts it in, or not at all.
    shut: bool,
    rules: IndexMap<Op, Rule>,
    members: IndexMap<Who, IndexMap<Op, Rule>>,
    grants: Vec<Grant>,
    refused: Vec<Grant>,
    asks: Vec<Wish>,
});
saved!(
    /// Something that was done or decided, for the record. No secret is ever in it.
    Deed { at: String, by: Option<Who>, kind: String, what: String, note: String, task: Option<String>, ok: Option<bool> });

saved!(
    /// What stood after a message when the talk went back to it. It stays with the talk, and one press brings it back.
    Aside { after: String, at: String, messages: Vec<Message>, tasks: Vec<Task>, threads: IndexMap<String, String> });
saved!(Room {
    v: u32,
    id: String,
    title: String,
    folder: Option<String>,
    team: Vec<Who>,
    created: String,
    updated: String,
    messages: Vec<Message>,
    chat: Vec<Chat>,
    turn: Option<Turn>,
    side: Vec<Turn>,
    waiting: Vec<Turn>,
    tasks: Vec<Task>,
    made: Vec<Made>,
    pictures: u32,
    dev: Option<DevMark>,
    /// The owner lets the project's own tests run, as they were asked for then.
    tests: Option<DevMark>,
    seen: Option<i64>,
    auto: bool,
    gone: bool,
    tags: Vec<String>,
    /// The messages he wants at hand, as he pinned them.
    pins: Vec<String>,
    /// The chat this one began from. That one stays as it was.
    origin: Option<Origin>,
    /// Out of the way, and still whole.
    archived: bool,
    rounds: u32,
    slips: u32,
    until: Option<i64>,
    away_since: Option<String>,
    away_until: Option<String>,
    away_task: Option<String>,
    good: Option<Good>,
    limits: Vec<Limit>,
    hints: Vec<Hint>,
    kit: Option<RoomKit>,
    models: IndexMap<Who, String>,
    stuck: Option<String>,
    /// The conversation on each website that belongs to this room.
    threads: IndexMap<String, String>,
    rights: Rights,
    /// What they and the owner did, the latest last.
    log: Vec<Deed>,
    points: Vec<Point>,
    /// Whoever runs commands works in a copy of the project, and what he changed comes back through the same door as any change.
    apart: bool,
    clashes: Vec<Clash>,
    /// The specialists of his that work here, and who leads: one of them, or a member. None: whoever has the best record.
    staff: Vec<String>,
    chief: Option<String>,
    /// How many rounds they talk before the plan, and how often a piece is sent back. 0: as usual.
    talks: u32,
    looks: u32,
    /// Files and folders nobody is given to read, nor finds in the index.
    blind: Vec<String>,
    /// Words that reach nobody. A sign stands in their place, and they come back in his own files.
    veil: Vec<String>,
    /// He does not want this project's files in the index.
    unread: bool,
    /// Added tools that are left out here.
    no_tools: Vec<String>,
    /// Which models its words may be given to.
    reach: crate::link::Reach,
    /// Which added model sits in a member's place in this project alone. An empty one: he himself, whatever holds elsewhere.
    seats: IndexMap<Who, String>,
    /// What this project may use, from its first day.
    budget: crate::usage::Cap,
    /// Each time it was made ready to be handed over, the latest last.
    ships: Vec<crate::ship::Ship>,
    /// The parts he went back from, the latest last.
    asides: Vec<Aside>,
});
saved!(Removed { id: String, title: String, folder: Option<String>, at: String });

impl Goal {
    pub fn done(&self) -> bool {
        self.status == GoalState::Done
    }
    pub fn image(&self) -> bool {
        self.what == GoalType::Image
    }
    pub fn path(&self) -> &str {
        self.file.as_deref().unwrap_or("")
    }
}
impl Task {
    pub fn goal(&self, id: &str) -> Option<&Goal> {
        self.goals.iter().find(|g| g.id == id)
    }
    pub fn slips_of(&self) -> &[Slip] {
        &self.slips
    }
}
