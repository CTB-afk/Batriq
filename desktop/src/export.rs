//! A talk as files he can take with him: one to edit, one to print, and its pictures beside them.
use crate::md::{OPTIONS, arabic};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use batriq_core::chat::Paper;
use batriq_core::words::Lang;
use batriq_system::browser::{BrowserError, Throwaway};
use pulldown_cmark::{CodeBlockKind, CowStr, Event, Parser, Tag, TagEnd, html};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::Duration;

const LOOK: &str = "@page{size:A4;margin:18mm 16mm}*{box-sizing:border-box}body{font:11pt/1.75 'Segoe UI',Tahoma,sans-serif;color:#1c1d20;margin:0}h1.t{font-size:20pt;line-height:1.35;margin:0 0 6px}ul.about{list-style:none;padding:0;margin:0 0 18px;color:#666;font-size:9.5pt}section{border-top:1px solid #ddd;padding:12px 0 6px}header{color:#666;font-size:9.5pt;margin-bottom:4px;break-after:avoid}header b{color:#1c1d20;font-size:11pt}.of{border-inline-start:3px solid #ccc;padding-inline-start:10px;color:#666;font-size:9.5pt;margin:0 0 8px}p{margin:0 0 8px}h1,h2,h3,h4{line-height:1.4;margin:12px 0 6px;font-size:12.5pt;break-after:avoid}pre{direction:ltr;text-align:left;white-space:pre-wrap;overflow-wrap:anywhere;background:#f5f5f6;border-radius:6px;padding:10px;font:9pt/1.5 Consolas,monospace}code{font-family:Consolas,monospace;font-size:.92em;background:#f5f5f6;border-radius:3px;padding:0 3px;unicode-bidi:isolate}pre code{padding:0;font-size:1em}table{border-collapse:collapse;width:100%;margin:6px 0 10px}td,th{border:1px solid #ddd;padding:5px 8px;text-align:start}tr,img{break-inside:avoid}blockquote{margin:0 0 8px;border-inline-start:3px solid #ccc;padding-inline-start:10px;color:#444}.math{direction:ltr;text-align:left;font-size:12.5pt;margin:6px 0}bdi.m{direction:ltr}img{max-width:100%;max-height:85mm;border:1px solid #ddd;border-radius:4px;margin:6px 0;display:block}";

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// What was written, as a page. A tag in it is only words, and a paragraph runs from its own side.
fn body(text: &str) -> String {
    let all: Vec<Event> = Parser::new_ext(text, OPTIONS).collect();
    let side = |from: usize| {
        let mut deep = 0;
        let mut said = String::new();
        for e in &all[from..] {
            match e {
                Event::Start(_) => deep += 1,
                Event::End(_) => {
                    deep -= 1;
                    if deep == 0 {
                        break;
                    }
                }
                Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => said.push_str(t),
                Event::SoftBreak | Event::HardBreak => said.push(' '),
                _ => {}
            }
        }
        if arabic(&said) { "rtl" } else { "ltr" }
    };
    let mut out: Vec<Event> = vec![];
    let raw = |s: String| Event::Html(CowStr::from(s));
    for (i, e) in all.iter().enumerate() {
        out.push(match e {
            Event::Html(t) | Event::InlineHtml(t) => Event::Text(t.clone()),
            Event::Start(Tag::Paragraph) => raw(format!("<p dir=\"{}\">", side(i))),
            Event::End(TagEnd::Paragraph) => raw("</p>\n".into()),
            Event::Start(Tag::Heading { level, .. }) => raw(format!("<{level} dir=\"{}\">", side(i))),
            Event::End(TagEnd::Heading(level)) => raw(format!("</{level}>\n")),
            Event::Start(Tag::List(n)) => {
                let tag = n.map_or("<ul".into(), |n| format!("<ol start=\"{n}\""));
                raw(format!("{tag} dir=\"{}\">", side(i)))
            }
            Event::Start(Tag::CodeBlock(k)) => {
                let lang = if let CodeBlockKind::Fenced(l) = k { esc(l) } else { String::new() };
                raw(format!("<pre title=\"{lang}\"><code>"))
            }
            Event::End(TagEnd::CodeBlock) => raw("</code></pre>\n".into()),
            // nothing is fetched from anywhere
            Event::Start(Tag::Image { .. }) => raw("<span>".into()),
            Event::End(TagEnd::Image) => raw("</span>".into()),
            Event::InlineMath(t) => match crate::math::line(t) {
                Some(s) => raw(format!("<bdi class=\"m\">{}</bdi>", esc(&s))),
                None => Event::Code(t.clone()),
            },
            Event::DisplayMath(t) => raw(format!(
                "<div class=\"math\">{}</div>",
                esc(&crate::math::line(t).unwrap_or_else(|| t.to_string()))
            )),
            e => e.clone(),
        });
    }
    let mut s = String::new();
    html::push_html(&mut s, out.into_iter());
    s
}
/// All of it as one page. `picture`: the bytes of one of its pictures.
pub fn page(p: &Paper, l: Lang, picture: impl Fn(&str) -> Option<Vec<u8>>) -> String {
    let side = |s: &str| if arabic(s) { "rtl" } else { "ltr" };
    let dir = if l == Lang::Ar { "rtl" } else { "ltr" };
    let mut out = format!(
        "<!doctype html><html dir=\"{dir}\" lang=\"{}\"><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; style-src 'unsafe-inline'\"><title>{}</title><style>{LOOK}</style><body><h1 class=\"t\" dir=\"{}\">{}</h1><ul class=\"about\">",
        l.t("en", "ar"),
        esc(&p.title),
        side(&p.title),
        esc(&p.title)
    );
    p.about.iter().for_each(|a| out += &format!("<li>{}</li>", esc(a)));
    out += "</ul>";
    for x in &p.said {
        let pin = if x.pinned { l.t(" · pinned", " · مثبّتة") } else { "" };
        out += &format!("<section><header><b>{}</b> · <bdi>{}</bdi>{pin}</header>", esc(&x.who), esc(&x.at));
        if !x.of.is_empty() {
            out += &format!("<p class=\"of\" dir=\"{}\">{}</p>", side(&x.of), esc(&x.of));
        }
        out += &body(&x.text);
        for f in &x.pictures {
            if let Some(b) = picture(f) {
                let kind = if f.ends_with(".png") {
                    "png"
                } else if f.ends_with(".webp") {
                    "webp"
                } else {
                    "jpeg"
                };
                out += &format!("<img alt=\"{f}\" src=\"data:image/{kind};base64,{}\">", STANDARD.encode(b));
            }
        }
        out += "</section>";
    }
    out + "</body></html>"
}
/// A hidden browser that starts while the computer is busy sometimes gives nothing, so it is asked once more.
async fn printed(page: &Path) -> Result<Vec<u8>, String> {
    match print_once(page).await {
        Err(e) => {
            tracing::warn!("printing is tried once more: {e}");
            print_once(page).await
        }
        ok => ok,
    }
}
/// Printed by a hidden browser that has no internet and is thrown away after it.
async fn print_once(page: &Path) -> Result<Vec<u8>, String> {
    let b = Throwaway::open(None).await.map_err(|e| e.to_string())?;
    let made = async {
        let url = format!("file:///{}", page.to_string_lossy().replace('\\', "/").replace('%', "%25").replace('#', "%23").replace(' ', "%20"));
        let p = b.browser.page(&url, Duration::from_secs(20)).await?;
        // on a busy computer the empty page it begins with is still there for a moment, and that is not what he asked for
        let end = std::time::Instant::now() + Duration::from_secs(20);
        while !p.eval("location.protocol === 'file:' && !!document.querySelector('section')", json!({}), Duration::from_secs(5)).await.is_ok_and(|v| v == true) {
            if std::time::Instant::now() > end {
                return Err(BrowserError::Frozen("the page did not open".into()));
            }
            tokio::time::sleep(Duration::from_millis(60)).await;
        }
        // its pictures are inside it, so when it is read it is whole
        p.eval("new Promise(r => { const f = () => Promise.all([...document.images].map(i => i.decode().catch(() => 0))).then(() => r(1)); document.readyState === 'complete' ? f() : addEventListener('load', f); })", json!({}), Duration::from_secs(40)).await?;
        let foot = "<div style=\"font-size:8px;width:100%;text-align:center;color:#888\"><span class=\"pageNumber\"></span> / <span class=\"totalPages\"></span></div>";
        p.send_for("Page.printToPDF", json!({ "preferCSSPageSize": true, "printBackground": true, "displayHeaderFooter": true, "headerTemplate": "<span></span>", "footerTemplate": foot }), Duration::from_secs(90)).await
    }
    .await;
    b.close().await;
    let made = made.map_err(|e| e.to_string())?;
    STANDARD
        .decode(made["data"].as_str().unwrap_or(""))
        .map_err(|e| e.to_string())
        .and_then(|b| if b.starts_with(b"%PDF") { Ok(b) } else { Err("the browser printed nothing".into()) })
}
#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    pub folder: PathBuf,
    pub text: PathBuf,
    /// None: it could not be printed, and the rest is whole.
    pub pdf: Option<PathBuf>,
    pub pictures: usize,
    /// Pictures that are named in the talk and are gone from the disk.
    pub lost: usize,
}
/// Writes all of it in a folder that is not there yet. Half of it is never left behind.
pub async fn write(
    p: &Paper,
    l: Lang,
    folder: PathBuf,
    find: impl Fn(&str) -> Option<PathBuf>,
) -> Result<Made, String> {
    let half = folder.with_extension("part");
    let _ = std::fs::remove_dir_all(&half);
    let (beside, name) = (l.t("pictures", "الصور"), l.t("The talk", "المحادثة"));
    let r = async {
        std::fs::create_dir_all(half.join(beside)).map_err(|e| e.to_string())?;
        let mut lost = vec![];
        for (from, to) in &p.files {
            match find(from).filter(|f| f.exists()) {
                Some(f) => {
                    std::fs::copy(f, half.join(beside).join(to)).map_err(|e| e.to_string())?;
                }
                None => lost.push(to.clone()),
            }
        }
        let mut p = p.clone();
        p.said.iter_mut().for_each(|x| x.pictures.retain(|f| !lost.contains(f)));
        let save = |f: PathBuf, b: &[u8]| std::fs::write(f, b).map_err(|e| e.to_string());
        save(half.join(format!("{name}.md")), p.markdown(l, beside).as_bytes())?;
        let html = page(&p, l, |f| std::fs::read(half.join(beside).join(f)).ok());
        // the browser reads it from a plain place, whatever his folders are called
        let web = half.join("page.html");
        save(web.clone(), html.as_bytes())?;
        let pdf = printed(&web).await;
        let _ = std::fs::remove_file(&web);
        let there = match pdf {
            Ok(b) => {
                save(half.join(format!("{name}.pdf")), &b)?;
                true
            }
            Err(e) => {
                tracing::warn!("the talk was not printed: {e}");
                false
            }
        };
        let pictures = p.files.len() - lost.len();
        if pictures == 0 {
            let _ = std::fs::remove_dir(half.join(beside));
        }
        std::fs::rename(&half, &folder).map_err(|e| e.to_string())?;
        Ok(Made {
            text: folder.join(format!("{name}.md")),
            pdf: there.then(|| folder.join(format!("{name}.pdf"))),
            folder: folder.clone(),
            pictures,
            lost: lost.len(),
        })
    }
    .await;
    if r.is_err() {
        let _ = std::fs::remove_dir_all(&half);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use batriq_core::chat::Line;
    #[test]
    fn a_page_holds_its_words_and_nothing_else() {
        let t = "كتبت `index.html` لك.\n\nIt is fast.\n\n<script>alert(1)</script>\n\n| أ | ب |\n|---|---|\n| 1 | 2 |\n\n```html\n<b>x</b>\n```\n\n![x](https://example.com/a.png) $x^2$";
        let p = Paper {
            title: "مقهى <النخلة>".into(),
            said: vec![Line { text: t.into(), ..Default::default() }],
            ..Default::default()
        };
        let h = page(&p, Lang::Ar, |_| None);
        for has in [
            "<p dir=\"rtl\">كتبت",
            "<p dir=\"ltr\">It is",
            "&lt;script&gt;",
            "<td>1</td>",
            "&lt;b&gt;x",
            "x²",
            "&lt;النخلة&gt;",
        ] {
            assert!(h.contains(has), "{has} is not in {h}");
        }
        assert!(!h.contains("<script") && !h.contains("example.com"));
    }
    #[tokio::test(flavor = "multi_thread")]
    async fn it_is_written_whole_with_what_is_missing_told() {
        let d = std::env::temp_dir().join(format!("batriq export #{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let pic = include_bytes!("../../scripts/pretend/picture.png");
        std::fs::write(d.join("a.png"), pic).unwrap();
        let long = (0..60).map(|i| format!("سطر {i} with English and `code_{i}`.\n\n")).collect::<String>();
        let line = |text: &str, pictures: Vec<String>| Line {
            who: "كلود".into(),
            at: "2026-12-25".into(),
            text: text.into(),
            pictures,
            ..Default::default()
        };
        let p = Paper {
            title: "مقهى".into(),
            said: vec![line(&long, vec!["one.png".into()]), line("الأخير", vec!["gone.png".into()])],
            files: [("assets/a.png".into(), "one.png".into()), ("assets/b.png".into(), "gone.png".into())].into(),
            ..Default::default()
        };
        let m = write(&p, Lang::Ar, d.join("خارج"), |f| Some(d.join(f.rsplit('/').next().unwrap()))).await.unwrap();
        assert_eq!((m.pictures, m.lost), (1, 1));
        let text = std::fs::read_to_string(&m.text).unwrap();
        assert!(text.contains("سطر 59") && text.contains("one.png") && !text.contains("(الصور/gone.png)"), "{text}");
        assert_eq!(std::fs::read(m.folder.join("الصور/one.png")).unwrap(), pic);
        if !batriq_system::browser::installed().is_empty() {
            assert!(std::fs::read(m.pdf.unwrap()).unwrap().len() > 20_000);
        }
        assert!(!m.folder.join("page.html").exists() && !d.join("خارج.part").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
