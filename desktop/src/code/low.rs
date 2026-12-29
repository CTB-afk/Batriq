//! Under the code: the terminal, and what programs said.
use super::side::{Chooser, What, leaf, press};
use super::*;
use batriq_code::look::Part;
use batriq_code::term::{self, Palette, Shell, Terminal};
use batriq_system::run;
use batriq_system::suites::suites_of;
use batriq_ui::{Act as Press_, Leaf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use tokio::io::AsyncReadExt;
use tokio_util::sync::CancellationToken;

/// What of a long output is kept: the end of it.
const MOST: usize = 600_000;
pub struct Term {
    pub t: Terminal,
    since: Instant,
}
/// What one program said.
#[derive(Default)]
pub struct Out {
    pub key: String,
    text: String,
    pub stop: Option<CancellationToken>,
    top: f32,
    /// He looks at its end, and stays there.
    end: bool,
    fresh: bool,
}
/// What is drawn there now, so that a point of it is known.
pub struct Screen {
    pub doc: Doc,
    pub colours: Colours,
    pub sides: Vec<Side>,
    /// Of the terminal: where its cursor stands.
    pub cursor: Option<Pos>,
    /// Of the terminal: rows that go on in the next one.
    pub on: Vec<bool>,
}
#[derive(Default)]
pub struct Low {
    /// The terminal, the problems, or the output.
    pub part: usize,
    pub terms: Vec<Term>,
    pub term: usize,
    pub outs: Vec<Out>,
    pub out: usize,
    pub width: f32,
    pub height: f32,
    pub screen: Option<Screen>,
    /// The values he asked a run for.
    pub asked: String,
    /// A command that waits for the terminal to be ready.
    pub waits: String,
}
impl Low {
    pub fn end(&mut self) {
        self.terms.clear();
        self.outs.iter().filter_map(|o| o.stop.as_ref()).for_each(CancellationToken::cancel);
    }
    fn at(&mut self, key: &str) -> &mut Out {
        let i = self.outs.iter().position(|o| o.key == key).unwrap_or_else(|| {
            self.outs.push(Out { key: key.into(), end: true, ..Default::default() });
            self.outs.len() - 1
        });
        &mut self.outs[i]
    }
    pub fn clear(&mut self, key: &str) {
        self.asked.clear();
        let o = self.at(key);
        o.text.clear();
        (o.end, o.fresh, o.top) = (true, true, 0.0);
    }
    fn add(&mut self, key: &str, text: &str) {
        let o = self.at(key);
        o.text += text;
        if o.text.len() > MOST {
            let mut from = o.text.len() - MOST * 3 / 4;
            while !o.text.is_char_boundary(from) {
                from += 1;
            }
            from = o.text[from..].find('\n').map_or(from, |n| from + n + 1);
            o.text.drain(..from);
        }
        o.fresh = true;
    }
    /// What a run that stops said until now, and the values he asked for after it.
    pub fn set(&mut self, key: &str, text: &str) {
        let all = format!("{text}{}", self.asked);
        let o = self.at(key);
        if o.text != all {
            o.text = all;
            o.fresh = true;
        }
    }
}
/// The signs that colour a terminal and move in it, left out.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut c = text.chars().peekable();
    while let Some(x) = c.next() {
        match x {
            '\x1b' => match c.next() {
                Some('[') => while c.next().is_some_and(|x| !('@'..='~').contains(&x)) {},
                Some(']') => while c.next().is_some_and(|x| x != '\x07' && x != '\x1b') {},
                _ => {}
            },
            // a line that is written over: only its last words stay
            '\r' if c.peek() != Some(&'\n') => {
                let from = out.rfind('\n').map_or(0, |n| n + 1);
                out.truncate(from);
            }
            '\n' | '\t' => out.push(x),
            x if x.is_control() => {}
            x => out.push(x),
        }
    }
    out
}
/// A place that a program named: `src/a.js:12:5`, or as Python and Node write it.
fn place_in(root: &Path, line: &str, at: usize) -> Option<(String, usize, usize)> {
    let r = batriq_core::re!(
        r#"((?:[A-Za-z]:)?[^\s:"'()\[\]<>|*?]+\.[A-Za-z0-9]{1,8})(?:", line |:|\()(\d+)(?:[:,](\d+))?"#
    );
    // the one he pressed, or else the first there is
    let l = r.find_iter(line).filter_map(|m| {
        let name = line.get(m.group(1)?)?.trim_start_matches("file:///").trim_start_matches("./");
        let p = Path::new(name);
        let rel = if p.is_absolute() { files::relative(root, p)? } else { name.replace('\\', "/") };
        let n = |i: usize| m.group(i).and_then(|x| line.get(x)?.parse::<usize>().ok());
        there(root, &rel).then(|| {
            ((m.start()..=m.end()).contains(&at), (rel, n(2).unwrap_or(1).max(1) - 1, n(3).unwrap_or(1).max(1) - 1))
        })
    });
    let l: Vec<_> = l.collect();
    l.iter().find(|x| x.0).or(l.first()).map(|x| x.1.clone())
}
/// What the project offers to run besides its tests: its name, and what it does.
fn scripts(root: &Path) -> Vec<(Vec<String>, String)> {
    let mut l = vec![];
    let v: Value = std::fs::read(root.join("package.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    for (k, x) in v.at("scripts").as_object().into_iter().flatten().filter(|x| x.0 != "test") {
        l.push((vec!["npm".into(), "run".into(), k.clone()], x.as_str().unwrap_or("").to_string()));
    }
    if root.join("Cargo.toml").exists() {
        l.push((vec!["cargo".into(), "run".into()], String::new()));
        l.push((vec!["cargo".into(), "build".into()], String::new()));
    }
    if root.join("go.mod").exists() {
        l.push((vec!["go".into(), "run".into(), ".".into()], String::new()));
    }
    l
}
/// How a file of this kind is run by itself.
fn runs(lang: &str) -> Option<&'static str> {
    Some(match lang {
        "javascript" | "typescript" => "node",
        "python" => "python",
        "powershell" => "powershell",
        _ => return None,
    })
}

