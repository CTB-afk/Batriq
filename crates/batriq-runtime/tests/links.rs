//! Models beside the subscriptions: each service in its own words, the first allowed one in a member's place, and nothing out in local mode.
mod common;
use batriq_core::link::{Caps, Link, Maker, Reach};
use batriq_core::model::{Room, TaskState, Who};
use batriq_engine::{Cause, NewRoom, NewTask};
use batriq_runtime::Engine;
use batriq_system::api::{Question, Served, ask, models, probe};
use batriq_system::programs::{MemberError, Trouble};
use common::service::Service;
use common::{Members, World, away, dir};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

const KEY: &str = "secret-made-up-key";
fn link(maker: Maker, port: u16, model: &str) -> Link {
    let v1 = if maker == Maker::Ollama { "" } else { "/v1" };
    Link { maker, url: format!("http://127.0.0.1:{port}{v1}"), model: model.into(), key: true, ..Default::default() }
}
fn question(prompt: &str) -> Question {
    Question { prompt: prompt.into(), images: vec![], stop: Default::default(), ear: None }
}
#[tokio::test(flavor = "multi_thread")]
async fn each_service_is_spoken_to_in_its_own_words() {
    let said = "<think>أفكر</think>\nسعر القهوة 12 ريال";
    let s = Service::open(Service::saying(said)).await;
    // those with a command line have no address: they have their own test
    for m in Maker::ALL.into_iter().filter(|m| !m.cli()) {
        let one = Served { link: link(m, s.port, "m1"), key: Some(KEY.into()) };
        let l = models(&one).await.unwrap_or_else(|e| panic!("{m:?}: {e}"));
        assert_eq!(l.len(), if m == Maker::LmStudio || m == Maker::Ollama { 2 } else { 3 }, "{m:?}: {l:?}");
        let c = probe(&one).await;
        assert_eq!(c.ok, Some(true), "{m:?}: {}", c.why);
        let (context, images) = match m {
            Maker::Ollama => (Some(131072.0), Some(true)),
            Maker::LmStudio | Maker::OpenRouter => (Some(4096.0), Some(true)),
            Maker::LlamaCpp => (Some(8192.0), Some(false)),
            Maker::Anthropic => (Some(200000.0), Some(true)),
            _ => (None, None),
        };
        assert_eq!((c.context, c.images), (context, images), "{m:?}");
        // the words, without what it thought to itself, and what it took
        let one = Served { link: Link { caps: c, ..one.link }, ..one };
        let r = ask(&one, question("كم سعر القهوة؟")).await.unwrap_or_else(|e| panic!("{m:?}: {e}"));
        assert_eq!(r.text, "سعر القهوة 12 ريال", "{m:?}");
        let spent = r.spent.unwrap();
        assert_eq!((spent.read, spent.wrote), (Some(100.0), Some(50.0)), "{m:?}");
        let cost = (m == Maker::OpenRouter).then_some(0.0002);
        assert_eq!(spent.cost.map(|c| (c * 1e6).round() / 1e6), cost, "{m:?}");
        let (_, head, body) = s.heard.lock().unwrap().last().cloned().unwrap();
        let head = head.to_lowercase();
        assert_eq!(head.contains(&format!("x-api-key: {KEY}")), m == Maker::Anthropic);
        assert_eq!(head.contains(&format!("authorization: bearer {KEY}")), m != Maker::Anthropic);
        assert!(body["model"] == "m1" && body["stream"] == true, "{body}");
        assert_eq!(body["options"]["num_ctx"].is_number(), m == Maker::Ollama, "a long request is not cut in silence");
        assert_eq!(body["max_tokens"].is_number(), m == Maker::Anthropic);
    }
    // what goes wrong is told in plain words, and the key is in none of them
    let one = Served { link: link(Maker::Custom, s.port, "m1"), key: Some(KEY.into()) };
    let gone = probe(&Served { link: link(Maker::Custom, s.port, "other"), key: None }).await;
    assert!(gone.ok == Some(false) && gone.why.contains("other"), "{gone:?}");
    for (code, kind) in [
        (401, Trouble::Login),
        (402, Trouble::Limit),
        (429, Trouble::Limit),
        (503, Trouble::Net),
        (400, Trouble::Other),
        (302, Trouble::Other),
    ] {
        s.code.store(code, Ordering::SeqCst);
        let e = ask(&one, question("؟")).await.unwrap_err();
        assert_eq!(e.kind, kind, "{code}: {e}");
        assert!(!e.text.contains(KEY), "{e}");
    }
    s.code.store(0, Ordering::SeqCst);
    s.cut.store(true, Ordering::SeqCst);
    assert_eq!(ask(&one, question("؟")).await.unwrap_err().kind, Trouble::Net, "half an answer is no answer");
    s.cut.store(false, Ordering::SeqCst);
    let small = Link { caps: Caps { context: Some(100.0), ..Default::default() }, ..one.link.clone() };
    let before = s.questions();
    let e = ask(&Served { link: small, key: None }, question(&"كلمة ".repeat(2000))).await.unwrap_err();
    assert!(e.text.contains("أطول") && s.questions() == before, "it is not sent what it cannot read");
    s.off.store(true, Ordering::SeqCst);
    assert_eq!(ask(&one, question("؟")).await.unwrap_err().kind, Trouble::Net);
}

