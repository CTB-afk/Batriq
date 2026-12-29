//! Two projects do not see each other; what is changed, removed or kept from them is so in the index too.
use batriq_storage::brain::Brain;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.test-data/run")
        .join(format!("{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn put(d: &Path, f: &str, t: &str) {
    let p = d.join(f);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, t).unwrap();
}
#[test]
fn each_project_has_its_own_and_only_what_is_there_now() {
    let d = dir("brain");
    let (a, b) = (d.join("a"), d.join("b"));
    put(&a, "prices.json", "[{ \"coffee\": 12 }]");
    put(&a, "menu.js", "fetch('prices.json')\nfunction showPrices() {}\n");
    put(&a, "index.html", "<h1>مقهى النخلة</h1><script src=\"menu.js\"></script>");
    put(&a, "contracts/deal.md", "# العقد\nسعر التوريد 5000 ريال\n");
    put(&a, "notes.md", "# سر\napi_key: \"Zx81Kq92LmN3\"\n");
    put(&b, "shop.md", "# أسعار الورد\nالباقة 80 ريال\n");
    let x = Brain::open(&d.join("index.db")).unwrap();
    let blind = vec!["contracts/".to_string()];
    let none: Vec<String> = vec![];
    let n = x.refresh("a", &a, &none).unwrap();
    assert_eq!((n.read, n.gone, n.size.files, n.size.out), (5, 0, 5, 0));
    x.refresh("b", &b, &none).unwrap();
    let files = |p: &str, r: &Path, not: &[String], ask: &str| {
        x.find(p, r, not, ask, 8).unwrap().into_iter().map(|h| h.file).collect::<Vec<_>>()
    };

    // by meaning, over both languages, and never from the other project
    let l = files("a", &a, &none, "كم أسعار القهوة؟");
    assert!(l.contains(&"prices.json".into()) && l.contains(&"menu.js".into()), "{l:?}");
    assert!(!l.contains(&"shop.md".into()));
    assert_eq!(files("b", &b, &none, "أسعار"), ["shop.md"]);
    let deal = x.find("a", &a, &none, "العقد", 3).unwrap();
    assert!(deal[0].file == "contracts/deal.md" && deal[0].head == "العقد" && deal[0].from == 1 && deal[0].at > 0);
    let secret = x.find("a", &a, &none, "api key", 3).unwrap();
    assert!(!secret.is_empty() && secret.iter().all(|h| !h.text.contains("Zx81Kq92LmN3")), "{secret:?}");

    // kept from them: gone from it at once, and from any search before that
    assert!(!files("a", &a, &blind, "سعر التوريد").contains(&"contracts/deal.md".into()));
    let n = x.refresh("a", &a, &blind).unwrap();
    assert_eq!((n.read, n.gone, n.size.files, n.size.out), (0, 1, 4, 1));
    assert!(!files("a", &a, &none, "التوريد").contains(&"contracts/deal.md".into()), "it is not in it at all");

    // changed and removed, without being told
    std::thread::sleep(std::time::Duration::from_millis(20));
    put(&a, "menu.js", "function openDoor() {}\n");
    let l = x.find("a", &a, &blind, "showPrices", 5).unwrap();
    assert!(l.iter().all(|h| !h.text.contains("showPrices")), "{l:?}");
    x.refresh("a", &a, &blind).unwrap();
    assert_eq!(files("a", &a, &blind, "openDoor"), ["menu.js"]);
    std::fs::remove_file(a.join("prices.json")).unwrap();
    assert!(!files("a", &a, &blind, "coffee").contains(&"prices.json".into()));
    let m = x.map("a").unwrap();
    assert_eq!(m["index.html"], ["menu.js"]);
    assert!(m["menu.js"].is_empty() && !m.contains_key("contracts/deal.md"));

    // opened again it is as it was, and a broken one is made anew
    drop(x);
    let x = Brain::open(&d.join("index.db")).unwrap();
    assert_eq!(x.refresh("a", &a, &blind).unwrap().read, 0, "nothing is read twice");
    x.forget("a").unwrap();
    assert_eq!((x.size("a").unwrap().files, x.size("b").unwrap().files), (0, 1));
    drop(x);
    for f in ["index.db-wal", "index.db-shm"] {
        let _ = std::fs::remove_file(d.join(f));
    }
    std::fs::write(d.join("index.db"), "this is no database, only words that fill it").unwrap();
    assert_eq!(Brain::open(&d.join("index.db")).unwrap().size("a").unwrap().files, 0);
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn a_large_project_is_read_once_and_looked_up_quickly() {
    let d = dir("brain-large");
    let root = d.join("p");
    for i in 0..1200 {
        put(
            &root,
            &format!("part{}/file{i}.js", i % 30),
            &format!(
                "import './file{}.js'\n{}",
                i + 30,
                format!("function work{i}() {{ return price{i} }}\n").repeat(40)
            ),
        );
    }
    let x = Brain::open(&d.join("index.db")).unwrap();
    let t = Instant::now();
    assert_eq!(x.refresh("p", &root, &[]).unwrap().read, 1200);
    let first = t.elapsed();
    let t = Instant::now();
    assert_eq!(x.refresh("p", &root, &[]).unwrap().read, 0);
    let again = t.elapsed();
    let t = Instant::now();
    assert_eq!(x.find("p", &root, &[], "work777", 5).unwrap()[0].file, "part27/file777.js");
    let look = t.elapsed();
    println!(
        "first {first:?}, again {again:?}, look {look:?}, {} KB",
        std::fs::metadata(d.join("index.db")).unwrap().len() / 1024
    );
    assert!(again.as_secs_f64() < 3.0 && look.as_secs_f64() < 1.0, "{again:?} {look:?}");
    drop(x);
    std::fs::remove_dir_all(&d).unwrap();
}

/// A made-up model: it knows two words for a lion.
fn meaning(t: &str) -> Vec<f32> {
    let of = |l: &[&str]| l.iter().filter(|w| t.contains(*w)).count() as f32;
    let mut v = vec![0.2; 8];
    v[0] += of(&["ليث", "أسد"]);
    v[1] += of(&["قهوة", "coffee"]);
    v[2] += of(&["دفع", "payment"]);
    v
}
#[test]
fn what_has_none_of_the_words_is_found_by_its_meaning() {
    let d = dir("sense");
    let a = d.join("a");
    put(&a, "rent.md", "# الأجرة\nفي الحديقة أسد كبير\n");
    put(&a, "cup.md", "# القائمة\ncoffee and tea\n");
    put(&a, "pay.md", "# الحساب\npayment by card\n");
    put(&a, "hidden/x.md", "# سر\nأسد المدير\n");
    let x = Brain::open(&d.join("index.db")).unwrap();
    let none: Vec<String> = vec![];
    x.refresh("a", &a, &none).unwrap();
    let ask = |blind: &[String]| x.find("a", &a, blind, "ليث", 5).unwrap();
    assert!(ask(&none).is_empty(), "no word of it is there");
    let learn = || {
        let l = x.bare("a", "m", 100).unwrap();
        let l: Vec<_> = l.into_iter().map(|(id, t)| (id, meaning(&t))).collect();
        x.know("m", &l).unwrap();
        l.len()
    };
    assert_eq!((learn(), learn()), (4, 0), "each piece once");
    assert!(ask(&none).is_empty(), "nobody is asked before he says so");
    x.sense(Some(("m".into(), Box::new(|t| Some(meaning(t))))));
    let l = ask(&none);
    assert!(l.len() == 2 && l.iter().all(|h| h.sense && h.text.contains("أسد")), "{l:?}");
    let blind = vec!["hidden/".to_string()];
    assert!(ask(&blind).iter().all(|h| h.file == "rent.md"), "what he keeps from them stays kept");
    // changed since: its old meaning is not told
    std::thread::sleep(std::time::Duration::from_millis(20));
    put(&a, "rent.md", "# الأجرة\nشقة مفروشة\n");
    assert!(ask(&blind).is_empty());
    x.refresh("a", &a, &blind).unwrap();
    assert_eq!((learn(), x.sensed("m").unwrap()), (1, (3, 3)));
    // it does not answer now: by words, as before
    x.sense(Some(("m".into(), Box::new(|_| None))));
    assert!(x.find("a", &a, &blind, "coffee", 5).unwrap()[0].file == "cup.md" && ask(&blind).is_empty());
}
