//! Writes what changed on a thread of its own, in the order it changed. A fault never stops the work: it is tried again until it is saved, and the owner is told.
use batriq_core::when::now_ms;
use batriq_storage::{Batch, Kept, Store};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;
use tokio::sync::oneshot;

type With = Box<dyn FnOnce(&mut Store) + Send>;
enum Order {
    Write(Box<Batch>),
    With(With),
    /// Says whether all of it was saved.
    End(oneshot::Sender<bool>),
}
#[derive(Clone)]
pub struct Saver {
    say: Sender<Order>,
    /// Since when something waits to be saved, or 0.
    since: Arc<AtomicI64>,
}
impl Saver {
    pub fn new(store: Store) -> Saver {
        let (say, hear) = channel();
        let since = Arc::new(AtomicI64::new(0));
        let mark = since.clone();
        let made = std::thread::Builder::new().name("saver".into()).spawn(move || run(store, &hear, &mark));
        if let Err(e) = made {
            tracing::error!("nothing can be saved: {e}");
        }
        Saver { say, since }
    }
    pub fn write(&self, b: Batch) {
        if self.say.send(Order::Write(Box::new(b))).is_err() {
            // the thread is gone: the owner has to know
            let _ = self.since.compare_exchange(0, now_ms(), Ordering::Relaxed, Ordering::Relaxed);
        }
    }
    /// Something else with the database, after everything before it was written.
    pub async fn with<T: Send + 'static>(&self, f: impl FnOnce(&mut Store) -> Kept<T> + Send + 'static) -> Kept<T> {
        let (tell, hear) = oneshot::channel();
        let f: With = Box::new(move |s| drop(tell.send(f(s))));
        let gone = || batriq_storage::StoreError::Import("توقف الحفظ. أعد تشغيل التطبيق.".into());
        self.say.send(Order::With(f)).map_err(|_| gone())?;
        hear.await.unwrap_or_else(|_| Err(gone()))
    }
    /// Saves what is left and closes the database. Says whether all of it was saved in time.
    pub async fn close(&self, limit: Duration) -> bool {
        let (tell, hear) = oneshot::channel();
        self.say.send(Order::End(tell)).is_ok() && matches!(tokio::time::timeout(limit, hear).await, Ok(Ok(true)))
    }
    /// Something has not been saved for a while.
    pub fn late(&self) -> bool {
        let at = self.since.load(Ordering::Relaxed);
        at > 0 && now_ms() - at > 8000
    }
}
fn run(mut store: Store, hear: &Receiver<Order>, since: &AtomicI64) {
    let mut wait: Option<Batch> = None;
    loop {
        let mut next = if wait.is_some() {
            hear.recv_timeout(Duration::from_secs(1))
        } else {
            hear.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        // everything that has come meanwhile goes in one step
        while let Ok(Order::Write(b)) = next {
            match &mut wait {
                Some(w) => w.join(*b),
                None => wait = Some(*b),
            }
            next = hear.try_recv().map_err(|_| RecvTimeoutError::Timeout);
        }
        if wait.as_ref().is_some_and(|b| kept(&mut store, b, since)) {
            wait = None;
        }
        match next {
            Ok(Order::With(f)) => f(&mut store),
            Ok(Order::End(tell)) => {
                drop(store);
                let _ = tell.send(wait.is_none());
                return;
            }
            Err(RecvTimeoutError::Disconnected) => return,
            _ => {}
        }
    }
}
fn kept(store: &mut Store, b: &Batch, since: &AtomicI64) -> bool {
    match store.write(b) {
        Ok(()) => {
            since.store(0, Ordering::Relaxed);
            true
        }
        Err(e) => {
            if since.compare_exchange(0, now_ms(), Ordering::Relaxed, Ordering::Relaxed).is_ok() {
                tracing::error!("not saved yet, and tried again: {e}");
            }
            false
        }
    }
}
/// Where the database is.
pub fn database(data: &std::path::Path) -> PathBuf {
    data.join(batriq_storage::named::DB)
}
