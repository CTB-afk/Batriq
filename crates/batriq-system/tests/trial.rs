//! The hidden browser sees in each page what the first version saw. The pages and its findings were recorded from it in December 2026.
use base64::Engine;
use batriq_system::trial::{Tried, Try, try_pages};
use batriq_system::{browser, reckon::reckon};
use serde_json::{Map, Value, json};
use std::path::Path;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

fn known() -> Value {
    serde_json::from_str(include_str!("trial.json")).unwrap()
}
fn faults(v: &Value) -> Vec<Value> {
    let mut l: Vec<Value> = v.as_array().into_iter().flatten().cloned().collect();
    l.sort_by_key(|f| (f["page"].to_string(), f["text"].to_string()));
    l
}
async fn one(root: &Path, site: Value) -> Result<(), String> {
    let dir = root.join(site["name"].as_str().unwrap());
    for (f, text) in site["files"].as_object().unwrap() {
        let (at, text) = (dir.join(f), text.as_str().unwrap());
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        let bytes = if f.ends_with(".png") {
            base64::engine::general_purpose::STANDARD.decode(text).unwrap()
        } else {
            text.into()
        };
        std::fs::write(at, bytes).unwrap();
    }
    let pages: Vec<String> = serde_json::from_value(site["pages"].clone()).unwrap();
    let coming = ["soon.png".to_string()];
    let t = Try {
        root: &dir,
        pages: &pages,
        coming: &coming,
        dev: None,
        stop: CancellationToken::new(),
        limit: Duration::from_secs(75),
        lab: false,
    };
    let Tried { trial, offline, shots, marks } = try_pages(t).await.map_err(|e| format!("{e:?}"))?;
    let marks: Map<String, Value> = marks
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, m)| (k.clone(), json!({ "width": m["width"].as_f64(), "n": m["items"].as_array().unwrap().len() })))
        .collect();
    let was = &site["out"];
    let wide = |v: &Value| -> Vec<(String, f64, u64)> {
        v.as_object()
            .into_iter()
            .flatten()
            .map(|(k, m)| (k.clone(), m["width"].as_f64().unwrap(), m["n"].as_u64().unwrap()))
            .collect()
    };
    assert!(shots.iter().all(|(_, b)| b.starts_with(&[0xff, 0xd8]) && b.len() > 500), "each picture is a picture");
    let now = json!({
        "faults": faults(&serde_json::to_value(&trial.faults).unwrap()), "doubts": faults(&serde_json::to_value(&trial.doubts).unwrap()),
        "pressed": trial.pressed, "pages": trial.pages, "unfinished": trial.unfinished, "offline": offline, "skipped": trial.skipped,
        "shots": shots.iter().map(|s| s.0).collect::<Vec<_>>(),
    });
    let skipped = !was["skipped"].is_null();
    let was_all = json!({
        "faults": faults(&was["faults"]), "doubts": faults(&was["doubts"]), "pressed": was["pressed"].as_u64().unwrap_or(0),
        "pages": was["pages"].as_u64().unwrap_or(0), "unfinished": was["unfinished"] == true, "offline": was["offline"] == true,
        "skipped": was["skipped"], "shots": was["shots"],
    });
    let same = now == was_all && (skipped || wide(&Value::Object(marks.clone())) == wide(&was["marks"]));
    if same {
        Ok(())
    } else {
        Err(format!("{}\n was {was_all}\n now {now}\n {marks:?} {}", site["name"], was["marks"]))
    }
}
#[tokio::test(flavor = "multi_thread")]
async fn sees_what_the_first_version_saw() {
    if browser::installed().is_empty() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("batriq-trial-{}", std::process::id()));
    let sites = known()["sites"].as_array().unwrap().clone();
    let wrong: Vec<String> = futures_util::future::join_all(sites.into_iter().map(|s| one(&dir, s)))
        .await
        .into_iter()
        .filter_map(Result::err)
        .collect();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}
#[tokio::test(flavor = "multi_thread")]
async fn works_out_a_file_away_from_everything() {
    if browser::installed().is_empty() {
        return;
    }
    for c in known()["sums"].as_array().unwrap() {
        let now = reckon(c["code"].as_str().unwrap(), c["inputs"].as_object().unwrap(), Duration::from_secs(20)).await;
        match (now, &c["out"]) {
            (Ok(t), was) => assert_eq!(&json!(t), was),
            (Err(e), was) => {
                assert_eq!(e.split("     at").next(), was["bad"].as_str().unwrap().split("     at").next())
            }
        }
    }
}
#[tokio::test(flavor = "multi_thread")]
async fn stops_at_once_when_told() {
    if browser::installed().is_empty() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("batriq-stop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.html"), "<p>x</p>").unwrap();
    let stop = CancellationToken::new();
    let (s, pages) = (stop.clone(), ["index.html".to_string()]);
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(700)).await;
        s.cancel();
    });
    let began = std::time::Instant::now();
    let r = try_pages(Try {
        root: &dir,
        pages: &pages,
        coming: &[],
        dev: None,
        stop,
        limit: Duration::from_secs(60),
        lab: false,
    })
    .await;
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(r, Err(batriq_system::trial::NotTried::Stopped)), "{r:?}");
    assert!(began.elapsed() < Duration::from_secs(9), "{:?}", began.elapsed());
}
