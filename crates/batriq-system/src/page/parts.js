(() => { const WIDTH = document.documentElement.clientWidth, PHONE = "SIZE" !== "desktop", out = [], faults = [], colors = new Map(), fonts = new Map(), groups = new Map();
  const pen = new OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true }), known = new Map();
  const rgba = (c) => { if (!known.has(c)) { pen.clearRect(0, 0, 1, 1); pen.fillStyle = "#000"; pen.fillStyle = c; pen.fillRect(0, 0, 1, 1); const d = pen.getImageData(0, 0, 1, 1).data; known.set(c, [d[0], d[1], d[2], d[3] / 255]); } return known.get(c); };
  const hex = (c) => "#" + c.slice(0, 3).map((v) => Math.round(v).toString(16).padStart(2, "0")).join("");
  const over = (a, b) => [0, 1, 2].map((i) => a[i] * a[3] + b[i] * (1 - a[3])).concat(1);
  const lum = (c) => { const [r, g, b] = c.map((v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
  // null: something is drawn behind the words that is not one colour
  const behind = (e) => { const l = []; for (let x = e; x; x = x.parentElement) { const s = getComputedStyle(x); if (s.backgroundImage !== "none") return null; const c = rgba(s.backgroundColor); l.push(c); if (c[3] > 0.99) break; } return l.reverse().reduce((b, a) => over(a, b), [255, 255, 255, 1]); };
  const short = (t, n) => String(t || "").replace(/\s+/g, " ").trim().slice(0, n), count = (m, k) => k && m.set(k, (m.get(k) || 0) + 1);
  const tag = (e) => e.tagName.toLowerCase() + (e.id ? "#" + e.id : e.classList.length ? "." + [...e.classList].slice(0, 2).join(".") : "");
  const path = (e) => { const l = []; for (let x = e; x && x !== document.body && l.length < 9; x = x.parentElement) { if (x.id && document.querySelectorAll("#" + CSS.escape(x.id)).length === 1) { l.unshift("#" + CSS.escape(x.id)); return l.join(" > "); } const same = [...(x.parentElement?.children ?? [])].filter((y) => y.tagName === x.tagName); l.unshift(x.tagName.toLowerCase() + (same.length > 1 ? `:nth-of-type(${same.indexOf(x) + 1})` : "")); } return "body > " + l.join(" > "); };
  const own = (e) => [...e.childNodes].some((n) => n.nodeType === 3 && n.data.trim());
  const shape = (e) => e.tagName + "." + [...e.classList].sort().join(".") + "(" + [...e.children].map((c) => c.tagName).join() + ")";
  const fault = (kind, i, value) => faults.length < 60 && faults.push({ kind, at: i, value });
  for (const e of document.body.querySelectorAll("*")) { if (out.length >= 700) break; if (/^(script|style|br|option|path|g|defs|use|noscript|template)$/i.test(e.tagName) || e.ownerSVGElement) continue;
    const r = e.getBoundingClientRect(), s = getComputedStyle(e); if (r.width < 4 || r.height < 4 || s.visibility === "hidden" || s.opacity === "0") continue;
    const press = e.matches("a[href],button,[role=button],input:not([type=hidden]),select,textarea,summary,[onclick]"), said = own(e), i = out.length, name = short(e.innerText || e.alt || e.ariaLabel || e.placeholder || e.value, 60);
    const back = rgba(s.backgroundColor), ink = rgba(s.color); let ratio = null;
    if (back[3] > 0.5) count(colors, hex(back)); if (said) { count(colors, hex(ink)); count(fonts, s.fontFamily.split(",")[0].replace(/["']/g, "").trim()); }
    if (said) { const b = behind(e); if (b) { const [x, y] = [lum(over(ink, b)), lum(b)].sort((p, q) => q - p); ratio = Math.round(((x + 0.05) / (y + 0.05)) * 10) / 10; } }
    const size = parseFloat(s.fontSize), big = size >= 24 || (size >= 18.66 && +s.fontWeight >= 700);
    out.push({ x: Math.round(r.left + scrollX), y: Math.round(r.top + scrollY), w: Math.round(r.width), h: Math.round(r.height), tag: tag(e).slice(0, 80), text: name, path: path(e), press, said, image: /^(img|svg|picture|video|canvas)$/i.test(e.tagName), ink: said ? hex(ink) : "", back: back[3] > 0.5 ? hex(back) : "", size, ratio, fixed: s.position === "fixed" || s.position === "sticky" });
    if (said && ratio !== null && ratio < (big ? 3 : 4.5) - 0.01 && !e.closest("[disabled],[aria-disabled=true]")) fault("faint", i, ratio);
    if (said && size < 12) fault("tiny", i, Math.round(size * 10) / 10);
    // a link among the words of a sentence is as tall as its line, and that is as it should be
    if (press && PHONE && (r.width < 40 || r.height < 40) && !(e.tagName === "A" && s.display === "inline" && own(e.parentElement)) && !/^(checkbox|radio|range)$/.test(e.type)) fault("small", i, `${Math.round(r.width)}×${Math.round(r.height)}`);
    if (e.tagName === "IMG" && !e.hasAttribute("alt")) fault("silent", i, short(e.getAttribute("src"), 80));
    if (e.tagName === "IMG" && e.complete && !e.naturalWidth && (!/^https?:/i.test(e.src) || e.src.startsWith(location.origin + "/"))) fault("broken", i, short(e.getAttribute("src"), 80));
    if (press && !name && !e.labels?.length && !e.title && !e.querySelector("[alt]:not([alt='']),title,[aria-label]")) fault("nameless", i, "");
    if (r.right > WIDTH + 2 && s.position !== "fixed" && e.scrollWidth <= e.clientWidth + 2 && document.documentElement.scrollWidth > WIDTH + 2) fault("wide", i, Math.round(r.right - WIDTH));
    if (e.classList.length && !e.closest("svg")) { const k = shape(e); if (!groups.has(k)) groups.set(k, []); groups.get(k).push(i); } }
  const same = [...groups.values()].filter((l) => l.length > 1 && l.length < 200 && out[l[0]].w >= 40 && out[l[0]].h >= 24).sort((a, b) => out[b[0]].w * out[b[0]].h - out[a[0]].w * out[a[0]].h).slice(0, 12);
  const top = (m, n) => [...m].sort((a, b) => b[1] - a[1]).slice(0, n), all = document.documentElement;
  return { items: out, faults, colors: top(colors, 24), fonts: top(fonts, 8), same, title: short(document.title, 100), rtl: getComputedStyle(all).direction === "rtl", tall: Math.max(all.scrollHeight, 1), wide: Math.max(0, all.scrollWidth - WIDTH), blank: !document.body.innerText.trim() && !document.querySelector("img,canvas,svg,video,input"), crash: short(document.querySelector("vite-error-overlay")?.shadowRoot?.querySelector(".message")?.innerText, 300) }; })()
