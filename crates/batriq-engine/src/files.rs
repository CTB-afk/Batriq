//! The project's own files: what goes into them, what they were before, and going back.
use crate::history::Meeting;
use crate::kit::slip;
use crate::*;
use batriq_core::answers;
use batriq_core::context::locked_by;
use batriq_core::errors::need;
use batriq_core::gate::hollow;
use batriq_core::keep::{Change, changes, keep, line_diff};
use batriq_core::model::{Goal, GoalState, Made, Round, Slip};
use batriq_core::project::{has, inside, picture, safe_name, safe_picture};
use batriq_core::prompts::{self, ASK_DEPTH, ASK_ROUNDS, Edit};
use batriq_core::re;
use batriq_core::studio::{Studio, arrange, fresh as new_goal};
use batriq_core::text::{Find, len};
use batriq_core::when::{iso, ms};

/// What one task did to a file that was there before it.
#[derive(Debug, Clone, PartialEq)]
pub struct Changed {
    pub file: String,
    /// How it was before this task, in the room's records.
    pub before: Option<String>,
    pub picture: bool,
    pub diff: Option<String>,
    /// It is still in the project.
    pub here: bool,
}
/// Which version of a file the app itself knows of after a turn, by its name. None: it is not there any more.
pub(crate) type Met = IndexMap<String, Option<String>>;

/// Later than whatever was written before it, even within the same moment: the newest file is found by its time.
fn next_time(room: &Room) -> String {
    let last = room.made.last().and_then(|m| ms(&m.at)).unwrap_or(0);
    iso(now_ms().max(last + 1))
}
/// Requests between members have an end: three rounds for a goal, and what was asked for may itself ask once.
pub(crate) fn may_ask(room: &Room, g: &Goal) -> bool {
    room.team.len() > 1 && g.asks < ASK_ROUNDS && g.depth < ASK_DEPTH
}
/// The words that go with something that was made, and for whom they are when a teammate asked for it.
pub(crate) fn deliver(g: &Goal, by: Who, text: &str) -> (String, Option<Vec<Who>>) {
    if let Some(to) = g.asked_by.filter(|to| *to != by) {
        let size = g.size.filter(|_| g.fitted).map_or(String::new(), |(w, h)| format!(" بمقاس {w}x{h}"));
        let text = if text.is_empty() { String::new() } else { format!(" {text}") };
        let done = if g.tries > 0 { "عدّلت" } else { "خلصت" };
        let said = format!("يا {}، {done} اللي طلبته مني: «{}»{size}.{text}\nتبغى شيء ثاني؟", to.name(), g.title);
        return (said, Some(vec![to]));
    }
    let said = if !text.is_empty() {
        text.to_string()
    } else if !g.image() {
        format!("كتبت {}.", g.path())
    } else if g.tries > 0 {
        format!("عدّلت الصورة، وهذه المحاولة {}.", g.tries + 1)
    } else {
        format!("أنشأت «{}».", g.title)
    };
    (said, None)
}
/// `a/b/../c` as `a/c`, the way the original reads a link.
fn tidy(p: &str) -> String {
    let mut out: Vec<&str> = vec![];
    for x in p.split('/') {
        match x {
            "" | "." => {}
            ".." if out.last().is_some_and(|l| *l != "..") => {
                out.pop();
            }
            x => out.push(x),
        }
    }
    out.join("/")
}
/// Files a reviewer needs beside the one he judges: what its author read, what it was built on, and what it points to.
pub(crate) fn near(t: &Task, g: &Goal, names: &[String], body: &str) -> Vec<String> {
    let from = g.path().rsplit_once('/').map_or("", |x| x.0);
    let link = re!(
        r#"(?:src|href)\s*=\s*["']([^"'#?]+)|(?:from|import|require\()\s*["'](\.[^"']+)|url\(\s*["']?([^"')?#]+)"#,
        "i"
    );
    let links = link.find_iter(body).filter_map(|m| {
        let r = m.group(1).or(m.group(2)).or(m.group(3))?;
        Some(tidy(&format!("{from}/{}", &body[r])))
    });
    let built = g.needs.iter().filter_map(|id| t.goal(id)).filter(|x| x.done()).filter_map(|x| x.file.clone());
    let l = unique(g.reads.iter().cloned().chain(built).chain(links)).into_iter();
    l.filter(|f| Some(f) != g.file.as_ref() && !g.also.contains(f) && names.contains(f)).take(8).collect()
}
fn whole(f: &Path) -> bool {
    f.exists() && !hollow(f)
}
fn alike(a: &Path, b: &Path) -> Act<bool> {
    Ok(read(a)? == read(b)?)
}

