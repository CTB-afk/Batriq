//! The assistant beside the code. He is asked about what is chosen, his changes are taken part by part, and the next words come while one writes.
use super::side::{Chooser, What, leaf, press};
use super::*;
use batriq_core::aide::{self as core, Miss, Mode, Part, Shown};

use batriq_core::model::Who;
use batriq_core::words::{IDS, Lang, name};
use batriq_engine::{By, CodeAsk};
use batriq_ui::{Act as Press_, Leaf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use tokio_util::sync::CancellationToken;

/// The tab a suggestion is looked at in.
pub const SEE: &str = "aide:now";
/// Which model writes the next words, and whether it sees the other open files.
const NEXT: &str = "code-next";
/// The whole of a file larger than this does not go with a question by itself.
const WHOLE: usize = 90_000;

/// What he set up for the next question, in one project.
#[derive(Default)]
pub struct Aide {
    pub mode: Mode,
    pub by: By,
    /// He does not want the file he is in to go with it.
    pub bare: bool,
    /// The other open files go too.
    pub all: bool,
    /// What a program wrote, and how many secrets are hidden in it.
    pub out: Option<(String, usize)>,
    /// The part he looks at: the message, and which of them.
    pub see: Option<(String, usize)>,
    pub twins: Option<Arc<AtomicBool>>,
}
/// Words that may come next, shown before they are there.
#[derive(Default)]
pub struct Next {
    pub stop: Option<CancellationToken>,
    /// The file, the text it was asked for, the place, and the words.
    pub ghost: Option<(String, usize, Pos, String)>,
    pub soon: slint::Timer,
    /// The model did not answer: asked again after this.
    pub rests: Option<Instant>,
}

pub fn mode_name(l: Lang, m: Mode) -> (&'static str, &'static str) {
    match m {
        Mode::Ask => (l.t("Ask", "اسأل"), l.t("Reads only, changes nothing", "يقرأ فقط، ما يغيّر شيئاً")),
        Mode::Edit => (
            l.t("Edit", "عدّل"),
            l.t("Suggests. Nothing is written until you take it", "يقترح، وما ينكتب شيء لين تقبله"),
        ),
        Mode::Agent => (
            l.t("Do it", "نفّذ"),
            l.t("The council writes in the project, with your permissions", "المجلس يكتب في المشروع بصلاحياتك"),
        ),
        Mode::Plan => (l.t("Plan", "خطة"), l.t("Steps, and nothing is changed", "خطوات، وما يتغيّر شيء")),
        Mode::Review => {
            (l.t("Review", "راجع"), l.t("Faults with their lines. Nothing is changed", "أخطاء بأسطرها، وما يتغيّر شيء"))
        }
        Mode::Debug => (
            l.t("Debug", "صلّح"),
            l.t(
                "The cause and ways out. Nothing is written until you take it",
                "السبب والحلول، وما ينكتب شيء لين تقبله",
            ),
        ),
        Mode::Council => (
            l.t("The council", "المجلس كله"),
            l.t("All answer, then each other. Nothing is changed", "كلهم يردون ويناقشون بعض، وما يتغيّر شيء"),
        ),
    }
}
pub fn sign(m: Mode) -> &'static str {
    match m {
        Mode::Ask => "talk",
        Mode::Edit => "pen",
        Mode::Agent => "play",
        Mode::Plan => "list",
        Mode::Review => "eye",
        Mode::Debug => "warn",
        Mode::Council => "people",
    }
}
/// Things that are asked again and again: the mode, the words the member gets, and what he sees.
const QUICK: [(&str, Mode, &str, &str, &str); 9] = [
    ("explain", Mode::Ask, "talk", "Explain it", "اشرحه"),
    ("fix", Mode::Debug, "warn", "Fix what is wrong in it", "صلّح أخطاءه"),
    ("fast", Mode::Edit, "clock", "Make it faster", "حسّن أداءه"),
    ("tidy", Mode::Edit, "pen", "Tidy it, and leave what it does", "رتّبه بدون ما يتغيّر عمله"),
    ("tests", Mode::Edit, "ok", "Write tests for it", "اكتب له اختبارات"),
    ("docs", Mode::Edit, "book", "Write its documentation", "اكتب توثيقه"),
    ("notes", Mode::Edit, "talk", "Add the remarks it needs", "أضف التعليقات اللي يحتاجها"),
    ("review", Mode::Review, "eye", "Look for faults in it", "دوّر على أخطاء فيه"),
    ("council", Mode::Council, "people", "Ask the whole council about it", "اسأل المجلس كله عنه"),
];
/// What is really asked. Written out, so that the answer is of the same kind each time.
fn asked_words(id: &str, l: Lang) -> &'static str {
    match id {
        "explain" => l.t(
            "Explain this code simply: what it does, how, and what may surprise me in it.",
            "اشرح لي هذا الكود ببساطة: وش يسوي، وكيف، ووش اللي ممكن يفاجئني فيه.",
        ),
        "fix" => l.t("Find what is wrong in this code and suggest the fix.", "لق الخطأ في هذا الكود واقترح إصلاحه."),
        "fast" => l.t(
            "Make this code faster without changing what it does. Say what was slow.",
            "حسّن أداء هذا الكود بدون ما يتغيّر عمله، وقل لي وش كان بطيء.",
        ),
        "tidy" => l.t(
            "Tidy this code so that it is easier to read. What it does stays exactly as it is.",
            "رتّب هذا الكود عشان تسهل قراءته، وعمله يبقى مثل ما هو بالضبط.",
        ),
        "tests" => l.t(
            "Write tests for this code in the project's own way, with the edge cases.",
            "اكتب اختبارات لهذا الكود بطريقة المشروع نفسه، ومعها الحالات الطرفية.",
        ),
        "docs" => l.t(
            "Write the documentation of this code where this language keeps it.",
            "اكتب توثيق هذا الكود في مكانه المعتاد في هذه اللغة.",
        ),
        "notes" => l.t(
            "Add short remarks only where the reason is not clear from the code.",
            "أضف تعليقات قصيرة فقط في الأماكن اللي سببها مو واضح من الكود.",
        ),
        "review" => l.t(
            "Review this code: real faults first, each with its line.",
            "راجع هذا الكود: الأخطاء الفعلية أولاً، وكل واحد بسطره.",
        ),
        _ => l.t(
            "What do you think of this code, and what would you change first?",
            "وش رأيكم في هذا الكود، ووش أول شيء تغيّرونه؟",
        ),
    }
}
const TONGUES: [&str; 13] =
    ["TypeScript", "JavaScript", "Python", "Rust", "Go", "C#", "Java", "Kotlin", "Swift", "Dart", "PHP", "C++", "Ruby"];

