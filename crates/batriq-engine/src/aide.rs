//! Questions from the editor. They are part of the project's own talk, so whoever is asked there knows of them too.
//! What comes back changes no file: it becomes parts, and only he takes one. What may not be changed is shut here, not in the window.
use crate::*;
use batriq_core::aide::{self, Aside, MOST, Mode, Shown};
use batriq_core::errors::need;
use batriq_core::link::Link;
use batriq_core::mind::{clean_place, kept_from};
use batriq_core::model::Chat;
use batriq_core::text::Find;
use batriq_core::{re, secrets};

/// Who answers.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum By {
    /// Whoever is free and does such work best.
    #[default]
    Auto,
    One(Who),
    /// One of the models he added, and nobody else in its place.
    Link(String),
    All,
}
#[derive(Debug, Clone, Default)]
pub struct CodeAsk {
    pub text: String,
    pub mode: Mode,
    pub by: By,
    pub shown: Vec<Shown>,
    /// The message it goes on from.
    pub reply: Option<String>,
}
const NO_MATE: &str = "ما فيه عضو جاهز في هذا المشروع. ضف عضواً أو نموذجاً أولاً.";

impl Rooms {
    fn sheet_file(&self, room: &Room, message: &str) -> PathBuf {
        self.dir(room, &format!("code/{message}.txt"))
    }
    /// What of these may be sent, and how many secrets are taken out of them. Files he keeps to himself are named, never sent.
    pub fn may_show(&self, id: &str, l: &[Shown]) -> (Vec<String>, usize) {
        let Some(room) = self.get(id) else { return (vec![], 0) };
        let blind = self.withheld(room);
        let shut = l.iter().filter(|x| !x.output && kept_from(&blind, &x.name)).map(|x| x.name.clone()).collect();
        let hidden =
            l.iter().filter(|x| x.output || !kept_from(&blind, &x.name)).map(|x| secrets::hide(&x.text).1).sum();
        (shut, hidden)
    }
    /// Asks from the editor. Gives the message it became.
    pub fn code_ask(&mut self, id: &str, a: CodeAsk) -> Told<String> {
        self.go(id, |s, room| {
            let words = project::text(&a.text, 20_000)?;
            let reply = project::answered(room, a.reply)?;
            let blind = s.withheld(room);
            let shown: Vec<Shown> = a.shown.into_iter().filter(|x| x.output || !kept_from(&blind, &x.name)).collect();
            let (sheet, places) = aide::sheet(&shown, a.mode, MOST);
            let (sheet, hidden) = secrets::hide(&sheet);
            if a.mode == Mode::Agent {
                // a task of the project like any other: its rights, its plan, and its own page
                let mut text = words.clone();
                if !places.is_empty() {
                    text += &format!("\n\nالأماكن المقصودة في الكود: {}", places.join("، "));
                }
                let n = NewTask { text, reply, ..Default::default() };
                s.take_task(room, n, None)?;
                return Ok(room.messages.last().map_or(String::new(), |m| m.id.clone()));
            }
            let all = matches!(a.by, By::All) || a.mode == Mode::Council;
            let via = match &a.by {
                By::Link(l) => {
                    let link = s.link(l).ok_or_else(|| UserError::new("هذا النموذج غير موجود في قائمتك."))?.clone();
                    need(s.may_reach(room.reach, &links::Via::Link(l.clone())), &shut_out(&link))?;
                    Some(l.clone())
                }
                _ => None,
            };
            let to: Vec<Who> = match &a.by {
                _ if all => room.team.clone(),
                By::One(m) => room.team.iter().copied().filter(|x| x == m).collect(),
                By::Link(_) => room.team.first().copied().into_iter().collect(),
                _ => s.best_for(room).into_iter().collect(),
            };
            need(!to.is_empty(), NO_MATE)?;
            let code = Aside { mode: a.mode.id().into(), places, via: via.clone(), hidden, ..Default::default() };
            s.say(
                room,
                Who::User,
                words,
                json!({ "to": if via.is_some() { vec![] } else { to.clone() }, "reply": reply, "code": code }),
            );
            let ask = room.messages.last().map(|m| m.id.clone()).unwrap_or_default();
            write(&s.sheet_file(room, &ask), sheet.as_bytes())?;
            room.chat.extend(to.into_iter().map(|m| Chat {
                member: Some(m),
                ask: Some(ask.clone()),
                via: via.clone(),
                ..Default::default()
            }));
            s.save(room);
            s.next(room);
            Ok(ask)
        })
    }
    /// The same question again: of the same model, or of somebody else.
    pub fn code_again(&mut self, id: &str, ask: &str, by: By) -> Told<()> {
        self.go(id, |s, room| {
            let Some(at) = room.messages.iter().position(|m| m.id == ask && m.code.is_some()) else {
                return Err(UserError::new("هذا السؤال غير موجود.").into());
            };
            let busy = at_once(room).chain(&room.waiting).any(|q| q.ask.as_deref() == Some(ask));
            need(!busy && !room.chat.iter().any(|c| c.ask.as_deref() == Some(ask)), "السؤال عندهم الآن.")?;
            let via = match &by {
                By::Link(l) => {
                    let link = s.link(l).ok_or_else(|| UserError::new("هذا النموذج غير موجود في قائمتك."))?.clone();
                    need(s.may_reach(room.reach, &links::Via::Link(l.clone())), &shut_out(&link))?;
                    // he asks for it now, so it is not left to rest
                    s.answered(l);
                    Some(l.clone())
                }
                _ => None,
            };
            let to: Vec<Who> = match by {
                By::All => room.team.clone(),
                By::One(m) => room.team.iter().copied().filter(|x| *x == m).collect(),
                By::Link(_) => room.team.first().copied().into_iter().collect(),
                By::Auto => s.best_for(room).into_iter().collect(),
            };
            need(!to.is_empty(), NO_MATE)?;
            if let Some(c) = &mut room.messages[at].code {
                c.via = via.clone();
            }
            let made = |m| Chat { member: Some(m), ask: Some(ask.into()), via: via.clone(), ..Default::default() };
            room.chat.extend(to.into_iter().map(made));
            s.save(room);
            s.next(room);
            Ok(())
        })
    }
    /// What became of one part of a suggestion. A file that may not be changed stays shut, whatever the window says.
    pub fn code_part(&mut self, id: &str, message: &str, part: usize, state: &str) -> Told<()> {
        self.go(id, |s, room| {
            let at = room.messages.iter().position(|m| m.id == message);
            let Some(c) = at.and_then(|i| room.messages[i].code.as_mut()) else {
                return Err(UserError::new("هذا الاقتراح غير موجود.").into());
            };
            let key = part.to_string();
            need(c.done.get(&key).is_none_or(|x| x != "shut"), "منعت تغيير هذا الملف.")?;
            match state {
                "" => c.done.remove(&key),
                "yes" | "no" => c.done.insert(key, state.into()),
                _ => return Err(UserError::new("هذا الاقتراح غير موجود.").into()),
            };
            s.save(room);
            Ok(())
        })
    }
    /// The text that was sent with a question, as it left.
    pub fn code_sent(&self, id: &str, message: &str) -> Option<String> {
        let room = self.get(id)?;
        room.messages.iter().find(|m| m.id == message)?;
        std::fs::read_to_string(self.sheet_file(room, message)).ok()
    }
    /// May what he writes in this project be sent to that model for the next words? The model, or why not.
    pub fn quick(&self, id: &str, link: &str, file: &str) -> Told<Link> {
        let room = self.get(id).ok_or_else(|| UserError::new(desk::GONE))?;
        let l = self.link(link).ok_or_else(|| UserError::new("النموذج اللي يكمل لك ما عاد في قائمتك."))?;
        need(!kept_from(&self.withheld(room), file), "منعت قراءة هذا الملف، فما يُرسل منه شيء.")?;
        need(self.may_reach(room.reach, &links::Via::Link(link.into())), &shut_out(l))?;
        need(self.tired(link) == 0, &format!("{} ما يرد الآن.", l.label()))?;
        need(self.full(room, Some((link, ""))).is_none(), "وصلت للحد اللي حددته، فالإكمال متوقف.")?;
        Ok(l.clone())
    }
    /// The words he keeps to himself, out of what goes for the next words.
    pub fn quick_words(&self, id: &str, text: &str) -> String {
        let Some(room) = self.get(id) else { return String::new() };
        let (text, _) = batriq_core::mind::without_kept(text, &self.withheld(room));
        secrets::hide(&secrets::mask(&text, &self.veil(room)).0).0
    }

