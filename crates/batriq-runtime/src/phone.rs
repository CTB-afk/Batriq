//! The door for his phone. It is shut until he opens it, listens on his own network only, and lets in who he accepted here.
//! Nothing is opened to the internet, no router is asked for anything, and a phone gets no file, no command and no key.
use crate::{Engine, Event, lock};
use batriq_core::errors::{Told, UserError, need};
use batriq_core::when::now_ms;
use batriq_engine::Rooms;
use batriq_remote::wire::{self, Fault, Keys, Met, Way, hex, unhex};
use batriq_remote::{Ask, Back, Hello, News, Now, Out, PAIR_FOR, Req, Right, TRIES, Verdict, tidy};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, mpsc, oneshot};
use tokio_util::sync::CancellationToken;

const KEY: &str = "phone";
/// So many talks at once, and so long one may say nothing.
const AT_ONCE: usize = 12;
const QUIET: Duration = Duration::from_secs(90);
/// So many things a phone may ask in a minute.
const PER_MINUTE: usize = 240;
const LOCAL: &str = "الوضع المحلي شغّال، فالاتصال بالجوال مقفل.";
const CLOSED: &str = "شغّل الاتصال بالجوال أولاً.";
/// The words of a refusal in English. The app has them, this crate does not.
pub type Words = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// A phone that has the code and waits for his yes on this computer.
#[derive(Debug, Clone, PartialEq)]
pub struct Knock {
    pub hello: Hello,
    pub digits: String,
}
/// What the page about the phone shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PhoneState {
    /// Where it listens now.
    pub at: Option<SocketAddr>,
    /// Why it does not, although he switched it on.
    pub fault: Option<String>,
    /// The code, and until when it is good.
    pub code: Option<(String, i64)>,
    pub knock: Option<Knock>,
    /// Which phones are connected now.
    pub on: Vec<String>,
}
struct Code {
    text: String,
    until: Instant,
    until_ms: i64,
    tries: u32,
}
#[derive(Default)]
pub(crate) struct Door {
    at: Option<SocketAddr>,
    fault: Option<String>,
    stop: Option<CancellationToken>,
    code: Option<Code>,
    knock: Option<(Knock, oneshot::Sender<Option<Vec<Right>>>)>,
    on: HashMap<u64, (String, CancellationToken)>,
    next: u64,
}
/// The address of this computer on his own network. No packet is sent for it.
pub fn own_address() -> Option<IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    near(ip).then_some(ip)
}
/// This computer itself, or his own network. Everybody else is not even answered.
fn near(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_private() || v.is_loopback(),
        IpAddr::V6(v) => v.to_ipv4_mapped().map_or(v.is_loopback(), |v| v.is_private() || v.is_loopback()),
    }
}
impl Engine {
    fn phone_keys(&self) -> Told<Keys> {
        let broke = |e: &dyn std::fmt::Display| {
            tracing::error!("the key for the phone: {e}");
            UserError::new("ما قدرنا نحفظ مفتاح الاتصال على هذا الجهاز.")
        };
        if let Some((s, o)) = self.0.keys.get(KEY).and_then(|t| t.split_once(' ').map(|(a, b)| (unhex(a), unhex(b))))
            && let (Some(secret), Some(open)) = (s, o)
        {
            return Ok(Keys { secret, open });
        }
        let k = wire::new_keys().map_err(|e| broke(&e))?;
        self.0.keys.put(KEY, &format!("{} {}", hex(&k.secret), hex(&k.open))).map_err(|e| broke(&e))?;
        Ok(k)
    }
    pub fn phone_state(&self) -> PhoneState {
        let d = lock(&self.0.door);
        let mut on: Vec<String> = d.on.values().map(|x| x.0.clone()).collect();
        on.sort();
        on.dedup();
        PhoneState {
            at: d.at,
            fault: d.fault.clone(),
            code: d.code.as_ref().filter(|c| c.until > Instant::now()).map(|c| (c.text.clone(), c.until_ms)),
            knock: d.knock.as_ref().map(|k| k.0.clone()),
            on,
        }
    }
    /// Opens the door at this address. It is only opened by his press, or at a start when he left it open.
    pub async fn open_phone(&self, at: SocketAddr, words: Words) -> Told<SocketAddr> {
        need(self.may_leave().is_ok(), LOCAL)?;
        need(near(at.ip()), "ما لقينا شبكة خاصة على هذا الجهاز. اتصل بشبكة بيتك ثم جرّب.")?;
        self.shut_door();
        let keys = Arc::new(self.phone_keys()?);
        let l = match TcpListener::bind(at).await {
            Ok(l) => l,
            Err(e) => {
                tracing::warn!("the door for the phone: {e}");
                let why = "ما قدرنا نفتح الاتصال: المنفذ مستخدم أو ويندوز منعه.";
                lock(&self.0.door).fault = Some(why.into());
                self.tell(Event::Home);
                return Err(UserError::new(why));
            }
        };
        let at = l.local_addr().unwrap_or(at);
        let stop = self.0.over.child_token();
        {
            let mut d = lock(&self.0.door);
            (d.at, d.fault, d.stop) = (Some(at), None, Some(stop.clone()));
        }
        let me = self.clone();
        self.0.run.spawn(async move {
            let room = Arc::new(Semaphore::new(AT_ONCE));
            loop {
                let (s, from) = tokio::select! {
                    () = stop.cancelled() => return,
                    r = l.accept() => match r {
                        Ok(x) => x,
                        Err(e) => {
                            tracing::warn!("a phone could not connect: {e}");
                            tokio::time::sleep(Duration::from_millis(200)).await;
                            continue;
                        }
                    }
                };
                let (true, Ok(place)) = (near(from.ip()), room.clone().try_acquire_owned()) else { continue };
                let (me, keys, words, stop) = (me.clone(), keys.clone(), words.clone(), stop.clone());
                me.0.run.clone().spawn(async move {
                    let _place = place;
                    let r = tokio::select! {
                        () = stop.cancelled() => return,
                        r = me.phone_came(s, &keys, &words, &stop) => r,
                    };
                    if let Err(e) = r {
                        // who it was is not written down
                        tracing::info!("a phone did not go on: {e}");
                    }
                });
            }
        });
        self.tell(Event::Home);
        Ok(at)
    }
    fn shut_door(&self) {
        let mut d = lock(&self.0.door);
        if let Some(s) = d.stop.take() {
            s.cancel();
        }
        let next = d.next;
        *d = Door { next, ..Default::default() };
    }
    /// Nobody is heard any more, and whoever is connected is cut off now.
    pub fn close_phone(&self) {
        self.shut_door();
        self.tell(Event::Home);
    }
    /// A code for one new phone, for two minutes.
    pub fn new_phone_code(&self) -> Told<()> {
        let mut d = lock(&self.0.door);
        need(d.at.is_some(), CLOSED)?;
        let text = wire::new_code().map_err(|_| UserError::new("ما قدرنا نجهّز رمزاً. جرّب مرة ثانية."))?;
        let until_ms = now_ms() + PAIR_FOR.as_millis() as i64;
        d.code = Some(Code { text, until: Instant::now() + PAIR_FOR, until_ms, tries: 0 });
        d.knock = None;
        drop(d);
        self.tell(Event::Home);
        let me = self.clone();
        self.0.run.spawn(async move {
            tokio::select! { () = me.0.over.cancelled() => {} () = tokio::time::sleep(PAIR_FOR) => me.tell(Event::Home) }
        });
        Ok(())
    }
    pub fn drop_phone_code(&self) {
        let mut d = lock(&self.0.door);
        (d.code, d.knock) = (None, None);
        drop(d);
        self.tell(Event::Home);
    }
    /// His answer to the phone that waits. `None`: no.
    pub fn answer_phone(&self, rights: Option<Vec<Right>>) -> Told<()> {
        let k = lock(&self.0.door).knock.take();
        let sent = k.is_some_and(|k| k.1.send(rights).is_ok());
        self.tell(Event::Home);
        need(sent, "الجوال ما عاد ينتظر. ابدأ من جديد.")
    }
    /// Takes its access back. What it is doing ends now.
    pub fn put_phone_out(&self, id: &str) -> bool {
        let was = self.act(|r| r.put_phone_out(id));
        for (who, stop) in lock(&self.0.door).on.values() {
            if who == id {
                stop.cancel();
            }
        }
        self.tell(Event::Home);
        was
    }

