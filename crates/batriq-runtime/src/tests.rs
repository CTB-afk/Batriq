//! What stops a message on its way to a website, and who goes on then. Nothing real is opened, except an empty browser that can reach nothing.
#[path = "../tests/common/mod.rs"]
mod common;
use crate::bridge::{Step, Why};
use crate::{Engine, Road, Setup, lock};
use batriq_core::model::Who;
use batriq_engine::{Mode, NewRoom, NewTask};
use batriq_system::browser::Installed;
use common::{World, away, dir};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const ALL: [Who; 3] = Who::MEMBERS;
fn start(d: &Path, f: impl FnOnce(&mut Setup)) -> Engine {
    let mut s = Setup { clocks: false, browsers: vec![], ..Setup::new(d.join("data"), Arc::new(World::default())) };
    f(&mut s);
    let (e, _) = Engine::start(s).unwrap();
    e.act(|r| ALL.into_iter().for_each(|m| r.set_mode(m, Mode::Browser, true).unwrap()));
    e
}
fn signed(d: &Path, l: &[Who]) {
    let all: serde_json::Map<_, _> = l.iter().map(|m| (m.id().to_string(), 1.into())).collect();
    std::fs::create_dir_all(d.join("data/sites")).unwrap();
    std::fs::write(d.join("data/sites/state.json"), serde_json::json!({ "signed": all }).to_string()).unwrap();
}
fn room(e: &Engine, team: &[Who]) -> String {
    e.act(|r| r.create(NewRoom { title: "م".into(), team: team.to_vec(), ..Default::default() })).unwrap()
}
fn task(e: &Engine, id: &str) {
    e.act(|r| r.add_task(id, NewTask { text: "صفحة لمقهى".into(), solo: true, ..Default::default() })).unwrap();
}
fn waiting(e: &Engine, id: &str) -> Vec<(String, Who)> {
    e.see(|r| r.get(id).unwrap().waiting.iter().map(|q| (q.id.clone(), q.member.unwrap())).collect())
}
fn stop(e: &Engine, id: &str, w: Why) {
    assert!(!e.reported(id, Step::Stopped, Some((w, String::new())), None));
}
/// Its time to be tried again has come.
fn later_is_now(e: &Engine, id: &str) {
    let mut b = lock(&e.0.bridge);
    b.make_due(id);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_lost_message_goes_once_more_and_then_he_is_told() {
    let d = dir("lost");
    signed(&d, &[Who::Chatgpt]);
    let e = start(&d, |_| {});
    let id = room(&e, &ALL);
    e.act(|r| r.send(&id, "سؤال", &[Who::Chatgpt, Who::Gemini], None)).unwrap();
    // the extension is not given what the app carries itself
    assert_eq!(e.letters(|m| !e.carries(m)).iter().map(|l| l.member).collect::<Vec<_>>(), [Who::Gemini]);
    let l = e.letters(|m| e.carries(m));
    assert_eq!(l[0].member, Who::Chatgpt);
    stop(&e, &l[0].id, Why::Silent);
    assert_eq!(e.letters(|m| e.carries(m))[0].id, l[0].id, "once more, before anybody is told");
    stop(&e, &l[0].id, Why::Silent);
    assert!(e.letters(|m| e.carries(m)).is_empty());
    assert!(e.links().jobs[&l[0].id].why.contains("8 دقائق"));
    e.close().await;
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_teammate_goes_on_for_who_is_signed_out_and_the_last_one_is_tried_later() {
    let d = dir("hand-over");
    let e = start(&d, |_| {});
    let id = room(&e, &[Who::Chatgpt, Who::Gemini]);
    task(&e, &id);
    let l = e.letters(|_| true);
    assert_eq!(l.len(), 1);
    let (first, other) = (l[0].member, if l[0].member == Who::Gemini { Who::Chatgpt } else { Who::Gemini });
    stop(&e, &l[0].id, Why::Login);
    assert!(e.see(|r| !r.free(first) && r.free(other)), "he rests until the owner signs in");
    let w = waiting(&e, &id);
    assert!(w.iter().all(|w| w.1 == other), "{w:?}");
    // nobody else is left: it is asked again later, by itself
    let l = e.letters(|_| true);
    assert_eq!(l[0].member, other);
    stop(&e, &l[0].id, Why::Limit);
    assert_eq!(waiting(&e, &id)[0].0, l[0].id);
    assert!(e.letters(|_| true).is_empty());
    later_is_now(&e, &l[0].id);
    assert_eq!(e.letters(|_| true)[0].id, l[0].id);
    // he signed in again
    e.site_back(first);
    assert!(e.see(|r| r.free(first)));
    e.close().await;
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn without_internet_nobody_is_signed_out_and_nothing_is_handed_over() {
    let found = batriq_system::browser::installed();
    if found.is_empty() {
        return eprintln!("needs a browser");
    }
    let d = dir("offline");
    signed(&d, &[Who::Chatgpt, Who::Claude]);
    let e = start(&d, |s| {
        s.browser = vec!["--host-resolver-rules=MAP * ~NOTFOUND".into()];
        s.browsers = found;
    });
    let id = room(&e, &[Who::Chatgpt, Who::Claude]);
    task(&e, &id);
    let (q, m) = waiting(&e, &id)[0].clone();
    let other = if m == Who::Claude { Who::Chatgpt } else { Who::Claude };
    e.sites_tick();
    e.verify(other).await;
    for _ in 0..400 {
        if e.links().jobs.get(&q).is_some_and(|j| j.step == Step::Stopped) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let l = e.links();
    assert!(l.jobs[&q].why.contains("إنترنت"), "{l:?}");
    assert!(!l.here, "what the app carries does not look like the extension");
    assert_eq!(waiting(&e, &id)[0], (q.clone(), m));
    let p = e.places();
    assert!(p.sites[&m].signed && p.sites[&other].signed);
    assert!(p.sites[&other].trouble.contains("إنترنت"), "{p:?}");
    later_is_now(&e, &q);
    assert_eq!(e.letters(|_| true)[0].id, q);
    e.close().await;
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn each_browser_has_its_own_folder_and_a_failed_change_keeps_the_sign_in_he_had() {
    let d = dir("browsers");
    signed(&d, &[Who::Chatgpt]);
    // a program that ends at once, in the place of a browser
    let exe = Path::new(&std::env::var("SystemRoot").unwrap()).join("System32/where.exe");
    let l = vec![
        Installed { id: "edge", name: "Edge", path: exe.clone() },
        Installed { id: "brave", name: "Brave", path: exe },
    ];
    let (one, two) = (l.clone(), l);
    let e = start(&d, move |s| s.browsers = one);
    assert_eq!(e.places().pick, Some("edge"));
    assert!(e.choose_browser("chrome").unwrap_err().text.contains("غير موجود"));
    e.choose_browser("brave").unwrap();
    assert_eq!(e.places().pick, Some("brave"));
    assert_eq!(e.places().sites[&Who::Chatgpt].browser, "edge", "chosen later, so it stays where it was made");
    e.sign_in(Who::Chatgpt).await.unwrap();
    for _ in 0..300 {
        let s = &e.places().sites[&Who::Chatgpt];
        if !s.window && !s.checking && !s.trouble.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let s = e.places().sites[&Who::Chatgpt].clone();
    assert!(s.signed && s.browser == "edge" && s.trouble.contains("السابق"), "{s:?}");
    assert!(d.join("data/sites/chatgpt-brave").exists());
    e.close().await;
    let e = start(&d, move |s| s.browsers = two);
    assert_eq!((e.places().pick, e.places().sites[&Who::Chatgpt].browser.as_str()), (Some("brave"), "edge"));
    e.close().await;
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn his_own_browser_is_the_first_way() {
    let d = dir("ways");
    let e = start(&d, |_| {});
    assert_eq!(e.places().road, Road::Mine);
    e.close().await;
    signed(&d, &[Who::Chatgpt]);
    let e = start(&d, |_| {});
    assert_eq!(e.places().road, Road::App);
    assert!(e.carries(Who::Chatgpt));
    e.set_road(Road::Mine);
    assert!(!e.carries(Who::Chatgpt) && e.places().sites[&Who::Chatgpt].signed);
    assert!(e.ask_site(Who::Chatgpt).unwrap_err().text.contains("غير متصل"));
    e.heard_extension(false);
    e.ask_site(Who::Chatgpt).unwrap();
    assert_eq!(e.links().asking, [Who::Chatgpt]);
    assert_eq!(e.next_letters(Duration::from_millis(10)).await.1, [Who::Chatgpt]);
    assert!(e.next_letters(Duration::from_millis(10)).await.1.is_empty(), "asked once");
    e.probed(Who::Claude, true, Why::Page);
    assert!(!e.links().proof.contains_key(&Who::Claude), "nobody asked");
    let id = room(&e, &[Who::Chatgpt]);
    task(&e, &id);
    assert_eq!(e.next_letters(Duration::from_millis(10)).await.0[0].member, Who::Chatgpt);
    e.close().await;
    away(&d);
}
/// His records locked on the disk, and opened again on a computer that does not know them: only with what he wrote down.
#[tokio::test(flavor = "multi_thread")]
async fn locked_records_open_with_the_code_he_wrote_down_and_with_nothing_else() {
    use crate::sealed::{FILE, accept};
    let d = dir("sealed");
    let e = start(&d, |_| {});
    let id = room(&e, &ALL);
    e.copy_now().await.unwrap();
    assert!(!e.sealed() && e.seal_code().is_none() && e.plain_copies().is_empty());
    e.seal(true).await.unwrap();
    let code = e.seal_code().unwrap();
    assert!(e.sealed() && !e.plain_copies().is_empty() && e.plain_copies().len() < e.copies().len());
    assert!(e.drop_plain_copies().unwrap() >= 1 && e.plain_copies().is_empty());
    let copy = e.copies().remove(0).file;
    assert_eq!(e.try_copy(&copy).await.unwrap().rooms, 1);
    e.go_back_to(&copy).await.unwrap();
    assert!(e.sealed() && e.see(|r| r.get(&id).is_some()));
    assert!(e.close().await);
    drop(e);
    // the code itself is written nowhere to be read
    let data = d.join("data");
    let raw = std::fs::read(data.join(FILE)).unwrap();
    assert!(!String::from_utf8_lossy(&raw).contains(&code.replace('-', "")));
    // Windows here knows it
    let e = start(&d, |_| {});
    assert!(e.see(|r| r.get(&id).is_some()) && e.close().await);
    drop(e);
    // and now it does not
    std::fs::remove_file(data.join(FILE)).unwrap();
    let again = || Engine::start(Setup { clocks: false, ..Setup::new(data.clone(), Arc::new(World::default())) });
    assert!(matches!(again(), Err(batriq_storage::StoreError::Locked)));
    assert!(accept(&data, "1234").is_err());
    let other = batriq_storage::seal::Key::fresh().code();
    assert!(accept(&data, &other).is_err() && !data.join(FILE).exists());
    accept(&data, &code).unwrap();
    let (e, _) = again().unwrap();
    assert!(e.see(|r| r.get(&id).is_some()) && e.seal_code() == Some(code));
    e.seal(false).await.unwrap();
    assert!(!e.sealed() && data.join(FILE).exists(), "an older copy may still need it");
    assert!(e.close().await);
    away(&d);
}
