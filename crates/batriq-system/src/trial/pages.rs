//! The rest of the site: the pages its own links and buttons lead to, each opened once on a phone as somebody new, within a set time.
//! No member is asked anything. What was not opened is named, so that nobody takes it for good.
use super::lab::item;
use super::*;
use batriq_core::model::GateItem;
use tokio::task::JoinHandle;

/// The names of what is told about the site, among the items of the lab.
pub const PAGES: &str = "pages";
pub const LEFT: &str = "left";
/// How what a page writes about its errors is told.
pub(super) const CONSOLE: &str = "كتبت الصفحة خطأً في سجل المتصفح";
/// Said in place of what the server answered: the page sent the browser out of the project.
pub(super) const AWAY: i64 = 0;
const LINKS: &str = include_str!("links.js");
/// How many pages are opened beyond those that were given, how long all of that may take, and how long one of them may.
const MOST_VISITS: usize = 10;
const TOUR: Duration = Duration::from_secs(40);
const VISIT: Duration = Duration::from_secs(14);
/// How often a page is asked whether it stands still. One that stays empty is not waited for as long as the first is.
const POLLS: u32 = 12;

/// A page of its own for one errand, and an ear for everything the browser says about it.
pub(super) struct Visit {
    pub hand: Hand,
    pub watch: Arc<Watch>,
    pub ear: JoinHandle<()>,
}
impl Visit {
    pub async fn shut(self) {
        self.ear.abort();
        self.hand.page.close().await;
    }
}
/// What was found of the site, and what came of it.
#[derive(Default)]
pub(super) struct Map {
    /// Addresses in the order they were met: the name of the page, where it is, and the page that led there.
    met: Vec<(String, String, String)>,
    /// Pages that were really seen.
    opened: Vec<String>,
    /// Asked for already, whatever came of it.
    asked: BTreeSet<String>,
    /// Asked for, and no page of the site, or none that can be opened.
    dropped: BTreeSet<String>,
    /// Opened here, not among those that were given.
    toured: BTreeSet<String>,
    /// Codes that the pages themselves offer.
    pub codes: Vec<String>,
    /// Pages where something can be put in a cart.
    pub shelves: Vec<String>,
    pub shop: Option<GateItem>,
}
impl Map {
    fn meet(&mut self, name: String, url: String, from: &str) {
        if !self.dropped.contains(&name) && !self.met.iter().any(|m| m.0 == name) {
            self.met.push((name, url, from.into()));
        }
    }
    pub fn saw(&mut self, name: String) {
        self.asked.insert(name.clone());
        if !self.opened.contains(&name) {
            self.opened.push(name);
        }
    }
    pub fn seen(&self) -> u32 {
        self.opened.len() as u32
    }
    /// It is no page of its own after all, or what is wrong with it was told.
    fn forget(&mut self, name: &str) {
        self.dropped.insert(name.into());
        self.met.retain(|m| m.0 != name);
    }
    /// The next one: of a kind that was not seen yet when there is one, since fifty products are one page.
    fn next(&self) -> Option<(String, String, String)> {
        let left = || self.met.iter().filter(|m| !self.asked.contains(&m.0) && !leaves(&m.0));
        let known = |m: &&(String, String, String)| !self.asked.iter().any(|a| kind(a) == kind(&m.0));
        left().find(known).or_else(|| left().next()).cloned()
    }
    fn left(&self) -> Vec<String> {
        self.met.iter().map(|m| &m.0).filter(|n| !self.opened.contains(n)).cloned().collect()
    }
}
/// It ends something, so it is not pressed on by the way.
fn leaves(name: &str) -> bool {
    re!(r"log-?_?out|sign-?_?out|delete|remove|unsubscribe", "i").is(name)
}
/// Pages that differ in one number or one name under the same place are of one kind.
fn kind(name: &str) -> String {
    let plain = re!(r"\d+").swap(name, "#");
    match plain.trim_matches('/').rsplit_once('/') {
        Some((place, _)) if !place.is_empty() && place != "#" => format!("{place}/*"),
        _ => plain,
    }
}
/// Letters that are not Latin stand as numbers in an address, and nobody reads those.
fn decoded(path: &str) -> String {
    let (b, mut out, mut i) = (path.as_bytes(), vec![], 0);
    while i < b.len() {
        let two = path.get(i + 1..i + 3).filter(|_| b[i] == b'%').and_then(|x| u8::from_str_radix(x, 16).ok());
        out.push(two.unwrap_or(b[i]));
        i += if two.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}
impl Place {
    /// What a page of the project is called, whatever is asked of it behind «?». None for what is elsewhere or is no page.
    pub(super) fn name(&self, url: &str) -> Option<String> {
        let u = Url::parse(url).ok()?;
        let route = u.fragment().filter(|f| f.starts_with('/') || f.starts_with("!/")).filter(|f| f.len() > 1);
        let route = route.map_or(String::new(), |f| format!("#{}", f.split('?').next().unwrap_or(f)));
        let name = match &self.site {
            None => self.local(url).filter(|r| re!(r"\.html?$", "i").is(r))?,
            Some((_, at)) => {
                if u.origin().ascii_serialization() != *at {
                    return None;
                }
                let path = decoded(u.path());
                let path = re!(r"(^|\/)index\.html?$", "i").swap(&path, "/");
                let path = if path.len() > 1 { path.trim_end_matches('/').to_string() } else { path };
                if re!(r"\.(pdf|zip|png|jpe?g|webp|gif|svg|ico|mp[34]|webm|xml|txt|md|json|csv|ics|docx?|xlsx?|pptx?|exe|apk|m?js|css|webmanifest)$|^\/api(\/|$)", "i").is(&path) {
                    return None;
                }
                path
            }
        };
        Some(name + &route)
    }
}
impl Hand {
    /// The tools beside the page are put there again: it may have gone to another page by itself.
    pub(super) async fn again(&mut self, what: &str, limit: Duration) -> Answer {
        let mut left = 3;
        loop {
            let r = match self.enter().await {
                Ok(_) => self.run(what, limit).await,
                Err(e) => Err(e),
            };
            match r {
                // between two pages there is nothing to ask for a moment
                Err(BrowserError::Said(_)) if left > 0 => left -= 1,
                r => return r,
            }
            wait(300).await;
        }
    }
}
impl Work<'_> {
    pub(super) async fn visit(&self, name: &str, on: Screen, first: String, of: Option<&str>) -> Answer<Visit> {
        let mut events = self.browser.events();
        let page = match of {
            Some(of) => self.browser.page_in(of, ms(6000)).await?,
            None => self.browser.page("about:blank", ms(6000)).await?,
        };
        let loaded = Arc::new(Notify::new());
        let watch = Arc::new(Watch {
            place: self.place.clone(),
            seen: self.seen.clone(),
            page: page.clone(),
            name: name.into(),
            on,
            loaded: loaded.clone(),
            coming: self.coming.clone(),
        });
        let w = watch.clone();
        let ear = tokio::spawn(async move {
            while let Some(m) = events.recv().await {
                w.hear(&m);
            }
        });
        let hand = Hand { page, world: Value::Null, loaded, first, site: self.place.site.is_some() };
        Ok(Visit { hand, watch, ear })
    }
    pub(super) fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// An address a button led to, or that stands in a link.
    pub(super) fn meet(&mut self, url: &str, from: &str) {
        if let Some(name) = self.place.name(url).filter(|n| !self.coming.contains(n)) {
            self.map.meet(name, url.into(), from);
        }
    }
    /// Reads where this page leads. Gives whether the middle of it is empty.
    pub(super) async fn leads(&mut self, h: &mut Hand, from: &str) -> Answer<bool> {
        let v = h.again(LINKS, ms(6000)).await?;
        for l in v["links"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            self.meet(l, from);
        }
        self.map.codes.extend(v["codes"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from));
        let adds = h.again(&shop::ask("adds", ""), ms(6000)).await?;
        let here = h.enter().await?;
        if adds["n"].as_u64().unwrap_or(0) > 0 && !self.map.shelves.contains(&here) {
            self.map.shelves.push(here);
        }
        Ok(v["empty"] == true)
    }
    /// A place of its own in the browser, where nothing was kept by another page.
    async fn apart(&self) -> Answer<String> {
        let of = self.browser.send("Target.createBrowserContext", json!({ "disposeOnDetach": false })).await?;
        let of = of["browserContextId"].as_str().unwrap_or("").to_string();
        let no = json!({ "behavior": "deny", "browserContextId": of, "eventsEnabled": true });
        self.browser.send("Browser.setDownloadBehavior", no).await?;
        Ok(of)
    }
    /// The pages the first one leads to, then the way from the cart to paying when there is one.
    /// The time it takes is added to the trial's own, so that nothing after it is left out for it.
    pub(super) async fn tour(&mut self) -> Answer<()> {
        let began = Instant::now();
        let of = self.apart().await?;
        self.seen().deep = true;
        while began.elapsed() < TOUR && self.map.toured.len() < MOST_VISITS {
            let Some((name, url, from)) = self.map.next() else { break };
            self.map.asked.insert(name.clone());
            let v = self.visit(&name, Screen::Phone, url, Some(&of)).await?;
            let Visit { mut hand, watch, ear } = v;
            let done = tokio::time::timeout(VISIT, self.look_in(&mut hand, &watch, &name, &from)).await;
            Visit { hand, watch, ear }.shut().await;
            match done {
                Ok(Err(BrowserError::Gone)) => return Err(BrowserError::Gone),
                Ok(Err(BrowserError::Frozen(_))) => {
                    self.map.toured.insert(name.clone());
                    note(&mut self.seen().faults, &name, Screen::Phone, "الصفحة تتجمد.".into());
                }
                // it was too slow, or could not be asked: it stays among those that were not tried
                Ok(_) | Err(_) => {}
            }
        }
        self.away(&of).await;
        if !self.map.shelves.is_empty() {
            let of = self.apart().await?;
            let r = self.shop(&of).await;
            self.away(&of).await;
            r?;
        }
        self.seen().deep = false;
        self.until += began.elapsed();
        Ok(())
    }
    async fn away(&self, of: &str) {
        let _ = self.browser.send("Target.disposeBrowserContext", json!({ "browserContextId": of })).await;
    }
    async fn look_in(&mut self, h: &mut Hand, w: &Watch, name: &str, from: &str) -> Answer<()> {
        dress(&h.page, w.on).await?;
        h.page.send("Network.enable", json!({})).await?;
        self.seen().answer = None;
        h.go(POLLS).await?;
        let now = h.enter().await?;
        let answer = self.seen().answer;
        let shut = match answer {
            // it is not for everybody, which is no mistake
            Some(401 | 403) => return Ok(()),
            Some(n) if n >= 400 => format!(" (رمز {n})"),
            Some(AWAY) => String::new(),
            _ if now.starts_with("chrome-error:") => " (بلا رد)".into(),
            _ => String::new(),
        };
        if !shut.is_empty() {
            // a file that is missing was told when it was asked for
            if !self.seen().faults.iter().any(|f| f.page == name) {
                w.fault(format!("الصفحة لا تنفتح{shut}. رابطها في {from}."));
            }
            self.map.toured.insert(name.into());
            self.map.forget(name);
            return Ok(());
        }
        // it was something to download, or it led out of the project
        let Some(here) = self.place.name(&now) else {
            self.map.forget(name);
            return Ok(());
        };
        if here != name && self.map.opened.contains(&here) {
            self.map.forget(name); // another name of a page that was seen
            return Ok(());
        }
        h.run(SCROLL, ms(12_000)).await?;
        let mut empty = self.leads(h, name).await?;
        let mut look = h.run(LOOK, ms(6000)).await?;
        if empty || look["blank"] == true {
            wait(1500).await;
            empty = self.leads(h, name).await?;
            look = h.run(LOOK, ms(6000)).await?;
        }
        self.judge(&look, h, w);
        if empty && look["blank"] != true && look["crash"].as_str().unwrap_or("").is_empty() {
            w.fault("الجزء الرئيسي من الصفحة فارغ.".into());
        }
        if here != name {
            self.map.forget(name);
        }
        self.map.toured.insert(name.into());
        self.map.saw(here);
        Ok(())
    }
    /// What the owner is told of it: what was opened, what was not, and how the shopping went.
    pub(super) fn told(&mut self, given: &[String]) -> Vec<GateItem> {
        if self.place.site.is_none() {
            // pages that were handed over and never reached count as not tried too
            given.iter().for_each(|p| self.map.meet(p.clone(), String::new(), ""));
        }
        let left = self.map.left();
        let mut s = self.seen();
        let broke: BTreeSet<String> =
            s.faults.iter().filter(|f| f.text.starts_with("خطأ في الكود")).map(|f| f.page.clone()).collect();
        // what is written about an error that is told already says nothing more
        s.doubts.retain(|d| !(d.text.starts_with(CONSOLE) && broke.contains(&d.page)));
        let of = |l: &[Fault]| -> Vec<String> {
            let mine = l.iter().filter(|f| self.map.toured.contains(&f.page));
            mine.map(|f| format!("{}: {}", f.page, f.text)).take(8).collect()
        };
        let (bad, unsure) = (of(&s.faults), of(&s.doubts));
        drop(s);
        let (ok, list) = match (bad.is_empty(), unsure.is_empty()) {
            (false, _) => (Some(false), bad),
            (_, false) => (None, unsure),
            _ => (Some(true), vec![]),
        };
        let opened = &self.map.opened;
        let what = match (opened.len(), left.is_empty()) {
            (0 | 1, true) => "انفتحت صفحته الوحيدة، وما لقينا فيها روابط لصفحات ثانية.".to_string(),
            (0 | 1, false) => "انفتحت صفحة واحدة فقط.".into(),
            (n, _) => format!("عدد ما انفتح: {n}. وهي: {}.", opened.join("، ")),
        };
        let mut out = vec![item(PAGES, ok, "صفحات الموقع", what, list)];
        if !left.is_empty() {
            out.push(item(LEFT, None, "صفحات ما انجرّبت", "", left.into_iter().take(20).collect()));
        }
        out.extend(self.map.shop.take());
        out
    }
}
