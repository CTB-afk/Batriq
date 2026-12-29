//! Specialists, meetings and answers written apart: a team and a single member, a majority against a failing test, and the rounds he set.
mod common;
use batriq_core::model::{Kind, Op, Room, TaskState, Who};
use batriq_core::staff::{Meet, Seat, Staff};
use batriq_engine::{NewRoom, NewTask, TaskAct};
use batriq_runtime::Engine;
use batriq_system::programs::{MemberError, Trouble};
use batriq_system::suites::suites_of;
use common::{Members, World, away, dir, reply};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TEST: &str = "const t=require('node:test'),a=require('node:assert'),fs=require('fs');t('the tax is counted',()=>a.equal(fs.readFileSync('price.txt','utf8').trim(),'11.5'));";
type Seen = Arc<Mutex<Vec<(Who, String)>>>;

/// In a talk two agree and ChatGPT objects each time with something new. Everything else is done as usual.
async fn begin(d: &Path, m: &Members) -> (Engine, Arc<World>, Seen) {
    let (w, seen, n) = (Arc::new(World::default()), Seen::default(), Arc::new(AtomicU32::new(0)));
    let whole = m.answer(Duration::from_millis(5), Seen::default());
    let all = seen.clone();
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        all.lock().unwrap().push((a.who, a.prompt.clone()));
        let p = &a.prompt;
        let i = n.fetch_add(1, Ordering::SeqCst);
        let stand = if a.who == Who::Chatgpt { "معترض" } else { "موافق" };
        let new = format!("سبب{i}أ دليل{i}ب بديل{i}ج خطر{i}د أثر{i}ه نتيجة{i}و مثال{i}ز");
        let text = if p.contains("اكتب محضره") {
            "القرار: نؤجل الإطلاق حتى ينجح الاختبار\nالأدلة:\n- اختبار السعر فشل\nالخلاف: ChatGPT يعترض\nالمخاطر: تأخير يومين".into()
        } else if p.contains("يريد صاحب المشروع إجابة واحدة") {
            "إجابة واحدة من الاثنتين".into()
        } else if p.contains("يجيب غيرك عن السؤال نفسه") {
            format!("إجابة كاملة {new}")
        } else if p.contains("هذا اجتماع دعا له") || p.contains("هذا نقاش بينكم") {
            format!("{new}\nالموقف: {stand}")
        } else if p.contains("الحجم: كبير") || p.contains("«الحجم:") {
            format!("{new}\nالحجم: كبير")
        } else {
            return whole(a);
        };
        Box::pin(async move { reply(text) })
    }));
    *w.picture.lock().unwrap() =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png")).ok();
    let e = common::engine(d, w.clone(), &Who::MEMBERS).await;
    e.act(|r| {
        r.can.try_pages = false;
        r.set_study(false);
    });
    (e, w, seen)
}
fn create(e: &Engine, team: &[Who], folder: Option<&Path>) -> String {
    let folder = folder.map(|f| f.display().to_string());
    let new = NewRoom { title: "مقهى".into(), team: team.to_vec(), folder, ..Default::default() };
    e.act(|r| r.create(new)).unwrap()
}
async fn until(what: &str, e: &Engine, id: &str, f: impl Fn(&Room) -> bool) -> Room {
    let end = Instant::now() + Duration::from_secs(40);
    loop {
        let r = e.see(|r| r.get(id).unwrap().clone());
        if f(&r) {
            return r;
        }
        let t = r.tasks.last().map(|t| (t.status, t.why.clone(), t.turns, t.meet.clone()));
        assert!(
            Instant::now() < end,
            "never {what}: {t:?} {:#?}",
            r.messages
                .iter()
                .rev()
                .take(14)
                .map(|m| batriq_core::text::head(&m.text, 200).to_string())
                .collect::<Vec<_>>()
        );
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
}
fn is(r: &Room, s: TaskState) -> bool {
    r.turn.is_none() && r.side.is_empty() && r.tasks.last().unwrap().status == s
}
fn over(r: &Room) -> bool {
    is(r, TaskState::Done) || is(r, TaskState::Attention)
}
fn work() -> NewTask {
    NewTask { text: "صفحة لمقهى النخلة فيها قائمة".into(), solo: true, ..Default::default() }
}
fn member(m: Who) -> Seat {
    Seat { by: Some(m), ..Default::default() }
}
fn meeting(text: &str, meet: Meet) -> NewTask {
    NewTask { text: text.into(), meet: Some(meet), ..Default::default() }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_majority_does_not_outvote_a_failing_test_and_the_rounds_he_set_are_kept() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("staff");
    let folder = d.join("متجر");
    std::fs::create_dir_all(&folder).unwrap();
    let put = |f: &str, t: &str| std::fs::write(folder.join(f), t).unwrap();
    put("package.json", r#"{"scripts":{"test":"node --test"}}"#);
    put("price.test.js", TEST);
    put("price.txt", "10");
    if suites_of(&folder).list[0].missing.is_some() {
        return;
    }
    let (e, _w, seen) = begin(&d, &m).await;
    let id = create(&e, &Who::MEMBERS, Some(&folder));
    e.act(|r| r.allow_tests(&id, true)).unwrap();
    // two rounds of talk, though ChatGPT would go on for ever
    e.act(|r| r.set_rounds(&id, 2, 0)).unwrap();
    e.act(|r| r.add_task(&id, work())).unwrap();
    let r = until("the end", &e, &id, over).await;
    let t = &r.tasks[0];
    assert_eq!(t.debate.iter().map(|d| d.round).max(), Some(2), "his limit is kept");
    assert!(r.messages.iter().any(|m| m.text.contains("وصلوا لحد الجولات اللي اخترته (2)")));
    // everybody accepted each piece, and the test failed: it is not finished
    assert!(t.goals.iter().filter(|g| !g.fix).all(|g| g.done()));
    assert_eq!(t.status, TaskState::Attention);
    assert!(t.gate.as_ref().unwrap().items.iter().any(|i| i.key == "tests" && i.ok == Some(false)));

    // a meeting about it: two agree and one objects, and the test comes before the vote
    let seats = Who::MEMBERS.map(member).to_vec();
    e.act(|r| r.add_task(&id, meeting("نطلق المتجر الآن؟", Meet { seats, rounds: 2, ..Default::default() }))).unwrap();
    let r = until("the minutes", &e, &id, |r| r.tasks.len() == 2 && over(r)).await;
    let t = &r.tasks[1];
    let k = t.meet.as_ref().unwrap();
    assert_eq!((k.lines.len(), k.lines.iter().map(|l| l.round).max()), (6, Some(2)), "two rounds and no more");
    assert!(k.facts[0].contains("npm test: فشل 1 من 1"), "{:?}", k.facts);
    let n = k.minutes.as_ref().unwrap();
    assert_eq!((n.yes, n.no), (2, 1));
    assert!(n.decided.contains("نؤجل") && n.proofs.len() == 1 && n.risks.len() == 1, "{n:?}");
    assert!(t.goals.is_empty() && t.status == TaskState::Done, "no file is changed");
    {
        let l = seen.lock().unwrap();
        let last = l.iter().rev().find(|x| x.1.contains("اكتب محضره")).unwrap();
        assert!(last.1.contains("تقدَّم على أي تصويت") && last.1.contains("قبل أن ينجح الاختبار الفاشل"));
    }
    assert!(e.close().await);
    drop(e);
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_specialist_gets_his_kind_is_replaced_and_never_does_more_than_he_may() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("staff-work");
    let (e, _w, seen) = begin(&d, &m).await;
    let id = create(&e, &Who::MEMBERS, None);
    let coder = Staff {
        name: "راشد".into(),
        manner: "ما يترك زراً بلا اسم".into(),
        kinds: vec!["pages".into()],
        by: Some(Who::Gemini),
        other: Some(Who::Chatgpt),
        ..Default::default()
    };
    let coder = e.act(|r| r.keep_staff(coder)).unwrap();
    let tester = e.act(|r| r.take_ready("tester", true)).unwrap();
    assert_eq!(e.act(|r| r.take_ready("tester", true)).unwrap(), tester, "pressed twice it is one");
    let two = e.act(|r| r.keep_staff(Staff { name: "راشد".into(), by: Some(Who::Claude), ..Default::default() }));
    assert!(two.is_err(), "one name for one");
    e.act(|r| r.set_works_here(&id, &coder, true)).unwrap();
    e.act(|r| r.set_works_here(&id, &tester, true)).unwrap();
    // his own mind is out: the second one thinks for him
    e.act(|r| r.set_mode(Who::Gemini, batriq_engine::Mode::Account, false)).unwrap();
    e.act(|r| r.add_task(&id, work())).unwrap();
    let r = until("the end", &e, &id, over).await;
    let t = &r.tasks[0];
    let page = t.goals.iter().find(|g| g.path().ends_with(".html")).unwrap();
    assert_eq!(page.staff.as_deref(), Some(coder.as_str()));
    assert_eq!(page.by, Some(Who::Gemini));
    assert!(t.goals.iter().filter(|g| !g.path().ends_with(".html")).all(|g| g.staff.is_none()));
    let told = |w: &str| seen.lock().unwrap().iter().any(|x| x.1.starts_with("تعمل في هذا الدور") && x.1.contains(w));
    assert!(told("ما يترك زراً بلا اسم") && told("مختبِر"), "each speaks as himself");
    // a reviewer is not given a file, and the engine says so whatever the window shows
    e.act(|r| r.add_task(&id, NewTask { text: "صفحة ثانية للحجز".into(), preview: true, ..Default::default() }))
        .unwrap();
    let r = until("a plan", &e, &id, |r| r.tasks.len() == 2 && is(r, TaskState::Approve)).await;
    let (task, goal) = (r.tasks[1].id.clone(), r.tasks[1].goals.iter().find(|g| !g.image()).unwrap().id.clone());
    let give = |s: &str| TaskAct::Give { goal: goal.clone(), staff: Some(s.into()) };
    let no = e.act(|r| r.act(&id, &task, give(&tester))).unwrap_err();
    assert!(no.text.contains("يراجع فقط"), "{}", no.text);
    e.act(|r| r.act(&id, &task, give(&coder))).unwrap();
    let r = e.see(|r| r.get(&id).unwrap().clone());
    let g = r.tasks[1].goals.iter().find(|g| g.id == goal).unwrap();
    assert!(g.named && g.staff.as_deref() == Some(coder.as_str()) && g.member == Some(Who::Gemini));
    // taken away from him after that: his pieces stop at the door
    let mut s = e.see(|r| r.one_of(&coder).unwrap().clone());
    s.rules.insert(Op::Write, batriq_core::model::Rule::Never);
    e.act(|r| r.keep_staff(s)).unwrap();
    e.act(|r| r.act(&id, &task, TaskAct::Approve)).unwrap();
    let stuck = |r: &Room| r.tasks[1].goals.iter().any(|g| g.id == goal && g.why.contains("ما عند"));
    until("stopped at the door", &e, &id, stuck).await;
    // gone: what it made stays, and the project does not name it any more
    e.act(|r| r.drop_staff(&coder));
    let r = e.see(|r| r.get(&id).unwrap().clone());
    assert_eq!((r.staff.clone(), r.tasks[0].goals.iter().filter(|g| g.done()).count() > 0), (vec![tester], true));
    // how each did is counted from what another looked at
    let marks = e.see(|r| r.marks());
    let his = marks.iter().find(|m| m.staff.as_deref() == Some(coder.as_str())).unwrap();
    assert_eq!((his.by, his.kind), (Some(Who::Gemini), "صفحات"));
    assert!(e.close().await);
    drop(e);
    away(&d);
}

#[tokio::test(flavor = "multi_thread")]
async fn answers_written_apart_are_compared_without_names_and_one_alone_works_too() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let d = dir("staff-apart");
    let (e, _w, seen) = begin(&d, &m).await;
    let id = create(&e, &Who::MEMBERS, None);
    let two = || vec![member(Who::Claude), member(Who::Chatgpt)];
    let rival = |seats| Meet { seats, rival: true, blind: true, rounds: 4, ..Default::default() };
    let none = e.act(|r| r.add_task(&id, meeting("س", rival(vec![member(Who::Claude), member(Who::Claude)]))));
    assert!(none.is_err(), "one cannot be compared with himself");
    e.act(|r| r.add_task(&id, meeting("أي قاعدة بيانات أستخدم؟", rival(two())))).unwrap();
    let r = until("his choice", &e, &id, |r| is(r, TaskState::Approve)).await;
    let t = &r.tasks[0];
    let k = t.meet.clone().unwrap();
    assert!(k.hidden() && k.lines.len() == 2 && k.order.len() == 2, "{k:?}");
    let texts: Vec<&str> = k.lines.iter().map(|l| l.text.as_str()).collect();
    assert!(!r.messages.iter().any(|m| texts.contains(&m.text.as_str())), "nothing in the talk tells whose it is");
    for (_, p) in seen.lock().unwrap().iter() {
        assert!(!texts.iter().any(|t| p.contains(t)), "nobody saw another's answer");
    }
    // going on without choosing changes nothing
    e.act(|r| r.act(&id, &t.id, TaskAct::Approve)).unwrap();
    until("still his choice", &e, &id, |r| is(r, TaskState::Approve)).await;
    let seat = k.order[1];
    e.act(|r| r.act(&id, &t.id, TaskAct::Pick(Some(seat)))).unwrap();
    let r = until("chosen", &e, &id, |r| is(r, TaskState::Done)).await;
    let k = r.tasks[0].meet.as_ref().unwrap();
    assert!(k.pick == Some(seat) && !k.hidden());
    assert_eq!(r.tasks[0].report, k.lines.iter().find(|l| l.seat == seat).unwrap().text);
    assert!(e.act(|r| r.act(&id, &t.id, TaskAct::Pick(Some(seat)))).is_err(), "chosen once");
    e.act(|r| r.act(&id, &t.id, TaskAct::Like(Some(true)))).unwrap();
    assert_eq!(e.see(|r| r.get(&id).unwrap().tasks[0].liked), Some(true));

    // or they make one of both
    e.act(|r| r.add_task(&id, meeting("وأي استضافة؟", rival(two())))).unwrap();
    let r = until("his second choice", &e, &id, |r| r.tasks.len() == 2 && is(r, TaskState::Approve)).await;
    let second = r.tasks[1].id.clone();
    e.act(|r| r.act(&id, &second, TaskAct::Pick(None))).unwrap();
    let r = until("one of both", &e, &id, |r| is(r, TaskState::Done)).await;
    assert_eq!(r.tasks[1].report, "إجابة واحدة من الاثنتين");

    // a member alone does a whole task, and nobody else is asked
    let alone = create(&e, &[Who::Gemini], None);
    seen.lock().unwrap().clear();
    e.act(|r| r.add_task(&alone, work())).unwrap();
    let r = until("alone to the end", &e, &alone, over).await;
    assert!(r.tasks[0].goals.iter().any(|g| g.done()) && r.tasks[0].debate.is_empty());
    assert!(seen.lock().unwrap().iter().all(|x| x.0 == Who::Gemini));
    assert!(r.waiting.iter().all(|q| q.kind != Kind::Opinion));
    assert!(e.close().await);
    drop(e);
    away(&d);
}

/// One of the two has no program here: the other goes on to the end without waiting for him, and the owner is told that nobody else checked it.
#[tokio::test(flavor = "multi_thread")]
async fn a_member_whose_program_is_missing_is_not_waited_for() {
    let Some(m) = Members::open() else { return eprintln!("needs node") };
    let d = dir("staff-missing");
    let (e, w, _seen) = begin(&d, &m).await;
    let usual = w.answer.lock().unwrap().take().unwrap();
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        if a.who != Who::Claude {
            return usual(a);
        }
        Box::pin(async {
            Err(MemberError::new("برنامج Claude Code غير موجود على هذا الجهاز.", Trouble::Login))
        })
    }));
    let id = create(&e, &[Who::Claude, Who::Gemini], None);
    e.act(|r| r.add_task(&id, work())).unwrap();
    let r = until("the end without him", &e, &id, over).await;
    assert!(r.tasks[0].goals.iter().any(|g| g.done()) && !r.tasks[0].report.is_empty());
    assert!(
        r.messages.iter().any(|m| m.text.contains("ما راجعه إلا كاتبه: Gemini")),
        "it is told that he checked his own"
    );
    assert!(e.close().await);
    drop(e);
    away(&d);
}

