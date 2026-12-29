//! Every version of the project's files: points that are kept by themselves or when he says so, what each would bring back, two changes to one file, and a project of its own from an earlier point.
use crate::*;
use batriq_core::errors::need;
use batriq_core::keep::{Copies, hex, keep, line_diff};
use batriq_core::merge::{Part, Take, clashes, merge, whole};
use batriq_core::model::{Clash, GoalState, Made, Point};
use batriq_core::project::{inside, picture, safe_name};
use batriq_core::text::{head, trim};

/// Points the app made by itself: the oldest go first. What he named stays.
const POINTS: usize = 40;
/// Longer texts are not put together line by line.
const TEXT: u64 = 2_000_000;
pub const FORGOTTEN: &str = "هذه النقطة لم تعد موجودة.";

/// What going back to a point would do.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Effect {
    /// Files that would be as they were then, and are not now.
    pub back: Vec<String>,
    /// Files that are gone now and would come back.
    pub again: Vec<String>,
    /// What the team made after it: moved to the records.
    pub away: Vec<String>,
    /// What he added himself after it stays.
    pub his: Vec<String>,
    pub same: usize,
}
/// One version of one file.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub copy: String,
    pub at: String,
    pub by: Option<Who>,
    /// The goal it was made for, or the point's name.
    pub why: String,
    /// now | made | or the kind of the point
    pub kind: String,
}
/// A draft on its way into the project, and what is there already.
pub(crate) enum Meeting {
    /// Nothing stands in the way.
    Clear,
    /// Both changes in one text: this one goes in.
    Joined(String),
    /// He chooses. Why, in words.
    Clash(String),
}
/// The text of a file, when it is one.
fn text_of(p: &Path) -> Option<String> {
    let small = std::fs::metadata(p).is_ok_and(|m| m.len() <= TEXT);
    let b = std::fs::read(p).ok().filter(|_| small)?;
    if b.contains(&0) { None } else { String::from_utf8(b).ok() }
}
/// Members leave out the line end after the last line, and that is no change of theirs.
fn ended_like(old: &str, mut new: String) -> String {
    if old.ends_with('\n') && !new.ends_with('\n') {
        new.push('\n');
    }
    new
}
fn same(a: &Path, b: &Path) -> bool {
    let size = |p: &Path| std::fs::metadata(p).map(|m| m.len()).ok();
    size(a).is_some() && size(a) == size(b) && std::fs::read(a).ok() == std::fs::read(b).ok()
}

