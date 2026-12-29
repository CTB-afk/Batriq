//! A project's own tests are found, run on a copy, and a planted fault is caught.
use batriq_system::suites::{run_suites, suites_of};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

struct Made(PathBuf);
impl Drop for Made {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn project(name: &str, files: &[(&str, &str)]) -> Made {
    let at = std::env::temp_dir().join(format!("batriq-suites {name} {}", std::process::id()));
    for (f, text) in files {
        let f = at.join(f);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, text).unwrap();
    }
    Made(at)
}
const TEST: &str = "const t=require('node:test'),a=require('node:assert');const {total}=require('./total.js');t('the tax is counted',()=>a.strictEqual(total(10),11.5));t('nothing costs nothing',()=>a.strictEqual(total(0),0));require('fs').writeFileSync('left-behind.txt','x');";
const PACKAGE: &str = r#"{"scripts":{"test":"node --test"}}"#;
async fn run(at: &Path, stop: &CancellationToken, secs: u64) -> Result<Vec<batriq_core::model::TestRun>, String> {
    run_suites(at, &suites_of(at).mark, false, stop, Duration::from_secs(secs)).await
}
#[tokio::test]
async fn a_planted_fault_is_caught_and_its_repair_passes() {
    let p = project(
        "node",
        &[("package.json", PACKAGE), ("total.js", "exports.total=(n)=>n;"), ("total.test.js", TEST), (".env", "KEY=1")],
    );
    let s = suites_of(&p.0);
    assert_eq!(s.list.iter().map(|x| x.command.as_str()).collect::<Vec<_>>(), ["npm test"]);
    if s.list[0].missing.is_some() {
        return; // no Node.js here
    }
    let stop = CancellationToken::new();
    let r = run(&p.0, &stop, 60).await.unwrap();
    assert_eq!((r[0].ok, r[0].passed, r[0].failed), (Some(false), 1, 1), "{r:?}");
    assert!(r[0].said.contains("11.5"), "{}", r[0].said);
    assert!(!r[0].said.contains("batriq-lab"), "where the copy was is nobody's business: {}", r[0].said);
    std::fs::write(p.0.join("total.js"), "exports.total=(n)=>n*1.15;").unwrap();
    let r = run(&p.0, &stop, 60).await.unwrap();
    assert_eq!((r[0].ok, r[0].passed, r[0].failed), (Some(true), 2, 0), "{r:?}");
    assert!(!p.0.join("left-behind.txt").exists(), "the project itself is not written in");
}
#[tokio::test]
async fn what_changed_since_he_allowed_it_does_not_run_and_an_endless_one_is_ended() {
    let p = project(
        "slow",
        &[
            ("package.json", PACKAGE),
            ("a.test.js", "require('node:test')('waits',()=>new Promise(r=>setTimeout(r,60000)));"),
        ],
    );
    let was = suites_of(&p.0);
    if was.list[0].missing.is_some() {
        return;
    }
    let stop = CancellationToken::new();
    let r = run(&p.0, &stop, 3).await.unwrap();
    assert!(r[0].ok == Some(false) && r[0].said.contains("أوقفناها"), "{r:?}");
    let (s, at) = (stop.clone(), std::time::Instant::now());
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(1)).await;
        s.cancel();
    });
    assert_eq!(run(&p.0, &stop, 60).await, Err(String::new()));
    assert!(at.elapsed() < Duration::from_secs(8));
    std::fs::write(p.0.join("package.json"), r#"{"scripts":{"test":"node --test && node other.js"}}"#).unwrap();
    assert!(run_suites(&p.0, &was.mark, false, &CancellationToken::new(), Duration::from_secs(9)).await.is_err());
}
#[tokio::test]
async fn packages_are_led_to_and_stay() {
    let p = project(
        "packages",
        &[
            ("package.json", r#"{"scripts":{"test":"node --test"},"dependencies":{"tax":"1"}}"#),
            ("a.test.js", "require('node:test')('it is there',()=>require('tax'));"),
        ],
    );
    let s = suites_of(&p.0);
    if s.list[0].cmd.is_empty() {
        return;
    }
    assert!(s.list[0].missing.as_deref().is_some_and(|m| m.contains("npm install")));
    std::fs::create_dir_all(p.0.join("node_modules/tax")).unwrap();
    std::fs::write(p.0.join("node_modules/tax/index.js"), "module.exports=1").unwrap();
    let r = run(&p.0, &CancellationToken::new(), 60).await.unwrap();
    assert_eq!(r[0].ok, Some(true), "{r:?}");
    assert!(p.0.join("node_modules/tax/index.js").exists(), "removing the copy leaves the packages");
}
#[test]
fn every_kind_of_project_is_known() {
    let of = |name: &str, files: &[(&str, &str)]| {
        let p = project(name, files);
        suites_of(&p.0).list.into_iter().map(|s| s.command).collect::<Vec<_>>()
    };
    assert_eq!(of("rust", &[("Cargo.toml", "")]), ["cargo test"]);
    assert_eq!(of("py", &[("tests/test_a.py", "import unittest")]), ["python -m unittest discover -s tests -t ."]);
    assert_eq!(of("pytest", &[("test_a.py", "import pytest")]), ["python -m pytest -q"]);
    assert_eq!(of("go", &[("go.mod", "")]), ["go test ./..."]);
    assert_eq!(of("net", &[("a.csproj", "")]), ["dotnet test"]);
    assert_eq!(of("bare", &[("test/a.test.mjs", "")]), ["node --test"]);
    assert_eq!(of("page", &[("index.html", "")]), Vec::<String>::new());
    let e2e = r#"{"scripts":{"test":"jest","test:e2e":"x","e2e":"npm run test:e2e"}}"#;
    assert_eq!(of("e2e", &[("package.json", e2e)]), ["npm test", "npm run test:e2e", "npm run e2e"]);
    let empty = r#"{"scripts":{"test":"echo \"Error: no test specified\" && exit 1"}}"#;
    assert_eq!(of("empty", &[("package.json", empty)]), Vec::<String>::new());
}

/// The project's own test tries to read a file beside it and to write one there. Outside both work; shut in neither does, and what stays inside still passes.
#[tokio::test]
async fn a_project_that_is_not_trusted_is_tested_inside_walls() {
    let his = batriq_system::run::Scratch::new("his").unwrap();
    let file = his.path().join("his.txt");
    std::fs::write(&file, "made up").unwrap();
    let p = batriq_system::run::Scratch::new("untrusted").unwrap();
    let test = r#"
const test = require("node:test"), assert = require("node:assert"), fs = require("node:fs");
const his = FILE;
test("inside", () => { fs.writeFileSync("a.txt", "1"); assert.equal(fs.readFileSync("a.txt", "utf8"), "1"); });
test("reads him", () => { fs.readFileSync(his); });
test("writes there", () => { fs.writeFileSync(his + ".new", "x"); });
"#;
    let name = serde_json::to_string(&file.to_string_lossy()).unwrap();
    std::fs::write(p.path().join("a.test.js"), test.replace("FILE", &name)).unwrap();
    std::fs::write(p.path().join("package.json"), r#"{"name":"x","scripts":{"test":"node --test"}}"#).unwrap();
    let s = suites_of(p.path());
    if s.list.iter().any(|x| x.missing.is_some()) {
        return; // no Node here
    }
    let run = async |shut| {
        let l = run_suites(p.path(), &s.mark, shut, &CancellationToken::new(), Duration::from_secs(60)).await.unwrap();
        (l[0].passed, l[0].failed, l[0].said.clone())
    };
    let out = run(false).await;
    assert_eq!((out.0, out.1), (3, 0), "outside all of it works: {out:?}");
    let new = his.path().join("his.txt.new");
    assert!(new.exists());
    std::fs::remove_file(&new).unwrap();
    let shut = run(true).await;
    assert_eq!((shut.0, shut.1), (1, 2), "{shut:?}");
    assert!(!new.exists());
}
