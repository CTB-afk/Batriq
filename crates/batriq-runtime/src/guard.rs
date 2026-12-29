//! The last door before anything leaves this computer. While local mode is on, whoever asks and for whatever reason, nothing goes through.
use crate::outside::{Asking, Drawing, Outside, Soon, Teller, Trying};
use batriq_core::link::Caps;
use batriq_core::model::{Cite, Fact, TestRun, Who};
use batriq_system::api::{Offered, Served};
use batriq_system::programs::{MemberError, Reply, Status, Trouble};
use batriq_system::ship::{Order, Shipped};
use batriq_system::trial::{NotTried, Tried};
use batriq_system::usage::{NoUsage, Usage};
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio_util::sync::CancellationToken;

pub const SHUT: &str = "الوضع المحلي مفعّل، فلا يخرج شيء من جهازك.";
pub struct Guarded {
    pub to: Arc<dyn Outside>,
    pub local: Arc<AtomicBool>,
    /// Passwords and keys are taken out of every question, also of those no project asked.
    pub hide: Arc<AtomicBool>,
}
impl Guarded {
    fn shut(&self) -> bool {
        self.local.load(Ordering::SeqCst)
    }
}
impl Outside for Guarded {
    fn ask(&self, mut a: Asking) -> Soon<Result<Reply, MemberError>> {
        if (self.shut() || a.stay) && !a.who.here() {
            return Box::pin(async { Err(MemberError::new(SHUT, Trouble::Stopped)) });
        }
        if self.hide.load(Ordering::SeqCst) {
            a.prompt = batriq_core::secrets::hide(&a.prompt).0;
        }
        self.to.ask(a)
    }
    fn serve(&self, mut a: Asking) -> Soon<Result<Reply, MemberError>> {
        if (self.shut() || a.stay) && !a.served.as_ref().is_some_and(|s| s.link.here()) {
            return Box::pin(async { Err(MemberError::new(SHUT, Trouble::Stopped)) });
        }
        if self.hide.load(Ordering::SeqCst) {
            a.prompt = batriq_core::secrets::hide(&a.prompt).0;
        }
        self.to.serve(a)
    }
    fn offered(&self, s: Served) -> Soon<Result<Vec<Offered>, MemberError>> {
        if self.shut() && !s.link.here() {
            return Box::pin(async { Err(MemberError::new(SHUT, Trouble::Stopped)) });
        }
        self.to.offered(s)
    }
    fn probe(&self, s: Served) -> Soon<Caps> {
        if self.shut() && !s.link.here() {
            // its state is as it was: nobody asked it
            return Box::pin(async move { Caps { why: SHUT.into(), ..s.link.caps } });
        }
        self.to.probe(s)
    }
    fn quiz(&self, s: Served, stop: CancellationToken) -> Soon<Result<batriq_core::link::Quiz, MemberError>> {
        if self.shut() && !s.link.here() {
            return Box::pin(async { Err(MemberError::new(SHUT, Trouble::Stopped)) });
        }
        self.to.quiz(s, stop)
    }
    fn draw(&self, mut d: Drawing) -> Soon<Result<Vec<u8>, MemberError>> {
        if self.shut() {
            return Box::pin(async { Err(MemberError::new(SHUT, Trouble::Stopped)) });
        }
        d.prompt = batriq_core::secrets::hide(&d.prompt).0;
        self.to.draw(d)
    }
    fn finding(&self, f: Fact) -> Soon<Fact> {
        if self.shut() {
            return Box::pin(async move { Fact { state: "closed".into(), ..f } });
        }
        self.to.finding(f)
    }
    fn cites(&self, text: String, known: Vec<Cite>) -> Soon<Vec<Cite>> {
        if self.shut() {
            return Box::pin(async move { known });
        }
        self.to.cites(text, known)
    }
    fn try_pages(&self, t: Trying) -> Soon<Result<Tried, NotTried>> {
        self.to.try_pages(t)
    }
    fn run_tests(
        &self,
        root: PathBuf,
        mark: String,
        shut: bool,
        stop: CancellationToken,
    ) -> Soon<Result<Vec<TestRun>, String>> {
        self.to.run_tests(root, mark, shut, stop)
    }
    fn ship(&self, o: Order, tell: Teller) -> Soon<Result<Shipped, String>> {
        self.to.ship(o, tell)
    }
    fn reckon(&self, code: String, inputs: Map<String, Value>) -> Soon<Result<String, String>> {
        self.to.reckon(code, inputs)
    }
    fn fit(&self, bytes: Vec<u8>, size: Option<(u32, u32)>) -> Soon<Result<(Vec<u8>, f64), String>> {
        self.to.fit(bytes, size)
    }
    fn usage(&self, m: Who) -> Soon<Result<Usage, NoUsage>> {
        if self.shut() {
            return Box::pin(async { Err(NoUsage::Silent) });
        }
        self.to.usage(m)
    }
    fn status(&self, m: Who) -> Soon<Status> {
        self.to.status(m)
    }
    fn online(&self) -> bool {
        self.to.online()
    }
    fn fetch(&self, url: String, json: bool) -> Soon<Result<String, String>> {
        if self.shut() {
            return Box::pin(async { Err(SHUT.into()) });
        }
        self.to.fetch(url, json)
    }
}
