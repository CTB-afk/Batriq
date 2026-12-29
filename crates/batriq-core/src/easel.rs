//! The studio of a project: notes on its page, the versions of its look, its colours, and a first plan drawn with boxes.
//! Nothing here opens a page or writes a file; it says what is asked of the members, and what a file would be after a change.
use crate::model::saved;
use crate::re;
use crate::text::{short, trim};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const SIZES: [&str; 3] = ["phone", "tablet", "desktop"];
/// How wide a plan is, and how tall, in its own measure.
pub const PLAN: (f64, f64) = (1000.0, 700.0);
pub const KINDS: [&str; 6] = ["title", "words", "picture", "button", "field", "area"];

saved!(
    /// A thing of the page as it was when he pointed at it.
    Place { x: f64, y: f64, w: f64, h: f64, tag: String, text: String, path: String }
);
saved!(
    /// `kind`: pick, move, draw, pin, fix for what a check found, or part for something of the library.
    Note {
        id: String,
        kind: String,
        page: String,
        /// Which screen he looked at: phone, tablet or desktop. And how wide the page was there.
        on: String,
        wide: f64,
        text: String,
        place: Option<Place>,
        /// Where a thing is to go, or the last point of what he drew.
        to: Option<Place>,
        line: Vec<Vec<[f64; 2]>>,
        /// What of the library goes in.
        html: String,
        at: String,
        /// The task it went with.
        task: Option<String>,
    }
);
saved!(Shot { file: String, width: f64, height: f64 });
saved!(
    /// `what`: draft, approved or built.
    Step { what: String, at: String }
);
saved!(
    Version {
        id: String,
        name: String,
        at: String,
        page: String,
        /// The point of the project's files that it goes back to.
        point: Option<String>,
        shots: BTreeMap<String, Shot>,
        steps: Vec<Step>,
    }
);
impl Version {
    pub fn state(&self) -> &str {
        self.steps.last().map_or("draft", |s| &s.what)
    }
}
saved!(Model { file: String, name: String, width: f64, height: f64, at: String });
saved!(
    /// A box of the plan.
    Piece { id: String, kind: String, text: String, x: f64, y: f64, w: f64, h: f64 }
);
saved!(
    /// All that he did in the studio of one project.
    Board {
        page: String,
        notes: Vec<Note>,
        versions: Vec<Version>,
        /// What the page is to look like.
        model: Option<Model>,
        plan: Vec<Piece>,
    }
);

