"""Writes docs/roadmap/GAPS.md: every requirement that is not proven yet, from FEATURE_MATRIX.md, and what opens it. python scripts/gaps.py"""
import re
rows = []
for x in open("docs/roadmap/FEATURE_MATRIX.md", encoding="utf8"):
    c = [y.strip() for y in x.strip().strip("|").split(" | ")]
    if re.match(r"\d\d\.\d\d$", c[0]): rows.append(c)
n = {}
for c in rows: n[c[2]] = n.get(c[2], 0) + 1
left = [c for c in rows if c[2] != "موجود ومثبت"]
need = lambda c: c[8] if len(c) > 8 and not re.fullmatch(r"[–\d., ،]*", c[8]) else "–"
out = "# جدول الفجوات\n\nمولّد من `FEATURE_MATRIX.md` بـ`python scripts/gaps.py`. العدد من سطور السجل، لا نسبة تقديرية.\n\n" + "، ".join(f"{k}: {v}" for k, v in n.items()) + f"، من {len(rows)}.\n\nكل ما هو «موجود ومثبت» جُرّب بأعضاء وخدمات مصنوعة وبيانات معزولة، لا بحسابات حقيقية.\n\n| البند | المطلوب | الحالة | وش ناقص | وش يفتحه |\n|---|---|---|---|---|\n"
out += "".join(f"| {c[0]} | {c[1]} | {c[2]} | {c[5]} | {need(c)} |\n" for c in left)
open("docs/roadmap/GAPS.md", "w", encoding="utf8", newline="\n").write(out); print(n, len(left))
