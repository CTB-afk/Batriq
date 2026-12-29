//! The project handed over whole: where it stops for him, what waits for his decision, what is left of the limits he set, and the app's own walk
//! through everything on the list. None of it gives a member anything that he may not do otherwise.
use crate::project::{find_task, reopen};
use crate::rights::May;
use crate::*;
use batriq_core::clock::{hold, note, worked};
use batriq_core::drive::{self, Asset, Best, Drive, Line, Orders, Preset, Walked};
use batriq_core::errors::need;
use batriq_core::gate;
use batriq_core::model::{Art, Gate, Goal, GoalState, GoalType, Op, Rule, Size, Slip};
use batriq_core::project::{any_picture, has, read_text, resolve};
use batriq_core::prompts::MAX_ROUNDS;
use batriq_core::re;
use batriq_core::studio;
use batriq_core::text::{Find, head, trim};
use batriq_system::trial::{WalkedAll, Walks};

const WAITS: &str = "ينتظر قرارك: ";
const UNPAID: &str = "ما بدؤوا فيه، لأن الميزانية اللي حددتها وصلت للجزء المحجوز للمراجعة والتقرير.";
const USED_UP: &str = "انتهت الميزانية اللي حددتها لهذا المشروع. اللي خلص محفوظ. زِدها إذا تبيهم يكملون.";
/// Ways of handing over that he keeps, at most.
const MOST: usize = 20;

/// Everything the outside needs to walk the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Walk {
    pub root: PathBuf,
    pub list: Vec<Line>,
    pub page: Option<String>,
    pub coming: Vec<String>,
    pub dev: Option<String>,
    pub run: bool,
}
impl Walk {
    /// `stop` is set by whoever begins it.
    pub fn whole(self) -> Walks {
        let limit = std::time::Duration::from_secs(300);
        Walks {
            root: self.root,
            list: self.list,
            page: self.page,
            coming: self.coming,
            dev: self.dev,
            run: self.run,
            stop: Default::default(),
            limit,
        }
    }
}
/// The task is handed over: the orders decide its pace, its limits and when it asks.
pub(crate) fn begin(t: &mut Task, o: Orders) {
    let o = o.tidy();
    (t.limit, t.pace) = (o.minutes, o.pace());
    t.solo |= o.say == "gone";
    t.preview = false; // it has stops of its own
    t.contest = o.ways;
    let draft = o.level == "draft";
    (t.small, t.size) = (draft, if draft { None } else { Some(Size::Large) });
    t.drive = Some(Drive {
        kinds: if o.kind.is_empty() { vec![] } else { vec![o.kind.clone()] },
        orders: o,
        ..Default::default()
    });
}
pub(crate) fn rounds(t: &Task) -> u32 {
    t.drive.as_ref().map_or(MAX_ROUNDS, |d| d.orders.rounds())
}
/// The time he gave leaves a part for the end too.
fn may_build(t: &Task) -> bool {
    let time = t.limit == 0 || worked(t) * 5 < t.limit * (t.gave + 1) * MIN * 4;
    t.drive.as_ref().is_none_or(|d| time && drive::may_build(t, d))
}
/// Nothing more is mended after this look.
pub(crate) fn last(t: &Task) -> bool {
    t.round >= rounds(t) || !may_build(t)
}
fn waits_for_him(g: &Goal) -> bool {
    g.status == GoalState::NeedsYou && g.why.starts_with(WAITS)
}
/// He decides these, not a judge among them.
pub(crate) fn his(g: &Goal) -> bool {
    waits_for_him(g) || g.why == UNPAID
}
fn over(t: &Task) -> bool {
    matches!(t.status, TaskState::Done | TaskState::Attention)
}

