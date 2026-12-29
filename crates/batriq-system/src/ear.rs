//! Speaking instead of writing. Windows' own dictation does not know Arabic, so a small window of Edge listens with its free speech
//! service, as in the first version. The app asks for nothing on his behalf: Edge itself asks him about the microphone, once.
use crate::browser::{Answer, Browser, BrowserError, Installed, Page, SOON, open};
use base64::Engine as _;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;

/// An address that leads nowhere: the page is answered from here, inside the browser's own pipe. It is there so that Edge remembers his yes.
const HOME: &str = "http://batriq.localhost/ear";
const PAGE: &str = include_str!("page/ear.html");

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Heard {
    pub text: String,
    pub on: bool,
    pub over: bool,
    pub trouble: Option<Trouble>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// He, Edge or Windows does not allow the microphone.
    Closed,
    /// No microphone is connected.
    Missing,
    /// The service does not know this language, or is switched off in this browser.
    Service,
    Network,
    /// Nobody spoke for a minute.
    Quiet,
}
fn trouble(s: &str) -> Option<Trouble> {
    Some(match s {
        "not-allowed" => Trouble::Closed,
        "audio-capture" => Trouble::Missing,
        "service-not-allowed" | "language-not-supported" => Trouble::Service,
        "network" => Trouble::Network,
        "quiet" => Trouble::Quiet,
        _ => return None,
    })
}
/// The browser that can listen: only Edge has a speech service that knows Arabic and needs no key.
pub fn listener() -> Option<Installed> {
    crate::browser::installed().into_iter().find(|b| b.id == "edge")
}
pub struct Ear {
    browser: Browser,
    page: Page,
}
impl Ear {
    /// `folder`: a place of its own, so that nothing of his browser is opened or read.
    pub async fn open(edge: &Path, folder: &Path, lang: &str) -> Answer<Ear> {
        // Edge may start itself again, or hand over to one that is still closing: then the one we speak to is gone at once.
        // It is told not to, and opened once more when it still happens. Nothing was heard yet, so nothing is lost.
        let mut last = Ear::window(edge, folder, lang).await;
        for wait in [600, 2000] {
            match last {
                Err(BrowserError::Gone) => tracing::warn!("the microphone's window closed as it opened, once more"),
                _ => return last,
            }
            tokio::time::sleep(Duration::from_millis(wait)).await;
            last = Ear::window(edge, folder, lang).await;
        }
        last
    }
    async fn window(edge: &Path, folder: &Path, lang: &str) -> Answer<Ear> {
        let args = [
            "--remote-debugging-pipe".to_string(),
            "--edge-skip-compat-layer-relaunch".into(),
            "--disable-background-mode".into(),
            "--no-first-run".into(),
            "--no-default-browser-check".into(),
            "--disable-sync".into(),
            "--window-size=440,300".into(),
            format!("--user-data-dir={}", folder.display()),
            "--app=about:blank".into(),
        ];
        Ear::over(open(edge, &args, false)?, lang, None).await
    }
    /// `before`: something the page is given first. Only tests use it.
    async fn over(browser: Browser, lang: &str, before: Option<&str>) -> Answer<Ear> {
        let events = browser.events();
        match Ear::begin(&browser, events, lang, before).await {
            Ok(page) => Ok(Ear { browser, page }),
            Err(e) => {
                browser.close(Duration::from_secs(1)).await;
                Err(e)
            }
        }
    }
    async fn begin(
        browser: &Browser,
        mut events: UnboundedReceiver<std::sync::Arc<Value>>,
        lang: &str,
        before: Option<&str>,
    ) -> Answer<Page> {
        let mut target = String::new();
        for _ in 0..50 {
            let all = browser.send("Target.getTargets", json!({})).await?;
            let page = all["targetInfos"].as_array().into_iter().flatten().find(|t| t["type"] == "page");
            if let Some(id) = page.and_then(|t| t["targetId"].as_str()) {
                target = id.into();
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let s = browser.send("Target.attachToTarget", json!({ "targetId": target, "flatten": true })).await?;
        let page = Page { browser: browser.clone(), target, session: s["sessionId"].as_str().unwrap_or("").into() };
        page.send("Fetch.enable", json!({ "patterns": [{ "urlPattern": "http://batriq.localhost/*" }] })).await?;
        if let Some(js) = before {
            page.send("Page.enable", json!({})).await?;
            page.send("Page.addScriptToEvaluateOnNewDocument", json!({ "source": js })).await?;
        }
        // the page is asked for, and answered here
        let answers = page.clone();
        tokio::spawn(async move {
            while let Some(e) = events.recv().await {
                if e["method"] != "Fetch.requestPaused" {
                    continue;
                }
                let p = &e["params"];
                let ours = p["request"]["url"].as_str().is_some_and(|u| u.split('#').next() == Some(HOME));
                let (code, body) = if ours { (200, PAGE) } else { (404, "") };
                let body = base64::engine::general_purpose::STANDARD.encode(body);
                let head = json!([{ "name": "content-type", "value": "text/html; charset=utf-8" }, { "name": "content-security-policy", "value": "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'" }]);
                let _ = answers.send("Fetch.fulfillRequest", json!({ "requestId": p["requestId"], "responseCode": code, "responseHeaders": head, "body": body })).await;
            }
        });
        let went = page.send("Page.navigate", json!({ "url": format!("{HOME}#{lang}") })).await?;
        if let Some(e) = went["errorText"].as_str() {
            return Err(BrowserError::Said(e.into()));
        }
        Ok(page)
    }
    /// What was heard until now.
    pub async fn hear(&self) -> Heard {
        if self.browser.gone() {
            return Heard { over: true, ..Heard::default() };
        }
        let js =
            "window.batriqEar ? { state: batriqEar.state, text: batriqEar.text, trouble: batriqEar.trouble } : null";
        match self.page.eval(js, json!({}), SOON).await {
            Ok(v) => Heard {
                text: v["text"].as_str().unwrap_or("").chars().take(60_000).collect(),
                on: v["state"] == "on",
                over: v["state"] == "over",
                trouble: trouble(v["trouble"].as_str().unwrap_or("")),
            },
            // closed by him
            Err(BrowserError::Gone | BrowserError::Said(_)) => Heard { over: true, ..Heard::default() },
            Err(_) => Heard::default(),
        }
    }
    /// The last words still arrive after this.
    pub async fn stop(&self) {
        let _ = self.page.eval("window.batriqEar?.stop()", json!({}), SOON).await;
    }
    pub async fn close(self) {
        self.browser.close(Duration::from_secs(2)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A service that only pretends: no microphone is ever opened by a test.
    const PRETEND: &str = r"
        window.SpeechRecognition = window.webkitSpeechRecognition = class {
            start() {
                const say = (words, isFinal) => { const x = [{ transcript: words }]; x.isFinal = isFinal; return x; };
                window.heardIn = this.lang;
                if (window.failing) return setTimeout(() => { this.onerror({ error: window.failing }); this.onend(); }, 20);
                setTimeout(() => this.onstart?.(), 20);
                const part = (window.part = (window.part ?? 0) + 1);
                if (part === 1) {
                    setTimeout(() => this.onresult({ results: [say('أبغى صفحة', true), say('لمطعم', false)] }), 60);
                    setTimeout(() => this.onend(), 120);
                } else if (part === 2) setTimeout(() => this.onresult({ results: [say('فيها قائمة', false)] }), 60);
            }
            stop() { setTimeout(() => { this.onresult({ results: [say2('فيها قائمة الأكل')] }); this.onend(); }, 40); }
        };
        const say2 = (words) => { const x = [{ transcript: words }]; x.isFinal = true; return x; };";

    async fn pretend(more: &str) -> (Ear, crate::run::Scratch) {
        let edge = listener().expect("Edge is on this computer");
        let folder = crate::run::Scratch::new("ear").expect("a folder");
        let args = [
            "--headless=new",
            "--remote-debugging-pipe",
            "--no-first-run",
            "--proxy-server=http://127.0.0.1:9",
            "--deny-permission-prompts",
            "--use-fake-device-for-media-stream",
            "about:blank",
        ];
        let mut args = args.map(String::from).to_vec();
        args.push(format!("--user-data-dir={}", folder.path().display()));
        let b = open(&edge.path, &args, true).expect("opened");
        (Ear::over(b, "ar-SA", Some(&format!("{PRETEND}{more}"))).await.expect("a page"), folder)
    }
    async fn until(ear: &Ear, ok: impl Fn(&Heard) -> bool) -> Heard {
        for _ in 0..100 {
            let h = ear.hear().await;
            if ok(&h) {
                return h;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("not in time: {:?}", ear.hear().await);
    }
    #[tokio::test(flavor = "multi_thread")]
    async fn words_come_as_they_are_said_and_a_silence_loses_none() {
        let (ear, _folder) = pretend("").await;
        let h = until(&ear, |h| h.text.contains("قائمة")).await;
        assert_eq!((h.text.as_str(), h.on, h.over), ("أبغى صفحة لمطعم فيها قائمة", true, false));
        assert_eq!(ear.page.eval("window.heardIn", json!({}), SOON).await, Ok(json!("ar-SA")));
        ear.stop().await;
        let h = until(&ear, |h| h.over).await;
        assert_eq!((h.text.as_str(), h.trouble), ("أبغى صفحة لمطعم فيها قائمة الأكل", None));
        ear.close().await;
    }
    #[tokio::test(flavor = "multi_thread")]
    async fn a_closed_microphone_is_told() {
        let (ear, _folder) = pretend("window.failing = 'not-allowed';").await;
        assert_eq!(until(&ear, |h| h.over).await.trouble, Some(Trouble::Closed));
        assert_eq!(
            ear.page.eval("window.heardIn", json!({}), SOON).await,
            Ok(json!("ar-SA")),
            "the pretended service was asked, not a real one"
        );
        ear.close().await;
    }
}
