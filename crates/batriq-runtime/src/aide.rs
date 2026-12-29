//! The next words while he writes. One short question to a model he chose for it, and nothing of it is kept in the talk.
use crate::{Asking, Engine};
use batriq_core::errors::{Told, UserError};
use batriq_core::link::Reach;
use batriq_core::model::Who;
use batriq_core::when::now_ms;
use batriq_system::programs::Trouble;
use tokio_util::sync::CancellationToken;

impl Engine {
    /// `stop`: he wrote on, so the answer is of no use any more. That is no error, and gives nothing.
    pub async fn next_words(
        &self,
        room: &str,
        link: &str,
        file: &str,
        ask: &str,
        stop: CancellationToken,
    ) -> Told<Option<String>> {
        let (served, prompt, stay) = self.see(|r| -> Told<_> {
            r.quick(room, link, file)?;
            let stay = r.get(room).is_some_and(|x| x.reach == Reach::Here);
            Ok((self.served(r, link), r.quick_words(room, ask), stay))
        })?;
        let began = now_ms();
        let a = Asking {
            who: Who::Claude,
            prompt,
            cwd: Default::default(),
            images: vec![],
            stop: stop.clone(),
            full: false,
            web: false,
            effort: Some("low".into()),
            model: None,
            ear: None,
            served: Some(served),
            stay,
        };
        let work = self.0.outside.serve(a);
        // he is not kept waiting for a model that is slow to notice
        let r = tokio::select! {
            () = stop.cancelled() => None,
            r = work => Some(r),
        };
        let spent = r.as_ref().and_then(|r| r.as_ref().ok()).and_then(|r| r.spent.clone());
        let ok = !matches!(&r, Some(Err(e)) if e.kind != Trouble::Stopped);
        self.act(|x| x.quick_used(room, link, now_ms() - began, spent.as_ref(), ok));
        match r {
            None => Ok(None),
            Some(Ok(r)) => Ok(Some(r.text)),
            Some(Err(e)) if e.kind == Trouble::Stopped => Ok(None),
            Some(Err(e)) => Err(UserError::new(e.text)),
        }
    }
}
