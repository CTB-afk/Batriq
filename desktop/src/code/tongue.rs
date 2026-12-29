//! What a tool of the language knows: what may come next, where a thing is written, and what is wrong. It runs only where he turned it on,
//! and ends by itself when nobody needs it.
use super::side::{Chooser, What, leaf, press, risk};
use super::*;
use batriq_code::lsp::{self, Changes, Kind, Offer, Server, Span};
use batriq_code::paint::Fault;
use batriq_ui::{Act as Press_, Leaf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Nobody asked it anything for so long: it ends, and begins again when he writes.
const REST: Duration = Duration::from_secs(300);
#[derive(Clone)]
pub enum Tool {
    Starts,
    On(Arc<Server>),
    Rests,
    Bad(String),
}
#[derive(Default)]
pub struct Tongues {
    /// The tools he turned on in this project.
    pub on: HashSet<String>,
    pub tools: HashMap<&'static str, Tool>,
    pub offers: Vec<Offer>,
    pub offer: usize,
    /// The answer that is waited for. Any other came too late.
    pub turn: u64,
    /// Since when no file of it is open.
    pub empty: HashMap<&'static str, Instant>,
}
impl Tongues {
    pub fn stop(&mut self) {
        for (_, t) in self.tools.drain() {
            if let Tool::On(s) = t {
                // the app ends, and with it all that it holds
                drop(s);
            }
        }
    }
    pub fn shut(&mut self) {
        self.offers.clear();
        self.offer = 0;
        self.turn += 1;
    }
    pub fn closed(&mut self, rel: &str) {
        for (k, t) in &self.tools {
            if let Tool::On(s) = t
                && s.knows(rel)
                && s.close(rel)
            {
                self.empty.insert(k, Instant::now());
            }
        }
    }
    pub fn saved(&self, rel: &str) {
        for t in self.tools.values() {
            if let Tool::On(s) = t {
                s.saved(rel);
            }
        }
    }
    fn server(&self, rel: &str) -> Option<Arc<Server>> {
        let (k, _) = lsp::server_for(tongue_of(rel).id)?;
        match self.tools.get(k.name) {
            Some(Tool::On(s)) if !s.gone() => Some(s.clone()),
            _ => None,
        }
    }
}
/// The names a file has, where no tool knows better: by how its lines begin.
fn names_in(doc: &Doc) -> Vec<(usize, usize, String)> {
    let r = batriq_core::re!(
        r"^(\s*)(?:(?:export|default|pub(?:\([a-z]+\))?|async|public|private|static|const|unsafe|abstract)\s+)*(?:function\*?|fn|class|def|struct|enum|trait|interface|type|impl|mod|component|global|func)\s+([^\s({:<=;]+)|^(#{1,6})\s+(.+)$|^\s*(?:export\s+)?const\s+([^\s=]+)\s*=\s*(?:async\s*)?(?:\(|function)"
    );
    let one = |(i, l): (usize, &String)| {
        let m = r.find(l)?;
        let g = |n: usize| m.group(n).and_then(|x| l.get(x));
        let deep = g(3).map_or_else(|| g(1).map_or(0, |s| s.chars().count() / 2), |h| h.len() - 1);
        Some((i, deep, g(2).or(g(4)).or(g(5))?.to_string()))
    };
    doc.lines().iter().enumerate().take(50_000).filter(|x| x.1.len() < 2000).filter_map(one).take(3000).collect()
}

impl Bench {
    /// The tool of the file he is in begins, if he turned it on.
    pub(super) fn wake_tongue(&mut self) {
        let Some(rel) = self.rel().filter(|r| self.w().files.get(r).is_some_and(File::writes)) else { return };
        let Some((kind, at)) = lsp::server_for(tongue_of(&rel).id) else { return };
        // such a tool builds the project to understand it, and that is running its code
        if self.shut() {
            return;
        }
        let w = self.wm();
        if !w.tongues.on.contains(kind.name)
            || matches!(w.tongues.tools.get(kind.name), Some(Tool::Starts | Tool::On(_) | Tool::Bad(_)))
        {
            return self.tell_tongue(&rel);
        }
        let Some(program) = at else {
            w.tongues.tools.insert(kind.name, Tool::Bad(String::new()));
            return;
        };
        self.start_tongue(kind, program);
    }
    fn start_tongue(&mut self, kind: &'static Kind, program: PathBuf) {
        let w = self.wm();
        w.tongues.tools.insert(kind.name, Tool::Starts);
        let (root, room, desk) = (w.root.clone(), w.room.clone(), self.desk.clone());
        let (d, r) = (desk.clone(), room.clone());
        let on = Arc::new(AtomicBool::new(false));
        let wake = move || {
            if !on.swap(true, Relaxed) {
                let (on, r) = (on.clone(), r.clone());
                back(&d, move |b| {
                    on.store(false, Relaxed);
                    if b.w().room == r {
                        b.again |= TEXT | LOW | FOOT;
                    }
                });
            }
        };
        self.desk.run().spawn(async move {
            let s = Server::start(kind, &program, &root, wake).await;
            back(&desk, move |b| {
                let Some(w) = b.works.iter_mut().find(|w| w.room == room) else { return };
                if !w.tongues.on.contains(kind.name) {
                    return;
                }
                w.tongues.empty.remove(kind.name);
                w.tongues.tools.insert(kind.name, s.map_or_else(Tool::Bad, Tool::On));
                for f in w.files.iter_mut().filter(|f| kind.speaks.contains(&tongue_of(f.0).id)) {
                    f.1.told = usize::MAX;
                }
                b.again |= FOOT | TEXT;
                b.show_tongue();
            });
        });
        self.again |= FOOT;
    }
    /// It is told what is written now, before it is asked about it.
    fn tell_tongue(&mut self, rel: &str) {
        let w = self.wm();
        let Some(s) = w.tongues.server(rel) else { return };
        let Some(f) = w.files.get_mut(rel).filter(|f| f.writes()) else { return };
        if f.told != f.doc.text_mark() || !s.knows(rel) {
            f.told = f.doc.text_mark();
            w.tongues.empty.remove(s.kind.name);
            s.show(rel, tongue_of(rel).id, f.doc.text().replace("\r\n", "\n"));
        }
    }
    pub(super) fn show_tongue(&mut self) {
        let w = self.w();
        let l: Vec<String> = w
            .files
            .iter()
            .filter(|f| f.1.writes() && f.1.edited.elapsed() > Duration::from_millis(250))
            .map(|f| f.0.clone())
            .collect();
        for r in l {
            // one that rests begins again with his next word
            let slept = lsp::server_for(tongue_of(&r).id)
                .is_some_and(|k| matches!(self.w().tongues.tools.get(k.0.name), Some(Tool::Rests)));
            if slept {
                if self.w().files.get(&r).is_some_and(|f| f.told != f.doc.text_mark())
                    && self.rel().as_ref() == Some(&r)
                {
                    self.wake_tongue();
                }
            } else {
                self.tell_tongue(&r);
            }
        }
    }
    /// The tools nobody needs end, whatever page he is on.
    pub(super) fn rest(&mut self, seen: bool) {
        let run = self.desk.run().clone();
        for w in &mut self.works {
            let t = &mut w.tongues;
            for (k, x) in &mut t.tools {
                let Tool::On(s) = x else { continue };
                if s.gone() {
                    *x = Tool::Bad(self.desk.t("it ended by itself", "وقف من نفسه"));
                    self.again |= FOOT | TEXT;
                    continue;
                }
                let alone = t.empty.get(k).is_some_and(|i| i.elapsed() > Duration::from_secs(20));
                if alone || s.idle() > if seen { REST } else { REST / 2 } {
                    let s = s.clone();
                    run.spawn(async move { s.stop().await });
                    *x = Tool::Rests;
                    self.again |= FOOT | TEXT | LOW;
                }
            }
        }
    }
    pub(super) fn faults_of(&self, rel: &str) -> Vec<Fault> {
        let w = self.w();
        let Some(f) = w.files.get(rel).filter(|f| f.writes()) else { return vec![] };
        w.tongues.server(rel).map_or(vec![], |s| s.faults(rel).iter().map(|t| t.fault(&f.doc)).collect())
    }
    pub(super) fn fault_rows(&self) -> Vec<Leaf> {
        let mut out = vec![];
        for t in self.w().tongues.tools.values() {
            let Tool::On(s) = t else { continue };
            for (rel, l) in s.all_faults() {
                for x in l.iter().take(300) {
                    let (icon, tone) = match x.weight {
                        1 => ("bad", "bad"),
                        2 => ("warn", "you"),
                        _ => ("dot", ""),
                    };
                    let first = x.text.lines().next().unwrap_or("");
                    out.push((
                        x.weight,
                        Leaf {
                            icon: icon.into(),
                            tone: tone.into(),
                            note: format!("{}:{}", last(&rel), x.at.0.0 + 1).into(),
                            ..leaf(first, spot_cmd(&rel, x.at))
                        },
                    ));
                }
            }
        }
        out.sort_by_key(|x| x.0);
        out.into_iter().map(|x| x.1).take(1000).collect()
    }

    // ---- what may come next ----
    pub(super) fn ask_offers(&mut self, asked: bool) {
        let Some(rel) = self.rel() else { return };
        self.tell_tongue(&rel);
        let w = self.wm();
        w.tongues.turn += 1;
        let turn = w.tongues.turn;
        let server = w.tongues.server(&rel).filter(|s| s.can("completionProvider"));
        let Some(f) = w.files.get(&rel).filter(|f| f.writes() && f.doc.sels.len() == 1) else { return };
        let head = f.doc.main().head;
        let begun = &f.doc.line(head.line)[f.doc.word(head).start..head.at];
        let Some(s) = server else {
            // where people write to people, words are not put in their mouth
            w.tongues.offers = if asked || !batriq_code::look::prose(&rel) { lsp::near(&f.doc, head) } else { vec![] };
            w.tongues.offer = 0;
            self.again |= TEXT;
            return;
        };
        if begun.is_empty()
            && !asked
            && !f.doc.line(head.line)[..head.at].ends_with(['.', ':', '>', '"', '\'', '/', '<'])
        {
            return w.tongues.shut();
        }
        let (p, room, desk) = (f.doc.wide(head), w.room.clone(), self.desk.clone());
        self.desk.run().spawn(async move {
            let l = s.complete(&rel, p).await.unwrap_or_default();
            back(&desk, move |b| {
                if b.w().room != room || b.w().tongues.turn != turn || b.rel().as_ref() != Some(&rel) {
                    return;
                }
                let Some(f) = b.file() else { return };
                let head = f.doc.main().head;
                let begun = f.doc.line(head.line)[f.doc.word(head).start..head.at].to_lowercase();
                let mut l: Vec<Offer> = l.into_iter().filter(|o| o.filter.to_lowercase().contains(&begun)).collect();
                l.sort_by_key(|o| !o.filter.to_lowercase().starts_with(&begun));
                l.truncate(100);
                if l.is_empty() && asked {
                    b.say(b.t("Nothing to offer here.", "ما فيه اقتراح هنا."), false);
                }
                let t = &mut b.wm().tongues;
                (t.offers, t.offer) = (l, 0);
                b.again |= TEXT;
            });
        });
    }
    pub(super) fn key_offer(&mut self, name: &str) -> bool {
        let t = &mut self.wm().tongues;
        let n = t.offers.len();
        if n == 0 {
            return false;
        }
        match name {
            "down" => t.offer = (t.offer + 1) % n,
            "up" => t.offer = (t.offer + n - 1) % n,
            "enter" | "tab" => {
                let i = t.offer;
                self.take_offer(i);
            }
            _ => return false,
        }
        self.again |= TEXT;
        true
    }
    fn take_offer(&mut self, i: usize) {
        let Some(o) = self.w().tongues.offers.get(i).cloned() else { return };
        self.wm().tongues.shut();
        let Some(f) = self.file().filter(|f| f.writes()) else { return };
        let d = &mut f.doc;
        f.lines = d.len();
        let head = d.main().head;
        let w = d.word(head);
        let (mut a, mut b) = (pos(head.line, w.start), head);
        if let Some(s) = o.at {
            let (x, y) = lsp::own(d, s);
            // he wrote on since it answered
            (a, b) = (x, if y.line == head.line { y.max(head) } else { y });
        }
        let more: Vec<Edit> = lsp::edits(d, &o.more).into_iter().filter(|e| e.to <= a).collect();
        d.seal();
        d.select(vec![Sel::span(a, b)]);
        d.paste(&o.text);
        if !more.is_empty() {
            d.apply(more);
        }
        d.seal();
        self.wrote();
        self.take();
    }

    // ---- where, and what ----
    fn no_tongue(&mut self) {
        let Some(rel) = self.rel() else { return };
        let Some((k, at)) = lsp::server_for(tongue_of(&rel).id) else {
            return self.say(
                self.t("No tool is known for this kind of file.", "ما فيه أداة معروفة لهذا النوع من الملفات."),
                true,
            );
        };
        if at.is_none() {
            return self.missing(
                self.t(
                    &format!("This needs {}, which is not on this computer.", k.name),
                    &format!("هذا يحتاج {}، وهو غير موجود على الجهاز.", k.name),
                ),
                k.get,
            );
        }
        let note = self.t(
            &format!("{} knows this language: it completes, finds and renames. It reads the whole project, and may run its build files. It ends by itself when you do not use it.", k.name),
            &format!("{} يفهم هذه اللغة: يكمّل ويلقى الأصل ويغيّر الأسماء. يقرأ المشروع كله، وقد يشغّل ملفات بنائه. ويتوقف لحاله إذا ما استخدمته.", k.name),
        );
        let on = self.w().tongues.on.contains(k.name);
        let note = match self.w().tongues.tools.get(k.name) {
            Some(Tool::Bad(why)) if on && !why.is_empty() => format!(
                "{note}\n{}",
                self.t(&format!("The last time it did not go on: {why}"), &format!("آخر مرة ما كمّل: {why}"))
            ),
            _ => note,
        };
        let mut l = vec![];
        if on {
            l.push((self.t("Start it again", "شغّله من جديد"), "play", cmd(&["tongue-on", k.name])));
            l.push((
                self.t("Turn it off in this project", "أوقفه في هذا المشروع"),
                "stop",
                cmd(&["tongue-off", k.name]),
            ));
        } else {
            l.push((
                self.t(&format!("Turn {} on in this project", k.name), &format!("فعّل {} في هذا المشروع", k.name)),
                "play",
                cmd(&["tongue-on", k.name]),
            ));
        }
        l.push((self.t("Not now", "مو الحين"), "back", "choose-shut".into()));
        self.choose(Chooser { note, ..Chooser::few(k.name.into(), l) });
    }
    /// Asks the tool, and does something with its answer. Without a tool it says how to get one.
    fn ask_tongue<T: Send + 'static, F>(
        &mut self,
        ask: impl FnOnce(Arc<Server>, String, (usize, usize)) -> F,
        then: impl FnOnce(&mut Bench, T) + Send + 'static,
    ) -> bool
    where
        F: Future<Output = Result<T, String>> + Send + 'static,
    {
        let Some(rel) = self.rel() else { return true };
        let Some(s) = self.w().tongues.server(&rel) else { return false };
        self.tell_tongue(&rel);
        let Some(f) = self.w().files.get(&rel).filter(|f| f.writes()) else { return true };
        let (p, room, desk) = (f.doc.wide(f.doc.main().head), self.w().room.clone(), self.desk.clone());
        let a = ask(s, rel, p);
        self.desk.run().spawn(async move {
            let r = a.await;
            back(&desk, move |b| {
                if b.w().room != room {
                    return;
                }
                match r {
                    Ok(x) => then(b, x),
                    Err(e) => {
                        b.say(b.t(&format!("The language's tool said no: {e}"), &format!("أداة اللغة رفضت: {e}")), true)
                    }
                }
            });
        });
        true
    }
    pub(super) fn definition(&mut self) {
        if !self.ask_tongue(|s, r, p| async move { s.definition(&r, p).await }, Bench::go_places) {
            // the word itself is still found, wherever it is
            self.seek_word();
        }
    }
    /// Without a tool of the language: every line with this word.
    fn seek_word(&mut self) {
        let Some(f) = self.file().filter(|f| f.reads()) else { return };
        let h = f.doc.main().head;
        let w = f.doc.line(h.line)[f.doc.word(h)].to_string();
        if w.trim().is_empty() {
            return;
        }
        self.finding.ask.word = true;
        self.finding.ask.pattern = false;
        self.wm().beside.look = w;
        self.act_side("look-again-all", &[]);
        self.say(
            self.t(
                "The language's tool is off, so every line with this word is listed.",
                "أداة اللغة موقفة، فعرضت كل سطر فيه هذه الكلمة.",
            ),
            false,
        );
    }
    fn go_places(&mut self, l: Vec<lsp::Place>) {
        match l.as_slice() {
            [] => self.say(self.t("It found none.", "ما لقى شيئاً."), false),
            [one] => self.go_span(&one.rel, one.at),
            _ => {
                let root = self.w().root.clone();
                let mut read: HashMap<String, Vec<String>> = HashMap::new();
                let all = l
                    .iter()
                    .take(500)
                    .map(|p| {
                        let lines = read.entry(p.rel.clone()).or_insert_with(|| {
                            match self.w().files.get(&p.rel).filter(|f| f.writes()) {
                                Some(f) => f.doc.lines().to_vec(),
                                None => files::read(&root, &p.rel)
                                    .map(|t| t.0.lines().map(String::from).collect())
                                    .unwrap_or_default(),
                            }
                        });
                        let text = lines.get(p.at.0.0).map_or("", |s| s.trim()).chars().take(100).collect::<String>();
                        Leaf {
                            icon: "file".into(),
                            note: format!("{}:{}", p.rel, p.at.0.0 + 1).into(),
                            ..leaf(text, spot_cmd(&p.rel, p.at))
                        }
                    })
                    .collect();
                let n = l.len();
                let hint = self.t(&format!("{n} places"), &format!("{n} مواضع"));
                self.choose(Chooser::new(What::Place, hint, all));
            }
        }
    }
    fn go_span(&mut self, rel: &str, s: Span) {
        self.open(rel, None);
        if let Some(f) = self.file().filter(|f| f.reads()) {
            let (a, b) = lsp::own(&f.doc, s);
            f.doc.folds.retain(|r| !(r.start < a.line && r.end > a.line));
            f.doc.select(vec![Sel::span(a, b)]);
        }
        self.reveal(true);
    }
    pub(super) fn rename(&mut self, to: &str) {
        let to = to.to_string();
        if to.is_empty() {
            return;
        }
        let name = to.clone();
        self.ask_tongue(
            move |s, r, p| async move { s.rename(&r, p, &to).await },
            move |b, l: Changes| {
                let n: usize = l.iter().map(|f| f.1.len()).sum();
                if n == 0 {
                    return b.say(b.t("Nothing of this name was found.", "ما لقى شيئاً بهذا الاسم."), false);
                }
                let names =
                    l.iter().map(|f| format!("{} ({})", f.0, f.1.len())).take(12).collect::<Vec<_>>().join("\n");
                let title = b
                    .t(&format!("Rename to “{name}” in {n} places?"), &format!("أغيّر الاسم إلى «{name}» في {n} مواضع؟"));
                let yes = b.t("Rename", "غيّره");
                b.sure(title, names, yes, false, move |b| b.put_changes(l));
            },
        );
    }
    /// In the files that are open it is written on their page. Of the others a copy is kept first.
    fn put_changes(&mut self, l: Changes) {
        let root = self.w().root.clone();
        let (mut undo, mut bad) = (vec![], vec![]);
        for (rel, e) in l {
            if let Some(f) = self.wm().files.get_mut(&rel).filter(|f| f.writes()) {
                f.lines = f.doc.len();
                let e = lsp::edits(&f.doc, &e);
                f.doc.seal();
                f.doc.apply(e);
                f.doc.seal();
                if let Some(l) = f.doc.touched() {
                    f.colours.forget(l);
                }
                continue;
            }
            let r = files::read(&root, &rel).map_err(|e| e.to_string()).and_then(|(t, s)| {
                let mut d = Doc::new(&t);
                d.apply(lsp::edits(&d, &e));
                let at = self.copy_first(&rel).map_err(|e| e.to_string())?;
                files::write(&root, &rel, &d.text(), Some(s)).map_err(|e| e.to_string())?;
                Ok(at)
            });
            match r {
                Ok(at) => undo.push((rel, at)),
                Err(_) => bad.push(rel),
            }
        }
        if !undo.is_empty() {
            self.wm().beside.undo = undo;
        }
        self.wm().loose = true;
        self.again = ALL;
        if bad.is_empty() {
            self.say(
                self.t(
                    "Renamed. The files that are open are not saved yet.",
                    "تغيّر الاسم. الملفات المفتوحة ما انحفظت بعد.",
                ),
                false,
            );
        } else {
            let l = bad.join("، ");
            self.say(self.t(&format!("These were left as they are: {l}"), &format!("هذه بقيت كما هي: {l}")), true);
        }
    }
    fn format_now(&mut self) {
        let Some(rel) = self.rel() else { return };
        let Some(f) = self.w().files.get(&rel).filter(|f| f.writes()) else { return };
        let (indent, mark) = (f.doc.indent.clone(), f.doc.text_mark());
        if self.w().tongues.server(&rel).is_some_and(|s| !s.can("documentFormattingProvider")) {
            return self.say(self.t("This tool does not tidy files.", "هذه الأداة ما ترتّب الملفات."), true);
        }
        let ok = self.ask_tongue(
            move |s, r, _| async move { s.format(&r, &indent).await },
            move |b, l| {
                let Some(f) = b.wm().files.get_mut(&rel) else { return };
                if f.doc.text_mark() != mark {
                    return b.say(
                        b.t("You wrote meanwhile, so nothing was tidied.", "كتبت في الأثناء، فما رتّبت شيئاً."),
                        false,
                    );
                }
                let e = lsp::edits(&f.doc, &l);
                f.lines = f.doc.len();
                let n = e.len();
                f.doc.seal();
                f.doc.apply(e);
                f.doc.one_cursor();
                f.doc.seal();
                b.wrote();
                b.say(
                    if n == 0 {
                        b.t("It is tidy already.", "مرتّب من قبل.")
                    } else {
                        b.t("Tidied. Ctrl Z brings it back.", "ترتّب. Ctrl Z يرجعه.")
                    },
                    false,
                );
            },
        );
        if !ok {
            self.no_tongue();
        }
    }
    fn symbols(&mut self) {
        let Some(rel) = self.rel() else { return };
        let hint = self.t("A name in this file", "اسم في هذا الملف");
        let h = hint.clone();
        let pad = |n: usize| "   ".repeat(n.min(8));
        let r = rel.clone();
        let knows = self.w().tongues.server(&rel).is_some_and(|s| s.can("documentSymbolProvider"));
        let done = knows
            && self.ask_tongue(
                move |s, r, _| async move { s.symbols(&r).await },
                move |b, l| {
                    let all = l
                        .iter()
                        .map(|x| Leaf {
                            icon: "dot".into(),
                            note: x.kind.into(),
                            ..leaf(format!("{}{}", pad(x.deep), x.name), spot_cmd(&r, x.at))
                        })
                        .collect();
                    b.choose(Chooser::new(What::Symbol, h, all));
                },
            );
        if done {
            return;
        }
        let Some(f) = self.file().filter(|f| f.reads()) else { return };
        let all: Vec<Leaf> = names_in(&f.doc)
            .into_iter()
            .map(|(i, d, n)| Leaf {
                icon: "dot".into(),
                note: (i + 1).to_string().into(),
                ..leaf(format!("{}{n}", pad(d)), cmd(&["go-line", &i.to_string()]))
            })
            .collect();
        let note = if all.is_empty() {
            self.t("No names were found in this file.", "ما لقيت أسماء في هذا الملف.")
        } else {
            String::new()
        };
        self.choose(Chooser { note, ..Chooser::new(What::Symbol, hint, all) });
    }

    // ---- the mouse over a word ----
    pub(super) fn over(&mut self, at: i32, x: f32, y: f32) {
        if !(0..=1).contains(&at) || at as usize != self.w().now {
            return self.code(|c| c.set_tip("".into()));
        }
        let v = self.view(at as usize);
        let Some(rel) = self.rel() else { return };
        let w = &self.works[self.now];
        let Some(f) = w.files.get(&rel).filter(|f| f.writes()) else { return };
        let p = self.painter.hit(&f.doc, x, y, &v, false);
        let side = Painter::gutter(&f.doc, &v, false);
        let r = f.doc.word(p);
        let (a, b) = (pos(p.line, r.start), pos(p.line, r.end));
        let (from, to) = (self.painter.spot(&f.doc, a, &v, false), self.painter.spot(&f.doc, b, &v, false));
        let (left, right) = (from.x.min(to.x) + side - v.left, from.x.max(to.x) + side - v.left);
        let on =
            !r.is_empty() && x >= left - 2.0 && x <= right + 2.0 && y >= from.y - v.top && y <= from.y - v.top + from.h;
        if !on {
            return;
        }
        let place = (left, from.y - v.top);
        let word = f.doc.line(p.line)[r].to_string();
        if word.trim().is_empty() {
            return;
        }
        let wide = f.doc.wide(p);
        let faults: Vec<String> = self
            .faults_of(&rel)
            .into_iter()
            .filter(|x| x.from <= p && x.to >= a)
            .map(|x| if x.by.is_empty() { x.text } else { format!("{} ({})", x.text, x.by) })
            .collect();
        let tip = move |b: &mut Bench, t: String| {
            b.code(|c| {
                c.set_tip_x(place.0);
                c.set_tip_y(place.1);
                c.set_tip(t.as_str().into());
            })
        };
        let (desk, room) = (self.desk.clone(), self.w().room.clone());
        // while a run stands still, a word is what it holds now
        if self.stands(&rel).is_some()
            && let Some(s) = self.w().beside.run.clone()
        {
            let frame = s.now().frames.get(self.w().beside.frame).map(|f| f.id);
            self.desk.run().spawn(async move {
                if let Ok(v) = s.value(&word, frame).await {
                    back(&desk, move |b| tip(b, format!("{word} = {}", v.chars().take(600).collect::<String>())));
                }
            });
            return;
        }
        if !faults.is_empty() {
            return tip(self, faults.join("\n"));
        }
        let Some(s) = self.w().tongues.server(&rel).filter(|s| s.can("hoverProvider")) else { return };
        self.desk.run().spawn(async move {
            if let Ok(Some(t)) = s.hover(&rel, wide).await {
                back(&desk, move |b| {
                    if b.w().room == room && b.rel().as_ref() == Some(&rel) {
                        tip(b, t.chars().take(1500).collect());
                    }
                });
            }
        });
    }

    // ---- menus ----
    pub(super) fn asked(&mut self, at: i32, x: f32, y: f32) {
        if at == 8 {
            let ask = press(self.t("Ask the assistant about it", "اسأل المساعد عنه"), "talk", "aide-out");
            let mut l = vec![ask, press(self.t("Copy", "انسخ"), "paste", "low-copy")];
            if self.w().low.part == 0 {
                l.push(press(self.t("Paste", "الصق"), "paste", "low-paste"));
            }
            l.push(press(self.t("Clear it", "امسح المعروض"), "wipe", "low-clear"));
            self.here = l;
            return self.show_here();
        }
        self.go_place(at as usize);
        let v = self.view(at as usize);
        let w = &mut self.works[self.now];
        let rel = w.places[at as usize].file().cloned().unwrap_or_default();
        let mut writes = false;
        if let Some(f) = w.files.get_mut(&rel).filter(|f| f.reads()) {
            writes = f.writes();
            let p = self.painter.hit(&f.doc, x, y, &v, false);
            // what is chosen stays, when he presses in it
            if !f.doc.sels.iter().any(|s| !s.empty() && s.from() <= p && s.to() >= p) {
                f.doc.select(vec![Sel::at(p)]);
            }
        }
        let mut l = vec![];
        if writes {
            l.push(press(self.t("Ask the assistant…", "اسأل المساعد…"), "talk", "aide-do"));
            l.push(press(self.t("Where it is written", "وين مكتوب أصله"), "out", "definition"));
            l.push(press(self.t("Where it is used", "وين مستخدم"), "list", "uses"));
            l.push(press(self.t("Rename it everywhere", "غيّر اسمه في كل مكان"), "pen", "rename"));
            l.push(press(self.t("Tidy up the file", "رتّب الملف"), "ok", "format"));
            l.push(press(self.t("Stop a run here, or not", "توقف التشغيل هنا أو لا"), "dot", "stop-at"));
            l.push(press(self.t("Cut", "قص"), "x", "cut"));
        }
        l.push(press(self.t("Copy", "انسخ"), "paste", "copy"));
        if writes {
            l.push(press(self.t("Paste", "الصق"), "paste", "paste"));
        }
        self.here = l;
        self.show_here();
        self.again |= TEXT | FOOT;
    }
    fn show_here(&self) {
        let l: Vec<Press_> = self.here.clone();
        self.code(|c| c.set_here(super::side::of(l)));
    }
    pub(super) fn menu_of_tab(&mut self, k: usize, rel: &str) {
        let n = k.to_string();
        let own = self.w().files.get(rel).is_none_or(|f| f.only.is_none());
        let mut l = vec![
            press(self.t("Close", "اقفله"), "x", cmd(&["close-tab", &n, rel])),
            press(self.t("Close the others", "اقفل الباقي"), "x", cmd(&["close-others", &n, rel])),
        ];
        if own {
            l.push(press(
                self.t("Compare with the last commit", "قارنه بآخر حفظ في Git"),
                "eye",
                cmd(&["compare", rel]),
            ));
            l.push(press(self.t("Open it in another editor", "افتحه في محرر ثاني"), "out", cmd(&["outside", rel])));
            l.push(press(self.t("Copy its path", "انسخ مساره"), "paste", cmd(&["copy-path", rel])));
            l.push(press(self.t("Show it in its folder", "أظهره في مجلده"), "folder", cmd(&["reveal", rel])));
            l.push(risk(self.t("Take it away", "احذفه"), "x", cmd(&["take-away", rel])));
        }
        self.here = l;
        self.show_here();
    }
    /// The tool of the file he is in, as the bottom line says it: its name, how it is, and the press.
    pub(super) fn tongue_state(&self, rel: &str) -> Press_ {
        let t = tongue_of(rel);
        let Some((k, at)) = lsp::server_for(t.id) else { return press(t.name, "", "") };
        let on = self.w().tongues.on.contains(k.name);
        let (note, tone) = match self.w().tongues.tools.get(k.name).filter(|_| on) {
            Some(Tool::Starts) => (self.t("begins…", "يبدأ…"), "on"),
            Some(Tool::On(s)) => (s.busy().map_or(self.t("on", "يعمل"), |b| b.chars().take(40).collect()), "on"),
            Some(Tool::Rests) => (self.t("rests", "مرتاح"), ""),
            Some(Tool::Bad(_)) => (self.t("did not begin", "ما بدأ"), "bad"),
            None if at.is_none() => (self.t("tool not here", "أداته غير موجودة"), ""),
            None => (self.t("tool off", "أداته موقفة"), ""),
        };
        Press_ { tone: tone.into(), ..press(format!("{} · {note}", t.name), "", "tongue") }
    }
    pub(super) fn act_tongue(&mut self, k: &str, p: &[String]) -> bool {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        let n = |i: usize| at(i).parse::<usize>().unwrap_or(0);
        match k {
            "tongue" => self.no_tongue(),
            "tongue-on" => {
                self.chooser = None;
                let w = self.wm();
                w.tongues.on.insert(at(1).into());
                w.tongues.tools.retain(|k, _| *k != at(1));
                w.loose = true;
                self.wake_tongue();
                self.again |= FOOT;
                self.take();
            }
            "tongue-off" => {
                self.chooser = None;
                let run = self.desk.run().clone();
                let w = self.wm();
                w.tongues.on.remove(at(1));
                w.tongues.tools.retain(|k, t| {
                    if *k != at(1) {
                        return true;
                    }
                    if let Tool::On(s) = t {
                        let s = s.clone();
                        run.spawn(async move { s.stop().await });
                    }
                    false
                });
                w.loose = true;
                self.again |= FOOT | TEXT | LOW;
                self.take();
            }
            "offer" => self.take_offer(n(1)),
            "definition" => self.definition(),
            "uses" => {
                if !self.ask_tongue(|s, r, p| async move { s.references(&r, p).await }, Bench::go_places) {
                    self.seek_word();
                }
            }
            "rename" => {
                let Some(rel) = self.rel() else { return true };
                match self.w().tongues.server(&rel) {
                    Some(s) if s.can("renameProvider") => {
                        let Some(f) = self.file().filter(|f| f.writes()) else { return true };
                        let h = f.doc.main().head;
                        let text = f.doc.line(h.line)[f.doc.word(h)].to_string();
                        let hint = self.t("Its new name", "اسمه الجديد");
                        self.choose(Chooser { text, ..Chooser::new(What::Name, hint, vec![]) });
                    }
                    Some(_) => self.say(self.t("This tool does not rename.", "هذه الأداة ما تغيّر الأسماء."), true),
                    None => self.no_tongue(),
                }
            }
            "format" => self.format_now(),
            "symbol" => self.symbols(),
            "go-span" => {
                self.go_span(at(1), ((n(2), n(3)), (n(4), n(5))));
            }
            "go-line" => {
                if let Some(r) = self.rel() {
                    self.open_at(&r, n(1), 0);
                }
            }
            _ => return false,
        }
        true
    }
}
fn spot_cmd(rel: &str, s: Span) -> String {
    let n = [s.0.0, s.0.1, s.1.0, s.1.1].map(|n| n.to_string());
    cmd(&["go-span", rel, &n[0], &n[1], &n[2], &n[3]])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_names_of_a_file_without_a_tool() {
        let l = |t: &str| names_in(&Doc::new(t)).into_iter().map(|x| (x.0, x.2)).collect::<Vec<_>>();
        let s =
            "export async function send(a) {\n}\nclass Page {\n  x() {}\n}\nconst sum = (a, b) => a + b;\nconst n = 4;";
        assert_eq!(l(s), [(0, "send".into()), (2, "Page".into()), (5, "sum".into())]);
        assert_eq!(
            l("pub(crate) fn a<T>() {}\nimpl Page {\n    pub async fn b() {}"),
            [(0, "a".into()), (1, "Page".into()), (2, "b".into())]
        );
        assert_eq!(l("# العنوان\nنص\n## ثاني"), [(0, "العنوان".into()), (2, "ثاني".into())]);
        assert_eq!(l("def حساب(x):\n  return x"), [(0, "حساب".into())]);
    }
}
