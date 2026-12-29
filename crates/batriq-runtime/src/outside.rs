//! What the engine needs from the world around it. The app uses this computer (`Computer`); a test puts something made up in its place.
use batriq_core::link::Caps;
use batriq_core::model::{Cite, Fact, TestRun, Who};
use batriq_core::ship::Check;
use batriq_system::api::{self, Served};
use batriq_system::programs::{self, Ask, MemberError, Reply, Status, Trouble};
use batriq_system::ship::{Order, Shipped};
use batriq_system::trial::{NotTried, Tried, Try, try_pages};
use batriq_system::usage::{NoUsage, Usage};
use batriq_system::web::Web;
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub type Soon<T> = Pin<Box<dyn Future<Output = T> + Send>>;
/// Takes one line of what a program reports.
pub use batriq_system::api::Ear;

/// One question to a member's program.
#[derive(Clone)]
pub struct Asking {
    pub who: Who,
    pub prompt: String,
    pub cwd: PathBuf,
    pub images: Vec<String>,
    pub stop: CancellationToken,
    pub full: bool,
    pub web: bool,
    pub effort: Option<String>,
    pub model: Option<String>,
    pub ear: Option<Ear>,
    /// A model beside the subscriptions answers in his place.
    pub served: Option<Served>,
    /// The project's words may not leave this computer.
    pub stay: bool,
}
pub struct Drawing {
    pub who: Who,
    pub prompt: String,
    pub reference: Option<PathBuf>,
    /// Accepted pictures it has to look like.
    pub style: Vec<PathBuf>,
    pub stop: CancellationToken,
    pub ear: Option<Ear>,
}
pub struct Trying {
    pub root: PathBuf,
    pub pages: Vec<String>,
    pub coming: Vec<String>,
    pub dev: Option<String>,
    pub stop: CancellationToken,
}
/// Hears each line of the list for the handing over.
pub type Teller = Arc<dyn Fn(Check) + Send + Sync>;
pub trait Outside: Send + Sync + 'static {
    fn ask(&self, a: Asking) -> Soon<Result<Reply, MemberError>>;
    /// The same question, to the model that stands in for him.
    fn serve(&self, a: Asking) -> Soon<Result<Reply, MemberError>> {
        Box::pin(async move {
            let Some(s) = a.served else {
                return Err(MemberError::new("النموذج غير محدد.", Trouble::Other));
            };
            let images = a.images.iter().map(|i| a.cwd.join(i)).collect();
            api::ask(&s, api::Question { prompt: a.prompt, images, stop: a.stop, ear: a.ear }).await
        })
    }
    /// Which models are there, and what can this one do? Neither costs anything.
    fn offered(&self, s: Served) -> Soon<Result<Vec<api::Offered>, MemberError>> {
        Box::pin(async move { api::models(&s).await })
    }
    fn probe(&self, s: Served) -> Soon<Caps> {
        Box::pin(async move { api::probe(&s).await })
    }
    /// Three small questions, before it is given a place.
    fn quiz(&self, s: Served, stop: CancellationToken) -> Soon<Result<batriq_core::link::Quiz, MemberError>> {
        Box::pin(async move { batriq_system::quiz::run(&s, stop).await })
    }
    fn draw(&self, d: Drawing) -> Soon<Result<Vec<u8>, MemberError>>;
    /// Opens a source itself, and says how far it could be checked.
    fn finding(&self, f: Fact) -> Soon<Fact>;
    fn cites(&self, text: String, known: Vec<Cite>) -> Soon<Vec<Cite>>;
    fn try_pages(&self, t: Trying) -> Soon<Result<Tried, NotTried>>;
    /// The project's own tests, on a copy. An empty error: he stopped it.
    fn run_tests(
        &self,
        root: PathBuf,
        mark: String,
        shut: bool,
        stop: CancellationToken,
    ) -> Soon<Result<Vec<TestRun>, String>> {
        Box::pin(
            async move { batriq_system::suites::run_suites(&root, &mark, shut, &stop, Duration::from_secs(300)).await },
        )
    }
    /// What is handed over, tried line by line.
    fn walk(&self, o: batriq_system::trial::Walks) -> Soon<Result<batriq_system::trial::WalkedAll, NotTried>> {
        Box::pin(batriq_system::trial::walk(o))
    }
    /// The project on its way to whoever gets it. Each line of the list is told as it goes.
    fn ship(&self, o: Order, tell: Teller) -> Soon<Result<Shipped, String>> {
        Box::pin(async move { batriq_system::ship::ship(&o, &*tell).await })
    }
    fn reckon(&self, code: String, inputs: Map<String, Value>) -> Soon<Result<String, String>>;
    fn fit(&self, bytes: Vec<u8>, size: Option<(u32, u32)>) -> Soon<Result<(Vec<u8>, f64), String>>;
    fn usage(&self, m: Who) -> Soon<Result<Usage, NoUsage>>;
    fn status(&self, m: Who) -> Soon<Status>;
    /// Does Windows itself say that the internet can be reached? Only asked after a member could not.
    fn online(&self) -> bool {
        true
    }
    /// A public file of a collection of skills. `json`: a record of GitHub.
    fn fetch(&self, url: String, json: bool) -> Soon<Result<String, String>>;
    /// A public address an add-on may ask. Nothing is sent but the address.
    fn page(&self, url: String) -> Soon<Result<String, String>> {
        self.fetch(url, false)
    }
}

