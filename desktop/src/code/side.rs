//! The list beside the code: the files, the search of the project, git, and a run that stops. And the quick chooser over it.
use super::*;
use batriq_code::dap::{self, No, Run, Session, Stage, Step};
use batriq_code::find::Found;
use batriq_code::git;
use batriq_ui::{Act as Press, Leaf};
use slint::{ModelRc, VecModel};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub fn of<T: Clone + 'static>(l: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(l)))
}
pub fn press(name: impl Into<slint::SharedString>, icon: &str, id: impl Into<slint::SharedString>) -> Press {
    Press { name: name.into(), id: id.into(), icon: icon.into(), tone: "".into() }
}
pub fn risk(name: impl Into<slint::SharedString>, icon: &str, id: impl Into<slint::SharedString>) -> Press {
    Press { tone: "risk".into(), ..press(name, icon, id) }
}
pub fn leaf(name: impl Into<slint::SharedString>, id: impl Into<slint::SharedString>) -> Leaf {
    Leaf { name: name.into(), id: id.into(), open: -1, ..Leaf::default() }
}
fn head(name: impl Into<slint::SharedString>) -> Leaf {
    Leaf { kind: "head".into(), ..leaf(name, "") }
}
fn words(name: impl Into<slint::SharedString>) -> Leaf {
    Leaf { kind: "words".into(), ..leaf(name, "") }
}

#[derive(Default)]
pub struct Beside {
    pub part: usize,
    /// The folders that are open.
    pub open: Vec<String>,
    pub tree: Vec<files::Item>,
    pub empty: bool,
    pub did: String,
    pub git: Option<git::State>,
    /// Whether git has answered once, whether it is asked now, and what is being done.
    pub known: bool,
    pub asking: bool,
    pub busy: String,
    pub log: Vec<git::Commit>,
    pub away: Option<String>,
    // the search of the project
    pub look: String,
    pub with: String,
    pub found: Vec<Found>,
    pub more: bool,
    pub looking: bool,
    pub bad: String,
    pub shut: HashSet<String>,
    pub stop: Arc<AtomicBool>,
    /// The copies made before the last replacement, for the way back.
    pub undo: Vec<(String, String)>,
    // a run that stops
    pub run: Option<Arc<Session>>,
    pub begins: bool,
    pub opened: HashSet<i64>,
    pub frame: usize,
    /// The place it stood at when he was last taken there.
    pub stood: Option<(i64, String, usize)>,
    /// The last file that was taken away, and its copy.
    pub taken: Option<(String, PathBuf)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Few,
    File,
    Line,
    Symbol,
    Place,
    Name,
    Branch,
    NewBranch,
    NewFile,
    NewFolder,
    NewName,
    Run,
    Package,
    Shell,
    Editor,
}
/// Something is chosen from a list, or written, over the page.
pub struct Chooser {
    pub what: What,
    pub hint: String,
    pub note: String,
    pub text: String,
    pub all: Vec<Leaf>,
    pub shown: Vec<usize>,
    pub now: usize,
    /// What it is about: a folder, or a file.
    pub of: String,
}
impl Chooser {
    pub fn new(what: What, hint: String, all: Vec<Leaf>) -> Chooser {
        let shown = (0..all.len()).collect();
        Chooser { what, hint, note: String::new(), text: String::new(), all, shown, now: 0, of: String::new() }
    }
    pub fn few(title: String, l: Vec<(String, &str, String)>) -> Chooser {
        let l = l.into_iter().map(|(n, i, id)| Leaf { icon: i.into(), ..leaf(n, id) }).collect();
        Chooser { note: title.clone(), ..Chooser::new(What::Few, title, l) }
    }
}
/// How well a name answers what he wrote. None: not at all.
fn fits(name: &str, q: &str) -> Option<i32> {
    let n = name.to_lowercase();
    let end = super::last(&n);
    let mut score = 0;
    for w in q.split_whitespace() {
        score += if end.starts_with(w) {
            0
        } else if end.contains(w) {
            10
        } else if n.contains(w) {
            30
        } else {
            // its letters in their order
            let mut c = n.chars();
            if !w.chars().all(|x| c.any(|y| y == x)) {
                return None;
            }
            60
        };
    }
    Some(score * 100 + n.len().min(99) as i32)
}
/// The page of a project on GitHub, from where it is sent to.
fn page_of(away: &str) -> Option<String> {
    let p = away
        .strip_prefix("https://github.com/")
        .or_else(|| away.strip_prefix("git@github.com:"))
        .or_else(|| away.strip_prefix("ssh://github.com/"))?;
    let p = p.trim_end_matches('/').trim_end_matches(".git");
    (p.split('/').count() == 2 && p.chars().all(|c| c.is_ascii_alphanumeric() || "/-_.".contains(c)))
        .then(|| format!("https://github.com/{p}"))
}

/// The end of a whole path, as the computer writes it.
fn ended(at: &str) -> &str {
    at.rsplit(['/', '\\']).next().unwrap_or(at)
}
impl Bench {
    /// What the part he looks at needs.
    pub(super) fn read_beside(&mut self) {
        let w = self.wm();
        w.beside.tree = files::tree(&w.root, &w.beside.open);
        w.beside.empty = w.beside.tree.is_empty();
        self.again |= LIST;
        self.ask_git();
    }
    pub(super) fn follow_folder(&mut self) {
        let w = self.wm();
        if w.beside.part == 0 {
            let new = files::tree(&w.root, &w.beside.open);
            if new != w.beside.tree {
                w.beside.empty = new.is_empty();
                w.beside.tree = new;
                self.again |= LIST;
            }
        }
    }
    fn part(&mut self, n: usize) {
        let own = self.w().beside.part == n;
        self.wm().beside.part = n;
        self.wm().loose = true;
        self.code(|c| c.set_side(!(own && c.get_side())));
        if n == 2 {
            self.ask_git();
        }
        if n == 4 && !own {
            self.again |= LIST;
            return self.open_aide();
        }
        // a box that was there may have had the keys
        self.take();
        self.code(|c| c.set_row_mark(c.get_row_mark() + 1));
        self.again |= LIST;
    }

