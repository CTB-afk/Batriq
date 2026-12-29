//! The lab sees what is wrong in a page that was made wrong on purpose, and nothing in the same page made right.
use batriq_core::model::GateItem;
use batriq_system::browser;
use batriq_system::trial::{Tried, Try, try_pages};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

const HEAD: &str =
    "<!doctype html><html lang=ar dir=rtl><meta charset=utf8><meta name=viewport content='width=device-width'>";
const GOOD: &str = r#"<style>:root{--b:#fff;--i:#111}@media(prefers-color-scheme:dark){:root{--b:#111;--i:#eee}}body{background:var(--b);color:var(--i);margin:0;padding:16px}button{background:#111;color:#fff;min-height:30px}input{min-height:26px}@keyframes b{50%{opacity:.5}}@media(prefers-reduced-motion:no-preference){h1{animation:b 2s infinite}}</style>
<button id=lang>English</button><h1 id=t>مقهى النخلة</h1><p id=p>قهوة وحلا كل يوم</p>
<form id=f novalidate><label>البريد <input name=email></label><button>احجز</button></form><p id=o></p>
<script>let ar=true;lang.onclick=()=>{ar=!ar;document.documentElement.dir=ar?'rtl':'ltr';t.textContent=ar?'مقهى النخلة':'Palm cafe';p.textContent=ar?'قهوة وحلا كل يوم':'Coffee every day';lang.textContent=ar?'English':'عربي';f.querySelector('button').textContent=ar?'احجز':'Book';f.querySelector('label').firstChild.data=ar?'البريد ':'E-mail '};
f.onsubmit=e=>{e.preventDefault();const v=f.email.value;o.textContent=!v?'اكتب بريدك':/^\S+@\S+\.\S+$/.test(v)?'تم الحجز':'البريد غير صحيح';if(o.textContent==='تم الحجز')localStorage.setItem('book',JSON.stringify({v}))};
try{JSON.parse(localStorage.getItem('book')??'{}')}catch{localStorage.removeItem('book')}</script>"#;
const BAD: &str = r#"<style>body{margin:0;padding:16px;background:#fff}#p{color:#ccc}#w{display:none;width:900px;height:9px}#z{overflow:hidden;height:18px;width:90px}#k{cursor:pointer;width:200px}button{outline:0!important}@keyframes b{50%{opacity:.5}}#z{animation:b 1s infinite}@media(min-width:700px) and (max-width:800px){#w{display:block}}</style>
<button id=lang>English</button><h1 id=t>مقهى النخلة</h1><p id=p>قهوة وحلا كل يوم</p><p>العنوان والدوام</p><p>تواصل معنا</p><div id=w></div><div id=z>عنوان طويل</div><div id=k onclick="this.textContent='تم'">افتح القائمة</div><button style='width:12px;height:12px;padding:0' onclick="this.style.color='red'"></button><h4>قفزة</h4>
<form id=f novalidate><label>البريد <input name=email></label><button>احجز</button></form><p id=o></p>
<script>lang.onclick=()=>{t.textContent='Palm cafe and bakery'};
f.onsubmit=e=>{e.preventDefault();o.textContent='تم الحجز';localStorage.setItem('book',JSON.stringify({v:f.email.value}))};
JSON.parse(localStorage.getItem('book')??'{}')</script>"#;
async fn of(name: &str, page: &str) -> Tried {
    let dir = std::env::temp_dir().join(format!("batriq-lab-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.html"), format!("{HEAD}{page}")).unwrap();
    let (stop, pages) = (CancellationToken::new(), ["index.html".to_string()]);
    let t = Try { root: &dir, pages: &pages, coming: &[], dev: None, stop, limit: Duration::from_secs(60), lab: true };
    let r = try_pages(t).await;
    std::fs::remove_dir_all(&dir).unwrap();
    r.unwrap()
}
fn get<'a>(t: &'a Tried, key: &str) -> &'a GateItem {
    t.trial.lab.iter().find(|i| i.key == key).unwrap()
}
#[tokio::test(flavor = "multi_thread")]
async fn a_page_made_wrong_is_told_from_the_same_page_made_right() {
    if browser::installed().is_empty() {
        return;
    }
    let (good, bad, bare) = tokio::join!(of("good", GOOD), of("bad", BAD), of("bare", "<h1>مرحبا</h1>"));
    println!("{:#?}\n{:#?}", good.trial.lab, bad.trial.lab);
    println!("{:?}\n{:?}", good.trial.doubts, bad.trial);
    assert!(good.trial.faults.is_empty() && good.trial.doubts.is_empty() && !good.trial.unfinished);
    assert!(good.trial.lab.len() == 13 && good.trial.lab.iter().all(|i| i.ok == Some(true)));
    // the page leads nowhere, and that is said too
    assert!(good.trial.pages == 1 && get(&good, "pages").note.contains("الوحيدة"));
    let shots: Vec<&str> = good.shots.iter().map(|s| s.0).collect();
    assert_eq!(shots, ["phone", "desktop", "tablet", "dark"]);
    // certain: wider than a tablet. The rest is for somebody to look at.
    assert!(get(&bad, "sizes").ok == Some(false) && bad.trial.faults.iter().any(|f| f.on == ["tablet"]));
    for (key, says) in [
        ("words", "قهوة وحلا"),
        ("language", "العنوان"),
        ("forms", "فاضي"),
        ("zoom", "ينقص إذا كبر الخط"),
        ("touch", "12×12"),
        ("keys", "تنضغط بالفأرة فقط"),
        ("keys", "ما يبان عليها"),
        ("reader", "بلا اسم يُقرأ: button"),
        ("reader", "قفزة في مستوى"),
        ("motion", "عنوان طويل"),
        ("back", "انقطع حفظ"),
    ] {
        let i = get(&bad, key);
        assert!(i.ok.is_none() && i.list.join(" ").contains(says), "{key}: {i:?}");
    }
    assert!(
        get(&bad, "dark").ok.is_none()
            && get(&bad, "dark").list.is_empty()
            && get(&bad, "dark").note.contains("مظهر واحد")
    );
    // what is not there is not called good
    for key in ["dark", "language", "forms"] {
        assert!(get(&bare, key).ok.is_none() && get(&bare, key).note.starts_with("ما انفحص"), "{:?}", get(&bare, key));
    }
}
