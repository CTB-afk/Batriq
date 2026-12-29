//! The members are told the same words as before. The expected ones were recorded from the first version in December 2026.
use batriq_core::model::{Goal, Limit, Message, Task, Who};
use batriq_core::prompts::{self, Aid, Check, Choice, Decide, Desk, Edit, Files, First, Item, Report, Work};
use serde::Deserialize;
use serde_json::Value;

#[path = "golden/cuts.rs"]
mod cuts;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Case {
    turn: String,
    mark: String,
    desk: Desk,
    id: Option<Who>,
    task: Task,
    tasks: Vec<Task>,
    goal: String,
    messages: Vec<Message>,
    image: Option<String>,
    back: bool,
    angles: Vec<String>,
    skill: bool,
    look: bool,
    size: bool,
    web: bool,
    menu: Vec<Choice>,
    limits: Vec<Limit>,
    files: Files,
    last: bool,
    deep: bool,
    ask: bool,
    revise: bool,
    items: Vec<Item>,
    previous: Option<String>,
    pictures: Vec<String>,
    manual: bool,
    awaited: Vec<String>,
    got: Vec<String>,
    can_ask: bool,
    tried: bool,
    content: Option<String>,
    #[serde(rename = "self")]
    own: bool,
    names: Vec<String>,
    also: Vec<Item>,
    near: Vec<Item>,
    more: bool,
    edits: Vec<Edit>,
    code: Option<String>,
    cites: String,
    again: Value,
    may: bool,
    here: bool,
    wide: bool,
    run: bool,
    ids: Vec<u32>,
    left: usize,
}
fn mark(s: &str) -> String {
    batriq_core::keep::hex(s.as_bytes())[..24].to_string()
}
fn said(c: &Case, aids: &[Aid]) -> prompts::Words {
    let (d, id, t) = (&c.desk, c.id.unwrap_or(Who::Claude), &c.task);
    let content = c.content.as_deref();
    let none = Goal::default();
    let g = t.goal(&c.goal).unwrap_or(&none);
    match c.turn.as_str() {
        "chat" => prompts::chat(d, id, &c.messages, c.image.as_deref(), c.back),
        "study" => prompts::study(d, id, t, &c.angles, c.skill, c.look),
        "opinion" => {
            let first = First { files: c.files.clone(), size: c.size, web: c.web, menu: &c.menu, limits: &c.limits };
            prompts::opinion(d, id, t, &first)
        }
        "debate" => prompts::debate(d, id, t, c.last, c.deep),
        "review" => prompts::review(d, id, t, aids),
        "kit" => prompts::kit(d, id, t, aids),
        "spec" => prompts::spec(d, id, t, &c.files, c.ask, &c.menu, &c.limits),
        "plan" => prompts::plan(d, id, t, &c.files, aids, c.revise),
        "work" => {
            let got: Vec<&Goal> = c.got.iter().filter_map(|id| t.goal(id)).collect();
            let o = Work {
                items: &c.items,
                previous: c.previous.as_deref(),
                pictures: &c.pictures,
                manual: c.manual,
                awaited: &c.awaited,
                got: &got,
                can_ask: c.can_ask,
                tried: c.tried,
                aids,
            };
            prompts::work(d, id, t, g, &o)
        }
        "draw" => prompts::draw(t, g, aids),
        "check" => {
            let (code, cites) = (c.code.as_deref(), c.cites.as_str());
            let o = Check {
                content,
                own: c.own,
                files: &c.names,
                also: &c.also,
                near: &c.near,
                more: c.more,
                edits: &c.edits,
                aids,
                code,
                cites,
            };
            prompts::check(d, id, t, g, &o)
        }
        "report" => {
            let o = Report {
                items: &c.items,
                last: c.last,
                files: &c.names,
                wide: c.wide,
                limits: &c.limits,
                run: c.run,
                edits: &c.edits,
                aids,
            };
            prompts::report(d, id, t, &o)
        }
        "second" => {
            let again: Vec<u32> = serde_json::from_value(c.again.clone()).unwrap();
            prompts::second(d, id, t, &c.items, &c.ids, &again, &c.edits)
        }
        "next" => prompts::next(d, id, &c.tasks, &c.files, &c.items, c.left),
        "decide" => prompts::decide(d, id, t, g, &Decide { content, again: c.again == true, may: c.may, here: c.here }),
        "reshape" => prompts::reshape(content.unwrap_or(""), c.image.as_deref().unwrap_or("")),
        other => panic!("no such turn: {other}"),
    }
}
#[test]
fn the_same_words() {
    let raw: Vec<Value> = serde_json::from_str(include_str!("golden/prompts.json")).unwrap();
    let (mut wrong, all) = (vec![], raw.len());
    for (i, v) in raw.into_iter().enumerate() {
        let aids: Vec<Aid> = v["task"]["skills"]
            .as_array()
            .map(|l| l.iter().map(|x| serde_json::from_value(x.clone()).unwrap()).collect())
            .unwrap_or_default();
        let c: Case = serde_json::from_value(v).unwrap_or_else(|e| panic!("case {i}: {e}"));
        // since the recording a reviewer gets only the lines about the piece out of a long file beside it: its own test holds that
        if c.turn == "check" && c.near.iter().any(|f| f.text.chars().count() > 12_000) {
            continue;
        }
        // a plan is put right by its changes, and is no longer asked for whole again: its own test holds that
        if c.turn == "plan" && c.revise {
            continue;
        }
        // and a piece the plan gave no skill, beside others that have theirs, is not sent all of them
        let goal = serde_json::to_value(&c.goal).unwrap_or_default();
        let none = |g: &Value| g["skills"].as_array().is_none_or(|l| l.is_empty());
        let others =
            serde_json::to_value(&c.task).unwrap_or_default()["goals"].as_array().is_some_and(|l| !l.iter().all(none));
        if !aids.is_empty() && matches!(c.turn.as_str(), "work" | "check") && none(&goal) && others {
            continue;
        }
        let text = said(&c, &aids).unwrap_or_else(|e| format!("FAILED {e:#}"));
        let text = cuts::before(text);
        if mark(&text) != c.mark {
            wrong.push(format!("{i} {}\n  now: {:?}", c.turn, text.chars().take(400).collect::<String>()));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {all} differ\n{}",
        wrong.len(),
        wrong.iter().take(6).cloned().collect::<Vec<_>>().join("\n")
    );
}
#[test]
fn a_test_that_failed_is_told_to_whoever_audits() {
    let t: Task = serde_json::from_value(serde_json::json!({ "id": "t", "text": "صفحة", "tested": { "made": 1, "runs": [
        { "command": "npm test", "ok": false, "passed": 5, "failed": 1, "said": "expected: 11.5" }, { "command": "cargo test", "said": "Rust غير موجود" }, { "command": "go test ./...", "ok": true, "passed": 3 }] } })).unwrap();
    let o = Report { items: &[], last: false, files: &[], wide: true, limits: &[], run: false, edits: &[], aids: &[] };
    let text = prompts::report(&Desk::default(), Who::Claude, &t, &o).unwrap();
    for w in ["npm test: فشلت (1)", "expected: 11.5", "cargo test: ما انشغلت. Rust غير موجود", "go test ./...: نجحت"]
    {
        assert!(text.contains(w), "{w}\n{text}");
    }
}

/// The writer of a file has the whole of what it is built on, as its reviewer does, and only a part of what merely lies beside it.
#[test]
fn whoever_writes_a_file_reads_all_of_what_it_is_built_on() {
    let long =
        |w: &str| (0..900).map(|i| format!("{w}{i}: عمود في الجدول وقيمته الثابتة")).collect::<Vec<_>>().join("\n");
    let items = [
        prompts::Item { name: "docs/plan.md".into(), text: long("contract") },
        prompts::Item { name: "docs/other.md".into(), text: long("beside") },
    ];
    let g = Goal {
        title: "القاعدة".into(),
        file: Some("src/db.mjs".into()),
        reads: vec!["docs/plan.md".into()],
        ..Default::default()
    };
    let t = Task { text: "متجر".into(), goals: vec![g.clone()], ..Default::default() };
    let text =
        prompts::work(&Desk::default(), Who::Chatgpt, &t, &g, &Work { items: &items, ..Default::default() }).unwrap();
    assert!((0..900).all(|i| text.contains(&format!("contract{i}:"))), "nothing of the agreement is left out");
    assert!(!(0..900).all(|i| text.contains(&format!("beside{i}:"))));
}

/// Whoever judges a picture has what it was drawn from, and is told that what did not reach him is no fault of the picture.
#[test]
fn a_picture_is_judged_by_what_it_was_drawn_from() {
    let near = [Item { name: "docs/plan.md".into(), text: "لاتيه: حليب وإسبريسو".into() }];
    let g: Goal = serde_json::from_value(serde_json::json!({ "id": "g", "type": "image", "title": "لاتيه", "draft": "drafts/a.png", "check": ["يطابق الخطة"] })).unwrap();
    let t = Task { text: "متجر".into(), goals: vec![g.clone()], ..Default::default() };
    let say = |near: &[Item]| {
        prompts::check(&Desk::default(), Who::Claude, &t, &g, &Check { near, ..Default::default() }).unwrap()
    };
    let text = say(&near);
    assert!(text.contains("لاتيه: حليب وإسبريسو") && text.contains("فليس عيباً في الصورة"), "{text}");
    assert!(!say(&[]).contains("فليس عيباً في الصورة"));
}

/// A repair, and the look at it, are about the remarks: long files do not come whole a second time, except the one he asked for by name.
#[test]
fn what_was_read_whole_once_is_not_sent_whole_again() {
    let long = |w: &str, n: usize| {
        (0..n).map(|i| format!("{w}{i}: سطر من الملف وقيمته الثابتة هنا")).collect::<Vec<_>>().join("\n")
    };
    let items = [
        Item { name: "src/server.mjs".into(), text: long("route", 3000) },
        Item { name: "docs/plan.md".into(), text: long("table", 3000) },
    ];
    let mine = long("mine", 3000);
    let mut g: Goal =
        serde_json::from_value(serde_json::json!({ "id": "g", "title": "الصفحات", "file": "public/app.js",
        "reads": ["src/server.mjs", "docs/plan.md"], "check": ["تعمل"] }))
        .unwrap();
    let t = Task { text: "متجر".into(), ..Default::default() };
    let work = |g: &Goal, previous| {
        let o = Work { items: &items, previous, ..Default::default() };
        prompts::work(&Desk::default(), Who::Chatgpt, &t, g, &o).unwrap()
    };
    let first = work(&g, None);
    assert!(first.contains("route1500:") && first.contains("table1500:"));
    (g.tries, g.problems) = (1, vec!["route2222 لا يطابق ما في الملف".into()]);
    let fix = work(&g, Some(&mine));
    assert!(fix.contains("mine1500:") && fix.contains("route2222:"), "his own file, and the lines the remark is about");
    assert!(!fix.contains("route1500:") && fix.len() < first.len());
    g.wanted = vec!["src/server.mjs".into()];
    let asked = work(&g, Some(&mine));
    assert!((0..3000).step_by(97).all(|i| asked.contains(&format!("route{i}:"))) && !asked.contains("table1500:"));

    let check = |g: &Goal, id| {
        prompts::check(&Desk::default(), id, &t, g, &Check { content: Some(&mine), near: &items, ..Default::default() })
            .unwrap()
    };
    let one = check(&g, Who::Claude);
    assert!((0..3000).step_by(97).all(|i| one.contains(&format!("mine{i}:"))) && !one.contains("وصلك منه الآن"));
    g.rounds = serde_json::from_value(serde_json::json!([{ "by": "claude", "problems": ["mine900 ناقص"], "diff": "- x\n+ mine2100: سطر من الملف وقيمته الثابتة هنا" }])).unwrap();
    let two = check(&g, Who::Claude);
    assert!(two.contains("mine900:") && two.contains("mine2100:") && two.contains("وصلك منه الآن ما تغيّر"));
    assert!(two.len() * 2 < one.len(), "{} {}", two.len(), one.len());
    // somebody else has not read it yet
    assert!((0..3000).step_by(97).all(|i| check(&g, Who::Gemini).contains(&format!("mine{i}:"))));
}

/// Each piece is sent the skills the plan gave it, a repair those of the file it repairs, and nothing is «named by him» because its words are in a long request.
#[test]
fn everybody_reads_only_the_skills_of_his_piece() {
    let aid = |name: &str| -> Aid {
        serde_json::from_value(
            serde_json::json!({ "id": name, "name": name, "from": "base", "steps": [format!("خطوة {name}")] }),
        )
        .unwrap()
    };
    let aids = [aid("الدفع"), aid("الشعار")];
    let goal = |file: &str, skills: &[&str]| -> Goal {
        serde_json::from_value(
            serde_json::json!({ "id": file, "title": file, "file": file, "check": ["تعمل"], "skills": skills }),
        )
        .unwrap()
    };
    let t = Task {
        text: "متجر".into(),
        goals: vec![goal("pay.js", &["S1"]), goal("logo.svg", &["S2"]), goal("data.js", &[])],
        ..Default::default()
    };
    let work = |g: &Goal| {
        prompts::work(&Desk::default(), Who::Claude, &t, g, &Work { aids: &aids, ..Default::default() }).unwrap()
    };
    let has = |g: &Goal| ["خطوة الدفع", "خطوة الشعار"].map(|w| work(g).contains(w));
    assert_eq!(has(&t.goals[0]), [true, false]);
    assert_eq!(has(&t.goals[2]), [false, false]);
    assert_eq!(has(&goal("logo.svg", &[])), [false, true], "the repair of the logo");
    use batriq_core::shelf::{asked_for, kit_most};
    let long = "صفحات فيها loading states و empty states و favicon وصور وشعارات";
    assert!(!asked_for(long, "empty states") && !asked_for(long, "favicon") && !asked_for(long, "صور وشعارات"));
    assert!(asked_for("استخدموا مهارة favicon", "favicon") && asked_for("use the empty states skill", "Empty States"));
    assert!(asked_for("ابنوها بـ ui ux pro max", "ui-ux-pro-max"));
    assert_eq!([5, 20, 30, 50, 90].map(kit_most), [6, 6, 7, 9, 12]);
}
/// What he is asked for is what changes, and he sees the conditions and the order he had set.
#[test]
fn a_plan_his_mates_object_to_is_put_right_and_not_written_again() {
    let raw: Vec<Value> = serde_json::from_str(include_str!("golden/prompts.json")).unwrap();
    let raw = raw.into_iter().filter(|v| v["turn"] == "plan" && v["revise"] == true);
    let mut n = 0;
    for v in raw {
        let c: Case = serde_json::from_value(v).unwrap();
        let said = said(&c, &[]).unwrap();
        for g in &c.task.goals {
            assert!(said.contains(&g.title) && g.check.iter().all(|x| said.contains(x)), "{}", g.title);
        }
        for x in c.task.reviews.iter().filter(|x| x.ok == Some(false)) {
            assert!(said.contains(x.text.trim()), "{}", x.text);
        }
        assert!(said.contains("لا تعد كتابة الخطة كلها") && said.contains("\"drop\":[]"));
        n += 1;
    }
    assert!(n > 0);
}
