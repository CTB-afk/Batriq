//! The ready connectors that go to a service by a key he made there himself: the designs of Figma, and GitLab where its program is not on the computer. They only read.
use crate::connect::words_for;
use crate::mcp::clean_place;
use batriq_core::re;
use batriq_core::text::{Find, brief, head, trim};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::time::Duration;
use url::Url;

const MOST: usize = 60_000_000;

/// Where each of them is, unless he has one of his own.
pub fn home_of(id: &str) -> String {
    let made = std::env::var("BATRIQ_FAKE_SERVICES").ok().filter(|_| crate::programs::faked());
    let home = match id {
        "figma" => "https://api.figma.com",
        "gitlab" => "https://gitlab.com",
        _ => "",
    };
    made.unwrap_or_else(|| home.into())
}
/// One address read with his key. It goes to that address and to no other.
async fn get(id: &str, base: &str, key: &str, path: &str) -> Result<Value, String> {
    let at = clean_place(base).and_then(|b| Url::parse(&b).ok()?.join(path).ok());
    let at = at.ok_or("العنوان غير صحيح. يبدأ بـ https، أو http على جهازك فقط.")?;
    let b = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(60));
    let c = if at.scheme() == "https" { b } else { b.no_proxy() }.build().map_err(|e| e.to_string())?;
    let name = if id == "figma" { "X-Figma-Token" } else { "PRIVATE-TOKEN" };
    let r = c.get(at).header(name, trim(key)).header("user-agent", "Batriq").send().await;
    let mut r = r.map_err(|e| {
        if e.is_timeout() {
            "ما رد في الوقت المحدد."
        } else {
            "ما قدرنا نوصل إلى العنوان."
        }
    })?;
    let status = r.status().as_u16();
    let mut all = vec![];
    while let Some(b) = r.chunk().await.map_err(|_| "انقطع الاتصال قبل ما يكتمل الرد.")? {
        all.extend_from_slice(&b);
        if all.len() > MOST {
            return Err("الملف أكبر من أن يُقرأ كاملاً. اطلب إطاراً واحداً منه.".into());
        }
    }
    let v: Value = serde_json::from_slice(&all).unwrap_or_default();
    let why = brief(v["err"].as_str().or(v["message"].as_str()).unwrap_or(""), 160);
    match status {
        200 if !v.is_null() => Ok(v),
        403 if re!("scope", "i").is(&why) => Err("المفتاح ما يسمح بهذا. أعطه إذن قراءة الملفات من صفحة الخدمة.".into()),
        401 | 403 => Err("الخدمة ما قبلت المفتاح. تأكد منه، أو سوّ واحداً جديداً.".into()),
        404 => Err("ما لقيناه هناك، أو حسابك ما يشوفه.".into()),
        429 => Err("وصلت حد الطلبات عند الخدمة. جرّب بعد شوي.".into()),
        _ => Err(format!("الخدمة ردت بخطأ ({status}). {why}")),
    }
}
/// Whether the service knows this key.
pub async fn known(id: &str, base: &str, key: &str) -> Result<(), String> {
    let path = if id == "figma" { "/v1/me" } else { "/api/v4/user" };
    match get(id, base, key, path).await {
        // a key for the files only is all it needs
        Err(e) if e.starts_with("المفتاح ما يسمح") => Ok(()),
        r => r.map(drop),
    }
}
pub async fn read(id: &str, base: &str, key: &str, tool: &str, a: &Value) -> Result<String, String> {
    if id == "figma" {
        return figma(base, key, tool, a).await.map(|v| v.to_string());
    }
    if a["repo"].as_str().unwrap_or("").is_empty() {
        return Err("اسم المستودع غير صحيح. مثاله owner/name".into());
    }
    let l = words_for(id, tool, a)?;
    let path = l.get(1).ok_or("هذه الأداة غير موجودة.")?;
    get(id, base, key, &format!("/api/v4/{path}")).await.map(|v| head(&v.to_string(), 60_000).into())
}

