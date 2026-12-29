//! A made-up server, spoken to the new way and the old way, as a program and at an address; and an add-on that wants out of its room.
use batriq_system::addon::{Shut, Step};
use batriq_system::mcp::{Mcp, NEW, Place};
use serde_json::json;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

fn notes(more: &[&str]) -> Place {
    let at = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/mcp-notes.mjs");
    Place {
        cmd: ["node", at].iter().chain(more).map(|s| s.to_string()).collect(),
        secrets: vec![("NOTES_KEY".into(), "made-up-1".into())],
        ..Default::default()
    }
}
const S: Duration = Duration::from_secs(10);

async fn works(mut m: Mcp) {
    let go = CancellationToken::new();
    let l = m.tools().await.unwrap();
    assert_eq!(l.len(), 7, "both pages of the list");
    assert!(l.iter().all(|t| t.rule.is_none()) && l[0].input.as_ref().unwrap()["required"][0] == "text");
    assert_eq!(l.iter().find(|t| t.name == "odd").unwrap().about.en, "", "its orders to a member are not passed on");
    assert!(m.call("add_note", &json!({ "text": "سطر\nوثاني" }), S, &go).await.unwrap().starts_with("note 3"));
    assert_eq!(m.call("find_notes", &json!({ "word": "ما فيه" }), S, &go).await, Err("nothing".into()));
    let e = m.call("nope", &json!({}), S, &go).await.unwrap_err();
    assert!(e.contains("Unknown tool"), "{e}");
    let e = m.call("asks", &json!({}), S, &go).await.unwrap_err();
    assert!(e.contains("غير مدعوم"), "{e}");
    // it hangs, and is let go; the next question is answered all the same
    let e = m.call("wait", &json!({}), Duration::from_millis(400), &go).await.unwrap_err();
    assert!(e.contains("ما رد"), "{e}");
    assert!(m.call("find_notes", &json!({ "word": "الخميس" }), S, &go).await.unwrap().contains("التمر"));
    let stop = CancellationToken::new();
    stop.cancel();
    assert!(m.call("wait", &json!({}), S, &stop).await.unwrap_err().contains("أوقفته"));
    m.close().await;
}
#[tokio::test]
async fn a_program_is_spoken_to_by_the_rules_it_knows() {
    let new = Mcp::open(notes(&[])).await.unwrap();
    assert_eq!((new.rules.as_str(), new.name.as_str()), (NEW, "notes"));
    let old = Mcp::open(notes(&["--old"])).await.unwrap();
    assert_eq!((old.rules.as_str(), old.name.as_str()), ("2025-06-18", "notes-old"));
    let shy = Mcp::open(notes(&["--old", "--mute-until-greeted"])).await.unwrap();
    assert_eq!(shy.rules, "2025-06-18");
    // one that begins later than the app is ready to wait for its first word
    let slow = Mcp::open(notes(&["--slow", "5000"])).await.unwrap();
    assert_eq!((slow.rules.as_str(), slow.name.as_str()), (NEW, "notes"));
    tokio::join!(works(new), works(old), works(shy), works(slow));
}
#[tokio::test]
async fn it_gets_its_own_secret_and_nothing_else_of_this_computer() {
    // SAFETY of the test: a made-up name nobody else reads
    let mut p = notes(&[]);
    p.secrets.push(("NOTES_TWO".into(), "x".into()));
    let mut m = Mcp::open(p).await.unwrap();
    assert_eq!(m.call("env", &json!({}), S, &CancellationToken::new()).await.unwrap(), "came, 9 letters; other: none");
    m.close().await;
}
#[tokio::test]
async fn an_address_works_the_same_and_says_when_it_wants_a_sign_in() {
    for old in [false, true] {
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let p = notes(&[]);
        let mut c = tokio::process::Command::new("node");
        c.arg(&p.cmd[1]).args(["--http", &port.to_string()]).env("NOTES_KEY", "made-up-1").kill_on_drop(true);
        if old {
            c.arg("--old");
        }
        let _run = c.stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut at = Place {
            url: format!("http://127.0.0.1:{port}/mcp"),
            secrets: vec![("Authorization".into(), "Bearer made-up-1".into())],
            ..Default::default()
        };
        for _ in 0..50 {
            if tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(60)).await;
        }
        let m = Mcp::open(at.clone()).await.unwrap_or_else(|e| panic!("{old} {e}"));
        assert_eq!(m.rules, if old { "2025-06-18" } else { NEW });
        works(m).await;
        at.secrets.clear();
        assert!(Mcp::open(at).await.err().unwrap().contains("تسجيل دخول"));
    }
}
async fn at_door(args: &[&str]) -> (tokio::process::Child, String) {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut c = tokio::process::Command::new("node");
    c.arg(&notes(&[]).cmd[1]).args(args).arg(port.to_string()).env("NOTES_KEY", "made-up-1").kill_on_drop(true);
    let run = c.stdout(std::process::Stdio::null()).spawn().unwrap();
    for _ in 0..80 {
        if tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
    (run, format!("http://127.0.0.1:{port}/mcp"))
}
#[tokio::test]
async fn one_that_knows_only_the_oldest_way_is_spoken_to_through_its_stream() {
    let (_run, url) = at_door(&["--old", "--sse"]).await;
    let secrets = vec![("Authorization".into(), "Bearer made-up-1".into())];
    let m = Mcp::open(Place { url: url.clone(), secrets: secrets.clone(), ..Default::default() }).await.unwrap();
    assert_eq!(m.name, "notes-old");
    works(m).await;
    assert!(Mcp::open(Place { url, ..Default::default() }).await.err().unwrap().contains("تسجيل دخول"));
    // one that sends his key to somebody else is not followed
    let (_run, url) = at_door(&["--old", "--away", "--sse"]).await;
    assert!(Mcp::open(Place { url, secrets, ..Default::default() }).await.is_err());
}
#[tokio::test]
async fn he_signs_in_on_the_page_of_the_service_and_the_key_is_renewed() {
    use batriq_system::signin::{renew, sign_in};
    let (_run, url) = at_door(&["--oauth", "--http"]).await;
    let open = |secrets| Mcp::open(Place { url: url.clone(), secrets, ..Default::default() });
    assert!(open(vec![]).await.err().unwrap().contains("سجّل دخولك"));
    // what his browser does: it goes where the page sends it. Before that a stranger knocks, and gets nothing
    let browser = |u: &str| {
        let u = u.to_string();
        tokio::spawn(async move {
            let q = url::Url::parse(&u).unwrap();
            let back = q.query_pairs().find(|x| x.0 == "redirect_uri").unwrap().1.into_owned();
            let r = reqwest::get(format!("{back}?code=stolen&state=guess")).await.unwrap();
            assert_eq!(r.status().as_u16(), 404);
            assert!(reqwest::get(u).await.unwrap().text().await.unwrap().contains("ارجع إلى بطريق"));
        });
        Ok(())
    };
    let go = CancellationToken::new();
    let s = sign_in(&url, browser, &go).await.unwrap();
    assert!(s.token.len() > 20 && !format!("{s:?}").contains(&s.token) && !s.old());
    works(open(vec![s.header()]).await.unwrap()).await;
    let new = renew(&s).await.unwrap();
    assert!(new.token != s.token);
    assert!(open(vec![s.header()]).await.is_err(), "the old key is over");
    open(vec![new.header()]).await.unwrap().close().await;
    assert!(renew(&s).await.unwrap_err().contains("مرة ثانية"), "a used one is not taken twice");
    // he went away without finishing
    let stop = CancellationToken::new();
    let later = stop.clone();
    let e = sign_in(
        &url,
        move |_| {
            later.cancel();
            Ok(())
        },
        &stop,
    )
    .await
    .unwrap_err();
    assert!(e.contains("أوقفته"));
    let (_run, url) = at_door(&["--oauth", "--liar", "--http"]).await;
    assert!(sign_in(&url, |_| panic!("never shown"), &go).await.unwrap_err().contains("ما تطابق"));
}
#[tokio::test]
async fn what_is_not_there_is_said() {
    let e = |p: Place| async { Mcp::open(p).await.err().unwrap() };
    assert!(e(Place { cmd: vec!["batriq-no-such-program".into()], ..Default::default() }).await.contains("غير موجود"));
    assert!(
        e(Place { cmd: vec!["node".into(), "-e".into(), "0".into()], ..Default::default() }).await.contains("انقفل")
    );
    assert!(e(Place { url: "http://127.0.0.1:9/mcp".into(), ..Default::default() }).await.contains("نوصل"));
}

#[tokio::test]
async fn an_add_on_reaches_only_what_it_is_handed() {
    let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = server.local_addr().unwrap().port();
    let code = format!(
        r#"batriq.tool("words", async (a, host) => {{ const t = await host.read(a.file); return {{ words: t.split(/\s+/).filter(Boolean).length }}; }});
        batriq.tool("two", async (a, host) => (await Promise.all([host.read("a"), host.read("b")])).join("+"));
        batriq.tool("out", async () => {{ const l = []; for (const u of ["http://127.0.0.1:{port}/", "https://example.com/", "file:///C:/Windows/win.ini"]) l.push(await fetch(u, {{ mode: "no-cors" }}).then(() => "open", () => "shut")); return l.join(); }});
        batriq.tool("list", async (a, host) => typeof host.list);
        batriq.tool("no", async (a, host) => {{ try {{ await host.write("x.txt", "1"); }} catch (e) {{ return "told: " + e.message; }} }});
        batriq.tool("bad", () => {{ throw new Error("كسر"); }});
        batriq.tool("loop", () => {{ for (;;); }});"#
    );
    let (s, names) = Shut::open(&code, "1.0").await.unwrap();
    assert_eq!(names.len(), 7);
    assert_eq!(
        s.call("words", &json!({ "file": "مقال.md" }), S).await,
        Step::Wants("read".into(), json!({ "path": "مقال.md" }))
    );
    let Step::Said(t) = s.answer(Ok(json!("واحد اثنان \"ثلاثة\"\n")), S).await else { panic!() };
    assert!(t.contains("\"words\": 3"), "{t}");
    assert!(matches!(s.call("two", &json!({}), S).await, Step::Wants(..)));
    assert!(matches!(s.answer(Ok(json!("1")), S).await, Step::Wants(..)));
    assert_eq!(s.answer(Ok(json!("2")), S).await, Step::Said("1+2".into()));
    assert_eq!(s.call("out", &json!({}), S).await, Step::Said("shut,shut,shut".into()));
    assert!(tokio::time::timeout(Duration::from_millis(200), server.accept()).await.is_err(), "nobody knocked");
    assert_eq!(s.call("list", &json!({}), S).await, Step::Said("undefined".into()), "1.0 had no such thing");
    s.call("no", &json!({}), S).await;
    assert_eq!(s.answer(Err("ما عندها إذن".into()), S).await, Step::Said("told: ما عندها إذن".into()));
    assert_eq!(s.call("bad", &json!({}), S).await, Step::Failed("كسر".into()));
    assert!(matches!(s.call("nope", &json!({}), S).await, Step::Failed(_)));
    assert!(
        matches!(s.call("loop", &json!({}), Duration::from_millis(900)).await, Step::Failed(e) if e.contains("طولت"))
    );
    s.close().await;
    assert!(Shut::open("this is not a program", "1.1").await.is_err());
}
