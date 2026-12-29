"""Every journey through the window itself (scripts/try.py), several windows at a time, on made-up data and made-up members.
Usage: journeys.py [names ...] ; JOBS=9 how many windows at once ; EXE=<another program> ; ALL=1 also what passed and has not changed since. The longest begin first, by how long they took the last time.
One that fails is run once more alone at the end, and both are told: what passes only then is unsteady, not fine."""
import json, os, pathlib, queue, re, shutil, socket, subprocess, sys, threading, time
from concurrent.futures import ThreadPoolExecutor
from passed import Book, mark
sys.stdout.reconfigure(encoding="utf8")
root = pathlib.Path(__file__).resolve().parent.parent; os.chdir(root); td = pathlib.Path(".test-data")
FROM = {"ui": "talk skill choices cut", "chats-src": "settings hub chats phone drive update", "code-src": "code aide", "ship-src": "ship", "studio-src": "studio", "net-src": "net"}
ALL = "talk net steer skill lab settings choices cut recall code work quota aide ship away limit contest studio journey states hub whole leave models staff map usage ways chats history health rights board phone drive rest own hand update".split()
data = {n: d for d, l in FROM.items() for n in l.split()}
live = root / "target/live/debug/Batriq.exe"; newer = root / ".test-data/up2/here/Batriq.exe"
book = td / "journey-times.json"; took = json.loads(book.read_text(encoding="utf8")) if book.exists() else {}
ports = queue.Queue(); [ports.put(9321 + i) for i in range(16)]
def stop(port): subprocess.run(["powershell", "-NoProfile", "-File", "scripts/look-stop.ps1", "-Port", str(port)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
def away(d):
    # what git keeps is written so that it cannot be deleted
    def free(f, p, _): os.chmod(p, 0o700); f(p)
    try: shutil.rmtree(d, onexc=free)
    except OSError: pass
def run(name):
    port = ports.get(); n = f"j-{name}"; t = time.time(); at = td / n
    try:
        stop(port)
        for d in (at, td / f"look-members-{n}", td / f"{n}-downloads", td / f"{n}-brain"): away(d)
        # a language server or a page of the last run may hold its folder a moment longer
        for _ in range(60):
            if not at.exists(): break
            time.sleep(.5); away(at)
        (td / f"pics-{name}").mkdir(exist_ok=True)
        shutil.copytree(td / data.get(name, "demo-clean"), at)
        exe = os.environ.get("EXE") or str(newer if name == "update" else live)
        env = os.environ | {"BATRIQ_FAKE_SERVICES": f"http://127.0.0.1:{port + 701}", "LOOK_EXE": exe, "SLINT_LIVE_PREVIEW": "1", "LOOK_PORT": str(port), "PYTHONUTF8": "1", "BATRIQ_PHONE_PORT": str(port + 40000)}
        with open(td / f"{n}.log", "wb") as log:
            subprocess.Popen([BASH, "scripts/look.sh", n, str(port)], env=env, stdout=log, stderr=log, stdin=subprocess.DEVNULL)
            end = time.time() + 60
            while time.time() < end:
                with socket.socket() as s:
                    s.settimeout(.5)
                    if s.connect_ex(("127.0.0.1", port)) == 0: break
                time.sleep(.2)
            time.sleep(1.5)
            try: r = subprocess.run([sys.executable, "scripts/try.py", n, name, f".test-data/pics-{name}"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf8", errors="replace", timeout=900); out = r.stdout; code = r.returncode
            except subprocess.TimeoutExpired as e: out, code = (e.stdout or b"").decode("utf8", "replace") if isinstance(e.stdout, bytes) else (e.stdout or ""), 9
        (td / f"{n}.txt").write_text(out, encoding="utf8")
        good = code == 0 and re.search(r"^0 failed", out, re.M) and "Traceback" not in out
        return name, bool(good), len(re.findall(r"^OK", out, re.M)), [l for l in out.splitlines() if l.startswith(("FAIL", "Traceback")) or "Error" in l][:6], time.time() - t
    finally: stop(port); ports.put(port)
BASH = shutil.which("bash") if "System32" not in (shutil.which("bash") or "System32") else r"C:\Program Files\Git\bin\bash.exe"
names = sys.argv[1:] or [n for n in ALL if n != "update" or newer.exists()]
if "update" not in names and not sys.argv[1:]: print("update is left out: its sample is not made (scripts/update-sample.py)")
seen = Book(td / "journeys-passed.json")
def of(n): return mark(newer if n == "update" else os.environ.get("EXE") or live, td / data.get(n, "demo-clean"), "scripts/try.py", "scripts/press.py", "scripts/look.sh", "scripts/model-service.mjs", "scripts/keyed-services.mjs", "scripts/mcp-notes.mjs", "scripts/pretend", "target/look/debug/examples/fake_member.exe")
marks = {n: of(n) for n in names}; many = len(names)
if not os.environ.get("ALL"): names = [n for n in names if not seen.same(n, marks[n])]
print(f"{many - len(names)} passed before and have not changed; {len(names)} to run", flush=True)
names.sort(key=lambda n: -took.get(n, 100)); t0 = time.time(); again = []; total = 0; lock = threading.Lock()
def one(n):
    try: r = run(n)
    except OSError as e: r = (n, False, 0, [f"it could not begin: {e}"], 0)
    with lock: print(f"{'OK  ' if r[1] else 'FAIL'} {r[0]}: {r[2]} right, {r[4]:.0f}s", *(f"\n       {x}" for x in r[3]), flush=True)
    return r
with ThreadPoolExecutor(int(os.environ.get("JOBS", "9"))) as pool:
    for r in pool.map(one, names):
        took[r[0]] = round(r[4]); total += r[2]
        seen.keep(r[0], marks[r[0]], r[1])
        if not r[1]: again.append(r[0])
bad = 0
for n in again:
    r = one(n); bad += not r[1]; print("     it fails alone too" if not r[1] else "     it passes alone: UNSTEADY")
book.write_text(json.dumps(took, indent=1), encoding="utf8")
print(f"{len(names)} journeys, {total} right, {bad} failed, {len(again) - bad} unsteady, in {time.time() - t0:.0f}s"); sys.exit(bool(bad))