impl Rooms {
    // ---- where it stops ----
    /// He wanted to see each stage before it begins. True when it waits for him now.
    pub(crate) fn stops_at(&mut self, room: &mut Room, t: usize, stage: &str) -> bool {
        let task = &mut room.tasks[t];
        // he asked for designs to choose from: the choice is his, unless he is gone
        let his = |d: &Drive| d.orders.say == "each" || (stage == "design" && d.orders.ways && d.orders.say == "key");
        let Some(d) = task.drive.as_mut().filter(|d| his(d) && !d.passed.iter().any(|x| x == stage)) else {
            return false;
        };
        let why = match stage {
            "plan" => "فهموا طلبك. راجع فهمهم قبل الخطة.",
            "build" => "الخطة جاهزة. تنتظر موافقتك قبل البناء.",
            "design" if d.orders.ways => "التصاميم جاهزة. اختر واحداً، أو اعتمد اختيارهم.",
            "design" => "شكل الشاشة الرئيسية جاهز. تنتظر موافقتك قبل البناء عليه.",
            _ => "خلص البناء. تنتظر موافقتك قبل التجربة والتدقيق.",
        };
        d.stop = stage.into();
        task.status = TaskState::Approve;
        hold(task, why);
        let id = task.id.clone();
        self.say(room, Who::App, why, json!({ "task": id, "drive": "stop" }));
        self.save(room);
        true
    }
    /// The look is settled before anything is built on it. True when nothing is to be handed out now.
    pub(crate) fn look_first(&mut self, room: &mut Room, t: usize) -> bool {
        if room.tasks[t].drive.is_none() {
            return false;
        }
        // what holds the pages is only a picture: without it they build on what is written
        let lost = studio::without(&mut room.tasks[t], |g| g.status == GoalState::NeedsYou && !his(g));
        if !lost.is_empty() {
            let text = format!("ما انرسم: {}. يكملون على الألوان والخطوط المكتوبة في الخطة.", lost.join("، "));
            room.tasks[t].notes.push(text.clone());
            let id = room.tasks[t].id.clone();
            self.say(room, Who::App, text, json!({ "task": id }));
            self.save(room);
        }
        let task = &room.tasks[t];
        let look = |g: &&Goal| matches!(g.art, Some(Art::Reference | Art::Pick));
        let mut all = task.goals.iter().filter(look).peekable();
        let stop = !room.auto && !task.drive.as_ref().is_some_and(|d| d.passed.iter().any(|x| x == "design"));
        if !stop || all.peek().is_none() || !all.all(Goal::done) || task.goals.iter().any(crate::project::built_on) {
            return false;
        }
        let task = task.id.clone();
        if turns_of(room).any(|q| q.task.as_ref() == Some(&task) && q.status == TurnState::Running) {
            // it ends first
            let d = room.tasks[t].drive.as_ref();
            return d.is_some_and(|d| d.orders.say == "each" || (d.orders.ways && d.orders.say == "key"));
        }
        self.stops_at(room, t, "design")
    }
    pub(crate) fn passed(t: &mut Task) {
        if let Some(d) = &mut t.drive
            && !d.stop.is_empty()
        {
            d.passed.push(std::mem::take(&mut d.stop));
        }
    }
    /// One more request may not begin: several at once would pass the limit together.
    pub(crate) fn closed_to(t: &Task) -> Option<budget::Full> {
        let d = t.drive.as_ref()?;
        drive::used_up(t, d).then(|| budget::Full { why: USED_UP.into(), until: None })
    }
    /// The requests or the money he gave are used up.
    pub(crate) fn no_more(&mut self, room: &mut Room, t: usize) -> bool {
        let x = &room.tasks[t];
        // the end itself takes nothing
        if !x.report.is_empty() || !x.drive.as_ref().is_some_and(|d| drive::used_up(x, d)) {
            return false;
        }
        if turns_of(room).any(|q| q.status == TurnState::Running) {
            return true;
        }
        self.pause(room, t, USED_UP, None);
        true
    }
    /// What rests on a decision of his, and what there is no budget to begin, is put aside. The rest goes on.
    pub(crate) fn set_aside(&mut self, room: &mut Room, t: usize) {
        let task = &room.tasks[t];
        let Some(d) = &task.drive else { return };
        let build = may_build(task);
        let mut held = vec![];
        for (i, g) in task.goals.iter().enumerate().filter(|(_, g)| g.status == GoalState::Todo) {
            if let Some(o) = drive::waits_on(d, g) {
                held.push((i, format!("{WAITS}{}", o.text)));
            } else if !build && g.by.is_none() && !turns_of(room).any(|q| q.goal.as_ref() == Some(&g.id)) {
                held.push((i, UNPAID.to_string()));
            }
        }
        if held.is_empty() {
            return;
        }
        let task = &mut room.tasks[t];
        let mut short = vec![];
        for (i, why) in held {
            let g = &mut task.goals[i];
            if why == UNPAID {
                short.push(g.title.clone());
            }
            (g.status, g.why) = (GoalState::NeedsYou, why);
        }
        if !short.is_empty() {
            let id = task.id.clone();
            let text = format!(
                "وصلنا للجزء المحجوز من ميزانيتك للمراجعة والتقرير، فما بدأنا في:\n{}",
                dashes(short.iter().cloned())
            );
            if let Some(d) = &mut task.drive {
                d.short.extend(short);
            }
            self.say(room, Who::App, text, json!({ "task": id, "drive": "short" }));
        }
        self.save(room);
    }