/// This computer: the members' own programs, a hidden browser and the internet.
pub struct Computer {
    pub web: Web,
}
impl Outside for Computer {
    fn ask(&self, a: Asking) -> Soon<Result<Reply, MemberError>> {
        Box::pin(async move {
            let mut hear = a.ear.map(|e| {
                move |l: &str| {
                    e(l);
                    true
                }
            });
            let ask = Ask {
                prompt: &a.prompt,
                cwd: &a.cwd,
                images: &a.images,
                stop: a.stop,
                full: a.full,
                web: a.web,
                effort: a.effort.as_deref(),
                model: a.model.as_deref(),
                lines: hear.as_mut().map(|h| h as &mut (dyn FnMut(&str) -> bool + Send)),
                limit: None,
            };
            programs::ask(a.who, ask).await
        })
    }
    fn draw(&self, d: Drawing) -> Soon<Result<Vec<u8>, MemberError>> {
        Box::pin(async move {
            let mut hear = d.ear.map(|e| {
                move |l: &str| {
                    e(l);
                    true
                }
            });
            let lines = hear.as_mut().map(|h| h as &mut (dyn FnMut(&str) -> bool + Send));
            programs::draw(d.who, &d.prompt, d.reference.as_deref(), &d.style, d.stop, lines).await
        })
    }
    fn finding(&self, mut f: Fact) -> Soon<Fact> {
        let web = self.web.clone();
        Box::pin(async move {
            web.finding(&mut f).await;
            f
        })
    }
    fn cites(&self, text: String, known: Vec<Cite>) -> Soon<Vec<Cite>> {
        let web = self.web.clone();
        Box::pin(async move { web.cites(&text, &known).await })
    }
    fn try_pages(&self, t: Trying) -> Soon<Result<Tried, NotTried>> {
        Box::pin(async move {
            let (root, dev, limit) = (&t.root, t.dev.as_deref(), Duration::from_secs(110));
            try_pages(Try { root, pages: &t.pages, coming: &t.coming, dev, stop: t.stop, limit, lab: true }).await
        })
    }
    fn reckon(&self, code: String, inputs: Map<String, Value>) -> Soon<Result<String, String>> {
        Box::pin(async move { batriq_system::reckon::reckon(&code, &inputs, Duration::from_secs(20)).await })
    }
    fn fit(&self, bytes: Vec<u8>, size: Option<(u32, u32)>) -> Soon<Result<(Vec<u8>, f64), String>> {
        Box::pin(async move {
            let work = tokio::task::spawn_blocking(move || batriq_system::picture::fit(bytes, size));
            work.await.unwrap_or_else(|e| Err(e.to_string()))
        })
    }
    fn usage(&self, m: Who) -> Soon<Result<Usage, NoUsage>> {
        Box::pin(batriq_system::usage::read(m))
    }
    fn status(&self, m: Who) -> Soon<Status> {
        Box::pin(programs::check(m))
    }
    fn online(&self) -> bool {
        batriq_system::online()
    }
    fn fetch(&self, url: String, json: bool) -> Soon<Result<String, String>> {
        let web = self.web.clone();
        Box::pin(async move { web.github(&url, json).await })
    }
    fn page(&self, url: String) -> Soon<Result<String, String>> {
        let web = self.web.clone();
        Box::pin(async move { web.text(&url).await.ok_or_else(|| "العنوان ما رد بنص ينقرأ.".into()) })
    }
}