impl Bench {
    fn lang(&self) -> Lang {
        self.desk.lang()
    }
    /// The file he is in and what is chosen in it, as lines from 1.
    #[allow(clippy::type_complexity)]
    fn chosen(&self) -> Option<(String, Option<(usize, usize)>, usize)> {
        let rel = self.rel()?;
        let f = self.w().files.get(&rel).filter(|f| f.writes())?;
        let s = f.doc.main();
        let (a, b) = (s.from(), s.to());
        // the end of a whole line stands at the beginning of the next
        let last = if b.at == 0 && b.line > a.line { b.line - 1 } else { b.line };
        Some((rel, (!s.empty()).then_some((a.line + 1, last + 1)), f.doc.len()))
    }
    fn others(&self) -> Vec<String> {
        let own = self.rel().unwrap_or_default();
        let mut l: Vec<String> = vec![];
        for t in self.w().places.iter().flat_map(|p| &p.tabs) {
            if *t != own && !l.contains(t) && self.w().files.get(t).is_some_and(File::writes) {
                l.push(t.clone());
            }
        }
        l
    }
    /// What goes with the question, as it stands on his screen now.
    fn material(&self) -> Vec<Shown> {
        let w = self.w();
        let mut l = vec![];
        let text = |r: &String| w.files.get(r).map_or(String::new(), |f| f.doc.text().replace("\r\n", "\n"));
        if let Some((rel, lines, _)) = self.chosen().filter(|_| !w.aide.bare) {
            l.push(Shown { text: text(&rel), name: rel, lines, output: false });
        }
        if w.aide.all {
            l.extend(
                self.others()
                    .into_iter()
                    .map(|r| Shown { text: text(&r), name: r, ..Shown::default() })
                    .filter(|s| s.text.len() < WHOLE),
            );
        }
        if let Some((t, _)) = &w.aide.out {
            l.push(Shown { name: "output".into(), text: t.clone(), output: true, ..Shown::default() });
        }
        l
    }
    /// The small signs over the box: what goes with the question, each of them can be taken away.
    pub(super) fn chips(&self) -> Vec<Press_> {
        let w = self.w();
        let (a, mut l) = (&w.aide, vec![]);
        let shut = |r: &str| {
            let one = [Shown { name: r.into(), ..Shown::default() }];
            !self.desk.engine().see(|e| e.may_show(&w.room, &one)).0.is_empty()
        };
        if let Some((rel, lines, _)) = self.chosen() {
            if a.bare {
                l.push(press(self.t("With this file", "مع هذا الملف"), "plus", "aide-bare"));
            } else if shut(&rel) {
                let s = self.t(
                    &format!("{} is not sent: you forbade reading it", last(&rel)),
                    &format!("{} ما ينرسل: منعت قراءته", last(&rel)),
                );
                l.push(Press_ { tone: "you".into(), ..press(s, "warn", "") });
            } else {
                let at = match lines {
                    Some((a, b)) if a == b => format!(" · {a}"),
                    Some((a, b)) => format!(" · {a}–{b}"),
                    None => String::new(),
                };
                l.push(press(format!("{}{at}", last(&rel)), "x", "aide-bare"));
            }
        }
        let n = self.others().len();
        if n > 0 {
            let name = match (n, a.all) {
                (1, _) => self.t("the other open file", "الملف المفتوح الثاني"),
                _ => self.t(&format!("the other {n} open files"), &format!("{n} ملفات مفتوحة")),
            };
            l.push(press(name, if a.all { "x" } else { "plus" }, "aide-all"));
        }
        if let Some((_, n)) = &a.out {
            let more = match n {
                0 => String::new(),
                1 => self.t(" · one secret hidden", " · انخفى سر"),
                2 => self.t(" · 2 secrets hidden", " · انخفى سرّين"),
                n => self.t(&format!(" · {n} secrets hidden"), &format!(" · انخفت {n} أسرار")),
            };
            l.push(press(format!("{}{more}", self.t("What was written last", "آخر مخرجات")), "x", "aide-out-off"));
        }
        l
    }
    pub(super) fn by_name(&self) -> String {
        match &self.w().aide.by {
            By::Auto => self.t("Automatic", "تلقائي"),
            By::One(m) => name(self.lang(), m.id()).into(),
            By::All => self.t("All of them", "كلهم"),
            By::Link(id) => self
                .desk
                .engine()
                .see(|r| r.link(id).map(|l| l.label().to_string()))
                .unwrap_or_else(|| self.t("Automatic", "تلقائي")),
        }
    }
    /// The members and models that can be asked here, each with why not when it cannot.
    fn who_rows(&self, then: impl Fn(&str) -> String) -> Vec<Leaf> {
        let (l, room) = (self.lang(), self.w().room.clone());
        self.desk.engine().see(|r| {
            let Some(x) = r.get(&room) else { return vec![] };
            let mut out: Vec<Leaf> =
                x.team.iter().map(|m| Leaf { icon: m.id().into(), ..leaf(name(l, m.id()), then(m.id())) }).collect();
            for k in &r.set.links {
                let note = if !r.may_reach(x.reach, &batriq_engine::Via::Link(k.id.clone())) {
                    if k.here() {
                        self.t("Not used in this project", "ما يُستخدم في هذا المشروع")
                    } else {
                        self.t("Outside, and this project does not allow it", "برا جهازك، والمشروع ما يسمح")
                    }
                } else if k.here() {
                    self.t("On this computer", "على جهازك")
                } else {
                    self.t(&format!("Sent to {}", k.host()), &format!("ينرسل إلى {}", k.host()))
                };
                out.push(Leaf {
                    icon: "gear".into(),
                    note: note.into(),
                    ..leaf(k.label(), then(&format!("link:{}", k.id)))
                });
            }
            out
        })
    }
    fn by_of(s: &str) -> By {
        match s {
            "" | "auto" => By::Auto,
            "all" => By::All,
            s => match s.strip_prefix("link:") {
                Some(l) => By::Link(l.into()),
                None => Who::MEMBERS.into_iter().find(|m| m.id() == s).map_or(By::Auto, By::One),
            },
        }
    }
    pub(super) fn open_aide(&mut self) {
        let w = self.wm();
        w.beside.part = 4;
        w.loose = true;
        let text = self.desk.kept().text(&self.draft());
        self.code(|c| {
            c.set_side(true);
            c.set_aide_text(text.as_str().into());
            c.set_to_aide(true);
            c.set_take_aide(c.get_take_aide() + 1);
        });
        self.again |= LIST;
    }
    fn draft(&self) -> String {
        format!("aide-{}", self.w().room)
    }
    pub(super) fn aide_typed(&self, text: &str) {
        self.desk.typed(&self.draft(), text);
    }
    /// Sends it. What he wrote stays in the box when it could not go.
    fn send(&mut self, text: &str, mode: Mode, by: By) -> bool {
        if text.trim().is_empty() {
            self.say(self.t("Write your question first.", "اكتب سؤالك أول."), false);
            return false;
        }
        let shown = self.material();
        let room = self.w().room.clone();
        let ask = CodeAsk { text: text.into(), mode, by, shown, reply: None };
        if let Err(e) = self.desk.engine().act(|r| r.code_ask(&room, ask)) {
            self.say(crate::pages::said(self.lang(), &e.to_string()), true);
            return false;
        }
        self.wm().aide.out = None;
        if self.w().beside.part != 4 || !self.app.upgrade().is_some_and(|a| a.global::<Code>().get_side()) {
            self.open_aide();
        }
        self.desk.paint();
        self.desk.with_app(|a| a.global::<Code>().set_aide_end(a.global::<Code>().get_aide_end() + 1));
        self.again |= LIST;
        true
    }

