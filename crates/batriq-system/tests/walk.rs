//! What is handed over is tried by the app itself: a page as somebody new, a program on a copy, a paper as he would print it.
use batriq_core::drive::{Line, moves, proof_of};
use batriq_system::trial::{Walks, args, walk};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

const PAGE: &str = r##"<!doctype html><html lang="ar" dir="rtl"><head><meta charset="utf-8"><title>مواعيد</title></head><body><h1>المواعيد</h1>
<label>الاسم: <input id="n"></label><label for="t">الوقت</label><select id="t"><option>10:00</option><option>11:00</option></select><button id="b">احجز</button><p id="m" role="status"></p><ul id="l"></ul>
<script>const k="m",all=()=>JSON.parse(localStorage.getItem(k)||"[]"),keep=(l)=>{localStorage.setItem(k,JSON.stringify(l));draw()},draw=()=>{l.innerHTML="";for(const x of all()){const e=document.createElement("li");e.textContent=x.n+" "+x.t+" ";const c=document.createElement("button");c.textContent="ألغِ";c.onclick=()=>{if(confirm("تلغي الموعد؟"))keep(all().filter(y=>y.t!==x.t))};e.append(c);l.append(e)}};
b.onclick=()=>{if(!n.value.trim()){m.textContent="اكتب الاسم";return}if(all().some(x=>x.t===t.value)){m.textContent="الوقت محجوز";return}keep([...all(),{n:n.value,t:t.value}]);m.textContent="تم الحجز"};draw()</script></body></html>"##;
const TOOL: &str = r#"import csv, json, sys
def main(a):
    if "--help" in a:
        print("usage: tool.py in.csv out.json"); return 0
    if len(a) != 2:
        print("two files are needed", file=sys.stderr); return 2
    rows = list(csv.reader(open(a[0], encoding="utf8"))); head = rows[0]
    for i, r in enumerate(rows[1:], 2):
        if len(r) != len(head):
            print(f"line {i} is damaged", file=sys.stderr); return 3
    json.dump([dict(zip(head, r)) for r in rows[1:]], open(a[1], "w", encoding="utf8"), ensure_ascii=False); return 0
sys.exit(main(sys.argv[1:]))
"#;