    // ---- the rows ----
    pub(super) fn rows(&self) -> Vec<Leaf> {
        match self.w().beside.part {
            0 => self.file_rows(),
            1 => self.found_rows(),
            2 => self.git_rows(),
            4 => vec![],
            _ => self.run_rows(),
        }
    }
    pub(super) fn heads(&self) -> (String, Vec<Press>) {
        let b = &self.w().beside;
        match b.part {
            0 => {
                let mut l = vec![
                    press(self.t("A new file", "ملف جديد"), "plus", "new-file"),
                    press(self.t("A new folder", "مجلد جديد"), "folder", "new-folder"),
                ];
                if b.taken.is_some() {
                    l.push(press(self.t("Bring back the last one taken away", "رجّع آخر محذوف"), "back", "bring-back"));
                }
                (self.t("Files", "الملفات"), l)
            }
            1 => {
                let mut l = vec![];
                if !b.undo.is_empty() {
                    l.push(press(self.t("Undo the last replacement", "تراجع عن آخر استبدال"), "back", "look-undo"));
                }
                (self.t("Find in the project", "ابحث في المشروع"), l)
            }
            2 => {
                let l = b.git.as_ref().map_or(vec![], |_| {
                    vec![
                        press(self.t("Branches", "الفروع"), "list", "branch"),
                        press(self.t("Look again", "حدّث"), "back", "git-again"),
                        press(self.t("Send and receive", "الإرسال والاستقبال"), "out", "git-more"),
                    ]
                });
                let name = b.git.as_ref().map_or("Git".to_string(), |g| format!("Git · {}", g.branch));
                (name, l)
            }
            4 => (
                self.t("Assistant", "المساعد"),
                vec![press(self.t("What he can do with the chosen code", "وش يقدر يسوي بالمحدد"), "list", "aide-do")],
            ),
            _ => (self.t("Run and stop at a line", "التشغيل والتوقف عند سطر"), vec![]),
        }
    }
    fn file_rows(&self) -> Vec<Leaf> {
        let w = self.w();
        let mut signs: HashMap<&str, char> = HashMap::new();
        for f in w.beside.git.iter().flat_map(|g| &g.files) {
            signs.insert(f.rel.trim_end_matches('/'), if f.open == '.' { f.ready } else { f.open });
        }
        if w.beside.empty {
            return vec![words(self.t("There is nothing here yet.", "ما فيه شيء هنا بعد."))];
        }
        let now = self.rel();
        let one = |i: &files::Item| {
            let sign = signs.get(i.rel.as_str()).copied();
            let inside =
                i.folder && signs.keys().any(|k| k.strip_prefix(i.rel.as_str()).is_some_and(|r| r.starts_with('/')));
            let dir =
                if i.folder { i.rel.clone() } else { i.rel.rsplit_once('/').map_or(String::new(), |x| x.0.into()) };
            let mut m = vec![];
            if !i.folder {
                m.push(press(self.t("Open it beside", "افتحه بجنب المفتوح"), "out", cmd(&["open-beside", &i.rel])));
                m.push(press(
                    self.t("Open it in another editor", "افتحه في محرر ثاني"),
                    "out",
                    cmd(&["outside", &i.rel]),
                ));
                m.push(press(
                    self.t("Compare with the last commit", "قارنه بآخر حفظ في Git"),
                    "eye",
                    cmd(&["compare", &i.rel]),
                ));
            }
            m.push(press(self.t("A new file here", "ملف جديد هنا"), "plus", cmd(&["new-file", &dir])));
            m.push(press(self.t("A new folder here", "مجلد جديد هنا"), "folder", cmd(&["new-folder", &dir])));
            m.push(press(self.t("Rename or move", "غيّر اسمه أو مكانه"), "pen", cmd(&["new-name", &i.rel])));
            m.push(press(self.t("Copy its path", "انسخ مساره"), "paste", cmd(&["copy-path", &i.rel])));
            m.push(press(self.t("Show it in its folder", "أظهره في مجلده"), "folder", cmd(&["reveal", &i.rel])));
            m.push(risk(self.t("Take it away", "احذفه"), "x", cmd(&["take-away", &i.rel])));
            Leaf {
                icon: if i.folder { "folder" } else { "file" }.into(),
                deep: i.deep as i32,
                open: if i.folder { i32::from(i.open) } else { -1 },
                picked: now.as_ref() == Some(&i.rel),
                tone: match sign {
                    Some('?' | 'A') => "good",
                    Some('U') => "bad",
                    Some(_) => "you",
                    None if inside => "you",
                    None => "",
                }
                .into(),
                note: match sign {
                    Some('?' | 'A') => self.t("new", "جديد"),
                    Some('U') => self.t("clash", "تعارض"),
                    Some(_) => self.t("changed", "معدّل"),
                    None => String::new(),
                }
                .into(),
                menu: of(m),
                ..leaf(i.name.as_str(), cmd(&[if i.folder { "folder" } else { "open" }, &i.rel]))
            }
        };
        let mut l: Vec<Leaf> = w.beside.tree.iter().map(one).collect();
        if l.len() >= 5000 {
            l.push(words(
                self.t("The rest is not listed. Ctrl P finds any file.", "الباقي ما ينعرض. Ctrl P يلقى أي ملف."),
            ));
        }
        l
    }
    fn found_rows(&self) -> Vec<Leaf> {
        let b = &self.w().beside;
        let mut out = vec![];
        for f in &b.found {
            let shut = b.shut.contains(&f.rel);
            out.push(Leaf {
                icon: "file".into(),
                open: i32::from(!shut),
                note: f.lines.len().to_string().into(),
                quick: of(vec![press(
                    self.t("Leave this file out", "استثنِ هذا الملف"),
                    "x",
                    cmd(&["look-out", &f.rel]),
                )]),
                ..leaf(f.rel.as_str(), cmd(&["look-fold", &f.rel]))
            });
            for l in f.lines.iter().filter(|_| !shut) {
                // from a little before the place itself, so it is in sight
                let mut from = l.at.saturating_sub(18);
                while !l.text.is_char_boundary(from) {
                    from -= 1;
                }
                let part = |s: &str| {
                    let s = s.get(from..).unwrap_or(s);
                    let t: String = s.trim_start().chars().take(160).collect();
                    if from > 0 && !l.text[..from].trim().is_empty() { format!("…{t}") } else { t }
                };
                let id = cmd(&["open-at", &f.rel, &l.line.to_string(), &l.at.to_string(), &l.to.to_string()]);
                let quick = vec![press(
                    self.t("Leave this line out", "استثنِ هذا السطر"),
                    "x",
                    cmd(&["look-out", &f.rel, &l.line.to_string()]),
                )];
                let line = (l.line + 1).to_string();
                if b.with.is_empty() {
                    out.push(Leaf { deep: 2, note: line.into(), quick: of(quick), ..leaf(part(&l.text), id) });
                } else {
                    out.push(Leaf {
                        deep: 2,
                        kind: "old".into(),
                        note: line.into(),
                        quick: of(quick),
                        ..leaf(part(&l.text), id.as_str())
                    });
                    out.push(Leaf { deep: 2, kind: "new".into(), ..leaf(part(&l.new), id) });
                }
            }
        }
        if b.more {
            out.push(words(self.t("There is more. Write more of it.", "فيه أكثر. اكتب تفصيلاً أكثر.")));
        }
        out
    }
    fn git_rows(&self) -> Vec<Leaf> {
        let b = &self.w().beside;
        if !git::here() {
            return vec![
                words(self.t("Git is not on this computer.", "Git غير موجود على هذا الجهاز.")),
                Leaf {
                    icon: "out".into(),
                    ..leaf(self.t("Where to get it", "من وين أجيبه"), cmd(&["web", "https://git-scm.com/downloads"]))
                },
            ];
        }
        let Some(g) = &b.git else {
            if !b.known {
                return vec![words(self.t("Looking…", "أشوف…"))];
            }
            return vec![
                words(self.t("This folder is not kept in Git yet.", "هذا المجلد مو محفوظ في Git بعد.")),
                Leaf {
                    icon: "plus".into(), ..leaf(self.t("Begin keeping it", "ابدأ حفظه في Git"), "git-begin")
                },
            ];
        };
        let mut out = vec![];
        if !b.busy.is_empty() {
            out.push(Leaf { icon: "on".into(), tone: "on".into(), ..words(b.busy.as_str()) });
        }
        if g.merging {
            out.push(Leaf {
                tone: "bad".into(),
                ..leaf(
                    self.t(
                        "Two versions are being joined, and some lines clash.",
                        "فيه نسختان تنضم لبعض، وأسطر متعارضة.",
                    ),
                    "",
                )
            });
        }
        let one = |f: &git::File, ready: bool| {
            let sign = if ready { f.ready } else { f.open };
            let said = match sign {
                '?' | 'A' => self.t("new", "جديد"),
                'D' => self.t("gone", "محذوف"),
                'R' => self.t("renamed", "تغيّر اسمه"),
                'U' => self.t("clash", "تعارض"),
                _ => self.t("changed", "معدّل"),
            };
            let mut quick = vec![];
            if ready {
                quick.push(press(self.t("Not ready yet", "مو جاهز بعد"), "minus", cmd(&["git-unready", &f.rel])));
            } else {
                if sign != '?' {
                    quick.push(press(
                        self.t("Put it back as it was", "رجّعه كما كان"),
                        "back",
                        cmd(&["git-back", &f.rel]),
                    ));
                }
                quick.push(press(self.t("Ready to be kept", "جاهز للحفظ"), "plus", cmd(&["git-ready", &f.rel])));
            }
            Leaf {
                icon: "file".into(),
                tone: if "?A".contains(sign) {
                    "good"
                } else if "DU".contains(sign) {
                    "bad"
                } else {
                    "you"
                }
                .into(),
                note: said.into(),
                quick: of(quick),
                deep: 1,
                ..leaf(f.rel.as_str(), cmd(&["compare", &f.rel]))
            }
        };
        let (ready, open): (Vec<_>, Vec<_>) =
            (g.files.iter().filter(|f| f.ready != '.').collect(), g.files.iter().filter(|f| f.open != '.').collect());
        if !ready.is_empty() {
            let n = ready.len();
            out.push(Leaf {
                quick: of(vec![press(self.t("None of them", "ولا واحد"), "minus", "git-unready")]),
                ..head(self.t(&format!("Ready ({n})"), &format!("جاهزة ({n})")))
            });
            out.extend(ready.iter().take(1000).map(|f| one(f, true)));
        }
        if !open.is_empty() {
            let n = open.len();
            out.push(Leaf {
                quick: of(vec![press(self.t("All of them", "كلها"), "plus", "git-ready")]),
                ..head(self.t(&format!("Changed ({n})"), &format!("تغيّرت ({n})")))
            });
            out.extend(open.iter().take(1000).map(|f| one(f, false)));
        }
        if g.files.is_empty() {
            out.push(words(self.t("Nothing changed since the last commit.", "ما تغيّر شيء من آخر حفظ.")));
        }
        if !b.log.is_empty() {
            out.push(head(self.t("The last commits", "آخر ما انحفظ")));
            out.extend(b.log.iter().map(|c| Leaf {
                deep: 1,
                note: c.id.as_str().into(),
                ..leaf(c.text.as_str(), cmd(&["copy-text", &c.id]))
            }));
        }
        out
    }
    fn run_rows(&self) -> Vec<Leaf> {
        let w = self.w();
        let b = &w.beside;
        let mut out = vec![];
        let now = b.run.as_ref().map(|r| r.now());
        if b.begins {
            out.push(words(self.t("It begins…", "يبدأ…")));
        }
        match now.as_ref().map(|n| (&n.stage, n)) {
            Some((Stage::Stopped { .. }, n)) => {
                let at = n.frames.get(b.frame).or(n.frames.first());
                if let Some(f) = at {
                    let line = f.line + 1;
                    let name = ended(&f.at).to_string();
                    out.push(Leaf {
                        tone: "on".into(),
                        icon: "pause".into(),
                        ..leaf(
                            self.t(
                                &format!("Stopped at line {line}, {name}"),
                                &format!("واقف عند السطر {line}، {name}"),
                            ),
                            "",
                        )
                    });
                }
                for (name, id) in &n.scopes {
                    let said = match name.to_lowercase().as_str() {
                        "block" => self.t("In this block", "في هذا الجزء"),
                        "local" | "locals" => self.t("In this function", "في هذه الدالة"),
                        "module" | "script" | "global" | "globals" => self.t("In the file", "في الملف"),
                        "closure" => self.t("Around it", "حولها"),
                        _ => name.clone(),
                    };
                    match n.inside.get(id) {
                        Some(l) if l.is_empty() => {}
                        Some(_) => {
                            out.push(head(said));
                            self.values(n, *id, 1, &mut out);
                        }
                        // it is large, so it is read when he asks for it
                        None => out.push(Leaf { open: 0, ..leaf(said, cmd(&["value-open", &id.to_string()])) }),
                    }
                }
                out.push(head(self.t("What called what", "مين استدعى مين")));
                for (i, f) in n.frames.iter().enumerate().take(200) {
                    out.push(Leaf {
                        deep: 1,
                        picked: i == b.frame,
                        note: format!("{}:{}", ended(&f.at), f.line + 1).into(),
                        tone: if f.rel.is_none() { "off" } else { "" }.into(),
                        ..leaf(
                            if ["(top)", "<module>"].contains(&f.name.as_str()) {
                                self.t("The file itself", "الملف نفسه")
                            } else {
                                f.name.clone()
                            },
                            cmd(&["frame", &i.to_string()]),
                        )
                    });
                }
            }
            Some((Stage::Running, _)) => {
                out.push(Leaf { icon: "on".into(), tone: "on".into(), ..leaf(self.t("It runs", "يشتغل"), "") })
            }
            Some((Stage::Starting, _)) => out.push(words(self.t("It begins…", "يبدأ…"))),
            Some((Stage::Ended(code), _)) => {
                let ok = code.is_none_or(|c| c == 0);
                let said = match code {
                    Some(c) if *c != 0 => self.t(&format!("It ended with {c}"), &format!("انتهى بالرمز {c}")),
                    _ => self.t("It ended", "انتهى"),
                };
                out.push(Leaf {
                    icon: if ok { "ok" } else { "bad" }.into(),
                    tone: if ok { "good" } else { "bad" }.into(),
                    ..leaf(said, "")
                });
            }
            None if !b.begins => {
                out.push(words(self.t(
                    "F9 puts a mark at a line. F5 runs this file, and stops there.",
                    "F9 يحط نقطة عند السطر. F5 يشغّل هذا الملف ويوقف عندها.",
                )));
            }
            None => {}
        }
        let took = now.map(|n| n.stops).unwrap_or_default();
        let all: usize = w.stops.values().map(Vec::len).sum();
        if all > 0 {
            out.push(Leaf {
                quick: of(vec![press(self.t("Take them all off", "شيلها كلها"), "x", "stops-off")]),
                ..head(self.t("Where it stops", "وين يوقف"))
            });
            for (rel, l) in &w.stops {
                for n in l {
                    let known = took.get(rel).and_then(|t| t.iter().find(|x| x.0 == *n)).is_none_or(|x| x.1);
                    out.push(Leaf {
                        deep: 1,
                        icon: "dot".into(),
                        tone: if known { "bad" } else { "off" }.into(),
                        note: if known {
                            String::new()
                        } else {
                            self.t("no code there", "ما فيه كود هناك")
                        }
                        .into(),
                        quick: of(vec![press(
                            self.t("Take it off", "شيلها"),
                            "x",
                            cmd(&["stop-off", rel, &n.to_string()]),
                        )]),
                        ..leaf(format!("{}:{}", last(rel), n + 1), cmd(&["open-at", rel, &n.to_string()]))
                    });
                }
            }
        }
        out
    }
    fn values(&self, n: &dap::Now, of: i64, deep: i32, out: &mut Vec<Leaf>) {
        let Some(l) = n.inside.get(&of) else { return };
        for v in l.iter().take(300) {
            let open = self.w().beside.opened.contains(&v.more) && v.more != 0;
            out.push(Leaf {
                deep,
                open: if v.more == 0 { -1 } else { i32::from(open) },
                note: v
                    .value
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .take(200)
                    .collect::<String>()
                    .into(),
                ..leaf(
                    v.name.as_str(),
                    if v.more == 0 { cmd(&["copy-text", &v.value]) } else { cmd(&["value-open", &v.more.to_string()]) },
                )
            });
            if open && deep < 12 {
                self.values(n, v.more, deep + 1, out);
            }
        }
    }

