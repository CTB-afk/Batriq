//! The trial goes on from the first page: a made-up shop that loses the coupon and the choice of pickup on the way to paying, and has an
//! inner page that throws an error, is told from the same shop made right.
use batriq_core::model::GateItem;
use batriq_system::browser;
use batriq_system::dev::dev_of;
use batriq_system::trial::{LEFT, PAGES, SHOP, Tried, Try, try_pages};
use std::path::PathBuf;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// `BROKEN` is put in its place: true or false.
const SERVER: &str = r##"import http from 'node:http';
import fs from 'node:fs';
const broken = BROKEN, codes = JSON.parse(fs.readFileSync('data/coupons.json', 'utf8'));
const top = `<header><a href="/">الرئيسية</a> <a href="/list">المنتجات</a> <a href="/story">قصتنا</a> <a href="/basket">السلة</a> <a href="/logout">خروج</a>${broken ? ' <a href="/gone">الوظائف</a>' : ''} <a href="https://example.com/x">موقع آخر</a></header>`;
const page = (body, code = '') => `<!doctype html><html lang="ar" dir="rtl"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>x</title><style>body{margin:0;padding:12px}</style><body>${top}<main>${body}</main><script>
const get = () => JSON.parse(localStorage.getItem('b') || '{"n":0,"off":0,"way":"delivery"}'), put = (x) => localStorage.setItem('b', JSON.stringify({ ...get(), ...x }));
const sum = (s) => s.n * 45 - s.off + (s.way === 'delivery' ? 15 : 0);
const lines = (s) => '<div><span>المجموع الفرعي</span> <b>' + s.n * 45 + ' ريال</b></div>' + (s.off ? '<div><span>الخصم</span> <b>-' + s.off.toFixed(2) + ' ريال</b></div>' : '') + (s.way === 'delivery' ? '<div><span>رسوم التوصيل</span> <b>15 ريال</b></div>' : '') + '<div><span>الإجمالي</span> <b>' + sum(s).toFixed(2) + ' ريال</b></div>';
const ways = (s) => '<label><input type="radio" name="w" value="delivery"' + (s.way === 'delivery' ? ' checked' : '') + '> توصيل للبيت</label><label><input type="radio" name="w" value="pickup"' + (s.way === 'pickup' ? ' checked' : '') + '> استلام من الفرع</label>';
${code}</script></body></html>`;
const list = page([1, 2, 3].map((i) => `<p><a href="/item/${i}">كعكة ${i}</a> <button onclick="put({n:get().n+1});this.textContent='أضيفت'">أضف للسلة</button></p>`).join(''));
const pages = {
  '/': page('<h1>مخبز</h1><button id="o">العروض</button>', `o.onclick = () => { history.pushState({}, '', '/offers'); document.querySelector('main').innerHTML = '<h1>العروض</h1>'; };`),
  '/offers': page('<h1>العروض</h1>'), '/list': list, '/item/1': page('<h1>كعكة</h1>'), '/item/2': page('<h1>كعكة</h1>'), '/item/3': page('<h1>كعكة</h1>'),
  '/story': page('<h1>قصتنا</h1>', broken ? 'missingThing.start();' : ''),
  '/basket': page('<h1>سلتك</h1><div id="v"></div><form id="f"><label>كود الخصم <input id="c"></label><button>تطبيق</button></form><p id="m"></p><a href="/pay">إتمام الطلب</a>', `
    const draw = () => { const s = get(); v.innerHTML = s.n ? ways(s) + lines(s) : 'السلة فارغة'; };
    v.onchange = (e) => { put({ way: e.target.value }); draw(); };
    f.onsubmit = async (e) => { e.preventDefault(); const r = await fetch('/api/code?c=' + encodeURIComponent(c.value)); if (!r.ok) { m.textContent = 'غير صالح'; return; } put({ off: get().n * 45 * (await r.json()).part }); draw(); };
    draw();`),
  '/pay': page('<h1>الدفع</h1><form><label>الاسم <input name="name"></label><label>الجوال <input name="phone"></label><div id="v"></div><button>أرسل الطلب</button></form>', `
    const s = ${broken ? '{ ...get(), off: 0, way: "delivery" }' : 'get()'}; v.innerHTML = ways(s) + lines(s);`),
};
http.createServer((q, r) => {
  const u = new URL(q.url, 'http://x');
  if (u.pathname === '/api/code') { const part = codes[u.searchParams.get('c')]; r.statusCode = part ? 200 : 404; return r.end(JSON.stringify({ part })); }
  r.setHeader('content-type', 'text/html; charset=utf-8');
  r.statusCode = pages[u.pathname] ? 200 : 404;
  r.end(pages[u.pathname] ?? page('<h1>غير موجودة</h1>'));
}).listen(process.env.PORT || 3000, '127.0.0.1');
"##;

