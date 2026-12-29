//! The shelf of ready skills offers what the first version offered. The answers were recorded from it in December 2026.
use batriq_core::shelf::{self, Shelf, Taken};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::LazyLock;

static DATA: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(&std::fs::read_to_string(here("tests/golden/shelf.json")).unwrap()).unwrap());
static SHELF: LazyLock<Shelf> =
    LazyLock::new(|| Shelf::new(PathBuf::new(), Some(here("../../seed").into()), &Value::Null));
fn here(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(p)
}
fn cases(k: &str) -> &'static Vec<Value> {
    DATA[k].as_array().unwrap()
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn round(n: f64) -> i64 {
    (n * 1e6).round() as i64
}
/// Says every difference at once, not only the first.
fn all_same(k: &str, one: impl Fn(&Value) -> (Value, Value)) {
    let bad: Vec<String> = cases(k)
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let (ours, theirs) = one(c);
            let cut = |v: &Value| v.to_string().chars().take(700).collect::<String>();
            (ours != theirs).then(|| {
                format!(
                    "{k} {i} {}\n  ours   {}\n  theirs {}",
                    s(&c["text"]).chars().take(60).collect::<String>(),
                    cut(&ours),
                    cut(&theirs)
                )
            })
        })
        .collect();
    assert!(
        bad.is_empty(),
        "{} of {} differ\n{}",
        bad.len(),
        cases(k).len(),
        bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n")
    );
}
fn near(l: &Value) -> Value {
    l.as_array().unwrap().iter().map(|x| json!([x[0], round(x[1].as_f64().unwrap()), x[2]])).collect()
}

#[test]
fn menu() {
    all_same("menu", |c| {
        let l = SHELF.menu(s(&c["text"]), c["n"].as_u64().unwrap() as usize);
        let ours = json!([
            l.iter().map(|x| json!([x.id, round(x.near), null])).collect::<Vec<_>>(),
            shelf::meant(s(&c["text"]))
        ]);
        (ours, json!([near(&c["out"]), c["meant"]]))
    });
}
#[test]
fn seek() {
    all_same("seek", |c| {
        let needs: Vec<String> = serde_json::from_value(c["needs"].clone()).unwrap();
        // two that are equally near may come in another order
        let sorted = |mut l: Vec<Value>| {
            l.sort_by_key(|x| (-x[1].as_i64().unwrap(), x[0].to_string()));
            json!(l)
        };
        let l = SHELF.seek(&needs, s(&c["text"]), 12);
        let ours = l.iter().map(|(x, n)| json!([x.id, round(x.near), n])).collect();
        (sorted(ours), sorted(near(&c["out"]).as_array().unwrap().clone()))
    });
}
#[test]
fn unfit() {
    all_same("unfit", |c| {
        let one = |h: &Value| Taken {
            name: s(&h["name"]).into(),
            en: s(&h["en"]).into(),
            slug: s(&h["slug"]).into(),
            when: s(&h["when"]).into(),
        };
        let have: Vec<Taken> = c["have"].as_array().unwrap().iter().map(one).collect();
        (json!(SHELF.unfit(s(&c["id"]), s(&c["text"]), &have)), c["out"].clone())
    });
}
#[test]
fn looked_up() {
    let t = std::time::Instant::now();
    all_same("find", |c| {
        let (n, l) = SHELF.find(s(&c["text"]));
        (json!([n, l.iter().map(|x| &x["id"]).collect::<Vec<_>>()]), json!([c["n"], c["out"]]))
    });
    eprintln!("find {:?}", t.elapsed());
    all_same("guide", |c| (json!(SHELF.guide(s(&c["id"]))), c["out"].clone()));
    eprintln!("guide {:?}", t.elapsed());
    all_same("paid", |c| {
        let x = SHELF.get(s(&c["id"])).unwrap();
        let about = format!("{} {} {}", x.en, x.name, x.when).to_lowercase();
        (json!(shelf::paid_by(&SHELF.text(&x.id).unwrap_or_default(), &about)), json!(s(&c["out"])))
    });
    eprintln!("paid {:?}", t.elapsed());
    all_same("groups", |c| {
        (json!(shelf::group_of(SHELF.packs.iter().find(|p| p.key == s(&c[0])).unwrap())), c[1].clone())
    });
}
#[test]
fn checked() {
    all_same("made", |c| {
        let r = shelf::inspect(
            s(&c["text"]),
            s(&c["slug"]),
            shelf::known(s(&c["key"])),
            c["license"].as_str(),
            c["own"] == true,
        );
        let o = &c["out"];
        let theirs = if o["why"].is_string() {
            json!({ "why": o["why"] })
        } else {
            json!([o["name"], o["when"], o["text"], o["cut"], o["license"]])
        };
        (r.map_or_else(|why| json!({ "why": why }), |p| json!([p.name, p.when, p.text, p.cut, p.license])), theirs)
    });
    all_same("repos", |c| (json!(shelf::repo_of(s(&c[0]))), c[1].clone()));
    all_same("laws", |c| (json!(shelf::license_of(s(&c[0]))), c[1].clone()));
}
/// What he changed comes back after a restart, and the library itself is not written again.
#[test]
fn kept() {
    let mut a = Shelf::new(PathBuf::new(), Some(here("../../seed").into()), &Value::Null);
    let id = a.packs[1].skills[0].id.clone();
    let gone = a.packs[2].key.clone();
    a.set(&id, false).unwrap();
    a.drop_pack(&gone).unwrap();
    let saved = a.to_save();
    assert!(saved.to_string().len() < 2000);
    let b = Shelf::new(PathBuf::new(), Some(here("../../seed").into()), &saved);
    assert!(!b.get(&id).unwrap().on && b.packs.iter().all(|p| p.key != gone) && b.packs.len() == a.packs.len());
}

/// The program carries them inside: nothing beside its file is needed, and nothing is lost on the way.
#[test]
fn inside_the_program_they_are_the_same() {
    use batriq_core::pack::{Files, inside, pack};
    let all = pack(&inside(&here("../../seed"), "seed/").unwrap()).unwrap();
    let packed = Shelf::new(PathBuf::new(), Some(Files::Packed(all.leak(), "seed/")), &Value::Null);
    let ids = |s: &Shelf| s.all().map(|x| x.id.clone()).collect::<Vec<_>>();
    assert!(packed.packs.len() > 500 && ids(&packed) == ids(&SHELF));
    for p in packed.packs.iter().step_by(25) {
        let id = &p.skills[0].id;
        assert!(packed.text(id).is_some_and(|t| !t.is_empty()) && packed.text(id) == SHELF.text(id), "{id}");
    }
}