    // ---- a suggestion ----
    fn parts(&self, message: &str) -> Vec<Part> {
        self.desk.engine().see(|r| {
            let Some(room) = r.get(&self.w().room) else { return vec![] };
            room.messages.iter().find(|m| m.id == message).map_or(vec![], |m| core::offer(&m.text).parts)
        })
    }
    fn state(&self, message: &str, i: usize) -> String {
        self.desk
            .engine()
            .see(|r| {
                let m = r.get(&self.w().room).and_then(|x| x.messages.iter().find(|m| m.id == message))?;
                m.code.as_ref()?.done.get(&i.to_string()).cloned()
            })
            .unwrap_or_default()
    }
    fn mark_part(&self, message: &str, i: usize, state: &str) -> bool {
        let room = self.w().room.clone();
        match self.desk.engine().act(|r| r.code_part(&room, message, i, state)) {
            Ok(()) => true,
            Err(e) => {
                self.say(crate::pages::said(self.lang(), &e.to_string()), true);
                false
            }
        }
    }
    fn clash(&self, message: &str, i: usize, why: &'static str) {
        let key = format!("{message}:{i}");
        let mut ui = self.desk.ui();
        if why.is_empty() {
            ui.clash.remove(&key);
        } else {
            ui.clash.insert(key, why);
        }
    }
    /// The file as he sees it now: his page when it is open, the disk otherwise. None: there is no such file.
    fn own_text(&self, rel: &str) -> Result<Option<String>, String> {
        if let Some(f) = self.w().files.get(rel).filter(|f| f.only.is_none()) {
            if f.wait {
                return Err(
                    self.t("The file is still being read. Try again in a moment.", "الملف لسه ينقرا. جرّب بعد لحظة.")
                );
            }
            if f.err.is_none() {
                return Ok(Some(f.doc.text()));
            }
        }
        let root = &self.w().root;
        let at = files::inside(root, rel).map_err(|e| self.why(&e))?;
        if !at.exists() {
            return Ok(None);
        }
        files::read(root, rel).map(|t| Some(t.0)).map_err(|e| self.why(&e))
    }
    /// The part with the words that were hidden on the way in their places again, and where it goes.
    fn placed(&self, p: &Part, text: &str) -> Result<(Part, std::ops::Range<usize>), &'static str> {
        let room = &self.w().room;
        let open = |s: &str| self.desk.engine().see(|r| r.open_words(room, s, text));
        let p = Part { old: open(&p.old), new: open(&p.new), ..p.clone() };
        if batriq_core::secrets::has_name(&p.new) {
            return Err("secret");
        }
        let lines: Vec<String> = Doc::new(text).lines().to_vec();
        core::place(&lines, &p).map(|r| (p, r)).map_err(|m| match m {
            Miss::Gone => "gone",
            Miss::Twice => "twice",
            Miss::There => "there",
        })
    }
    fn why_not(&self, k: &str, file: &str) -> String {
        let f = last(file);
        match k {
            "twice" => self.t(
                &format!("These lines stand in more than one place in {f}, so nothing was written."),
                &format!("هذه الأسطر مكررة في {f}، فما كتبنا شيئاً."),
            ),
            "there" => self.t(
                &format!("{f} is there already with something in it, so it was left alone."),
                &format!("{f} موجود من قبل وفيه كلام، فما لمسناه."),
            ),
            "secret" => self.t(
                "It holds a hidden secret that we cannot put back, so it was not written.",
                "فيه سر مخفي ما نقدر نرجّعه، فما كتبناه.",
            ),
            _ => self.t(
                &format!("These lines of {f} are not as they were when you asked, so your work was left alone."),
                &format!("هذه الأسطر في {f} تغيّرت بعد سؤالك، فما لمسنا شغلك."),
            ),
        }
    }
    /// Puts one part in its file. Says how it went.
    fn put_part(&mut self, message: &str, i: usize, p: &Part) -> Result<usize, &'static str> {
        let bad = |b: &Bench, k: &'static str| {
            b.clash(message, i, k);
            Err(k)
        };
        // what was written outside while he looked counts too
        self.outside();
        let text = match self.own_text(&p.file) {
            Ok(Some(t)) => t,
            Ok(None) if p.fresh => String::new(),
            Ok(None) => return bad(self, "gone"),
            Err(e) => {
                self.say(e, true);
                return Err("");
            }
        };
        let (p, r) = match self.placed(p, &text) {
            Ok(x) => x,
            Err(k) => return bad(self, k),
        };
        // the engine is asked first: a file he shut stays as it is
        if !self.mark_part(message, i, "yes") {
            return Err("");
        }
        let undone = |b: &mut Bench, e: String| {
            b.mark_part(message, i, "");
            b.say(e, true);
            Err("")
        };
        if !self.w().files.get(&p.file).is_some_and(File::writes) {
            let root = self.w().root.clone();
            if p.fresh
                && !files::inside(&root, &p.file).is_ok_and(|f| f.exists())
                && let Err(e) = files::make(&root, &p.file, false)
            {
                let e = self.why(&e);
                return undone(self, e);
            }
            self.wm().files.remove(&p.file);
            self.load(&p.file, None);
        }
        let Some(f) = self.wm().files.get_mut(&p.file).filter(|f| f.writes()) else {
            let e = self.t("The file does not open for writing now.", "الملف ما ينفتح للكتابة الآن.");
            return undone(self, e);
        };
        let (was, line) = (f.doc.dirty(), r.start);
        let new = core::fresh_lines(&p);
        let end = |d: &Doc, l: usize| pos(l, d.line(l).len());
        let e = if new.is_empty() && r.end < f.doc.len() {
            Edit::new(pos(r.start, 0), pos(r.end, 0), "")
        } else if new.is_empty() && r.start > 0 {
            Edit::new(end(&f.doc, r.start - 1), end(&f.doc, r.end - 1), "")
        } else {
            Edit::new(pos(r.start, 0), end(&f.doc, r.end.max(1) - 1), new.join("\n"))
        };
        self.edit_in(&p.file, vec![e]);
        // a file that had nothing unsaved is saved with it. Where he is in the middle of something, he saves
        if !was {
            self.save(&p.file);
        }
        self.clash(message, i, "");
        Ok(line)
    }
    /// Changes a file that may not be the one he is in.
    fn edit_in(&mut self, rel: &str, l: Vec<Edit>) {
        let Some(f) = self.wm().files.get_mut(rel) else { return };
        f.lines = f.doc.len();
        f.doc.seal();
        f.doc.apply(l);
        f.doc.one_cursor();
        f.doc.seal();
        let more = f.doc.len() as isize - f.lines as isize;
        if let Some(l) = f.doc.touched() {
            f.colours.forget(l);
            if more != 0
                && let Some(s) = self.wm().stops.get_mut(rel)
            {
                s.iter_mut().filter(|n| **n > l).for_each(|n| *n = n.saturating_add_signed(more).max(l));
                s.dedup();
                self.tell_stops(rel);
            }
        }
        if let Some(f) = self.wm().files.get_mut(rel) {
            f.edited = Instant::now();
            f.lines = f.doc.len();
        }
        self.wm().loose = true;
        self.again |= TEXT | LIST | FOOT;
    }
    fn take_part(&mut self, message: &str, i: usize, edit: bool) {
        let l = self.parts(message);
        let Some(p) = l.get(i) else { return };
        if self.state(message, i) == "yes" {
            return;
        }
        match self.put_part(message, i, p) {
            Ok(line) => {
                // of several ways out he takes one
                if !p.way.is_empty() {
                    for (k, _) in l.iter().enumerate().filter(|(_, x)| x.way != p.way) {
                        if self.state(message, k).is_empty() {
                            self.mark_part(message, k, "no");
                        }
                    }
                }
                if edit {
                    self.shut_see();
                    self.open(&p.file, Some((pos(line, 0), pos(line, 0))));
                } else {
                    self.next_part(message, i, &l);
                }
            }
            Err("") => {}
            Err(k) => {
                let s = self.why_not(k, &p.file);
                self.say(s, true);
                if self.w().aide.see.is_some() {
                    self.see_part(message, i);
                }
            }
        }
        self.desk.paint();
        self.again |= TEXT | LIST;
    }
    fn refuse_part(&mut self, message: &str, i: usize) {
        let l = self.parts(message);
        if i < l.len() && self.state(message, i) != "yes" && self.mark_part(message, i, "no") {
            self.next_part(message, i, &l);
            self.desk.paint();
        }
    }
    /// While he goes through them one by one, the next that is not decided comes.
    fn next_part(&mut self, message: &str, i: usize, l: &[Part]) {
        if self.w().aide.see.is_none() {
            return;
        }
        let n = l.len();
        match (1..n).map(|k| (i + k) % n).find(|k| self.state(message, *k).is_empty()) {
            Some(k) => self.see_part(message, k),
            None => self.shut_see(),
        }
    }
    /// All that is not decided yet. `way`: of that way out only.
    fn take_rest(&mut self, message: &str, take: bool, way: &str) {
        let l = self.parts(message);
        let (mut done, mut left) = (0, vec![]);
        for (i, p) in l.iter().enumerate() {
            if !self.state(message, i).is_empty() || take && !way.is_empty() && p.way != way {
                continue;
            }
            if !take {
                done += usize::from(self.mark_part(message, i, "no"));
                continue;
            }
            match self.put_part(message, i, p) {
                Ok(_) => done += 1,
                Err(k) => left.push((k, p.file.clone())),
            }
        }
        if take && done > 0 && !way.is_empty() {
            for (i, _) in l.iter().enumerate().filter(|(_, p)| p.way != way) {
                if self.state(message, i).is_empty() {
                    self.mark_part(message, i, "no");
                }
            }
        }
        self.shut_see();
        let parts = |n: usize| many(self.lang(), n, ("part", "parts"), ("جزء واحد", "جزأين", "أجزاء", "جزءاً"));
        match left.first() {
            Some((k, f)) if left.len() == 1 && !k.is_empty() => {
                let why = self.why_not(k, f);
                let s = if done > 0 {
                    self.t(&format!("{} taken. {why}", parts(done)), &format!("انقبل {}. {why}", parts(done)))
                } else {
                    why
                };
                self.say(s, true);
            }
            Some(_) => {
                let n = parts(left.len());
                self.say(
                    self.t(
                        &format!("{} taken. {n} left alone: the lines are not as they were.", parts(done)),
                        &format!("انقبل {}. وما لمسنا {n}: أسطرها تغيّرت بعد سؤالك.", parts(done)),
                    ),
                    true,
                );
            }
            None if take => self.say(
                self.t(
                    &format!("{} taken. Ctrl Z in the file brings it back.", parts(done)),
                    &format!("انقبل {}. Ctrl Z في الملف يرجّعه.", parts(done)),
                ),
                false,
            ),
            None => {}
        }
        self.desk.paint();
        self.again |= TEXT | LIST;
    }
    /// Back to what stood there before he took it, as long as it is still as it was written.
    fn back_part(&mut self, message: &str, i: usize) {
        let l = self.parts(message);
        let Some(p) = l.get(i).filter(|_| self.state(message, i) != "shut") else { return };
        if self.state(message, i) != "yes" {
            // refused by mistake
            self.mark_part(message, i, "");
            self.desk.paint();
            return;
        }
        if p.fresh {
            // the file goes the way every file goes, with a copy kept
            self.act_side("take-away", &["take-away".into(), p.file.clone()]);
            return;
        }
        let new = core::fresh_lines(p).join("\n");
        let turned = Part { old: new, new: p.old.clone(), ..p.clone() };
        let text = self.own_text(&p.file).ok().flatten().unwrap_or_default();
        match self.placed(&turned, &text) {
            Ok((t, r)) if !t.old.is_empty() => {
                if !self.w().files.contains_key(&p.file) {
                    self.load(&p.file, None);
                }
                let Some(f) = self.w().files.get(&p.file).filter(|f| f.writes()) else { return };
                let (was, end) = (f.doc.dirty(), pos(r.end - 1, f.doc.line(r.end - 1).len()));
                self.edit_in(&p.file, vec![Edit::new(pos(r.start, 0), end, core::fresh_lines(&t).join("\n"))]);
                if !was {
                    self.save(&p.file);
                }
                self.mark_part(message, i, "");
            }
            _ => self.say(self.t("You changed it since, so it is not brought back by itself. Ctrl Z in the file goes back step by step.", "غيّرته بعد ما انقبل، فما نرجّعه وحده. Ctrl Z في الملف يرجع خطوة خطوة."), true),
        }
        self.desk.paint();
    }
    fn shut_see(&mut self) {
        if self.wm().aide.see.take().is_some() {
            for k in (0..self.w().places.len()).rev() {
                self.let_go(k, SEE);
            }
        }
    }
    /// Shows one part between the lines it stands among, old and new.
    fn see_part(&mut self, message: &str, i: usize) {
        let l = self.parts(message);
        let Some(p) = l.get(i) else { return };
        let text = match self.own_text(&p.file) {
            Ok(t) => t.unwrap_or_default(),
            Err(e) => return self.say(e, true),
        };
        let taken = self.state(message, i) == "yes";
        let found = self.placed(p, &text);
        let known = found.is_ok() && !taken;
        let (a, b) = match found {
            Ok((p, r)) if !taken => {
                self.clash(message, i, "");
                let d = Doc::new(&text);
                let lines = d.lines();
                let new = core::fresh_lines(&p).into_iter().map(String::from);
                let after: Vec<String> =
                    lines[..r.start].iter().cloned().chain(new).chain(lines[r.end..].iter().cloned()).collect();
                (lines.join("\n"), after.join("\n"))
            }
            Err(k) if !taken => {
                self.clash(message, i, k);
                (p.old.clone(), p.new.clone())
            }
            // it is there already: shown by itself
            _ => (p.old.clone(), p.new.clone()),
        };
        let g = batriq_code::diff::rows(&a, &b, 4);
        let (mut text, mut sides) = self.compared(&g);
        if !known && !g.is_empty() {
            // nobody knows any more on which line it is, so no line is named
            text = text.split_once('\n').map_or(String::new(), |x| x.1.into());
            sides.remove(0);
            sides.iter_mut().for_each(|s| s.n = None);
        }
        let mut f = File::new(&p.file, &text, self.dark);
        f.only = Some((self.t(&format!("Suggested: {}", last(&p.file)), &format!("اقتراح: {}", last(&p.file))), sides));
        self.wm().files.insert(SEE.into(), f);
        self.wm().aide.see = Some((message.into(), i));
        self.open(SEE, None);
        // from its first change
        if let Some(f) = self.wm().files.get(SEE) {
            let first = f
                .only
                .as_ref()
                .and_then(|o| o.1.iter().position(|s| "+-".contains(s.sign) && s.sign != '\0'))
                .unwrap_or(0);
            let at = pos(first, 0);
            if let Some(f) = self.wm().files.get_mut(SEE) {
                f.doc.select(vec![Sel::at(at)]);
            }
            self.reveal(true);
        }
        self.desk.paint();
    }
    /// What stands over it: which part it is, why, and what he can do with it.
    pub(super) fn see_bar(&self) -> Option<(String, Vec<Press_>)> {
        let (m, i) = self.w().aide.see.clone()?;
        let l = self.parts(&m);
        let p = l.get(i)?;
        let n = i.to_string();
        let mut s = self.t(&format!("Part {} of {}", i + 1, l.len()), &format!("جزء {} من {}", i + 1, l.len()));
        if !p.way.is_empty() {
            s += &format!(" · {}", p.way);
        }
        if !p.why.is_empty() {
            s += &format!(": {}", p.why);
        }
        let mut a = vec![];
        let one = |k: &str| cmd(&["aide-part", k, &m, &n]);
        let state = self.state(&m, i);
        let clash = self.desk.ui().clash.get(&format!("{m}:{i}")).copied().unwrap_or("");
        match state.as_str() {
            "yes" => {
                s = self.t(&format!("{s} · Taken"), &format!("{s} · انقبل"));
                a.push(press(self.t("Bring back the old", "رجّع القديم"), "", one("back")));
            }
            "no" => {
                s = self.t(&format!("{s} · Refused"), &format!("{s} · انرفض"));
                a.push(press(self.t("Think again", "أعد النظر"), "", one("back")));
            }
            "shut" => {
                s = self.t(&format!("{s} · You forbade changing this file"), &format!("{s} · منعت تغيير هذا الملف"))
            }
            _ if !clash.is_empty() => {
                s = self.why_not(clash, &p.file);
                a.push(press(self.t("Suggest it again", "خلّه يقترح من جديد"), "", cmd(&["aide-again", &m])));
                a.push(press(self.t("Refuse", "ارفض"), "", one("no")));
                if there(&self.w().root, &p.file) {
                    a.push(press(self.t("Open the file", "افتح الملف"), "", cmd(&["open", &p.file])));
                }
            }
            _ => {
                a.push(Press_ { tone: "go".into(), ..press(self.t("Take", "اقبل"), "", one("yes")) });
                a.push(press(self.t("Refuse", "ارفض"), "", one("no")));
                a.push(press(self.t("Take and edit", "اقبله وعدّله"), "", one("edit")));
            }
        }
        if l.len() > 1 {
            a.push(press(
                self.t("Next", "التالي"),
                "",
                cmd(&["aide-part", "see", &m, &((i + 1) % l.len()).to_string()]),
            ));
        }
        Some((s, a))
    }

    // ---- the next words ----
    fn next_link(&self) -> Option<(String, bool)> {
        let p = self.desk.prefs.get(NEXT);
        let id = p.s("link").to_string();
        (!id.is_empty()).then(|| (id, p.b("open")))
    }
    /// What the bottom line says of it. Nothing while it is off.
    pub(super) fn next_state(&self) -> Option<Press_> {
        let (id, _) = self.next_link()?;
        let n = self.desk.engine().see(|r| r.link(&id).map(|l| l.label().to_string()))?;
        let bad = self.next.rests.is_some();
        let s = if bad {
            self.t(&format!("Completion: {n} does not answer"), &format!("الإكمال: {n} ما يرد"))
        } else {
            self.t(&format!("Completion: {n}"), &format!("إكمال: {n}"))
        };
        Some(Press_ { tone: if bad { "you" } else { "" }.into(), ..press(s, "pen", "aide-next") })
    }
    /// He wrote, moved or went away: what was asked is of no use any more.
    pub(super) fn drop_next(&mut self) {
        self.next.soon.stop();
        if let Some(s) = self.next.stop.take() {
            s.cancel();
        }
        if self.next.ghost.take().is_some() {
            self.again |= TEXT;
        }
    }
    /// A key that belongs to the words that wait: Tab takes them, Escape sends them away.
    pub(super) fn key_next(&mut self, name: &str, text: &str, plain: bool) -> bool {
        let Some((rel, mark, at, words)) = self.next.ghost.clone() else {
            return false;
        };
        let same = self.rel().as_ref() == Some(&rel)
            && self.file().is_some_and(|f| f.doc.text_mark() == mark && f.doc.main() == Sel::at(at));
        if !same || !plain {
            return false;
        }
        match name {
            "tab" => {
                self.next.ghost = None;
                let Some(f) = self.file() else { return false };
                f.lines = f.doc.len();
                f.doc.seal();
                f.doc.insert(&words);
                f.doc.seal();
                self.wrote();
                true
            }
            "escape" => {
                self.drop_next();
                true
            }
            _ => {
                // he writes the same words himself: they stay before him
                let Some(rest) =
                    words.strip_prefix(text).filter(|r| !r.is_empty() && !text.is_empty() && name.is_empty())
                else {
                    return false;
                };
                let rest = rest.to_string();
                let Some(f) = self.file() else { return false };
                f.lines = f.doc.len();
                f.doc.insert(text);
                let (mark, at) = (f.doc.text_mark(), f.doc.main().head);
                self.next.ghost = Some((rel, mark, at, rest));
                self.wrote();
                true
            }
        }
    }
    /// He wrote something. When he rests for a moment, the next words are asked for.
    pub(super) fn wait_next(&mut self) {
        self.drop_next();
        if self.next_link().is_none() || self.next.rests.is_some_and(|t| t > Instant::now()) {
            return;
        }
        self.next.rests = None;
        self.next.soon.start(slint::TimerMode::SingleShot, Duration::from_millis(350), || with(Bench::ask_next));
    }
    fn ask_next(&mut self) {
        let (Some((id, open)), Some(rel)) = (self.next_link(), self.rel()) else { return };
        let room = self.w().room.clone();
        let Some(f) = self.w().files.get(&rel).filter(|f| f.writes()) else { return };
        let (d, s) = (&f.doc, f.doc.main());
        if d.sels.len() != 1 || !s.empty() {
            return;
        }
        let (at, mark) = (s.head, d.text_mark());
        let some = |a: usize, b: usize| d.lines()[a..b].join("\n");
        let from = at.line.saturating_sub(80);
        let mut before = some(from, at.line);
        if from < at.line {
            before.push('\n');
        }
        before += &d.line(at.line)[..at.at];
        let after = format!(
            "{}\n{}",
            &d.line(at.line)[at.at..],
            some(at.line + 1, (at.line + 25).min(d.len()).max(at.line + 1))
        );
        if before.trim().is_empty() && after.trim().is_empty() {
            return;
        }
        let clip = |t: &str, end: bool| -> String {
            let n = t.chars().count();
            if end { t.chars().skip(n.saturating_sub(4000)).collect() } else { t.chars().take(1500).collect() }
        };
        let (before, after) = (clip(&before, true), clip(&after, false));
        let near: Vec<Shown> = if open {
            let shut = |r: &String| {
                !self
                    .desk
                    .engine()
                    .see(|e| e.may_show(&room, &[Shown { name: r.clone(), ..Shown::default() }]))
                    .0
                    .is_empty()
            };
            let l = self.others().into_iter().filter(|r| !shut(r)).take(3);
            l.filter_map(|r| {
                self.w().files.get(&r).map(|f| Shown {
                    text: clip(&f.doc.lines()[..f.doc.len().min(120)].join("\n"), false),
                    name: r,
                    ..Shown::default()
                })
            })
            .collect()
        } else {
            vec![]
        };
        let q = core::next_words(&rel, &before, &after, &near);
        let stop = CancellationToken::new();
        self.next.stop = Some(stop.clone());
        let (desk, engine) = (self.desk.clone(), self.desk.engine().clone());
        self.desk.run().spawn(async move {
            let r = engine.next_words(&room, &id, &rel, &q, stop.clone()).await;
            back(&desk, move |b| {
                if stop.is_cancelled() {
                    return;
                }
                b.next.stop = None;
                match r {
                    Ok(Some(t)) => {
                        let words = core::next_read(&t, &before, &after);
                        let same = b.w().room == room
                            && b.rel().as_ref() == Some(&rel)
                            && b.file().is_some_and(|f| f.doc.text_mark() == mark && f.doc.main() == Sel::at(at));
                        if same && !words.is_empty() {
                            b.next.ghost = Some((rel, mark, at, words));
                            b.again |= TEXT;
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        // said once at the bottom, and he writes on undisturbed
                        tracing::info!("the next words did not come: {e}");
                        b.next.rests = Some(Instant::now() + Duration::from_secs(60));
                        b.again |= FOOT;
                    }
                }
            });
        });
    }
    fn choose_next(&mut self) {
        let (now, open) = self.next_link().map_or((None, false), |(a, b)| (Some(a), b));
        let on = |k: bool, i: &str| if k { "ok".into() } else { slint::SharedString::from(i) };
        let mut l =
            vec![Leaf { icon: on(now.is_none(), "x"), ..leaf(self.t("Off", "مقفل"), cmd(&["aide-next-by", ""])) }];
        l.extend(self.who_rows(|id| cmd(&["aide-next-by", id])).into_iter().filter(|x| x.id.contains("link:")).map(
            |mut x| {
                let own = x.id.strip_prefix("aide-next-by\u{1f}link:").is_some_and(|i| Some(i) == now.as_deref());
                x.icon = on(own, "gear");
                x
            },
        ));
        let many = l.len() > 1;
        if now.is_some() {
            let s = if open {
                self.t("Only what is around the cursor is sent. Make it so", "أرسل اللي حول المؤشر وحده")
            } else {
                self.t("Send some of the other open files too", "أرسل معه من الملفات المفتوحة الثانية")
            };
            l.push(Leaf { icon: "file".into(), ..leaf(s, "aide-next-open") });
        }
        if !many {
            l.push(Leaf {
                icon: "plus".into(), ..leaf(self.t("Add a model first", "أضف نموذجاً أول"), "aide-models")
            });
        }
        let mut c = Chooser::few(self.t("The next words while you write", "الإكمال وأنت تكتب"), vec![]);
        c.note = self.t(
            "It needs a quick model that you added: one on this computer, or a service of yours. What is around the cursor is sent to it each time you rest. Tab takes what it writes.",
            "يحتاج نموذجاً سريعاً أضفته أنت: على جهازك، أو خدمة لك. كل ما وقفت لحظة ينرسل له اللي حول المؤشر. وTab ياخذ اللي يكتبه.",
        );
        c.shown = (0..l.len()).collect();
        c.all = l;
        self.choose(c);
    }

    // ---- the same code twice ----
    fn twins(&mut self) {
        let stop = Arc::new(AtomicBool::new(false));
        if let Some(s) = self.wm().aide.twins.replace(stop.clone()) {
            s.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        let mut c = Chooser::few(self.t("The same code in more than one place", "كود مكرر في أكثر من مكان"), vec![]);
        c.note = self.t("Looking through the project…", "أدوّر في المشروع…");
        self.choose(c);
        let open: HashMap<String, Vec<String>> =
            self.w().files.iter().filter(|f| f.1.writes()).map(|(r, f)| (r.clone(), f.doc.lines().to_vec())).collect();
        let (root, room, desk) = (self.w().root.clone(), self.w().room.clone(), self.desk.clone());
        self.desk.run().spawn_blocking(move || {
            let l = batriq_code::twins::find(&root, |r| open.get(r).cloned(), &stop);
            back(&desk, move |b| {
                if b.w().room != room || stop.load(std::sync::atomic::Ordering::Relaxed) || b.chooser.is_none() {
                    return;
                }
                let mut all = vec![];
                for t in &l {
                    for (i, p) in t.places.iter().enumerate() {
                        let o = &t.places[if i == 0 { 1 } else { 0 }];
                        let n = b.lines(t.lines);
                        let note = b.t(
                            &format!("{n}, as in {}:{}", last(&o.rel), o.from + 1),
                            &format!("{n}، مثل {}:{}", last(&o.rel), o.from + 1),
                        );
                        let id = cmd(&["aide-at", &p.rel, &p.from.to_string(), &p.to.to_string()]);
                        all.push(Leaf {
                            icon: "file".into(),
                            note: note.into(),
                            ..leaf(format!("{}:{}–{}", p.rel, p.from + 1, p.to + 1), id)
                        });
                    }
                }
                let none =
                    b.t("Nothing of six lines or more is there twice.", "ما فيه كود من ستة أسطر أو أكثر مكتوب مرتين.");
                let some = b.t(
                    "Found on this computer, and nobody was asked. Choose a place to see it chosen in its file.",
                    "لقيناه على جهازك بدون ما نسأل أحد. اختر مكاناً ينفتح محدداً في ملفه.",
                );
                let Some(c) = b.chooser.as_mut() else { return };
                c.note = if all.is_empty() { none } else { some };
                c.shown = (0..all.len()).collect();
                c.all = all;
                b.again |= FOOT;
            });
        });
    }
    fn quick_list(&mut self) {
        let l = self.lang();
        let mut all: Vec<Leaf> = QUICK
            .iter()
            .map(|(id, m, icon, en, ar)| Leaf {
                icon: (*icon).into(),
                note: mode_name(l, *m).0.into(),
                ..leaf(l.t(en, ar), cmd(&["aide-quick", id]))
            })
            .collect();
        let own =
            |n: String, i: &str, id: &str, note: String| Leaf { icon: i.into(), note: note.into(), ..leaf(n, id) };
        all.insert(1, own(self.t("Ask about it in my words", "اسأل عنه بكلامي"), "pen", "aide", String::new()));
        all.push(own(
            self.t("Turn it into another language", "حوّله إلى لغة ثانية"),
            "out",
            "aide-tongues",
            mode_name(l, Mode::Edit).0.into(),
        ));
        all.push(own(
            self.t("Find repeated code in the project", "دوّر على كود مكرر في المشروع"),
            "find",
            "aide-twins",
            self.t("On this computer, nobody is asked", "على جهازك، بدون سؤال أحد"),
        ));
        all.push(own(
            self.t("Another opinion on the last question", "رأي ثاني في آخر سؤال"),
            "people",
            "aide-other",
            String::new(),
        ));
        all.push(own(self.t("The next words while I write", "الإكمال وأنا أكتب"), "pen", "aide-next", String::new()));
        let about = match self.chosen() {
            Some((r, Some((a, b)), _)) if a == b => format!("{}:{a}", last(&r)),
            Some((r, Some((a, b)), _)) => format!("{}:{a}–{b}", last(&r)),
            Some((r, None, _)) => self.t(&format!("All of {}", last(&r)), &format!("{} كامل", last(&r))),
            None => String::new(),
        };
        let hint = self.t("What do you want with it?", "وش تبي منه؟");
        self.choose(Chooser { note: about, ..Chooser::new(What::Few, hint, all) });
    }
    /// The last question from here, to be asked of somebody else.
    fn last_ask(&self) -> Option<String> {
        self.desk.engine().see(|r| {
            r.get(&self.w().room)?
                .messages
                .iter()
                .rev()
                .find(|m| m.from == Some(Who::User) && m.code.is_some())
                .map(|m| m.id.clone())
        })
    }
    pub(super) fn act_aide(&mut self, k: &str, p: &[String]) -> bool {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        let n = |i: usize| at(i).parse::<usize>().unwrap_or(0);
        match k {
            "aide" => {
                self.chooser = None;
                self.again |= FOOT;
                self.open_aide();
            }
            "aide-send" => {
                let (m, by) = (self.w().aide.mode, self.w().aide.by.clone());
                if self.send(at(1), m, by) {
                    self.desk.typed(&self.draft(), "");
                    self.code(|c| c.set_aide_text("".into()));
                }
            }
            "aide-modes" => {
                let (l, now) = (self.lang(), self.w().aide.mode);
                let one = |m: &Mode| Leaf {
                    icon: if *m == now { "ok" } else { sign(*m) }.into(),
                    note: mode_name(l, *m).1.into(),
                    ..leaf(mode_name(l, *m).0, cmd(&["aide-mode", m.id()]))
                };
                let mut c = Chooser::new(
                    What::Few,
                    self.t("How do you want it?", "كيف تبيه؟"),
                    Mode::ALL.iter().map(one).collect(),
                );
                c.now = Mode::ALL.iter().position(|m| *m == now).unwrap_or(0);
                self.choose(c);
            }
            "aide-mode" => {
                self.wm().aide.mode = Mode::read(at(1)).unwrap_or_default();
                self.open_aide();
            }
            "aide-who" => {
                let mut all = vec![Leaf {
                    icon: "on".into(),
                    note: self.t("Whoever is free and does such work best", "المتفرغ اللي يجيد هذا أكثر").into(),
                    ..leaf(self.t("Automatic", "تلقائي"), cmd(&["aide-by", "auto"]))
                }];
                all.extend(self.who_rows(|id| cmd(&["aide-by", id])));
                all.push(Leaf {
                    icon: "people".into(),
                    ..leaf(self.t("All of them", "كلهم"), cmd(&["aide-by", "all"]))
                });
                let c = Chooser::new(What::Few, self.t("Who answers?", "مين يرد؟"), all);
                self.choose(c);
            }
            "aide-by" => {
                self.wm().aide.by = Self::by_of(at(1));
                self.open_aide();
            }
            "aide-bare" => self.wm().aide.bare = !self.w().aide.bare,
            "aide-all" => self.wm().aide.all = !self.w().aide.all,
            "aide-out-off" => self.wm().aide.out = None,
            "aide-out" => {
                let t = self.low_text();
                let l: Vec<&str> = t.trim_end().lines().collect();
                let t = l[l.len().saturating_sub(200)..].join("\n");
                if t.trim().is_empty() {
                    self.say(self.t("Nothing is written there yet.", "ما انكتب شيء هناك بعد."), false);
                    return true;
                }
                let (t, n) = batriq_core::secrets::hide(&t);
                self.wm().aide.out = Some((t, n));
                self.wm().aide.mode = Mode::Debug;
                if self.desk.kept().text(&self.draft()).trim().is_empty() {
                    let s = self
                        .t("What is the cause of this error, and how is it fixed?", "وش سبب هذا الخطأ، وكيف ينصلح؟");
                    self.desk.typed(&self.draft(), &s);
                }
                self.open_aide();
            }
            "aide-do" => self.quick_list(),
            "aide-quick" => {
                let l = self.lang();
                let Some(q) = QUICK.iter().find(|q| q.0 == at(1)) else { return true };
                let mut text = asked_words(q.0, l).to_string();
                if self.chosen().is_none() {
                    self.say(self.t("Open a file first.", "افتح ملفاً أول."), false);
                    return true;
                }
                if q.0 == "fix"
                    && let Some((rel, lines, all)) = self.chosen()
                {
                    // what the language's own tool says of these lines goes with it
                    let (a, b) = lines.unwrap_or((1, all));
                    for f in self.faults_of(&rel).iter().filter(|f| f.from.line < b && f.to.line + 1 >= a).take(8) {
                        text += &format!("\n{rel}:{}: {}", f.from.line + 1, f.text);
                    }
                }
                let by = if q.1 == Mode::Council { By::All } else { self.w().aide.by.clone() };
                self.wm().aide.bare = false;
                self.send(&text, q.1, by);
            }
            "aide-tongues" => {
                let all = TONGUES
                    .iter()
                    .map(|t| Leaf { icon: "file".into(), ..leaf(*t, cmd(&["aide-tongue", t])) })
                    .collect();
                let c = Chooser::new(What::Few, self.t("Into which language?", "إلى أي لغة؟"), all);
                self.choose(c);
            }
            "aide-tongue" => {
                let t = at(1);
                let s = self.t(
                    &format!("Turn this code into {t}, in a new file beside it with the right name. Leave the old file as it is, and say what has no equal in {t}."),
                    &format!("حوّل هذا الكود إلى {t} في ملف جديد بجنبه باسم مناسب. اترك الملف القديم كما هو، وقل لي وش اللي ما له مقابل في {t}."),
                );
                let by = self.w().aide.by.clone();
                self.wm().aide.bare = false;
                self.send(&s, Mode::Edit, by);
            }
            "aide-twins" => self.twins(),
            "aide-at" => {
                let (a, b) = (n(2), n(3));
                self.open(at(1), Some((pos(a, 0), pos(b, usize::MAX))));
            }
            "aide-other" => {
                let ask = if at(1).is_empty() { self.last_ask() } else { Some(at(1).into()) };
                let Some(ask) = ask else {
                    self.say(self.t("Ask something first.", "اسأل شيئاً أول."), false);
                    return true;
                };
                let mut all = self.who_rows(|id| cmd(&["aide-again", &ask, id]));
                all.push(Leaf {
                    icon: "people".into(),
                    ..leaf(self.t("All of them", "كلهم"), cmd(&["aide-again", &ask, "all"]))
                });
                let c = Chooser::new(What::Few, self.t("Whose opinion?", "رأي مين؟"), all);
                self.choose(c);
            }
            "aide-again" => {
                // of a question, or of the answer that came to it
                let room = self.w().room.clone();
                let id = at(1).to_string();
                let r = self.desk.engine().act(|r| {
                    let m = r.get(&room).and_then(|x| x.messages.iter().find(|m| m.id == id));
                    let ask = m.and_then(|m| m.ask.clone()).unwrap_or_else(|| id.clone());
                    let was = r
                        .get(&room)
                        .and_then(|x| x.messages.iter().find(|m| m.id == ask))
                        .and_then(|m| m.code.as_ref()?.via.clone());
                    let by = match at(2) {
                        // nobody named: whoever had it
                        "" => was.map_or_else(|| m_by(r, &room, &id), By::Link),
                        s => Self::by_of(s),
                    };
                    r.code_again(&room, &ask, by)
                });
                match r {
                    Ok(()) => self.open_aide(),
                    Err(e) => self.say(crate::pages::said(self.lang(), &e.to_string()), true),
                }
                self.desk.paint();
            }
            "aide-part" => {
                let (m, i) = (at(2).to_string(), n(3));
                match at(1) {
                    "see" => self.see_part(&m, i),
                    "yes" => self.take_part(&m, i, false),
                    "edit" => self.take_part(&m, i, true),
                    "no" => self.refuse_part(&m, i),
                    "back" => self.back_part(&m, i),
                    _ => {}
                }
            }
            "aide-rest" => self.take_rest(at(2), at(1) == "yes", at(3)),
            "aide-go" => {
                // a place he named: src/a.js:12
                let line = n(2).max(1) - 1;
                if there(&self.w().root, at(1)) {
                    self.open(at(1), Some((pos(line, 0), pos(line, 0))));
                } else {
                    self.say(self.t("This file is no longer there.", "هذا الملف ما عاد موجود."), true);
                }
            }
            "aide-next" => self.choose_next(),
            "aide-next-by" => {
                let id = at(1).strip_prefix("link:").unwrap_or("");
                let open = self.next_link().is_some_and(|x| x.1);
                self.drop_next();
                self.next.rests = None;
                self.desk.prefs.set(NEXT, json!({ "link": id, "open": open }));
                self.take();
            }
            "aide-next-open" => {
                if let Some((id, open)) = self.next_link() {
                    self.desk.prefs.set(NEXT, json!({ "link": id, "open": !open }));
                }
                self.take();
            }
            "aide-models" => self.desk.goto("team"),
            _ => return false,
        }
        self.again |= LIST | FOOT;
        true
    }
}
/// The member who wrote that answer.
fn m_by(r: &batriq_engine::Rooms, room: &str, id: &str) -> By {
    let m = r.get(room).and_then(|x| x.messages.iter().find(|m| m.id == id)).and_then(|m| m.from);
    m.filter(|w| IDS.contains(&w.id())).map_or(By::Auto, By::One)
}
