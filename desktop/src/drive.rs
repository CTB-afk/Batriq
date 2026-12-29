//! The presses of handing a project over whole. The engine decides what may be done; this passes on what he chose.
use crate::desk::{Desk, Done};
use crate::pages::drive::{
    ASKS, AVOID, COST, Driving, LIKE, LOGO, MINUTES, NAME, PART, ROUNDS, TEXT, kinds_of, last, own_key,
};
use crate::{say, told};
use batriq_core::drive::{KINDS, LEVELS, LOOKS, Orders, SAYS, visual};
use batriq_engine::{NewTask, TaskAct};

impl Desk {
    fn driving<T>(&self, f: impl FnOnce(&mut Driving) -> T) -> T {
        let mut ui = self.ui();
        // a new project has no number yet
        let room = if ui.path.get(1).is_some_and(|p| p == "new") { String::new() } else { ui.room.clone() };
        if ui.drive.room != room || ui.drive.orders.level.is_empty() {
            ui.drive = Driving { room, orders: Orders::fresh(), ..Default::default() };
        }
        f(&mut ui.drive)
    }
    /// What he chose and wrote, as the engine takes it.
    fn orders(&self, text: &str) -> Orders {
        let k = self.kept();
        let mut o = self.driving(|x| x.orders.clone());
        (o.part, o.like, o.avoid, o.logo) = (k.text(PART), k.text(LIKE), k.text(AVOID), k.text(LOGO));
        if !visual(&kinds_of(&o, text)) {
            o.look = String::new();
        }
        o
    }
    fn handed(&self) {
        self.kept().clean(&[TEXT, PART, LIKE, AVOID, LOGO]);
        self.ui().drive = Driving::default();
        self.goto("drive");
    }
    /// `p` are the parts of the press. None: it is none of these.
    pub(crate) async fn on_drive(&self, p: &[String]) -> Option<Done> {
        if !p.first()?.starts_with("drive-") {
            return None;
        }
        Some(self.do_drive(p).await)
    }
    async fn do_drive(&self, p: &[String]) -> Done {
        let (e, l, id) = (self.engine(), self.lang(), self.room());
        let at = |i: usize| p.get(i).map_or("", String::as_str);
        let n = |i: usize| at(i).parse::<usize>().unwrap_or(0);
        match at(0) {
            "drive-new" => {
                self.goto("drive/new");
                // what he had begun to write comes along
                let idea = self.kept().text(crate::pages::home::IDEA);
                if self.kept().text(TEXT).trim().is_empty() && !idea.trim().is_empty() {
                    self.kept().write(TEXT, &idea);
                }
            }
            "drive-open" => {
                let there = e.see(|r| r.get(&id).is_some_and(|r| last(r, "").is_some()));
                self.goto(if there { "drive" } else { "drive/edit" });
                if !there {
                    self.settled_look(&id);
                }
            }
            "drive-again" => {
                self.goto("drive/edit");
                self.settled_look(&id);
            }
            "drive-level" => self.driving(|x| x.orders.level = LEVELS[n(1).min(3)].into()),
            "drive-look" => self.driving(|x| x.orders.look = LOOKS[n(1).min(3)].into()),
            "drive-say" => self.driving(|x| x.orders.say = SAYS[n(1).min(2)].into()),
            "drive-minutes" => self.driving(|x| x.orders.minutes = MINUTES[n(1).min(4)]),
            "drive-asks" => self.driving(|x| x.orders.asks = ASKS[n(1).min(5)]),
            "drive-cost" => self.driving(|x| x.orders.cost = COST[n(1).min(4)]),
            "drive-rounds" => self.driving(|x| x.orders.rounds = ROUNDS[n(1).min(4)]),
            "drive-kind" => self.driving(|x| {
                x.orders.kind = n(1).checked_sub(1).and_then(|i| KINDS.get(i)).copied().unwrap_or("").into()
            }),
            "drive-run" => self.driving(|x| x.orders.run = at(1) == "on"),
            "drive-ways" => self.driving(|x| x.orders.ways = at(1) == "on"),
            "drive-sw" => self.driving(|x| {
                x.orders.off.retain(|k| k != at(1));
                if at(2) != "on" {
                    x.orders.off.push(at(1).into());
                }
            }),
            "drive-name" => self.driving(|x| x.naming = !x.naming),
            "drive-keep" => {
                let (o, name) = (self.orders(&self.kept().text(TEXT)), self.kept().text(NAME));
                self.told(e.act(|r| r.keep_preset(&name, o)))?;
                self.kept().clean(&[NAME]);
                self.driving(|x| x.naming = false);
                return told!(
                    self,
                    "Kept. You find it in “Your saved choices”.",
                    "انحفظت. تلقاها في «اختياراتك المحفوظة»."
                );
            }
            "drive-use" => {
                let Some(o) = e.see(|r| r.presets().iter().find(|x| x.id == at(1)).map(|x| x.orders.clone())) else {
                    return Ok(None);
                };
                let k = self.kept();
                k.write(LIKE, &o.like);
                k.write(AVOID, &o.avoid);
                self.driving(|x| x.orders = o);
                return told!(self, "These choices are set.", "انحطت الاختيارات.");
            }
            "drive-drop" => e.act(|r| r.drop_preset(at(1))),
            "drive-new-go" => {
                let text = self.kept().text(TEXT);
                if text.trim().is_empty() {
                    return Err(self.t("Write what you want first, even one line.", "اكتب وش تبي أولاً، ولو بسطر واحد."));
                }
                let o = self.orders(&text);
                self.begin_with(text, Some(o)).await?;
                self.handed();
            }
            "drive-go" => {
                let text = self.kept().text(TEXT);
                if text.trim().is_empty() {
                    return Err(self.t("Write what you want first, even one line.", "اكتب وش تبي أولاً، ولو بسطر واحد."));
                }
                let (drive, image) = (Some(self.orders(&text)), self.ui().image.clone());
                self.told(e.act(|r| r.add_task(&id, NewTask { text, image, drive, ..Default::default() })))?;
                self.ui().image = None;
                self.handed();
            }
            "drive-edit" => {
                let o = e.see(|r| last(r.get(&id)?, at(1))?.drive.as_ref().map(|d| d.orders.clone()));
                let Some(o) = o else { return Ok(None) };
                let k = self.kept();
                for (key, v) in [(PART, &o.part), (LIKE, &o.like), (AVOID, &o.avoid), (LOGO, &o.logo)] {
                    k.write(key, v);
                }
                self.ui().drive = Driving { room: id, orders: o, task: Some(at(1).into()), naming: false };
            }
            "drive-same" => self.driving(|x| x.task = None),
            "drive-set" => {
                let (o, k) = (self.driving(|x| x.orders.clone()), self.kept());
                let o =
                    Orders { part: k.text(PART), like: k.text(LIKE), avoid: k.text(AVOID), logo: k.text(LOGO), ..o };
                self.task(at(1), TaskAct::Orders(Box::new(o)))?;
                k.clean(&[PART, LIKE, AVOID, LOGO]);
                self.driving(|x| x.task = None);
            }
            "drive-allow" => {
                let o = e.see(|r| last(r.get(&id)?, at(1))?.drive.as_ref().map(|d| d.orders.clone()));
                let Some(o) = o else { return Ok(None) };
                self.task(at(1), TaskAct::Orders(Box::new(Orders { run: true, ..o })))?;
                self.ui().over = None;
            }
            "drive-pick" => self.task(at(1), TaskAct::Decide { id: at(2).into(), pick: at(3).into() })?,
            "drive-own" => {
                let k = own_key(at(1), at(2));
                self.task(at(1), TaskAct::Decide { id: at(2).into(), pick: self.kept().text(&k) })?;
                self.kept().clean(&[&k]);
            }
            "drive-give" => {
                let (asks, minutes, cost) = (n(2) as u32, n(3) as i64, n(4) as f64);
                self.task(at(1), TaskAct::More { asks, minutes, cost })?;
            }
            "drive-vouch" => self.task(at(1), TaskAct::Vouch(n(2) as u32))?,
            "drive-walk" => {
                self.told(e.act(|r| r.walk_now(&id, at(1))))?;
                return told!(self, "They try the list on a copy now.", "يجرّبون القائمة على نسخة الآن.");
            }
            "drive-offer" => {
                let x = e.see(|r| last(r.get(&id)?, at(1))?.drive.as_ref()?.offers.get(n(2)).cloned());
                let Some(x) = x else { return Ok(None) };
                self.goto("room");
                self.write_box(Some(say!(l, "Do this too: {x}", "نفّذوا هذا أيضاً: {x}")));
                return told!(self, "Look at the request, then press “Do it”.", "راجع الطلب، ثم اضغط «نفّذوا».");
            }
            "drive-files" | "drive-diff" => {
                self.goto("room");
                self.ui().tab = 3;
                self.show_plan();
            }
            _ => {}
        }
        Ok(None)
    }
    /// A project that already has files has a look of its own: they follow it unless he says otherwise.
    fn settled_look(&self, id: &str) {
        let some =
            self.engine().see(|r| r.get(id).is_some_and(|r| r.tasks.iter().any(|t| t.goals.iter().any(|g| g.done()))));
        if some {
            self.driving(|x| x.orders.look = "own".into());
        }
    }
}