    // ---- the search of the project ----
    pub(super) fn look_typed(&mut self, what: bool, text: &str) {
        let b = &mut self.wm().beside;
        if what {
            b.look = text.into();
        } else {
            b.with = text.into();
        }
        self.look_soon();
    }
    pub(super) fn look_again(&mut self) {
        if !self.w().beside.look.is_empty() {
            self.look_soon();
        }
        self.again |= LIST;
    }
    fn look_soon(&mut self) {
        self.wm().beside.stop.store(true, Relaxed);
        self.soon.start(slint::TimerMode::SingleShot, Duration::from_millis(250), || with(Bench::look));
    }
    fn look(&mut self) {
        let ask = Ask { text: self.w().beside.look.clone(), ..self.finding.ask.clone() };
        let desk = self.desk.clone();
        let w = self.wm();
        w.beside.stop.store(true, Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        w.beside.stop = stop.clone();
        (w.beside.bad, w.beside.looking) = (String::new(), !ask.text.is_empty());
        self.again |= LIST;
        if ask.text.is_empty() {
            let b = &mut self.wm().beside;
            (b.found, b.more) = (vec![], false);
            return;
        }
        let w = self.w();
        let (root, room, with_) = (w.root.clone(), w.room.clone(), w.beside.with.clone());
        let open: HashMap<String, Vec<String>> = w
            .files
            .iter()
            .filter(|f| f.1.writes() && f.1.doc.dirty())
            .map(|(k, f)| (k.clone(), f.doc.lines().to_vec()))
            .collect();
        self.desk.run().spawn_blocking(move || {
            let with_ = (!with_.is_empty()).then_some(with_.as_str());
            let r = find::in_all(&root, &ask, with_, |rel| open.get(rel).cloned(), &stop);
            if stop.load(Relaxed) {
                return;
            }
            back(&desk, move |b| {
                let bad = b.t("This pattern is not complete.", "هذا النمط ناقص.");
                let Some(w) = b.works.iter_mut().find(|w| w.room == room) else { return };
                w.beside.looking = false;
                match r {
                    Ok((l, more)) => (w.beside.found, w.beside.more) = (l, more),
                    Err(_) => (w.beside.found, w.beside.bad) = (vec![], bad),
                }
                b.again |= LIST;
            });
        });
    }
    pub(super) fn looked(&self) -> (String, String) {
        let b = &self.w().beside;
        let (n, f) = (b.found.iter().map(|f| f.lines.len()).sum::<usize>(), b.found.len());
        let said = if !b.bad.is_empty() {
            b.bad.clone()
        } else if b.looking {
            self.t("Looking…", "أبحث…")
        } else if b.look.is_empty() {
            String::new()
        } else if n == 0 {
            self.t("Nothing found", "ما لقيت شيئاً")
        } else {
            let (n, f) = (self.lines(n), self.files(f));
            self.t(&format!("{n} in {f}"), &format!("{n} في {f}"))
        };
        let yes = if n > 0 && !b.with.is_empty() && !b.looking {
            let (n, f) = (self.lines(n), self.files(f));
            self.t(&format!("Replace {n} in {f}"), &format!("استبدل {n} في {f}"))
        } else {
            String::new()
        };
        (said, yes)
    }
    /// All that he saw in the list, and nothing else. What is open and not saved changes on its page only.
    fn look_put(&mut self) {
        let list = std::mem::take(&mut self.wm().beside.found);
        let root = self.w().root.clone();
        let (mut done, mut left, mut undo) = (0, vec![], vec![]);
        for f in &list {
            if f.stamp.is_none() {
                if let Some(o) = self.wm().files.get_mut(&f.rel).filter(|o| o.writes()) {
                    let fits = f.lines.iter().all(|l| l.line < o.doc.len() && o.doc.line(l.line) == l.text);
                    if fits {
                        let l = f
                            .lines
                            .iter()
                            .map(|l| Edit::new(pos(l.line, 0), pos(l.line, l.text.len()), l.new.clone()))
                            .collect();
                        o.doc.seal();
                        o.doc.apply(l);
                        o.doc.seal();
                        if let Some(l) = o.doc.touched() {
                            o.colours.forget(l);
                        }
                        done += 1;
                        continue;
                    }
                }
                left.push(f.rel.clone());
                continue;
            }
            let r = self
                .copy_first(&f.rel)
                .map_err(|e| e.to_string())
                .and_then(|at| find::put(&root, f).map(|_| at).map_err(|e| e.to_string()));
            match r {
                Ok(at) => {
                    undo.push((f.rel.clone(), at));
                    done += 1;
                }
                Err(e) => {
                    tracing::info!("a file was left as it is: {e}");
                    left.push(f.rel.clone());
                }
            }
        }
        self.wm().beside.undo = undo;
        self.outside();
        let done = self.files(done);
        if left.is_empty() {
            self.say(
                self.t(
                    &format!("Replaced in {done}. The arrow over the list undoes it."),
                    &format!("استبدلت في {done}. السهم فوق القائمة يرجّعها."),
                ),
                false,
            );
        } else {
            let (n, l) = (left.len(), left.join("، "));
            self.say(
                self.t(
                    &format!("Replaced in {done}. {n} changed meanwhile and were left as they are: {l}"),
                    &format!("استبدلت في {done}. و{n} تغيّرت في الأثناء فتركتها كما هي: {l}"),
                ),
                true,
            );
        }
        self.look();
        self.ask_git();
    }
    fn look_undo(&mut self) {
        let l = std::mem::take(&mut self.wm().beside.undo);
        let (root, kept) = (self.w().root.clone(), dir_of(&self.w().room).join("kept"));
        let mut bad = vec![];
        for (rel, at) in l {
            let r = files::inside(&root, &rel).map_err(|e| e.to_string()).and_then(|to| {
                let b = std::fs::read(kept.join(&at)).map_err(|e| e.to_string())?;
                batriq_system::files::save(&to, &b).map_err(|e| e.to_string())
            });
            if r.is_err() {
                bad.push(rel);
            }
        }
        self.outside();
        self.look();
        if bad.is_empty() {
            self.say(self.t("All of it is as it was.", "رجع كل شيء كما كان."), false);
        } else {
            let l = bad.join("، ");
            self.say(self.t(&format!("These did not come back: {l}"), &format!("هذه ما رجعت: {l}")), true);
        }
    }

    // ---- git ----
    pub(super) fn ask_git(&mut self) {
        let w = self.wm();
        if w.beside.asking || !git::here() {
            w.beside.known = true;
            return;
        }
        w.beside.asking = true;
        let (root, room, desk, full) = (w.root.clone(), w.room.clone(), self.desk.clone(), self.w().beside.part == 2);
        self.desk.run().spawn(async move {
            let s = git::state(&root).await;
            let log = if full && s.is_some() { git::log(&root, None, 12).await } else { vec![] };
            back(&desk, move |b| {
                let Some(w) = b.works.iter_mut().find(|w| w.room == room) else { return };
                w.beside.asking = false;
                w.beside.known = true;
                let same = w.beside.git.as_ref().map(|g| (&g.branch, g.ahead, g.behind))
                    == s.as_ref().map(|g| (&g.branch, g.ahead, g.behind));
                let last = w.beside.log.first().map(|c| c.id.clone());
                if full {
                    w.beside.log = log;
                }
                let moved = !same || (full && last != w.beside.log.first().map(|c| c.id.clone()));
                w.beside.git = s;
                b.again |= LIST | FOOT;
                let open: Vec<String> =
                    b.w().files.keys().filter_map(|k| k.strip_prefix("git:").map(str::to_string)).collect();
                if b.w().room == room {
                    open.iter().for_each(|r| b.compare(r, true, true));
                }
                if moved {
                    // another commit is what the pages are compared with
                    let l: Vec<String> = b.w().files.iter().filter(|f| f.1.writes()).map(|f| f.0.clone()).collect();
                    l.iter().for_each(|r| b.ask_head(r));
                }
            });
        });
    }
    /// The file as it was in the last commit, for the marks beside its lines.
    pub(super) fn ask_head(&mut self, rel: &str) {
        if !git::here() || !self.w().files.get(rel).is_some_and(File::writes) {
            return;
        }
        let (root, room, rel, desk) =
            (self.w().root.clone(), self.w().room.clone(), rel.to_string(), self.desk.clone());
        self.desk.run().spawn(async move {
            let h = git::before(&root, &rel, false).await;
            back(&desk, move |b| {
                if let Some(f) = b.works.iter_mut().find(|w| w.room == room).and_then(|w| w.files.get_mut(&rel)) {
                    f.changed.clear();
                    (f.head, f.marked) = (h, usize::MAX);
                    b.again |= TEXT;
                }
            });
        });
    }
    /// Something git does by itself, and what it came to.
    fn by_git<F>(
        &mut self,
        said: String,
        f: impl FnOnce(PathBuf) -> F + Send + 'static,
        then: impl FnOnce(&mut Bench, String) + Send + 'static,
    ) where
        F: Future<Output = Result<String, String>> + Send + 'static,
    {
        if !self.w().beside.busy.is_empty() {
            return self.say(self.t("Git is still at the last thing.", "Git لسه في الشيء السابق."), true);
        }
        self.wm().beside.busy = said;
        self.again |= LIST;
        let (root, room, desk) = (self.w().root.clone(), self.w().room.clone(), self.desk.clone());
        self.desk.run().spawn(async move {
            let r = f(root).await;
            back(&desk, move |b| {
                if let Some(w) = b.works.iter_mut().find(|w| w.room == room) {
                    w.beside.busy.clear();
                }
                match r {
                    Ok(t) => then(b, t),
                    Err(e) => {
                        let first = e
                            .lines()
                            .find(|l| !l.trim().is_empty())
                            .unwrap_or("")
                            .chars()
                            .take(200)
                            .collect::<String>();
                        b.put_out("git", &format!("{e}\n"));
                        b.say(b.t(&format!("Git said no: {first}"), &format!("Git رفض: {first}")), true);
                    }
                }
                b.outside();
                b.ask_git();
                b.again |= LIST;
            });
        });
    }
    /// What leaves this computer or comes to it. Not in local mode.
    pub(super) fn may_leave(&self) -> bool {
        if self.desk.engine().see(|r| r.set.local) {
            self.say(
                self.t(
                    "Local mode is on, so nothing leaves this computer. Turn it off in the settings first.",
                    "الوضع المحلي مفعّل، فلا يخرج شيء من جهازك. أوقفه من الإعدادات أولاً.",
                ),
                true,
            );
            return false;
        }
        true
    }
    fn commit(&mut self) {
        let text = self.w().beside.did.trim().to_string();
        let Some(g) = self.w().beside.git.clone() else { return };
        if text.is_empty() {
            return self.say(self.t("Write what you did first.", "اكتب وش سويت أولاً."), true);
        }
        if g.files.is_empty() {
            return self
                .say(self.t("Nothing changed, so there is nothing to keep.", "ما تغيّر شيء، فما فيه شيء ينحفظ."), true);
        }
        let all = g.files.iter().all(|f| f.ready == '.');
        let l: Vec<String> = if all { g.files.iter().map(|f| f.rel.clone()).collect() } else { vec![] };
        self.by_git(
            self.t("It is being kept…", "ينحفظ…"),
            move |root| async move {
                if all {
                    git::ready(&root, &l).await?;
                }
                git::commit(&root, &text).await
            },
            |b, id| {
                b.wm().beside.did.clear();
                b.code(|c| c.set_did("".into()));
                b.say(
                    b.t(
                        &format!("Kept in Git as {id}, on this computer only."),
                        &format!("انحفظ في Git برقم {id}، على هذا الجهاز فقط."),
                    ),
                    false,
                );
            },
        );
    }
    fn git_back(&mut self, rel: &str) {
        let r = rel.to_string();
        let title = self.t(&format!("Put {} back as it was?", last(rel)), &format!("أرجّع {} كما كان؟", last(rel)));
        let text = self.t(
            "Your changes in it go. A copy of it as it is now is kept first.",
            "تعديلاتك فيه تروح. وتنحفظ نسخة منه بحاله الحالي أولاً.",
        );
        let yes = self.t("Put it back", "رجّعه");
        self.sure(title, text, yes, true, move |b| {
            if let Err(e) = b.copy_first(&r) {
                return b.say(e.to_string(), true);
            }
            let l = vec![r];
            b.by_git(
                b.t("It goes back…", "يرجع…"),
                move |root| async move { git::back(&root, &l).await.map(|()| String::new()) },
                |b, _| {
                    b.say(b.t("It is as it was in the last commit.", "رجع كما كان في آخر حفظ."), false);
                },
            );
        });
    }
    fn push(&mut self) {
        if !self.may_leave() {
            return;
        }
        let Some(g) = self.w().beside.git.clone() else { return };
        let to = self.w().beside.away.clone().unwrap_or_default();
        let n = g.ahead;
        let branch = g.branch.clone();
        let title = self.t(&format!("Send “{branch}”?"), &format!("أرسل فرع «{branch}»؟"));
        let what = if g.follows.is_some() {
            self.t(&format!("{n} commits go to"), &format!("{n} حفظ يروح إلى"))
        } else {
            self.t("The branch goes for the first time to", "الفرع يروح لأول مرة إلى")
        };
        let yes = self.t("Send it", "أرسله");
        self.sure(title, format!("{what}\n{to}"), yes, false, move |b| {
            b.by_git(
                b.t("It is being sent…", "ينرسل…"),
                move |root| async move { git::push(&root, &g).await.map(|()| String::new()) },
                |b, _| {
                    b.say(b.t("Sent.", "انرسل."), false);
                },
            );
        });
    }
    /// With the last commit, or with what was written outside meanwhile.
    /// `again`: the page of it is open, and is only brought up to date.
    pub(super) fn compare(&mut self, rel: &str, commit: bool, again: bool) {
        let rel = rel.to_string();
        let own = self.w().files.get(&rel).filter(|f| f.writes()).map(|f| f.doc.text());
        let (root, room, desk) = (self.w().root.clone(), self.w().room.clone(), self.desk.clone());
        self.desk.run().spawn(async move {
            let disk = files::read(&root, &rel).ok().map(|f| f.0);
            let (a, b_) = if commit { (git::before(&root, &rel, false).await, own.or(disk)) } else { (own, disk) };
            let l = batriq_code::diff::rows(a.as_deref().unwrap_or(""), b_.as_deref().unwrap_or(""), 4);
            back(&desk, move |b| {
                if b.w().room == room {
                    b.show_compare(&rel, l, commit, again);
                }
            });
        });
    }
    fn show_compare(&mut self, rel: &str, l: Vec<Vec<batriq_code::diff::Row>>, commit: bool, again: bool) {
        if l.is_empty() && !again {
            return self.say(self.t("They are the same.", "ما فيه فرق بينهم."), false);
        }
        let (text, sides) = self.compared(&l);
        let name = if commit {
            format!("{} ↔ Git", last(rel))
        } else {
            self.t(&format!("{} ↔ outside", last(rel)), &format!("{} ↔ برا", last(rel)))
        };
        let key = format!("{}{rel}", if commit { "git:" } else { "out:" });
        if again && self.w().files.get(&key).is_none_or(|f| f.doc.text() == text) {
            return;
        }
        let mut f = File::new(rel, &text, self.dark);
        f.only = Some((name, sides));
        if again {
            self.wm().files.insert(key, f);
            self.again |= TEXT;
            return;
        }
        self.wm().files.insert(key.clone(), f);
        self.open(&key, None);
    }
    /// The changed lines among those around them, as a page to read.
    pub(super) fn compared(&self, l: &[Vec<batriq_code::diff::Row>]) -> (String, Vec<Side>) {
        let (mut text, mut sides) = (vec![], vec![]);
        if l.is_empty() {
            text.push(self.t("They are the same.", "ما فيه فرق بينهم."));
            sides.push(Side { sign: '@', ..Default::default() });
        }
        for g in l {
            let at = g.iter().find_map(|r| r.new.or(r.old)).unwrap_or(0) + 1;
            text.push(self.t(&format!("From line {at}"), &format!("من السطر {at}")));
            sides.push(Side { sign: '@', ..Default::default() });
            for r in g {
                let (mut s, mut strong) = (String::new(), vec![]);
                for (on, p) in &r.parts {
                    if *on {
                        strong.push(s.len()..s.len() + p.len());
                    }
                    s += p;
                }
                text.push(s);
                sides.push(Side { n: r.new.or(r.old), sign: r.sign, strong, backs: vec![] });
            }
        }
        (text.join("\n"), sides)
    }

    // ---- a run that stops ----
    pub(super) fn stop_at(&mut self, rel: &str, line: usize) {
        let w = self.wm();
        let l = w.stops.entry(rel.into()).or_default();
        match l.iter().position(|n| *n == line) {
            Some(i) => drop(l.remove(i)),
            None => l.push(line),
        }
        l.sort_unstable();
        if l.is_empty() {
            w.stops.remove(rel);
        }
        w.loose = true;
        self.tell_stops(rel);
        self.again |= TEXT | LIST;
    }
    pub(super) fn tell_stops(&self, rel: &str) {
        let w = self.w();
        if let Some(s) = w.beside.run.clone().filter(|s| !s.ended()) {
            let (rel, l) = (rel.to_string(), w.stops.get(rel).cloned().unwrap_or_default());
            self.desk.run().spawn(async move { s.stops(&rel, &l).await });
        }
    }
    fn debug(&mut self) {
        if let Some(r) = self.w().beside.run.clone().filter(|r| !r.ended()) {
            if matches!(r.now().stage, Stage::Stopped { .. }) {
                self.step(Step::Go);
            }
            return;
        }
        if self.w().beside.begins {
            return;
        }
        let Some(rel) = self.rel().filter(|r| self.w().files.get(r).is_some_and(File::writes)) else {
            return self.say(self.t("Open the file that is to run first.", "افتح الملف اللي بيشتغل أولاً."), true);
        };
        let lang = tongue_of(&rel).id;
        match dap::adapter_for(lang, &DATA.get().cloned().unwrap_or_default().join("code").join("tools")) {
            Err(No::NotRun) => self
                .say(self.t("A file of this kind is not run by itself.", "هذا النوع من الملفات ما يشتغل لحاله."), true),
            Err(No::None(get)) => self.missing(
                self.t(
                    "Stopping at a line needs a program that is not here.",
                    "التوقف عند سطر يحتاج برنامجاً غير موجود.",
                ),
                get,
            ),
            Ok(a) => {
                let said = format!(
                    "{} {rel}",
                    if lang == "python" {
                        "python"
                    } else if ["javascript", "typescript"].contains(&lang) {
                        "node"
                    } else {
                        a.id
                    }
                );
                self.allow(&said, "", move |b| b.debug_now(a, rel));
            }
        }
    }
    fn debug_now(&mut self, a: dap::Adapter, rel: String) {
        if !self.save_all() {
            return;
        }
        let w = self.wm();
        let run = Run { program: w.root.join(&rel).to_string_lossy().into_owned(), ..Default::default() };
        let (root, room, stops) = (w.root.clone(), w.room.clone(), w.stops.clone());
        (w.beside.begins, w.beside.run, w.beside.part, w.beside.frame) = (true, None, 3, 0);
        w.beside.stood = None;
        w.beside.opened.clear();
        w.low.clear("debug");
        self.code(|c| c.set_side(true));
        self.put_out("debug", &format!("▶ {rel}\n"));
        self.again = ALL;
        let desk = self.desk.clone();
        let (d, r) = (desk.clone(), room.clone());
        let on = Arc::new(AtomicBool::new(false));
        let wake = move || {
            // many of these in a moment are one
            if !on.swap(true, Relaxed) {
                let (on, r) = (on.clone(), r.clone());
                back(&d, move |b| {
                    on.store(false, Relaxed);
                    b.debug_told(&r);
                });
            }
        };
        self.desk.run().spawn(async move {
            let s = Session::start(&a, &root, &run, stops, wake).await;
            back(&desk, move |b| {
                let Some(w) = b.works.iter_mut().find(|w| w.room == room) else { return };
                w.beside.begins = false;
                match s {
                    Ok(s) => {
                        w.beside.run = Some(s);
                        b.debug_told(&room);
                    }
                    Err(e) => b.say(b.t(&format!("It did not begin: {e}"), &format!("ما بدأ: {e}")), true),
                }
                b.again = ALL;
            });
        });
    }
    /// Something new of the run: what it printed, and where it stands.
    fn debug_told(&mut self, room: &str) {
        let Some(i) = self.works.iter().position(|w| w.room == room) else { return };
        let Some(s) = self.works[i].beside.run.clone() else { return };
        let n = s.now();
        let text: String = n.said.iter().map(|x| x.1.as_str()).collect();
        self.works[i].low.set("debug", &text);
        self.again |= LIST | LOW | TEXT | FOOT;
        if i != self.now {
            return;
        }
        if let Stage::Stopped { .. } = &n.stage {
            // his own code first: what the language itself runs is not opened
            if let Some((k, f)) = n.frames.iter().enumerate().find(|f| f.1.rel.is_some()) {
                let at = (f.id, f.at.clone(), f.line);
                if self.w().beside.stood.as_ref() != Some(&at) {
                    let (rel, line, id) = (f.rel.clone().unwrap_or_default(), f.line, f.id);
                    let b = &mut self.wm().beside;
                    (b.stood, b.frame) = (Some(at), k);
                    if k > 0 {
                        self.desk.run().spawn(async move { s.look_in(id).await });
                    }
                    self.open(&rel, Some((pos(line, 0), pos(line, 0))));
                    self.desk.front();
                }
            }
        } else {
            self.wm().beside.stood = None;
        }
    }
    fn step(&mut self, how: Step) {
        let Some(s) = self.w().beside.run.clone().filter(|s| !s.ended()) else { return };
        let desk = self.desk.clone();
        self.wm().beside.frame = 0;
        self.desk.run().spawn(async move {
            if let Err(e) = s.step(how).await {
                back(&desk, move |b| b.say(b.t(&format!("The run said no: {e}"), &format!("ما قبل: {e}")), true));
            }
        });
    }
    pub(super) fn steps(&self) -> Vec<Press> {
        let Some(r) = &self.w().beside.run else {
            return if self.w().beside.begins {
                vec![]
            } else {
                vec![press(self.t("Run this file (F5)", "شغّل هذا الملف (F5)"), "play", "debug")]
            };
        };
        let end = || press(self.t("End it (Shift F5)", "أنهِه (Shift F5)"), "stop", "debug-end");
        match r.now().stage {
            Stage::Stopped { .. } => vec![
                press(self.t("Go on (F5)", "كمّل (F5)"), "play", "debug"),
                press(self.t("The next line (F10)", "السطر التالي (F10)"), "over", "over"),
                press(self.t("Into what is called (F11)", "ادخل فيما يُستدعى (F11)"), "into", "into"),
                press(self.t("Out of it (Shift F11)", "اخرج منه (Shift F11)"), "outof", "outof"),
                end(),
            ],
            Stage::Ended(_) => vec![press(self.t("Run it again (F5)", "شغّله مرة ثانية (F5)"), "play", "debug")],
            _ => vec![press(self.t("Stop it here", "وقفه هنا"), "pause", "pause"), end()],
        }
    }
    /// The line this file stands at.
    pub(super) fn stands(&self, rel: &str) -> Option<usize> {
        let n = self.w().beside.run.as_ref()?.now();
        if !matches!(n.stage, Stage::Stopped { .. }) {
            return None;
        }
        n.frames.get(self.w().beside.frame).filter(|f| f.rel.as_deref() == Some(rel)).map(|f| f.line)
    }
    pub(super) fn ask_value(&mut self, words: &str) {
        let (Some(s), text) = (self.w().beside.run.clone(), words.trim().to_string()) else { return };
        if text.is_empty() {
            return;
        }
        let frame = s.now().frames.get(self.w().beside.frame).map(|f| f.id);
        let (desk, room) = (self.desk.clone(), self.w().room.clone());
        self.desk.run().spawn(async move {
            let r = s.value(&text, frame).await;
            let said = match r {
                Ok(v) | Err(v) => format!("› {text}\n{v}\n"),
            };
            back(&desk, move |b| {
                if let Some(w) = b.works.iter_mut().find(|w| w.room == room) {
                    w.low.asked += &said;
                    b.debug_told(&room);
                }
            });
        });
    }

    // ---- the quick chooser ----
    pub(super) fn choose(&mut self, c: Chooser) {
        self.quiet();
        self.chooser = Some(c);
        let t = self.chooser.as_ref().map_or(String::new(), |c| c.text.clone());
        self.code(|c| c.set_choose_text(t.as_str().into()));
        self.again |= FOOT;
    }
    pub(super) fn choose_typed(&mut self, text: &str) {
        let Some(c) = &mut self.chooser else { return };
        c.text = text.into();
        c.now = 0;
        let q = text.trim().to_lowercase();
        let free = matches!(
            c.what,
            What::Line | What::Name | What::NewBranch | What::NewFile | What::NewFolder | What::NewName | What::Package
        );
        if !free {
            let mut l: Vec<(i32, usize)> = c
                .all
                .iter()
                .enumerate()
                .filter_map(|(i, x)| Some((if q.is_empty() { 0 } else { fits(&x.name, &q)? }, i)))
                .collect();
            l.sort_unstable();
            c.shown = l.into_iter().map(|x| x.1).take(300).collect();
        }
        self.again |= FOOT;
    }
    fn choose_file(&mut self) {
        let hint = self.t("The name of a file, or some of it", "اسم الملف، أو جزء منه");
        self.choose(Chooser { note: self.t("Looking…", "أشوف…"), ..Chooser::new(What::File, hint, vec![]) });
        let (root, room, desk) = (self.w().root.clone(), self.w().room.clone(), self.desk.clone());
        self.desk.run().spawn_blocking(move || {
            let l = files::every(&root, 40_000);
            back(&desk, move |b| {
                if b.w().room != room {
                    return;
                }
                let one = |r: &String| Leaf { icon: "file".into(), ..leaf(r.as_str(), cmd(&["open", r])) };
                let (all, none) =
                    (l.iter().map(one).collect(), b.t("There are no files here yet.", "ما فيه ملفات هنا بعد."));
                let Some(c) = b.chooser.as_mut().filter(|c| c.what == What::File) else { return };
                c.note = if l.is_empty() { none } else { String::new() };
                c.all = all;
                let t = c.text.clone();
                b.choose_typed(&t);
            });
        });
    }
    fn write_one(&mut self, what: What, hint: String, text: String, of: &str) {
        self.choose(Chooser { text, of: of.into(), ..Chooser::new(what, hint, vec![]) });
    }
    fn choose_take(&mut self) {
        let Some(c) = self.chooser.take() else { return };
        self.again |= FOOT;
        // the box that had the keys is gone
        self.take();
        let text = c.text.trim().to_string();
        let ok = match c.what {
            What::Line => {
                let mut n = text.split([':', ',', '،']).map(|x| x.trim().parse::<usize>().unwrap_or(0));
                let (line, at) = (n.next().unwrap_or(0), n.next().unwrap_or(1));
                if line > 0
                    && let Some(f) = self.file().filter(|f| f.reads())
                {
                    let l = line.min(f.doc.len()) - 1;
                    let p = f.doc.line(l).char_indices().nth(at.saturating_sub(1)).map_or(f.doc.line(l).len(), |x| x.0);
                    f.doc.folds.retain(|r| !(r.start < l && r.end > l));
                    f.doc.select(vec![Sel::at(pos(l, p))]);
                    self.reveal(true);
                }
                self.take();
                line > 0
            }
            What::NewFile | What::NewFolder => self.make(&text, c.what == What::NewFolder),
            What::NewName => self.move_to(&c.of, &text),
            What::NewBranch => {
                if git::good_branch(&text) {
                    self.switch(text, true);
                    true
                } else {
                    self.say(
                        self.t(
                            "Git does not take this name. No spaces, and none of ~^:?*[",
                            "Git ما يقبل هذا الاسم. بدون مسافات ولا ~^:?*[",
                        ),
                        true,
                    );
                    false
                }
            }
            What::Name => {
                self.rename(&text);
                true
            }
            What::Package => self.package(&text),
            _ => {
                if let Some(l) = c.shown.get(c.now).and_then(|i| c.all.get(*i)) {
                    let p: Vec<String> = l.id.split(CUT).map(String::from).collect();
                    self.act(&p);
                }
                true
            }
        };
        if !ok && self.chooser.is_none() {
            // what he wrote stays, to be corrected
            let c = Chooser { text: c.text, of: c.of, ..Chooser::new(c.what, c.hint, vec![]) };
            self.choose(c);
        }
    }
    /// Another editor, which is opened at the same line.
    fn editors() -> Vec<(&'static str, &'static str, PathBuf)> {
        let l = [
            ("code", "VS Code"),
            ("cursor", "Cursor"),
            ("windsurf", "Windsurf"),
            ("codium", "VSCodium"),
            ("zed", "Zed"),
            ("subl", "Sublime Text"),
        ];
        l.iter().filter_map(|(k, n)| Some((*k, *n, batriq_code::term::which(k)?))).collect()
    }
    fn open_outside(&mut self, rel: &str, with_: &str) {
        let l = Self::editors();
        if with_.is_empty() && l.len() > 1 && self.desk.prefs.text("code-other").is_empty() {
            let all =
                l.iter().map(|(k, n, _)| Leaf { icon: "out".into(), ..leaf(*n, cmd(&["outside", rel, k])) }).collect();
            return self.choose(Chooser::new(What::Editor, self.t("Open it in", "افتحه في"), all));
        }
        let his = if with_.is_empty() { self.desk.prefs.text("code-other") } else { with_.into() };
        if !with_.is_empty() {
            self.desk.prefs.set("code-other", json!(with_));
        }
        let Some((_, name, at)) = l.iter().find(|x| x.0 == his).or(l.first()) else {
            // Windows' own way: it is shown in its folder, and never started from here
            let p = self.w().root.join(rel);
            if let Err(e) = batriq_system::shell::reveal(&p) {
                self.say(e.to_string(), true);
            }
            return self.say(
                self.t("No other editor is here, so its folder was opened.", "ما فيه محرر ثاني هنا، ففتحت مجلده."),
                false,
            );
        };
        let line = self.w().files.get(rel).map_or(1, |f| f.doc.main().head.line + 1);
        let target = format!("{}:{line}", self.w().root.join(rel).display());
        // they come with a small script beside the program itself, and a name is never put in the line of a shell
        let own = at
            .parent()
            .and_then(Path::parent)
            .map(|d| d.join(format!("{}.exe", if his == "code" { "Code" } else { name })));
        let exe = own.filter(|p| p.exists()).unwrap_or_else(|| at.clone());
        if batriq_system::programs::stays_in(&format!("another editor {target}")) {
            return self.say(self.t(&format!("Opened in {name}."), &format!("انفتح في {name}.")), false);
        }
        let mut c = std::process::Command::new(&exe);
        match his.as_str() {
            "zed" | "subl" => c.arg(target),
            _ => c.arg("-g").arg(target),
        };
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        match c.spawn() {
            Ok(_) => self.say(self.t(&format!("Opened in {name}."), &format!("انفتح في {name}.")), false),
            Err(e) => self.say(e.to_string(), true),
        }
    }

    // ---- files that come, go and move ----
    fn make(&mut self, rel: &str, folder: bool) -> bool {
        let rel = rel.replace('\\', "/").trim_matches('/').to_string();
        let root = self.w().root.clone();
        // a project without a folder of its own gets it with its first file
        let r = std::fs::create_dir_all(&root).map_err(FileError::from).and_then(|()| files::make(&root, &rel, folder));
        match r {
            Ok(()) => {
                let mut up = rel.clone();
                while let Some((d, _)) = up.rsplit_once('/') {
                    up = d.to_string();
                    if !self.w().beside.open.contains(&up) {
                        self.wm().beside.open.push(up.clone());
                    }
                }
                self.read_beside();
                if folder {
                    self.wm().beside.open.push(rel);
                    self.read_beside();
                } else {
                    self.open(&rel, None);
                }
                true
            }
            Err(e) => {
                let e = self.why(&e);
                self.say(e, true);
                false
            }
        }
    }
    fn move_to(&mut self, from: &str, to: &str) -> bool {
        let to = to.replace('\\', "/").trim_matches('/').to_string();
        if from == to {
            return true;
        }
        if let Err(e) = files::rename(&self.w().root, from, &to) {
            let e = self.why(&e);
            self.say(e, true);
            return false;
        }
        // what is open of it goes with it
        self.remember();
        let new = |r: &str| -> Option<String> {
            if r == from {
                Some(to.clone())
            } else {
                r.strip_prefix(from).filter(|x| x.starts_with('/')).map(|x| format!("{to}{x}"))
            }
        };
        let dark = self.dark;
        let w = self.wm();
        let l: Vec<String> = w.files.keys().filter(|k| new(k).is_some()).cloned().collect();
        for r in l {
            if let (Some(mut f), Some(n)) = (w.files.remove(&r), new(&r)) {
                f.colours = Colours::new(&n, f.doc.len() * 40, dark);
                f.told = usize::MAX;
                w.tongues.closed(&r);
                w.files.insert(n, f);
            }
        }
        for p in &mut w.places {
            for t in &mut p.tabs {
                if let Some(n) = new(t) {
                    if let Some(s) = p.seen.remove(t) {
                        p.seen.insert(n.clone(), s);
                    }
                    *t = n;
                }
            }
        }
        for o in &mut w.beside.open {
            if let Some(n) = new(o) {
                *o = n;
            }
        }
        let stops: Vec<String> = w.stops.keys().filter(|k| new(k).is_some()).cloned().collect();
        for s in stops {
            if let (Some(l), Some(n)) = (w.stops.remove(&s), new(&s)) {
                w.stops.insert(n, l);
            }
        }
        w.loose = true;
        self.read_beside();
        self.again = ALL;
        true
    }
    fn take_away(&mut self, rel: &str) {
        let r = rel.to_string();
        let title = self.t(&format!("Take “{}” away?", last(rel)), &format!("أحذف «{}»؟", last(rel)));
        let text = self.t(
            "It goes out of the project, and is kept beside the app's data. The arrow over the files brings it back.",
            "يطلع من المشروع، ويبقى محفوظاً عند بيانات التطبيق. السهم فوق الملفات يرجّعه.",
        );
        let yes = self.t("Take it away", "احذفه");
        self.sure(title, text, yes, true, move |b| {
            let to = dir_of(&b.w().room)
                .join("kept")
                .join(chrono::Local::now().format("%Y%m%d-%H%M%S-%3f").to_string())
                .join(last(&r));
            let done = files::inside(&b.w().root, &r)
                .map_err(|e| e.to_string())
                .and_then(|from| away(&from, &to).map_err(|e| e.to_string()));
            if let Err(e) = done {
                return b.say(e, true);
            }
            b.wm().beside.taken = Some((r.clone(), to));
            let open: Vec<String> = b
                .w()
                .files
                .keys()
                .filter(|k| **k == r || k.strip_prefix(&r).is_some_and(|x| x.starts_with('/')))
                .cloned()
                .collect();
            for o in open {
                for k in (0..b.w().places.len()).rev() {
                    b.let_go(k, &o);
                }
            }
            b.read_beside();
        });
    }
    fn bring_back(&mut self) {
        let Some((rel, at)) = self.wm().beside.taken.take() else { return };
        let r = files::inside(&self.w().root, &rel).map_err(|e| e.to_string()).and_then(|to| {
            if to.exists() {
                Err(self.t("Something of this name is there already.", "فيه شيء بهذا الاسم من قبل."))
            } else {
                away(&at, &to).map_err(|e| e.to_string())
            }
        });
        match r {
            Ok(()) => self.say(self.t("It is back.", "رجع."), false),
            Err(e) => {
                self.wm().beside.taken = Some((rel, at));
                self.say(e, true);
            }
        }
        self.read_beside();
    }
    fn switch(&mut self, name: String, new: bool) {
        if !self.save_all() {
            return;
        }
        let said = name.clone();
        self.by_git(
            self.t("It goes to the other branch…", "ينتقل للفرع…"),
            move |root| async move { git::switch(&root, &name, new).await.map(|()| String::new()) },
            move |b, _| {
                b.say(b.t(&format!("You are on “{said}”."), &format!("أنت على فرع «{said}».")), false);
            },
        );
    }

    /// Says whether it was one of these.
    pub(super) fn act_side(&mut self, k: &str, p: &[String]) -> bool {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        let n = |i: usize| at(i).parse::<usize>().unwrap_or(0);
        match k {
            "part" => self.part(n(1)),
            "files" | "git" | "bug" => {
                let i = ["files", "", "git", "bug"].iter().position(|x| *x == k).unwrap_or(0);
                self.part(i);
            }
            "beside" => {
                self.code(|c| c.set_side(!c.get_side()));
                self.wm().loose = true;
            }
            "folder" => {
                let b = &mut self.wm().beside;
                match b.open.iter().position(|o| o == at(1)) {
                    Some(i) => drop(b.open.remove(i)),
                    None => b.open.push(at(1).into()),
                }
                self.wm().loose = true;
                self.follow_folder();
                self.again |= LIST;
            }
            "open-beside" => {
                if self.w().places.len() < 2 {
                    self.split(self.w().now);
                } else {
                    self.go_place(1 - self.w().now);
                }
                self.open(at(1), None);
            }
            "new-file" | "new-folder" => {
                let dir = if p.len() > 1 {
                    at(1).to_string()
                } else {
                    self.rel().and_then(|r| r.rsplit_once('/').map(|x| x.0.to_string())).unwrap_or_default()
                };
                let text = if dir.is_empty() { String::new() } else { format!("{dir}/") };
                let (what, hint) = if k == "new-file" {
                    (What::NewFile, self.t("The new file's name, with its folder", "اسم الملف الجديد، مع مجلده"))
                } else {
                    (What::NewFolder, self.t("The new folder's name", "اسم المجلد الجديد"))
                };
                self.write_one(what, hint, text, "");
            }
            "new-name" => self.write_one(
                What::NewName,
                self.t("Its new name, with its folder", "اسمه الجديد، مع مجلده"),
                at(1).into(),
                at(1),
            ),
            "take-away" => self.take_away(at(1)),
            "bring-back" => self.bring_back(),
            "copy-path" => self.copy(&self.w().root.join(at(1)).to_string_lossy()),
            "copy-text" => self.copy(at(1)),
            "reveal" => {
                if let Err(e) = batriq_system::shell::reveal(&self.w().root.join(at(1))) {
                    self.say(e.to_string(), true);
                }
            }
            "outside" => {
                let rel = if at(1).is_empty() { self.rel().unwrap_or_default() } else { at(1).into() };
                if there(&self.w().root, &rel) {
                    self.open_outside(&rel, at(2));
                }
            }
            "web" => {
                if let Err(e) = batriq_system::shell::web(at(1)) {
                    self.say(e.to_string(), true);
                }
            }
            // ---- the search ----
            "look-all" => {
                let t = self
                    .file()
                    .map(|f| (f.doc.main(), &f.doc))
                    .filter(|(s, _)| !s.empty() && s.from().line == s.to().line)
                    .map(|(s, d)| d.slice(s.from(), s.to()));
                if let Some(t) = t {
                    self.wm().beside.look = t;
                }
                self.act_side("look-again-all", &[]);
            }
            "look-again-all" => {
                let (a, b) = (self.w().beside.look.clone(), self.w().beside.with.clone());
                self.wm().beside.part = 1;
                self.code(|c| {
                    c.set_look(a.as_str().into());
                    c.set_look_with(b.as_str().into());
                    c.set_side(true);
                });
                self.look();
            }
            "look" => self.look(),
            "look-fold" => {
                let s = &mut self.wm().beside.shut;
                if !s.remove(at(1)) {
                    s.insert(at(1).into());
                }
                self.again |= LIST;
            }
            "look-out" => {
                let l = &mut self.wm().beside.found;
                match p.get(2).and_then(|x| x.parse::<usize>().ok()) {
                    Some(n) => l.iter_mut().filter(|f| f.rel == at(1)).for_each(|f| f.lines.retain(|l| l.line != n)),
                    None => l.retain(|f| f.rel != at(1)),
                }
                l.retain(|f| !f.lines.is_empty());
                self.again |= LIST;
            }
            "look-put" => {
                let (n, f) =
                    (self.w().beside.found.iter().map(|f| f.lines.len()).sum::<usize>(), self.w().beside.found.len());
                let (a, b) = (self.w().beside.look.clone(), self.w().beside.with.clone());
                let title = self.t(
                    &format!("Replace {} in {}?", self.lines(n), self.files(f)),
                    &format!("أستبدل {} في {}؟", self.lines(n), self.files(f)),
                );
                let text = self.t(
                    &format!("“{a}” becomes “{b}”, only in what the list shows. Each file is copied first."),
                    &format!("«{a}» يصير «{b}»، في المعروض بالقائمة فقط. وكل ملف تنحفظ له نسخة أولاً."),
                );
                let yes = self.t("Replace", "استبدل");
                self.sure(title, text, yes, false, Bench::look_put);
            }
            "look-undo" => self.look_undo(),
            // ---- git ----
            "git-again" => self.ask_git(),
            "git-begin" => self.by_git(
                self.t("It begins…", "يبدأ…"),
                |root| async move { git::begin(&root).await.map(|()| String::new()) },
                |_, _| {},
            ),
            "git-ready" | "git-unready" => {
                let on = k == "git-ready";
                let l: Vec<String> = if at(1).is_empty() {
                    let g = self.w().beside.git.iter().flat_map(|g| &g.files);
                    g.filter(|f| if on { f.open != '.' } else { f.ready != '.' }).map(|f| f.rel.clone()).collect()
                } else {
                    vec![at(1).into()]
                };
                self.by_git(
                    String::from("…"),
                    move |root| async move {
                        if on { git::ready(&root, &l).await } else { git::unready(&root, &l).await }
                            .map(|()| String::new())
                    },
                    |_, _| {},
                );
            }
            "git-back" => self.git_back(at(1)),
            "commit" => self.commit(),
            "branch" => {
                let (root, desk) = (self.w().root.clone(), self.desk.clone());
                self.desk.run().spawn(async move {
                    let l = git::branches(&root).await;
                    back(&desk, move |b| {
                        let one = |x: &git::Branch| Leaf {
                            icon: if x.now { "ok" } else { "dot" }.into(),
                            note: if x.far { b.t("on the server", "على الخادم") } else { String::new() }.into(),
                            ..leaf(x.name.as_str(), cmd(&["switch", &x.name]))
                        };
                        let mut all = vec![Leaf {
                            icon: "plus".into(),
                            ..leaf(b.t("A new branch from here…", "فرع جديد من هنا…"), "new-branch")
                        }];
                        all.extend(l.iter().map(one));
                        let hint = b.t("Which branch?", "أي فرع؟");
                        b.choose(Chooser::new(What::Branch, hint, all));
                    });
                });
            }
            "switch" => {
                if self.w().beside.git.as_ref().is_some_and(|g| g.branch != at(1)) {
                    self.switch(at(1).into(), false);
                }
            }
            "new-branch" => {
                self.write_one(What::NewBranch, self.t("The new branch's name", "اسم الفرع الجديد"), String::new(), "")
            }
            "git-more" => {
                let (root, desk) = (self.w().root.clone(), self.desk.clone());
                self.desk.run().spawn(async move {
                    let away = git::away(&root).await;
                    back(&desk, move |b| b.git_menu(away));
                });
            }
            "fetch" | "pull" => {
                if self.may_leave() {
                    let pull = k == "pull";
                    let done = if pull {
                        self.t("Taken.", "أخذت الجديد.")
                    } else {
                        self.t("Known now what is new there.", "عرفت وش الجديد هناك.")
                    };
                    self.by_git(
                        self.t("It asks the server…", "يسأل الخادم…"),
                        move |root| async move {
                            if pull { git::pull(&root).await } else { git::fetch(&root).await }.map(|()| String::new())
                        },
                        move |b, _| b.say(done, false),
                    );
                }
            }
            "push" => self.push(),
            // ---- a run that stops ----
            "debug" => self.debug(),
            "debug-end" => {
                if let Some(s) = self.w().beside.run.clone() {
                    self.desk.run().spawn(async move { s.end().await });
                }
            }
            "over" => self.step(Step::Over),
            "into" => self.step(Step::Into),
            "outof" => self.step(Step::Out),
            "pause" => self.step(Step::Wait),
            "stop-at" => {
                if let Some(rel) = self.rel()
                    && let Some(line) = self.file().filter(|f| f.writes()).map(|f| f.doc.main().head.line)
                {
                    self.stop_at(&rel, line);
                }
            }
            "stop-off" => self.stop_at(at(1), n(2)),
            "stops-off" => {
                let l: Vec<String> = std::mem::take(&mut self.wm().stops).into_keys().collect();
                l.iter().for_each(|r| self.tell_stops(r));
                self.wm().loose = true;
                self.again |= TEXT | LIST;
            }
            "frame" => {
                let i = n(1);
                self.wm().beside.frame = i;
                if let Some(s) = self.w().beside.run.clone()
                    && let Some(f) = s.now().frames.get(i).cloned()
                {
                    let id = f.id;
                    self.desk.run().spawn(async move { s.look_in(id).await });
                    if let Some(r) = f.rel {
                        self.open(&r, Some((pos(f.line, 0), pos(f.line, 0))));
                    }
                }
                self.again |= LIST | TEXT;
            }
            "value-open" => {
                let id = at(1).parse::<i64>().unwrap_or(0);
                let b = &mut self.wm().beside;
                if !b.opened.remove(&id) {
                    b.opened.insert(id);
                    if let Some(s) = b.run.clone() {
                        self.desk.run().spawn(async move { s.open(id).await });
                    }
                }
                self.again |= LIST;
            }
            // ---- the quick chooser ----
            "open-file" => self.choose_file(),
            "line" => self.write_one(What::Line, self.t("The number of the line", "رقم السطر"), String::new(), ""),
            "choose-shut" => {
                self.chooser = None;
                self.again |= FOOT;
                self.take();
            }
            "choose-up" | "choose-down" => {
                if let Some(c) = &mut self.chooser
                    && !c.shown.is_empty()
                {
                    let n = c.shown.len();
                    c.now = if k == "choose-up" { (c.now + n - 1) % n } else { (c.now + 1) % n };
                }
                self.again |= FOOT;
            }
            "choose-take" => self.choose_take(),
            "choose-this" => {
                if let Some(c) = &mut self.chooser {
                    c.now = n(1);
                }
                self.choose_take();
            }
            _ => return false,
        }
        true
    }
    fn git_menu(&mut self, away: Option<String>) {
        let g = self.w().beside.git.clone().unwrap_or_default();
        let (up, down) = (g.ahead, g.behind);
        let Some(to) = away.clone() else {
            let l = vec![(self.t("Close", "اقفل"), "x", "choose-shut".to_string())];
            self.choose(Chooser::few(
                self.t(
                    "This project has no server yet, so it is kept on this computer only.",
                    "هذا المشروع ما له خادم بعد، فهو محفوظ على هذا الجهاز فقط.",
                ),
                l,
            ));
            return;
        };
        self.wm().beside.away = away;
        let mut l = vec![
            (self.t(&format!("Send ({up})"), &format!("أرسل ({up})")), "out", "push".to_string()),
            (self.t(&format!("Take what is new ({down})"), &format!("خذ الجديد ({down})")), "save", "pull".into()),
            (self.t("Ask what is new, only", "شف الجديد فقط"), "find", "fetch".into()),
        ];
        if let Some(p) = page_of(&to) {
            l.push((self.t("Its page on GitHub", "صفحته على GitHub"), "out", cmd(&["web", &p])));
            let clean = g.branch.chars().all(|c| c.is_ascii_alphanumeric() || "/-_.".contains(c));
            if g.follows.is_some() && clean {
                l.push((
                    self.t("Ask to join this branch, on GitHub", "اطلب ضم هذا الفرع في GitHub"),
                    "people",
                    cmd(&["web", &format!("{p}/compare/{}?expand=1", g.branch)]),
                ));
            }
        }
        self.choose(Chooser::few(to, l));
    }
}
/// Moves it, on another drive too.
fn away(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    fn copy(a: &Path, b: &Path) -> std::io::Result<()> {
        if !a.is_dir() {
            return std::fs::copy(a, b).map(|_| ());
        }
        std::fs::create_dir_all(b)?;
        for e in std::fs::read_dir(a)? {
            let e = e?;
            copy(&e.path(), &b.join(e.file_name()))?;
        }
        Ok(())
    }
    copy(from, to)?;
    if from.is_dir() { std::fs::remove_dir_all(from) } else { std::fs::remove_file(from) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_name_is_found_by_some_of_it() {
        let l = ["src/total.js", "src/page/tools.js", "اقرأني.md"];
        let best = |q: &str| l.iter().filter_map(|n| Some((fits(n, q)?, *n))).min().map(|x| x.1);
        assert_eq!(best("tot"), Some("src/total.js"));
        assert_eq!(best("page tool"), Some("src/page/tools.js"));
        assert_eq!(best("ptj"), Some("src/page/tools.js"));
        assert_eq!(best("اقر"), Some("اقرأني.md"));
        assert_eq!(best("xyz"), None);
    }
    #[test]
    fn only_a_page_of_github_is_opened() {
        assert_eq!(page_of("https://github.com/a/b.git").as_deref(), Some("https://github.com/a/b"));
        assert_eq!(page_of("git@github.com:a/b-c.git").as_deref(), Some("https://github.com/a/b-c"));
        assert_eq!(page_of("https://github.com.evil.x/a/b"), None);
        assert_eq!(page_of("https://github.com/a/b?x=1"), None);
        assert_eq!(page_of(r"C:\there"), None);
    }
    #[test]
    fn what_is_taken_away_comes_back_whole() {
        let d = std::env::temp_dir().join(format!("batriq-away-{}", std::process::id()));
        std::fs::create_dir_all(d.join("a/b")).unwrap();
        std::fs::write(d.join("a/b/ملف.txt"), "س").unwrap();
        away(&d.join("a"), &d.join("kept/1/a")).unwrap();
        assert!(!d.join("a").exists());
        away(&d.join("kept/1/a"), &d.join("a")).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("a/b/ملف.txt")).unwrap(), "س");
        std::fs::remove_dir_all(d).unwrap();
    }
}
