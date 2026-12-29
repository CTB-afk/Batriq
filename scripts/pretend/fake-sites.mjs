// node scripts/pretend/fake-sites.mjs : three invented websites on this computer, for tests. Prints the address, then every message as a line. No real website is used.
import { execFileSync } from "node:child_process"; import { appendFileSync, existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs"; import https from "node:https"; import { tmpdir } from "node:os"; import path from "node:path";
import { page } from "./site-page.mjs"; import { answer } from "./fake-members.mjs";
const ssl = ["C:/Program Files/Git/usr/bin/openssl.exe", "C:/Program Files/Git/mingw64/bin/openssl.exe"].find(existsSync), d = mkdtempSync(path.join(tmpdir(), "batriq-sites-"));
execFileSync(ssl, ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", path.join(d, "k"), "-out", path.join(d, "c"), "-days", "2", "-subj", "/CN=x"], { stdio: "ignore", env: { ...process.env, MSYS_NO_PATHCONV: "1" } });
const key = readFileSync(path.join(d, "k")), cert = readFileSync(path.join(d, "c")), pic = readFileSync("scripts/pretend/picture.png"), hosts = { "chatgpt.com": "chatgpt", "gemini.google.com": "gemini", "claude.ai": "claude" }; rmSync(d, { recursive: true, force: true });
let wall = false; const say = (x) => process.stdout.write(`${JSON.stringify(x)}\n`), simple = process.argv.includes("--simple");
const web = https.createServer({ key, cert }, async (q, s) => {
  const who = hosts[q.headers.host.split(":")[0]]; if (q.url === "/pic") { s.writeHead(200, { "content-type": "image/png" }); return s.end(pic); } if (!who) return s.end("<p>check");
  if (q.url === "/reply") { let b = ""; for await (const c of q) b += c; const x = JSON.parse(b); say({ who, files: x.files, size: x.text.length, text: x.text.slice(0, 200) }); const r = wall ? { wall } : simple ? { reply: `رد ${who} على: ${x.text.slice(0, 40)}` } : await answer(x.text, who); if (process.env.SITES_LOG) appendFileSync(process.env.SITES_LOG, `\n===== ${who}\n${x.text}\n----- reply\n${r.reply}\n`); return s.end(JSON.stringify(r)); }
  s.writeHead(200, { "content-type": "text/html; charset=utf-8" }); s.end(page(who));
}).listen(0, "127.0.0.1", () => say({ port: web.address().port }));
// a line «wall»: from now on they want to know that he is not a robot
process.stdin.on("end", () => process.exit(0)).on("data", (x) => { if (String(x).includes("wall")) wall = true; });
