"""A made-up project with a long talk in two languages, for the journey `chats`: long-talk.py <from under .test-data> <to under .test-data>"""
import json, pathlib, shutil, sqlite3, sys, uuid, datetime
src, to = (pathlib.Path(".test-data") / x for x in sys.argv[1:3])
shutil.rmtree(to, ignore_errors=True); shutil.copytree(src, to)
c = sqlite3.connect(to / "batriq.db"); c.execute("pragma foreign_keys=on")
rid = c.execute("select id from room where not exists(select 1 from message where room=room.id) limit 1").fetchone()[0]
c.execute("delete from room where id<>?", (rid,)); c.execute("delete from removed"); c.execute("delete from message"); c.execute("delete from note")
r = json.loads(c.execute("select data from room where id=?", (rid,)).fetchone()[0]); r["title"] = "متجر تمور النخلة"
for k in ("tags", "folder", "pins", "origin", "gone", "chat"): r.pop(k, None)
if src.name != to.name: r["updated"] = "2026-12-24T18:00:00.000Z"
c.execute("update room set data=? where id=?", (json.dumps(r, ensure_ascii=False), rid))
pic = to / "rooms" / rid / "assets"; pic.mkdir(parents=True, exist_ok=True); shutil.copy("scripts/pretend/picture.png", pic / "logo.png")
t0 = datetime.datetime(2026, 12, 24, 12, 0); n = 0
def say(who, text, **k):
    global n
    m = {"id": str(uuid.UUID(int=0xA000 + n)), "from": who, "text": text, "at": (t0 + datetime.timedelta(minutes=2 * n)).strftime("%Y-%m-%dT%H:%M:%S.000Z"), **k}
    c.execute("insert into message(room,pos,data) values(?,?,?)", (rid, n, json.dumps(m, ensure_ascii=False))); n += 1; return m["id"]
say("user", "أبي متجر صغير للتمور: ثلاثة أصناف، والسعر بالكيلو، ويشتغل على الجوال.")
say("claude", "أقترح صفحة واحدة: صورة، ثم الأصناف، ثم الطلب.\n\n| الصنف | السعر | المخزون |\n|---|---:|---:|\n| سكري | 45 ر.س | 120 كجم |\n| خلاص | 38 ر.س | 80 كجم |\n| عجوة | 90 ر.س | 25 كجم |\n\nالملفات تكون في `store/index.html` و`store/prices.json`.")
say("user", "What about the shipping cost? Keep it simple.")
say("chatgpt", "A flat price per step of weight is the easiest to explain:\n\n```js\nexport function shipping(kg) {\n  if (kg <= 5) return 20;\n  return 20 + Math.ceil((kg - 5) / 5) * 10; // each 5 kg more\n}\n```\n\nIn short: $s = 20 + 10 \\cdot \\lceil \\frac{w - 5}{5} \\rceil$ for $w > 5$.")
say("user", "حلو. هذا الشعار، خلّ الألوان منه.", image="assets/logo.png")
say("gemini", "أخذت منه لونين: الأسود للنص، والأبيض للخلفية. وللأزرار لون واحد فقط حتى يبقى الهدوء.\n\n- العناوين: 28\n- النص: 16\n- الأزرار: ارتفاع 44 عشان الأصبع")
for i in range(1, 13):
    say("user", f"سؤال {i}: كيف نعرض الخصم إذا زاد الطلب عن {i * 5} كجم؟" if i % 2 else f"Question {i}: is `prices.json` read once, or on every visit?")
    say(("claude", "chatgpt", "gemini")[i % 3], f"نكتب السعر القديم مشطوباً وبجنبه الجديد، ونقول السبب: «خصم {i * 2}% لأكثر من {i * 5} كجم»." if i % 2 else "Once, and kept for an hour. A change in the file shows after that, or at once with **Refresh**.")
c.commit(); c.close(); f = to / "window.json"; j = json.load(open(f, encoding="utf8"))
for k in ("last", "seen", "drafts", "apart"): j.pop(k, None)
json.dump(j, open(f, "w", encoding="utf8"), ensure_ascii=False)
