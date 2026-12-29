//! With a real language server, when there is one on this computer: the Lua one, asked as the editor asks it.
//! `BATRIQ_LUA=<its program>` names it. Without it nothing is run, and that is said.
use batriq_code::lsp::{KINDS, Kind, Server, edits};
use batriq_code::text::Doc;
use std::path::PathBuf;
use std::time::Duration;

#[tokio::test(flavor = "multi_thread")]
async fn a_real_server_knows_the_project() {
    let Some(program) = std::env::var_os("BATRIQ_LUA").map(PathBuf::from) else {
        return eprintln!("no real language server was named, so none was tried");
    };
    let d = std::env::temp_dir().join(format!("batriq real server {}", std::process::id()));
    std::fs::create_dir_all(d.join("src")).unwrap();
    // it writes its own notes where it is told, not beside itself
    let logs: &'static str = Box::leak(format!("--logpath={}", d.join("logs").display()).into_boxed_str());
    let meta: &'static str = Box::leak(format!("--metapath={}", d.join("meta").display()).into_boxed_str());
    let args: &'static [&'static str] = Box::leak(vec![logs, meta].into_boxed_slice());
    let k = KINDS.iter().find(|k| k.name == "Lua").unwrap();
    let k: &'static Kind =
        Box::leak(Box::new(Kind { name: k.name, speaks: k.speaks, program: k.program, args, get: k.get }));
    let price = "local M = {}\n--- سعر الطلب بعد الخصم\nfunction M.total(price, count)\n  return price * count\nend\nreturn M\n";
    let main =
        "local price = require(\"src.price\")\nlocal sum = price.total(5, 2)\nprint(sum)\nprint(sum, missing_name)\n";
    std::fs::write(d.join("src/price.lua"), price).unwrap();
    std::fs::write(d.join("main.lua"), main).unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let s = Server::start(k, &program, &d, move || {
        let _ = tx.send(());
    })
    .await
    .unwrap();
    s.show("src/price.lua", "lua", price.into());
    s.show("main.lua", "lua", main.into());
    let doc = Doc::new(main);
    let far = tokio::time::sleep(Duration::from_secs(60));
    tokio::pin!(far);
    while !s.faults("main.lua").iter().any(|f| f.fault(&doc).text.contains("missing_name")) {
        tokio::select! { _ = rx.recv() => {}, () = &mut far => panic!("it said nothing of the name that is nowhere") }
    }
    let l = s.complete("main.lua", (1, 18)).await.unwrap();
    assert!(l.iter().any(|o| o.label.starts_with("total")), "it offers what the other file has: {l:?}");
    let h = s.hover("main.lua", (1, 20)).await.unwrap().unwrap();
    assert!(h.contains("سعر الطلب بعد الخصم"), "{h}");
    let to = s.definition("main.lua", (1, 20)).await.unwrap();
    assert!(to.iter().any(|p| p.rel == "src/price.lua" && p.at.0.0 == 2), "{to:?}");
    assert!(s.references("main.lua", (1, 7)).await.unwrap().len() >= 3);
    let c = s.rename("main.lua", (1, 7), "all").await.unwrap();
    let mut now = Doc::new(main);
    now.apply(edits(&doc, &c.iter().find(|x| x.0 == "main.lua").unwrap().1));
    assert_eq!(now.text(), main.replace("sum", "all"));
    // written badly, and put in order by it
    let bad = "local a   =  1\nif a then\nprint( a )\nend\n";
    s.show("main.lua", "lua", bad.into());
    let mut now = Doc::new(bad);
    now.apply(edits(&Doc::new(bad), &s.format("main.lua", "    ").await.unwrap()));
    assert_eq!(now.text(), "local a = 1\nif a then\n    print(a)\nend\n");
    assert!(s.symbols("src/price.lua").await.unwrap().iter().any(|x| x.name.contains("total")));
    s.stop().await;
    assert!(s.gone());
    let _ = std::fs::remove_dir_all(d);
}
