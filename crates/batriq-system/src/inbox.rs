//! A picture the owner downloads from ChatGPT or Gemini reaches the project by itself.
//! Only while a picture is awaited, only files saved after he opened the website for it, and only names those two sites give their pictures.
//! Nothing else in the folder is opened, and the downloaded file itself is never moved or changed.
use batriq_core::model::Who;
use batriq_core::re;
use batriq_core::text::Find;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn downloads() -> PathBuf {
    std::env::var_os("BATRIQ_DOWNLOADS").map(PathBuf::from).unwrap_or_else(|| {
        // the owner may have moved it to another drive
        let own = windows_folder().filter(|p| p.is_absolute());
        own.unwrap_or_else(|| PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Downloads"))
    })
}
fn windows_folder() -> Option<PathBuf> {
    let key = r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";
    let s = windows_registry::CURRENT_USER.open(key).ok()?.get_string("{374DE290-123F-4565-9164-39C4925E467B}").ok()?;
    let named = re!("%([^%]+)%").swap_by(&s, |m| {
        let k = m.group(1).map_or("", |r| &s[r]);
        std::env::var(k).unwrap_or_else(|_| s[m.range()].to_string())
    });
    Some(named.into())
}
#[derive(Debug, Clone, PartialEq)]
pub struct Arrived {
    pub key: String,
    pub at: i64,
    pub path: PathBuf,
}
/// Pictures of this member saved after `since`, oldest first.
pub fn arrived(m: Who, since: i64, dir: &Path) -> Vec<Arrived> {
    let named = |n: &str| {
        re!(r"\.(png|jpe?g|webp)$", "i").is(n)
            && match m {
                Who::Chatgpt => re!("^(chatgpt[ _-]?image|dall.?e)", "i").is(n),
                Who::Gemini => re!("^gemini[ _-]?generated[ _-]?image", "i").is(n),
                _ => false,
            }
    };
    let ms = |t: std::io::Result<SystemTime>| {
        t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64)
    };
    let mut out = vec![];
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        let Some(s) = named(&name).then(|| f.metadata().ok()).flatten() else { continue };
        let at = ms(s.modified()).max(ms(s.created()));
        if s.is_file() && s.len() > 0 && s.len() <= 25_000_000 && at > since {
            out.push(Arrived { key: format!("{name}|{}", s.len()), at, path: f.path() });
        }
    }
    out.sort_by_key(|a| a.at);
    out
}
