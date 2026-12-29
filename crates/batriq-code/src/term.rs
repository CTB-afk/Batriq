//! The terminal: a real one of Windows, in his own folder and with his own shell. What is typed in it is typed by him.
use crate::look::Ink;
use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line as Row};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use batriq_system::win::{Job, heed_ctrl_c};
use std::borrow::Cow;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

#[derive(Debug, Clone, PartialEq)]
pub struct Shell {
    pub id: &'static str,
    pub name: &'static str,
    pub program: PathBuf,
    pub args: Vec<String>,
}
/// A program of this computer by its name. The ones that only open the store are left out.
pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let ends: &[&str] = if name.contains('.') { &[""] } else { &[".exe", ".cmd", ".bat"] };
    std::env::split_paths(&path)
        .filter(|d| !d.to_string_lossy().contains("WindowsApps"))
        .find_map(|d| ends.iter().map(|e| d.join(format!("{name}{e}"))).find(|p| p.is_file()))
}
/// The shells this computer has, the usual one first.
pub fn shells() -> Vec<Shell> {
    let system =
        std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from("C:/Windows"), PathBuf::from).join("System32");
    let s = |id, name, program: Option<PathBuf>, args: &[&str]| {
        let program = program.filter(|p| p.is_file())?;
        Some(Shell { id, name, program, args: args.iter().map(|a| (*a).to_string()).collect() })
    };
    // a WSL without a Linux in it only says how to get one
    let linux = std::env::var_os("LOCALAPPDATA").is_some() && has_linux();
    [
        s("pwsh", "PowerShell 7", which("pwsh"), &["-NoLogo"]),
        s("powershell", "PowerShell", Some(system.join("WindowsPowerShell/v1.0/powershell.exe")), &["-NoLogo"]),
        s("cmd", "CMD", Some(system.join("cmd.exe")), &[]),
        s("wsl", "WSL", linux.then(|| system.join("wsl.exe")), &[]),
        s("bash", "Git Bash", which("git").and_then(|g| Some(g.parent()?.parent()?.join("bin/bash.exe"))), &["-i"]),
    ]
    .into_iter()
    .flatten()
    .collect()
}
fn has_linux() -> bool {
    use std::process::Command;
    let mut c = Command::new("reg");
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let c = c
        .args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss", "/s", "/v", "DistributionName"])
        .output();
    // the one Docker keeps for itself is not his
    c.is_ok_and(|o| {
        String::from_utf8_lossy(&o.stdout).lines().any(|l| l.contains("REG_SZ") && !l.contains("docker-desktop"))
    })
}

