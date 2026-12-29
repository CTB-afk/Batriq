//! The only place that speaks to Windows directly. Every handle made here is owned, and closed when its owner goes.
#![allow(unsafe_code)]
use std::ffi::{OsStr, c_void};
use std::fs::File;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use windows::Win32::Foundation::{
    HANDLE, HANDLE_FLAG_INHERIT, HLOCAL, HWND, LPARAM, LocalFree, SetHandleInformation, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::Win32::Security::SECURITY_ATTRIBUTES;
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_CPU_RATE_CONTROL_ENABLE,
    JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP, JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_JOB_MEMORY,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectCpuRateControlInformation, JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
};
use windows::Win32::System::Pipes::{CreatePipe, GetNamedPipeClientProcessId};
use windows::Win32::System::Power::{
    ES_CONTINUOUS, ES_SYSTEM_REQUIRED, GetSystemPowerStatus, SYSTEM_POWER_STATUS, SetThreadExecutionState,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, HDESK};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess, GetCurrentThread, GetProcessTimes, INFINITE,
    InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcess, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
    PROCESS_INFORMATION, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    ResumeThread, STARTF_USESTDHANDLES, STARTUPINFOEXW, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
    THREAD_MODE_BACKGROUND_END, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
};
use windows::core::{BOOL, PCWSTR, PWSTR, w};

pub(crate) fn raw(h: &impl AsRawHandle) -> HANDLE {
    HANDLE(h.as_raw_handle())
}
pub(crate) fn own(h: HANDLE) -> OwnedHandle {
    // SAFETY: every caller has just received this handle from Windows and gives it up here.
    unsafe { OwnedHandle::from_raw_handle(h.0) }
}

/// What is started from here hears Ctrl+C, even when whoever started this app does not want it to.
pub fn heed_ctrl_c() {
    // SAFETY: no function is given; it only takes back a mark of this program.
    if let Err(e) = unsafe { SetConsoleCtrlHandler(None, false) } {
        tracing::debug!("Ctrl+C: {e}");
    }
}
/// What a job may take: memory in bytes, processor in hundredths, and how many programs at once.
#[derive(Clone, Copy)]
pub(crate) struct Limits {
    pub memory: u64,
    pub cpu: u32,
    pub programs: u32,
}
/// A program together with everything it starts, so that all of it can be stopped at once.
pub struct Job(OwnedHandle);
impl Job {
    pub fn new() -> io::Result<Job> {
        // SAFETY: no pointers are kept; the handle is checked by the call itself.
        let job = Job(own(unsafe { CreateJobObjectW(None, PCWSTR::null()) }?));
        job.limit(true)?;
        Ok(job)
    }
    /// While on, whatever is in the job ends when this app does, even if the app falls.
    fn limit(&self, on: bool) -> io::Result<()> {
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        if on {
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        }
        let size = size_of_val(&info) as u32;
        // SAFETY: `info` is the structure this class asks for, and it outlives the call.
        unsafe {
            SetInformationJobObject(raw(&self.0), JobObjectExtendedLimitInformation, (&raw const info).cast(), size)
        }?;
        Ok(())
    }
    /// How much all of it together may take. It still ends with the app.
    pub(crate) fn hold(&self, l: Limits) -> io::Result<()> {
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_JOB_MEMORY | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        info.BasicLimitInformation.ActiveProcessLimit = l.programs;
        info.JobMemoryLimit = l.memory as usize;
        let mut cpu = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION {
            ControlFlags: JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
            ..Default::default()
        };
        cpu.Anonymous.CpuRate = l.cpu.clamp(1, 100) * 100;
        let (a, b) = (size_of_val(&info) as u32, size_of_val(&cpu) as u32);
        // SAFETY: each is the structure its class asks for, and both outlive the calls.
        unsafe {
            SetInformationJobObject(raw(&self.0), JobObjectExtendedLimitInformation, (&raw const info).cast(), a)?;
            SetInformationJobObject(raw(&self.0), JobObjectCpuRateControlInformation, (&raw const cpu).cast(), b)?;
        }
        Ok(())
    }
    pub fn add(&self, process: RawHandle) -> io::Result<()> {
        // SAFETY: both handles are open for the length of the call.
        unsafe { AssignProcessToJobObject(raw(&self.0), HANDLE(process)) }?;
        Ok(())
    }
    pub fn kill(&self) {
        // SAFETY: the job handle is open.
        if let Err(e) = unsafe { TerminateJobObject(raw(&self.0), 1) } {
            tracing::warn!("a program could not be stopped: {e}");
        }
    }
    /// The program ended by itself: what it left running on purpose stays.
    pub fn let_go(self) {
        if let Err(e) = self.limit(false) {
            tracing::warn!("a program could not be let go: {e}");
        }
    }
}

