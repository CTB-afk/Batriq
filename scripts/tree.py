"""The places of the elements of the open window. Usage: tree.py [word] [most]"""
import json, sys
sys.path.insert(0, "scripts")
from look import call
sys.stdout.reconfigure(encoding="utf8")
word = sys.argv[1] if len(sys.argv) > 1 else ""
most = int(sys.argv[2]) if len(sys.argv) > 2 else 4000
w = json.loads(call("list_windows", {}))["windowHandles"][0]
root = json.loads(call("get_window_properties", {"windowHandle": w}))["rootElementHandle"]
t = json.loads(call("get_element_tree", {"elementHandle": root, "maxElements": most}))
if "--raw" in sys.argv: print(json.dumps(t, ensure_ascii=False)[:1500])
else:
    for e in t.get("elements", []):
        l = json.dumps(e, ensure_ascii=False)
        if word in l: print(l[:420])
