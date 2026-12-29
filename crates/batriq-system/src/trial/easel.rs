//! The same hidden browser, kept for a while: a page of the project is looked at again and again while its owner works on how it looks.
//! It is as shut in as a trial is: no internet, nothing outside of the project, and no command that he did not allow.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

const PARTS: &str = include_str!("../page/parts.js");
const PIECE: &str = include_str!("../page/piece.js");
/// A page longer than this is shown down to here.
pub const LONGEST: f64 = 9000.0;
/// The most points a picture has from top to bottom: more is not drawn by every screen card.
const POINTS: f64 = 8000.0;

/// One thing on the page, where it is and what is known of it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Part {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub tag: String,
    pub text: String,
    /// The way to it from the top of the page.
    pub path: String,
    pub press: bool,
    pub said: bool,
    pub image: bool,
    pub ink: String,
    pub back: String,
    pub size: f64,
    /// How its words stand out from what is behind them. None when that is not one colour.
    pub ratio: Option<f64>,
}
impl Part {
    pub fn holds(&self, x: f64, y: f64) -> bool {
        x >= self.x && y >= self.y && x <= self.x + self.w && y <= self.y + self.h
    }
}
/// `kind`: faint, tiny, small, silent, broken, nameless or wide. `at` is the part's number.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fault {
    pub kind: String,
    pub at: usize,
    pub value: Value,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    /// desktop | phone | tablet
    pub on: String,
    /// By the page's own measure.
    pub width: f64,
    pub height: f64,
    /// The page goes on under the picture.
    pub cut: bool,
    pub title: String,
    pub rtl: bool,
    pub items: Vec<Part>,
    pub faults: Vec<Fault>,
    pub colors: Vec<(String, u32)>,
    pub fonts: Vec<(String, u32)>,
    /// Things of one shape that are there more than once, by their numbers.
    pub same: Vec<Vec<usize>>,
    pub wide: f64,
    pub blank: bool,
    pub crash: String,
    /// It asked for the internet and did not get it.
    pub offline: bool,
    /// What went wrong in its code or its files.
    pub said: Vec<String>,
    #[serde(skip)]
    pub picture: Vec<u8>,
}
pub struct Easel {
    b: Throwaway,
    place: Arc<Place>,
    site: Option<Site>,
}
fn screen(on: &str) -> Screen {
    match on {
        "phone" => Screen::Phone,
        "tablet" => Screen::Tablet,
        _ => Screen::Desktop,
    }
}
impl Easel {
    /// `dev`: the mark of the command he allowed, for a project that needs one.
    pub async fn open(root: &Path, dev: Option<&str>, stop: &CancellationToken) -> Result<Easel, String> {
        if installed().is_empty() {
            return Err(BrowserError::Missing.to_string());
        }
        let root = std::path::absolute(root).map_err(|e| e.to_string())?;
        let site = match dev {
            None => None,
            Some(mark) => Some(start_dev(&root, mark, stop, Duration::from_secs(40)).await.map_err(|e| match e {
                NoDev::Stopped => String::new(),
                NoDev::Changed => "تغيّرت ملفات التشغيل بعد السماح.".into(),
                NoDev::Fell(said) => {
                    let said = short(&said.replace(&*root.to_string_lossy(), ""), 300);
                    if said.is_empty() {
                        "لم يشتغل المشروع.".into()
                    } else {
                        format!("المشروع لا يشتغل: {said}")
                    }
                }
            })?),
        };
        let b = match Throwaway::open(site.as_ref().map(|s| s.port)).await {
            Ok(b) => b,
            Err(e) => {
                if let Some(s) = site {
                    s.stop().await;
                }
                return Err(e.to_string());
            }
        };
        let ready = async {
            b.browser.send("Browser.setDownloadBehavior", json!({ "behavior": "deny", "eventsEnabled": true })).await?;
            b.browser.send("Target.setDiscoverTargets", json!({ "discover": true })).await
        };
        if let Err(e) = ready.await {
            tracing::warn!("the hidden browser did not take its settings: {e}");
        }
        let home = Url::from_directory_path(&root).map_or(String::new(), |u| u.to_string());
        let place = Arc::new(Place { root, home, site: site.as_ref().map(|s| (s.port, s.origin.clone())) });
        Ok(Easel { b, place, site })
    }
    pub fn gone(&self) -> bool {
        self.b.browser.gone()
    }
    pub async fn close(self) {
        tokio::join!(self.b.close(), async {
            if let Some(s) = self.site {
                s.stop().await;
            }
        });
    }
    /// A page of its own for one errand, shut when that is done.
    async fn on<T>(&self, name: &str, on: Screen, f: impl AsyncFnOnce(&mut Hand, &Watch) -> Answer<T>) -> Answer<T> {
        let mut events = self.b.browser.events();
        let page = self.b.browser.page("about:blank", ms(6000)).await?;
        let loaded = Arc::new(Notify::new());
        let w = Arc::new(Watch {
            place: self.place.clone(),
            seen: Arc::default(),
            page: page.clone(),
            name: name.into(),
            on,
            loaded: loaded.clone(),
            coming: Arc::default(),
        });
        let ear = {
            let w = w.clone();
            tokio::spawn(async move {
                while let Some(m) = events.recv().await {
                    w.hear(&m);
                }
            })
        };
        let first = self.place.address(name);
        let mut h = Hand { page: page.clone(), world: Value::Null, loaded, first, site: self.site.is_some() };
        let done = match dress(&page, on).await {
            Ok(()) => f(&mut h, &w).await,
            Err(e) => Err(e),
        };
        ear.abort();
        page.close().await;
        done
    }
    /// The page as it is now on one screen: its picture, and what is on it.
    pub async fn look(&self, page: &str, on: &str) -> Answer<View> {
        let s = screen(on);
        self.on(page, s, async |h, w| {
            h.open().await?;
            h.run(SCROLL, ms(12_000)).await?;
            let v = h.run(&PARTS.replace("SIZE", s.id()), ms(8000)).await?;
            let tall = v["tall"].as_f64().unwrap_or(1.0);
            let mut v: View = serde_json::from_value(v).map_err(|e| BrowserError::Said(e.to_string()))?;
            let (width, height) = s.size();
            (v.on, v.width, v.height) = (s.id().into(), width as f64, tall.max(height as f64).min(LONGEST));
            v.cut = tall > LONGEST;
            let dense = if s == Screen::Phone { 2.0 } else { 1.0 };
            let scale = (POINTS / (v.height * dense)).min(1.0);
            let clip = json!({ "x": 0, "y": 0, "width": v.width, "height": v.height, "scale": scale });
            let ask = json!({ "format": "jpeg", "quality": 88, "captureBeyondViewport": v.height > height as f64, "clip": clip });
            let r = h.page.send_for("Page.captureScreenshot", ask, ms(20_000)).await?;
            v.picture = B64.decode(r["data"].as_str().unwrap_or("")).unwrap_or_default();
            let seen = w.seen();
            v.offline = !seen.outside.is_empty();
            v.said = seen.faults.iter().chain(&seen.doubts).map(|f| f.text.clone()).take(8).collect();
            drop(seen);
            Ok(v)
        })
        .await
    }
    /// One thing of the page as it is written, with its own look beside it, so that it stands alone elsewhere. None when it is not there any more.
    pub async fn piece(&self, page: &str, on: &str, path: &str) -> Answer<Option<(String, String)>> {
        self.on(page, screen(on), async |h, _| {
            h.open().await?;
            let v = h.run(&format!("{PIECE}({})", json!(path)), ms(8000)).await?;
            Ok(v["html"].as_str().map(|t| (v["name"].as_str().unwrap_or("").to_string(), t.to_string())))
        })
        .await
    }
    /// A picture of what this app wrote itself: notes over a page, or a first plan. Its own scripts are not run.
    pub async fn draw(&self, html: &str, width: u32, height: u32) -> Answer<Vec<u8>> {
        self.on("about:blank", Screen::Desktop, async |h, _| {
            let p = &h.page;
            p.send("Emulation.setScriptExecutionDisabled", json!({ "value": true })).await?;
            p.send(
                "Emulation.setDeviceMetricsOverride",
                json!({ "width": width, "height": height, "deviceScaleFactor": 1, "mobile": false }),
            )
            .await?;
            let t = p.send("Page.getFrameTree", json!({})).await?;
            let id = &t["frameTree"]["frame"]["id"];
            p.send_for("Page.setDocumentContent", json!({ "frameId": id, "html": html }), ms(15_000)).await?;
            wait(150).await;
            let r = p.send_for("Page.captureScreenshot", json!({ "format": "png" }), ms(20_000)).await?;
            Ok(B64.decode(r["data"].as_str().unwrap_or("")).unwrap_or_default())
        })
        .await
    }
}
