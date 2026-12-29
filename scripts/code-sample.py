"""A made-up project for trying the editor. Usage: code-sample.py <source folder under .test-data> <new folder under .test-data>
It has two languages, a test of its own, a large file, a file that is not text, and a past in Git."""
import json, os, pathlib, shutil, sqlite3, subprocess, sys
def gone(d):
    # what Git keeps is read-only
    if os.path.isdir(d): shutil.rmtree(d, onerror=lambda f, p, _: (os.chmod(p, 0o700), f(p)))
at = pathlib.Path(".test-data"); src, to = at / sys.argv[1], at / sys.argv[2]
gone(to); shutil.copytree(src, to)
room = sqlite3.connect(to / "batriq.db").execute("select id from room limit 1").fetchone()[0]
out = to / "rooms" / room / "output"; shutil.rmtree(out, ignore_errors=True); (out / "src").mkdir(parents=True); (out / "test").mkdir()
put = lambda f, t: (out / f).write_text(t, encoding="utf8", newline="\n")
put("package.json", '{\n  "name": "tamr-store",\n  "type": "module",\n  "scripts": {\n    "start": "node src/main.js",\n    "test": "node --test"\n  }\n}\n')
put("src/cart.js", """// سلة متجر التمور: المجموع والضريبة والتوصيل
export const TAX = 0.15;
const DELIVERY = 25;

/** مجموع الأصناف قبل الضريبة. */
export function subtotal(items) {
  let sum = 0;
  for (const item of items) {
    sum += item.price * item.count;
  }
  return sum;
}

export function total(items, { city = "الرياض" } = {}) {
  const base = subtotal(items);
  const delivery = base > 200 ? 0 : DELIVERY;
  const tax = base * TAX;
  return { base, tax, delivery, all: base + tax + delivery, note: `التوصيل إلى ${city}` };
}
""")
put("src/main.js", """import { total } from "./cart.js";

const items = [
  { name: "سكري القصيم — علبة كيلو", price: 45, count: 2 },
  { name: "عجوة المدينة", price: 80, count: 1 },
];
const bill = total(items, { city: "جدة" });
for (const item of items) console.log(item.name, item.price * item.count);
console.log("المجموع", bill.all);
""")
put("test/cart.test.js", """import test from "node:test";
import assert from "node:assert";
import { subtotal, total } from "../src/cart.js";

test("المجموع قبل الضريبة", () => assert.equal(subtotal([{ price: 45, count: 2 }]), 90));
test("التوصيل مجاني فوق 200", () => assert.equal(total([{ price: 250, count: 1 }]).delivery, 0));
""")
put("total.py", "prices = [45, 45, 80]\n\ndef total(prices):\n    result = 0\n    for price in prices:\n        result += price\n    return result\n\nprint('المجموع', total(prices))\n")
put("style.css", ":root {\n  --brown: #6b4a2b;\n}\nbody {\n  color: var(--brown);\n  font-family: 'IBM Plex Sans Arabic', sans-serif;\n}\n")
put("اقرأني.md", "# متجر تمور النخلة\n\nمشروع **تجريبي** لمتجر تمور. شغّله بـ `npm start` ثم افتح http://localhost:8080 في المتصفح.\n\n- الأسعار بالريال، والضريبة 15%.\n- الاختبارات في مجلد `test`.\n")
put("data.json", json.dumps([{"id": i, "name": f"صنف رقم {i}", "price": 10 + i % 90, "tags": ["تمر", "date"]} for i in range(30000)], ensure_ascii=False, indent=1))
(out / "logo.bin").write_bytes(bytes(range(256)) * 8)
g = lambda *a: subprocess.run(["git", "-c", "user.name=Sample", "-c", "user.email=sample@example.test", *a], cwd=out, check=True, capture_output=True)
g("init", "-b", "main"); g("config", "user.name", "Sample"); g("config", "user.email", "sample@example.test"); g("config", "core.autocrlf", "false"); g("add", "."); g("commit", "-m", "أول نسخة من السلة")
put("style.css", (out / "style.css").read_text(encoding="utf8") + "h1 {\n  font-size: 28px;\n}\n"); g("commit", "-am", "عنوان أوضح")
f = to / "window.json"; j = json.loads(f.read_text(encoding="utf8")); j["last"] = {"path": "code", "room": room, "tab": 0, "settings": 0}; f.write_text(json.dumps(j, ensure_ascii=False), encoding="utf8")
print(out)
