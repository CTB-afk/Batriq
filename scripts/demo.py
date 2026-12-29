"""Fills a folder opened by look.sh with made-up projects in every state, through the window itself. Usage: demo.py <folder under .test-data>"""
import pathlib, sqlite3, subprocess, sys, time
sys.stdout.reconfigure(encoding="utf8")
at = pathlib.Path(".test-data") / sys.argv[1]
def p(*a):
    r = subprocess.run([sys.executable, "scripts/press.py", *a], capture_output=True, text=True, encoding="utf8"); return (r.stdout + r.stderr).strip()
def q(sql, *a):
    c = sqlite3.connect(f"file:{at.as_posix()}/batriq.db?mode=ro", uri=True, timeout=5); r = c.execute(sql, a).fetchall(); c.close(); return r
def until(f, s):
    end = time.time() + s
    while time.time() < end:
        if f(): return True
        time.sleep(0.3)
    print("   it took too long"); return False
def state(id): return (q("select status from task where room=?", id) or [("",)])[-1][0]
def begin(words):
    was = {x[0] for x in q("select id from room")}
    p("click", "مشروع جديد", "0"); time.sleep(.5); p("write", "اكتبها بكلامك", words); time.sleep(.3); p("click", "ابدأ المشروع", "0")
    until(lambda: {x[0] for x in q("select id from room")} - was, 8)
    new = ({x[0] for x in q("select id from room")} - was) or {""}
    print(words[:50], new, flush=True); return new.pop()
def approve(id):
    # its button may be under the edge of the plan
    end = time.time() + 20
    while state(id) == "approve" and time.time() < end:
        p("click", "اعتمد الخطة", "0"); time.sleep(.8)
        if state(id) == "approve": p("scroll", "180", "500", "-500"); time.sleep(.3)
ready = lambda id: until(lambda: state(id) in ("approve", "paused", "attention", "done"), 40)

only = q("select id from room")
done = only[0][0] if only else begin("موقع لمقهى النخلة: index.html فيه القائمة والأسعار وصورة، نسخة 2026 للجوال والكمبيوتر\nوالسطر الثاني فيه أوقات العمل"); ready(done)
approve(done); until(lambda: state(done) == "done", 60)
for w in ("وش رأيكم باللون؟", "هل القائمة تنقرأ على الجوال الصغير؟", "Which file holds the prices?"):
    n = q("select count(*) from message where room=?", done)[0][0]
    p("write", "اطلب تعديلاً أو اسأل", w); time.sleep(.3); p("click", "اسأل فقط", "0"); until(lambda: q("select count(*) from message where room=?", done)[0][0] >= n + 4, 25)
half = begin("ابي صفحة لمقهى النخلة تعرض القائمة والأسعار وفيها صورة"); ready(half); approve(half)
until(lambda: q("select 1 from goal where room=? and status='done'", half), 40); p("click", "أوقف", "0"); until(lambda: state(half) == "paused", 10)
en = begin("A landing page for Palm Bakery with a price list and opening hours"); ready(en)
bad = begin("صفحة عروض رمضان LIMIT"); until(lambda: state(bad) in ("paused", "attention"), 40)
wait = begin("ابي صفحة لمقهى النخلة تعرض القائمة والأسعار وفيها صورة وخريطة الموقع"); ready(wait)
for id in (done, half, en, bad, wait): print(id, state(id))
