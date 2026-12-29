//! Messages to websites: who carries them, what happens when one is lost, and the whole way through a hidden browser to made-up websites.
mod common;
use batriq_bridge::{EXTENSION, read_frame, write_frame};
use batriq_core::model::{TaskState, Who};
use batriq_engine::{Mode, NewRoom, NewTask};
use batriq_runtime::{Engine, Road, Setup, extension_version};
use common::{World, away, dir, engine};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::windows::named_pipe::ClientOptions;

const ALL: [Who; 3] = Who::MEMBERS;
async fn until<T>(what: &str, secs: u64, mut f: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(Instant::now() < end, "never: {what}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
/// Everybody works on his website.
fn on_sites(e: &Engine) {
    e.act(|r| ALL.into_iter().for_each(|m| r.set_mode(m, Mode::Browser, true).unwrap()));
}
fn room(e: &Engine, team: &[Who]) -> String {
    e.act(|r| r.create(NewRoom { title: "تجربة".into(), team: team.to_vec(), ..Default::default() })).unwrap()
}
/// Speaks to the app the way the extension does.
struct Ext(tokio::net::windows::named_pipe::NamedPipeClient, u64);
impl Ext {
    fn open(pipe: &str) -> Ext {
        Ext(ClientOptions::new().open(pipe).unwrap(), 0)
    }
    async fn ask(&mut self, kind: &str, mut v: Value) -> Value {
        self.1 += 1;
        (v["v"], v["id"], v["kind"]) = (1.into(), self.1.into(), kind.into());
        write_frame(&mut self.0, v.to_string().as_bytes()).await.unwrap();
        let mut whole = String::new();
        loop {
            let m = read_frame(&mut self.0).await.unwrap().unwrap();
            assert!(m.len() < 1 << 20, "a browser takes no more");
            let a: Value = serde_json::from_slice(&m).unwrap();
            assert_eq!(a["id"], self.1);
            let Some(p) = a["part"].as_str() else { return a };
            whole += p;
            if a["at"].as_u64().unwrap() + 1 == a["of"].as_u64().unwrap() {
                return serde_json::from_str(&whole).unwrap();
            }
        }
    }
    async fn next(&mut self) -> Value {
        self.ask("next", json!({ "version": extension_version() })).await["jobs"].clone()
    }
    async fn state(&mut self, of: &Value, more: Value) -> bool {
        let mut v = more;
        v["of"] = of.clone();
        self.ask("state", v).await["go"] == true
    }
}
#[tokio::test(flavor = "multi_thread")]
async fn the_extension_is_told_what_waits_and_brings_it_back() {
    let (d, pipe) = (dir("link"), format!(r"\\.\pipe\batriq-test-{}", uuid::Uuid::new_v4()));
    let e = engine(&d, Arc::new(World::default()), &[]).await;
    on_sites(&e);
    e.listen(pipe.clone(), None).unwrap();
    assert!(e.listen(pipe.clone(), None).is_err(), "nobody else can take its place");
    let id = room(&e, &ALL);
    let long = "سطر طويل \"مقتبس\" ".repeat(400);
    e.act(|r| r.send(&id, &long, &[Who::Chatgpt, Who::Gemini], None)).unwrap();
    assert!(!e.links().here);
    let mut x = Ext::open(&pipe);
    assert_eq!(x.ask("hello", json!({ "version": extension_version() })).await["wants"], extension_version());
    let jobs = x.next().await;
    assert_eq!(jobs.as_array().unwrap().len(), 2, "one message for each website: {jobs:.300}");
    let (of, prompt) = (&jobs[0]["id"], jobs[0]["text"].as_str().unwrap());
    assert!(prompt.contains("سطر طويل \"مقتبس\"") && prompt.len() > 5000, "his words are in it");
    assert!(e.links().here && e.links().jobs.len() == 2);
    // the conversation is remembered, but only when it is one of that website
    let m = Who::Chatgpt;
    assert_eq!(jobs[0]["member"], m.id());
    assert!(x.state(of, json!({ "state": "writing", "thread": "https://evil.example/c/1" })).await);
    assert!(e.see(|r| r.get(&id).unwrap().threads.is_empty()));
    assert!(x.state(of, json!({ "state": "writing", "thread": "https://chatgpt.com/c/abc-1" })).await);
    assert_eq!(e.see(|r| r.get(&id).unwrap().threads[m.id()].clone()), "https://chatgpt.com/c/abc-1");
    assert_eq!(x.ask("reply", json!({ "of": of, "text": "هلا" })).await["error"], Value::Null);
    until("his answer in the room", 5, || {
        e.see(|r| r.get(&id).unwrap().messages.iter().any(|x| x.text == "هلا").then_some(()))
    })
    .await;
    // stopped: he is told why, and it goes on when he says so
    let id2 = jobs[1]["id"].as_str().unwrap().to_string();
    assert!(!x.state(&jobs[1]["id"], json!({ "state": "stopped", "why": "draft" })).await);
    assert!(e.links().jobs[&id2].why.contains("خانة الموقع"));
    e.go_on(&id2);
    assert_eq!(x.next().await[0]["id"], id2.as_str());
    // an older extension gets nothing but the news, and an unknown question an error
    assert!(x.ask("dance", json!({})).await["error"].is_string());
    assert_eq!(x.ask("hello", json!({ "version": "1.0.0" })).await["wants"], extension_version());
    assert!(e.links().old);
    // is he signed in there?
    x.ask("hello", json!({ "version": extension_version() })).await;
    e.ask_site(Who::Claude).unwrap();
    let r = x.ask("next", json!({ "version": extension_version() })).await;
    assert_eq!(r["probes"], json!(["claude"]));
    x.ask("probed", json!({ "member": "claude", "ok": false, "why": "login" })).await;
    assert!(e.links().proof[&Who::Claude].why.contains("مسجّل"));
    // an answer that is not needed any more is let go, and so is a repeated one
    assert!(!x.state(&json!("nothing"), json!({ "state": "writing" })).await);
    assert_eq!(x.ask("reply", json!({ "of": of, "text": "مرة ثانية" })).await["error"], Value::Null);
    assert!(e.see(|r| !r.get(&id).unwrap().messages.iter().any(|x| x.text == "مرة ثانية")));
    drop(x);
    until("the extension has gone", 5, || (!e.links().here).then_some(())).await;
    assert!(e.close().await);
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn the_small_program_passes_messages_on_for_our_extension_only() {
    let host = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/BatriqLink.exe");
    if !host.exists() {
        return eprintln!("build it first: cargo build -p batriq-bridge");
    }
    let (d, pipe) = (dir("host"), format!(r"\\.\pipe\batriq-test-{}", uuid::Uuid::new_v4()));
    let e = engine(&d, Arc::new(World::default()), &[]).await;
    let run = |origin: &str| {
        let mut c = tokio::process::Command::new(&host);
        c.arg(origin)
            .env("BATRIQ_PIPE", &pipe)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        c.spawn().unwrap()
    };
    assert_eq!(run(EXTENSION).wait().await.unwrap().code(), Some(3), "the app is closed");
    e.listen(pipe.clone(), Some(host.clone())).unwrap();
    assert_eq!(run("chrome-extension://somebody-else/").wait().await.unwrap().code(), Some(2));
    let mut c = run(EXTENSION);
    let (mut to, mut from) = (c.stdin.take().unwrap(), c.stdout.take().unwrap());
    write_frame(
        &mut to,
        json!({ "v": 1, "id": 1, "kind": "hello", "version": extension_version() }).to_string().as_bytes(),
    )
    .await
    .unwrap();
    let a: Value = serde_json::from_slice(&read_frame(&mut from).await.unwrap().unwrap()).unwrap();
    assert_eq!((&a["id"], &a["wants"]), (&json!(1), &json!(extension_version())));
    // this test is another program than the one that may speak
    let mut x = ClientOptions::new().open(&pipe).unwrap();
    let _ = write_frame(&mut x, br#"{"v":1,"id":1,"kind":"hello"}"#).await;
    assert!(!matches!(read_frame(&mut x).await, Ok(Some(_))));
    drop(to);
    assert!(tokio::time::timeout(Duration::from_secs(5), c.wait()).await.is_ok());
    e.close().await;
    away(&d);
}
/// The invented websites, and the switches that lead a browser to them and nowhere else.
struct Fake(Child, Vec<String>, Arc<std::sync::Mutex<Vec<Value>>>, Value);
impl Fake {
    fn open(more: &[&str]) -> Option<Fake> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        if !root.join("scripts/pretend/site-page.mjs").exists() || batriq_system::browser::installed().is_empty() {
            return None;
        }
        let mut c = Command::new("node");
        c.arg("scripts/pretend/fake-sites.mjs")
            .args(more)
            .current_dir(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut c = c.spawn().ok()?;
        let mut l = BufReader::new(c.stdout.take()?)
            .lines()
            .map_while(Result::ok)
            .map(|l| serde_json::from_str::<Value>(&l).unwrap());
        let port = l.next()?["port"].clone();
        let seen = Arc::new(std::sync::Mutex::new(vec![]));
        let s = seen.clone();
        std::thread::spawn(move || l.for_each(|x| s.lock().unwrap().push(x)));
        let maps = ["chatgpt.com", "gemini.google.com", "claude.ai", "challenges.cloudflare.com", "lh3.google.com"]
            .map(|h| format!("MAP {h} 127.0.0.1:{port}, "));
        let rules = format!("--host-resolver-rules={}MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", maps.concat());
        Some(Fake(c, vec!["--ignore-certificate-errors".into(), rules], seen, port))
    }
}
impl Drop for Fake {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
#[tokio::test(flavor = "multi_thread")]
async fn three_websites_in_the_apps_own_browsers_finish_a_project() {
    let Some(fake) = Fake::open(&[]) else { return eprintln!("needs a browser, node and the first version") };
    let d = dir("own-browsers");
    let mut s = Setup::new(d.join("data"), Arc::new(World::default()));
    s.browser = fake.1.clone();
    s.pace = Duration::from_millis(250);
    s.can.try_pages = false;
    let (e, _) = Engine::start(s).unwrap();
    on_sites(&e);
    e.set_road(Road::App);
    futures_util::future::join_all(ALL.map(|m| e.verify(m))).await;
    let p = e.places();
    assert!(p.sites.values().all(|s| s.signed), "{p:?}");
    let id = room(&e, &ALL);
    e.act(|r| {
        r.add_task(
            &id,
            NewTask {
                text: "صفحة لمقهى النخلة فيها صورة وقائمة".into(),
                solo: true,
                contest: true,
                ..Default::default()
            },
        )
    })
    .unwrap();
    let show = || {
        e.see(|r| {
            let t = &r.get(&id).unwrap().tasks[0];
            let goals: Vec<_> =
                t.goals.iter().map(|g| format!("{} {:?} {:?}", g.path(), g.status, g.problems)).collect();
            format!("{:?} {} {goals:#?}", t.status, t.why)
        })
    };
    let end = until_or(240, show, || {
        if let Some(j) = e.links().jobs.values().find(|j| !j.why.is_empty()) {
            panic!("{} {}\n{}", j.member.id(), j.why, show());
        }
        e.see(|r| {
            Some(r.get(&id)?.tasks[0].clone())
                .filter(|t| matches!(t.status, TaskState::Done | TaskState::Attention | TaskState::Paused))
        })
    })
    .await;
    assert_eq!(end.status, TaskState::Done, "{}", show());
    let seen = fake.2.lock().unwrap().clone();
    assert!(ALL.iter().all(|m| seen.iter().any(|x| x["who"] == m.id())), "everybody was asked");
    assert!(seen.iter().any(|x| x["size"].as_u64() > Some(4000)), "a long message went as a file");
    assert!(end.goals.iter().any(|g| g.path().ends_with(".png")), "a picture on another address is taken too");
    assert_eq!(e.see(|r| r.get(&id).unwrap().threads["chatgpt"].clone()), "https://chatgpt.com/c/abc-123");
    assert!(e.close().await);
    drop(fake);
    away(&d);
}
async fn until_or<T>(secs: u64, why: impl Fn() -> String, mut f: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(Instant::now() < end, "never: {}", why());
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_real_extension_finishes_a_project_and_a_robot_check_stops_it() {
    let Some(mut fake) = Fake::open(&[]) else { return eprintln!("needs a browser, node and the first version") };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !root.join("extension/dist/worker.js").exists() || !root.join("target/debug/BatriqLink.exe").exists() {
        return eprintln!("build the extension and batriq-bridge first");
    }
    let (d, pipe) = (dir("extension"), format!(r"\\.\pipe\batriq-test-{}", uuid::Uuid::new_v4()));
    let mut s = Setup::new(d.join("data"), Arc::new(World::default()));
    s.can.try_pages = false;
    let (e, _) = Engine::start(s).unwrap();
    on_sites(&e);
    e.listen(pipe.clone(), Some(root.join("target/debug/BatriqLink.exe"))).unwrap();
    let mut c = Command::new("node");
    c.arg("scripts/pretend/fake-browser.mjs")
        .arg(fake.3.to_string())
        .arg(&pipe)
        .current_dir(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let mut browser = c.spawn().unwrap();
    let mut said = String::new();
    BufReader::new(browser.stdout.take().unwrap()).read_line(&mut said).unwrap();
    if said.trim() == "none" {
        let _ = browser.wait();
        return eprintln!("needs Brave or Chrome");
    }
    assert_eq!(said.trim(), "ready");
    until("the extension speaks", 40, || e.links().here.then_some(())).await;
    // it looks whether he is signed in, and sends nothing
    ALL.into_iter().for_each(|m| e.ask_site(m).unwrap());
    let proof = until("all three looked at", 40, || Some(e.links().proof).filter(|p| p.len() == 3)).await;
    assert!(proof.values().all(|p| p.ok) && fake.2.lock().unwrap().is_empty(), "{proof:?}");
    let id = room(&e, &ALL);
    let add =
        |t: &str| e.act(|r| r.add_task(&id, NewTask { text: t.into(), solo: true, ..Default::default() })).unwrap();
    add("صفحة لمقهى النخلة فيها صورة وقائمة");
    let show = || format!("{:?} {:?}", e.see(|r| r.get(&id).unwrap().tasks[0].status), e_jobs(&e.links()));
    let end = until_or(
        240,
        || "the end".into(),
        || {
            if let Some(j) = e.links().jobs.values().find(|j| !j.why.is_empty()) {
                panic!("{} {}", j.member.id(), j.why);
            }
            e.see(|r| {
                Some(r.get(&id)?.tasks[0].clone())
                    .filter(|t| matches!(t.status, TaskState::Done | TaskState::Attention | TaskState::Paused))
            })
        },
    )
    .await;
    assert_eq!(end.status, TaskState::Done, "{}", show());
    assert!(end.goals.iter().any(|g| g.path().ends_with(".png")));
    assert!(
        fake.2.lock().unwrap().iter().any(|x| x["text"].as_str().unwrap().contains("لم يقبله التطبيق")),
        "a wrong reply was asked for again"
    );
    assert_eq!(e.see(|r| r.get(&id).unwrap().threads["chatgpt"].clone()), "https://chatgpt.com/c/abc-123");
    use std::io::Write;
    writeln!(fake.0.stdin.as_mut().unwrap(), "wall").unwrap();
    add("أضف زر حجز للصفحة");
    until("he is told of the check", 60, || {
        let robot = |w: &str| w.contains("مو روبوت");
        let rests = e.see(|r| ALL.into_iter().any(|m| !r.free(m)));
        (rests || e.links().jobs.values().any(|j| robot(&j.why))).then_some(())
    })
    .await;
    drop(browser.stdin.take());
    let _ = browser.wait();
    assert!(e.close().await);
    drop(fake);
    away(&d);
}
fn e_jobs(l: &batriq_runtime::Links) -> Vec<String> {
    l.jobs.values().map(|j| format!("{} {:?} {}", j.member.id(), j.step, j.why)).collect()
}
