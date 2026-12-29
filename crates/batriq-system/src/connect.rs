//! The ready connectors that go through a program he already has: GitHub by `gh`, GitLab by `glab`. They only read, with his own sign-in, which the app never sees.
use crate::run::{Cut, Way, exec};
use batriq_core::re;
use batriq_core::text::{Find, brief, head};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// Where a program is, by the folders of `PATH`. A script such as `npx` has its ending here.
pub fn on_path(name: &str) -> Option<PathBuf> {
    let p = Path::new(name);
    if p.components().count() > 1 {
        return p.exists().then(|| p.into());
    }
    let ends: &[&str] = if p.extension().is_some() { &[""] } else { &[".exe", ".cmd", ".bat"] };
    let dirs: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH")?).collect();
    ends.iter().flat_map(|e| dirs.iter().map(move |d| d.join(format!("{name}{e}")))).find(|p| p.is_file())
}
/// What the program of this connector is called.
pub fn program_of(id: &str) -> Option<&'static str> {
    match id {
        "github" => Some("gh"),
        "gitlab" => Some("glab"),
        _ => None,
    }
}
/// What it is asked, by the tool. Whatever a member wrote is only ever a value here, never a word of the command.
pub fn words_for(id: &str, tool: &str, a: &Value) -> Result<Vec<String>, String> {
    let repo = a["repo"].as_str().unwrap_or("").trim();
    if !repo.is_empty() && !re!(r"^[\w.-]+(?:\/[\w.-]+)+$").is(repo) || repo.starts_with('-') || repo.contains("..") {
        return Err("اسم المستودع غير صحيح. مثاله owner/name".into());
    }
    let n = a["number"].as_u64().or_else(|| a["number"].as_str().and_then(|s| s.parse().ok()));
    let n = || n.map(|n| n.to_string()).ok_or("يحتاج رقماً في number".to_string());
    let mut l: Vec<String> = vec![];
    let mut add = |x: &[&str]| l.extend(x.iter().map(|s| s.to_string()));
    match (id, tool) {
        ("github", "issues") => {
            add(&["issue", "list", "--state", "open", "--limit", "30", "--json", "number,title,state,updatedAt"])
        }
        ("github", "issue") => add(&["issue", "view", &n()?, "--json", "number,title,state,body,comments"]),
        ("github", "pulls") => {
            add(&["pr", "list", "--limit", "30", "--json", "number,title,state,headRefName,updatedAt"])
        }
        ("github", "pull") => add(&["pr", "view", &n()?, "--json", "number,title,state,body,files,comments"]),
        ("github", "runs") => {
            add(&["run", "list", "--limit", "15", "--json", "displayTitle,status,conclusion,headBranch,createdAt"])
        }
        ("gitlab", _) => {
            let p = if repo.is_empty() { ":fullpath".into() } else { repo.replace('/', "%2F") };
            let rest = match tool {
                "issues" => "issues?state=opened&per_page=30".to_string(),
                "issue" => format!("issues/{}", n()?),
                "pulls" => "merge_requests?state=opened&per_page=30".into(),
                "pull" => format!("merge_requests/{}/changes", n()?),
                "runs" => "pipelines?per_page=15".into(),
                _ => return Err("هذه الأداة غير موجودة.".into()),
            };
            add(&["api", &format!("projects/{p}/{rest}")]);
            return Ok(l);
        }
        _ => return Err("هذه الأداة غير موجودة.".into()),
    }
    if !repo.is_empty() {
        l.extend(["--repo".into(), repo.into()]);
    }
    Ok(l)
}
/// Runs it in the project's folder, so that a repository need not be named.
pub async fn read(
    cmd: &[String],
    id: &str,
    tool: &str,
    args: &Value,
    cwd: &Path,
    stop: CancellationToken,
) -> Result<String, String> {
    let l = words_for(id, tool, args)?;
    let r = exec(cmd, &l, Way { cwd: Some(cwd), limit: Duration::from_secs(40), stop, ..Default::default() }).await;
    match (r.why, r.code) {
        (Some(Cut::Stopped), _) => Err("أوقفته أنت.".into()),
        (Some(Cut::Late), _) => Err("ما رد في الوقت المحدد.".into()),
        (_, Some(0)) => Ok(head(&r.out, 60_000).into()),
        _ => {
            let e = brief(&batriq_core::secrets::hide(&r.err).0, 240);
            if re!(r"auth login|not logged|authentication|401", "i").is(&e) {
                return Err(format!("برنامج {} غير مسجل دخوله. سجّل دخولك منه بنفسك.", program_of(id).unwrap_or(id)));
            }
            Err(if e.is_empty() { "ما اشتغل، وما قال السبب.".into() } else { e })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn what_a_member_writes_is_a_value_and_never_a_command() {
        let w = |t: &str, a: Value| words_for("github", t, &a);
        assert!(w("issues", json!({ "repo": "a/b" })).unwrap().ends_with(&["--repo".into(), "a/b".into()]));
        for bad in ["--web", "a/b; del x", "a/../b", "-R/x", "a b/c"] {
            assert!(w("issues", json!({ "repo": bad })).is_err(), "{bad}");
        }
        assert!(w("issue", json!({ "number": "--web" })).is_err() && w("delete", json!({})).is_err());
        assert_eq!(w("issue", json!({ "number": 7 })).unwrap()[2], "7");
        assert_eq!(
            words_for("gitlab", "pull", &json!({ "repo": "g/s/p", "number": "3" })).unwrap()[1],
            "projects/g%2Fs%2Fp/merge_requests/3/changes"
        );
    }
    #[tokio::test]
    async fn a_program_that_is_not_signed_in_is_said_plainly() {
        let ask = |s: &str| {
            let cmd: Vec<String> = ["node", "-e", s, "--"].iter().map(|x| x.to_string()).collect();
            async move { read(&cmd, "github", "issues", &json!({}), &std::env::temp_dir(), CancellationToken::new()).await }
        };
        assert_eq!(ask("process.stdout.write('[]')").await, Ok("[]".into()));
        assert!(
            ask("console.error('To get started, run: gh auth login'); process.exit(4)")
                .await
                .unwrap_err()
                .contains("غير مسجل")
        );
        assert!(on_path("node").is_some() && on_path("batriq-no-such").is_none());
    }
}