/// A plan with files the app does not write: he is told which and why, repairs only those, and what still cannot be written is left out. Nobody else is asked for it.
#[tokio::test(flavor = "multi_thread")]
async fn a_plan_with_files_nobody_can_write_is_repaired_and_not_thrown_away() {
    let Some(m) = Members::open() else { return eprintln!("needs node") };
    let d = dir("staff-plan");
    let (e, w, _seen) = begin(&d, &m).await;
    let usual = w.answer.lock().unwrap().take().unwrap();
    let mended: Arc<Mutex<Vec<String>>> = Arc::default();
    let sent = mended.clone();
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        let again = a.prompt.starts_with("ردك التالي سليم إلا في مواضع");
        if !again && !a.prompt.contains("أنت قائد هذا الطلب") {
            return usual(a);
        }
        if again {
            sent.lock().unwrap().push(a.prompt.clone());
        }
        let mut goals = vec![
            serde_json::json!({ "member": "gemini", "title": "القائمة", "file": "index.html", "covers": (1..=50).collect::<Vec<_>>(), "check": ["كاملة"] }),
        ];
        goals.push(serde_json::json!({ "member": "claude", "title": "التشغيل", "file": "start.cmd", "check": ["يعمل"], "needs": [1] }));
        if !again {
            goals.push(
                serde_json::json!({ "member": "claude", "title": "التجاهل", "file": ".gitignore", "check": ["موجود"] }),
            );
        }
        let text = serde_json::json!({ "summary": "قائمة", "goals": goals }).to_string();
        Box::pin(async move { reply(text) })
    }));
    let id = create(&e, &[Who::Claude, Who::Gemini], None);
    e.act(|r| r.add_task(&id, work())).unwrap();
    let r = until("a plan", &e, &id, |r| !r.tasks[0].goals.is_empty()).await;
    let said: Vec<&str> = r.messages.iter().map(|m| m.text.as_str()).collect();
    let l = mended.lock().unwrap().clone();
    assert_eq!(l.len(), 1, "{said:?}");
    assert!(l[0].contains("start.cmd") && l[0].contains(".gitignore") && l[0].contains("الهدف 3"), "{}", l[0]);
    assert!(r.tasks[0].goals.iter().all(|g| g.file.as_deref() != Some("start.cmd")));
    assert!(said.iter().any(|t| t.starts_with("شلت من الخطة") && t.contains("start.cmd")), "{said:?}");
    assert!(!said.iter().any(|t| t.contains("مرتين")), "nobody takes his place: {said:?}");
    assert!(e.close().await);
    drop(e);
    away(&d);
}

