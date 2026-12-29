"""Measures the window's three buttons in every screen of an open trial window, and says whether they ever moved.
Usage: lights.py [file to keep the numbers in]. LOOK_PORT chooses the window."""
import json, sys, time
sys.path.insert(0, "scripts")
from look import call
sys.stdout.reconfigure(encoding="utf8")
NAMES = {"close": ("Close", "أغلق"), "minimise": ("Minimize", "صغّر"), "zoom": ("Zoom", "كبّر", "Back to its size", "ارجع لحجمها")}
w = json.loads(call("list_windows", {}))["windowHandles"][0]
def tree():
    p = json.loads(call("get_window_properties", {"windowHandle": w}))
    return json.loads(call("get_element_tree", {"elementHandle": p["rootElementHandle"], "maxElements": 20000}))["elements"]
def box(e): return e.get("absolutePosition", {}).get("x", 0), e.get("absolutePosition", {}).get("y", 0), e["size"].get("width", 0), e["size"].get("height", 0)
def lights(l):
    wide, out = l[0]["size"]["width"], {}
    for k, words in NAMES.items():
        for e in l:
            if e.get("accessibleLabel") in words and e.get("size", {}).get("height", 99) <= 24 and e["size"].get("width", 0) <= 24:
                x, y, a, b = box(e); out[k] = [round(wide - x - a / 2, 1), round(y + b / 2, 1)]
    return out
def press(l, *words):
    for e in l:
        if (e.get("accessibleLabel") or "") in words and e.get("size", {}).get("width", 0) > 0:
            call("click_element", {"elementHandle": e["handle"]}); return True
WANT = {"close": [26, 26], "minimise": [46, 26], "zoom": [66, 26]}
rows, bad = [], 0
def look(name):
    global bad
    l = tree(); got = lights(l); ok = got == WANT; bad += not ok
    rows.append({"screen": name, "width": l[0]["size"]["width"], "from right, from top": got, "ok": ok})
    print("OK  " if ok else "FAIL", name, got if not ok else "")
    return l
l = look("as it opens")
for en, ar in [("New project", "مشروع جديد"), ("Skills", "المهارات"), ("Scheduled", "المجدول"), ("Memory", "الذاكرة"), ("Team and usage", "الفريق والحصص"), ("All", "الكل"), ("Settings", "الإعدادات")]:
    if press(l, en, ar): time.sleep(.5); l = look(en)
    else: print("----", en, "was not found")
    if en == "Settings": press(l, "Back", "رجوع"); time.sleep(.4); l = tree()
for on in ("hidden", "shown"):
    if press(l, "Hide sidebar", "أخفِ القائمة", "Show sidebar", "أظهر القائمة"):
        for t in ("while it moves", on): l = look(f"the sidebar, {t}"); time.sleep(.4)
print(f"{bad} of {len(rows)} moved")
if len(sys.argv) > 1: json.dump(rows, open(sys.argv[1], "w", encoding="utf8"), ensure_ascii=False, indent=1)
sys.exit(bad)