impl Bench {
    pub(super) fn open_low(&mut self, part: Option<usize>) {
        if let Some(n) = part {
            self.wm().low.part = n;
        }
        self.code(|c| c.set_low(true));
        if self.w().low.part == 0 && self.w().low.terms.is_empty() {
            self.new_term(None);
        }
        self.wm().loose = true;
        self.again |= LOW | FOOT;
    }
    fn take_low(&self) {
        self.code(|c| c.set_take_low(c.get_take_low() + 1));
    }
    pub(super) fn low_view(&mut self) -> View {
        let (scale, size) = self
            .app
            .upgrade()
            .map_or((1.0, 1.0), |a| (a.window().scale_factor(), a.global::<batriq_ui::Theme>().get_scale()));
        let low = &self.w().low;
        let top = if low.part == 2 { low.outs.get(low.out).map_or(0.0, |o| o.top) } else { 0.0 };
        let (wrap, live) = (low.part == 2, self.held == 8);
        View {
            width: low.width,
            height: low.height,
            scale,
            size: (self.letters() - 1.0) * size,
            top,
            left: 0.0,
            wrap,
            prose: low.part == 2,
            live,
        }
    }
    fn cells(&mut self) -> (u16, u16) {
        let v = self.low_view();
        if v.width < 50.0 || v.height < 20.0 {
            return (100, 12);
        }
        let step = self.painter.step(&v).max(1.0);
        (((v.width - 24.0) / step) as u16, (v.height / Painter::line_height(&v)) as u16)
    }
    pub(super) fn size_low(&mut self, w: f32, h: f32) {
        let l = &mut self.wm().low;
        if (l.width, l.height) == (w, h) || w < 50.0 || h < 20.0 {
            return;
        }
        (l.width, l.height) = (w, h);
        self.fit();
        self.again |= LOW;
    }
    /// Every terminal is as wide as its place.
    pub(super) fn fit(&mut self) {
        if self.w().low.part == 0 {
            let (c, r) = self.cells();
            self.w().low.terms.iter().for_each(|t| t.t.resize(c, r));
        }
    }
    fn new_term(&mut self, shell: Option<&str>) {
        let l = term::shells();
        let his = shell.map_or_else(|| self.desk.prefs.text("code-shell"), String::from);
        let Some(s) = l.iter().find(|s| s.id == his).or(l.first()).cloned() else {
            return self.say(self.t("No shell was found on this computer.", "ما لقيت طرفية على هذا الجهاز."), true);
        };
        if shell.is_some() {
            self.desk.prefs.set("code-shell", json!(s.id));
        }
        self.begin_term(&s);
    }
    fn begin_term(&mut self, s: &Shell) {
        let size = self.cells();
        let (root, room, desk) = (self.w().root.clone(), self.w().room.clone(), self.desk.clone());
        if let Err(e) = std::fs::create_dir_all(&root) {
            return self.say(e.to_string(), true);
        }
        let on = Arc::new(AtomicBool::new(false));
        let run = desk.run().clone();
        let wake = move || {
            // it says something a thousand times in a second, and it is drawn once in a moment
            if !on.swap(true, Relaxed) {
                let (on, desk, room) = (on.clone(), desk.clone(), room.clone());
                run.spawn(async move {
                    tokio::time::sleep(Duration::from_millis(14)).await;
                    back(&desk, move |b| {
                        on.store(false, Relaxed);
                        b.term_told(&room);
                    });
                });
            }
        };
        match Terminal::open(s, &root, size, &[], wake) {
            Ok(t) => {
                let l = &mut self.wm().low;
                l.terms.push(Term { t, since: Instant::now() });
                (l.term, l.part, l.screen) = (l.terms.len() - 1, 0, None);
                self.again |= LOW;
            }
            Err(e) => {
                self.say(self.t(&format!("The terminal did not open: {e}"), &format!("ما انفتحت الطرفية: {e}")), true)
            }
        }
    }
    fn term_told(&mut self, room: &str) {
        let Some(i) = self.works.iter().position(|w| w.room == room) else { return };
        let l = &mut self.works[i].low;
        // the first thing it says is that it is ready
        if !l.waits.is_empty()
            && let Some(t) = l.terms.get(l.term).filter(|t| t.since.elapsed() > Duration::from_millis(400))
        {
            t.t.paste(&std::mem::take(&mut l.waits));
        }
        let was = l.terms.len();
        // one that ended at once has said why, and stays to be read
        l.terms.retain(|t| !t.t.ended() || t.since.elapsed() < Duration::from_secs(3));
        l.term = l.term.min(l.terms.len().saturating_sub(1));
        if i == self.now {
            if was > 0 && self.w().low.terms.is_empty() && self.w().low.part == 0 {
                self.code(|c| c.set_low(false));
                self.take();
            }
            self.again |= LOW;
        }
    }
    /// Writes a command in the terminal, and leaves Enter to him.
    fn put_in_term(&mut self, text: &str) {
        self.open_low(Some(0));
        if self.w().low.terms.is_empty() {
            return;
        }
        let l = &mut self.wm().low;
        let t = &l.terms[l.term];
        if t.since.elapsed() > Duration::from_secs(2) {
            t.t.paste(text);
        } else {
            l.waits = text.into();
            let (desk, room) = (self.desk.clone(), self.w().room.clone());
            self.desk.run().spawn(async move {
                tokio::time::sleep(Duration::from_millis(1500)).await;
                back(&desk, move |b| b.term_told(&room));
            });
        }
        self.take_low();
    }
    /// A program that is not here: the command its makers give is written for him, and not run.
    pub(super) fn missing(&mut self, title: String, get: &str) {
        let mut l = vec![];
        if !get.is_empty() {
            l.push((
                self.t(
                    &format!("Write “{get}” in the terminal, for me to run"),
                    &format!("اكتب «{get}» في الطرفية، وأنا أشغّله"),
                ),
                "pen",
                cmd(&["put-term", get]),
            ));
            l.push((self.t("Copy the command", "انسخ الأمر"), "paste", cmd(&["copy-text", get])));
        }
        l.push((self.t("Not now", "مو الحين"), "back", "choose-shut".into()));
        self.chooser = Some(Chooser::few(title, l));
        self.code(|c| c.set_choose_text("".into()));
        self.again |= FOOT;
    }

