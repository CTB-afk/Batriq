"""A made-up shop that is built with Node.js, for trying "get it ready to hand over". Usage: ship-sample.py <source folder under .test-data> <new folder under .test-data>
Its build fails on a fault in src/app.js. It holds a private file, a database, a package without a known licence, and is kept in Git."""
import json, os, pathlib, shutil, sqlite3, subprocess, sys
def gone(d):
    if os.path.isdir(d): shutil.rmtree(d, onerror=lambda f, p, _: (os.chmod(p, 0o700), f(p)))
at = pathlib.Path(".test-data"); src, to = at / sys.argv[1], at / sys.argv[2]
gone(to); shutil.copytree(src, to)
room = sqlite3.connect(to / "batriq.db").execute("select id from room limit 1").fetchone()[0]
out = to / "rooms" / room / "output"; gone(out); out.mkdir(parents=True)
def put(f, t): (out / f).parent.mkdir(parents=True, exist_ok=True); (out / f).write_text(t, encoding="utf8", newline="\n")
put("package.json", json.dumps({"name": "date-shop", "version": "1.0.0", "scripts": {"build": "node build.js", "test": "node --test"}, "dependencies": {"left-pad": "1"}}, indent=2) + "\n")
put("node_modules/left-pad/package.json", '{"name":"left-pad"}')
put("build.js", """const fs = require('fs')
const app = fs.readFileSync('src/app.js', 'utf8')
new Function(app)
if (app.includes('// slow')) Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 60000)
fs.mkdirSync('dist', { recursive: true })
fs.copyFileSync('src/index.html', 'dist/index.html')
fs.writeFileSync('dist/app.js', app)
""")
put("src/index.html", '<!doctype html>\n<html lang="ar" dir="rtl">\n<meta charset="utf-8">\n<meta name="viewport" content="width=device-width, initial-scale=1">\n<title>تمور النخلة</title>\n<h1>تمور النخلة</h1>\n<p id="p"></p>\n<script src="app.js"></script>\n</html>\n')
put("src/app.js", "const price = 45\ndocument.getElementById('p').textContent = price + ;\n")
put("price.test.js", "require('node:test')('the price is there', () => {})\n")
put(".gitignore", "node_modules\ndist\n")
put(".env", "SHOP=1\n"); put("store.db", "x")
git = lambda *a: subprocess.run(["git", "-c", "user.name=trial", "-c", "user.email=trial@example.invalid", *a], cwd=out, check=True, capture_output=True)
git("init", "-q", "-b", "main"); git("config", "user.name", "trial"); git("config", "user.email", "trial@example.invalid"); git("config", "core.autocrlf", "false"); git("add", "package.json", "build.js", ".gitignore", "price.test.js"); git("commit", "-q", "-m", "first")