impl Rooms {
    #[expect(clippy::too_many_arguments, reason = "everything a reviewer says about one piece")]
    pub(crate) fn reject(
        &mut self,
        room: &mut Room,
        t: usize,
        g: usize,
        from: Who,
        problems: Vec<String>,
        checks: &[batriq_core::model::Checked],
        comment: &str,
    ) {
        let most = Rooms::looks(room);
        let task = &mut room.tasks[t];
        let x = &mut task.goals[g];
        x.tries += 1;
        x.problems = problems.clone();
        if from != Who::App {
            let draft = x.draft.clone();
            x.rounds.push(Round { by: Some(from), problems: problems.clone(), draft, ..Default::default() });
            keep_last(&mut x.rounds, 4);
        }
        x.status = if x.tries >= most { GoalState::NeedsYou } else { GoalState::Todo };
        let (id, by, title, out) = (x.id.clone(), x.by, x.title.clone(), x.status == GoalState::NeedsYou);
        let place = x.file.as_ref().map_or(title.clone(), |f| format!("{title} ({f})"));
        for p in problems.iter().take(4) {
            let s = Slip {
                goal: Some(id.clone()),
                what: p.clone(),
                place: place.clone(),
                by,
                from: Some(from),
                kind: "review".into(),
                ..Default::default()
            };
            slip(task, s);
        }
        let first =
            if comment.is_empty() { format!("«{title}» يحتاج تعديلاً.") } else { comment.to_string() };
        let l = if checks.is_empty() { format!("\n{}", dashes(problems)) } else { String::new() };
        let end = if out {
            format!("\nوصل إلى {most} محاولات، والقرار لصاحب المشروع.")
        } else {
            String::new()
        };
        self.say(room, from, format!("{first}{l}{end}"), json!({ "checks": checks }));
    }
    /// Accepted work goes into the project. The file it replaces is kept first, so it can be brought back. Some: two changed the same place, and he chooses.
    pub(crate) fn promote(&mut self, room: &mut Room, t: usize, g: usize) -> Act<Option<String>> {
        let base = self.base(room)?;
        let n = g;
        let g = &room.tasks[t].goals[g];
        let (file, Some(draft)) = (g.path().to_string(), g.draft.clone()) else {
            return Err(broke("a goal without its work"));
        };
        let to = inside(&base, &file).filter(|_| !file.is_empty());
        let to = to.ok_or_else(|| UserError::new(format!("المسار {file} يخرج من مجلد المشروع.")))?;
        if let Some(l) = locked_by(&self.closed(room, Some(&room.tasks[t])), &file) {
            return Err(UserError::new(format!("{file} ممنوع تغييره: {}", l.text)).into());
        }
        let new = self.dir(room, &draft);
        let last = room.made.iter().rev().find(|m| m.file == file).map(|m| m.draft.as_str());
        let written = last.is_some_and(|l| l == draft || l.starts_with("drafts/kept/"));
        if written && to.exists() && alike(&to, &new)? {
            return Ok(None); // written in place, and already recorded
        }
        let draft = match self.meet(room, t, n, &to)? {
            Meeting::Clear => draft,
            Meeting::Joined(d) => {
                room.tasks[t].goals[n].draft = Some(d.clone());
                d
            }
            Meeting::Clash(why) => return Ok(Some(why)),
        };
        let new = self.dir(room, &draft);
        let mut backup = None;
        if to.exists() {
            let rel = format!("drafts/replaced-{}-{}", now_ms(), flat_name(&file));
            copy(&to, &self.dir(room, &rel))?;
            backup = Some(rel);
        }
        let mut half = to.clone().into_os_string();
        half.push(".batriq-tmp");
        let half = PathBuf::from(half);
        copy(&new, &half)?;
        std::fs::rename(&half, &to).map_err(|e| {
            let _ = std::fs::remove_file(&half);
            io(&to, e)
        })?;
        let g = room.tasks[t].goals.iter().find(|x| x.draft.as_ref() == Some(&draft));
        let (by, title) = g.map_or((None, String::new()), |g| (g.by, g.title.clone()));
        let at = next_time(room);
        room.tasks[t].goals[n].base = Some(self.kept_copy(room, &to, &file)?);
        room.made.push(Made { file, draft, backup, by, title, at, ..Default::default() });
        Ok(None)
    }
    /// Undoes the team's latest change to one file. Nothing is deleted: a new file is moved to the records.
    pub fn undo(&mut self, id: &str, file: &str) -> Told<()> {
        self.go(id, |s, room| {
            let gone = || UserError::new("الملف غير موجود.");
            let at = room.made.iter().rposition(|m| m.file == file).ok_or_else(gone)?;
            let m = room.made[at].clone();
            let f = inside(&s.base(room)?, &m.file).filter(|f| f.exists()).ok_or_else(gone)?;
            let same = alike(&f, &s.dir(room, &m.draft))?;
            need(same, "تغيّر الملف بعد أن كتبه الفريق، فلن أستبدله.")?;
            let text = if let Some(b) = &m.backup {
                copy(&s.dir(room, b), &f)?;
                format!("أرجعت {file} إلى نسخته السابقة.")
            } else {
                copy(&f, &s.dir(room, &format!("drafts/removed-{}-{}", now_ms(), flat_name(file))))?;
                delete(&f)?;
                format!("أزلت {file} من المشروع، ونسخته محفوظة في ملفات بطريق.")
            };
            room.made.remove(at);
            room.good.take_if(|g| at < g.made);
            s.say(room, Who::App, text, Value::Null);
            s.save(room);
            Ok(())
        })
    }
    /// Puts every file back as it was the last time everything worked. Nothing is touched unless everything can go back.
    pub fn back(&mut self, id: &str) -> Told<()> {
        self.go(id, |s, room| {
            let good = room.good.clone().filter(|_| s.good_at(room).is_some());
            let good = good.ok_or_else(|| UserError::new("لا توجد نسخة سابقة للرجوع إليها."))?;
            let on = |t: &Task| matches!(t.status, TaskState::Running | TaskState::Queued);
            let busy = room.turn.is_some() || room.tasks.iter().any(on) || s.busy(room);
            need(!busy, "الفريق يعمل الآن. أوقفهم أولاً.")?;
            let root = s.base(room)?;
            let late = room.made[good.made..].to_vec();
            let files = unique(late.iter().map(|m| m.file.clone()));
            let mut mine = vec![];
            for f in &files {
                let last = late.iter().rev().find(|m| m.file == *f).map(|m| s.dir(room, &m.draft));
                let same = match (inside(&root, f), last) {
                    (Some(to), Some(last)) => !to.exists() || alike(&to, &last)?,
                    _ => false,
                };
                if !same {
                    mine.push(f.as_str());
                }
            }
            let text = format!("تغيّرت هذه الملفات بعد أن كتبها الفريق، فلن أستبدلها: {}", mine.join("، "));
            need(mine.is_empty(), &text)?;
            for f in &files {
                let Some(to) = inside(&root, f) else { continue };
                if let Some(b) = late.iter().find(|m| m.file == *f).and_then(|m| m.backup.as_ref()) {
                    copy(&s.dir(room, b), &to)?;
                } else if to.exists() {
                    copy(&to, &s.dir(room, &format!("drafts/removed-{}-{}", now_ms(), flat_name(f))))?;
                    delete(&to)?;
                }
            }
            room.made.truncate(good.made);
            // their work is gone from the project, so it is not finished any more
            for t in room.tasks.iter_mut().filter(|t| t.status == TaskState::Paused) {
                for g in t.goals.iter_mut().filter(|g| g.done() && files.iter().any(|f| f == g.path())) {
                    g.status = GoalState::Todo;
                    (g.tries, g.errors, g.draft, g.checked_by) = (0, 0, None, None);
                    g.problems.clear();
                }
            }
            let what = match good.kind.as_str() {
                "start" => "رجع المشروع إلى ما كان عليه قبل أن تبدأ المهمة",
                "gate" => "رجع المشروع إلى آخر نسخة اجتازت التدقيق",
                _ => "رجعت الصفحة إلى آخر نسخة فُتحت بدون أخطاء",
            };
            let at = batriq_core::when::ms(&good.at).map_or(good.at.clone(), batriq_core::when::spoken);
            let l = dashes(files);
            let text = format!("{what} ({at}). رجع معها:\n{l}\nالنسخ الأحدث محفوظة في المسودات.");
            s.say(room, Who::App, text, Value::Null);
            s.save(room);
            let over = |t: &Task| matches!(t.status, TaskState::Done | TaskState::Attention);
            let paused = room.tasks.last().is_some_and(|t| t.status == TaskState::Paused);
            let t = room.tasks.iter().rposition(over).filter(|_| !paused && s.can.try_pages);
            match t {
                Some(t) if !s.pages(room).is_empty() => s.try_out(room, t),
                _ => Ok(()),
            }
        })
    }

