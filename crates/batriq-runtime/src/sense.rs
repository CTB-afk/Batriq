//! Finding by meaning, with a small model he already runs on this computer. Without one, or when it does not answer, the search by words goes on as before.
//! A piece of his files is given to a model on this computer and to nobody else.
use crate::{Engine, Event};
use batriq_core::errors::{Told, UserError, need};
use batriq_engine::Sense;
use batriq_storage::brain::Brain;
use batriq_system::api::{self, Served};
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, Weak};
use std::time::Duration;

/// So long a search may wait for the model. The first time it is read from the disk, so that search goes on without it.
const WAIT: Duration = Duration::from_millis(350);
const REST: i64 = 60_000;
const AT_ONCE: usize = 16;

impl Engine {
    fn sense_now(&self) -> Option<(Served, String)> {
        self.see(|r| {
            let Sense { link, model } = r.set.sense.clone()?;
            let s = self.served(r, &link);
            (!s.link.id.is_empty() && s.link.here()).then_some((s, model))
        })
    }
    /// The models for this that run on this computer: the link, its name and the model.
    pub async fn sensers(&self) -> Vec<(String, String, String)> {
        let l: Vec<Served> =
            self.see(|r| r.set.links.iter().filter(|l| l.here()).map(|l| self.served(r, &l.id)).collect());
        let mut out: Vec<(String, String, String)> = vec![];
        for s in l {
            for m in api::sensers(&s).await.unwrap_or_default() {
                // two models of one program are two links with the same list
                if !out
                    .iter()
                    .any(|x| x.2 == m && self.see(|r| r.link(&x.0).map(|l| l.url.clone())) == Some(s.link.url.clone()))
                {
                    out.push((s.link.id.clone(), s.link.maker.name().into(), m));
                }
            }
        }
        out
    }
    /// Tries it once, then reads the files of every project by it, beside everything else.
    pub async fn set_sense(&self, to: Option<(String, String)>) -> Told<()> {
        if let Some((link, model)) = &to {
            let s = self.see(|r| self.served(r, link));
            need(s.link.here() && !s.link.id.is_empty(), "هذا النموذج ليس على جهازك.")?;
            let r = api::sense(&s, model, &["قهوة".into()], true).await.map_err(|e| UserError::new(e.text))?;
            need(r.first().is_some_and(|v| v.len() > 7), "هذا النموذج ما يصلح للبحث بالمعنى.")?;
        }
        self.act(|r| r.set_sense(to.map(|(link, model)| Sense { link, model })));
        self.begin_sense();
        self.tell(Event::Home);
        Ok(())
    }
    /// Gives the index somebody to ask, or nobody.
    pub(crate) fn begin_sense(&self) {
        let Some(brain) = self.0.brain.clone() else { return };
        let Some((s, model)) = self.sense_now() else { return brain.sense(None) };
        let (run, tired, of) = (self.0.run.clone(), Arc::new(AtomicI64::new(0)), Arc::downgrade(&brain));
        let name = model.clone();
        brain.sense(Some((
            name,
            Box::new(move |ask: &str| {
                if batriq_core::when::now_ms() < tired.load(SeqCst) {
                    return None;
                }
                let (tell, hear) = sync_channel(1);
                let (s, model, ask, of) = (s.clone(), model.clone(), ask.to_string(), of.clone());
                let rest = tired.clone();
                run.spawn(async move {
                    match api::sense(&s, &model, std::slice::from_ref(&ask), true).await {
                        Ok(mut l) if !l.is_empty() => {
                            let v = l.remove(0);
                            // it may be too late for this search, and in time for the next
                            of.upgrade().inspect(|b: &Arc<Brain>| b.asked(&model, &ask, &v));
                            let _ = tell.send(v);
                        }
                        _ => rest.store(batriq_core::when::now_ms() + REST, SeqCst),
                    }
                });
                hear.recv_timeout(WAIT).ok()
            }),
        )));
        let l: Vec<(String, String)> = self.see(|r| r.read_projects());
        for (project, room) in l {
            self.enrich(project, room);
        }
    }
    /// Reads by meaning what was not read so yet, a little at a time.
    pub(crate) fn enrich(&self, project: String, room: String) {
        let Some(brain) = self.0.brain.clone() else { return };
        let Some((s, model)) = self.sense_now() else { return };
        if !crate::lock(&self.0.sensing).insert(project.clone()) {
            return;
        }
        let (me, over): (Weak<_>, _) = (Arc::downgrade(&self.0), self.0.over.clone());
        self.0.run.spawn(async move {
            let mut any = false;
            while !over.is_cancelled() {
                let l = brain.bare(&project, &model, AT_ONCE).unwrap_or_default();
                if l.is_empty() {
                    break;
                }
                let texts: Vec<String> = l.iter().map(|x| x.1.clone()).collect();
                let Ok(v) = api::sense(&s, &model, &texts, false).await else { break };
                let l: Vec<(i64, Vec<f32>)> = l.into_iter().map(|x| x.0).zip(v).collect();
                if l.len() != texts.len() || brain.know(&model, &l).is_err() {
                    break;
                }
                any = true;
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            let Some(me) = me.upgrade().map(Engine) else { return };
            crate::lock(&me.0.sensing).remove(&project);
            if any {
                me.tell(Event::Room(room));
                me.tell(Event::Home);
            }
        });
    }
    /// How many pieces are read by meaning, of how many.
    pub fn sensed(&self) -> (usize, usize) {
        let model = self.see(|r| r.set.sense.as_ref().map(|s| s.model.clone()));
        let (Some(b), Some(m)) = (&self.0.brain, model) else { return (0, 0) };
        b.sensed(&m).unwrap_or_default()
    }
}