    // ---- what programs say ----
    pub(super) fn put_out(&mut self, key: &str, text: &str) {
        self.wm().low.add(key, text);
        self.show_out(key);
    }
    fn show_out(&mut self, key: &str) {
        let l = &mut self.wm().low;
        l.out = l.outs.iter().position(|o| o.key == key).unwrap_or(0);
        l.screen = None;
        self.open_low(Some(2));
    }
    /// What would run is shown first, once for each command in this project. Another command, or other words in it, is asked about again.
    pub(super) fn allow(&mut self, said: &str, more: &str, then: impl FnOnce(&mut Bench) + 'static) {
        if self.shut() {
            let why = self.t(
                "You marked this project as not trusted, so its code does not run here. Its tests run shut in, from the council.",
                "علّمت هذا المشروع إنك ما تثق بكوده، فما يشتغل من هنا. واختباراته تشتغل معزولة من المجلس.",
            );
            return self.say(why, true);
        }
        let key = if more.is_empty() { said.to_string() } else { format!("{said}\n{more}") };
        if self.w().allowed.contains(&key) {
            return then(self);
        }
        let title = self.t("Run this in the project?", "أشغّل هذا في المشروع؟");
        let text = self.t("It runs on your computer with your own rights, in the project's folder. You are asked once for each command.", "يشتغل على جهازك بصلاحياتك، داخل مجلد المشروع. وينسأل عن كل أمر مرة وحدة.");
        let text = format!("{said}\n{}{text}", if more.is_empty() { String::new() } else { format!("{more}\n") });
        let yes = self.t("Run it", "شغّله");
        self.sure(title, text, yes, false, move |b| {
            b.wm().allowed.insert(key);
            b.wm().loose = true;
            then(b);
        });
    }
    /// He does not trust this project's code: nothing of it is run from here.
    pub(super) fn shut(&self) -> bool {
        let id = &self.w().room;
        self.desk.engine().see(|r| r.get(id).is_some_and(|x| x.rights.shut))
    }
    /// Runs it in the project's folder, and what it says comes as it says it.
    fn run_it(&mut self, said: String, cmd: Vec<String>) {
        if self.w().low.outs.iter().any(|o| o.key == said && o.stop.is_some()) {
            return self.show_out(&said);
        }
        if !self.save_all() {
            return;
        }
        let stop = CancellationToken::new();
        let l = &mut self.wm().low;
        l.clear(&said);
        l.at(&said).stop = Some(stop.clone());
        self.put_out(&said, &format!("▶ {said}\n"));
        let (root, room, desk) = (self.w().root.clone(), self.w().room.clone(), self.desk.clone());
        self.desk.run().spawn(async move {
            let began = Instant::now();
            let (d, r, k) = (desk.clone(), room.clone(), said.clone());
            let end = stream(&cmd, &root, &stop, move |t| {
                let (r, k) = (r.clone(), k.clone());
                back(&d, move |b| {
                    if let Some(w) = b.works.iter_mut().find(|w| w.room == r) {
                        w.low.add(&k, &t);
                        b.again |= LOW;
                    }
                });
            })
            .await;
            let s = began.elapsed().as_secs_f32();
            back(&desk, move |b| {
                let line = match &end {
                    Ok(_) if stop.is_cancelled() => b.t("■ Stopped", "■ توقف"),
                    Ok(Some(0)) => b.t(&format!("✓ Done in {s:.1} s"), &format!("✓ تم في {s:.1} ث")),
                    Ok(c) => {
                        let c = c.map_or(String::from("?"), |c| c.to_string());
                        b.t(&format!("✗ Ended with {c} after {s:.1} s"), &format!("✗ انتهى بالرمز {c} بعد {s:.1} ث"))
                    }
                    Err(e) => b.t(&format!("✗ It did not begin: {e}"), &format!("✗ ما بدأ: {e}")),
                };
                if let Some(w) = b.works.iter_mut().find(|w| w.room == room) {
                    w.low.add(&said, &format!("{line}\n"));
                    w.low.at(&said).stop = None;
                }
                b.again |= LOW;
                b.follow_folder();
                b.ask_git();
            });
        });
    }
    /// The list of what may run here.
    fn choose_run(&mut self) {
        let root = self.w().root.clone();
        let mut l = vec![];
        let suites = suites_of(&root);
        for (i, s) in suites.list.iter().enumerate() {
            let none = s.missing.is_some();
            l.push(Leaf {
                icon: if none { "warn" } else { "ok" }.into(),
                note: if none {
                    self.t("its tool is not here", "أداته غير موجودة")
                } else {
                    self.t("tests", "اختبار")
                }
                .into(),
                ..leaf(s.command.as_str(), cmd(&["run-suite", &i.to_string()]))
            });
        }
        if let Some(rel) = self.rel().filter(|r| self.w().files.get(r).is_some_and(File::writes))
            && let Some(p) = runs(tongue_of(&rel).id)
        {
            l.push(Leaf {
                icon: "file".into(),
                note: self.t("this file", "هذا الملف").into(),
                ..leaf(format!("{p} {rel}"), cmd(&["run-file", &rel]))
            });
        }
        for (c, does) in scripts(&root) {
            l.push(Leaf {
                icon: "play".into(),
                note: does.chars().take(60).collect::<String>().into(),
                ..leaf(c.join(" "), cmd(&["run-script", &c.join(" ")]))
            });
        }
        l.push(Leaf { icon: "plus".into(), ..leaf(self.t("Add a package…", "أضف حزمة…"), "add-package") });
        let c = Chooser::new(What::Run, self.t("Run what?", "وش أشغّل؟"), l);
        self.choose(c);
    }
    fn run_named(&mut self, parts: Vec<String>, does: &str) {
        let said = parts.join(" ");
        let Some(p) = (if parts[0] == "python" { batriq_code::dap::python() } else { term::which(&parts[0]) }) else {
            return self.say(
                self.t(
                    &format!("{} is not on this computer.", parts[0]),
                    &format!("{} غير موجود على هذا الجهاز.", parts[0]),
                ),
                true,
            );
        };
        let mut cmd = vec![p.to_string_lossy().into_owned()];
        cmd.extend(parts.into_iter().skip(1));
        self.allow(&said.clone(), does, move |b| b.run_it(said, cmd));
    }
    pub(super) fn package(&mut self, text: &str) -> bool {
        let good = |c: char| c.is_ascii_alphanumeric() || "@/._-=^~<>[],".contains(c);
        let l: Vec<String> = text.split_whitespace().map(String::from).collect();
        if l.is_empty() || l.iter().any(|x| x.starts_with('-') || !x.chars().all(good)) {
            self.say(self.t("Write only the package's name.", "اكتب اسم الحزمة فقط."), true);
            return false;
        }
        if !self.may_leave() {
            return true;
        }
        let root = &self.w().root;
        let has = |n: &str| root.join(n).exists();
        let begin: &[&str] = if has("Cargo.toml") {
            &["cargo", "add"]
        } else if has("pnpm-lock.yaml") {
            &["pnpm", "add"]
        } else if has("yarn.lock") {
            &["yarn", "add"]
        } else if has("package.json") {
            &["npm", "install"]
        } else if has("go.mod") {
            &["go", "get"]
        } else if has("requirements.txt") || has("pyproject.toml") {
            &["python", "-m", "pip", "install"]
        } else {
            self.say(
                self.t("This project does not say how it keeps its packages.", "المشروع ما يوضّح كيف يدير حزمه."),
                true,
            );
            return true;
        };
        let parts = begin.iter().map(|s| (*s).to_string()).chain(l).collect();
        let note =
            self.t("It comes from the internet, and may run its own setup.", "تنزل من الإنترنت، وقد تشغّل إعدادها.");
        self.run_named(parts, &note);
        true
    }

