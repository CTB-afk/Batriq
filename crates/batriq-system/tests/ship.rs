//! A made-up project is made ready: a build that fails makes no package, a planted key stops it, and what comes out opens in an empty folder.
use batriq_core::ship::{Check, Ship, Step, Wants};
use batriq_system::ship::{Order, Shipped, plan_of, ship, unpack};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tokio_util::sync::CancellationToken;

struct Made(PathBuf);
impl Drop for Made {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn put(at: &Path, files: &[(&str, &str)]) {
    for (f, text) in files {
        let f = at.join(f);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, text).unwrap();
    }
}
fn project(name: &str, files: &[(&str, &str)]) -> Made {
    let at = std::env::temp_dir().join(format!("batriq-ship {name} {}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    put(&at.join("المشروع"), files);
    std::fs::create_dir_all(at.join("out")).unwrap();
    Made(at)
}
fn order(m: &Made, wants: Wants) -> Order {
    let root = m.0.join("المشروع");
    let mark = plan_of(&root).mark;
    Order {
        to: m.0.join("out"),
        name: "متجر تمور النخلة".into(),
        wants: Wants { mark, ..wants },
        asked: "متجر تمور صغير".into(),
        done: vec!["صفحة المتجر".into()],
        day: "2026-12-25".into(),
        blind: vec!["أسعار الجملة.txt".into()],
        stop: CancellationToken::new(),
        root,
    }
}
fn step(s: &Ship, k: &str) -> Check {
    s.checks.iter().find(|c| c.key == k).cloned().unwrap_or_default()
}
fn out(m: &Made) -> Vec<String> {
    std::fs::read_dir(m.0.join("out"))
        .unwrap()
        .flatten()
        .map(|f| f.file_name().to_string_lossy().into_owned())
        .collect()
}
async fn go(o: &Order) -> (Shipped, Vec<String>) {
    let told = Mutex::new(vec![]);
    let r = ship(o, &|c: Check| told.lock().unwrap().push(format!("{}:{:?}", c.key, c.step))).await.unwrap();
    (r, told.into_inner().unwrap())
}
const BUILD: &str = "const fs=require('fs');const s=fs.readFileSync('src/app.js','utf8');new Function(s);fs.mkdirSync('dist',{recursive:true});fs.writeFileSync('dist/index.html','<!doctype html><html lang=\"ar\"><meta charset=utf-8><title>متجر</title><h1>تمور</h1><script src=\"app.js\"></script></html>');fs.writeFileSync('dist/app.js',s);";
fn shop(app: &str) -> Vec<(&'static str, String)> {
    vec![
        ("package.json", r#"{"name":"date-shop","version":"1.0.0","scripts":{"build":"node build.js","test":"node --test"},"dependencies":{"left-pad":"1"}}"#.into()),
        ("node_modules/left-pad/package.json", r#"{"name":"left-pad"}"#.into()),
        ("build.js", BUILD.into()),
        ("src/app.js", app.into()),
        ("app.test.js", "require('node:test')('works',()=>{});".into()),
        ("dist/old.txt", "an old build".into()),
        (".env", "KEY=1".into()),
        ("store.db", "x".into()),
        ("أسعار الجملة.txt", "10".into()),
    ]
}
fn borrowed<'a>(l: &'a [(&'static str, String)]) -> Vec<(&'a str, &'a str)> {
    l.iter().map(|(a, b)| (*a, b.as_str())).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_build_makes_nothing_and_its_repair_makes_a_package_that_opens() {
    let m = project("shop", &borrowed(&shop("document.title = ;")));
    let root = m.0.join("المشروع");
    let p = plan_of(&root);
    assert_eq!(
        (p.kind, p.was.as_str(), p.name.as_str(), p.versioned.as_str()),
        ("node", "1.0.0", "date-shop", "package.json")
    );
    assert_eq!(p.build.as_ref().unwrap().command, "npm run build");
    if p.build.unwrap().missing.is_some() {
        return; // no Node.js here
    }
    let (r, _) = go(&order(&m, Wants { bump: "add".into(), ..Default::default() })).await;
    let c = step(&r.ship, "build");
    assert!(c.step == Step::Bad && c.list.iter().any(|l| l.contains("SyntaxError")), "{c:?}");
    assert!(!c.list.iter().any(|l| l.contains("batriq-ship")), "where the copy was is nobody's business: {c:?}");
    assert!(!r.ship.good() && r.ship.parcel.is_none() && r.wrote.is_empty() && out(&m).is_empty());
    assert!(step(&r.ship, "tests").step == Step::Good && step(&r.ship, "package").step != Step::Good);

    put(&root, &[("src/app.js", "document.title = 'متجر التمور';")]);
    let (r, told) = go(&order(&m, Wants { bump: "add".into(), ..Default::default() })).await;
    assert!(r.ship.good(), "{:#?}", r.ship.checks);
    assert_eq!((r.ship.was.as_str(), r.ship.version.as_str()), ("1.0.0", "1.1.0"));
    assert!(told.iter().position(|x| x == "build:Run") < told.iter().position(|x| x == "build:Good"));
    let c = step(&r.ship, "licences");
    assert!(c.step == Step::Note && c.list == ["left-pad"], "{c:?}");
    let p = r.ship.parcel.clone().unwrap();
    assert_eq!(p.file, "date-shop-1.1.0.zip");
    let clean = m.0.join("clean");
    let l = unpack(&m.0.join("out").join(&p.file), &clean).unwrap();
    let l: Vec<&str> = l.keys().map(|k| k.strip_prefix("date-shop-1.1.0/").unwrap()).collect();
    assert_eq!(
        l,
        ["CHANGELOG.md", "README.md", "THIRD_PARTY.md", "app.js", "index.html"],
        "only what was built now, and its papers"
    );
    let c = step(&r.ship, "private");
    assert!([".env", "store.db", "أسعار الجملة.txt"].iter().all(|f| c.list.iter().any(|x| x == f)), "{c:?}");
    let wrote: Vec<&str> = r.wrote.iter().map(|w| w.file.as_str()).collect();
    assert_eq!(wrote, ["package.json", "CHANGELOG.md", "README.md"]);
    assert!(r.wrote[0].now.contains("\"version\":\"1.1.0\"") && r.wrote[1].now.contains("صفحة المتجر"));
    assert!(
        std::fs::read_to_string(root.join("package.json")).unwrap().contains("1.0.0")
            && !root.join("README.md").exists(),
        "the project itself is only read"
    );
    assert!(root.join("node_modules/left-pad/package.json").exists() && root.join("dist/old.txt").exists());
}
#[tokio::test(flavor = "multi_thread")]
async fn a_planted_key_stops_it_until_he_says_what_to_do() {
    // put together here, so that no file of ours looks like one
    let key = format!("sk-{}{}", "ant-api03-", "Zx81Qw92Er73Ty64Ui55Op46As37Df28Gh19Jk");
    let config = format!("// settings\n\nconst key = \"{key}\";\n");
    let m = project(
        "key",
        &[("index.html", "<!doctype html><title>x</title><h1>x</h1>"), ("config.js", &config), ("VERSION", "2.0.0\n")],
    );
    let (r, _) = go(&order(&m, Wants { bump: "fix".into(), ..Default::default() })).await;
    assert!(!r.ship.good() && r.ship.parcel.is_none() && out(&m).is_empty());
    let l = &r.ship.leaks;
    assert!(l.len() == 1 && l[0].file == "config.js" && l[0].line == 3 && l[0].start == "sk-a" && l[0].whole, "{l:?}");
    assert!(!format!("{:?}", r.ship).contains("Zx81Qw92"), "its value is nowhere");

    let left = Wants { bump: "fix".into(), out: vec!["config.js".into()], ..Default::default() };
    let (r, _) = go(&order(&m, left)).await;
    assert!(r.ship.good(), "{:#?}", r.ship.checks);
    let l = unpack(&m.0.join("out").join(r.ship.parcel.unwrap().file), &m.0.join("a")).unwrap();
    assert!(!l.keys().any(|k| k.ends_with("config.js")) && l.keys().any(|k| k.ends_with("index.html")), "{l:?}");

    let fine = Wants {
        bump: "fix".into(),
        fine: vec![r.ship.leaks.first().map_or_else(|| l_mark(&key), |x| x.mark.clone())],
        ..Default::default()
    };
    let (r, _) = go(&order(&m, fine)).await;
    assert!(r.ship.good() && step(&r.ship, "secrets").note.contains("ليس سراً"), "{:#?}", r.ship.checks);
}
fn l_mark(v: &str) -> String {
    batriq_core::keep::hex(format!("batriq:{v}").as_bytes())
}
#[tokio::test]
async fn another_plan_needs_another_look_and_a_stop_leaves_nothing() {
    let m = project(
        "mark",
        &[("a.txt", "x"), ("package.json", r#"{"scripts":{"build":"node -e \"setTimeout(()=>{},60000)\""}}"#)],
    );
    let mut o = order(&m, Wants::default());
    if plan_of(&o.root).build.unwrap().missing.is_some() {
        return;
    }
    let stop = o.stop.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        stop.cancel();
    });
    let (r, _) = go(&o).await;
    assert!(r.ship.stopped && !r.ship.good() && out(&m).is_empty(), "{:?}", r.ship);
    put(&o.root, &[("package.json", r#"{"scripts":{"build":"node other.js"}}"#)]);
    o.stop = CancellationToken::new();
    assert!(ship(&o, &|_| {}).await.unwrap_err().contains("راجعها"));
}
#[tokio::test(flavor = "multi_thread")]
async fn plain_files_are_a_package_too() {
    let m = project("files", &[("تقرير.md", "# تقرير\n"), ("README.md", "mine")]);
    let (r, _) = go(&order(&m, Wants::default())).await;
    assert!(r.ship.good() && r.ship.version == "1.0.0", "{:#?}", r.ship.checks);
    assert_eq!(r.ship.parcel.unwrap().file, "متجر-تمور-النخلة-1.0.0.zip");
    assert!(!r.wrote.iter().any(|w| w.file == "README.md"), "his own words stay");
}

/// Real tools of this computer, on small projects of their own. A tool that is not here is said to be missing.
#[tokio::test(flavor = "multi_thread")]
async fn other_languages_are_tested_built_and_packed_too() {
    const RUST: [(&str, &str); 3] = [
        ("Cargo.toml", "[package]\nname = \"sum\"\nversion = \"0.4.0\"\nedition = \"2021\"\n[workspace]\n"),
        ("Cargo.lock", "version = 4\n\n[[package]]\nname = \"sum\"\nversion = \"0.4.0\"\n"),
        (
            "src/main.rs",
            "fn main() { println!(\"sum {}\", add(2, 40)); }\nfn add(a: i32, b: i32) -> i32 { a + b }\n#[test]\nfn adds() { assert_eq!(add(1, 2), 3); }\n",
        ),
    ];
    const NET: [(&str, &str); 2] = [
        (
            "Greet.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net10.0</TargetFramework><Version>1.2.0</Version></PropertyGroup></Project>",
        ),
        ("Program.cs", "System.Console.WriteLine(\"hello\");"),
    ];
    const PY: [(&str, &str); 3] = [
        ("tool.py", "def add(a, b):\n    return a + b\nif __name__ == '__main__':\n    print(add(1, 2))\n"),
        (
            "test_tool.py",
            "import unittest\nfrom tool import add\nclass T(unittest.TestCase):\n    def test_add(self):\n        self.assertEqual(add(1, 2), 3)\n",
        ),
        ("pyproject.toml", "[project]\nname = \"tool\"\nversion = \"0.2.0\"\n"),
    ];
    const GO: [(&str, &str); 2] =
        [("go.mod", "module hi\n\ngo 1.22\n"), ("main.go", "package main\n\nfunc main() { println(\"hi\") }\n")];
    let one = |name: &'static str, files: &'static [(&'static str, &'static str)], exe: &'static str| async move {
        let m = project(name, files);
        let o = order(&m, Wants { bump: "fix".into(), ..Default::default() });
        let plan = plan_of(&o.root);
        assert_eq!(plan.kind, name);
        let (r, _) = go(&o).await;
        println!("{name}: {:#?}", r.ship.checks);
        if let Some(why) = plan.build.and_then(|b| b.missing) {
            assert!(step(&r.ship, "build").note == why && !r.ship.good() && out(&m).is_empty());
            return false;
        }
        assert!(r.ship.good(), "{name}: {:#?}", r.ship.checks);
        assert!(step(&r.ship, "tests").step != Step::Bad);
        let l = unpack(&m.0.join("out").join(&r.ship.parcel.clone().unwrap().file), &m.0.join("clean")).unwrap();
        assert!(l.keys().any(|k| k.ends_with(exe)) && !l.keys().any(|k| k.contains("/obj/")), "{l:?}");
        true
    };
    let (rust, net, py, _) = tokio::join!(
        one("rust", &RUST, "/sum.exe"),
        one("dotnet", &NET, "/Greet.exe"),
        one("python", &PY, "/tool.py"),
        one("go", &GO, ".exe")
    );
    assert!(rust && py);
    println!("dotnet here: {net}");
}
