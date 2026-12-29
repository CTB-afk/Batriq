//! Running a program and hearing it out. It gets a short list of environment variables, so a key set on this computer never reaches it.
use crate::win::Job;
use std::ffi::OsString;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio_util::sync::CancellationToken;

const KEEP: &str = "PATH PATHEXT SYSTEMROOT WINDIR COMSPEC TEMP TMP USERPROFILE USERNAME APPDATA LOCALAPPDATA HOMEDRIVE HOMEPATH PROGRAMDATA PROGRAMFILES PROGRAMFILES(X86) HOME LANG";
pub fn clean_env() -> Vec<(OsString, OsString)> {
    let keep = |k: &OsString| k.to_str().is_some_and(|k| KEEP.split(' ').any(|x| x.eq_ignore_ascii_case(k)));
    std::env::vars_os().filter(|(k, _)| keep(k)).collect()
}
/// Where .NET may look for packages besides those that are on this computer already: a folder that has none, so nothing is downloaded.
pub const LOCAL_ONLY: (&str, &str) = ("RestoreSources", r"C:\Windows\Temp");
const NO_WINDOW: u32 = 0x0800_0000;
/// A program and the first of its arguments.
pub type Program = Vec<String>;
pub fn command(cmd: &[String], args: &[String]) -> Command {
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..]).args(args).env_clear().envs(clean_env()).creation_flags(NO_WINDOW).kill_on_drop(true);
    c.envs(crate::programs::home_of(cmd));
    c
}
/// Starts it with everything it starts held together.
pub fn start(c: &mut Command) -> std::io::Result<(Child, Job)> {
    let job = Job::new()?;
    let child = c.spawn()?;
    if let Some(h) = child.raw_handle() {
        // a program that has already ended cannot be held, and needs no holding
        if let Err(e) = job.add(h) {
            tracing::debug!("not held: {e}");
        }
    }
    Ok((child, job))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    Stopped,
    Late,
}
#[derive(Debug, Clone, Default)]
pub struct Out {
    pub code: Option<i32>,
    pub out: String,
    pub err: String,
    /// Why it was ended before its time.
    pub why: Option<Cut>,
}
/// Takes each line, and says whether it is kept.
pub type Lines<'a> = Option<&'a mut (dyn FnMut(&str) -> bool + Send)>;
pub struct Way<'a, 'l> {
    pub cwd: Option<&'a Path>,
    pub input: &'a str,
    pub limit: Duration,
    pub stop: CancellationToken,
    pub lines: Lines<'l>,
}
impl Default for Way<'_, '_> {
    fn default() -> Self {
        Way { cwd: None, input: "", limit: Duration::from_secs(20), stop: CancellationToken::new(), lines: None }
    }
}
const MOST_OUT: usize = 4_000_000;
const MOST_ERR: usize = 200_000;

pub async fn exec(cmd: &[String], args: &[String], way: Way<'_, '_>) -> Out {
    exec_with(cmd, args, way, &[]).await
}
/// `env`: what it is told besides the usual.
pub async fn exec_with(cmd: &[String], args: &[String], way: Way<'_, '_>, env: &[(&str, &str)]) -> Out {
    let Way { cwd, input, limit, stop, mut lines } = way;
    let mut c = command(cmd, args);
    c.envs(env.iter().copied());
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(d) = cwd {
        c.current_dir(d);
    }
    let failed = |e: std::io::Error| Out { err: e.to_string(), ..Default::default() };
    let (mut child, job) = match start(&mut c) {
        Ok(x) => x,
        Err(e) => return failed(e),
    };
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let write = async {
        if let Some(mut w) = stdin {
            // a program that does not read all of it is no fault of ours
            let _ = w.write_all(input.as_bytes()).await;
            let _ = w.shutdown().await;
        }
    };
    let read = async {
        let Some(r) = stdout else { return };
        let mut r = BufReader::new(r);
        let mut line = vec![];
        while matches!(r.read_until(b'\n', &mut line).await, Ok(n) if n > 0) {
            let keep = match lines.as_mut() {
                Some(f) => {
                    let text = String::from_utf8_lossy(&line);
                    !text.trim().is_empty() && f(text.trim_end_matches(['\n', '\r']))
                }
                None => true,
            };
            if keep && out.len() < MOST_OUT {
                out.extend_from_slice(&line);
            }
            line.clear();
        }
    };
    let hear = async {
        let Some(mut r) = stderr else { return };
        let mut part = [0; 8192];
        while let Ok(n @ 1..) = r.read(&mut part).await {
            if err.len() < MOST_ERR {
                err.extend_from_slice(&part[..n]);
            }
        }
    };
    let mut why = None;
    {
        let all = async { tokio::join!(write, read, hear) };
        tokio::pin!(all);
        let cut = tokio::select! {
            _ = &mut all => None,
            () = stop.cancelled() => Some(Cut::Stopped),
            () = tokio::time::sleep(limit) => Some(Cut::Late),
        };
        if cut.is_some() {
            why = cut;
            job.kill();
            // what it had already said is still read, but nobody is waited for
            let _ = tokio::time::timeout(Duration::from_secs(3), all).await;
        }
    }
    let code = tokio::time::timeout(Duration::from_secs(10), child.wait())
        .await
        .ok()
        .and_then(Result::ok)
        .and_then(|s| s.code());
    if why.is_none() && code.is_some() {
        job.let_go();
    }
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    Out { code, out: text(&out), err: text(&err), why }
}

/// An empty folder that goes away with whoever asked for it.
pub struct Scratch(std::path::PathBuf);
impl Scratch {
    pub fn new(name: &str) -> std::io::Result<Scratch> {
        let dir = std::env::temp_dir().join(format!("batriq-{name}-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir)?;
        Ok(Scratch(dir))
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let dir = std::mem::take(&mut self.0);
        if std::fs::remove_dir_all(&dir).is_ok() {
            return;
        }
        // a browser lets go of its files a moment after it closes
        std::thread::spawn(move || {
            for _ in 0..30 {
                std::thread::sleep(Duration::from_millis(200));
                if std::fs::remove_dir_all(&dir).is_ok() || !dir.exists() {
                    return;
                }
            }
            tracing::warn!("a temporary folder was left behind");
        });
    }
}
