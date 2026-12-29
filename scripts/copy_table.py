"""Writes docs/ui-design/04-copy.md: every wording that changed against an earlier copy of the project.
Usage: copy_table.py <folder of the earlier copy>. Reasons are kept in docs/ui-design/copy-reasons.json, by the new English words."""
import difflib, json, re, sys
from pathlib import Path
old, new = Path(sys.argv[1]), Path(".")
Q = r'"((?:[^"\\]|\\.)*)"'
PAIR = re.compile(r'(?:\bt\(\s*|say!\(\s*[\w.]+,\s*)' + Q + r",\s*" + Q, re.S)
def rust(root, f):
    p = root / f
    return [(m[1], m[2]) for m in PAIR.finditer(p.read_text("utf8"))] if p.exists() else []
def po(root):
    s = (root / "desktop/lang/ar/LC_MESSAGES/batriq-desktop.po").read_text("utf8")
    return re.findall(r"^msgid " + Q + r"\nmsgstr " + Q, s, re.M)[1:]
files = sorted({str(p.relative_to(r)).replace("\\", "/") for r in (old, new) for p in (r / "desktop/src").rglob("*.rs")})
why = {}
r = Path("docs/ui-design/copy-reasons.json")
if r.exists(): why = json.loads(r.read_text("utf8"))
clean = lambda s: s.replace("|", "\\|").replace("\\n", " / ").replace('\\"', '"')
out, n = [], 0
for name, a, b in [("desktop/lang/ar/LC_MESSAGES/batriq-desktop.po", po(old), po(new))] + [(f, rust(old, f), rust(new, f)) for f in files]:
    gone, came = [x for x in dict.fromkeys(a) if x not in b], [x for x in dict.fromkeys(b) if x not in a]
    if not gone and not came: continue
    rows = []
    for x in came:
        best = max(gone, key=lambda y: max(difflib.SequenceMatcher(None, x[i], y[i]).ratio() for i in (0, 1)), default=None)
        if best and max(difflib.SequenceMatcher(None, x[i], best[i]).ratio() for i in (0, 1)) < .55: best = None
        if best: gone.remove(best)
        rows.append((best, x))
    rows += [(y, None) for y in gone]
    out.append(f"\n## `{name}`\n\n| قبل | بعد | English before | English after | السبب |\n|---|---|---|---|---|")
    for y, x in rows:
        n += 1
        reason = why.get(x[0] if x else y[0], ("عربية مبسطة ودقيقة بدل اللهجة أو الإطالة، والمعنى كما هو" if x[0] == y[0] else "") if y and x else "نص جديد لعنصر جديد" if x else "انحذف مع العنصر اللي كان يعرضه")
        out.append("| " + " | ".join(clean(c) for c in (y[1] if y else "—", x[1] if x else "—", y[0] if y else "—", x[0] if x else "—", reason)) + " |")
Path("docs/ui-design/04-copy.md").write_text(f"# النصوص: قبل وبعد\n\nمولّد من الفرق بين نقطة الرجوع والنسخة الحالية بـ `scripts/copy_table.py`. عدد التغييرات: {n}.\n" + "\n".join(out) + "\n", "utf8")
print(n, "changes")