fn home(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("batriq-tour-{name}-{}", std::process::id()));
    std::fs::create_dir_all(d.join("data")).unwrap();
    d
}
async fn shop(broken: bool) -> Option<Tried> {
    let root = home(if broken { "broken" } else { "right" });
    let put = |f: &str, t: &str| std::fs::write(root.join(f), t).unwrap();
    put("server.mjs", &SERVER.replace("BROKEN", if broken { "true" } else { "false" }));
    put("package.json", r#"{"scripts":{"start":"node server.mjs"}}"#);
    put("data/coupons.json", r#"{"BAKE20":0.2}"#);
    let dev = dev_of(&root);
    let pages = ["index.html".to_string()];
    let r = match &dev {
        None => None,
        Some(d) => {
            let (dev, stop) = (Some(d.mark.as_str()), CancellationToken::new());
            let limit = Duration::from_secs(60);
            Some(try_pages(Try { root: &root, pages: &pages, coming: &[], dev, stop, limit, lab: false }).await)
        }
    };
    std::fs::remove_dir_all(&root).unwrap();
    r.map(Result::unwrap)
}
fn get<'a>(t: &'a Tried, key: &str) -> &'a GateItem {
    t.trial.lab.iter().find(|i| i.key == key).unwrap_or_else(|| panic!("{key}: {:#?}", t.trial))
}
#[tokio::test(flavor = "multi_thread")]
async fn what_a_shop_loses_on_the_way_to_paying_is_told() {
    if browser::installed().is_empty() {
        return;
    }
    let (right, broken) = tokio::join!(shop(false), shop(true));
    let (Some(right), Some(broken)) = (right, broken) else { return eprintln!("needs a newer node") };
    println!("{:#?}\n{:#?}", right.trial, broken.trial);
    assert!(right.trial.faults.is_empty() && right.trial.doubts.is_empty(), "nothing is made up");
    // the first, four of its links, the one a button leads to, the way to pay, and three products
    assert_eq!(right.trial.pages, 9);
    assert!(get(&right, PAGES).ok == Some(true) && get(&right, PAGES).note.contains("/offers"));
    assert_eq!(get(&right, LEFT).list, ["/logout"], "what was not opened is named");
    let way = get(&right, SHOP);
    assert!(way.ok == Some(true) && way.list.is_empty() && way.note.contains("BAKE20"), "{way:?}");

    let said = |l: &[batriq_core::model::Fault], page: &str, what: &str| {
        l.iter().any(|f| f.page == page && f.text.contains(what))
    };
    assert!(said(&broken.trial.faults, "/story", "missingThing"));
    assert!(said(&broken.trial.faults, "/gone", "404"));
    assert_eq!(get(&broken, LEFT).list, ["/logout"], "what does not open was tried");
    let way = get(&broken, SHOP);
    assert!(way.ok.is_none() && way.list.len() == 2, "{way:?}");
    assert!(way.list.iter().any(|x| x.contains("BAKE20") && x.contains("9")), "{way:?}");
    assert!(way.list.iter().any(|x| x.contains("استلام") && x.contains("توصيل")), "{way:?}");
    assert!(broken.trial.doubts.len() == 2 && broken.trial.faults.len() == 2, "{:#?}", broken.trial);
}
/// Files that are opened as they are: only what is linked and in the project, and the names of what is there no more.
#[tokio::test(flavor = "multi_thread")]
async fn plain_files_are_followed_too() {
    if browser::installed().is_empty() {
        return;
    }
    let root = home("files");
    let put = |f: &str, body: &str| {
        std::fs::write(root.join(f), format!("<!doctype html><meta charset=utf8>{body}")).unwrap()
    };
    put(
        "index.html",
        "<h1>x</h1><a href='a.html'>a</a><a href='data/b.html?x=1'>b</a><a href='https://example.com'>c</a>",
    );
    put("a.html", "<header>x</header><main></main><script>console.error('no list')</script>");
    put("data/b.html", "<p>b</p><a href='../index.html#top'>back</a><a href='c.html'>c</a>");
    let (stop, pages) = (CancellationToken::new(), ["index.html".to_string()]);
    let limit = Duration::from_secs(60);
    let t = try_pages(Try { root: &root, pages: &pages, coming: &[], dev: None, stop, limit, lab: false }).await;
    std::fs::remove_dir_all(&root).unwrap();
    let t = t.unwrap();
    println!("{:#?}", t.trial);
    let has = |page: &str, what: &str| t.trial.faults.iter().any(|f| f.page == page && f.text.contains(what));
    assert!(has("a.html", "الجزء الرئيسي") && has("data/c.html", "غير موجود"));
    assert_eq!(t.trial.faults.len(), 2, "each is told once");
    assert!(t.trial.doubts.iter().any(|f| f.page == "a.html" && f.text.contains("no list")));
    assert_eq!((t.trial.pages, get(&t, PAGES).ok), (3, Some(false)));
}
/// For a look at a real site: `BATRIQ_SITE` is a copy of it that may be written in.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a copy of a site"]
async fn a_site_of_his() {
    let root = PathBuf::from(std::env::var_os("BATRIQ_SITE").expect("BATRIQ_SITE"));
    let dev = dev_of(&root).expect("a server that can be run");
    let (stop, pages) = (CancellationToken::new(), ["public/index.html".to_string()]);
    let (dev, limit) = (Some(dev.mark.as_str()), Duration::from_secs(110));
    let began = std::time::Instant::now();
    let t = try_pages(Try { root: &root, pages: &pages, coming: &[], dev, stop, limit, lab: false }).await.unwrap();
    println!("{:?}\n{:#?}", began.elapsed(), t.trial);
}
