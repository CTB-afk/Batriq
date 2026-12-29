"""Everything from the checks to the copies in dist, one after the other. `Check and build.cmd` starts it. What it found is in `result.txt`, short.
Usage: finish.py [check live journeys release pack try]"""
import os, pathlib, re, shutil, subprocess, sys, time, zipfile
sys.stdout.reconfigure(encoding="utf8")
root = pathlib.Path(__file__).resolve().parent.parent; os.chdir(root); td = root / ".test-data"
paper = open(root / "result.txt", "w", encoding="utf8")
def print(*a, flush=True, _p=print): _p(*a, flush=True); _p(*a, file=paper, flush=True)
def show(t): sys.stdout.write(t + "\n"); sys.stdout.flush()
BASH = r"C:\Program Files\Git\bin\bash.exe"; NPM = shutil.which("npm.cmd") or "npm.cmd"; NPX = shutil.which("npx.cmd") or "npx.cmd"
env = os.environ | {"PYTHONUTF8": "1", "BATRIQ_LUA": os.path.expandvars(r"%USERPROFILE%\.vscode\extensions\sumneko.lua-3.19.4-win32-x64\server\bin\lua-language-server.exe")}
T0 = time.time(); logs = td / "finish"; logs.mkdir(exist_ok=True)
def start(name, cmd, cwd=None, **more):
    show(f"... {name}")
    return name, subprocess.Popen(cmd, cwd=cwd, env=env | more, stdout=open(logs / f"{name}.txt", "wb"), stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL), time.time()
def end(x, must=True):
    name, p, t = x; code = p.wait(); out = (logs / f"{name}.txt").read_text(encoding="utf8", errors="replace"); L = [l for l in out.splitlines() if l.strip()]
    print(f"{'FAIL' if code else 'OK  '} {name} {time.time() - t:.0f}s" + (f": {L[-1][:150]}" if L else ""), flush=True)
    if code:
        bad = [l for l in L if re.search(r"FAIL|error|panicked|fails|UNSTEADY|Traceback", l)][:12] or L[-8:]
        print("\n".join("     " + l[:220] for l in bad), flush=True)
        if must: print("STOPPED"); sys.exit(1)
    return code
ps = lambda *a: ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", *a]
steps = sys.argv[1:] or ["check", "live", "journeys", "release", "pack", "try"]
def size(d): return sum(f.stat().st_size for r, _, l in os.walk(d) for f in map(pathlib.Path(r).joinpath, l) if f.exists()) / 2**30
def lighter(limit):
    """Cargo never deletes what it made before. Over the limit all of it goes, and the next build is a slow one, once."""
    if (g := size("target")) > limit:
        for d in pathlib.Path("target").iterdir(): shutil.rmtree(d, ignore_errors=True) if d.is_dir() else d.unlink(missing_ok=True)
        print(f"OK   target was {g:.0f} GB and is empty now")
if "check" in steps:
    lighter(60)
    while "try.py" in subprocess.run(["powershell", "-NoProfile", "-Command", "Get-CimInstance Win32_Process -Filter \"Name='python.exe'\" | % CommandLine"], capture_output=True, text=True, errors="replace").stdout: time.sleep(5)
    subprocess.run(["cargo", "fmt", "--all"], env=env)
    end(start("link", ["cargo", "build", "-q", "-p", "batriq-bridge"]))
    end(start("made-up", ["cargo", "build", "-q", "-p", "batriq-system", "--examples", "--target-dir", "target/look"]))
    a = [start("companion", ["cargo", "test", "-q", "--target-dir", "../target/companion-test"], "companion"), start("extension", [NPM, "test"], "extension"), start("types", [NPX, "tsc", "--noEmit"], "extension"), start("editor", ["node", "--test", "editors/vscode/args.test.js"])]
    end(start("clippy", ["cargo", "clippy", "-q", "--workspace", "--all-targets", "--target-dir", "target/look", "--", "-D", "warnings"]))
    for x in a: end(x)
    end(start("tests", [sys.executable, "scripts/tests.py"], JOBS="6"))
