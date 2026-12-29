//! The locked way: the Noise protocol, as it is used by others, and nothing of our own making in it.
//! A new phone proves that it saw the code on this screen (XXpsk3). A known one proves that it is the same phone, and the computer that it is the same computer (IK).
use crate::{Hello, PROTOCOL};
use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use snow::{Builder, HandshakeState, StatelessTransportState};
use std::io;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const PAIR: &str = "Noise_XXpsk3_25519_ChaChaPoly_SHA256";
const KNOWN: &str = "Noise_IK_25519_ChaChaPoly_SHA256";
const FIRST: &[u8; 4] = b"AMJL";
const ONE: usize = 60_000;
/// The largest message from a phone, and the largest to it.
pub const FROM_PHONE: usize = 256 * 1024;
pub const TO_PHONE: usize = 24 * 1024 * 1024;
/// So long a stranger may hold the door.
pub const HANDS: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub enum Fault {
    Io(io::Error),
    /// The key, the code or a message is not right.
    Lock,
    /// The other side speaks this version.
    Version(u8),
    /// The door is shut, or the computer does not know this phone.
    Shut,
}
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Fault::Io(e) => write!(f, "{e}"),
            Fault::Lock => f.write_str("the keys do not fit"),
            Fault::Version(v) => write!(f, "the other side speaks version {v}"),
            Fault::Shut => f.write_str("not let in"),
        }
    }
}
impl std::error::Error for Fault {}
impl From<io::Error> for Fault {
    fn from(e: io::Error) -> Fault {
        Fault::Io(e)
    }
}
impl From<snow::Error> for Fault {
    fn from(_: snow::Error) -> Fault {
        Fault::Lock
    }
}
type Res<T> = Result<T, Fault>;

/// The two halves of a key: the first is a secret.
pub struct Keys {
    pub secret: Vec<u8>,
    pub open: Vec<u8>,
}
pub fn new_keys() -> Res<Keys> {
    let k = Builder::new(PAIR.parse()?).generate_keypair()?;
    Ok(Keys { secret: k.private, open: k.public })
}
const LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// 80 bits, in letters that are not taken for one another.
pub fn new_code() -> Res<String> {
    let k = new_keys()?;
    let mut s = String::new();
    for (i, b) in Sha256::digest(&k.secret).iter().take(16).enumerate() {
        if i > 0 && i % 4 == 0 {
            s.push('-');
        }
        s.push(LETTERS[(b & 31) as usize] as char);
    }
    Ok(s)
}
/// The code as he wrote it: small letters, spaces and dashes do not matter.
fn psk(code: &str) -> [u8; 32] {
    let clean: String = code.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_uppercase();
    Sha256::digest(format!("Batriq pairing 1 {clean}")).into()
}
/// Six digits that are the same on both screens only when nobody stands between them.
fn digits(hash: &[u8]) -> String {
    let d = Sha256::digest([b"Batriq digits 1 ".as_slice(), hash].concat());
    let n = u32::from_be_bytes([d[0], d[1], d[2], d[3]]) % 1_000_000;
    format!("{:03} {:03}", n / 1000, n % 1000)
}
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn unhex(s: &str) -> Option<Vec<u8>> {
    (s.len().is_multiple_of(2) && s.is_ascii())
        .then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect())?
}