fn screen(on: &str) -> &'static str {
    match on {
        "phone" => "الجوال",
        "tablet" => "التابلت",
        _ => "الكمبيوتر",
    }
}
fn named(p: &Place) -> String {
    if p.text.is_empty() { format!("({})", p.tag) } else { format!("«{}» ({})", short(&p.text, 60), p.tag) }
}
/// Which part of the page a point is in, in words.
fn whereabouts(p: &Place, wide: f64) -> String {
    let x = (p.x + p.w / 2.0) / wide.max(1.0);
    let side = if x < 0.34 {
        "يسار"
    } else if x > 0.66 {
        "يمين"
    } else {
        "وسط"
    };
    format!("{side} الصفحة، على بعد {} بكسل من أعلاها", p.y.round())
}
/// What the members are asked, one number for each note. The numbers are the ones in the picture that goes with it.
pub fn request(notes: &[Note]) -> String {
    let mut out = String::from("ملاحظات على شكل الصفحة، ولكل ملاحظة رقمها في الصورة المرفقة:\n");
    for (i, n) in notes.iter().enumerate() {
        let place = n.place.clone().unwrap_or_default();
        let on = format!("{}، على {}", n.page, screen(&n.on));
        let line = match &*n.kind {
            "move" => {
                let to = n.to.as_ref().map_or(String::new(), |t| {
                    if t.tag.is_empty() { whereabouts(t, n.wide) } else { format!("مكان {}", named(t)) }
                });
                format!(
                    "انقل {} إلى {to}{}",
                    named(&place),
                    if n.text.is_empty() { String::new() } else { format!(". {}", n.text) }
                )
            }
            "draw" => format!(
                "{}. المقصود ما رسمت حوله، قرب {}",
                n.text,
                if place.tag.is_empty() { whereabouts(&place, n.wide) } else { named(&place) }
            ),
            "pin" => format!(
                "{}. المكان: {}",
                n.text,
                if place.tag.is_empty() { whereabouts(&place, n.wide) } else { named(&place) }
            ),
            "part" => format!(
                "أضف «{}» بعد {}. هذا كوده، طابقه مع ألوان الصفحة وأسماء أصنافها:\n```html\n{}\n```",
                n.text,
                named(&place),
                n.html.replace("```", "")
            ),
            _ => format!("{}. العنصر: {}", n.text, named(&place)),
        };
        out += &format!("\n{}. {line} [{on}]", i + 1);
    }
    out + "\n\nعدّلوا هذه الأماكن فقط، واتركوا الباقي كما هو. وتأكدوا أن الصفحة سليمة على الجوال والتابلت والكمبيوتر."
}
fn shut(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// A picture of one page as it was looked at, for the numbered notes over it.
pub struct Under<'a> {
    /// As it stands in an address: `data:image/jpeg;base64,…`
    pub picture: &'a str,
    pub on: &'a str,
    pub page: &'a str,
    pub width: f64,
    pub height: f64,
}
/// The notes over their pages, side by side, as one sheet: the text of it, how wide and how tall. The numbers are those of `request`.
pub fn sheet(pages: &[Under], notes: &[Note]) -> (String, u32, u32) {
    const GAP: f64 = 24.0;
    // what lies far under the last note says nothing about it
    let deep = |u: &Under| {
        let low = notes.iter().filter(|n| n.on == u.on && n.page == u.page).flat_map(|n| {
            let ends = [&n.place, &n.to].into_iter().flatten().map(|p| p.y + p.h);
            ends.chain(n.line.iter().flatten().map(|p| p[1])).collect::<Vec<_>>()
        });
        (low.fold(0.0, f64::max) + 400.0).min(u.height)
    };
    let (wide, tall) = (
        pages.iter().map(|u| u.width + GAP).sum::<f64>() + GAP,
        pages.iter().map(deep).fold(1.0, f64::max) + GAP * 2.0,
    );
    let k = (2400.0 / wide).min(3200.0 / tall).min(1.0);
    let mut out = format!(
        "<!doctype html><meta charset=utf-8><body style='margin:0;background:#8a8a8a;width:{wide}px;height:{tall}px;transform-origin:0 0;transform:scale({k})'>"
    );
    let mut x = GAP;
    for u in pages {
        let h = deep(u);
        out += &format!(
            "<svg xmlns='http://www.w3.org/2000/svg' style='position:absolute;left:{x}px;top:{GAP}px' width='{}' height='{h}' viewBox='0 0 {} {h}'><image href='{}' width='{}' height='{}'/>",
            u.width, u.width, u.picture, u.width, u.height
        );
        for (i, n) in notes.iter().enumerate().filter(|(_, n)| n.on == u.on && n.page == u.page) {
            const RED: &str =
                "fill='none' stroke='#e0241b' stroke-width='3' stroke-linejoin='round' stroke-linecap='round'";
            let p = n.place.clone().unwrap_or_default();
            for l in &n.line {
                let d: Vec<String> = l.iter().map(|a| format!("{},{}", a[0], a[1])).collect();
                out += &format!("<polyline points='{}' {RED}/>", d.join(" "));
            }
            if n.line.is_empty() && !p.tag.is_empty() {
                out += &format!(
                    "<rect x='{}' y='{}' width='{}' height='{}' rx='4' {RED}/>",
                    p.x - 3.0,
                    p.y - 3.0,
                    p.w + 6.0,
                    p.h + 6.0
                );
            }
            if let Some(t) = &n.to {
                let (a, b, c, d) = (p.x + p.w / 2.0, p.y + p.h / 2.0, t.x + t.w / 2.0, t.y + t.h / 2.0);
                let turn = (d - b).atan2(c - a);
                let wing = |by: f64| format!("{},{}", c - 18.0 * (turn + by).cos(), d - 18.0 * (turn + by).sin());
                out += &format!(
                    "<polyline points='{a},{b} {c},{d}' {RED}/><polyline points='{} {c},{d} {}' {RED}/>",
                    wing(0.45),
                    wing(-0.45)
                );
            }
            let (cx, cy) = ((p.x - 3.0).clamp(14.0, u.width - 14.0), (p.y - 3.0).clamp(14.0, h - 14.0));
            out += &format!(
                "<circle cx='{cx}' cy='{cy}' r='13' fill='#e0241b'/><text x='{cx}' y='{}' fill='#fff' font-family='Segoe UI' font-size='15' font-weight='700' text-anchor='middle'>{}</text>",
                cy + 5.5,
                i + 1
            );
        }
        out += "</svg>";
        x += u.width + GAP;
    }
    (out, (wide * k).ceil() as u32, (tall * k).ceil() as u32)
}

