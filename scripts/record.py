"""Records again how the made-up pieces of work go (crates/batriq-engine/src/compare.rs), after a change that was meant.
It plays every step twice, and keeps the new record only when both went the same way. What changed is told by kind: read it before keeping it.
    python scripts/record.py          shows what would change
    python scripts/record.py keep     keeps it
"""
import collections, gzip, json, os, pathlib, subprocess, sys, tempfile

TOP = pathlib.Path(__file__).resolve().parent.parent
OLD = TOP / "crates/batriq-engine/tests/golden/rooms.json.gz"
FIELDS = ("err", "asked", "state", "learned")


def play():
    with tempfile.TemporaryDirectory() as d:
        env = {**os.environ, "NOW": d, "CARGO_TERM_COLOR": "never"}
        done = subprocess.run(["cargo", "test", "-p", "batriq-engine", "--lib", "same_as"], cwd=TOP, env=env, capture_output=True, text=True, encoding="utf8", errors="replace")
        out = {}
        for f in pathlib.Path(d).glob("*.jsonl"):
            for line in f.read_text(encoding="utf8").splitlines():
                j = json.loads(line)
                out[j["n"], j["step"]] = j
        if not out:
            sys.exit((done.stderr or done.stdout)[-3000:])
        stands = [l for l in done.stdout.splitlines() if "nothing is waited for" in l]
        if stands:
            sys.exit("\n".join(["A task stands still:", *stands[:20]]))
        return out


def main():
    a, b = play(), play()
    differs = [k for k in set(a) | set(b) if k not in a or k not in b or any(a[k][f] != b[k][f] for f in FIELDS)]
    if differs:
        sys.exit(f"The two runs differ in {len(differs)} steps, such as {sorted(differs)[:5]}. Nothing was kept.")
    kinds, new = collections.Counter(), []
    for c in json.loads(gzip.decompress(OLD.read_bytes())):
        steps = []
        for n, s in enumerate(c["steps"]):
            now = a.get((c["n"], n))
            if now is None:
                kinds["steps that no longer fit"] += len(c["steps"]) - n
                break
            for f in FIELDS:
                kinds[f] += s.get(f) != now[f]
            steps.append({**s, **{f: now[f] for f in FIELDS}})
        new.append({**c, "steps": steps})
    print(sum(len(c["steps"]) for c in new), "steps in", len(new), "pieces of work. Changed:", {k: v for k, v in kinds.items() if v})
    if "keep" in sys.argv[1:]:
        text = json.dumps(new, ensure_ascii=False, separators=(",", ":"))
        OLD.write_bytes(gzip.compress(text.encode("utf8"), 9, mtime=0))
        print("kept")


main()