/// One of them has no pictures left: he is asked once, the other draws, and the page never waited for them.
#[tokio::test(flavor = "multi_thread")]
async fn used_up_pictures_go_to_who_can_still_draw_and_hold_nobody_up() {
    let Some(m) = Members::open() else { return eprintln!("needs node") };
    for (name, other) in [("staff-dry", true), ("staff-dry-alone", false)] {
        let d = dir(name);
        let (e, w, _seen) = begin(&d, &m).await;
        *w.dry.lock().unwrap() = vec![Who::Gemini];
        let shot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png");
        *w.picture.lock().unwrap() = Some(std::fs::read(shot).unwrap());
        let usual = w.answer.lock().unwrap().take().unwrap();
        *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
            if !a.prompt.contains("أنت قائد هذا الطلب") {
                return usual(a);
            }
            let image = |n: &str| serde_json::json!({ "member": "gemini", "type": "image", "title": n, "file": format!("img/{n}"), "check": ["واضحة"] });
            let goals = vec![
                serde_json::json!({ "member": "claude", "title": "الشكل", "file": "style.css", "check": ["واضح"] }),
                serde_json::json!({ "member": "claude", "title": "الأصناف", "file": "menu.js", "check": ["كاملة"] }),
                image("one"),
                image("two"),
                serde_json::json!({ "member": "claude", "title": "القائمة", "file": "index.html", "covers": (1..=50).collect::<Vec<_>>(), "check": ["كاملة"] }),
            ];
            let text = serde_json::json!({ "summary": "قائمة", "goals": goals }).to_string();
            Box::pin(async move { reply(text) })
        }));
        let team = if other { Who::MEMBERS.to_vec() } else { vec![Who::Claude, Who::Gemini] };
        let id = create(&e, &team, None);
        e.act(|r| r.add_task(&id, work())).unwrap();
        let page = |r: &Room| r.tasks[0].goals.iter().any(|g| g.file.as_deref() == Some("index.html") && g.done());
        let r = until("the page", &e, &id, page).await;
        let said: Vec<&str> = r.messages.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(said.iter().filter(|t| t.contains("يرجع يرسم")).count(), 1, "{said:?}");
        let r = if other {
            until("the pictures", &e, &id, |r| r.tasks[0].goals.iter().filter(|g| g.image()).all(|g| g.draft.is_some()))
                .await
        } else {
            until("a rest", &e, &id, |r| r.tasks[0].resume_at.is_some()).await
        };
        let l = w.painted.lock().unwrap().clone();
        assert!(l.iter().filter(|m| **m == Who::Gemini).count() <= 2, "{l:?}");
        assert_eq!(l.contains(&Who::Chatgpt), other, "{l:?}");
        if !other {
            assert!(r.tasks[0].why.starts_with("باقي الصور فقط"), "{}", r.tasks[0].why);
        }
        assert!(e.close().await);
        drop(e);
        away(&d);
    }
}

