//! More than one account for a member's program. Alone in its file: where a program finds its account is one thing for the whole app.
mod common;
use batriq_core::model::Who;
use batriq_runtime::{Engine, Setup};
use common::{World, away, dir};
use std::path::Path;
use std::sync::Arc;

fn start(d: &Path) -> Engine {
    let s = Setup { clocks: false, browsers: vec![], ..Setup::new(d.join("data"), Arc::new(World::default())) };
    Engine::start(s).unwrap().0
}
/// Each account has a folder of its own, he moves between them himself, and only the one he takes away goes.
#[tokio::test(flavor = "multi_thread")]
async fn he_moves_between_his_accounts_and_nothing_does_it_for_him() {
    use batriq_system::programs::command;
    if command(Who::Claude).is_none() || command(Who::Chatgpt).is_none() {
        return eprintln!("needs their programs here; they are not run");
    }
    let home_of = |m| batriq_system::programs::home_of(&command(m).unwrap()).map(|x| x.1);
    let d = dir("accounts");
    let e = start(&d);
    assert!(e.add_account(Who::Gemini, "ثاني").await.is_err(), "its program knows only one");
    assert!(home_of(Who::Claude).is_none());
    e.add_account(Who::Claude, "العمل").await.unwrap();
    let first = home_of(Who::Claude).unwrap();
    assert!(first.is_dir() && std::fs::read_dir(&first).unwrap().next().is_none(), "nothing of his sign-in is brought");
    assert!(home_of(Who::Chatgpt).is_none());
    assert!(e.add_account(Who::Claude, "العمل").await.is_err());
    e.add_account(Who::Claude, "البيت").await.unwrap();
    let l = e.see(|r| r.set.accounts.clone());
    assert!(l.len() == 2 && home_of(Who::Claude).unwrap() != first);
    e.use_account(Who::Claude, Some(&l[0].id)).await.unwrap();
    assert_eq!(home_of(Who::Claude).as_ref(), Some(&first));
    std::fs::write(first.join("kept"), "x").unwrap();
    // the one in use is taken away: his own first account is what is left in its place
    e.drop_account(Who::Claude, &l[0].id).await.unwrap();
    assert!(home_of(Who::Claude).is_none() && !first.exists());
    assert!(d.join("data/accounts").join(&l[1].id).is_dir());
    e.use_account(Who::Claude, Some(&l[1].id)).await.unwrap();
    assert!(e.close().await);
    drop(e);
    batriq_system::programs::set_home(Who::Claude, None);
    let e = start(&d);
    assert!(home_of(Who::Claude).unwrap().ends_with(&l[1].id), "it stays as he chose after a restart");
    e.use_account(Who::Claude, None).await.unwrap();
    assert!(e.close().await);
    away(&d);
}
