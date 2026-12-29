"""Lists everything in the window that can be pressed, written in or chosen: its words in both languages, where it is written,
and the line of Rust that answers it. Usage: elements.py > docs/ui-design/elements.md"""
import re, pathlib, sys, collections
sys.stdout.reconfigure(encoding="utf8")
root = pathlib.Path(__file__).resolve().parent.parent / "desktop"
S = r'"((?:[^"\\]|\\.)*)"'
def cut(s, i):
    """What is between the bracket at i and the one that closes it, split at its own commas."""
    out, now, deep, j = [], "", 0, i
    while j < len(s):
        c = s[j]
        if c == '"':
            m = re.compile(S, re.S).match(s, j); now += m.group(0); j = m.end(); continue
        if c == "'" and re.match(r"'(\\.|[^\\])'", s[j:j + 4]): n = len(re.match(r"'(\\.|[^\\])'", s[j:j + 4]).group(0)); now += s[j:j + n]; j += n; continue
        if c in "([{": deep += 1; now += c if deep > 1 else ""
        elif c in ")]}":
            deep -= 1
            if deep == 0: out.append(now); return [x.strip() for x in out if x.strip()]
            now += c
        elif c == "," and deep == 1: out.append(now); now = ""
        else: now += c
        j += 1
    return []
def words(x):
    l = re.findall(S, x)
    ar = [w for w in l if re.search("[؀-ۿ]", w)]
    if ar: i = l.index(ar[0]); return (l[i - 1] if i else "", ar[0])
    return ("", "")
actions = (root / "src/actions.rs").read_text(encoding="utf8")
answers = {}
for n, line in enumerate(actions.splitlines(), 1):
    m = re.match(r'\s+((?:"[\w-]+"\s*\|?\s*)+)(?: if .*)?=>', line)
    if m:
        for k in re.findall(S, m.group(1)): answers.setdefault(k, n)
rows = []
kinds = {"act": "زر", "go": "انتقال", "switch": "مفتاح", "choice": "اختيار", "field": "حقل سطر", "area": "حقل نص", "fold": "قسم يُفتح", "fold_with": "قسم يُفتح"}
for f in sorted((root / "src").rglob("*.rs")):
    s = f.read_text(encoding="utf8").split("#[cfg(test)]")[0]
    for m in re.finditer(r"(?<![\w.])(act|go)\(|\bs\.(switch|choice|field|area|fold|fold_with)\(", s):
        k = m.group(1) or m.group(2); a = cut(s, m.end() - 1)
        if len(a) < 2 or a[0] == "&self": continue
        name, idea = (a[0], a[1]) if k in ("act", "go") else (a[1], a[0])
        if "impl Into" in name or name.startswith("name:"): continue
        en, ar = words(name)
        what = re.findall(S, idea); first = what[0] if what else ""
        if k == "go": first, where = "go", "/".join(what) or idea
        else: where = " ".join(what) or idea
        if k in ("field", "area"): hand = "typed"
        elif k.startswith("fold"): hand = f"actions.rs:{answers['fold']}"
        else: hand = f"actions.rs:{answers[first]}" if first in answers else "حسب الحالة"
        rows.append((f.relative_to(root).as_posix(), s.count("\n", 0, m.start()) + 1, kinds[k], en, ar or re.sub(r"\s+", " ", name)[:50], re.sub(r"\s+", " ", where)[:60], hand))
po = (root / "lang/ar/LC_MESSAGES/batriq-desktop.po").read_text(encoding="utf8")
tr = dict(re.findall(r'msgid ' + S + r'\s*msgstr ' + S, po))
for f in sorted((root / "ui").glob("*.slint")):
    for n, line in enumerate(f.read_text(encoding="utf8").splitlines(), 1):
        for en in re.findall(r'@tr\(' + S, line):
            m = re.search(r"\b(IconButton|Button|Item|Light|Press|Segments|Field|Compose|MenuItem)\b", line)
            if not m: continue
            hand = re.search(r"(Nav\.[\w-]+(?:\([^)]*\))?|Hand\.\w+\([^)]*\)|root\.[\w-]+\([^)]*\))\s*;", line)
            rows.append((f"ui/{f.name}", n, {"Light": "زر النافذة", "Item": "انتقال", "Segments": "تبويب", "Field": "حقل سطر", "Compose": "صندوق الكتابة"}.get(m.group(1), "زر"), en, tr.get(en, ""), hand.group(1) if hand else "", "frame/main.rs"))
seen, by = collections.Counter(), collections.defaultdict(list)
for r in rows: by[r[0]].append(r)
print("# كل عنصر في الواجهة\n\nيولّده `python scripts/elements.py` من الشيفرة نفسها. المعرّف ثابت: اسم الملف ثم الأمر ثم رقم التكرار.\n")
print(f"العدد: {len(rows)} عنصراً. «حسب الحالة» تعني أن الأمر يُبنى وقت العرض من عنصرين أو أكثر.\n")
e = lambda x: x.replace("|", "\\|").replace("\n", " ")
for f, l in by.items():
    print(f"## {f}\n\n| المعرّف | النوع | العربي | الإنجليزي | الأمر | المكان | من يرد عليه |\n|---|---|---|---|---|---|---|")
    for _, n, k, en, ar, where, hand in l:
        i = pathlib.Path(f).stem + "." + (re.sub(r"[^\w-]+", "-", (where.split(" ")[0] or en).lower()).strip("-") or "x"); seen[i] += 1
        print(f"| `{i}{'' if seen[i] == 1 else '-' + str(seen[i])}` | {k} | {e(ar)} | {e(en)} | `{e(where)}` | {f}:{n} | {hand} |")
    print()
lost = sorted({r[5].split(" ")[0] for r in rows if r[6] == "حسب الحالة"})
print("## أوامر لا يظهر مُستقبِلها من النص مباشرة\n\n" + "، ".join(f"`{x}`" for x in lost))
