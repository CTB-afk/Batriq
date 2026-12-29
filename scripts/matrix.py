"""The record of the 191 features. Its source is docs/roadmap/features.json; FEATURE_MATRIX.md is written from it and never by hand.
matrix.py                      writes the page and says how many stand where
matrix.py set 02.01 state=موجود ومثبت test=... evidence=...     changes one row, then writes the page
matrix.py open [stage]         what is not proven yet"""
import json, pathlib, sys, collections
sys.stdout.reconfigure(encoding="utf8")
root = pathlib.Path(__file__).resolve().parent.parent / "docs/roadmap"
STATES = ["موجود ومثبت", "موجود غير متحقق", "جزئي", "مفقود", "معطّل", "متوقف على متطلب خارجي", "غير مفحوص"]
COLS = [("id", "المعرّف"), ("text", "المتطلب"), ("state", "الحالة"), ("code", "دليل الشيفرة"), ("ui", "الوصول من الواجهة"), ("gap", "الفجوة"), ("accept", "معيار القبول"), ("test", "الاختبار ونتيجته"), ("needs", "التبعية أو المانع"),
        ("design", "التصميم"), ("ref", "مرجعه"), ("wired", "الربط"), ("evidence", "الدليل")]
f = root / "features.json"
d = json.loads(f.read_text(encoding="utf8"))
a = sys.argv[1:]
if a and a[0] == "set":
    for id in a[1].split(","):
        row = next(r for r in d["rows"] if r["id"] == id)
        for x in a[2:]:
            k, v = x.split("=", 1)
            if k not in dict(COLS): sys.exit(f"no column {k}")
            if k == "state" and v not in STATES: sys.exit(f"no state {v}")
            row[k] = v
    f.write_text(json.dumps(d, ensure_ascii=False, indent=1), encoding="utf8")
rows = d["rows"]
assert len({r["id"] for r in rows if "." in r["id"]}) == len(rows)
if a and a[0] == "open":
    for r in rows:
        if r["state"] != STATES[0] and (len(a) < 2 or r["id"].startswith(a[1])): print(r["id"], r["state"], "|", r["text"], "|", r.get("gap", ""))
    sys.exit()
n = collections.Counter(r["state"] for r in rows if not r["id"].startswith("أ"))
cell = lambda s: str(s or "–").replace("|", "\\|").replace("\n", " ")
out = [d["head"], "", "## العدد الآن", "| الحالة | البنود |", "|---|---|"] + [f"| {s} | {n[s]} |" for s in STATES] + [f"| المجموع | {sum(n.values())} |", ""]
out += ["| المرحلة | " + " | ".join(STATES) + " |", "|---|" + "---|" * len(STATES)]
for k, t in d["stages"].items():
    c = collections.Counter(r["state"] for r in rows if r["id"].startswith(k + "."))
    out.append(f"| {k} {t['title']} | " + " | ".join(str(c[s] or "") for s in STATES) + " |")
for k, t in d["stages"].items():
    out += ["", f"## {k} {t['title']}", f"قبول المرحلة: {t['accept']}", "", "| " + " | ".join(c[1] for c in COLS) + " |", "|" + "---|" * len(COLS)]
    out += ["| " + " | ".join(cell(r.get(c[0])) for c in COLS) + " |" for r in rows if r["id"].startswith(k + ".")]
(root / "FEATURE_MATRIX.md").write_text("\n".join(out) + "\n", encoding="utf8")
print(", ".join(f"{s} {n[s]}" for s in STATES if n[s]), "| all", sum(n.values()))
