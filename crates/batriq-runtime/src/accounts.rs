//! More than one account for a member's own program, each with its sign-in in a folder of its own. The program makes and reads that folder; the app never looks in it.
//! He moves between them himself. The app never does it for him, not even when one of them is used up.
use crate::{Engine, Event};
use batriq_core::errors::{Told, need};
use batriq_core::model::Who;
use batriq_system::programs::{home_name, set_home};
use std::path::PathBuf;

impl Engine {
    fn account_at(&self, id: &str) -> PathBuf {
        self.data().join("accounts").join(id)
    }
    /// Tells the programs where to find the account he chose.
    pub(crate) fn seat_accounts(&self) {
        let chosen = self.see(|r| Who::MEMBERS.map(|m| (m, r.set.account.get(&m).cloned())));
        for (m, id) in chosen {
            let at = id.map(|id| self.account_at(&id));
            if let Some(d) = &at
                && let Err(e) = std::fs::create_dir_all(d)
            {
                tracing::error!("there is no place for an account: {e}");
            }
            set_home(m, at);
        }
    }
    /// A new one is empty: he signs in to it by himself, in the window of the program.
    pub async fn add_account(&self, m: Who, name: &str) -> Told<()> {
        need(home_name(m).is_some(), "برنامج هذا العضو ما يدعم أكثر من حساب.")?;
        let id = self.act(|r| r.add_account(m, name))?;
        self.use_account(m, Some(&id)).await
    }
    pub async fn use_account(&self, m: Who, id: Option<&str>) -> Told<()> {
        self.act(|r| r.use_account(m, id))?;
        self.seat_accounts();
        // what was known is about the other one
        crate::lock(&self.0.left).shift_remove(&m);
        self.tell(Event::Status);
        self.refresh_status().await;
        self.read_usage(m).await;
        if self.status().get(&m).is_some_and(|s| s.ready) {
            self.act(|r| r.back_to_work(m));
        }
        Ok(())
    }
    /// Its sign-in goes from this computer with its folder. The account itself stays at its service.
    pub async fn drop_account(&self, m: Who, id: &str) -> Told<()> {
        need(self.see(|r| r.set.accounts.iter().any(|a| a.id == id && a.who == m)), "هذا الحساب غير موجود.")?;
        let on = self.see(|r| r.set.account.get(&m).is_some_and(|x| x == id));
        if on {
            self.use_account(m, None).await?;
        }
        self.act(|r| r.drop_account(id));
        if let Err(e) = std::fs::remove_dir_all(self.account_at(id))
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::error!("the folder of an account stays: {e}");
            return Err(batriq_core::errors::UserError::new(
                "انحذف من القائمة، لكن مجلده بقي لأن برنامجه يستعمله. أغلقه ثم احذف المجلد.",
            ));
        }
        Ok(())
    }
}
