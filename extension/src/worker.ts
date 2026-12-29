// Asks the app on this computer whether a member is needed on his website, takes the message there in a tab, and brings the reply back.
// It talks to the app and to the website itself, nowhere else, and keeps nothing after the work ends.
import { look, peek, png, SITES, write, type Member, type Picture, type Why } from "./driver.js";
import { Gone, HOST, Link, Refused } from "./link.js";

const PACE = 1500;
const wait = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
const app = new Link(() => chrome.runtime.connectNative(HOST));
const version = chrome.runtime.getManifest().version;

/** One message on its way. `tab` and `sent` are there when the browser had stopped this program in the middle. */
interface Job {
  id: string;
  member: Member;
  draw: boolean;
  text: string;
  images: Picture[];
  thread: string | null;
  tab?: number;
  sent?: number;
  twice?: boolean;
}
type Live = Record<string, Job>;
const jobs = new Set<string>();
const isMember = (m: unknown): m is Member => typeof m === "string" && Object.hasOwn(SITES, m);
function readJob(v: unknown): Job | null {
  const j = v as Partial<Job> | null;
  if (typeof j?.id !== "string" || !isMember(j.member) || typeof j.text !== "string") return null;
  return { id: j.id, member: j.member, draw: j.draw === true, text: j.text, images: Array.isArray(j.images) ? j.images : [], thread: typeof j.thread === "string" ? j.thread : null };
}
async function live(): Promise<Live> {
  return ((await chrome.storage.session.get("live"))["live"] as Live | undefined) ?? {};
}
async function keep(j: Job): Promise<void> {
  await chrome.storage.session.set({ live: { ...(await live()), [j.id]: j } });
}
async function drop(id: string): Promise<void> {
  const l = await live();
  delete l[id];
  await chrome.storage.session.set({ live: l });
}
async function run<A extends unknown[], R>(tab: number, func: (...a: A) => R, ...args: A): Promise<Awaited<R> | undefined> {
  const r = await chrome.scripting.executeScript({ target: { tabId: tab }, world: "MAIN", func, args });
  return r[0]?.result as Awaited<R> | undefined;
}
const front = (tab: number) => chrome.tabs.update(tab, { active: true }).then(() => {}, () => {});
const close = (tab: number) => chrome.tabs.remove(tab).catch(() => {});

/** Somebody else has the message now, or it is not needed any more. */
class Dropped extends Error {}
class Halt extends Error {
  constructor(readonly why: Why) {
    super(why);
  }
}

