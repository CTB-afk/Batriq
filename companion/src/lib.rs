//! The screens of the phone, filled from what the computer said last. The phone decides nothing: it shows, and passes on one press at a time.
mod kept;
mod link;
use kept::Store;
use link::{Do, Ev, Why};
use batriq_remote::{Ask, Home, News, Now, Page, Wish};
use slint::{ComponentHandle, Image, ModelRc, SharedPixelBuffer, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

slint::include_modules!();

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
/// A name for one press.
fn fresh() -> String {
    batriq_remote::wire::new_keys().map_or_else(|_| now().to_string(), |k| batriq_remote::wire::hex(&k.open[..12]))
}
fn model<T: Clone + 'static>(l: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(l))
}
/// A request he saw: while it is open, and after it.
struct Seen {
    w: Wish,
    /// Why it cannot be answered any more. Empty while it can.
    over: String,
    busy: bool,
}
#[derive(Default)]
struct State {
    ar: bool,
    on: bool,
    /// How far the clock of the computer is from this one.
    drift: i64,
    seen_at: i64,
    home: Home,
    wishes: Vec<Seen>,
    page: Option<Page>,
    room: String,
    pictures: HashMap<String, Image>,
    asked: Vec<String>,
    says: String,
    says_until: i64,
}
impl State {
    fn t(&self, ar: &str, en: &str) -> String {
        if self.ar { ar.into() } else { en.into() }
    }
    fn there(&self) -> i64 {
        now() + self.drift
    }
    fn say(&mut self, text: String) {
        (self.says, self.says_until) = (text, now() + 8000);
    }
    /// Minutes, in the words of the language.
    fn minutes(&self, ms: i64) -> String {
        let m = (ms / 60_000).max(0);
        match (self.ar, m) {
            (true, 0) => "أقل من دقيقة".into(),
            (true, 1) => "دقيقة".into(),
            (true, 2) => "دقيقتين".into(),
            (true, 3..=10) => format!("{m} دقائق"),
            (true, _) => format!("{m} دقيقة"),
            (false, 0) => "less than a minute".into(),
            (false, 1) => "1 minute".into(),
            (false, _) => format!("{m} minutes"),
        }
    }
    fn renews(&self, h: i64) -> String {
        match h {
            0 => self.t("تتجدد خلال ساعة", "Renews within the hour"),
            1..=47 => self.t(&format!("تتجدد بعد حوالي {h} س"), &format!("Renews in about {h} h")),
            _ => self.t(&format!("تتجدد بعد حوالي {} يوماً", h / 24), &format!("Renews in about {} days", h / 24)),
        }
    }
    fn ago(&self, at: i64) -> String {
        let ms = self.there() - at;
        let (h, d) = (ms / 3_600_000, ms / 86_400_000);
        if at == 0 {
            String::new()
        } else if ms < 60_000 {
            self.t("الآن", "now")
        } else if h < 1 {
            let m = self.minutes(ms);
            self.t(&format!("قبل {m}"), &format!("{m} ago"))
        } else if d < 1 {
            self.t(&format!("قبل {h} س"), &format!("{h} h ago"))
        } else {
            self.t(&format!("قبل {d} ي"), &format!("{d} d ago"))
        }
    }
    fn note(&self, c: &batriq_remote::Card) -> String {
        let steps = if c.total > 0 {
            self.t(&format!(" · {} من {}", c.done, c.total), &format!(" · {} of {}", c.done, c.total))
        } else {
            String::new()
        };
        let ended = c.total > 0 && c.done == c.total;
        let how = match c.now {
            Now::Working => self.t("يشتغلون", "At work"),
            Now::Yours => self.t("ينتظرك", "Waits for you"),
            Now::Later => self.t("متوقف مؤقتاً", "Paused"),
            Now::Quiet if ended => self.t("خلص", "Done"),
            Now::Quiet => self.t("هادئ", "Quiet"),
        };
        if ended && c.now == Now::Quiet { how } else { how + &steps }
    }
    fn heard(&mut self, h: Home) {
        self.drift = h.at - now();
        self.seen_at = now();
        self.wishes.retain(|s| !s.over.is_empty() || h.wishes.iter().any(|w| w.id == s.w.id));
        for w in &h.wishes {
            match self.wishes.iter_mut().find(|s| s.w.id == w.id && s.over.is_empty()) {
                Some(s) => s.w = w.clone(),
                None => self.wishes.insert(0, Seen { w: w.clone(), over: String::new(), busy: false }),
            }
        }
        self.home = h;
    }
    /// It ended without him: the card stays to be read, and says why nothing can be pressed.
    fn end(&mut self, id: &str, why: String) {
        if let Some(s) = self.wishes.iter_mut().find(|s| s.w.id == id && s.over.is_empty()) {
            (s.over, s.busy) = (why, false);
        }
        // what waits comes first, and of what is over only the last few stay
        self.wishes.sort_by_key(|s| !s.over.is_empty());
        self.wishes.truncate(20);
    }
    fn news(&mut self, n: &News) {
        let t = &n.title;
        match n.kind.as_str() {
            "over" => {
                // his own answer ends it too, and that was said already
                if self.wishes.iter().any(|s| s.w.id == n.wish && s.over.is_empty() && !s.busy) {
                    let why = self.t("انتهى الطلب قبل ما ترد.", "It ended before you answered.");
                    self.end(&n.wish, why);
                }
            }
            "wish" => self.say(self.t(&format!("«{t}» ينتظر ردك."), &format!("“{t}” waits for your answer."))),
            "done" => self.say(self.t(&format!("خلص «{t}»."), &format!("“{t}” is done."))),
            _ => self.say(self.t(&format!("توقف العمل في «{t}»."), &format!("Work stopped in “{t}”."))),
        }
    }
    fn ask_of(&self, w: &Wish) -> String {
        let who = &w.who;
        let (ar, en) = match w.op.as_str() {
            "write" => ("يبي يكتب في المشروع", "wants to write in the project"),
            "commands" => ("يبي يشغّل أمراً على الكمبيوتر", "wants to run a command on the computer"),
            "web" => ("يبي يستخدم الإنترنت", "wants to use the internet"),
            "tool" => ("يبي يستخدم أداة", "wants to use a tool"),
            "plan" => return self.t("الخطة جاهزة وتنتظر موافقتك", "The plan is ready and waits for your yes"),
            _ => ("يطلب إذنك", "asks for your leave"),
        };
        // the mark in front keeps a line that begins with a Latin name going from the right
        self.t(&format!("\u{200f}{who} {ar}"), &format!("{who} {en}"))
    }
    fn draw(&self, ui: &Phone) {
        ui.global::<T>().set_ar(self.ar);
        ui.set_on(self.on);
        let last = self.ago(self.seen_at + self.drift);
        ui.set_seen(if self.seen_at == 0 {
            SharedString::new()
        } else {
            self.t(&format!("آخر تحديث {last}."), &format!("Last update {last}.")).into()
        });
        ui.set_says(self.says.as_str().into());
        let may = |r: &str| self.home.rights.iter().any(|x| x == r);
        ui.set_may_write(may("write"));
        ui.set_may_answer(may("answer"));
        ui.set_may_stop(may("stop"));
        let sign = |n: Now, ended: bool| match n {
            Now::Working => "on",
            Now::Yours => "you",
            Now::Later => "",
            Now::Quiet => {
                if ended {
                    "ok"
                } else {
                    ""
                }
            }
        };
        ui.set_cards(model(
            self.home
                .cards
                .iter()
                .map(|c| CardUi {
                    id: c.id.as_str().into(),
                    title: c.title.as_str().into(),
                    note: self.note(c).into(),
                    sign: sign(c.now, c.total > 0 && c.done == c.total).into(),
                    part: 0.0,
                })
                .collect(),
        ));
        let (at, mut waiting) = (self.there(), 0);
        let l = self.wishes.iter().map(|s| {
            let late = s.w.until <= at;
            let open = s.over.is_empty() && !late;
            waiting += i32::from(open);
            let left = self.minutes(s.w.until - at);
            WishUi {
                id: s.w.id.as_str().into(),
                title: s.w.title.as_str().into(),
                ask: self.ask_of(&s.w).into(),
                what: s.w.what.as_str().into(),
                file: s.w.file.as_str().into(),
                note: s.w.note.as_str().into(),
                left: self
                    .t(&format!("لهذا الطلب فقط · صالح {left}"), &format!("For this request only · good for {left}"))
                    .into(),
                open,
                busy: s.busy,
                over: if !s.over.is_empty() {
                    s.over.as_str().into()
                } else if late {
                    self.t(
                        "انتهت صلاحيته على الجوال. حدّث الطلبات عشان ترد.",
                        "It ran out on the phone. Refresh the requests to answer.",
                    )
                    .into()
                } else {
                    SharedString::new()
                },
            }
        });
        ui.set_wishes(model(l.collect()));
        ui.set_waiting(waiting);
        ui.set_quotas(model(
            self.home
                .quotas
                .iter()
                .map(|q| QuotaUi {
                    who: q.who.as_str().into(),
                    name: q.name.as_str().into(),
                    left: q.left as i32,
                    note: if q.back > at {
                        let h = (q.back - at) / 3_600_000;
                        self.renews(h).into()
                    } else {
                        SharedString::new()
                    },
                })
                .collect(),
        ));
        let Some(p) = &self.page else { return };
        ui.set_page_title(p.card.title.as_str().into());
        ui.set_page_note(self.note(&p.card).into());
        ui.set_running(p.running);
        ui.set_goals(model(
            p.goals
                .iter()
                .map(|g| {
                    let (sign, note) = match g.state.as_str() {
                        "done" => ("ok", g.who.clone()),
                        "now" => {
                            ("on", self.t(&format!("\u{200f}{} يشتغل الآن", g.who), &format!("{} is at work", g.who)))
                        }
                        "bad" => ("you", self.t("يحتاج نظرك", "Needs your eyes")),
                        _ => ("", self.t("بعدها", "Next")),
                    };
                    GoalUi { title: g.title.as_str().into(), note: note.into(), sign: sign.into() }
                })
                .collect(),
        ));
        ui.set_shots(model(p.pictures.iter().filter_map(|n| self.pictures.get(n).cloned()).collect()));
        ui.set_lines(model(
            p.lines
                .iter()
                .map(|l| {
                    let pic = l.pictures.first().and_then(|n| self.pictures.get(n));
                    let name = match l.who.as_str() {
                        "user" => self.t("أنت", "You"),
                        "app" => self.t("التطبيق", "The app"),
                        _ => l.name.clone(),
                    };
                    LineUi {
                        name: name.into(),
                        who: l.who.as_str().into(),
                        text: l.text.as_str().into(),
                        at: self.ago(l.at).into(),
                        has_picture: pic.is_some(),
                        picture: pic.cloned().unwrap_or_default(),
                    }
                })
                .collect(),
        ));
    }
}
fn picture(b: &[u8]) -> Option<Image> {
    let p = image::load_from_memory(b).ok()?.into_rgba8();
    Some(Image::from_rgba8(SharedPixelBuffer::clone_from_slice(p.as_raw(), p.width(), p.height())))
}
fn why(s: &State, w: &Why) -> String {
    match w {
        Why::Address => s.t(
            "العنوان غير صحيح. اكتبه مثل ما هو ظاهر على الكمبيوتر.",
            "The address is not right. Write it as the computer shows it.",
        ),
        Why::Far => s.t(
            "ما وصلنا للكمبيوتر. تأكد أن الاثنين على نفس الشبكة وأن «جوالك» شغّال هناك.",
            "The computer was not reached. Check that both are on the same network and that “Your phone” is on there.",
        ),
        Why::Code => s.t(
            "الرمز غير صحيح أو انتهى. اطلب رمزاً جديداً من الكمبيوتر.",
            "The code is wrong or ran out. Get a new one on the computer.",
        ),
        Why::No => s.t("انرفض الاقتران من الكمبيوتر.", "It was refused on the computer."),
        Why::Late => s.t(
            "انتهى الوقت قبل ما تقبله على الكمبيوتر. جرّب برمز جديد.",
            "Time ran out before you accepted it on the computer. Try with a new code.",
        ),
        Why::Version(newer) => old(s, *newer),
        Why::Keep => s.t("ما قدرنا نحفظ الاقتران على هذا الجوال.", "The pairing could not be kept on this phone."),
    }
}
fn old(s: &State, newer: bool) -> String {
    if newer {
        s.t(
            "بطريق على الكمبيوتر أحدث. حدّث تطبيق الجوال.",
            "Batriq on the computer is newer. Update the app on the phone.",
        )
    } else {
        s.t(
            "تطبيق الجوال أحدث. حدّث بطريق على الكمبيوتر.",
            "The app on the phone is newer. Update Batriq on the computer.",
        )
    }
}

