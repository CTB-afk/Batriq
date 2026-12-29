//! The presses about his phone. Whatever opens or shuts the door is his own press here, never one from the phone.
use crate::desk::{Desk, Done};
use crate::pages::phone::{PICKED, picked};
use crate::told;
use batriq_core::words::Lang;
use batriq_remote::{PORT, Right};
use batriq_runtime::phone::{Words, own_address};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

/// Made-up members never listen on a network that others are on.
fn at() -> Option<SocketAddr> {
    if std::env::var_os("BATRIQ_FAKE").is_some() {
        let port = std::env::var("BATRIQ_PHONE_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(0);
        return Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port));
    }
    Some(SocketAddr::new(own_address()?, PORT))
}
impl Desk {
    pub(crate) async fn open_phone(&self) -> Done {
        let Some(at) = at() else {
            return Err(self.t(
                "This computer is on no network of its own. Connect to your network, then try again.",
                "جهازك غير متصل بشبكة خاصة. اتصل بشبكة بيتك ثم جرّب مرة ثانية.",
            ));
        };
        let words: Words = Arc::new(|s| crate::pages::said(Lang::En, s));
        let r = self.engine().open_phone(at, words).await;
        self.told(r)?;
        Ok(None)
    }
    /// At a start, when he left it open.
    pub fn phone_at_start(&self) {
        if self.engine().see(|r| r.set.phone && !r.set.local) {
            let me = self.clone();
            self.run().spawn(async move {
                if let Err(e) = me.open_phone().await {
                    tracing::warn!("the phone cannot reach the app: {e}");
                }
            });
        }
    }
    /// `p` are the parts of the press. None: it is none of these.
    pub(crate) async fn on_phone(&self, p: &[String]) -> Option<Done> {
        if !p.first()?.starts_with("phone-") {
            return None;
        }
        Some(self.do_phone(p).await)
    }
    async fn do_phone(&self, p: &[String]) -> Done {
        let e = self.engine();
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        match at(0) {
            "phone-on" => {
                e.act(|r| r.set_phone(true));
                return self.open_phone().await;
            }
            "phone-off" => {
                e.act(|r| r.set_phone(false));
                e.close_phone();
            }
            "phone-code" => {
                self.kept().clean(&[PICKED]);
                self.told(e.new_phone_code())?;
            }
            "phone-uncode" => e.drop_phone_code(),
            "phone-pick" => {
                let Some(r) = Right::read(at(1)) else { return Ok(None) };
                let mut l = picked(&self.kept().text(PICKED));
                l.retain(|x| *x != r);
                if at(2) == "on" {
                    l.push(r);
                }
                // none at all is a choice too, and not the usual
                let l =
                    if l.is_empty() { "none".into() } else { l.iter().map(|r| r.id()).collect::<Vec<_>>().join(",") };
                self.kept().typed(PICKED, &l);
            }
            "phone-yes" => {
                let l = picked(&self.kept().text(PICKED));
                self.told(e.answer_phone(Some(l)))?;
                self.kept().clean(&[PICKED]);
                return told!(self, "It is paired.", "انربط.");
            }
            "phone-no" => {
                self.told(e.answer_phone(None))?;
            }
            "phone-out" => {
                e.put_phone_out(at(1));
                return told!(self, "Its access is taken back.", "انلغى وصوله.");
            }
            "phone-right" => {
                let Some(r) = Right::read(at(2)) else { return Ok(None) };
                self.told(e.act(|x| x.set_phone_right(at(1), r, at(3) == "on")))?;
            }
            _ => {}
        }
        Ok(None)
    }
}
