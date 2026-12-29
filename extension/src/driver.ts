// What is done inside the page of one website. Each function is sent there whole, so it uses nothing from outside itself.
// It never touches a sign-in, a "not a robot" check or a limit: it reports them, and the app tells the owner.
// The app's own browsers use the same functions: `build.mjs` writes them to `crates/batriq-runtime/src/page/site.js`.
export type Member = "claude" | "chatgpt" | "gemini";
export type Why = "check" | "login" | "limit" | "draft" | "closed" | "silent" | "nopicture" | "offline" | "page" | "reply";
export interface Site {
  home: string;
  /** The address of one conversation. */
  thread: RegExp;
}
export const SITES: Record<Member, Site> = {
  chatgpt: { home: "https://chatgpt.com/", thread: /^https:\/\/chatgpt\.com\/(g\/[\w-]+\/)?c\/[\w-]+$/ },
  gemini: { home: "https://gemini.google.com/app", thread: /^https:\/\/gemini\.google\.com\/(u\/\d+\/)?app\/[\w-]+$/ },
  claude: { home: "https://claude.ai/new", thread: /^https:\/\/claude\.ai\/chat\/[\w-]+$/ },
};
export interface Picture {
  name: string;
  type: string;
  /** In base64. */
  data: string;
}
export type Look = { ready: boolean; stop?: undefined } | { stop: true; why: Why };
export type Wrote = { sent: true; error?: undefined } | { sent?: undefined; error: "composer" | "draft" | "text" | "send" };
export interface Peek {
  done?: true;
  text?: string;
  /** The picture itself, or where it is when the page may not read it. */
  image?: string;
  address?: string;
  size?: number;
  stop?: true;
  why?: Why;
}
/** What was in the page before the message went. */
interface Before {
  old: Set<Element>;
  pics?: Set<string>;
  first?: string;
  pic?: string;
  same?: number;
  size?: number;
}
declare global {
  interface Window {
    __batriq?: Before;
  }
}

/** Is the page ready to be written in? */
export function look(site: Member): Look {
  const shown = (e: Element | null | undefined): e is Element => !!e && e.getClientRects().length > 0;
  const all = (q: string) => [...document.querySelectorAll<HTMLElement>(q)];
  const walls = all('iframe[src*="challenges.cloudflare.com"],iframe[src*="recaptcha/api2/bframe"]');
  if (walls.some((f) => shown(f) && f.clientHeight > 40) || /^just a moment/i.test(document.title)) return { stop: true, why: "check" };
  const asks = (b: HTMLElement) =>
    shown(b) && !b.closest("[data-turn-key],nav[aria-label]") && /^(log in|sign in|تسجيل الدخول)$/i.test((b.textContent ?? "").trim());
  if (/accounts\.google\.com|auth\.openai\.com/.test(location.host) || /\/(login|auth)\b/.test(location.pathname) || all("a,button").some(asks))
    return { stop: true, why: "login" };
  const ed = all(site === "claude" ? '[data-testid="chat-input"]' : '[contenteditable="true"]').find(shown);
  return { ready: !!ed && ed.getAttribute("contenteditable") === "true" };
}

/** How much is written in the box, or attached to it, and not sent? */
export function left(site: Member): number {
  const shown = (e: Element | null | undefined): e is Element => !!e && e.getClientRects().length > 0;
  const ed = [...document.querySelectorAll<HTMLElement>(site === "claude" ? '[data-testid="chat-input"]' : '[contenteditable="true"]')].find(shown);
  if (!ed) return 0;
  const box = ed.closest("form,fieldset") ?? ed.parentElement?.parentElement?.parentElement?.parentElement;
  const chips = [...(box?.querySelectorAll('button[aria-label^="Remove "],button[aria-label^="إزالة "]') ?? [])].filter(shown);
  ed.focus();
  return ed.innerText.trim().length + chips.length;
}

/** Any picture as PNG, in base64. */
export async function png(data: string): Promise<string> {
  const [head = "", b64 = ""] = data.split(",");
  const type = head.match(/image\/[\w+]+/)?.[0] ?? "image/png";
  const m = await createImageBitmap(new Blob([Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))], { type }));
  const c = new OffscreenCanvas(m.width, m.height);
  c.getContext("2d")?.drawImage(m, 0, 0);
  const b = new Uint8Array(await (await c.convertToBlob({ type: "image/png" })).arrayBuffer());
  let s = "";
  for (let i = 0; i < b.length; i += 32768) s += String.fromCharCode(...b.subarray(i, i + 32768));
  return btoa(s);
}

