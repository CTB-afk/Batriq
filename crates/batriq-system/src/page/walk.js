(async ([act, on, value]) => {
  const flat = (s) => (s ?? "").normalize("NFKC").replace(/[\u064b-\u0652\u0640\u200e\u200f\u2066-\u2069]/g, "").replace(/[٠-٩]/g, (d) => "٠١٢٣٤٥٦٧٨٩".indexOf(d)).replace(/\s+/g, " ").trim().toLowerCase();
  const name = (s) => flat(s).replace(/[\s:*：]+$/, "");
  const seen = (e) => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return r.width > 1 && r.height > 1 && s.visibility !== "hidden" && s.display !== "none"; };
  const all = (q) => [...document.querySelectorAll(q)];
  const by = (e) => (e.getAttribute("aria-labelledby") ?? "").split(/\s+/).filter(Boolean).map((i) => document.getElementById(i)?.textContent ?? "").join(" ");
  const names = (e) => [e.ariaLabel, by(e), ...[...(e.labels ?? [])].map((l) => [...l.childNodes].filter((n) => n !== e && !n.contains?.(e)).map((n) => n.textContent).join(" ")), e.placeholder, e.title, e.name, e.id].map(name).filter(Boolean);
  const best = (l, want, of) => { const w = name(want); for (const f of [(x) => x === w, (x) => x.startsWith(w), (x) => x.includes(w)]) { const e = l.find((e) => of(e).some(f)); if (e) return e; } };
  const fields = () => all("input:not([type=hidden]):not([type=button]):not([type=submit]), textarea, select, [contenteditable=true], [contenteditable='']").filter((e) => !e.disabled);
  const told = (e) => { for (const k of ["input", "change"]) e.dispatchEvent(new Event(k, { bubbles: true })); };
  const set = (e, v) => { const p = e instanceof HTMLTextAreaElement ? HTMLTextAreaElement : e instanceof HTMLSelectElement ? HTMLSelectElement : HTMLInputElement; Object.getOwnPropertyDescriptor(p.prototype, "value").set.call(e, v); told(e); };
  const point = async (e) => { e.scrollIntoView({ block: "center", behavior: "instant" }); await new Promise((r) => setTimeout(r, 60)); const r = e.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2, top = document.elementFromPoint(x, y); return { x, y, covered: !(top && (e.contains(top) || top.contains(e))), off: !!e.disabled || e.ariaDisabled === "true" }; };
  if (act === "text") { const vals = all("input:not([type=password]), textarea").filter(seen).map((e) => e.value); return { text: flat(document.body?.innerText + " " + vals.join(" ")) }; }
  if (act === "holds") return { yes: flat(document.body?.innerText + " " + all("input:not([type=password]), textarea").filter(seen).map((e) => e.value).join(" ")).includes(flat(value || on)) };
  if (act === "fill") {
    const e = best(fields().filter(seen), on, names) ?? best(fields(), on, names);
    if (!e) return { none: fields().filter(seen).map((e) => names(e)[0] ?? "").filter(Boolean).slice(0, 8) };
    e.scrollIntoView({ block: "center", behavior: "instant" });
    if (e.matches("select")) return { pick: true };
    if (/^(date|time|month|week|datetime-local|color|range|number)$/.test(e.type)) { set(e, value); return { done: true, now: e.value }; }
    if (/^(checkbox|radio)$/.test(e.type)) return await point(e);
    e.focus(); e.isContentEditable ? getSelection().selectAllChildren(e) : e.select?.();
    return { type: true };
  }
  if (act === "blur") { const e = document.activeElement; if (e && e !== document.body) { e.dispatchEvent(new Event("change", { bubbles: true })); } return {}; }
  if (act === "pick") {
    const s = best(all("select"), on, names) ?? (on ? undefined : all("select")[0]);
    const o = s && best([...s.options], value, (o) => [name(o.text), name(o.value)]);
    if (o) { if (o.disabled) return { shut: true }; set(s, o.value); return { done: true, now: o.text }; }
    if (s) return { none: [...s.options].map((o) => o.text.trim()).slice(0, 8) };
    const box = on && best(all("fieldset, [role=radiogroup], [role=listbox], section, div"), on, (e) => [name(e.ariaLabel), name(by(e)), name(e.querySelector("legend, h1, h2, h3, h4, label")?.textContent)].filter(Boolean));
    const l = [...(box || document).querySelectorAll("input[type=radio], input[type=checkbox], button, [role=radio], [role=option], [role=tab], label, a")].filter(seen);
    const e = best(l, value, (e) => [name(e.innerText), ...names(e), name(e.value)].filter(Boolean));
    return e ? await point(e) : { none: l.map((e) => (e.innerText || e.value || "").trim()).filter(Boolean).slice(0, 8) };
  }
  if (act === "press") {
    const q = "button, a[href], input[type=button], input[type=submit], input[type=reset], summary, [role=button], [role=tab], [role=menuitem], [role=option], [role=link], [role=switch], [role=checkbox], [role=radio], [onclick], input[type=checkbox], input[type=radio], label";
    const of = (e) => [name(e.innerText), name(e.ariaLabel), name(by(e)), name(e.value), name(e.title), name(e.querySelector?.("img")?.alt), ...(e.matches("input") ? names(e) : [])].filter(Boolean);
    const l = all(q).filter(seen);
    const e = best(l, on, of) ?? best(all("body *").filter((e) => !e.children.length && seen(e) && getComputedStyle(e).cursor === "pointer"), on, of);
    return e ? await point(e) : { none: l.map((e) => of(e)[0]).filter(Boolean).slice(0, 8) };
  }
})(ARGS)