pub(crate) fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
/// One argument the way Windows programs take their line apart.
fn quote(arg: &str, line: &mut String) {
    if !line.is_empty() {
        line.push(' ');
    }
    if !arg.is_empty() && !arg.contains([' ', '\t', '"', '\n']) {
        return line.push_str(arg);
    }
    line.push('"');
    let mut slashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                line.extend(std::iter::repeat_n('\\', slashes + 1));
                slashes = 0;
            }
            _ => slashes = 0,
        }
        line.push(c);
    }
    line.extend(std::iter::repeat_n('\\', slashes));
    line.push('"');
}
/// The whole line of a program and what it is given.
pub(crate) fn line_of(cmd: &[String]) -> String {
    let mut line = String::new();
    cmd.iter().for_each(|a| quote(a, &mut line));
    line
}
/// Ends a program that was made here and has not begun yet.
pub(crate) fn end(process: &OwnedHandle) {
    // SAFETY: the handle is open.
    let _ = unsafe { TerminateProcess(raw(process), 1) };
}
/// A program running out of sight, spoken to through two private pipes.
pub struct Hidden {
    pub read: File,
    pub write: File,
    pub process: Process,
}
pub struct Process {
    handle: OwnedHandle,
    job: Job,
    pub id: u32,
}
impl Process {
    pub fn kill(&self) {
        self.job.kill();
    }
    pub fn wait(&self, ms: Option<u32>) -> bool {
        // SAFETY: the process handle is open for as long as `self` is.
        unsafe { WaitForSingleObject(raw(&self.handle), ms.unwrap_or(INFINITE)) == WAIT_OBJECT_0 }
    }
}
/// The second end is for the child. `child_reads`: which end that is.
pub(crate) fn pipe(child_reads: bool) -> io::Result<(File, OwnedHandle)> {
    let (mut read, mut write) = (HANDLE::default(), HANDLE::default());
    let safe = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, ..Default::default() };
    // SAFETY: both handles are written by the call, and owned right after it.
    unsafe { CreatePipe(&mut read, &mut write, Some(&safe), 1 << 16) }?;
    let (mine, theirs) = if child_reads { (own(write), own(read)) } else { (own(read), own(write)) };
    // SAFETY: the handle is open. Only this one end is passed on.
    unsafe { SetHandleInformation(raw(&theirs), HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT) }?;
    Ok((File::from(mine), theirs))
}
/// A desktop of its own: on the owner's, Windows keeps an empty square in Alt+Tab for each hidden browser. It lives as long as the app.
fn quiet_desktop() -> bool {
    struct Desk(#[allow(dead_code)] HDESK);
    // SAFETY: the handle is only kept, never used from another thread.
    unsafe impl Send for Desk {}
    unsafe impl Sync for Desk {}
    static DESK: std::sync::OnceLock<Option<Desk>> = std::sync::OnceLock::new();
    const ALL: u32 = 0x1000_0000;
    // SAFETY: the name is a constant, and nothing else is passed.
    let make =
        || unsafe { CreateDesktopW(w!("BatriqQuiet"), None, None, DESKTOP_CONTROL_FLAGS(0), ALL, None) }.ok().map(Desk);
    DESK.get_or_init(make).is_some()
}
/// Starts a program that reads its orders from its fourth file and answers on its fifth, as browsers do. `quiet`: on the desktop of its own.
pub fn hidden(program: &str, args: &[String], quiet: bool) -> io::Result<Hidden> {
    let (write, child_read) = pipe(true)?;
    let (read, child_write) = pipe(false)?;
    // how a C program is told of files beyond the first three: their number, a mark for each, and the handles
    const OPEN: u8 = 0x01 | 0x08;
    let mut files = 5u32.to_le_bytes().to_vec();
    files.extend([0, 0, 0, OPEN, OPEN]);
    for h in [-1, -1, -1, child_read.as_raw_handle() as isize, child_write.as_raw_handle() as isize] {
        files.extend(h.to_le_bytes());
    }
    let mut line = String::new();
    quote(program, &mut line);
    args.iter().for_each(|a| quote(a, &mut line));
    let mut line = wide(&line);
    let mut desktop = wide("WinSta0\\BatriqQuiet");
    let pass = [raw(&child_read), raw(&child_write)];

    let mut size = 0;
    // SAFETY: the first call only asks for the size and always fails.
    let _ = unsafe { InitializeProcThreadAttributeList(None, 1, None, &mut size) };
    let mut room = vec![0usize; size.div_ceil(size_of::<usize>())];
    let list = LPPROC_THREAD_ATTRIBUTE_LIST(room.as_mut_ptr().cast());
    // SAFETY: `room` is as large as was asked for and outlives the list; `pass` outlives the start of the process.
    unsafe {
        InitializeProcThreadAttributeList(Some(list), 1, None, &mut size)?;
        let what = PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize;
        UpdateProcThreadAttribute(list, 0, what, Some(pass.as_ptr().cast::<c_void>()), size_of_val(&pass), None, None)?;
    }
    let mut start = STARTUPINFOEXW { lpAttributeList: list, ..Default::default() };
    start.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    start.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    start.StartupInfo.cbReserved2 = files.len() as u16;
    start.StartupInfo.lpReserved2 = files.as_mut_ptr();
    if quiet && quiet_desktop() {
        start.StartupInfo.lpDesktop = PWSTR(desktop.as_mut_ptr());
    }
    let mut made = PROCESS_INFORMATION::default();
    let flags = CREATE_NO_WINDOW | CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT | EXTENDED_STARTUPINFO_PRESENT;
    // SAFETY: every buffer the structure points at lives until after the call; the two handles that come back are owned at once.
    let ok = unsafe {
        CreateProcessW(
            None,
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            true,
            flags,
            None,
            None,
            &start.StartupInfo,
            &mut made,
        )
    };
    // SAFETY: the list was made above and is not used again.
    unsafe { DeleteProcThreadAttributeList(list) };
    ok?;
    let (handle, thread) = (own(made.hProcess), own(made.hThread));
    let job = Job::new()?;
    job.add(handle.as_raw_handle())?;
    // SAFETY: the thread handle is open. It was held so that nothing it starts is outside the job.
    unsafe { ResumeThread(raw(&thread)) };
    Ok(Hidden { read, write, process: Process { handle, job, id: made.dwProcessId } })
}

/// A program in a window of its own. It ends with the app.
pub fn window(program: &std::path::Path, args: &[String]) -> io::Result<(std::process::Child, Job)> {
    let job = Job::new()?;
    let none = std::process::Stdio::null;
    let child = std::process::Command::new(program).args(args).stdin(none()).stdout(none()).stderr(none()).spawn()?;
    job.add(child.as_raw_handle())?;
    Ok((child, job))
}

/// Which program opened this pipe.
pub fn pipe_client(pipe: RawHandle) -> Option<std::path::PathBuf> {
    let mut id = 0;
    let mut name = [0u16; 1024];
    let mut size = name.len() as u32;
    // SAFETY: the pipe is open for the length of the call; the process handle is owned at once; `name` is as long as `size` says.
    unsafe {
        GetNamedPipeClientProcessId(HANDLE(pipe), &mut id).ok()?;
        let process = own(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?);
        QueryFullProcessImageNameW(raw(&process), PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut size).ok()?;
    }
    Some(std::path::PathBuf::from(String::from_utf16_lossy(&name[..size as usize])))
}

/// Keeps this computer from going to sleep, for as long as the calling thread lives or until it is called with false. No setting is changed.
pub fn stay_awake(on: bool) {
    let what = if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
    // SAFETY: takes flags only.
    unsafe { SetThreadExecutionState(what) };
}

/// The thread that made it works behind everything else until this goes: less of the processor and of the disk.
pub struct Soft(std::marker::PhantomData<*const ()>);
impl Soft {
    pub fn begin() -> Soft {
        // SAFETY: it only changes the priority of the thread that calls.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
        Soft(std::marker::PhantomData)
    }
}
impl Drop for Soft {
    fn drop(&mut self) {
        // SAFETY: the same thread: this type cannot leave it.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END) };
    }
}

/// Asks the windows of a program to close, as if its owner closed them.
pub fn ask_to_close(id: u32) {
    unsafe extern "system" fn each(w: HWND, id: LPARAM) -> BOOL {
        let mut of = 0;
        // SAFETY: Windows gives a window that exists during this call.
        unsafe {
            GetWindowThreadProcessId(w, Some(&mut of));
            if of as isize == id.0 && IsWindowVisible(w).as_bool() {
                let _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        true.into()
    }
    // SAFETY: `each` keeps nothing after it returns.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(id as isize)) };
}
/// Is the computer on its battery, and does Windows itself save power now? None: a computer without one, or it does not say.
pub fn on_battery() -> Option<(bool, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    // SAFETY: Windows fills the one struct it is given.
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    (s.ACLineStatus <= 1).then_some((s.ACLineStatus == 0, s.SystemStatusFlag == 1))
}
/// What this app holds in memory, what is free on the computer, and all there is.
pub fn memory() -> (u64, u64, u64) {
    let mut mine = PROCESS_MEMORY_COUNTERS::default();
    let mut all = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: both structs say their own size, and Windows fills no more than that.
    unsafe {
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut mine, size_of::<PROCESS_MEMORY_COUNTERS>() as u32);
        let _ = GlobalMemoryStatusEx(&mut all);
    }
    (mine.WorkingSetSize as u64, all.ullAvailPhys, all.ullTotalPhys)
}
/// How long the processor has worked for this app, in milliseconds.
pub fn worked() -> u64 {
    let mut t = [windows::Win32::Foundation::FILETIME::default(); 4];
    let [made, over, kernel, user] = &mut t;
    // SAFETY: four structs of this function's own, for this process.
    if unsafe { GetProcessTimes(GetCurrentProcess(), made, over, kernel, user) }.is_err() {
        return 0;
    }
    let ms = |f: &windows::Win32::Foundation::FILETIME| {
        ((u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)) / 10_000
    };
    ms(kernel) + ms(user)
}
/// The programs this app started, and those they started: how many, and what they hold in memory. None when Windows does not say.
pub fn children() -> Option<(usize, u64)> {
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut all: Vec<(u32, u32)> = vec![];
    // SAFETY: the list is owned at once and closed here; `e` says its own size.
    unsafe {
        let list = own(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?);
        let mut more = Process32FirstW(raw(&list), &mut e).is_ok();
        while more {
            all.push((e.th32ProcessID, e.th32ParentProcessID));
            more = Process32NextW(raw(&list), &mut e).is_ok();
        }
    }
    let me = std::process::id();
    let begun = |id: u32| {
        // SAFETY: the handle is owned at once, and every struct is this function's own.
        unsafe {
            let p = own(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?);
            let mut t = [windows::Win32::Foundation::FILETIME::default(); 4];
            let [made, over, kernel, user] = &mut t;
            GetProcessTimes(raw(&p), made, over, kernel, user).ok()?;
            let mut m = PROCESS_MEMORY_COUNTERS::default();
            GetProcessMemoryInfo(raw(&p), &mut m, size_of::<PROCESS_MEMORY_COUNTERS>() as u32).ok()?;
            let at = (u64::from(made.dwHighDateTime) << 32) | u64::from(made.dwLowDateTime);
            Some((at, m.WorkingSetSize as u64))
        }
    };
    let (mut ours, mut look, mut sum) = (0, vec![(me, begun(me)?.0)], 0);
    while let Some((id, at)) = look.pop() {
        for (c, _) in all.iter().filter(|(c, p)| *p == id && *c != id && *c != 0) {
            // Windows gives a number again: a child is never older than its parent
            if let Some((made, memory)) = begun(*c).filter(|x| x.0 >= at) {
                ours += 1;
                sum += memory;
                look.push((*c, made));
            }
        }
    }
    Some((ours, sum))
}
/// What is free on the disk of this folder, and all of it.
pub fn disk(at: &std::path::Path) -> Option<(u64, u64)> {
    let at = wide(at);
    let (mut free, mut all) = (0, 0);
    // SAFETY: `at` ends with a zero, and the two numbers are this function's own.
    unsafe {
        windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            PCWSTR(at.as_ptr()),
            Some(&mut free),
            Some(&mut all),
            None,
        )
    }
    .ok()?;
    Some((free, all))
}
/// How long the whole computer's processor was idle and how long it was not, since it began.
pub fn everyone_worked() -> Option<(u64, u64)> {
    let mut t = [windows::Win32::Foundation::FILETIME::default(); 3];
    let [idle, kernel, user] = &mut t;
    // SAFETY: three structs of this function's own.
    unsafe { windows::Win32::System::Threading::GetSystemTimes(Some(idle), Some(kernel), Some(user)) }.ok()?;
    let n = |f: &windows::Win32::Foundation::FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    // the kernel's time has the idle time in it
    Some((n(idle), n(kernel) + n(user)))
}
/// The graphics card as Windows counts it: how busy the busiest part of it is, in hundredths, and what is taken of its own memory.
/// Takes `wait`, because the first is a share of time. None for what Windows does not count here.
pub fn graphics(wait: std::time::Duration) -> (Option<f64>, Option<u64>) {
    use windows::Win32::System::Performance::{
        PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW, PdhCloseQuery,
        PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
    };
    struct Query(PDH_HQUERY);
    impl Drop for Query {
        fn drop(&mut self) {
            // SAFETY: it was opened below, and is closed once.
            unsafe { PdhCloseQuery(self.0) };
        }
    }
    let mut q = Query(PDH_HQUERY::default());
    let (mut busy, mut memory) = (PDH_HCOUNTER::default(), PDH_HCOUNTER::default());
    // SAFETY: the names are constants, and the handles are written by the calls and live as long as `q`.
    let (has_busy, has_memory) = unsafe {
        if PdhOpenQueryW(PCWSTR::null(), 0, &mut q.0) != 0 {
            return (None, None);
        }
        let b = PdhAddEnglishCounterW(q.0, w!("\\GPU Engine(*)\\Utilization Percentage"), 0, &mut busy) == 0;
        let m = PdhAddEnglishCounterW(q.0, w!("\\GPU Adapter Memory(*)\\Dedicated Usage"), 0, &mut memory) == 0;
        PdhCollectQueryData(q.0);
        std::thread::sleep(wait);
        let again = PdhCollectQueryData(q.0) == 0;
        (b && again, m && again)
    };
    let all = |c: PDH_HCOUNTER| -> Option<Vec<(String, f64)>> {
        let (mut size, mut n) = (0, 0);
        // SAFETY: the first call asks for the size; the second fills a buffer of that size, whose names point into it while it lives.
        unsafe {
            PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut n, None);
            let one = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            let mut room = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (size as usize).div_ceil(one)];
            if room.is_empty()
                || PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut n, Some(room.as_mut_ptr())) != 0
            {
                return None;
            }
            Some(
                room[..n as usize]
                    .iter()
                    .filter(|x| x.FmtValue.CStatus <= 1)
                    .map(|x| (x.szName.to_string().unwrap_or_default(), x.FmtValue.Anonymous.doubleValue))
                    .collect(),
            )
        }
    };
    // one line for each program on each part: a part is as busy as all its programs together
    let share = has_busy.then(|| all(busy)).flatten().map(|l| {
        let mut by = std::collections::BTreeMap::<String, f64>::new();
        for (name, v) in l {
            *by.entry(name.split_once("_luid").map_or(name.clone(), |x| x.1.to_string())).or_default() += v;
        }
        by.values().copied().fold(0.0, f64::max).min(100.0)
    });
    let taken = has_memory.then(|| all(memory)).flatten().map(|l| l.iter().map(|x| x.1).fold(0.0, f64::max) as u64);
    (share, taken)
}
/// Does Windows itself reach the internet now? True when it cannot say: nothing is held back for a guess.
pub fn online() -> bool {
    use windows::Win32::NetworkManagement::IpHelper::GetNetworkConnectivityHint;
    use windows::Win32::Networking::WinSock::{
        NL_NETWORK_CONNECTIVITY_HINT, NetworkConnectivityLevelHintLocalAccess, NetworkConnectivityLevelHintNone,
    };
    let mut h = NL_NETWORK_CONNECTIVITY_HINT::default();
    // SAFETY: Windows fills the one struct it is given.
    let r = unsafe { GetNetworkConnectivityHint(&mut h) };
    let cut = [NetworkConnectivityLevelHintNone, NetworkConnectivityLevelHintLocalAccess];
    r.0 != 0 || !cut.contains(&h.ConnectivityLevel)
}
// ---- locking a few bytes ----
fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr().cast_mut() }
}
fn taken(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    // SAFETY: Windows gave `cbData` bytes there, and they are freed once here.
    unsafe {
        let l = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(out.pbData.cast())));
        l
    }
}
/// Locked by Windows to this user of this computer.
pub fn seal(plain: &[u8]) -> io::Result<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: both blobs live through the call, and `out` is taken over by `taken`.
    unsafe { CryptProtectData(&blob(plain), w!("Batriq"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }?;
    Ok(taken(out))
}
pub fn unseal(shut: &[u8]) -> io::Result<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: as above.
    unsafe { CryptUnprotectData(&blob(shut), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }?;
    Ok(taken(out))
}

#[cfg(test)]
mod tests {
    #[test]
    fn arguments_keep_their_shape() {
        let line = |l: &[&str]| {
            let mut s = String::new();
            l.iter().for_each(|a| super::quote(a, &mut s));
            s
        };
        assert_eq!(line(&["a", "b c", "", r#"d"e"#, r"f\ g\", r"h\"]), r#"a "b c" "" "d\"e" "f\ g\\" h\"#);
        assert_eq!(line(&[r#"a\"b"#]), r#""a\\\"b""#);
    }
}