    // ---- what a program changed by itself ----
    /// What a program changed in the project during its turn: kept, listed, and possible to undo, however the turn ended.
    pub(crate) fn record(
        &mut self,
        room: &mut Room,
        q: &Turn,
        before: &Copies,
        mut met: Option<&mut Met>,
    ) -> Act<Vec<String>> {
        let (t, g) = turns::whose(room, q);
        let root = self.base(room)?;
        let after = keep(&root, &self.dir(room, "")).map_err(broke)?;
        let (all_changed, all_gone) = changes(before, &after, &root);
        let goal = t.and_then(|t| Some(&room.tasks[t].goals[g?]));
        let (own, title) = goal.map_or((None, String::new()), |g| (g.file.clone(), g.title.clone()));
        // Teammates may be writing beside him: their own files are theirs to record, and what is recorded here is not new to them.
        let mates = at_once(room).filter(|x| x.id != q.id && self.places.contains_key(&x.id));
        let mates: Vec<Turn> = mates.cloned().collect();
        let theirs = mates.iter().filter_map(|x| {
            let f = t.and_then(|t| room.tasks[t].goal(x.goal.as_deref()?))?.file.clone();
            f.filter(|f| Some(f) != own.as_ref())
        });
        let theirs: Vec<String> = theirs.collect();
        let his = |l: Vec<Change>| -> Vec<Change> { l.into_iter().filter(|c| !theirs.contains(&c.file)).collect() };
        let (changed, lost) = (his(all_changed), his(all_gone));
        // What the owner locked goes back at once, and so does whatever an auditor changed in the work he judges. The other version stays in the records.
        let closed = self.closed(room, t.map(|t| &room.tasks[t]));
        let shut = |c: &&Change| {
            locked_by(&closed, &c.file).is_some() || (q.run && room.made.iter().any(|m| m.file == c.file))
        };
        let wrong: Vec<Change> = changed.iter().chain(&lost).filter(shut).cloned().collect();
        let gone: Vec<&Change> = lost.iter().filter(|c| !shut(c)).collect();
        for c in &wrong {
            let Some(to) = inside(&root, &c.file) else { continue };
            match &c.backup {
                Some(b) => copy(&self.dir(room, b), &to)?,
                None => delete(&to)?,
            }
        }
        let name = q.member.map_or("", Who::name);
        let told = json!({ "task": q.task });
        if !wrong.is_empty() {
            let who = if q.run {
                "غيّرها المدقق أثناء التجربة".to_string()
            } else {
                format!("منعت تغييرها، ولمسها {name}")
            };
            let line =
                |c: &Change| format!("{}{}", c.file, c.draft.as_ref().map_or(String::new(), |d| format!(" ← {d}")));
            let l = dashes(wrong.iter().take(20).map(line));
            let text = format!("رجّعنا ملفات {who}. النسخة الأخرى محفوظة في مجلد السجل:\n{l}");
            self.say(room, Who::App, text, told.clone());
            if let Some(t) = t.filter(|_| !q.run) {
                let l: Vec<&str> = wrong.iter().take(5).map(|x| x.file.as_str()).collect();
                let s = Slip {
                    goal: q.goal.clone().filter(|_| g.is_some()),
                    what: format!("لمس ملفات ممنوعة: {}", l.join("، ")),
                    place: title.clone(),
                    by: q.member,
                    from: Some(Who::App),
                    kind: "limit".into(),
                    fix: "رجّعها التطبيق كما كانت".into(),
                    ..Default::default()
                };
                slip(&mut room.tasks[t], s);
            }
        }
        let kept: Vec<&Change> = changed.iter().filter(|c| !wrong.contains(c)).collect();
        for c in &kept {
            if safe_name(&c.file).is_some() || safe_picture(&c.file).is_some() {
                let at = next_time(room);
                room.made.push(Made {
                    file: c.file.clone(),
                    draft: c.draft.clone().unwrap_or_default(),
                    backup: c.backup.clone(),
                    by: q.member,
                    title: title.clone(),
                    at,
                    ..Default::default()
                });
            }
        }
        for c in changed.iter().chain(&lost) {
            let to = if wrong.contains(c) { c.backup.clone() } else { c.draft.clone() };
            for x in &mates {
                let Some(b) = self.places.get_mut(&x.id) else { continue };
                match &to {
                    Some(to) => b.insert(c.file.clone(), to.clone()),
                    None => b.shift_remove(&c.file),
                };
            }
            if let Some(met) = met.as_deref_mut() {
                met.insert(c.file.clone(), to);
            }
        }
        for x in &mates {
            if let Some(b) = self.places.get(&x.id) {
                self.mark(room, x, b)?;
            }
        }
        let kept: Vec<String> = kept.into_iter().map(|c| c.file.clone()).collect();
        if let Some(t) = t {
            let task = &mut room.tasks[t];
            let l = unique(task.dropped.drain(..).chain(gone.iter().map(|x| x.file.clone())));
            task.dropped = l.into_iter().filter(|f| !kept.contains(f)).collect();
            if let Some(g) = g {
                let g = &mut task.goals[g];
                let l = unique(g.also.drain(..).chain(kept.iter().cloned()));
                let good = |f: &String| Some(f) != g.file.as_ref() && safe_name(f).is_some();
                g.also = l.into_iter().filter(good).take(12).collect();
            }
        }
        if !gone.is_empty() {
            let n = if gone.len() == 1 { "ملفاً".to_string() } else { format!("{} ملفات", gone.len()) };
            let line = |x: &&Change| format!("{} ← {}", x.file, x.backup.as_deref().unwrap_or(""));
            let l = dashes(gone.iter().take(20).map(line));
            let text = format!("حذف {name} {n} من المشروع، ونسخها محفوظة في مجلد السجل:\n{l}");
            self.say(room, Who::App, text, told);
        }
        Ok(kept)
    }
    /// A turn that was writing in the project itself when the computer went off: what it changed is recorded now, as if it had ended.
    pub(crate) fn cut_off(&mut self, room: &mut Room) {
        let l = std::fs::read_dir(self.dir(room, "drafts")).into_iter().flatten().flatten();
        let mut l: Vec<PathBuf> = l
            .filter(|f| re!(r"^open-turn[\w-]*\.json$").is(&f.file_name().to_string_lossy()))
            .map(|f| f.path())
            .collect();
        l.sort();
        let mut met = Met::new();
        for f in l {
            // the folder is away: looked at again before work goes on
            if let Err(e) = self.cut_one(room, &f, &mut met) {
                e.log();
            }
        }
    }
    fn cut_one(&mut self, room: &mut Room, f: &Path, met: &mut Met) -> Act {
        // still being written now
        let id = f.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        if self.running.contains(id.trim_start_matches("open-turn-")) {
            return Ok(());
        }
        let v: Value = serde_json::from_slice(&read(f)?).map_err(broke)?;
        let q: Turn = serde_json::from_value(v["q"].clone()).map_err(broke)?;
        let l: Vec<(String, String)> = serde_json::from_value(v["before"].clone()).map_err(broke)?;
        let mut before: Copies = l.into_iter().collect();
        // what the one before already wrote down
        for (file, to) in met.iter() {
            match to {
                Some(to) => before.insert(file.clone(), to.clone()),
                None => before.shift_remove(file),
            };
        }
        let n = self.record(room, &q, &before, Some(met))?;
        delete(f)?;
        if !n.is_empty() {
            let text = format!(
                "انقطع دور {} قبل أن يكتمل. ما تغيّر في المشروع من بدايته مسجل ويمكن الرجوع عنه:\n{}",
                q.member.map_or("", Who::name),
                dashes(n.into_iter().take(20))
            );
            self.say(room, Who::App, text, json!({ "task": q.task }));
            self.save(room);
        }
        Ok(())
    }
    /// The last time anybody in this project wrote this file: where its copy is.
    fn wrote(&self, room: &Room, file: &str) -> Option<PathBuf> {
        let mut best: Option<(&Made, PathBuf)> = None;
        for r in self.chats(room) {
            for m in r.made.iter().filter(|m| m.file == file) {
                if best.as_ref().is_none_or(|(b, _)| m.at >= b.at) {
                    best = Some((m, self.dir(r, &m.draft)));
                }
            }
        }
        best.map(|x| x.1)
    }
    /// Before work goes on: is everything that was finished still there and whole? Finished goals are never done again unless nothing of them is left.
    pub(crate) fn sound(&mut self, room: &mut Room, t: usize) -> Act {
        self.cut_off(room);
        let root = self.base(room)?;
        let (mut back, mut again, mut yours): (Vec<String>, Vec<String>, Vec<String>) = (vec![], vec![], vec![]);
        for i in 0..room.tasks[t].goals.len() {
            let g = &room.tasks[t].goals[i];
            let draft = g.draft.as_ref().map(|d| self.dir(room, d));
            if !g.done() && draft.as_ref().is_some_and(|d| !whole(d)) {
                let g = &mut room.tasks[t].goals[i];
                g.draft = None;
                if g.status == GoalState::Check {
                    g.status = GoalState::Todo;
                    again.push(g.title.clone());
                }
            }
            let g = &room.tasks[t].goals[i];
            let Some(file) = g.file.clone().filter(|f| g.done() && !room.tasks[t].dropped.contains(f)) else {
                continue;
            };
            let Some(to) = inside(&root, &file) else { continue };
            let last = self.wrote(room, &file);
            if whole(&to) {
                if let Some(last) = last.filter(|l| whole(l))
                    && !alike(&to, &last)?
                {
                    yours.push(file);
                }
            } else if let Some(from) = last.into_iter().chain(draft).find(|f| whole(f)) {
                copy(&from, &to)?;
                back.push(file);
            } else {
                let g = &mut room.tasks[t].goals[i];
                g.status = GoalState::Todo;
                (g.tries, g.errors, g.draft) = (0, 0, None);
                again.push(g.title.clone());
            }
        }
        let resumed = std::mem::take(&mut room.tasks[t].resumed);
        if !resumed && back.is_empty() && again.is_empty() {
            return Ok(());
        }
        let (back, yours) = (unique(back).join("، "), unique(yours).join("، "));
        let task = &mut room.tasks[t];
        let done = task.goals.iter().filter(|g| g.done()).count();
        if !yours.is_empty() {
            let note = format!("عدّل صاحب المشروع هذه الملفات بنفسه بعدكم، فابنوا على نسخته: {yours}");
            if !task.notes.contains(&note) {
                task.notes.push(note);
            }
        }
        let some = |l: &str, text: &str| (!l.is_empty()).then(|| format!("{text}: {l}"));
        let text = parts(
            [
                Some(format!("نكمل من آخر نقطة محفوظة: خلص {done} من {}، وما ينعاد منها شيء.", task.goals.len())),
                some(&back, "رجّعنا ملفات ناقصة أو تالفة من نسختها المحفوظة")
                    .or_else(|| Some("فحصنا ملفات المشروع قبل ما نكمل، وكلها موجودة.".into())),
                some(&again.join("، "), "هذه ما بقي منها نسخة سليمة، فينعاد شغلها"),
                some(&yours, "عدّلتها أنت بعدهم، وتبقى نسختك"),
            ],
            "\n",
        );
        let id = task.id.clone();
        self.say(room, Who::App, text, json!({ "task": id, "resumed": true }));
        Ok(())
    }