// ---- Figma ----
/// The file of a link, and the place in it that the link points at.
pub fn figma_link(s: &str) -> Option<(String, Option<String>)> {
    let s = trim(s);
    if re!(r"^[A-Za-z0-9]{10,64}$").is(s) {
        return Some((s.into(), None));
    }
    let u = Url::parse(s).ok()?;
    if !matches!(u.host_str()?, "figma.com" | "www.figma.com") {
        return None;
    }
    let p: Vec<&str> = u.path_segments()?.collect();
    let of = p.iter().position(|x| matches!(*x, "file" | "design" | "proto" | "board"))?;
    // a branch has a key of its own
    let at = if p.get(of + 2) == Some(&"branch") { of + 3 } else { of + 1 };
    let key = p.get(at).filter(|k| re!(r"^[A-Za-z0-9]{10,64}$").is(k))?;
    let node = u.query_pairs().find(|x| x.0 == "node-id").map(|x| x.1.replace('-', ":"));
    Some((key.to_string(), node.filter(|n| node_name(n))))
}
fn node_name(n: &str) -> bool {
    re!(r"^[I0-9][0-9:;]{0,80}$").is(n)
}
fn hex(f: &Value) -> Option<String> {
    let c = |k: &str| f["color"][k].as_f64().map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8);
    let shown = f["visible"] != json!(false) && f["type"] == "SOLID";
    if shown { Some(format!("#{:02x}{:02x}{:02x}", c("r")?, c("g")?, c("b")?)) } else { None }
}
fn first(l: &Value) -> Option<String> {
    l.as_array()?.iter().find_map(hex)
}
fn size(n: &Value) -> Option<String> {
    let b = &n["absoluteBoundingBox"];
    Some(format!("{}×{}", b["width"].as_f64()?.round(), b["height"].as_f64()?.round()))
}
fn font(n: &Value) -> Option<String> {
    let s = &n["style"];
    Some(format!(
        "{} {} {}/{}",
        s["fontFamily"].as_str()?,
        s["fontWeight"].as_f64().unwrap_or(400.0),
        s["fontSize"].as_f64().unwrap_or(0.0).round(),
        s["lineHeightPx"].as_f64().unwrap_or(0.0).round()
    ))
}
/// What somebody who builds it needs of one part, and of what is in it.
fn part(n: &Value, deep: usize, left: &mut usize) -> Option<Value> {
    if !n.is_object() || n["visible"] == json!(false) || *left == 0 {
        return None;
    }
    *left -= 1;
    let mut m = Map::new();
    let mut put = |k: &str, v: Option<Value>| v.map(|v| m.insert(k.into(), v));
    put("name", n["name"].as_str().map(|s| head(s, 80).into()));
    put("type", Some(n["type"].clone()));
    put("size", size(n).map(Value::from));
    put("fill", first(&n["fills"]).map(Value::from));
    put("stroke", first(&n["strokes"]).map(Value::from));
    put("text", n["characters"].as_str().map(|s| head(s, 400).into()));
    put("font", font(n).map(Value::from));
    let some = |k: &str| n[k].as_f64().filter(|x| *x != 0.0).map(|x| json!(x));
    put("radius", some("cornerRadius"));
    if let Some(way) = n["layoutMode"].as_str().filter(|w| *w != "NONE") {
        put("layout", Some(way.to_lowercase().into()));
        put("gap", some("itemSpacing"));
        let pad = ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"].map(|k| n[k].as_f64().unwrap_or(0.0));
        put("padding", pad.iter().any(|x| *x > 0.0).then(|| json!(pad)));
    }
    if deep > 0 {
        let l: Vec<Value> =
            n["children"].as_array().into_iter().flatten().filter_map(|c| part(c, deep - 1, left)).collect();
        put("inside", (!l.is_empty()).then(|| l.into()));
    }
    Some(m.into())
}
/// The colours and the ways of writing that have a name, with the value they have where they are used.
fn styles(file: &Value) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let (mut hues, mut fonts) = (BTreeMap::new(), BTreeMap::new());
    let named = |id: &Value| Some(file["styles"][id.as_str()?]["name"].as_str()?.to_string());
    let mut left = vec![&file["document"]];
    while let Some(n) = left.pop() {
        let s = &n["styles"];
        for (k, of) in [("fill", "fills"), ("fills", "fills"), ("stroke", "strokes"), ("strokes", "strokes")] {
            if let (Some(name), Some(v)) = (named(&s[k]), first(&n[of])) {
                hues.entry(name).or_insert(v);
            }
        }
        if let (Some(name), Some(v)) = (named(&s["text"]), font(n)) {
            fonts.entry(name).or_insert(v);
        }
        left.extend(n["children"].as_array().into_iter().flatten());
    }
    (hues, fonts)
}
const LINK: &str = "رابط ملف Figma غير صحيح. انسخه من زر المشاركة فيه.";
async fn figma(base: &str, key: &str, tool: &str, a: &Value) -> Result<Value, String> {
    let (file, node) = figma_link(a["file"].as_str().unwrap_or("")).ok_or(LINK)?;
    let node = a["node"].as_str().map(|n| n.replace('-', ":")).filter(|n| node_name(n)).or(node);
    match tool {
        "file" => {
            let v = get("figma", base, key, &format!("/v1/files/{file}?depth=2")).await?;
            let frames = |p: &Value| -> Vec<Value> {
                let l = p["children"].as_array().into_iter().flatten().take(200);
                l.map(|f| json!({ "node": f["id"], "name": f["name"], "type": f["type"], "size": size(f) })).collect()
            };
            let pages: Vec<Value> = v["document"]["children"]
                .as_array()
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .iter()
                .map(|p| json!({ "page": p["name"], "frames": frames(p) }))
                .collect();
            Ok(json!({ "name": v["name"], "changed": v["lastModified"], "pages": pages }))
        }
        "frame" => {
            let node = node.ok_or("اكتب رقم الإطار في node، أو انسخ رابط الإطار نفسه.")?;
            let v = get("figma", base, key, &format!("/v1/files/{file}/nodes?ids={node}")).await?;
            let mut left = 400;
            part(&v["nodes"][&node]["document"], 12, &mut left).ok_or("ما لقيناه هناك، أو حسابك ما يشوفه.".into())
        }
        "styles" => {
            let v = get("figma", base, key, &format!("/v1/files/{file}")).await?;
            let (hues, fonts) = styles(&v);
            Ok(json!({ "colours": hues, "text": fonts }))
        }
        _ => Err("هذه الأداة غير موجودة.".into()),
    }
}
/// The colours that have a name there, by the names a page gives its own: `Brand/Main` is `brand-main`.
pub async fn figma_colours(base: &str, key: &str, link: &str) -> Result<Vec<(String, String)>, String> {
    let v = figma(base, key, "styles", &json!({ "file": link })).await?;
    let l = v["colours"].as_object().into_iter().flatten();
    let l = l.filter_map(|(n, v)| Some((re!(r"[\s/_.]+").swap(&n.to_lowercase(), "-"), v.as_str()?.to_string())));
    Ok(l.collect())
}
/// The picture of one frame, as Figma draws it.
pub async fn figma_picture(base: &str, key: &str, link: &str) -> Result<Vec<u8>, String> {
    let (file, node) = figma_link(link).ok_or(LINK)?;
    let node = node.ok_or("هذا رابط الملف كله. انسخ رابط الإطار نفسه من Figma.")?;
    let v = get("figma", base, key, &format!("/v1/images/{file}?ids={node}&format=png&scale=2")).await?;
    let at = v["images"][&node].as_str().and_then(clean_place).ok_or("ما قدر Figma يرسم هذا الإطار.")?;
    // it is drawn at another address, which gets no key
    let c = reqwest::Client::builder().timeout(Duration::from_secs(60)).build().map_err(|e| e.to_string())?;
    let r = c.get(at).send().await.map_err(|_| "انقطع الاتصال قبل ما يكتمل الرد.")?;
    let b = r.bytes().await.map_err(|_| "انقطع الاتصال قبل ما يكتمل الرد.")?;
    if b.starts_with(b"\x89PNG") && b.len() < 30_000_000 {
        Ok(b.to_vec())
    } else {
        Err("ما قدر Figma يرسم هذا الإطار.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_link_leads_to_a_file_and_only_to_one_of_figma() {
        let k = "AbCdEf123456";
        let l = |s: &str| figma_link(s);
        assert_eq!(
            l(&format!("https://www.figma.com/design/{k}/Shop?node-id=12-34&t=x")),
            Some((k.into(), Some("12:34".into())))
        );
        assert_eq!(l(&format!("https://figma.com/file/{k}/Shop")), Some((k.into(), None)));
        assert_eq!(l(&format!("https://figma.com/design/AAAAAAAAAA/branch/{k}/x")), Some((k.into(), None)));
        assert_eq!(l(k), Some((k.into(), None)));
        for bad in ["https://figma.com.evil.com/file/AbCdEf123456/x", "https://figma.com/file/../me", "x", ""] {
            assert_eq!(l(bad), None, "{bad}");
        }
    }
}