impl Rooms {
    // ---- points ----
    fn manifest(&self, room: &Room, id: &str) -> PathBuf {
        self.dir(room, &format!("drafts/points/{id}.json"))
    }
    pub(crate) fn files_at(&self, room: &Room, id: &str) -> Copies {
        let b = std::fs::read(self.manifest(room, id)).ok();
        b.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    /// All the project's files as they are now, under one name. The same content is kept once, so a point costs only what changed.
    pub(crate) fn point(&self, room: &mut Room, kind: &str, name: &str, task: Option<&str>) -> Act<Option<String>> {
        let root = self.place(room);
        if !root.exists() {
            return Ok(None);
        }
        let last = room.points.last().map(|p| p.id.clone());
        let old = last.as_ref().map(|id| self.files_at(room, id)).unwrap_or_default();
        let files = keep(&root, &self.dir(room, "")).map_err(broke)?;
        // nothing changed since the last one: an automatic point would only say the same again
        if kind != "named" && last.is_some() && files == old {
            return Ok(last);
        }
        let id = fresh();
        write(&self.manifest(room, &id), &serde_json::to_vec(&files).map_err(broke)?)?;
        room.points.push(Point {
            id: id.clone(),
            kind: kind.into(),
            name: name.into(),
            at: now(),
            task: task.map(Into::into),
            files: files.len(),
            ..Default::default()
        });
        while room.points.iter().filter(|p| p.kind != "named").count() > POINTS {
            let Some(at) = room.points.iter().position(|p| p.kind != "named") else { break };
            let p = room.points.remove(at);
            let _ = std::fs::remove_file(self.manifest(room, &p.id));
        }
        Ok(Some(id))
    }
    /// Before the first change of a task: how everything was.
    pub(crate) fn before_task(&self, room: &mut Room, t: usize) -> Act {
        let id = room.tasks[t].id.clone();
        if room.points.iter().any(|p| p.kind == "start" && p.task.as_ref() == Some(&id)) {
            return Ok(());
        }
        let name = batriq_core::text::brief(&room.tasks[t].text, 80);
        // the last point may already say the same: it is his start all the same
        let was = room.points.len();
        self.point(room, "start", &name, Some(&id))?;
        if room.points.len() == was
            && let Some(p) = room.points.last_mut().filter(|p| p.kind != "named")
        {
            (p.kind, p.task, p.name) = ("start".into(), Some(id), name);
        }
        Ok(())
    }
    pub fn name_point(&mut self, id: &str, name: &str) -> Told<()> {
        self.go(id, |s, room| {
            let name = head(trim(name), 80).to_string();
            need(!name.is_empty(), "اكتب اسماً للنقطة.")?;
            s.base(room)?;
            s.point(room, "named", &name, None)?;
            s.save(room);
            Ok(())
        })
    }
    pub fn drop_point(&mut self, id: &str, point: &str) -> Told<()> {
        self.go(id, |s, room| {
            let _ = std::fs::remove_file(s.manifest(room, point));
            room.points.retain(|p| p.id != point);
            s.save(room);
            Ok(())
        })
    }
    fn effect(&self, room: &Room, point: &str) -> Effect {
        let (root, files) = (self.place(room), self.files_at(room, point));
        let mut e = Effect::default();
        for (f, copy) in &files {
            match inside(&root, f) {
                Some(to) if !to.exists() => e.again.push(f.clone()),
                Some(to) if same(&to, &self.dir(room, copy)) => e.same += 1,
                Some(_) => e.back.push(f.clone()),
                None => {}
            }
        }
        for f in batriq_core::project::list_files(&root, 5000).into_iter().filter(|f| !files.contains_key(f)) {
            if room.made.iter().any(|m| m.file == f) { e.away.push(f) } else { e.his.push(f) }
        }
        e
    }
    pub fn effect_of(&self, id: &str, point: &str) -> Option<Effect> {
        let room = self.get(id)?;
        room.points.iter().any(|p| p.id == point).then(|| self.effect(room, point))
    }
    pub(crate) fn still(&self, room: &Room) -> Told<()> {
        let on = |t: &Task| matches!(t.status, TaskState::Running | TaskState::Queued);
        let busy = room.turn.is_some() || room.tasks.iter().any(on) || self.busy(room);
        need(!busy, "الفريق يعمل الآن. أوقفهم أولاً.")
    }
    /// The project, or one file of it, as it was at that point. What is there now is kept as a point of its own first.
    pub fn go_to_point(&mut self, id: &str, point: &str, only: Option<&str>) -> Told<()> {
        self.go(id, |s, room| {
            s.still(room)?;
            need(!room.rights.read_only, "هذا المشروع للقراءة فقط. ألغها أولاً من صلاحيات المشروع.")?;
            let p = room.points.iter().find(|p| p.id == point).cloned().ok_or_else(|| UserError::new(FORGOTTEN))?;
            let root = s.base(room)?;
            let files = s.files_at(room, point);
            let mut e = s.effect(room, point);
            if let Some(f) = only {
                e.back.retain(|x| x == f);
                e.again.retain(|x| x == f);
                e.away.clear();
            }
            let all: Vec<String> = e.back.iter().chain(&e.again).cloned().collect();
            need(!(all.is_empty() && e.away.is_empty()), "ما فيه شيء يتغيّر: الملفات مثل ما كانت.")?;
            for f in &all {
                need(
                    files.get(f).is_some_and(|c| s.dir(room, c).exists()),
                    "نسخة من هذه النقطة ناقصة، فلم نغيّر شيئاً.",
                )?;
            }
            // nothing is touched before everything that is there is safe
            s.point(room, "back", &p.name, None)?;
            let now_there = room.points.last().map(|p| s.files_at(room, &p.id)).unwrap_or_default();
            let safe = |f: &String| now_there.contains_key(f);
            need(e.back.iter().chain(&e.away).all(safe), "ملف في المشروع أكبر من أن نحفظ نسخته، فلم نغيّر شيئاً.")?;
            for f in &all {
                let (Some(to), Some(from)) = (inside(&root, f), files.get(f)) else { continue };
                copy(&s.dir(room, from), &to)?;
                let title = format!("رجوع إلى «{}»", p.name);
                let backup = now_there.get(f).cloned();
                room.made.push(Made {
                    file: f.clone(),
                    draft: from.clone(),
                    backup,
                    by: Some(Who::User),
                    title,
                    at: now(),
                    ..Default::default()
                });
            }
            for f in &e.away {
                if let Some(to) = inside(&root, f) {
                    delete(&to)?;
                }
            }
            let l = dashes(all.iter().chain(&e.away).take(30).cloned());
            let what = if only.is_some() { "رجع الملف" } else { "رجع المشروع" };
            let text =
                format!("{what} إلى نقطة «{}». تغيّرت هذه الملفات:\n{l}\nوحفظنا الوضع اللي قبلها نقطة لحالها.", p.name);
            s.deed(room, Some(Who::User), "restore", &p.name, only.unwrap_or(""), None, Some(true));
            s.say(room, Who::App, text, Value::Null);
            s.save(room);
            Ok(())
        })
    }
    /// A project of its own from that point. The one it came from is not touched.
    pub fn branch(&mut self, id: &str, point: &str) -> Told<String> {
        let gone = || UserError::new(FORGOTTEN);
        let room = self.get(id).ok_or_else(|| UserError::new("هذا المشروع غير موجود."))?;
        let p = room.points.iter().find(|p| p.id == point).ok_or_else(gone)?;
        let files = self.files_at(room, point);
        need(!files.is_empty(), "هذه النقطة ما فيها ملفات.")?;
        let new = NewRoom {
            title: head(&format!("{} · {}", desk::name(room), p.name), 80).to_string(),
            team: room.team.clone(),
            again: true,
            ..Default::default()
        };
        let from: Vec<(String, PathBuf)> = files.iter().map(|(f, c)| (f.clone(), self.dir(room, c))).collect();
        need(from.iter().all(|x| x.1.exists()), "نسخة من هذه النقطة ناقصة، فلم نغيّر شيئاً.")?;
        let made = self.create(new)?;
        self.go(&made, |s, room| {
            let root = s.base(room)?;
            for (f, c) in &from {
                if let Some(to) = safe_name(f).and_then(|f| inside(&root, &f)) {
                    copy(c, &to)?;
                }
            }
            s.point(room, "start", "", None)?;
            s.save(room);
            Ok(())
        })?;
        Ok(made)
    }

    // ---- one file ----
    /// Every version that is kept of it, the newest first.
    pub fn versions(&self, id: &str, file: &str) -> Vec<Version> {
        let Some(room) = self.get(id) else { return vec![] };
        let mut l: Vec<Version> = vec![];
        for m in room.made.iter().filter(|m| m.file == file) {
            l.push(Version {
                copy: m.draft.clone(),
                at: m.at.clone(),
                by: m.by,
                why: m.title.clone(),
                kind: "made".into(),
            });
        }
        for p in &room.points {
            if let Some(c) = self.files_at(room, &p.id).get(file) {
                l.push(Version {
                    copy: c.clone(),
                    at: p.at.clone(),
                    by: None,
                    why: p.name.clone(),
                    kind: p.kind.clone(),
                });
            }
        }
        l.sort_by(|a, b| b.at.cmp(&a.at));
        // the same content one after the other is one version
        l.dedup_by(|b, a| {
            let one = same(&self.dir(room, &a.copy), &self.dir(room, &b.copy));
            // the name he gave it says more than the app's own
            if one && b.kind == "named" {
                std::mem::swap(a, b);
            }
            one
        });
        if inside(&self.place(room), file).is_some_and(|f| f.exists()) {
            l.insert(0, Version { copy: String::new(), at: now(), by: None, why: String::new(), kind: "now".into() });
        }
        l.truncate(60);
        l
    }
    /// The last version that is not the same as the file is now.
    pub fn last_other(&self, id: &str, file: &str) -> Option<String> {
        let now = self.version_path(id, file, "");
        let differs = |c: &String| match (&now, self.version_path(id, file, c)) {
            (Some(now), Some(p)) => !same(now, &p),
            _ => true,
        };
        self.versions(id, file).into_iter().map(|v| v.copy).filter(|c| !c.is_empty()).find(differs)
    }
    /// The copy a point has of a file.
    pub fn of_point(&self, id: &str, point: &str, file: &str) -> Option<String> {
        self.files_at(self.get(id)?, point).get(file).cloned()
    }
    /// Where a version is on the disk. An empty name is the file as it is now.
    pub fn version_path(&self, id: &str, file: &str, copy: &str) -> Option<PathBuf> {
        let room = self.get(id)?;
        if copy.is_empty() {
            return inside(&self.place(room), file).filter(|f| f.is_file());
        }
        self.file_of(id, copy)
    }
    /// Every file that is not the same in two points: its name, and its copy in each.
    pub fn between_points(&self, id: &str, a: &str, b: &str) -> Vec<(String, Option<String>, Option<String>)> {
        let Some(room) = self.get(id) else { return vec![] };
        let (a, b) = (self.files_at(room, a), self.files_at(room, b));
        let mut l: Vec<_> = a.keys().chain(b.keys().filter(|f| !a.contains_key(*f))).cloned().collect();
        l.sort();
        let both = l.into_iter().map(|f| (f.clone(), a.get(&f).cloned(), b.get(&f).cloned()));
        both.filter(|(_, x, y)| x != y).collect()
    }
    /// What differs between two versions of a text. None: nothing, or it is no text.
    pub fn between(&self, id: &str, file: &str, a: &str, b: &str) -> Option<String> {
        let (a, b) = (self.version_path(id, file, a)?, self.version_path(id, file, b)?);
        Some(line_diff(&text_of(&a)?, &text_of(&b)?, 60_000)?.text)
    }

    // ---- two changes to one file ----
    /// The file as its author gets it. What is written later is measured against it.
    pub(crate) fn seen_by_author(&self, room: &mut Room, t: usize, g: usize) -> Act {
        self.before_task(room, t)?;
        let goal = &mut room.tasks[t].goals[g];
        let id = Some(&goal.id);
        if room.clashes.iter().any(|c| c.goal.as_ref() == id) {
            room.clashes.retain(|c| c.goal.as_ref() != id);
            goal.draft = None; // he begins again, from the file as it is now
        }
        if goal.draft.is_some() {
            return Ok(()); // he goes on from his own draft, which began from what was there then
        }
        let root = self.place(room);
        let file = room.tasks[t].goals[g].path().to_string();
        let now = inside(&root, &file).filter(|f| !file.is_empty() && f.is_file());
        room.tasks[t].goals[g].base = Some(match now {
            Some(f) => self.kept_copy(room, &f, &file)?,
            None => String::new(),
        });
        Ok(())
    }
    pub(crate) fn kept_copy(&self, room: &Room, from: &Path, name: &str) -> Act<String> {
        let b = read(from)?;
        let kind = Path::new(name).extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase()));
        let rel = format!("drafts/kept/{}{}", &hex(&b)[..32], kind.unwrap_or_default());
        let to = self.dir(room, &rel);
        if !to.exists() {
            write(&to, &b)?;
        }
        Ok(rel)
    }
    /// Before a draft is written over a file: did somebody change it since its author read it? Changes in different places come together, and he is told.
    /// The same place, or a picture, waits for him. Nothing is ever written over in silence.
    pub(crate) fn meet(&self, room: &mut Room, t: usize, g: usize, to: &Path) -> Act<Meeting> {
        let goal = &room.tasks[t].goals[g];
        let (Some(base), Some(draft)) = (goal.base.clone(), goal.draft.clone()) else {
            return Ok(Meeting::Clear);
        };
        let task = Some(room.tasks[t].id.clone());
        let goal = &room.tasks[t].goals[g];
        let c = Clash {
            task,
            goal: Some(goal.id.clone()),
            file: goal.path().to_string(),
            title: goal.title.clone(),
            base,
            theirs: draft,
            by: goal.by.or(goal.member),
            ..Default::default()
        };
        self.three(room, c, to)
    }
    /// The file as it was, as it is, and as somebody wants it.
    fn three(&self, room: &mut Room, mut c: Clash, to: &Path) -> Act<Meeting> {
        if !to.is_file() {
            return Ok(Meeting::Clear);
        }
        let (was, new) = (self.dir(room, &c.base), self.dir(room, &c.theirs));
        if (!c.base.is_empty() && same(to, &was)) || same(to, &new) {
            return Ok(Meeting::Clear);
        }
        let file = c.file.clone();
        c.mine = self.kept_copy(room, to, &file)?;
        if !c.base.is_empty()
            && (same(&new, &was) || text_of(&was).zip(text_of(&new)).is_some_and(|(o, n)| ended_like(&o, n) == o))
        {
            return Ok(Meeting::Joined(c.mine)); // he changed nothing in it, so what is there stays
        }
        // whoever changed it: a teammate whose work the app wrote, or he himself
        let mate = room.made.iter().rev().find(|m| m.file == file).filter(|m| same(to, &self.dir(room, &m.draft)));
        let other = mate.and_then(|m| m.by).unwrap_or(Who::User);
        let old = if c.base.is_empty() { Some(String::new()) } else { text_of(&was) };
        let parts = match (old, text_of(to), text_of(&new)) {
            (Some(o), Some(a), Some(b)) if !picture(&file) => Some((merge(&o, &a, &ended_like(&o, b)), a)),
            _ => None,
        };
        let who = if other == Who::User { "أنت".to_string() } else { other.name().to_string() };
        let author = c.by.map_or("", Who::name);
        if let Some((l, a)) = parts.as_ref().filter(|(l, _)| clashes(l) == 0) {
            let rel = format!("drafts/joined-{}-{}", now_ms(), flat_name(&file));
            write(&self.dir(room, &rel), whole(l, &[], a).as_bytes())?;
            let text = format!(
                "{file} عدّله {who} و{author} في مواضع مختلفة، فجمعنا التعديلين. النسختان محفوظتان في سجل الملف."
            );
            self.say(room, Who::App, text, json!({ "task": c.task }));
            self.deed(room, c.by, "joined", &file, other.id(), c.task.as_deref(), Some(true));
            return Ok(Meeting::Joined(rel));
        }
        room.clashes.retain(|x| x.goal != c.goal || x.file != file);
        self.deed(room, c.by, "clash", &file, other.id(), c.task.as_deref(), None);
        (c.id, c.other, c.at) = (fresh(), Some(other), now());
        room.clashes.push(c);
        Ok(Meeting::Clash(format!("{file} عدّله {who} و{author} في نفس المكان. ما كتبنا فوق أي نسخة، والقرار لك.")))
    }
    /// Where a turn with commands works: the project itself, or a copy of it when he keeps them apart.
    pub(crate) fn work_in(&mut self, room: &Room, q: &Turn, before: &Copies, base: PathBuf) -> Act<PathBuf> {
        // he works in the folder itself, so what he is not to read must not be in it
        let blind = self.withheld(room);
        if !room.apart && blind.is_empty() {
            return Ok(base);
        }
        let work = self.dir(room, &format!("work/{}", q.id));
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(&work).map_err(broke)?;
        for (f, c) in before.iter().filter(|x| !batriq_core::mind::kept_from(&blind, x.0)) {
            if let Some(to) = inside(&work, f) {
                copy(&self.dir(room, c), &to)?;
            }
        }
        self.works.insert(q.id.clone(), work.clone());
        Ok(work)
    }
    /// What he changed in his copy comes into the project. Gives how the project was just before that, and why something waits for the owner.
    pub(crate) fn bring_back(
        &mut self,
        room: &mut Room,
        q: &Turn,
        before: &Copies,
        work: &Path,
    ) -> Act<(Copies, Option<String>)> {
        let root = self.base(room)?;
        let own = self.dir(room, "");
        let now = keep(&root, &own).map_err(broke)?;
        let after = keep(work, &own).map_err(broke)?;
        let blind = self.withheld(room);
        let mut before = before.clone();
        before.retain(|f, _| !batriq_core::mind::kept_from(&blind, f));
        let before = &before;
        let (changed, gone) = batriq_core::keep::changes(before, &after, work);
        let mut waits = None;
        for c in &changed {
            let (Some(to), Some(new)) = (inside(&root, &c.file), c.draft.clone()) else { continue };
            let put =
                match self.compare_three(room, q, &c.file, c.backup.clone().unwrap_or_default(), new.clone(), &to)? {
                    Meeting::Clear => new,
                    Meeting::Joined(d) => d,
                    Meeting::Clash(why) => {
                        waits.get_or_insert(why);
                        continue;
                    }
                };
            copy(&self.dir(room, &put), &to)?;
        }
        for c in &gone {
            // only what is still as he found it: a file somebody went on with stays
            if now.get(&c.file) == c.backup.as_ref()
                && let Some(to) = inside(&root, &c.file)
            {
                delete(&to)?;
            }
        }
        let _ = std::fs::remove_dir_all(work);
        Ok((now, waits))
    }
    fn compare_three(
        &self,
        room: &mut Room,
        q: &Turn,
        file: &str,
        base: String,
        new: String,
        to: &Path,
    ) -> Act<Meeting> {
        let (t, g) = turns::whose(room, q);
        let goal = t.zip(g).map(|(t, g)| &room.tasks[t].goals[g]);
        let (goal, title) = goal.map_or((None, String::new()), |g| (Some(g.id.clone()), g.title.clone()));
        let task = q.task.clone();
        self.three(
            room,
            Clash { task, goal, file: file.into(), title, base, theirs: new, by: q.member, ..Default::default() },
            to,
        )
    }
    pub fn set_apart(&mut self, id: &str, on: bool) -> Told<()> {
        self.go(id, |s, room| {
            if room.apart != on {
                room.apart = on;
                s.deed(room, Some(Who::User), "rule", "apart", if on { "on" } else { "off" }, None, None);
                s.save(room);
            }
            Ok(())
        })
    }
    /// The parts of a clash, for him to choose from. None: it is a picture, or too big, and one of the two is taken whole.
    pub fn clash_parts(&self, id: &str, clash: &str) -> Option<Vec<Part>> {
        let room = self.get(id)?;
        let c = room.clashes.iter().find(|c| c.id == clash)?;
        if picture(&c.file) {
            return None;
        }
        let old = if c.base.is_empty() { String::new() } else { text_of(&self.dir(room, &c.base))? };
        let theirs = ended_like(&old, text_of(&self.dir(room, &c.theirs))?);
        Some(merge(&old, &text_of(&self.dir(room, &c.mine))?, &theirs))
    }
    /// His answer: one for every place, or one for all of them. None: what is there now stays whole.
    pub fn settle_clash(&mut self, id: &str, clash: &str, takes: &[Take]) -> Told<()> {
        let parts = self.clash_parts(id, clash);
        self.go(id, |s, room| {
            let Some(at) = room.clashes.iter().position(|c| c.id == clash) else { return Ok(()) };
            let c = room.clashes[at].clone();
            let to = inside(&s.base(room)?, &c.file).ok_or_else(|| UserError::new("الملف غير موجود."))?;
            // he may have gone on writing while the question stood
            let same_still = same(&to, &s.dir(room, &c.mine));
            let rel = match &parts {
                _ if takes.is_empty() => c.mine.clone(),
                Some(l) => {
                    let one = takes.first().copied().unwrap_or(Take::Mine);
                    let all = if takes.len() == clashes(l) { takes.to_vec() } else { vec![one; clashes(l)] };
                    let like = text_of(&s.dir(room, &c.mine)).unwrap_or_default();
                    let rel = format!("drafts/joined-{}-{}", now_ms(), flat_name(&c.file));
                    write(&s.dir(room, &rel), whole(l, &all, &like).as_bytes())?;
                    rel
                }
                None if takes.first() == Some(&Take::Theirs) => c.theirs.clone(),
                None => c.mine.clone(),
            };
            need(same_still || !to.exists(), "تغيّر الملف مرة ثانية وأنت تختار. شوف التعارض من جديد.").inspect_err(
                |_| {
                    tracing::info!("a file changed while its clash was open");
                },
            )?;
            room.clashes.remove(at);
            if let Some((t, g)) = room.tasks.iter().enumerate().find_map(|(t, x)| {
                let g = x.goals.iter().position(|g| Some(&g.id) == c.goal.as_ref())?;
                (Some(&x.id) == c.task.as_ref()).then_some((t, g))
            }) {
                let goal = &mut room.tasks[t].goals[g];
                (goal.draft, goal.base) = (Some(rel), Some(c.mine.clone()));
                s.put_in(room, t, g)?;
                let goal = &mut room.tasks[t].goals[g];
                goal.status = GoalState::Done;
                goal.why.clear();
                goal.problems.clear();
                goal.checked_by = Some(Who::User);
                let x = &mut room.tasks[t];
                if x.status == TaskState::Attention && x.goals.iter().all(|g| g.done()) {
                    project::reopen(x); // the auditor looks at the whole once more
                }
            } else if !same(&to, &s.dir(room, &rel)) {
                // it came from commands outside any goal
                copy(&s.dir(room, &rel), &to)?;
                let (file, backup) = (c.file.clone(), Some(c.mine.clone()));
                room.made.push(Made {
                    file,
                    draft: rel,
                    backup,
                    by: c.by,
                    title: c.title.clone(),
                    at: now(),
                    ..Default::default()
                });
            }
            s.say(room, Who::User, format!("حسمت تعارض {}.", c.file), Value::Null);
            s.save(room);
            s.next(room);
            Ok(())
        })
    }
    /// It is looked at again with the file as it is now.
    pub fn look_again(&mut self, id: &str, clash: &str) -> Told<()> {
        self.go(id, |s, room| {
            let Some(at) = room.clashes.iter().position(|c| c.id == clash) else { return Ok(()) };
            let (file, was) = (room.clashes[at].file.clone(), room.clashes[at].mine.clone());
            let Some(to) = inside(&s.base(room)?, &file).filter(|f| f.is_file()) else { return Ok(()) };
            if !same(&to, &s.dir(room, &was)) {
                room.clashes[at].mine = s.kept_copy(room, &to, &file)?;
                s.save(room);
            }
            Ok(())
        })
    }

    // ---- room on the disk ----
    /// How much the kept copies of this project take.
    pub fn kept_size(&self, id: &str) -> u64 {
        fn size(d: &Path) -> u64 {
            let l = std::fs::read_dir(d).into_iter().flatten().flatten();
            l.map(|e| match e.metadata() {
                Ok(m) if m.is_dir() => size(&e.path()),
                Ok(m) => m.len(),
                Err(_) => 0,
            })
            .sum()
        }
        self.get(id).map_or(0, |r| size(&self.dir(r, "drafts")))
    }
    /// Takes away the points the app made by itself, but for the newest `stay`, and every copy nothing speaks of any more. Gives how much came free.
    pub fn clear_old(&mut self, id: &str, stay: usize) -> Told<u64> {
        let before = self.kept_size(id);
        self.go(id, |s, room| {
            s.still(room)?;
            let own: Vec<String> =
                room.points.iter().rev().filter(|p| p.kind != "named").skip(stay).map(|p| p.id.clone()).collect();
            for p in &own {
                let _ = std::fs::remove_file(s.manifest(room, p));
            }
            room.points.retain(|p| !own.contains(&p.id));
            let mut used: std::collections::HashSet<String> =
                room.points.iter().flat_map(|p| s.files_at(room, &p.id).into_values()).collect();
            // whatever the record of the project speaks of stays, wherever it is written
            let all = serde_json::to_string(room).map_err(broke)?;
            let kept = std::fs::read_dir(s.dir(room, "drafts/kept")).into_iter().flatten().flatten();
            for f in kept {
                let rel = format!("drafts/kept/{}", f.file_name().to_string_lossy());
                if !used.contains(&rel) && all.contains(&rel) {
                    used.insert(rel.clone());
                }
                if !used.contains(&rel) {
                    let _ = std::fs::remove_file(f.path());
                }
            }
            s.save(room);
            Ok(())
        })?;
        Ok(before.saturating_sub(self.kept_size(id)))
    }
}
