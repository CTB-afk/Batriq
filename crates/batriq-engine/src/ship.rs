//! Getting a project ready to be handed over. He sees the plan, presses once, and that one time its code runs, on a copy.
//! What it wrote for the project goes in only when all of it passed, with a point to go back to. Nothing is sent anywhere.
use crate::*;
use batriq_core::errors::need;
use batriq_core::model::{Op, Rule};
use batriq_core::project::inside;
use batriq_core::secrets;
use batriq_core::ship::{self, Check, KEYS, Ship, Step, Wants};
use batriq_core::text::brief;
use batriq_system::ship::{Order, Plan, Shipped, plan_of};
use serde::Serialize;

/// So many are remembered. Their packages stay where they are.
const MOST: usize = 12;

/// What he sees before anything happens.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Before {
    #[serde(skip)]
    pub plan: Plan,
    /// What was done since the last one, a line each.
    pub done: Vec<String>,
    /// Why it cannot begin now.
    pub no: Option<String>,
}
fn new_work(room: &Room) -> Vec<&Task> {
    let old: Vec<&String> = room.ships.iter().filter(|s| s.good()).flat_map(|s| &s.tasks).collect();
    let done = |t: &&Task| t.status == TaskState::Done && t.mode.is_empty() && !old.contains(&&t.id);
    room.tasks.iter().filter(done).collect()
}
pub(crate) fn running(room: &Room) -> Option<&Ship> {
    room.ships.iter().find(|s| s.state == Step::Run)
}
/// The app was closed on it.
pub(crate) fn cut_off(room: &mut Room) {
    for s in room.ships.iter_mut().filter(|s| s.state == Step::Run) {
        s.stopped = true;
        s.close();
    }
}
impl Rooms {
    pub fn before_ship(&self, id: &str) -> Told<Before> {
        let room = self.get(id).ok_or_else(|| UserError::new("هذا المجلس غير موجود."))?;
        let root = self.base(room)?;
        let plan = plan_of(&root);
        let no = self.no_ship(room).or_else(|| plan.empty.then(|| "ما فيه ملفات تتسلّم بعد.".to_string()));
        Ok(Before { done: new_work(room).iter().map(|t| brief(&secrets::hide(&t.text).0, 160)).collect(), plan, no })
    }
    /// The folder with a package that was made, while it is there.
    pub fn delivery(&self, id: &str, ship: &str) -> Option<PathBuf> {
        let room = self.get(id)?;
        let x = room.ships.iter().find(|x| x.id == ship && x.good())?;
        let at = self.dir(room, &x.folder);
        at.join(&x.parcel.as_ref()?.file).is_file().then_some(at)
    }
    /// What he keeps from the members does not go to others either.
    pub fn kept_out(&self, id: &str) -> Vec<String> {
        self.get(id).map_or(vec![], |r| self.withheld(r))
    }
    fn no_ship(&self, room: &Room) -> Option<String> {
        let never = room.rights.rules.get(&Op::Commands) == Some(&Rule::Never);
        if room.rights.read_only || never {
            Some("صلاحيات المشروع تمنع تشغيل الأوامر.".into())
        } else if room.rights.shut {
            Some("المشروع في الوضع المعزول، وتجهيزه يشغّل كوده خارج العزل. راجعه أولاً ثم ألغ الوضع من صلاحياته.".into())
        } else if self.busy_here(room) {
            Some("الفريق يعمل الآن. جهّزها بعد أن ينتهوا.".into())
        } else {
            running(room).map(|_| "التجهيز شغّال الآن.".into())
        }
    }
    /// He saw the plan and lets it run, this once.
    pub fn ship(&mut self, id: &str, wants: Wants) -> Told<String> {
        self.go(id, |s, room| {
            if let Some(no) = s.no_ship(room) {
                return Err(UserError::new(no).into());
            }
            let root = s.base(room)?;
            let plan = plan_of(&root);
            need(!plan.empty, "ما فيه ملفات تتسلّم بعد.")?;
            need(plan.mark == wants.mark, "تغيّرت ملفات البناء أو الاختبارات بعد ما شفت الخطة. راجعها وابدأ من جديد.")?;
            let l = new_work(room);
            let done: Vec<String> = l.iter().map(|t| brief(&secrets::hide(&t.text).0, 160)).collect();
            let tasks: Vec<String> = l.iter().map(|t| t.id.clone()).collect();
            let asked = room.tasks.iter().find(|t| t.mode.is_empty()).map_or(String::new(), |t| t.text.clone());
            let version = ship::next(&plan.was, if plan.was.is_empty() { "same" } else { &wants.bump });
            // one that is there is his, and is not written over
            let folder = (1..)
                .map(|n| if n == 1 { format!("deliveries/{version}") } else { format!("deliveries/{version}-{n}") })
                .find(|f| !s.dir(room, f).exists())
                .unwrap_or_default();
            let to = s.dir(room, &folder);
            std::fs::create_dir_all(&to).map_err(broke)?;
            let new = Ship {
                id: fresh(),
                at: now(),
                was: plan.was,
                version,
                state: Step::Run,
                checks: KEYS.iter().map(|k| Check::new(k, Step::Wait, "", vec![])).collect(),
                folder,
                tasks,
                wants: wants.clone(),
                ..Default::default()
            };
            let ship = new.id.clone();
            s.running.insert(ship.clone());
            s.deed(room, None, "ship", &new.version, "", None, None);
            room.ships.push(new);
            let most = room.ships.len().saturating_sub(MOST);
            room.ships.drain(..most);
            s.out.push(Do::Ship {
                ship: ship.clone(),
                order: Box::new(Order {
                    root,
                    to,
                    name: room.title.clone(),
                    wants,
                    asked,
                    done,
                    day: now().chars().take(10).collect(),
                    blind: s.withheld(room),
                    stop: Default::default(),
                }),
            });
            s.save(room);
            Ok(ship)
        })
    }
    fn ship_room(&self, ship: &str) -> Option<String> {
        self.rooms.values().find(|r| r.ships.iter().any(|s| s.id == ship)).map(|r| r.id.clone())
    }
    /// One line of the list moved on.
    pub fn ship_step(&mut self, ship: &str, c: Check) {
        let Some(id) = self.ship_room(ship) else { return };
        self.with(&id, |s, room| {
            if let Some(x) = room.ships.iter_mut().find(|x| x.id == ship && x.state == Step::Run) {
                x.put(c);
                s.save(room);
            }
        });
        self.settle();
    }
    pub fn stop_ship(&mut self, id: &str) -> Told<()> {
        self.go(id, |s, room| {
            if let Some(x) = running(room).map(|x| x.id.clone()) {
                s.abort(&x);
            }
            Ok(())
        })
    }
    /// It ended, one way or another.
    pub fn shipped(&mut self, ship: &str, r: Result<Shipped, String>) {
        self.running.remove(ship);
        let Some(id) = self.ship_room(ship) else { return };
        self.with(&id, |s, room| {
            let Some(at) = room.ships.iter().position(|x| x.id == ship) else { return };
            if room.ships[at].state != Step::Run {
                return;
            }
            let (mut x, wrote) = match r {
                Ok(o) => (o.ship, o.wrote),
                Err(e) => {
                    let mut x = room.ships[at].clone();
                    x.put(Check::new("build", Step::Bad, e, vec![]));
                    x.close();
                    (x, vec![])
                }
            };
            let old = &room.ships[at];
            (x.id, x.at, x.folder, x.tasks) = (old.id.clone(), now(), old.folder.clone(), old.tasks.clone());
            let folder = s.dir(room, &x.folder);
            let mut late = vec![];
            if x.good() && !wrote.is_empty() {
                let root = s.place(room);
                if let Err(e) = s.point(room, "ship", &x.version, None) {
                    e.log();
                }
                for w in wrote {
                    let now = std::fs::read_to_string(root.join(&w.file)).ok();
                    // he or somebody else changed it meanwhile: theirs stays
                    let ok = now == w.was
                        && inside(&root, &w.file).is_some()
                        && write(&root.join(&w.file), w.now.as_bytes()).is_ok();
                    if ok { x.wrote.push(w.file) } else { late.push(w.file) }
                }
            }
            if !late.is_empty() {
                x.put(Check::new(
                    "docs",
                    Step::Note,
                    "ملفات تغيّرت أثناء التجهيز، فبقيت في المشروع كما هي. نسختها الجديدة داخل الحزمة.",
                    late,
                ));
                x.close();
            }
            if let (true, Some(p)) = (x.good(), &x.parcel) {
                let lines: Vec<String> = room
                    .tasks
                    .iter()
                    .filter(|t| x.tasks.contains(&t.id))
                    .map(|t| brief(&secrets::hide(&t.text).0, 160))
                    .collect();
                for (f, t) in [
                    ("REPORT.md", ship::report(&room.title, &x)),
                    ("PULL_REQUEST.md", ship::pull_words(&room.title, &x, &lines)),
                    ("SHA256SUMS.txt", format!("{}  {}\n", p.sum, p.file)),
                ] {
                    if let Err(e) = write(&folder.join(f), t.as_bytes()) {
                        e.log();
                    }
                }
            } else {
                // empty by now, or something is in it and it stays
                let _ = std::fs::remove_dir(&folder);
            }
            let text = match (x.good(), x.stopped) {
                (true, _) => format!("جهّزنا الإصدار {} للتسليم. الحزمة على جهازك، وما انرفع شيء.", x.version),
                (_, true) => format!("أوقفت تجهيز الإصدار {}. ما انعملت حزمة.", x.version),
                _ => format!(
                    "ما تجهّز الإصدار {}: {}",
                    x.version,
                    x.checks.iter().find(|c| c.step == Step::Bad).map_or("", |c| &c.note)
                ),
            };
            let (version, good) = (x.version.clone(), x.good());
            room.ships[at] = x;
            if !room.ships[at].stopped {
                s.deed(room, Some(Who::App), "shipped", &version, "", None, Some(good));
            }
            s.say(room, Who::App, text, Value::Null);
            s.save(room);
        });
        self.settle();
    }
}
