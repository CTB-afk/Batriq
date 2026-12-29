(async () => { const e = els[INDEX]; if (!e?.isConnected) return { gone: true }; e.scrollIntoView({ block: "center", behavior: "instant" }); await new Promise((r) => setTimeout(r, 60));
  const r = e.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2, top = document.elementFromPoint(x, y);
  // a link that jumps over the menu stands outside of the page until the keyboard comes to it
  if (e.matches('a[href^="#"]') && (y < 0 || x < 0 || x > innerWidth)) return { gone: true };
  globalThis.moved = 0; globalThis.watch?.disconnect(); globalThis.watch = new MutationObserver((l) => (moved += l.length)); watch.observe(document, { subtree: true, childList: true, attributes: true, characterData: true });
  if (!globalThis.ears) { globalThis.ears = true; for (const k of ["scroll", "hashchange", "invalid", "beforeprint", "input", "change", "batriq-copied"]) addEventListener(k, () => moved++, true); }
  globalThis.was = [location.href, JSON.stringify({ ...localStorage })].join();
  return { x, y, covered: !(top && (e.contains(top) || top.contains(e))) , here: e.matches('[aria-selected=true],[aria-current],[aria-pressed=true],.active,.selected') || (e.matches("a") && (e.getAttribute("href") === "#" || !!document.getElementById(decodeURIComponent((e.getAttribute("href") ?? "").replace(/^[^#]*#?/, ""))))) }; })()
