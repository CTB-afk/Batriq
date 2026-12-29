//! Reads a public collection of skills from its link. Only text is read, at one fixed version; nothing of it is run or installed.
//! Each skill is checked before it is kept, and nothing changes when most of it did not arrive.
use crate::{Engine, Event, lock};
use batriq_core::errors::{Told, UserError, need};
use batriq_core::shelf::*;
use batriq_core::text::head;
use batriq_core::when::{now, now_ms};
use futures_util::{FutureExt, StreamExt, stream};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use tokio::sync::OnceCell;

const AT_ONCE: usize = 12;
const TOO_BIG: u64 = 300_000;

/// One file of the repository.
#[derive(Clone)]
struct File {
    path: String,
    sha: String,
    size: u64,
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}
fn part(s: &str) -> String {
    let keep = |b: u8| b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b);
    s.bytes().map(|b| if keep(b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}
fn licence(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    let Some(rest) = p.strip_prefix("license").or_else(|| p.strip_prefix("licence")) else { return false };
    let word = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    rest.is_empty() || rest.strip_prefix('.').is_some_and(word)
}
impl Engine {
    /// Starts to read a collection. How far it is stands in `shelf.job`.
    pub fn add_collection(&self, link: &str) -> Told<()> {
        self.may_leave()?;
        let repo = repo_of(link)
            .ok_or_else(|| UserError::new("اكتب رابط مستودع في GitHub، مثل github.com/anthropics/skills."))?;
        {
            let mut r = lock(&self.0.rooms);
            need(!r.shelf.job.as_ref().is_some_and(|j| j.status == "running"), "يقرأ مستودعاً الآن. انتظره يخلص.")?;
            r.shelf.job =
                Some(Job { repo: repo.clone(), status: "running".into(), at: now_ms(), ..Default::default() });
        }
        self.tell(Event::Skills);
        let me = self.clone();
        self.0.run.spawn(async move {
            let over = me.0.over.clone();
            let r = tokio::select! {
                () = over.cancelled() => return,
                r = me.read_collection(&repo) => r,
            };
            me.shelf_job(|j| match r {
                Ok((found, held)) => (j.status, j.found, j.held) = ("done".into(), Some(found), Some(held)),
                Err(why) => (j.status, j.why) = ("failed".into(), Some(why)),
            });
            me.tell(Event::Skills);
        });
        Ok(())
    }
    fn shelf_job(&self, f: impl FnOnce(&mut Job)) {
        if let Some(j) = &mut lock(&self.0.rooms).shelf.job {
            f(j);
        }
    }
    async fn record(&self, url: String) -> Result<Value, String> {
        let t = self.0.outside.fetch(url, true).await?;
        serde_json::from_str(&t).map_err(|_| "GitHub رد بشيء ما نفهمه. جرّب مرة ثانية.".into())
    }
    async fn read_collection(&self, repo: &str) -> Result<(usize, usize), String> {
        let api = format!("https://api.github.com/repos/{repo}");
        let info = self.record(api.clone()).await?;
        let last = self.record(format!("{api}/commits/{}", part(&text(&info["default_branch"])))).await?;
        let sha = text(&last["sha"]);
        let tree = self.record(format!("{api}/git/trees/{sha}?recursive=1")).await?;
        let files: Vec<File> = tree["tree"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|x| x["type"] == "blob")
            .map(|x| File { path: text(&x["path"]), sha: text(&x["sha"]), size: x["size"].as_u64().unwrap_or(0) })
            .collect();
        let key = repo.to_lowercase();
        let k = known(&key);
        let list = skills_of(&files, &text(&info["name"]), k);
        if list.is_empty() {
            return Err("ما فيه مهارات في هذا المستودع. لازم يكون فيه ملفات SKILL.md.".into());
        }
        if list.len() > MAX_IN {
            return Err(format!("فيه أكثر من {MAX_IN} مهارة، وهذا أكثر من اللي نقدر نفحصه."));
        }
        self.shelf_job(|j| j.total = list.len());
        self.tell(Event::Skills);

        let raw = |p: &str| {
            let p: Vec<String> = p.split('/').map(part).collect();
            format!("https://raw.githubusercontent.com/{repo}/{sha}/{}", p.join("/"))
        };
        let has: HashMap<&str, &str> = files.iter().map(|f| (f.path.as_str(), f.sha.as_str())).collect();
        // the same licence lies beside many skills, and is read once
        let laws: HashMap<&str, OnceCell<String>> = files
            .iter()
            .filter(|f| licence(f.path.rsplit('/').next().unwrap_or("")))
            .map(|f| (f.sha.as_str(), OnceCell::new()))
            .collect();
        let law = async |path: &str| -> Result<String, String> {
            let cell = has.get(path).and_then(|s| laws.get(s)).ok_or("missing")?;
            cell.get_or_try_init(|| self.0.outside.fetch(raw(path), false)).await.cloned()
        };
        let root = files.iter().find(|f| licence(&f.path));
        let mut license = info["license"]["spdx_id"].as_str().filter(|s| open_license(s)).map(str::to_string);
        if license.is_none()
            && let Some(r) = root
        {
            // GitHub did not know its name, the text says it
            license = Some(license_of(&law(&r.path).await.unwrap_or_default()).to_string()).filter(|l| open_license(l));
        }

        let notices: Mutex<Vec<String>> = Mutex::default();
        let note = |t: String| {
            let mut l = lock(&notices);
            if !t.is_empty() && !l.contains(&t) {
                l.push(t);
            }
        };
        let told = Mutex::new(0);
        let one = async |x: &(String, File)| -> (Result<Passed, String>, bool) {
            let (slug, f) = x;
            let got = async {
                if f.size > TOO_BIG {
                    return Ok(Err("أكبر من اللي يقدر الأعضاء يقرؤونه".to_string()));
                }
                let mut lic = license.clone();
                let dir = f.path.rfind('/').map_or("", |i| &f.path[..=i]);
                let own = ["LICENSE.txt", "LICENSE", "LICENSE.md"].map(|n| format!("{dir}{n}"));
                let own = own.into_iter().find(|n| has.contains_key(n.as_str()) && root.is_none_or(|r| r.path != *n));
                if let Some(own) = own.filter(|n| root.is_none_or(|r| has.get(n.as_str()) != Some(&r.sha.as_str()))) {
                    let t = law(&own).await?;
                    let l = license_of(&t);
                    if open_license(l) {
                        note(t);
                    }
                    lic = Some(l.into());
                }
                let t = self.0.outside.fetch(raw(&f.path), false).await?;
                Ok::<_, String>(inspect(&t, slug, k, lic.as_deref(), true))
            };
            let got = got.await;
            self.shelf_job(|j| j.done += 1);
            let soon = {
                let mut at = lock(&told);
                let soon = now_ms() - *at > 700;
                if soon {
                    *at = now_ms();
                }
                soon
            };
            if soon {
                self.tell(Event::Skills);
            }
            match got {
                Ok(r) => (r, false),
                Err(_) => (Err("ما وصل نصها من GitHub".into()), true),
            }
        };
        let checked: Vec<_> = stream::iter(list.iter().map(|x| one(x).map(move |r| (x, r))).collect::<Vec<_>>())
            .buffer_unordered(AT_ONCE)
            .collect()
            .await;
        if checked.iter().filter(|c| c.1.1).count() * 4 > list.len() {
            return Err("ما وصلت أغلب المهارات من GitHub. ما غيّرنا شيئاً، جرّب مرة ثانية.".into());
        }
        if let (Some(r), true) = (root, license.is_some()) {
            note(law(&r.path).await.unwrap_or_default());
        }
        let (mut skills, mut held, mut texts) = (vec![], vec![], vec![]);
        for ((slug, f), (r, _)) in checked {
            match r {
                Ok(g) => {
                    let id = format!("{}--{slug}", pack_slug(&key));
                    texts.push((id.clone(), g.text));
                    skills.push(Ready {
                        id,
                        slug: slug.clone(),
                        name: k.name(slug).cloned().unwrap_or_else(|| spaced(&g.name)),
                        en: slug.replace('-', " "),
                        when: g.when,
                        area: k.area.clone().unwrap_or_else(|| "code".into()),
                        on: true,
                        cut: g.cut,
                        license: g.license,
                        url: format!("https://github.com/{repo}/blob/{sha}/{}", f.path),
                        ..Default::default()
                    });
                }
                Err(why) => held.push(Kept { name: slug.clone(), why, ..Default::default() }),
            }
        }
        skills.sort_by(|a, b| a.slug.cmp(&b.slug));
        held.sort_by(|a, b| a.name.cmp(&b.name));
        let or = |v: &Value, other: &str| v.as_str().unwrap_or(other).to_string();
        let count = (skills.len(), held.len());
        let pack = Pack {
            key: key.clone(),
            repo: or(&info["full_name"], repo),
            title: k.title.clone().unwrap_or_else(|| or(&info["name"], repo)),
            sha,
            at: now(),
            license,
            notice: head(&lock(&notices).join("\n\n----\n\n"), 60_000).into(),
            skills,
            held,
            ..Default::default()
        };
        self.keep_collection(pack, texts).await?;
        Ok(count)
    }
    /// The texts first, then the collection: a skill is never offered whose text is not there.
    async fn keep_collection(&self, pack: Pack, texts: Vec<(String, String)>) -> Result<(), String> {
        let new: HashSet<&String> = texts.iter().map(|t| &t.0).collect();
        let (to, old): (Vec<PathBuf>, Vec<PathBuf>) = self.see(|r| {
            let was = r.shelf.packs.iter().filter(|p| p.key == pack.key && !p.seed).flat_map(|p| &p.skills);
            (
                texts.iter().map(|t| r.shelf.file(&t.0)).collect(),
                was.filter(|s| !new.contains(&s.id)).map(|s| r.shelf.file(&s.id)).collect(),
            )
        });
        let write = move || -> std::io::Result<()> {
            for (file, (_, t)) in to.iter().zip(&texts) {
                if let Some(d) = file.parent() {
                    std::fs::create_dir_all(d)?;
                }
                batriq_system::files::save(file, t.as_bytes())?;
            }
            Ok(())
        };
        let done = tokio::task::spawn_blocking(write).await.map_err(std::io::Error::other).and_then(|r| r);
        done.map_err(|e| {
            tracing::error!("a collection was not kept: {e}");
            "ما قدرنا نحفظ نصوص المهارات على جهازك. تأكد من المساحة وجرّب مرة ثانية.".to_string()
        })?;
        self.act(|r| r.change_shelf(|s| s.take_in(pack)));
        for f in old {
            let _ = std::fs::remove_file(f);
        }
        Ok(())
    }
}
fn spaced(name: &str) -> String {
    let (mut out, mut gap) = (String::new(), false);
    for c in name.chars() {
        let now = matches!(c, '-' | '_');
        if !(now && gap) {
            out.push(if now { ' ' } else { c });
        }
        gap = now;
    }
    out
}
/// Each skill once. The original of one is taken before its translations.
fn skills_of(files: &[File], repo: &str, k: &Known) -> Vec<(String, File)> {
    let mut l: Vec<&File> = files
        .iter()
        .filter(|f| f.path.rsplit('/').next().is_some_and(|n| n.eq_ignore_ascii_case("skill.md")))
        .collect();
    l.sort_by_key(|f| translated(&f.path));
    let mut seen = HashSet::new();
    let mut out = vec![];
    for f in l {
        let name = slug(f.path.rsplit('/').nth(1).unwrap_or(repo));
        if seen.insert(name.clone()) && k.takes(&name) {
            out.push((name, f.clone()));
        }
    }
    out
}
