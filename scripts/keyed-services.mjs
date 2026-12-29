// Made-up answers of Figma and GitLab for tests, in the form their documents give. Never part of the app.   node keyed-services.mjs PORT KEY
import http from "node:http";
import zlib from "node:zlib";
const [port, key] = [+process.argv[2], process.argv[3]], me = `http://127.0.0.1:${port}`;
const rgb = (r, g, b) => [{ type: "SOLID", color: { r: r / 255, g: g / 255, b: b / 255, a: 1 } }], box = (width, height) => ({ x: 0, y: 0, width, height });
const text = { id: "1:3", type: "TEXT", name: "Title", characters: "تمور النخلة", absoluteBoundingBox: box(300, 40), fills: rgb(107, 74, 43), styles: { fill: "S:1", text: "S:2" }, style: { fontFamily: "Tahoma", fontWeight: 700, fontSize: 28, lineHeightPx: 36 } };
const frame = { id: "1:2", type: "FRAME", name: "Home", absoluteBoundingBox: box(390, 844), fills: rgb(250, 246, 240), layoutMode: "VERTICAL", itemSpacing: 16, paddingTop: 24, paddingLeft: 20, paddingRight: 20, children: [text, { id: "1:4", type: "RECTANGLE", name: "Hidden", visible: false }, { id: "1:5", type: "FRAME", name: "Buy", cornerRadius: 12, absoluteBoundingBox: box(350, 48), fills: rgb(90, 61, 138), styles: { fill: "S:3" } }] };
const file = { name: "Shop", lastModified: "2026-12-01T10:00:00Z", document: { id: "0:0", type: "DOCUMENT", children: [{ id: "0:1", type: "CANVAS", name: "Page 1", children: [frame] }] }, styles: { "S:1": { name: "Brown", styleType: "FILL" }, "S:2": { name: "Heading", styleType: "TEXT" }, "S:3": { name: "Brand/Main", styleType: "FILL" } } };
const crc = b => { let c = ~0; for (const x of b) { c ^= x; for (let i = 0; i < 8; i++) c = c >>> 1 ^ (c & 1 ? 0xedb88320 : 0); } return ~c >>> 0; };
const chunk = (t, d) => { const b = Buffer.concat([Buffer.from(t), d]), n = Buffer.alloc(4), c = Buffer.alloc(4); n.writeUInt32BE(d.length); c.writeUInt32BE(crc(b)); return Buffer.concat([n, b, c]); };
const head = Buffer.alloc(13); head.writeUInt32BE(200, 0); head.writeUInt32BE(320, 4); head[8] = 8; head[9] = 2;
const png = Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), chunk("IHDR", head), chunk("IDAT", zlib.deflateSync(Buffer.concat(Array.from({ length: 320 }, (_, y) => Buffer.from([0, ...Array(200).fill(y < 60 ? [107, 74, 43] : [250, 246, 240]).flat()]))))), chunk("IEND", Buffer.alloc(0))]);
http.createServer((q, r) => {
  const u = new URL(q.url, me), p = decodeURIComponent(u.pathname), say = (c, v) => r.writeHead(c, { "content-type": "application/json" }).end(JSON.stringify(v)), lab = p.startsWith("/api/v4/");
  if (p === "/drawn.png") return q.headers["x-figma-token"] ? say(400, { err: "a key came here" }) : r.writeHead(200, { "content-type": "image/png" }).end(png);
  if (q.method !== "GET" || q.headers[lab ? "private-token" : "x-figma-token"] !== key) return lab ? say(401, { message: "401 Unauthorized" }) : say(403, { status: 403, err: "Invalid token" });
  if (p === "/v1/me") return say(403, { status: 403, err: "Invalid scope(s): file_content:read. This endpoint requires the current_user:read scope" });
  if (p === "/v1/files/AbCdEf123456") return say(200, file);
  if (p === "/v1/files/AbCdEf123456/nodes") return say(200, { nodes: { [u.searchParams.get("ids")]: u.searchParams.get("ids") === "1:2" ? { document: frame } : null } });
  if (p === "/v1/images/AbCdEf123456") return say(200, { err: null, images: { [u.searchParams.get("ids")]: me + "/drawn.png" } });
  if (p === "/api/v4/user") return say(200, { username: "someone" });
  if (p === "/api/v4/projects/shop/site/issues") return say(200, [{ iid: 3, title: "السعر غلط" }]);
  say(404, { message: "404 Not found", err: "Not found" });
}).listen(port, "127.0.0.1", () => console.log("ready"));
