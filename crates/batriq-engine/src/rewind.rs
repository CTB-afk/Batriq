//! A talk that goes back to one of its messages where it stands, a talk that moves to another project, and an answer kept among
//! a project's files. Nothing is lost by any of it: what stood after the message is put aside in the same talk and can come back.
use crate::desk::{GONE, name};
use crate::history::Effect;
use crate::project::NewRoom;
use crate::*;
use batriq_core::errors::need;
use batriq_core::link::Reach;
use batriq_core::model::{Aside, Made, Origin};
use batriq_core::project::inside;
use batriq_core::text::{head, trim};

const NO_MESSAGE: &str = "هذه الرسالة غير موجودة.";
/// Letters of a part that surely reach a member whole, out of the 12,000 of the talk he is given.
const PART: usize = 11_000;

/// What going back to a message would do.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rewind {
    pub message: String,
    /// The first words of it.
    pub text: String,
    pub messages: usize,
    pub tasks: usize,
    /// The files as they were then: the point they were kept in, and what would change. None: nothing was kept after it.
    pub files: Option<(String, Effect)>,
}
/// The tasks that began with this message or after it.
fn later(room: &Room, at: usize) -> impl Fn(&Task) -> bool + use<> {
    let m = &room.messages[at];
    let (when, own) = (m.at.clone(), m.task.clone().filter(|_| m.from == Some(Who::User)));
    move |t: &Task| t.at >= when || own.as_ref() == Some(&t.id)
}
impl Rooms {
    pub fn rewind_of(&self, id: &str, message: &str) -> Option<Rewind> {
        let room = self.get(id)?;
        let at = room.messages.iter().position(|m| m.id == message)?;
        let after = later(room, at);
        // a point says how the files were before the change that followed it
        let point = room.points.iter().find(|p| p.at > room.messages[at].at);
        Some(Rewind {
            message: message.into(),
            text: batriq_core::text::brief(&room.messages[at].text, 90),
            messages: room.messages.len() - at - 1,
            tasks: room.tasks.iter().filter(|t| after(t)).count(),
            files: point.and_then(|p| Some((p.id.clone(), self.effect_of(id, &p.id)?))),
        })
    }
    /// The talk goes back to this message, and with it the files when he says so. The files first: if they cannot, nothing changes.
    pub fn rewind(&mut self, id: &str, message: &str, files: bool) -> Told<()> {
        let r = self.rewind_of(id, message).ok_or_else(|| UserError::new(NO_MESSAGE))?;
        self.go(id, |s, room| {
            s.still(room)?;
            need(room.chat.is_empty() && room.waiting.is_empty(), "فيه رد ما وصل للحين. انتظره أو أوقفه أولاً.")?;
            need(files || r.messages > 0, "هذه آخر رسالة، فما فيه شيء بعدها.")?;
            Ok(())
        })?;
        let mut moved = false;
        if files && let Some((point, e)) = &r.files {
            // the same files as then are no reason to refuse the talk
            moved = !(e.back.is_empty() && e.again.is_empty() && e.away.is_empty());
            if moved {
                self.go_to_point(id, point, None)?;
            }
        }
        self.go(id, |s, room| {
            let at = room.messages.iter().position(|m| m.id == message);
            let at = at.ok_or_else(|| UserError::new(NO_MESSAGE))?;
            // what was just said about the files belongs to the talk as it is now
            let word = moved.then(|| room.messages.pop()).flatten();
            s.leave_after(room, at);
            room.messages.extend(word);
            s.deed(room, Some(Who::User), "rewind", &r.text, "", None, Some(true));
            s.save(room);
            Ok(())
        })
    }
    /// Everything after this place goes out of the talk and stays with it.
    fn leave_after(&self, room: &mut Room, at: usize) {
        let after = later(room, at);
        let messages = room.messages.split_off(at + 1);
        let (gone, stay): (Vec<Task>, Vec<Task>) = std::mem::take(&mut room.tasks).into_iter().partition(|t| after(t));
        room.tasks = stay;
        // the conversation on a website remembers what was said there: the next one begins anew
        let threads = std::mem::take(&mut room.threads);
        if messages.is_empty() && gone.is_empty() {
            room.threads = threads;
            return;
        }
        let after = room.messages[at].id.clone();
        room.asides.push(Aside { after, at: now(), messages, tasks: gone, threads, ..Default::default() });
    }
    /// What was put aside comes back, and what was said since takes its place.
    pub fn bring_aside(&mut self, id: &str, when: &str) -> Told<()> {
        self.go(id, |s, room| {
            s.still(room)?;
            need(room.chat.is_empty() && room.waiting.is_empty(), "فيه رد ما وصل للحين. انتظره أو أوقفه أولاً.")?;
            let gone = || UserError::new("هذا الجزء غير موجود.");
            let i = room.asides.iter().position(|a| a.at == when).ok_or_else(gone)?;
            let at = room.messages.iter().position(|m| m.id == room.asides[i].after).ok_or_else(gone)?;
            let a = room.asides.remove(i);
            s.leave_after(room, at);
            room.messages.extend(a.messages);
            room.tasks.extend(a.tasks);
            room.threads = a.threads;
            s.save(room);
            Ok(())
        })
    }
    /// Every other project he works in, by its latest chat.
    pub fn other_projects(&self, id: &str) -> Vec<(String, String)> {
        let Some(here) = self.get(id).map(|r| self.at(r)) else { return vec![] };
        let mut l: Vec<&Room> = self.rooms.values().filter(|r| !r.gone && !r.archived && self.at(r) != here).collect();
        l.sort_by(|a, b| b.updated.cmp(&a.updated));
        let mut seen = std::collections::HashSet::new();
        l.retain(|r| seen.insert(self.at(r)));
        l.into_iter().map(|r| (r.id.clone(), r.title.clone())).collect()
    }
    /// The talk goes on in another project. The old one is archived whole, with its tasks, and no file of either project changes.
    pub fn move_talk(&mut self, id: &str, to: &str) -> Told<String> {
        let gone = || UserError::new(GONE);
        let (old, there) = (self.get(id).ok_or_else(gone)?.clone(), self.get(to).ok_or_else(gone)?.clone());
        need(self.at(&old) != self.at(&there), "المحادثة في هذا المشروع أصلاً.")?;
        self.still(&old)?;
        need(!old.auto && old.chat.is_empty() && old.waiting.is_empty(), "فيه شغل ماشي في هذه المحادثة. أوقفه أولاً.")?;
        need(!old.messages.is_empty(), "المحادثة فاضية.")?;
        let new = NewRoom {
            title: head(&name(&old), 80).to_string(),
            team: old.team.clone(),
            folder: Some(self.base(&there)?.to_string_lossy().into_owned()),
            again: true,
        };
        let hidden = self.veil(&old);
        let new = self.create(new)?;
        let mut said = old.messages.clone();
        said.iter_mut().for_each(|m| m.task = None);
        self.bring_files(id, &new, &said)?;
        self.go(&new, |s, room| {
            Self::heir(&there, room);
            // its words are as private there as they were here
            if old.reach == Reach::Here || (old.reach == Reach::Usual && there.reach == Reach::Wide) {
                room.reach = old.reach;
            }
            room.veil = hidden;
            room.pins.clone_from(&old.pins);
            room.origin = Some(Origin {
                room: old.id.clone(),
                message: old.messages.last().map(|m| m.id.clone()).unwrap_or_default(),
                title: old.title.clone(),
                at: now(),
                ..Default::default()
            });
            room.messages = said;
            s.save(room);
            Ok(())
        })?;
        self.archive(id, true)?;
        Ok(new)
    }
    /// One answer becomes a file of the project, with who said it and that nobody checked it. Gives back where it is.
    pub fn keep_answer(&mut self, id: &str, message: &str) -> Told<String> {
        self.go(id, |s, room| {
            need(!room.rights.read_only, "هذا المشروع للقراءة فقط. ألغها أولاً من صلاحيات المشروع.")?;
            let m = room.messages.iter().find(|m| m.id == message).cloned();
            let m = m.ok_or_else(|| UserError::new(NO_MESSAGE))?;
            let by = m.from.filter(|w| Who::MEMBERS.contains(w));
            let by = by.ok_or_else(|| UserError::new("احفظ رد عضو، لا رسالتك."))?;
            need(!trim(&m.text).is_empty(), "هذا الرد فاضي.")?;
            // a key somebody wrote does not go into the project's files
            let words = batriq_core::secrets::hide(&m.text).0;
            let first = words.lines().map(|l| l.trim_matches(['#', '*', ' ', '-'])).find(|l| !l.is_empty());
            let title = batriq_core::text::brief(first.unwrap_or("رد"), 60);
            let plain: String = title.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
            let plain = plain.split_whitespace().take(6).collect::<Vec<_>>().join("-");
            let plain = if plain.is_empty() { "رد".into() } else { plain };
            let root = s.base(room)?;
            let day = head(&m.at, 10).to_string();
            let named = |n: usize| {
                let more = if n > 1 { format!("-{n}") } else { String::new() };
                format!("sources/{day}-{plain}{more}.md")
            };
            let text = format!(
                "# {title}\n\n> قاله {} في {day}، في محادثة «{}». محفوظ كما هو، وما تحقق منه أحد.\n\n{}\n",
                names(&[by]),
                name(room),
                words.trim()
            );
            for n in 1..100 {
                let file = named(n);
                let to = inside(&root, &file).ok_or_else(|| UserError::new("تعذّر الحفظ داخل المشروع."))?;
                if to.exists() {
                    // the same answer kept again is the same file
                    if read_string(&to).is_ok_and(|t| t == text) {
                        return Ok(file);
                    }
                    continue;
                }
                let draft = format!("drafts/kept-{}-{}", now_ms(), flat_name(&file));
                write(&s.dir(room, &draft), text.as_bytes())?;
                write(&to, text.as_bytes())?;
                let made = Made {
                    file: file.clone(),
                    draft,
                    by: Some(Who::User),
                    title: title.clone(),
                    at: now(),
                    ..Default::default()
                };
                room.made.push(made);
                s.save(room);
                return Ok(file);
            }
            wrong("فيه ملفات كثيرة بهذا الاسم.")
        })
    }
    /// Can this part, from the message to the end, reach a member whole?
    pub fn part_fits(&self, id: &str, message: &str) -> Option<bool> {
        let l = &self.get(id)?.messages;
        let at = l.iter().position(|m| m.id == message)?;
        Some(l[at..].iter().map(|m| m.text.chars().count() + 20).sum::<usize>() < PART)
    }
}
