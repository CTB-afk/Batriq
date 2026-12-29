(async ([act, arg]) => {
  const flat = (s) => (s ?? "").normalize("NFKC").replace(/[\u064b-\u0652\u0640\u200e\u200f\u2066-\u2069]/g, "").replace(/[٠-٩]/g, (d) => "٠١٢٣٤٥٦٧٨٩".indexOf(d)).replace(/[أإآ]/g, "ا").replace(/\s+/g, " ").trim().toLowerCase();
  const seen = (e) => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return r.width > 2 && r.height > 2 && s.visibility !== "hidden" && s.display !== "none"; };
  const off = (e) => !!e.disabled || e.ariaDisabled === "true" || !!e.closest("[inert]");
  const all = (q, at = document) => [...at.querySelectorAll(q)];
  const by = (e) => (e.getAttribute("aria-labelledby") ?? "").split(/\s+/).filter(Boolean).map((i) => document.getElementById(i)?.textContent ?? "").join(" ");
  const name = (e) => flat([e.matches("input[type=button],input[type=submit]") ? e.value : e.innerText, e.ariaLabel, by(e), e.title, ...[...(e.labels ?? [])].map((l) => l.innerText), e.querySelector?.("img")?.alt].filter(Boolean).join(" "));
  const shown = (e) => (e.innerText || e.labels?.[0]?.innerText || e.value || e.ariaLabel || e.title || "").replace(/\s+/g, " ").trim().slice(0, 40);
  const path = (e) => { try { const u = new URL(e.href); return u.pathname + (/^#!?\//.test(u.hash) ? u.hash : ""); } catch { return ""; } };
  const point = async (e) => {
    e.scrollIntoView({ block: "center", behavior: "instant" });
    await new Promise((r) => setTimeout(r, 60));
    const r = e.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2, top = document.elementFromPoint(x, y);
    return { x, y, covered: !(top && (e.contains(top) || top.contains(e))), name: shown(e), href: typeof e.href === "string" ? e.href : "" };
  };
  const PRESS = "button, a[href], input[type=button], input[type=submit], [role=button], [onclick]";
  const press = (at) => all(PRESS, at).filter((e) => seen(e) && !off(e));
  const CART = /(^|[^a-z])(cart|basket|shopping bag)([^a-z]|$)|سلة|عربة/, CART_AT = /(^|[\/#_-])(cart|basket|bag)([\/._-]|$)/i;
  const NOT = /كوبون|قسيمة|coupon|promo|note|ملاحظ|عنوان|address|حذف|ازالة|افراغ|تفريغ|افرغ|remove|clear|delete/;
  const ADD = /(add|put).{0,14}(cart|basket|bag|order)|(اضف|اضافة|ضيف|ضف).{0,16}(سلة|عربة|طلب)/, ADD_AS = /add[-_]?(to[-_]?)?(cart|basket|bag)/i, JUST_ADD = /^\+? ?(add|اضف|اضافة) ?\+?$/;
  const carts = () => press().filter((e) => !ADD.test(name(e)) && !NOT.test(name(e)) && (CART_AT.test(path(e)) || CART.test(name(e))));
  const adds = (at) => press(at).filter((e) => { const n = name(e), as = `${e.id} ${e.getAttribute("class") ?? ""} ${Object.keys(e.dataset).join(" ")}`; return n.length < 80 && !NOT.test(n) && !(e.href && CART_AT.test(path(e))) && (ADD.test(n) || ADD_AS.test(as) || (JUST_ADD.test(n) && carts().length > 0)); });
  if (act === "adds") return { n: adds().length };
  if (act === "add") {
    // a choice that has to be made first stands in a box of its own
    const box = all("dialog[open], [role=dialog], [aria-modal=true]").filter(seen).pop();
    if (arg === "box" && !box) return null;
    for (const g of new Set(all("input[type=radio]", box ?? document).filter((e) => e.required).map((e) => e.name))) { const l = all("input[type=radio]", box ?? document).filter((e) => e.name === g && !off(e)); if (l.length && !l.some((e) => e.checked)) l[0].click(); }
    const e = adds(box ?? document)[0];
    return e ? await point(e) : null;
  }
  if (act === "cart") { const l = carts(), e = l.find((e) => CART_AT.test(path(e))) ?? l.sort((a, b) => name(a).length - name(b).length)[0]; return e ? await point(e) : null; }

  // ---- what stands on the page ----
  const text = (e) => { const w = document.createTreeWalker(e, NodeFilter.SHOW_TEXT), l = []; while (w.nextNode()) if (!w.currentNode.parentElement?.closest("script,style,noscript,template,option")) l.push(w.currentNode.data); return flat(l.join(" ")); };
  // neither a share of a hundred, nor what stands between brackets, nor the digits of a code
  const sums = (s) => [...s.replace(/\([^)]*\)/g, " ").replace(/\d+([.,٫]\d+)?\s*[%٪]/g, " ").replace(/٬/g, "").replace(/٫/g, ".").replace(/(\d),(?=\d{3}(?!\d))/g, "$1").replace(/(\d),(\d{1,2})(?!\d)/g, "$1.$2").replace(/(sar|sr|usd|aed|egp|kwd|bhd|qar|omr|jod|eur|gbp)(?=[\s\d.-]|$)/g, " ").matchAll(/(?<![a-z0-9_.]|[a-z0-9_]-)\d+(\.\d+)?(?![a-z0-9_])/g)].map((m) => +m[0]);
  const row = (e) => { for (let x = e, i = 0; x && i < 3; x = x.parentElement, i++) { const t = text(x); if (t.length > 90) return null; if (sums(t).length) return t; const s = x.nextElementSibling, n = s && seen(s) ? text(s) : ""; if (n && n.length < 40 && sums(n).length) return `${t} ${n}`; } return null; };
  const rows = (re, not) => {
    const l = [];
    for (const e of all("body *")) {
      if (/^(script|style|noscript|option|button|input|textarea)$/i.test(e.tagName)) continue;
      const own = flat([...e.childNodes].filter((n) => n.nodeType === 3).map((n) => n.data).join(" "));
      if (!re.test(own) || own.length > 70 || !seen(e)) continue;
      const t = row(e);
      if (t && !not?.test(t)) l.push({ text: t, sum: Math.max(...sums(t)) });
    }
    return l;
  };
  const KINDS = [["pickup", /استلام|pick ?-?up|collect|من الفرع/], ["delivery", /توصيل|deliver|shipping|شحن/]];
  const kind = (n) => { const l = KINDS.filter((k) => k[1].test(n)); return l.length === 1 ? l[0][0] : ""; };
  const isOn = (e) => e.type === "radio" ? e.checked : e.checked === true || e.selected === true || ["ariaChecked", "ariaPressed", "ariaSelected"].some((k) => e[k] === "true") || /^(active|checked|on)$/.test(e.dataset?.state ?? "") || /(^|[\s_-])(active|selected|checked|chosen|current|on)(\s|$)/.test(e.getAttribute("class") ?? "");
  // both ways of getting it, side by side: radios, buttons that stay pressed, or a list
  const ways = () => {
    for (const q of ["input[type=radio], [role=radio]", "option", "[role=tab], [role=option], button"]) {
      const l = all(q).filter((e) => !off(e) && (e.tagName === "OPTION" ? seen(e.parentElement) : seen(e) || [...(e.labels ?? [])].some(seen))).map((e) => { const n = e.tagName === "OPTION" ? flat(e.text) : name(e) || flat(e.value); return { e, kind: n.length < 70 ? kind(n) : "", on: isOn(e) }; }).filter((x) => x.kind);
      if (new Set(l.map((x) => x.kind)).size === 2) return l;
    }
    return [];
  };
  const calls = (e) => flat([e.name, e.id, e.placeholder, e.ariaLabel, by(e), e.autocomplete, ...[...(e.labels ?? [])].map((l) => l.innerText)].filter(Boolean).join(" "));
  const fields = () => all("input:not([type=hidden]):not([type=button]):not([type=submit]):not([type=radio]):not([type=checkbox]), textarea").filter((e) => seen(e) && !off(e));
  const COUPON = /coupon|promo|voucher|discount|كوبون|قسيمة|خصم/, WHO = /name|phone|mobile|mail|address|city|card|الاسم|اسمك|جوال|هاتف|بريد|عنوان|مدينة|بطاقة/;
  const coupon = () => fields().find((e) => COUPON.test(calls(e)));
  const about = () => fields().filter((e) => e !== coupon() && WHO.test(calls(e)));
  if (act === "read") {
    const totals = rows(/الاجمالي|المجموع|المستحق|(^|[^a-z])total|amount due/, /sub ?-?total|فرعي|جزئي|قبل|المنتجات/);
    const best = [/نهائي|كلي|مستحق|grand|order total|amount due/, /الاجمالي|total/, /./].map((r) => totals.filter((x) => r.test(x.text)).pop()).find(Boolean);
    const w = ways(), now = w.find((x) => x.on), body = flat(document.body?.innerText);
    return {
      total: best?.sum ?? null, discounts: rows(COUPON).map((x) => x.sum).filter((n) => n > 0),
      fees: rows(/توصيل|شحن|ضريبة|رسوم|deliver|shipping|(^|[^a-z])(tax|vat|fees?|service)([^a-z]|$)/).map((x) => [KINDS[1][1].test(x.text) ? "delivery" : "", x.sum]),
      kinds: [...new Set(w.map((x) => x.kind))], now: now?.kind ?? "", named: now ? shown(now.e) || now.e.text : "", coupon: !!coupon(), about: about().length,
      empty: /(سلتك|السلة|سلة التسوق|عربة التسوق|العربة) (فارغة|فاضية|خالية)|(cart|basket|bag) is (currently )?empty/.test(body), login: all("input[type=password]").some(seen),
    };
  }
  if (act === "choose") {
    const l = ways(), was = l.find((x) => x.on)?.kind, to = l.find((x) => x.kind !== was);
    if (!to) return null;
    if (to.e.tagName === "OPTION") { const s = to.e.parentElement; Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(s, to.e.value); for (const k of ["input", "change"]) s.dispatchEvent(new Event(k, { bubbles: true })); return { done: true }; }
    return await point(seen(to.e) ? to.e : [...to.e.labels].find(seen));
  }
  if (act === "coupon") {
    const e = coupon();
    if (!e) { const o = all("summary, button, [role=button]").filter((e) => seen(e) && !off(e) && COUPON.test(name(e)) && name(e).length < 50)[0]; return o ? { opens: true, ...(await point(o)) } : null; }
    e.scrollIntoView({ block: "center", behavior: "instant" }); e.focus(); e.select?.();
    return { type: true };
  }
  if (act === "apply") {
    const e = coupon();
    for (let x = e?.parentElement, i = 0; x && i < 4; x = x.parentElement, i++) {
      const l = press(x).filter((b) => !b.href), b = l.find((b) => /apply|use|add|redeem|تطبيق|طبق|استخد|تفعيل|فعل|تحقق|اضف|اضافة/.test(name(b))) ?? (l.length === 1 && i < 2 ? l[0] : null);
      if (b) return await point(b);
      if (x.tagName === "FORM") break;
    }
    return null;
  }
  if (act === "next") {
    const GO = /check ?-?out|proceed|الدفع|ادفع|اتمام|اتمم|اكمال|اكمل|متابعة|تاكيد الطلب|انهاء الطلب/, GO_AT = /check-?out|payment|(^|[\/#])pay([\/.]|$)/i;
    const l = press().filter((e) => !NOT.test(name(e)) && !/التسوق|shopping/.test(name(e)) && (GO_AT.test(path(e)) || GO.test(name(e))));
    const e = l.find((e) => GO_AT.test(path(e))) ?? l[0];
    if (!e) return null;
    // the order itself is sent from here: that is not a way to another page
    if (!e.href && e.form && about().filter((f) => f.form === e.form).length > 1) return { own: true };
    return await point(e);
  }
})(ARGS)
