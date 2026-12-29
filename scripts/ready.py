"""The register of the desktop roadmap. Its source is docs/desktop/readiness.json; READINESS.md is written from it and never by hand.
ready.py                                   writes the page and says how many stand where
ready.py set P01.03 state=... actual=...   changes rows (ids with commas between), then writes the page
ready.py open [stage]                      what is not proven yet"""
import json, pathlib, sys, collections
sys.stdout.reconfigure(encoding="utf8")
root = pathlib.Path(__file__).resolve().parent.parent / "docs/desktop"; f = root / "readiness.json"
STATES = ["غير مفحوص", "جزئي", "منفذ بلا تحقق", "مثبت بمحاكاة", "مثبت بتجربة فعلية", "متوقف بسبب محدد"]
COLS = [("id", "المعرّف"), ("text", "البند"), ("first", "الأولوية"), ("state", "الحالة"), ("code", "مسار الشيفرة"), ("steps", "إعادة الاختبار"), ("expect", "المتوقع"), ("actual", "الفعلي"), ("evidence", "الدليل ونوعه"), ("build", "البناء والبيئة"), ("left", "المتبقي")]
d = json.loads(f.read_text(encoding="utf8")); a = sys.argv[1:]
if a and a[0] == "set":
    for id in a[1].split(","):
        row = next((r for r in d["rows"] if r["id"] == id), None) or sys.exit(f"no row {id}")
        for x in a[2:]:
            k, v = x.split("=", 1)
            if k not in dict(COLS) or k == "id": sys.exit(f"no column {k}")
            if k == "state" and v not in STATES: sys.exit(f"no state {v}")
            # what is called proven says how, on which build
            row[k] = v
        if row["state"].startswith("مثبت") and not (row.get("evidence") and row.get("build")): sys.exit(f"{id}: proven needs evidence= and build=")
    f.write_text(json.dumps(d, ensure_ascii=False, indent=1), encoding="utf8", newline="\n")
if a and a[0] == "open":
    for r in d["rows"]:
        if not r["state"].startswith("مثبت") and (len(a) < 2 or r["stage"] == a[1]): print(r["id"], r["state"], "|", r["text"][:120])
    sys.exit()
many = collections.Counter(r["state"] for r in d["rows"]); cell = lambda s: str(s or "").replace("|", "/").replace("\n", " ")
out = ["# سجل جاهزية نسخة الكمبيوتر", "", "ينكتب من `docs/desktop/readiness.json` عن طريق `scripts/ready.py`. لا تعدله بيدك.", "", d["note"], "", "| الحالة | العدد |", "|---|---|"] + [f"| {s} | {many[s]} |" for s in STATES if many[s]]
for s, name in d["stages"].items():
    l = [r for r in d["rows"] if r["stage"] == s]
    if l: out += ["", f"## {s} · {name}", "", "| " + " | ".join(n for _, n in COLS) + " |", "|" + "---|" * len(COLS)] + ["| " + " | ".join(cell(r.get(k)) for k, _ in COLS) + " |" for r in l]
(root / "READINESS.md").write_text("\n".join(out) + "\n", encoding="utf8", newline="\n"); print(dict(many), len(d["rows"]))
