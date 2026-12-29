//! Asks a model over the web, or on this computer, in the words its service understands. Never follows a redirect: a key goes where he said and nowhere else.
use crate::programs::{MemberError, Reply, Trouble};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use batriq_core::link::{Caps, Link, Maker, Place, at_least};
use batriq_core::model::Spent;
use batriq_core::re;
use batriq_core::text::{Find, head, trim};
use futures_util::StreamExt;
use reqwest::{Client, RequestBuilder, Response, StatusCode, redirect};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// A model, and the key it needs.
#[derive(Clone, Default)]
pub struct Served {
    pub link: Link,
    pub key: Option<String>,
}
impl std::fmt::Debug for Served {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} at {}", self.link.model, self.link.host())
    }
}
/// One model its service offers.
#[derive(Debug, Clone, PartialEq)]
pub struct Offered {
    pub id: String,
    pub name: String,
    pub caps: Caps,
}
/// Hears the answer while it is being written.
pub type Ear = Arc<dyn Fn(&str) + Send + Sync>;
pub struct Question {
    pub prompt: String,
    /// Whole paths.
    pub images: Vec<PathBuf>,
    pub stop: CancellationToken,
    pub ear: Option<Ear>,
}
const VERSION: &str = "2026-10-21";
/// So long nothing at all may come. A model on this computer is first read from the disk.
const SILENT: Duration = Duration::from_secs(300);
const WHOLE: Duration = Duration::from_secs(20 * 60);
/// What a service may write when it does not say how much it can.
const OUT: f64 = 16_000.0;

