//! What he chose on this computer about the window itself. The team's own settings are the engine's.
use batriq_core::Read;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

pub struct Prefs {
    file: PathBuf,
    data: Mutex<Value>,
}
impl Prefs {
    pub fn open(dir: &Path) -> Prefs {
        let file = dir.join("window.json");
        let data = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        Prefs { file, data: Mutex::new(data.filter(Value::is_object).unwrap_or_else(|| json!({}))) }
    }
    fn data(&self) -> MutexGuard<'_, Value> {
        self.data.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn get(&self, k: &str) -> Value {
        self.data().at(k).clone()
    }
    pub fn on(&self, k: &str, unless_said: bool) -> bool {
        self.get(k).as_bool().unwrap_or(unless_said)
    }
    pub fn text(&self, k: &str) -> String {
        self.data().s(k).into()
    }
    pub fn set(&self, k: &str, v: Value) {
        let mut d = self.data();
        if d[k] == v {
            return;
        }
        d[k] = v;
        if let Err(e) = batriq_system::files::save(&self.file, d.to_string().as_bytes()) {
            tracing::error!("the window's settings are not kept: {e}");
        }
    }
    /// Who is in the team of a new project.
    /// Has he chosen whom he begins with?
    pub fn chose_team(&self) -> bool {
        !self.data().l("team").is_empty()
    }
    pub fn team(&self) -> Vec<String> {
        let ids = batriq_core::words::IDS;
        let l: Vec<String> =
            ids.iter().filter(|m| self.data().l("team").iter().any(|x| x == *m)).map(|m| m.to_string()).collect();
        if l.is_empty() { ids.iter().map(|m| m.to_string()).collect() } else { l }
    }
}