async fn until(what: &str, e: &Engine, id: &str, f: impl Fn(&Room) -> bool) -> Room {
    let end = Instant::now() + Duration::from_secs(25);
    loop {
        let r = e.see(|r| r.get(id).unwrap().clone());
        if f(&r) {
            return r;
        }
        let t = r.tasks.last();
        let last: Vec<&str> = r.messages.iter().rev().take(6).map(|m| m.text.as_str()).collect();
        assert!(Instant::now() < end, "never {what}: {:?} {last:?}", t.map(|t| (t.status, &t.why)));
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
}
fn over(r: &Room) -> bool {
    r.turn.is_none() && matches!(r.tasks.last().unwrap().status, TaskState::Done | TaskState::Attention)
}
fn stopped(r: &Room) -> bool {
    r.turn.is_none() && r.side.is_empty() && r.tasks.last().unwrap().status == TaskState::Paused
}
fn vias(r: &Room) -> Vec<String> {
    let l = r.messages.iter().filter_map(|m| m.work.as_ref()?["via"].as_str().map(String::from));
    l.collect()
}
#[tokio::test(flavor = "multi_thread")]
async fn the_next_one_allowed_takes_his_place_and_nothing_leaves_in_local_mode() {
    let Some(members) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("links");
    let w = Arc::new(World::default());
    let whole = members.answer(Duration::from_millis(3), Default::default());
    // a model that stands in draws nothing, and is told so: the plan it makes has no picture in it
    let answer: common::Answer = Arc::new(move |a| {
        let r = whole(a);
        Box::pin(async move {
            let mut r = r.await?;
            if let Ok(mut j) = serde_json::from_str::<serde_json::Value>(&r.text)
                && let Some(l) = j["goals"].as_array_mut()
            {
                l.retain(|g| g["type"] != "image");
                r.text = j.to_string();
            }
            Ok(r)
        })
    });
    // his own program says that his usage is finished; whoever stands in for him answers as he would
    let own = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (n, a2) = (own.clone(), answer.clone());
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        if a.served.is_some() {
            return a2(a);
        }
        n.fetch_add(1, Ordering::SeqCst);
        Box::pin(async {
            Err(MemberError::new("وصل إلى حد الاستخدام في اشتراكك.", Trouble::Limit))
        })
    }));
    let s = Service::open(Arc::new(move |prompt| {
        let answer = answer.clone();
        Box::pin(async move {
            // the made-up members only need to know who is asked
            let who = Who::MEMBERS.into_iter().find(|m| prompt.contains(&format!("أنت {}", m.name())));
            let a = batriq_runtime::Asking {
                who: who.unwrap_or(Who::Claude),
                prompt,
                cwd: Default::default(),
                images: vec![],
                stop: Default::default(),
                full: false,
                web: false,
                effort: None,
                model: None,
                ear: None,
                served: None,
                stay: false,
            };
            answer(&a).await.map(|r| r.text).unwrap_or_default()
        })
    }))
    .await;
    let e = common::engine(&d, w.clone(), &Who::MEMBERS).await;
    e.act(|r| r.can.try_pages = false);
    let near = Link { name: "نموذج الجهاز".into(), ..link(Maker::Ollama, s.port, "m2") };
    let near = e.keep_link(near, "").await.unwrap();
    let far = Link {
        maker: Maker::Custom,
        name: "حساب العمل".into(),
        url: "https://models.example.com/v1".into(),
        model: "big".into(),
        ..Default::default()
    };
    let far = e.act(|r| r.keep_link(far)).unwrap();
    e.act(|r| r.set_standby(vec![far.clone(), near.clone()])).unwrap();
    assert_eq!(e.see(|r| r.link(&near).unwrap().caps.context), Some(131072.0), "it said what it can do");
    let new = NewRoom { title: "مقهى".into(), team: Who::MEMBERS.to_vec(), ..Default::default() };
    let id = e.act(|r| r.create(new)).unwrap();
    let ask = || NewTask {
        text: "صفحة لمقهى النخلة فيها قائمة".into(), solo: true, ..Default::default()
    };

    // his usage is finished: the service outside is first in the row, but this project does not allow it
    e.act(|r| r.add_task(&id, ask())).unwrap();
    let r = until("the end", &e, &id, over).await;
    assert!(own.load(Ordering::SeqCst) > 0 && s.questions() > 3);
    assert_eq!(*w.sent_out.lock().unwrap(), Vec::<String>::new(), "the project allows only what is on this computer");
    let l = vias(&r);
    assert!(!l.is_empty() && l.iter().all(|x| x == "نموذج الجهاز"), "every reply says who wrote it: {l:?}");
    let first = &r.tasks[0];
    assert!(first.goals.iter().any(|g| g.how.as_ref().is_some_and(|h| h.via.as_deref() == Some("نموذج الجهاز"))));
    assert!(first.spent.values().any(|s| s.models == ["m2"] && s.read.is_some()));

    // local mode: his programs are not even asked, though their time came
    e.act(|r| r.back_to_work(Who::Claude));
    e.act(|r| r.set_local(true));
    let (asked, there) = (own.load(Ordering::SeqCst), s.questions());
    e.act(|r| r.add_task(&id, ask())).unwrap();
    until("the end of the second", &e, &id, |r| r.tasks.len() == 2 && over(r)).await;
    assert_eq!(own.load(Ordering::SeqCst), asked, "no program that goes out was started");
    assert!(w.sent_out.lock().unwrap().is_empty() && s.questions() > there);

    // the local one is unplugged: nobody else may, so they stop and say why
    s.off.store(true, Ordering::SeqCst);
    e.act(|r| r.add_task(&id, ask())).unwrap();
    let r = until("a stop", &e, &id, |r| r.tasks.len() == 3 && stopped(r)).await;
    assert!(w.sent_out.lock().unwrap().is_empty(), "not even now");
    assert!(own.load(Ordering::SeqCst) == asked);
    assert!(e.see(|r| r.tired_of(&near).is_some_and(|b| b.cause == Cause::Net)), "{:?}", r.tasks[2].why);

    // local mode off, and the project opened to added services: the one outside takes it
    for m in Who::MEMBERS {
        e.act(|r| r.rest(m, 3_600_000, "خلصت حصته", Cause::Usage));
    }
    e.act(|r| r.set_local(false));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(w.sent_out.lock().unwrap().is_empty(), "the project still does not allow it");
    e.act(|r| r.set_reach(&id, Reach::Wide)).unwrap();
    let r = until("the end of the third", &e, &id, over).await;
    assert!(vias(&r).contains(&"حساب العمل".to_string()));
    assert!(
        w.sent_out.lock().unwrap().iter().all(|h| h == "models.example.com") && !w.sent_out.lock().unwrap().is_empty()
    );

    // only this computer again: what goes out stops at once, whatever the settings say
    let sent = w.sent_out.lock().unwrap().len();
    e.act(|r| r.set_reach(&id, Reach::Here)).unwrap();
    e.act(|r| r.add_task(&id, ask())).unwrap();
    until("a stop", &e, &id, |r| r.tasks.len() == 4 && stopped(r)).await;
    assert_eq!(w.sent_out.lock().unwrap().len(), sent);

    // the key of a model that is taken away goes with it, and no key is in the records
    let k = Link { name: "ثانٍ".into(), ..link(Maker::Custom, s.port, "m1") };
    let k = e.keep_link(k, KEY).await.unwrap();
    let raw = std::fs::read(d.join("data/keys.bin")).unwrap();
    assert!(!String::from_utf8_lossy(&raw).contains(KEY));
    let set = e.see(|r| serde_json::to_string(&r.set).unwrap());
    assert!(!set.contains(KEY));
    e.drop_link(&k);
    assert!(!d.join("data/keys.bin").exists());
    assert!(e.close().await);
    drop(e);
    let db = std::fs::read(d.join("data/batriq.db")).unwrap();
    assert!(!db.windows(KEY.len()).any(|w| w == KEY.as_bytes()));
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn his_files_are_found_by_meaning_with_a_model_on_this_computer() {
    let d = dir("sense");
    let root = d.join("zoo");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.md"), "# الحديقة\nعندنا أسد كبير\n").unwrap();
    std::fs::write(root.join("b.md"), "# التذاكر\nالدخول بعشرة ريالات\n").unwrap();
    std::fs::write(root.join("c.md"), "# المواعيد\nمن العصر إلى الليل\n").unwrap();
    let e = common::engine(&d, Arc::new(World::default()), &Who::MEMBERS).await;
    let folder = Some(root.display().to_string());
    let new = NewRoom { title: "الحديقة".into(), team: Who::MEMBERS.to_vec(), folder, ..Default::default() };
    let id = e.act(|r| r.create(new)).unwrap();
    e.act(|r| r.reindex(&id));
    until("read", &e, &id, |_| e.see(|r| r.kept_of(&id).files > 2)).await;
    let ask = |w: &str| e.see(|r| r.seek(w, None)).into_iter().map(|f| f.file).collect::<Vec<_>>();
    assert!(ask("ليث").is_empty());

    let s = Service::open(Service::saying("تمام")).await;
    let far = Link { url: "https://models.example.com/v1".into(), ..link(Maker::Custom, 0, "m1") };
    let far = e.act(|r| r.keep_link(far)).unwrap();
    let near = e.keep_link(link(Maker::LmStudio, s.port, "m1"), "").await.unwrap();
    assert_eq!(e.sensers().await, [(near.clone(), "LM Studio".to_string(), "e".to_string())], "only what is here");
    assert!(e.set_sense(Some((far, "e".into()))).await.unwrap_err().text.contains("ليس على جهازك"));
    e.set_sense(Some((near.clone(), "e".into()))).await.unwrap();
    until("read by meaning", &e, &id, |_| e.sensed().0 > 2 && e.sensed().0 == e.sensed().1).await;
    assert_eq!(ask("ليث"), ["a.md"]);
    // a file that changes is read again by itself
    std::fs::write(root.join("b.md"), "# التذاكر\nصورة مع أسد بعشرين\n").unwrap();
    e.act(|r| r.reindex(&id));
    until("the new one", &e, &id, |_| ask("ليث").len() == 2).await;
    // its program is closed: the search goes on by words
    s.off.store(true, Ordering::SeqCst);
    let at = Instant::now();
    assert!(ask("التذاكر").contains(&"b.md".to_string()) && at.elapsed() < Duration::from_secs(3));
    e.drop_link(&near);
    assert!(e.see(|r| r.set.sense.is_none()) && ask("ليث").is_empty());
    assert!(e.close().await);
    away(&d);
}

