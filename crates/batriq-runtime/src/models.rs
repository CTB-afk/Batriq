//! The added models: their keys, whether they answer, and what they offer.
use crate::{Engine, Event};
use batriq_core::errors::{Told, UserError};
use batriq_core::link::{Link, Maker, clean_url};
use batriq_engine::Rooms;
use batriq_system::api::{Offered, Served};

impl Engine {
    pub(crate) fn served(&self, rooms: &Rooms, id: &str) -> Served {
        let link = rooms.link(id).cloned().unwrap_or_default();
        let key = link.key.then(|| self.0.keys.get(id)).flatten();
        Served { link, key }
    }
    /// What a service offers, before it is added. The key is used for this question alone.
    pub async fn offered(&self, mut link: Link, key: &str) -> Told<Vec<Offered>> {
        if !link.maker.cli() {
            link.url = clean_url(&link.url)?;
        }
        let key = key.trim();
        // changing one he has: its own key goes on
        let kept = || (link.key && !link.id.is_empty()).then(|| self.0.keys.get(&link.id)).flatten();
        let key = if key.is_empty() { kept() } else { Some(key.to_string()) };
        self.0.outside.offered(Served { link, key }).await.map_err(|e| UserError::new(e.text))
    }
    /// Keeps it with its key, then asks what it can do.
    pub async fn keep_link(&self, mut link: Link, key: &str) -> Told<String> {
        let key = key.trim();
        link.key |= !key.is_empty();
        let id = self.act(|r| r.keep_link(link))?;
        if !key.is_empty()
            && let Err(e) = self.0.keys.put(&id, key)
        {
            tracing::error!("the key was not kept: {e}");
            self.act(|r| r.drop_link(&id));
            return Err(UserError::new("ما قدرنا نحفظ المفتاح على جهازك."));
        }
        self.try_link(&id).await;
        Ok(id)
    }
    pub fn drop_link(&self, id: &str) {
        self.act(|r| r.drop_link(id));
        self.begin_sense();
        if let Err(e) = self.0.keys.drop(id) {
            tracing::error!("the key is still there: {e}");
        }
        self.tell(Event::Home);
    }
    /// Does it answer now, and what can it do?
    pub async fn try_link(&self, id: &str) {
        let s = self.see(|r| self.served(r, id));
        if s.link.id.is_empty() {
            return;
        }
        let caps = self.0.outside.probe(s).await;
        self.act(|r| r.link_said(id, caps));
        self.tell(Event::Home);
    }
    /// Three small questions to it, now. What it got right is kept beside it.
    pub async fn quiz_link(&self, id: &str) -> Told<()> {
        let s = self.see(|r| self.served(r, id));
        batriq_core::errors::need(!s.link.id.is_empty(), "هذا النموذج غير موجود.")?;
        let got = self.0.outside.quiz(s, Default::default()).await.map_err(|e| UserError::new(e.text))?;
        self.act(|r| r.link_quizzed(id, got));
        self.tell(Event::Home);
        Ok(())
    }
    /// The programs for models that are on this computer. Nothing is started, and no model is asked.
    pub async fn around(&self) -> Vec<Near> {
        let one = |maker: Maker| async move {
            let link = Link { maker, url: maker.url().into(), ..Default::default() };
            if maker.cli() {
                let at = batriq_system::cli::command(&link).and_then(|c| c.into_iter().next());
                let version = if at.is_some() { batriq_system::cli::version(&link).await } else { None };
                return Near { maker, at, version, models: None };
            }
            let l = self.0.outside.offered(Served { link, key: None }).await.ok();
            Near { maker, at: None, version: None, models: l.map(|l| l.len()) }
        };
        futures_util::future::join_all(Maker::ALL.into_iter().filter(|m| m.own() || m.cli()).map(one)).await
    }
}
/// A program for models: the file of one that is asked by its command line, or how many models one that is running has.
#[derive(Debug, Clone, PartialEq)]
pub struct Near {
    pub maker: Maker,
    pub at: Option<String>,
    pub version: Option<String>,
    pub models: Option<usize>,
}
