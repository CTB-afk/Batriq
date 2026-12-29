//! The app's own next version, from a file or a folder he chose, and the way back to the one before. The change itself is the program's last act, after everything is saved and closed.
use crate::actions::CAME_WITH;
use crate::desk::{Desk, Done};
use crate::{say, told};
use batriq_core::pack;
use batriq_core::words::Lang;
use batriq_system::update::{self as system, Channel, EXE, Fault, KEY, Old, Plan, Release, VERSION, Went};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CHANNEL: &str = "channel";
pub const FOLDER: &str = "updates-at";
/// So many earlier versions stay.
const STAY: usize = 2;

/// What the part of the settings about it shows.
#[derive(Default, Clone)]
pub struct State {
    pub found: Vec<(PathBuf, Result<Release, Fault>)>,
    pub looked: bool,
    pub chosen: Option<(PathBuf, Release)>,
    /// Why the last one was not taken.
    pub bad: Option<Fault>,
    /// What is being done now: 1 the records, 2 the app, 3 the package, 4 closing.
    pub step: usize,
}
static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);
static PLAN: Mutex<Option<Plan>> = Mutex::new(None);
fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}
pub fn shown() -> State {
    state().clone()
}
/// What is left to do once everything is closed.
pub fn planned() -> Option<Plan> {
    PLAN.lock().unwrap_or_else(PoisonError::into_inner).take()
}
fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
fn here() -> Result<PathBuf, Fault> {
    let exe = std::env::current_exe()?;
    // a build that is being worked on has another name or another place, and is not written over by a package
    match exe.parent() {
        Some(d) if exe.file_name().is_some_and(|n| n == EXE) => Ok(d.into()),
        _ => Err(Fault::File(exe.display().to_string())),
    }
}
pub fn channel(desk: &crate::prefs::Prefs) -> Channel {
    if desk.text(CHANNEL) == "beta" { Channel::Beta } else { Channel::Stable }
}
/// The extension that a browser reads from his data is renewed with the app. It says so itself the next time it speaks.
pub fn renew_extension(data: &Path) {
    let d = data.join("extension");
    if !d.join("manifest.json").exists() {
        return;
    }
    for (name, bytes) in pack::each(CAME_WITH) {
        if let Some(name) = name.strip_prefix("extension/")
            && std::fs::read(d.join(name)).ok().as_deref() != Some(bytes)
            && let Err(e) = std::fs::write(d.join(name), bytes)
        {
            tracing::warn!("the extension was not renewed: {name}: {e}");
        }
    }
}
/// After a start: clears what a change left, and gives back what he should hear about it.
pub fn opened(data: &Path) -> Option<Went> {
    if let Ok(d) = here() {
        system::tell_windows(&d);
        // the one before may still be on its way out, and a program that runs cannot be taken away
        std::thread::spawn(move || {
            for wait in [0, 3, 10, 30] {
                std::thread::sleep(std::time::Duration::from_secs(wait));
                system::sweep(&d);
            }
        });
    }
    renew_extension(data);
    let w = system::went(data)?;
    match w.how.as_str() {
        "failed" => Some(w),
        "going" if w.to == VERSION => Some(w),
        _ => None,
    }
}
/// The new one is open and has read his records. The old one, which waits for this, may go.
pub fn say_open(data: &Path) {
    if let Some(w) = system::went(data).filter(|w| w.how == "going" && w.to == VERSION) {
        let _ = system::say_went(data, &Went { how: "opened".into(), ..w });
    }
}
pub fn went_words(l: Lang, w: &Went) -> (String, String) {
    let Went { from, to, .. } = w;
    match (w.how.as_str(), w.back) {
        ("failed", _) => (
            say!(l, "{to} did not open, so {from} is back", "ما فتح الإصدار {to}، ورجعنا إلى {from}"),
            l.t("Your records are as they were.", "سجلاتك كما كانت.").into(),
        ),
        (_, true) => (
            say!(l, "You are back on {to}", "رجعت إلى الإصدار {to}"),
            say!(l, "{from} is kept, if you want it again.", "الإصدار {from} محفوظ لو بغيته."),
        ),
        _ => (
            say!(l, "Updated to {to}", "تحدّث بطريق إلى الإصدار {to}"),
            say!(l, "{from} is kept, if you want to go back.", "الإصدار {from} محفوظ لو بغيت ترجع."),
        ),
    }
}

