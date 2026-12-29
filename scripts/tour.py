"""Walks through every screen of a window opened by look.sh, takes a picture of each and writes where the three window buttons are.
Usage: tour.py <folder for the pictures> <ar|en> [name part to keep]"""
import json, pathlib, subprocess, sys, time
sys.stdout.reconfigure(encoding="utf8")
out, lang = pathlib.Path(sys.argv[1]), sys.argv[2]; only = sys.argv[3] if len(sys.argv) > 3 else ""
out.mkdir(parents=True, exist_ok=True)
def p(*a):
    r = subprocess.run([sys.executable, "scripts/press.py", *a], capture_output=True, text=True, encoding="utf8"); return (r.stdout + r.stderr).strip()
def w(ar, en): return ar if lang == "ar" else en
where = {}
def lights():
    """The middle of each button as it is: x and y from the top left, in the window's own units."""
    names = {"أغلق": "red", "Close": "red", "صغّر": "yellow", "Minimize": "yellow", "كبّر": "green", "Zoom": "green"}; at = {}
    for x in p("list").splitlines():
        if not x.startswith("Button"): continue
        xy, size, name = x[13:].split(" ", 2); name = name.split("'")[1] if "'" in name else ""
        a, b = map(int, size.split("x"))
        if name in names and a <= 24 and b <= 24: x0, y0 = map(int, xy.split(",")); at.setdefault(names[name], []).append((x0 + a // 2, y0 + b // 2))
    return at
def shot(name):
    time.sleep(.7); p("shot", str(out / f"{lang}-{name}.png")); where[name] = lights(); print(name, where[name], flush=True)
def go(name, *press):
    if only and only not in name: return
    for x in press:
        if x[0] == "!": p("key", x[1:])
        else: r = p("click", *x.split("|")); time.sleep(.5); print("   ?", x, r) if "nothing says" in r else None
    shot(name)
side = w("مشروع جديد", "New project")
go("01-home", side + "|0")
go("02-home-options", w("خيارات البدء", "Start options")); p("click", w("خيارات البدء", "Start options"))
go("03-skills", w("المهارات", "Skills") + "|0")
go("04-skill-add", w("المهارات", "Skills") + "|0", w("أضف مهارة", "Add a skill"))
go("05-skill-form", w("المهارات", "Skills") + "|0", w("أضف مهارة", "Add a skill"), w("اختر", "Choose") + "|" + "3")
go("06-scheduled", w("المجدول", "Scheduled") + "|0")
go("07-memory", w("الذاكرة", "Memory") + "|0")
go("08-projects", w("الكل", "All") + "|0")
go("09-team", w("الفريق والحصص", "Team and usage"))
for i, (n, x) in enumerate([("general", w("عام", "General")), ("look", w("المظهر", "Appearance")), ("work", w("طريقة العمل", "How they work")), ("access", w("الصلاحيات", "Permissions")), ("data", w("بياناتك", "Your data")), ("keys", w("الاختصارات", "Shortcuts")), ("about", w("عن التطبيق", "About"))]):
    go(f"1{i}-settings-{n}", *([w("الإعدادات", "Settings") + "|0"] if i == 0 or only else []), x + "|0")
p("click", w("رجوع", "Back"), "0")
PROJECTS = [("done", "موقع لمقهى النخلة|0"), ("paused", "صفحة لمقهى النخلة|0"), ("en", "Landing page for Palm Bakery|0"), ("failed", "صفحة عروض رمضان LIMIT|0")]
for n, t in PROJECTS:
    if only and only not in "2-project-" + n: continue
    p("click", w("أظهر القائمة", "Show sidebar"), "0"); time.sleep(.6); p("click", side, "0"); time.sleep(.5); go(f"2-project-{n}", t)
    for i, (k, x) in enumerate([("minutes", w("المحضر", "Minutes")), ("result", w("النتيجة", "Result")), ("files", w("الملفات", "Files"))]): go(f"2-project-{n}-{k}", x + "|0")
    p("click", w("الخطة", "Plan") if n != "en" else w("الخطة (1)", "Plan (1)"), "0")
f = out / f"{lang}-lights.json"
if f.exists(): where = {**json.loads(f.read_text(encoding="utf8")), **where}
f.write_text(json.dumps(where, indent=1), encoding="utf8")
