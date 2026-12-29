//! How the app itself is: its database, its copies, what it costs the computer, and what it left behind.
use crate::{Engine, database};
use batriq_engine::Power;
use batriq_system::load::{self, Load};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Health {
    /// The database is whole.
    pub sound: bool,
    pub database: u64,
    pub load: Load,
    pub battery: bool,
    /// The computer beside it.
    pub machine: load::Machine,
    /// May it write where its data is?
    pub writes: bool,
    /// Tasks that are said to be at work while nobody is at them.
    pub idle: usize,
    /// What the app left behind and needs no more.
    pub left: u64,
}
fn size(p: &Path) -> u64 {
    match p.symlink_metadata() {
        Ok(m) if m.is_dir() => std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| size(&e.path())).sum(),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}
fn inside(p: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect()
}
fn named(p: &Path, f: impl Fn(&str) -> bool) -> bool {
    p.file_name().is_some_and(|n| f(&n.to_string_lossy()))
}
impl Engine {
    /// Is power saved now? One member at a time then, and the usage is not asked for by itself.
    pub fn save_power(&self) {
        let tight = load::now().tight();
        let on = match self.see(|r| r.set.power) {
            Power::Always => true,
            Power::Never => false,
            Power::Battery => load::on_battery(),
        };
        if self.see(|r| r.saving) != (on || tight) {
            tracing::info!("saving power: {} (short of memory: {tight})", on || tight);
            self.act(|r| r.saving = on || tight);
            self.tell(crate::Event::Home);
        }
    }
    /// Only what this app made for a while, and nothing of his: copies of a project whose turn is over, trials of a backup, and files that were not finished.
    fn leftovers(&self) -> Vec<PathBuf> {
        let data = self.data();
        let mut l = vec![];
        if !self.see(|r| r.working()) {
            // the work of a project that could not be read may not be over
            let hurt = self.hurt();
            let over = |p: &&PathBuf| !named(p, |n| hurt.iter().any(|h| h.room == n));
            l.extend(inside(&data.join("rooms")).iter().filter(over).flat_map(|r| inside(&r.join("work"))));
        }
        let half = |n: &str| (n.starts_with("trial-") && n.ends_with(".tmp")) || n.ends_with(".part");
        l.extend(inside(&data.join("backups")).into_iter().filter(|p| named(p, half)));
        l.extend(
            inside(&data.join("logs")).into_iter().filter(|p| named(p, |n| n.starts_with("app.") && n != "app.log")),
        );
        l
    }
    /// Gives how much came free.
    pub fn clean(&self) -> u64 {
        let mut free = 0;
        for p in self.leftovers() {
            let n = size(&p);
            let done = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
            match done {
                Ok(()) => free += n,
                Err(e) => tracing::warn!("a leftover stays: {e}"),
            }
        }
        free
    }
    pub async fn health(&self) -> Health {
        let sound = self.0.saver.with(|s| s.check()).await.is_ok();
        let load = {
            // two looks, so that the processor's share is of this moment
            load::now();
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
            load::now()
        };
        let data = self.data().to_path_buf();
        let more = tokio::task::spawn_blocking(move || {
            let probe = data.join(format!(".write-{}.part", std::process::id()));
            let writes = std::fs::write(&probe, "x").is_ok() && std::fs::remove_file(&probe).is_ok();
            (load::machine(&data), writes)
        });
        let (machine, writes) = more.await.unwrap_or_default();
        let db = database(self.data());
        let wal = db.with_file_name("batriq.db-wal");
        Health {
            sound,
            machine,
            writes,
            idle: self.see(batriq_engine::Rooms::idle_tasks),
            database: size(&db) + size(&wal),
            load,
            battery: load::on_battery(),
            left: self.leftovers().iter().map(|p| size(p)).sum(),
        }
    }
}