async function carry(j: Job): Promise<void> {
  if (jobs.has(j.id)) return;
  jobs.add(j.id);
  try {
    await through(j);
    await drop(j.id);
    if (j.tab !== undefined) await close(j.tab);
  } catch (e) {
    if (e instanceof Gone) return; // the app is closed: the tab stays, and the work goes on when it opens
    const stopped = (more: Record<string, unknown>) => app.ask("state", { of: j.id, state: "stopped", ...more }).catch(() => {});
    if (e instanceof Halt) {
      await stopped({ why: e.why });
      if (j.tab !== undefined && ["check", "login", "limit"].includes(e.why)) await front(j.tab);
    } else if (!(e instanceof Dropped)) {
      const text = e instanceof Refused ? e.message : `تعذر إكمال النقل من الموقع (${String((e as Error).message).slice(0, 120)}).`;
      await stopped({ why: "reply", text });
    }
    await drop(j.id);
  } finally {
    jobs.delete(j.id);
  }
}
/** From the tab to the reply. */
async function through(j: Job): Promise<void> {
  const site = SITES[j.member];
  let shown = false;
  const say = async (state: "opening" | "writing", more: Record<string, unknown> = {}) => {
    if ((await app.ask("state", { of: j.id, state, ...more }))["go"] !== true) throw new Dropped();
  };
  const put = async (tab: number, text: string, images: Picture[]) => {
    const w = await run(tab, write, j.member, text, images);
    if (!w?.sent) throw new Halt(w?.error === "draft" ? "draft" : "page");
  };
  if (j.tab === undefined) {
    const url = j.thread && site.thread.test(j.thread) ? j.thread : site.home;
    const tab = (await chrome.tabs.create({ url, active: false })).id;
    if (tab === undefined) throw new Halt("page");
    j.tab = tab;
    await keep(j);
  }
  const tab = j.tab;
  if (!j.sent) {
    for (let i = 0; ; i++) {
      if (i === 90) throw new Halt("page");
      await wait(500);
      if (i % 10 === 0)
        await say("opening").catch(async (e: unknown) => {
          if (e instanceof Dropped) await close(tab);
          throw e;
        });
      const s = await run(tab, look, j.member).catch(() => null);
      if (s?.stop) throw new Halt(s.why);
      if (s?.ready && i > 0) break;
      if (i === 40) {
        shown = true;
        await front(tab);
      }
    }
    await put(tab, j.text, j.images);
    j.sent = Date.now();
    j.images = [];
    await keep(j);
  }
  let size = -1;
  let moved = Date.now();
  for (;;) {
    await wait(PACE);
    const at = await chrome.tabs.get(tab).catch(() => null);
    if (!at) throw new Halt("closed");
    const url = at.url?.split(/[?#]/)[0] ?? "";
    await say("writing", site.thread.test(url) ? { thread: url } : {});
    const p = await run(tab, peek, j.member, j.draw).catch(() => null);
    if (p?.stop) throw new Halt(p.why ?? "page");
    if (p?.done && !j.draw) {
      const again = (await app.ask("reply", { of: j.id, text: p.text ?? "" }))["again"];
      if (typeof again !== "string") return;
      await put(tab, again, []);
      size = -1;
      moved = Date.now();
      continue;
    }
    if (p?.done && Date.now() - moved > 15_000) {
      // the website failed to draw: asked once more
      if (j.twice) throw new Halt("nopicture");
      j.twice = true;
      await keep(j);
      await put(tab, j.text, []);
      size = -1;
      moved = Date.now();
      continue;
    }
    const source = p?.image ?? p?.address;
    if (source) {
      const b = await (await fetch(source, p?.image ? {} : { credentials: "include" })).blob();
      await app.ask("image", { of: j.id, data: await png(`data:${b.type || "image/png"};base64,${await base64(b)}`) });
      return;
    }
    if (p?.size !== undefined && p.size !== size) {
      size = p.size;
      moved = Date.now();
    }
    if (Date.now() - moved > 90_000 && !shown) {
      shown = true; // a page may rest while it is behind another
      await front(tab);
    }
    if (Date.now() - moved > 480_000) throw new Halt("silent");
  }
}
async function base64(b: Blob): Promise<string> {
  const a = new Uint8Array(await b.arrayBuffer());
  let s = "";
  for (let i = 0; i < a.length; i += 32768) s += String.fromCharCode(...a.subarray(i, i + 32768));
  return btoa(s);
}
/** Is he signed in here? A tab is opened and looked at, nothing is written. It stays open only when it needs him. */
async function probe(m: Member): Promise<void> {
  let tab: number | undefined;
  let r: { ok: boolean; why?: Why } = { ok: false, why: "page" };
  try {
    tab = (await chrome.tabs.create({ url: SITES[m].home, active: false })).id;
    for (let i = 0; i < 50 && tab !== undefined; i++) {
      await wait(500);
      const s = await run(tab, look, m).catch(() => null);
      if (s?.stop && i > 6) {
        r = { ok: false, why: s.why };
        break;
      }
      if (s && !s.stop && s.ready && i > 3) {
        r = { ok: true };
        break;
      }
    }
  } catch {
    // told as it is
  }
  if (tab !== undefined) await (r.why === "login" || r.why === "check" ? front(tab) : close(tab));
  await app.ask("probed", { member: m, ...r }).catch(() => {});
}
/** The app came with a newer extension than this one: it is taken once, when nothing is on its way. */
async function renewed(wants: unknown): Promise<boolean> {
  if (typeof wants !== "string" || wants === version || jobs.size) return false;
  if ((await chrome.storage.local.get("tried"))["tried"] === wants) return false;
  await chrome.storage.local.set({ tried: wants });
  chrome.runtime.reload();
  return true;
}
let on = false;
async function loop(): Promise<void> {
  if (on) return;
  on = true;
  try {
    const hello = await app.ask("hello", { version });
    if (await renewed(hello["wants"])) return;
    for (const j of Object.values(await live())) void carry(j);
    for (;;) {
      const r = await app.ask("next", { version });
      const more = (Array.isArray(r["jobs"]) ? r["jobs"] : []).map(readJob).filter((j) => j !== null);
      await chrome.action.setBadgeText({ text: jobs.size || more.length ? "…" : "" });
      for (const j of more) {
        await keep(j);
        void carry(j);
      }
      for (const m of Array.isArray(r["probes"]) ? r["probes"] : []) if (isMember(m)) void probe(m);
      if (await renewed(r["wants"])) return;
      await wait(500);
    }
  } catch {
    // the app is closed: asked again by the alarm
  } finally {
    on = false;
  }
}
void chrome.alarms.create("again", { periodInMinutes: 0.5 });
chrome.alarms.onAlarm.addListener(() => void loop());
chrome.runtime.onStartup.addListener(() => void loop());
chrome.runtime.onInstalled.addListener(() => void loop());
void loop();
