//! The records locked on the disk, when he wants that. The code is kept for him by Windows, and he may write it down.
use crate::saver::database;
use crate::{Engine, Told};
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD as B64;
use batriq_core::errors::UserError;
use batriq_core::when::now_ms;
use batriq_storage::seal::{self, Key};
use batriq_system::{files, win};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;

/// Kept after the lock is taken off too: older copies may be locked with it.
pub const FILE: &str = "records.key";

pub(crate) fn known(data: &Path) -> Option<Key> {
    let b = B64.decode(std::fs::read(data.join(FILE)).ok()?).ok()?;
    Key::from_code(&String::from_utf8(win::unseal(&b).ok()?).ok()?)
}
fn keep(data: &Path, key: &Key) -> std::io::Result<()> {
    let file = data.join(FILE);
    if file.exists() {
        // one that does not open here may open something elsewhere
        std::fs::rename(&file, data.join(format!("records-{}.key", now_ms())))?;
    }
    files::save(&file, B64.encode(win::seal(key.code().as_bytes())?).as_bytes())?;
    // it counts only when it can be read again
    let same = known(data).is_some_and(|k| k.code() == key.code());
    if same { Ok(()) } else { Err(std::io::Error::other("the key did not come back")) }
}
/// Before the app opens: the records are locked, and Windows here does not know the key. Is this the code he wrote down?
pub fn accept(data: &Path, code: &str) -> Result<(), String> {
    let key = Key::from_code(code).ok_or("الرمز 32 حرفاً ورقماً. تأكد منه.")?;
    if !seal::opens(&database(data), &key) {
        return Err("هذا الرمز لا يفتح هذه السجلات.".into());
    }
    keep(data, &key).map_err(|e| format!("ما انحفظ الرمز: {e}"))
}
impl Engine {
    pub fn sealed(&self) -> bool {
        self.0.sealed.load(Relaxed)
    }
    /// The code to write down, while the records are locked.
    pub fn seal_code(&self) -> Option<String> {
        self.sealed().then(|| known(&self.0.data)).flatten().map(|k| k.code())
    }
    /// The copies from before, which anybody can read.
    pub fn plain_copies(&self) -> Vec<PathBuf> {
        if self.sealed() { seal::plain_copies(&database(&self.0.data)) } else { vec![] }
    }
    /// Only when he asked for it, and only those that were not locked.
    pub fn drop_plain_copies(&self) -> Told<usize> {
        let l = self.plain_copies();
        for f in &l {
            std::fs::remove_file(f).map_err(|e| UserError::new(format!("ما انحذفت نسخة: {e}")))?;
        }
        Ok(l.len())
    }
    /// Locks the records, or unlocks them. The key is kept and read again first, so that nothing is ever locked with one that is lost.
    pub async fn seal(&self, on: bool) -> Told<()> {
        if self.see(batriq_engine::Rooms::working) || self.school_busy() {
            return Err(UserError::new("الفريق يشتغل الآن. انتظر يخلصون أو أوقفهم، ثم غيّر التشفير."));
        }
        let bad = |e: String| {
            tracing::error!("the records' lock was not changed: {e}");
            UserError::new("ما تغيّر التشفير، وسجلاتك كما كانت. التفاصيل في سجل الأخطاء.")
        };
        let key = match known(&self.0.data) {
            Some(k) => k,
            None if on => {
                let k = Key::fresh();
                keep(&self.0.data, &k).map_err(|e| bad(e.to_string()))?;
                k
            }
            None => return Err(bad("the key is not known".into())),
        };
        let to = self.0.data.join("backups").join(format!("now-{}.db", now_ms()));
        let done = self.0.saver.with(move |s| {
            s.seal(on, &key)?;
            // from now on there is a copy that is locked too
            if on { s.copy(&to) } else { Ok(()) }
        });
        let done = done.await;
        let now = self.0.saver.with(|s| Ok(s.sealed())).await.unwrap_or(on);
        self.0.sealed.store(now, Relaxed);
        self.tell(crate::Event::Home);
        done.map_err(|e| bad(e.to_string()))
    }
}