// ---- a first plan ----
fn kind_name(k: &str) -> &'static str {
    match k {
        "title" => "عنوان",
        "words" => "نص",
        "picture" => "صورة",
        "button" => "زر",
        "field" => "خانة كتابة",
        _ => "قسم",
    }
}
/// The boxes as they are read: from the top, and from the right in one line.
fn in_order(l: &[Piece]) -> Vec<&Piece> {
    let mut l: Vec<&Piece> = l.iter().collect();
    l.sort_by(|a, b| {
        let row = |p: &Piece| (p.y / 60.0).floor();
        row(a).total_cmp(&row(b)).then((b.x + b.w).total_cmp(&(a.x + a.w)))
    });
    l
}
pub fn plan_request(l: &[Piece], words: &str) -> String {
    let mut out = format!(
        "{}\n\nابنوا الصفحة على هذا المخطط الأولي. الصورة المرفقة ترتيب لا ألوان، والأماكن نسبة من عرض الصفحة:",
        if trim(words).is_empty() { "صفحة على مخطط رسمته." } else { trim(words) }
    );
    for (i, p) in in_order(l).iter().enumerate() {
        let said = if p.text.is_empty() { String::new() } else { format!(": «{}»", short(&p.text, 200)) };
        let pc = |v: f64| (v / PLAN.0 * 100.0).round();
        out += &format!(
            "\n{}. {}{said} (يبدأ من يمين الصفحة بـ {}%، وعرضه {}%، وارتفاعه {}%)",
            i + 1,
            kind_name(&p.kind),
            pc(PLAN.0 - p.x - p.w),
            pc(p.w),
            pc(p.h)
        );
    }
    out
}
pub fn plan_sheet(l: &[Piece]) -> String {
    let mut out = format!(
        "<!doctype html><meta charset=utf-8><body dir=rtl style='margin:0;background:#fff;position:relative;width:{}px;height:{}px;font:600 20px Segoe UI'>",
        PLAN.0, PLAN.1
    );
    for p in l {
        let look = match &*p.kind {
            "button" => "background:#333;color:#fff;border-radius:10px",
            "picture" => {
                "background:repeating-linear-gradient(45deg,#e3e3e3 0 12px,#f1f1f1 12px 24px);border:2px solid #999"
            }
            "area" => "border:2px dashed #999;color:#777;align-items:start",
            _ => "border:2px solid #999",
        };
        let said = if p.text.is_empty() { kind_name(&p.kind) } else { &p.text };
        out += &format!(
            "<div style='position:absolute;box-sizing:border-box;left:{}px;top:{}px;width:{}px;height:{}px;display:flex;align-items:center;justify-content:center;text-align:center;overflow:hidden;padding:6px;{look}'>{}</div>",
            p.x,
            p.y,
            p.w,
            p.h,
            shut(&short(said, 160))
        );
    }
    out
}