fn home(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("batriq-walk-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn line(id: u32, at: &str, w: Value) -> Line {
    let walk = moves(&w);
    Line { id, at: at.into(), proof: proof_of(&walk).into(), walk, path: format!("line {id}"), ..Default::default() }
}
async fn go(root: &std::path::Path, list: Vec<Line>, page: Option<&str>, run: bool) -> batriq_system::trial::WalkedAll {
    let w = Walks {
        root: root.into(),
        list,
        page: page.map(Into::into),
        coming: vec![],
        dev: None,
        run,
        stop: CancellationToken::new(),
        limit: Duration::from_secs(100),
    };
    walk(w).await.unwrap()
}
#[tokio::test(flavor = "multi_thread")]
async fn a_page_is_walked_as_somebody_new_and_as_one_who_comes_back() {
    let d = home("page");
    std::fs::write(d.join("index.html"), PAGE).unwrap();
    let book = |more: Value| {
        let mut l = vec![json!(["fill", "الاسم", "سارة"]), json!(["pick", "الوقت", "10:00"]), json!(["press", "احجز"])];
        l.extend(more.as_array().unwrap().iter().cloned());
        Value::from(l)
    };
    let list = vec![
        line(1, "index.html", book(json!([["see", "", "تم الحجز"], ["reopen"], ["see", "", "سارة ١٠:٠٠"]]))),
        line(2, "", book(json!([["press", "احجز"], ["see", "", "الوقت محجوز"]]))),
        // the first line's booking is not here: each begins as somebody new. His yes to what the page asks counts
        line(3, "index.html", book(json!([["press", "ألغِ"], ["see", "", "تلغي الموعد؟"], ["not", "", "سارة 10:00"]]))),
        line(4, "index.html", json!([["press", "احجز"], ["see", "", "اكتب الاسم"]])),
        line(5, "index.html", json!([["press", "احفظ الموعد"], ["see", "", "تم"]])),
        line(6, "index.html", json!([["see", "", "دفع"]])),
        line(7, "gone.html", json!([["see", "", "المواعيد"]])),
        line(8, "", json!([])),
    ];
    let r = go(&d, list, Some("index.html"), false).await;
    let states: Vec<&str> = r.list.iter().map(|l| l.state.as_str()).collect();
    assert_eq!(states, ["ok", "ok", "ok", "ok", "bad", "bad", "bad", "idle"], "{:#?}", r.list);
    assert!(r.list[4].why.contains("احفظ الموعد") && r.list[4].why.contains("«احجز»"), "{}", r.list[4].why);
    assert!(r.list[0].seen.len() == 6 && r.shots.len() >= 6 && r.shots[0].1.len() > 2000);
    let _ = std::fs::remove_dir_all(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_program_is_run_on_a_copy_and_only_when_he_said_so() {
    let d = home("run");
    std::fs::write(d.join("tool.py"), TOOL).unwrap();
    let good = json!([
        ["write", "in.csv", "name,n\nسارة,1\n"],
        ["run", "tool.py", "in.csv out.json"],
        ["code", "", "0"],
        ["same", "out.json", "[{\"name\":\"سارة\",\"n\":\"1\"}]"],
        ["twice"]
    ]);
    let list = || {
        vec![
            line(1, "tool.py", good.clone()),
            line(
                2,
                "tool.py",
                json!([
                    ["write", "in.csv", "a,b\n1\n"],
                    ["run", "tool.py", "in.csv out.json"],
                    ["code", "", "!0"],
                    ["says", "", "line 2"]
                ]),
            ),
            line(3, "tool.py", json!([["run", "tool.py", "--help"], ["code", "", "0"], ["says", "", "usage"]])),
            line(4, "tool.py", json!([["run", "tool.py", ""], ["code", "", "0"]])),
            line(5, "tool.py", json!([["run", "tool.py", "C:\\Windows\\win.ini out.json"], ["code", "", "0"]])),
        ]
    };
    let r = go(&d, list(), None, false).await;
    assert!(r.list.iter().all(|l| l.state == "idle" && l.seen.is_empty()));
    let r = go(&d, list(), None, true).await;
    let states: Vec<&str> = r.list.iter().map(|l| l.state.as_str()).collect();
    assert_eq!(states, ["ok", "ok", "ok", "bad", "idle"], "{:#?}", r.list);
    assert!(r.list[3].why.contains("two files are needed"));
    // nothing of it is left in his project
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(&d);
}
const SERVICE: &str = r#"const http = require("http"); let items = [{ id: 1, name: "سارة" }];
http.createServer((q, r) => { const say = (c, b) => { r.writeHead(c, { "content-type": "application/json" }); r.end(JSON.stringify(b)); }; let t = ""; q.on("data", (d) => (t += d)); q.on("end", () => {
  if (q.url === "/items" && q.method === "GET") return say(200, items);
  if (q.url === "/items" && q.method === "POST") { if (q.headers.authorization !== "Bearer test") return say(401, { error: "sign in" }); let b; try { b = JSON.parse(t); } catch { return say(400, { error: "not json" }); } if (!b.name) return say(422, { error: "name is needed" }); items.push({ id: items.length + 1, name: b.name }); return say(201, items.at(-1)); }
  say(404, { error: "nothing here" }); }); }).listen(process.env.PORT, "127.0.0.1");"#;
#[tokio::test(flavor = "multi_thread")]
async fn a_service_is_asked_by_a_client_that_is_not_its_own() {
    let d = home("api");
    std::fs::write(d.join("server.js"), SERVICE).unwrap();
    std::fs::write(d.join("dead.js"), "throw new Error('no database')").unwrap();
    let up = json!(["serve", "server.js", ""]);
    let auth = "Authorization: Bearer test\n\n";
    let list = vec![
        line(
            1,
            "server.js",
            json!([
                up,
                ["ask", "GET /items", ""],
                ["code", "", "200"],
                ["says", "", "سارة"],
                ["same", "", "[{\"name\":\"سارة\",\"id\":1}]"]
            ]),
        ),
        line(
            2,
            "server.js",
            json!([
                up,
                ["ask", "POST /items", format!("{auth}{{\"name\":\"علي\"}}")],
                ["code", "", "201"],
                ["ask", "GET /items", ""],
                ["says", "", "علي"]
            ]),
        ),
        // the one before added a name to a service of its own
        line(
            3,
            "server.js",
            json!([
                up,
                ["ask", "GET /items", ""],
                ["quiet", "", "علي"],
                ["ask", "POST /items", "{\"name\":\"x\"}"],
                ["code", "", "401"],
                ["ask", "POST /items", format!("{auth}{{bad")],
                ["code", "", "400"]
            ]),
        ),
        line(4, "server.js", json!([up, ["ask", "DELETE /items", ""], ["code", "", "204"]])),
        line(5, "dead.js", json!([["serve", "dead.js", ""], ["ask", "GET /", ""], ["code", "", "200"]])),
        line(6, "server.js", json!([up, ["ask", "http://example.com/", ""], ["code", "", "200"]])),
    ];
    let r = go(&d, list, None, true).await;
    let states: Vec<&str> = r.list.iter().map(|l| l.state.as_str()).collect();
    assert_eq!(states, ["ok", "ok", "ok", "bad", "bad", "idle"], "{:#?}", r.list);
    assert!(r.list[3].why.contains("404") && r.list[4].why.contains("no database"), "{:#?}", r.list);
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
    let _ = std::fs::remove_dir_all(&d);
}
const OFFICE: &str = r#"import sys, zipfile
def made(name, parts):
    with zipfile.ZipFile(name, "w") as z:
        z.writestr("[Content_Types].xml", "<Types></Types>")
        for k, v in parts.items(): z.writestr(k, v)
p = lambda s, t: f'<w:p><w:pPr><w:pStyle w:val="{s}"/></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p>'
made("report.docx", {"word/document.xml": "<w:document><w:body>" + p("Heading1", "التقرير") + p("Heading2", "الملخص") + p("Body", "كلام مهم") + "</w:body></w:document>"})
slide = lambda t, b: f'<p:sld><p:sp><p:ph type="title"/><a:p><a:r><a:t>{t}</a:t></a:r></a:p></p:sp><p:sp><a:p><a:r><a:t>{b}</a:t></a:r></a:p></p:sp></p:sld>'
made("deck.pptx", {"ppt/slides/slide1.xml": slide("البداية", "أهلا"), "ppt/slides/slide2.xml": slide("", "بلا عنوان")})
open("bad.docx", "wb").write(b"not a document")
"#;
#[tokio::test(flavor = "multi_thread")]
async fn what_joins_several_kinds_is_tried_where_they_meet() {
    let d = home("mixed");
    std::fs::write(d.join("make.py"), OFFICE).unwrap();
    std::fs::write(d.join("sums.py"), "import json\njson.dump({'total': 42}, open('data.json', 'w'))\n").unwrap();
    std::fs::write(d.join("server.js"), "const http=require('http'),fs=require('fs');http.createServer((q,r)=>{const f=q.url==='/data'?'data.json':'index.html';r.end(fs.readFileSync(f))}).listen(process.env.PORT,'127.0.0.1')").unwrap();
    std::fs::write(d.join("index.html"), "<!doctype html><meta charset=utf-8><h1>المجموع</h1>").unwrap();
    // a game: a move, a wall, a win, and once more
    std::fs::write(d.join("game.html"), "<!doctype html><html lang=ar><meta charset=utf-8><h1>المتاهة</h1><p id=s></p><button id=b>من جديد</button><script>let x,n;const show=(t)=>s.textContent=t,go=()=>{x=0;n=0;show('المكان 0')};b.onclick=()=>{go();b.blur()};onkeydown=e=>{if(x>2)return;const d={ArrowRight:1,ArrowLeft:-1}[e.key];if(!d)return;if(x+d<0)return show('جدار');x+=d;n++;show(x>2?'فزت في '+n:'المكان '+x)};go()</script>").unwrap();
    let make = json!(["run", "make.py", ""]);
    let right = json!(["key", "", "ArrowRight"]);
    let list = vec![
        line(
            1,
            "make.py",
            json!([
                make,
                ["file", "report.docx"],
                ["has", "report.docx", "كلام مهم"],
                ["order", "report.docx"],
                ["has", "deck.pptx", "أهلا"]
            ]),
        ),
        line(2, "make.py", json!([make, ["order", "deck.pptx"]])),
        line(3, "make.py", json!([make, ["file", "bad.docx"]])),
        line(
            4,
            "server.js",
            json!([
                ["run", "sums.py", ""],
                ["serve", "server.js", ""],
                ["ask", "GET /data", ""],
                ["same", "", "{\"total\":42}"],
                ["ask", "GET /", ""],
                ["says", "", "المجموع"]
            ]),
        ),
        line(
            5,
            "game.html",
            json!([
                ["key", "", "ArrowLeft"],
                ["see", "", "جدار"],
                right,
                right,
                right,
                ["see", "", "فزت في 3"],
                ["press", "من جديد"],
                ["see", "", "المكان 0"],
                right,
                ["see", "", "المكان 1"]
            ]),
        ),
    ];
    let r = go(&d, list, Some("game.html"), true).await;
    let states: Vec<&str> = r.list.iter().map(|l| l.state.as_str()).collect();
    assert_eq!(states, ["ok", "bad", "bad", "ok", "ok"], "{:#?}", r.list);
    assert!(r.list[1].why.contains("عنوان فارغ") && r.list[2].why.contains("تالف"), "{:#?}", r.list);
    let _ = std::fs::remove_dir_all(&d);
}
/// Built and run with what is on this computer. A language that is not here is told, not failed.
#[tokio::test(flavor = "multi_thread")]
async fn tools_in_other_languages_are_built_and_run() {
    let d = home("built");
    let put = |f: &str, t: &str| {
        let to = d.join(f);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, t).unwrap();
    };
    put("Cargo.toml", "[package]\nname = \"sum\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n");
    put(
        "src/main.rs",
        "fn main() { let l: Result<Vec<i64>, _> = std::env::args().skip(1).map(|x| x.parse()).collect(); match l { Ok(l) => println!(\"sum {}\", l.iter().sum::<i64>()), Err(e) => { eprintln!(\"not a number: {e}\"); std::process::exit(2) } } }",
    );
    put(
        "net/net.csproj",
        "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net10.0</TargetFramework></PropertyGroup></Project>",
    );
    put(
        "net/Program.cs",
        "if (args.Length == 0) { System.Console.Error.WriteLine(\"a name is needed\"); return 3; } System.Console.WriteLine(\"hello \" + args[0]); return 0;",
    );
    put(
        "Hi.java",
        "public class Hi { public static void main(String[] a) { System.out.println(\"java \" + a.length); } }",
    );
    put("hi.go", "package main\nimport \"fmt\"\nfunc main() { fmt.Println(\"go\") }\n");
    let list = vec![
        line(
            1,
            "Cargo.toml",
            json!([
                ["run", "Cargo.toml", "2 40"],
                ["code", "", "0"],
                ["says", "", "sum 42"],
                ["run", "Cargo.toml", "x"],
                ["code", "", "2"],
                ["says", "", "not a number"],
                ["twice"]
            ]),
        ),
        line(
            2,
            "net/net.csproj",
            json!([
                ["run", "net/net.csproj", "sara"],
                ["code", "", "0"],
                ["says", "", "hello sara"],
                ["run", "net/net.csproj", ""],
                ["code", "", "3"]
            ]),
        ),
        line(3, "Hi.java", json!([["run", "Hi.java", "a b"], ["says", "", "java 2"]])),
        line(4, "hi.go", json!([["run", "hi.go", ""], ["says", "", "go"]])),
    ];
    let r = go(&d, list, None, true).await;
    println!("{:#?}", r.list);
    for l in &r.list {
        assert!(l.state == "ok" || l.why.contains("غير موجود على هذا الجهاز"), "{l:#?}");
    }
    assert_eq!(r.list[0].state, "ok");
    assert!(!d.join("target").exists() && !d.join("net/obj").exists());
    let _ = std::fs::remove_dir_all(&d);
}
#[tokio::test(flavor = "multi_thread")]
async fn a_paper_is_read_in_its_order_and_printed() {
    let d = home("paper");
    std::fs::write(d.join("r.html"), "<!doctype html><meta charset=utf-8><h1>التقرير</h1><h2>الملخص</h2><p>كلام <b>مهم</b></p><div style='break-before:page'><h2>المصادر</h2></div>").unwrap();
    std::fs::write(d.join("bad.md"), "# أ\n### ب\n").unwrap();
    let list = vec![
        line(1, "", json!([["file", "r.html"], ["has", "r.html", "كلام مهم"], ["order", "r.html"], ["pdf", "r.html"]])),
        line(2, "", json!([["order", "bad.md"]])),
        line(3, "", json!([["has", "r.html", "الميزانية"]])),
    ];
    let r = go(&d, list, None, false).await;
    let states: Vec<&str> = r.list.iter().map(|l| l.state.as_str()).collect();
    assert_eq!(states, ["ok", "bad", "bad"], "{:#?}", r.list);
    assert!(r.list[0].seen[3].contains("عدد الصفحات 2"), "{:?}", r.list[0].seen);
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn a_command_is_cut_into_words_without_a_shell() {
    assert_eq!(args(r#"a "b c" --x='1 2' "" ; rm"#), ["a", "b c", "--x=1 2", "", ";", "rm"]);
}
