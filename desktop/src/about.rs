//! Which copy of the app is open: its build, how it came here, from where it runs, and whose data it reads.
use batriq_system::update::{EXE, print_of};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Portable,
    Installed,
    /// Run from anywhere else: a trial, or a build being worked on.
    Trial,
}
pub struct About {
    /// The beginning of what the program's file comes to. Two copies with the same one are the same build.
    pub build: String,
    pub exe: PathBuf,
    pub way: Way,
    /// The copy that is installed on this computer, when it is another build than this one.
    pub other: Option<PathBuf>,
}
fn short(p: &Path) -> Option<String> {
    print_of(p).ok().map(|s| s[..10].to_string())
}
fn way(exe: &Path) -> Way {
    let beside = |f: &str| exe.parent().is_some_and(|d| d.join(f).exists());
    match () {
        () if beside("portable.txt") => Way::Portable,
        () if beside("Uninstall.exe") => Way::Installed,
        () => Way::Trial,
    }
}
pub static ABOUT: LazyLock<About> = LazyLock::new(|| {
    let exe = std::env::current_exe().unwrap_or_default();
    let build = short(&exe).unwrap_or_default();
    let theirs = home().join("Programs").join("Batriq").join(EXE);
    let other = short(&theirs).filter(|b| *b != build).map(|_| theirs);
    About { way: way(&exe), build, exe, other }
});
fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
}
/// Is this the place where the installed app keeps his real work?
pub fn his_own(data: &Path) -> bool {
    let low = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
    low(data) == low(&home().join("Batriq"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_copy_says_how_it_came_and_whose_data_it_reads() {
        let d = std::env::temp_dir().join(format!("batriq-about-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join(EXE);
        std::fs::write(&exe, "one").unwrap();
        assert_eq!(way(&exe), Way::Trial);
        let a = short(&exe).unwrap();
        std::fs::write(&exe, "two").unwrap();
        assert_ne!(short(&exe).unwrap(), a, "another build has another mark");
        std::fs::write(d.join("Uninstall.exe"), "").unwrap();
        assert_eq!(way(&exe), Way::Installed);
        std::fs::write(d.join("portable.txt"), "").unwrap();
        assert_eq!(way(&exe), Way::Portable);
        assert!(his_own(&home().join("batriq")) && !his_own(&d));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