    async fn phone_came(
        &self,
        mut s: TcpStream,
        keys: &Keys,
        words: &Words,
        stop: &CancellationToken,
    ) -> Result<(), Fault> {
        let _ = s.set_nodelay(true);
        let late = |_| Fault::Shut;
        let Some(way) = tokio::time::timeout(wire::HANDS, wire::heard(&mut s)).await.map_err(late)?? else {
            return Ok(());
        };
        if way == Way::Known {
            wire::answer(&mut s, true).await?;
            let known = |k: &[u8]| self.see(|r| r.phone_by_key(&hex(k)).is_some());
            let Some(m) =
                tokio::time::timeout(wire::HANDS, wire::welcome(s, &keys.secret, known)).await.map_err(late)??
            else {
                return Ok(());
            };
            let id = self.see(|r| r.phone_by_key(&hex(&m.who)).map(|d| d.id.clone()));
            let Some(id) = id else { return Ok(()) };
            return self.phone_talk(m, id, words, stop).await;
        }
        let code = {
            let mut d = lock(&self.0.door);
            let c = d.code.as_mut().filter(|c| c.until > Instant::now());
            c.map(|c| {
                c.tries += 1;
                c.text.clone()
            })
        };
        wire::answer(&mut s, code.is_some()).await?;
        let Some(code) = code else { return Err(Fault::Shut) };
        let met = tokio::time::timeout(wire::HANDS, wire::paired(s, &keys.secret, &code)).await;
        let mut m = match met.map_err(late).and_then(|r| r) {
            Ok(m) => m,
            Err(e) => {
                let mut d = lock(&self.0.door);
                if d.code.as_ref().is_some_and(|c| c.text == code && c.tries >= TRIES) {
                    d.code = None;
                }
                drop(d);
                self.tell(Event::Home);
                return Err(e);
            }
        };
        let (say, hear) = oneshot::channel();
        let left = {
            let mut d = lock(&self.0.door);
            // the code is good for one phone: whoever proved it first has it
            let Some(c) = d.code.take_if(|c| c.text == code) else { return Err(Fault::Shut) };
            let hello = Hello { name: tidy(&m.hello.name, 40), kind: m.hello.kind.clone() };
            d.knock = Some((Knock { hello, digits: m.digits.clone() }, say));
            c.until.saturating_duration_since(Instant::now()).max(Duration::from_secs(60))
        };
        self.tell(Event::Home);
        let said = tokio::select! {
            r = tokio::time::timeout(left, hear) => r.ok().and_then(Result::ok),
            // it went away while he was reading
            _ = m.from.bytes() => { self.forget_knock(&m.digits); return Ok(()) }
        };
        let Some(answer) = said else {
            self.forget_knock(&m.digits);
            return m.to.json(&Verdict::Late).await;
        };
        let Some(rights) = answer else { return m.to.json(&Verdict::No).await };
        let id = match self.act(|r| r.let_phone_in(&hex(&m.who), &m.hello, &rights)) {
            Ok(id) => id,
            Err(e) => {
                tracing::info!("{}", e.text);
                return m.to.json(&Verdict::No).await;
            }
        };
        self.tell(Event::Home);
        m.to.json(&Verdict::Welcome { rights: rights.iter().map(|r| r.id().into()).collect() }).await?;
        self.phone_talk(m, id, words, stop).await
    }
    fn forget_knock(&self, digits: &str) {
        let mut d = lock(&self.0.door);
        d.knock.take_if(|k| k.0.digits == digits);
        drop(d);
        self.tell(Event::Home);
    }
    async fn phone_talk<S: AsyncRead + AsyncWrite + Send + 'static>(
        &self,
        m: Met<S>,
        id: String,
        words: &Words,
        stop: &CancellationToken,
    ) -> Result<(), Fault> {
        let Met { mut from, mut to, .. } = m;
        let mine = stop.child_token();
        let n = {
            let mut d = lock(&self.0.door);
            d.next += 1;
            let n = d.next;
            d.on.insert(n, (id.clone(), mine.clone()));
            n
        };
        self.act(|r| r.saw_phone(&id));
        self.tell(Event::Home);
        // it is heard apart: a message is never left half read
        let (say, mut said) = mpsc::channel::<Req>(16);
        let hears = self.0.run.spawn(async move {
            while let Ok(q) = from.json::<Req>().await {
                if say.send(q).await.is_err() {
                    return;
                }
            }
        });
        let mut events = self.events();
        let mut before = self.phone_news(&id, None).0;
        let (mut asked, mut dirty) = (vec![], false);
        let mut beat = tokio::time::interval(Duration::from_millis(700));
        let mut quiet = Instant::now();
        let r = loop {
            tokio::select! {
                () = mine.cancelled() => {
                    let _ = tokio::time::timeout(Duration::from_secs(2), to.json(&Out::Gone)).await;
                    // what it was just sending is read and dropped: closing on unread words would throw this last one away
                    let _ = tokio::time::timeout(Duration::from_millis(500), async { while said.recv().await.is_some() {} }).await;
                    break Ok(());
                }
                e = events.recv() => match e {
                    Ok(Event::Home | Event::Room(_)) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => dirty = true,
                    Ok(_) => {}
                    Err(_) => break Ok(()),
                },
                _ = beat.tick() => {
                    if quiet.elapsed() > QUIET {
                        break Err(Fault::Shut);
                    }
                    if std::mem::take(&mut dirty) {
                        let (now, news) = self.phone_news(&id, Some(&before));
                        before = now;
                        let mut r = to.json(&Out::Changed).await;
                        for n in news {
                            r = r.and(to.json(&Out::News { news: n }).await);
                        }
                        if r.is_err() { break r }
                    }
                }
                q = said.recv() => {
                    let Some(q) = q else { break Ok(()) };
                    quiet = Instant::now();
                    asked.retain(|t: &Instant| t.elapsed() < Duration::from_secs(60));
                    if asked.len() >= PER_MINUTE { break Err(Fault::Shut) }
                    asked.push(Instant::now());
                    if q.ask == Ask::Leave {
                        self.act(|r| r.put_phone_out(&id));
                        let _ = to.json(&Out::Gone).await;
                        break Ok(());
                    }
                    let (out, picture) = self.phone_reply(&id, q, words).await;
                    let mut r = to.json(&out).await;
                    if let Some(b) = picture { r = r.and(to.bytes(&b).await) }
                    if r.is_err() { break r }
                }
            }
        };
        hears.abort();
        lock(&self.0.door).on.remove(&n);
        self.act(|r| r.saw_phone(&id));
        self.tell(Event::Home);
        r
    }
    async fn phone_reply(&self, id: &str, q: Req, words: &Words) -> (Out, Option<Vec<u8>>) {
        let one = |r: Told<()>| r.map(|()| Back::Done(1));
        let mut picture = None;
        let r = match q.ask {
            Ask::Home { renew } => self.act(|r| r.phone_home(id, renew)).map(Back::Home),
            Ask::Room { id: room } => self.see(|r| r.phone_page(id, &room)).map(Back::Page),
            Ask::Say { room, text, key } => one(self.act(|r| r.phone_say(id, &room, &text, &key))),
            Ask::Answer { room, wish, mark, yes, key } => {
                one(self.act(|r| r.phone_answer(id, &room, &wish, &mark, yes, &key)))
            }
            Ask::Stop { room, key } => self.act(|r| r.phone_stop(id, &room, &key)).map(Back::Done),
            Ask::StopAll { key } => self.act(|r| r.phone_stop_all(id, &key)).map(Back::Done),
            Ask::Picture { room, name } => match self.see(|r| r.phone_picture(id, &room, &name)) {
                Err(e) => Err(e),
                Ok(at) => {
                    let b = tokio::fs::read(&at).await.unwrap_or_default();
                    // a phone needs no more than its screen
                    match self.0.outside.fit(b, Some((1080, 2400))).await {
                        Ok((b, _)) if b.len() < wire::TO_PHONE => {
                            let n = b.len();
                            picture = Some(b);
                            Ok(Back::Picture(n))
                        }
                        _ => Err(UserError::new("ما قدرنا نجهّز الصورة.")),
                    }
                }
            },
            Ask::Leave => Ok(Back::Done(1)),
        };
        let out = match r {
            Ok(back) => Out::Yes { n: q.n, back },
            Err(e) => Out::No { n: q.n, en: words(&e.text), ar: e.text },
        };
        (out, picture)
    }
    /// How every project stands now, and what is worth a notice since then.
    fn phone_news(&self, id: &str, before: Option<&Stand>) -> (Stand, Vec<News>) {
        let Ok(h) = self.act_quietly(|r| r.phone_home(id, false)) else { return (Stand::default(), vec![]) };
        let now = Stand {
            rooms: h
                .cards
                .iter()
                .map(|c| (c.id.clone(), (c.now, c.title.clone(), c.total > 0 && c.done == c.total)))
                .collect(),
            wishes: h.wishes.iter().map(|w| (w.id.clone(), (w.room.clone(), w.title.clone()))).collect(),
        };
        let Some(was) = before else { return (now, vec![]) };
        let news = |kind: &str, room: &str, title: &str, text: String, wish: &str| News {
            kind: kind.into(),
            room: room.into(),
            title: title.into(),
            text,
            at: h.at,
            wish: wish.into(),
        };
        let mut l = vec![];
        for w in h.wishes.iter().filter(|w| !was.wishes.contains_key(&w.id)) {
            l.push(news("wish", &w.room, &w.title, w.what.clone(), &w.id));
        }
        // answered on the computer, or its task ended: the card on the phone must not be pressed any more
        for (w, (room, title)) in was.wishes.iter().filter(|w| !now.wishes.contains_key(w.0)) {
            l.push(news("over", room, title, String::new(), w));
        }
        for c in &h.cards {
            let Some((old, ..)) = was.rooms.get(&c.id) else { continue };
            if *old == Now::Working && c.now != Now::Working {
                let kind = if c.now == Now::Quiet && c.total > 0 && c.done == c.total { "done" } else { "stopped" };
                if kind == "done" || !h.wishes.iter().any(|w| w.room == c.id) {
                    l.push(news(kind, &c.id, &c.title, c.need.clone(), ""));
                }
            }
        }
        (now, l)
    }
    /// Changes nothing that is kept or shown, so nobody is told.
    fn act_quietly<T>(&self, f: impl FnOnce(&mut Rooms) -> T) -> T {
        f(&mut lock(&self.0.rooms))
    }
}
#[derive(Default)]
struct Stand {
    rooms: HashMap<String, (Now, String, bool)>,
    wishes: HashMap<String, (String, String)>,
}
