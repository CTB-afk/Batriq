//! A phone at this door: paired only with the code and his yes, answers only what it was shown and while it holds, and hears nothing after its access is taken back.
//! Everything goes over 127.0.0.1, with made-up members.
mod common;
use batriq_core::model::{Op, Rule, TaskState, Who};
use batriq_engine::{NewRoom, NewTask};
use batriq_remote::wire::{self, Fault, Keys, Reader, Writer, hex};
use batriq_remote::{Ask, Back, Hello, Home, News, Now, Out, Page, Req, Right, Verdict};
use batriq_runtime::Engine;
use batriq_runtime::phone::PhoneState;
use common::{Members, World, away, dir, reply};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{ReadHalf, WriteHalf};
use tokio::net::TcpStream;

struct Phone {
    from: Reader<ReadHalf<TcpStream>>,
    to: Writer<WriteHalf<TcpStream>>,
    n: u64,
    news: Vec<News>,
}
impl Phone {
    fn new(m: wire::Met<TcpStream>) -> Phone {
        Phone { from: m.from, to: m.to, n: 0, news: vec![] }
    }
    async fn hear(&mut self) -> Result<Out, Fault> {
        tokio::time::timeout(Duration::from_secs(20), self.from.json()).await.expect("it said nothing")
    }
    async fn ask(&mut self, ask: Ask) -> Result<Back, String> {
        self.n += 1;
        self.to.json(&Req { n: self.n, ask }).await.unwrap();
        loop {
            match self.hear().await.unwrap() {
                Out::Yes { n, back } if n == self.n => return Ok(back),
                Out::No { n, ar, en } if n == self.n => {
                    assert!(en.starts_with("EN "));
                    return Err(ar);
                }
                Out::News { news } => self.news.push(news),
                Out::Gone => return Err("gone".into()),
                _ => {}
            }
        }
    }
    async fn home(&mut self, renew: bool) -> Home {
        match self.ask(Ask::Home { renew }).await {
            Ok(Back::Home(h)) => h,
            x => panic!("{x:?}"),
        }
    }
    async fn page(&mut self, id: &str) -> Page {
        match self.ask(Ask::Room { id: id.into() }).await {
            Ok(Back::Page(p)) => p,
            x => panic!("{x:?}"),
        }
    }
    async fn told(&mut self, kind: &str) -> News {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(i) = self.news.iter().position(|n| n.kind == kind) {
                return self.news.remove(i);
            }
            assert!(Instant::now() < end, "no {kind}");
            if let Out::News { news } = self.hear().await.unwrap() {
                self.news.push(news);
            }
        }
    }
}
fn words() -> batriq_runtime::phone::Words {
    Arc::new(|s| format!("EN {s}"))
}
async fn open(e: &Engine) -> SocketAddr {
    e.open_phone("127.0.0.1:0".parse().unwrap(), words()).await.unwrap()
}
async fn until(e: &Engine, what: &str, f: impl Fn(&PhoneState) -> bool) -> PhoneState {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let s = e.phone_state();
        if f(&s) {
            return s;
        }
        assert!(Instant::now() < end, "never {what}: {s:?}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
fn hello(name: &str) -> Hello {
    Hello { name: name.into(), kind: "android".into() }
}
/// Paired by the code on the screen, and accepted with these rights.
async fn paired(e: &Engine, at: SocketAddr, name: &str, rights: &[Right]) -> (Phone, Keys, Vec<u8>, String) {
    e.new_phone_code().unwrap();
    let code = e.phone_state().code.unwrap().0;
    let mine = wire::new_keys().unwrap();
    let mut m = wire::pair(TcpStream::connect(at).await.unwrap(), &mine.secret, &code, &hello(name)).await.unwrap();
    let s = until(e, "knocked", |s| s.knock.is_some()).await;
    let k = s.knock.unwrap();
    assert!(k.digits == m.digits && k.hello.name == name && s.code.is_none(), "one code is for one phone");
    assert!(e.see(|r| r.phones().iter().all(|d| d.key != hex(&mine.open))), "nothing before his yes");
    e.answer_phone(Some(rights.to_vec())).unwrap();
    assert!(matches!(m.from.json::<Verdict>().await.unwrap(), Verdict::Welcome { .. }));
    let id = e.see(|r| r.phone_by_key(&hex(&mine.open)).unwrap().id.clone());
    let pc = m.who.clone();
    (Phone::new(m), mine, pc, id)
}
async fn made(name: &str) -> (std::path::PathBuf, Engine, String) {
    let (d, w) = (dir(name), World::default());
    *w.answer.lock().unwrap() = Some(Arc::new(|_| {
        Box::pin(async {
            reply("تمام، والمفتاح sk-ant-api03-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA محفوظ.")
        })
    }));
    let e = common::engine(&d, Arc::new(w), &Who::MEMBERS).await;
    e.act(|r| r.set_study(false));
    let folder = d.join("project");
    std::fs::create_dir_all(&folder).unwrap();
    let new = NewRoom {
        title: "متجر التمور".into(),
        team: Who::MEMBERS.to_vec(),
        folder: Some(folder.display().to_string()),
        ..Default::default()
    };
    let id = e.act(|r| r.create(new)).unwrap();
    (d, e, id)
}
#[tokio::test(flavor = "multi_thread")]
async fn it_pairs_with_the_code_and_his_yes_and_may_do_what_he_gave() {
    let (d, e, id) = made("phone").await;
    // shut until he opens it, and never on an address of the internet
    assert!(e.new_phone_code().is_err() && e.phone_state() == PhoneState::default());
    assert!(e.open_phone("8.8.8.8:0".parse().unwrap(), words()).await.is_err());
    let at = open(&e).await;
    let mine = wire::new_keys().unwrap();
    let try_ =
        async |code: &str| wire::pair(TcpStream::connect(at).await.unwrap(), &mine.secret, code, &hello("x")).await;
    assert!(matches!(try_("AAAA").await, Err(Fault::Shut)), "no code is open");
    e.new_phone_code().unwrap();
    for _ in 0..batriq_remote::TRIES {
        // the phone finds out when it reads: the wrong code shows on the computer's side
        if let Ok(mut m) = try_("AAAA-BBBB").await {
            assert!(m.from.json::<Verdict>().await.is_err());
        }
    }
    until(&e, "shut after three wrong tries", |s| s.code.is_none()).await;
    assert!(e.phone_state().knock.is_none());

    let (mut p, keys, pc, phone) = paired(&e, at, "جوال سارة", &[Right::Write]).await;
    until(&e, "connected", |s| s.on == [phone.clone()]).await;
    let h = p.home(false).await;
    assert!(h.cards.len() == 1 && h.cards[0].title == "متجر التمور" && h.rights == ["write"]);
    // it writes once, whatever is sent twice, and sees the answers without keys
    for _ in 0..2 {
        assert!(p.ask(Ask::Say { room: id.clone(), text: "وش الأخبار؟".into(), key: "k1".into() }).await.is_ok());
    }
    let end = Instant::now() + Duration::from_secs(20);
    let page = loop {
        let g = p.page(&id).await;
        if g.lines.iter().any(|l| l.who == "claude") {
            break g;
        }
        assert!(Instant::now() < end);
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert_eq!(page.lines.iter().filter(|l| l.text == "وش الأخبار؟").count(), 1);
    assert!(page.lines.iter().all(|l| !l.text.contains("sk-ant-api03")), "{:?}", page.lines);
    let all = serde_json::to_string(&(&h, &page)).unwrap();
    assert!(!all.contains(&d.display().to_string().replace('\\', "\\\\")), "no place of this computer");
    // what he did not give it is refused here, whatever its screen shows
    assert!(p.ask(Ask::StopAll { key: "s".into() }).await.unwrap_err().contains("الإيقاف"));
    let yes = Ask::Answer { room: id.clone(), wish: "x".into(), mark: "x".into(), yes: true, key: "a".into() };
    assert!(p.ask(yes).await.unwrap_err().contains("الموافقة"));
    assert!(p.ask(Ask::Picture { room: id.clone(), name: "../../data/keys.bin".into() }).await.is_err());

    // it goes away and comes back with its own key, and no code
    drop(p);
    until(&e, "gone", |s| s.on.is_empty()).await;
    let m = wire::come(TcpStream::connect(at).await.unwrap(), &keys.secret, &pc).await.unwrap();
    let mut p = Phone::new(m);
    assert_eq!(p.home(false).await.cards.len(), 1);
    // taken back: cut off now, and not let in again
    assert!(e.put_phone_out(&phone));
    assert!(matches!(p.ask(Ask::Home { renew: false }).await, Err(s) if s == "gone"));
    let mut m = wire::come(TcpStream::connect(at).await.unwrap(), &keys.secret, &pc).await.unwrap();
    assert_eq!(m.from.json::<Out>().await.unwrap(), Out::Gone);
    // the local mode shuts the door
    e.act(|r| r.set_local(true));
    e.close_phone();
    assert!(
        e.open_phone("127.0.0.1:0".parse().unwrap(), words()).await.is_err() && TcpStream::connect(at).await.is_err()
    );
    assert!(e.close().await);
    drop(e);
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn it_answers_what_it_saw_while_that_holds() {
    let Some(m) = Members::open() else { return eprintln!("needs node and the first version") };
    let (d, w) = (dir("phone-wish"), World::default());
    *w.answer.lock().unwrap() = Some(m.answer(Duration::from_millis(3), Arc::default()));
    let e = common::engine(&d, Arc::new(w), &Who::MEMBERS).await;
    e.act(|r| r.can.try_pages = false);
    let folder = d.join("project");
    std::fs::create_dir_all(&folder).unwrap();
    let new = NewRoom {
        title: "مقهى".into(),
        team: Who::MEMBERS.to_vec(),
        folder: Some(folder.display().to_string()),
        ..Default::default()
    };
    let id = e.act(|r| r.create(new)).unwrap();
    let at = open(&e).await;
    let (mut p, ..) = paired(&e, at, "جوال", &Right::ALL).await;
    p.home(false).await;
    // every step that writes asks him, on the phone too
    e.act(|r| r.set_rule(&id, None, Op::Write, Some(Rule::Ask))).unwrap();
    e.act(|r| r.add_task(&id, NewTask { text: "صفحة لمقهى النخلة وقائمة".into(), solo: true, ..Default::default() }))
        .unwrap();
    let n = p.told("wish").await;
    let w = p.home(false).await.wishes.into_iter().find(|w| w.id == n.wish).unwrap();
    assert!(w.title == "مقهى" && !w.who.is_empty() && w.op == "write" && !w.what.is_empty(), "{w:?}");
    let g = p.page(&id).await;
    assert!(g.running && !g.goals.is_empty() && p.home(false).await.cards[0].now == Now::Yours);
    let yes = |w: &batriq_remote::Wish, mark: &str, key: &str| Ask::Answer {
        room: w.room.clone(),
        wish: w.id.clone(),
        mark: mark.into(),
        yes: true,
        key: key.into(),
    };
    // another request than the one on his screen
    assert!(p.ask(yes(&w, "0000", "a")).await.unwrap_err().contains("تغيّر"));
    // one that ran out while the phone lay on the table
    e.act(|r| r.age_phone_wishes());
    assert!(p.ask(yes(&w, &w.mark, "c")).await.unwrap_err().contains("صلاحية"));
    let now = batriq_core::when::now_ms;
    let same = |h: Home| h.wishes.into_iter().find(|x| x.id == w.id).unwrap();
    assert!(same(p.home(false).await).until < now(), "looking by itself does not make it good again");
    let w2 = same(p.home(true).await);
    assert!(w2.until > now() && w2.mark == w.mark);
    for _ in 0..2 {
        assert!(p.ask(yes(&w2, &w2.mark, "d")).await.is_ok(), "pressed twice is once");
    }
    let log = e.see(|r| r.get(&id).unwrap().log.clone());
    assert_eq!(log.iter().filter(|x| x.kind == "phone" && x.what == "yes").count(), 1);
    assert_eq!(p.told("over").await.wish, w.id);
    // the next is answered on the computer first: the late press changes nothing
    let end = Instant::now() + Duration::from_secs(40);
    let w = loop {
        if let Some(w) = p.home(false).await.wishes.pop() {
            break w;
        }
        assert!(Instant::now() < end, "no second request");
        tokio::time::sleep(Duration::from_millis(40)).await;
    };
    e.act(|r| r.answer_wish(&id, &w.id, false, false)).unwrap();
    assert!(p.ask(yes(&w, &w.mark, "b")).await.unwrap_err().contains("انتهى"));
    // everything stops by one press
    assert!(matches!(p.ask(Ask::StopAll { key: "s".into() }).await, Ok(Back::Done(1))));
    assert!(e.see(|r| r.get(&id).unwrap().tasks.iter().all(|t| t.status != TaskState::Running)));
    assert!(e.close().await);
    drop(e);
    away(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn an_old_copy_of_the_records_does_not_let_a_phone_in_again() {
    let (d, e, _) = made("phone-copy").await;
    let at = open(&e).await;
    let (p, keys, pc, phone) = paired(&e, at, "جوال قديم", &Right::ALL).await;
    e.copy_now().await.unwrap();
    let copy = e.copies()[0].file.clone();
    drop(p);
    assert!(e.put_phone_out(&phone));
    e.go_back_to(&copy).await.unwrap();
    assert!(e.see(|r| r.phones().is_empty()));
    let mut m = wire::come(TcpStream::connect(at).await.unwrap(), &keys.secret, &pc).await.unwrap();
    assert_eq!(m.from.json::<Out>().await.unwrap(), Out::Gone);
    assert!(e.close().await);
    drop(e);
    away(&d);
}
