//! Saving a file so that nothing is lost: written beside the old one, then put in its place.
//! Another program (a backup, a virus scanner, a text editor) may hold the file for a moment, so it is tried again.
use std::fs::{File, copy, rename};
use std::io::{Result, Write};
use std::path::Path;
use std::time::Duration;

pub fn save(file: &Path, data: &[u8]) -> Result<()> {
    let mut name = file.as_os_str().to_owned();
    name.push(".tmp");
    let put = || -> Result<()> {
        let mut f = File::create(&name)?;
        f.write_all(data)?;
        // on the disk before the old one is replaced, so a power cut leaves one of the two whole
        f.sync_all()?;
        rename(&name, file)
    };
    let mut last = put();
    for wait in [25, 50, 100, 250, 500] {
        if last.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(wait));
        last = put();
    }
    last
}
/// A file that cannot be read is kept beside the new one, never written over.
pub fn aside(file: &Path) {
    if !file.exists() {
        return;
    }
    let mut name = file.as_os_str().to_owned();
    name.push(format!(".unreadable-{}", batriq_core::when::now_ms()));
    if let Err(e) = copy(file, name) {
        tracing::error!("a damaged file could not be kept: {e}");
    }
}