    // ---- what changed ----
    /// The files of the latest task that changed any, as they were and as they are: its identifier, its words, and each file.
    pub fn changes(&self, id: &str) -> Told<Option<(String, String, Vec<Changed>)>> {
        let room = self.get(id).ok_or_else(|| UserError::new(desk::GONE))?;
        let did = |t: &Task| t.base.is_some_and(|b| room.made.len() > b);
        let Some(t) = room.tasks.iter().rposition(did) else { return Ok(None) };
        let base = self.base(room)?;
        let text = self.edits(room, t, None).map_err(|e| e.told())?;
        let one = |(file, before): (String, Option<String>)| Changed {
            before,
            picture: picture(&file),
            diff: text.iter().find(|e| e.file == file).map(|e| e.text.clone()).filter(|_| {
                // a file shown whole has no lines to compare
                text.iter().any(|e| e.file == file && e.old.is_none())
            }),
            here: has(&base, &file),
            file,
        };
        let l = first_copies(room, t).into_iter().map(one).collect();
        let t = &room.tasks[t];
        Ok(Some((t.id.clone(), batriq_core::text::head(&t.text, 120).to_string(), l)))
    }
    /// What this task did to files that were there before it; for one goal, what its draft would do.
    pub(crate) fn edits(&self, room: &Room, t: usize, g: Option<usize>) -> Act<Vec<Edit>> {
        let first = first_copies(room, t);
        let root = self.base(room)?;
        let goal = g.map(|g| &room.tasks[t].goals[g]);
        let text = |p: PathBuf| read_string(&p).ok();
        let files: Vec<String> = match goal {
            Some(g) => g.file.iter().cloned().collect(),
            None => first.keys().cloned().collect(),
        };
        let (mut out, mut left) = (vec![], 24_000usize);
        for f in files {
            if f.is_empty() || picture(&f) || left < 500 {
                continue;
            }
            let here = || inside(&root, &f).and_then(text);
            let old = match (first.get(&f), goal) {
                (Some(copy), _) => copy.as_ref().and_then(|c| text(self.dir(room, c))),
                (None, Some(_)) => here(),
                (None, None) => None,
            };
            let new = match goal {
                Some(g) => g.draft.as_ref().and_then(|d| text(self.dir(room, d))),
                None => here(),
            };
            let (Some(old), Some(new)) = (old.filter(|o| !o.is_empty() && !o.contains('\0')), new) else { continue };
            let Some(d) = line_diff(&old, &new, left.min(8000)) else { continue };
            let close = d.same * 4 >= d.of;
            // written anew: whoever judges it sees how it was
            if !(close && d.left == 0) && len(&old) <= left {
                left -= len(&old);
                out.push(Edit { file: f, old: Some(old), same: 0, of: 0, text: String::new(), left: 0 });
            } else if close {
                left = left.saturating_sub(len(&d.text));
                out.push(Edit { file: f, old: None, same: d.same, of: d.of, text: d.text, left: d.left });
            }
        }
        Ok(out)
    }

