//! The keys of added services. Windows itself locks them to this user of this computer, so a copy of the file is worth nothing elsewhere.
use crate::win::{seal, unseal};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use indexmap::IndexMap;
use std::io;
use std::path::{Path, PathBuf};

pub const FILE: &str = "keys.bin";

/// One file with every key, each sealed by itself.
pub struct Vault {
    file: PathBuf,
}
impl Vault {
    pub fn new(data: &Path) -> Vault {
        Vault { file: data.join(FILE) }
    }
    fn all(&self) -> IndexMap<String, String> {
        std::fs::read(&self.file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    fn write(&self, l: &IndexMap<String, String>) -> io::Result<()> {
        if l.is_empty() {
            return match std::fs::remove_file(&self.file) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        let new = self.file.with_extension("new");
        std::fs::write(&new, serde_json::to_vec(l)?)?;
        std::fs::rename(&new, &self.file)
    }
    pub fn put(&self, id: &str, key: &str) -> io::Result<()> {
        let mut l = self.all();
        l.insert(id.into(), BASE64_STANDARD.encode(seal(key.as_bytes())?));
        self.write(&l)
    }
    /// Nothing when there is none, or when it was sealed on another computer.
    pub fn get(&self, id: &str) -> Option<String> {
        let shut = BASE64_STANDARD.decode(self.all().get(id)?).ok()?;
        String::from_utf8(unseal(&shut).ok()?).ok()
    }
    pub fn drop(&self, id: &str) -> io::Result<()> {
        let mut l = self.all();
        if l.shift_remove(id).is_some() { self.write(&l) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_key_comes_back_and_is_not_readable_in_its_file() {
        let d = std::env::temp_dir().join(format!("batriq-vault-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let v = Vault::new(&d);
        assert_eq!(v.get("a"), None);
        v.put("a", "made-up-value-one").unwrap();
        v.put("b", "مفتاح مصنوع").unwrap();
        assert_eq!(v.get("a").as_deref(), Some("made-up-value-one"));
        assert_eq!(Vault::new(&d).get("b").as_deref(), Some("مفتاح مصنوع"));
        let raw = String::from_utf8_lossy(&std::fs::read(d.join(FILE)).unwrap()).into_owned();
        assert!(!raw.contains("made-up"));
        v.drop("a").unwrap();
        assert_eq!(v.get("a"), None);
        v.drop("b").unwrap();
        assert!(!d.join(FILE).exists(), "nothing is left behind");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