    // ---- what was understood ----
    /// The list came with the requirements. True when it has to be asked for once more.
    pub(crate) fn understood(&mut self, room: &mut Room, t: usize, who: Who, text: &str) -> bool {
        let task = &mut room.tasks[t];
        let words = task.text.clone();
        let Some(d) = &mut task.drive else { return false };
        let j = batriq_core::reply::json(text).unwrap_or_default();
        let had = drive::take(d, &j);
        if !had {
            if d.kinds.is_empty() {
                d.kinds = drive::guess(&words);
            }
            if d.kinds.is_empty() {
                d.kinds.push("other".into());
            }
            d.lacks = drive::lacks(d);
        }
        if (!had || !d.lacks.is_empty()) && !d.asked {
            d.asked = true;
            let l = if had { dashes(d.lacks.iter().cloned()) } else { "- قائمة التسليم كلها".into() };
            let id = task.id.clone();
            let text = format!("قائمة التسليم من {} ينقصها، فأعدتها ليكملها:\n{l}", who.name());
            self.say(room, Who::App, text, json!({ "task": id }));
            return true;
        }
        drive::add_lacking(d);
        false
    }

    // ---- the walk ----
    fn app_may(room: &Room, d: &Drive) -> bool {
        // his yes to this is for these programs alone. A no he said for the whole project stays a no.
        d.orders.run && !room.rights.read_only && room.rights.rules.get(&Op::Commands) != Some(&Rule::Never)
    }
    pub(crate) fn due_a_walk(&self, room: &Room, t: usize) -> bool {
        let task = &room.tasks[t];
        let Some(d) = &task.drive else { return false };
        self.can.try_pages
            && !d.list.is_empty()
            && d.walked.as_ref().is_none_or(|w| w.made != room.made.len())
            && task.goals.iter().any(Goal::done)
    }
    pub(crate) fn walk_out(&mut self, room: &mut Room, t: usize) -> Act {
        let root = self.base(room)?;
        let pages = self.wants(room, Who::App, Op::Pages, t, None);
        if pages == May::Ask {
            self.save(room);
            return Ok(());
        }
        let on = self.dev_state(room).is_some_and(|d| d.on);
        let dev = on.then(|| batriq_system::dev::dev_of(&root).map(|d| d.mark)).flatten();
        let Some(d) = &mut room.tasks[t].drive else { return Ok(()) };
        // what cannot be there yet, or may not be opened, is not a failure
        let why = |d: &Drive, l: &Line| match drive::line_waits(d, l) {
            Some(o) => Some(format!("{WAITS}{}", o.text)),
            None => (pages == May::No && l.proof == "page").then(|| "صلاحيات المشروع تمنع فتح الصفحات.".into()),
        };
        let barred: Vec<Option<String>> = d.list.iter().map(|l| why(d, l)).collect();
        let mut list = vec![];
        for (l, why) in d.list.iter_mut().zip(barred) {
            match why {
                Some(w) => {
                    (l.state, l.why, l.his) = ("idle".into(), w, false);
                    l.seen.clear();
                }
                None => list.push(l.clone()),
            }
        }
        let task = &room.tasks[t];
        let Some(d) = &task.drive else { return Ok(()) };
        let coming = task.goals.iter().filter(|g| !g.done()).filter_map(|g| g.awaited.clone()).collect();
        let walk =
            Walk { root, list, page: self.pages(room).first().cloned(), coming, dev, run: Self::app_may(room, d) };
        let mut q = Turn {
            id: fresh(),
            since: now(),
            kind: Kind::Walk,
            member: Some(Who::App),
            task: Some(task.id.clone()),
            ..Default::default()
        };
        q.more.insert("made".into(), room.made.len().into());
        self.running.insert(q.id.clone());
        if walk.run && walk.list.iter().any(|l| l.proof == "run") {
            let what = unique(walk.list.iter().filter(|l| l.proof == "run").map(|l| l.at.as_str())).join("، ");
            self.deed(room, Some(Who::App), "run", &what, "", q.task.as_deref(), None);
        }
        self.out.push(Do::Walk { turn: q.id.clone(), walk: Box::new(walk) });
        room.turn = Some(q);
        self.save(room);
        Ok(())
    }
    /// The list was walked, or could not be.
    pub fn walked(&mut self, turn: &str, r: Result<WalkedAll, Fail>) {
        self.running.remove(turn);
        let Some(id) = self.room_of(turn) else { return };
        self.with(&id, |s, room| {
            let q = room.turn.take_if(|q| q.id == turn);
            let task = q.as_ref().and_then(|q| room.tasks.iter().position(|t| Some(&t.id) == q.task.as_ref()));
            if let (Some(q), Some(t)) = (q, task) {
                let r = match r {
                    Ok(x) => Some(Ok(x)),
                    Err(e) if e.kind == Trouble::Stopped || q.dropped => None,
                    Err(e) => Some(Err(e.text)),
                };
                if let Some(x) = r
                    && let Err(e) = s.take_walk(room, t, &q, x)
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
    fn take_walk(&mut self, room: &mut Room, t: usize, q: &Turn, r: Result<WalkedAll, String>) -> Act {
        let made = q.more.get("made").and_then(Value::as_u64).unwrap_or(0) as usize;
        let root = self.base(room)?;
        let (assets, loose) = self.goods(room, t, &root);
        let short = short(&room.tasks[t].id).to_string();
        let mut shots = vec![];
        for (id, b) in r.iter().flat_map(|x| &x.shots) {
            let rel = format!("drafts/walk-{short}-{id}.jpg");
            write(&self.dir(room, &rel), b)?;
            shots.push((*id, rel));
        }
        let task = &mut room.tasks[t];
        let id = task.id.clone();
        let running = task.status == TaskState::Running;
        let Some(d) = &mut task.drive else { return Ok(()) };
        (d.assets, d.loose) = (assets, loose);
        let same = d.walked.as_ref().is_some_and(|w| w.made == made);
        let mut skipped = None;
        match r {
            Ok(x) => {
                for l in x.list {
                    let Some(own) = d.list.iter_mut().find(|y| y.id == l.id) else { continue };
                    if own.his && same {
                        continue; // he tried it himself, and nothing changed since
                    }
                    (own.state, own.why, own.seen, own.his) = (l.state, l.why, l.seen, false);
                    own.shot = shots.iter().find(|s| s.0 == own.id).map_or(String::new(), |s| s.1.clone());
                }
            }
            Err(why) => {
                for l in d.list.iter_mut().filter(|l| !l.his) {
                    (l.state, l.why) = ("idle".into(), why.clone());
                    l.seen.clear();
                }
                skipped = Some(why);
            }
        }
        let of = |s: &str| d.list.iter().filter(|l| l.state == s).count();
        let (good, bad, all) = (of("ok"), of("bad"), d.list.len());
        d.walked = Some(Walked { made, at: now(), skipped: skipped.clone(), good, all, ..Default::default() });
        let better = bad == 0 && good > 0 && d.best.as_ref().is_none_or(|b| good >= b.good);
        let failed: Vec<Line> = d.list.iter().filter(|l| l.state == "bad").cloned().collect();
        let line = |l: &Line| format!("{}: {}", l.path, l.why);
        let mut text = match &skipped {
            Some(why) => format!("ما قدرنا نجرّب قائمة التسليم: {why}"),
            None => format!("جرّبنا قائمة التسليم بنفسنا: نجح {good} من {all}."),
        };
        if !failed.is_empty() {
            text += &format!("\nما نجح:\n{}", dashes(failed.iter().map(line)));
        }
        let idle = d.list.iter().filter(|l| l.state == "idle").count();
        if idle > 0 && skipped.is_none() {
            text += &format!("\nو{idle} ما انجرّب، وسببه مكتوب عنده في صفحة التسليم.");
        }
        if running {
            for l in &failed {
                let s = Slip {
                    what: line(l),
                    place: l.at.clone(),
                    from: Some(Who::App),
                    kind: "walk".into(),
                    ..Default::default()
                };
                kit::slip(task, s);
            }
        }
        note(task, q, skipped.is_none(), "");
        let again = over(task) && task.gate.is_some();
        self.say(room, Who::App, text, json!({ "task": id, "drive": "walk" }));
        if better
            && let Some(p) = self.point(room, "drive", &format!("أفضل نسخة مجرّبة ({good} من {all})"), Some(&id))?
        {
            let b = Best { point: p, good, all, at: now(), ..Default::default() };
            if let Some(d) = &mut room.tasks[t].drive {
                d.best = Some(b);
            }
        }
        if again {
            self.end(room, t)?;
        }
        Ok(())
    }
    /// Every picture, font and sound of the result, where it is used and whose it is, and signs of something unfinished.
    fn goods(&self, room: &Room, t: usize, root: &Path) -> (Vec<Asset>, Vec<String>) {
        let task = &room.tasks[t];
        let made = self.outputs(room);
        let names = self.listed(room, root, 600);
        let kind = |f: &str| any_picture(f) || re!(r"\.(svg|ico|avif|woff2?|ttf|otf|mp3|wav|ogg|mp4|webm)$", "i").is(f);
        let text = |f: &&String| re!(r"\.(html?|css|m?jsx?|tsx?|vue|svelte|md|json)$", "i").is(f);
        let from = |f: &str| task.goals.iter().rev().find(|g| g.file.as_deref() == Some(f) && g.done());
        let mut out: Vec<Asset> = vec![];
        for f in names.iter().filter(|f| kind(f)) {
            let by = from(f).and_then(|g| g.by);
            let mine = made.contains(f);
            let at = root.join(f);
            out.push(Asset {
                file: f.clone(),
                source: if by.is_some() || mine { "made" } else { "his" }.into(),
                by,
                size: batriq_system::picture::size_of(&at),
                bytes: std::fs::metadata(&at).map_or(0, |m| m.len()),
                ..Default::default()
            });
        }
        let mut loose = vec![];
        for f in names.iter().filter(text) {
            let Some(body) = read_text(root, f, 1_000_000) else { continue };
            if made.contains(f) {
                loose.extend(drive::loose(f, &body));
            }
            let dir = f.rsplit_once('/').map_or("", |x| x.0);
            let mut used = |to: &str, alt: String, sure: bool| {
                let to = trim(to.split(['?', '#']).next().unwrap_or(""));
                if to.is_empty() || to.starts_with("data:") || to.contains(['{', '$', '`']) {
                    return;
                }
                let outside = re!(r"^(https?:)?\/\/", "i").is(to);
                if outside && !sure {
                    return;
                }
                let file = if outside {
                    to.to_string()
                } else {
                    let near = match to.strip_prefix('/') {
                        Some(x) => x.to_string(),
                        None if dir.is_empty() => to.to_string(),
                        None => format!("{dir}/{to}"),
                    };
                    let full = resolve(root, &near);
                    let Ok(rel) = full.strip_prefix(resolve(root, "")) else { return };
                    rel.to_string_lossy().replace('\\', "/")
                };
                let i = out.iter().position(|a| a.file == file).unwrap_or_else(|| {
                    let source = if outside { "outside" } else { "unknown" };
                    out.push(Asset {
                        file: file.clone(),
                        source: source.into(),
                        missing: !outside && !has(root, &file),
                        ..Default::default()
                    });
                    out.len() - 1
                });
                let a = &mut out[i];
                if !a.used.contains(f) && a.used.len() < 12 {
                    a.used.push(f.clone());
                }
                if a.alt.is_empty() {
                    a.alt = head(trim(&alt), 160).to_string();
                }
            };
            if re!(r"\.(html?|vue|svelte|jsx|tsx)$", "i").is(f) {
                for m in re!(r"<(?:img|source|video|audio)\b[^>]*>", "i").find_iter(&body) {
                    let tag = &body[m.range()];
                    let of = |r: Option<std::ops::Range<usize>>| r.map_or(String::new(), |r| tag[r].to_string());
                    let src = re!(r#"\bsrc\s*=\s*["']([^"']+)["']"#, "i").find(tag).and_then(|m| m.group(1));
                    let alt = re!(r#"\balt\s*=\s*["']([^"']*)["']"#, "i").find(tag).and_then(|m| m.group(1));
                    used(&of(src), of(alt), true);
                }
            }
            if !re!(r"\.(md|json)$", "i").is(f) {
                for m in re!(r#"url\(\s*["']?([^"')]+)["']?\s*\)"#, "i").find_iter(&body) {
                    let to = m.group(1).map_or("", |r| &body[r]);
                    used(to, String::new(), kind(to));
                }
            }
        }
        // a picture that was planned and never came
        for g in task.goals.iter().filter(|g| g.what == GoalType::Image && !g.done()) {
            let file = g.awaited.clone().unwrap_or_else(|| g.title.clone());
            match out.iter_mut().find(|a| a.file == file) {
                Some(a) => a.missing = true,
                None => out.push(Asset { file, source: "unknown".into(), missing: true, ..Default::default() }),
            }
        }
        out.sort_by_key(|a| !a.missing);
        out.truncate(200);
        loose.truncate(20);
        (out, unique(loose))
    }
    /// A walk that did not get to its end goes back to whoever wrote what it walks through.
    pub(crate) fn repair_walks(
        &self,
        room: &Room,
        t: usize,
        who: Who,
        r: &mut batriq_core::answers::Report,
        last: bool,
    ) {
        let task = &room.tasks[t];
        let bad: Vec<&Line> = task.drive.iter().flat_map(|d| &d.list).filter(|l| l.state == "bad").collect();
        if bad.is_empty() {
            return;
        }
        r.complete = false;
        if !r.missing.is_empty() || last {
            return;
        }
        let done = |g: &&Goal| g.done() && g.what == GoalType::File;
        let main = task.goals.iter().rev().filter(done).find(|g| gate::page(g.path()) || gate::runs(g.path()));
        let mut by: IndexMap<String, Vec<&Line>> = IndexMap::new();
        for l in bad {
            let own = task.goals.iter().rev().filter(done).find(|g| g.path() == l.at && !l.at.is_empty());
            let Some(g) = own.or(main) else { continue };
            by.entry(g.path().to_string()).or_default().push(l);
        }
        let crew = self.crew(room, task.solo);
        for (file, l) in by.into_iter().take(3) {
            let wrote = task.goals.iter().rev().filter(done).find(|g| g.path() == file).and_then(|g| g.by);
            let near = |f: &String| *f != file && !any_picture(f);
            let goal = Goal {
                member: wrote.filter(|m| crew.contains(m)).or(Some(who)),
                title: format!("إصلاح ما فشل عند تجربة التسليم في {file} ({})", task.round + 1),
                reads: self.outputs(room).into_iter().filter(near).take(6).collect(),
                why: "فشل عند التجربة".into(),
                covers: unique(l.iter().flat_map(|x| x.covers.iter())).into_iter().copied().collect(),
                check: l
                    .iter()
                    .take(5)
                    .map(|x| format!("ينجح: {} ({}). فشل: {}", x.path, drive::steps(&x.walk), x.why))
                    .collect(),
                file: Some(file),
                ..Default::default()
            };
            r.missing.push(batriq_core::answers::Step { goal, needs: vec![] });
        }
    }
    /// The auditor corrected a name in a walk that failed. True when it is walked again before he goes on.
    pub(crate) fn mended(&mut self, room: &mut Room, t: usize, who: Who, text: &str) -> bool {
        let task = &mut room.tasks[t];
        let Some(d) = task.drive.as_mut().filter(|d| !d.mended && d.list.iter().any(|l| l.state == "bad")) else {
            return false;
        };
        let j = batriq_core::reply::json(text).unwrap_or_default();
        let n = drive::mend(d, &j["walks"]);
        if n == 0 {
            return false;
        }
        (d.mended, d.walked) = (true, None);
        (task.second, task.requote) = (None, None);
        let id = task.id.clone();
        let text = format!("صحّح {} أسماء في خطوات {n} من بنود التجربة، بلا حذف أي تأكد. نجرّبها من جديد.", who.name());
        self.say(room, Who::App, text, json!({ "task": id }));
        true
    }

    // ---- the end ----
    pub(crate) fn verdict(&mut self, room: &mut Room, t: usize, g: &mut Gate) {
        drive::at_the_door(&room.tasks[t], g);
    }
    pub(crate) fn came_back(&mut self, room: &mut Room, t: usize) {
        let task = &room.tasks[t];
        let (Some(v), Some(d)) = (drive::verdict(task), &task.drive) else { return };
        let (good, all) = (d.list.iter().filter(|l| l.state == "ok").count(), d.list.len());
        let head = match v.word {
            "ship" => "جاهز للتسليم",
            "try" => "جاهز للتجربة، وما هو جاهز للتسليم",
            _ => "ما اكتمل",
        };
        let left = if v.left.is_empty() {
            String::new()
        } else {
            format!("\nالباقي:\n{}", dashes(v.left.iter().cloned()))
        };
        let text = format!(
            "المشروع {head}. مثبت بالتجربة {good} من {all}، واستخدموا {} طلب في {} دقيقة. ما نشرنا شيئاً.{left}",
            task.turns,
            (worked(task) + MIN - 1) / MIN
        );
        let id = task.id.clone();
        self.say(room, Who::App, text, json!({ "task": id, "drive": "over" }));
    }

    // ---- what he does ----
    pub(crate) fn decide_open(&mut self, room: &mut Room, t: usize, id: &str, pick: &str) -> Act {
        let pick = head(trim(pick), 600).to_string();
        need(!pick.is_empty(), "اكتب قرارك أولاً.")?;
        let task = &mut room.tasks[t];
        let o = task.drive.iter_mut().flat_map(|d| &mut d.open).find(|o| o.id == id);
        let o = o.ok_or_else(|| UserError::new("تغيّرت القائمة. حدّث الصفحة."))?;
        (o.pick, o.at) = (pick.clone(), now());
        let (text, must, covers) = (o.text.clone(), !o.must.is_empty(), o.covers.clone());
        let mut n = 0;
        let same = format!("{WAITS}{text}");
        for g in task.goals.iter_mut().filter(|g| g.status == GoalState::NeedsYou && g.why == same) {
            (g.status, g.tries, g.errors) = (GoalState::Todo, 0, 0);
            g.why.clear();
            n += 1;
        }
        let tid = task.id.clone();
        self.say(room, Who::User, format!("{text}\n{pick}"), json!({ "task": tid }));
        if must {
            let text = "سجّلنا قرارك. هو يخص البناء فقط: ما ننشر ولا ندفع ولا نرسل شيئاً من هنا.";
            self.say(room, Who::App, text, json!({ "task": tid }));
        }
        let task = &mut room.tasks[t];
        if over(task) {
            if n > 0 || !covers.is_empty() {
                reopen(task);
            } else {
                self.end(room, t)?;
            }
        } else if n > 0 {
            task.report.clear();
        }
        Ok(())
    }
    /// More of what he gave. It never takes anything back.
    pub(crate) fn give_more(&mut self, room: &mut Room, t: usize, asks: u32, minutes: i64, cost: f64) -> Act {
        let task = &mut room.tasks[t];
        need(!matches!(task.status, TaskState::Cancelled), "ألغيت هذه المهمة.")?;
        let Some(d) = &mut task.drive else {
            return Err(UserError::new("هذه المهمة ما هي مسلّمة بالكامل.").into());
        };
        let more = Orders {
            asks: if d.orders.asks > 0 { d.orders.asks + asks.min(200) } else { 0 },
            minutes: if d.orders.minutes > 0 { d.orders.minutes + minutes.clamp(0, 24 * 60) } else { 0 },
            cost: if d.orders.cost > 0.0 { d.orders.cost + cost.clamp(0.0, 1000.0) } else { 0.0 },
            ..d.orders.clone()
        };
        d.orders = more.tidy();
        let some = asks > 0 || minutes > 0 || cost > 0.0;
        d.gave += u32::from(some);
        d.short.clear();
        task.limit = d.orders.minutes;
        task.gave = 0;
        let mut n = 0;
        for g in task.goals.iter_mut().filter(|g| g.why == UNPAID) {
            g.status = GoalState::Todo;
            g.why.clear();
            n += 1;
        }
        let id = task.id.clone();
        if over(task) && (n > 0 || task.gate.as_ref().is_some_and(|g| !g.pass)) {
            task.round = task.round.min(rounds(task).saturating_sub(1));
            reopen(task);
        } else if task.status == TaskState::Paused && task.start_at.is_none() {
            task.status = TaskState::Queued;
            (task.why, task.resume_at) = (String::new(), None);
        }
        self.say(room, Who::User, if some { "زدت الميزانية، كمّلوا." } else { "كمّلوا الناقص." }, json!({ "task": id }));
        Ok(())
    }
    /// Other orders for what is not done yet.
    pub(crate) fn new_orders(&mut self, room: &mut Room, t: usize, o: Orders) -> Act {
        let id = room.tasks[t].id.clone();
        let task = &mut room.tasks[t];
        let was_over = over(task);
        let Some(d) = &mut task.drive else {
            return Err(UserError::new("هذه المهمة ما هي مسلّمة بالكامل.").into());
        };
        let o = o.tidy();
        let run = o.run && !d.orders.run;
        if run {
            d.walked = None;
        }
        d.orders = o;
        (task.limit, task.pace) = (d.orders.minutes, d.orders.pace());
        task.solo = d.orders.say == "gone";
        if d.orders.say != "each" && task.status == TaskState::Approve {
            Self::passed(task);
            task.status = TaskState::Queued;
        }
        let text = if run {
            "سمحت بتشغيل البرامج اللي كتبوها، على نسخة من المشروع وفي هذه المهمة فقط."
        } else {
            "غيّرت اختيارات التسليم. تسري على اللي ما بدؤوا فيه."
        };
        self.say(room, Who::User, text, json!({ "task": id }));
        if was_over && run && !self.busy_here(room) {
            self.walk_out(room, t)?;
        } else if was_over {
            self.end(room, t)?;
        }
        Ok(())
    }
    /// He tried a line himself, or takes that back.
    pub(crate) fn vouch(&mut self, room: &mut Room, t: usize, line: u32) -> Act {
        need(over(&room.tasks[t]) || room.tasks[t].status == TaskState::Paused, "انتظر حتى ينتهون، ثم جرّبه.")?;
        let l = room.tasks[t].drive.iter_mut().flat_map(|d| &mut d.list).find(|l| l.id == line);
        let l = l.ok_or_else(|| UserError::new("تغيّرت القائمة. حدّث الصفحة."))?;
        need(l.his || l.state == "idle" || l.state.is_empty(), "هذا البند انجرّب، ونتيجته مكتوبة.")?;
        if l.his {
            (l.his, l.state, l.why) = (false, "idle".into(), "ما انجرّب.".into());
            l.seen.clear();
        } else {
            (l.his, l.state) = (true, "ok".into());
            l.why.clear();
            l.seen = vec!["جرّبته أنت بنفسك".into()];
        }
        if over(&room.tasks[t]) {
            self.end(room, t)?;
        }
        Ok(())
    }
    /// The list again, for example after he changed a file himself.
    pub fn walk_now(&mut self, id: &str, task: &str) -> Told<()> {
        self.go(id, |s, room| {
            let t = find_task(room, task)?;
            need(over(&room.tasks[t]), "انتظر حتى ينتهون.")?;
            need(!s.busy_here(room), "الفريق يعمل الآن. جرّبها بعد أن ينتهوا.")?;
            if let Some(d) = &mut room.tasks[t].drive {
                d.walked = None;
            }
            need(s.due_a_walk(room, t), "ما فيه شيء نجرّبه.")?;
            s.walk_out(room, t)
        })
    }
    pub fn presets(&self) -> &[Preset] {
        &self.set.presets
    }
    pub fn keep_preset(&mut self, name: &str, o: Orders) -> Told<String> {
        let name = head(trim(name), 60).to_string();
        need(!name.is_empty(), "اكتب اسماً للقالب.")?;
        // what belongs to one project, and what lets a program run, is not carried into another
        let orders = Orders { part: String::new(), logo: String::new(), run: false, ..o.tidy() };
        let id = match self.set.presets.iter_mut().find(|p| p.name == name) {
            Some(p) => {
                p.orders = orders;
                p.id.clone()
            }
            None => {
                need(self.set.presets.len() < MOST, "عندك قوالب كثيرة. احذف منها أولاً.")?;
                let p = Preset { id: fresh(), name, orders, ..Default::default() };
                let id = p.id.clone();
                self.set.presets.push(p);
                id
            }
        };
        self.keep_settings();
        self.settle();
        Ok(id)
    }
    pub fn drop_preset(&mut self, id: &str) {
        self.set.presets.retain(|p| p.id != id);
        self.keep_settings();
        self.settle();
    }
}
