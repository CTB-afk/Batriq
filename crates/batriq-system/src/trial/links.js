(() => {
  // where this page leads, is anything in the middle of it, can something be put in a cart here, and which codes does it offer
  const some = "img,canvas,svg,video,input,iframe,object,picture,table,button,select,textarea";
  const main = document.querySelector("main,[role=main]");
  const around = (n) => !!n.parentElement?.closest("header,nav,footer,script,style,noscript,template");
  const words = (at) => { const w = document.createTreeWalker(at, NodeFilter.SHOW_TEXT); while (w.nextNode()) if (w.currentNode.data.trim() && !w.currentNode.parentElement?.closest("script,style,noscript,template") && (main || !around(w.currentNode))) return true; return false; };
  const at = main ?? document.body;
  const things = at ? [...at.querySelectorAll(some)].filter((e) => main || !around(e)) : [];
  const links = [...document.querySelectorAll("a[href],area[href]")].filter((a) => typeof a.href === "string" && !a.hasAttribute("download")).map((a) => a.href);
  const offers = /coupon|promo|voucher|discount|كوبون|قسيمة|خصم|الكود|كود /i, codes = [];
  for (const e of document.body?.querySelectorAll("*") ?? []) {
    const own = [...e.childNodes].filter((n) => n.nodeType === 3).map((n) => n.data).join(" ") + " " + (e.placeholder ?? "");
    const near = own + " " + (e.parentElement?.textContent ?? "").slice(0, 200);
    if (/script|style|noscript/i.test(e.tagName) || !offers.test(near)) continue;
    for (const m of own.matchAll(/(?<![A-Za-z0-9])[A-Z][A-Z0-9_-]{3,15}(?![A-Za-z0-9])/g)) codes.push(m[0]);
  }
  return { links: [...new Set(links)].slice(0, 300), empty: !!document.body && !words(at) && !things.length, codes: [...new Set(codes)].slice(0, 5) };
})()
