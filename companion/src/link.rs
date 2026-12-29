//! The talk with the computer: it comes back by itself after a cut, and what he pressed meanwhile is said once.
use crate::kept::{Kept, Store};
use batriq_remote::wire::{self, Fault, Met};
use batriq_remote::{Ask, Back, Hello, Home, News, Out, PORT, Page, Req, Verdict};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio::time::{Instant, timeout};

const CONNECT: Duration = Duration::from_secs(6);
/// So long the computer may take for an answer before the way is taken for cut.
const ANSWER: Duration = Duration::from_secs(12);
const LOOK: Duration = Duration::from_secs(25);
const SLOWEST: u64 = 15;

/// What he does on the phone.
#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    Pair {
        at: String,
        code: String,
        name: String,
    },
    /// No pairing after all.
    Cancel,
    Ask(Ask),
    /// Try the way again now.
    Again,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    Address,
    /// Nobody answers there.
    Far,
    /// The code is wrong or ran out.
    Code,
    /// He said no on the computer.
    No,
    Late,
    /// The computer speaks another version: is it the newer one?
    Version(bool),
    Keep,
}
/// What the screens hear.
#[derive(Debug, Clone, PartialEq)]
pub enum Ev {
    Digits(String),
    Paired,
    NotPaired(Why),
    On,
    /// The way is cut, and it tries again.
    Off,
    /// The versions do not fit: trying again would not help.
    Old(bool),
    Gone,
    Home(Home),
    Page(Page),
    Picture(String, Vec<u8>),
    News(News),
    Done(Ask, usize),
    No(Ask, String, String),
}
enum In {
    Out(Out),
    Bytes(Vec<u8>),
}
/// `192.168.1.20` alone means the usual door.
fn address(s: &str) -> Option<String> {
    let s: String = s.trim().chars().filter(|c| c.is_ascii_alphanumeric() || ".:[]-".contains(*c)).collect();
    let (host, port) = match s.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>().ok()?),
        None => (s, PORT),
    };
    (!host.is_empty()).then(|| format!("{host}:{port}"))
}
async fn reach(at: &str) -> Result<TcpStream, Fault> {
    let s = timeout(CONNECT, TcpStream::connect(at)).await.map_err(|_| Fault::Shut)??;
    let _ = s.set_nodelay(true);
    Ok(s)
}
fn keyed(a: &Ask) -> bool {
    matches!(a, Ask::Say { .. } | Ask::Answer { .. } | Ask::Stop { .. } | Ask::StopAll { .. } | Ask::Leave)
}
/// Goes on until the app closes.
pub async fn run(store: Store, kind: &str, mut hear: UnboundedReceiver<Do>, tell: impl Fn(Ev)) {
    let mut kept = store.read();
    let mut owed: Vec<Ask> = vec![];
    let mut wait = 1;
    loop {
        if !kept.paired() {
            owed.clear();
            match hear.recv().await {
                None => return,
                Some(Do::Pair { at, code, name }) => {
                    match pair(&store, &mut kept, kind, &at, &code, &name, &mut hear, &tell).await {
                        Ok(Some(m)) => {
                            tell(Ev::Paired);
                            match talk(m, &mut hear, &mut owed, &tell).await {
                                End::Gone => forget(&store, &mut kept, &tell),
                                End::Closed => return,
                                End::Cut => tell(Ev::Off),
                            }
                        }
                        Ok(None) => {}
                        Err(why) => tell(Ev::NotPaired(why)),
                    }
                }
                Some(_) => {}
            }
            continue;
        }
        let met = async {
            let s = reach(&kept.at).await?;
            timeout(wire::HANDS, wire::come(s, &kept.secret(), &kept.computer())).await.map_err(|_| Fault::Shut)?
        };
        match met.await {
            Ok(m) => {
                wait = 1;
                match talk(m, &mut hear, &mut owed, &tell).await {
                    End::Gone => {
                        forget(&store, &mut kept, &tell);
                        continue;
                    }
                    End::Closed => return,
                    End::Cut => {}
                }
            }
            Err(Fault::Version(v)) => {
                tell(Ev::Old(v > batriq_remote::PROTOCOL));
                wait = SLOWEST;
            }
            Err(_) => {}
        }
        tell(Ev::Off);
        // what he presses meanwhile is kept, and said when the way is there again
        let until = Instant::now() + Duration::from_secs(wait);
        wait = (wait * 2).min(SLOWEST);
        loop {
            tokio::select! {
                () = tokio::time::sleep_until(until) => break,
                d = hear.recv() => match d {
                    None => return,
                    // he does not have to reach the computer to leave it
                    Some(Do::Ask(Ask::Leave)) => { forget(&store, &mut kept, &tell); break }
                    Some(Do::Ask(a)) if keyed(&a) => owed.push(a),
                    Some(Do::Again) => { wait = 1; break }
                    Some(_) => {}
                }
            }
        }
    }
}
fn forget(store: &Store, kept: &mut Kept, tell: &impl Fn(Ev)) {
    kept.english = store.read().english;
    kept.forget();
    let _ = store.write(kept);
    tell(Ev::Gone);
}
#[allow(clippy::too_many_arguments)]
async fn pair(
    store: &Store,
    kept: &mut Kept,
    kind: &str,
    at: &str,
    code: &str,
    name: &str,
    hear: &mut UnboundedReceiver<Do>,
    tell: &impl Fn(Ev),
) -> Result<Option<Met<TcpStream>>, Why> {
    let at = address(at).ok_or(Why::Address)?;
    let mut new = kept.clone();
    let secret = new.renew().ok_or(Why::Keep)?;
    let hello = Hello { name: name.trim().chars().take(40).collect(), kind: kind.into() };
    let s = reach(&at).await.map_err(|_| Why::Far)?;
    let met = timeout(wire::HANDS, wire::pair(s, &secret, code, &hello)).await.map_err(|_| Why::Far)?;
    let mut m = met.map_err(|e| match e {
        Fault::Version(v) => Why::Version(v > batriq_remote::PROTOCOL),
        Fault::Io(_) => Why::Far,
        _ => Why::Code,
    })?;
    tell(Ev::Digits(m.digits.clone()));
    let said = loop {
        tokio::select! {
            r = m.from.json::<Verdict>() => break r,
            d = hear.recv() => if matches!(d, None | Some(Do::Cancel)) { return Ok(None) }
        }
    };
    match said {
        Ok(Verdict::Welcome { .. }) => {}
        Ok(Verdict::No) => return Err(Why::No),
        Ok(Verdict::Late) => return Err(Why::Late),
        // the computer does not go on when the code did not fit
        Err(_) => return Err(Why::Code),
    }
    (new.at, new.pc, new.name) = (at, wire::hex(&m.who), hello.name);
    new.english = store.read().english;
    store.write(&new).map_err(|_| Why::Keep)?;
    *kept = new;
    Ok(Some(m))
}
#[derive(PartialEq)]
enum End {
    Cut,
    Gone,
    Closed,
}
async fn talk(m: Met<TcpStream>, hear: &mut UnboundedReceiver<Do>, owed: &mut Vec<Ask>, tell: &impl Fn(Ev)) -> End {
    let Met { mut from, mut to, .. } = m;
    let (say, mut said) = unbounded_channel::<In>();
    // it is read apart: a message is never left half read
    let reads = tokio::spawn(async move {
        while let Ok(o) = from.json::<Out>().await {
            let more = matches!(&o, Out::Yes { back: Back::Picture(_), .. });
            if say.send(In::Out(o)).is_err() {
                return;
            }
            if more {
                let Ok(b) = from.bytes().await else { return };
                if say.send(In::Bytes(b)).is_err() {
                    return;
                }
            }
        }
    });
    let mut n = 0;
    let mut open: Vec<(u64, Ask, Instant)> = vec![];
    let mut picture = String::new();
    let mut send: Vec<Ask> = vec![Ask::Home { renew: false }];
    send.append(owed);
    let mut look = tokio::time::interval(LOOK);
    look.tick().await;
    let end = loop {
        let mut cut = false;
        for ask in send.drain(..) {
            n += 1;
            open.push((n, ask.clone(), Instant::now()));
            cut |= to.json(&Req { n, ask }).await.is_err();
        }
        if cut {
            break End::Cut;
        }
        tokio::select! {
            x = said.recv() => match x {
                None => break End::Cut,
                Some(In::Bytes(b)) => tell(Ev::Picture(std::mem::take(&mut picture), b)),
                Some(In::Out(o)) => {
                    let mut asked = |n: u64| open.iter().position(|x| x.0 == n).map(|i| open.remove(i).1);
                    match o {
                        Out::Gone => break End::Gone,
                        Out::Changed => send.push(Ask::Home { renew: false }),
                        Out::News { news } => tell(Ev::News(news)),
                        Out::No { n, ar, en } => if let Some(a) = asked(n) { tell(Ev::No(a, ar, en)) },
                        Out::Yes { n, back } => {
                            let Some(a) = asked(n) else { continue };
                            match back {
                                Back::Home(h) => { tell(Ev::On); tell(Ev::Home(h)) }
                                Back::Page(p) => tell(Ev::Page(p)),
                                Back::Picture(_) => if let Ask::Picture { name, .. } = a { picture = name },
                                Back::Done(k) => { send.push(Ask::Home { renew: false }); tell(Ev::Done(a, k)) }
                            }
                        }
                    }
                }
            },
            d = hear.recv() => match d {
                None => break End::Closed,
                Some(Do::Ask(a)) => send.push(a),
                Some(Do::Again) => send.push(Ask::Home { renew: true }),
                Some(_) => {}
            },
            _ = look.tick() => send.push(Ask::Home { renew: false }),
            () = tokio::time::sleep(Duration::from_secs(1)), if !open.is_empty() => {
                if open.iter().any(|x| x.2.elapsed() > ANSWER) { break End::Cut }
            }
        }
    };
    reads.abort();
    if end == End::Cut {
        // nobody knows whether these arrived. Each has a name of its own, so saying it again does it once
        owed.extend(open.into_iter().map(|x| x.1).filter(keyed));
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_as_he_writes_it() {
        assert_eq!(address(" 192.168.1.20 "), Some(format!("192.168.1.20:{PORT}")));
        assert_eq!(address("\u{2066}192.168.1.20:5000\u{2069}"), Some("192.168.1.20:5000".into()));
        assert!(address("").is_none() && address("a:b").is_none());
    }
    /// A computer made up here: it lets the phone in, drops the line in the middle of a press, and hears the same press again.
    #[test]
    fn a_press_that_was_cut_off_is_said_again_with_its_name() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let dir = std::env::temp_dir().join(format!("companion-{}", std::process::id()));
        rt.block_on(async {
            let pc = wire::new_keys().unwrap();
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let at = l.local_addr().unwrap().to_string();
            let host = async {
                let (mut s, _) = l.accept().await.unwrap();
                wire::heard(&mut s).await.unwrap();
                wire::answer(&mut s, true).await.unwrap();
                let mut m = wire::paired(s, &pc.secret, "ABCD").await.unwrap();
                m.to.json(&Verdict::Welcome { rights: vec![] }).await.unwrap();
                let first = loop {
                    let q: Req = m.from.json().await.unwrap();
                    if keyed(&q.ask) {
                        break q.ask;
                    }
                    m.to.json(&Out::Yes { n: q.n, back: Back::Home(Home::default()) }).await.unwrap();
                };
                let who = m.who.clone();
                drop(m);
                let (mut s, _) = l.accept().await.unwrap();
                wire::heard(&mut s).await.unwrap();
                wire::answer(&mut s, true).await.unwrap();
                let mut m = wire::welcome(s, &pc.secret, |k| k == who).await.unwrap().unwrap();
                loop {
                    let q: Req = m.from.json().await.unwrap();
                    if keyed(&q.ask) {
                        assert_eq!(q.ask, first);
                        break;
                    }
                }
                m.to.json(&Out::Gone).await.unwrap();
                tokio::time::sleep(Duration::from_millis(300)).await;
            };
            let (press, hear) = unbounded_channel();
            let (say, mut evs) = unbounded_channel();
            press.send(Do::Pair { at, code: "abcd".into(), name: "جوال".into() }).unwrap();
            let phone = run(Store::new(&dir), "windows", hear, move |e| drop(say.send(e)));
            let user = async {
                let mut all = vec![];
                loop {
                    let e = evs.recv().await.unwrap();
                    if e == Ev::On {
                        press.send(Do::Ask(Ask::StopAll { key: "k1".into() })).unwrap();
                    }
                    all.push(e.clone());
                    if e == Ev::Gone {
                        return all;
                    }
                }
            };
            let all = tokio::select! {
                () = phone => panic!("it ended"),
                (_, all) = async { tokio::join!(host, user) } => all,
                () = tokio::time::sleep(Duration::from_secs(20)) => panic!("too long"),
            };
            assert!(matches!(all[0], Ev::Digits(_)) && all[1] == Ev::Paired && all.contains(&Ev::Off), "{all:?}");
            assert!(!Store::new(&dir).read().paired(), "nothing of the computer stays");
        });
        let _ = std::fs::remove_dir_all(dir);
    }
}
