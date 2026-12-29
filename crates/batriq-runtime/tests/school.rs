//! Skills are made as in the first version: the same questions in the same order, and the same drafts, chats and words at the end.
//! The expected ones were recorded from it in December 2026. `SCHOOL=<file>` takes a longer recording.
mod common;
use batriq_core::model::Who;
use batriq_core::orders::orders;
use batriq_core::school::{Brought, read_dig, read_saved, write_saved};
use batriq_runtime::{Bring, Build, Engine, Gather};
use common::{World, engine, same};
use serde_json::{Value, json};
use std::sync::Arc;

fn all() -> Value {
    let file =
        std::env::var("SCHOOL").unwrap_or_else(|_| format!("{}/tests/golden/school.json", env!("CARGO_MANIFEST_DIR")));
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").into()
}
fn some(v: &Value) -> Option<String> {
    v.as_str().map(Into::into)
}
async fn act(e: &Engine, act: &str, more: &Value) -> Option<String> {
    let chat = || e.see(|r| r.skills.chats.first().map(|c| c.id.clone()));
    let r = match act {
        "bring" => {
            let file = |f: &Value| Brought { name: text(&f["name"]), text: text(&f["text"]) };
            let files = more["files"].as_array().unwrap().iter().map(file).collect();
            let skipped = more["skipped"].as_array().unwrap().iter().map(text).collect();
            e.bring(Bring { name: text(&more["name"]), files, skipped })
        }
        "build" => {
            let from = some(&more["from"]).and_then(|_| e.see(|r| r.skills.proposals.last().map(|p| p.id.clone())));
            e.build(Build { topic: text(&more["topic"]), past: some(&more["past"]), from })
        }
        "gather" => {
            let chat = some(&more["chat"]).and_then(|_| chat());
            e.gather(Gather { topic: text(&more["topic"]), chat, go: more["go"] == true })
        }
        other => panic!("{other}"),
    };
    r.err().map(|e| e.text)
}
#[tokio::test(start_paused = true)]
async fn skills_are_made_as_before() {
    let all = all();
    let mut wrong = 0;
    for run in all["runs"].as_array().unwrap() {
        let team: Vec<Who> = serde_json::from_value(run["team"].clone()).unwrap();
        let (dir, world) = (common::dir("school"), Arc::new(World::default()));
        let e = engine(&dir, world.clone(), &team).await;
        e.act(|r| {
            let past = json!({ "id": "p1", "title": "متجر قديم", "text": "متجر", "at": "2026-01-01T00:00:00.000Z", "decisions": ["لون واحد"],
                "errors": [{ "what": "زر لا يعمل", "fix": "ربط الزر" }], "result": { "done": true } });
            r.set.hide = false; // the first version sent a password on as it was; that it is taken out now has its own test
            r.change_skills(|k| k.past.push(serde_json::from_value(past).unwrap()));
        });
        for (i, a) in run["acts"].as_array().unwrap().iter().enumerate() {
            world.expect(a["asked"].as_array().unwrap());
            let why;
            if a["act"] == "acceptAll" {
                let chat = e.see(|r| r.skills.chats[0].id.clone());
                let got = e.act(|r| r.accept_all(&chat));
                assert_eq!(json!([got.0, got.1]), a["got"], "run {} act {i}", run["n"]);
                why = None;
            } else {
                why = act(&e, a["act"].as_str().unwrap(), &a["more"]).await;
                while e.see(|r| r.skills.job.as_ref().is_some_and(|j| j.running())) {
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                }
                e.act(|r| Who::MEMBERS.into_iter().for_each(|m| r.back_to_work(m)));
            }
            let at = format!("run {} act {i} {}", run["n"], a["act"]);
            let faults = world.end();
            let got = e.see(|r| json!({ "why": why, "job": r.skills.job, "chats": r.skills.chats, "proposals": r.skills.proposals }));
            let mut diff = faults;
            for k in ["why", "job", "chats", "proposals"] {
                same(k, &a[k], &got[k], &mut diff);
            }
            if !diff.is_empty() {
                wrong += 1;
                if wrong <= 6 {
                    println!("{at}\n  {}", diff.iter().take(6).cloned().collect::<Vec<_>>().join("\n  "));
                }
                break;
            }
        }
        e.close().await;
        common::away(&dir);
    }
    assert_eq!(wrong, 0, "runs that went another way");
}
#[test]
fn what_is_brought_is_read_as_before() {
    let all = all();
    let mut diff = vec![];
    for l in all["lines"].as_array().unwrap() {
        if orders(l[0].as_str().unwrap()) != (l[1] == true) {
            diff.push(format!("order: {l}"));
        }
    }
    for f in all["files"].as_array().unwrap() {
        let own = read_saved(f[0].as_str().unwrap());
        same("file", &f[1], &json!(own), &mut diff);
        if let Some(b) = own {
            // what is written can be read again, but for lines that would have something run
            assert_eq!(read_saved(&write_saved(&b)), Some(b));
        }
    }
    for d in all["digs"].as_array().unwrap() {
        let got = read_dig(&d[0]).ok().map(|v| json!({ "ok": true, "say": v.say, "found": v.found, "lost": v.lost, "unknown": v.unknown, "skills": v.skills }));
        same("dig", &d[1], &json!(got), &mut diff);
    }
    assert!(diff.is_empty(), "{}", diff.into_iter().take(12).collect::<Vec<_>>().join("\n"));
}
