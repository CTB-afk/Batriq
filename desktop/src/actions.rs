//! What every button does. A button says what it is by a few words with a sign between them; `cmd` puts them together.
use crate::desk::{Desk, Done, KEYS, LARGEST, lock, member};
use crate::frame::box_key;
use crate::pages::council::{HOURS, own_key};
use crate::pages::{Change, Marked, Over, away, board, history, home, is_picture, models, skills, staff};
use crate::rows::{CUT, cmd};
use crate::{keys, news, say, told};
use batriq_core::Read;
use batriq_core::model::Who;
use batriq_core::pack;
use batriq_core::scene::current;
use batriq_core::words::brief;
use batriq_engine::board::Place;
use batriq_engine::{FLOORS, Mode, SkillAct, TaskAct};
use batriq_runtime::{Bring, Build, Gather, Road};
use batriq_system::programs::stays_in;
use batriq_system::setup::{self, Step};
use batriq_system::{picture, shell};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn io(e: std::io::Error) -> String {
    e.to_string()
}
/// What a text file may be called, when he brings a skill from one.
const TEXTS: [&str; 14] =
    ["md", "markdown", "txt", "text", "json", "yaml", "yml", "csv", "html", "htm", "rst", "org", "mdc", "prompt"];
const PACKED: [&str; 3] = ["zip", "rar", "7z"];
const PICTURES: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

fn ending(p: &Path) -> String {
    p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default()
}
/// The text files under a folder. What git or a package manager put there is not his.
fn under(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(l) = std::fs::read_dir(dir) else { return };
    let mut l: Vec<_> = l.flatten().collect();
    l.sort_by_key(std::fs::DirEntry::file_name);
    for e in l {
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() && ![".git", "node_modules"].iter().any(|x| e.file_name() == *x) {
            under(&e.path(), out);
        } else if kind.is_file() && out.len() < 1000 {
            out.push(e.path());
        }
    }
}
/// Copies his data, without the sign-ins of the websites, without the keys, which open on this computer only, and without the database, which is
/// copied by itself.
fn copy_all(from: &Path, to: &Path, top: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let name = e.file_name().to_string_lossy().into_owned();
        if top
            && (["sites", "window", "copies", "logs", "versions", "accounts", "update.json"].contains(&name.as_str())
                || name.contains(".db")
                || name == batriq_system::vault::FILE)
        {
            continue;
        }
        let kind = e.file_type()?;
        if kind.is_dir() {
            copy_all(&e.path(), &to.join(&name), false)?;
        } else if kind.is_file() {
            std::fs::copy(e.path(), to.join(&name))?;
        }
    }
    Ok(())
}
fn told_wait(l: batriq_core::words::Lang, n: i64) -> String {
    crate::say!(l, "Too many tries. Wait {n} seconds.", "محاولات كثيرة. انتظر {n} ثانية.")
}
/// What came with the app. It is inside the program: its file alone is enough.
pub static CAME_WITH: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/came-with"));
/// A program or a folder that came with the app: beside the program, or in the project while it is being made.
pub fn beside(name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.parent()?.join(name);
    if exe.exists() {
        return Some(exe);
    }
    #[cfg(debug_assertions)]
    if let Some(dev) = Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(|d| d.join(name)).filter(|d| d.exists()) {
        return Some(dev);
    }
    None
}

/// In trials alone, and never in what is released: which buttons were pressed, so that the ones nobody tries are known.
pub(crate) fn note_press(what: &str) {
    #[cfg(debug_assertions)]
    if std::env::var_os("BATRIQ_FAKE").is_some()
        && let Some(d) = std::env::var_os("BATRIQ_DATA")
        && let Ok(mut f) =
            std::fs::OpenOptions::new().create(true).append(true).open(PathBuf::from(d).join("pressed.txt"))
    {
        let _ = std::io::Write::write_all(&mut f, format!("{what}\n").as_bytes());
    }
    #[cfg(not(debug_assertions))]
    let _ = what;
}

