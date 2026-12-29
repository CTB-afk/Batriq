//! Questions from the editor: changes come back in parts, what is shut stays shut, and a model he chose is not replaced without a word.
mod common;
use batriq_core::aide::{Mode, Shown, offer};
use batriq_core::link::{Link, Maker, Reach};
use batriq_core::model::{Room, Who};
use batriq_engine::{By, CodeAsk, NewRoom};
use batriq_runtime::Engine;
use common::service::Service;
use common::{World, away, dir, reply};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SAID: &str = "جزآن.\n<<<EDIT src/cart.js>>>\n<<<WHY>>> اسم أوضح\n<<<OLD>>>\nconst A = 1;\n<<<NEW>>>\nconst B = 1;\n<<<END>>>\n<<<EDIT keep/price.js>>>\n<<<OLD>>>\nx\n<<<NEW>>>\ny\n<<<END>>>\n<<<EDIT ../out.js>>>\n<<<OLD>>>\nx\n<<<NEW>>>\ny\n<<<END>>>";
async fn quiet(e: &Engine, id: &str, n: usize) -> Room {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let r = e.see(|r| r.get(id).unwrap().clone());
        if r.messages.len() >= n && r.turn.is_none() && r.side.is_empty() && r.chat.is_empty() {
            return r;
        }
        assert!(
            Instant::now() < end,
            "it never became quiet: {:?}",
            r.messages.iter().map(|m| &m.text).collect::<Vec<_>>()
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
fn shown(name: &str, text: &str) -> Shown {
    Shown { name: name.into(), text: text.into(), lines: Some((1, 1)), ..Shown::default() }
}
#[tokio::test(flavor = "multi_thread")]
async fn a_question_from_the_editor() {
    let d = dir("aide");
    let w = Arc::new(World::default());
    let seen: Arc<Mutex<Vec<(Who, String)>>> = Arc::default();
    let l = seen.clone();
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        l.lock().unwrap().push((a.who, a.prompt.clone()));
        Box::pin(async { reply(SAID) })
    }));
    let e = common::engine(&d, w.clone(), &Who::MEMBERS).await;
    let new = NewRoom { title: "متجر".into(), team: Who::MEMBERS.to_vec(), ..Default::default() };
    let id = e.act(|r| r.create(new)).unwrap();
    e.act(|r| r.limit(&id, "الأسعار ثابتة", &["keep/price.js".into()])).unwrap();
    e.act(|r| r.keep_place(&id, "private", true)).unwrap();

    // two files and a part of one of them; one of his own that nobody reads is left out, and so is a key
    let ask = CodeAsk {
        text: "غيّر الاسم".into(),
        mode: Mode::Edit,
        by: By::One(Who::Gemini),
        shown: vec![
            shown("src/cart.js", "const A = 1;\nconst apiKey = \"sk-live-9f8a7b6c5d4e3f2a1b0c9d8e\";"),
            shown("private/me.js", "mine alone"),
        ],
        ..Default::default()
    };
    let (shut, hidden) = e.see(|r| r.may_show(&id, &ask.shown));
    assert_eq!((shut, hidden), (vec!["private/me.js".to_string()], 1));
    let q = e.act(|r| r.code_ask(&id, ask.clone())).unwrap();
    let r = quiet(&e, &id, 2).await;
    {
        let l = seen.lock().unwrap();
        assert!(l.len() == 1 && l[0].0 == Who::Gemini);
        let p = &l[0].1;
        assert!(p.contains("const A = 1;") && p.contains("غيّر الاسم") && p.contains("<<<OLD>>>"));
        assert!(!p.contains("mine alone") && !p.contains("sk-live-9f8a"), "{p}");
    }
    assert!(e.see(|r| r.code_sent(&id, &q)).unwrap().contains("const A = 1;"));
    let (his, mine) = (r.messages[0].code.clone().unwrap(), r.messages[1].code.clone().unwrap());
    assert_eq!((his.places.as_slice(), his.hidden), (&["src/cart.js:1".to_string()][..], 1));
    assert_eq!(offer(&r.messages[1].text).parts.len(), 3);
    assert_eq!(
        mine.done.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect::<Vec<_>>(),
        [("1", "shut"), ("2", "shut")]
    );
    let m = r.messages[1].id.clone();
    e.act(|r| r.code_part(&id, &m, 0, "yes")).unwrap();
    assert!(e.act(|r| r.code_part(&id, &m, 1, "yes")).is_err(), "a file he shut is not opened by the window");

    // the same words in a mode that only reads are no suggestion
    e.act(|r| r.code_ask(&id, CodeAsk { mode: Mode::Ask, ..ask.clone() })).unwrap();
    let r = quiet(&e, &id, 4).await;
    assert!(r.messages[3].code.as_ref().is_some_and(|c| c.mode == "ask" && c.done.is_empty()));
    assert!(seen.lock().unwrap()[1].1.contains("1| const A = 1;"), "the lines have their numbers");
    // all of them, each with the same text before him
    e.act(|r| r.code_ask(&id, CodeAsk { mode: Mode::Council, ..ask.clone() })).unwrap();
    quiet(&e, &id, 8).await;
    let l: Vec<Who> = seen.lock().unwrap()[2..5].iter().map(|x| x.0).collect();
    assert!(Who::MEMBERS.iter().all(|m| l.contains(m)), "{l:?}");
    assert!(e.close().await);
    drop(e);
    // opened again, what he took is still taken
    let e = common::engine(&d, w, &Who::MEMBERS).await;
    let r = e.see(|r| r.get(&id).unwrap().clone());
    assert_eq!(r.messages[1].code.as_ref().unwrap().done["0"], "yes");
    assert!(e.close().await);
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_model_he_chose_is_not_replaced() {
    let d = dir("aide-link");
    let w = Arc::new(World::default());
    let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let n = asked.clone();
    *w.answer.lock().unwrap() = Some(Arc::new(move |_| {
        n.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { reply("من عضو") })
    }));
    let s = Service::open(Service::saying("return sum;")).await;
    let e = common::engine(&d, w.clone(), &Who::MEMBERS).await;
    let near = Link {
        maker: Maker::Ollama,
        name: "محلي".into(),
        url: format!("http://127.0.0.1:{}", s.port),
        model: "m2".into(),
        ..Default::default()
    };
    let near = e.keep_link(near, "").await.unwrap();
    let far = Link {
        maker: Maker::Custom,
        name: "خدمة".into(),
        url: "https://models.example.com/v1".into(),
        model: "big".into(),
        ..Default::default()
    };
    let far = e.act(|r| r.keep_link(far)).unwrap();
    let id =
        e.act(|r| r.create(NewRoom { title: "متجر".into(), team: vec![Who::Claude], ..Default::default() })).unwrap();
    let ask =
        |by: By| CodeAsk {
            text: "وش هذا؟".into(), by, shown: vec![shown("a.js", "let a;")], ..Default::default()
        };
    e.act(|r| r.code_ask(&id, ask(By::Link(near.clone())))).unwrap();
    let r = quiet(&e, &id, 2).await;
    assert_eq!(r.messages[1].text, "return sum;");
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    // a service outside is not reached from a project that does not allow it
    assert!(e.act(|r| r.code_ask(&id, ask(By::Link(far.clone())))).is_err());
    // it stops answering: the question goes to nobody else, and can be asked again when he says so
    s.code.store(503, Ordering::SeqCst);
    let q = e.act(|r| r.code_ask(&id, ask(By::Link(near.clone())))).unwrap();
    let r = quiet(&e, &id, 4).await;
    assert!(
        r.messages[3].from == Some(Who::App) && r.messages[3].text.contains("ما راح لغيره"),
        "{}",
        r.messages[3].text
    );
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    e.act(|r| r.code_ask(&id, ask(By::Link(near.clone())))).unwrap();
    let r = quiet(&e, &id, 6).await;
    assert!(
        r.messages[5].text.contains("ما راح لغيره") && r.messages[5].code.as_ref().is_some_and(|c| c.mode == "lost")
    );
    s.code.store(0, Ordering::SeqCst);
    e.act(|r| r.code_again(&id, &q, By::Link(near.clone()))).unwrap();
    let r = quiet(&e, &id, 7).await;
    assert_eq!(r.messages[6].text, "return sum;");
    e.act(|r| r.code_again(&id, &q, By::One(Who::Claude))).unwrap();
    assert_eq!(quiet(&e, &id, 8).await.messages[7].text, "من عضو");

    // the next words: only from that model, not from a file he shut, and one that came too late is let go
    let stop = tokio_util::sync::CancellationToken::new();
    let next = |file: &'static str, stop| {
        let (e, id, near) = (e.clone(), id.clone(), near.clone());
        async move {
            e.next_words(
                &id,
                &near,
                file,
                "<material name=\"a.js\">\nlet s = \"sk-live-9f8a7b6c5d4e3f2a1b0c9d8e\";<CURSOR>\n</material>",
                stop,
            )
            .await
        }
    };
    assert_eq!(next("a.js", stop.clone()).await.unwrap().as_deref(), Some("return sum;"));
    let sent = s.heard.lock().unwrap().last().unwrap().2.to_string();
    assert!(sent.contains("<CURSOR>") && !sent.contains("sk-live-9f8a"), "{sent}");
    stop.cancel();
    assert_eq!(next("a.js", stop).await.unwrap(), None);
    e.act(|r| r.keep_place(&id, "a.js", true)).unwrap();
    assert!(next("a.js", Default::default()).await.is_err());
    e.act(|r| r.set_reach(&id, Reach::Usual)).unwrap();
    assert!(e.close().await);
    away(&d);
}