    /// What came back, with his own hidden words in their places. `own` is the file they were taken from.
    pub fn open_words(&self, id: &str, text: &str, own: &str) -> String {
        let mut known = secrets::known([own]);
        if let Some(room) = self.get(id) {
            known.extend(secrets::masked([own], &self.veil(room)));
        }
        secrets::show(text, &known)
    }

    /// Whoever is free, reads code without him, and did best before.
    fn best_for(&self, room: &Room) -> Option<Who> {
        let own: Vec<Who> = room.team.iter().copied().filter(|m| self.auto(*m) && self.free(*m)).collect();
        let next = || room.team.iter().copied().find(|m| self.free(*m)).or(room.team.first().copied());
        self.ranked(room, &own, None).first().copied().or_else(next)
    }
    fn asked_code<'a>(&self, room: &'a Room, ask: Option<&str>) -> Option<&'a Aside> {
        room.messages.iter().find(|m| Some(m.id.as_str()) == ask)?.code.as_ref()
    }
    /// The model he chose for this question by himself.
    pub(crate) fn only_by(&self, room: &Room, ask: Option<&str>) -> Option<String> {
        self.asked_code(room, ask)?.via.clone()
    }
    /// Why the model he chose cannot be asked now.
    pub(crate) fn no_way(&self, room: &Room, ask: Option<&str>) -> Option<String> {
        let id = self.only_by(room, ask)?;
        let Some(l) = self.link(&id) else {
            return Some("النموذج اللي اخترته ما عاد في قائمتك. سؤالك ما راح لغيره.".into());
        };
        if !self.may_reach(room.reach, &links::Via::Link(id.clone())) {
            return Some(format!("{} سؤالك ما راح لغيره.", shut_out(l)));
        }
        (self.tired(&id) > 0).then(|| format!("{} ما يرد الآن. سؤالك ما راح لغيره.", l.label()))
    }
    /// How it was asked in the editor, and what was sent with it.
    pub(crate) fn asked_of(&self, room: &Room, ask: Option<&str>) -> Option<(Mode, String)> {
        let c = self.asked_code(room, ask)?;
        let sheet = std::fs::read_to_string(self.sheet_file(room, ask?)).unwrap_or_default();
        Some((Mode::read(&c.mode).unwrap_or_default(), sheet))
    }
    /// The mark an answer to such a question gets. Only where changes were asked for are they looked for, and a file that may not
    /// be changed is shut at once.
    pub(crate) fn offered_in(&self, room: &Room, q: &Turn, text: &str) -> Option<Aside> {
        let c = self.asked_code(room, q.ask.as_deref())?;
        let mode = Mode::read(&c.mode).unwrap_or_default();
        let mut a = Aside { mode: c.mode.clone(), ..Default::default() };
        if q.back || !mode.suggests() {
            return Some(a);
        }
        let shut = self.closed(room, None);
        for (i, p) in aide::offer(text).parts.iter().enumerate() {
            let odd = clean_place(&p.file).as_deref() != Some(p.file.as_str())
                || re!(r"(^|/)\.(git|env)(/|$|\.)").is(&p.file);
            if odd || shut.iter().any(|l| kept_from(&l.files, &p.file)) {
                a.done.insert(i.to_string(), "shut".into());
            }
        }
        Some(a)
    }
}
fn shut_out(l: &Link) -> String {
    if l.here() {
        format!("{} ما يُستخدم في هذا المشروع.", l.label())
    } else {
        format!("{} خارج جهازك، وهذا المشروع ما يسمح بالخدمات المضافة. غيّر المسموح لهم من صفحة الخطة.", l.label())
    }
}
