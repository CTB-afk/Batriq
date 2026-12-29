//! How the app itself is, and the report of it that he may give to somebody. Nothing here is sent anywhere.
use super::*;
use batriq_core::text::Find;
use batriq_runtime::Hurt;
use batriq_runtime::health::Health;

/// An error out of the app's own log: when it was last, what, and how many times.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Fault {
    pub at: i64,
    pub text: String,
    pub times: usize,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct State {
    pub health: Health,
    pub faults: Vec<Fault>,
    /// How long the window took to open, and how long the app has been open.
    pub opened: u64,
    pub up: u64,
}
/// The last errors in a log, the newest first. The same one again is one.
pub fn faults(log: &str) -> Vec<Fault> {
    let mut l: Vec<Fault> = vec![];
    for line in log.lines().rev() {
        let Some((at, rest)) = line.split_once(" ERROR ") else { continue };
        let Ok(at) = chrono::DateTime::parse_from_rfc3339(at.trim()) else { continue };
        let text = rest.split_once(": ").map_or(rest, |x| x.1).trim();
        if let Some(f) = l.iter_mut().find(|f| f.text == text) {
            f.times += 1;
        } else if l.len() < 12 {
            l.push(Fault { at: at.timestamp_millis(), text: text.into(), times: 1 });
        }
    }
    l
}
/// Without a password or a key, his places on the disk, his projects' names, or anything between quotes, which may be his words.
pub fn plain_of(s: &str, names: &[String]) -> String {
    let mut s = batriq_core::secrets::hide(s).0;
    let mut names: Vec<&String> = names.iter().filter(|n| n.chars().count() > 2).collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    for n in names {
        s = s.replace(n.as_str(), "‹project›");
    }
    let s = batriq_core::re!(r"\\\\[^\s\u{22}'،,;)]+|\b[A-Za-z]:[\\/][^\u{22}'،,;)\n]*").swap(&s, "‹path›");
    batriq_core::re!(r"«[^»\n]*»|“[^”\n]*”|\u{22}[^\u{22}\n]*\u{22}").swap(&s, "‹…›")
}
fn took(l: Lang, s: u64) -> String {
    match s {
        0..60 => l.t("less than a minute", "أقل من دقيقة").into(),
        60..3600 => {
            let n = s / 60;
            many(l, n as usize, ("minute", "minutes"), ("دقيقة", "دقيقتين", "دقائق", "دقيقة"))
        }
        _ => many(l, (s / 3600) as usize, ("hour", "hours"), ("ساعة", "ساعتين", "ساعات", "ساعة")),
    }
}
/// What he is told when something could not be read.
pub fn hurt_words(l: Lang, all: &[Hurt]) -> Option<String> {
    let rooms: Vec<&str> = all.iter().filter(|h| !h.room.is_empty()).map(|h| h.name.as_str()).collect();
    let n = rooms.len();
    if n > 0 {
        let names: Vec<String> = rooms.iter().filter(|s| !s.is_empty()).take(3).map(|s| format!("«{s}»")).collect();
        let names = names.join(l.t(", ", "، "));
        let what = many(l, n, ("project", "projects"), ("مشروع", "مشروعين", "مشاريع", "مشروعاً"));
        return Some(say!(
            l,
            "Could not read {what} {names}. Nothing of it was deleted or changed, and the rest opened as usual.",
            "ما قدرنا نقرأ {what} {names}. ما انحذف منه شيء ولا تغيّر، والباقي فتح عادي."
        ));
    }
    (!all.is_empty()).then(|| {
        l.t(
            "A part of your lists could not be read. A copy of the database as it was is in the backups folder.",
            "جزء من قوائمك ما قدرنا نقرأه. نسخة من القاعدة كما كانت محفوظة في مجلد النسخ.",
        )
        .into()
    })
}
pub fn page(s: &mut Sheet, c: &Ctx, x: &State) {
    let (l, h) = (c.l, &x.health);
    s.lead(
        l.t("Check Batriq", "فحص بطريق"),
        l.t(
            "This only looks. Nothing is changed until you press, and nothing is sent.",
            "هذا فحص فقط. ما يتغيّر شيء إلا إذا ضغطت، وما يُرسل شيء.",
        ),
    );
    let db = history::size(l, h.database);
    if h.sound {
        s.row("ok", l.t("The database is whole", "قاعدة البيانات سليمة"), db);
    } else {
        s.row(
            "bad",
            l.t("Something in the database is damaged", "في قاعدة البيانات شيء تالف"),
            l.t("Go back to a copy from “Your data”.", "ارجع لنسخة من «بياناتك»."),
        );
    }
    if let Some(w) = hurt_words(l, &c.e.hurt()) {
        s.row(
            "bad",
            w,
            l.t(
                "Go back to a copy from “Your data”, or open a newer version.",
                "ارجع لنسخة من «بياناتك»، أو افتح إصداراً أحدث.",
            ),
        );
    }
    if !h.writes {
        s.row(
            "bad",
            l.t("Batriq cannot write in the folder of its data", "بطريق ما يقدر يكتب في مجلد بياناته"),
            l.t(
                "Nothing new is saved now. Look whether the folder is read only, or another program holds it back.",
                "ما ينحفظ شيء جديد الآن. شوف هل المجلد للقراءة فقط، أو برنامج ثاني مانعه.",
            ),
        );
    }
    if h.idle > 0 {
        let n = many(l, h.idle, ("task", "tasks"), ("مهمة", "مهمتين", "مهام", "مهمة"));
        s.row(
            "you",
            say!(l, "Said to be at work with nobody at it: {n}", "مكتوب إنها شغّالة وما فيه أحد يشتغل عليها: {n}"),
            l.t(
                "Stopping puts them on hold as they are. Nothing written is lost, and you let them go on when you like.",
                "الإيقاف يحطها على الانتظار كما هي. ما يضيع شيء انكتب، وتكمّلها متى ما تبي.",
            ),
        )
        .act(act(l.t("Stop them", "أوقفها"), "stop-all"));
    }
    match c.e.copies().first() {
        Some(b) => s.row("ok", l.t("The last copy", "آخر نسخة احتياطية"), when(l, b.at)),
        None => s.row("you", l.t("No copy yet", "ما فيه نسخة احتياطية للحين"), ""),
    };
    let status = &c.k.status;
    for m in batriq_core::words::IDS {
        let one = status.at(m);
        if c.account(m) && !one.b("ready") {
            let who = c.name(m);
            s.row("you", say!(l, "{who}'s program is not ready", "برنامج {who} مو جاهز"), "")
                .act(go(l.t("Look", "شوف"), "team"));
        }
    }
    s.line();
    let (mem, cpu) = (history::size(l, h.load.memory), format!("{:.1}%", h.load.cpu));
    let (opened, up) = (format!("{:.1}", x.opened as f64 / 1000.0), took(l, x.up));
    s.row(
        "gear",
        say!(l, "Memory {mem} · processor {cpu}", "الذاكرة {mem} · المعالج {cpu}"),
        say!(l, "Opened in {opened} s. Open for {up}.", "انفتح خلال {opened} ث. شغّال من {up}."),
    );
    if h.load.tight() {
        let free = history::size(l, h.load.free);
        s.row(
            "you",
            say!(l, "The computer has only {free} of memory left", "بقي في الجهاز {free} فقط من الذاكرة"),
            l.t("Members work one at a time until there is more.", "الأعضاء يشتغلون واحداً واحداً حتى تزيد."),
        );
    }
    let none = l.t("not known", "ما ينعرف");
    let size = |n: Option<u64>| n.map_or(none.to_string(), |n| history::size(l, n));
    let share = |n: Option<f64>| n.map_or(none.to_string(), |n| format!("{n:.0}%"));
    let m = &h.machine;
    let (n, held) = m.ours.map_or((none.to_string(), none.to_string()), |(n, b)| (n.to_string(), history::size(l, b)));
    s.row(
        "gear",
        say!(l, "Programs Batriq started: {n}", "البرامج اللي شغّلها بطريق: {n}"),
        say!(
            l,
            "They hold {held} of memory. This is beside Batriq itself.",
            "ماخذة {held} من الذاكرة، غير بطريق نفسه."
        ),
    );
    let (all, free, total) = (share(m.cpu), size(Some(h.load.free)), size(Some(h.load.total)));
    let (gpu, vram, disk) = (share(m.graphics), size(m.graphics_memory), size(m.disk.map(|d| d.0)));
    s.row(
        "gear",
        say!(
            l,
            "The whole computer: processor {all}, {free} of memory free of {total}",
            "الجهاز كامل: المعالج {all}، والذاكرة الفاضية {free} من {total}"
        ),
        say!(
            l,
            "Graphics card {gpu}, {vram} of its memory taken. {disk} free on the disk of your data.",
            "كرت الشاشة {gpu}، ومأخوذ من ذاكرته {vram}. وباقي في قرص بياناتك {disk}."
        ),
    );
    if m.disk.is_some_and(|d| d.0 < 2_000_000_000) {
        s.row(
            "you",
            l.t("The disk is nearly full", "القرص قرّب يمتلي"),
            l.t("Copies and pictures may not be saved. Make some room.", "ممكن ما تنحفظ النسخ والصور. فضّ مساحة."),
        );
    }
    let left = history::size(l, h.left);
    let r = s.row(
        "file",
        if h.left == 0 {
            c.t("No leftovers", "ما فيه بقايا")
        } else {
            say!(l, "Leftovers: {left}", "بقايا: {left}")
        },
        l.t(
            "Working copies whose turn is over, unfinished files and old logs. Nothing of yours.",
            "نسخ عمل انتهى دورها، وملفات ما اكتملت، وسجلات قديمة. ما فيها شيء لك.",
        ),
    );
    if h.left > 0 {
        r.act(act(l.t("Clean them", "نظّفها"), "health-clean"));
    }
    s.line();
    s.head(l.t("The last errors", "آخر الأخطاء"));
    if x.faults.is_empty() {
        s.dim(l.t("None in the log.", "ما فيه أخطاء في السجل."));
    }
    for f in x.faults.iter().take(6) {
        let n = f.times;
        let times = if n > 1 { say!(l, " · {n} times", " · {n} مرات") } else { String::new() };
        s.row("bad", c.said(&f.text), format!("{}{times}", when(l, f.at)));
    }
    s.acts([
        act(l.t("Look again", "افحص من جديد"), "health"),
        act(l.t("See the report", "شوف التقرير"), "health-report").go(),
        act(l.t("Close", "إغلاق"), "shut"),
    ]);
}
/// What he may give to somebody who helps him.
pub fn report(c: &Ctx, x: &State) -> String {
    let h = &x.health;
    let names: Vec<String> =
        c.k.home.l("rooms").iter().flat_map(|r| [r.s("title").to_string(), c.named(r).0]).collect();
    let mb = |n: u64| n / 1_000_000;
    let mut o = vec![
        format!("Batriq {} · {}", batriq_system::update::VERSION, std::env::consts::ARCH),
        format!("build: {} · {:?}", crate::about::ABOUT.build, crate::about::ABOUT.way),
        format!("database: {}, {} MB", if h.sound { "whole" } else { "DAMAGED" }, mb(h.database)),
        format!("copies: {} · leftovers: {} MB", c.e.copies().len(), mb(h.left)),
        format!(
            "memory: {} MB, {} MB free of {} · processor {:.1}%",
            mb(h.load.memory),
            mb(h.load.free),
            mb(h.load.total),
            h.load.cpu
        ),
        format!(
            "computer: processor {}, graphics {}, graphics memory {}, disk free {}",
            h.machine.cpu.map_or("unknown".into(), |x| format!("{x:.0}%")),
            h.machine.graphics.map_or("unknown".into(), |x| format!("{x:.0}%")),
            h.machine.graphics_memory.map_or("unknown".into(), |x| format!("{} MB", mb(x))),
            h.machine.disk.map_or("unknown".into(), |x| format!("{} MB", mb(x.0)))
        ),
        format!(
            "programs started: {} · data folder writes: {} · idle tasks: {}",
            h.machine.ours.map_or("unknown".into(), |x| format!("{}, {} MB", x.0, mb(x.1))),
            h.writes,
            h.idle
        ),
        format!("opened in {} ms · open for {} s · battery: {}", x.opened, x.up, h.battery),
        format!("projects: {} · local mode: {}", c.k.home.l("rooms").len(), c.k.home.b("local")),
    ];
    for m in batriq_core::words::IDS {
        let way = if c.account(m) { "program" } else { "website" };
        o.push(format!("{m}: {way}, ready: {}", c.k.status.at(m).b("ready")));
    }
    o.push(format!("errors: {}", x.faults.len()));
    for f in &x.faults {
        let at =
            chrono::DateTime::from_timestamp_millis(f.at).map_or(String::new(), |t| t.format("%F %H:%M").to_string());
        o.push(format!("  {at} x{} {}", f.times, plain_of(&f.text, &names)));
    }
    o.join("\n")
}
pub fn report_page(s: &mut Sheet, c: &Ctx, text: &str) {
    let l = c.l;
    s.lead(
        l.t("The report", "تقرير الحالة"),
        l.t(
            "Without your projects' names, your folders or your words. Read it before you give it to anyone.",
            "بدون أسماء مشاريعك ومجلداتك وكلامك. اقرأه قبل ما تعطيه أحد.",
        ),
    );
    crate::md::code_block(s, "", text, c.dark);
    s.acts([
        act(l.t("Copy it", "انسخه"), cmd(&["copy", text])).go(),
        act(l.t("Save it as a file", "احفظه ملفاً"), "report-save"),
        act(l.t("Close", "إغلاق"), "shut"),
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_same_error_is_said_once_and_nothing_of_his_is_in_it() {
        let log = "2026-12-25T01:00:00.000000Z ERROR batriq_runtime: no answer\n\
            2026-12-25T01:01:00.000000Z  INFO batriq_runtime: fine\n\
            2026-12-25T01:02:00.000000Z ERROR batriq_runtime: no answer\n\
            2026-12-25T01:03:00.000000Z ERROR batriq_engine: C:\\Users\\someone\\secret plan\\a.txt: held\n";
        let l = faults(log);
        assert_eq!(l.len(), 2);
        assert!(l[1].times == 2 && l[1].text == "no answer" && l[1].at > 0, "{l:?}");
        let s = plain_of(&format!("{} in مقهى النخلة, “my words”", l[0].text), &["مقهى النخلة".into()]);
        let key = ["sk", "live", "9pQ2wXz7Lm4RtV8bN1cK"].join("_");
        assert!(!plain_of(&format!("the service refused {key} at once"), &[]).contains(&key));
        for bad in ["someone", "secret plan", "النخلة", "my words"] {
            assert!(!s.contains(bad), "{s}");
        }
    }
}
