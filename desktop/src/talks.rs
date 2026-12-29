//! What he does with a talk: answers one message of it, branches it, carries it on, takes it out, and hears it.
use crate::desk::{Desk, Done};
use crate::frame::box_key;
use crate::pages::chats::{CARRY, digest};
use crate::pages::{Over, chats};
use batriq_core::Read;
use batriq_core::model::Who;
use batriq_core::words::Lang;
use batriq_system::mouth::{self, Mute, Reading};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// What is read aloud now, and the number of the reading: an old one that ends does not end a newer one.
#[derive(Default)]
pub struct Mouth {
    now: Mutex<Option<Reading>>,
    n: AtomicU64,
}
/// The words of a reply as they are said: no marks, and code is only named.
fn spoken(text: &str, l: Lang) -> String {
    let (mut out, mut code) = (String::new(), false);
    for e in Parser::new_ext(text, crate::md::OPTIONS) {
        match e {
            Event::Start(Tag::CodeBlock(_)) => {
                code = true;
                out += l.t("There is code here.\n", "هنا كود.\n");
            }
            Event::End(TagEnd::CodeBlock) => code = false,
            Event::Text(t) | Event::Code(t) if !code => out.push_str(&t),
            Event::InlineMath(t) | Event::DisplayMath(t) => {
                out.push_str(&crate::math::line(&t).unwrap_or_else(|| t.to_string()));
            }
            Event::SoftBreak | Event::HardBreak | Event::End(TagEnd::TableCell) => out.push(' '),
            Event::End(
                TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item | TagEnd::TableRow | TagEnd::TableHead,
            ) => {
                if !out.trim_end().ends_with(['.', '،', '؟', '!', ':', '?']) {
                    out.push('.');
                }
                out.push('\n');
            }
            _ => {}
        }
    }
    out
}
impl Desk {
    /// Tells of a new chat, and opens it.
    fn branch_open(&self, new: &str) {
        self.ui().over = None;
        self.open_room(new);
    }
    pub fn to_message(&self, room: &str, message: &str) {
        if !room.is_empty() && room != self.ui().room {
            self.open_room(room);
        } else {
            self.goto("room");
        }
        // what he searches for hides the rest
        self.kept().typed(crate::pages::talk::FIND, "");
        self.with_app(|a| {
            use slint::ComponentHandle;
            a.global::<batriq_ui::Data>().set_finding(false);
        });
        self.ui().at_message = Some(message.into());
    }
    /// Answers one message of it: its member is asked by “only ask”, and the box is ready.
    pub fn answer(&self, message: &str) {
        let id = self.ui().room.clone();
        let from = self.engine().see(|r| r.get(&id)?.messages.iter().find(|m| m.id == message)?.from);
        {
            let mut ui = self.ui();
            ui.reply = Some(message.into());
            if let Some(m) = from.filter(|m| !matches!(m, Who::User | Who::App)) {
                ui.to = vec![m.id().into()];
            }
        }
        self.write_box(None);
    }
    /// The question he sends about what he wrote: a clearer way to say it.
    pub fn better(&self) -> Done {
        let id = self.ui().room.clone();
        let text = self.kept().text(&box_key(&id));
        let l = self.lang();
        if text.trim().is_empty() {
            return Err(l.t("Write the request first.", "اكتب الطلب أولاً.").into());
        }
        let ask = l.t(
            "Rewrite this request of mine so it is clearer and complete, in my language. Keep what I mean, add nothing I did not ask for, and answer with the request only:",
            "أعد صياغة طلبي هذا أوضح وأكمل، بنفس لغتي. لا تغيّر قصدي ولا تضف شيئاً ما طلبته، ورد بنص الطلب فقط:",
        );
        self.wants(&id, format!("{ask}\n\n{}", text.trim()), "better", "")?;
        crate::told!(self, "Asked. What you wrote is still in the box.", "انطلب. وكلامك باقي في الصندوق.")
    }
    pub fn carry_ask(&self, member: &str) -> Done {
        let id = self.ui().room.clone();
        let l = self.lang();
        let ask = l.t(
            "Sum up this talk so that a new chat goes on from it: the aim, what was decided and why, what is done, what is left, and what must not change. Short, in points.",
            "لخّص هذه المحادثة عشان نكمل منها في محادثة جديدة: الهدف، والقرارات وأسبابها، والمنجز، والباقي، وما لا يجوز تغييره. مختصر وعلى نقاط.",
        );
        self.wants(&id, ask.into(), "digest", member)?;
        self.ui().over = None;
        crate::told!(
            self,
            "Asked. When it comes, a button under it opens the new chat.",
            "انطلب. إذا وصل يطلع تحته زر يفتح المحادثة الجديدة."
        )
    }
    fn wants(&self, id: &str, text: String, what: &str, member: &str) -> Result<(), String> {
        let to = self.engine().see(|r| r.get(id).and_then(|x| x.team.first().copied()));
        let to: Vec<Who> = Who::read(member).or(to).into_iter().collect();
        self.told(self.engine().act(|r| r.send_about(id, &text, &to, None, None, what)))
    }
    pub fn fork(&self, message: &str, with: bool) -> Done {
        let id = self.ui().room.clone();
        let b = self.told(self.engine().act(|r| r.fork(&id, message, with)))?;
        self.branch_open(&b.id);
        if !with {
            self.ui().image = b.image;
            self.write_box(Some(b.text));
        }
        crate::told!(self, "A new chat. The old one stays as it is.", "محادثة جديدة. القديمة باقية كما هي.")
    }
    /// Back to a message where the talk stands. `files`: the project's files too.
    pub fn rewind(&self, message: &str, files: bool) -> Done {
        let id = self.ui().room.clone();
        self.told(self.engine().act(|r| r.rewind(&id, message, files)))?;
        self.ui().over = None;
        // to where the talk ends now, and the way forward is right under it
        self.to_message("", message);
        crate::told!(
            self,
            "The talk went back. What came after it is under this message, and one press brings it back.",
            "رجعت المحادثة. واللي بعدها تحت هذه الرسالة، وترجع بضغطة."
        )
    }
    pub fn aside_back(&self, when: &str) -> Done {
        let id = self.ui().room.clone();
        self.told(self.engine().act(|r| r.bring_aside(&id, when)))?;
        crate::told!(self, "It is back. The files did not change.", "رجعت. والملفات ما تغيّرت.")
    }
    pub fn move_talk(&self, id: &str, to: &str) -> Done {
        let new = self.told(self.engine().act(|r| r.move_talk(id, to)))?;
        self.branch_open(&new);
        crate::told!(self, "The talk is here now. The old one is archived.", "صارت المحادثة هنا. والقديمة تأرشفت.")
    }
    pub fn keep_answer(&self, message: &str) -> Done {
        let id = self.ui().room.clone();
        let file = self.told(self.engine().act(|r| r.keep_answer(&id, message)))?;
        let l = self.lang();
        Ok(Some(crate::say!(l, "Kept in the project: {file}", "انحفظ في المشروع: {file}")))
    }
    /// One request to one member: what was said from this message to the end, in points.
    pub fn sum_part(&self, message: &str) -> Done {
        let id = self.ui().room.clone();
        if self.engine().see(|r| r.part_fits(&id, message)) != Some(true) {
            return Err(self.t(
                "This part is too long to reach a member whole. Choose a later message.",
                "هذا الجزء طويل وما يوصل للعضو كامل. اختر رسالة أقرب.",
            ));
        }
        let l = self.lang();
        let ask = l.t(
            "Sum up only what was said from this message to the end of the talk: what was decided and why, and what is left. Short, in points, and leave out what came before it.",
            "لخّص فقط ما انقال من هذه الرسالة إلى آخر المحادثة: القرارات وأسبابها، والباقي. مختصر وعلى نقاط، ولا تدخل ما قبلها.",
        );
        let to = self.engine().see(|r| r.get(&id).and_then(|x| x.team.first().copied()));
        let to: Vec<Who> = to.into_iter().collect();
        self.told(self.engine().act(|r| r.send_about(&id, ask, &to, None, Some(message.into()), "part")))?;
        crate::told!(self, "Asked. It is one request from his usage.", "انطلب. وهو طلب واحد من حصته.")
    }
    pub fn carry_open(&self) {
        let id = self.ui().room.clone();
        let t = digest(self.engine(), self.lang(), &id);
        self.kept().write(CARRY, &t);
        self.ui().over = Some(Over::Carry);
    }
    pub fn carry_go(&self) -> Done {
        let id = self.ui().room.clone();
        let new = self.told(self.engine().act(|r| r.carry(&id, &self.kept().text(CARRY))))?;
        self.kept().clean(&[CARRY]);
        self.branch_open(&new);
        crate::told!(self, "Go on from here. The old chat stays as it is.", "كمّل من هنا. القديمة باقية كما هي.")
    }
    /// Puts the words of a message in the box; what was there goes, and he had asked for that.
    pub fn take_words(&self, message: &str) {
        let id = self.ui().room.clone();
        let t = self.engine().see(|r| r.get(&id)?.messages.iter().find(|m| m.id == message).map(|m| m.text.clone()));
        if let Some(t) = t {
            self.write_box(Some(t.trim().trim_matches('`').trim().into()));
        }
    }
    pub fn prompt_open(&self, id: &str, from: Option<&str>) {
        let all = chats::prompts(&self.prefs);
        let one = all.iter().find(|x| x.s("id") == id);
        self.kept().write("prompt-name", one.map_or("", |x| x.s("name")));
        self.kept().write("prompt-text", from.or(one.map(|x| x.s("text"))).unwrap_or(""));
        let mut ui = self.ui();
        ui.lock_says.clear();
        ui.over = Some(Over::Prompt(id.into()));
    }
    pub fn prompt_save(&self, id: &str) {
        let (name, text) = (self.kept().text("prompt-name"), self.kept().text("prompt-text"));
        match chats::keep(&self.prefs, self.lang(), id, &name, &text) {
            Ok(()) => {
                self.kept().clean(&["prompt-name", "prompt-text"]);
                self.ui().over = None;
            }
            Err(e) => self.ui().lock_says = e,
        }
    }
    // ---- as files ----
    pub async fn export(&self) -> Done {
        let (id, l) = (self.ui().room.clone(), self.lang());
        let (notes, open) = (self.kept().text("out-notes") == "1", self.kept().text("out-open") == "1");
        let title = self.ctx(|c| c.called(c.room().s("id"), c.room().s("title")));
        let p = self.engine().see(|r| {
            let room = r.get(&id)?;
            let cover = |t: &str| if open { t.to_string() } else { r.covered(&id, t) };
            Some(batriq_core::chat::paper(l, room, &title, notes, cover))
        });
        let Some(p) = p else {
            return Err(self.t("This project is not here.", "هذا المشروع غير موجود."));
        };
        let bad = |c: char| c.is_control() || r#"<>:"/\|?*#%"#.contains(c);
        let name: String = p.title.chars().map(|c| if bad(c) { ' ' } else { c }).take(50).collect();
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let when = batriq_core::words::stamp(batriq_core::words::now());
        let name = name.trim_matches(['.', ' ']);
        let folder = self.engine().data().join("exports").join(format!("{name} {when}").trim());
        let find = |f: &str| self.engine().see(|r| r.file_of(&id, f));
        let made = crate::export::write(&p, l, folder, find).await.map_err(|e| {
            tracing::warn!("the talk was not exported: {e}");
            self.t(
                "The files could not be written. Check the room on the disk, then try.",
                "تعذّرت كتابة الملفات. تأكد من المساحة ثم حاول.",
            )
        })?;
        self.ui().over = Some(Over::Exported(made));
        Ok(None)
    }
    // ---- aloud ----
    /// Reads one message, or stops when it is empty.
    pub async fn read_aloud(&self, message: &str) -> Done {
        self.still();
        if message.is_empty() {
            return Ok(None);
        }
        let id = self.ui().room.clone();
        let text = self.engine().see(|r| r.get(&id)?.messages.iter().find(|m| m.id == message).map(|m| m.text.clone()));
        let Some(text) = text else { return Ok(None) };
        let l = if crate::md::arabic(&text) { Lang::Ar } else { Lang::En };
        let words = spoken(&text, l);
        let long = words.chars().count() > mouth::MOST;
        let n = self.mouth.n.fetch_add(1, Relaxed) + 1;
        self.ui().reading = Some(message.into());
        self.paint();
        let me = self.clone();
        let over = move || {
            // the player tells of its end from its own thread, and is not closed from there
            let me2 = me.clone();
            me.run().spawn(async move {
                if me2.mouth.n.load(Relaxed) == n {
                    me2.still();
                    me2.paint();
                }
            });
        };
        let quiet = batriq_system::programs::faked();
        let made = tokio::task::spawn_blocking(move || mouth::read(&words, l.t("en", "ar"), quiet, over)).await;
        match made.unwrap_or(Err(Mute::Failed)) {
            Ok(r) if self.mouth.n.load(Relaxed) == n => {
                *crate::desk::lock(&self.mouth.now) = Some(r);
                if long {
                    return crate::told!(self, "It is long: the first part is read.", "الرد طويل: ينقرأ أوله.");
                }
                Ok(None)
            }
            // he stopped it, or began another, while this one was being made
            Ok(_) => Ok(None),
            Err(e) => {
                self.still();
                Err(match (e, l) {
                    (Mute::NoVoice, Lang::Ar) => self.t(
                        "Windows has no Arabic voice. Add it in Windows Settings: Time & language, Speech.",
                        "ما فيه صوت عربي في ويندوز. أضفه من إعدادات ويندوز: الوقت واللغة، ثم الكلام.",
                    ),
                    (Mute::NoVoice, Lang::En) => self.t(
                        "Windows has no English voice. Add it in Windows Settings: Time & language, Speech.",
                        "ما فيه صوت إنجليزي في ويندوز. أضفه من إعدادات ويندوز: الوقت واللغة، ثم الكلام.",
                    ),
                    (Mute::Failed, _) => {
                        self.t("Windows could not read it. Try again.", "ويندوز ما قدر يقرأه. حاول مرة ثانية.")
                    }
                })
            }
        }
    }
    pub fn still(&self) {
        self.mouth.n.fetch_add(1, Relaxed);
        self.ui().reading = None;
        let old = crate::desk::lock(&self.mouth.now).take();
        drop(old);
    }
    /// The presses of a talk. `None`: it is not one of them.
    pub fn on_talk(&self, p: &[String]) -> bool {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        match at(0) {
            "to-msg" => self.to_message(at(1), at(2)),
            "reply-to" => self.answer(at(1)),
            "carry-open" => self.carry_open(),
            "take-words" => self.take_words(at(1)),
            "out-open" => self.ui().over = Some(Over::Export),
            "prompt-open" => self.prompt_open(at(1), None),
            "prompt-save" => self.prompt_save(at(1)),
            "prompt-drop" => {
                let mut l = chats::prompts(&self.prefs);
                l.retain(|x| x.s("id") != at(1));
                self.prefs.set(chats::PROMPTS, serde_json::json!(l));
            }
            "prompt-move" => chats::move_one(&self.prefs, at(1), at(2) == "up"),
            "rewind-open" => {
                let id = self.ui().room.clone();
                let r = self.engine().see(|r| r.rewind_of(&id, at(1)));
                if let Some(r) = r {
                    self.ui().over = Some(Over::Rewind(r));
                }
            }
            "move-open" => self.ui().over = Some(Over::MoveTalk(at(1).into())),
            "prompt-keep" => {
                let id = self.ui().room.clone();
                let t =
                    self.engine().see(|r| r.get(&id)?.messages.iter().find(|m| m.id == at(1)).map(|m| m.text.clone()));
                self.prompt_open("", Some(&t.unwrap_or_default()));
            }
            "prompt-use" => {
                let t =
                    chats::prompts(&self.prefs).iter().find(|x| x.s("id") == at(1)).map(|x| x.s("text").to_string());
                // in the project he has open, otherwise for a new one
                if self.ui().room.is_empty() {
                    self.goto("start");
                } else {
                    self.goto("room");
                }
                self.write_box(t);
            }
            _ => return false,
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_read_has_no_marks() {
        let t = "## النتيجة\n\nكتبت **الصفحة** في `index.html`:\n\n```html\n<b>x</b>\n```\n\n- أولاً\n- ثانياً";
        let s = spoken(t, Lang::Ar);
        assert!(!s.contains(['*', '#', '`', '<']), "{s}");
        assert!(s.contains("هنا كود") && s.contains("الصفحة في index.html:\n") && s.contains("أولاً.\n"), "{s}");
    }
}
