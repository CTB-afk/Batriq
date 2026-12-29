//! Git, through his own program and with what he already set in it. Reading never runs anything the project brings;
//! what changes something is done only when he asks for it.
use crate::files::{Got, inside};
use crate::term::which;
use batriq_system::run::{self, Way};
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct State {
    pub branch: String,
    /// The branch it follows elsewhere, and how many commits each is before the other.
    pub follows: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub files: Vec<File>,
    /// Two branches could not be joined by themselves.
    pub merging: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub rel: String,
    /// Its name before.
    pub was: Option<String>,
    /// What is ready to be kept, and what is not: M A D R, ? for a new one, U where two sides differ.
    pub ready: char,
    pub open: char,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Commit {
    pub id: String,
    pub by: String,
    pub at: i64,
    pub text: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    pub name: String,
    pub now: bool,
    /// Only on the other side.
    pub far: bool,
}
pub fn here() -> bool {
    which("git").is_some()
}
/// Read only: hooks, watchers and programs the project names are not started.
const QUIET: [&str; 8] = [
    "-c",
    "core.fsmonitor=false",
    "-c",
    "core.hooksPath=NUL",
    "-c",
    "core.quotePath=false",
    "--no-optional-locks",
    "--no-pager",
];
async fn git(root: &Path, args: &[&str], limit: u64, own: bool) -> Result<String, String> {
    let git = which("git").ok_or("no git")?;
    let quiet: &[&str] = if own { &["-c", "core.quotePath=false", "--no-pager"] } else { &QUIET };
    let args: Vec<String> = quiet.iter().chain(args).map(|a| (*a).to_string()).collect();
    let way = Way { cwd: Some(root), limit: Duration::from_secs(limit), ..Default::default() };
    // it asks for nothing where nobody can answer
    let env = [("GIT_TERMINAL_PROMPT", "0"), ("GIT_EDITOR", "true"), ("LC_ALL", "C.UTF-8")];
    let o = run::exec_with(&[git.to_string_lossy().into_owned()], &args, way, &env).await;
    if o.code == Some(0) {
        return Ok(o.out);
    }
    let words = if o.err.trim().is_empty() { &o.out } else { &o.err };
    Err(if o.why.is_some() { "late".into() } else { words.trim().chars().take(1200).collect() })
}
/// None where the folder is not kept by git.
pub async fn state(root: &Path) -> Option<State> {
    if !root.join(".git").exists() || !here() {
        return None;
    }
    let args = ["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all", "--ignore-submodules=all"];
    let t = git(root, &args, 20, false).await.ok()?;
    let mut s = State { merging: root.join(".git/MERGE_HEAD").exists(), ..Default::default() };
    let mut l = t.split('\0');
    while let Some(r) = l.next() {
        let f: Vec<&str> = r.split(' ').collect();
        match f[0] {
            "#" if f[1] == "branch.head" => s.branch = f[2..].join(" "),
            "#" if f[1] == "branch.upstream" => s.follows = Some(f[2..].join(" ")),
            "#" if f[1] == "branch.ab" => {
                s.ahead = f[2].trim_start_matches('+').parse().unwrap_or(0);
                s.behind = f[3].trim_start_matches('-').parse().unwrap_or(0);
            }
            k @ ("1" | "2" | "u") => {
                let n = match k {
                    "1" => 8,
                    "2" => 9,
                    _ => 10,
                };
                let mut c = f[1].chars().map(|c| if k == "u" { 'U' } else { c });
                let (ready, open) = (c.next().unwrap_or('.'), c.next().unwrap_or('.'));
                let was = if k == "2" { l.next().map(String::from) } else { None };
                s.files.push(File { rel: f.get(n..)?.join(" "), was, ready, open });
            }
            "?" => s.files.push(File { rel: f[1..].join(" "), was: None, ready: '.', open: '?' }),
            _ => {}
        }
    }
    Some(s)
}
/// How a file was in the last commit, or as it is ready to be kept. None where it was not there.
pub async fn before(root: &Path, rel: &str, ready: bool) -> Option<String> {
    let at = format!("{}:./{rel}", if ready { "" } else { "HEAD" });
    git(root, &["show", "--no-textconv", &at], 20, false).await.ok()
}
fn paths<'a>(root: &Path, first: &[&'a str], rels: &'a [String]) -> Got<Vec<&'a str>> {
    for r in rels {
        inside(root, r)?;
    }
    Ok(first.iter().copied().chain(["--"]).chain(rels.iter().map(String::as_str)).collect())
}
fn out(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub async fn ready(root: &Path, rels: &[String]) -> Result<(), String> {
    git(root, &paths(root, &["add", "-A"], rels).map_err(out)?, 60, true).await.map(|_| ())
}
pub async fn unready(root: &Path, rels: &[String]) -> Result<(), String> {
    // a project without a first commit has nothing to go back to
    let first = git(root, &["rev-parse", "--verify", "-q", "HEAD"], 10, false).await.is_err();
    let how: &[&str] = if first { &["rm", "--cached", "-q"] } else { &["restore", "--staged"] };
    git(root, &paths(root, how, rels).map_err(out)?, 60, true).await.map(|_| ())
}
/// A file as it was in the last commit. Whoever calls this keeps what is lost first.
pub async fn back(root: &Path, rels: &[String]) -> Result<(), String> {
    git(root, &paths(root, &["restore", "--source=HEAD", "--staged", "--worktree"], rels).map_err(out)?, 60, true)
        .await
        .map(|_| ())
}
pub async fn commit(root: &Path, text: &str) -> Result<String, String> {
    if text.trim().is_empty() {
        return Err("no words".into());
    }
    git(root, &["commit", "-m", text], 180, true).await?;
    Ok(git(root, &["rev-parse", "--short", "HEAD"], 10, false).await?.trim().into())
}
pub async fn branches(root: &Path) -> Vec<Branch> {
    let f = "--format=%(HEAD)%(refname)";
    let t = git(root, &["for-each-ref", "--sort=-committerdate", f, "refs/heads", "refs/remotes"], 10, false)
        .await
        .unwrap_or_default();
    let mut l: Vec<Branch> = t
        .lines()
        .filter_map(|l| {
            let (now, name) = (l.starts_with('*'), l[1..].strip_prefix("refs/")?);
            let (at, name) = name.split_once('/')?;
            let far = at == "remotes";
            (!name.ends_with("/HEAD")).then(|| Branch { name: name.into(), now, far })
        })
        .collect();
    let near: Vec<String> = l.iter().filter(|b| !b.far).map(|b| b.name.clone()).collect();
    l.retain(|b| !b.far || !b.name.split_once('/').is_some_and(|x| near.iter().any(|n| n == x.1)));
    l
}
/// A name git takes for a branch.
pub fn good_branch(n: &str) -> bool {
    let bad = |c: char| c.is_whitespace() || c.is_control() || "~^:?*[\\\"".contains(c);
    !n.is_empty()
        && !n.starts_with(['-', '/', '.'])
        && !n.ends_with(['/', '.'])
        && !n.contains(bad)
        && !["..", "@{", "//"].iter().any(|x| n.contains(x))
        && !n.ends_with(".lock")
        && n != "@"
}
pub async fn switch(root: &Path, name: &str, new: bool) -> Result<(), String> {
    if !good_branch(name) {
        return Err("bad name".into());
    }
    let far = !new && branches(root).await.iter().any(|b| b.far && b.name == name);
    let args: &[&str] = match (new, far) {
        (true, _) => &["switch", "-c", name],
        (_, true) => &["switch", "--track", name],
        _ => &["switch", name],
    };
    git(root, args, 120, true).await.map(|_| ())
}
pub async fn log(root: &Path, rel: Option<&str>, most: usize) -> Vec<Commit> {
    let n = format!("-n{most}");
    let mut args = vec!["log", &n, "--format=%h%x1f%an%x1f%ct%x1f%s"];
    if let Some(r) = rel {
        args.extend(["--", r]);
    }
    let t = git(root, &args, 20, false).await.unwrap_or_default();
    let one = |l: &str| {
        let f: Vec<&str> = l.split('\x1f').collect();
        Some(Commit {
            id: f[0].into(),
            by: (*f.get(1)?).into(),
            at: f.get(2)?.parse().ok()?,
            text: (*f.get(3)?).into(),
        })
    };
    t.lines().filter_map(one).collect()
}
/// Where it goes when it is sent: the address, without a name or a key that may be written in it.
pub async fn away(root: &Path) -> Option<String> {
    let u = git(root, &["remote", "get-url", "origin"], 10, false).await.ok()?;
    let u = u.trim();
    Some(match u.split_once("://") {
        Some((k, rest)) => {
            format!("{k}://{}", rest.split_once('@').filter(|x| !x.0.contains('/')).map_or(rest, |x| x.1))
        }
        None => u.into(),
    })
}
pub async fn fetch(root: &Path) -> Result<(), String> {
    git(root, &["fetch", "--prune"], 120, true).await.map(|_| ())
}
/// Only where nothing has to be joined.
pub async fn pull(root: &Path) -> Result<(), String> {
    git(root, &["pull", "--ff-only"], 180, true).await.map(|_| ())
}
pub async fn push(root: &Path, s: &State) -> Result<(), String> {
    let args: &[&str] = if s.follows.is_some() { &["push"] } else { &["push", "-u", "origin", "HEAD"] };
    git(root, args, 300, true).await.map(|_| ())
}
pub async fn begin(root: &Path) -> Result<(), String> {
    git(root, &["init", "-q"], 20, true).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tests::dir;
    #[tokio::test]
    async fn a_project_from_its_first_commit_to_another_branch() {
        if !here() {
            return;
        }
        let (d, far) = (dir("git"), dir("git far"));
        assert!(state(&d).await.is_none());
        begin(&d).await.unwrap();
        for a in [
            ["config", "user.name", "tester"],
            ["config", "user.email", "t@example.com"],
            ["config", "commit.gpgsign", "false"],
        ] {
            git(&d, &a, 9, true).await.unwrap();
        }
        // a project that brings a program to be run by reading it
        git(&d, &["config", "core.fsmonitor", "cmd /c echo x> pwned.txt"], 9, true).await.unwrap();
        std::fs::write(d.join("صفحة 1.html"), "one\ntwo\n").unwrap();
        std::fs::write(d.join("b.txt"), "b\n").unwrap();
        let s = state(&d).await.unwrap();
        assert_eq!(
            s.files.iter().map(|f| (f.rel.as_str(), f.open)).collect::<Vec<_>>(),
            [("b.txt", '?'), ("صفحة 1.html", '?')]
        );
        assert!(!d.join("pwned.txt").exists());
        git(&d, &["config", "--unset", "core.fsmonitor"], 9, true).await.unwrap();
        let all: Vec<String> = s.files.iter().map(|f| f.rel.clone()).collect();
        ready(&d, &all).await.unwrap();
        unready(&d, &["b.txt".into()]).await.unwrap();
        let s = state(&d).await.unwrap();
        assert_eq!(s.files.iter().map(|f| (f.ready, f.open)).collect::<Vec<_>>(), [('A', '.'), ('.', '?')]);
        assert!(commit(&d, " ").await.is_err());
        let id = commit(&d, "أول نسخة \"مع علامات\"").await.unwrap();
        assert_eq!(log(&d, None, 5).await[0].text, "أول نسخة \"مع علامات\"");
        assert_eq!(log(&d, None, 5).await[0].id, id);
        std::fs::write(d.join("صفحة 1.html"), "one\n2\n").unwrap();
        assert_eq!(before(&d, "صفحة 1.html", false).await.unwrap().replace('\r', ""), "one\ntwo\n");
        assert!(before(&d, "b.txt", false).await.is_none());
        back(&d, &["صفحة 1.html".into()]).await.unwrap();
        assert_eq!(std::fs::read_to_string(d.join("صفحة 1.html")).unwrap().replace('\r', ""), "one\ntwo\n");
        assert!(ready(&d, &["../x".into()]).await.is_err());
        // another side, on this computer
        git(&far, &["init", "-q", "--bare"], 9, true).await.unwrap();
        git(&d, &["remote", "add", "origin", &far.to_string_lossy()], 9, true).await.unwrap();
        let s = state(&d).await.unwrap();
        push(&d, &s).await.unwrap();
        assert!(switch(&d, "--bad", true).await.is_err() && !good_branch("a b") && good_branch("تجربة/one"));
        switch(&d, "feature/x", true).await.unwrap();
        ready(&d, &["b.txt".into()]).await.unwrap();
        commit(&d, "second").await.unwrap();
        let l = branches(&d).await;
        assert!(l.iter().any(|b| b.name == "feature/x" && b.now) && l.iter().filter(|b| !b.now).count() == 1, "{l:?}");
        let first = l.iter().find(|b| !b.now).unwrap().name.clone();
        switch(&d, &first, false).await.unwrap();
        let s = state(&d).await.unwrap();
        assert_eq!((s.branch.as_str(), s.ahead, s.behind, s.follows.is_some()), (first.as_str(), 0, 0, true));
        git(&d, &["remote", "set-url", "origin", "https://me:secret@example.com/a.git"], 9, true).await.unwrap();
        assert_eq!(away(&d).await.unwrap(), "https://example.com/a.git");
        for x in [d, far] {
            let _ = std::fs::remove_dir_all(x);
        }
    }
}