/// What is already in the project comes from the app, whole and at once: nobody is asked to copy it.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_is_there_is_read_and_not_copied_by_a_teammate() {
    let Some(m) = Members::open() else { return eprintln!("needs node") };
    let d = dir("staff-read");
    let folder = d.join("project");
    std::fs::create_dir_all(&folder).unwrap();
    let long: String = (0..9000).map(|i| format!("السطر {i}\n")).collect();
    std::fs::write(folder.join("server.txt"), &long).unwrap();
    let (e, w, _seen) = begin(&d, &m).await;
    let usual = w.answer.lock().unwrap().take().unwrap();
    let sent: Arc<Mutex<Vec<String>>> = Arc::default();
    let all = sent.clone();
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        if a.prompt.contains("أنت قائد هذا الطلب") {
            let page = serde_json::json!({ "member": "claude", "title": "القائمة", "file": "menu.js", "covers": (1..=50).collect::<Vec<_>>(), "check": ["كاملة"] });
            let text = serde_json::json!({ "summary": "قائمة", "goals": [page] }).to_string();
            return Box::pin(async move { reply(text) });
        }
        if a.prompt.contains("<<<FILE menu.js>>>") {
            let mut l = all.lock().unwrap();
            l.push(a.prompt.clone());
            if l.len() == 1 {
                return Box::pin(async { reply("<<<ASK>>>\n{\"type\":\"read\",\"file\":\"server.txt\"}\n<<<END>>>") });
            }
        }
        usual(a)
    }));
    let id = create(&e, &[Who::Claude, Who::Gemini], Some(&folder));
    e.act(|r| r.add_task(&id, work())).unwrap();
    let r = until("the file", &e, &id, |r| r.tasks[0].goals.first().is_some_and(|g| g.draft.is_some())).await;
    let l = sent.lock().unwrap().clone();
    assert!(
        l.len() >= 2 && l[1].contains("السطر 0\n") && l[1].contains("السطر 4500\n") && l[1].contains("السطر 8999"),
        "{}",
        l.len()
    );
    assert!(r.tasks[0].goals.len() == 1 && r.tasks[0].goals[0].reads == ["server.txt"]);
    assert!(e.close().await);
    drop(e);
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn code_nobody_was_asked_for_is_written_and_a_long_file_is_changed_by_its_parts() {
    let Some(m) = Members::open() else { return eprintln!("needs node") };
    let d = dir("staff-long");
    let folder = d.join("project");
    std::fs::create_dir_all(&folder).unwrap();
    let (e, w, _seen) = begin(&d, &m).await;
    let usual = w.answer.lock().unwrap().take().unwrap();
    let (wrote, judged) = (Arc::new(Mutex::new(Vec::<String>::new())), Arc::new(Mutex::new(Vec::<String>::new())));
    let (a1, a2) = (wrote.clone(), judged.clone());
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        let say = |t: String| -> batriq_runtime::Soon<Result<batriq_system::programs::Reply, MemberError>> {
            Box::pin(async move { reply(t) })
        };
        let p = &a.prompt;
        if p.contains("أنت قائد هذا الطلب") {
            let page = serde_json::json!({ "member": "claude", "title": "الصفحة", "file": "public/index.html", "covers": (1..=50).collect::<Vec<_>>(), "check": ["كاملة"] });
            return say(serde_json::json!({ "summary": "صفحة", "goals": [page] }).to_string());
        }
        if p.contains("<<<FILE public/index.html>>>") {
            return say("<<<FILE public/index.html>>>\n<!doctype html><html><head><title>x</title></head><body><p>قائمة</p><script type=\"module\" src=\"/app.js\"></script></body></html>\n<<<END>>>".into());
        }
        if p.contains("<<<FILE public/app.js>>>") {
            let mut l = a1.lock().unwrap();
            l.push(p.clone());
            if l.len() == 1 {
                let long: String = (0..9000).map(|i| format!("const line{i} = {i};\n")).collect();
                return say(format!("<<<FILE public/app.js>>>\n{long}const last = 'old';\n<<<END>>>"));
            }
            return say(
                "<<<EDIT public/app.js>>>\n<<<OLD>>>\nconst last = 'old';\n<<<NEW>>>\nconst last = 'new';\n<<<END>>>"
                    .into(),
            );
        }
        if p.contains("<material name=\"public/app.js\">") && p.contains("احكم على كل شرط وحده") {
            let mut l = a2.lock().unwrap();
            l.push(p.clone());
            let ok = l.len() > 1;
            let bad: Vec<&str> = if ok { vec![] } else { vec!["آخر سطر قديم: اجعله new."] };
            let check = serde_json::json!({ "ok": ok, "note": "رأيته" });
            return say(
                serde_json::json!({ "seen": true, "checks": [check.clone(), check], "problems": bad, "comment": "تم" })
                    .to_string(),
            );
        }
        usual(a)
    }));
    let id = create(&e, &[Who::Claude, Who::Gemini], Some(&folder));
    e.act(|r| r.add_task(&id, work())).unwrap();
    let added = |r: &Room| r.tasks[0].goals.iter().any(|g| g.file.as_deref() == Some("public/app.js") && g.done());
    let r = until("the missing code", &e, &id, added).await;
    let (wrote, judged) = (wrote.lock().unwrap().clone(), judged.lock().unwrap().clone());
    assert!(wrote[0].contains("<material name=\"public/index.html\">"), "he sees the page that starts it");
    assert_eq!((wrote.len(), judged.len()), (2, 2));
    assert!(
        judged[0].contains("const line8999 = 8999;") && judged[0].contains("const last = 'old';"),
        "all of it is judged"
    );
    assert!(wrote[1].contains("الملف طويل") && wrote[1].contains("const line8999 = 8999;"));
    let now = std::fs::read_to_string(folder.join("public/app.js")).unwrap();
    assert!(
        now.contains("const line0 = 0;")
            && now.contains("const line4500 = 4500;")
            && now.contains("const last = 'new';")
    );
    assert_eq!(r.tasks[0].goals.iter().filter(|g| g.file.as_deref() == Some("public/app.js")).count(), 1);
    assert!(e.close().await);
    drop(e);
    away(&d);
}

