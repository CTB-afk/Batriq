//! The connectors that go by his own key, on made-up answers.
use batriq_system::keyed::{figma_colours, figma_picture, known, read};
use serde_json::{Value, json};
use std::time::Duration;

async fn made() -> (tokio::process::Child, String) {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut c = tokio::process::Command::new("node");
    c.arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/keyed-services.mjs"))
        .args([&port.to_string(), "made-up-1"]);
    let run = c.kill_on_drop(true).stdout(std::process::Stdio::null()).spawn().unwrap();
    for _ in 0..80 {
        if tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
    (run, format!("http://127.0.0.1:{port}"))
}
const LINK: &str = "https://www.figma.com/design/AbCdEf123456/Shop?node-id=1-2";
#[tokio::test]
async fn a_design_is_read_by_his_own_key() {
    let (_run, at) = made().await;
    assert!(known("figma", &at, "made-up-1").await.is_ok(), "a key for the files only is enough");
    assert!(known("figma", &at, "wrong").await.unwrap_err().contains("ما قبلت المفتاح"));
    let ask = |t: &'static str, a: Value| {
        let at = at.clone();
        async move { read("figma", &at, "made-up-1", t, &a).await }
    };
    let f: Value = serde_json::from_str(&ask("file", json!({ "file": LINK })).await.unwrap()).unwrap();
    assert_eq!(
        f["pages"][0]["frames"][0],
        json!({ "node": "1:2", "name": "Home", "type": "FRAME", "size": "390×844" })
    );
    let f: Value = serde_json::from_str(&ask("frame", json!({ "file": LINK })).await.unwrap()).unwrap();
    assert_eq!(
        (f["layout"].as_str(), f["inside"].as_array().unwrap().len()),
        (Some("vertical"), 2),
        "what is hidden is left out"
    );
    assert_eq!((&f["inside"][0]["text"], &f["inside"][0]["font"]), (&json!("تمور النخلة"), &json!("Tahoma 700 28/36")));
    let f: Value = serde_json::from_str(&ask("styles", json!({ "file": LINK })).await.unwrap()).unwrap();
    assert_eq!(f["colours"], json!({ "Brown": "#6b4a2b", "Brand/Main": "#5a3d8a" }));
    assert!(ask("frame", json!({ "file": "AbCdEf123456", "node": "9:9" })).await.is_err());
    assert!(
        ask("file", json!({ "file": "https://example.com/file/AbCdEf123456" })).await.unwrap_err().contains("رابط")
    );
    let l = figma_colours(&at, "made-up-1", LINK).await.unwrap();
    assert!(l.contains(&("brand-main".into(), "#5a3d8a".into())));
    assert!(
        figma_picture(&at, "made-up-1", LINK).await.unwrap().starts_with(b"\x89PNG"),
        "and the key did not go with it"
    );
}
#[tokio::test]
async fn gitlab_is_read_without_its_program() {
    let (_run, at) = made().await;
    assert!(known("gitlab", &at, "made-up-1").await.is_ok() && known("gitlab", &at, "no").await.is_err());
    let r = read("gitlab", &at, "made-up-1", "issues", &json!({ "repo": "shop/site" })).await.unwrap();
    assert!(r.contains("السعر غلط"));
    assert!(read("gitlab", &at, "made-up-1", "issues", &json!({})).await.unwrap_err().contains("owner/name"));
}
