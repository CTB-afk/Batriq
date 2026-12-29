//! What the app costs the computer, and whether the computer has enough left.
use crate::win;
use std::sync::Mutex;
use std::time::Instant;

/// Less than this free, and nothing more is begun at once.
const LEAST: u64 = 700 << 20;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Load {
    pub memory: u64,
    pub free: u64,
    pub total: u64,
    /// Of one processor's whole time since it was last asked, in percent of the computer.
    pub cpu: f64,
}
impl Load {
    pub fn tight(&self) -> bool {
        self.total > 0 && self.free < LEAST
    }
}
static LAST: Mutex<Option<(Instant, u64)>> = Mutex::new(None);
pub fn now() -> Load {
    let (memory, free, total) = win::memory();
    let (at, worked) = (Instant::now(), win::worked());
    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let cpu = last.map_or(0.0, |(t, w)| {
        let all = at.duration_since(t).as_millis() as f64
            * std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        if all < 1.0 { 0.0 } else { (worked.saturating_sub(w) as f64 / all * 100.0).min(100.0) }
    });
    *last = Some((at, worked));
    Load { memory, free, total, cpu }
}
/// The whole computer beside this app. None: Windows did not say, and it is told so instead of a zero.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Machine {
    /// All programs together, in percent.
    pub cpu: Option<f64>,
    /// The programs this app started, and what they hold in memory.
    pub ours: Option<(usize, u64)>,
    /// Free on the disk the data is on, and all of it.
    pub disk: Option<(u64, u64)>,
    pub graphics: Option<f64>,
    pub graphics_memory: Option<u64>,
}
/// Takes about half a second. Asked only while somebody looks.
pub fn machine(data: &std::path::Path) -> Machine {
    let was = win::everyone_worked();
    let (graphics, graphics_memory) = win::graphics(std::time::Duration::from_millis(500));
    let cpu = was.zip(win::everyone_worked()).and_then(|(a, b)| {
        let (idle, all) = (b.0.checked_sub(a.0)?, b.1.checked_sub(a.1)?);
        (all > 0).then(|| (all.saturating_sub(idle)) as f64 / all as f64 * 100.0)
    });
    Machine { cpu, ours: win::children(), disk: win::disk(data), graphics, graphics_memory }
}
/// On its battery, or saving power by Windows's own switch.
pub fn on_battery() -> bool {
    win::on_battery().is_some_and(|(battery, saver)| battery || saver)
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_counts_itself() {
        let a = super::now();
        assert!(a.memory > 1 << 20 && a.total > a.free && a.free > 0, "{a:?}");
        let _ = (0..3_000_000_u64).fold(1, |x: u64, y| x.wrapping_mul(31) ^ y);
        assert!(super::now().cpu <= 100.0);
    }
    #[test]
    fn it_sees_the_programs_it_started_and_no_others() {
        let at = std::env::temp_dir();
        let before = super::machine(&at);
        let (n, memory) = before.ours.unwrap();
        let mut c =
            std::process::Command::new("cmd.exe").args(["/d", "/c", "ping -n 20 127.0.0.1 >nul"]).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(400));
        let m = super::machine(&at);
        let _ = std::process::Command::new("taskkill")
            .args(["/t", "/f", "/pid", &c.id().to_string()])
            .stdout(std::process::Stdio::null())
            .status();
        let _ = c.wait();
        let (n2, memory2) = m.ours.unwrap();
        assert!(n2 >= n + 2 && memory2 > memory, "the line and what it started: {before:?} {m:?}");
        assert!(
            m.cpu.is_some_and(|c| (0.0..=100.0).contains(&c)) && m.disk.is_some_and(|d| d.0 > 0 && d.0 < d.1),
            "{m:?}"
        );
        assert!(m.graphics.is_none_or(|g| (0.0..=100.0).contains(&g)));
    }
}
