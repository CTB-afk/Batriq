"""The made-up shop of the approved network design, as a real project in the trial data: the same members, files, tries, checks and talk (about 690 things).
Usage: net-sample.py <folder under .test-data>. Only for a folder there; the owner's own data is never opened."""
import json, pathlib, random, sqlite3, sys, uuid
from datetime import datetime, timedelta, timezone
root = pathlib.Path(__file__).resolve().parent.parent / ".test-data"
at = (root / sys.argv[1] / "batriq.db").resolve()
assert root.resolve() in at.parents, "only inside .test-data"
R = random.Random(7)
T0 = datetime(2026, 12, 25, 9, 0, tzinfo=timezone.utc)  # always in the past: what is of the future is not shown while they work
iso = lambda s: (T0 + timedelta(seconds=s)).strftime("%Y-%m-%dT%H:%M:%S.") + f"{int(s * 1000) % 1000:03d}Z"
uid = lambda: str(uuid.UUID(int=R.getrandbits(128), version=4))
room, task, WHO = uid(), uid(), ["claude", "chatgpt", "gemini"]
END = 383
main = [  # file, who, second it was made, state, needs, covers, letters
    ("schema.sql", "claude", 60, "done", [], [1, 2], 12000), ("src/server.mjs", "claude", 130, "done", ["schema.sql"], [3], 18000),
    ("orders.mjs", "claude", 200, "done", ["schema.sql"], [4], 9000), ("api-contract.md", "chatgpt", 95, "done", ["schema.sql"], [5], 6000),
    ("checkout.mjs", "chatgpt", 150, "done", ["api-contract.md"], [6], 14000), ("auth.mjs", "chatgpt", 175, "done", ["schema.sql"], [7], 7000),
    ("index.html", "gemini", 165, "done", ["src/server.mjs"], [8], 11000), ("theme.css", "gemini", 188, "done", ["index.html"], [9], 5000),
    ("product-card.mjs", "gemini", 245, "needs_you", ["api-contract.md", "orders.mjs"], [10, 11, 12], 4000),
]
words = "اختبار الدفع", "عقد الطلبات", "المخزون", "السلة", "الأسعار", "صفحة المنتج", "الاستلام من الفرع", "الشحن", "الفاتورة"
goals, clock, made, talk = [], [], [], []
ids = {m[0]: uid() for m in main}
for f, who, t, st, needs, covers, size in main:
    goals.append({"id": ids[f], "member": who, "title": f"ملف {f}", "file": f, "covers": covers, "needs": [ids[n] for n in needs], "reads": needs, "why": "قطعة مستقلة", "by": who, "status": st, "draft": f"drafts/{ids[f][:8]}-v1", "checks": [], "problems": ["ينتظر عقد الطلبات"] if st != "done" else []})
    if st == "done": made.append({"file": f, "draft": f"drafts/{ids[f][:8]}-v1", "by": who, "title": f, "at": iso(t)})
pool = ["cart.css", "price.mjs", "menu.js", "stock.sql", "i18n.json", "form.mjs", "routes.mjs", "tax.mjs", "search.mjs", "print.css", "mail.mjs", "map.svg", "coupon.mjs", "report.md"]
parts = ["shop", "admin", "api", "ui", "lib", "test", "data", "docs", "branch"]
for i in range(118):
    who = WHO[i % 3]; t = R.uniform(24, END - 20)
    f = f"{parts[(i // 14) % 9]}/{pool[i % 14]}"
    made.append({"file": f, "draft": f"drafts/x{i}-v1", "by": who, "title": f, "at": iso(t)})
    # each belongs to a piece of the same member's work
    R.choice([g for g in goals if g["member"] == who]).setdefault("also", []).append(f)