impl Desk {
    /// Something was pressed.
    pub fn act(&self, id: &str) {
        let parts: Vec<String> = id.split(CUT).map(String::from).collect();
        note_press(&parts[0]);
        // behind the lock nothing works but the lock itself
        if self.ui().locked && !["unlock", "min", "stop-all"].contains(&parts[0].as_str()) {
            return;
        }
        let me = self.clone();
        // what only changes the window is done before anything else can be pressed
        if self.at_once(&parts) {
            return self.paint();
        }
        self.perform(async move { me.go(&parts).await });
    }
    /// Begins with this one, its address and name in the boxes.
    fn adding(&self, link: batriq_core::link::Link) {
        self.kept().write("lm-url", &link.url);
        self.kept().write("lm-name", &link.name);
        self.kept().clean(&["lm-key", models::FIND]);
        self.ui().adding = Some(models::Adding { link, ..Default::default() });
        self.paint();
    }
    /// With what he wrote in the boxes.
    fn written_link(&self, mut link: batriq_core::link::Link) -> batriq_core::link::Link {
        if (link.maker.own() && !link.maker.cli()) || link.maker == batriq_core::link::Maker::Custom {
            link.url = self.kept().text("lm-url");
        }
        link.name = self.kept().text("lm-name").trim().chars().take(40).collect();
        link
    }
    /// In the start box, with the first place he is to fill in chosen for him.
    pub(crate) fn put_idea(&self, text: &str) {
        let at = text.find('…').unwrap_or(text.len()) as i32;
        let to = if at as usize == text.len() { at } else { at + '…'.len_utf8() as i32 };
        let text = text.to_string();
        self.with_app(move |app| app.invoke_put_idea(text.as_str().into(), at, to));
    }
    /// Why not, said beside the box he wrote in.
    fn refuse(&self, why: String) -> Done {
        self.ui().lock_says = why;
        Ok(None)
    }
    fn at_once(&self, p: &[String]) -> bool {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        let n = || at(1).parse::<usize>().unwrap_or(0);
        if self.on_talk(p) {
            return true;
        }
        match at(0) {
            "draw" => {}
            "reply-off" => self.drop_reply(),
            "go" => self.goto(at(1)),
            "code" => crate::code::act(&p[1..]),
            "st" => self.on_studio(&p[1..]),
            "net" => self.on_net(&p[1..]),
            "to-net" => self.show_in_net(at(1)),
            "aide" => crate::code::aide(self, &p[1..]),
            "space" => {
                if !self.ui().room.is_empty() {
                    self.goto(["room", "code", "studio", "net"][n().min(3)]);
                }
            }
            "to-member" => {
                self.goto("team");
                self.ui().look = Some(at(1).into());
                self.paint();
            }
            "room" => self.open_room(at(1)),
            "tab" => {
                self.ui().tab = n();
                self.show_plan();
            }
            "side" => {
                self.ui().side = at(1) == "on";
                self.paint();
            }
            "part" => {
                self.ui().lock_says.clear();
                self.kept().typed(home::FIND, "");
                self.ui().settings = n();
            }
            "part-of" => {
                self.ui().tab = n();
                self.goto("room");
                self.show_plan();
            }
            "log-of" => {
                self.kept().open("log", true);
                self.ui().tab = 1;
                self.goto("room");
                self.show_plan();
            }
            // for the whole project commands are hard to undo, so what they mean is read first
            "rule" if at(1) == "commands" && at(2).is_empty() && at(3) == "0" && at(4) != "said" => {
                let now = self.engine().see(|r| {
                    r.get(&self.ui().room).and_then(|x| x.rights.rules.get(&batriq_core::model::Op::Commands).copied())
                });
                if now == Some(batriq_core::model::Rule::Allow) {
                    return true;
                }
                self.ask_first(
                    self.t("Commands without asking, in this project", "أوامر بدون سؤال، في هذا المشروع"),
                    self.t(
                        "The members will run any command on this computer while they work here, and can read, change and delete any file your account reaches. We ask them to stay in the project's folder, and nothing forces them to.",
                        "يشغّل الأعضاء أي أمر على جهازك وقت شغلهم هنا، ويقدرون يقرؤون ويغيّرون ويحذفون أي ملف يوصل له حسابك. نطلب منهم البقاء في مجلد المشروع، وما فيه شيء يمنعهم.",
                    ),
                    self.t("I understand, allow it", "فهمت، اسمح"),
                    "risk",
                    cmd(&["rule", "commands", "", "0", "said"]),
                );
            }
            "lock-now" => self.lock_now(),
            "flip" => self.kept().typed(at(1), if at(2) == "on" { "1" } else { "" }),
            "st-new" | "st-edit" => {
                let new = || batriq_core::staff::Staff { by: Some(Who::Claude), ..Default::default() };
                let l = self.engine().see(|r| staff::drafts(r, &r.one_of(at(1)).cloned().unwrap_or_else(new)));
                self.goto(&if at(0) == "st-new" { "staff/edit".to_string() } else { format!("staff/edit/{}", at(1)) });
                l.iter().for_each(|(k, v)| self.kept().write(k, v));
            }
            "cr-new" | "cr-edit" => {
                let x = self.engine().see(|r| r.set.crews.iter().find(|x| x.id == at(1)).cloned()).unwrap_or_default();
                let lead = self.engine().see(|r| r.staff().iter().position(|s| Some(&s.id) == x.lead.as_ref()));
                self.goto(&if x.id.is_empty() { "staff/crew".to_string() } else { format!("staff/crew/{}", x.id) });
                self.kept().write(&format!("{}name", staff::TEAM), &x.name);
                self.kept().write(&format!("{}lead", staff::TEAM), &lead.map_or(0, |i| i + 1).to_string());
                x.staff.iter().for_each(|s| self.kept().typed(&format!("{}s-{s}", staff::TEAM), "1"));
            }
            "map" => {
                self.ui().playing = false;
                self.goto(&format!("map/{}", at(1)));
            }
            "map-to" => {
                self.ui().playing = false;
                self.kept().typed(crate::pages::map::AT, at(1));
            }
            "meet-open" => {
                let id = self.room();
                let l = self.engine().see(|r| staff::seats(r, &id));
                let here = self.engine().see(|r| r.get(&id).map(|x| x.staff.clone()).unwrap_or_default());
                self.goto("meet");
                // the members come, and whoever works in this project
                for (s, ..) in l.iter().filter(|x| Who::read(&x.0).is_some() || here.contains(&x.0)).take(8) {
                    self.kept().typed(&format!("{}s-{s}", staff::MEET), "1");
                }
            }
            "lm-new" | "lm-edit" => {
                let link = self.engine().see(|r| r.link(at(1)).cloned());
                let link = link.unwrap_or_else(|| {
                    models::blank(
                        batriq_core::link::Maker::ALL
                            .into_iter()
                            .find(|m| m.name() == at(2))
                            .unwrap_or(batriq_core::link::Maker::Ollama),
                    )
                });
                self.goto("models/add");
                self.adding(link);
            }
            "lm-where" => self.adding(models::blank(models::makers(n() == 0)[0])),
            "lm-maker" => {
                let own = self.ui().adding.as_ref().is_none_or(|a| a.link.maker.own());
                self.adding(models::blank(models::makers(own).get(n()).copied().unwrap_or_default()));
            }
            // where his words will go is said before it is so
            "lm-seat" | "lm-light" | "lm-stand"
                if p.last().is_some_and(|x| x != "said")
                    && self.engine().see(|r| models::meant(r, p).is_some_and(|x| !x.here())) =>
            {
                let l = self.lang();
                let Some(x) = self.engine().see(|r| models::meant(r, p).cloned()) else { return true };
                let (name, host) = (x.label(), x.host());
                let title = crate::say!(l, "Send to {name}?", "ترسل إلى {name}؟");
                let text = crate::say!(
                    l,
                    "Its turns go to {host}: the request, the plan, and the text of the files they need. It costs on your account there.\nOnly in the projects whose plan allows outside services. The others stay as they are.",
                    "أدواره تروح إلى {host}: الطلب والخطة ونص الملفات اللي يحتاجها. والتكلفة على حسابك هناك.\nفقط في المشاريع اللي سمحت لها بالخدمات الخارجية من صفحة الخطة. والباقي يبقى مثل ما هو."
                );
                let mut then: Vec<&str> = p.iter().map(String::as_str).collect();
                then.push("said");
                let yes = l.t("Agree", "موافق").to_string();
                self.ask_first(title, text, yes, "", cmd(&then));
            }
            "lm-quiz" if at(2) != "said" && self.engine().see(|r| r.link(at(1)).is_some_and(|x| !x.here())) => {
                let l = self.lang();
                let host = self.engine().see(|r| r.link(at(1)).map(|x| x.host())).unwrap_or_default();
                self.ask_first(
                    l.t("Test it with three questions?", "تختبره بثلاثة أسئلة؟").into(),
                    crate::say!(
                        l,
                        "Three short made-up questions go to {host}, with nothing of yours in them. They count on your account there.",
                        "تروح ثلاثة أسئلة قصيرة مصنوعة إلى {host}، وما فيها شيء يخصك. وتنحسب على حسابك هناك."
                    ),
                    l.t("Test it", "اختبره").into(),
                    "",
                    cmd(&["lm-quiz", at(1), "said"]),
                );
            }
            "lm-reach" if n() == 2 && at(2) != "said" => {
                let l = self.lang();
                let far = self.engine().see(|r| {
                    let far = r.set.links.iter().filter(|x| !x.here());
                    far.map(|x| format!("{} · {}", x.label(), x.host())).collect::<Vec<_>>()
                });
                let what = l.t(
                    "What is sent for a turn: your request, the plan, and the text of the files it needs. It costs on your account there.",
                    "يُرسل مع كل دور: طلبك والخطة ونص الملفات اللي يحتاجها. والتكلفة على حسابك هناك.",
                );
                let none = l.t("No outside service is added yet.", "ما أضفت خدمة خارجية بعد.");
                let far = if far.is_empty() { none.to_string() } else { far.join("\n") };
                self.ask_first(
                    l.t(
                        "Let this project's data go to the services you added?",
                        "تسمح بإرسال بيانات هذا المشروع للخدمات اللي أضفتها؟",
                    )
                    .into(),
                    format!("{far}\n{what}"),
                    l.t("Allow it for this project", "اسمح لهذا المشروع").into(),
                    "",
                    cmd(&["lm-reach", "2", "said"]),
                );
            }
            "log-kind" | "files-view" => self.kept().typed(at(0), at(1)),
            "files-of" => {
                self.kept().typed("files-view", "1");
                self.ui().tab = 3;
                self.goto("room");
                self.show_plan();
            }
            "pin" => crate::names::pin(&self.prefs, at(1), at(2) == "on"),
            "rename" => {
                self.kept().clean(&["rename"]);
                self.ui().over = Some(Over::Rename(at(1).into()));
            }
            "rename-save" => {
                // nothing written means the name that is there
                if let Some(t) = self.kept().draft("rename") {
                    crate::names::rename(&self.prefs, at(1), &t);
                }
                self.kept().clean(&["rename"]);
                self.ui().over = None;
            }
            "rename-off" => {
                crate::names::rename(&self.prefs, at(1), "");
                self.kept().clean(&["rename"]);
                self.ui().over = None;
            }
            "tags" => {
                self.kept().clean(&["tags"]);
                self.ui().over = Some(Over::Tags(at(1).into()));
            }
            board::VIEW => self.prefs.set(board::VIEW, json!(n())),
            "tag-pick" => {
                let l = self.engine().see(|r| {
                    let mut l: Vec<String> =
                        r.list().into_iter().filter(|g| !g.archived).flat_map(|g| g.tags).collect();
                    l.sort_unstable();
                    l.dedup();
                    l
                });
                let tag = n().checked_sub(1).and_then(|i| l.get(i).cloned()).unwrap_or_default();
                self.kept().typed(board::TAG, &tag);
            }
            "arrange" => {
                self.kept().clean(&["place-accept", "frame-name"]);
                let firsts = self.engine().see(|r| board::firsts(r, at(2)));
                self.ui().over = Some(Over::Place(board::Placing { room: at(1).into(), task: at(2).into(), firsts }));
            }
            "after-pick" => {
                let l = self.engine().see(|r| board::firsts(r, ""));
                let one = at(2).parse::<usize>().unwrap_or(0).checked_sub(1).and_then(|i| l.into_iter().nth(i));
                let (room, task) = one.map_or(Default::default(), |x| (x.0, x.1));
                self.kept().typed(&format!("{}-after", at(1)), &task);
                self.kept().typed(&format!("{}-after-room", at(1)), &room);
            }
            "frame-use" => {
                let i = at(2).parse::<usize>().unwrap_or(0);
                self.kept().typed(&format!("{}-frame", at(1)), at(2));
                let f = i.checked_sub(1).and_then(|i| self.engine().see(|r| r.set.frames.get(i).cloned()));
                if let Some(f) = f {
                    self.kept().write(&format!("{}-accept", at(1)), &f.accept.join("\n"));
                    self.write_box(Some(f.text));
                }
            }
            "frame-begin" => {
                let i = self.engine().see(|r| r.set.frames.iter().position(|f| f.id == at(1)));
                if let Some(i) = i {
                    self.goto("start");
                    self.kept().open("start-opts", true);
                    return self.at_once(&["frame-use".into(), "start".into(), (i + 1).to_string()]);
                }
            }
            "ask-shown" => {
                let mut off: Vec<String> = home::hidden_asks(&self.prefs);
                off.retain(|x| x != at(1));
                if at(2) != "on" {
                    off.push(at(1).into());
                }
                self.prefs.set("asks-off", json!(off));
            }
            "shut" => self.ui().over = None,
            "fold" => self.kept().open(at(1), at(2) == "on"),
            "sure" => self.ask_first(
                at(1).into(),
                at(2).into(),
                at(3).into(),
                if at(4) == "risk" { "risk" } else { "" },
                p[5.min(p.len())..].join(&CUT.to_string()),
            ),
            "yes" => {
                let then = match self.ui().over.take() {
                    Some(Over::Sure { then, .. }) => then,
                    _ => return true,
                };
                self.act(&then);
            }
            "leave" => self.ui().over = Some(Over::Leave),
            "hours" => self.kept().typed("away-hours", &HOURS.get(n()).copied().unwrap_or(0).to_string()),
            "when" => self.kept().typed(at(1), at(2)),
            "area" => {
                let area =
                    batriq_core::skills::areas().keys().nth(at(2).parse().unwrap_or(0)).cloned().unwrap_or_default();
                self.kept().typed(&format!("{}-area", at(1)), &area);
            }
            "mark-of" => {
                let key = at(1);
                // the other half is written too, so both stay as he sees them
                for f in ["icon", "hue"] {
                    let k = format!("{key}-{f}");
                    if self.kept().draft(&k).is_none() {
                        let n = self.ctx(|c| skills::face_now(c, self.kept(), key, f));
                        self.kept().typed(&k, &n.to_string());
                    }
                }
                self.kept().typed(&format!("{key}-{}", at(2)), at(3));
            }
            "skill-start" => {
                let x = skills::STARTS[n().min(skills::STARTS.len() - 1)][usize::from(self.t("en", "ar") == "ar")];
                for (f, v) in [("name", x.0), ("area", x.1), ("when", x.2), ("steps", x.3), ("avoid", x.4)] {
                    self.kept().write(&format!("new-{f}"), v);
                }
            }
            "skill-lacks" => {
                self.kept().typed(
                    &format!("{}-area", at(1)),
                    &self.kept().draft(&format!("{}-area", at(1))).unwrap_or("design".into()),
                );
                self.say(self.t("Fill in what is marked first.", "كمّل الناقص المكتوب تحت الخانات أول."), true);
            }
            "topic-past" => {
                let id =
                    n().checked_sub(1).and_then(|i| self.engine().see(|r| r.skills.past.get(i).map(|x| x.id.clone())));
                self.kept().typed("topic-past", &id.unwrap_or_default());
            }
            "pick" => {
                self.kept().clean(&[at(1)]);
                self.ui().picks.insert(at(1).into(), at(2).parse().unwrap_or(0));
            }
            "to" => {
                let mut ui = self.ui();
                ui.to.retain(|m| m != at(1));
                // somebody has to answer
                if at(2) == "on" || ui.to.is_empty() {
                    ui.to.push(at(1).into());
                }
            }
            "news-clear" => self.prefs.set(news::NEWS, Value::Null),
            "learn" => {
                let mut l = self.prefs.get(news::TRIED).as_array().cloned().unwrap_or_default();
                if !l.iter().any(|x| x == at(1)) {
                    l.push(json!(at(1)));
                    self.prefs.set(news::TRIED, json!(l));
                }
                if let Some(id) = news::does(at(1)) {
                    self.act(&id);
                }
            }
            "to-keys" | "to-look" => {
                self.ui().settings = if at(0) == "to-keys" { 6 } else { 1 };
                self.kept().typed(home::FIND, "");
                self.goto("settings");
            }
            // what the window itself does, chosen by its name
            "key" => {
                let id = at(1).to_string();
                self.with_app(move |a| a.invoke_do_key(id.as_str().into()));
            }
            "key-change" => {
                self.ui().lock_says.clear();
                self.ui().over = Some(Over::Key(at(1).into()));
            }
            "key-take" => self.take_key(at(1)),
            "key-back" | "key-none" => {
                let of = if at(1).is_empty() {
                    Value::Null
                } else {
                    keys::with(&self.prefs.get(KEYS), at(1), (at(0) == "key-none").then_some(""))
                };
                self.prefs.set(KEYS, of);
                self.ui().over = None;
                self.dressed();
            }
            "beside" => {
                let on = !self.ui().apart;
                self.apart(on);
            }
            "apart-of" => {
                self.stay_with(Some(at(1).into()));
                if !self.ui().apart {
                    self.apart(true);
                }
            }
            // only what is in the second window changes: the first does not open its own
            "tab-apart" => self.ui().tab = n(),
            "opt" => self.prefs.set(at(1), json!(at(2) == "on")),
            "notify" | "keep-open" => self.prefs.set(at(0), json!(at(1) == "on")),
            "network" => {
                self.prefs.set("network", json!(at(1) == "on"));
                self.dressed();
            }
            "edit" => {
                self.ui().edit = Some(at(1).into());
                self.ui().tab = 0;
            }
            "edit-off" => {
                let id = self.ui().edit.take();
                self.kept().clean(&[&format!("edit-{}", id.unwrap_or_default())]);
            }
            "note-edit" => self.ui().note = Some(at(1).into()),
            "note-off" => self.ui().note = None,
            "notes-off" => self.ui().notes_in = None,
            "mem-scope-pick" => {
                let l = self.engine().see(|r| r.recall().projects);
                let key = n().checked_sub(1).and_then(|i| l.get(i)).map_or(String::new(), |p| p.0.clone());
                self.kept().typed(crate::pages::recall::SCOPE, &key);
            }
            "by-hand" => {
                self.ui().by_hand.insert(at(1).into());
            }
            "back-seen" => self.ui().back = None,
            "since-off" => {
                let mut ui = self.ui();
                ui.since = None;
                if ui.path.first().is_some_and(|p| p == "since") {
                    ui.path = vec!["start".into()];
                }
            }
            "came" => {
                self.open_room(at(1));
                if let Ok(tab) = at(2).parse() {
                    self.ui().tab = tab;
                    self.show_plan();
                }
            }
            "to-hours" => {
                self.goto("settings");
                self.ui().settings = 2;
            }
            crate::pages::steer::WAY => crate::pages::steer::set_way(self.kept(), at(1), at(2)),
            crate::pages::steer::TO => {
                let i = at(1).parse::<usize>().unwrap_or(0);
                let id = self.ui().room.clone();
                let team = self.engine().see(|r| r.get(&id).map(|x| x.team.clone())).unwrap_or_default();
                let to = i.checked_sub(1).and_then(|i| team.get(i)).map_or("", |m| m.id());
                self.kept().typed(crate::pages::steer::TO, to);
            }
            "kind" => {
                let i = at(2).parse::<usize>().unwrap_or(1).min(3);
                if i < 2 {
                    self.prefs.set("previewFirst", json!(i == 1));
                }
                self.kept().typed(&format!("{}-mode", at(1)), away::KINDS[i]);
            }
            "folder-off" => {
                let mut ui = self.ui();
                (ui.start.folder, ui.start.known) = (None, None);
            }
            "skill-tab" => self.goto(skills::tab_path(n())),
            "skill-area" => {
                let area = self.engine().see(|r| skills::area_at(r, n()));
                self.ui().area = area;
            }
            "form-off" => {
                let keys = skills::form_keys(at(1));
                self.kept().clean(&keys.iter().map(String::as_str).collect::<Vec<_>>());
                self.goto(at(2));
            }
            "mate" => {
                let mut team = self.ctx(home::starters);
                if team.iter().any(|m| m == at(1)) {
                    if team.len() == 1 {
                        self.say(self.t("Leave one member at least.", "اترك عضواً واحداً على الأقل."), true);
                        return true;
                    }
                    team.retain(|m| m != at(1));
                } else {
                    team.push(at(1).into());
                }
                self.prefs.set("team", json!(team));
            }
            "start-model" => {
                let id = self.ctx(|c| {
                    home::models_here(c, at(1)).get(at(2).parse::<usize>().unwrap_or(0)).and_then(|m| m.0.clone())
                });
                self.ui().start.models.insert(at(1).into(), id.unwrap_or_default());
            }
            "example" => {
                let Some(a) = home::ASKS.get(n()) else { return true };
                let text = self.lang().t(a.text.0, a.text.1).to_string();
                if a.folder && self.ui().start.folder.is_none() {
                    self.say(
                        self.t(
                            "Choose your project's folder with the button under the box, so they read its files.",
                            "اختر مجلد مشروعك من الزر تحت الصندوق ليقرؤوا ملفاته.",
                        ),
                        false,
                    );
                }
                self.typed(home::IDEA, &text);
                self.put_idea(&text);
            }
            "look-in" => {
                let (path, key) =
                    if at(1) == "skills" { ("skills/ready", skills::FIND) } else { ("projects", home::SEARCH) };
                self.goto(path);
                self.kept().write(key, at(2));
            }
            "look" | "motion" | "size" | "hue" | "dense" | "faces" | "font" | "simple" | "panel-near" | "begin" => {
                let names = home::looks(at(0));
                self.prefs.set(
                    at(0),
                    match at(0) {
                        "dense" | "simple" | "panel-near" => json!(n() == 1),
                        "faces" => json!(at(1) == "on"),
                        _ => json!(names.get(n()).unwrap_or(&names[0])),
                    },
                );
                self.dressed();
            }
            "reset" => {
                for k in home::keys_of(n()) {
                    self.prefs.set(k, Value::Null);
                }
                self.dressed();
                self.say(self.t("This section is back to how it came.", "رجع هذا القسم لوضعه الأصلي."), false);
            }
            "language" => self.set_language(n() == 0),
            _ => return false,
        }
        true
    }
    /// The look, after something of it changed.
    pub fn dressed(&self) {
        let me = self.clone();
        self.with_app(move |a| {
            me.wear(a);
            me.paint();
        });
    }
    /// The key he pressed for what he is changing, or why it cannot be.
    fn take_key(&self, key: &str) {
        let Some(Over::Key(id)) = self.ui().over.clone() else { return };
        let l = self.lang();
        let why = match keys::give(&self.prefs.get(KEYS), &id, key) {
            Ok(his) => {
                self.prefs.set(KEYS, his);
                self.ui().over = None;
                return self.dressed();
            }
            Err(keys::No::NotOne) => self.t(
                "Hold Ctrl or Alt with a letter, or press one of the F keys.",
                "اضغط Ctrl أو Alt مع حرف، أو واحد من أزرار F.",
            ),
            Err(keys::No::Windows) => say!(
                l,
                "{key} belongs to writing or to Windows. Choose another.",
                "{key} محجوز للكتابة أو لويندوز. اختر غيره."
            ),
            Err(keys::No::Has(w)) => {
                let name = w.name(l);
                say!(l, "{key} is used for “{name}”. Choose another.", "{key} مستخدم لـ«{name}». اختر غيره.")
            }
        };
        self.ui().lock_says = why;
    }
    pub fn room(&self) -> String {
        self.ui().room.clone()
    }
    pub(crate) fn task(&self, task: &str, a: TaskAct) -> Result<(), String> {
        let id = self.room();
        self.told(self.engine().act(|r| r.act(&id, task, a)))
    }
    /// Goes through the record of the map by itself, until its end or until he stops it.
    fn play(&self) {
        use crate::pages::map::{AT, EACH, count};
        let on = {
            let mut ui = self.ui();
            ui.playing = !ui.playing;
            ui.playing
        };
        if !on {
            return;
        }
        let n = self.ctx(count);
        let from = self.kept().text(AT).parse::<usize>().ok().filter(|i| i + 1 < n).unwrap_or(0);
        self.kept().typed(AT, &from.to_string());
        let me = self.clone();
        self.run().spawn(async move {
            loop {
                tokio::time::sleep(EACH).await;
                let here = {
                    let ui = me.ui();
                    ui.playing && ui.path.first().is_some_and(|p| p == "map")
                };
                let Some(i) = me.kept().text(AT).parse::<usize>().ok().filter(|_| here) else { break };
                if i + 1 >= me.ctx(count) {
                    break;
                }
                me.kept().typed(AT, &(i + 1).to_string());
                me.paint();
            }
            me.ui().playing = false;
            me.paint();
        });
    }
    fn skill(&self, a: SkillAct) -> Result<(), String> {
        self.told(self.engine().act(|r| r.skill(a)))
    }
    fn find(&self, name: &str) -> Result<PathBuf, String> {
        let id = self.room();
        let f = self.engine().see(|r| r.file_of(&id, name));
        f.filter(|f| f.exists()).ok_or_else(|| self.t("This file is not there any more.", "هذا الملف ما عاد موجود."))
    }
    /// A question that waits for a website, as it is saved.
    fn waiting(&self, turn: &str) -> Result<Value, String> {
        let id = self.room();
        let q = self
            .engine()
            .see(|r| r.get(&id)?.waiting.iter().find(|q| q.id == turn).and_then(|q| serde_json::to_value(q).ok()));
        q.ok_or_else(|| self.t("This is not waiting any more.", "هذا ما عاد ينتظر."))
    }
    /// One question from him about where a file is or goes.
    pub async fn choose(&self, kinds: &[&str]) -> Option<PathBuf> {
        if let Some(p) = self.said_to_pick() {
            return Some(p);
        }
        if stays_in(&format!("choose a file: {}", kinds.join(","))) {
            return None;
        }
        let mut d = rfd::AsyncFileDialog::new();
        if !kinds.is_empty() {
            d = d.add_filter(kinds.join(", "), kinds);
        }
        d.pick_file().await.map(|f| f.path().to_path_buf())
    }
    pub(crate) async fn save_as(&self, name: &str, data: Vec<u8>) -> Result<bool, String> {
        let safe: String =
            name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { ' ' } else { c }).collect();
        if let Some(p) = self.said_to_pick() {
            return tokio::fs::write(p, data).await.map_err(io).map(|()| true);
        }
        if stays_in(&format!("save {}", safe.trim())) {
            return Ok(false);
        }
        let Some(f) = rfd::AsyncFileDialog::new().set_file_name(safe.trim()).save_file().await else {
            return Ok(false);
        };
        tokio::fs::write(f.path(), data).await.map_err(io)?;
        Ok(true)
    }
    pub(crate) async fn choose_folder(&self) -> Option<PathBuf> {
        if let Some(p) = self.said_to_pick() {
            return Some(p);
        }
        if stays_in("choose a folder") {
            return None;
        }
        rfd::AsyncFileDialog::new().pick_folder().await.map(|f| f.path().to_path_buf())
    }
    /// The same for more than one file. A trial has them one on each line.
    pub(crate) async fn choose_many(&self, said: &str, kinds: &[&str]) -> Option<Vec<PathBuf>> {
        if let Some(p) = self.said_to_pick() {
            return Some(p.to_string_lossy().lines().map(PathBuf::from).collect());
        }
        if stays_in("choose files") {
            return None;
        }
        let mut d = rfd::AsyncFileDialog::new();
        if !kinds.is_empty() {
            d = d.add_filter(said, kinds);
        }
        Some(d.pick_files().await?.iter().map(|f| f.path().to_path_buf()).collect())
    }
    /// A trial with made-up members has nobody who could answer a window of Windows: it writes the answer beforehand, for one question.
    fn said_to_pick(&self) -> Option<PathBuf> {
        std::env::var_os("BATRIQ_FAKE")?;
        let f = self.engine().data().join("pick.txt");
        let p = std::fs::read_to_string(&f).ok()?;
        let _ = std::fs::remove_file(f);
        Some(PathBuf::from(p.trim()))
    }
    fn copied(&self, text: &str) -> Result<(), String> {
        crate::clip::set(text)
    }

    // ---- pictures ----
    async fn picture_file(&self, f: &Path) -> Result<Vec<u8>, String> {
        if tokio::fs::metadata(f).await.map_err(io)?.len() > LARGEST {
            return Err(self.t("The picture is larger than 25 MB.", "الصورة أكبر من 25 ميجابايت."));
        }
        tokio::fs::read(f).await.map_err(io)
    }
    /// A picture for a turn that draws.
    pub async fn give_picture(&self, room: &str, turn: &str, bytes: Vec<u8>) -> Result<(), String> {
        if bytes.len() as u64 > LARGEST {
            return Err(self.t("The picture is larger than 25 MB.", "الصورة أكبر من 25 ميجابايت."));
        }
        let bytes = if picture::png_size(&bytes).is_some() {
            bytes
        } else {
            tokio::task::spawn_blocking(move || picture::fit(bytes, None)).await.map_err(|e| e.to_string())??.0
        };
        self.told(self.engine().image(room, turn, bytes).await)
    }
    /// A picture he chose, pasted or dropped: for the one turn that draws, otherwise with his next request.
    pub async fn take_picture(&self, bytes: Vec<u8>, in_box: bool, fresh: bool) -> Done {
        if bytes.len() as u64 > LARGEST {
            return Err(self.t("The picture is larger than 25 MB.", "الصورة أكبر من 25 ميجابايت."));
        }
        if fresh {
            let kind = batriq_core::project::image_type(&bytes).unwrap_or("png");
            let f = std::env::temp_dir().join(format!("batriq-{}.{kind}", batriq_core::words::now()));
            tokio::fs::write(&f, bytes).await.map_err(io)?;
            self.ui().start.file = Some(f);
            return Ok(None);
        }
        let id = self.room();
        let draws: Vec<String> = self.engine().see(|r| {
            let l = r.get(&id).map(|x| serde_json::to_value(&x.waiting).unwrap_or_default()).unwrap_or_default();
            l.as_array()
                .into_iter()
                .flatten()
                .filter(|q| q.s("kind") == "draw")
                .map(|q| q.s("id").to_string())
                .collect()
        });
        if let ([one], false) = (&draws[..], in_box) {
            self.give_picture(&id, one, bytes).await?;
            return told!(self, "The picture arrived, and they are reviewing it now.", "وصلت الصورة، ويراجعونها الآن.");
        }
        let f = self.told(self.engine().see(|r| r.attach(&id, &bytes)))?;
        self.ui().image = Some(f);
        Ok(None)
    }
    /// What is copied now, when it is a picture.
    pub fn copied_picture() -> Option<Vec<u8>> {
        let mut c = crate::clip::whole()?;
        if let Ok(i) = c.get_image() {
            return picture::png(i.width as u32, i.height as u32, i.bytes.into_owned()).ok();
        }
        let l = c.get().file_list().ok()?;
        let f = l.into_iter().find(|f| PICTURES.contains(&ending(f).as_str()))?;
        std::fs::metadata(&f).ok().filter(|m| m.len() <= LARGEST)?;
        std::fs::read(f).ok()
    }
    pub async fn attach(&self, fresh: bool) -> Done {
        let Some(f) = self.choose(&PICTURES).await else { return Ok(None) };
        let b = self.picture_file(&f).await?;
        self.take_picture(b, true, fresh).await
    }
    /// A file he let go of over the window.
    pub async fn dropped(&self, f: PathBuf) -> Done {
        let first = self.ui().path.first().cloned().unwrap_or_default();
        if f.is_dir() && first == "start" {
            return self.use_folder(f);
        }
        if first == "studio" && PICTURES.contains(&ending(&f).as_str()) {
            return self.take_model(f).await;
        }
        if !PICTURES.contains(&ending(&f).as_str()) || !["start", "room"].contains(&first.as_str()) {
            return Err(self.t("Drop a picture here: PNG, JPEG or WebP.", "أفلت هنا صورة: PNG أو JPEG أو WebP."));
        }
        let b = self.picture_file(&f).await?;
        self.take_picture(b, false, first == "start").await
    }

    // ---- answers he brings ----
    /// Text that was copied on a website: whose answer is it?
    pub async fn paste_text(&self, text: String, turn: Option<String>) -> Done {
        let room = self.room();
        let l = self
            .engine()
            .see(|r| r.get(&room).map(|x| serde_json::to_value(&x.waiting).unwrap_or_default()).unwrap_or_default());
        let l: Vec<&Value> = l.as_array().into_iter().flatten().filter(|q| q.s("kind") != "draw").collect();
        let (sent, want) = {
            let ui = self.ui();
            (ui.sent.clone(), turn.or_else(|| ui.paste_to.clone()))
        };
        let his: Vec<&&Value> = l.iter().filter(|q| sent.contains(q.s("id"))).collect();
        let q = want
            .and_then(|t| l.iter().find(|q| q.s("id") == t))
            .or(if l.len() == 1 { l.first() } else { None })
            .or(if his.len() == 1 { his.first().copied() } else { None });
        let Some(q) = q else {
            return if l.is_empty() {
                Ok(None)
            } else {
                Err(self.t(
                    "More than one answer is awaited. Press “Paste the answer” beside its member first.",
                    "فيه أكثر من رد منتظر. اضغط «ألصق الرد» عند صاحبه أول.",
                ))
            };
        };
        let text = text.trim();
        if text.is_empty() {
            return Err(self.t(
                "No text is copied. Press the copy button under the answer on the website first.",
                "لا يوجد نص منسوخ. اضغط زر النسخ تحت الرد في الموقع أولاً.",
            ));
        }
        if text == q.s("prompt").trim() {
            return Err(self.t(
                "What is copied is our message, not the website's answer. Copy the answer first.",
                "المنسوخ هو رسالتنا، لا رد الموقع. انسخ الرد أولاً.",
            ));
        }
        let id = q.s("id").to_string();
        self.told(self.engine().reply(&room, &id, text).await)?;
        self.ui().paste_to = None;
        told!(self, "The answer arrived.", "وصل الرد.")
    }
    /// Pasted outside any box.
    pub async fn paste_outside(&self) -> Done {
        if self.ui().path.first().is_none_or(|p| p != "room") {
            return Ok(None);
        }
        if let Some(b) = tokio::task::spawn_blocking(Desk::copied_picture).await.ok().flatten() {
            return self.take_picture(b, false, false).await;
        }
        let text = crate::clip::text().unwrap_or_default();
        if text.trim().is_empty() { Ok(None) } else { self.paste_text(text, None).await }
    }
    fn carry(&self, turn: &str) -> Done {
        let q = self.waiting(turn)?;
        let m = member(q.s("member"))?;
        self.copied(q.s("prompt"))?;
        let home = batriq_runtime::site(m).map_or_else(String::new, |s| s.home.to_string());
        shell::web(&home).map_err(io)?;
        let id = self.room();
        self.engine().act(|r| r.opened(&id, turn));
        {
            let mut ui = self.ui();
            ui.sent.insert(turn.into());
            ui.paste_to = Some(turn.into());
        }
        let n = m.name();
        let mut s = self
            .t("The message is copied. Paste it in {} and send it.", "نُسخت الرسالة. الصقها في {} وأرسلها.")
            .replace("{}", n);
        if q.s("kind") == "draw" {
            s += &self.t(
                " Then download the picture, and it comes into the project by itself.",
                " ثم نزّل الصورة، وتدخل المشروع وحدها.",
            );
        }
        Ok(Some(s))
    }

    // ---- a place on the picture of the page ----
    pub fn pointed(&self, id: &str, x: f32, y: f32) {
        let phone = id.rsplit(CUT).next() == Some("phone");
        let me = self.clone();
        self.perform(async move {
            let at = (f64::from(x), f64::from(y));
            tokio::task::spawn_blocking(move || me.mark(phone, at)).await.map_err(|e| e.to_string())?
        });
    }
    fn mark(&self, phone: bool, (x, y): (f64, f64)) -> Done {
        let missed = || {
            Err(self.t(
                "This place could not be told. Write it below, in the box.",
                "ما قدرت أحدد هذا المكان. اكتبه تحت في خانة الطلب.",
            ))
        };
        let id = self.room();
        let room = crate::known::room(self.engine(), &id);
        let nil = Value::Null;
        let trial = current(&room).unwrap_or(&nil).at("trial");
        let size = if phone { "phone" } else { "desktop" };
        let shot = self.find(trial.at("shots").s(size))?;
        let marks: Value = std::fs::read(self.find(trial.s("marks"))?)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let marks = marks.at(size);
        let Some(seen) = picture::size_of(&shot) else { return missed() };
        let wide = marks.n("width").max(1.0);
        let (px, py) = (x * wide, y * f64::from(seen.1) * wide / f64::from(seen.0.max(1)));
        let num = |i: &Value, n: usize| i.get(n).and_then(Value::as_f64).unwrap_or(0.0);
        let hit = |i: &&Value| {
            px >= num(i, 0) && py >= num(i, 1) && px <= num(i, 0) + num(i, 2) && py <= num(i, 1) + num(i, 3)
        };
        let items = marks.l("items").iter().filter(hit);
        let Some(i) = items.min_by(|a, b| (num(a, 2) * num(a, 3)).total_cmp(&(num(b, 2) * num(b, 3)))) else {
            return missed();
        };
        let at = [num(i, 0), num(i, 1), num(i, 2), num(i, 3)];
        let cut = std::env::temp_dir().join(format!("batriq-mark-{}.png", batriq_core::words::now()));
        std::fs::write(&cut, picture::around(&shot, at, wide)?).map_err(io)?;
        let word = |n: usize| i.get(n).and_then(Value::as_str).unwrap_or("").to_string();
        self.kept().clean(&["note-mark"]);
        self.ui().over = Some(Over::Mark(Marked {
            room: id,
            shot,
            phone,
            page: trial.s("page").into(),
            tag: word(4),
            text: word(5),
            at,
            width: wide,
            cut,
        }));
        Ok(None)
    }
    fn send_mark(&self) -> Done {
        let Some(Over::Mark(m)) = self.ui().over.clone() else { return Ok(None) };
        let note = self.kept().text("note-mark");
        if note.trim().is_empty() {
            return Err(self.t("Write what should change first.", "اكتب التعديل المطلوب أولاً."));
        }
        let bytes = std::fs::read(&m.cut).map_err(io)?;
        let image = self.told(self.engine().see(|r| r.attach(&m.room, &bytes)))?;
        let page = if m.page.is_empty() { "الصفحة" } else { &m.page };
        let on = if m.phone { "الجوال" } else { "الكمبيوتر" };
        // the members are spoken to in the engine's own language
        let text = format!(
            "{}\n\nالمكان: «{}» ({}) في {page}، كما تظهر على {on}. الصورة المرفقة من الصفحة، والمربع الأحمر حول الجزء المقصود. عدّلوا هذا الجزء فقط، واتركوا الباقي كما هو.",
            note.trim(),
            m.text,
            m.tag
        );
        self.told(
            self.engine().act(|r| {
                r.add_task(&m.room, batriq_engine::NewTask { text, image: Some(image), ..Default::default() })
            }),
        )?;
        let _ = std::fs::remove_file(&m.cut);
        self.kept().clean(&["note-mark"]);
        self.ui().over = None;
        told!(self, "The change reached them.", "وصلهم التعديل.")
    }

    // ---- files ----
    async fn open(&self, name: &str) -> Done {
        let f = self.find(name)?;
        if is_picture(name) {
            self.ui().over = Some(Over::Picture { file: f, label: name.rsplit('/').next().unwrap_or(name).into() });
            return Ok(None);
        }
        if ["html", "htm"].contains(&ending(&f).as_str()) {
            return shell::open(&f).map(|()| None).map_err(io);
        }
        let short = tokio::fs::metadata(&f).await.map_err(io)?.len() <= 400_000;
        let text = if short {
            tokio::fs::read(&f).await.ok().and_then(|b| String::from_utf8(b).ok()).filter(|t| !t.contains('\0'))
        } else {
            None
        };
        match text {
            Some(text) => self.ui().over = Some(Over::File { name: name.into(), text }),
            // nothing that could run is ever started from here
            None => shell::reveal(&f).map_err(io)?,
        }
        Ok(None)
    }
    fn compare(&self) -> Done {
        let id = self.room();
        let l = self.told(self.engine().see(|r| r.changes(&id)))?.map(|x| x.2).unwrap_or_default();
        if l.is_empty() {
            return told!(self, "Nothing changed.", "ما تغيّر شيء.");
        }
        let place = |name: &str| self.engine().see(|r| r.file_of(&id, name)).filter(|f| f.exists());
        let l = l.into_iter().map(|c| Change {
            before: c.before.as_deref().and_then(place),
            after: if c.here { place(&format!("output/{}", c.file)) } else { None },
            picture: c.picture,
            diff: c.diff,
            file: c.file,
        });
        self.ui().over = Some(Over::Compare(l.collect(), String::new()));
        Ok(None)
    }
    /// Two versions of a file, beside each other.
    fn sides(&self, file: &str, a: &str, b: &str) -> Done {
        let id = self.room();
        let (all, before, after, diff) = self.engine().see(|r| {
            let at = |copy: &str| r.version_path(&id, file, copy);
            (r.versions(&id, file), at(a), at(b), r.between(&id, file, a, b))
        });
        if all.is_empty() {
            return told!(self, "No version of this file is kept.", "ما فيه نسخة محفوظة من هذا الملف.");
        }
        let (file, a, b) = (file.into(), a.into(), b.into());
        self.ui().over = Some(Over::Versions(history::Sides { file, all, a, b, before, after, diff }));
        Ok(None)
    }
    fn compare_points(&self, a: &str, b: &str) -> Done {
        let (id, l) = (self.room(), self.lang());
        let found = self.engine().see(|r| {
            let points = &r.get(&id)?.points;
            let at = |x: &str| points.iter().position(|p| p.id == x);
            // the earlier one is always the one before
            let (a, b) = if at(a)? <= at(b)? { (a, b) } else { (b, a) };
            let name = |x: &str| at(x).map(|i| history::point_name(l, &points[i].kind, &points[i].name).0);
            let (one, two) = (name(a)?, name(b)?);
            let what = say!(l, "From “{one}” to “{two}”", "من «{one}» إلى «{two}»");
            let place = |c: &Option<String>| c.as_ref().and_then(|c| r.file_of(&id, c)).filter(|f| f.exists());
            let one = |(file, a, b): (String, Option<String>, Option<String>)| Change {
                before: place(&a),
                after: place(&b),
                picture: is_picture(&file),
                diff: a.zip(b).and_then(|(a, b)| r.between(&id, &file, &a, &b)),
                file,
            };
            Some((r.between_points(&id, a, b).into_iter().map(one).collect::<Vec<_>>(), what))
        });
        self.ui().with = None;
        let Some((all, what)) = found else { return Ok(None) };
        if all.is_empty() {
            return told!(self, "The two points are the same.", "النقطتان نفس الشيء.");
        }
        self.ui().over = Some(Over::Compare(all, what));
        Ok(None)
    }
    pub fn use_folder(&self, f: PathBuf) -> Done {
        let f = std::path::absolute(&f).unwrap_or(f);
        let name = f.display().to_string();
        if let Some(why) = batriq_core::project::folder_problem(&name) {
            return Err(crate::pages::said(self.lang(), why));
        }
        let same = |x: &str| x.trim_end_matches(['\\', '/']).eq_ignore_ascii_case(name.trim_end_matches(['\\', '/']));
        let known = self
            .engine()
            .see(|r| r.list().into_iter().find(|g| g.folder.as_deref().is_some_and(same)).map(|g| g.title));
        let mut ui = self.ui();
        (ui.start.folder, ui.start.known) = (Some(f), known);
        Ok(None)
    }
    pub async fn pick_folder(&self) -> Done {
        match self.choose_folder().await {
            Some(f) => self.use_folder(f),
            None => Ok(None),
        }
    }
    fn resource(&self, title: String, file: &str) -> Done {
        let f = pack::find(CAME_WITH, file)
            .ok_or_else(|| self.t("This file is missing from the app.", "هذا الملف ناقص من التطبيق."))?;
        let text = String::from_utf8_lossy(f).into_owned();
        self.ui().over = Some(Over::File { name: title, text });
        Ok(None)
    }

    // ---- his data ----
    async fn copy_data(&self) -> Done {
        let Some(to) = self.choose_folder().await else { return Ok(None) };
        let to = to.join(format!("Batriq {}", chrono::Local::now().format("%Y-%m-%d %H-%M")));
        let from = self.engine().data().to_path_buf();
        if to.starts_with(&from) {
            return Err(self.t("Choose a folder outside the app's own data.", "اختر مجلداً خارج بيانات التطبيق."));
        }
        let place = to.clone();
        let copy = move || copy_all(&from, &place, true);
        tokio::task::spawn_blocking(copy).await.map_err(|e| e.to_string())?.map_err(io)?;
        let db = batriq_runtime::database(self.engine().data());
        let name = db.file_name().unwrap_or_default();
        self.engine().copy_to(to.join(name)).await.map_err(|e| e.to_string())?;
        let _ = shell::open(&to);
        told!(self, "The copy is saved.", "حُفظت النسخة.")
    }
    /// One project in one file, in a folder he chooses.
    async fn parcel_out(&self, id: &str) -> Done {
        use batriq_system::parcel;
        let (root, files, paper) = self.told(self.engine().see(|r| r.parcel(id)))?;
        let Some(dir) = self.choose_folder().await else { return Ok(None) };
        if dir.starts_with(&root) {
            return Err(self.t("Choose a folder outside the project.", "اختر مجلداً خارج المشروع."));
        }
        let name = batriq_core::project::safe_name(&paper.title).unwrap_or_else(|| "project".into());
        let to = dir.join(format!("{name} {}.batriq-project.zip", chrono::Local::now().format("%Y-%m-%d %H-%M")));
        self.say(self.t("The project is being saved…", "نحفظ المشروع…"), false);
        let words = serde_json::to_string_pretty(&paper).map_err(|e| e.to_string())?;
        let place = to.clone();
        let made = tokio::task::spawn_blocking(move || parcel::write(&root, &files, &words, &place)).await;
        let (n, left) = made.map_err(|e| e.to_string())?.map_err(|e| crate::pages::said(self.lang(), &e))?;
        self.ui().over = Some(Over::Parcel { to, files: n, notes: paper.notes.len(), left, hidden: paper.hidden });
        Ok(None)
    }
    /// A project out of such a file, in a new folder. Nothing that is there is written over.
    async fn parcel_in(&self) -> Done {
        use batriq_system::parcel;
        let Some(file) = self.choose(&["zip"]).await else { return Ok(None) };
        let from = file.clone();
        let words = tokio::task::spawn_blocking(move || parcel::paper(&from)).await.map_err(|e| e.to_string())?;
        let words = words.map_err(|e| crate::pages::said(self.lang(), &e))?;
        let paper = self.told(batriq_engine::Rooms::parcel_says(&words))?;
        let Some(dir) = self.choose_folder().await else { return Ok(None) };
        let name = batriq_core::project::safe_name(&paper.title).unwrap_or_else(|| "project".into());
        let to = dir.join(name);
        let place = to.clone();
        let n = tokio::task::spawn_blocking(move || parcel::open_into(&file, &place)).await;
        let n = n.map_err(|e| e.to_string())?.map_err(|e| crate::pages::said(self.lang(), &e))?;
        let (id, notes) = self.told(self.engine().act(|r| r.parcel_in(&paper, &to)))?;
        self.open_room(&id);
        let l = self.lang();
        Ok(Some(say!(
            l,
            "The project is here: {n} files, {notes} notes. No permission came with it.",
            "وصل المشروع: {n} ملف و{notes} ذكرى. وما جا معه أي إذن."
        )))
    }
    async fn bring_old(&self) -> Done {
        let old = |d: &Path| batriq_storage::import::looks_like_old(d);
        let usual = std::env::var_os("BATRIQ_OLD").map(PathBuf::from).filter(|d| old(d));
        let dir = match usual {
            Some(d) => d,
            None => match self.choose_folder().await {
                Some(d) if old(&d) => d,
                Some(d) if old(&d.join("data")) => d.join("data"),
                Some(_) => {
                    return Err(self.t(
                        "There is no data of the earlier version in this folder.",
                        "لا توجد بيانات للنسخة السابقة في هذا المجلد.",
                    ));
                }
                None => return Ok(None),
            },
        };
        self.say(self.t("Your projects are being copied…", "ننسخ مشاريعك…"), false);
        let r = self.told(self.engine().import(dir).await)?;
        self.engine().act(batriq_engine::Rooms::welcome);
        self.goto("projects");
        let mut s = self
            .t("{} projects came over, with their talks and files.", "وصلت مشاريعك: {}، مع نقاشاتها وملفاتها.")
            .replace("{}", &r.rooms.to_string());
        if r.already > 0 {
            s += &self.t(" {} were here before.", " و{} موجودة من قبل.").replace("{}", &r.already.to_string());
        }
        if !r.unreadable.is_empty() {
            let l: Vec<&str> = r.unreadable.iter().map(|x| x.0.as_str()).collect();
            return Err(format!(
                "{s} {}",
                self.t("These could not be read, and stay where they are: {}", "هذه ما انقرت، وباقية في مكانها: {}")
                    .replace("{}", &l.join(", "))
            ));
        }
        Ok(Some(s))
    }

    // ---- the members ----
    fn set_mode(&self, m: Who, mode: Mode, alone: bool) -> Result<(), String> {
        self.told(self.engine().act(|r| r.set_mode(m, mode, alone)))?;
        let mut l: Vec<String> = self
            .prefs
            .get("site")
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(String::from))
            .collect();
        l.retain(|x| x != m.id());
        if mode == Mode::Browser {
            l.push(m.id().into());
        }
        self.prefs.set("site", json!(l));
        if mode == Mode::Account {
            self.engine().refresh_usage(m);
        }
        Ok(())
    }
    async fn get_ready(&self, m: Who, what: &str) -> Done {
        let step = match what {
            "install" => Step::Install,
            "update" => Step::Update,
            _ => Step::Login,
        };
        let Some(web) = &self.web else {
            return Err(self.t("There is no way to the internet from here.", "تعذّر الاتصال بالإنترنت."));
        };
        {
            let mut all = lock(&self.setup);
            let one = all.entry(m).or_default();
            if one.busy.is_some() {
                return Ok(None);
            }
            *one = crate::known::Setting { busy: Some(step), failed: None };
        }
        if step != Step::Update {
            self.set_mode(m, Mode::Account, false)?;
        }
        self.paint();
        let said = setup::run(web, m, step).await;
        self.engine().refresh_status().await;
        self.engine().read_usage(m).await;
        let (s, old) = (
            self.engine().status().get(&m).cloned().unwrap_or_default(),
            self.engine().left().get(&m).is_some_and(|l| l.old),
        );
        let ok = match step {
            Step::Install => s.installed,
            Step::Login => s.ready,
            Step::Update => s.installed && !old,
        };
        if ok && step == Step::Login {
            // whatever waited for this goes on
            self.engine().act(|r| r.back_to_work(m));
        }
        let one = crate::known::Setting { busy: None, failed: (!ok).then_some((step, said)) };
        lock(&self.setup).insert(m, one);
        Ok(None)
    }

    // ---- skills ----
    async fn bring_files(&self, folder: bool) -> Done {
        let (l, base) = if folder {
            let Some(dir) = self.choose_folder().await else { return Ok(None) };
            let mut l = vec![];
            under(&dir, &mut l);
            (l, Some(dir))
        } else {
            let Some(l) = self.choose_many("", &[]).await else { return Ok(None) };
            (l, None)
        };
        let me = self.clone();
        let b = tokio::task::spawn_blocking(move || me.read_all(&l, base.as_deref()))
            .await
            .map_err(|e| e.to_string())??;
        self.told(self.engine().bring(b))?;
        self.goto("skills/work");
        Ok(None)
    }
    fn read_all(&self, l: &[PathBuf], base: Option<&Path>) -> Result<Bring, String> {
        let (mut files, mut skipped, mut room) = (vec![], vec![], 300_000_usize);
        for f in l {
            let name = base.and_then(|b| f.strip_prefix(b).ok()).map_or_else(
                || f.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                |r| r.to_string_lossy().replace('\\', "/"),
            );
            let small = std::fs::metadata(f).is_ok_and(|m| m.len() as usize <= room);
            let text = if TEXTS.contains(&ending(f).as_str()) && small && files.len() < 200 {
                std::fs::read(f).ok().and_then(|b| String::from_utf8(b).ok())
            } else {
                None
            };
            match text {
                Some(text) => {
                    room -= text.len();
                    files.push(batriq_runtime::Brought { name, text });
                }
                None => skipped.push(name),
            }
        }
        if files.is_empty() {
            return Err(if l.iter().any(|f| PACKED.contains(&ending(f).as_str())) {
                self.t(
                    "This file is compressed. Unpack it first, then choose the folder.",
                    "هذا ملف مضغوط. فكّه أول، ثم اختر المجلد.",
                )
            } else {
                self.t(
                    "We found no text file we can read. Choose files such as md or txt.",
                    "لا يوجد ملف نصي يمكن قراءته. اختر ملفات مثل md أو txt.",
                )
            });
        }
        let name = match (base, &files[..]) {
            (Some(b), _) => b.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            (None, [one]) => one.name.clone(),
            (None, l) => self.t("{} files", "{} ملفات").replace("{}", &l.len().to_string()),
        };
        Ok(Bring { name, files, skipped })
    }
    /// What he wrote in a form, over what was there.
    fn form(&self, key: &str, was: &Value) -> Value {
        skills::read_form(self.kept(), key, was)
    }
    fn clean_form(&self, key: &str) {
        let l = skills::form_keys(key);
        self.kept().clean(&l.iter().map(String::as_str).collect::<Vec<_>>());
    }
    fn draft_of(&self, offer: &str) -> Value {
        self.engine()
            .see(|r| r.skills.proposals.iter().find(|p| p.id == offer).and_then(|p| serde_json::to_value(p).ok()))
            .unwrap_or_default()
            .at("draft")
            .clone()
    }
    async fn on_skills(&self, p: &[String]) -> Done {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        let id = || at(1).to_string();
        let on = at(2) == "on";
        match at(0) {
            "skill-back" => self.skill(SkillAct::Back(id(), at(2).parse().unwrap_or(1)))?,
            "skill-set" => self.skill(SkillAct::Set(id(), on))?,
            "skill-remove" => self.skill(SkillAct::Remove(id()))?,
            "skill-restore" => self.skill(SkillAct::Restore(id()))?,
            "past-set" => self.skill(SkillAct::Past(id(), on))?,
            "past-forget" => self.skill(SkillAct::Forget(id()))?,
            "shelf-set" => self.skill(SkillAct::ShelfSet(id(), on))?,
            "pack-set" => self.skill(SkillAct::ShelfPack(id(), on))?,
            "pack-drop" => self.skill(SkillAct::ShelfDrop(id()))?,
            "offer-no" => {
                self.skill(SkillAct::Refuse(id()))?;
                self.goto("skills/offers");
            }
            "skill-new" => {
                self.skill(SkillAct::Add(self.form("new", &Value::Null)))?;
                if let Some((i, h)) = skills::chosen_face(self.kept(), "new")
                    && let Some(id) = self.engine().see(|r| r.skills.skills.last().map(|s| s.id.clone()))
                {
                    skills::set_face(&self.prefs, &id, &i, &h);
                }
                self.clean_form("new");
                self.goto("skills");
                return told!(self, "The skill is kept.", "حُفظت المهارة.");
            }
            "skill-save" => {
                let key = format!("s{}", skills::short(at(1)));
                let was = self.engine().see(|r| {
                    r.skills.skills.iter().find(|s| s.id == at(1)).and_then(|s| serde_json::to_value(s.now()).ok())
                });
                self.skill(SkillAct::Edit(id(), self.form(&key, &was.unwrap_or_default())))?;
                if let Some((i, h)) = skills::chosen_face(self.kept(), &key) {
                    skills::set_face(&self.prefs, at(1), &i, &h);
                }
                self.clean_form(&key);
                self.goto("skills");
                return told!(self, "Kept as a new version.", "حُفظت كإصدار جديد.");
            }
            "offer-yes" | "offer-into" | "offer-edit" | "offer-join" => {
                let key = match at(0) {
                    "offer-edit" => Some(format!("p{}", skills::short(at(1)))),
                    "offer-join" => Some(format!("j{}", skills::short(at(1)))),
                    _ => None,
                };
                let draft = key.as_ref().map(|k| self.form(k, &self.draft_of(at(1))));
                let into = Some(at(2)).filter(|x| !x.is_empty()).map(String::from);
                self.skill(SkillAct::Accept { id: id(), draft, into })?;
                key.iter().for_each(|k| self.clean_form(k));
                let more = self.engine().see(|r| !r.skills.proposals.is_empty());
                self.goto(if more { "skills/offers" } else { "skills" });
                return told!(self, "The skill is kept.", "حُفظت المهارة.");
            }
            "offer-more" => {
                self.told(self.engine().build(Build { from: Some(id()), ..Build::default() }))?;
                self.goto("skills/work");
            }
            "skill-clear" => {
                self.told(self.engine().clear())?;
                self.goto("skills");
            }
            "skill-halt" => self.told(self.engine().halt())?,
            "bring-files" => return self.bring_files(false).await,
            "bring-folder" => return self.bring_files(true).await,
            "bring-text" => {
                let text = self.kept().text("bring");
                if text.trim().is_empty() {
                    return Err(self.t("Paste the text first.", "الصق النص أولاً."));
                }
                let name = self.t("Copied text", "نص منسوخ");
                self.told(self.engine().bring(Bring {
                    files: vec![batriq_runtime::Brought { name: name.clone(), text }],
                    name,
                    skipped: vec![],
                }))?;
                self.kept().clean(&["bring"]);
                self.goto("skills/work");
            }
            "build" => {
                let past = self.kept().draft("topic-past").unwrap_or_else(|| at(1).into());
                self.told(self.engine().build(Build {
                    topic: self.kept().text("topic"),
                    past: Some(past).filter(|p| !p.is_empty()),
                    from: None,
                }))?;
                self.kept().clean(&["topic", "topic-past"]);
                self.goto("skills/work");
            }
            "gather" | "gather-on" => {
                let chat = Some(id()).filter(|c| !c.is_empty());
                let key = skills::ask_key(at(1));
                let go = at(0) == "gather-on";
                let topic = if go { String::new() } else { self.kept().text(&key) };
                self.told(self.engine().gather(Gather { topic, chat, go }))?;
                self.kept().clean(&[&key]);
                let now = self.engine().see(|r| r.skills.job.as_ref().and_then(|j| j.chat.clone())).unwrap_or_default();
                self.goto(&format!("skills/chat/{now}"));
            }
            "accept-all" => {
                let (yes, no) = self.engine().act(|r| r.accept_all(at(1)));
                let mut s = self.t("Kept: {}.", "حُفظت: {}.").replace("{}", &yes.to_string());
                if no > 0 {
                    s += &self.t(" {} need a look from you.", " و{} تحتاج نظرك.").replace("{}", &no.to_string());
                }
                return Ok(Some(s));
            }
            "chat-drop" => {
                self.skill(SkillAct::DropChat(id()))?;
                self.goto("skills/chat");
            }
            "chat-file" => {
                let Some((name, text)) = self.engine().see(|r| skills::whole_file(r, at(1))) else { return Ok(None) };
                if self.save_as(&format!("{}.md", brief(&name, 60)), text.into_bytes()).await? {
                    return told!(self, "All they gathered is saved.", "حُفظ كل ما جمعوه.");
                }
            }
            "skill-file" => {
                let Some((name, text)) = self.engine().see(|r| {
                    r.skills
                        .skills
                        .iter()
                        .find(|s| s.id == at(1))
                        .and_then(|s| s.now())
                        .map(|v| (v.name.clone(), skills::as_file(&v.body())))
                }) else {
                    return Ok(None);
                };
                if self.save_as(&format!("{name}.md"), text.into_bytes()).await? {
                    return told!(
                        self,
                        "The skill is saved as a file. Others add it from “Bring one from outside”.",
                        "حُفظت المهارة كملف. يضيفها غيرك من «من مصدر خارجي»."
                    );
                }
            }
            "shelf-add" => {
                let link = if at(1).is_empty() { self.kept().text("shelf-link") } else { id() };
                self.told(self.engine().add_collection(&link))?;
                self.kept().clean(&["shelf-link"]);
            }
            other => return self.unknown(other),
        }
        Ok(None)
    }
    fn unknown(&self, what: &str) -> Done {
        tracing::error!("nothing answers the button {what}");
        Err(self.t("This button did not work. It is written in the log.", "هذا الزر ما اشتغل. انكتب في السجل."))
    }

    /// Everything that asks the engine or Windows for something.
    async fn go(&self, p: &[String]) -> Done {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        let on = at(1) == "on";
        let n = |i: usize| at(i).parse::<usize>().unwrap_or(0);
        let id = self.room();
        let e = self.engine();
        let key = |k: &str| Some(k.to_string()).filter(|k| k != "all");
        match at(0) {
            "" => {}
            // ---- files and places ----
            "open" => return self.open(at(1)).await,
            "reveal" => shell::reveal(&self.find(at(1))?).map_err(io)?,
            "save-copy" => {
                let b = tokio::fs::read(self.find(at(1))?).await.map_err(io)?;
                if self.save_as(at(1).rsplit('/').next().unwrap_or("file"), b).await? {
                    return told!(self, "Saved.", "حُفظ.");
                }
            }
            "web" => shell::web(at(1)).map_err(io)?,
            "copy" => {
                self.copied(at(1))?;
                return told!(self, "Copied.", "نُسخ الكلام.");
            }
            "parcel-out" => return self.parcel_out(at(1)).await,
            "parcel-in" => return self.parcel_in().await,
            "parcel-folder" => {
                let to = match &self.ui().over {
                    Some(Over::Parcel { to, .. }) => to.parent().map(Path::to_path_buf),
                    _ => None,
                };
                if let Some(d) = to {
                    shell::open(&d).map_err(io)?;
                }
            }
            "copy-about" => {
                let text = self.ctx(crate::pages::home::about_text);
                self.copied(&text)?;
                return told!(self, "Copied, without your name.", "انتسخت، وبدون اسمك.");
            }
            "copy-picture" => {
                let f = self.find(at(1))?;
                let i = tokio::task::spawn_blocking(move || picture::pixels(&f)).await.map_err(|e| e.to_string())??;
                crate::clip::set_picture(i.width, i.height, i.pixels)?;
                return told!(
                    self,
                    "The picture is copied. Paste it on the website with the message.",
                    "نُسخت الصورة. الصقها في الموقع مع الرسالة."
                );
            }
            "preview" => shell::open(&self.told(e.see(|r| r.page_path(&id)))?).map_err(io)?,
            "folder" => shell::open(&self.told(e.see(|r| r.folder_of(&id)))?).map_err(io)?,
            "folder-of" => shell::open(&self.told(e.see(|r| r.folder_of(at(1))))?).map_err(io)?,
            "drafts" => {
                let d = self.told(e.see(|r| r.records_of(&id)))?;
                std::fs::create_dir_all(&d).map_err(io)?;
                shell::open(&d).map_err(io)?;
            }
            "data-folder" => shell::open(e.data()).map_err(io)?,
            "ext-folder" => {
                let d = match beside("extension/dist").or_else(|| beside("extension")) {
                    Some(d) => d,
                    None => {
                        // the browser reads it from a folder
                        let d = e.data().join("extension");
                        std::fs::create_dir_all(&d).map_err(io)?;
                        for (name, bytes) in pack::each(CAME_WITH) {
                            if let Some(name) = name.strip_prefix("extension/") {
                                std::fs::write(d.join(name), bytes).map_err(io)?;
                            }
                        }
                        d
                    }
                };
                // a trial of the app never says anything to the real browsers
                if let Some(link) =
                    beside("BatriqLink.exe").filter(|_| std::env::var_os("BATRIQ_DATA").is_none())
                {
                    shell::connect_extension(batriq_bridge::HOST, batriq_bridge::EXTENSION, &link, e.data())
                        .map_err(io)?;
                }
                shell::open(&d).map_err(io)?;
            }
            "credits" => return self.resource("CREDITS.md".into(), "seed/CREDITS.md"),
            "licences" => return self.resource("THIRD_PARTY_LICENSES.md".into(), "THIRD_PARTY_LICENSES.md"),
            "copy-data" => return self.copy_data().await,
            "import-old" => return self.bring_old().await,
            "compare" => return self.compare(),
            "point-new" => {
                self.kept().clean(&["point-name"]);
                self.ui().over = Some(Over::NewPoint);
            }
            "point-save" => {
                let name = self.kept().text("point-name");
                self.told(e.act(|r| r.name_point(&id, &name)))?;
                self.kept().clean(&["point-name"]);
                self.ui().over = None;
                return told!(self, "The point is saved.", "انحفظت النقطة.");
            }
            "point" => {
                let effect = e.see(|r| r.effect_of(&id, at(1))).unwrap_or_default();
                self.ui().over = Some(Over::Point(at(1).into(), effect));
            }
            "point-back" => {
                let one = Some(at(2)).filter(|f| !f.is_empty());
                self.told(e.act(|r| r.go_to_point(&id, at(1), one)))?;
                self.ui().over = None;
                return told!(
                    self,
                    "Done. How it was before that is a point of its own.",
                    "رجعت. والوضع اللي قبلها محفوظ نقطة لحاله."
                );
            }
            "point-branch" => {
                let new = self.told(e.act(|r| r.branch(&id, at(1))))?;
                self.ui().over = None;
                self.open_room(&new);
                return told!(
                    self,
                    "A second project from that point. The first one stays as it is.",
                    "مشروع ثانٍ من هذه النقطة. الأول باقٍ كما هو."
                );
            }
            "point-with" => {
                let mut ui = self.ui();
                (ui.with, ui.over) = (Some(at(1).to_string()).filter(|x| !x.is_empty()), None);
            }
            "points" => return self.compare_points(at(1), at(2)),
            "point-drop" => {
                self.told(e.act(|r| r.drop_point(&id, at(1))))?;
                self.ui().over = None;
                return told!(self, "The point is deleted. The files stay.", "انحذفت النقطة. الملفات باقية.");
            }
            "versions" => {
                // beside a point: its copy of the file. Otherwise the last one that differs
                let a = e.see(|r| match at(2) {
                    "" => r.last_other(&id, at(1)),
                    p => r.of_point(&id, p, at(1)),
                });
                return self.sides(at(1), &a.unwrap_or_default(), "");
            }
            "side-of" => {
                let Some(Over::Versions(x)) = self.ui().over.clone() else { return Ok(None) };
                return if at(1) == "a" { self.sides(&x.file, at(2), &x.b) } else { self.sides(&x.file, &x.a, at(2)) };
            }
            "clash" => {
                self.told(e.act(|r| r.look_again(&id, at(1))))?;
                (0..60).for_each(|i| self.kept().typed(&format!("take-{i}"), ""));
                self.ui().over = Some(Over::Clash(at(1).into()));
            }
            "take" => self.kept().typed(&format!("take-{}", at(1)), at(2)),
            "clash-end" => {
                use batriq_core::merge::{Take, clashes};
                let n = e.see(|r| r.clash_parts(&id, at(1))).map_or(1, |p| clashes(&p));
                let takes: Vec<Take> = match at(2) {
                    "whole" => vec![],
                    "theirs" => vec![Take::Theirs],
                    _ => (0..n).map(|i| history::take(self.kept(), i)).collect(),
                };
                self.told(e.act(|r| r.settle_clash(&id, at(1), &takes)))?;
                self.ui().over = None;
                return told!(self, "Settled. Both versions stay in the file's record.", "انحسم. والنسختان باقيتان في سجل الملف.");
            }
            "apart" => self.told(e.act(|r| r.set_apart(&id, on)))?,
            "copies-every" => {
                let stay = e.see(|r| r.set.copies);
                self.told(e.act(|r| r.set_copies(n(1) == 1, stay)))?;
            }
            "copies-stay" => {
                let weekly = e.see(|r| r.set.weekly);
                self.told(e.act(|r| r.set_copies(weekly, history::stay_at(n(1)))))?;
            }
            "copy-now" => {
                self.told(e.copy_now().await)?;
                return told!(self, "A new copy is kept.", "انحفظت نسخة جديدة.");
            }
            "copy-try" => {
                let f = PathBuf::from(at(1));
                let r = e.try_copy(&f).await;
                self.ui().tried.insert(f, r.as_ref().map(|t| (t.rooms, t.skills)).map_err(|_| ()));
                self.told(r)?;
                return told!(
                    self,
                    "It opens and reads whole. Nothing of yours changed.",
                    "تنفتح وتنقرأ كاملة. ما تغيّر شيء عندك."
                );
            }
            "copy-back-ask" => self.ask_first(
                self.t("Go back to this copy?", "ترجع لهذه النسخة؟"),
                self.t(
                    "The talks, tasks, settings and memory become as they were in it. How they are now is kept as a copy first.\nThe files of your projects do not change.",
                    "المحادثات والمهام والإعدادات والذاكرة ترجع مثل ما كانت فيها. والوضع الحالي ينحفظ نسخة أولاً.\nملفات مشاريعك ما تتغيّر.",
                ),
                self.t("Go back to it", "ارجع لها"),
                "risk",
                cmd(&["copy-back", at(1)]),
            ),
            "copy-back" => {
                self.told(e.go_back_to(&PathBuf::from(at(1))).await)?;
                return told!(self, "Everything is as it was in that copy.", "رجع كل شيء مثل ما كان في النسخة.");
            }
            "power" => {
                use batriq_engine::Power::*;
                e.act(|r| r.set_power([Always, Battery, Never][n(1).min(2)]));
                e.save_power();
            }
            "health" => {
                let health = e.health().await;
                let log = e.data().join("logs/app.log");
                let log = tokio::fs::read(&log).await.unwrap_or_default();
                let x = crate::pages::health::State {
                    health,
                    faults: crate::pages::health::faults(&String::from_utf8_lossy(&log)),
                    opened: crate::desk::OPENED.load(std::sync::atomic::Ordering::Relaxed),
                    up: crate::desk::BEGUN.elapsed().as_secs(),
                };
                self.ui().over = Some(Over::Health(x));
            }
            "health-clean" => {
                let me = e.clone();
                let free = tokio::task::spawn_blocking(move || me.clean()).await.map_err(|e| e.to_string())?;
                Box::pin(self.go(&["health".to_string()])).await?;
                let size = history::size(self.lang(), free);
                return Ok(Some(say!(self.lang(), "{size} came free.", "فضت {size}.")));
            }
            "health-report" => {
                let Some(Over::Health(x)) = self.ui().over.clone() else { return Ok(None) };
                let text = self.ctx(|c| crate::pages::health::report(c, &x));
                self.ui().over = Some(Over::Report(text));
            }
            "report-save" => {
                let Some(Over::Report(text)) = self.ui().over.clone() else { return Ok(None) };
                if self.save_as("batriq-report.txt", text.into_bytes()).await? {
                    return told!(self, "Saved.", "حُفظ.");
                }
            }
            "clean-old" => {
                let free = self.told(e.act(|r| r.clear_old(&id, 5)))?;
                let size = history::size(self.lang(), free);
                return Ok(Some(say!(self.lang(), "{size} came free.", "فضت {size}.")));
            }

            // ---- the project ----
            "task" => {
                let a = match at(2) {
                    "stop" => TaskAct::Stop,
                    "resume" => TaskAct::Resume,
                    "wait" => TaskAct::Wait,
                    "approve" => TaskAct::Approve,
                    "cancel" => TaskAct::Cancel,
                    "together" => TaskAct::Together,
                    "solo" => TaskAct::Solo,
                    "remove" => TaskAct::Remove,
                    "recheck" => TaskAct::Recheck,
                    "tried" => TaskAct::Tried,
                    "untested" => TaskAct::Untested,
                    "edit" => {
                        let k = format!("edit-{}", at(1));
                        let was = e.see(|r| {
                            r.get(&id).and_then(|x| x.tasks.iter().find(|t| t.id == at(1)).map(|t| t.text.clone()))
                        });
                        self.task(at(1), TaskAct::Edit(self.kept().draft(&k).or(was).unwrap_or_default()))?;
                        self.kept().clean(&[&k]);
                        self.ui().edit = None;
                        return told!(self, "The request is changed.", "تعدّل الطلب.");
                    }
                    other => return self.unknown(other),
                };
                self.task(at(1), a)?;
                if at(2) == "solo" {
                    self.ui().over = None;
                }
                if at(2) == "remove" {
                    return told!(self, "The request is deleted.", "حُذف الطلب.");
                }
            }
            "answer" => {
                let t = at(1);
                let l = e
                    .see(|r| {
                        r.get(&id)
                            .and_then(|x| x.tasks.iter().find(|x| x.id == t))
                            .and_then(|x| serde_json::to_value(&x.questions).ok())
                    })
                    .unwrap_or_default();
                let l = l.as_array().cloned().unwrap_or_default();
                let one = |(i, q): (usize, &Value)| {
                    let k = own_key(t, i);
                    let own = self.kept().text(&k).trim().to_string();
                    let pick = self.ui().picks.get(&k).copied();
                    if own.is_empty() {
                        pick.and_then(|n| q.l("options").get(n)?.as_str().map(String::from)).unwrap_or_default()
                    } else {
                        own
                    }
                };
                self.task(t, TaskAct::Answer(l.iter().enumerate().map(one).collect()))?;
                (0..l.len()).for_each(|i| self.kept().clean(&[&own_key(t, i)]));
            }
            "answer-theirs" => self.task(at(1), TaskAct::Answer(vec![]))?,
            "retry" => {
                let k = format!("note-{}", at(2));
                self.task(at(1), TaskAct::Retry { goal: at(2).into(), note: self.kept().text(&k) })?;
                self.kept().clean(&[&k]);
            }
            // a file nobody could finish, given to a member he chose, and begun again
            "pass-on" => {
                let team = self.engine().see(|r| r.get(&id).map(|x| x.team.clone())).unwrap_or_default();
                if let Some(m) = team.get(n(3)) {
                    let k = format!("note-{}", at(2));
                    self.task(at(1), TaskAct::Assign { goal: at(2).into(), member: *m })?;
                    self.task(at(1), TaskAct::Retry { goal: at(2).into(), note: self.kept().text(&k) })?;
                    self.kept().clean(&[&k]);
                }
            }
            "unsteer" => e.act(|r| r.unsteer(at(1), at(2), at(3))).map_err(|x| x.to_string())?,
            "hand-step" => {
                if let Some(m) = Who::read(at(2)) {
                    self.task(at(1), TaskAct::Hand(m))?;
                }
            }
            "accept" => self.task(at(1), TaskAct::Accept(at(2).into()))?,
            "choose" => {
                self.task(at(1), TaskAct::Choose(at(2).into()))?;
                return told!(self, "They took it, and build on it.", "اعتمدوه، ويبنون عليه.");
            }
            "assign" => {
                let team = self.engine().see(|r| r.get(&id).map(|x| x.team.clone())).unwrap_or_default();
                let staff = self.ctx(staff::writers);
                if let Some(m) = team.get(n(3)) {
                    self.task(at(1), TaskAct::Assign { goal: at(2).into(), member: *m })?;
                } else if let Some((s, _)) = n(3).checked_sub(team.len()).and_then(|i| staff.get(i)) {
                    self.task(at(1), TaskAct::Give { goal: at(2).into(), staff: Some(s.clone()) })?;
                }
            }
            "map-play" => self.play(),
            "give-all" => {
                let left: Vec<String> = e.see(|r| {
                    let t = r.get(&id).and_then(|x| x.tasks.iter().find(|t| t.id == at(1)));
                    let his = |g: &&batriq_core::model::Goal| {
                        g.member.map(Who::id) == Some(at(2)) && !g.done() && !g.image()
                    };
                    t.map(|t| t.goals.iter().filter(his).map(|g| g.id.clone()).collect()).unwrap_or_default()
                });
                let (n, mut gave, mut why) = (left.len(), 0, String::new());
                for g in left {
                    match self.task(at(1), TaskAct::Give { goal: g, staff: Some(at(3).into()) }) {
                        Ok(()) => gave += 1,
                        // the one he is at now stays with him, and the rest goes
                        Err(e) => why = e,
                    }
                }
                if gave == 0 {
                    return Err(why);
                }
                return Ok(Some(say!(self.lang(), "Given: {gave} of {n}.", "انتقلت {gave} من {n}.")));
            }
            "give" => {
                self.task(at(1), TaskAct::Give { goal: at(2).into(), staff: Some(at(3).into()) })?;
                // kept is not sent: with no way to him now, that is what he is told
                let away = Who::read(at(3)).filter(|m| m.member());
                let away = self.engine().see(|r| !r.online || away.is_some_and(|m| r.out_of(m).is_some()));
                return if away {
                    told!(
                        self,
                        "Kept, and not sent yet. It goes to them once they can be reached.",
                        "انحفظ التوجيه، وما انرسل للحين. ينرسل له أول ما نقدر نوصله."
                    )
                } else {
                    told!(self, "The piece is given.", "انعطت له المهمة.")
                };
            }
            "meet-pick" => {
                self.task(at(1), TaskAct::Pick(at(2).parse().ok()))?;
                return if at(2) == "all" {
                    told!(self, "One of them makes one answer of them all.", "واحد منهم يدمجها في إجابة وحدة.")
                } else {
                    told!(self, "Chosen. It is in the talk, to build on.", "اخترتها. صارت في المحادثة وتقدر تبني عليها.")
                };
            }
            "meet-show" => self.task(at(1), TaskAct::Reveal)?,
            "like" => {
                let x = n(2) == 0;
                self.task(at(1), TaskAct::Like(Some(x)))?;
            }
            "meet-start" => {
                use batriq_core::staff::{Meet, Seat};
                let t = |k: &str| self.kept().text(&format!("{}{k}", staff::MEET));
                let text = t("topic").trim().to_string();
                if text.is_empty() {
                    return Err(self.t("Write what it is about first.", "اكتب الموضوع أولاً."));
                }
                let l = e.see(|r| staff::seats(r, &id));
                let seat = |s: String| match Who::read(&s) {
                    Some(m) => Seat { by: Some(m), ..Default::default() },
                    None => Seat { staff: Some(s), ..Default::default() },
                };
                let seats = l.into_iter().map(|x| x.0).filter(|s| t(&format!("s-{s}")) == "1").map(seat).collect();
                let rival = t("kind") == "1";
                let rounds = staff::ROUNDS[t("rounds").parse::<usize>().unwrap_or(1).min(3)];
                let meet = Meet { seats, rounds, rival, blind: t("names") != "1", ..Default::default() };
                self.told(e.act(|r| r.add_task(&id, batriq_engine::NewTask { text, meet: Some(meet), ..Default::default() })))?;
                self.open_room(&id);
                self.ui().tab = 0;
                self.show_plan();
            }

            // ---- specialists ----
            "st-save" => {
                let x = e.see(|r| staff::written(r, self.kept(), at(1)));
                self.told(e.act(|r| r.keep_staff(x)))?;
                self.goto("staff");
                return told!(self, "Kept.", "انحفظ.");
            }
            "st-drop" => {
                e.act(|r| r.drop_staff(at(1)));
                self.ui().over = None;
                return told!(self, "Deleted. What it made stays.", "انحذف. وشغله باقٍ.");
            }
            "st-ready" => {
                let ar = self.lang() == batriq_core::words::Lang::Ar;
                self.told(e.act(|r| r.take_ready(at(1), ar)))?;
            }
            "st-team" => {
                let ar = self.lang() == batriq_core::words::Lang::Ar;
                self.told(e.act(|r| r.take_team(n(1), ar)))?;
                return told!(self, "Added, with whoever is in it.", "انضاف الفريق مع اللي فيه.");
            }
            "cr-save" => {
                let t = |k: &str| self.kept().text(&format!("{}{k}", staff::TEAM));
                let all: Vec<String> = e.see(|r| r.staff().iter().map(|s| s.id.clone()).collect());
                let lead = t("lead").parse::<usize>().ok().and_then(|i| all.get(i.checked_sub(1)?)).cloned();
                let staff = all.into_iter().filter(|s| t(&format!("s-{s}")) == "1").collect();
                let x = batriq_core::staff::Crew { id: at(1).into(), name: t("name"), staff, lead, ..Default::default() };
                self.told(e.act(|r| r.keep_crew(x)))?;
                self.goto("staff");
                return told!(self, "Kept.", "انحفظ.");
            }
            "cr-drop" => {
                e.act(|r| r.drop_crew(at(1)));
                self.goto("staff");
                return told!(self, "The team is deleted. Whoever is in it stays.", "انحذف الفريق. وموظفوه باقون.");
            }
            "cr-use" => {
                self.told(e.act(|r| r.use_crew(&id, at(1))))?;
                return told!(self, "They work here now.", "صاروا يشتغلون هنا.");
            }
            "st-here" => self.told(e.act(|r| r.set_works_here(&id, at(1), at(2) == "on")))?,
            "chief" => {
                let here = e.see(|r| r.get(&id).map(|x| x.staff.clone()).unwrap_or_default());
                let who = self.ctx(|c| staff::chiefs(c, &here)).get(n(1)).cloned().filter(|x| !x.is_empty());
                self.told(e.act(|r| r.set_chief(&id, who)))?;
            }
            "rounds" => {
                let (mut talks, mut looks) = e.see(|r| r.get(&id).map(|x| (x.talks, x.looks)).unwrap_or_default());
                if at(1) == "talks" {
                    talks = staff::TALKS.get(n(2)).copied().unwrap_or(0);
                } else {
                    looks = staff::LOOKS.get(n(2)).copied().unwrap_or(0);
                }
                self.told(e.act(|r| r.set_rounds(&id, talks, looks)))?;
            }
            "turn" => {
                let t = at(1);
                let r = e.act(|r| match at(2) {
                    "site" => r.retry(&id, t, true),
                    "retry" => r.retry(&id, t, false),
                    "skip" => r.skip(&id, t),
                    "later" => r.later(&id, t),
                    "hand" => r.hand(&id, t),
                    _ => r.stop(&id, t),
                });
                self.told(r)?;
            }
            "write" => {
                self.write_box(Some(at(1).to_string()).filter(|t| !t.is_empty()));
                if at(2) == "again" {
                    return told!(
                        self,
                        "Look at the request below, then press “Do it”.",
                        "راجع الطلب تحت، ثم اضغط «نفّذوا»."
                    );
                }
            }
            // a word to one member, from the map: with those who work now, or alone
            "net-to" => {
                let m = at(1).to_string();
                let works = self.ctx(|c| crate::pages::steer::task(c.room()).is_some());
                if works {
                    self.kept().typed(crate::pages::steer::TO, &m);
                } else {
                    self.ui().to = vec![m];
                }
                self.write_box(None);
            }
            // what he began to write stays, and this goes under it
            "net-skill" => {
                let had = self.kept().text(&crate::frame::box_key(&id));
                let name = at(1);
                let ask = say!(self.lang(), "Instead of the skill “{name}”, use this one: ", "بدل مهارة «{name}»، استخدموا هذه: ");
                self.write_box(Some(if had.trim().is_empty() { ask } else { format!("{}\n{ask}", had.trim_end()) }));
            }
            "ask-about" => {
                self.ui().to = vec![at(1).into()];
                self.write_box(Some(at(2).into()));
            }
            "review" => {
                let team = self.engine().see(|r| r.get(&id).map(|x| x.team.clone())).unwrap_or_default();
                let m = if team.contains(&Who::Claude) { Some(Who::Claude) } else { team.first().copied() };
                {
                    let mut ui = self.ui();
                    ui.image = Some(at(1).into());
                    ui.to = m.iter().map(|m| m.id().to_string()).collect();
                }
                self.write_box(Some(self.t(
                    "Review the design of this picture: is anything wrong with it? What are your remarks?",
                    "راجع تصميم هذه الصورة: هل فيها خطأ؟ ما ملاحظاتك؟",
                )));
                return told!(self, "Press “Only ask”, so it is only reviewed.", "اضغط «اسأل فقط» ليراجعها فقط.");
            }
            "take-back" => {
                self.told(e.act(|r| r.set_auto(&id, false, 0)))?;
                return told!(self, "The decisions are yours again.", "رجع القرار لك.");
            }
            "hand-over" => {
                let hours = self.kept().text("away-hours").parse().unwrap_or(0);
                self.told(e.act(|r| r.set_auto(&id, true, hours)))?;
                self.ui().over = None;
                return told!(self, "They have the project. Rest easy.", "استلموا المشروع. نم وأنت مرتاح.");
            }
            "back-good" => {
                self.told(e.act(|r| r.back(&id)))?;
                return told!(
                    self,
                    "The project is back. The newer copies are in the drafts.",
                    "رجع المشروع. النسخ الأحدث في المسودات."
                );
            }
            "undo" => {
                self.told(e.act(|r| r.undo(&id, at(1))))?;
                return if at(2) == "new" {
                    told!(
                        self,
                        "Deleted from the project. A copy is in the drafts.",
                        "حُذف من المشروع، ونسخته في المسودات."
                    )
                } else {
                    told!(self, "The file is back to its earlier copy.", "رجع الملف لنسخته السابقة.")
                };
            }
            "dev" => {
                self.told(e.act(|r| r.allow_dev(&id, on)))?;
                return if on {
                    told!(
                        self,
                        "Allowed for this project. It runs only while it is tried.",
                        "سمحت به لهذا المشروع، ويعمل وقت التجربة فقط."
                    )
                } else {
                    told!(self, "The permission is taken back.", "سحبت الصلاحية.")
                };
            }
            "try" => self.told(e.act(|r| r.try_now(&id)))?,
            "tests" => {
                self.told(e.act(|r| r.allow_tests(&id, on)))?;
                return if on {
                    told!(
                        self,
                        "Allowed for this project, on a temporary copy.",
                        "سمحت بها لهذا المشروع، على نسخة مؤقتة."
                    )
                } else {
                    told!(self, "The permission is taken back.", "سحبت الصلاحية.")
                };
            }
            "tests-now" => self.told(e.act(|r| r.test_now(&id)))?,
            "looks-ok" => self.told(e.act(|r| r.meant(&id, at(1))))?,
            "quality-keep" => {
                let page = self.ctx(|c| {
                    let t = c.room().l("tasks").iter().find(|t| t.s("id") == at(1)).cloned();
                    t.map(|t| crate::pages::lab::paper(c, &t))
                });
                let Some(page) = page else { return Ok(None) };
                self.told(e.act(|r| r.keep_paper(&id, at(1), &page)))?;
                return told!(self, "The report is in the project's drafts.", "التقرير في مسودات المشروع.");
            }
            "hint" => {
                self.told(e.act(|r| r.hint(at(1), at(2), at(3) == "yes")))?;
                if at(3) == "yes" {
                    return told!(self, "Kept. They keep to it from now on.", "حُفظ، ويلتزمون به من الآن.");
                }
            }
            "forget" => self.told(e.act(|r| r.forget(&id, at(1))))?,
            "limit-add" => {
                let files: Vec<String> = self
                    .kept()
                    .text("limit-file")
                    .split(|c: char| c.is_whitespace() || c == ',' || c == '،')
                    .filter(|f| !f.is_empty())
                    .map(String::from)
                    .collect();
                self.told(e.act(|r| r.limit(&id, &self.kept().text("limit-text"), &files)))?;
                self.kept().clean(&["limit-text", "limit-file"]);
                return told!(self, "Kept for this project.", "حُفظ لهذا المشروع.");
            }
            "limit-drop" => self.told(e.act(|r| r.drop_limit(&id, at(1))))?,
            "mark-send" => return self.send_mark(),
            "room-model" => {
                let model = self.ctx(|c| home::models_here(c, at(1)).get(n(2)).and_then(|m| m.0.clone()));
                let m = member(at(1))?;
                self.told(e.act(|r| r.set_model(m, model.as_deref(), Some(&id))))?;
            }
            "in-room" => {
                let mut team = e.see(|r| r.get(&id).map(|x| x.team.clone())).unwrap_or_default();
                let m = member(at(1))?;
                team.retain(|x| *x != m);
                if at(2) == "on" {
                    team.push(m);
                }
                self.told(e.act(|r| r.set_team(&id, &team)))?;
                self.ui().to = team.iter().map(|m| m.id().to_string()).collect();
            }
            "tags-save" => {
                if let Some(t) = self.kept().draft("tags") {
                    let l: Vec<String> = t.split([',', '،', '\n']).map(String::from).collect();
                    self.told(e.act(|r| r.set_tags(at(1), &l)))?;
                }
                self.kept().clean(&["tags"]);
                self.ui().over = None;
            }
            "archive" => {
                let on = at(2) == "on";
                self.told(e.act(|r| r.archive(at(1), on)))?;
                if on {
                    if id == at(1) && self.ui().path.first().is_some_and(|p| p == "room") {
                        self.goto("projects");
                    }
                    return told!(
                        self,
                        "Archived. It is whole, under “All projects”.",
                        "تأرشف. باقي كما هو، تلقاه في «كل المشاريع»."
                    );
                }
            }
            "duplicate" => {
                let new = self.told(e.act(|r| r.duplicate(at(1))))?;
                self.ui().over = None;
                self.open_room(&new);
                return told!(
                    self,
                    "A copy to try things in. The first one does not change.",
                    "نسخة للتجربة. الأصل ما يتغيّر."
                );
            }
            "task-of" => {
                let a = match at(3) {
                    "stop" => TaskAct::Stop,
                    "resume" => TaskAct::Resume,
                    other => return self.unknown(other),
                };
                self.told(e.act(|r| r.act(at(1), at(2), a)))?;
            }
            "place-rank" | "place-after" | "place-due" | "place-repeat" => {
                let i = at(3).parse::<usize>().unwrap_or(0);
                let p = match at(0) {
                    "place-rank" => Place::Rank(1 - i as i32),
                    "place-repeat" => Place::Repeat(board::EVERY.get(i).copied().unwrap_or("").into()),
                    "place-due" if i > 0 && board::due_at(i).is_none() => return Ok(None), // the day it has
                    "place-due" => Place::Due(board::due_at(i)),
                    _ => {
                        let ui = self.ui();
                        let Some(Over::Place(x)) = &ui.over else { return Ok(None) };
                        Place::After(i.checked_sub(1).and_then(|i| x.firsts.get(i)).map(|f| (f.0.clone(), f.1.clone())))
                    }
                };
                self.told(e.act(|r| r.place_task(at(1), at(2), p)))?;
            }
            "place-done" => {
                if let Some(t) = self.kept().draft("place-accept") {
                    let l = t.lines().map(String::from).collect();
                    self.told(e.act(|r| r.place_task(at(1), at(2), Place::Accept(l))))?;
                }
                self.kept().clean(&["place-accept", "frame-name"]);
                self.ui().over = None;
            }
            "frame-keep" => {
                let name = self.kept().text("frame-name");
                self.told(e.act(|r| r.keep_frame(at(1), at(2), &name)))?;
                self.kept().clean(&["frame-name"]);
                self.ui().over = None;
                return told!(
                    self,
                    "Kept. You find it under “Start options” and “All projects”.",
                    "انحفظ. تلقاه في «خيارات البدء» و«كل المشاريع»."
                );
            }
            "frame-drop" => e.act(|r| r.drop_frame(at(1))),
            "pin-msg" => self.told(e.act(|r| r.pin(&id, at(1), at(2) == "on")))?,
            "rewind" => return self.rewind(at(1), at(2) == "files"),
            "aside-back" => return self.aside_back(at(1)),
            "move-talk" => return self.move_talk(at(1), at(2)),
            "keep-answer" => return self.keep_answer(at(1)),
            "sum-part" => return self.sum_part(at(1)),
            "fork" => return self.fork(at(1), true),
            "fork-edit" => return self.fork(at(1), false),
            "carry-go" => return self.carry_go(),
            "carry-ask" => return self.carry_ask(at(1)),
            "better" => return self.better(),
            "read-aloud" => return self.read_aloud(at(1)).await,
            "out-go" => return self.export().await,
            "out-folder" | "out-pdf" => {
                let f = match &self.ui().over {
                    Some(Over::Exported(m)) if at(0) == "out-pdf" => m.pdf.clone(),
                    Some(Over::Exported(m)) => Some(m.folder.clone()),
                    _ => None,
                };
                if let Some(f) = f {
                    shell::open(&f).map_err(io)?;
                }
            }
            "again" => {
                let new = self.told(e.act(|r| r.again(at(1))))?;
                self.open_room(&new);
                return told!(
                    self,
                    "A new chat for the same project. The old one stays as it is.",
                    "شات جديد لنفس المشروع. القديم باقي كما هو."
                );
            }
            "remove-room" => {
                self.told(e.act(|r| r.remove(at(1))))?;
                self.kept().clean(&[&box_key(at(1))]);
                if id == at(1) {
                    self.ui().room.clear();
                    if self.ui().path.first().is_some_and(|p| p == "room") {
                        self.goto("projects");
                    }
                }
                return told!(
                    self,
                    "Removed from the list. Its files are where they were.",
                    "انشال من القائمة. ملفاته باقية مكانها."
                );
            }
            "restore" => {
                self.told(e.restore(at(1)).await)?;
                return told!(self, "The project is back.", "رجع المشروع.");
            }

            // ---- websites ----
            "site-retry" => e.go_on(at(1)),
            "his-browser" => self.told(e.open_his_browser())?,
            "carry" => return self.carry(at(1)),
            "paste" => {
                if self.waiting(at(1))?.s("kind") == "draw" {
                    let b = tokio::task::spawn_blocking(Desk::copied_picture).await.ok().flatten();
                    let b = b.ok_or_else(|| {
                        self.t(
                            "No picture is copied. Copy it on the website first.",
                            "لا توجد صورة منسوخة. انسخها من الموقع أولاً.",
                        )
                    })?;
                    self.give_picture(&id, at(1), b).await?;
                    return told!(
                        self,
                        "The picture arrived, and they are reviewing it now.",
                        "وصلت الصورة، ويراجعونها الآن."
                    );
                }
                self.ui().paste_to = Some(at(1).into());
                let text = crate::clip::text().unwrap_or_default();
                return self.paste_text(text, Some(at(1).into())).await;
            }
            "reply" => {
                let k = format!("reply-{}", at(1));
                let r = self.paste_text(self.kept().text(&k), Some(at(1).into())).await?;
                self.kept().clean(&[&k]);
                return Ok(r);
            }
            "pick-image" => {
                let Some(f) = self.choose(&PICTURES).await else { return Ok(None) };
                let b = self.picture_file(&f).await?;
                self.give_picture(&id, at(1), b).await?;
                return told!(
                    self,
                    "The picture arrived, and they are reviewing it now.",
                    "وصلت الصورة، ويراجعونها الآن."
                );
            }
            "paint-here" => e.act(|r| r.set_paint(true)),
            "road" => e.set_road(if n(1) == 0 { Road::Mine } else { Road::App }),
            "browser" => {
                if let Some(b) = e.places().browsers.get(n(1)) {
                    self.told(e.choose_browser(b.id))?;
                }
            }
            "probe" => self.told(e.ask_site(member(at(1))?))?,
            "login" => self.told(e.sign_in(member(at(1))?).await)?,
            "signed" => self.told(e.signed_in(member(at(1))?).await)?,

            // ---- the members ----
            "mode" => self.set_mode(
                member(at(1))?,
                if at(2) == "app" { Mode::Account } else { Mode::Browser },
                at(2) != "app",
            )?,
            "place" => {
                self.set_mode(member(at(1))?, if n(2) == 0 { Mode::Account } else { Mode::Browser }, n(2) == 1)?
            }
            "model" => {
                let model = self.ctx(|c| home::models_all(c, at(1)).get(n(2)).and_then(|m| m.0.clone()));
                let m = member(at(1))?;
                self.told(e.act(|r| r.set_model(m, model.as_deref(), None)))?;
            }
            "acc-add" => {
                let k = format!("acc-{}-name", at(1));
                let r = e.add_account(member(at(1))?, &self.kept().text(&k)).await;
                self.told(r)?;
                self.kept().clean(&[k.as_str()]);
                return told!(self, "Added. Sign in to it now.", "انضاف. سجّل دخولك فيه الآن.");
            }
            "acc-use" => {
                let r = e.use_account(member(at(1))?, Some(at(2)).filter(|x| !x.is_empty())).await;
                self.told(r)?;
            }
            "acc-drop" => {
                self.ui().over = None;
                let r = e.drop_account(member(at(1))?, at(2)).await;
                self.told(r)?;
            }
            "setup" => return self.get_ready(member(at(1))?, at(2)).await,
            "read-usage" => e.read_usage(member(at(1))?).await,
            "usage-page" => {
                let page = member(at(1))?.card().map_or("", |c| c.usage_page);
                shell::web(page).map_err(io)?;
            }
            "refresh" => {
                e.refresh_status().await;
                for m in Who::MEMBERS {
                    e.read_usage(m).await;
                }
                return told!(self, "Up to date.", "تحدّثت.");
            }
            "first-done" => {
                e.act(batriq_engine::Rooms::welcome);
                self.goto("start");
            }

            // ---- settings and memory ----
            "floor" => self.told(e.act(|r| r.set_floor(FLOORS.get(n(1)).copied().unwrap_or(0))))?,
            "study" => e.act(|r| r.set_study(on)),
            "hours-on" | "hours-from" | "hours-to" | "hours-week" => {
                let mut h = e.see(|r| r.set.hours);
                match at(0) {
                    "hours-on" => h.on = on,
                    "hours-from" => h.from = n(1) as u32 * 60,
                    "hours-to" => h.to = n(1) as u32 * 60,
                    _ => h.week = on,
                }
                self.told(e.act(|r| r.set_hours(h)))?;
            }
            "stop-room" => {
                let x = self.told(e.act(|r| r.stop_room(at(1))))?;
                // what he runs of it from the editor belongs to it too
                let (id, n) = (at(1).to_string(), x.tasks);
                self.with_app(move |_| crate::code::stop_room(&id));
                let l = self.lang();
                return Ok(Some(match (n, x.unsure()) {
                    (_, Some(_)) => l
                        .t(
                            "The project is stopped. What cannot be vouched for is written in the talk.",
                            "وقف المشروع. واللي ما نقدر نؤكده مكتوب في المحادثة.",
                        )
                        .into(),
                    (0, None) => l.t("Nothing of it was going on.", "ما كان فيه شيء ماشي منه.").into(),
                    _ => l.t("The project is stopped.", "وقف المشروع.").into(),
                }));
            }
            "stop-all" => {
                let n = e.stop_all();
                if n == 0 {
                    return told!(self, "Nothing is going on now.", "ما فيه شيء ماشي الآن.");
                }
                self.goto("projects");
                return told!(self, "Everything is stopped.", "توقف كل شيء.");
            }
            "all-back" => {
                e.act(batriq_engine::Rooms::resume_all);
                return told!(self, "They are as they were.", "رجعوا مثل ما كانوا.");
            }
            "all-leave" => e.act(batriq_engine::Rooms::leave_halted),
            "paint" => e.act(|r| r.set_paint(on)),
            "full" => {
                e.act(|r| r.set_full(on));
                return if on {
                    told!(self, "They now have full access to your computer.", "صارت لهم صلاحية كاملة على جهازك.")
                } else {
                    told!(self, "The permission is taken back.", "سحبت الصلاحية.")
                };
            }
            "unlock" => {
                use crate::privacy::Tried;
                let (desk, text) = (self.clone(), self.kept().text("lock-code"));
                let tried =
                    tokio::task::spawn_blocking(move || desk.code.try_code(&text)).await.map_err(|e| e.to_string())?;
                let says = match tried {
                    Tried::Open => String::new(),
                    Tried::Wrong => self.t("This is not the code.", "الرمز غير صحيح."),
                    Tried::Wait(n) => told_wait(self.lang(), n),
                };
                {
                    let mut ui = self.ui();
                    (ui.locked, ui.lock_says) = (!says.is_empty(), says);
                }
                self.moved();
                self.kept().clean(&["lock-code"]);
            }
            "lock-on" => {
                let (a, b) = (self.kept().text("lock-new"), self.kept().text("lock-again"));
                if a.trim().chars().count() < crate::privacy::LEAST {
                    return self.refuse(self.t("Four figures or letters at least.", "أربعة أرقام أو حروف على الأقل."));
                }
                if a.trim() != b.trim() {
                    return self.refuse(self.t("The two are not the same.", "الرمزان غير متطابقين."));
                }
                self.code.set(&a).map_err(io)?;
                self.ui().lock_says.clear();
                self.kept().clean(&["lock-new", "lock-again"]);
                return told!(self, "The lock is on.", "القفل مفعّل.");
            }
            "lock-off" => {
                use crate::privacy::Tried;
                let now = self.kept().text("lock-old");
                self.kept().clean(&["lock-old"]);
                match self.code.try_code(&now) {
                    Tried::Open => self.code.take_off().map_err(io)?,
                    Tried::Wrong => return self.refuse(self.t("This is not the code.", "الرمز غير صحيح.")),
                    Tried::Wait(n) => return self.refuse(told_wait(self.lang(), n)),
                }
                return told!(self, "The lock is off.", "ألغيت القفل.");
            }
            "lock-idle" => self.code.set_idle(home::IDLES.get(n(1)).copied().unwrap_or(0)).map_err(io)?,
            "erase-all" => {
                let word = self.kept().text("erase-word");
                if !["احذف", "delete"].contains(&word.trim().to_lowercase().as_str()) {
                    return self.refuse(
                        self.t("Write the word “delete” in the box first.", "اكتب كلمة «احذف» في الخانة أول."),
                    );
                }
                crate::privacy::ask_erase(e.data()).map_err(io)?;
                self.quit();
            }
            "lm-ask" => {
                let Some(a) = self.ui().adding.clone() else { return Ok(None) };
                let link = self.written_link(a.link);
                let got = e.offered(link, &self.kept().text("lm-key")).await;
                if let Some(a) = &mut self.ui().adding {
                    (a.list, a.says) = match got {
                        Ok(l) => (Some(l), String::new()),
                        Err(e) => (None, e.text),
                    };
                }
            }
            "lm-add" => {
                let Some(a) = self.ui().adding.clone() else { return Ok(None) };
                let mut link = self.written_link(a.link);
                let fresh = link.id.is_empty();
                link.model = at(1).into();
                let new = self.told(e.keep_link(link, &self.kept().text("lm-key")).await)?;
                self.kept().clean(&["lm-key", "lm-name", "lm-url"]);
                self.ui().adding = None;
                self.goto("models");
                let x = e.see(|r| r.link(&new).cloned()).unwrap_or_default();
                if x.caps.ok == Some(false) {
                    return Err(crate::pages::said(self.lang(), &x.caps.why).to_string());
                }
                if fresh {
                    return told!(self, "Added, and it answered.", "انضاف، وجرّبنا الاتصال به.");
                }
                return told!(self, "Changed, and it answered.", "تغيّر، وجرّبنا الاتصال به.");
            }
            "lm-try" => {
                e.try_link(at(1)).await;
                let x = e.see(|r| r.link(at(1)).cloned()).unwrap_or_default();
                if x.caps.ok == Some(false) {
                    return Err(crate::pages::said(self.lang(), &x.caps.why).to_string());
                }
                return told!(self, "It answered, and the model is there.", "رد، والنموذج موجود.");
            }
            "lm-quiz" => {
                let r = e.quiz_link(at(1)).await;
                self.told(r)?;
                let q = e.see(|r| r.link(at(1)).map(|x| x.quiz.clone())).unwrap_or_default();
                let n = [q.arabic, q.english, q.table].iter().filter(|x| **x == Some(true)).count();
                return Ok(Some(say!(self.lang(), "It got {n} of 3 right.", "جاوب {n} من 3 صح.")));
            }
            "lm-around" => {
                let l = e.around().await;
                self.ui().around = Some(l);
            }
            "lm-tool" => {
                let Some(p) = self.choose(&["exe"]).await else { return Ok(None) };
                if !batriq_system::cli::fits(&p) {
                    return Err(self.t(
                        "Choose the program itself, a file that ends with exe.",
                        "اختر البرنامج نفسه، ملف ينتهي بـexe.",
                    ));
                }
                if let Some(a) = &mut self.ui().adding {
                    a.link.tool = p.to_string_lossy().into_owned();
                    (a.list, a.says) = (None, String::new());
                }
            }
            "lm-room" => {
                let m = member(at(1))?;
                let to = match n(2) {
                    0 => None,
                    1 => Some(String::new()),
                    i => e.see(|r| crate::pages::models::allowed(r, &id).get(i - 2).map(|x| x.id.clone())),
                };
                self.told(e.act(|r| r.set_room_seat(&id, m, to.as_deref())))?;
            }
            "lm-drop" => e.drop_link(at(1)),
            "sense-look" => {
                let l = e.sensers().await;
                self.ui().sensers = Some(l);
            }
            "sense-set" => {
                let to = Some((at(1).to_string(), at(2).to_string())).filter(|x| !x.0.is_empty());
                let r = e.set_sense(to).await;
                self.told(r)?;
            }
            "lm-stand" => {
                let mut l = e.see(|r| r.set.standby.clone());
                l.retain(|x| x != at(1));
                match at(2) {
                    "first" => l.insert(0, at(1).into()),
                    "on" => l.push(at(1).into()),
                    _ => {}
                }
                self.told(e.act(|r| r.set_standby(l)))?;
            }
            "lm-light" | "lm-seat" => {
                let i = n(if at(0) == "lm-seat" { 2 } else { 1 });
                let x = e.see(|r| i.checked_sub(1).and_then(|i| r.set.links.get(i).cloned()));
                let id = x.as_ref().map(|x| x.id.as_str());
                if at(0) == "lm-seat" {
                    let m = member(at(1))?;
                    self.told(e.act(|r| r.set_seat(m, id)))?;
                } else {
                    self.told(e.act(|r| r.set_light(id)))?;
                }
            }
            "cap" => {
                use crate::pages::usage::{ASKS, COST, MINUTES};
                let i = n(3);
                let pick = |l: [u32; 6]| l.get(i).copied();
                // past the list stands what was saved before: nothing changes
                let (Some(a), Some(m), Some(c)) = (pick(ASKS), pick(MINUTES), pick(COST)) else { return Ok(None) };
                let put = |x: &mut batriq_core::usage::Cap| match at(2) {
                    "asks" => x.asks = Some(a).filter(|n| *n > 0),
                    "minutes" => x.minutes = Some(m).filter(|n| *n > 0),
                    _ => x.cost = Some(f64::from(c)).filter(|n| *n > 0.0),
                };
                if at(1) == "room" {
                    let mut x = e.see(|r| r.get(&id).map(|x| x.budget.clone()).unwrap_or_default());
                    put(&mut x);
                    self.told(e.act(|r| r.set_room_budget(&id, x)))?;
                } else {
                    let mut b = e.see(|r| r.set.budget.clone());
                    put(if at(1) == "month" { &mut b.month } else { &mut b.day });
                    e.act(|r| r.set_budget(b));
                }
            }
            "lm-reach" => {
                use batriq_core::link::Reach;
                let to = [Reach::Here, Reach::Usual, Reach::Wide].get(n(1)).copied().unwrap_or_default();
                self.told(e.act(|r| r.set_reach(&id, to)))?;
            }
            "local" => {
                e.act(|r| r.set_local(on));
                if on { e.close_phone() } else { self.phone_at_start() }
            }
            "hide" => e.act(|r| r.set_hide(on)),
            "seal" => {
                self.told(e.seal(on).await)?;
                return if on {
                    told!(self, "Your records are encrypted. Keep the recovery code outside this computer.", "سجلاتك مشفرة الآن. احفظ رمز الاسترداد بمكان خارج الجهاز.")
                } else {
                    told!(self, "The encryption is off.", "انلغى التشفير.")
                };
            }
            "seal-drop" => {
                self.told(e.drop_plain_copies())?;
                return told!(self, "Deleted.", "انحذفت.");
            }
            "read-only" => self.told(e.act(|r| r.set_read_only(&id, on)))?,
            "shut-in" => self.told(e.act(|r| r.set_shut(&id, on)))?,
            "rule" => {
                let Some(op) = batriq_core::model::Op::read(at(1)) else { return Ok(None) };
                let who = if at(2).is_empty() { None } else { Some(member(at(2))?) };
                let rule = crate::pages::rights::rule_at(op, who.is_none(), n(3));
                self.told(e.act(|r| r.set_rule(&id, who, op, rule)))?;
            }
            "wish" => self.told(e.act(|r| r.answer_wish(&id, at(1), at(2) == "yes", at(3) == "task")))?,
            "grant-back" => {
                self.told(e.act(|r| r.take_back(&id, at(1))))?;
                return told!(
                    self,
                    "Taken back. Whoever was using it stops now.",
                    "انسحب الإذن. ومن كان يستخدمه يوقف الآن."
                );
            }
            "note-add" => {
                let k = format!("note-{}", at(1));
                self.told(e.act(|r| r.remember(key(at(1)).as_deref(), &self.kept().text(&k))))?;
                self.kept().clean(&[&k]);
                return told!(self, "Kept. They read it from the next task on.", "حُفظ، ويقرؤونه من المهمة التالية.");
            }
            "note-save" => {
                let k = format!("ed-{}", at(2));
                if let Some(text) = self.kept().draft(&k) {
                    self.told(e.act(|r| r.edit_note(key(at(1)).as_deref(), at(2), &text)))?;
                }
                self.kept().clean(&[&k]);
                self.ui().note = None;
            }
            "note-sure" => self.told(e.act(|r| r.still_right(at(1))))?,
            "note-both" => self.told(e.act(|r| r.both_right(at(1), at(2))))?,
            "note-keep" => {
                self.told(e.act(|r| r.drop_note(key(at(1)).as_deref(), at(2))))?;
                return told!(self, "Kept, and the other one is gone.", "بقيت هذي، وانحذفت الثانية.");
            }
            "notes-out" => {
                let paper = e.see(|r| r.notes_paper());
                if self.save_as("batriq-memory.json", paper.into_bytes()).await? {
                    return told!(self, "Saved. It holds the notes only.", "انحفظت. فيها الملاحظات فقط.");
                }
            }
            "notes-in" => {
                let Some(f) = self.choose(&["json"]).await else { return Ok(None) };
                if tokio::fs::metadata(&f).await.map_err(io)?.len() > 2_000_000 {
                    return Err(self.t("This file is too large to be a memory.", "هذا الملف أكبر من أن يكون ذاكرة."));
                }
                let text = tokio::fs::read(&f).await.map_err(io)?;
                self.ui().notes_in = Some(String::from_utf8_lossy(&text).into_owned());
            }
            "notes-bring" => {
                let Some(p) = self.ui().notes_in.take() else { return Ok(None) };
                let n = self.told(e.act(|r| r.bring_notes(&p)))?;
                return Ok(Some(say!(self.lang(), "Added: {n}", "أُضيفت: {n}")));
            }
            "keep-add" | "keep-drop" => {
                let (on, place) = (at(0) == "keep-add", at(1) == "place");
                let k = if place { "keep-place" } else { "keep-word" };
                let what = if on { self.kept().text(k) } else { at(2).into() };
                let r = e.act(|r| if place { r.keep_place(&id, &what, on) } else { r.keep_word(&id, &what, on) });
                self.told(r)?;
                if on {
                    self.kept().clean(&[k]);
                    return told!(self, "Nobody gets it from now on. What was sent before cannot be taken back.", "من الآن ما يوصل لأحد. وما انرسل قبل ما نقدر نسحبه.");
                }
            }
            "index-use" => self.told(e.act(|r| r.use_index(&id, on)))?,
            "found-open" => {
                self.open_room(at(1));
                return self.open(at(2)).await;
            }
            "note-drop" => self.told(e.act(|r| r.drop_note(key(at(1)).as_deref(), at(2))))?,
            "use-path" => {
                let p = self.kept().text("path");
                self.use_folder(PathBuf::from(p.trim().trim_matches('"')))?;
                self.kept().clean(&["path"]);
            }
            _ => {
                if let Some(done) = Box::pin(self.on_hub(p)).await {
                    return done;
                }
                if let Some(done) = Box::pin(self.on_drive(p)).await {
                    return done;
                }
                if let Some(done) = Box::pin(self.on_ship(p)).await {
                    return done;
                }
                if let Some(done) = Box::pin(self.on_update(p)).await {
                    return done;
                }
                if let Some(done) = Box::pin(self.on_settings(p)).await {
                    return done;
                }
                if let Some(done) = Box::pin(self.on_phone(p)).await {
                    return done;
                }
                return Box::pin(self.on_skills(p)).await;
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    /// A press goes to the first that knows its name, so two of one name would leave the second without an answer.
    #[test]
    fn no_two_presses_have_one_name() {
        let me = [
            include_str!("actions.rs"),
            include_str!("talks.rs"),
            include_str!("tools.rs"),
            include_str!("ship.rs"),
            include_str!("drive.rs"),
            include_str!("phone.rs"),
            include_str!("update.rs"),
        ]
        .concat();
        let mut seen: Vec<&str> = vec![];
        for line in me.lines().filter(|l| l.starts_with("            \"") && !l.contains(" if ") && l.contains("=>")) {
            let names = line.split("=>").next().unwrap_or("");
            for n in names.split('|').map(|n| n.trim().trim_matches('"')) {
                if n.chars().all(|c| c.is_ascii_lowercase() || c == '-') {
                    assert!(!seen.contains(&n), "two presses are called {n}");
                    seen.push(n);
                }
            }
        }
        assert!(seen.len() > 150, "{}", seen.len());
    }
}
