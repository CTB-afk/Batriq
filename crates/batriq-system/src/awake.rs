//! Keeps Windows from going to sleep while the team is working, so a long task does not stop when the owner walks away.
//! Changes no setting: the request ends when the work ends, or when this app closes. The screen may still turn off.
use std::sync::mpsc::{Sender, channel};

/// Windows ties the request to one thread, so it has one of its own.
pub struct Awake(Sender<bool>);
impl Awake {
    pub fn new() -> Awake {
        let (tell, hear) = channel();
        std::thread::spawn(move || {
            let mut now = false;
            while let Ok(on) = hear.recv() {
                if on != now {
                    crate::win::stay_awake(on);
                    now = on;
                }
            }
        });
        Awake(tell)
    }
    pub fn keep(&self, on: bool) {
        // the thread only ends with the app
        let _ = self.0.send(on);
    }
}
impl Default for Awake {
    fn default() -> Self {
        Self::new()
    }
}