async fn put<W: AsyncWrite + Unpin>(w: &mut W, b: &[u8]) -> Res<()> {
    let n = u16::try_from(b.len()).map_err(|_| Fault::Lock)?;
    w.write_all(&[&n.to_be_bytes(), b].concat()).await?;
    Ok(w.flush().await?)
}
async fn take<R: AsyncRead + Unpin>(r: &mut R) -> Res<Vec<u8>> {
    let mut n = [0; 2];
    r.read_exact(&mut n).await?;
    let mut b = vec![0; u16::from_be_bytes(n) as usize];
    r.read_exact(&mut b).await?;
    Ok(b)
}
async fn step_out<W: AsyncWrite + Unpin>(h: &mut HandshakeState, w: &mut W, said: &[u8]) -> Res<()> {
    let mut b = vec![0; said.len() + 256];
    let n = h.write_message(said, &mut b)?;
    put(w, &b[..n]).await
}
async fn step_in<R: AsyncRead + Unpin>(h: &mut HandshakeState, r: &mut R) -> Res<Vec<u8>> {
    let m = take(r).await?;
    let mut b = vec![0; m.len()];
    let n = h.read_message(&m, &mut b)?;
    b.truncate(n);
    Ok(b)
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    New,
    Known,
}
fn opening(way: Way) -> [u8; 6] {
    let [a, b, c, d] = *FIRST;
    [a, b, c, d, PROTOCOL, if way == Way::New { 1 } else { 2 }]
}
/// What opens a door that is not for everyone. The answer is one byte: 0 come in, 1 shut, or the version that is spoken here plus 100.
async fn knock<S: AsyncRead + AsyncWrite + Unpin>(s: &mut S, way: Way) -> Res<()> {
    s.write_all(&opening(way)).await?;
    s.flush().await?;
    match s.read_u8().await? {
        0 => Ok(()),
        v if v >= 100 => Err(Fault::Version(v - 100)),
        _ => Err(Fault::Shut),
    }
}
/// The computer hears who comes. `None`: it was no phone of ours, and nothing was said to it.
pub async fn heard<S: AsyncRead + AsyncWrite + Unpin>(s: &mut S) -> Res<Option<Way>> {
    let mut b = [0; 6];
    s.read_exact(&mut b).await?;
    if b[..4] != *FIRST {
        return Ok(None);
    }
    if b[4] != PROTOCOL {
        s.write_u8(100 + PROTOCOL).await?;
        s.flush().await?;
        return Err(Fault::Version(b[4]));
    }
    Ok(match b[5] {
        1 => Some(Way::New),
        2 => Some(Way::Known),
        _ => None,
    })
}
pub async fn answer<S: AsyncWrite + Unpin>(s: &mut S, come: bool) -> Res<()> {
    s.write_u8(u8::from(!come)).await?;
    Ok(s.flush().await?)
}

