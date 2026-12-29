"""A short film of the trial window as it is, from its own pictures: film.py <seconds> <to.mp4>. The port is SLINT_MCP_PORT, as for press.py. Needs ffmpeg."""
import base64, json, os, pathlib, shutil, subprocess, sys, tempfile, time, urllib.request
port = os.environ.get("SLINT_MCP_PORT", "9315"); url = f"http://127.0.0.1:{port}/mcp"
def ask(name, args):
    b = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}}).encode()
    r = urllib.request.Request(url, b, {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"})
    t = urllib.request.urlopen(r, timeout=20).read().decode("utf8")
    return json.loads(t if t.startswith("{") else next(l[5:] for l in t.splitlines() if l.startswith("data:")))["result"]["content"]
w = json.loads(ask("list_windows", {})[0]["text"])["windowHandles"][0]
d = pathlib.Path(tempfile.mkdtemp()); end = time.time() + float(sys.argv[1]); n = 0; at = []
while time.time() < end:
    p = next(c for c in ask("take_screenshot", {"windowHandle": w}) if c["type"] == "image")
    (d / f"{n:05}.png").write_bytes(base64.b64decode(p["data"])); at.append(time.time()); n += 1
# each picture stays as long as it truly did
with open(d / "l.txt", "w") as f:
    for i in range(n): f.write(f"file '{(d / f'{i:05}.png').as_posix()}'\nduration {(at[i + 1] - at[i]) if i + 1 < n else .1:.3f}\n")
r = subprocess.run([shutil.which("ffmpeg"), "-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", str(d / "l.txt"), "-vf", "fps=30,scale=trunc(iw/2)*2:-2", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "21", sys.argv[2]])
shutil.rmtree(d); print(f"{n} pictures, {n / float(sys.argv[1]):.1f} a second"); sys.exit(r.returncode)
