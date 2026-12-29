//! What is written inside a Word, PowerPoint or Excel file. Only read: nothing in it is run, and nothing it points at is opened.
use batriq_core::re;
use batriq_core::text::{Find, trim};
use std::io::Read;

const MOST: u64 = 40 << 20;

pub fn is_office(name: &str) -> bool {
    re!(r"\.(docx|pptx|xlsx)$", "i").is(name)
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Office {
    pub text: String,
    /// Its headings in their order: level and words. A slide is one of the second level, and one without a title has no words.
    pub titles: Vec<(u32, String)>,
    /// Pages of slides or sheets.
    pub parts: usize,
}
fn plain(s: &str) -> String {
    let s = re!("<[^>]*>").swap(s, "");
    ["&lt;<", "&gt;>", "&quot;\"", "&apos;'", "&amp;&"].iter().fold(s, |s, p| {
        let (from, to) = p.split_at(p.len() - 1);
        s.replace(from, to)
    })
}
/// Every piece between these tags, whole.
fn each<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let (open, shut, mut out, mut at) = (format!("<{tag}"), format!("</{tag}>"), vec![], 0);
    while let Some(i) = xml[at..].find(&open).map(|i| i + at) {
        let after = i + open.len();
        // <w:p must not find <w:pPr
        if !xml[after..].starts_with(['>', ' ', '/', '\n', '\r', '\t']) {
            at = after;
            continue;
        }
        let Some(head) = xml[after..].find('>').map(|n| n + after) else { break };
        if xml[..head].ends_with('/') {
            at = head;
            continue;
        }
        let Some(end) = xml[head..].find(&shut).map(|n| n + head) else { break };
        out.push(&xml[i..end]);
        at = end;
    }
    out
}
fn words(xml: &str, tag: &str) -> String {
    each(xml, tag).iter().map(|x| plain(x)).collect()
}
pub fn read(name: &str, bytes: &[u8]) -> Result<Office, String> {
    let broken = || "الملف تالف، وما ينفتح في Office.".to_string();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| broken())?;
    let mut left = MOST;
    let names: Vec<String> = z.file_names().filter_map(|n| Some(n.ok()?.into_owned())).collect();
    let mut part = |n: &str| -> Result<String, String> {
        let f = z.by_name(n).map_err(|_| broken())?;
        let mut b = vec![];
        f.take(left + 1).read_to_end(&mut b).map_err(|_| broken())?;
        left = left.checked_sub(b.len() as u64).ok_or("الملف أكبر من أن يُفحص.")?;
        let s = String::from_utf8(b).map_err(|_| broken())?;
        // cut in the middle, or not what its name says
        if !s.trim_end().ends_with('>') { Err(broken()) } else { Ok(s) }
    };
    let numbered = |dir: &str| {
        let of = |n: &String| n.strip_prefix(dir)?.strip_suffix(".xml")?.parse::<u32>().ok().map(|i| (i, n.clone()));
        let mut l: Vec<(u32, String)> = names.iter().filter_map(of).collect();
        l.sort();
        l
    };
    part("[Content_Types].xml")?;
    let mut o = Office::default();
    match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "docx" => {
            let xml = part("word/document.xml")?;
            for p in each(&xml, "w:p") {
                let text = trim(&words(p, "w:t")).to_string();
                let level = re!(r#"<w:pStyle w:val="(?:Heading|heading|Title|a)\s*([1-9]?)""#).find(p);
                if let Some(m) = level {
                    let n = m.group(1).and_then(|r| p[r].parse().ok()).unwrap_or(1);
                    o.titles.push((n, text.clone()));
                }
                if !text.is_empty() {
                    o.text += &format!("{text}\n");
                }
            }
            o.parts = 1;
        }
        "pptx" => {
            let l = numbered("ppt/slides/slide");
            for (_, n) in &l {
                let xml = part(n)?;
                let head = each(&xml, "p:sp").into_iter().find(|s| re!(r#"<p:ph[^>]*type="(title|ctrTitle)""#).is(s));
                o.titles
                    .push((if o.titles.is_empty() { 1 } else { 2 }, head.map_or(String::new(), |s| words(s, "a:t"))));
                for p in each(&xml, "a:p") {
                    o.text += &format!("{}\n", words(p, "a:t"));
                }
            }
            o.parts = l.len();
        }
        _ => {
            let shared = if names.iter().any(|n| n == "xl/sharedStrings.xml") {
                let xml = part("xl/sharedStrings.xml")?;
                each(&xml, "si").iter().map(|x| words(x, "t")).collect()
            } else {
                vec![]
            };
            let l = numbered("xl/worksheets/sheet");
            for (_, n) in &l {
                let xml = part(n)?;
                for row in each(&xml, "row") {
                    let one = |c: &&str| {
                        let v = words(c, "v");
                        match c[..c.find('>').unwrap_or(0)].contains(r#"t="s""#) {
                            true => v.parse().ok().and_then(|i: usize| shared.get(i).cloned()).unwrap_or_default(),
                            false if v.is_empty() => words(c, "t"),
                            false => v,
                        }
                    };
                    o.text += &(each(row, "c").iter().map(one).collect::<Vec<_>>().join("\t") + "\n");
                }
            }
            o.parts = l.len();
        }
    }
    if o.parts == 0 { Err(broken()) } else { Ok(o) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn made(l: &[(&str, &str)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        for (n, t) in [("[Content_Types].xml", "<Types></Types>")].iter().chain(l) {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(t.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }
    #[test]
    fn what_is_in_office_files_is_read_and_a_broken_one_is_told() {
        let doc = r#"<w:document><w:body><w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>التقرير</w:t></w:r></w:p><w:p/><w:p><w:r><w:t xml:space="preserve">أرباح </w:t></w:r><w:r><w:t>A &amp;amp; B</w:t></w:r></w:p></w:body></w:document>"#;
        let d = read("a.docx", &made(&[("word/document.xml", doc)])).unwrap();
        assert_eq!((d.titles, d.text.as_str()), (vec![(1, "التقرير".into())], "التقرير\nأرباح A &amp; B\n"));
        let title = r#"<p:sld><p:sp><p:nvPr><p:ph type="title"/></p:nvPr><a:p><a:r><a:t>البداية</a:t></a:r></a:p></p:sp></p:sld>"#;
        let bare = "<p:sld><p:sp><a:p><a:r><a:t>كلام</a:t></a:r></a:p></p:sp></p:sld>";
        let p = read("a.pptx", &made(&[("ppt/slides/slide2.xml", bare), ("ppt/slides/slide1.xml", title)])).unwrap();
        assert_eq!((p.parts, p.titles), (2, vec![(1, "البداية".into()), (2, String::new())]));
        let sheet = r#"<worksheet><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1"><v>12.5</v></c><c t="inlineStr"><is><t>مباشر</t></is></c></row></worksheet>"#;
        let l = [("xl/sharedStrings.xml", "<sst><si><t>المبلغ</t></si></sst>"), ("xl/worksheets/sheet1.xml", sheet)];
        assert_eq!(read("a.xlsx", &made(&l)).unwrap().text, "المبلغ\t12.5\tمباشر\n");
        for b in [made(&[("word/document.xml", "<w:document><w:bo")]), made(&[]), b"PK".to_vec(), vec![]] {
            assert!(read("a.docx", &b).unwrap_err().contains("تالف"));
        }
    }
}