if "live" in steps:
    end(start("examples", ["cargo", "build", "-q", "-p", "batriq-system", "--examples", "--target-dir", "target/look"]))
    exe = root / "target/live/debug/Batriq.exe"
    end(start("live-new", [BASH, ".test-data/live.sh"], BATRIQ_VERSION="3.0.1")); shutil.copy(exe, td / "up/new.exe")
    end(start("live", [BASH, ".test-data/live.sh"]))
    end(start("phone-live", ["cargo", "build", "-q", "--features", "slint/mcp,slint/live-preview", "--target-dir", "../target/companion"], "companion", SLINT_EMIT_DEBUG_INFO="1", SLINT_LIVE_PREVIEW="1", CARGO_PROFILE_DEV_DEBUG="0"))
    for d in ("here", "packs"): shutil.rmtree(td / "up2" / d, ignore_errors=True)
    end(start("sample", [sys.executable, "scripts/update-sample.py", str(td / "up2"), str(exe), str(td / "up/new.exe"), str(root / "target/look/debug/examples/release.exe"), str(td / "up/key")]))
if "journeys" in steps: end(start("journeys", [sys.executable, "scripts/journeys.py"], JOBS="9"))
if "release" in steps:
    end(start("release", ps("scripts/build.ps1")))
    flags = "\x1f".join(f"--remap-path-prefix={a}={b}" for a, b in ((os.environ.get("CARGO_HOME") or os.path.expandvars(r"%USERPROFILE%\.cargo"), "cargo"), (root, "batriq")))
    end(start("phone", ["cargo", "build", "--release", "-q", "--target-dir", "../target/companion"], "companion", CARGO_ENCODED_RUSTFLAGS=flags))
dist = root / "dist"; before = td / "previous-setup"
if "pack" in steps:
    # what he made in the portable copy is his: it is put back
    dist.mkdir(exist_ok=True); his = dist / "Batriq/data"; kept = td / f"kept-data-{int(T0)}"
    if his.exists(): os.rename(his, kept)
    if (dist / "Batriq-Setup/Batriq-Setup.exe").exists():
        shutil.rmtree(before, ignore_errors=True); before.mkdir(); shutil.copy(dist / "Batriq-Setup/Batriq-Setup.exe", before)
    for n in ("Batriq", "Batriq-Setup", "Batriq-Demo"):
        if (dist / n).exists(): shutil.rmtree(dist / n)
    end(start("package", ps("scripts/package.ps1", "-To", r"dist\Batriq-Setup")))
    with zipfile.ZipFile(dist / "Batriq-Setup/Batriq-Portable.zip") as z: z.extractall(dist / "Batriq")
    inner = list((dist / "Batriq").iterdir())
    if len(inner) == 1 and inner[0].is_dir():
        os.rename(inner[0], dist / "inner"); (dist / "Batriq").rmdir(); os.rename(dist / "inner", dist / "Batriq")
    if kept.exists(): os.rename(kept, dist / "Batriq/data")
    demo = dist / "Batriq-Demo"; shutil.copytree(td / "demo-kit", demo); m = demo / "demo"
    shutil.copy("target/companion/release/BatriqCompanion.exe", m); (m / "members").mkdir(exist_ok=True); shutil.copy("target/look/debug/examples/fake_member.exe", m / "members")
    for f in demo.glob("*.md"): shutil.copy("docs/TRY_IT.md", f)
    print("OK  ", ", ".join(sorted(x.name for x in dist.iterdir())), "| exe there:", (dist / "Batriq/Batriq.exe").exists())
if "try" in steps:
    end(start("try-release", ps("scripts/try-release.ps1", "-From", r"dist\Batriq-Setup")), False)
    if (before / "Batriq-Setup.exe").exists(): end(start("try-upgrade", ps("scripts/try-upgrade.ps1", r".test-data\previous-setup\Batriq-Setup.exe", r"dist\Batriq-Setup", r".test-data\demo-kit\demo\data")), False)
    else: print("---- try-upgrade was not run: there is no earlier setup with this name")
print(f"FINISHED in {(time.time() - T0) / 60:.0f} min")
