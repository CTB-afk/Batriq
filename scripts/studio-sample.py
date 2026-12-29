"""A made-up shop page for trying the studio. Usage: studio-sample.py <source folder under .test-data> <new folder under .test-data>
It has two pages, colours with names, a picture, repeated cards, and four faults a check should find."""
import json, os, pathlib, shutil, sqlite3, sys
def gone(d):
    if os.path.isdir(d): shutil.rmtree(d, onerror=lambda f, p, _: (os.chmod(p, 0o700), f(p)))
at = pathlib.Path(".test-data"); src, to = at / sys.argv[1], at / sys.argv[2]
gone(to); shutil.copytree(src, to)
room = sqlite3.connect(to / "batriq.db").execute("select id from room limit 1").fetchone()[0]
out = to / "rooms" / room / "output"; shutil.rmtree(out, ignore_errors=True); (out / "images").mkdir(parents=True)
put = lambda f, t: (out / f).write_text(t, encoding="utf8", newline="\n")
svg = lambda c: f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 150"><rect width="240" height="150" fill="#eadfcb"/><g fill="{c}"><ellipse cx="80" cy="88" rx="20" ry="32"/><ellipse cx="120" cy="80" rx="20" ry="34"/><ellipse cx="160" cy="88" rx="20" ry="32"/></g></svg>'
kinds = [("سكري القصيم", 45, "#b98a3c"), ("عجوة المدينة", 80, "#4a2f1d"), ("خلاص الأحساء", 38, "#a5692f")]
for i, (_, _, c) in enumerate(kinds): put(f"images/{i + 1}.svg", svg(c))
card = lambda i, n, p: f'''    <article class="card">
      <img src="images/{i + 1}.svg"{"" if i == 2 else f' alt="{n}"'}>
      <h3>{n}</h3>
      <p>{p} ريال للكيلو</p>
      <button class="add">أضف للسلة</button>
    </article>'''
head = lambda t: f'<!doctype html>\n<html lang="ar" dir="rtl">\n<head>\n<meta charset="utf-8">\n<meta name="viewport" content="width=device-width, initial-scale=1">\n<title>{t}</title>\n<link rel="stylesheet" href="style.css">\n</head>\n<body>\n<header>\n  <b class="brand">تمور النخلة</b>\n  <nav><a href="index.html">المتجر</a> <a href="about.html">من نحن</a></nav>\n</header>\n'
put("index.html", head("تمور النخلة") + f'''<main>
  <section class="hero">
    <h1>تمر من المزرعة إلى بابك</h1>
    <p class="faint">ثلاثة أصناف من موسم هذا العام، والتوصيل مجاني فوق 200 ريال.</p>
    <button class="buy">اطلب الآن</button>
  </section>
  <section class="cards">
{chr(10).join(card(i, n, p) for i, (n, p, _) in enumerate(kinds))}
  </section>
</main>
<footer><small>جميع الأسعار شاملة الضريبة.</small> <a class="x" href="#top">↑</a></footer>
</body>
</html>
''')
put("about.html", head("من نحن") + "<main>\n  <section class=\"hero\"><h1>من نحن</h1><p>متجر تجريبي لتمور ثلاث مناطق.</p></section>\n</main>\n</body>\n</html>\n")
put("style.css", """:root {
  --brown: #6b4a2b;
  --sand: #f6efe4;
  --gold: #b98a3c;
  --ink: #33241a;
}
* { box-sizing: border-box; }
body { margin: 0; background: var(--sand); color: var(--ink); font-family: "Segoe UI", Tahoma, sans-serif; }
header { display: flex; justify-content: space-between; align-items: center; padding: 18px 6vw; }
.brand { color: var(--brown); font-size: 22px; }
nav a { color: var(--brown); padding: 12px; display: inline-block; }
.hero { padding: 40px 6vw; }
h1 { font-size: clamp(28px, 4vw, 46px); margin: 0 0 12px; }
.faint { color: #b9a58c; font-size: 18px; }
.buy { background: var(--brown); color: #fff; border: 0; border-radius: 8px; padding: 12px 26px; font: inherit; }
.cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 20px; padding: 20px 6vw 50px; }
.card { background: #fff; border-radius: 12px; padding: 14px; }
.card img { width: 100%; border-radius: 8px; display: block; }
.card h3 { margin: 12px 0 4px; }
.card p { margin: 0 0 12px; color: var(--brown); }
.add { width: 100%; border: 1px solid var(--gold); background: transparent; color: var(--brown); border-radius: 8px; padding: 12px; font: inherit; }
footer { padding: 24px 6vw; }
small { font-size: 10px; }
""")
f = to / "window.json"; j = json.loads(f.read_text(encoding="utf8")); j["last"] = {"path": "studio", "room": room, "tab": 0, "settings": 0}; f.write_text(json.dumps(j, ensure_ascii=False), encoding="utf8")
print(out)
