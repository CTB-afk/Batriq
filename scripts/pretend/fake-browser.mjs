// node scripts/pretend/fake-browser.mjs <port of the invented websites> <pipe of the app> : a hidden, empty browser with the real extension in it, which reaches the invented websites only.
// A browser starts `BatriqLink.exe` itself only after the installer has told Windows about it. A test changes nothing in Windows, so here a small relay starts it.
import { spawn } from "node:child_process"; import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"; import http from "node:http"; import { tmpdir } from "node:os"; import path from "node:path";
const [port, pipe] = process.argv.slice(2), d = mkdtempSync(path.join(tmpdir(), "batriq-ext-")), tick = (ms) => new Promise((r) => setTimeout(r, ms));
const chrome = ["C:/Program Files/BraveSoftware/Brave-Browser/Application/brave.exe", "C:/Program Files/Google/Chrome/Application/chrome.exe", "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe"].find(existsSync);
if (!chrome) { console.log("none"); process.exit(0); }
// ---- the relay ----
let link = null, buf = Buffer.alloc(0); const asks = new Map();
function start() {
  if (link) return link; buf = Buffer.alloc(0); const l = (link = spawn("target/debug/BatriqLink.exe", ["chrome-extension://eleocnajjipiognclkgedegiilcjmkko/"], { env: { ...process.env, BATRIQ_PIPE: pipe }, stdio: ["pipe", "pipe", "ignore"] }));
  l.on("exit", () => { if (link === l) link = null; for (const s of asks.values()) s.res.destroy(); asks.clear(); }); l.stdin.on("error", () => {});
  l.stdout.on("data", (x) => { buf = Buffer.concat([buf, x]); for (;;) { if (buf.length < 4) return; const n = buf.readUInt32LE(0); if (buf.length < 4 + n) return; if (n > 1 << 20) throw new Error("a browser refuses more than 1 MB"); const m = JSON.parse(buf.subarray(4, 4 + n)); buf = buf.subarray(4 + n);
    const s = asks.get(m.id); if (!s) continue; s.got.push(m); if (!m.of || s.got.length === m.of) { asks.delete(m.id); s.res.end(JSON.stringify(s.got)); } } }); return l;
}
const relay = http.createServer(async (q, res) => { res.setHeader("access-control-allow-origin", "*"); let b = []; for await (const c of q) b.push(c); b = Buffer.concat(b); const m = JSON.parse(b); if (m.id === 1 && link) { link.kill(); link = null; } const n = Buffer.alloc(4); n.writeUInt32LE(b.length); asks.set(m.id, { res, got: [] }); const l = start(); l.stdin.write(Buffer.concat([n, b])); }).listen(0, "127.0.0.1");
await new Promise((r) => (relay.listening ? r() : relay.once("listening", r)));
// ---- the extension, with that relay in the place of the browser's own way ----
const ext = path.join(d, "extension"); cpSync("extension/dist", ext, { recursive: true });
const port_ = `(() => { let on = true; const hear = [], gone = []; return { postMessage: (m) => { fetch("http://127.0.0.1:${relay.address().port}", { method: "POST", body: JSON.stringify(m) }).then((r) => r.json()).then((l) => { for (const x of l) for (const f of hear) f(x); }).catch(() => { if (on) { on = false; for (const f of gone) f(); } }); }, disconnect() {}, onMessage: { addListener: (f) => hear.push(f) }, onDisconnect: { addListener: (f) => gone.push(f) } }; })()`;
const w = readFileSync(path.join(ext, "worker.js"), "utf8"), made = w.replace("chrome.runtime.connectNative(HOST)", port_).replace("PACE = 1500", "PACE = 250"); if (made === w || !made.includes("PACE = 250") || !made.includes(port_)) throw new Error("the worker looks different"); writeFileSync(path.join(ext, "worker.js"), made);
const mf = JSON.parse(readFileSync(path.join(ext, "manifest.json"), "utf8")); mf.host_permissions.push("http://127.0.0.1/*"); writeFileSync(path.join(ext, "manifest.json"), JSON.stringify(mf));
const maps = ["chatgpt.com", "gemini.google.com", "claude.ai", "challenges.cloudflare.com", "lh3.google.com"].map((h) => `MAP ${h} 127.0.0.1:${port}`).join(", ");
const br = spawn(chrome, ["--headless=new", `--user-data-dir=${path.join(d, "profile")}`, "--no-first-run", "--disable-sync", "--remote-debugging-pipe", "--enable-unsafe-extension-debugging", "--ignore-certificate-errors", `--host-resolver-rules=${maps}, MAP * ~NOTFOUND, EXCLUDE 127.0.0.1`, "about:blank"], { stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] });
let said = ""; br.stdio[4].on("data", (x) => (said += x)); await tick(1500); br.stdio[3].write(`${JSON.stringify({ id: 1, method: "Extensions.loadUnpacked", params: { path: ext } })}\0`);
for (let i = 0; i < 100 && !said; i++) await tick(100); console.log(said.includes("eleocnajjipiognclkgedegiilcjmkko") ? "ready" : `not loaded: ${said}`);
async function end() { const over = new Promise((r) => br.once("exit", r)); br.stdio[3].write(`${JSON.stringify({ id: 2, method: "Browser.close" })}\0`); await Promise.race([over, tick(5000)]); br.kill(); link?.kill(); await tick(300); try { rmSync(d, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }); } catch { /* the browser lets go of it later */ } process.exit(0); }
process.stdin.on("end", end).resume();
