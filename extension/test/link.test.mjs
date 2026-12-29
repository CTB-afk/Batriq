// The way between the extension and the app: numbers, parts, refusals, and an app that is closed.
import assert from "node:assert/strict";
import { test } from "node:test";
import { SITES } from "../dist/driver.js";
import { Gone, Link, PROTOCOL, Refused } from "../dist/link.js";

/** A port whose other side is in our hands. */
function port() {
  const p = { sent: [], hear: null, gone: null };
  p.postMessage = (m) => p.sent.push(m);
  p.disconnect = () => p.gone?.();
  p.onMessage = { addListener: (f) => (p.hear = f) };
  p.onDisconnect = { addListener: (f) => (p.gone = f) };
  return p;
}
const said = (id, more) => ({ v: PROTOCOL, id, ...more });

test("answers find their questions, in any order", async () => {
  const p = port();
  const l = new Link(() => p);
  const a = l.ask("hello", { version: "1" });
  const b = l.ask("next");
  assert.deepEqual(p.sent.map((m) => [m.v, m.id, m.kind]), [[PROTOCOL, 1, "hello"], [PROTOCOL, 2, "next"]]);
  p.hear(said(2, { jobs: [] }));
  p.hear(said(1, { wants: "2" }));
  assert.equal((await a).wants, "2");
  assert.deepEqual((await b).jobs, []);
});
test("what nobody asked for, or another version says, is not heard", async () => {
  const p = port();
  const l = new Link(() => p, 40);
  const a = l.ask("next");
  for (const m of [null, "x", [], { id: 1 }, { v: PROTOCOL + 1, id: 1 }, said(9, {}), said("1", {})]) p.hear(m);
  await assert.rejects(a, Gone);
});
test("a long answer comes in parts", async () => {
  const p = port();
  const l = new Link(() => p);
  const a = l.ask("next");
  const whole = JSON.stringify(said(1, { jobs: ["مهمة طويلة"] }));
  p.hear(said(1, { part: whole.slice(0, 12), at: 0, of: 2 }));
  p.hear(said(1, { part: whole.slice(12), at: 1, of: 2 }));
  assert.deepEqual((await a).jobs, ["مهمة طويلة"]);
});
test("a missing part or a broken one is a failure, never half an answer", async () => {
  const p = port();
  const l = new Link(() => p);
  const a = l.ask("next");
  p.hear(said(1, { part: "{}", at: 1, of: 2 }));
  await assert.rejects(a, Gone);
  const b = l.ask("next");
  p.hear(said(2, { part: "{not json", at: 0, of: 1 }));
  await assert.rejects(b, Gone);
});
test("a refusal says why", async () => {
  const p = port();
  const l = new Link(() => p);
  const a = l.ask("reply");
  p.hear(said(1, { error: "الرد فارغ" }));
  await assert.rejects(a, (e) => e instanceof Refused && e.message === "الرد فارغ");
});
test("when the app closes, everyone waiting is told, and the next question opens it again", async () => {
  const all = [];
  const l = new Link(() => (all.push(port()), all.at(-1)));
  const a = l.ask("next");
  const b = l.ask("state");
  all[0].gone();
  await assert.rejects(a, Gone);
  await assert.rejects(b, Gone);
  assert.equal(l.open, false);
  const c = l.ask("hello");
  assert.equal(all.length, 2);
  all[1].hear(said(3, { wants: "1" }));
  assert.equal((await c).wants, "1");
});
test("no app at all", async () => {
  const l = new Link(() => {
    throw new Error("not found");
  });
  await assert.rejects(l.ask("hello"), Gone);
});
test("only the address of a conversation counts as one", () => {
  const yes = { chatgpt: "https://chatgpt.com/c/ab-12", gemini: "https://gemini.google.com/app/ab12", claude: "https://claude.ai/chat/ab-12" };
  for (const [m, url] of Object.entries(yes)) {
    assert.ok(SITES[m].thread.test(url), url);
    assert.ok(!SITES[m].thread.test(SITES[m].home), SITES[m].home);
    for (const bad of [url.replace("https", "http"), url.replace("://", "://evil."), `${url}/x`, `https://evil.test/${url}`]) assert.ok(!SITES[m].thread.test(bad), bad);
  }
});