/** Writes the message (and its pictures) and sends it. A long one goes as a file: the websites turn it into one themselves, or cut it. */
export async function write(site: Member, text: string, images: Picture[]): Promise<Wrote> {
  const wait = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
  const shown = (e: Element | null | undefined): e is Element => !!e && e.getClientRects().length > 0;
  const all = (q: string) => [...document.querySelectorAll<HTMLElement>(q)];
  const ed = all(site === "claude" ? '[data-testid="chat-input"]' : '[contenteditable="true"]').find(shown);
  if (!ed) return { error: "composer" };
  const paste = (fill: (dt: DataTransfer) => void) => {
    const dt = new DataTransfer();
    fill(dt);
    ed.focus();
    ed.dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true }));
  };
  const flat = (s: string) => s.replace(/\s+/g, "");
  const box = () => ed.closest<HTMLElement>("form,fieldset") ?? ed.parentElement?.parentElement?.parentElement?.parentElement ?? document.body;
  const attached = site === "claude" && all('button[aria-label^="Remove "]').some((b) => shown(b) && box().contains(b));
  if (flat(ed.innerText) || attached) return { error: "draft" }; // he was writing something himself: it is not touched
  for (const i of images) {
    const b = Uint8Array.from(atob(i.data), (c) => c.charCodeAt(0));
    paste((dt) => dt.items.add(new File([b], i.name, { type: i.type })));
    await wait(1500);
  }
  const whole = text;
  if (text.length > 4000) {
    paste((dt) => dt.items.add(new File([whole], "batriq.md", { type: "text/markdown" })));
    await wait(2500);
    text = "اقرأ الملف المرفق batriq.md كاملاً، ففيه طلبي. رد عليه هنا مباشرة بالشكل المكتوب فيه، دون أي كلام قبله أو بعده.";
  }
  const before = box().innerText.length;
  paste((dt) => dt.setData("text/plain", text));
  for (let i = 0; ; i++) {
    await wait(250);
    if (flat(ed.innerText).length >= flat(text).length * 0.97 || (site === "claude" && box().innerText.length > before)) break;
    if (i === 19) return { error: "text" };
  }
  const button = () => {
    const l =
      site === "claude"
        ? all('[data-testid="chat-input-send"]')
        : site === "gemini"
          ? all('[data-testid="send-button"],[data-test-id="send-button"]')
          : [...box().querySelectorAll<HTMLElement>('button[type="submit"]')];
    return l.find((b) => shown(b) && !(b as HTMLButtonElement).disabled && b.getAttribute("aria-disabled") !== "true");
  };
  window.__batriq = { old: new Set(all("button")), pics: new Set([...document.images].map((i) => i.src)), first: text.slice(0, 30) };
  const busy = () => /^(processing|uploading|جار)/im.test(box().innerText) || [...box().querySelectorAll('[role="progressbar"]')].some(shown);
  const heavy = whole !== text || images.length > 0;
  for (let i = 0; ; i++) {
    const b = heavy && busy() ? null : button();
    if (b) {
      b.click();
      break;
    }
    if (i === 119) return { error: "send" };
    await wait(500); // pictures take a while to go up
  }
  for (let i = 0; i < 40; i++) {
    await wait(250);
    if (!flat(ed.isConnected ? ed.innerText : "")) return { sent: true };
  }
  return { error: "send" };
}

