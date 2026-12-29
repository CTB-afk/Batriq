//! A project is made ready only when he pressed for it, never while they work, and what he forbade stays forbidden.
mod common;
use batriq_core::model::{Op, Rule, Who};
use batriq_core::ship::{Step, Wants};
use batriq_engine::NewRoom;
use batriq_runtime::Engine;
use common::{World, away, dir};
use std::sync::Arc;
use std::time::{Duration, Instant};

async fn ended(e: &Engine, id: &str) -> batriq_core::ship::Ship {
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let x = e.see(|r| r.get(id).unwrap().ships.last().cloned());
        if let Some(x) = x.filter(|x| x.state != Step::Run) {
            return x;
        }
        assert!(Instant::now() < end, "it never ended");
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
}
#[tokio::test(flavor = "multi_thread")]
async fn it_is_made_ready_by_his_press_and_kept_where_he_finds_it() {
    let d = dir("ship");
    let folder = d.join("مشروع التقرير");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("تقرير.md"), "# تقرير\n").unwrap();
    std::fs::write(folder.join("أسعار الجملة.txt"), "10").unwrap();
    let e = common::engine(&d, Arc::new(World::default()), &Who::MEMBERS).await;
    let new = NewRoom {
        title: "تقرير".into(),
        team: Who::MEMBERS.to_vec(),
        folder: Some(folder.display().to_string()),
        ..Default::default()
    };
    let id = e.act(|r| r.create(new)).unwrap();
    let b = e.see(|r| r.before_ship(&id)).unwrap();
    assert!(b.no.is_none() && b.plan.kind == "files" && b.done.is_empty(), "{b:?}");
    let wants = Wants { mark: b.plan.mark.clone(), ..Default::default() };

    // another plan than the one he saw, and a rule of his own
    assert!(e.act(|r| r.ship(&id, Wants::default())).unwrap_err().text.contains("راجعها"));
    e.act(|r| r.set_rule(&id, None, Op::Commands, Some(Rule::Never))).unwrap();
    assert!(e.act(|r| r.ship(&id, wants.clone())).unwrap_err().text.contains("تمنع"));
    e.act(|r| r.set_rule(&id, None, Op::Commands, None)).unwrap();
    assert!(e.see(|r| r.get(&id).unwrap().ships.is_empty()));

    e.act(|r| r.ship(&id, wants.clone())).unwrap();
    assert!(e.act(|r| r.ship(&id, wants.clone())).is_err(), "one at a time");
    let x = ended(&e, &id).await;
    assert!(x.good() && x.version == "1.0.0", "{:#?}", x.checks);
    let at = e.see(|r| r.delivery(&id, &x.id)).unwrap();
    for f in [&x.parcel.as_ref().unwrap().file, "REPORT.md", "PULL_REQUEST.md", "SHA256SUMS.txt"] {
        assert!(at.join(f).is_file(), "{f}");
    }
    assert_eq!(std::fs::read_to_string(folder.join("VERSION")).unwrap(), "1.0.0\n");
    assert!(folder.join("README.md").exists() && folder.join("CHANGELOG.md").exists());
    let r = e.see(|r| r.get(&id).unwrap().clone());
    assert!(r.points.iter().any(|p| p.kind == "ship"), "there is a point to go back to");
    assert!(r.log.iter().any(|x| x.kind == "ship") && r.log.iter().any(|x| x.kind == "shipped" && x.ok == Some(true)));

    // the next is beside it, and never over it
    let mark = e.see(|r| r.before_ship(&id)).unwrap().plan.mark;
    e.act(|r| r.ship(&id, Wants { mark, bump: "same".into(), ..Default::default() })).unwrap();
    let y = ended(&e, &id).await;
    assert!(y.good() && y.folder != x.folder && at.join(&x.parcel.unwrap().file).is_file(), "{y:?}");
    assert!(e.close().await);
    drop(e);
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn what_the_closing_of_the_app_cut_off_is_no_package() {
    let d = dir("ship-cut");
    let folder = d.join("بطيء");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("package.json"), r#"{"scripts":{"build":"node -e \"setTimeout(()=>{},60000)\""}}"#)
        .unwrap();
    let e = common::engine(&d, Arc::new(World::default()), &Who::MEMBERS).await;
    let new = NewRoom {
        title: "بطيء".into(),
        team: Who::MEMBERS.to_vec(),
        folder: Some(folder.display().to_string()),
        ..Default::default()
    };
    let id = e.act(|r| r.create(new)).unwrap();
    let plan = e.see(|r| r.before_ship(&id)).unwrap().plan;
    if plan.build.unwrap().missing.is_some() {
        return;
    }
    e.act(|r| r.ship(&id, Wants { mark: plan.mark, ..Default::default() })).unwrap();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(e.close().await);
    drop(e);
    let e = common::engine(&d, Arc::new(World::default()), &Who::MEMBERS).await;
    let x = e.see(|r| r.get(&id).unwrap().ships.last().cloned()).unwrap();
    assert!(x.stopped && !x.good() && x.parcel.is_none() && !folder.join("CHANGELOG.md").exists(), "{x:?}");
    assert!(e.close().await);
    drop(e);
    away(&d);
}
