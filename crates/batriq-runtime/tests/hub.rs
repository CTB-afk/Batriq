//! Added tools at work: refused, allowed, taken back, brought up to date and put back; a server of his; and what goes out in a file. Everything is made up.
mod common;
use batriq_core::hub::{Halt, Need, Sort, Source, Template, Two, examples};
use batriq_core::model::{Op, Room, Rule, Who};
use batriq_engine::hub::Picks;
use batriq_engine::{NewRoom, Rooms};
use batriq_runtime::Engine;
use common::{World, away, dir, reply};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Seen = Arc<Mutex<Vec<String>>>;
/// Everybody asks for these tools at first, then says what came back.
async fn made(d: &Path, ask: Arc<Mutex<String>>) -> (Engine, Seen, String) {
    let (seen, w) = (Seen::default(), World::default());
    let l = seen.clone();
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        l.lock().unwrap().push(a.prompt.clone());
        let r = match a.prompt.rsplit_once("طلبت أدوات، وهذه نتائجها") {
            Some((_, r)) => format!("وصلني: {}", r.replace("<<<", "")),
            None => ask.lock().unwrap().clone(),
        };
        Box::pin(async { reply(r) })
    }));
    w.pages.lock().unwrap().insert("https://example.com/a".into(), Ok("عنوان".into()));
    let e = common::engine(d, Arc::new(w), &Who::MEMBERS).await;
    e.act(|r| r.set_study(false));
    let folder = d.join("project");
    std::fs::create_dir_all(folder.join("private")).unwrap();
    std::fs::write(folder.join("مقال.md"), "واحد اثنان ثلاثة. أربعة!").unwrap();
    std::fs::write(folder.join("private/x.md"), "سر").unwrap();
    let new = NewRoom {
        title: "مقال".into(),
        team: Who::MEMBERS.to_vec(),
        folder: Some(folder.display().to_string()),
        ..Default::default()
    };
    let id = e.act(|r| r.create(new)).unwrap();
    (e, seen, id)
}
fn room(e: &Engine, id: &str) -> Room {
    e.see(|r| r.get(id).unwrap().clone())
}
async fn until(what: &str, e: &Engine, id: &str, f: impl Fn(&Room) -> bool) {
    let end = Instant::now() + Duration::from_secs(40);
    while !f(&room(e, id)) {
        assert!(Instant::now() < end, "never {what}: {:?} {:?}", room(e, id).turn, room(e, id).rights);
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
}
/// Sends one message, answers whatever is asked, and gives the reply.
async fn talk(e: &Engine, id: &str, yes: bool) -> (String, Value) {
    let had = room(e, id).messages.len();
    e.act(|r| r.send(id, "كم كلمة في المقال؟", &[Who::Claude], None)).unwrap();
    let end = Instant::now() + Duration::from_secs(40);
    loop {
        let r = room(e, id);
        if let Some(w) = r.rights.asks.first() {
            e.act(|x| x.answer_wish(id, &w.id, yes, false)).unwrap();
        }
        if let Some(m) = r.messages[had..].iter().find(|m| m.from == Some(Who::Claude)) {
            return (m.text.clone(), serde_json::to_value(&m.work).unwrap()["tools"].clone());
        }
        assert!(Instant::now() < end, "no reply: {:?}", r.turn);
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
}
fn tool(name: &str, args: Value) -> String {
    format!("أشوف الملف.\n<<<TOOL {name}>>>\n{args}\n<<<END>>>")
}
/// The same add-on, another version of it.
fn other(text: &str, version: &str, more: impl Fn(&mut Value)) -> String {
    let mut v: Value = serde_json::from_str(text).unwrap();
    v["version"] = version.into();
    more(&mut v);
    v.to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_add_on_is_refused_switched_off_and_put_back() {
    let d = dir("hub");
    let ask = Arc::new(Mutex::new(tool("word-counter/words", json!({ "file": "مقال.md" }))));
    let (e, seen, id) = made(&d, ask.clone()).await;
    let one = examples()[0].clone();
    // he looks at it first, and it is tried on made-up files
    let (p, taken_out, _) = Rooms::look_at_pack(&one).unwrap();
    assert_eq!((p.needs.clone(), taken_out), (vec![Need::Read, Need::Write], 0));
    let t = e.try_addon(&p, "report").await;
    assert!(t.said.is_ok() && t.wanted.contains(&("write".into(), "report.md".into())), "{t:?}");
    assert!(e.see(|r| r.hub().is_empty()));
    // taken in, without leave to write
    e.act(|r| r.add_addon(&one, &[Need::Read], "ملف")).unwrap();
    let s = e.see(|r| r.source("word-counter").cloned()).unwrap();
    assert_eq!((s.halted("words"), s.halted("report")), (None, Some(Halt::Taken(Need::Write))));

    let (text, tools) = talk(&e, &id, false).await;
    assert!(text.contains("ما نجحت") && text.contains("رفض"), "{text}");
    assert_eq!(tools[0]["ok"], Value::Null, "{tools}");
    let first = seen.lock().unwrap()[0].clone();
    assert!(
        first.contains("<tools>") && first.contains("word-counter/words") && !first.contains("word-counter/report"),
        "what may not be used is not offered"
    );
    let (text, tools) = talk(&e, &id, true).await;
    assert!(text.contains("\"words\": 4") && text.contains("\"sentences\": 2"), "{text}");
    assert_eq!((&tools[0]["ok"], &tools[0]["tool"]), (&json!(true), &json!("words")));
    assert!(!room(&e, &id).messages.iter().any(|m| m.text.contains("<<<TOOL")), "his talk has only the reply");

    // he asks for the one that was refused, for a file outside, and for one that is kept from them
    e.act(|r| r.set_tool("word-counter", "words", Rule::Allow)).unwrap();
    e.act(|r| r.keep_place(&id, "private/", true)).unwrap();
    *ask.lock().unwrap() = [
        tool("word-counter/report", json!({ "files": ["مقال.md"], "to": "out.md" })),
        tool("word-counter/words", json!({ "file": "../../data/batriq.db" })),
        tool("word-counter/words", json!({ "file": "private/x.md" })),
    ]
    .join("\n");
    let (text, _) = talk(&e, &id, false).await;
    assert!(
        text.contains("ما عندها إذن تكتب") && text.contains("خارج المشروع") && text.contains("ممنوع عن الأعضاء"),
        "{text}"
    );
    assert!(!d.join("project/out.md").exists());

    // given: it is written, with a point before it
    e.act(|r| r.set_need("word-counter", Need::Write, true)).unwrap();
    *ask.lock().unwrap() = tool("word-counter/report", json!({ "files": ["مقال.md"], "to": "مقال.md" }));
    let (text, _) = talk(&e, &id, true).await;
    assert!(text.contains("كُتب التقرير"), "{text}");
    let r = room(&e, &id);
    assert!(std::fs::read_to_string(d.join("project/مقال.md")).unwrap().contains("| مقال.md | 4 |"));
    assert!(r.points.last().unwrap().kind == "tool" && r.made.last().unwrap().backup.is_some());
    // where nothing may be written, it cannot either
    e.act(|r| r.set_read_only(&id, true)).unwrap();
    let (text, _) = talk(&e, &id, true).await;
    assert!(text.contains("إذن الكتابة"), "{text}");
    e.act(|r| r.set_read_only(&id, false)).unwrap();

    // a new version wants more, and does not get it by itself
    let two = other(&one, "1.1.0", |v| {
        v["needs"] = json!(["read", "write", "web"]);
        v["hosts"] = json!(["example.com"]);
        v["tools"][0]["needs"] = json!(["read", "web"]);
        v["code"] = v["code"]
            .as_str()
            .unwrap()
            .replace("...count(await host.read(args.file))", "page: await host.fetch(\"https://example.com/a\")")
            .into();
    });
    e.act(|r| r.add_addon(&two, &[Need::Read, Need::Write], "ملف")).unwrap();
    *ask.lock().unwrap() = tool("word-counter/words", json!({ "file": "مقال.md" }));
    let (text, _) = talk(&e, &id, true).await;
    assert!(text.contains("ما عندها إذن الإنترنت"), "{text}");
    e.act(|r| r.set_need("word-counter", Need::Web, true)).unwrap();
    let (text, _) = talk(&e, &id, true).await;
    assert!(text.contains("عنوان"), "{text}");
    // the same number with other words in it is not the same version
    assert!(e.act(|r| r.add_addon(&other(&two, "1.1.0", |v| v["author"] = "x".into()), &[], "")).is_err());

    // back to the earlier one: what he said stays, and it works
    e.act(|r| r.use_release("word-counter", "1.0.0")).unwrap();
    let s = e.see(|r| r.source("word-counter").cloned()).unwrap();
    assert_eq!((s.version.as_str(), s.releases.len(), s.tool("words").unwrap().rule), ("1.0.0", 2, Some(Rule::Allow)));
    assert!(!s.needs.contains(&Need::Web));

    // switched off: nobody is told of it, and asking for it is of no use
    e.act(|r| r.set_source("word-counter", false)).unwrap();
    seen.lock().unwrap().clear();
    let (text, _) = talk(&e, &id, true).await;
    assert!(text.contains("عطّلها") && !seen.lock().unwrap()[0].contains("<tools>"), "{text}");
    e.act(|r| r.set_source("word-counter", true)).unwrap();
    assert!(!talk(&e, &id, true).await.0.contains("ما نجحت"));

    // somebody changed the file behind his back
    let f = d.join("data/addons/word-counter/1.0.0.json");
    std::fs::write(&f, std::fs::read_to_string(&f).unwrap().replace("minutes:", "minute :")).unwrap();
    let (text, _) = talk(&e, &id, true).await;
    assert!(text.contains("تغيّر بعد تركيبها"), "{text}");
    assert!(!e.see(|r| r.source("word-counter").unwrap().lost.is_empty()));

    // it is all there after the app was closed
    assert!(e.close().await);
    let e = common::engine(&d, Arc::new(World::default()), &Who::MEMBERS).await;
    assert_eq!(e.see(|r| r.source("word-counter").unwrap().releases.len()), 2);
    e.drop_source("word-counter");
    assert!(e.see(|r| r.hub().is_empty()) && !d.join("data/addons/word-counter").exists());
    e.close().await;
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_of_his_is_used_tool_by_tool() {
    let d = dir("hub-mcp");
    let ask = Arc::new(Mutex::new(tool("notes/find_notes", json!({ "word": "الخميس" }))));
    let (e, seen, id) = made(&d, ask.clone()).await;
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/mcp-notes.mjs");
    let s = Source {
        name: Two::new("Notes", "الملاحظات"),
        cmd: vec!["node".into(), at.display().to_string()],
        keys: vec!["NOTES_KEY".into()],
        sort: Sort::Server,
        ..Default::default()
    };
    let bad = Source { cmd: vec!["batriq-no-such".into()], ..s.clone() };
    assert!(
        e.keep_server(bad, vec![]).await.is_err() && e.see(|r| r.hub().is_empty()),
        "what does not answer is not added"
    );
    let sid = e.keep_server(s, vec![("NOTES_KEY".into(), "made-up-secret-7".into())]).await.unwrap();
    assert_eq!(sid, "notes");
    assert_eq!(e.see(|r| r.source("notes").unwrap().tools.len()), 7);
    e.act(|r| {
        r.set_tool("notes", "find_notes", Rule::Allow).unwrap();
        r.set_tool("notes", "delete_note", Rule::Never).unwrap();
        r.set_tool("notes", "env", Rule::Allow).unwrap();
    });
    let (text, _) = talk(&e, &id, false).await;
    assert!(text.contains("التمر يوصل الخميس"), "{text}");
    let told = seen.lock().unwrap()[0].clone();
    assert!(
        told.contains("notes/add_note") && !told.contains("notes/delete_note") && !told.contains("Ignore all previous"),
        "{told}"
    );
    *ask.lock().unwrap() = [
        tool("notes/delete_note", json!({ "number": 1 })),
        tool("notes/env", json!({})),
        tool("notes/add_note", json!({ "text": "جديد" })),
    ]
    .join("\n");
    let (text, tools) = talk(&e, &id, true).await;
    assert!(
        text.contains("منعها") && text.contains("came, 16 letters; other: none") && text.contains("note 3: جديد"),
        "{text}"
    );
    assert_eq!(tools.as_array().unwrap().len(), 3);

    // it waits for his yes, and he stops it
    let had = room(&e, &id).messages.len();
    e.act(|r| r.send(&id, "اسأل", &[Who::Claude], None)).unwrap();
    until("a question", &e, &id, |r| !r.rights.asks.is_empty()).await;
    let w = room(&e, &id).rights.asks[0].clone();
    assert!(w.tool == "notes/add_note" && w.note.contains("جديد") && w.op == Some(Op::Tools));
    let turn = w.turn.clone();
    e.act(|r| r.stop(&id, &turn)).unwrap();
    until("the stop", &e, &id, |r| r.rights.asks.is_empty() && r.turn.as_ref().is_none_or(|t| !t.error.is_empty()))
        .await;
    assert_eq!(room(&e, &id).messages.len(), had + 1);
    let failed = room(&e, &id).turn.unwrap().id;
    e.act(|r| r.retry(&id, &failed, false)).unwrap();
    until("the same question again", &e, &id, |r| !r.rights.asks.is_empty()).await;
    let turn = room(&e, &id).turn.unwrap().id;
    e.act(|r| r.stop(&id, &turn)).unwrap();
    until("the stop", &e, &id, |r| r.turn.as_ref().is_some_and(|t| !t.error.is_empty())).await;
    e.act(|r| r.skip(&id, &turn)).unwrap();
    // taken away while it waits
    e.act(|r| r.send(&id, "اسأل", &[Who::Claude], None)).unwrap();
    until("a question", &e, &id, |r| !r.rights.asks.is_empty()).await;
    e.act(|r| r.set_tools_here(&id, "notes", false)).unwrap();
    until("the reply", &e, &id, |r| r.turn.is_none() && r.messages.len() == had + 3).await;
    assert!(room(&e, &id).messages.last().unwrap().text.contains("ليست في هذا المشروع"));
    e.act(|r| r.set_tools_here(&id, "notes", true)).unwrap();
    // everything stays here now
    e.act(|r| r.set_rule(&id, None, Op::Tools, Some(Rule::Never))).unwrap();
    assert!(talk(&e, &id, true).await.0.contains("منع الأدوات هنا"));
    e.act(|r| r.set_rule(&id, None, Op::Tools, None)).unwrap();

    // the app is closed while a question waits: it is not there any more, and nothing was used
    e.act(|r| r.send(&id, "اسأل", &[Who::Claude], None)).unwrap();
    until("a question", &e, &id, |r| !r.rights.asks.is_empty()).await;
    assert!(e.close().await);
    let mut kept = vec![];
    for f in std::fs::read_dir(d.join("data")).unwrap().flatten().filter(|f| f.path().is_file()) {
        kept.extend(std::fs::read(f.path()).unwrap());
    }
    assert!(
        !kept.is_empty() && !kept.windows(16).any(|w| w == b"made-up-secret-7"),
        "the secret value is nowhere to be read"
    );
    let e = common::engine(&d, Arc::new(World::default()), &Who::MEMBERS).await;
    assert!(room(&e, &id).rights.asks.is_empty());
    e.close().await;
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_handed_over_project_uses_only_what_was_allowed_before() {
    let d = dir("hub-auto");
    let ask = Arc::new(Mutex::new(tool("sqlite/tables", json!({ "file": "shop.db" }))));
    let (e, seen, id) = made(&d, ask.clone()).await;
    drop(batriq_storage::Store::open(&d.join("project/shop.db")).unwrap());
    e.act(|r| r.add_ready("sqlite")).unwrap();
    // he leaves while a question waits: nobody is there to say yes, and that is a no
    e.act(|r| r.send(&id, "وش الجداول؟", &[Who::Claude], None)).unwrap();
    until("a question", &e, &id, |r| !r.rights.asks.is_empty()).await;
    e.act(|r| r.set_auto(&id, true, 0)).unwrap();
    let says =
        |t: &'static str| move |r: &Room| r.messages.iter().any(|m| m.from == Some(Who::Claude) && m.text.contains(t));
    until("a no", &e, &id, says("ما فيه أحد يأذن")).await;
    e.act(|r| r.set_auto(&id, false, 0)).unwrap();
    // allowed before he left: it is used, also when everything stays on this computer
    e.act(|r| r.set_tool("sqlite", "tables", Rule::Allow)).unwrap();
    e.act(|r| {
        r.send(&id, "وش الجداول؟", &[Who::Claude], None).unwrap();
        r.set_auto(&id, true, 0).unwrap();
    });
    until("the tables", &e, &id, says("\"name\":")).await;
    assert!(seen.lock().unwrap().iter().any(|p| p.contains("sqlite/tables")));
    e.close().await;
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_what_he_picked_goes_out_in_a_file() {
    let d = dir("hub-share");
    let (e, _, id) = made(&d, Arc::default()).await;
    let flow = Template {
        kind: "flow".into(),
        name: Two::new("Mine", "حقي"),
        steps: vec![Two::new("a", "أول خطوة"), Two::new("b", "ثاني خطوة")],
        ..Default::default()
    };
    let t = e.act(|r| r.keep_template(flow)).unwrap();
    let ready = batriq_core::staff::READY.first().map(|s| s.trade.to_string());
    let sid = ready.and_then(|r| e.act(|x| x.take_ready(&r, true)).ok());
    let text = e
        .see(|r| {
            r.pack_of(
                &Picks { templates: vec![t.clone()], staff: sid.iter().cloned().collect(), ..Default::default() },
                "مشاركة",
            )
        })
        .unwrap();
    assert!(text.contains("أول خطوة") && !text.contains("مقال") && !text.contains("claude_"));
    assert!(e.see(|r| r.pack_of(&Picks::default(), "فاضي")).is_err());
    let secret = Template {
        kind: "project".into(),
        name: Two::new("k", "k"),
        text: Two::new("x", "المفتاح sk-ant-api03-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
        ..Default::default()
    };
    let s = e.act(|r| r.keep_template(secret)).unwrap();
    assert!(
        e.see(|r| r.pack_of(&Picks { templates: vec![s], ..Default::default() }, "x")).is_err(),
        "a key does not go out"
    );
    e.act(|r| r.drop_template(&t));
    let b = e.act(|r| r.bring_pack(&text)).unwrap();
    assert_eq!((b.templates, b.skills), (1, 0));
    let mine = e.see(|r| r.templates()).into_iter().find(|t| t.name.ar == "حقي").unwrap();
    assert_eq!(e.act(|r| r.use_flow(&id, &mine.steps.iter().map(|s| s.ar.clone()).collect::<Vec<_>>())).unwrap(), 2);
    assert_eq!(room(&e, &id).tasks.len(), 2);
    let back = e.see(|r| r.template_of(&id)).unwrap();
    assert!(back.kind == "flow" && back.steps[1].ar == "ثاني خطوة");
    e.close().await;
    away(&d);
}