/** How far is the reply? The site's own copy button gives the text; his clipboard is not touched. */
export async function peek(site: Member, draw: boolean): Promise<Peek> {
  const wait = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
  const shown = (e: Element | null | undefined): e is Element => !!e && e.getClientRects().length > 0;
  const all = (q: string) => [...document.querySelectorAll<HTMLElement>(q)];
  const mine = (window.__batriq ??= { old: new Set() });
  if (all('iframe[src*="challenges.cloudflare.com"]').some((f) => shown(f) && f.clientHeight > 40)) return { stop: true, why: "check" };
  const alarm = all('[role="alert"],[role="dialog"]')
    .filter(shown)
    .map((e) => e.innerText)
    .join("\n");
  if (/(reached|hit|exceeded)[^.\n]{0,40}limit|out of (free )?messages|too many requests|usage limit|وصلت إلى (الحد|حد)/i.test(alarm))
    return { stop: true, why: "limit" };
  const label = (b: Element) => (b.getAttribute("aria-label") ?? "").trim();
  const fresh = (b: Element) => shown(b) && !mine.old.has(b);
  const stops = (b: HTMLElement) =>
    (/^(stop|إيقاف)/i.test(label(b)) && !/voice|dictat|record/i.test(label(b))) || /stop/.test(b.dataset["testid"] ?? b.dataset["testId"] ?? "");
  const stopping = all("button").some((b) => shown(b) && stops(b));
  let b: HTMLElement | null = null;
  if (site === "chatgpt") {
    const turn = all("[data-turn-key]").at(-1);
    const l = [...(turn?.querySelectorAll<HTMLElement>('[data-markdown-copy="exclude"] button') ?? [])];
    b = l.filter(fresh).find((x) => /^(copy|copy response|نسخ|نسخ الرد)$/i.test(label(x))) ?? null;
    const complete = (e: Element) => [...e.attributes].some((a) => /turn-state$/.test(a.name) && a.value === "complete");
    if (b && turn && stopping && ![...turn.querySelectorAll("*")].some(complete)) b = null;
  } else if (site === "gemini") {
    b =
      all('[data-testid="response-copy-button"],[data-test-id="response-copy-button"]').filter(fresh).at(-1) ??
      all("button")
        .filter((x) => fresh(x) && /^(copy response|نسخ الرد)$/i.test(label(x)))
        .at(-1) ??
      null;
  } else {
    b =
      all('[data-testid="action-bar-copy"]').filter(fresh).at(-1) ??
      all("button")
        .filter((x) => fresh(x) && /^(copy|copy response|نسخ)$/i.test(label(x)) && !x.closest("pre"))
        .at(-1) ??
      null;
  }
  if (draw) {
    // what we attached stands before our words
    const w = document.createTreeWalker(document.querySelector("main") ?? document.body, NodeFilter.SHOW_TEXT);
    let ask: Node | null = null;
    while (w.nextNode()) if (mine.first && (w.currentNode as Text).data.includes(mine.first)) ask = w.currentNode;
    const his = (i: HTMLImageElement) =>
      shown(i) &&
      i.naturalWidth >= 400 &&
      !mine.pics?.has(i.src) &&
      (!ask || (ask.compareDocumentPosition(i) & 4) !== 0) &&
      !i.closest("nav,form,[contenteditable]") &&
      !/avatar|favicon/i.test(i.src + i.alt);
    const pic = [...document.images].filter(his).at(-1);
    if (pic && !stopping && pic.complete) {
      if (mine.pic !== pic.src) {
        mine.pic = pic.src;
        mine.same = 0;
      } else {
        mine.same = (mine.same ?? 0) + 1;
        if (mine.same >= 2) {
          try {
            const r = await fetch(pic.src, { credentials: "include" });
            if (r.ok) {
              const v = await r.blob();
              const image = await new Promise<string>((ok) => {
                const f = new FileReader();
                f.onload = () => ok(String(f.result));
                f.readAsDataURL(v);
              });
              return { image };
            }
          } catch {
            // another address: whoever asked reads it itself
          }
          return { address: pic.src };
        }
      }
      return { size: 1 };
    }
  }
  const size = (document.querySelector<HTMLElement>("main") ?? document.body).innerText.length;
  if (!b || stopping) return { size };
  if (mine.size !== size) {
    mine.size = size; // still growing
    return { size };
  }
  const got: { text: string | null } = { text: null };
  const c = navigator.clipboard;
  const exec = document.execCommand;
  try {
    Object.defineProperty(c, "writeText", {
      configurable: true,
      value: async (t: string) => {
        got.text = String(t);
      },
    });
    Object.defineProperty(c, "write", {
      configurable: true,
      value: async (l: ClipboardItem[]) => {
        for (const i of l) if (i.types.includes("text/plain")) got.text = await (await i.getType("text/plain")).text();
      },
    });
    // the older way: the page answers a «copy» event, or selects a text box
    document.execCommand = function (k: string, ...a: [boolean?, string?]) {
      if (k !== "copy") return exec.call(document, k, ...a);
      const e = document.activeElement ?? document.body;
      const dt = new DataTransfer();
      e.dispatchEvent(new ClipboardEvent("copy", { clipboardData: dt, bubbles: true, cancelable: true }));
      const typed = e instanceof HTMLTextAreaElement || e instanceof HTMLInputElement ? e.value.slice(e.selectionStart ?? 0, e.selectionEnd ?? 0) || e.value : null;
      got.text = dt.getData("text/plain") || (typed ?? String(getSelection()));
      return true;
    };
    b.click();
    for (let i = 0; i < 20 && !got.text; i++) await wait(100);
  } finally {
    // the page has its own again
    Reflect.deleteProperty(c, "writeText");
    Reflect.deleteProperty(c, "write");
    Reflect.deleteProperty(document, "execCommand");
  }
  const text = got.text;
  // some limits are not an alert: the website says so in an ordinary short reply
  const full =
    /not enough usage available|(reached|hit|exceeded) your [^.\n]{0,60}limit|(can't|cannot|unable to) (create|generate) (any )?(more )?images? (right now|until|today)|وصلت إلى (الحد|حد)/i;
  if (text && text.length < 600 && full.test(text)) return { stop: true, why: "limit" };
  return text?.trim() ? { done: true, text } : { size };
}
