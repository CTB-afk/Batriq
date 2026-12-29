//! The engine answers as the first version did. The questions and its answers were recorded from it in December 2026.
use batriq_core::alike::{alike, words};
use batriq_core::answers::{self as read, BadReply, Cited, Step, Written};
use batriq_core::model::{Cite, Goal, Kind, Limit, Req, Room, Task, Turn, Who};
use batriq_core::prompts::{self, excerpt};
use batriq_core::{context, effort, experts, gate, guard, keep, limits, links, live, outside, reply, sources, studio};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::path::PathBuf;

/// What says nothing is left out, on both sides.
fn lean(v: Value) -> Value {
    let empty = |v: &Value| match v {
        Value::Null | Value::Bool(false) => true,
        Value::String(s) => s.is_empty(),
        Value::Array(l) => l.is_empty(),
        Value::Object(m) => m.is_empty(),
        Value::Number(n) => n.as_f64() == Some(0.0),
        Value::Bool(true) => false,
    };
    match v {
        Value::Array(l) => l.into_iter().map(lean).collect(),
        Value::Object(m) => {
            let m: std::collections::BTreeMap<_, _> =
                m.into_iter().map(|(k, v)| (k, lean(v))).filter(|(_, v)| !empty(v)).collect();
            m.into_iter().collect()
        }
        Value::Number(n) => n
            .as_f64()
            .map_or(Value::Null, |f| if f.fract() == 0.0 { json!(f as i64) } else { json!((f * 1e9).round() / 1e9) }),
        v => v,
    }
}
fn of<T: DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone())
        .unwrap_or_else(|e| panic!("{e}: {}", v.to_string().chars().take(300).collect::<String>()))
}
fn js(v: impl Serialize) -> Value {
    serde_json::to_value(v).unwrap()
}
fn told<T>(r: Result<T, BadReply>, f: impl FnOnce(T) -> Value) -> Value {
    r.map_or_else(|e| json!({ "bad": e.0 }), f)
}
fn steps(l: &[Step]) -> Value {
    l.iter()
        .map(|s| {
            let mut v = js(&s.goal);
            v["needs"] = json!(s.needs);
            v["type"] = js(s.goal.what);
            v
        })
        .collect()
}
fn found(l: &[Cited]) -> Value {
    l.iter().map(|c| json!({ "text": c.text, "url": c.url, "title": c.title, "quote": c.quote })).collect()
}
fn written(w: Written) -> Value {
    json!({ "body": w.body, "note": w.note, "asks": w.asks })
}
fn folder(files: &Value, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("batriq-core-{name}-{}", std::process::id()));
    for (f, text) in files.as_object().unwrap() {
        let at = dir.join(f);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text.as_str().unwrap()).unwrap();
    }
    dir
}
fn answer(f: &str, a: &[Value]) -> Value {
    let s = |i: usize| a[i].as_str().unwrap_or("");
    let b = |i: usize| a[i] == true;
    let team = |i: usize| of::<Vec<Who>>(&a[i]);
    let there = |i: usize| of::<Vec<String>>(&a[i]);
    match f {
        "plan" => told(read::plan(s(0), &team(1), &team(2), false), |p| {
            let answers: Vec<_> = p.answers.iter().map(|(to, text)| json!({ "to": to, "text": text })).collect();
            json!({ "summary": p.summary, "goals": steps(&p.goals), "answers": answers })
        }),
        "spec" => told(read::spec(s(0)), |x| {
            let (kept, out) = read::grounded(&x.reqs, &of::<Task>(&a[1]));
            let asked = |r: &read::Asked| {
                let mut v = js(&r.req);
                v["said"] = json!(r.said);
                v
            };
            let left: Vec<_> = x.reqs.iter().filter(|r| out.contains(&r.req)).map(asked).collect();
            // nothing was compared when nothing would stay, and then it is given back as it came
            let same = out.is_empty() && kept.len() == x.reqs.len();
            json!({
                "limits": x.limits.iter().map(|l| json!({ "text": l.text, "files": l.files, "once": l.once })).collect::<Vec<_>>(),
                "lifted": x.lifted, "picked": x.picked.map(|l| l.iter().map(|p| json!({ "at": p.at, "why": p.why })).collect::<Vec<_>>()),
                "questions": x.questions, "reqs": x.reqs.iter().map(asked).collect::<Vec<_>>(), "decisions": x.decisions, "agreed": x.agreed, "disputes": x.disputes,
                "grounded": { "reqs": kept, "out": left }, "same": same,
            })
        }),
        "said_by" => json!(read::said_by(s(0), &of(&a[1]))),
        "check" => told(
            read::check(s(0), &of::<Goal>(&a[1])),
            |c| json!({ "ok": c.ok, "checks": c.checks, "problems": c.problems, "kept": c.kept, "comment": c.comment, "more": c.more }),
        ),
        "report" => {
            let (reqs, files) = (of::<Vec<Req>>(&a[3]), there(4));
            told(read::report(s(0), &team(1), &team(2), &reqs, &|f| files.iter().any(|x| x == f)), |r| {
                json!({
                    "complete": r.complete, "summary": r.summary, "coverage": r.coverage, "missing": steps(&r.missing), "broken": r.broken, "ran": r.ran,
                    "lessons": r.lessons.iter().map(|l| json!({ "at": l.at, "cause": l.cause, "fix": l.fix })).collect::<Vec<_>>(),
                    "skill": r.skill.map(|k| json!({ "improve": k.at, "why": k.why, "errors": k.errors, "draft": k.draft })),
                    "remember": r.remember.iter().map(|(t, all)| json!({ "text": t, "all": all })).collect::<Vec<_>>(),
                })
            })
        }
        "second" => {
            let files = there(2);
            told(read::second(s(0), &of::<Vec<Req>>(&a[1]), &|f| files.iter().any(|x| x == f)), js)
        }
        "next" => told(read::next(s(0)), |(task, why)| json!({ "task": task, "why": why })),
        "decision" => told(
            read::decision(s(0), &of(&a[1]), b(2), b(3)),
            |r| json!({ "choice": r.choice, "note": r.note, "member": r.member, "fresh": r.fresh }),
        ),
        "kit" => told(read::kit(s(0), a[1].as_u64().unwrap() as usize), |l| {
            l.iter().map(|x| json!({ "at": x.at, "ok": x.ok, "why": x.why })).collect()
        }),
        "study" => told(
            read::study(s(0)),
            |x| json!({ "needed": x.needed, "why": x.why, "found": found(&x.found), "lost": x.lost, "advice": x.advice, "unknown": x.unknown, "skill": x.skill }),
        ),
        "stance" => {
            let x = read::stance(s(0));
            json!({ "ok": x.ok, "text": x.text, "got": x.got.map(|(m, t)| json!({ "from": m, "text": t })) })
        }
        "needs" => {
            let (text, needs) = read::needs(s(0));
            json!({ "text": text, "needs": needs })
        }
        "size" => {
            let (size, text) = read::size(s(0));
            json!({ "small": size == batriq_core::model::Size::Small, "size": size, "text": text })
        }
        "start" => {
            let (rest, start) = read::start(s(0));
            json!({ "rest": rest, "start": start })
        }
        "work" => told(read::work(s(0), s(1), b(2)), written),
        "asks" => {
            let (l, lost) = read::asks(a[0].as_array().unwrap(), of(&a[1]), &team(2), &team(3), a[4].as_str());
            json!({ "asks": steps(&l), "lost": lost })
        }
        "edits" => told(read::edits(s(0), s(1)), |w| w.map_or(Value::Null, written)),
        "cited" => {
            let (text, l, lost) = read::cited(s(0));
            json!({ "text": text, "found": found(&l), "lost": lost })
        }
        "tidy" => json!(read::tidy_talk(s(0))),
        "silent" => json!(read::silent(s(0))),
        "adds" => json!(prompts::adds(s(0), &there(1))),
        "words" => js(words(s(0))),
        "alike" => json!(alike(&words(s(0)), &words(s(1)))),
        "look" => js(read::look(s(0))),
        "json" => reply::json(s(0)).unwrap_or_default(),
        "excerpt" => json!(keep::hex(excerpt(s(0), &there(1), a[2].as_u64().unwrap() as usize).as_bytes())[..24]),
        "local" => {
            let have = there(2);
            let l = read::local_problems(s(0), s(1), |f| have.iter().any(|x| x == f));
            // the parser says it in its own words
            l.iter()
                .map(|x| {
                    x.split_once("داخل ").map_or(x.as_str(), |(head, rest)| {
                        &x[..head.len() + "داخل ".len() + rest.find(':').unwrap_or(rest.len())]
                    })
                })
                .collect()
        }
        "dois" => js(sources::dois_in(s(0))),
        "isbns" => js(sources::isbns_in(s(0))),
        "isbn_ok" => json!(sources::good_isbn(s(0))),
        "cites" => {
            let c = sources::cites_of(&of::<Vec<Cite>>(&a[0]), s(1));
            json!({ "list": sources::cite_list(&c), "bad": sources::bad_cites(&c), "c": c })
        }
        "repository" => match sources::repository(s(0)) {
            None => json!("none"),
            Some(Err(())) => json!("bad"),
            Some(Ok(r)) => json!({ "home": r.home, "raw": r.raw }),
        },
        "urls" => {
            there(0).iter().map(|u| links::clean_url(u)).collect::<Vec<_>>().into_iter().map(Value::from).collect()
        }
        "quote" => json!(sources::has_quote(s(0), s(1))),
        "context" => {
            let rooms = of::<Vec<Room>>(&a[0]);
            let c = context::context_of(&rooms.iter().collect::<Vec<_>>(), a[1].as_str());
            json!({ "text": context::context_text(&c, b(2)), "c": c })
        }
        "locked" => js(context::locked_by(&of::<Vec<Limit>>(&a[0]), s(1))),
        "record" => js(experts::record_of(of(&a[0]), &of::<Vec<Task>>(&a[1]).iter().collect::<Vec<_>>())),
        "self" => {
            let (m, tasks) = (of::<Who>(&a[0]), of::<Vec<Task>>(&a[2]));
            let tasks: Vec<&Task> = tasks.iter().collect();
            let is = |k: &str| a[1][k] == true;
            let o = experts::Means {
                auto: is("auto"),
                alone: is("alone"),
                full: is("full"),
                draws: is("draws"),
                study: is("study"),
                link: false,
                sees: false,
            };
            let mates: Vec<_> =
                team(5).into_iter().filter(|x| *x != m).map(|x| (x, experts::profile(x, o, &tasks))).collect();
            json!(experts::self_text(&experts::profile(m, o, &tasks), &mates, b(3), a[4].as_str()))
        }
        "effort" => {
            let (t, g) = (of::<Task>(&a[2]), of::<Option<Goal>>(&a[3]));
            let n = |k: &str| a[1][k].as_u64().unwrap() as u32;
            let c = effort::Case {
                t: Some(&t),
                g: g.as_ref(),
                thin: a[1]["thin"] == true,
                slow: a[1]["slow"] == true,
                errors: n("errors"),
                round: n("round"),
                size: n("size") as usize,
            };
            json!(effort::effort_for(of::<Kind>(&a[0]), &c))
        }
        "arrange" => {
            let mut t = of::<Task>(&a[0]);
            let (members, makers, there) = (team(1), team(2), b(4));
            let has = |_: &str| there;
            let makers = if b(3) { makers } else { vec![] };
            studio::arrange(
                &mut t,
                &studio::Studio {
                    team: &members,
                    makers: &makers,
                    make: b(3),
                    has: b(3).then_some(&has),
                    refer: false,
                },
            );
            json!({ "goals": t.goals, "studio": t.studio })
        }
        "winner" => json!(studio::winner(&of(&a[0]), s(1))),
        "scores" => studio::record_scores(&of::<Vec<Task>>(&a[0])),
        "guide" => {
            let mut q = of::<Turn>(&a[1]);
            let o = studio::Known {
                study: b(2),
                standing: a[3]["standing"].as_str().unwrap_or("").into(),
                system: a[3]["system"].as_str().map(Into::into),
            };
            studio::guide(&of(&a[0]), &mut q, &o);
            json!({ "prompt": q.prompt, "images": q.images, "lane": q.lane })
        }
        "rank" => js(experts::rank(&team(0), &of::<Vec<Task>>(&a[1]).iter().collect::<Vec<_>>(), None)),
        "standing" => json!(experts::standing(&team(0), &of::<Vec<Task>>(&a[1]).iter().collect::<Vec<_>>())),
        "critic" => js(experts::critic(&team(0), of(&a[1]), &of::<Vec<Task>>(&a[2]).iter().collect::<Vec<_>>())),
        "quoted" => js(gate::quoted(&folder(&a[0], "quoted"), s(1), s(2))),
        "gate" => {
            let (root, only) = (folder(&a[0], "gate"), of::<Option<Who>>(&a[4]));
            let (limits, late) = (of::<Vec<Limit>>(&a[2]), there(3));
            let bad = |f: &str| if f == "src/app.js" { vec!["خلل".to_string()] } else { vec![] };
            let alone = |m: Who| Some(m) == only;
            let mut g = gate::judge(
                &of(&a[1]),
                &gate::Door {
                    root: &root,
                    limits: &limits,
                    late: &late,
                    alone: &alone,
                    bad: &bad,
                    can_try: b(5),
                    tests: None,
                },
            );
            g.at.clear();
            js(g)
        }
        "live" => {
            use std::cell::Cell;
            thread_local!(static NOW: Cell<i64> = const { Cell::new(0) });
            NOW.set(1000);
            let mut f = live::Follow::by(of(&a[0]), || NOW.get());
            let kept: Vec<bool> = there(1)
                .iter()
                .map(|l| {
                    NOW.set(NOW.get() + 10);
                    f.line(l)
                })
                .collect();
            let mut sum = js(f.sum());
            sum["steps"].as_array_mut().unwrap().iter_mut().for_each(|s| drop(s.as_object_mut().unwrap().remove("at")));
            json!({ "kept": kept, "view": f.view(), "sum": sum })
        }
        "command" => json!(live::safe_command(s(0))),
        "talk" => json!(live::talk_of(s(0))),
        "program" => json!({ "code": live::program_in(s(0)), "text": live::with_result(s(0), "a.csv", "$& $1") }),
        "left_gemini" => js(limits::gemini(s(0))),
        "left_codex" => js(limits::codex(&a[0])),
        "left_event" => js(limits::claude_event(&a[0])),
        "left_claude" => js(limits::claude(&a[0])),
        "models" => js(limits::gemini_models(s(0))),
        other => panic!("nobody answers {other}"),
    }
}
/// New goals get names of their own, so they are compared by their place.
fn by_place(v: &mut Value) {
    let ids: Vec<String> =
        v["goals"].as_array().into_iter().flatten().map(|g| g["id"].as_str().unwrap_or("").to_string()).collect();
    let mut s = v.to_string();
    for (i, id) in ids.iter().enumerate() {
        s = s.replace(&format!("\"{id}\""), &format!("\"goal {i}\""));
    }
    *v = serde_json::from_str(&s).unwrap();
}
#[test]
fn the_same_answers() {
    #[derive(serde::Deserialize)]
    struct Case {
        f: String,
        a: Vec<Value>,
        out: Value,
    }
    let cases: Vec<Case> = serde_json::from_str(include_str!("golden/logic.json")).unwrap();
    let (mut wrong, mut kinds) = (vec![], std::collections::BTreeMap::new());
    for (i, c) in cases.iter().enumerate() {
        let (mut now, mut was) = (answer(&c.f, &c.a), c.out.clone());
        if c.f == "arrange" {
            by_place(&mut now);
            by_place(&mut was);
            was["goals"] = js(of::<Vec<Goal>>(&was["goals"]));
        }
        if let Some(m) = now.as_object_mut() {
            m.remove("same");
        }
        // the first version said only that a goal lacks something, and this one says which and what
        let vague = ["في الخطة هدف ناقص.", "لا أحد في الفريق ينشئ صوراً."].iter().any(|x| was["bad"] == *x);
        if vague && now["bad"].as_str().is_some_and(|s| s.starts_with(read::LACKING)) {
            continue;
        }
        let (now, was) = (lean(now), lean(was));
        if now != was {
            let n = kinds.entry(c.f.clone()).or_insert(0);
            *n += 1;
            if *n < 3 {
                let (x, y) = (was.to_string(), now.to_string());
                let at = x.chars().zip(y.chars()).take_while(|(a, b)| a == b).count();
                let near = |s: &str| s.chars().skip(at.saturating_sub(80)).take(260).collect::<String>();
                wrong.push(format!("#{i} {}\n  was: {}\n  now: {}", c.f, near(&x), near(&y)));
            }
        }
    }
    assert!(wrong.is_empty(), "{kinds:?} of {} differ\n{}", cases.len(), wrong.join("\n"));
}
/// Everything the app comes with is read line by line. The library itself is too large to keep here, so this runs where it is.
#[test]
fn the_same_lines_are_taken_out_of_guides() {
    let marks: Vec<(String, String, String)> = serde_json::from_str(include_str!("golden/guides.json")).unwrap();
    let dir = std::path::Path::new("../../seed");
    if !dir.exists() {
        return;
    }
    let wrong: Vec<&String> = std::thread::scope(|s| {
        let jobs: Vec<_> = marks
            .chunks(marks.len().div_ceil(6))
            .map(|part| {
                s.spawn(move || {
                    let same = |(f, flags, text): &&(String, String, String)| {
                        let mut t = String::new();
                        std::io::Read::read_to_string(
                            &mut flate2::read::GzDecoder::new(std::fs::File::open(dir.join(f)).unwrap()),
                            &mut t,
                        )
                        .unwrap();
                        let t = t.replace("\\n", "\n");
                        let l: Vec<&str> = t.split('\n').take(4000).collect();
                        let said: String = l
                            .iter()
                            .map(|x| (u8::from(guard::steers(x)) + 2 * u8::from(guard::harms(x))).to_string())
                            .collect();
                        let mark = |s: &str| keep::hex(s.as_bytes())[..24].to_string();
                        mark(&said) != *flags || mark(&outside::no_commands(&l.join("\n"))) != *text
                    };
                    part.iter().filter(same).map(|x| &x.0).collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} of {} differ: {:?}", wrong.len(), marks.len(), &wrong[..wrong.len().min(8)]);
}