/// An outside service in his place everywhere, and a project that does not allow it: there he works himself. And a project's own choice is stronger than the one for all.
#[tokio::test(flavor = "multi_thread")]
async fn a_service_sits_only_where_it_is_allowed_and_a_project_may_choose_its_own() {
    use batriq_engine::links::Via;
    let d = dir("seats");
    let e = common::engine(&d, Arc::new(World::default()), &Who::MEMBERS).await;
    let new = |t: &str| NewRoom { title: t.into(), team: Who::MEMBERS.to_vec(), ..Default::default() };
    let (a, b) = (e.act(|r| r.create(new("a"))).unwrap(), e.act(|r| r.create(new("b"))).unwrap());
    let far = Link { maker: Maker::OpenCode, model: "made/up".into(), ..Default::default() };
    let far = e.act(|r| r.keep_link(far)).unwrap();
    let near = Link { maker: Maker::LmsCli, model: "small".into(), ..Default::default() };
    let near = e.act(|r| r.keep_link(near)).unwrap();
    let by = |id: &str| e.see(|r| r.by_room(r.get(id).unwrap(), Who::Gemini));
    let his = by(&a);
    assert!(!matches!(his, Via::Link(_)));
    e.act(|r| r.set_seat(Who::Gemini, Some(&far))).unwrap();
    assert_eq!((by(&a), by(&b)), (his.clone(), his.clone()), "neither project allows it");
    e.act(|r| r.set_reach(&a, Reach::Wide)).unwrap();
    assert_eq!((by(&a), by(&b)), (Via::Link(far), his.clone()));
    e.act(|r| r.set_room_seat(&b, Who::Gemini, Some(&near))).unwrap();
    assert_eq!(by(&b), Via::Link(near.clone()));
    e.act(|r| r.set_room_seat(&a, Who::Gemini, Some(""))).unwrap();
    assert_eq!(by(&a), his, "here he works himself, whatever holds elsewhere");
    // it is kept, with its record, and a model that is gone leaves him his place
    e.close().await;
    let e = common::engine(&d, Arc::new(World::default()), &Who::MEMBERS).await;
    let by = |id: &str| e.see(|r| r.by_room(r.get(id).unwrap(), Who::Gemini));
    assert_eq!(by(&b), Via::Link(near.clone()));
    assert!(e.see(|r| r.get(&b).unwrap().log.iter().any(|x| x.kind == "seat" && x.what == "model")));
    e.drop_link(&near);
    assert_eq!(by(&b), his);
    e.close().await;
    away(&d);
}