impl Desk {
    fn step(&self, n: usize) {
        state().step = n;
        self.paint();
    }
    fn refused(&self, f: Fault) -> Done {
        tracing::warn!("a package was not taken: {f:?}");
        state().bad = Some(f);
        Ok(None)
    }
    /// `p` are the parts of the press. None: it is none of these.
    pub(crate) async fn on_update(&self, p: &[String]) -> Option<Done> {
        if !p.first()?.starts_with("update-") {
            return None;
        }
        let r = self.do_update(p).await;
        state().step = 0;
        Some(r)
    }
    async fn do_update(&self, p: &[String]) -> Done {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        match at(0) {
            "update-file" => {
                let Some(f) = self.choose(&[system::ENDING]).await else { return Ok(None) };
                return self.check_update(f).await;
            }
            "update-see" => return self.check_update(PathBuf::from(at(1))).await,
            "update-not" => *state() = State { found: shown().found, looked: shown().looked, ..Default::default() },
            "update-folder" => {
                let Some(f) = self.choose_folder().await else { return Ok(None) };
                self.prefs.set(FOLDER, json!(f.display().to_string()));
                return self.look_for_updates().await;
            }
            "update-look" => return self.look_for_updates().await,
            "update-channel" => {
                self.prefs.set(CHANNEL, json!(if at(1) == "1" { "beta" } else { "stable" }));
                state().bad = None;
            }
            "update-go" => return self.update_now().await,
            "update-back" => return self.go_back(at(1)).await,
            "update-heard" => system::forget_went(self.engine().data()),
            _ => {}
        }
        Ok(None)
    }
    async fn look_for_updates(&self) -> Done {
        let dir = self.prefs.text(FOLDER);
        let found = tokio::task::spawn_blocking(move || {
            let is = |p: &PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(system::ENDING));
            let mut l: Vec<PathBuf> =
                std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(is).take(40).collect();
            l.sort();
            let mut l: Vec<_> = l.into_iter().map(|p| (p.clone(), system::read(&p, KEY))).collect();
            l.sort_by_key(|x| std::cmp::Reverse(x.1.as_ref().map(|r| system::order(&r.version)).unwrap_or_default()));
            l
        });
        let found = found.await.map_err(|e| e.to_string())?;
        let mut s = state();
        (s.found, s.looked, s.bad) = (found, true, None);
        Ok(None)
    }
    async fn check_update(&self, f: PathBuf) -> Done {
        (state().chosen, state().bad) = (None, None);
        let (at, ch) = (f.clone(), channel(&self.prefs));
        let r = tokio::task::spawn_blocking(move || {
            let r = system::read(&at, KEY)?;
            system::fits(&r, VERSION, ch, batriq_storage::SCHEMA)?;
            Ok(r)
        });
        match r.await.map_err(|e| e.to_string())? {
            Ok(r) => state().chosen = Some((f, r)),
            Err(e) => return self.refused(e),
        }
        Ok(None)
    }
    fn busy(&self) -> Result<(), String> {
        if self.engine().see(batriq_engine::Rooms::working) {
            return Err(self.t(
                "They are at work now. Wait for them or stop them first.",
                "الفريق يشتغل الآن. انتظر يخلصون أو أوقفهم أولاً.",
            ));
        }
        Ok(())
    }
    /// The copy of the records that goes with a version, by its name.
    async fn records_for(&self, version: &str) -> Result<String, String> {
        let name = format!("update-{version}-{}.db", now());
        let to = self.engine().data().join("backups").join(&name);
        self.engine().copy_to(to).await.map_err(|e| {
            tracing::error!("{e}");
            self.t(
                "The records could not be copied, so nothing was changed. Is the disk full?",
                "ما قدرنا ننسخ السجلات، فما تغيّر شيء. يمكن القرص ممتلئ؟",
            )
        })?;
        Ok(name)
    }
    async fn update_now(&self) -> Done {
        let Some((file, r)) = shown().chosen else { return Ok(None) };
        self.busy()?;
        let app = match here() {
            Ok(a) => a,
            Err(e) => return self.refused(e),
        };
        self.step(1);
        let records = self.records_for(VERSION).await?;
        self.step(2);
        let old = Old { version: VERSION.into(), schema: batriq_storage::SCHEMA, at: now(), records, files: vec![] };
        let (data, me) = (self.engine().data().to_path_buf(), self.clone());
        let (app2, r2) = (app.clone(), r.clone());
        let new = tokio::task::spawn_blocking(move || {
            // read again: it is the file as it is now that is used
            let now_ = system::read(&file, KEY)?;
            if now_ != r2 {
                return Err(Fault::Changed(EXE.into()));
            }
            let new = system::beside(&app2)?;
            let done = system::keep(&data, &app2, old, &r2.files, STAY).and_then(|()| {
                me.step(3);
                system::unpack(&file, &r2, &new)
            });
            if done.is_err() {
                let _ = std::fs::remove_dir_all(&new);
            }
            done.map(|()| new)
        });
        match new.await.map_err(|e| e.to_string())? {
            Ok(new) => self.leave_for(app, new, r.version, false, None),
            Err(e) => {
                state().chosen = None;
                self.refused(e)
            }
        }
    }
    async fn go_back(&self, version: &str) -> Done {
        self.busy()?;
        let app = match here() {
            Ok(a) => a,
            Err(e) => return self.refused(e),
        };
        let data = self.engine().data().to_path_buf();
        let Some(o) = system::kept(&data).into_iter().find(|o| o.version == version) else {
            return self.refused(Fault::Missing(version.into()));
        };
        // an older app cannot read records of a newer shape: it gets the ones it left
        let records = (batriq_storage::SCHEMA > o.schema).then(|| data.join("backups").join(&o.records));
        if records.as_ref().is_some_and(|r| !r.is_file()) {
            return self.refused(Fault::Missing(o.records));
        }
        self.step(1);
        let copy = self.records_for(VERSION).await?;
        self.step(2);
        let me =
            Old { version: VERSION.into(), schema: batriq_storage::SCHEMA, at: now(), records: copy, files: vec![] };
        let (app2, v) = (app.clone(), version.to_string());
        let new = tokio::task::spawn_blocking(move || {
            let new = system::beside(&app2)?;
            let done = system::bring_back(&data, &v, &new).and_then(|o| system::keep(&data, &app2, me, &o.files, STAY));
            if done.is_err() {
                let _ = std::fs::remove_dir_all(&new);
            }
            done.map(|()| new)
        });
        match new.await.map_err(|e| e.to_string())? {
            Ok(new) => self.leave_for(app, new, version.into(), true, records),
            Err(e) => self.refused(e),
        }
    }
    fn leave_for(&self, app: PathBuf, new: PathBuf, to: String, back: bool, records: Option<PathBuf>) -> Done {
        self.step(4);
        let data = self.engine().data().to_path_buf();
        let went = Went { from: VERSION.into(), to, back, how: "going".into(), why: String::new(), at: now() };
        let last = data.join("backups").join(format!("last-{}.db", now()));
        let plan = Plan { app, new, db: data.join("batriq.db"), now: last, data, went, records };
        *PLAN.lock().unwrap_or_else(PoisonError::into_inner) = Some(plan);
        self.quit();
        Ok(None)
    }

    // ---- the settings in a file ----
    /// What he chose about the window and about how they work. No key, no phone, no sign-in, no permission, and nothing of a project.
    fn settings_out(&self) -> Value {
        let mine: serde_json::Map<String, Value> =
            window_keys().map(|k| (k.to_string(), self.prefs.get(k))).filter(|x| !x.1.is_null()).collect();
        json!({ "app": "Batriq", "kind": "settings", "v": 1, "from": VERSION, "window": mine, "work": self.engine().see(batriq_engine::Rooms::work_settings) })
    }
    pub(crate) async fn on_settings(&self, p: &[String]) -> Option<Done> {
        if !p.first()?.starts_with("settings-") {
            return None;
        }
        Some(self.do_settings(p).await)
    }
    async fn do_settings(&self, p: &[String]) -> Done {
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        let before = self.engine().data().join(BEFORE);
        match at(0) {
            "settings-out" => {
                let text = serde_json::to_vec_pretty(&self.settings_out()).unwrap_or_default();
                if self.save_as("Batriq-settings.json", text).await? {
                    return told!(self, "Your settings are saved.", "انحفظت إعداداتك في الملف.");
                }
            }
            "settings-in" => {
                let Some(f) = self.choose(&["json"]).await else { return Ok(None) };
                let v = tokio::fs::read(&f)
                    .await
                    .ok()
                    .filter(|b| b.len() < 1_000_000)
                    .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
                let v = v.filter(|v| v["app"] == "Batriq" && v["kind"] == "settings" && v["v"] == 1);
                let Some(v) = v else {
                    return Err(self.t("This file does not hold Batriq settings.", "هذا الملف ما فيه إعدادات لبطريق."));
                };
                self.kept().typed(BROUGHT, &v.to_string());
                self.kept().typed(TAKE, "look,general,keys,work");
            }
            "settings-take" => {
                let now = self.kept().text(TAKE);
                let mut l: Vec<&str> = now.split(',').filter(|x| !x.is_empty() && *x != at(1)).collect();
                if at(2) == "on" {
                    l.push(at(1));
                }
                self.kept().typed(TAKE, &l.join(","));
            }
            "settings-not" => self.kept().clean(&[BROUGHT, TAKE]),
            "settings-use" => {
                let v: Value = serde_json::from_str(&self.kept().text(BROUGHT)).unwrap_or_default();
                let take = self.kept().text(TAKE);
                self.keep_settings_before(&before)?;
                self.put_settings(&v, &take)?;
                self.kept().clean(&[BROUGHT, TAKE]);
                return told!(
                    self,
                    "They are in use. The ones before can come back from here.",
                    "انطبقت. وتقدر ترجّع اللي قبلها من هنا."
                );
            }
            "settings-undo" => {
                let v = std::fs::read(&before)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                    .unwrap_or_default();
                self.put_settings(&v, "look,general,keys,work")?;
                let _ = std::fs::remove_file(&before);
                return told!(self, "Your settings from before are back.", "رجعت إعداداتك السابقة.");
            }
            "settings-reset" => {
                self.keep_settings_before(&before)?;
                self.put_settings(&json!({ "window": {}, "work": {} }), "look,general,keys,work")?;
                return told!(
                    self,
                    "Everything is back to how it came. Yours can come back from here.",
                    "رجع كل شيء لوضعه الأصلي. وتقدر ترجّع إعداداتك من هنا."
                );
            }
            _ => {}
        }
        Ok(None)
    }
    fn keep_settings_before(&self, to: &Path) -> Result<(), String> {
        let text = serde_json::to_vec(&self.settings_out()).unwrap_or_default();
        batriq_system::files::save(to, &text).map_err(|e| {
            tracing::error!("{e}");
            self.t(
                "Your settings could not be kept first, so nothing was changed.",
                "ما قدرنا نحفظ إعداداتك الحالية أولاً، فما تغيّر شيء.",
            )
        })
    }
    fn put_settings(&self, v: &Value, take: &str) -> Result<(), String> {
        for part in take.split(',') {
            if part == "work" {
                self.told(self.engine().act(|r| r.use_work_settings(&v["work"])))?;
            }
            for k in keys_in(part) {
                // only a value of the kind it has here
                let new = &v["window"][*k];
                if new.is_null() || crate::pages::update::fine(k, new) {
                    self.prefs.set(k, new.clone());
                }
            }
        }
        let me = self.clone();
        self.with_app(move |a| {
            me.wear(a);
            me.paint();
        });
        Ok(())
    }
}
const BEFORE: &str = "settings-before.json";
pub const BROUGHT: &str = "settings-brought";
pub const TAKE: &str = "settings-take";
pub fn may_undo(data: &Path) -> bool {
    data.join(BEFORE).exists()
}
pub fn keys_in(part: &str) -> &'static [&'static str] {
    match part {
        "general" => crate::pages::home::keys_of(0),
        "look" => crate::pages::home::keys_of(1),
        "keys" => crate::pages::home::keys_of(6),
        _ => &[],
    }
}
fn window_keys() -> impl Iterator<Item = &'static str> {
    ["general", "look", "keys"].into_iter().flat_map(|p| keys_in(p).iter().copied())
}
