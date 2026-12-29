//! A project with a server of its own is run on a copy, and Node keeps it there.
use batriq_system::dev::{NoDev, dev_of, start_dev};
use std::io::{Read, Write};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

const SERVER: &str = r#"import http from 'node:http';
import fs from 'node:fs';
import { execSync } from 'node:child_process';
const tried = (f) => { try { return String(f()); } catch (e) { return e.code || 'no'; } };
http.createServer((q, r) => {
  const outside = tried(() => fs.readFileSync(process.env.SystemRoot + '\\win.ini', 'utf8').length);
  const child = tried(() => execSync('whoami').length);
  const kept = tried(() => { fs.writeFileSync('kept.txt', 'yes'); return fs.readFileSync('kept.txt', 'utf8'); });
  r.end([outside, child, kept].join(' '));
}).listen(process.env.PORT || 3000, '127.0.0.1');
"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_server_of_the_project_runs_inside_a_copy_only() {
    let root = std::env::temp_dir().join(format!("batriq-site-test-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let put = |f: &str, t: &str| std::fs::write(root.join(f), t).unwrap();
    put("server.mjs", SERVER);
    let guard = r#"{"scripts":{"start":"node -e \"process.exit(0)\" && node server.mjs"}}"#;
    // more than one plain file to run is never offered, nor a file that serves nothing
    for (start, file) in
        [("node server.mjs && del x", "server.mjs"), ("node ../server.mjs", "x"), ("node one.mjs", "one.mjs")]
    {
        put("package.json", &serde_json::json!({ "scripts": { "start": start } }).to_string());
        if file == "one.mjs" {
            put(file, "console.log(1)");
            std::fs::remove_file(root.join("server.mjs")).unwrap();
        }
        assert!(dev_of(&root).is_none(), "{start}");
    }
    std::fs::remove_file(root.join("one.mjs")).unwrap();
    put("server.mjs", SERVER);
    put("package.json", guard);
    let Some(dev) = dev_of(&root) else { return eprintln!("needs a newer node") };
    assert_eq!(dev.command, "npm start");
    let stop = CancellationToken::new();
    let limit = Duration::from_secs(20);
    assert!(matches!(start_dev(&root, "other", &stop, limit).await, Err(NoDev::Changed)));
    let site = start_dev(&root, &dev.mark, &stop, limit).await.unwrap_or_else(|e| panic!("{e:?}"));
    let port = site.port;
    let said = tokio::task::spawn_blocking(move || {
        let mut c = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(c, "GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
        let mut s = String::new();
        c.read_to_string(&mut s).unwrap();
        s
    });
    let said = said.await.unwrap();
    assert!(said.contains("ERR_ACCESS_DENIED ERR_ACCESS_DENIED yes"), "{said}");
    site.stop().await;
    assert!(!root.join("kept.txt").exists(), "what it writes stays in the copy");
    std::fs::remove_dir_all(&root).unwrap();
}
