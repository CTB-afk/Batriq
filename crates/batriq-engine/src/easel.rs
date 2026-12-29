//! The studio of a project: his notes and what became of them, the versions of its look, and its colours. What the studio itself keeps lies beside
//! the project, never inside of it. A change inside is his own press: the files as they were are kept as a point before it, and a project
//! that is only to be read stays as it is.
use crate::*;
use batriq_core::easel::{self, Board, Model, Note, SIZES, Shot, Step, Var, Version, colour, hex};
use batriq_core::errors::need;
use batriq_core::model::Made;
use batriq_core::project::{image_type, inside, list_files, safe_name};
use batriq_core::re;
use batriq_core::text::{Find, head, trim};
use std::collections::BTreeMap;

const GONE_VERSION: &str = "هذه النسخة لم تعد موجودة.";
const MOST_NOTES: usize = 200;
const MOST_VERSIONS: usize = 60;
/// Files larger than this are no style of a page.
const STYLE: u64 = 1_500_000;

/// A colour of the project: with the name it goes by, or none.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Hue {
    pub name: String,
    /// As it is written, and as it is seen. None when it is worked out from others.
    pub value: String,
    pub hex: Option<String>,
    pub uses: usize,
    pub file: String,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Looks {
    pub hues: Vec<Hue>,
    /// Sizes and the rest that has a name and is no colour.
    pub other: Vec<Hue>,
    /// Pictures and signs in the project.
    pub assets: Vec<(String, u64)>,
}
/// Something of a page he keeps for other pages and projects.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keepsake {
    pub id: String,
    pub name: String,
    pub html: String,
    pub from: String,
    pub at: String,
}
/// The pictures of a version, by the screen: the picture, how wide and how tall the page was.
pub type Shots = Vec<(String, Vec<u8>, f64, f64)>;

fn styled(f: &str) -> bool {
    re!(r"\.(css|scss|html?|vue|svelte|jsx|tsx)$", "i").is(f)
}
fn asset(f: &str) -> bool {
    re!(r"\.(png|jpe?g|webp|gif|svg|ico|avif)$", "i").is(f)
}
/// A place inside of the project that a file of its own may take: not there yet.
fn free(root: &Path, name: &str) -> Option<String> {
    let (stem, ext) = name.rsplit_once('.')?;
    let all = std::iter::once(name.to_string()).chain((2..500).map(|n| format!("{stem}-{n}.{ext}")));
    all.into_iter().find(|f| inside(root, f).is_some_and(|p| !p.exists()))
}

