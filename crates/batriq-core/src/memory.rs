//! What the owner wants the team to know every time: preferences for every project, and lessons for one project.
//! Nothing gets in here by itself. The team may only suggest, and a suggestion reaches nobody until the owner keeps it.
use crate::model::Who;
use crate::re;
use crate::text::{Find, brief, trim};
use crate::when::now;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MAX_ITEMS: usize = 40;
pub const MAX_TEXT: usize = 300;
/// Looks like a password, a key or a token: that never belongs in a note every member reads.
pub fn secret(s: &str) -> bool {
    re!(r"(\b(sk|pk|ghp|gho|xox[abp]|AKIA|AIza)[-_A-Za-z0-9]{12,})|-----BEGIN|\b[A-Za-z0-9_-]{32,}\b|(كلمة (السر|المرور)|الرقم السري|password|passwd|token|api[ _-]?key|secret)\s*[:=：]\s*\S+", "i").is(s)
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub text: String,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub prefs: Vec<Note>,
    /// Each project's by its place, and each member's by `@` and his name.
    pub projects: IndexMap<String, Vec<Note>>,
    /// Where each note comes from, by its name. One from before this was kept has none.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub facts: IndexMap<String, Facts>,
}
/// Where a note comes from.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Facts {
    /// When it was written or last changed.
    pub at: String,
    /// `you`, `team` when they suggested it and he agreed, or `file` when it was brought in.
    pub from: String,
    /// The last time he said it is still right.
    pub sure: String,
    /// Notes that seem to say otherwise, and that he said are right too.
    pub both: Vec<String>,
}
/// Whose notes these are, when they are one member's.
pub fn of_member(key: &str) -> Option<Who> {
    Who::MEMBERS.into_iter().find(|m| key.strip_prefix('@') == Some(m.id()))
}
impl Memory {
    /// `key` is a project, or None for every project.
    pub fn list(&self, key: Option<&str>) -> &[Note] {
        match key {
            Some(k) => self.projects.get(k).map_or(&[], |l| l),
            None => &self.prefs,
        }
    }
    fn list_mut(&mut self, key: Option<&str>) -> &mut Vec<Note> {
        match key {
            Some(k) => self.projects.entry(k.to_string()).or_default(),
            None => &mut self.prefs,
        }
    }
    pub fn knows(&self, key: Option<&str>, text: &str) -> bool {
        self.list(key).iter().any(|x| trim(&x.text).to_lowercase() == trim(text).to_lowercase())
    }
    /// The error says why it was refused.
    pub fn add(&mut self, key: Option<&str>, text: &str) -> Result<(), String> {
        self.add_from(key, text, "you")
    }
    pub fn add_from(&mut self, key: Option<&str>, text: &str, from: &str) -> Result<(), String> {
        let text = brief(text, MAX_TEXT);
        if text.is_empty() {
            return Err("اكتب ما تريدهم أن يتذكروه.".into());
        }
        if secret(&text) {
            return Err("يشبه كلمة سر أو مفتاحاً، فلن أحفظه: كل عضو يقرأ هذه الملاحظات.".into());
        }
        if self.knows(key, &text) {
            return Ok(());
        }
        if self.list(key).len() >= MAX_ITEMS {
            return Err(format!("وصلت إلى {MAX_ITEMS} ملاحظة. احذف ما لم تعد تحتاجه."));
        }
        let id = Uuid::new_v4().to_string();
        self.facts.insert(id.clone(), Facts { at: now(), from: from.into(), ..Default::default() });
        self.list_mut(key).push(Note { id, text });
        Ok(())
    }
    pub fn edit(&mut self, key: Option<&str>, id: &str, text: &str) -> Result<(), String> {
        let text = brief(text, MAX_TEXT);
        let at = self.list(key).iter().position(|x| x.id == id).filter(|_| !text.is_empty());
        let at = at.ok_or("هذه الملاحظة غير موجودة.")?;
        if secret(&text) {
            return Err("يشبه كلمة سر أو مفتاحاً، فلن أحفظه.".into());
        }
        self.list_mut(key)[at].text = text;
        self.facts.insert(id.into(), Facts { at: now(), from: "you".into(), ..Default::default() });
        Ok(())
    }
    pub fn remove(&mut self, key: Option<&str>, id: &str) {
        self.list_mut(key).retain(|x| x.id != id);
        self.projects.retain(|_, l| !l.is_empty());
        self.facts.shift_remove(id);
    }
}