/// Whoever has nothing to do begins on code whose parts are written and still under review, with that draft in front of him. Its own review, and the tests, wait for what was accepted.
#[tokio::test(flavor = "multi_thread")]
async fn nobody_waits_for_a_review_to_begin_the_next_piece() {
    let Some(m) = Members::open() else { return eprintln!("needs node") };
    let d = dir("staff-early");
    let folder = d.join("project");
    std::fs::create_dir_all(&folder).unwrap();
    let (e, w, _seen) = begin(&d, &m).await;
    let usual = w.answer.lock().unwrap().take().unwrap();
    let told: Arc<Mutex<Vec<(&'static str, String)>>> = Default::default();
    let log = told.clone();
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        let say = |t: String| -> batriq_runtime::Soon<Result<batriq_system::programs::Reply, MemberError>> {
            Box::pin(async move { reply(t) })
        };
        let p = &a.prompt;
        let mark = |s: &'static str| log.lock().unwrap().push((s, p.clone()));
        if p.contains("أنت قائد هذا الطلب") {
            let g = |who: &str, title: &str, file: &str, needs: Vec<u32>| serde_json::json!({ "member": who, "title": title, "file": file, "needs": needs, "covers": (1..=50).collect::<Vec<_>>(), "check": ["كاملة"] });
            let goals = [
                g("claude", "الأساس", "src/base.js", vec![]),
                g("gemini", "الصفحة", "src/page.js", vec![1]),
                g("gemini", "الدليل", "README.md", vec![1]),
            ];
            return say(serde_json::json!({ "summary": "برنامج", "goals": goals }).to_string());
        }
        for (f, name, text) in [
            ("src/base.js", "base", "export const sum = (a, b) => a + b;"),
            ("src/page.js", "page", "import { sum } from './base.js';\nexport const two = sum(1, 1);"),
            ("README.md", "guide", "# الدليل"),
        ] {
            if p.contains(&format!("<<<FILE {f}>>>")) {
                mark(name);
                return say(format!("<<<FILE {f}>>>\n{text}\n<<<END>>>"));
            }
            // what is judged comes first, and what it is compared with after it
            let of = |f: &str| p.find(&format!("<material name=\"{f}\">")).unwrap_or(usize::MAX);
            let judged = ["src/base.js", "src/page.js", "README.md"].into_iter().min_by_key(|f| of(f));
            if p.contains("احكم على كل شرط وحده") && judged == Some(f) {
                mark(match name {
                    "base" => "base judged",
                    "page" => "page judged",
                    _ => "guide judged",
                });
                let slow = name == "base";
                let c = serde_json::json!({ "ok": true, "note": "رأيته" });
                let t = serde_json::json!({ "seen": true, "checks": [c], "problems": [], "comment": "تم" }).to_string();
                return Box::pin(async move {
                    if slow {
                        tokio::time::sleep(std::time::Duration::from_millis(900)).await;
                    }
                    reply(t)
                });
            }
        }
        usual(a)
    }));
    let id = create(&e, &[Who::Claude, Who::Chatgpt, Who::Gemini], Some(&folder));
    e.act(|r| r.add_task(&id, work())).unwrap();
    let all = |r: &Room| r.tasks[0].goals.len() >= 3 && r.tasks[0].goals.iter().all(|g| g.done());
    let r = until("all three", &e, &id, all).await;
    let l = told.lock().unwrap().clone();
    let at = |w: &str| {
        l.iter()
            .position(|x| x.0 == w)
            .unwrap_or_else(|| panic!("{w}: {:?}", l.iter().map(|x| x.0).collect::<Vec<_>>()))
    };
    assert!(
        l[at("page")].1.contains("وهي عند المراجع الآن") && l[at("page")].1.contains("export const sum"),
        "he builds on the draft"
    );
    assert!(!l[at("guide")].1.contains("وهي عند المراجع الآن"), "the guide is about what was accepted");
    assert!(!l[at("page judged")].1.contains("وهي عند المراجع الآن") && at("base judged") < at("page judged"));
    let c = |k: &str| r.tasks[0].goals.iter().find(|g| g.file.as_deref() == Some(k)).unwrap().clone();
    assert!(c("src/page.js").done());
    // the reviewer of a page begun from a draft is a second pair of eyes
    assert!(c("src/page.js").checked_by.is_some());
    assert!(e.close().await);
    drop(e);
    away(&d);
}

