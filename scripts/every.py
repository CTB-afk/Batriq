"""Presses every button there is, in every place, on data that is thrown away, and says which ones did nothing that can be seen.
The app has to be opened by look.sh with BATRIQ_STAY_IN set, so that nothing reaches the browser, the clipboard or a window of Windows.
Usage: every.py <folder under .test-data> <minutes> <place> [place ...]. A place is the words to press one after another to come to it, with > between them."""
import json, pathlib, re, sys, time
sys.path.insert(0, "scripts")
import look as _look
def call(tool, a):
    """One question that got no answer is asked again once, to tell a lost answer from a window that hangs."""
    t = time.time()
    try:
        r = _look.call(tool, a)
        if time.time() - t > 2.5: print(f"SLOW: {tool} {time.time() - t:.1f} s, after", last)
        return r
    except TimeoutError:
        print("HUNG:", tool, "after", last)
        return "Error: destroyed" if tool in ("click_element", "invoke_accessibility_action") else _look.call(tool, a)
last = ""
sys.stdout.reconfigure(encoding="utf8", line_buffering=True)
at = pathlib.Path(".test-data") / sys.argv[1]
until, places = time.time() + float(sys.argv[2]) * 60, sys.argv[3:]
outside, share = at / "outside.txt", at / "bring"
# what is given when the app asks him for a file or a folder
share.mkdir(exist_ok=True); (share / "note.md").write_text("# ملاحظة\nنص للتجربة\n", encoding="utf8"); (share / "SKILL.md").write_text("---\nname: try-this\ndescription: تجربة\n---\nاكتب جملة واحدة.\n", encoding="utf8")
(share / "tokens.json").write_text('{"color":{"main":{"$type":"color","$value":"#336699"}}}', encoding="utf8")
import base64
(share / "p.png").write_bytes(base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAoAAAAKCAYAAACNMs+9AAAAFUlEQVR42mNk+M9Qz0AEYBxVSF+FAAhKDveksOjmAAAAAElFTkSuQmCC"))
# these end the trial itself, or only move the window
DEEP = int(__import__("os").environ.get("DEEP", "14"))
SIDE = "SIDE" in __import__("os").environ
NEVER = {"أغلق", "إغلاق", "صغّر", "كبّر", "رجّع حجمه", "Close", "Minimize", "Zoom", "سكّر", "تصغير", "تكبير", "English", "العربية"}
DOES = ("utton", "witch", "ombobox", "heckbox", "ab")

def window():
    for w in json.loads(call("list_windows", {}))["windowHandles"]:
        try: return w, json.loads(call("get_window_properties", {"windowHandle": w}))["rootElementHandle"]
        except (ValueError, KeyError): continue
    raise SystemExit("no window")
def tree(): return [e for e in json.loads(call("get_element_tree", {"elementHandle": window()[1], "maxElements": 20000}))["elements"] if e.get("size", {}).get("width", 0) > 0 and e.get("computedOpacity", 1) > 0]
name = lambda e: e.get("accessibleLabel") or ""
role = lambda e: e.get("accessibleRole", "")
def does(e): return name(e) and any(r in role(e) for r in DOES) and role(e).lower() != "table" and e.get("accessibleEnabled", True)
def look(t): return sorted(f'{role(e)[:6]}{name(e)}{e.get("accessibleValue")}{e.get("accessibleChecked")}{e.get("accessibleItemSelected")}{e.get("accessibleExpanded")}{int(e.get("absolutePosition", {}).get("y", 0))}{int(e["size"]["width"])}' for e in t)
def key(k): call("dispatch_key_event", {"windowHandle": window()[0], "text": k})
def press(e):
    """Pressed as he would. The page may have been drawn again since it was read, and then the same one is looked for once more."""
    for _ in range(4):
        r = once(e)
        if "destroyed" not in r: return r
        time.sleep(.15); l = [x for x in tree() if name(x) == name(e) and role(x) == role(e)]
        if not l: return r
        e = min(l, key=lambda x: abs(x["absolutePosition"].get("y", 0) - e["absolutePosition"].get("y", 0)))
    return r
def once(e):
    p, s = e.get("absolutePosition", {}), e["size"]
    x, y = p.get("x", 0) + s["width"] / 2, p.get("y", 0) + s["height"] / 2
    r = call("invoke_accessibility_action", {"elementHandle": e["handle"], "action": "Default_"}) if not (0 < x < 1240 and 60 < y < 780) else call("click_element", {"elementHandle": e["handle"]})
    return str(r)
size = lambda: len([l for l in said(0).splitlines() if "STOOD" not in l])
said = lambda n: "\n".join([l for l in outside.read_bytes().decode("utf8", "replace").splitlines() if "STOOD" not in l][n:]) if outside.exists() else ""
def go(place):
    for _ in range(3): key("\x1b"); time.sleep(.08)
    for _ in range(3):
        l = [e for e in tree() if name(e) in ("رجوع", "Back") and "utton" in role(e)]
        if not l: break
        press(l[0]); time.sleep(.4)
    for words in place.split(">"):
        t = tree(); l = [e for e in t if name(e) == words and does(e)] or [e for e in t if words in name(e) and does(e)] or [e for e in t if words in name(e)]
        if not l: return False
        press(l[0]); time.sleep(.55)
    return True

done, dead, count, tries = set(), [], 0, {}
rows = lambda: [name(x) for x in tree() if "istItem" in role(x) or role(x) == "list-item"]
def menu(e, first):
    """Every line of a menu or a list, one after another, with the keys. It is opened again for each."""
    global count, last
    for i, what in enumerate(first[:14]):
        if (what, "line") in done or time.time() > ends: continue
        if i or not rows():
            if not go(place): return
            l = [x for x in tree() if does(x) and kind(x) == kind(e) and role(x) == role(e)]
            if not l: return
            press(l[0]); time.sleep(.35)
            now = rows()
            if what not in now: continue
        else: now = first
        done.add((what, "line")); last = f"{place} | {name(e)} | {what}"
        before, was = look(tree()), size()
        key("\uf729")
        for _ in range(now.index(what)): key("\uf701")
        key("\n"); time.sleep(.45); asked = said(was)
        if "choose" in asked or "save " in asked: hand(asked); done.discard((what, "line")) if (what, "twice") not in done else None; done.add((what, "twice"))
        count += 1
        if look(tree()) == before and size() == was: dead.append((place, "line", what)); print("NOTHING:", place, "| line |", name(e), "|", what)
        # what it asks is answered with its first button that is not a way out
        for _ in range(3):
            l = [x for x in tree() if does(x) and "utton" in role(x) and (kind(x), role(x)) not in done and kind(x) not in home and name(x) not in NEVER and x["absolutePosition"].get("x", 0) < 985]
            if not l: break
            fill(); done.add((kind(l[0]), role(l[0]))); press(l[0]); time.sleep(.4); count += 1
def hand(asked):
    what = share if "folder" in asked else share / "out.bin" if "save " in asked else share / ("p.png" if "png" in asked else "tokens.json" if "json" in asked else "note.md")
    (at / "pick.txt").write_text(str(what.resolve()), encoding="utf8")
def fill():
    for b in tree():
        if "ext" in role(b) and "nput" in role(b) and not b.get("accessibleValue") and b["absolutePosition"].get("x", 0) < 985 and "بحث" not in (b.get("accessiblePlaceholderText") or name(b)): call("set_element_value", {"elementHandle": b["handle"], "value": "تجربة"})
def kind(e):
    # every menu of three dots holds something else
    more = f"{place} {int(e['absolutePosition'].get('y', 0)) // 12}" if name(e) in ("المزيد", "More") else ""
    return re.sub(r"[\d٠-٩]+", "#", name(e))[:70] + more
def alone(e):
    """What seemed to do nothing is pressed once more by itself: it may only have been under something that was open."""
    if not go(place): return False
    l = [x for x in tree() if does(x) and name(x) == name(e) and role(x) == role(e)]
    if not l: return True
    if l[0].get("accessibleChecked") or l[0].get("accessibleItemSelected"): return True
    was, n = look(tree()), size(); press(l[0])
    for _ in range(5):
        time.sleep(.35)
        if look(tree()) != was or size() != n: return True
    return False
def every(asked):
    """The places he named, each with whatever its presses led to, nearest first."""
    global ends
    for n, first in enumerate(asked):
        ends, l = time.time() + max(0, until - time.time()) / (len(asked) - n), [first]
        while l and time.time() < ends:
            found.clear(); yield l.pop(0); l += found
        if l: print(f"not reached in time: {len(l)} from {first}, as {l[0]}")
found, ends = [], until
fresh = lambda t: [x for x in t if does(x) and (kind(x), role(x)) not in done and name(x) not in NEVER and name(x) not in ("رجوع", "Back") and x["absolutePosition"].get("x", 0) < 985]
for place in every(places):
    if not go(place):
        if place in places: print("cannot come to", place)
        continue
    home, idle = [kind(e) for e in tree() if does(e)], 0
    here = gone = 0
    while time.time() < ends:
        t = tree(); now = [e for e in t if does(e)]
        # the place itself comes first, then what it opened, and the list at the side last
        todo = [e for e in now if (kind(e), role(e)) not in done and name(e) not in NEVER and (name(e) not in ("رجوع", "Back")) and (SIDE or e["absolutePosition"].get("x", 0) < 985 or e["size"]["width"] > 300)]
        # what a press led to is looked into for a while, and then the place itself is gone on with
        gone = 0 if len({kind(x) for x in now} & set(home)) * 2 > len(set(home)) else gone + 1
        if gone > DEEP: gone = 0; go(place); continue
        todo.sort(key=lambda e: (e["absolutePosition"].get("x", 0) >= 985, kind(e) not in home))
        if not todo:
            if idle: break
            idle = 1
            if not go(place): print("cannot come back to", place, "after", last); break
            continue
        e = todo[0]; done.add((kind(e), role(e)))
        for b in t:
            if "ext" in role(b) and "nput" in role(b) and not b.get("accessibleValue") and kind(e) not in home and b["absolutePosition"].get("x", 0) < 985 and "بحث" not in (b.get("accessiblePlaceholderText") or name(b)): call("set_element_value", {"elementHandle": b["handle"], "value": "تجربة"})
        before, was, last = look(tree()), size(), f"{place} | {name(e)}"
        try: r = press(e)
        except Exception as x: r = str(x)
        if "destroyed" in r and tries.get((kind(e), role(e)), 0) < 3:
            # it went away as the page changed: it is met again when the place is come back to
            tries[(kind(e), role(e))] = tries.get((kind(e), role(e)), 0) + 1; done.discard((kind(e), role(e))); time.sleep(.3); continue
        time.sleep(.3)
        asked = said(was)
        if "choose" in asked or "save " in asked: hand(asked); press(e); time.sleep(.5)
        moved = False
        for _ in range(6):
            try: moved = look(tree()) != before or size() != was
            except SystemExit: print("THE WINDOW IS GONE after", place, "|", name(e)); raise
            except Exception as x: print("IT DOES NOT ANSWER after", place, "|", name(e), "|", x); raise SystemExit(1)
            if moved: break
            time.sleep(.3)
        count += 1; here += 1; idle = 0
        if name(e) in ("المزيد", "More") or "ombobox" in role(e):
            l = rows()
            if l: menu(e, l); go(place); continue
        # the one that is chosen already has nothing more to do
        if not moved and not (e.get("accessibleChecked") and "utton" in role(e)) and not alone(e): dead.append((place, role(e), name(e))); print("NOTHING:", place, "|", role(e), "|", name(e)[:90], "|", r[:160].replace("\n", " "), "|", int(e.get("absolutePosition", {}).get("x", 0)), int(e.get("absolutePosition", {}).get("y", 0)), {k: v for k, v in e.items() if k in ("accessibleChecked", "accessibleItemSelected", "accessibleExpanded")})
        # what it led to is a place of its own, for later
        new = [x for x in fresh(tree()) if kind(x) not in home]
        if new:
            if place.count(">") < 6: found.append(f"{place}>{name(e)}")
            go(place)
        elif len({kind(x) for x in tree() if does(x)} & set(home)) * 2 < len(set(home)): go(place)
    if place in places: print(f"{place}: {here} pressed")
for l in outside.read_text(encoding="utf8", errors="replace").splitlines() if outside.exists() else []:
    if "STOOD" in l: print(l)
print(f"{count} pressed, {len(dead)} did nothing that can be seen")
