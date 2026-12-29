"""Every test of the engine and the window, several files at a time. Usage: tests.py [words in a test file's name ...] ; JOBS=5 how many at once ; ALL=1 also what passed and has not changed since.
The slowest ones begin first, by how long they took the last time. A test that fails is run once more alone, and both are told: what passes only then is unsteady, not fine."""
import json, os, pathlib, re, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
from passed import Book, mark
sys.stdout.reconfigure(encoding="utf8")
root = pathlib.Path(__file__).resolve().parent.parent; os.chdir(root)
target, book = "target/look", root / ".test-data/test-times.json"
took = json.loads(book.read_text(encoding="utf8")) if book.exists() else {}
t0 = time.time()
b = subprocess.run(["cargo", "test", "--workspace", "--no-run", "--target-dir", target, "--message-format=json"], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf8", errors="replace")
files = []
for l in b.stdout.splitlines():
    m = json.loads(l) if l.startswith("{") else {}
    if m.get("reason") == "compiler-message" and m["message"]["level"] == "error": print(m["message"]["rendered"])
    if m.get("reason") == "compiler-artifact" and m.get("executable") and m["profile"]["test"]:
        where = pathlib.Path(m["manifest_path"]).parent
        files.append((f"{where.name}/{m['target']['name']}" + ("" if "test" in m["target"]["kind"] else " (inside)"), m["executable"], where))
if b.returncode: print(b.stderr[-3000:]); sys.exit(1)
print(f"built in {time.time() - t0:.0f}s, {len(files)} files of tests", flush=True)
if sys.argv[1:]: files = [f for f in files if any(w in f[0] for w in sys.argv[1:])]
# what a test may read while it runs, beside its own program
seen = Book(root / ".test-data/tests-passed.json"); parts = [root / x for x in ("scripts/pretend", "scripts/studio-sample.py", "scripts/mcp-notes.mjs", "scripts/keyed-services.mjs", "extension/manifest.json", "seed", "sdk", "extension/dist", "editors/vscode", "target/debug/BatriqLink.exe", "target/look/debug/examples/fake_member.exe")]
of = lambda f: mark(f[1], f[2] / "tests", f[2] / "data", *parts); marks = {f[0]: of(f) for f in files}; every = files
if not os.environ.get("ALL"): files = [f for f in files if not seen.same(f[0], marks[f[0]])]
print(f"{len(every) - len(files)} passed before and have not changed; {len(files)} to run", flush=True)
# it opens a real browser with the extension and waits for it: nothing else beside it
ALONE = "the_real_extension"
def run(f, *more):
    name, exe, where = f; t = time.time()
    env = os.environ | {"CARGO_MANIFEST_DIR": str(where)}
    r = subprocess.run([exe, *more], cwd=where, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf8", errors="replace")
    return name, r.returncode, r.stdout, time.time() - t
passed = 0; bad = []; t1 = time.time()
with ThreadPoolExecutor(int(os.environ.get("JOBS", "5"))) as pool:
    for f, (name, code, out, s) in zip(o := sorted(files, key=lambda f: -took.get(f[0], 60)), pool.map(lambda f: run(f, "--skip", ALONE), o)):
        took[name] = round(s, 1); passed += sum(map(int, re.findall(r"(\d+) passed", out)))
        if code: bad.append((f, out))
        if not name.endswith("/sites"): seen.keep(name, marks[name], not code)
        if s > 15 or code: print(("FAIL " if code else "OK   ") + f"{name} {s:.0f}s", flush=True)
sites = [f for f in files if f[0].endswith("/sites")]
if sites:
    name, code, out, s = run(sites[0], ALONE); passed += sum(map(int, re.findall(r"(\d+) passed", out)))
    print(("FAIL " if code else "OK   ") + f"{ALONE} {s:.0f}s")
    if code: bad.append((sites[0], out))
    seen.keep(name, marks[name], not any(f[0] == name for f, _ in bad))
left = 0
for f, out in bad:
    for t in sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", out, re.M))) or [""]:
        _, code, again, _ = run(f, *([t, "--exact"] if t else [])); left += 1
        print(f"--- {f[0]} {t}: " + ("fails alone too" if code else "passes alone: UNSTEADY"))
        L = (again if code else out).splitlines(); print("\n".join(x[:700] for i, l in enumerate(L) if "panicked" in l and (not t or t in l) for x in L[i:i + 4]))
book.write_text(json.dumps(took, indent=1), encoding="utf8")
print(f"{passed} passed, {left} failed; the tests took {time.time() - t1:.0f}s, all of it {time.time() - t0:.0f}s"); sys.exit(bool(left))