/// The basics of each kind of file come from the library at once, what a piece says it needs is looked for in all of it, and what the library has nothing for is told once without stopping anybody.
#[tokio::test(flavor = "multi_thread")]
async fn each_piece_gets_its_skill_and_a_missing_one_is_told() {
    let Some(m) = Members::open() else { return eprintln!("needs node") };
    let d = dir("staff-skills");
    let folder = d.join("project");
    std::fs::create_dir_all(&folder).unwrap();
    let (e, w, _seen) = begin(&d, &m).await;
    let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../seed");
    let shelf = batriq_core::shelf::Shelf::new(d.join("shelf"), Some(seed.into()), &serde_json::Value::Null);
    e.act(|r| r.change_shelf(|s| *s = shelf));
    let usual = w.answer.lock().unwrap().take().unwrap();
    let told: Arc<Mutex<Vec<(String, String)>>> = Default::default();
    let log = told.clone();
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        let say = |t: String| -> batriq_runtime::Soon<Result<batriq_system::programs::Reply, MemberError>> {
            Box::pin(async move { reply(t) })
        };
        let p = &a.prompt;
        if p.contains("أنت قائد هذا الطلب") {
            let g = |title: &str, file: &str, expert: &str| serde_json::json!({ "member": "claude", "title": title, "file": file, "expert": expert, "covers": (1..=50).collect::<Vec<_>>(), "check": ["كاملة"] });
            let goals = [
                g("الدفع", "public/checkout.js", "checkout form validation"),
                g("القاعدة", "src/db.js", ""),
                g("الصقور", "src/falcons.js", "falconry training"),
            ];
            return say(serde_json::json!({ "summary": "متجر", "goals": goals }).to_string());
        }
        for f in ["public/checkout.js", "src/db.js", "src/falcons.js"] {
            if p.contains(&format!("<<<FILE {f}>>>")) {
                log.lock().unwrap().push((f.into(), p.clone()));
                return say(format!("<<<FILE {f}>>>\nexport const x = 1;\n<<<END>>>"));
            }
        }
        if p.contains("احكم على كل شرط وحده") {
            let c = serde_json::json!({ "ok": true, "note": "رأيته" });
            return say(serde_json::json!({ "seen": true, "checks": [c], "problems": [], "comment": "تم" }).to_string());
        }
        usual(a)
    }));
    let id = create(&e, &[Who::Claude, Who::Gemini], Some(&folder));
    e.act(|r| r.add_task(&id, work())).unwrap();
    let all = |r: &Room| r.tasks[0].goals.len() >= 3 && r.tasks[0].goals.iter().all(|g| g.done());
    let r = until("all three", &e, &id, all).await;
    let task = &r.tasks[0];
    let names = |file: &str| -> Vec<String> {
        let g = task.goals.iter().find(|g| g.path() == file).unwrap();
        let l = task.skills.as_ref().unwrap();
        g.skills.iter().map(|s| l[s[1..].parse::<usize>().unwrap() - 1].id.clone()).collect()
    };
    let (pay, db, birds) = (names("public/checkout.js"), names("src/db.js"), names("src/falcons.js"));
    assert!(
        pay.iter().any(|x| x.contains("ui-ux-pro-max")) && pay.iter().any(|x| x.contains("forms-and-checkout-ux")),
        "{pay:?}"
    );
    assert!(db.iter().any(|x| x.contains("database-design")) && !db.iter().any(|x| x.contains("ui-ux")), "{db:?}");
    // what was chosen for the whole work is for all of them, and what was added for one piece is for that one
    let others = ["ui-ux-pro-max", "forms-and-checkout-ux", "database-design"];
    assert!(!birds.iter().any(|x| others.iter().any(|o| x.contains(o))), "{birds:?}");
    assert!(pay[0].contains("ui-ux-pro-max") && pay.ends_with(&birds), "his own first, then the common ones: {pay:?}");
    let missing: Vec<&str> =
        r.messages.iter().filter(|m| m.text.contains("ما عندي في المكتبة")).map(|m| m.text.as_str()).collect();
    assert_eq!(missing.len(), 1, "said once");
    assert!(
        missing[0].contains("falconry training") && !missing[0].contains("checkout form validation"),
        "{}",
        missing[0]
    );
    let l = told.lock().unwrap().clone();
    let of = |f: &str| l.iter().find(|x| x.0 == f).unwrap().1.clone();
    let named = |f: &str| {
        of(f).contains(
            &task.skills.as_ref().unwrap().iter().find(|x| x.id.contains("forms-and-checkout-ux")).unwrap().name,
        )
    };
    assert!(
        of("public/checkout.js").matches("<outside_text>").count() >= 2
            && named("public/checkout.js")
            && !named("src/falcons.js")
    );
    assert!(e.close().await);
    drop(e);
    away(&d);
}

