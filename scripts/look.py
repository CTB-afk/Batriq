"""Speaks to a window opened by scripts/look.sh. Usage: look.py <tool> [json arguments] [--png file]"""
import base64, json, sys, urllib.request
port = int(__import__("os").environ.get("LOOK_PORT", "9315"))
def ask(method, params, sid=None):
    h = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
    if sid: h["Mcp-Session-Id"] = sid
    r = urllib.request.Request(f"http://127.0.0.1:{port}/mcp", json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode(), h)
    with urllib.request.urlopen(r, timeout=20) as f:
        t = f.read().decode()
    if t.startswith("event") or t.startswith("data"):
        t = "".join(l[5:] for l in t.splitlines() if l.startswith("data:"))
    return json.loads(t)
def call(tool, a, png=None):
    r = ask("tools/call", {"name": tool, "arguments": a})
    if "error" in r: return r["error"]
    out = []
    for c in r["result"]["content"]:
        if c["type"] == "image":
            open(png or "look.png", "wb").write(base64.b64decode(c["data"])); out.append("picture")
        else: out.append(c["text"])
    return "\n".join(out)
if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf8")
    if sys.argv[1] == "tools": print(json.dumps(ask("tools/list", {}), ensure_ascii=False)[:6000])
    else:
        png = sys.argv[sys.argv.index("--png") + 1] if "--png" in sys.argv else None
        a = sys.argv[2] if len(sys.argv) > 2 and not sys.argv[2].startswith("--") else "{}"
        print(call(sys.argv[1], json.loads(a), png))
