//! What stays on the phone between two starts: its own key, and the one computer it belongs to. No project, no word and no picture.
use batriq_remote::wire::{hex, new_keys, unhex};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub name: String,
    pub english: Option<bool>,
    /// The address of the computer, and the open half of its key.
    pub at: String,
    pub pc: String,
    secret: String,
}
pub struct Store(PathBuf);
impl Store {
    pub fn new(dir: &Path) -> Store {
        Store(dir.join("companion.json"))
    }
    pub fn read(&self) -> Kept {
        std::fs::read(&self.0).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn write(&self, k: &Kept) -> std::io::Result<()> {
        if let Some(d) = self.0.parent() {
            std::fs::create_dir_all(d)?;
        }
        let new = self.0.with_extension("new");
        std::fs::write(&new, serde_json::to_vec(k)?)?;
        std::fs::rename(&new, &self.0)
    }
}
impl Kept {
    pub fn paired(&self) -> bool {
        !self.pc.is_empty() && !self.secret.is_empty()
    }
    pub fn secret(&self) -> Vec<u8> {
        unhex(&self.secret).unwrap_or_default()
    }
    pub fn computer(&self) -> Vec<u8> {
        unhex(&self.pc).unwrap_or_default()
    }
    /// A new key for every pairing, so an access that was taken back is worth nothing.
    pub fn renew(&mut self) -> Option<Vec<u8>> {
        let k = new_keys().ok()?;
        self.secret = hex(&k.secret);
        Some(k.secret)
    }
    /// The computer took the access back: nothing of it stays.
    pub fn forget(&mut self) {
        (self.pc, self.secret) = (String::new(), String::new());
    }
}
