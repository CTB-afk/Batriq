//! Listens to the browser extension: through a private pipe of this computer, from the app's own small program and nobody else.
use crate::bridge::{Letter, Step, Why};
use crate::{Engine, lock, sites};
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD as STANDARD;
use batriq_bridge::{PROTOCOL, in_parts, read_frame, write_frame};
use batriq_core::model::Who;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use tokio::sync::{Semaphore, mpsc};

const WAIT: Duration = Duration::from_secs(15);
/// What it asks at the same time: one message for each website, and the question for the next.
const AT_ONCE: usize = 16;
const PICTURE: usize = 40_000_000;

/// The version of the extension that came with this app.
pub fn extension_version() -> &'static str {
    static V: LazyLock<String> = LazyLock::new(|| {
        let m: Value = serde_json::from_str(include_str!("../../../extension/manifest.json")).unwrap_or_default();
        m["version"].as_str().unwrap_or_default().to_string()
    });
    &V
}
impl Engine {
    /// Listens for the extension until the app closes. `host`: the only program that may speak here, or None in a test.
    pub fn listen(&self, pipe: String, host: Option<PathBuf>) -> std::io::Result<()> {
        let _in = self.0.run.enter();
        // the first one here has the name; nobody can put himself in front of it
        let mut next = ServerOptions::new().first_pipe_instance(true).create(&pipe)?;
        let me = self.clone();
        self.0.run.spawn(async move {
            loop {
                tokio::select! {
                    () = me.0.over.cancelled() => return,
                    r = next.connect() => if let Err(e) = r {
                        tracing::warn!("the extension could not connect: {e}");
                    }
                }
                let now = std::mem::replace(
                    &mut next,
                    match ServerOptions::new().create(&pipe) {
                        Ok(p) => p,
                        Err(e) => {
                            tracing::error!("the extension is not listened to any more: {e}");
                            return;
                        }
                    },
                );
                let who = batriq_system::browser::pipe_client(&now);
                if host.as_ref().is_some_and(|h| !who.as_ref().is_some_and(|w| same_file(w, h))) {
                    tracing::warn!("another program spoke in the place of the extension");
                    continue;
                }
                let me = me.clone();
                me.0.run.clone().spawn(async move {
                    *lock(&me.0.connected) += 1;
                    if let Err(e) = me.serve(now).await {
                        tracing::warn!("the extension: {e}");
                    }
                    let last = {
                        let mut n = lock(&me.0.connected);
                        *n -= 1;
                        *n == 0
                    };
                    if last {
                        me.lost_extension();
                    }
                });
            }
        });
        Ok(())
    }
    async fn serve(&self, pipe: NamedPipeServer) -> std::io::Result<()> {
        let (mut from, mut to) = tokio::io::split(pipe);
        let (say, mut out) = mpsc::channel::<Vec<u8>>(8);
        let write = async {
            while let Some(m) = out.recv().await {
                write_frame(&mut to, &m).await?;
            }
            std::io::Result::Ok(())
        };
        let read = async {
            let (room, mut last) = (Arc::new(Semaphore::new(AT_ONCE)), 0);
            while let Some(m) = read_frame(&mut from).await? {
                let v: Value = serde_json::from_slice(&m).unwrap_or_default();
                let Some(id) = v["id"].as_u64().filter(|id| *id > last) else {
                    continue; // not readable, or heard before
                };
                last = id;
                let (me, say) = (self.clone(), say.clone());
                let Ok(place) = room.clone().acquire_owned().await else { break };
                self.0.run.spawn(async move {
                    let mut a = if v["v"] == PROTOCOL {
                        me.answer_extension(&v).await
                    } else {
                        json!({ "error": "نسخة الإضافة ما تناسب هذا التطبيق. حدّثها.", "wants": extension_version() })
                    };
                    a["v"] = PROTOCOL.into();
                    a["id"] = id.into();
                    for p in in_parts(id, &a) {
                        if say.send(p).await.is_err() {
                            return;
                        }
                    }
                    drop(place);
                });
            }
            std::io::Result::Ok(())
        };
        tokio::select! {
            () = self.0.over.cancelled() => Ok(()),
            r = write => r,
            r = read => r,
        }
    }
    async fn answer_extension(&self, v: &Value) -> Value {
        let text = |k: &str| v[k].as_str().unwrap_or("");
        let of = text("of");
        let now = extension_version();
        match text("kind") {
            "hello" => {
                let old = text("version") != now;
                self.heard_extension(old);
                json!({ "wants": now })
            }
            "next" if text("version") != now => {
                self.heard_extension(true);
                tokio::time::sleep(WAIT).await;
                json!({ "jobs": [], "wants": now })
            }
            "next" => {
                let (l, probes) = self.next_letters(WAIT).await;
                let mut jobs = vec![];
                for l in l {
                    let images = sites::pictures(&l.images).await;
                    let Letter { id, member, draw, text, thread, .. } = l;
                    jobs.push(json!({ "id": id, "member": member, "draw": draw, "text": text, "images": images, "thread": thread }));
                }
                json!({ "jobs": jobs, "probes": probes, "wants": now })
            }
            "state" => {
                self.heard_extension(false);
                let step = match text("state") {
                    "opening" => Step::Opening,
                    "writing" => Step::Writing,
                    _ => Step::Stopped,
                };
                let why = (step == Step::Stopped).then(|| (Why::read(text("why")), text("text").to_string()));
                json!({ "go": self.reported(of, step, why, v["thread"].as_str()) })
            }
            "probed" => {
                self.heard_extension(false);
                if let Some(m) = Who::read(text("member")) {
                    self.probed(m, v["ok"] == true, Why::read(text("why")));
                }
                json!({})
            }
            "reply" => {
                self.heard_extension(false);
                match self.letter_answered(of, text("text")).await {
                    Ok(again) => json!({ "again": again }),
                    Err(e) => json!({ "error": e.text }),
                }
            }
            "image" => {
                self.heard_extension(false);
                let bytes = Some(text("data")).filter(|d| d.len() < PICTURE).and_then(|d| STANDARD.decode(d).ok());
                let Some(bytes) = bytes else {
                    return json!({ "error": "وصلت صورة ما تنقرأ من الموقع." });
                };
                match self.letter_drawn(of, bytes).await {
                    Ok(()) => json!({}),
                    Err(e) => json!({ "error": e.text }),
                }
            }
            _ => json!({ "error": "طلب غير معروف." }),
        }
    }
}
fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}
