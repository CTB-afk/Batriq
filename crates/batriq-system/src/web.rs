//! The app opens every source a member names, itself, before anyone relies on it.
//! Only public https pages: an address that leads to this computer or its network is refused, also when its name only turns into one.
use batriq_core::links::{clean_url, is_public};
use batriq_core::model::{Cite, Fact};
use batriq_core::re;
use batriq_core::sources::{self, Page, Seen, has_quote, judge_page, repository};
use batriq_core::text::{Find, len};
use futures_util::StreamExt;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{ACCEPT, ACCEPT_LANGUAGE, CONTENT_TYPE, LOCATION, USER_AGENT};
use reqwest::{Client, redirect::Policy};
use serde_json::Value;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::sync::Mutex;
use url::Url;

const WAIT: Duration = Duration::from_secs(9);
const MOST: usize = 12_000_000;

struct Public;
impl Resolve for Public {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let all: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.collect();
            // one address that is not public is enough to refuse the name
            if all.is_empty() || all.iter().any(|a| !is_public(a.ip())) {
                return Err(Box::<dyn std::error::Error + Send + Sync>::from(Private));
            }
            Ok(Box::new(all.into_iter()) as Addrs)
        })
    }
}
#[derive(Debug, thiserror::Error)]
#[error("private address")]
struct Private;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failed {
    /// There is no such place, or it is not a public one.
    Nowhere,
    Closed,
}
struct Got {
    page: Page,
    to: Option<String>,
}
#[derive(Clone)]
pub struct Web {
    client: Client,
    /// Crossref answers one question at a time, and refuses who asks several together.
    turn: std::sync::Arc<Mutex<()>>,
}
impl Web {
    pub fn new() -> reqwest::Result<Web> {
        let client = Client::builder()
            .dns_resolver(std::sync::Arc::new(Public))
            .redirect(Policy::none())
            .https_only(true)
            .no_proxy()
            .timeout(WAIT)
            .build()?;
        Ok(Web { client, turn: Default::default() })
    }
    async fn once(&self, url: &str) -> Result<Got, Failed> {
        let ask = self
            .client
            .get(url)
            .header(USER_AGENT, "Mozilla/5.0 (compatible; source-check)")
            .header(ACCEPT, "text/html,text/plain,application/json,*/*;q=0.5")
            .header(ACCEPT_LANGUAGE, "ar,en;q=0.8");
        let r = ask.send().await.map_err(|e| {
            let mut why: Option<&dyn std::error::Error> = Some(&e);
            while let Some(x) = why {
                let said = x.to_string();
                if x.is::<Private>()
                    || said.contains("private address")
                    || said.contains("os error 11001")
                    || said.contains("os error 11004")
                {
                    return Failed::Nowhere;
                }
                why = x.source();
            }
            Failed::Closed
        })?;
        let head = |k| r.headers().get(k).and_then(|v| v.to_str().ok()).map(str::to_string);
        let (status, kind, to) = (r.status().as_u16(), head(CONTENT_TYPE).unwrap_or_default(), head(LOCATION));
        let mut page = Page { status, kind, text: None, whole: true };
        if (300..400).contains(&status) {
            return Ok(Got { page, to });
        }
        let (mut body, mut parts) = (Vec::new(), r.bytes_stream());
        while let Some(part) = parts.next().await {
            match part {
                Ok(p) => body.extend_from_slice(&p),
                // it opened, and what it holds could not be unpacked
                Err(e) if e.is_decode() => return Ok(Got { page, to: None }),
                Err(_) => return Err(Failed::Closed),
            }
            if body.len() > MOST {
                page.whole = false;
                break;
            }
        }
        page.text = Some(String::from_utf8_lossy(&body).into_owned());
        Ok(Got { page, to: None })
    }
    /// Follows a few turns of the road, and looks at each address again.
    async fn open(&self, url: &str, turns: usize) -> Result<Page, Failed> {
        let mut at = clean_url(url).ok_or(Failed::Nowhere)?;
        for i in 0.. {
            let got = self.once(&at).await?;
            let Some(to) = got.to.filter(|_| i + 1 < turns) else { return Ok(got.page) };
            let next = Url::parse(&at).and_then(|u| u.join(&to)).map_err(|_| Failed::Closed)?;
            at = clean_url(next.as_str()).ok_or(Failed::Nowhere)?;
        }
        Err(Failed::Closed)
    }
    /// The text of a page, whole, or None.
    pub async fn text(&self, url: &str) -> Option<String> {
        self.open(url, 5).await.ok().filter(|p| p.status == 200 && p.whole).and_then(|p| p.text)
    }
    /// A public file of a repository on GitHub, or (`json`) one of its records. Nothing is sent but the address.
    pub async fn github(&self, url: &str, json: bool) -> Result<String, String> {
        const LOST: &str = "ما قدرنا نوصل GitHub. تأكد من النت.";
        let kind = if json { "application/vnd.github+json" } else { "text/plain" };
        let mut at = url.to_string();
        for _ in 0..4 {
            let ask = self
                .client
                .get(&at)
                .timeout(Duration::from_secs(25))
                .header(USER_AGENT, "source-check")
                .header(ACCEPT, kind);
            let r = ask.send().await.map_err(|e| {
                if e.is_timeout() { "GitHub تأخر في الرد. جرّب مرة ثانية." } else { LOST }
            })?;
            let status = r.status().as_u16();
            let to = r.headers().get(LOCATION).and_then(|v| v.to_str().ok()).map(str::to_string);
            match (status, to) {
                // a repository that was given another name
                (300..400, Some(to)) if json && to.starts_with("https://api.github.com/") => at = to,
                (404, _) => return Err("ما لقينا هذا المستودع. تأكد من الرابط.".into()),
                (403 | 429, _) => return Err("GitHub يطلب ننتظر شوي. جرّب بعد ساعة.".into()),
                (200, _) => return r.text().await.map_err(|_| LOST.into()),
                _ => return Err(format!("GitHub ما رد ({status}).")),
            }
        }
        Err(LOST.into())
    }
    /// How far the page could be checked, and its title.
    pub async fn source(&self, url: &str, quote: &str) -> (Seen, String) {
        match self.open(url, 5).await {
            Ok(p) => judge_page(&p, quote),
            Err(Failed::Nowhere) => (Seen::Dead, String::new()),
            Err(Failed::Closed) => (Seen::Closed, String::new()),
        }
    }
    /// A published guide: only text, in its known form, and without anything to run.
    async fn guide(&self, raw: &str, quote: &str) -> Seen {
        let Ok(p) = self.open(raw, 1).await else { return Seen::Dead };
        let Some(t) = p.text.filter(|_| p.status == 200 && p.whole) else { return Seen::Dead };
        let form = re!(r"^---\r?\n[\s\S]{1,3000}?\r?\n---\r?\n").is(&t)
            && re!(r"^name:\s*\S", "m").is(&t)
            && re!(r"^description:\s*\S", "m").is(&t);
        if len(&t) > 64_000 || !form || batriq_core::runnable::runs_something(&t) {
            return Seen::Dead;
        }
        if has_quote(&t, quote) { Seen::Read } else { Seen::Open }
    }
    /// One thing a member says he read. Fills in what was found.
    pub async fn finding(&self, f: &mut Fact) {
        let seen = match repository(&f.url) {
            None => {
                let (seen, title) = self.source(&f.url, &f.quote).await;
                if !title.is_empty() {
                    f.title = title;
                }
                seen
            }
            Some(Err(())) => Seen::Dead,
            Some(Ok(r)) => {
                let (seen, title) = self.source(&r.home, "").await;
                let name = r.home.trim_start_matches("https://github.com/").to_lowercase();
                if matches!(seen, Seen::Read | Seen::Open) && title.to_lowercase().contains(&name) {
                    match self.guide(&r.raw, &f.quote).await {
                        Seen::Read => {
                            f.more.insert("repository".into(), r.home.into());
                            Seen::Read
                        }
                        _ => Seen::Dead,
                    }
                } else {
                    Seen::Dead
                }
            }
        };
        f.state = seen.id().into();
    }
    /// One public record, as data.
    async fn record(&self, url: &str) -> (u16, Value) {
        match self.open(url, 4).await {
            Ok(p) => (p.status, p.text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()),
            Err(_) => (0, Value::Null),
        }
    }
    async fn doi(&self, c: &mut Cite) {
        let part = |s: &str| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>().replace('+', "%20");
        for i in 0..3u32 {
            tokio::time::sleep(Duration::from_millis(u64::from(1200 * i))).await;
            let (status, j) = {
                let _mine = self.turn.lock().await;
                self.record(&format!("https://api.crossref.org/works/{}", part(&c.id))).await
            };
            if sources::from_crossref(c, &j) {
                return;
            }
            if (400..500).contains(&status) && status != 429 {
                break;
            }
        }
        let id = c.id.split('/').map(part).collect::<Vec<_>>().join("/");
        let (status, j) = self.record(&format!("https://doi.org/api/handles/{id}")).await;
        sources::from_handles(c, status, &j);
    }
    /// Each reference in the text with what its register says. What is known from before is not looked up twice.
    /// Only the number of the reference leaves the computer, nothing of the project.
    pub async fn cites(&self, text: &str, known: &[Cite]) -> Vec<Cite> {
        let one = |mut c: Cite| async move {
            if !c.state.is_empty() {
                return c;
            }
            if c.kind == "DOI" {
                self.doi(&mut c).await;
            } else if sources::good_isbn(&c.id) {
                let (_, j) = self.record(&format!("https://openlibrary.org/isbn/{}.json", c.id)).await;
                sources::from_library(&mut c, &j);
            } else {
                c.state = "none".into();
            }
            c
        };
        futures_util::stream::iter(sources::cites_in(text, known)).map(one).buffered(3).collect().await
    }
}
