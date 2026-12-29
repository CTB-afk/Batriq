//! The members' programs are started, heard, stopped and measured as they should be, with a stand-in for each.
use batriq_core::live::Follow;
use batriq_core::model::Who;
use batriq_system::programs::{Ask, Trouble, ask, check, draw};
use batriq_system::usage;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

fn stand_in() {
    static ONE: Once = Once::new();
    ONE.call_once(|| {
        // where cargo keeps the tests differs between its versions, so it is looked for upwards
        let me = std::env::current_exe().unwrap();
        let at = me
            .ancestors()
            .map(|d| d.join("examples/fake_member.exe"))
            .find(|f| f.exists())
            .expect("built by cargo test");
        // SAFETY: set once, before any test starts a program.
        unsafe {
            std::env::set_var("BATRIQ_FAKE", at);
            std::env::set_var("OPENAI_API_KEY", "never passed on");
        }
    });
}
fn plain<'a>(prompt: &'a str, cwd: &'a Path) -> Ask<'a> {
    Ask {
        prompt,
        cwd,
        images: &[],
        stop: CancellationToken::new(),
        full: false,
        web: false,
        effort: None,
        model: None,
        lines: None,
        limit: None,
    }
}
struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Dir {
        stand_in();
        let d = std::env::temp_dir().join(format!("batriq-programs-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
#[tokio::test]
async fn each_member_is_signed_in_and_tells_what_is_left() {
    stand_in();
    for m in Who::MEMBERS {
        let s = check(m).await;
        assert!(s.ready && s.installed, "{m:?} {s:?}");
        let u = usage::read(m).await.unwrap();
        assert_eq!(u.windows.len(), 2, "{m:?} {u:?}");
        assert_eq!(u.windows[0].name, "5 ساعات");
        assert_eq!(u.windows[0].left, Some([75.0, 62.0, 12.0][Who::MEMBERS.iter().position(|x| *x == m).unwrap()]));
        assert!(!u.models.is_empty(), "{m:?}");
    }
}
#[tokio::test]
async fn a_turn_is_read_only_unless_the_owner_opened_it() {
    let d = Dir::new("args");
    let args = |m: Who, full: bool, web: bool| {
        let d = d.0.clone();
        async move {
            ask(m, Ask { full, web, effort: Some("high"), model: Some("mx"), ..plain("ARGS", &d) })
                .await
                .unwrap()
                .text
                .split('\u{1f}')
                .map(str::to_string)
                .collect::<Vec<_>>()
        }
    };
    let pair = |l: &[String], a: &str, b: &str| l.windows(2).any(|w| w[0] == a && w[1] == b);
    let c = args(Who::Claude, false, false).await;
    assert!(
        pair(&c, "--tools", "")
            && pair(&c, "--permission-mode", "dontAsk")
            && pair(&c, "--setting-sources", "")
            && pair(&c, "--effort", "high"),
        "{c:?}"
    );
    assert!(pair(&args(Who::Claude, false, true).await, "--tools", "WebSearch,WebFetch"));
    assert!(pair(&args(Who::Claude, true, false).await, "--permission-mode", "bypassPermissions"));
    let x = args(Who::Chatgpt, false, false).await;
    assert!(
        pair(&x, "--sandbox", "read-only") && x.contains(&"--ignore-user-config".to_string()) && pair(&x, "-m", "mx"),
        "{x:?}"
    );
    assert!(pair(&args(Who::Chatgpt, true, false).await, "--sandbox", "danger-full-access"));
    assert!(args(Who::Chatgpt, false, true).await.contains(&"features.shell_tool=false".to_string()));
    let g = args(Who::Gemini, false, true).await;
    assert!(
        pair(&g, "--mode", "plan") && g.contains(&"--sandbox".to_string()) && pair(&g, "--model", "mx-high"),
        "{g:?}"
    );
    assert!(args(Who::Gemini, true, false).await.contains(&"--dangerously-skip-permissions".to_string()));
}
#[tokio::test]
async fn replies_come_with_what_they_cost_and_what_was_seen() {
    let d = Dir::new("reply");
    let mut f = Follow::new(Who::Claude);
    let mut hear = |l: &str| f.line(l);
    let r = ask(Who::Claude, Ask { lines: Some(&mut hear), ..plain("مرحبا", &d.0) }).await.unwrap();
    assert_eq!(r.text, "رد claude: 5 حرفاً");
    let s = r.spent.unwrap();
    assert_eq!((s.read, s.again, s.wrote, s.models), (Some(12.0), Some(7.0), Some(3.0), vec!["m1".to_string()]));
    assert_eq!(r.windows.len(), 1);
    assert_eq!(f.sum().steps[0].name, "a.js");
    assert_eq!(f.view().text, "نكتب");
    // longer than Windows takes in one line
    let long = "كلمة ".repeat(9000);
    let g = ask(Who::Gemini, plain(&long, &d.0)).await.unwrap();
    assert_eq!(g.text, format!("رد gemini: {} حرفاً", long.chars().count()));
    assert_eq!(ask(Who::Chatgpt, plain("x", &d.0)).await.unwrap().spent.unwrap().read, Some(11.0));
    let paint = |m, what| async move { draw(m, what, None, &[], CancellationToken::new(), None).await };
    for m in [Who::Gemini, Who::Chatgpt] {
        assert!(paint(m, "قطة").await.unwrap().starts_with(b"\x89PNG"), "{m:?}");
        // only his pictures are used up, and he said until when
        let e = paint(m, "DRY").await.unwrap_err();
        assert!(e.kind == Trouble::Paint && e.again.is_some(), "{m:?} {e}");
        // words where a picture was asked for are no picture, and what he said is told
        let e = paint(m, "WORDS").await.unwrap_err();
        assert!(e.kind == Trouble::Other && e.text.contains("لم يُنشئ صورة. قال: «وصفتها"), "{m:?} {e}");
    }
}
#[tokio::test]
async fn what_went_wrong_is_said_plainly() {
    let d = Dir::new("wrong");
    for m in [Who::Claude, Who::Chatgpt, Who::Gemini] {
        let e = ask(m, plain("LIMIT", &d.0)).await.unwrap_err();
        assert_eq!(e.kind, Trouble::Limit, "{m:?} {e}");
        assert!(!e.text.contains('@'));
        assert_eq!(ask(m, plain("LOGIN", &d.0)).await.unwrap_err().kind, Trouble::Login, "{m:?}");
    }
}
#[tokio::test]
async fn stopping_ends_the_program_and_everything_it_started() {
    let d = Dir::new("stop");
    let stop = CancellationToken::new();
    let s = stop.clone();
    let file = d.0.join("child.txt");
    let f = file.clone();
    tokio::spawn(async move {
        while std::fs::read_to_string(&f).map_or(true, |t| t.is_empty()) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        s.cancel();
    });
    let began = Instant::now();
    let e = ask(Who::Claude, Ask { stop, ..plain("SLOW", &d.0) }).await.unwrap_err();
    assert_eq!(e.kind, Trouble::Stopped);
    assert!(began.elapsed() < Duration::from_secs(8));
    let id = std::fs::read_to_string(file).unwrap();
    let there = std::process::Command::new("tasklist").args(["/fi", &format!("PID eq {id}"), "/nh"]).output().unwrap();
    assert!(!String::from_utf8_lossy(&there.stdout).contains("fake_member"), "its child is gone too");
    let slow = ask(Who::Claude, Ask { limit: Some(Duration::from_millis(300)), ..plain("SLOW CHILD", &d.0) })
        .await
        .unwrap_err();
    assert_eq!(slow.kind, Trouble::Slow);
}
