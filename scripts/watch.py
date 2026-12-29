"""Writes down what the open project shows, each time it changes. Usage: watch.py <seconds> [words that end it]"""
import subprocess, sys, time
sys.stdout.reconfigure(encoding="utf8")
end, last, stop = time.time() + float(sys.argv[1]), "", sys.argv[2] if len(sys.argv) > 2 else "\0"
while time.time() < end:
    o = subprocess.run([sys.executable, "scripts/press.py", "list"], capture_output=True, text=True, encoding="utf8").stdout
    l = [x for x in o.splitlines() if x.startswith("Text ")]
    seats = [x.split("'")[1] for x in l if " 110x20 " in x]
    head = next((x.split("'")[1] for x in l if ",16 " in x and "x20 " in x), "")
    s = f"{head} | " + " | ".join(seats)
    if s != last: print(time.strftime("%H:%M:%S"), s, flush=True); last = s
    if stop in o: print("reached"); break
    time.sleep(0.7)
