"""What the app can be asked to do, read out of its own code: each command, the buttons that give it, what answers it, and what of the engine that calls. Writes docs/desktop/INVENTORY.md.
A command with no answer, or an answer no button gives, is listed at the top. Read by shape, not by running: it finds what is there, and proves nothing works."""
import collections, pathlib, re, sys
sys.stdout.reconfigure(encoding="utf8")
root = pathlib.Path(__file__).resolve().parent.parent; src = root / "desktop/src"
text = {f.relative_to(root).as_posix(): f.read_text(encoding="utf8").split("#[cfg(test)]")[0] for f in sorted(src.rglob("*.rs"))}
slint = {f.relative_to(root).as_posix(): f.read_text(encoding="utf8") for f in sorted((root / "desktop/ui").glob("*.slint"))}
line = lambda s, i: s.count("\n", 0, i) + 1
says = r'(?:[lc]\.t|told!|say!)\(\s*(?:[lc]\w*(?:\.l)?,\s*)?"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)"'
# who answers
answers = collections.defaultdict(list)
for f, s in text.items():
    if "/pages/" in f or pathlib.Path(f).stem in ("math", "md", "known", "names", "prefs", "typing", "tongue", "rows", "privacy", "news", "export"): continue
    for m in re.finditer(r'\n( +)((?:"[a-z][a-z0-9-]*"(?:\s*\|\s*)?)+)(?: if [^\n]*?)?\s*=>', s):
        body = s[m.end():]; stop = re.search(r'\n {0,%d}(?:"|_ |\})' % len(m[1]), body); body = body[:stop.start() if stop else 1500]
        calls = re.findall(r'\b(?:e|r|engine|me|self)\.([a-z_]+)\(', body)
        for name in re.findall(r'"([a-z0-9-]+)"', m[2]): answers[name].append((f, line(s, m.start()) + 1, [c for c in dict.fromkeys(calls) if c not in ("act", "see", "engine", "ui", "lang", "room", "say", "clone", "arabic", "goto")][:5]))
# who asks
asks = collections.defaultdict(list)
for f, s in text.items():
    for m in re.finditer(r'\b(?:act|sure|sure_risk|risky|Line::new)\(\s*' + says, s):
        after = s[m.end():m.end() + 420]; c = re.search(r'(?:cmd\(&\[\s*)?"([a-z][a-z0-9-]*)"', re.sub(says, "", after))
        if c: asks[c[1]].append((f, line(s, m.start()), m[2]))
    for m in re.finditer(r'cmd\(&\[\s*"([a-z][a-z0-9-]*)"', s):
        if not any(a[0] == f and abs(a[1] - line(s, m.start())) < 12 for a in asks[m[1]]): asks[m[1]].append((f, line(s, m.start()), ""))
for f, s in slint.items():
    for m in re.finditer(r'(?:Hand|Data|Code)\.act\("([a-z][a-z0-9-]*)', s): asks[m[1]].append((f, line(s, m.start()), ""))
errors = collections.defaultdict(list)
for f in [*root.glob("crates/*/src/**/*.rs"), *src.rglob("*.rs")]:
    s = f.read_text(encoding="utf8").split("#[cfg(test)]")[0]
    for m in re.finditer(r'UserError::new\(\s*(?:format!\(\s*)?"((?:[^"\\]|\\.)*)"', s): errors[m[1]].append(f"{f.relative_to(root).as_posix()}:{line(s, m.start())}")
cell = lambda s: s.replace("|", "/")
o = ["# جرد بطريق: من الزر إلى المحرك", "", "ينكتب من الشيفرة عن طريق `scripts/inventory.py`. قراءة شكل، وليست تجربة: يدل على مكان كل شيء ولا يثبت أنه يعمل. الضغط الفعلي على الأزرار عمل `scripts/every.py` و`scripts/journeys.py`.", ""]
silent = sorted(k for k in asks if k not in answers); idle = sorted(k for k in answers if k not in asks)
o += [f"- أوامر لها زر ورد: {len([k for k in asks if k in answers])}", f"- أوامر لها زر وما لقينا ردها بهذه القراءة: {len(silent)} ({'، '.join(silent) or 'لا شيء'})", f"- ردود ما لقينا زرها بهذه القراءة: {len(idle)}", f"- رسائل خطأ ثابتة: {len(errors)}", "", "## الأوامر", "", "| الأمر | الأزرار | الرد | ما يناديه في المحرك |", "|---|---|---|---|"]
for k in sorted(set(asks) & set(answers)):
    b = [f"«{n}» {pathlib.Path(f).stem}:{i}" if n else f"{pathlib.Path(f).stem}:{i}" for f, i, n in asks[k]]
    a = answers[k]; o.append(f"| `{k}` | {cell('، '.join(b[:4]))}{f' و{len(b) - 4} غيرها' if len(b) > 4 else ''} | {'، '.join(f'{pathlib.Path(f).stem}:{i}' for f, i, _ in a[:3])} | {'، '.join(dict.fromkeys(c for x in a for c in x[2])) or '—'} |")
o += ["", "## الاختصارات", "", "| الاختصار | وش يسوي | الاسم |", "|---|---|---|"] + [f"| {m[2]} | {m[3]} | `{m[1]}` |" for m in re.finditer(r'way\("([\w-]+)", "([^"]+)", "\w+", "[^"]*", "([^"]*)"\)', text["desktop/src/keys.rs"])]
o += ["", "## ردود بلا زر ظاهر في هذه القراءة", "", "، ".join(f"`{k}` ({pathlib.Path(answers[k][0][0]).stem}:{answers[k][0][1]})" for k in idle), "", "## النوافذ", ""]
o += [f"- `{m[1]}` ({f}:{line(s, m.start())})" for f, s in slint.items() for m in re.finditer(r"export component (\w+) inherits Window", s)]
o += ["", "## رسائل الخطأ الثابتة", ""] + [f"- {k} ({v[0]})" for k, v in sorted(errors.items())]
(root / "docs/desktop/INVENTORY.md").write_text("\n".join(o) + "\n", encoding="utf8", newline="\n")
print(f"commands {len(set(asks) | set(answers))}, with both {len(set(asks) & set(answers))}, errors {len(errors)}"); print("no answer found:", " ".join(silent)); print("no button found:", " ".join(idle))
