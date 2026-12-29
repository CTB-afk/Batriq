//! A program shut in by Windows itself: an app container without a single permission. It has no internet, does not reach this app,
//! and reads neither the owner's files nor his keys; it writes in the one folder it is given. Its memory, its processor, how many it
//! may start and how long it lives are held as well. When Windows cannot do this for a program, it is not run at all.
#![allow(unsafe_code)]
use crate::run::{Cut, Out};
use crate::win::{Job, Limits, line_of, own, pipe, raw, wide};
use std::fs::File;
use std::io::{self, Read};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use windows::Win32::Foundation::{HLOCAL, LocalFree, WAIT_OBJECT_0};
use windows::Win32::Security::Authorization::{
    EXPLICIT_ACCESS_W, GRANT_ACCESS, GetNamedSecurityInfoW, SE_FILE_OBJECT, SetEntriesInAclW, SetNamedSecurityInfoW,
    TRUSTEE_IS_SID, TRUSTEE_IS_WELL_KNOWN_GROUP, TRUSTEE_W,
};
use windows::Win32::Security::Isolation::{CreateAppContainerProfile, DeleteAppContainerProfile};
use windows::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, FreeSid, PSECURITY_DESCRIPTOR, PSID, SECURITY_CAPABILITIES,
    SUB_CONTAINERS_AND_OBJECTS_INHERIT,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList,
    LPPROC_THREAD_ATTRIBUTE_LIST, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
    PROCESS_INFORMATION, ResumeThread, STARTF_USESTDHANDLES, STARTUPINFOEXW, UpdateProcThreadAttribute,
    WaitForSingleObject,
};
use windows::core::{PCWSTR, PWSTR, w};

/// Read, write, run and delete, in the one folder.
const ALL_OF_IT: u32 = 0x001F_01FF;
/// Read and run, for the tool it is given.
const ONLY_READ: u32 = 0x0012_00A9;
const MOST_OUT: usize = 4_000_000;

/// Who the shut-in program is to Windows. Windows starts it only under a name it knows, so one is made for each run and taken away after it.
struct Sid(PSID, Vec<u16>);
const NAME: &str = "batriq.shut.";
impl Sid {
    fn new() -> io::Result<Sid> {
        let name = wide(format!("{NAME}{}", uuid::Uuid::new_v4().simple()));
        let n = PCWSTR(name.as_ptr());
        // SAFETY: `name` ends with a zero and outlives the call; what comes back is freed once, below.
        let sid = unsafe { CreateAppContainerProfile(n, w!("Batriq"), w!("Batriq shut-in run"), None) }?;
        Ok(Sid(sid, name))
    }
}
impl Drop for Sid {
    fn drop(&mut self) {
        // SAFETY: both were made by the call above, and neither is used after this.
        unsafe {
            FreeSid(self.0);
            if let Err(e) = DeleteAppContainerProfile(PCWSTR(self.1.as_ptr())) {
                tracing::warn!("a shut-in name was left behind: {e}");
            }
        }
    }
}
/// The names of runs that the end of the app cut off. Only ones of this app, a day old at least.
fn sweep() {
    let Some(home) = std::env::var_os("LOCALAPPDATA") else { return };
    for d in std::fs::read_dir(Path::new(&home).join("Packages")).into_iter().flatten().flatten() {
        let name = d.file_name().to_string_lossy().to_lowercase();
        let age = d.metadata().and_then(|m| m.created()).ok().and_then(|t| t.elapsed().ok()).unwrap_or_default();
        if name.starts_with(NAME) && age > Duration::from_secs(86_400) {
            let name = wide(name);
            // SAFETY: `name` ends with a zero and outlives the call.
            let _ = unsafe { DeleteAppContainerProfile(PCWSTR(name.as_ptr())) };
        }
    }
}
/// Lets it into one folder and what is made in it later. Only ever a temporary folder of this app's own.
fn let_in(sid: &Sid, dir: &Path, what: u32) -> io::Result<()> {
    let name = wide(dir);
    let (mut old, mut new) = (std::ptr::null_mut::<ACL>(), std::ptr::null_mut::<ACL>());
    let mut whole = PSECURITY_DESCRIPTOR::default();
    let who = TRUSTEE_W {
        TrusteeForm: TRUSTEE_IS_SID,
        TrusteeType: TRUSTEE_IS_WELL_KNOWN_GROUP,
        ptstrName: PWSTR(sid.0.0.cast()),
        ..Default::default()
    };
    let one = EXPLICIT_ACCESS_W {
        grfAccessPermissions: what,
        grfAccessMode: GRANT_ACCESS,
        grfInheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
        Trustee: who,
    };
    // SAFETY: every pointer is to something that lives until the end of this function; the two lists Windows made are freed once.
    unsafe {
        let r = GetNamedSecurityInfoW(
            PCWSTR(name.as_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&mut old),
            None,
            &mut whole,
        )
        .ok()
        .and_then(|()| SetEntriesInAclW(Some(&[one]), Some(old), &mut new).ok())
        .and_then(|()| {
            let what = DACL_SECURITY_INFORMATION;
            SetNamedSecurityInfoW(PCWSTR(name.as_ptr()), SE_FILE_OBJECT, what, None, None, Some(new), None).ok()
        });
        if !new.is_null() {
            LocalFree(Some(HLOCAL(new.cast())));
        }
        if !whole.0.is_null() {
            LocalFree(Some(HLOCAL(whole.0)));
        }
        Ok(r?)
    }
}

