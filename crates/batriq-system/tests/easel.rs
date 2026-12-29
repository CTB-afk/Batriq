//! A page looked at again and again while its look is worked on: what is on it, what is wrong with it, and nothing from outside.
use batriq_system::trial::Easel;
use tokio_util::sync::CancellationToken;

const PAGE: &str = r##"<!doctype html><html lang="ar" dir="rtl"><head><meta charset="utf-8"><title>تمور</title><meta name="viewport" content="width=device-width">
<style>:root{--brown:#6b4a2b}body{margin:0;background:#f6efe4;color:#33241a;font:16px Tahoma}h1{margin:20px}.low{color:#c8bfae}.buy{background:var(--brown);color:#fff;border:0;padding:14px 24px}.x{width:20px;height:20px;padding:0}.card{display:inline-block;width:100px;height:90px;background:#fff;margin:4px}.tiny{font-size:9px}</style></head>
<body><h1>تمر المدينة</h1><p class="low">نص باهت</p><p class="tiny">صغير جداً</p><button class="buy" onclick="alert(1)">اطلب الآن</button><button class="x">×</button><img src="https://example.test/a.png">
<div><div class="card"><b>سكري</b></div><div class="card"><b>عجوة</b></div><div class="card"><b>خلاص</b></div></div>LONG<script src="https://example.test/x.js"></script></body></html>"##;

#[tokio::test(flavor = "multi_thread")]
async fn a_page_is_looked_at_again_and_again() {
    let d = std::env::temp_dir().join(format!("batriq-easel-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let put = |t: &str| std::fs::write(d.join("index.html"), t).unwrap();
    put(&PAGE.replace("LONG", ""));
    let e = Easel::open(&d, None, &CancellationToken::new()).await.unwrap();
    let v = e.look("index.html", "phone").await.unwrap();
    assert!((v.on.as_str(), v.width, v.title.as_str(), v.rtl) == ("phone", 390.0, "تمور", true), "{v:?}");
    let size = image_size(&v.picture);
    assert!(size.0 == 780 && f64::from(size.1) == v.height * 2.0, "{size:?}");
    let kinds: Vec<(&str, &str)> = v.faults.iter().map(|f| (f.kind.as_str(), v.items[f.at].tag.as_str())).collect();
    for x in [("faint", "p.low"), ("tiny", "p.tiny"), ("small", "button.x"), ("silent", "img")] {
        assert!(kinds.contains(&x), "{x:?} in {kinds:?}");
    }
    assert!(!kinds.iter().any(|k| k.1 == "button.buy" || k.0 == "wide"), "{kinds:?}");
    assert!(v.offline && v.same.iter().any(|l| l.len() == 3 && v.items[l[0]].tag == "div.card"));
    assert!(v.colors.iter().any(|c| c.0 == "#6b4a2b") && v.fonts[0].0 == "Tahoma");
    let buy = v.items.iter().find(|i| i.tag == "button.buy").unwrap();
    assert!(buy.press && buy.text == "اطلب الآن" && buy.ratio.unwrap() > 7.0);
    // on a computer a small button is not a fault
    let c = e.look("index.html", "desktop").await.unwrap();
    assert!(c.width == 1366.0 && !c.faults.iter().any(|f| f.kind == "small"));
    // one thing, to stand alone: with its look, without what it does
    let (name, html) = e.piece("index.html", "desktop", &buy.path).await.unwrap().unwrap();
    assert!(
        name == "buy" && html.contains("rgb(107, 74, 43)") && !html.contains("alert") && !html.contains("onclick"),
        "{html}"
    );
    assert!(e.piece("index.html", "desktop", "body > nav").await.unwrap().is_none());
    // the file changes, and so does the next look; a page as long as this one is cut
    put(&PAGE.replace("--brown:#6b4a2b", "--brown:#2e6b4a").replace("LONG", "<div style='height:12000px'></div>"));
    let v = e.look("index.html", "tablet").await.unwrap();
    assert!(v.cut && v.height == 9000.0 && v.colors.iter().any(|c| c.0 == "#2e6b4a"));
    assert!(image_size(&v.picture).1 <= 8000);
    // what the app draws itself runs nothing
    let p = e.draw("<body style='margin:0;background:#fff'><script>document.body.style.background='#000'</script><b>1</b></body>", 300, 200).await.unwrap();
    assert_eq!(image_size(&p), (300, 200));
    assert!(!e.gone());
    e.close().await;
    let _ = std::fs::remove_dir_all(&d);
}
fn image_size(b: &[u8]) -> (u32, u32) {
    let f = std::env::temp_dir().join(format!("batriq-easel-{}-{}.img", std::process::id(), b.len()));
    std::fs::write(&f, b).unwrap();
    let p = batriq_system::picture::pixels(&f).unwrap();
    let _ = std::fs::remove_file(f);
    (p.width, p.height)
}