/// Reads one side of a talk, and writes the other. They work at the same time.
pub struct Reader<R> {
    r: R,
    lock: Arc<StatelessTransportState>,
    n: u64,
    most: usize,
}
pub struct Writer<W> {
    w: W,
    lock: Arc<StatelessTransportState>,
    n: u64,
}
impl<R: AsyncRead + Unpin> Reader<R> {
    /// One message. Not safe to give up half way: whoever does so ends the talk.
    pub async fn bytes(&mut self) -> Res<Vec<u8>> {
        let mut all = vec![];
        loop {
            let m = take(&mut self.r).await?;
            let mut b = vec![0; m.len()];
            let n = self.lock.read_message(self.n, &m, &mut b)?;
            self.n += 1;
            let Some((last, part)) = b[..n].split_first() else { return Err(Fault::Lock) };
            if all.len() + part.len() > self.most {
                return Err(Fault::Lock);
            }
            all.extend_from_slice(part);
            if *last == 1 {
                return Ok(all);
            }
        }
    }
    pub async fn json<T: DeserializeOwned>(&mut self) -> Res<T> {
        serde_json::from_slice(&self.bytes().await?).map_err(|_| Fault::Lock)
    }
}
impl<W: AsyncWrite + Unpin> Writer<W> {
    pub async fn bytes(&mut self, all: &[u8]) -> Res<()> {
        let parts = all.len().div_ceil(ONE).max(1);
        for i in 0..parts {
            let part = &all[i * ONE..all.len().min((i + 1) * ONE)];
            let said = [&[u8::from(i + 1 == parts)], part].concat();
            let mut b = vec![0; said.len() + 16];
            let n = self.lock.write_message(self.n, &said, &mut b)?;
            self.n += 1;
            // whoever does not listen does not hold this side
            tokio::time::timeout(Duration::from_secs(15), put(&mut self.w, &b[..n]))
                .await
                .map_err(|_| Fault::Shut)??;
        }
        Ok(())
    }
    pub async fn json(&mut self, v: &impl Serialize) -> Res<()> {
        self.bytes(&serde_json::to_vec(v).map_err(|_| Fault::Lock)?).await
    }
}
/// The hands were shaken.
pub struct Met<S> {
    pub from: Reader<tokio::io::ReadHalf<S>>,
    pub to: Writer<tokio::io::WriteHalf<S>>,
    /// The open half of the other side's key.
    pub who: Vec<u8>,
    pub digits: String,
    pub hello: Hello,
}
fn met<S: AsyncRead + AsyncWrite>(h: HandshakeState, s: S, hello: Hello, most: usize) -> Res<Met<S>> {
    let who = h.get_remote_static().ok_or(Fault::Lock)?.to_vec();
    let digits = digits(h.get_handshake_hash());
    let lock = Arc::new(h.into_stateless_transport_mode()?);
    let (r, w) = tokio::io::split(s);
    Ok(Met { from: Reader { r, lock: lock.clone(), n: 0, most }, to: Writer { w, lock, n: 0 }, who, digits, hello })
}
/// The phone comes for the first time, with the code it was shown.
pub async fn pair<S: AsyncRead + AsyncWrite + Unpin>(mut s: S, mine: &[u8], code: &str, hello: &Hello) -> Res<Met<S>> {
    knock(&mut s, Way::New).await?;
    let first = opening(Way::New);
    let mut h =
        Builder::new(PAIR.parse()?).local_private_key(mine)?.prologue(&first)?.psk(3, &psk(code))?.build_initiator()?;
    step_out(&mut h, &mut s, &[]).await?;
    step_in(&mut h, &mut s).await?;
    step_out(&mut h, &mut s, &serde_json::to_vec(hello).map_err(|_| Fault::Lock)?).await?;
    met(h, s, hello.clone(), TO_PHONE)
}
/// The computer takes a phone that has the code.
pub async fn paired<S: AsyncRead + AsyncWrite + Unpin>(mut s: S, mine: &[u8], code: &str) -> Res<Met<S>> {
    let first = opening(Way::New);
    let mut h =
        Builder::new(PAIR.parse()?).local_private_key(mine)?.prologue(&first)?.psk(3, &psk(code))?.build_responder()?;
    step_in(&mut h, &mut s).await?;
    step_out(&mut h, &mut s, &[]).await?;
    let said = step_in(&mut h, &mut s).await?;
    met(h, s, serde_json::from_slice(&said).unwrap_or_default(), FROM_PHONE)
}
/// The phone comes back to the computer whose key it kept.
pub async fn come<S: AsyncRead + AsyncWrite + Unpin>(mut s: S, mine: &[u8], theirs: &[u8]) -> Res<Met<S>> {
    knock(&mut s, Way::Known).await?;
    let first = opening(Way::Known);
    let mut h = Builder::new(KNOWN.parse()?)
        .local_private_key(mine)?
        .remote_public_key(theirs)?
        .prologue(&first)?
        .build_initiator()?;
    step_out(&mut h, &mut s, &[]).await?;
    step_in(&mut h, &mut s).await?;
    met(h, s, Hello::default(), TO_PHONE)
}
/// The computer hears a phone that says it is known. `known` decides, before anything is answered.
pub async fn welcome<S: AsyncRead + AsyncWrite + Unpin>(
    mut s: S,
    mine: &[u8],
    known: impl Fn(&[u8]) -> bool,
) -> Res<Option<Met<S>>> {
    let first = opening(Way::Known);
    let mut h = Builder::new(KNOWN.parse()?).local_private_key(mine)?.prologue(&first)?.build_responder()?;
    step_in(&mut h, &mut s).await?;
    let come = known(h.get_remote_static().unwrap_or_default());
    // it may know that it was taken off: only the holder of that phone's key can read this
    step_out(&mut h, &mut s, &[]).await?;
    let mut m = met(h, s, Hello::default(), FROM_PHONE)?;
    if !come {
        m.to.json(&crate::Out::Gone).await?;
        return Ok(None);
    }
    Ok(Some(m))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Ask, Out, Req};
    use tokio::io::duplex;

    fn hello() -> Hello {
        Hello { name: "جوال".into(), kind: "android".into() }
    }
    async fn door(s: &mut (impl AsyncRead + AsyncWrite + Unpin)) -> Way {
        let w = heard(s).await.unwrap().unwrap();
        answer(s, true).await.unwrap();
        w
    }
    #[tokio::test]
    async fn a_new_phone_with_the_code_and_the_same_digits_on_both() {
        let (pc, phone) = (new_keys().unwrap(), new_keys().unwrap());
        let code = new_code().unwrap();
        assert!(code.len() == 19 && code != new_code().unwrap());
        let (a, mut b) = duplex(4096);
        let (typed, me) = (code.to_lowercase().replace('-', " "), hello());
        let (x, y) = tokio::join!(pair(a, &phone.secret, &typed, &me), async {
            assert_eq!(door(&mut b).await, Way::New);
            paired(b, &pc.secret, &code).await
        });
        let (mut x, mut y) = (x.unwrap(), y.unwrap());
        assert!(x.digits == y.digits && x.digits.len() == 7 && y.hello == hello());
        assert!(x.who == pc.open && y.who == phone.open);
        // a long message goes in parts, and both ways at once
        let long = vec![7u8; 200_000];
        let (l, req) = (long.clone(), Req { n: 1, ask: Ask::Home { renew: true } });
        let (_, got, _, r) = tokio::join!(
            async { y.to.bytes(&l).await.unwrap() },
            x.from.bytes(),
            async { x.to.json(&req).await.unwrap() },
            y.from.json::<Req>()
        );
        assert!(got.unwrap() == long && r.unwrap() == req);
    }
    #[tokio::test]
    async fn a_wrong_code_a_stranger_and_another_version_do_not_come_in() {
        let (pc, phone, other) = (new_keys().unwrap(), new_keys().unwrap(), new_keys().unwrap());
        let ((a, mut b), me) = (duplex(4096), hello());
        let (_, y) = tokio::join!(pair(a, &phone.secret, "AAAA", &me), async {
            door(&mut b).await;
            paired(b, &pc.secret, "BBBB").await
        });
        assert!(matches!(y, Err(Fault::Lock)));
        // known, unknown, and a computer that is not his
        for (theirs, ok) in [(&phone.open, true), (&other.open, false)] {
            let (a, mut b) = duplex(4096);
            let (x, y) = tokio::join!(come(a, &phone.secret, &pc.open), async {
                assert_eq!(door(&mut b).await, Way::Known);
                welcome(b, &pc.secret, |k| k == theirs.as_slice()).await
            });
            assert_eq!(y.unwrap().is_some(), ok);
            if !ok {
                assert_eq!(x.unwrap().from.json::<Out>().await.unwrap(), Out::Gone);
            }
        }
        let (a, mut b) = duplex(4096);
        let (x, y) = tokio::join!(come(a, &phone.secret, &other.open), async {
            door(&mut b).await;
            welcome(b, &pc.secret, |_| true).await
        });
        assert!(x.is_err() && y.is_err());
        let (mut a, mut b) = duplex(4096);
        a.write_all(b"AMJL\x09\x02").await.unwrap();
        assert!(matches!(heard(&mut b).await, Err(Fault::Version(9))));
        assert_eq!(a.read_u8().await.unwrap(), 100 + PROTOCOL);
        let (mut a, mut b) = duplex(4096);
        a.write_all(b"GET / HTTP").await.unwrap();
        assert!(heard(&mut b).await.unwrap().is_none());
    }
    #[tokio::test]
    async fn a_message_said_again_or_changed_ends_the_talk() {
        let (pc, phone) = (new_keys().unwrap(), new_keys().unwrap());
        // somebody in the middle hands everything on, and one message twice
        let (a, mut m1) = duplex(65536);
        let (mut m2, mut b) = duplex(65536);
        tokio::spawn(async move {
            let mut first = [0; 6];
            m1.read_exact(&mut first).await.unwrap();
            m2.write_all(&first).await.unwrap();
            let ok = m2.read_u8().await.unwrap();
            m1.write_u8(ok).await.unwrap();
            let x = take(&mut m1).await.unwrap();
            put(&mut m2, &x).await.unwrap();
            let y = take(&mut m2).await.unwrap();
            put(&mut m1, &y).await.unwrap();
            let z = take(&mut m1).await.unwrap();
            put(&mut m2, &z).await.unwrap();
            put(&mut m2, &z).await.unwrap();
            std::future::pending::<()>().await;
        });
        let (x, y) = tokio::join!(come(a, &phone.secret, &pc.open), async {
            door(&mut b).await;
            welcome(b, &pc.secret, |_| true).await
        });
        let (mut x, mut y) = (x.unwrap(), y.unwrap().unwrap());
        x.to.json(&Req { n: 1, ask: Ask::StopAll { key: "k".into() } }).await.unwrap();
        assert!(y.from.json::<Req>().await.is_ok());
        assert!(matches!(y.from.json::<Req>().await, Err(Fault::Lock)));
    }
}
