"""What the map costs the computer, in the trial window that is open: processor (in shares of one core) and memory with the map moving, still, as a list, and with the council in its place; and how long a press takes to show.
Usage: net-measure.py <port>. Made-up data only; about a minute."""
import json, os, subprocess, sys, time
os.environ["LOOK_PORT"] = os.environ["SLINT_MCP_PORT"] = sys.argv[1]; sys.path.insert(0, "scripts"); sys.stdout.reconfigure(encoding="utf8")
from look import call
def press(*a): return subprocess.run([sys.executable, "scripts/press.py", *a], capture_output=True, text=True, encoding="utf8").stdout
def ps(s): return subprocess.run(["powershell", "-NoProfile", "-Command", s], capture_output=True, text=True).stdout.strip()
pid = ps(f"(Get-NetTCPConnection -LocalPort {sys.argv[1]} -State Listen).OwningProcess"); assert pid.isdigit()
def cost(name, secs=6):
    q = f"$p=Get-Process -Id {pid}; $a=$p.TotalProcessorTime.TotalMilliseconds; $w=[Diagnostics.Stopwatch]::StartNew(); Start-Sleep {secs}; $p.Refresh(); '{{0:N1}} {{1:N0}} {{2:N0}}' -f (($p.TotalProcessorTime.TotalMilliseconds-$a)/$w.ElapsedMilliseconds*100), ($p.PrivateMemorySize64/1MB), ($p.WorkingSet64/1MB)"
    c, a, b = ps(q).split(); print(f"{name}: processor {c}% of a core, private {a} MB, working set {b} MB")
w = root = None
for w in json.loads(call("list_windows", {}))["windowHandles"]:
    try: root = json.loads(call("get_window_properties", {"windowHandle": w}))["rootElementHandle"]; break
    except (ValueError, KeyError): pass
def words(): return [e.get("accessibleLabel") or "" for e in json.loads(call("get_element_tree", {"elementHandle": root, "maxElements": 20000}))["elements"]]
def answer(name, press_on, see):
    """From the press to the words being there. The time that reading the window itself takes is told beside it."""
    l = json.loads(call("get_element_tree", {"elementHandle": root, "maxElements": 20000}))["elements"]
    e = next((e for e in l if (e.get("accessibleLabel") or "") == press_on and e["size"]["width"] > 0), None) or sys.exit("nothing says " + press_on)
    t = time.perf_counter(); words(); read = time.perf_counter() - t
    t = time.perf_counter(); call("click_element", {"elementHandle": e["handle"]})
    while not any(see in x for x in words()):
        if time.perf_counter() - t > 5: return print(f"{name}: not there after 5 s")
    print(f"{name}: at most {(time.perf_counter() - t) * 1000:.0f} ms, of which reading the window {read * 1000:.0f}")
press("click", "المجلس"); time.sleep(1.5); cost("the council")
answer("the map opens", "الشبكة", "خريطة الشبكة"); time.sleep(2.5); cost("the map, nobody works")
answer("the stall is chosen", "حل التعثر", "ينتظر عقد الطلبات"); time.sleep(.5)
press("click", "شغّل التسجيل"); time.sleep(.5); cost("the recording plays"); press("click", "ارجع للمباشر"); time.sleep(.5)
press("click", "أوقف الحركة"); time.sleep(1.5); cost("the map with the motion off"); press("click", "شغّل الحركة"); time.sleep(.5)
answer("the list", "قائمة", "product-card.mjs، ملف"); time.sleep(1); cost("the list"); press("click", "خريطة"); press("click", "المجلس"); time.sleep(2); cost("the council again")
