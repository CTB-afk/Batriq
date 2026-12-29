//! Speaking instead of writing: what a small window of Edge hears is written in the box, as it is said.
use crate::desk::{Desk, Done};
use crate::frame::box_key;
use crate::pages::home::IDEA;
use batriq_core::words::Lang;
use batriq_system::ear::{Ear, Heard, Trouble, listener};
use batriq_ui::Data;
use slint::ComponentHandle;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, Notify};

#[derive(Default)]
pub struct Voice {
    on: AtomicBool,
    enough: Notify,
    /// Held for as long as it listens.
    busy: Mutex<()>,
}
/// How long the window may take to open and be allowed the microphone, and how long the last words may take.
const OPENS: Duration = Duration::from_secs(60);
const LAST: Duration = Duration::from_secs(4);

fn join(a: &str, b: &str) -> String {
    if a.is_empty() || b.is_empty() || a.ends_with(char::is_whitespace) {
        format!("{a}{b}")
    } else {
        format!("{a} {b}")
    }
}
impl Desk {
    pub fn listening(&self) -> bool {
        self.voice.on.load(Relaxed)
    }
    fn set_listening(&self, on: bool) {
        self.voice.on.store(on, Relaxed);
        self.with_app(move |a| a.global::<Data>().set_listening(on));
    }
    /// The button: it begins, and it ends.
    pub async fn listen(&self, fresh: bool) -> Done {
        if self.listening() {
            self.voice.enough.notify_one();
            return Ok(None);
        }
        let Ok(_one) = self.voice.busy.try_lock() else { return Ok(None) };
        // what he says is turned into words by a service on the internet
        if self.engine().see(|r| r.set.local) {
            return Err(self.t(
                "Local mode is on, so nothing leaves this computer. Turn it off in the settings to speak.",
                "الوضع المحلي مفعّل، فلا يخرج شيء من جهازك. أوقفه من الإعدادات عشان تتكلم.",
            ));
        }
        let Some(edge) = listener() else {
            return Err(self.t("Speaking needs Edge.", "الكتابة بالصوت تحتاج Edge."));
        };
        let key = if fresh { IDEA.to_string() } else { box_key(&self.ui().room) };
        self.set_listening(true);
        let r = self.through(&edge.path, &key, fresh).await;
        self.set_listening(false);
        r
    }
    async fn through(&self, edge: &std::path::Path, key: &str, fresh: bool) -> Done {
        let lang = if self.lang() == Lang::Ar { "ar-SA" } else { "en-US" };
        let folder = self.engine().data().join("voice");
        let ear = Ear::open(edge, &folder, lang).await.map_err(|e| {
            tracing::warn!("the microphone's window: {e}");
            self.t(
                "Edge closed the microphone's window as it opened. Close Edge from beside the clock if it is there, then try. You can write meanwhile, and what you wrote is kept.",
                "Edge قفل نافذة المايك أول ما انفتحت. اقفل Edge من جنب الساعة لو كان موجوداً، ثم جرّب. وتقدر تكتب الحين، واللي كتبته محفوظ.",
            )
        })?;
        let before = self.kept().text(key);
        let (mut said, mut opened, mut asked) = (String::new(), None, None);
        let begun = Instant::now();
        let last = loop {
            let h = ear.hear().await;
            if h.text != said && !h.text.is_empty() {
                said.clone_from(&h.text);
                self.written(key, fresh, &join(&before, &said));
            }
            if h.on && opened.is_none() {
                opened = Some(());
            }
            let late = opened.is_none() && begun.elapsed() > OPENS;
            if h.over || late || asked.is_some_and(|t: Instant| t.elapsed() > LAST) {
                break Heard { over: !late, ..h };
            }
            let left = !fresh && box_key(&self.ui().room) != key;
            tokio::select! {
                () = tokio::time::sleep(Duration::from_millis(300)) => {
                    if left && asked.is_none() {
                        asked = Some(Instant::now());
                        ear.stop().await;
                    }
                }
                () = self.voice.enough.notified() => {
                    if asked.is_none() {
                        asked = Some(Instant::now());
                        ear.stop().await;
                    }
                }
            }
        };
        ear.close().await;
        if !last.over {
            return Err(
                self.t("The microphone's window did not open. Try again.", "ما انفتحت نافذة المايك. جرّب مرة ثانية.")
            );
        }
        let Some(why) = last.trouble else { return Ok(None) };
        let s = match why {
            Trouble::Closed => self.t("The microphone is closed. Allow it in the small window of Edge, and in Windows' settings, Privacy, Microphone.", "المايك مقفول. اسمح به في نافذة Edge الصغيرة، ومن إعدادات ويندوز ← الخصوصية ← الميكروفون."),
            Trouble::Missing => self.t("No microphone was found. Connect one, then try.", "ما لقيت مايك. وصّله ثم جرّب."),
            Trouble::Service => self.t("The speech service is closed in this browser.", "خدمة الكلام مقفولة في هذا المتصفح."),
            Trouble::Network => self.t("The speech service did not answer. Check the internet, then try.", "خدمة الكلام ما ردّت. تأكد من الإنترنت ثم جرّب."),
            Trouble::Quiet => return Ok(Some(self.t("The microphone was closed, since you were quiet for a minute. Your words are kept.", "سكّرت المايك لأنك ساكت من دقيقة. كلامك محفوظ."))),
        };
        Err(s)
    }
    /// What was said goes in the box it was said for, and shows there when he still looks at it.
    fn written(&self, key: &str, fresh: bool, text: &str) {
        self.typed(key, text);
        let here = {
            let ui = self.ui();
            let first = ui.path.first().map_or("start", String::as_str);
            if fresh { first == "start" } else { first == "room" && box_key(&ui.room) == key }
        };
        if here {
            let (text, end) = (text.to_string(), text.len() as i32);
            self.with_app(move |a| a.invoke_put(text.as_str().into(), end, end));
        }
    }
    /// The microphone is closed and its last words are written. For sending while he speaks, and for the end.
    pub async fn hush(&self) {
        if self.listening() {
            self.voice.enough.notify_one();
            let _ = tokio::time::timeout(Duration::from_secs(9), self.voice.busy.lock()).await;
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn what_is_said_follows_what_was_written() {
        for (a, b, all) in [("", "ب", "ب"), ("أ", "", "أ"), ("أ", "ب", "أ ب"), ("أ\n", "ب", "أ\nب")] {
            assert_eq!(super::join(a, b), all);
        }
    }
}