// ---- its colours ----
/// A name of a style sheet and what it stands for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Var {
    pub name: String,
    pub value: String,
    /// How often it is used in the same text.
    pub uses: usize,
}
/// Notes in a style sheet are not part of it, and stay the same length so that places in the text stay true.
fn bare_css(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(a) = rest.find("/*") {
        out += &rest[..a];
        let b = rest[a + 2..].find("*/").map_or(rest.len(), |b| a + 2 + b + 2);
        out.extend(rest[a..b].chars().flat_map(|c| std::iter::repeat_n(' ', c.len_utf8())));
        rest = &rest[b..];
    }
    out + rest
}
fn var_places(css: &str) -> Vec<(String, std::ops::Range<usize>)> {
    let text = bare_css(css);
    let l = re!(r"(^|[\s{;])(--[\w-]+)\s*:\s*([^;{}]+)");
    l.find_iter(&text).filter_map(|m| Some((text[m.group(2)?].to_string(), m.group(3)?))).collect()
}
pub fn variables(css: &str) -> Vec<Var> {
    let text = bare_css(css);
    let mut out: Vec<Var> = vec![];
    for (name, at) in var_places(css) {
        if out.iter().any(|v| v.name == name) {
            continue;
        }
        let uses = text
            .match_indices(&format!("var({name}"))
            .filter(|(i, m)| !text[i + m.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '-' || c == '_'))
            .count();
        out.push(Var { value: text[at].trim().into(), uses, name });
    }
    out
}
/// The text with another value for that name: the first place it is set. None when it is not set there.
pub fn with_variable(css: &str, name: &str, value: &str) -> Option<String> {
    let (_, at) = var_places(css).into_iter().find(|v| v.0 == name)?;
    let old = &css[at.clone()];
    let kept = old.len() - old.trim_end().len();
    Some(format!("{}{}{}", &css[..at.start], value, &css[at.end - kept..]))
}
/// Red, green and blue of a colour written as `#abc`, `#aabbcc`, `rgb(…)` or `hsl(…)`.
pub fn colour(v: &str) -> Option<[u8; 3]> {
    let v = v.trim().to_ascii_lowercase();
    if let Some(h) = v.strip_prefix('#') {
        if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let two = |i: usize| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).ok();
        let one = |i: usize| u8::from_str_radix(&h[i..=i], 16).ok().map(|n| n * 17);
        return match h.len() {
            3 | 4 => Some([one(0)?, one(1)?, one(2)?]),
            6 | 8 => Some([two(0)?, two(1)?, two(2)?]),
            _ => None,
        };
    }
    let (name, rest) = v.split_once('(')?;
    let l: Vec<&str> = rest.trim_end_matches(')').split([',', ' ', '/']).filter(|x| !x.is_empty()).collect();
    let n = |i: usize, full: f64| {
        let t = *l.get(i)?;
        t.strip_suffix('%').map_or_else(
            || t.trim_end_matches("deg").parse::<f64>().ok(),
            |p| p.parse::<f64>().ok().map(|p| p / 100.0 * full),
        )
    };
    match name {
        "rgb" | "rgba" if l.len() >= 3 => {
            Some([0, 1, 2].map(|i| n(i, 255.0).unwrap_or(0.0).round().clamp(0.0, 255.0) as u8))
        }
        "hsl" | "hsla" if l.len() >= 3 => {
            let (h, s, b) = (n(0, 360.0)?.rem_euclid(360.0), n(1, 1.0)?.clamp(0.0, 1.0), n(2, 1.0)?.clamp(0.0, 1.0));
            let a = s * b.min(1.0 - b);
            let f = |k: f64| {
                let k = (k + h / 30.0) % 12.0;
                ((b - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u8
            };
            Some([f(0.0), f(8.0), f(4.0)])
        }
        _ => None,
    }
}
pub fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}
/// Colours that stand in a text without a name, how often each.
pub fn loose(text: &str) -> BTreeMap<String, usize> {
    let named: Vec<_> = var_places(text).into_iter().map(|v| v.1).collect();
    let text = bare_css(text);
    let mut out = BTreeMap::new();
    for m in re!(r"#([0-9a-f]{8}|[0-9a-f]{6}|[0-9a-f]{3,4})\b", "i").find_iter(&text) {
        let r = m.range();
        // an address may end like a colour, and so may the name of a thing
        let before = text[..r.start].trim_end();
        let value = before.ends_with([':', ',', '('])
            || text[..r.start].ends_with(' ') && !before.ends_with(['}', '>', '+', '~']) && !before.is_empty();
        if value
            && !named.iter().any(|n| n.contains(&r.start))
            && let Some(c) = colour(&text[r])
        {
            *out.entry(hex(c)).or_default() += 1;
        }
    }
    out
}
/// The text with one colour in place of another, wherever it stands without a name.
pub fn repainted(text: &str, was: [u8; 3], new: &str) -> String {
    let named: Vec<_> = var_places(text).into_iter().map(|v| v.1).collect();
    let clean = bare_css(text);
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    for m in re!(r"#([0-9a-f]{6}|[0-9a-f]{3})\b", "i").find_iter(&clean) {
        let r = m.range();
        if clean[..r.start].ends_with([':', ' ', ',', '('])
            && !named.iter().any(|n| n.contains(&r.start))
            && colour(&clean[r.clone()]) == Some(was)
        {
            out += &text[at..r.start];
            out += new;
            at = r.end;
        }
    }
    out + &text[at..]
}
/// How two colours stand out from each other: 1 is the same, 21 is black on white.
pub fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let lum = |c: [u8; 3]| {
        let f = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
    };
    let (x, y) = (lum(a).max(lum(b)), lum(a).min(lum(b)));
    (x + 0.05) / (y + 0.05)
}
/// The names and values as a file other design programs read too: the format of the Design Tokens Community Group.
pub fn tokens(vars: &[Var], fonts: &[String]) -> Value {
    let part = |c: u8| (f64::from(c) / 255.0 * 1e4).round() / 1e4;
    let mut colours = serde_json::Map::new();
    let mut other = serde_json::Map::new();
    for v in vars {
        let name = v.name.trim_start_matches('-').to_string();
        match colour(&v.value) {
            Some(c) => colours.insert(name, json!({ "$type": "color", "$value": { "colorSpace": "srgb", "components": c.map(part), "hex": hex(c) } })),
            None => other.insert(name, json!({ "$value": v.value })),
        };
    }
    let fonts: serde_json::Map<String, Value> = fonts
        .iter()
        .enumerate()
        .map(|(i, f)| (format!("font-{}", i + 1), json!({ "$type": "fontFamily", "$value": f })))
        .collect();
    let mut all = serde_json::Map::new();
    for (k, v) in [("color", colours), ("font", fonts), ("other", other)] {
        if !v.is_empty() {
            all.insert(k.into(), v.into());
        }
    }
    all.into()
}
/// The colours in such a file, by name, whichever way they are grouped. Older files write a colour as one word.
pub fn from_tokens(v: &Value) -> Vec<(String, String)> {
    fn walk(v: &Value, name: &str, kind: &str, out: &mut Vec<(String, String)>) {
        let Some(o) = v.as_object() else { return };
        let kind = o.get("$type").and_then(Value::as_str).unwrap_or(kind);
        if let Some(x) = o.get("$value") {
            let one = x.as_str().map(String::from).or_else(|| x["hex"].as_str().map(String::from)).or_else(|| {
                let l: Vec<f64> = x["components"].as_array()?.iter().filter_map(Value::as_f64).collect();
                (l.len() == 3 && x["colorSpace"] == "srgb")
                    .then(|| hex([0, 1, 2].map(|i| (l[i].clamp(0.0, 1.0) * 255.0).round() as u8)))
            });
            if let Some(c) = one.filter(|c| (kind == "color" || kind.is_empty()) && colour(c).is_some()) {
                out.push((name.into(), c));
            }
            return;
        }
        for (k, v) in o.iter().filter(|x| !x.0.starts_with('$')) {
            let top = name.is_empty() && ["color", "colors", "colour"].contains(&k.as_str());
            let next = if name.is_empty() { k.clone() } else { format!("{name}-{k}") };
            walk(v, if top { "" } else { &next }, kind, out);
        }
    }
    let mut out = vec![];
    walk(v, "", "", &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    const CSS: &str = ":root { --brown: #6B4A2B; --gap: 12px; /* --old: #111; */\n --brown-2:rgb(1 2 3) }\na#fade { color: var(--brown); background: #fff; border: 1px solid #FFF }\nb { color: var(--brown, red); fill: var(--brown-2) }";

    #[test]
    fn the_colours_of_a_style_sheet() {
        let v = variables(CSS);
        assert_eq!(
            v.iter().map(|v| (v.name.as_str(), v.value.as_str(), v.uses)).collect::<Vec<_>>(),
            [("--brown", "#6B4A2B", 2), ("--gap", "12px", 0), ("--brown-2", "rgb(1 2 3)", 1)]
        );
        let n = with_variable(CSS, "--brown", "#2e6b4a").unwrap();
        assert!(n.contains("--brown: #2e6b4a; --gap") && n.contains("--old: #111") && n.len() == CSS.len());
        assert!(
            with_variable(CSS, "--brown-2", "red").unwrap().contains("--brown-2:red }\n")
                && with_variable(CSS, "--old", "x").is_none()
        );
        // names and what is set aside are no colours of the page
        assert_eq!(loose(CSS).into_iter().collect::<Vec<_>>(), [("#ffffff".to_string(), 2)]);
        let p = repainted(CSS, [255, 255, 255], "#f6efe4");
        assert!(p.matches("#f6efe4").count() == 2 && p.contains("a#fade") && p.contains("#6B4A2B"));
        assert_eq!(
            (colour("#abc"), colour("rgb(255, 0, 10)"), colour("hsl(120deg 100% 25%)")),
            (Some([170, 187, 204]), Some([255, 0, 10]), Some([0, 128, 0]))
        );
        assert!(colour("#ggg").is_none() && colour("red").is_none() && colour("var(--x)").is_none());
        assert!((contrast([0, 0, 0], [255, 255, 255]) - 21.0).abs() < 0.01);
    }
    #[test]
    fn the_colours_go_out_and_come_back() {
        let t = tokens(&variables(CSS), &["Tahoma".into()]);
        assert!(
            t["color"]["brown"]["$value"]["hex"] == "#6b4a2b"
                && t["font"]["font-1"]["$value"] == "Tahoma"
                && t["other"]["gap"]["$value"] == "12px"
        );
        assert_eq!(from_tokens(&t), [("brown".into(), "#6b4a2b".into()), ("brown-2".into(), "#010203".into())]);
        let old = json!({ "brand": { "$type": "color", "main": { "$value": "#0a0b0c" }, "size": { "$type": "dimension", "$value": "4px" } } });
        assert_eq!(from_tokens(&old), [("brand-main".into(), "#0a0b0c".into())]);
    }
    fn place(x: f64, y: f64, tag: &str, text: &str) -> Place {
        Place { x, y, w: 100.0, h: 40.0, tag: tag.into(), text: text.into(), ..Default::default() }
    }
    #[test]
    fn notes_become_one_request_and_one_picture() {
        let n = |kind: &str, on: &str, text: &str, p: Place| Note {
            kind: kind.into(),
            on: on.into(),
            page: "index.html".into(),
            wide: 390.0,
            text: text.into(),
            place: Some(p),
            ..Default::default()
        };
        let l = [
            n("pick", "phone", "كبّره", place(20.0, 300.0, "button.buy", "اطلب الآن")),
            Note {
                to: Some(place(10.0, 20.0, "h1", "تمر")),
                ..n("move", "phone", "", place(20.0, 900.0, "div.card", "سكري"))
            },
            Note {
                line: vec![vec![[1.0, 2.0], [30.0, 40.0]]],
                ..n("draw", "desktop", "وسّع هنا", place(1.0, 2.0, "", ""))
            },
        ];
        let t = request(&l);
        assert!(t.contains("1. كبّره. العنصر: «اطلب الآن» (button.buy) [index.html، على الجوال]"), "{t}");
        assert!(
            t.contains("2. انقل «سكري» (div.card) إلى مكان «تمر» (h1)")
                && t.contains("3. وسّع هنا. المقصود ما رسمت حوله، قرب يسار الصفحة")
        );
        let u =
            |on: &'static str, width: f64| Under { picture: "data:x", on, page: "index.html", width, height: 5000.0 };
        let (html, w, h) = sheet(&[u("phone", 390.0), u("desktop", 1366.0)], &l);
        assert!(
            html.matches("<circle").count() == 3 && html.matches("<svg").count() == 2 && html.contains(">3</text>")
        );
        // no lower than the notes need
        assert!(w == 1828 && h == 1388, "{w} {h}");
    }
    #[test]
    fn a_first_plan_in_words() {
        let p = |kind: &str, text: &str, x: f64, y: f64| Piece {
            kind: kind.into(),
            text: text.into(),
            x,
            y,
            w: 400.0,
            h: 100.0,
            ..Default::default()
        };
        let l = [p("picture", "", 50.0, 210.0), p("words", "<b>", 550.0, 200.0), p("title", "تمور", 550.0, 20.0)];
        let t = plan_request(&l, "صفحة لمتجر");
        let at = |w: &str| t.find(w).unwrap();
        assert!(
            at("عنوان: «تمور»") < at("نص: «<b>»") && at("نص") < at("صورة (") && t.contains("بـ 5%، وعرضه 40%"),
            "{t}"
        );
        assert!(plan_sheet(&l).contains("&lt;b&gt;"));
        let b = Board { plan: l.to_vec(), ..Default::default() };
        let v = serde_json::to_value(&b).unwrap();
        assert!(v.get("notes").is_none() && serde_json::from_value::<Board>(v).unwrap() == b);
        assert_eq!(Version::default().state(), "draft");
    }
}
