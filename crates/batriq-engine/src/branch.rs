//! Several chats of one project: one that goes its own way from a message, one that begins with what was carried over,
//! and the messages he keeps at hand. What was said before is never changed by any of it.
use crate::desk::{GONE, name};
use crate::project::NewRoom;
use crate::*;
use batriq_core::errors::need;
use batriq_core::model::{Message, Op, Origin, Rule};
use batriq_core::re;
use batriq_core::text::{Find, head};

/// He keeps this many at hand in one chat.
const PINS: usize = 50;

/// What a branch begins with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Branch {
    pub id: String,
    /// His words to change and send again, and the picture that was with them.
    pub text: String,
    pub image: Option<String>,
}
/// A message that holds the words he looks for.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub room: String,
    pub message: String,
    pub at: String,
    pub by: Option<Who>,
    /// The words around what was found.
    pub text: String,
}
impl Rooms {
    /// The newest messages of every talk that hold all these words, as they are written.
    pub fn said(&self, ask: &str, most: usize) -> Vec<Said> {
        let want: Vec<String> = ask.to_lowercase().split_whitespace().map(String::from).collect();
        if want.is_empty() {
            return vec![];
        }
        let mut out = vec![];
        for r in self.rooms.values() {
            // what a branch copied is found once, where it was said
            let from = r.origin.as_ref().map(|o| o.at.as_str()).unwrap_or_default();
            let there = r.origin.as_ref().is_some_and(|o| self.rooms.contains_key(&o.room));
            for m in r.messages.iter().rev().filter(|m| m.from != Some(Who::App) && !(there && m.at.as_str() < from)) {
                let low = m.text.to_lowercase();
                if want.iter().all(|w| low.contains(w)) {
                    out.push(Said {
                        room: r.id.clone(),
                        message: m.id.clone(),
                        at: m.at.clone(),
                        by: m.from,
                        text: around(&m.text, &want[0]),
                    });
                }
            }
        }
        out.sort_by(|a, b| b.at.cmp(&a.at));
        out.truncate(most);
        out
    }
    /// What he decided about the project goes on in its new chat; what he keeps from them holds for all its chats anyway. A leave he gave does not: it is asked for there again.
    pub(crate) fn heir(old: &Room, new: &mut Room) {
        let strict = |l: &IndexMap<Op, Rule>| {
            l.iter().filter(|(_, r)| **r != Rule::Allow).map(|(o, r)| (*o, *r)).collect::<IndexMap<_, _>>()
        };
        new.rights.read_only = old.rights.read_only;
        new.rights.shut = old.rights.shut;
        new.rights.rules = strict(&old.rights.rules);
        new.rights.members =
            old.rights.members.iter().map(|(m, l)| (*m, strict(l))).filter(|(_, l)| !l.is_empty()).collect();
        new.dev.clone_from(&old.dev);
        new.reach = old.reach;
        new.seats.clone_from(&old.seats);
        new.budget = old.budget.clone();
        new.models.clone_from(&old.models);
        new.staff.clone_from(&old.staff);
        new.chief.clone_from(&old.chief);
        new.tags.clone_from(&old.tags);
        (new.unread, new.apart, new.talks, new.looks) = (old.unread, old.apart, old.talks, old.looks);
    }
    /// Another chat that begins with what was said up to a message. `with` it, or only what came before it, to say it differently.
    pub fn fork(&mut self, id: &str, message: &str, with: bool) -> Told<Branch> {
        let old = self.get(id).ok_or_else(|| UserError::new(GONE))?.clone();
        let at = old.messages.iter().position(|m| m.id == message);
        let at = at.ok_or_else(|| UserError::new("هذه الرسالة غير موجودة."))?;
        need(with || old.messages[at].from == Some(Who::User), "تقدر تعدّل رسائلك أنت فقط.")?;
        let place = self.at(&old);
        let n = self.rooms.values().filter(|r| r.origin.is_some() && self.at(r) == place).count() + 1;
        let new = NewRoom {
            title: format!("{} · فرع {n}", head(&name(&old), 70)),
            team: old.team.clone(),
            folder: Some(self.base(&old)?.to_string_lossy().into_owned()),
            again: true,
        };
        let new = self.create(new)?;
        let mut said: Vec<Message> = old.messages[..at + usize::from(with)].to_vec();
        // the tasks stay in the first chat: here they are only what was said
        said.iter_mut().for_each(|m| m.task = None);
        let his = (!with).then(|| old.messages[at].clone());
        self.bring_files(id, &new, said.iter().chain(&his))?;
        self.go(&new, |s, room| {
            Self::heir(&old, room);
            room.pins = old.pins.iter().filter(|p| said.iter().any(|m| m.id == **p)).cloned().collect();
            room.origin = Some(Origin {
                room: old.id.clone(),
                message: message.into(),
                title: old.title.clone(),
                at: now(),
                ..Default::default()
            });
            room.messages = said;
            s.save(room);
            Ok(())
        })?;
        let (text, image) = his.map_or_else(Default::default, |m| (m.text, m.image));
        Ok(Branch { id: new, text, image })
    }
    /// The pictures and drafts of these messages go with them, so nothing in the new chat hangs on the first one. Without them there is no new chat.
    pub(crate) fn bring_files<'a>(
        &mut self,
        id: &str,
        new: &str,
        said: impl IntoIterator<Item = &'a Message>,
    ) -> Told<()> {
        let mut names = vec![];
        said.into_iter().for_each(|m| own_files(&serde_json::to_value(m).unwrap_or_default(), &mut names));
        for f in unique(names) {
            let (from, to) = (self.home(id, &f), self.home(new, &f));
            let made = to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::copy(&from, &to));
            if let Err(e) = made
                && from.exists()
            {
                tracing::error!("{f} did not go with the talk: {e}");
                let _ = self.remove(new);
                return Err(UserError::new("تعذّر نسخ مرفقات المحادثة. تأكد من المساحة ثم حاول."));
            }
        }
        Ok(())
    }
    /// A new chat of the project that begins with these words of the old one, as he left them.
    pub fn carry(&mut self, id: &str, words: &str) -> Told<String> {
        let words = crate::project::text(words, 20_000)?;
        let old = self.get(id).ok_or_else(|| UserError::new(GONE))?;
        let (title, last) = (old.title.clone(), old.messages.last().map(|m| m.id.clone()).unwrap_or_default());
        let new = self.again(id)?;
        self.go(&new, |s, room| {
            room.origin = Some(Origin { room: id.into(), message: last, title, at: now(), ..Default::default() });
            s.say(room, Who::User, words, json!({ "wants": "carried" }));
            s.save(room);
            Ok(())
        })?;
        Ok(new)
    }
    pub fn pin(&mut self, id: &str, message: &str, on: bool) -> Told<()> {
        self.go(id, |s, room| {
            need(!on || room.messages.iter().any(|m| m.id == message), "هذه الرسالة غير موجودة.")?;
            room.pins.retain(|p| p != message);
            if on {
                need(room.pins.len() < PINS, "ثبّتّ 50 رسالة. ألغِ تثبيت وحدة أولاً.")?;
                room.pins.push(message.into());
            }
            s.save(room);
            Ok(())
        })
    }
    /// The same words as they may leave the computer: without what he hides and without keys.
    pub fn covered(&self, id: &str, text: &str) -> String {
        let l = self.get(id).map(|r| self.veil(r)).unwrap_or_default();
        batriq_core::secrets::hide(&batriq_core::secrets::mask(text, &l).0).0
    }
}
/// A line of it with the word near its beginning.
fn around(text: &str, word: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let at = flat.to_lowercase().find(word).map_or(0, |i| flat.to_lowercase()[..i].chars().count());
    let from = at.saturating_sub(24);
    let cut: String = flat.chars().skip(from).take(110).collect();
    let end = if flat.chars().count() > from + 110 { "…" } else { "" };
    format!("{}{cut}{end}", if from > 0 { "…" } else { "" })
}
/// The files of the chat's own folder that a message names.
fn own_files(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) if re!(r"^(assets|drafts)(\/[\w.-]+)+$").is(s) && !s.contains("..") => out.push(s.clone()),
        Value::Array(l) => l.iter().for_each(|x| own_files(x, out)),
        Value::Object(o) => o.values().for_each(|x| own_files(x, out)),
        _ => {}
    }
}
