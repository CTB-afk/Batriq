//! Every word of the window is there in Arabic, and no translation is left for a word that is gone.
use std::collections::BTreeSet;
use std::path::Path;

/// The text between the quotes that open right after `from`.
fn quoted(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut l = s.chars();
    while let Some(c) = l.next() {
        match c {
            '"' => return Some(out),
            '\\' => out.push(l.next()?),
            c => out.push(c),
        }
    }
    None
}
#[test]
fn every_word_is_there_in_arabic() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut used = BTreeSet::new();
    for f in std::fs::read_dir(root.join("ui")).expect("the screens") {
        let f = f.expect("a file").path();
        if f.extension().is_some_and(|x| x == "slint") {
            let s = std::fs::read_to_string(&f).expect("read");
            used.extend(s.split("@tr(\"").skip(1).map(|x| quoted(x).expect("closed")));
        }
    }
    let po = std::fs::read_to_string(root.join("lang/ar/LC_MESSAGES/batriq-desktop.po")).expect("the words");
    let mut there = BTreeSet::new();
    for one in po.split("msgid \"").skip(2) {
        let id = quoted(one).expect("closed");
        let ar = quoted(one.split("msgstr \"").nth(1).expect("a translation")).expect("closed");
        assert!(ar.chars().any(|c| ('\u{600}'..='\u{6ff}').contains(&c)), "«{id}» is not in Arabic");
        assert_eq!(id.matches("{}").count(), ar.matches("{}").count(), "{id}");
        there.insert(id);
    }
    assert_eq!(used, there);
}

/// Close, minimise and zoom stay at the window's own top right in every language: one group, placed from the right edge,
/// and nothing in it asks which way the language runs.
#[test]
fn the_window_buttons_never_change_sides() {
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    let read = |f: &str| std::fs::read_to_string(ui.join(f)).expect(f);
    let shell = read("shell.slint");
    let from = shell.find("component Light ").expect("the buttons are drawn in shell.slint");
    let to = from + shell[from..].find("component Item ").expect("and end before the rows");
    for mirrors in ["Theme.at", "Theme.rtl", "layout-order"] {
        assert!(!shell[from..to].contains(mirrors), "{mirrors} would turn them round");
    }
    let place = |c: &str| shell[from..to].find(c).unwrap_or_else(|| panic!("{c} is missing"));
    assert!(place("x: 40px; ink: #ff5f57") < place("x: 20px; ink: #febc2e"), "red is the one at the edge");
    let mut there = 0;
    for f in std::fs::read_dir(&ui).expect("the screens").flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        let s = if name.ends_with(".slint") { read(&name) } else { continue };
        there += s.lines().filter(|l| l.trim_start().starts_with("Lights {")).count();
    }
    let app = read("app.slint");
    let windows = app.lines().filter(|l| l.contains("inherits Window")).count();
    assert_eq!(there, windows, "one group for a whole window");
    assert_eq!(app.matches("Lights { x: root.width - self.width - 16px; y: 14px; }").count(), windows);
}