/// A plan that comes with the first opinion numbers the skills by the list it was shown. What it chose for a piece is what that piece reads, and nothing gets lost when the app adds one of its own.
#[tokio::test(flavor = "multi_thread")]
async fn a_skill_chosen_with_the_first_opinion_reaches_its_piece() {
    let Some(m) = Members::open() else { return eprintln!("needs node") };
    let d = dir("staff-chosen");
    let folder = d.join("project");
    std::fs::create_dir_all(&folder).unwrap();
    let (e, w, _seen) = begin(&d, &m).await;
    let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../seed");
    let shelf = batriq_core::shelf::Shelf::new(d.join("shelf"), Some(seed.into()), &serde_json::Value::Null);
    e.act(|r| r.change_shelf(|s| *s = shelf));
    let usual = w.answer.lock().unwrap().take().unwrap();
    let chosen: Arc<Mutex<String>> = Default::default();
    let log = chosen.clone();
    *w.answer.lock().unwrap() = Some(Arc::new(move |a| {
        let say = |t: String| -> batriq_runtime::Soon<Result<batriq_system::programs::Reply, MemberError>> {
            Box::pin(async move { reply(t) })
        };
        let p = &a.prompt;
        if p.contains("<<<START>>>") && p.contains("«الحجم:") {
            let name = p.lines().find_map(|l| l.strip_prefix("S3. ")?.split(": ").next().map(String::from));
            *log.lock().unwrap() = name.expect("three skills to choose from");
            let g = |file: &str, skills: &[&str]| serde_json::json!({ "member": "claude", "title": file, "file": file, "skills": skills, "covers": [1], "check": ["كاملة"] });
            let all = serde_json::json!({ "requirements": [{ "text": "صفحة لمقهى النخلة", "from": "user", "said": "صفحة لمقهى النخلة" }], "skills": [{ "id": "S3", "why": "يحتاجها" }], "look": [], "summary": "صفحة", "goals": [g("index.html", &["S3"]), g("menu.js", &[])] });
            return say(format!(
                "رأيي أن نبدأ.\nالمهارات المطلوبة: page design\nالحجم: متوسط\n<<<START>>>\n{all}\n<<<END>>>"
            ));
        }
        usual(a)
    }));
    let id = create(&e, &[Who::Claude, Who::Gemini], Some(&folder));
    e.act(|r| r.add_task(&id, work())).unwrap();
    let r = until("a plan", &e, &id, |r| r.tasks[0].goals.len() == 2).await;
    let task = &r.tasks[0];
    let l = task.skills.as_ref().unwrap();
    let names = |file: &str| -> Vec<String> {
        let g = task.goals.iter().find(|g| g.path() == file).unwrap();
        g.skills.iter().map(|s| l[s[1..].parse::<usize>().unwrap() - 1].name.clone()).collect()
    };
    let want = chosen.lock().unwrap().clone();
    assert!(names("index.html").contains(&want), "{want}: {:?}", names("index.html"));
    assert!(!names("menu.js").contains(&want), "what was chosen for the page is not for the other file");
    assert!(e.close().await);
    drop(e);
    away(&d);
}