/// Opens the app and stays until it is closed.
pub fn run(data: PathBuf, kind: &'static str) -> Result<(), Box<dyn std::error::Error>> {
    let ui = Phone::new()?;
    let store = Store::new(&data);
    let kept = store.read();
    let state = Rc::new(RefCell::new(State { ar: kept.english != Some(true), ..Default::default() }));
    ui.set_phone_name(kept.name.as_str().into());
    ui.set_address(kept.at.as_str().into());
    ui.set_screen(if kept.paired() { Screen::Main } else { Screen::Join });
    state.borrow().draw(&ui);
    // another phone's size and look, when it is tried on the computer: "360x640 dark"
    if let Some(look) = std::env::var("COMPANION_LOOK").ok().filter(|_| kind == "windows") {
        if let Some((w, h)) = look
            .split(' ')
            .find_map(|x| x.split_once('x'))
            .and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?)))
        {
            ui.window().set_size(slint::LogicalSize::new(w, h));
        }
        if look.contains("dark") {
            ui.global::<T>().set_dark(true);
        }
    }

    let (press, hear) = unbounded_channel::<Do>();
    let (say, mut said) = unbounded_channel::<Ev>();
    std::thread::Builder::new().name("link".into()).spawn(move || {
        if let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
            rt.block_on(link::run(store, kind, hear, move |e| drop(say.send(e))));
        }
    })?;
    listen(&ui, &state, &press, data);

    let (w, st, p) = (ui.as_weak(), state.clone(), press.clone());
    slint::spawn_local(async move {
        while let Some(e) = said.recv().await {
            let Some(ui) = w.upgrade() else { return };
            on(&ui, &mut st.borrow_mut(), &p, e);
        }
    })?;
    // the time left goes on without anybody saying so
    let tick = Timer::default();
    let (w, st) = (ui.as_weak(), state);
    tick.start(TimerMode::Repeated, Duration::from_secs(5), move || {
        if let (Some(ui), Ok(mut s)) = (w.upgrade(), st.try_borrow_mut()) {
            if s.says_until < now() && ui.get_screen() == Screen::Main {
                s.says.clear();
            }
            s.draw(&ui);
        }
    });
    ui.run()?;
    Ok(())
}
fn on(ui: &Phone, s: &mut State, press: &UnboundedSender<Do>, e: Ev) {
    let ask = |a: Ask| drop(press.send(Do::Ask(a)));
    match e {
        Ev::Digits(d) => {
            ui.set_digits(d.into());
            ui.set_screen(Screen::Wait);
        }
        Ev::Paired => {
            s.says.clear();
            ui.set_busy(false);
            ui.set_code("".into());
            ui.set_screen(Screen::Main);
        }
        Ev::NotPaired(w) => {
            s.says = why(s, &w);
            ui.set_busy(false);
            ui.set_screen(Screen::Join);
        }
        Ev::On => {
            s.on = true;
            ui.set_screen(Screen::Main);
        }
        Ev::Off => s.on = false,
        Ev::Old(newer) => {
            ui.set_old_note(old(s, newer).into());
            ui.set_screen(Screen::Old);
        }
        Ev::Gone => {
            *s = State { ar: s.ar, ..Default::default() };
            ui.set_room("".into());
            ui.set_tab(0);
            ui.set_lines(ModelRc::default());
            ui.set_goals(ModelRc::default());
            ui.set_shots(ModelRc::default());
            ui.set_screen(Screen::Gone);
        }
        Ev::Home(h) => {
            s.heard(h);
            if !s.room.is_empty() {
                ask(Ask::Room { id: s.room.clone() });
            }
        }
        Ev::Page(p) if p.card.id == s.room => {
            for n in p.pictures.iter().chain(p.lines.iter().flat_map(|l| &l.pictures)) {
                if !s.pictures.contains_key(n) && !s.asked.contains(n) {
                    s.asked.push(n.clone());
                    ask(Ask::Picture { room: s.room.clone(), name: n.clone() });
                }
            }
            s.page = Some(p);
        }
        Ev::Page(_) => {}
        Ev::Picture(name, b) => {
            if let Some(i) = picture(&b) {
                s.pictures.insert(name, i);
            }
        }
        // what he looks at already is not told again
        Ev::News(n) if n.kind == "wish" && ui.get_room().is_empty() && ui.get_tab() == 1 => {}
        Ev::News(n) => s.news(&n),
        Ev::Done(a, n) => match a {
            Ask::Answer { wish, yes, .. } => {
                let text = if yes {
                    s.t("سمحت، ووصلهم.", "You allowed it, and they know.")
                } else {
                    s.t("رفضت، ووصلهم.", "You refused, and they know.")
                };
                s.end(&wish, text);
            }
            Ask::Stop { .. } if n == 0 => s.say(s.t("ما كان فيه شيء يشتغل.", "Nothing was at work.")),
            Ask::Stop { .. } => s.say(s.t("توقفت المهمة.", "The task was stopped.")),
            Ask::StopAll { .. } if n == 0 => s.say(s.t("ما كان فيه شيء يشتغل.", "Nothing was at work.")),
            Ask::StopAll { .. } => {
                s.say(s.t(&format!("أوقفنا كل شيء ({n})."), &format!("Everything was stopped ({n}).")))
            }
            Ask::Say { .. } => s.say(s.t("وصلهم.", "They have it.")),
            _ => {}
        },
        Ev::No(a, ar, en) => {
            let text = if s.ar { ar } else { en };
            match a {
                Ask::Answer { wish, .. } => {
                    s.end(&wish, text);
                    ask(Ask::Home { renew: false });
                }
                Ask::Picture { name, .. } => s.asked.retain(|n| *n != name),
                _ => s.say(text),
            }
        }
    }
    s.draw(ui);
}
fn listen(ui: &Phone, state: &Rc<RefCell<State>>, press: &UnboundedSender<Do>, data: PathBuf) {
    let with = |f: Box<dyn Fn(&Phone, &mut State, &UnboundedSender<Do>)>| {
        let (w, st, p) = (ui.as_weak(), state.clone(), press.clone());
        move || {
            if let Some(ui) = w.upgrade() {
                f(&ui, &mut st.borrow_mut(), &p);
                st.borrow().draw(&ui);
            }
        }
    };
    ui.on_pair(with(Box::new(|ui, s, p| {
        s.says.clear();
        ui.set_busy(true);
        let _ = p.send(Do::Pair {
            at: ui.get_address().into(),
            code: ui.get_code().into(),
            name: ui.get_phone_name().into(),
        });
    })));
    ui.on_cancel(with(Box::new(|ui, _, p| {
        let _ = p.send(Do::Cancel);
        ui.set_busy(false);
        ui.set_screen(Screen::Join);
    })));
    ui.on_again(with(Box::new(|ui, _, p| {
        if ui.get_screen() == Screen::Old {
            let _ = p.send(Do::Again);
        } else {
            ui.set_screen(Screen::Join);
        }
    })));
    ui.on_refresh(with(Box::new(|_, s, p| {
        s.wishes.retain(|w| w.over.is_empty());
        let _ = p.send(Do::Again);
    })));
    ui.on_hush(with(Box::new(|_, s, _| s.says.clear())));
    ui.on_leave(with(Box::new(|_, _, p| drop(p.send(Do::Ask(Ask::Leave))))));
    ui.on_stop(with(Box::new(|_, s, p| {
        let _ = p.send(Do::Ask(Ask::Stop { room: s.room.clone(), key: fresh() }));
        s.say(if s.on {
            s.t("نوقفها…", "Stopping it…")
        } else {
            s.t("ما فيه اتصال. نوقفها أول ما يرجع.", "No connection. It is stopped as soon as it is back.")
        });
    })));
    ui.on_stop_all(with(Box::new(|_, s, p| {
        let _ = p.send(Do::Ask(Ask::StopAll { key: fresh() }));
        s.say(if s.on {
            s.t("نوقف كل شيء…", "Stopping everything…")
        } else {
            s.t("ما فيه اتصال. نوقفهم أول ما يرجع.", "No connection. They are stopped as soon as it is back.")
        });
    })));
    ui.on_send(with(Box::new(|ui, s, p| {
        let text = ui.get_draft().trim().to_string();
        if text.is_empty() {
            return;
        }
        let _ = p.send(Do::Ask(Ask::Say { room: s.room.clone(), text, key: fresh() }));
        ui.set_draft("".into());
        ui.set_part(1);
        if !s.on {
            s.say(s.t("ما فيه اتصال. ترسل أول ما يرجع.", "No connection. It is sent as soon as it is back."));
        }
    })));
    let (w, st, p) = (ui.as_weak(), state.clone(), press.clone());
    ui.on_open(move |id| {
        let Some(ui) = w.upgrade() else { return };
        let mut s = st.borrow_mut();
        if s.room != id.as_str() {
            s.room = id.to_string();
            (s.page, s.asked) = (None, vec![]);
            s.pictures.clear();
            for c in s.home.cards.iter().filter(|c| c.id == id.as_str()) {
                ui.set_page_title(c.title.as_str().into());
            }
            ui.set_lines(ModelRc::default());
            ui.set_goals(ModelRc::default());
            ui.set_shots(ModelRc::default());
            ui.set_running(false);
        }
        ui.set_sure("".into());
        ui.set_part(0);
        ui.set_room(id.clone());
        let _ = p.send(Do::Ask(Ask::Room { id: id.into() }));
    });
    let (w, st, p) = (ui.as_weak(), state.clone(), press.clone());
    ui.on_answer(move |id, yes| {
        let Some(ui) = w.upgrade() else { return };
        let mut s = st.borrow_mut();
        // one press is one answer, however often the finger comes down
        if let Some(x) = s.wishes.iter_mut().find(|x| x.w.id == id.as_str() && x.over.is_empty() && !x.busy) {
            x.busy = true;
            let _ = p.send(Do::Ask(Ask::Answer {
                room: x.w.room.clone(),
                wish: x.w.id.clone(),
                mark: x.w.mark.clone(),
                yes,
                key: fresh(),
            }));
        }
        s.draw(&ui);
    });
    let (w, st) = (ui.as_weak(), state.clone());
    ui.on_speak(move |english| {
        let Some(ui) = w.upgrade() else { return };
        let mut s = st.borrow_mut();
        s.ar = !english;
        s.says.clear();
        let store = Store::new(&data);
        let mut k = store.read();
        k.english = Some(english);
        let _ = store.write(&k);
        s.draw(&ui);
    });
}
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    let data = app.internal_data_path().unwrap_or_default();
    if slint::android::init(app).is_ok() {
        let _ = run(data, "android");
    }
}
/// Called by the small Xcode project in `ios/`, with the folder that belongs to the app.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn companion_main() {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let _ = run(home.join("Library/Application Support"), "ios");
}