/// How much a shut-in program may take.
#[derive(Debug, Clone, Copy)]
pub struct Room {
    pub memory: u64,
    /// Of all the processor, in hundredths.
    pub cpu: u32,
    pub programs: u32,
    pub time: Duration,
}
impl Default for Room {
    fn default() -> Self {
        Room { memory: 2 << 30, cpu: 50, programs: 40, time: Duration::from_secs(300) }
    }
}
/// It was not started, because Windows would not let it start inside. It is never started outside instead.
#[derive(Debug, Clone, PartialEq)]
pub struct NotShut(pub String);

/// The surroundings it gets: its own folder for everything that is usually the owner's.
fn around(exe: &Path, dir: &Path, more: &[(&str, &str)]) -> Vec<u16> {
    let win = std::env::var("SYSTEMROOT").unwrap_or_else(|_| r"C:\Windows".into());
    let home = dir.to_string_lossy().into_owned();
    let tmp = dir.join(".tmp").to_string_lossy().into_owned();
    let near = exe.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let mut l: Vec<(String, String)> = vec![
        ("PATH".into(), format!(r"{near};{win}\System32;{win}")),
        ("PATHEXT".into(), ".COM;.EXE;.BAT;.CMD".into()),
        ("SYSTEMROOT".into(), win.clone()),
        ("WINDIR".into(), win.clone()),
        ("COMSPEC".into(), format!(r"{win}\System32\cmd.exe")),
    ];
    for k in ["USERPROFILE", "HOME", "APPDATA", "LOCALAPPDATA"] {
        l.push((k.into(), home.clone()));
    }
    for k in ["TEMP", "TMP"] {
        l.push((k.into(), tmp.clone()));
    }
    l.extend(more.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    // Windows wants them in the order of their names
    l.sort_by_key(|(k, _)| k.to_uppercase());
    let mut out: Vec<u16> = l.iter().flat_map(|(k, v)| wide(format!("{k}={v}"))).collect();
    out.push(0);
    out
}

struct Going {
    process: std::os::windows::io::OwnedHandle,
    job: Job,
    out: File,
    err: File,
    sid: Sid,
}
// SAFETY: the name's number is only read, and freed once by whoever holds it last.
unsafe impl Send for Sid {}
fn begin(cmd: &[String], dir: &Path, tool: Option<&Path>, room: Room, env: &[(&str, &str)]) -> io::Result<Going> {
    std::fs::create_dir_all(dir.join(".tmp"))?;
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(sweep);
    let sid = Sid::new()?;
    let_in(&sid, dir, ALL_OF_IT)?;
    if let Some(t) = tool {
        let_in(&sid, t, ONLY_READ)?;
    }
    let (no_more, its_in) = pipe(true)?;
    let (out, its_out) = pipe(false)?;
    let (err, its_err) = pipe(false)?;
    drop(no_more); // it reads nothing from us
    let pass = [raw(&its_in), raw(&its_out), raw(&its_err)];
    let caps = SECURITY_CAPABILITIES { AppContainerSid: sid.0, ..Default::default() };
    let mut line = wide(line_of(cmd));
    let (at, around) = (wide(dir), around(Path::new(&cmd[0]), dir, env));

    let mut size = 0;
    // SAFETY: the first call only asks for the size and always fails.
    let _ = unsafe { InitializeProcThreadAttributeList(None, 2, None, &mut size) };
    let mut space = vec![0usize; size.div_ceil(size_of::<usize>())];
    let list = LPPROC_THREAD_ATTRIBUTE_LIST(space.as_mut_ptr().cast());
    let mut made = PROCESS_INFORMATION::default();
    // SAFETY: `space` is as large as was asked for; `pass`, `caps`, `sid`, `line`, `at` and `around` all live until the process is made.
    let done = unsafe {
        InitializeProcThreadAttributeList(Some(list), 2, None, &mut size)?;
        let handles = PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize;
        let shut = PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize;
        let set =
            UpdateProcThreadAttribute(list, 0, handles, Some(pass.as_ptr().cast()), size_of_val(&pass), None, None)
                .and_then(|()| {
                    UpdateProcThreadAttribute(
                        list,
                        0,
                        shut,
                        Some((&raw const caps).cast()),
                        size_of_val(&caps),
                        None,
                        None,
                    )
                });
        let mut start = STARTUPINFOEXW { lpAttributeList: list, ..Default::default() };
        start.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        start.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        (start.StartupInfo.hStdInput, start.StartupInfo.hStdOutput, start.StartupInfo.hStdError) =
            (pass[0], pass[1], pass[2]);
        let flags = CREATE_NO_WINDOW | CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT | EXTENDED_STARTUPINFO_PRESENT;
        let r = set.and_then(|()| {
            CreateProcessW(
                None,
                Some(PWSTR(line.as_mut_ptr())),
                None,
                None,
                true,
                flags,
                Some(around.as_ptr().cast()),
                PCWSTR(at.as_ptr()),
                &start.StartupInfo,
                &mut made,
            )
        });
        DeleteProcThreadAttributeList(list);
        r
    };
    done?;
    let (process, thread) = (own(made.hProcess), own(made.hThread));
    // it has not run a single step yet: if it cannot be held, it never does
    let held = Job::new().and_then(|j| {
        j.hold(Limits { memory: room.memory, cpu: room.cpu, programs: room.programs })?;
        j.add(process.as_raw_handle())?;
        Ok(j)
    });
    let job = match held {
        Ok(j) => j,
        Err(e) => {
            crate::win::end(&process);
            return Err(e);
        }
    };
    // SAFETY: the thread handle is open.
    unsafe { ResumeThread(raw(&thread)) };
    Ok(Going { process, job, out, err, sid })
}
fn hear(mut f: File) -> Vec<u8> {
    let (mut all, mut part) = (vec![], [0; 8192]);
    while let Ok(n @ 1..) = f.read(&mut part) {
        if all.len() < MOST_OUT {
            all.extend_from_slice(&part[..n]);
        }
    }
    all
}
/// Runs it inside `dir`. `tool`: where the program itself is, to be read only. Both have to be temporary folders of this app's own.
pub async fn exec(
    cmd: Vec<String>,
    dir: PathBuf,
    tool: Option<&Path>,
    room: Room,
    env: &[(&str, &str)],
    stop: &CancellationToken,
) -> Result<Out, NotShut> {
    let not = |e: String| NotShut(e);
    let g = begin(&cmd, &dir, tool, room, env).map_err(|e| not(e.to_string()))?;
    let Going { process, job, out, err, sid } = g;
    let (out, err) = (tokio::task::spawn_blocking(|| hear(out)), tokio::task::spawn_blocking(|| hear(err)));
    let mut over = tokio::task::spawn_blocking(move || {
        let mut code = 0;
        // SAFETY: the handle is owned by this closure for as long as it waits.
        unsafe {
            (WaitForSingleObject(raw(&process), INFINITE) == WAIT_OBJECT_0
                && GetExitCodeProcess(raw(&process), &mut code).is_ok())
            .then_some(code as i32)
        }
    });
    let (mut why, mut code) = (None, None);
    tokio::select! {
        c = &mut over => code = c.ok().flatten(),
        () = stop.cancelled() => why = Some(Cut::Stopped),
        () = tokio::time::sleep(room.time) => why = Some(Cut::Late),
    }
    // whatever it left running ends with it
    job.kill();
    if why.is_some() {
        let _ = over.await;
    }
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    let (out, err) = (out.await.unwrap_or_default(), err.await.unwrap_or_default());
    drop(sid);
    Ok(Out { code, out: text(out), err: text(err), why })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::Scratch;

    fn cmd(words: &str) -> Vec<String> {
        let win = std::env::var("SYSTEMROOT").unwrap();
        vec![format!(r"{win}\System32\cmd.exe"), "/d".into(), "/c".into(), words.into()]
    }
    /// The same orders outside succeed: so it is the walls that stop them, and not a mistake in the order.
    #[tokio::test]
    async fn what_is_shut_in_reaches_nothing_but_its_folder() {
        let (own, other) = (Scratch::new("shut").unwrap(), Scratch::new("his").unwrap());
        let secret = other.path().join("his.txt");
        std::fs::write(&secret, "made-up words of his").unwrap();
        let stop = CancellationToken::new();
        let go = |w: String| exec(cmd(&w), own.path().to_path_buf(), None, Room::default(), &[], &stop);

        let r = go("echo here> mine.txt & type mine.txt".into()).await.unwrap();
        assert!(r.out.contains("here"), "{r:?}");
        assert!(own.path().join("mine.txt").exists());

        let read = format!("type {}", secret.display());
        let outside = crate::run::exec(&cmd(&read)[..1], &cmd(&read)[1..], Default::default()).await;
        assert!(outside.out.contains("made-up"), "the order itself is right: {outside:?}");
        let r = go(read).await.unwrap();
        assert!(!r.out.contains("made-up") && r.code != Some(0), "{r:?}");

        let new = other.path().join("new.txt");
        go(format!("echo x> {}", new.display())).await.unwrap();
        assert!(!new.exists());
        go(format!("del /q {}", secret.display())).await.unwrap();
        assert!(secret.exists());

        // his surroundings are not handed over
        let r = go("echo %USERPROFILE%".into()).await.unwrap();
        assert!(r.out.contains("batriq-shut-"), "{r:?}");
    }
    #[tokio::test]
    async fn what_is_shut_in_has_no_network_not_even_to_this_computer() {
        let own = Scratch::new("shut").unwrap();
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        let win = std::env::var("SYSTEMROOT").unwrap();
        let curl = format!(r"{win}\System32\curl.exe");
        let args = ["-s", "-m", "3", &format!("http://127.0.0.1:{port}/")].map(String::from);
        let heard = async {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let (mut s, _) = l.accept().await.unwrap();
            let _ = s.read(&mut [0; 1024]).await.unwrap();
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi").await.unwrap();
        };
        let first = [curl.clone()];
        let (out, ()) = tokio::join!(crate::run::exec(&first, &args, Default::default()), heard);
        assert_eq!(out.out, "hi", "outside it answers");
        let cmd = [vec![curl], args.to_vec()].concat();
        let stop = CancellationToken::new();
        let inside = exec(cmd, own.path().to_path_buf(), None, Room::default(), &[], &stop);
        tokio::select! {
            r = inside => assert!(r.unwrap().out.is_empty()),
            _ = l.accept() => panic!("it got through"),
        }
    }
    #[tokio::test]
    async fn it_ends_when_its_time_does_and_takes_what_it_started_along() {
        let own = Scratch::new("shut").unwrap();
        let room = Room { time: Duration::from_millis(1500), ..Default::default() };
        let began = std::time::Instant::now();
        let stop = CancellationToken::new();
        let r = exec(cmd("for /l %i in () do @rem"), own.path().to_path_buf(), None, room, &[], &stop).await.unwrap();
        assert_eq!(r.why, Some(Cut::Late));
        assert!(began.elapsed() < Duration::from_secs(6));
        // a program that is not there is said so, and nothing else runs in its place
        let none =
            exec(vec![r"C:\nowhere\x.exe".into()], own.path().to_path_buf(), None, Room::default(), &[], &stop).await;
        assert!(none.is_err());
    }
}
