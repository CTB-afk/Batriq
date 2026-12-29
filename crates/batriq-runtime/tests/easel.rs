//! The studio: notes become one task, a version keeps the pictures and the files, colours change with a way back, and nothing is touched where it may not be. Everything is made up.
mod common;
use batriq_core::easel::{Note, Place};
use batriq_core::model::Who;
use batriq_engine::easel::Keepsake;
use batriq_engine::{NewRoom, TaskAct};
use common::{World, away, dir};
use std::path::Path;
use std::sync::Arc;

const PAGE: &str = "<!doctype html><link rel=stylesheet href=style.css><button class=\"buy\">اطلب</button><p style=\"color: #333\">نص</p>";
const CSS: &str = ":root {\n  --brown: #6b4a2b;\n  --gap: 8px;\n}\n.buy { background: var(--brown); color: #fff; }\np { border: 1px solid #FFF; }\n";

#[tokio::test(flavor = "multi_thread")]
async fn a_look_is_worked_on_and_gone_back_to() {
    let d = dir("easel");
    let e = common::engine(&d, Arc::new(World::default()), &Who::MEMBERS).await;
    let folder = d.join("project");
    std::fs::create_dir_all(folder.join("about")).unwrap();
    std::fs::write(folder.join("index.html"), PAGE).unwrap();
    std::fs::write(folder.join("about/more.html"), PAGE).unwrap();
    std::fs::write(folder.join("style.css"), CSS).unwrap();
    let new = NewRoom {
        title: "متجر تمور".into(),
        team: Who::MEMBERS.to_vec(),
        folder: Some(folder.to_string_lossy().into()),
        ..Default::default()
    };
    let id = e.act(|r| r.create(new)).unwrap();
    let css = || std::fs::read_to_string(folder.join("style.css")).unwrap();
    let png = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pretend/picture.png")).unwrap();
    assert_eq!(e.see(|r| r.easel_pages(&id)), ["index.html", "about/more.html"]);

    // a note without words is none, unless it moves something
    let note = |kind: &str, text: &str| Note {
        kind: kind.into(),
        text: text.into(),
        page: "index.html".into(),
        on: "phone".into(),
        wide: 390.0,
        place: Some(Place {
            x: 10.0,
            y: 20.0,
            w: 90.0,
            h: 44.0,
            tag: "button.buy".into(),
            text: "اطلب".into(),
            path: "body > button".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    assert!(e.act(|r| r.add_note(&id, note("pick", " "))).is_err());
    let first = e.act(|r| r.add_note(&id, note("pick", "كبّره"))).unwrap();
    e.act(|r| r.add_note(&id, note("move", ""))).unwrap();
    // beside the project, not in it
    assert!(!folder.join("easel").exists() && d.join("data/rooms").join(&id).join("easel/board.json").is_file());

    // a version: its pictures, its files, and its steps
    let v = e
        .act(|r| {
            r.keep_look(
                &id,
                "الأولى",
                "index.html",
                vec![("phone".into(), png.clone(), 390.0, 844.0), ("other".into(), png.clone(), 1.0, 1.0)],
            )
        })
        .unwrap();
    let b = e.see(|r| r.easel(&id));
    assert!(b.versions.len() == 1 && b.versions[0].shots.len() == 1 && b.versions[0].state() == "draft");
    let shot = b.versions[0].shots["phone"].file.clone();
    assert!(
        e.see(|r| r.easel_picture(&id, &shot)).is_some() && e.see(|r| r.easel_picture(&id, "../board.json")).is_none()
    );
    e.act(|r| r.step_look(&id, &v, "approved")).unwrap();
    e.act(|r| r.step_look(&id, &v, "approved")).unwrap();
    assert!(e.act(|r| r.step_look(&id, &v, "sold")).is_err() && e.act(|r| r.step_look(&id, "no", "draft")).is_err());
    let steps = e.see(|r| r.easel(&id)).versions[0].steps.clone();
    assert_eq!(steps.iter().map(|s| s.what.as_str()).collect::<Vec<_>>(), ["draft", "approved"]);

    // the colours, with a name and without
    let l = e.see(|r| r.looks_of(&id));
    let hues: Vec<_> = l.hues.iter().map(|h| (h.name.as_str(), h.hex.as_deref().unwrap(), h.uses)).collect();
    assert_eq!(hues, [("--brown", "#6b4a2b", 1), ("", "#333333", 2), ("", "#ffffff", 2)]);
    assert!(l.other[0].name == "--gap" && l.assets.is_empty());
    let one = |a: &str, b: &str, c: &str| vec![(a.to_string(), b.to_string(), c.to_string())];
    assert!(e.act(|r| r.paint_look(&id, &one("--brown", "", "green; } body{}"))).is_err());
    assert!(e.act(|r| r.paint_look(&id, &one("--brown", "", "#6b4a2b"))).is_err(), "nothing changes");
    assert_eq!(e.act(|r| r.paint_look(&id, &one("--brown", "", "#2e6b4a"))).unwrap(), 1);
    assert_eq!(e.act(|r| r.paint_look(&id, &one("", "#333333", "#222222"))).unwrap(), 2);
    assert!(
        css().contains("--brown: #2e6b4a;")
            && std::fs::read_to_string(folder.join("about/more.html")).unwrap().contains("#222222")
    );
    let room = e.see(|r| r.get(&id).unwrap().clone());
    assert!(
        room.points.iter().filter(|p| p.kind == "look").count() >= 1 && room.made.iter().all(|m| m.backup.is_some())
    );
    // what comes from another project: only what differs, by the name
    let come = [("brown".to_string(), "#111111".to_string()), ("other".to_string(), "#fff".to_string())];
    assert_eq!(e.see(|r| r.coming_look(&id, &come)), one("--brown", "#2e6b4a", "#111111"));
    let out = e.act(|r| r.export_look(&id, &["Tahoma".into()])).unwrap();
    assert!(std::fs::read_to_string(folder.join(&out)).unwrap().contains("\"hex\": \"#2e6b4a\""));
    // pictures come in, and never over one that is there
    let mine = d.join("my logo.png");
    std::fs::write(&mine, &png).unwrap();
    for want in ["images/my-logo.png", "images/my-logo-2.png"] {
        assert_eq!(e.act(|r| r.bring_assets(&id, std::slice::from_ref(&mine))).unwrap(), [want]);
    }
    assert!(e.act(|r| r.bring_assets(&id, &[folder.join("style.css")])).is_err());

    // back to the version: the files are as they were, and what came after is a point of its own
    e.act(|r| r.back_to_look(&id, &v)).unwrap();
    assert_eq!(css(), CSS);

    // one that is only to be read stays as it is
    e.act(|r| r.set_read_only(&id, true)).unwrap();
    assert!(
        e.act(|r| r.paint_look(&id, &one("--brown", "", "#000000"))).is_err()
            && e.act(|r| r.export_look(&id, &[])).is_err()
    );
    assert!(e.act(|r| r.bring_assets(&id, std::slice::from_ref(&mine))).is_err() && css() == CSS);
    e.act(|r| r.set_read_only(&id, false)).unwrap();

    // the library is his, for every project
    let k = Keepsake {
        name: "زر".into(), html: "<button>".into(), from: "متجر تمور".into(), ..Default::default()
    };
    let kept = e.act(|r| r.keep_keepsake(k, &png)).unwrap();
    assert!(e.see(|r| r.keepsakes())[0].name == "زر" && e.see(|r| r.keepsake_picture(&kept)).is_some());
    e.act(|r| r.drop_keepsake(&kept));
    assert!(e.see(|r| r.keepsakes()).is_empty() && e.see(|r| r.keepsake_picture("../x")).is_none());
    assert_eq!(e.see(|r| r.written_in(&id, &["none-of-it", "buy"])), Some(("index.html".into(), 1)));

    // both notes are one task, with the picture that holds their numbers
    assert_eq!(e.act(|r| r.send_notes(&id, Some(&png), false)).unwrap(), 2);
    let room = e.see(|r| r.get(&id).unwrap().clone());
    let t = room.tasks.last().unwrap();
    assert!(
        t.image.is_some()
            && t.text.contains("1. كبّره. العنصر: «اطلب» (button.buy)")
            && t.text.contains("2. انقل «اطلب»")
    );
    let n = e.see(|r| r.easel(&id)).notes;
    assert!(n.iter().all(|n| n.task.as_ref() == Some(&t.id)) && n[0].id == first);
    assert_eq!(e.see(|r| r.note_state(&id, &n[0])), "with");
    assert!(e.act(|r| r.send_notes(&id, None, false)).is_err(), "they are not sent twice");
    // while they work nobody else writes
    assert!(e.act(|r| r.paint_look(&id, &one("--brown", "", "#000000"))).is_err());
    e.act(|r| r.act(&id, &t.id, TaskAct::Stop)).unwrap();
    assert_eq!(e.see(|r| r.note_state(&id, &n[0])), "with", "a task that waits is not over");
    e.act(|r| r.act(&id, &t.id, TaskAct::Cancel)).unwrap();
    assert_eq!(e.see(|r| r.note_state(&id, &n[0])), "left");
    e.act(|r| r.drop_look(&id, &v)).unwrap();
    assert!(
        e.see(|r| r.easel(&id)).versions.is_empty()
            && !d.join("data/rooms").join(&id).join("easel").join(shot).exists()
    );
    assert!(e.close().await);
    away(&d);
}