fn client(l: &Link) -> Result<Client, MemberError> {
    let b = Client::builder()
        .redirect(redirect::Policy::none())
        .connect_timeout(Duration::from_secs(if l.place() == Place::Far { 15 } else { 4 }))
        .read_timeout(SILENT)
        .timeout(WHOLE);
    // what stays here goes through nobody on the way
    let b = if l.place() == Place::Far { b } else { b.no_proxy() };
    b.build().map_err(|e| MemberError::new(format!("{e:#}"), Trouble::Other))
}
/// The root of a program that speaks its own words beside OpenAI's.
fn root(l: &Link) -> String {
    l.url.trim_end_matches("/v1").to_string()
}
fn signed(b: RequestBuilder, s: &Served) -> RequestBuilder {
    match (&s.key, s.link.maker) {
        (Some(k), Maker::Anthropic) => b.header("x-api-key", k).header("anthropic-version", VERSION),
        (None, Maker::Anthropic) => b.header("anthropic-version", VERSION),
        (Some(k), _) => b.bearer_auth(k),
        (None, _) => b,
    }
}
fn no_way(s: &Served, e: &reqwest::Error) -> MemberError {
    let n = s.link.label();
    if e.is_timeout() && !e.is_connect() {
        return MemberError::new(format!("لم يرد {n} خلال الوقت المحدد."), Trouble::Slow);
    }
    let why = if s.link.maker.own() {
        format!("ما قدرنا نوصل إلى {n}. تأكد أن {} شغال.", s.link.maker.name())
    } else {
        format!("ما قدرنا نوصل إلى {n}.")
    };
    MemberError::new(why, Trouble::Net)
}
/// What a service said was wrong, in its own words, without the key or anything like it.
fn words(s: &Served, body: &str) -> String {
    let v: Value = serde_json::from_str(body).unwrap_or_default();
    let e = &v["error"];
    let t = e["message"].as_str().or(e.as_str()).or(v["message"].as_str()).unwrap_or("");
    let t = s.key.as_deref().filter(|k| !k.is_empty()).map_or_else(|| t.to_string(), |k| t.replace(k, "‹مفتاح›"));
    head(&batriq_core::secrets::hide(&t).0, 240).to_string()
}
fn refused(s: &Served, code: StatusCode, body: &str) -> MemberError {
    let (n, w) = (s.link.label(), words(s, body));
    let more = if w.is_empty() { String::new() } else { format!(" قال: {w}") };
    let (text, kind) = match code.as_u16() {
        401 | 403 => (format!("{n} لم يقبل المفتاح."), Trouble::Login),
        402 => (format!("خلص رصيدك في {n}."), Trouble::Limit),
        429 => (format!("وصل {n} إلى حد الطلبات."), Trouble::Limit),
        404 => (format!("{n}: النموذج «{}» غير موجود هناك.", s.link.model), Trouble::Other),
        413 => (format!("الطلب أطول مما يقرأه {n}."), Trouble::Other),
        300..=399 => (format!("{n} يحوّل إلى عنوان ثانٍ، وما نرسل مفتاحك إلى غير العنوان الذي كتبته."), Trouble::Other),
        408 | 500..=599 => (format!("خدمة {n} لا ترد الآن."), Trouble::Net),
        c => (format!("{n} رفض الطلب ({c})."), Trouble::Other),
    };
    MemberError::new(text + &more, kind)
}
async fn get(s: &Served, url: &str) -> Result<Value, MemberError> {
    let r = signed(client(&s.link)?.get(url), s).timeout(Duration::from_secs(20)).send().await;
    let r = r.map_err(|e| no_way(s, &e))?;
    let code = r.status();
    let body = whole(s, r).await?;
    if !code.is_success() {
        return Err(refused(s, code, &body));
    }
    serde_json::from_str(&body).map_err(|_| MemberError::new("العنوان رد بشيء غير متوقع. تأكد منه.", Trouble::Other))
}
/// At most 8 MB: a list of models is far less.
async fn whole(s: &Served, r: Response) -> Result<String, MemberError> {
    let (mut out, mut from) = (Vec::new(), r.bytes_stream());
    while let Some(b) = from.next().await {
        out.extend_from_slice(&b.map_err(|e| no_way(s, &e))?);
        if out.len() > 8_000_000 {
            break;
        }
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}
fn known() -> Caps {
    Caps { ok: Some(true), ..Default::default() }
}
/// The models of this program that turn words into numbers. It offers them, or says nothing of them.
pub async fn sensers(s: &Served) -> Result<Vec<String>, MemberError> {
    let l = &s.link;
    let named = |n: &str| re!(r"embed|bge-|bge:|minilm|\be5\b|gte-", "i").is(n);
    let (at, own) = match l.maker {
        Maker::Ollama => (format!("{}/api/tags", l.url), false),
        Maker::LmStudio => (format!("{}/api/v0/models", root(l)), true),
        _ => (format!("{}/models", l.url), false),
    };
    let j = get(s, &at).await?;
    let all = j["models"].as_array().or(j["data"].as_array()).cloned().unwrap_or_default();
    let of = |m: &Value| {
        let n = m["id"].as_str().or(m["name"].as_str())?;
        (if own { m["type"] == "embeddings" } else { m["type"] == "embeddings" || named(n) }).then(|| n.to_string())
    };
    Ok(all.iter().filter_map(of).collect())
}
/// Each text as numbers, in the same order. `ask`: it is what is looked for, not what is looked in.
pub async fn sense(s: &Served, model: &str, l: &[String], ask: bool) -> Result<Vec<Vec<f32>>, MemberError> {
    // some of them were taught with a word before each
    let n = model.to_lowercase();
    let before = match (n.contains("nomic"), re!(r"\be5\b").is(&n), ask) {
        (true, _, true) => "search_query: ",
        (true, _, false) => "search_document: ",
        (_, true, true) => "query: ",
        (_, true, false) => "passage: ",
        _ => "",
    };
    let input: Vec<String> = l.iter().map(|t| format!("{before}{t}")).collect();
    let ollama = s.link.maker == Maker::Ollama;
    let at = if ollama { format!("{}/api/embed", s.link.url) } else { format!("{}/embeddings", s.link.url) };
    let r = signed(client(&s.link)?.post(at), s).timeout(Duration::from_secs(120));
    let r = r.json(&json!({ "model": model, "input": input })).send().await.map_err(|e| no_way(s, &e))?;
    let code = r.status();
    let body = whole(s, r).await?;
    if !code.is_success() {
        return Err(refused(s, code, &body));
    }
    let j: Value = serde_json::from_str(&body).unwrap_or_default();
    let numbers = |v: &Value| -> Vec<f32> {
        v.as_array().into_iter().flatten().filter_map(Value::as_f64).map(|x| x as f32).collect()
    };
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let out: Vec<Vec<f32>> = if ollama {
        list(&j["embeddings"]).iter().map(numbers).collect()
    } else {
        let mut d = list(&j["data"]);
        d.sort_by_key(|x| x["index"].as_u64());
        d.iter().map(|x| numbers(&x["embedding"])).collect()
    };
    if out.len() == l.len() && out.iter().all(|v| !v.is_empty()) {
        return Ok(out);
    }
    Err(MemberError::new("هذا النموذج ما يصلح للبحث بالمعنى.", Trouble::Other))
}
fn has(v: &Value, what: &str) -> Option<bool> {
    Some(v.as_array()?.iter().any(|x| x == what))
}
/// The models that are there. This costs nothing at any of the services.
pub async fn models(s: &Served) -> Result<Vec<Offered>, MemberError> {
    if s.link.maker.cli() {
        return crate::cli::models(s).await;
    }
    let l = &s.link;
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    if l.maker == Maker::Ollama {
        let j = get(s, &format!("{}/api/tags", l.url)).await?;
        let l = list(&j["models"]).into_iter().map(|m| Offered {
            id: text(&m["name"]),
            name: text(&m["name"]),
            caps: known(),
        });
        return Ok(l.filter(|m| !m.id.is_empty()).collect());
    }
    if l.maker == Maker::LmStudio
        && let Ok(j) = get(s, &format!("{}/api/v0/models", root(l))).await
    {
        // it says more in its own words
        let l = list(&j["data"]).into_iter().filter(|m| m["type"] != "embeddings").map(|m| Offered {
            id: text(&m["id"]),
            name: text(&m["id"]),
            caps: Caps {
                context: m["loaded_context_length"].as_f64().or(m["max_context_length"].as_f64()),
                images: m["type"].as_str().map(|t| t == "vlm"),
                loaded: m["state"].as_str().map(|x| x == "loaded"),
                ..known()
            },
        });
        return Ok(l.collect());
    }
    if l.maker == Maker::OpenRouter {
        // its list is open to everyone, so the key is tried by itself
        get(s, &format!("{}/key", l.url)).await?;
    }
    let page = if l.maker == Maker::Anthropic { "?limit=1000" } else { "" };
    let j = get(s, &format!("{}/models{page}", l.url)).await?;
    let props = if l.maker == Maker::LlamaCpp {
        get(s, &format!("{}/props", root(l))).await.unwrap_or_default()
    } else {
        Value::Null
    };
    let price = |v: &Value| v.as_str().and_then(|x| x.parse::<f64>().ok()).map(|x| x * 1e6);
    let one = |m: Value| {
        let id = text(&m["id"]);
        let id = id.strip_prefix("models/").unwrap_or(&id).to_string();
        let caps = match l.maker {
            Maker::Anthropic => Caps {
                context: m["max_input_tokens"].as_f64().filter(|n| *n > 0.0),
                out: m["max_tokens"].as_f64().filter(|n| *n > 0.0),
                images: m["capabilities"]["image_input"]["supported"].as_bool(),
                ..known()
            },
            Maker::OpenRouter => Caps {
                context: m["context_length"].as_f64(),
                out: m["top_provider"]["max_completion_tokens"].as_f64(),
                images: has(&m["architecture"]["input_modalities"], "image"),
                price_in: price(&m["pricing"]["prompt"]),
                price_out: price(&m["pricing"]["completion"]),
                ..known()
            },
            Maker::LlamaCpp => Caps {
                context: props["default_generation_settings"]["n_ctx"].as_f64(),
                images: props["modalities"]["vision"].as_bool(),
                ..known()
            },
            _ => known(),
        };
        let name = m["display_name"].as_str().or(m["name"].as_str()).unwrap_or(&id).to_string();
        Offered { id, name, caps }
    };
    Ok(list(&j["data"]).into_iter().map(one).filter(|m| !m.id.is_empty()).collect())
}
/// Does it answer, is the model there, and what can it do? Nothing is asked of the model itself, so it costs nothing.
pub async fn probe(s: &Served) -> Caps {
    if s.link.maker.cli() {
        return crate::cli::probe(s).await;
    }
    let failed = |e: MemberError| Caps { ok: Some(false), why: e.text, ..Default::default() };
    let l = match models(s).await {
        Ok(l) => l,
        Err(e) => return failed(e),
    };
    let same = |a: &str| a == s.link.model || a.strip_suffix(":latest") == Some(&s.link.model);
    let Some(m) = l.into_iter().find(|m| same(&m.id)) else {
        return failed(refused(s, StatusCode::NOT_FOUND, ""));
    };
    if s.link.maker != Maker::Ollama {
        return m.caps;
    }
    let r = client(&s.link).map(|c| c.post(format!("{}/api/show", s.link.url)).json(&json!({ "model": s.link.model })));
    let Ok(r) = r else { return m.caps };
    let j: Value = match signed(r, s).timeout(Duration::from_secs(20)).send().await {
        Ok(r) => r.json().await.unwrap_or_default(),
        Err(_) => return m.caps,
    };
    let size = |(k, v): (&String, &Value)| k.ends_with(".context_length").then(|| v.as_f64()).flatten();
    Caps {
        context: j["model_info"].as_object().and_then(|o| o.iter().find_map(size)),
        images: has(&j["capabilities"], "vision"),
        ..known()
    }
}
/// What it is thinking to itself is not part of what it says.
pub(crate) fn aloud(t: &str) -> String {
    let t = trim(t);
    match (t.starts_with("<think>"), t.split_once("</think>")) {
        (_, Some((_, rest))) => trim(rest).to_string(),
        (true, None) => String::new(),
        _ => t.to_string(),
    }
}
async fn pictures(q: &Question) -> Vec<(&'static str, String)> {
    let mut out = vec![];
    for p in &q.images {
        let Ok(b) = tokio::fs::read(p).await else { continue };
        let kind = match b.as_slice() {
            [0x89, b'P', ..] => "image/png",
            [0xff, 0xd8, ..] => "image/jpeg",
            [b'R', b'I', b'F', b'F', ..] => "image/webp",
            _ => continue,
        };
        out.push((kind, BASE64_STANDARD.encode(b)));
    }
    out
}
fn body(s: &Served, prompt: &str, pics: &[(&str, String)]) -> (String, Value) {
    let l = &s.link;
    match l.maker {
        Maker::Ollama => {
            // without a number it cuts the beginning off a long request and says nothing
            let need = (prompt.len() / 2 + 8192).next_multiple_of(4096) as f64;
            let ctx = need.min(l.caps.context.unwrap_or(32_768.0)) as u64;
            let mut m = json!({ "role": "user", "content": prompt });
            if !pics.is_empty() {
                m["images"] = json!(pics.iter().map(|p| &p.1).collect::<Vec<_>>());
            }
            (
                format!("{}/api/chat", l.url),
                json!({ "model": l.model, "messages": [m], "stream": true, "options": { "num_ctx": ctx } }),
            )
        }
        Maker::Anthropic => {
            let mut c: Vec<Value> = pics
                .iter()
                .map(|(t, d)| json!({ "type": "image", "source": { "type": "base64", "media_type": t, "data": d } }))
                .collect();
            c.push(json!({ "type": "text", "text": prompt }));
            let most = l.caps.out.unwrap_or(OUT).min(32_000.0) as u64;
            (
                format!("{}/messages", l.url),
                json!({ "model": l.model, "max_tokens": most, "stream": true, "messages": [{ "role": "user", "content": c }] }),
            )
        }
        _ => {
            let content = if pics.is_empty() {
                json!(prompt)
            } else {
                let mut c = vec![json!({ "type": "text", "text": prompt })];
                c.extend(pics.iter().map(
                    |(t, d)| json!({ "type": "image_url", "image_url": { "url": format!("data:{t};base64,{d}") } }),
                ));
                json!(c)
            };
            let mut b =
                json!({ "model": l.model, "stream": true, "messages": [{ "role": "user", "content": content }] });
            if l.maker != Maker::OpenRouter {
                b["stream_options"] = json!({ "include_usage": true });
            }
            (format!("{}/chat/completions", l.url), b)
        }
    }
}
/// What has come of a reply so far.
#[derive(Default)]
struct Coming {
    text: String,
    spent: Spent,
    over: bool,
    wrong: Option<(String, Trouble)>,
}
impl Coming {
    /// One piece as the service sends it. Gives the words in it, and whether it is only thinking.
    fn piece(&mut self, maker: Maker, j: &Value) -> (String, bool) {
        if !j["error"].is_null() {
            let e = &j["error"];
            let kind = match e["type"].as_str().or(e["code"].as_str()).unwrap_or("") {
                "overloaded_error" | "api_error" => Trouble::Net,
                "rate_limit_error" => Trouble::Limit,
                _ if e["code"] == 429 => Trouble::Limit,
                _ if e["code"].as_i64().is_some_and(|c| c >= 500) => Trouble::Net,
                _ => Trouble::Other,
            };
            self.wrong = Some((j.to_string(), kind));
            return Default::default();
        }
        let n = |v: &Value| v.as_f64();
        let word = |v: &Value| v.as_str().unwrap_or("").to_string();
        let (say, think) = match maker {
            Maker::Ollama => {
                if j["done"] == true {
                    self.over = true;
                    (self.spent.read, self.spent.wrote) = (n(&j["prompt_eval_count"]), n(&j["eval_count"]));
                }
                (word(&j["message"]["content"]), !word(&j["message"]["thinking"]).is_empty())
            }
            Maker::Anthropic => {
                let u = if j["type"] == "message_start" { &j["message"]["usage"] } else { &j["usage"] };
                let cached = n(&u["cache_read_input_tokens"]);
                self.spent.read = n(&u["input_tokens"]).map(|x| x + cached.unwrap_or(0.0)).or(self.spent.read);
                self.spent.again = cached.or(self.spent.again);
                self.spent.wrote = n(&u["output_tokens"]).or(self.spent.wrote);
                self.over |= j["type"] == "message_stop";
                (word(&j["delta"]["text"]), j["delta"]["type"] == "thinking_delta")
            }
            _ => {
                let u = &j["usage"];
                if u.is_object() {
                    self.spent.read = n(&u["prompt_tokens"]).or(self.spent.read);
                    self.spent.wrote = n(&u["completion_tokens"]).or(self.spent.wrote);
                    self.spent.again = n(&u["prompt_tokens_details"]["cached_tokens"]).or(self.spent.again);
                    self.spent.cost = n(&u["cost"]).or(self.spent.cost);
                }
                let c = &j["choices"][0];
                self.over |= c["finish_reason"].is_string();
                let d = &c["delta"];
                let think = !word(&d["reasoning_content"]).is_empty() || !word(&d["reasoning"]).is_empty();
                (word(&d["content"]), think)
            }
        };
        self.text += &say;
        (say, think)
    }
}
/// The JSON in one line of a stream: whole lines from Ollama, `data:` from the others.
fn of_line(l: &str) -> Option<Value> {
    let l = trim(l);
    let l = l.strip_prefix("data:").map_or(l, trim);
    if l.starts_with('{') { serde_json::from_str(l).ok() } else { None }
}
/// One question, and its whole answer.
pub async fn ask(s: &Served, q: Question) -> Result<Reply, MemberError> {
    if s.link.maker.cli() {
        return crate::cli::ask(s, q).await;
    }
    let stop = q.stop.clone();
    tokio::select! {
        () = stop.cancelled() => Err(MemberError::new("أوقفته أنت.", Trouble::Stopped)),
        r = asked(s, q) => r,
    }
}
async fn asked(s: &Served, mut q: Question) -> Result<Reply, MemberError> {
    let l = &s.link;
    let sees = l.caps.images == Some(true);
    if !sees && !q.images.is_empty() {
        q.prompt += "\n\n(مع هذا الطلب صور لا تصلك، لأنك نموذج نص فقط. لا تقل إنك رأيتها.)";
        q.images.clear();
    }
    if l.caps.context.is_some_and(|c| at_least(&q.prompt) as f64 > c) {
        let text = format!("الطلب أطول مما يقرأه {} مرة واحدة.", l.label());
        return Err(MemberError::new(text, Trouble::Other));
    }
    let pics = pictures(&q).await;
    let (url, b) = body(s, &q.prompt, &pics);
    let r = signed(client(l)?.post(url), s).json(&b).send().await.map_err(|e| no_way(s, &e))?;
    let code = r.status();
    if !code.is_success() {
        return Err(refused(s, code, &whole(s, r).await.unwrap_or_default()));
    }
    let tell = |v: Value| {
        if let Some(e) = &q.ear {
            e(&v.to_string());
        }
    };
    let begin = |what: &str| json!({ "type": "stream_event", "event": { "content_block": { "type": what } } });
    let (mut c, mut from, mut rest, mut mood) = (Coming::default(), r.bytes_stream(), Vec::new(), "");
    while let Some(b) = from.next().await {
        rest.extend_from_slice(&b.map_err(|e| no_way(s, &e))?);
        while let Some(at) = rest.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = rest.drain(..=at).collect();
            let Some(j) = of_line(&String::from_utf8_lossy(&line)) else { continue };
            let (say, think) = c.piece(l.maker, &j);
            let inner = think || (c.text.starts_with("<think>") && !c.text.contains("</think>"));
            let now = if inner { "thinking" } else { "text" };
            if (inner || !say.is_empty()) && mood != now {
                mood = now;
                tell(begin(now));
            }
            if !inner && !say.is_empty() {
                let d = json!({ "type": "text_delta", "text": say });
                tell(json!({ "type": "stream_event", "event": { "delta": d } }));
            }
        }
        if c.text.len() > 4_000_000 {
            return Err(MemberError::new(format!("كتب {} أكثر من اللازم فتوقف.", l.label()), Trouble::Other));
        }
    }
    if let Some(j) = of_line(&String::from_utf8_lossy(&rest)) {
        c.piece(l.maker, &j);
    }
    if let Some((said, kind)) = c.wrong {
        let w = words(s, &said);
        return Err(MemberError::new(format!("توقف {} في منتصف الرد. {w}", l.label()), kind));
    }
    let text = aloud(&c.text);
    if !c.over {
        return Err(MemberError::new(format!("انقطع الاتصال مع {} قبل ما يكمل رده.", l.label()), Trouble::Net));
    }
    if text.is_empty() {
        return Err(MemberError::new(format!("رد {} فاضي.", l.label()), Trouble::Other));
    }
    let price = |n: Option<f64>, p: Option<f64>| Some(n? * p? / 1e6);
    let own = price(c.spent.read, l.caps.price_in).zip(price(c.spent.wrote, l.caps.price_out)).map(|(a, b)| a + b);
    let cost = if l.maker.own() { None } else { c.spent.cost.or(own) };
    let spent = Spent { models: vec![l.model.clone()], cost, ..c.spent };
    Ok(Reply { text, spent: Some(spent), ..Default::default() })
}
