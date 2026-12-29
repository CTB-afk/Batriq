((path) => { const e = document.querySelector(path); if (!e) return null;
  const KEEP = ["display", "flex-direction", "flex-wrap", "align-items", "justify-content", "gap", "grid-template-columns", "color", "background-color", "background-image", "border", "border-radius", "box-shadow", "padding", "margin", "font-family", "font-size", "font-weight", "line-height", "text-align", "text-decoration", "object-fit", "aspect-ratio"];
  // only what differs from a plain thing of its kind
  const frame = document.createElement("div"); frame.style.cssText = "all:initial;position:fixed;left:-9999px"; document.body.append(frame);
  const plain = (t) => { const p = document.createElement(t); frame.append(p); const s = getComputedStyle(p), o = Object.fromEntries(KEEP.map((k) => [k, s.getPropertyValue(k)])); p.remove(); return o; };
  const copy = e.cloneNode(true), from = [e, ...e.querySelectorAll("*")], to = [copy, ...copy.querySelectorAll("*")];
  from.slice(0, 80).forEach((x, i) => { const s = getComputedStyle(x), p = plain(x.tagName); const css = KEEP.filter((k) => s.getPropertyValue(k) !== p[k]).map((k) => `${k}:${s.getPropertyValue(k).replace(/"/g, "'")}`).join(";"); to[i].removeAttribute("style"); for (const a of [...to[i].attributes]) if (/^on/i.test(a.name)) to[i].removeAttribute(a.name); if (css) to[i].setAttribute("style", css); });
  frame.remove(); copy.querySelectorAll("script,iframe,object,embed").forEach((x) => x.remove());
  return { html: copy.outerHTML.slice(0, 20000), name: (e.classList[0] || e.tagName).toLowerCase() }; })