    // ---- keys and mouse ----
    pub(super) fn key_low(&mut self, text: &str, ctrl: bool, shift: bool, alt: bool) -> bool {
        let (name, said) = (named(text), keys::said(text, ctrl, shift, alt));
        let chosen = self.chosen_low();
        if ["Ctrl Shift C", "Ctrl C"].contains(&said.as_str()) && !chosen.is_empty() {
            self.copy(&chosen);
            self.unchoose();
            return true;
        }
        if self.w().low.part != 0 {
            let v = self.low_view();
            let lh = Painter::line_height(&v);
            match (name, said.as_str()) {
                ("up", _) => self.wheel_low(lh),
                ("down", _) => self.wheel_low(-lh),
                ("pageup", _) => self.wheel_low(v.height - lh),
                ("pagedown", _) => self.wheel_low(lh - v.height),
                ("home", _) => self.wheel_low(1e9),
                ("end", _) => self.wheel_low(-1e9),
                ("escape", _) => self.take(),
                (_, "Ctrl A") => {
                    if let Some(s) = &mut self.wm().low.screen {
                        s.doc.all();
                    }
                    self.again |= LOW;
                }
                _ => return false,
            }
            return true;
        }
        let paste = ["Ctrl V", "Ctrl Shift V"].contains(&said.as_str()) || (name == "insert" && shift);
        let clip = if paste { crate::clip::text() } else { None };
        self.unchoose();
        let l = &self.w().low;
        let Some(t) = l.terms.get(l.term) else { return false };
        if let Some(c) = clip {
            t.t.paste(&c);
            return true;
        }
        if paste {
            return true;
        }
        if shift && ["pageup", "pagedown"].contains(&name) {
            t.t.scroll(if name == "pageup" { 10 } else { -10 });
            return true;
        }
        if name == "backtab" {
            return t.t.key("tab", false, false, true);
        }
        if name == "space" && !ctrl {
            t.t.write(" ");
            return true;
        }
        if !name.is_empty() {
            return t.t.key(name, ctrl, alt, shift);
        }
        if ctrl != alt {
            // by its place on the keyboard, so it works while he writes Arabic
            let k = said.rsplit(' ').next().unwrap_or("").to_lowercase();
            let k = if alt { text } else { &k };
            return t.t.key(k, ctrl, alt, shift);
        }
        let c = text.chars().next().unwrap_or('\0');
        if c.is_control() || ('\u{e000}'..'\u{f900}').contains(&c) {
            return false;
        }
        t.t.write(text);
        true
    }
    fn unchoose(&mut self) {
        if let Some(s) = &mut self.wm().low.screen
            && !s.doc.main().empty()
        {
            s.doc.select(vec![Sel::at(Pos::default())]);
            self.again |= LOW;
        }
    }
    pub(super) fn chosen_low(&self) -> String {
        let Some(s) = &self.w().low.screen else { return String::new() };
        let m = s.doc.main();
        let chosen = s.doc.slice(m.from(), m.to());
        let (mut out, first) = (String::new(), m.from().line);
        for (i, l) in chosen.lines().enumerate() {
            if i > 0 && !s.on.get(first + i - 1).is_some_and(|x| *x) {
                out.push('\n');
            }
            out += l.trim_end();
        }
        out
    }
    pub(super) fn press_low(&mut self, x: f32, y: f32, shift: bool, p: &mut Press) {
        let v = self.low_view();
        let root = self.w().root.clone();
        let Some(s) = &mut self.works[self.now].low.screen else { return };
        let at = self.painter.hit(&s.doc, x, y, &v, true);
        p.from = at;
        p.unit = match p.times {
            2 => {
                // a line that names a place in a file takes him there
                if let Some((rel, line, col)) = place_in(&root, s.doc.line(at.line), at.at) {
                    return self.open_at(&rel, line, col);
                }
                let r = s.doc.word(at);
                (pos(at.line, r.start), pos(at.line, r.end))
            }
            3 => (pos(at.line, 0), pos(at.line, s.doc.line(at.line).len())),
            _ => (at, at),
        };
        let from = if shift { s.doc.main().anchor } else { p.unit.0 };
        s.doc.select(vec![Sel::span(from, p.unit.1)]);
        self.again |= LOW;
    }
    /// The column is counted in letters.
    pub(super) fn open_at(&mut self, rel: &str, line: usize, col: usize) {
        self.open(rel, Some((pos(line, 0), pos(line, 0))));
        if let Some(f) = self.file().filter(|f| f.reads()) {
            let l = f.doc.sound(pos(line, 0)).line;
            let at = f.doc.line(l).char_indices().nth(col).map_or(f.doc.line(l).len(), |x| x.0);
            f.doc.select(vec![Sel::at(pos(l, at))]);
        }
        self.reveal(true);
    }
    pub(super) fn drag_low(&mut self, x: f32, y: f32, p: &Press) {
        let v = self.low_view();
        if let Some(s) = &mut self.works[self.now].low.screen {
            let to = self.painter.hit(&s.doc, x, y.clamp(0.0, v.height), &v, true);
            let (a, b) = p.unit;
            s.doc.select(vec![if to < a { Sel::span(b, to) } else { Sel::span(a, to.max(b)) }]);
            self.again |= LOW;
        }
    }
    pub(super) fn wheel_low(&mut self, y: f32) {
        let v = self.low_view();
        let lh = Painter::line_height(&v);
        let n = self.now;
        let l = &mut self.works[n].low;
        if l.part == 0 {
            if let Some(t) = l.terms.get(l.term) {
                let n = (y / lh).round() as i32;
                t.t.scroll(if n == 0 { y.signum() as i32 } else { n });
            }
        } else if let (Some(o), Some(s)) = (l.outs.get_mut(l.out), &l.screen) {
            let most = (self.painter.tall(&s.doc, &v, true) - v.height + 8.0).max(0.0);
            o.top = (o.top - y).clamp(0.0, most);
            o.end = o.top >= most - lh;
        }
        self.again |= LOW;
    }
    /// What is chosen there, or all that was written.
    pub(super) fn low_text(&self) -> String {
        let l = &self.w().low;
        let chosen = self.chosen_low();
        if !chosen.is_empty() {
            chosen
        } else if l.part == 0 {
            l.terms.get(l.term).map_or(String::new(), |t| t.t.tail(200))
        } else {
            l.outs.get(l.out).map_or(String::new(), |o| plain(&o.text))
        }
    }
    pub(super) fn act_low(&mut self, k: &str, p: &[String]) -> bool {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        let n = at(1).parse::<usize>().unwrap_or(0);
        match k {
            "low" => {
                let on = self.app.upgrade().is_some_and(|a| a.global::<Code>().get_low());
                if on {
                    self.code(|c| c.set_low(false));
                    self.wm().loose = true;
                    self.take();
                } else {
                    self.open_low(None);
                    self.take_low();
                }
            }
            "low-part" => {
                self.wm().low.screen = None;
                self.open_low(Some(n.min(2)));
                if n != 1 {
                    self.take_low();
                }
            }
            "terminal" => {
                if self.held == 8 && self.w().low.part == 0 {
                    self.take();
                } else {
                    self.wm().low.screen = None;
                    self.open_low(Some(0));
                    self.take_low();
                }
            }
            "faults" => self.open_low(Some(1)),
            "output" => {
                self.wm().low.screen = None;
                self.open_low(Some(2));
                self.take_low();
            }
            "screen" => {
                let l = &mut self.wm().low;
                l.screen = None;
                if l.part == 0 {
                    l.term = n.min(l.terms.len().saturating_sub(1))
                } else {
                    l.out = n.min(l.outs.len().saturating_sub(1))
                }
                self.again |= LOW;
                self.take_low();
            }
            "term-new" => {
                let l = term::shells();
                let note =
                    |s: &Shell| s.program.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                let all = l
                    .iter()
                    .map(|s| Leaf {
                        icon: "pen".into(),
                        note: note(s).into(),
                        ..leaf(s.name, cmd(&["term-open", s.id]))
                    })
                    .collect();
                let c = Chooser::new(What::Shell, self.t("Which terminal?", "أي طرفية؟"), all);
                self.choose(c);
            }
            "term-open" => {
                self.open_low(Some(0));
                self.new_term(Some(at(1)));
                self.take_low();
            }
            "term-end" => {
                let l = &mut self.wm().low;
                if l.term < l.terms.len() {
                    l.terms.remove(l.term);
                    l.term = l.term.saturating_sub(1);
                    l.screen = None;
                    if l.terms.is_empty() {
                        self.code(|c| c.set_low(false));
                        self.take();
                    }
                }
                self.again |= LOW;
            }
            "low-clear" => {
                let l = &mut self.wm().low;
                if l.part == 0 {
                    if let Some(t) = l.terms.get(l.term) {
                        t.t.clear();
                    }
                } else if let Some(k) = l.outs.get(l.out).map(|o| o.key.clone()) {
                    l.clear(&k);
                }
                self.again |= LOW;
            }
            "low-copy" => {
                let t = self.low_text();
                self.copy(&t);
            }
            "low-paste" => {
                let clip = crate::clip::text();
                let l = &self.w().low;
                if let (Some(t), Some(c)) = (l.terms.get(l.term), clip) {
                    t.t.paste(&c);
                }
                self.take_low();
            }
            "put-term" => {
                self.chooser = None;
                self.again |= FOOT;
                self.put_in_term(at(1));
            }
            "run" => self.choose_run(),
            "run-suite" => {
                let s = suites_of(&self.w().root);
                let Some(x) = s.list.get(n) else { return true };
                if let Some(m) = &x.missing {
                    let m = crate::pages::said(self.desk.lang(), m);
                    self.say(m, true);
                } else {
                    let (said, c) = (x.command.clone(), x.cmd.clone());
                    // it is the files of the project that say what this runs
                    self.allow(&said.clone(), &self.what_runs(&said), move |b| b.run_it(said, c));
                }
            }
            "run-script" => {
                let parts: Vec<String> = at(1).split(' ').map(String::from).collect();
                let does = scripts(&self.w().root).into_iter().find(|s| s.0 == parts).map_or(String::new(), |s| s.1);
                self.run_named(parts, &does);
            }
            "run-file" => {
                if let Some(prog) = runs(tongue_of(at(1)).id) {
                    let mut parts = vec![prog.to_string()];
                    if prog == "powershell" {
                        parts.extend(["-NoProfile", "-File"].map(String::from));
                    }
                    parts.push(at(1).into());
                    self.run_named(parts, "");
                }
            }
            "run-stop" => {
                let l = &self.w().low;
                if let Some(s) = l.outs.get(l.out).and_then(|o| o.stop.clone()) {
                    s.cancel();
                }
            }
            "add-package" => {
                let c = Chooser::new(What::Package, self.t("The package's name", "اسم الحزمة"), vec![]);
                self.choose(c);
            }
            _ => return false,
        }
        true
    }
    /// The words of the project behind a short command, so that he is asked again when they change.
    fn what_runs(&self, said: &str) -> String {
        let v: Value = std::fs::read(self.w().root.join("package.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null);
        if said.starts_with("npm") { v.at("scripts").s("test").to_string() } else { String::new() }
    }

    // ---- what is drawn ----
    pub(super) fn paint_low(&mut self, p: &Palette) {
        let v = self.low_view();
        let l = &mut self.works[self.now].low;
        if l.part == 0 {
            let Some(t) = l.terms.get(l.term) else {
                l.screen = None;
                return;
            };
            let k = t.t.look(p);
            let old = l.screen.take();
            let text: Vec<&str> = k.lines.iter().map(|x| x.text.as_str()).collect();
            let mut doc = Doc::new(&text.join("\n"));
            // what he chose stays chosen for as long as the same is in sight
            if let Some(o) = old.filter(|o| o.doc.lines() == doc.lines()) {
                doc.select(o.doc.sels);
            }
            let part = |x: &(std::ops::Range<usize>, [u8; 4], bool)| Part { at: x.0.clone(), ink: x.1, bold: x.2 };
            let colours = Colours::given(k.lines.iter().map(|x| x.parts.iter().map(part).collect()).collect());
            let sides =
                k.lines.iter().map(|x| Side { n: None, sign: ' ', strong: vec![], backs: x.backs.clone() }).collect();
            l.screen = Some(Screen {
                doc,
                colours,
                sides,
                cursor: k.cursor.map(|c| pos(c.0, c.1)),
                on: k.lines.iter().map(|x| x.goes_on).collect(),
            });
            return;
        }
        let Some(o) = l.outs.get_mut(l.out) else {
            l.screen = None;
            return;
        };
        if std::mem::take(&mut o.fresh) || l.screen.is_none() {
            let text = plain(&o.text);
            let doc = Doc::new(text.trim_end_matches('\n'));
            let ink = |s: &str| {
                let t = s.trim_start();
                let bad = ["✗", "✖", "not ok", "FAILED", "FAIL", "error", "Error", "panicked", "fatal:", "Traceback"];
                let good = ["✓", "✔", "ok ", "PASS", "test result: ok"];
                if bad.iter().any(|b| t.starts_with(b)) || t.ends_with("FAILED") {
                    Some(p.all[1])
                } else if good.iter().any(|b| t.starts_with(b)) || t.ends_with("... ok") {
                    Some(p.all[2])
                } else if t.starts_with('▶') || t.starts_with('›') {
                    Some(p.all[4])
                } else {
                    None
                }
            };
            let lines = doc
                .lines()
                .iter()
                .map(|s| ink(s).map_or(vec![], |i| vec![Part { at: 0..s.len(), ink: i, bold: false }]))
                .collect();
            let sides = doc.lines().iter().map(|_| Side { sign: ' ', ..Default::default() }).collect();
            l.screen = Some(Screen { colours: Colours::given(lines), sides, doc, cursor: None, on: vec![] });
        }
        if let (true, Some(s)) = (o.end, &l.screen) {
            o.top = (self.painter.tall(&s.doc, &v, true) - v.height + 8.0).max(0.0);
        }
    }
    /// The names of what is open there, the one in sight, and what may be done with it.
    pub(super) fn low_heads(&self) -> (Vec<batriq_ui::Tab>, usize, Vec<Press_>, String) {
        let l = &self.w().low;
        let tab = |i: usize, name: String| batriq_ui::Tab {
            id: i.to_string().into(),
            name: name.into(),
            ..Default::default()
        };
        let copy = press(self.t("Copy", "انسخ"), "paste", "low-copy");
        let clear = press(self.t("Clear it", "امسح المعروض"), "wipe", "low-clear");
        let ask = press(self.t("Ask the assistant about it", "اسأل المساعد عنه"), "talk", "aide-out");
        match l.part {
            0 => {
                let many = |i: usize, t: &Term| {
                    if l.terms.len() > 1 { format!("{} {}", t.t.shell.name, i + 1) } else { t.t.shell.name.to_string() }
                };
                let mut acts = vec![press(self.t("Another terminal", "طرفية ثانية"), "plus", "term-new")];
                if !l.terms.is_empty() {
                    acts.extend([ask, copy, clear, press(self.t("End this one", "أنهِ هذه"), "stop", "term-end")]);
                }
                let says = if l.terms.is_empty() {
                    self.t("No terminal is open.", "ما فيه طرفية مفتوحة.")
                } else {
                    String::new()
                };
                (l.terms.iter().enumerate().map(|(i, t)| tab(i, many(i, t))).collect(), l.term, acts, says)
            }
            1 => (vec![], 0, vec![], String::new()),
            _ => {
                let mut acts = vec![];
                if let Some(o) = l.outs.get(l.out) {
                    if o.stop.is_some() {
                        acts.push(press(self.t("Stop it", "وقّفه"), "stop", "run-stop"));
                    }
                    acts.extend([ask, copy, clear]);
                }
                let says = if l.outs.is_empty() {
                    self.t("Nothing has run yet. “Run or test” is at the top.", "ما اشتغل شيء بعد. «شغّل أو اختبر» فوق.")
                } else {
                    String::new()
                };
                let name = |o: &Out| {
                    if o.key == "debug" {
                        self.t("The run that stops", "التشغيل مع التوقف")
                    } else if o.key == "git" {
                        "Git".into()
                    } else {
                        o.key.clone()
                    }
                };
                (l.outs.iter().enumerate().map(|(i, o)| tab(i, name(o))).collect(), l.out, acts, says)
            }
        }
    }
}
/// Both of what it says and what it complains of, in the order they come, and the number it ended with.
async fn stream(
    cmd: &[String],
    root: &Path,
    stop: &CancellationToken,
    said: impl Fn(String),
) -> std::io::Result<Option<i32>> {
    let mut c = run::command(&cmd[..1], &cmd[1..]);
    c.current_dir(root).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    c.env("PYTHONUTF8", "1").env("PYTHONUNBUFFERED", "1").env("NO_COLOR", "1");
    let (mut child, _job) = run::start(&mut c)?;
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Vec<u8>>(64);
    let mut hear = tokio::task::JoinSet::new();
    async fn ear(mut r: impl tokio::io::AsyncRead + Unpin + Send + 'static, tx: tokio::sync::mpsc::Sender<Vec<u8>>) {
        let (mut b, mut left) = (vec![0; 16_384], vec![]);
        while let Ok(n) = r.read(&mut b).await {
            if n == 0 {
                break;
            }
            left.extend_from_slice(&b[..n]);
            // a letter that came in halves waits for its other half
            let whole = match std::str::from_utf8(&left) {
                Err(e) if e.error_len().is_none() => e.valid_up_to(),
                _ => left.len(),
            };
            let rest = left.split_off(whole);
            if tx.send(std::mem::replace(&mut left, rest)).await.is_err() {
                break;
            }
        }
        let _ = tx.send(left).await;
    }
    if let Some(o) = child.stdout.take() {
        hear.spawn(ear(o, tx.clone()));
    }
    if let Some(e) = child.stderr.take() {
        hear.spawn(ear(e, tx.clone()));
    }
    drop(tx);
    let mut code: Option<Option<i32>> = None;
    let mut open = true;
    loop {
        tokio::select! {
            () = stop.cancelled() => {
                let _ = child.start_kill();
                return Ok(None);
            }
            r = child.wait(), if code.is_none() => code = Some(r?.code()),
            b = rx.recv(), if open => match b {
                None => open = false,
                Some(mut b) => {
                    // what comes in one moment is shown at once
                    tokio::time::sleep(Duration::from_millis(30)).await;
                    while b.len() < 200_000 && let Ok(x) = rx.try_recv() {
                        b.extend(x);
                    }
                    if !b.is_empty() {
                        said(String::from_utf8_lossy(&b).into_owned());
                    }
                }
            },
            // something it left behind holds the pipe: it does not hold him
            () = tokio::time::sleep(Duration::from_secs(2)), if code.is_some() && open => open = false,
        }
        if let Some(c) = code
            && !open
        {
            return Ok(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_signs_of_a_terminal_are_left_out() {
        assert_eq!(plain("\x1b[32mنجح\x1b[0m ok\r\nb"), "نجح ok\nb");
        assert_eq!(plain("10%\r50%\r100%\nend"), "100%\nend");
        assert_eq!(plain("\x1b]0;title\x07x"), "x");
    }
    #[test]
    fn a_place_a_program_names_is_found() {
        let d = std::env::temp_dir().join(format!("batriq-place-{}", std::process::id()));
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::write(d.join("src/a.js"), "x").unwrap();
        let abs = d.join("src/a.js").to_string_lossy().into_owned();
        assert_eq!(place_in(&d, "  at src/a.js:12:5", 0), Some(("src/a.js".into(), 11, 4)));
        assert_eq!(place_in(&d, &format!("    at Object.<anonymous> ({abs}:3:9)"), 0), Some(("src/a.js".into(), 2, 8)));
        assert_eq!(place_in(&d, &format!("  File \"{abs}\", line 7, in x"), 0), Some(("src/a.js".into(), 6, 0)));
        assert_eq!(place_in(&d, "nothing.js:3", 0), None);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[tokio::test]
    async fn what_a_program_says_comes_and_it_can_be_stopped() {
        let shell = |s: &str| vec!["cmd".to_string(), "/c".into(), s.into()];
        let all = std::sync::Mutex::new(String::new());
        let r = stream(&shell("echo one& echo two 1>&2& exit 3"), Path::new("."), &CancellationToken::new(), |t| {
            *all.lock().unwrap() += &t
        })
        .await;
        assert_eq!(r.unwrap(), Some(3));
        let t = all.lock().unwrap().clone();
        assert!(t.contains("one") && t.contains("two"), "{t}");
        let (stop, began) = (CancellationToken::new(), Instant::now());
        let s = stop.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(200)).await;
            s.cancel();
        });
        assert_eq!(stream(&shell("ping -n 20 127.0.0.1 >nul"), Path::new("."), &stop, |_| ()).await.unwrap(), None);
        assert!(began.elapsed() < Duration::from_secs(5));
    }
}
