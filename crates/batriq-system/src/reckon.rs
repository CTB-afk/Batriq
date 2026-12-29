//! A long table or a file full of numbers is worked out by a short program the member writes, not from memory: it is exact, and a hundred rows cost no more than ten.
//! The program runs where the team's pages are tried: a hidden browser with an empty profile, no internet, no way to this app and none to the computer's files.
//! It is handed the texts it may read, and gives back one text. Nothing it does stays anywhere.
use crate::browser::{BrowserError, Throwaway};
use batriq_core::text::{head, len, lines, trim};
use serde_json::{Map, Value, json};
use std::time::Duration;

pub const MOST: usize = 2_000_000;
pub async fn reckon(code: &str, inputs: &Map<String, Value>, limit: Duration) -> Result<String, String> {
    let work = Throwaway::open(None).await.map_err(|e| match e {
        BrowserError::Missing => "لا يوجد متصفح على الجهاز لتشغيل كود الحساب".to_string(),
        e => e.to_string(),
    })?;
    let run = async {
        let page = work.browser.page("about:blank", Duration::from_secs(6)).await?;
        let inputs = Value::Object(inputs.clone());
        let all = format!(
            "(async () => {{ \"use strict\"; const inputs = Object.freeze({inputs}); const out = await (async () => {{\n{code}\n}})(); return typeof out === \"string\" ? out : {{ type: typeof out }}; }})()"
        );
        page.eval(&all, json!({}), limit).await
    };
    let got = run.await;
    work.close().await;
    let v = got
        .map_err(|e| head(&lines(&e.to_string()).into_iter().take(2).collect::<Vec<_>>().join(" "), 300).to_string())?;
    match v.as_str() {
        None => Err("الكود لم يرجع نصاً (return)".into()),
        Some(s) if trim(s).is_empty() => Err("الكود رجع نصاً فارغاً".into()),
        Some(s) if len(s) > MOST => Err("الناتج أكبر من المسموح".into()),
        Some(s) => Ok(s.into()),
    }
}
