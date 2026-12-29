(() => { const seen = (e) => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return r.width > 4 && r.height > 4 && s.visibility !== "hidden" && s.pointerEvents !== "none" && r.right > 0 && r.left < innerWidth && !e.closest("[inert]") && !e.disabled; };
  globalThis.els = [...document.querySelectorAll('button, [role=button], input[type=button], input[type=submit], summary, a[href^="#"]')].filter(seen);
  return els.map((e) => (e.innerText || e.value || e.ariaLabel || e.title || e.id || e.tagName).trim().slice(0, 60)); })()
