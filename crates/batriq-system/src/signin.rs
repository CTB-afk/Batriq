//! Signing in at the address of an MCP server, by the rules of OAuth 2.1: in his own browser, on the page of the service itself.
//! The app sees neither his name nor his password. It gets a key for that one address, and he can take it back there.
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD as URL64;
use batriq_core::keep;
use batriq_core::text::{head, trim};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;
use url::Url;

/// So long he has to finish on the page.
const HIS_TIME: Duration = Duration::from_secs(300);

/// What was given. It is kept in the vault, and never shown.
#[derive(Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Signed {
    pub token: String,
    again: String,
    /// When it ends, in milliseconds. 0: it was not said.
    until: i64,
    at: String,
    client: String,
    secret: String,
    /// The address it is for. It is sent nowhere else.
    pub place: String,
}
impl std::fmt::Debug for Signed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Signed({})", self.place)
    }
}
impl Signed {
    pub fn old(&self) -> bool {
        self.until > 0 && batriq_core::when::now_ms() > self.until - 60_000
    }
    pub fn header(&self) -> (String, String) {
        ("Authorization".into(), format!("Bearer {}", self.token))
    }
}
fn secret() -> String {
    URL64.encode(Sha256::digest(format!("{}{}", uuid::Uuid::new_v4(), uuid::Uuid::new_v4())))
}
fn client() -> Result<reqwest::Client, String> {
    let b = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none());
    b.timeout(Duration::from_secs(20)).build().map_err(|e| e.to_string())
}
/// Sealed on the way, or on this computer.
fn sound(s: &str) -> Option<Url> {
    crate::mcp::clean_place(s).and_then(|u| Url::parse(&u).ok())
}
async fn read(c: &reqwest::Client, at: Url) -> Option<Value> {
    let r = c.get(at).header("accept", "application/json").send().await.ok()?;
    if !r.status().is_success() {
        return None;
    }
    let b = r.bytes().await.ok()?;
    if b.len() > 1_000_000 { None } else { serde_json::from_slice(&b).ok() }
}
/// `/.well-known/x`, before the path of the address and then without it.
fn known(of: &Url, name: &str) -> Vec<Url> {
    let path = of.path().trim_end_matches('/');
    let mut l = vec![format!("/.well-known/{name}{path}"), format!("/.well-known/{name}")];
    if name == "openid-configuration" {
        l.push(format!("{path}/.well-known/{name}"));
    }
    l.dedup();
    l.into_iter().filter_map(|p| of.join(&p).ok()).collect()
}
async fn first(c: &reqwest::Client, l: Vec<Url>) -> Option<Value> {
    for u in l {
        if let Some(v) = read(c, u).await {
            return Some(v);
        }
    }
    None
}
struct Desk {
    page: Url,
    keys: Url,
    join: Option<Url>,
    scope: String,
    issuer: String,
    /// The address, as the service itself writes it.
    about: String,
}
async fn desk_of(c: &reqwest::Client, place: &Url) -> Result<Desk, String> {
    let none = || "الخادم يطلب تسجيل دخول، لكنه ما قال من وين. استخدم قيمته السرية بدلاً منه.".to_string();
    // it says itself where: in its refusal, or in the place every server keeps for that
    let r = c.post(place.clone()).header("accept", "application/json, text/event-stream").json(&json!({})).send().await;
    let r = r.map_err(|_| "ما قدرنا نوصل إلى العنوان.".to_string())?;
    let said = r.headers().get("www-authenticate").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let part = |k: &str| {
        let rest = said.split_once(&format!("{k}=\""))?.1;
        rest.split_once('"').map(|x| x.0.to_string())
    };
    let mut l = known(place, "oauth-protected-resource");
    // only from the same service: nobody else says where he signs in for it
    let own = part("resource_metadata").and_then(|u| sound(&u)).filter(|u| u.origin() == place.origin());
    l.splice(0..0, own);
    let about = first(c, l).await.unwrap_or_default();
    let of = about["authorization_servers"][0].as_str().unwrap_or("").to_string();
    let of = if of.is_empty() { place.origin().ascii_serialization() } else { of };
    let of = sound(&of).ok_or_else(none)?;
    let l = [known(&of, "oauth-authorization-server"), known(&of, "openid-configuration")].concat();
    let v = first(c, l).await.ok_or_else(none)?;
    let at = |k: &str| v[k].as_str().and_then(sound);
    let issuer = v["issuer"].as_str().unwrap_or("").to_string();
    if issuer.trim_end_matches('/') != of.as_str().trim_end_matches('/') {
        return Err("صفحة تسجيل الدخول ما تطابق الخادم، فما فتحناها.".into());
    }
    let methods = v["code_challenge_methods_supported"].as_array().cloned().unwrap_or_default();
    if !methods.iter().any(|m| m == "S256") {
        return Err("تسجيل الدخول عند هذا الخادم بطريقة قديمة غير آمنة، فما فتحناه.".into());
    }
    let words = |v: &Value| {
        let l: Vec<&str> = v.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        l.join(" ")
    };
    Ok(Desk {
        page: at("authorization_endpoint").ok_or_else(none)?,
        keys: at("token_endpoint").ok_or_else(none)?,
        join: at("registration_endpoint"),
        scope: part("scope").unwrap_or_else(|| words(&about["scopes_supported"])),
        issuer,
        about: about["resource"].as_str().unwrap_or(place.as_str()).to_string(),
    })
}
async fn form(c: &reqwest::Client, at: &Url, l: &[(&str, &str)]) -> Result<Value, String> {
    let body = url::form_urlencoded::Serializer::new(String::new()).extend_pairs(l).finish();
    let r = c.post(at.clone()).header("content-type", "application/x-www-form-urlencoded").body(body);
    let r = r.header("accept", "application/json").send().await;
    let r = r.map_err(|_| "انقطع الاتصال أثناء تسجيل الدخول.".to_string())?;
    let v: Value = serde_json::from_slice(&r.bytes().await.unwrap_or_default()).unwrap_or_default();
    if v["access_token"].is_string() {
        return Ok(v);
    }
    let why = v["error_description"].as_str().or(v["error"].as_str()).unwrap_or("");
    Err(format!("الخادم ما قبل تسجيل الدخول. {}", head(trim(why), 160)))
}
fn taken(v: &Value, old: Signed) -> Signed {
    let secs = v["expires_in"].as_i64().or_else(|| v["expires_in"].as_str()?.parse().ok()).unwrap_or(0);
    Signed {
        token: v["access_token"].as_str().unwrap_or("").into(),
        again: v["refresh_token"].as_str().map_or(old.again.clone(), Into::into),
        until: if secs > 0 { batriq_core::when::now_ms() + secs * 1000 } else { 0 },
        ..old
    }
}
/// Waits until his browser comes back with the answer. Anything else that knocks gets nothing.
async fn came(l: &tokio::net::TcpListener, state: &str) -> Result<(String, String), String> {
    const DONE: &str = "<!doctype html><html lang=\"ar\" dir=\"rtl\"><meta charset=\"utf-8\"><title>بطريق</title><body style=\"font:18px system-ui;display:grid;place-items:center;min-height:90vh;color-scheme:light dark\"><p>TEXT</p></body></html>";
    loop {
        let Ok((mut s, _)) = l.accept().await else { continue };
        let mut b = vec![0; 8192];
        let n = tokio::time::timeout(Duration::from_secs(5), s.read(&mut b)).await;
        let Ok(Ok(n)) = n else { continue };
        let ask = String::from_utf8_lossy(&b[..n]).into_owned();
        let to = ask.lines().next().and_then(|x| x.strip_prefix("GET ")?.split(' ').next()).unwrap_or("");
        let u = Url::parse("http://127.0.0.1/").and_then(|u| u.join(to)).ok();
        let q = |k: &str| u.iter().flat_map(Url::query_pairs).find(|x| x.0 == k).map(|x| x.1.into_owned());
        let ours = u.as_ref().is_some_and(|u| u.path() == "/signed-in") && q("state").as_deref() == Some(state);
        let text = match (ours, q("code").is_some()) {
            (false, _) => "",
            (_, true) => "تم. ارجع إلى بطريق، وتقدر تقفل هذه الصفحة.",
            _ => "ما تم تسجيل الدخول. ارجع إلى بطريق.",
        };
        let body = if ours { DONE.replace("TEXT", text) } else { String::new() };
        let first = if ours { "200 OK" } else { "404 Not Found" };
        let all = format!(
            "HTTP/1.1 {first}\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\ncache-control: no-store\r\nreferrer-policy: no-referrer\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = s.write_all(all.as_bytes()).await;
        let _ = s.shutdown().await;
        if ours {
            let why = || head(&q("error_description").or(q("error")).unwrap_or_default(), 160).to_string();
            return q("code")
                .map(|c| (c, q("iss").unwrap_or_default()))
                .ok_or_else(|| format!("ما تم تسجيل الدخول. {}", why()));
        }
    }
}
/// His own browser. Where stand-ins are tried, a page of this computer is followed without one, and no other is opened.
pub fn show(url: &str) -> std::io::Result<()> {
    if !crate::programs::faked() {
        return crate::shell::web(url);
    }
    let here = Url::parse(url).is_ok_and(|u| u.host_str() == Some("127.0.0.1"));
    let url = url.to_string();
    if here {
        tokio::spawn(async move { reqwest::get(url).await.map(drop) });
    }
    Ok(())
}
/// Opens the page of the service with `show`, and waits for him to finish there.
pub async fn sign_in(
    place: &str,
    show: impl FnOnce(&str) -> std::io::Result<()>,
    stop: &CancellationToken,
) -> Result<Signed, String> {
    let place = sound(place).ok_or("العنوان غير صحيح. يبدأ بـ https، أو http على جهازك فقط.")?;
    let c = client()?;
    let d = desk_of(&c, &place).await?;
    let l = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.map_err(|e| e.to_string())?;
    let back = format!("http://127.0.0.1:{}/signed-in", l.local_addr().map_err(|e| e.to_string())?.port());
    let none = "هذا الخادم ما يقبل تطبيقات جديدة. استخدم قيمته السرية بدلاً من تسجيل الدخول.";
    let join = d.join.ok_or(none)?;
    let me = json!({
        "client_name": "Batriq", "redirect_uris": [back], "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"], "token_endpoint_auth_method": "none", "application_type": "native"
    });
    let r = c.post(join).json(&me).send().await.map_err(|_| "انقطع الاتصال أثناء تسجيل الدخول.")?;
    let v: Value = serde_json::from_slice(&r.bytes().await.unwrap_or_default()).unwrap_or_default();
    let id = v["client_id"].as_str().ok_or(none)?.to_string();
    let hidden = v["client_secret"].as_str().unwrap_or("").to_string();
    let (state, proof) = (secret(), secret());
    let mut page = d.page;
    {
        let mut q = page.query_pairs_mut();
        q.append_pair("response_type", "code").append_pair("client_id", &id).append_pair("redirect_uri", &back);
        q.append_pair("state", &state).append_pair("code_challenge_method", "S256");
        q.append_pair("code_challenge", &URL64.encode(Sha256::digest(&proof))).append_pair("resource", &d.about);
        if !d.scope.is_empty() {
            q.append_pair("scope", &d.scope);
        }
    }
    show(page.as_str()).map_err(|_| "ما انفتح متصفحك.".to_string())?;
    let (code, iss) = tokio::select! {
        r = came(&l, &state) => r?,
        () = stop.cancelled() => return Err("أوقفته أنت.".into()),
        () = tokio::time::sleep(HIS_TIME) => return Err("انتهى الوقت قبل ما يكتمل تسجيل الدخول.".into()),
    };
    if !iss.is_empty() && iss != d.issuer {
        return Err("صفحة تسجيل الدخول ما تطابق الخادم، فما فتحناها.".into());
    }
    let mut q = vec![
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("redirect_uri", &back),
        ("client_id", &id),
        ("code_verifier", &proof),
        ("resource", &d.about),
    ];
    if !hidden.is_empty() {
        q.push(("client_secret", &hidden));
    }
    let v = form(&c, &d.keys, &q).await?;
    let to =
        Signed { at: d.keys.to_string(), client: id, secret: hidden, place: place.to_string(), ..Default::default() };
    tracing::info!("signed in at {}", keep::hex(place.as_str().as_bytes()));
    Ok(taken(&v, to))
}
/// A key that has ended is changed for a new one, without him. An error: he signs in once more.
pub async fn renew(s: &Signed) -> Result<Signed, String> {
    let again = "انتهى تسجيل دخولك في هذا الخادم. سجّل دخولك مرة ثانية.";
    let at = sound(&s.at).filter(|_| !s.again.is_empty()).ok_or(again)?;
    let mut q = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", s.again.as_str()),
        ("client_id", s.client.as_str()),
        ("resource", s.place.as_str()),
    ];
    if !s.secret.is_empty() {
        q.push(("client_secret", &s.secret));
    }
    match form(&client()?, &at, &q).await {
        Ok(v) => Ok(taken(&v, s.clone())),
        Err(e) if e.starts_with("انقطع") => Err(e),
        Err(_) => Err(again.into()),
    }
}