    // ---- what teammates ask of each other ----
    /// `from` needs something for goal `g`: each request becomes a goal of the teammate, and `g` waits for it. True when something was asked.
    pub(crate) fn request(&mut self, room: &mut Room, t: usize, g: usize, from: Who, l: &[Value]) -> Act<bool> {
        // what is already there is read, not asked of anybody
        let (reads, l): (Vec<&Value>, Vec<&Value>) = l.iter().partition(|a| a["type"] == "read");
        let l: Vec<Value> = l.into_iter().cloned().collect();
        let base = self.base(room)?;
        let goal = &mut room.tasks[t].goals[g];
        let mut read = false;
        for f in reads.into_iter().filter_map(|a| a["file"].as_str()).filter_map(batriq_core::project::safe_name) {
            // once for each file: what he already got whole does not come a second time
            if goal.wanted.len() < 6 && Some(&f) != goal.file.as_ref() && !goal.wanted.contains(&f) && has(&base, &f) {
                if !goal.reads.contains(&f) {
                    goal.reads.push(f.clone());
                }
                goal.wanted.push(f);
                read = true;
            }
        }
        if l.is_empty() || !may_ask(room, &room.tasks[t].goals[g]) {
            return Ok(read);
        }
        let makers = self.makers(room);
        let task = &mut room.tasks[t];
        let (asks, lost) = answers::asks(&l, from, &room.team, &makers, task.goals[g].file.as_deref());
        let (mut new, mut reused): (Vec<String>, bool) = (vec![], false);
        let id = task.goals[g].id.clone();
        let depth = task.goals[g].depth + 1;
        task.goals[g].asks += 1;
        for a in asks {
            let a = a.goal;
            let same = |x: &Goal| {
                x.what == a.what
                    && match (&a.file, &a.stem) {
                        (Some(f), _) => x.file.as_ref() == Some(f),
                        (None, Some(s)) => x.stem.as_ref() == Some(s),
                        _ => false,
                    }
            };
            // already on somebody's list
            if let Some(x) = task.goals.iter().find(|x| !x.done() && same(x)) {
                let x = x.id.clone();
                if !leads(task, &x, &id) && !task.goals[g].needs.contains(&x) {
                    task.goals[g].needs.push(x.clone());
                    new.push(x);
                }
                continue;
            }
            // already delivered: it is handed over, not made again
            let ready = task.goals.iter().find(|x| {
                let said = || std::iter::once(&x.title).chain(&x.check).cloned().collect::<Vec<_>>();
                x.done() && x.id != id && same(x) && !prompts::adds(&a.title, &said())
            });
            if let Some(x) = ready.map(|x| x.id.clone()) {
                if !task.goals[g].have.contains(&x) {
                    task.goals[g].have.push(x);
                }
                reused = true;
                continue;
            }
            let made = new_goal(Goal { asked_by: Some(from), ask_for: Some(id.clone()), depth, needs: vec![], ..a });
            task.goals[g].needs.push(made.id.clone());
            new.push(made.id.clone());
            task.goals.push(made);
        }
        if new.iter().any(|id| task.goal(id).is_some_and(Goal::image)) {
            arrange(task, &Studio::default());
        }
        task.cap += new.len() as u32 * 8;
        let new: Vec<Goal> = new.iter().filter_map(|id| task.goal(id).cloned()).collect();
        let task = task.id.clone();
        for m in unique(new.iter().filter_map(|x| x.member)) {
            let order = new.iter().filter(|x| x.member == Some(m)).map(|x| {
                let size = x.size.map(|(w, h)| format!("{w}x{h}"));
                json!({ "title": x.title, "size": size, "file": x.file.as_ref().or(x.stem.as_ref()) })
            });
            let order: Vec<Value> = order.collect();
            let told = json!({ "task": task, "re": [m], "order": order });
            self.say(room, from, format!("يا {}، أحتاج منك:", m.name()), told);
        }
        if lost > 0 {
            let n = if lost == 1 { "طلب واحد".to_string() } else { format!("{lost} طلبات") };
            let text = format!("{n} من {} لم يكن قابلاً للتنفيذ، فلم يصل لأحد.", from.name());
            self.say(room, Who::App, text, Value::Null);
        }
        Ok(!new.is_empty() || reused || read)
    }
}
/// How each file was before this task touched it.
fn first_copies(room: &Room, t: usize) -> IndexMap<String, Option<String>> {
    let mut first = IndexMap::new();
    let from = room.tasks[t].base.unwrap_or(room.made.len());
    for m in room.made.iter().skip(from) {
        first.entry(m.file.clone()).or_insert_with(|| m.backup.clone());
    }
    first
}
/// Does this goal wait for that one, however far?
fn leads(t: &Task, from: &str, to: &str) -> bool {
    let (mut seen, mut next) = (vec![], vec![from.to_string()]);
    while let Some(id) = next.pop() {
        if id == to {
            return true;
        }
        if !seen.contains(&id) {
            next.extend(t.goal(&id).into_iter().flat_map(|g| g.needs.iter().cloned()));
            seen.push(id);
        }
    }
    false
}
