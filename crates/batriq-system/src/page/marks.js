(() => { const out = [], tag = (e) => e.tagName.toLowerCase() + (e.id ? "#" + e.id : e.classList.length ? "." + [...e.classList].slice(0, 2).join(".") : "");
  for (const e of document.body.querySelectorAll("*")) { if (out.length >= 500) break; if (/^(script|style|br|option|path|g|defs|use)$/i.test(e.tagName) || (e.ownerSVGElement)) continue;
    const r = e.getBoundingClientRect(), s = getComputedStyle(e); if (r.width < 8 || r.height < 8 || s.visibility === "hidden" || s.opacity === "0") continue;
    out.push([Math.round(r.left + scrollX), Math.round(r.top + scrollY), Math.round(r.width), Math.round(r.height), tag(e).slice(0, 80), String(e.innerText || e.alt || e.ariaLabel || e.placeholder || e.value || "").replace(/\s+/g, " ").trim().slice(0, 60)]); }
  return out; })()
