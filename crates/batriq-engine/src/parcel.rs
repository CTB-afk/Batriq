//! What a project takes along to another computer beside its files: how it is set up and its notes. No key, no sign-in, no leave
//! he gave, and not the words he hides.
use crate::desk::{GONE, name};
use crate::project::NewRoom;
use crate::*;
use batriq_core::errors::need;
use batriq_core::model::{Op, Rights, Rule};
use batriq_core::project::list_files;
use batriq_core::text::{head, trim};
use serde::{Deserialize, Serialize};

const NOT_ONE: &str = "هذا الملف ليس مشروعاً محفوظاً من بطريق.";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Paper {
    pub batriq: String,
    pub version: u32,
    pub title: String,
    pub at: String,
    pub team: Vec<Who>,
    pub tags: Vec<String>,
    pub read_only: bool,
    pub shut: bool,
    /// Only what he refused or wants to be asked about.
    pub rules: IndexMap<Op, Rule>,
    pub members: IndexMap<Who, IndexMap<Op, Rule>>,
    /// Files and folders nobody is given to read. They are not in the parcel, and stay closed if they come later.
    pub blind: Vec<String>,
    /// How many words he hides. The words themselves stay here.
    pub hidden: usize,
    pub talks: u32,
    pub looks: u32,
    pub apart: bool,
    pub unread: bool,
    pub notes: Vec<String>,
}
fn strict(l: &IndexMap<Op, Rule>) -> IndexMap<Op, Rule> {
    l.iter().filter(|(_, r)| **r != Rule::Allow).map(|(o, r)| (*o, *r)).collect()
}
impl Rooms {
    /// Where its files are, which of them go, and what is said beside them.
    pub fn parcel(&self, id: &str) -> Told<(PathBuf, Vec<String>, Paper)> {
        let room = self.get(id).ok_or_else(|| UserError::new(GONE))?;
        let (root, blind) = (self.place(room), self.withheld(room));
        need(root.exists(), "مجلد المشروع مو موجود.")?;
        let all = list_files(&root, 20_001);
        need(all.len() <= 20_000, "المشروع فيه ملفات كثيرة. انسخ مجلده بنفسك.")?;
        let files = all.into_iter().filter(|f| !batriq_core::mind::kept_from(&blind, f)).collect();
        let key = self.at(room);
        let paper = Paper {
            batriq: "project".into(),
            version: 1,
            title: name(room),
            at: now(),
            team: room.team.clone(),
            tags: room.tags.clone(),
            read_only: room.rights.read_only,
            shut: room.rights.shut,
            rules: strict(&room.rights.rules),
            members: room.rights.members.iter().map(|(m, l)| (*m, strict(l))).filter(|(_, l)| !l.is_empty()).collect(),
            blind,
            hidden: self.veil(room).len(),
            talks: room.talks,
            looks: room.looks,
            apart: room.apart,
            unread: room.unread,
            notes: self.memory.list(Some(&key)).iter().map(|n| self.covered(id, &n.text)).collect(),
        };
        Ok((root, files, paper))
    }
    /// The name its notes are kept under.
    pub fn notes_key(&self, id: &str) -> Option<String> {
        self.get(id).map(|r| self.at(r))
    }
    /// Is it one? Nothing is changed yet.
    pub fn parcel_says(paper: &str) -> Told<Paper> {
        let p: Paper = serde_json::from_str(paper).map_err(|_| UserError::new(NOT_ONE))?;
        need(p.batriq == "project", NOT_ONE)?;
        need(p.version == 1, "هذا المشروع محفوظ من إصدار أحدث من بطريق. حدّث التطبيق أولاً.")?;
        Ok(p)
    }
    /// The project in this folder as the paper describes it. The paper may close things, and opens none.
    pub fn parcel_in(&mut self, p: &Paper, folder: &Path) -> Told<(String, usize)> {
        let team: Vec<Who> = Who::MEMBERS.into_iter().filter(|m| p.team.contains(m)).collect();
        let new = NewRoom {
            title: head(trim(&p.title), 80).to_string(),
            team: if team.is_empty() { Who::MEMBERS.to_vec() } else { team },
            folder: Some(folder.to_string_lossy().into_owned()),
            again: false,
        };
        let id = self.create(new)?;
        self.go(&id, |s, room| {
            room.rights = Rights {
                read_only: p.read_only,
                shut: p.shut,
                rules: strict(&p.rules),
                members: p.members.iter().map(|(m, l)| (*m, strict(l))).collect(),
                ..Default::default()
            };
            room.tags = p.tags.iter().take(20).map(|t| head(trim(t), 40).to_string()).collect();
            room.blind = p.blind.iter().take(60).cloned().collect();
            (room.talks, room.looks) = (p.talks.min(10), p.looks.min(10));
            (room.apart, room.unread) = (p.apart, p.unread);
            s.save(room);
            Ok(())
        })?;
        let key = self.get(&id).map(|r| self.at(r));
        let mut n = 0;
        for t in p.notes.iter().take(batriq_core::memory::MAX_ITEMS) {
            // a note that looks like a key, or that is there already, is refused by the memory itself
            n += usize::from(self.memory.add_from(key.as_deref(), t, "file").is_ok());
        }
        self.dirty.memory = true;
        self.settle();
        Ok((id, n))
    }
}