/// The OpenCode that is on this computer, in a home of its own, with a made-up service instead of a company: nobody's account is near.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "it needs OpenCode on this computer"]
async fn the_real_opencode_answers_and_can_do_nothing_else() {
    let s = Service::open(Service::saying("سعر القهوة 12 ريال")).await;
    let home = dir("opencode");
    let conf = home.join("xdg_config_home/opencode");
    std::fs::create_dir_all(&conf).unwrap();
    let own = serde_json::json!({ "provider": { "made": {
        "npm": "@ai-sdk/openai-compatible",
        "options": { "baseURL": format!("http://127.0.0.1:{}/v1", s.port), "apiKey": "none" },
        "models": { "m1": { "name": "m1" } }
    } } });
    std::fs::write(conf.join("opencode.json"), own.to_string()).unwrap();
    // SAFETY: this test runs alone, by its name.
    unsafe {
        std::env::remove_var("BATRIQ_FAKE");
        std::env::set_var("BATRIQ_CLI_HOME", home.to_string_lossy().replace('\\', "/"));
    }
    let one =
        Served { link: Link { maker: Maker::OpenCode, model: "made/m1".into(), ..Default::default() }, key: None };
    let c = probe(&one).await;
    assert_eq!(c.ok, Some(true), "{}", c.why);
    for _ in 0..3 {
        let r = ask(&one, question("كم سعر القهوة؟\nسطر ثانٍ \"بعلامات\" & أشياء")).await.unwrap();
        assert_eq!(r.text, "سعر القهوة 12 ريال");
    }
    let heard = s.heard.lock().unwrap().clone();
    let asked: Vec<_> = heard.iter().filter(|h| h.0.starts_with("POST")).collect();
    assert_eq!(asked.len(), 3, "one request for each question");
    for h in asked {
        assert!(h.2["tools"].as_array().is_none_or(Vec::is_empty), "it has no tool: {}", h.2["tools"]);
        let all = h.2["messages"].to_string();
        assert!(all.contains("سطر ثانٍ"));
        let user = std::env::var("USERNAME").unwrap();
        assert!(!all.contains(&format!("Users\\\\{user}")), "the name of his account is not told: {all}");
    }
    // a model that is not there is said, and does not pass for an empty answer
    let none = Served { link: Link { model: "made/none".into(), ..one.link.clone() }, key: None };
    assert!(ask(&none, question("مرحبا")).await.is_err());
    let stop = tokio_util::sync::CancellationToken::new();
    stop.cancel();
    let e = ask(&one, Question { stop, ..question("مرحبا") }).await.unwrap_err();
    assert_eq!(e.kind, Trouble::Stopped);
    away(&home);
}