struct Shared {
    out: OnceLock<EventLoopSender>,
    marks: AtomicU64,
    ended: AtomicBool,
    title: Mutex<String>,
    size: Mutex<WindowSize>,
    wake: Box<dyn Fn() + Send + Sync>,
}
#[derive(Clone)]
struct Ear(Arc<Shared>);
impl EventListener for Ear {
    fn send_event(&self, e: Event) {
        let s = &self.0;
        match e {
            Event::PtyWrite(t) => s.write(t.into_bytes()),
            Event::TextAreaSizeRequest(f) => {
                let t = f(*s.size.lock().unwrap_or_else(PoisonError::into_inner));
                s.write(t.into_bytes());
            }
            Event::ColorRequest(_, f) => s.write(f(Rgb { r: 30, g: 32, b: 36 }).into_bytes()),
            Event::Title(t) => *s.title.lock().unwrap_or_else(PoisonError::into_inner) = t,
            Event::ChildExit(_) | Event::Exit => s.ended.store(true, Ordering::SeqCst),
            // a program may not read or write his clipboard by itself
            _ => {}
        }
        s.marks.fetch_add(1, Ordering::SeqCst);
        (s.wake)();
    }
}
impl Shared {
    fn write(&self, b: Vec<u8>) {
        if let Some(o) = self.out.get()
            && !b.is_empty()
        {
            let _ = o.send(Msg::Input(Cow::Owned(b)));
        }
    }
}
struct Size(usize, usize);
impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.1
    }
    fn screen_lines(&self) -> usize {
        self.1
    }
    fn columns(&self) -> usize {
        self.0
    }
}
/// The sixteen colours, then the paper and the ink.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub all: [Ink; 16],
    pub paper: Ink,
    pub ink: Ink,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    pub text: String,
    /// Bytes of it, their colour, and whether they are heavy.
    pub parts: Vec<(Range<usize>, Ink, bool)>,
    /// Bytes with a colour behind them.
    pub backs: Vec<(Range<usize>, Ink)>,
    /// It goes on in the next one.
    pub goes_on: bool,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Look {
    pub lines: Vec<Line>,
    /// The row of the first of them, counted from the oldest that is kept.
    pub first: usize,
    pub all: usize,
    /// Row among the lines, byte in it, and column.
    pub cursor: Option<(usize, usize, usize)>,
}
pub struct Terminal {
    pub shell: Shell,
    term: Arc<FairMutex<Term<Ear>>>,
    shared: Arc<Shared>,
    job: Job,
}
impl Terminal {
    /// `wake` is called whenever there is something new to show.
    pub fn open(
        shell: &Shell,
        dir: &Path,
        (cols, rows): (u16, u16),
        env: &[(&str, &str)],
        wake: impl Fn() + Send + Sync + 'static,
    ) -> io::Result<Terminal> {
        let size = WindowSize { num_lines: rows.max(2), num_cols: cols.max(10), cell_width: 8, cell_height: 16 };
        let mut told: std::collections::HashMap<String, String> =
            env.iter().map(|(a, b)| ((*a).to_string(), (*b).to_string())).collect();
        told.insert("TERM_PROGRAM".into(), "Batriq".into());
        told.insert("COLORTERM".into(), "truecolor".into());
        let o = tty::Options {
            shell: Some(tty::Shell::new(shell.program.to_string_lossy().into_owned(), shell.args.clone())),
            working_directory: Some(dir.to_path_buf()),
            drain_on_exit: true,
            env: told,
            escape_args: true,
        };
        heed_ctrl_c();
        let pty = tty::new(&o, size, 0)?;
        // what he starts in it ends with it, and with the app
        let job = Job::new()?;
        job.add(pty.child_watcher().raw_handle() as _)?;
        let shared = Arc::new(Shared {
            out: OnceLock::new(),
            marks: AtomicU64::new(1),
            ended: AtomicBool::new(false),
            title: Mutex::default(),
            size: Mutex::new(size),
            wake: Box::new(wake),
        });
        let ear = Ear(shared.clone());
        let config = Config { scrolling_history: 5000, ..Config::default() };
        let dims = Size(size.num_cols.into(), size.num_lines.into());
        let term = Arc::new(FairMutex::new(Term::new(config, &dims, ear.clone())));
        let run = EventLoop::new(term.clone(), ear, pty, true, false)?;
        let _ = shared.out.set(run.channel());
        run.spawn();
        Ok(Terminal { shell: shell.clone(), term, shared, job })
    }
    pub fn mark(&self) -> u64 {
        self.shared.marks.load(Ordering::SeqCst)
    }
    pub fn ended(&self) -> bool {
        self.shared.ended.load(Ordering::SeqCst)
    }
    pub fn title(&self) -> String {
        self.shared.title.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
    pub fn resize(&self, cols: u16, rows: u16) {
        let mut s = self.shared.size.lock().unwrap_or_else(PoisonError::into_inner);
        let (cols, rows) = (cols.max(10), rows.max(2));
        if (s.num_cols, s.num_lines) == (cols, rows) {
            return;
        }
        (s.num_cols, s.num_lines) = (cols, rows);
        let size = *s;
        drop(s);
        self.term.lock().resize(Size(cols.into(), rows.into()));
        if let Some(o) = self.shared.out.get() {
            let _ = o.send(Msg::Resize(size));
        }
    }
    fn down(&self) {
        self.term.lock().scroll_display(Scroll::Bottom);
    }
    pub fn write(&self, text: &str) {
        self.down();
        self.shared.write(text.as_bytes().to_vec());
    }
    /// Many lines at once wait for him to press Enter, where the shell knows how to take them so.
    pub fn paste(&self, text: &str) {
        let marked = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        let text = text.replace("\r\n", "\r").replace('\n', "\r").replace('\x1b', "");
        self.write(&if marked { format!("\x1b[200~{text}\x1b[201~") } else { text });
    }
    pub fn key(&self, k: &str, ctrl: bool, alt: bool, shift: bool) -> bool {
        let app = self.term.lock().mode().contains(TermMode::APP_CURSOR);
        let Some(s) = keys(k, ctrl, alt, shift, app) else { return false };
        self.write(&s);
        true
    }
    pub fn scroll(&self, lines: i32) {
        self.term.lock().scroll_display(Scroll::Delta(lines));
        self.shared.marks.fetch_add(1, Ordering::SeqCst);
    }
    pub fn clear(&self) {
        self.term.lock().grid_mut().clear_history();
        self.shared.write(if self.shell.id == "cmd" { b"cls\r".to_vec() } else { vec![0x0c] });
    }
    /// What is in sight now.
    pub fn look(&self, p: &Palette) -> Look {
        let t = self.term.lock();
        let g = t.grid();
        let (off, old) = (g.display_offset() as i32, g.history_size());
        let at = g.cursor.point;
        let shown = t.mode().contains(TermMode::SHOW_CURSOR);
        let mut l = Look { first: old - off as usize, all: old + g.screen_lines(), ..Default::default() };
        let mut full = false;
        for n in 0..g.screen_lines() as i32 {
            let row = &g[Row(n - off)];
            let mut line = Line::default();
            for c in 0..g.columns() {
                let cell = &row[Column(c)];
                if shown && at.line.0 == n - off && at.column.0 == c {
                    l.cursor = Some((n as usize, line.text.len(), c));
                }
                if cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                    continue;
                }
                let bold = cell.flags.contains(Flags::BOLD);
                let (mut ink, mut back) = (colour(cell.fg, p, bold), colour(cell.bg, p, false));
                if cell.flags.contains(Flags::INVERSE) {
                    std::mem::swap(&mut ink, &mut back);
                }
                if cell.flags.contains(Flags::DIM) {
                    ink = std::array::from_fn(|k| ((u16::from(ink[k]) * 2 + u16::from(p.paper[k])) / 3) as u8);
                }
                let from = line.text.len();
                line.text.push(if cell.flags.contains(Flags::HIDDEN) { ' ' } else { cell.c });
                line.text.extend(cell.zerowidth().into_iter().flatten());
                let to = line.text.len();
                match line.parts.last_mut() {
                    Some(q) if q.1 == ink && q.2 == bold => q.0.end = to,
                    _ => line.parts.push((from..to, ink, bold)),
                }
                if back != p.paper {
                    match line.backs.last_mut() {
                        Some(q) if q.1 == back && q.0.end == from => q.0.end = to,
                        _ => line.backs.push((from..to, back)),
                    }
                }
            }
            let last = &row[Column(g.columns() - 1)];
            line.goes_on = last.flags.contains(Flags::WRAPLINE);
            // a shell that draws his command itself leaves no such mark: a full row, and words from the first column of the next
            if full && !line.text.starts_with(' ') {
                l.lines.last_mut().expect("the row before").goes_on = true;
            }
            full = last.c != ' ' || last.flags.contains(Flags::WIDE_CHAR_SPACER);
            l.lines.push(line);
        }
        l
    }
    /// The words of the last rows, for what reads them: a trial, or a screen reader.
    pub fn text(&self) -> String {
        let p = Palette { all: [[0; 4]; 16], paper: [0; 4], ink: [1; 4] };
        let l = self.look(&p);
        l.lines
            .iter()
            .map(|l| format!("{}{}", l.text.trim_end(), if l.goes_on { "" } else { "\n" }))
            .collect::<String>()
    }
}
impl Terminal {
    /// The last rows it kept, those that went up out of sight too.
    pub fn tail(&self, rows: usize) -> String {
        let t = self.term.lock();
        let g = t.grid();
        let end = g.screen_lines() as i32;
        let from = (end - rows as i32).max(-(g.history_size() as i32));
        let (mut out, mut on) = (String::new(), true);
        for n in from..end {
            let row = &g[Row(n)];
            let spacer = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
            let mut line = String::new();
            for c in 0..g.columns() {
                let cell = &row[Column(c)];
                if !cell.flags.intersects(spacer) {
                    line.push(if cell.flags.contains(Flags::HIDDEN) { ' ' } else { cell.c });
                    line.extend(cell.zerowidth().into_iter().flatten());
                }
            }
            if n > from && !(on && !line.starts_with(' ')) {
                out.push('\n');
            }
            let last = &row[Column(g.columns() - 1)];
            on = last.flags.contains(Flags::WRAPLINE) || last.c != ' ' || last.flags.contains(Flags::WIDE_CHAR_SPACER);
            out += line.trim_end();
        }
        out.trim_end().into()
    }
}
impl Drop for Terminal {
    fn drop(&mut self) {
        self.job.kill();
        if let Some(o) = self.shared.out.get() {
            let _ = o.send(Msg::Shutdown);
        }
    }
}
fn colour(c: Color, p: &Palette, bold: bool) -> Ink {
    let cube = |i: u8| if i == 0 { 0 } else { 55 + i * 40 };
    match c {
        Color::Spec(c) => [c.r, c.g, c.b, 255],
        Color::Indexed(i @ 0..=7) if bold => p.all[usize::from(i) + 8],
        Color::Indexed(i @ 0..=15) => p.all[usize::from(i)],
        Color::Indexed(i @ 16..=231) => [cube((i - 16) / 36), cube((i - 16) / 6 % 6), cube((i - 16) % 6), 255],
        Color::Indexed(i) => [8 + (i - 232) * 10, 8 + (i - 232) * 10, 8 + (i - 232) * 10, 255],
        Color::Named(n) => match n as usize {
            i @ 0..=7 if bold => p.all[i + 8],
            i @ 0..=15 => p.all[i],
            _ if n == NamedColor::Background => p.paper,
            _ => p.ink,
        },
    }
}
/// What a key sends to a program of the terminal. None: it is no key of a terminal.
fn keys(k: &str, ctrl: bool, alt: bool, shift: bool, app: bool) -> Option<String> {
    let m = 1 + u8::from(shift) + 2 * u8::from(alt) + 4 * u8::from(ctrl);
    let arrow = |c: char| match (m, app) {
        (1, true) => format!("\x1bO{c}"),
        (1, false) => format!("\x1b[{c}"),
        _ => format!("\x1b[1;{m}{c}"),
    };
    let tilde = |n: u8| if m == 1 { format!("\x1b[{n}~") } else { format!("\x1b[{n};{m}~") };
    let s = match k {
        "up" => arrow('A'),
        "down" => arrow('B'),
        "right" => arrow('C'),
        "left" => arrow('D'),
        "home" => arrow('H'),
        "end" => arrow('F'),
        "insert" => tilde(2),
        "delete" => tilde(3),
        "pageup" => tilde(5),
        "pagedown" => tilde(6),
        "enter" => "\r".into(),
        "tab" => (if shift { "\x1b[Z" } else { "\t" }).into(),
        "backspace" => (if ctrl { "\x08" } else { "\x7f" }).into(),
        "escape" => "\x1b".into(),
        "space" if ctrl => "\0".into(),
        "f1" | "f2" | "f3" | "f4" if m == 1 => format!("\x1bO{}", (b'P' + k.as_bytes()[1] - b'1') as char),
        "f5" => tilde(15),
        "f6" => tilde(17),
        "f7" => tilde(18),
        "f8" => tilde(19),
        "f9" => tilde(20),
        "f10" => tilde(21),
        "f11" => tilde(23),
        "f12" => tilde(24),
        _ => {
            let mut c = k.chars();
            let one = c.next().filter(|_| c.next().is_none())?;
            let one = if ctrl && !alt {
                match one.to_ascii_lowercase() {
                    l @ 'a'..='z' => ((l as u8 - b'a' + 1) as char).to_string(),
                    '[' => "\x1b".into(),
                    '\\' => "\x1c".into(),
                    ']' => "\x1d".into(),
                    _ => return None,
                }
            } else {
                one.to_string()
            };
            if alt && !ctrl { format!("\x1b{one}") } else { one }
        }
    };
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tests::dir;
    use std::time::{Duration, Instant};
    fn until(t: &Terminal, f: impl Fn(&str) -> bool) -> String {
        let begun = Instant::now();
        loop {
            let s = t.text();
            if f(&s) || begun.elapsed() > Duration::from_secs(25) {
                assert!(f(&s), "{s}");
                return s;
            }
            std::thread::sleep(Duration::from_millis(60));
        }
    }
    #[test]
    fn a_shell_of_his_answers_in_his_folder() {
        let d = dir("مشروع term");
        std::fs::write(d.join("علامة.txt"), "x").unwrap();
        let all = shells();
        assert!(all.iter().any(|s| s.id == "cmd") && all.iter().any(|s| s.id == "powershell"), "{all:?}");
        let cmd = all.iter().find(|s| s.id == "cmd").unwrap();
        let t = Terminal::open(cmd, &d, (100, 20), &[], || {}).unwrap();
        until(&t, |s| s.contains('>'));
        t.write("echo one-%TERM_PROGRAM%\r");
        until(&t, |s| s.contains("one-Batriq"));
        t.write("dir /b\r");
        until(&t, |s| s.contains("علامة.txt"));
        let p = Palette { all: [[9; 4]; 16], paper: [0; 4], ink: [1; 4] };
        let l = t.look(&p);
        assert!(l.cursor.is_some() && l.lines.len() == 20);
        t.resize(60, 10);
        assert_eq!(t.look(&p).lines.len(), 10);
        // what is longer than a row is read as one, so that a secret in it is known whole
        let long = "k".repeat(90);
        t.write(&format!("echo {long}\r"));
        until(&t, |s| s.lines().any(|l| l.trim() == long) && s.contains(&format!("echo {long}")));
        // and what went up out of sight is still there
        t.write("for /l %i in (1,1,30) do @echo up-%i\r");
        until(&t, |s| s.contains("up-30"));
        assert!(
            !t.text().contains("up-1\n")
                && t.tail(200).contains("up-1\n")
                && t.tail(200).contains(&format!("echo {long}\n"))
        );
        // a program that never ends is ended by the usual keys, and then the shell
        t.write("ping -t 127.0.0.1\r");
        until(&t, |s| s.matches("127.0.0.1").count() > 2);
        t.key("c", true, false, false);
        until(&t, |s| s.trim_end().ends_with('>'));
        t.write("exit\r");
        let begun = Instant::now();
        while !t.ended() && begun.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(t.ended());
        drop(t);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn keys_as_terminals_know_them() {
        let k = |k, c, a, s| keys(k, c, a, s, false).unwrap();
        assert_eq!(k("up", false, false, false), "\x1b[A");
        assert_eq!(k("right", true, false, false), "\x1b[1;5C");
        assert_eq!(k("c", true, false, false), "\x03");
        assert_eq!(k("b", false, true, false), "\x1bb");
        assert_eq!(k("م", false, false, false), "م");
        assert_eq!(keys("shift", false, false, true, false), None);
    }
}
