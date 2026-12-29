//! Another program, such as an editor, asks for a file here: `Batriq.exe --open file:line:column`, or with
//! `--ask from-to` puts those lines in the box of the project's talk. Only files of his own projects, and nothing is sent or run.
use super::*;
use serde_json::{Value, json};
use std::path::Path;

fn asked(data: &Path) -> PathBuf {
    data.join("code").join("asked.json")
}
/// The file, and the line and column when they are there. A drive's own `:` is not one of them.
fn parts(s: &str) -> (String, usize, usize) {
    let mut name = s;
    let mut l = vec![];
    while let Some((a, b)) = name.rsplit_once(':').filter(|x| l.len() < 2 && x.0.len() > 1) {
        let Ok(n) = b.parse::<usize>() else { break };
        l.insert(0, n);
        name = a;
    }
    (name.into(), l.first().copied().unwrap_or(1).max(1), l.get(1).copied().unwrap_or(1).max(1))
}
/// Leaves what was asked for where the open app reads it. True when there is such an order.
pub fn leave(data: &Path, args: &[String]) -> bool {
    let after = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1));
    let Some(what) = after("--open") else { return false };
    let (name, line, col) = parts(what);
    let Ok(full) = std::path::absolute(name) else { return false };
    let lines = after("--ask")
        .and_then(|r| r.split_once('-'))
        .and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)));
    let v = json!({ "file": full, "line": line, "column": col, "ask": lines });
    let to = asked(data);
    let _ = to.parent().map(std::fs::create_dir_all);
    std::fs::write(to, v.to_string()).is_ok()
}
/// Opens what was asked for, if anything was.
pub fn take(desk: &Desk) {
    let Some(data) = DATA.get() else { return };
    let to = asked(data);
    let Ok(t) = std::fs::read_to_string(&to) else { return };
    let _ = std::fs::remove_file(&to);
    let Ok(v) = serde_json::from_str::<Value>(&t) else { return };
    let full = PathBuf::from(v["file"].as_str().unwrap_or(""));
    // the nearest project around it
    let found = desk.engine().see(|r| {
        let l = r.list().into_iter().filter_map(|g| {
            let root = r.folder_of(&g.id).ok()?;
            Some((g.id, files::relative(&root, &full)?, root))
        });
        l.min_by_key(|x| x.1.len())
    });
    let Some((room, rel, root)) = found else {
        let name = full.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        return desk.say(
            desk.t(
                &format!("“{name}” is not in one of your projects here."),
                &format!("الملف «{name}» مو في مشروع من مشاريعك هنا."),
            ),
            true,
        );
    };
    desk.open_room(&room);
    if let (Some(a), Some(b)) = (v["ask"][0].as_u64(), v["ask"][1].as_u64()) {
        let (a, b) = (a.max(1) as usize, b.max(a) as usize);
        match files::read(&root, &rel) {
            Ok((t, _)) => {
                let l: Vec<&str> = t.lines().skip(a - 1).take((b + 1 - a).min(MOST_ASKED)).collect();
                let was = desk.kept().text(&format!("box-{room}"));
                let was = if was.trim().is_empty() { String::new() } else { format!("{}\n\n", was.trim_end()) };
                desk.write_box(Some(format!("{was}`{rel}:{a}`\n```\n{}\n```\n", l.join("\n"))));
            }
            Err(e) => desk.say(e.to_string(), true),
        }
        return;
    }
    let at = |k: &str| (v[k].as_u64().unwrap_or(1).max(1) - 1).to_string();
    let order = ["open-at".to_string(), rel, at("line"), at("column")];
    desk.goto("code");
    desk.with_app(move |_| act(&order));
}
/// More lines than this are not put in the box.
const MOST_ASKED: usize = 200;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_line_is_not_taken_from_the_drive() {
        assert_eq!(parts(r"F:\a b\cart.js"), (r"F:\a b\cart.js".into(), 1, 1));
        assert_eq!(parts(r"F:\a b\cart.js:12"), (r"F:\a b\cart.js".into(), 12, 1));
        assert_eq!(parts(r"F:\a b\اقرأني.md:12:3"), (r"F:\a b\اقرأني.md".into(), 12, 3));
        assert_eq!(parts("F:"), ("F:".into(), 1, 1));
    }
    #[test]
    fn an_order_is_left_once_and_only_when_there_is_one() {
        let d = std::env::temp_dir().join(format!("batriq-call-{}", std::process::id()));
        let l = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(!leave(&d, &l(&["app", "--back"])) && !leave(&d, &l(&["app", "--open"])));
        assert!(leave(&d, &l(&["app", "--open", r"C:\x\y.rs:4", "--ask", "4-9"])));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(asked(&d)).unwrap()).unwrap();
        assert_eq!((v["line"].as_u64(), v["ask"][1].as_u64()), (Some(4), Some(9)));
        let _ = std::fs::remove_dir_all(d);
    }
}
