//! The phone's app in a window of the computer, to try it without a phone. The same screens and the same talk.
#![windows_subsystem = "windows"]
use std::path::PathBuf;

fn main() {
    let beside = || std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("companion-data")));
    let data = std::env::var_os("COMPANION_DATA")
        .map(PathBuf::from)
        .or_else(beside)
        .unwrap_or_else(|| "companion-data".into());
    if let Err(e) = companion::run(data, "windows") {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