size = {m[0]: m[6] for m in main}; by = {m[0]: m[1] for m in main}; born = {m[0]: m[2] for m in main}
free = {w: 14.0 for w in WHO}; n = 0
while min(free.values()) < END - 6:
    w = min(free, key=free.get); a = free[w]; ms = R.uniform(1.6, 5.2) if n % 9 else R.uniform(6, 14)
    own = [m for m in main if m[1] == w and m[2] >= a - 40] or [m for m in main if m[1] == w]
    check = n % 2 == 1; k = "check" if check else "work"
    g = R.choice([m for m in main if m[1] != w and m[2] < a] or own) if check else R.choice(own)
    if check and g[2] > a: k = "work"; g = own[0]
    gave = [{"file": f, "by": by[f], "v": "v1", "size": size[f], "whole": True} for f in ([g[0]] if check else g[4]) if born[f] < a]
    bad = n % 23 == 11
    clock.append({"k": k, "m": w, "at": iso(a + ms), "ms": int(ms * 1000), "ok": not bad, "g": ids[g[0]], "size": 5000 + sum(x["size"] for x in gave), "turn": uid(), "n": 1, "gave": gave, "why": "انقطع الرد" if bad else ""})
    free[w] = a + ms + R.uniform(0.1, 1.6); n += 1
for i in range(290):
    who = WHO[i % 3] if i % 24 else "user"; t = 6 + i * (END - 12) / 290
    talk.append({"id": uid(), "from": who, "text": f"{R.choice(['راجعت', 'أضفت', 'عدّلت', 'تأكدت من', 'باقي'])} {R.choice(words)}، {R.choice(['والأسعار بالريال', 'ونقلت الثابت لملف مستقل', 'والاختبار نجح', 'وأنتظر رأيكم', 'وسجلت السبب'])}.", "at": iso(t), "task": task})
reqs = [{"id": i + 1, "text": s, "from": "user", "ok": True if i < 7 else None, "note": ""} for i, s in enumerate(["قاعدة بيانات للمنتجات", "المخزون لكل فرع", "خادم يرد على الطلبات", "إنشاء طلب جديد", "عقد واضح للطلبات", "صفحة الدفع", "دخول العميل", "الصفحة الرئيسية", "شكل المتجر بالعربي", "بطاقة المنتج", "استلام من الفرع", "صورة لكل منتج"])]
skills = [{"id": f"made-{i}", "name": s, "area": "code", "from": "base", "v": 1, "why": "أقرب المهارات", "when": s, "steps": ["خطوة"]} for i, s in enumerate(["قواعد البيانات", "تجربة المستخدم", "التصميم العربي"])]
for g, s in ((0, "S1"), (4, "S2"), (6, "S3")): goals[g]["skills"] = [s]
T = {"id": task, "text": "متجر النخلة: منتجات وسلة ودفع واستلام من الفرع", "at": iso(0), "status": "attention", "why": "product-card.mjs ينتظر عقد الطلبات", "reqs": reqs, "skills": skills, "decisions": ["الاستلام من الفرع"], "planner": "claude", "planOk": True, "began": iso(2), "ended": iso(END), "clock": sorted(clock, key=lambda c: c["at"]), "holds": [], "turns": n, "cap": 300}
c = sqlite3.connect(at)
with c:
    old = [r[0] for r in c.execute("select id from room where title in ('متجر النخلة', 'مشروع فاضي')")]
    for o in old:
        for t in ("goal", "task", "message"): c.execute(f"delete from {t} where room=?", (o,))
        c.execute("delete from room where id=?", (o,))
    c.execute("update room set pos = pos + 1")
    ro = {"v": 2, "id": room, "title": "متجر النخلة", "team": WHO, "created": iso(0), "updated": iso(END), "made": made, "seen": 0}
    c.execute("insert into room (id, pos, data) values (?, 0, ?)", (room, json.dumps(ro, ensure_ascii=False)))
    empty = uid(); c.execute("insert into room (id, pos, data) values (?, 99, ?)", (empty, json.dumps({"v": 2, "id": empty, "title": "مشروع فاضي", "team": WHO, "created": iso(0), "updated": iso(0), "seen": 0}, ensure_ascii=False)))
    c.execute("insert into task (room, pos, data) values (?, 0, ?)", (room, json.dumps(T, ensure_ascii=False)))
    c.executemany("insert into goal (room, task, pos, data) values (?, 0, ?, ?)", [(room, i, json.dumps(g, ensure_ascii=False)) for i, g in enumerate(goals)])
    c.executemany("insert into message (room, pos, data) values (?, ?, ?)", [(room, i, json.dumps(m, ensure_ascii=False)) for i, m in enumerate(talk)])
print(len(made), "files,", n, "tries and checks,", len(talk), "messages")
