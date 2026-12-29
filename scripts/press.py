"""Presses what carries these words, writes in a box, or lists what can be pressed.
Usage: press.py list | value <words> | click|double|right <words> [nth] | chord <ctrl|shift|alt, or two with +> <key> | move <x> <y> | write <words of the box> <text> | set <words> <value> | enter <the same, then Enter> | key <text> | shot <file> | scroll <x> <y> <dy> | pick <words of the list> <one of it> | menu <nth three dots, or the name of the button> <one of it>"""
import json, sys, time
sys.path.insert(0, "scripts")
from look import call
sys.stdout.reconfigure(encoding="utf8")
w = root = None
# one that was closed keeps its place in the list, and has nothing to say
try: l = json.loads(call("list_windows", {}))["windowHandles"]
except OSError as e: sys.exit(f"the window is not open: {e}")
for w in l:
    try: root = json.loads(call("get_window_properties", {"windowHandle": w}))["rootElementHandle"]; break
    except (ValueError, KeyError): continue
if root is None: sys.exit("no window is open")
def all_():
    return json.loads(call("get_element_tree", {"elementHandle": root, "maxElements": 20000}))["elements"]
def label(e): return e.get("accessibleLabel") or ""
def seen(e): return e.get("size", {}).get("width", 0) > 0 and e.get("computedOpacity", 1) > 0
what, a = sys.argv[1], sys.argv[2:]
if what == "list":
    for e in all_():
        if seen(e) and (label(e) or e.get("accessibleValue")):
            p, s = e.get("absolutePosition", {}), e["size"]
            print(f'{e.get("accessibleRole", "")[:12]:12} {p.get("x", 0):.0f},{p.get("y", 0):.0f} {s.get("width", 0):.0f}x{s.get("height", 0):.0f} {label(e)[:110]!r} {str(e.get("accessibleValue") or "")[:60]}')
elif what == "value":
    print("\n".join(str(e.get("accessibleValue") or "") for e in all_() if seen(e) and a[0] in label(e)))
elif what in ("click", "double", "right"):
    # buttons that say exactly this, then other things that do, then whatever has it in its words
    t = [e for e in all_() if seen(e)]
    same = [e for e in t if label(e) == a[0]]
    l = [e for e in same if "utton" in e.get("accessibleRole", "")] or same or [e for e in t if a[0] in label(e)]
    if not l: sys.exit("nothing says " + a[0])
    n = int(a[1]) if len(a) > 1 else 0
    if n >= len(l): sys.exit(f"nothing says {a[0]} for the {n}. time")
    how = {"double": {"action": "DoubleClick"}, "right": {"button": "Right"}}.get(what, {})
    print(call("click_element", {"elementHandle": l[n]["handle"], **how})[:200])
elif what in ("pick", "menu"):
    # opens a list by its words, or the menu of three dots by its place, and takes the one that says this
    l = [e for e in all_() if seen(e) and (a[0] in label(e) and "ombobox" in e.get("accessibleRole", "") if what == "pick" else label(e) in ("المزيد", "More") if a[0].isdigit() else label(e) == a[0])]
    n = int(a[0]) if what == "menu" and a[0].isdigit() else 0
    if n >= len(l): sys.exit("no list says " + a[0])
    call("click_element", {"elementHandle": l[n]["handle"]}); time.sleep(.5)
    rows = lambda: [label(e) for e in all_() if "istItem" in e.get("accessibleRole", "") or e.get("accessibleRole") == "list-item"]
    items = rows()
    # a long list draws only what is in sight: go down and read on
    if not any(a[1] in x for x in items): call("dispatch_key_event", {"windowHandle": w, "text": "\uf729"})
    for _ in range(8):
        if any(a[1] in x for x in items): break
        for _ in range(6): call("dispatch_key_event", {"windowHandle": w, "text": "\uf701"})
        time.sleep(.2); items += [x for x in rows() if x not in items]
    # the steps go round at the end, so the last few are asked for by themselves
    if not any(a[1] in x for x in items): call("dispatch_key_event", {"windowHandle": w, "text": "\uf72b"}); time.sleep(.3); items += [x for x in rows() if x not in items]
    at = next((i for i, x in enumerate(items) if a[1] == x), next((i for i, x in enumerate(items) if a[1] in x), None))
    if at is None: call("dispatch_key_event", {"windowHandle": w, "text": "\x1b"}); sys.exit(f"{a[1]} is not one of {items}")
    call("dispatch_key_event", {"windowHandle": w, "text": "\uf729"})
    for _ in range(at): call("dispatch_key_event", {"windowHandle": w, "text": "\uf701"})
    call("dispatch_key_event", {"windowHandle": w, "text": "\n"}); print("took", items[at])
elif what == "set":
    l = [e for e in all_() if seen(e) and a[0] in label(e)] or sys.exit("nothing says " + a[0])
    print(call("set_element_value", {"elementHandle": l[0]["handle"], "value": a[1]})[:200])
elif what in ("write", "enter"):
    l = [e for e in all_() if seen(e) and "ext" in e.get("accessibleRole", "") and "nput" in e.get("accessibleRole", "") and (a[0] in label(e) or a[0] in (e.get("accessiblePlaceholderText") or ""))]
    if not l: sys.exit("no box says " + a[0])
    print(call("set_element_value", {"elementHandle": l[0]["handle"], "value": a[1]})[:200])
    if what == "enter": call("click_element", {"elementHandle": l[0]["handle"]}); time.sleep(.2); call("dispatch_key_event", {"windowHandle": w, "text": "\n"})
elif what == "key": print(call("dispatch_key_event", {"windowHandle": w, "text": a[0]})[:200])
elif what == "move": print(call("move_pointer", {"windowHandle": w, "position": {"x": float(a[0]), "y": float(a[1])}})[:200])
elif what in ("on", "pull"):
    # presses what is under a point of the studio's page, or drags it from there to another: on x y | pull x y to-x to-y. With a name in place of the first point, that part of the screen
    if a[0][0].isdigit(): call("move_pointer", {"windowHandle": w, "position": {"x": float(a[0]), "y": float(a[1])}}); time.sleep(.25); name, rest = "View::near", a[2:]
    else: name, rest = a[0], a[1:]
    l = json.loads(call("find_elements_by_id", {"windowHandle": w, "elementsId": name})).get("elementHandles", [])
    if not l: sys.exit("nothing is there")
    print(call("drag_element", {"elementHandle": l[int(rest[2]) if len(rest) > 2 else -1], "target": {"x": float(rest[0]), "y": float(rest[1])}})[:200] if what == "pull" else call("click_element", {"elementHandle": l[-1]})[:200])
elif what == "chord":
    # several are held with +, as in ctrl+shift
    held = [{"ctrl": "\x11", "shift": "\x10", "alt": "\x12"}[h] for h in a[0].split("+")]
    for text, kind in [(h, "Press") for h in held] + [(a[1], "PressAndRelease")] + [(h, "Release") for h in held[::-1]]: print(call("dispatch_key_event", {"windowHandle": w, "text": text, "eventType": kind})[:200])
elif what != "shot" and what != "scroll": sys.exit("there is no " + what)
elif what == "scroll": print(call("dispatch_pointer_scroll", {"windowHandle": w, "position": {"x": float(a[0]), "y": float(a[1])}, "deltaY": float(a[2])})[:200])
elif what == "shot": print(call("take_screenshot", {"windowHandle": w}, a[0])[:60])
