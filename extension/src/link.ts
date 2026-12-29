// The way to the app on this computer: a small program of the app that the browser starts, and nothing on the network.
// Every message has a number and this protocol's version. A long one comes from the app in parts, because a browser takes no more than 1 MB at once.
export const PROTOCOL = 1;
export const HOST = "com.batriq.app";
const LIMIT = 45_000;

/** The app is closed, or was never there. */
export class Gone extends Error {}
/** The app refused, and says why. */
export class Refused extends Error {}

export interface Port {
  postMessage(m: unknown): void;
  disconnect(): void;
  onMessage: { addListener(f: (m: unknown) => void): void };
  onDisconnect: { addListener(f: () => void): void };
}
interface Waiting {
  ok(v: Record<string, unknown>): void;
  no(e: Error): void;
  timer: ReturnType<typeof setTimeout>;
  parts: string[];
}
const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);

export class Link {
  private port: Port | null = null;
  private next = 1;
  private readonly waiting = new Map<number, Waiting>();
  constructor(
    private readonly connect: () => Port,
    private readonly limit = LIMIT,
  ) {}
  get open(): boolean {
    return this.port !== null;
  }
  ask(kind: string, data: Record<string, unknown> = {}): Promise<Record<string, unknown>> {
    return new Promise((ok, no) => {
      const id = this.next++;
      try {
        this.port ??= this.start();
        const timer = setTimeout(() => this.end(id)?.no(new Gone("no answer")), this.limit);
        this.waiting.set(id, { ok, no, timer, parts: [] });
        this.port.postMessage({ ...data, v: PROTOCOL, id, kind });
      } catch (e) {
        this.end(id);
        no(new Gone(String(e)));
      }
    });
  }
  private start(): Port {
    const p = this.connect();
    p.onMessage.addListener((m) => this.hear(m));
    p.onDisconnect.addListener(() => {
      if (this.port === p) this.port = null;
      for (const id of [...this.waiting.keys()]) this.end(id)?.no(new Gone("closed"));
    });
    return p;
  }
  private end(id: number): Waiting | undefined {
    const w = this.waiting.get(id);
    if (w) clearTimeout(w.timer);
    this.waiting.delete(id);
    return w;
  }
  private hear(m: unknown): void {
    if (!isRecord(m) || m["v"] !== PROTOCOL || typeof m["id"] !== "number") return;
    const id = m["id"];
    const w = this.waiting.get(id);
    if (!w) return; // answered already, or nobody asked
    if (typeof m["part"] === "string") {
      if (m["at"] !== w.parts.length) return this.end(id)?.no(new Gone("a part is missing"));
      w.parts.push(m["part"]);
      if (m["of"] !== w.parts.length) return;
      let whole: unknown;
      try {
        whole = JSON.parse(w.parts.join(""));
      } catch {
        return this.end(id)?.no(new Gone("not readable"));
      }
      if (!isRecord(whole)) return this.end(id)?.no(new Gone("not readable"));
      m = whole;
    }
    this.end(id);
    const said = m as Record<string, unknown>;
    if (typeof said["error"] === "string") w.no(new Refused(said["error"]));
    else w.ok(said);
  }
}
