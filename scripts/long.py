"""A made-up project with a very long chat, to see and measure how the window bears it. Usage: long.py <folder under .test-data> [messages]"""
import json, random, sqlite3, sys, pathlib
at, n = pathlib.Path(".test-data") / sys.argv[1] / "batriq.db", int(sys.argv[2]) if len(sys.argv) > 2 else 5000
c = sqlite3.connect(at)
room, title = c.execute("select id, title from room r where exists (select 1 from message m where m.room = r.id) order by pos limit 1").fetchone()
first = json.loads(c.execute("select data from message where room=? limit 1", (room,)).fetchone()[0])
random.seed(7)
kinds = [
    "تمام، أبدأ بالصفحة الرئيسية ثم أربطها مع `menu.js` لأن القائمة تُقرأ منه.",
    "## وش تغيّر\n\n- الخط صار أوضح على الجوال\n- زر **اطلب الآن** يفتح الواتساب\n- مشكلة الـ RTL في `style.css` انحلت\n\nجرّبها على Chrome وSafari.",
    "الكود:\n\n```js\nexport function total(items) {\n  // المجموع مع الضريبة\n  return items.reduce((s, x) => s + x.price * x.qty, 0) * 1.15;\n}\n```\n\nو`total([])` ترجع 0.",
    "| الصنف | السعر | Qty |\n|---|---|---|\n| لاتيه | 18 ر.س | 2 |\n| V60 | 22 ر.س | 1 |\n| Cold brew | 24 ر.س | 3 |",
    "The build passes. I kept the Arabic labels, و غيّرت اسم المتغير إلى `basketTotal` فقط.",
    "1. افتح الصفحة\n2. اضغط «القائمة»\n3. تأكد أن السعر 18.50\n\n> لو طلع خطأ أرسل صورته. المصدر: [MDN](https://developer.mozilla.org/)",
    " ".join(["هذا نص طويل يشرح السبب بالتفصيل حتى نشوف كيف يلتف على أكثر من سطر داخل النافذة،"] * 6),
]
pos = c.execute("select coalesce(max(pos),-1)+1 from message where room=?", (room,)).fetchone()[0]
who = ["user", "claude", "chatgpt", "gemini"]
rows = [(room, pos + i, json.dumps({"id": f"long-{i}", "from": who[i % 4], "text": f"{random.choice(kinds)}\n\n({i + 1})", "at": first["at"]}, ensure_ascii=False)) for i in range(n)]
with c: c.executemany("insert into message (room, pos, data) values (?, ?, ?)", rows)
print(room, title, pos + n, "messages, from:", first["from"])
