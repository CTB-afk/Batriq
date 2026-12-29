//! What the engine knows at one moment, in the shape the pages read.
use batriq_core::model::Who;
use batriq_core::scene::Known;
use batriq_core::words::{Lang, now};
use batriq_engine::Mode;
use batriq_runtime::{Engine, Road, Step};
use batriq_system::setup;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// A program that is being installed, updated or signed in to, and how the last time ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setting {
    pub busy: Option<setup::Step>,
    pub failed: Option<(setup::Step, String)>,
}
pub type Settings = HashMap<Who, Setting>;
pub fn step_name(s: setup::Step) -> &'static str {
    match s {
        setup::Step::Install => "install",
        setup::Step::Update => "update",
        setup::Step::Login => "login",
    }
}
fn value(v: impl serde::Serialize) -> Value {
    serde_json::to_value(v).unwrap_or_default()
}
fn site(e: &Engine) -> Value {
    let (l, p) = (e.links(), e.places());
    let proof: Map<String, Value> =
        l.proof.iter().map(|(m, x)| (m.id().into(), json!({ "ok": x.ok, "why": x.why }))).collect();
    let step = |s: &Step| match s {
        Step::Opening => "opening",
        Step::Writing => "writing",
        Step::Stopped => "stopped",
    };
    let jobs: Map<String, Value> = l
        .jobs
        .iter()
        .map(|(id, j)| (id.clone(), json!({ "member": j.member.id(), "state": step(&j.step), "why": j.why })))
        .collect();
    json!({
        "here": l.here, "old": l.old, "proof": proof, "asking": l.asking, "jobs": jobs, "inside": value(&p.sites),
        "browsers": { "all": p.browsers, "now": p.pick }, "way": if p.road == Road::Mine { "mine" } else { "app" },
    })
}
fn home(e: &Engine) -> Value {
    let (site, unsaved) = (site(e), e.unsaved());
    e.see(|r| {
        let member = |m: Who| {
            let c = m.card();
            json!({
                "name": m.name(), "program": c.map_or("", |c| c.program),
                "mode": if r.set.modes.get(&m) == Some(&Mode::Account) { "account" } else { "browser" },
                "alone": r.set.sites.get(&m) == Some(&true), "self": r.profile_of(m), "answered": r.last_answer(m), "out": r.out_of(m),
            })
        };
        let rooms = r.list();
        let fresh = !r.set.welcomed && rooms.is_empty() && r.removed.is_empty();
        let removed: Vec<Value> = r.removed.iter().rev().map(|x| json!({ "id": x.id, "title": x.title, "at": x.at })).collect();
        json!({
            "version": batriq_system::update::VERSION, "members": Who::MEMBERS.map(|m| (m.id(), member(m))).into_iter().collect::<HashMap<_, _>>(),
            "rooms": rooms, "site": site, "paint": r.set.paint, "study": r.set.study, "unsaved": unsaved, "full": r.set.full,
            "local": r.set.local, "hide": r.set.hide, "power": r.set.power, "saving": r.saving, "weekly": r.set.weekly, "copies": r.set.copies,
            "floor": r.set.floor, "choice": r.set.choice, "hints": r.recall().hints.len(), "proposals": r.skills.proposals.len(),
            "removed": removed, "fresh": fresh, "online": r.online, "going": r.going(), "halted": r.halted(),
            "hours": r.set.hours,
        })
    })
}
fn status(e: &Engine, set: &Settings) -> Value {
    let mut v = value(e.status());
    for (m, s) in set {
        if s.busy.is_none() && s.failed.is_none() {
            continue;
        }
        let one = &mut v[m.id()];
        one["busy"] = json!(s.busy.map(step_name));
        one["failed"] = json!(s.failed.as_ref().map(|(w, why)| json!({ "what": step_name(*w), "why": why })));
    }
    v
}
fn usage(e: &Engine) -> Value {
    let mut v = value(e.left());
    v["models"] = e.see(|r| value(&r.models));
    v
}
/// The saved form leaves out what is still as it began: a task in line, a turn that runs, a turn that answers him.
fn whole(room: &mut Value) {
    let fill = |v: &mut Value, key: &str, first: &str| {
        if v.is_object() && v[key].is_null() {
            v[key] = json!(first);
        }
    };
    for t in room.get_mut("tasks").and_then(Value::as_array_mut).into_iter().flatten() {
        fill(t, "status", "queued");
    }
    for at in ["turn", "side", "waiting"] {
        let l = match room.get_mut(at) {
            Some(Value::Array(l)) => l.iter_mut().collect(),
            Some(q) => vec![q],
            None => vec![],
        };
        for q in l {
            fill(q, "status", "running");
            fill(q, "kind", "chat");
        }
    }
}
/// The saved room, and what is worked out about it.
pub fn room(e: &Engine, id: &str) -> Value {
    e.see(|r| {
        let (Some(room), Some(view)) = (r.get(id), r.view(id)) else { return Value::Null };
        let mut v = value(room);
        if let (Some(v), Value::Object(more)) = (v.as_object_mut(), value(view)) {
            v.extend(more);
        }
        whole(&mut v);
        v
    })
}
pub fn take(e: &Engine, lang: Lang, id: &str, set: &Settings) -> Known {
    let room = if id.is_empty() { Value::Null } else { room(e, id) };
    Known { home: home(e), status: status(e, set), usage: usage(e), room, lang, offline: false, now: now() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use batriq_core::Read;
    use batriq_core::model::{Room, Turn};
    #[test]
    fn a_turn_that_runs_is_seen_as_running() {
        let turn = Turn { id: "q".into(), member: Some(Who::Claude), ..Default::default() };
        let mut v = value(Room { turn: Some(turn.clone()), side: vec![turn], ..Default::default() });
        assert!(v.at("turn").at("status").is_null(), "the saved form says nothing of it");
        whole(&mut v);
        let k = Known {
            home: Value::Null,
            status: Value::Null,
            usage: Value::Null,
            room: v,
            lang: Lang::Ar,
            offline: false,
            now: 0,
        };
        assert_eq!(k.working().len(), 2);
        assert_eq!(k.working()[0].s("kind"), "chat");
    }
}