impl Rooms {
    fn easel_file(&self, id: &str, rest: &str) -> PathBuf {
        self.home(id, &format!("easel/{rest}"))
    }
    pub fn easel(&self, id: &str) -> Board {
        let b = std::fs::read(self.easel_file(id, "board.json")).ok();
        b.and_then(|b| {
            serde_json::from_slice(&b).inspect_err(|e| tracing::warn!("the studio's page was not read: {e}")).ok()
        })
        .unwrap_or_default()
    }
    /// A picture the studio keeps.
    pub fn easel_picture(&self, id: &str, file: &str) -> Option<PathBuf> {
        let ok = re!(r"^[\w-]+\.(png|jpg|webp)$").is(file);
        Some(self.easel_file(id, file)).filter(|p| ok && p.is_file())
    }
    fn keep_easel(&self, id: &str, b: &Board) -> Act {
        let to = self.easel_file(id, "board.json");
        let half = self.easel_file(id, "board.json.new");
        write(&half, &serde_json::to_vec_pretty(b).map_err(broke)?)?;
        std::fs::rename(&half, &to).map_err(|e| io(&to, e))
    }
    /// What he does on its own page. No file of the project is touched.
    pub fn on_easel<T>(&mut self, id: &str, f: impl FnOnce(&mut Board) -> T) -> Told<T> {
        self.go(id, |s, room| {
            let mut b = s.easel(&room.id);
            let out = f(&mut b);
            s.keep_easel(&room.id, &b)?;
            Ok(out)
        })
    }
    /// The pages in the project, the main one first. One that a command builds has one address.
    pub fn easel_pages(&self, id: &str) -> Vec<String> {
        let Some(room) = self.get(id) else { return vec![] };
        if self.dev_state(room).is_some_and(|d| d.on) {
            return vec!["index.html".into()];
        }
        let mut l: Vec<String> =
            list_files(&self.place(room), 3000).into_iter().filter(|f| re!(r"\.html?$", "i").is(f)).collect();
        l.sort_by_key(|f| (!re!(r"(^|/)index\.html?$", "i").is(f), f.matches('/').count(), f.clone()));
        l.truncate(60);
        l
    }
    /// Where the pages are, and the mark of the command he allowed when they need one. `Err(true)`: they need one and it is not allowed yet.
    pub fn easel_root(&self, id: &str) -> Result<(PathBuf, Option<String>), bool> {
        let room = self.get(id).ok_or(false)?;
        let root = self.base(room).map_err(|_| false)?;
        match self.dev_state(room) {
            Some(d) if d.on => Ok((root.clone(), batriq_system::dev::dev_of(&root).map(|d| d.mark))),
            Some(d) if d.can => Err(true),
            _ => Ok((root, None)),
        }
    }
    /// Where the last look at the page is kept, beside the rest of the studio.
    pub fn easel_dir(&self, id: &str) -> PathBuf {
        self.easel_file(id, "")
    }
    pub fn add_note(&mut self, id: &str, n: Note) -> Told<String> {
        need(!trim(&n.text).is_empty() || n.kind == "move", "اكتب وش تبي يتغيّر.")?;
        let b = self.easel(id);
        need(b.notes.iter().filter(|n| n.task.is_none()).count() < MOST_NOTES, "الملاحظات كثيرة. أرسل اللي عندك أولاً.")?;
        self.on_easel(id, |b| {
            let n = Note { id: fresh(), at: now(), text: head(trim(&n.text), 4000).into(), task: None, ..n };
            let id = n.id.clone();
            b.notes.push(n);
            id
        })
    }
    /// Where a note stands: `open`, `with` them, `done`, or `left` when the task ended without it.
    pub fn note_state(&self, id: &str, n: &Note) -> &'static str {
        let Some(task) = &n.task else { return "open" };
        let t = self.get(id).and_then(|r| r.tasks.iter().find(|t| t.id == *task));
        match t.map(|t| t.status) {
            Some(TaskState::Done) => "done",
            Some(s) if !s.over() => "with",
            _ => "left",
        }
    }
    /// The notes that are not sent yet become one task. `sheet` is the picture with their numbers.
    pub fn send_notes(&mut self, id: &str, sheet: Option<&[u8]>, contest: bool) -> Told<usize> {
        let l: Vec<Note> = self.easel(id).notes.into_iter().filter(|n| n.task.is_none()).collect();
        need(!l.is_empty(), "ما فيه ملاحظات جديدة ترسلها.")?;
        let task = self.ask_easel(id, easel::request(&l), sheet, contest)?;
        self.on_easel(id, |b| {
            for n in b.notes.iter_mut().filter(|n| l.iter().any(|x| x.id == n.id)) {
                n.task = Some(task.clone());
            }
        })?;
        Ok(l.len())
    }
    /// A request of the studio is a task like any other: by its rights, and in the project's own talk. Gives the task.
    pub fn ask_easel(&mut self, id: &str, text: String, picture: Option<&[u8]>, contest: bool) -> Told<String> {
        let image = picture.map(|b| self.attach(id, b)).transpose()?;
        self.add_task(id, NewTask { text, image, contest, ..Default::default() })?;
        Ok(self.get(id).and_then(|r| r.tasks.last()).map(|t| t.id.clone()).unwrap_or_default())
    }

    // ---- versions ----
    fn put_shots(&self, id: &str, shots: Shots) -> Act<BTreeMap<String, Shot>> {
        let mut out = BTreeMap::new();
        for (on, b, width, height) in shots.into_iter().filter(|s| SIZES.contains(&s.0.as_str())) {
            let ext = image_type(&b).ok_or_else(|| broke("no picture"))?;
            let file = format!("{}.{ext}", fresh());
            write(&self.easel_file(id, &file), &b)?;
            out.insert(on, Shot { file, width, height, ..Default::default() });
        }
        Ok(out)
    }
    /// The page as it is, under a name: its pictures, and all the files of the project.
    pub fn keep_look(&mut self, id: &str, name: &str, page: &str, shots: Shots) -> Told<String> {
        self.go(id, |s, room| {
            s.base(room)?;
            let name = head(trim(name), 80).to_string();
            need(!name.is_empty(), "اكتب اسماً للنسخة.")?;
            need(!shots.is_empty(), "ما فيه صورة للصفحة نحفظها.")?;
            let point = s.point(room, "named", &name, None)?;
            let shots = s.put_shots(&room.id, shots)?;
            let first = Step { what: "draft".into(), at: now(), ..Default::default() };
            let v = Version {
                id: fresh(),
                name,
                at: now(),
                page: page.into(),
                point,
                shots,
                steps: vec![first],
                ..Default::default()
            };
            let mut b = s.easel(&room.id);
            let id = v.id.clone();
            b.versions.push(v);
            // the oldest drafts go first; what he approved stays
            while b.versions.len() > MOST_VERSIONS {
                let Some(i) = b.versions.iter().position(|v| v.steps.len() < 2) else { break };
                s.drop_shots(&room.id, &b.versions.remove(i));
            }
            s.keep_easel(&room.id, &b)?;
            s.save(room);
            Ok(id)
        })
    }
    /// A design with no files of its own: a first plan, or a picture the page is to look like. It is kept with the picture it was approved by.
    pub fn keep_design(&mut self, id: &str, name: &str, shots: Shots) -> Told<String> {
        self.go(id, |s, room| {
            let step = |what: &str| Step { what: what.into(), at: now(), ..Default::default() };
            let shots = s.put_shots(&room.id, shots)?;
            let v = Version {
                id: fresh(),
                name: head(name, 80).into(),
                at: now(),
                shots,
                steps: vec![step("draft"), step("approved"), step("built")],
                ..Default::default()
            };
            let id = v.id.clone();
            let mut b = s.easel(&room.id);
            b.versions.push(v);
            s.keep_easel(&room.id, &b)?;
            Ok(id)
        })
    }
    fn drop_shots(&self, id: &str, v: &Version) {
        for x in v.shots.values() {
            let _ = std::fs::remove_file(self.easel_file(id, &x.file));
        }
    }
    /// The next step of a version: `draft`, `approved` or `built`. All its steps are kept with their dates.
    pub fn step_look(&mut self, id: &str, version: &str, what: &str) -> Told<()> {
        need(["draft", "approved", "built"].contains(&what), GONE_VERSION)?;
        self.on_easel(id, |b| {
            let v = b.versions.iter_mut().find(|v| v.id == version)?;
            if v.state() != what {
                v.steps.push(Step { what: what.into(), at: now(), ..Default::default() });
            }
            Some(())
        })?
        .ok_or_else(|| UserError::new(GONE_VERSION))
    }
    /// Its pictures go, and the point of the project's files stays in the timeline.
    pub fn drop_look(&mut self, id: &str, version: &str) -> Told<()> {
        let gone =
            self.on_easel(id, |b| b.versions.iter().position(|v| v.id == version).map(|i| b.versions.remove(i)))?;
        if let Some(v) = gone {
            self.drop_shots(id, &v);
        }
        Ok(())
    }
    /// The project's files as they were in that version.
    pub fn back_to_look(&mut self, id: &str, version: &str) -> Told<()> {
        let v = self
            .easel(id)
            .versions
            .into_iter()
            .find(|v| v.id == version)
            .ok_or_else(|| UserError::new(GONE_VERSION))?;
        let point = v.point.ok_or_else(|| UserError::new("هذه النسخة صورة فقط، ما معها ملفات نرجع لها."))?;
        self.go_to_point(id, &point, None)
    }

    // ---- what the page is to look like ----
    pub fn set_reference(&mut self, id: &str, bytes: &[u8], name: &str, size: (u32, u32)) -> Told<()> {
        self.go(id, |s, room| {
            let Some(ext) = image_type(bytes) else {
                return wrong("الملف ليس صورة PNG أو JPG أو WebP.");
            };
            let mut b = s.easel(&room.id);
            let file = format!("model-{}.{ext}", fresh());
            write(&s.easel_file(&room.id, &file), bytes)?;
            if let Some(m) = b.model.take() {
                let _ = std::fs::remove_file(s.easel_file(&room.id, &m.file));
            }
            b.model = Some(Model {
                file,
                name: head(name, 120).into(),
                width: size.0.into(),
                height: size.1.into(),
                at: now(),
                ..Default::default()
            });
            s.keep_easel(&room.id, &b)
        })
    }
    pub fn drop_reference(&mut self, id: &str) -> Told<()> {
        if let Some(m) = self.on_easel(id, |b| b.model.take())? {
            let _ = std::fs::remove_file(self.easel_file(id, &m.file));
        }
        Ok(())
    }

    // ---- its colours and pictures ----
    /// The files of the project that hold its look, with their text.
    fn styles(&self, room: &Room) -> Vec<(String, String)> {
        let root = self.place(room);
        let l = list_files(&root, 3000).into_iter().filter(|f| styled(f)).take(200);
        l.filter_map(|f| {
            let p = inside(&root, &f)?;
            std::fs::metadata(&p).ok().filter(|m| m.len() <= STYLE)?;
            Some((f, std::fs::read_to_string(p).ok()?))
        })
        .collect()
    }
    pub fn looks_of(&self, id: &str) -> Looks {
        let Some(room) = self.get(id) else { return Looks::default() };
        let root = self.place(room);
        let files = self.styles(room);
        let mut out = Looks::default();
        let mut all: Vec<Hue> = vec![];
        for (f, text) in &files {
            for Var { name, value, .. } in easel::variables(text) {
                if !all.iter().any(|h| h.name == name) {
                    let uses = files
                        .iter()
                        .map(|x| {
                            x.1.matches(&format!("var({name})")).count() + x.1.matches(&format!("var({name},")).count()
                        })
                        .sum();
                    all.push(Hue { hex: colour(&value).map(hex), name, value, uses, file: f.clone() });
                }
            }
        }
        (out.hues, out.other) = all.into_iter().partition(|h| h.hex.is_some());
        let mut loose: BTreeMap<String, (usize, String)> = BTreeMap::new();
        for (f, text) in &files {
            for (h, n) in easel::loose(text) {
                let x = loose.entry(h).or_insert((0, f.clone()));
                x.0 += n;
            }
        }
        let mut loose: Vec<Hue> = loose
            .into_iter()
            .map(|(h, (uses, file))| Hue { value: h.clone(), hex: Some(h), uses, file, ..Default::default() })
            .collect();
        loose.sort_by_key(|h| std::cmp::Reverse(h.uses));
        loose.truncate(24);
        out.hues.extend(loose);
        out.assets = list_files(&root, 3000)
            .into_iter()
            .filter(|f| asset(f))
            .filter_map(|f| Some((f.clone(), std::fs::metadata(inside(&root, &f)?).ok()?.len())))
            .take(300)
            .collect();
        out
    }
    /// He may change it now, and the way it was is safe.
    fn before_look(&self, room: &mut Room, name: &str) -> Act<PathBuf> {
        self.still(room)?;
        need(!room.rights.read_only, "هذا المشروع للقراءة فقط. ألغها أولاً من صلاحيات المشروع.")?;
        let root = self.base(room)?;
        self.point(room, "look", name, None)?;
        Ok(root)
    }
    fn change_files(&self, room: &mut Room, root: &Path, l: Vec<(String, String)>, title: &str) -> Act {
        let kept = room.points.last().map(|p| self.files_at(room, &p.id)).unwrap_or_default();
        need(l.iter().all(|x| kept.contains_key(&x.0)), "ملف في المشروع أكبر من أن نحفظ نسخته، فلم نغيّر شيئاً.")?;
        for (f, text) in l {
            let Some(to) = inside(root, &f) else { continue };
            let half = PathBuf::from(format!("{}.batriq-tmp", to.display()));
            write(&half, text.as_bytes())?;
            std::fs::rename(&half, &to).map_err(|e| {
                let _ = std::fs::remove_file(&half);
                io(&to, e)
            })?;
            let draft = self.kept_copy(room, &to, &f)?;
            room.made.push(Made {
                backup: kept.get(&f).cloned(),
                draft,
                file: f,
                by: Some(Who::User),
                title: title.into(),
                at: now(),
                ..Default::default()
            });
        }
        Ok(())
    }
    /// Another value for colours of the project: by their name, or, without one, wherever the same colour is written. Says how many files changed.
    pub fn paint_look(&mut self, id: &str, l: &[(String, String, String)]) -> Told<usize> {
        for x in l {
            need(colour(&x.2).is_some(), "اكتب اللون بصيغة مثل ‎#6b4a2b‎.")?;
        }
        self.go(id, |s, room| {
            let was = s.styles(room);
            let mut files = was.clone();
            for (name, old, new) in l {
                if name.is_empty() {
                    let Some(old) = colour(old) else { continue };
                    files.iter_mut().for_each(|f| f.1 = easel::repainted(&f.1, old, new));
                } else if let Some((i, t)) =
                    files.iter().enumerate().find_map(|(i, f)| Some((i, easel::with_variable(&f.1, name, new)?)))
                {
                    files[i].1 = t;
                }
            }
            let new: Vec<_> = files.into_iter().zip(&was).filter(|(a, b)| a != *b).map(|x| x.0).collect();
            need(!new.is_empty(), "ما تغيّر شيء: اللون مثل ما هو في الملفات.")?;
            let names: Vec<&str> =
                l.iter().map(|x| if x.0.is_empty() { x.1.as_str() } else { x.0.as_str() }).take(4).collect();
            let title = format!("ألوان: {}", names.join("، "));
            let root = s.before_look(room, &title)?;
            let n = new.len();
            s.change_files(room, &root, new, &title)?;
            s.deed(room, Some(Who::User), "look", &title, "", None, Some(true));
            s.save(room);
            Ok(n)
        })
    }
    /// The colours, sizes and fonts of the project as one file inside of it, which other design programs read too.
    pub fn export_look(&mut self, id: &str, fonts: &[String]) -> Told<String> {
        const TO: &str = "design/tokens.json";
        let l = self.looks_of(id);
        let vars: Vec<Var> = l
            .hues
            .iter()
            .chain(&l.other)
            .enumerate()
            .map(|(i, h)| Var {
                name: if h.name.is_empty() { format!("colour-{}", i + 1) } else { h.name.clone() },
                value: h.value.clone(),
                uses: h.uses,
            })
            .collect();
        need(!vars.is_empty() || !fonts.is_empty(), "ما لقينا ألواناً أو خطوطاً في ملفات المشروع.")?;
        let text = serde_json::to_string_pretty(&easel::tokens(&vars, fonts))
            .map_err(|e| UserError::new(e.to_string()))?
            + "\n";
        self.go(id, |s, room| {
            let root = s.before_look(room, TO)?;
            let to = inside(&root, TO).ok_or_else(|| broke("no place"))?;
            write(&to, text.as_bytes())?;
            s.save(room);
            Ok(TO.into())
        })
    }
    /// What of these colours differs here: the name, the colour now, and the one that comes.
    pub fn coming_look(&self, id: &str, l: &[(String, String)]) -> Vec<(String, String, String)> {
        let now = self.looks_of(id).hues;
        let same = |a: &str, b: &str| a.trim_start_matches('-').eq_ignore_ascii_case(b.trim_start_matches('-'));
        l.iter()
            .filter_map(|(n, c)| {
                let h = now.iter().find(|h| !h.name.is_empty() && same(&h.name, n))?;
                (h.hex != colour(c).map(hex)).then(|| (h.name.clone(), h.value.clone(), c.clone()))
            })
            .collect()
    }
    /// Pictures and signs of his go into the project. Nothing that is there is written over.
    pub fn bring_assets(&mut self, id: &str, l: &[PathBuf]) -> Told<Vec<String>> {
        self.go(id, |s, room| {
            let root = s.before_look(room, "صور وأيقونات")?;
            let mut out = vec![];
            for p in l {
                let name = p.file_name().map(|n| n.to_string_lossy().replace(' ', "-")).unwrap_or_default();
                need(asset(&name), "هذا الملف مو صورة ولا أيقونة.")?;
                need(
                    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= 30_000_000),
                    "الملف ما ينقرأ، أو أكبر من 30 ميجا.",
                )?;
                let to = free(&root, &format!("images/{name}")).ok_or_else(|| broke("no place"))?;
                let at = inside(&root, &to).ok_or_else(|| broke("no place"))?;
                copy(p, &at)?;
                out.push(to);
            }
            s.deed(room, Some(Who::User), "look", &out.join("، "), "", None, Some(true));
            s.save(room);
            Ok(out)
        })
    }

    // ---- his own library, for every project ----
    fn shelf_of_parts(&self) -> PathBuf {
        self.root.join("library")
    }
    pub fn keepsakes(&self) -> Vec<Keepsake> {
        let l = std::fs::read_dir(self.shelf_of_parts()).into_iter().flatten().flatten().map(|e| e.path());
        let l = l.filter(|p| p.extension().is_some_and(|e| e == "json"));
        let mut l: Vec<Keepsake> = l.filter_map(|p| serde_json::from_slice(&std::fs::read(p).ok()?).ok()).collect();
        l.sort_by(|a, b| b.at.cmp(&a.at));
        l
    }
    pub fn keepsake_picture(&self, id: &str) -> Option<PathBuf> {
        let ok = re!(r"^[\w-]+$").is(id);
        Some(self.shelf_of_parts().join(format!("{id}.png"))).filter(|p| ok && p.is_file())
    }
    pub fn keep_keepsake(&mut self, k: Keepsake, picture: &[u8]) -> Told<String> {
        need(!trim(&k.name).is_empty(), "اكتب اسماً للمكوّن.")?;
        let k = Keepsake { id: fresh(), at: now(), name: head(trim(&k.name), 80).into(), ..k };
        let at = self.shelf_of_parts();
        let put = || {
            write(&at.join(format!("{}.png", k.id)), picture)?;
            write(&at.join(format!("{}.json", k.id)), &serde_json::to_vec_pretty(&k).map_err(broke)?)
        };
        put().map_err(|e: Bad| e.told())?;
        Ok(k.id)
    }
    pub fn drop_keepsake(&mut self, id: &str) {
        if re!(r"^[\w-]+$").is(id) {
            for e in ["json", "png"] {
                let _ = std::fs::remove_file(self.shelf_of_parts().join(format!("{id}.{e}")));
            }
        }
    }
    /// A file of the project by its own name, when a member may read it as text: where a thing of the page is written.
    pub fn written_in(&self, id: &str, words: &[&str]) -> Option<(String, usize)> {
        let room = self.get(id)?;
        let l = self.styles(room);
        words
            .iter()
            .filter(|w| w.len() > 1)
            .find_map(|w| l.iter().find_map(|(f, t)| Some((safe_name(f)?, t.lines().position(|x| x.contains(w))? + 1))))
    }
}
