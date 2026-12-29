// What made-up members answer when a project is handed over whole: an app for appointments, a tool without a window, and a report. Nothing here is a real order.
const J = JSON.stringify;
const FORM = '<label>الاسم <input id="name" autocomplete="off"></label><label>الوقت <select id="time"><option>10:00</option><option>11:00</option><option>12:00</option></select></label><button id="book">احجز</button><p id="told" role="status"></p><h2>الحجوزات</h2><p id="none">ما فيه حجوزات</p><ul id="list"></ul>';
const APP = (taken) => `<!DOCTYPE html>
<html lang="ar" dir="rtl"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>مواعيد الصالون</title><link rel="stylesheet" href="style.css"></head>
<body><main><h1>مواعيد الصالون</h1>${FORM}</main>
<script>
const $ = (id) => document.getElementById(id), KEY = "appointments";
const read = () => { try { return JSON.parse(localStorage.getItem(KEY)) || []; } catch { return []; } };
const keep = (l) => { localStorage.setItem(KEY, JSON.stringify(l)); draw(); };
function draw() {
  const l = read(); $("list").replaceChildren(); $("none").hidden = l.length > 0;
  for (const x of l) {
    const li = document.createElement("li"), b = document.createElement("button");
    li.textContent = x.name + " في " + x.time + " "; b.textContent = "إلغاء"; b.ariaLabel = "إلغاء موعد " + x.name;
    b.onclick = () => { if (confirm("تلغي موعد " + x.name + "؟")) { keep(read().filter((y) => y.time !== x.time)); $("told").textContent = "أُلغي الموعد"; } };
    li.append(b); $("list").append(li);
  }
}
$("book").onclick = () => {
  const name = $("name").value.trim(), time = $("time").value;
  if (!name) { $("told").textContent = "اكتب الاسم أولاً"; return; }
${taken ? '  if (read().some((x) => x.time === time)) { $("told").textContent = "هذا الوقت محجوز"; return; }\n' : ""}  keep([...read(), { name, time }]); $("told").textContent = "تم الحجز";
};
draw();
</script></body></html>`;
const CSS = ":root { --ink: #1f1d1a; --paper: #faf8f4; --accent: #7a3e1d; }\nbody { margin: 0; background: var(--paper); color: var(--ink); font: 17px/1.7 Tahoma, sans-serif; }\nmain { max-width: 640px; margin: 0 auto; padding: 24px; }\nlabel { display: block; margin: 12px 0; }\ninput, select, button { font: inherit; min-height: 44px; padding: 8px 14px; }\n#book { background: var(--accent); color: #fff; border: 0; border-radius: 8px; }";
const CONTACT = '<!DOCTYPE html>\n<html lang="ar" dir="rtl"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>تواصل</title><link rel="stylesheet" href="style.css"></head><body><main><h1>تواصل معنا</h1><p>الدوام: 9 صباحاً إلى 9 مساءً</p><a href="index.html">المواعيد</a></main></body></html>';
const TOOL = `"""Turns a CSV file into JSON. Usage: convert.py in.csv out.json"""
import csv, json, os, sys


def main(args):
    if "--help" in args or "-h" in args:
        print("usage: convert.py in.csv out.json")
        print("exit codes: 0 done, 2 wrong use, 3 damaged input")
        return 0
    if len(args) != 2:
        print("usage: convert.py in.csv out.json", file=sys.stderr)
        return 2
    try:
        with open(args[0], encoding="utf-8-sig", newline="") as f:
            rows = list(csv.reader(f))
    except (OSError, UnicodeDecodeError) as e:
        print(f"cannot read {args[0]}: {type(e).__name__}", file=sys.stderr)
        return 3
    if not rows:
        print("the file is empty", file=sys.stderr)
        return 3
    head, out = rows[0], []
    for n, row in enumerate(rows[1:], 2):
        if len(row) != len(head):
            print(f"line {n}: {len(row)} values, {len(head)} expected", file=sys.stderr)
            return 3
        out.append(dict(zip(head, row)))
    with open(args[1] + ".part", "w", encoding="utf-8") as f:
        json.dump(out, f, ensure_ascii=False, indent=2)
    os.replace(args[1] + ".part", args[1])
    print(f"{len(out)} rows")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))`;
const READ = "# convert.py\n\nيحوّل ملف CSV إلى JSON.\n\n## الاستخدام\n\n```\npython convert.py in.csv out.json\n```\n\n## رموز الخروج\n\n- 0 اكتمل\n- 2 استخدام خاطئ\n- 3 ملف تالف، ولا يُكتب ناتج";
const PAPER = '<!DOCTYPE html>\n<html lang="ar" dir="rtl"><head><meta charset="utf-8"><title>تقرير استهلاك المياه</title><style>body{font:16px/1.8 Tahoma,sans-serif;max-width:720px;margin:0 auto;padding:32px}table{border-collapse:collapse}td,th{border:1px solid #999;padding:6px 12px}@media print{h2{break-after:avoid}}</style></head><body><h1>استهلاك المياه في المنزل</h1><p>أرقام هذا التقرير أمثلة للتجربة، وليست قياساً حقيقياً.</p><h2>الملخص</h2><p>الاستحمام أكبر باب، وتقصيره دقيقتين يوفّر أكثر من أي تغيير آخر.</p><h2>الأرقام</h2><table><tr><th>الباب</th><th>لتر في اليوم</th></tr><tr><td>الاستحمام</td><td>90</td></tr><tr><td>المطبخ</td><td>40</td></tr></table><h2>التوصيات</h2><p>ابدأ بالاستحمام، ثم راقب التسريب.</p><h2>المصادر</h2><p>بيانات تجربة من صاحب المشروع.</p></body></html>';
const req = (text, from = "user", why = "") => ({ text, from, ...(from === "user" ? { said: text } : { why }) });
const file = (member, title, f, covers, check) => ({ member, title, type: "file", file: f, covers, level: "full", why: "", check: [check] });
const WORKS = {
  app: {
    is: /تطبيق مواعيد/,
    spec: {
      requirements: [req("حجز موعد في التطبيق"), req("منع تعارض موعدين في الوقت نفسه"), req("إلغاء موعد"), req("صفحة تواصل فيها الدوام", "team", "الزائر يحتاج وقت الدوام قبل أن يحجز")],
      decisions: ["المواعيد كل ساعة، لأنها أبسط، ويسهل تغييرها"],
      handover: {
        aim: { goal: "حجز مواعيد صالون بلا اتصال", audience: "زبائن الصالون وموظف الاستقبال", problem: "تعارض المواعيد المكتوبة باليد", results: ["حجز في أقل من دقيقة"], platforms: "المتصفح على الجوال والكمبيوتر", language: "العربية", limits: ["بلا حسابات"], data: "محفوظة في المتصفح", links: [] },
        kinds: ["app"], offers: ["تذكير برسالة قبل الموعد"],
        open: [{ text: "ساعات الدوام الحقيقية للصالون؟", options: ["9 صباحاً إلى 9 مساءً", "غيرها"], why: "معلومة عن عملك لا نعرفها", must: "real", covers: [4] }, { text: "أين يُنشر التطبيق؟", options: ["لا ننشر الآن"], why: "النشر قرارك", must: "publish", covers: [] }],
        list: [
          { role: "زبون", path: "يحجز موعداً ويجده بعد إعادة الفتح", screen: "المواعيد", at: "index.html", input: "اسم ووقت", result: "الموعد في القائمة", fails: "اسم فارغ", covers: [1], walk: [["see", "", "ما فيه حجوزات"], ["fill", "الاسم", "سارة"], ["pick", "الوقت", "11:00"], ["press", "احجز"], ["see", "", "تم الحجز"], ["reopen"], ["see", "", "سارة في 11:00"]] },
          { role: "زبون", path: "لا يحجز وقتاً محجوزاً", screen: "المواعيد", at: "index.html", input: "الوقت نفسه", result: "رسالة واضحة", fails: "حجزان في وقت واحد", covers: [2], walk: [["fill", "الاسم", "سارة"], ["press", "احجز"], ["see", "", "تم الحجز"], ["fill", "الاسم", "نورة"], ["press", "احجز"], ["see", "", "هذا الوقت محجوز"], ["not", "", "نورة في"]] },
          { role: "موظف", path: "يلغي موعداً", screen: "المواعيد", at: "index.html", input: "موعد موجود", result: "يختفي من القائمة", fails: "", covers: [3], walk: [["fill", "الاسم", "سارة"], ["press", "احجز"], ["press", "إلغاء موعد سارة"], ["see", "", "أُلغي الموعد"], ["not", "", "سارة في"]] },
          { role: "زبون", path: "ينبّه على الاسم الفارغ", screen: "المواعيد", at: "index.html", input: "بلا اسم", result: "رسالة", fails: "", covers: [1], walk: [["press", "احجز"], ["see", "", "اكتب الاسم أولاً"]] },
          { role: "زبون", path: "يعرف الدوام", screen: "تواصل", at: "contact.html", input: "", result: "الدوام ظاهر", fails: "", covers: [4], walk: [["see", "", "الدوام"]] },
        ],
        out: [{ path: "لوحة إدارة", why: "ما طلبتها" }],
        screens: [{ name: "المواعيد", file: "index.html", from: ["البداية", "تواصل"], states: ["فارغ", "نجاح", "خطأ"] }, { name: "تواصل", file: "contact.html", from: ["المواعيد"], states: ["جاهز"] }],
        style: { mood: "هادئ ودافئ", colors: ["الحبر #1f1d1a", "الورق #faf8f4", "البني #7a3e1d"], font: "Tahoma", space: "8 و16 و24", corners: "8", icons: "بلا أيقونات", motion: "بلا حركة", why: "يناسب صالوناً" },
      },
    },
    goals: [file("claude", "صفحة المواعيد", "index.html", [1, 2, 3], "الحجز والمنع والإلغاء تعمل"), file("chatgpt", "الأنماط المشتركة", "style.css", [1], "ألوان واضحة"), file("gemini", "صفحة التواصل", "contact.html", [4], "الدوام ظاهر")],
    // the first version forgets that a time may be taken: only the walk finds it
    files: (f, again) => ({ "index.html": APP(again), "style.css": CSS, "contact.html": CONTACT })[f],
    proof: { 1: ["index.html", "تم الحجز"], 2: ["index.html", "keep([...read(), { name, time }])"], 3: ["index.html", "أُلغي الموعد"], 4: ["contact.html", "الدوام: 9 صباحاً إلى 9 مساءً"] },
  },
  cli: {
    is: /أداة سطر أوامر/,
    spec: {
      requirements: [req("أداة سطر أوامر تحوّل CSV إلى JSON"), req("ترفض البيانات التالفة برسالة"), req("تعليمات استخدام", "team", "بدونها لا يعرف أحد كيف يشغّلها")],
      decisions: ["Python بمكتباته فقط، حتى تعمل بلا تثبيت"],
      handover: {
        aim: { goal: "تحويل ملفات CSV إلى JSON", audience: "من يعمل على الطرفية", problem: "النسخ اليدوي", results: ["ملف JSON صحيح"], platforms: "أي نظام فيه Python 3", language: "الإنجليزية في الطرفية", limits: ["بلا واجهة"], data: "ملفات محلية", links: [] },
        kinds: ["cli", "data"], offers: ["دعم Excel"], open: [],
        list: [
          { role: "مستخدم الطرفية", path: "يحوّل ملفاً سليماً", at: "convert.py", input: "CSV سليم", result: "JSON مطابق", covers: [1], walk: [["write", "in.csv", "name,city\nسارة,الرياض\n"], ["run", "convert.py", "in.csv out.json"], ["code", "", "0"], ["same", "out.json", '[{"name":"سارة","city":"الرياض"}]'], ["twice"]] },
          { role: "مستخدم الطرفية", path: "يرفض ملفاً تالفاً ولا يكتب ناتجاً", at: "convert.py", input: "سطر ناقص", result: "رسالة ورمز 3", covers: [2], walk: [["write", "bad.csv", "name,city\nسارة\n"], ["run", "convert.py", "bad.csv out.json"], ["code", "", "3"], ["says", "", "line 2"]] },
          { role: "مستخدم الطرفية", path: "يعرض المساعدة", at: "convert.py", input: "--help", result: "طريقة الاستخدام", covers: [3], walk: [["run", "convert.py", "--help"], ["code", "", "0"], ["says", "", "usage"]] },
        ],
        out: [{ path: "واجهة رسومية", why: "أداة طرفية لا تحتاجها" }],
      },
    },
    goals: [file("chatgpt", "أداة التحويل", "convert.py", [1, 2], "تحوّل السليم وترفض التالف"), file("claude", "طريقة الاستخدام", "README.md", [3], "الأوامر ورموز الخروج")],
    files: (f) => ({ "convert.py": TOOL, "README.md": READ })[f],
    proof: { 1: ["convert.py", "json.dump(out, f"], 2: ["convert.py", "values, {len(head)} expected"], 3: ["README.md", "رموز الخروج"] },
  },
  paper: {
    is: /تقرير عن استهلاك/,
    spec: {
      requirements: [req("تقرير عن استهلاك المياه في المنزل"), req("توصيات واضحة", "team", "تقرير بلا توصية لا يفيد قارئه"), req("قابل للتصدير")],
      decisions: ["صفحة واحدة تُطبع PDF"],
      handover: {
        aim: { goal: "فهم أين يذهب الماء", audience: "صاحب المنزل", problem: "فاتورة عالية", results: ["قرار واحد يبدأ به"], platforms: "PDF وصفحة", language: "العربية", limits: ["أرقام التجربة ليست قياساً"], data: "أمثلة", links: [] },
        kinds: ["paper"], offers: ["رسم بياني شهري"], open: [],
        list: [
          { role: "القارئ", path: "يجد الملخص والأرقام والتوصيات", at: "report.html", input: "", result: "الأجزاء كلها", covers: [1, 2], walk: [["has", "report.html", "الملخص"], ["has", "report.html", "التوصيات"], ["has", "report.html", "المصادر"], ["order", "report.html"]] },
          { role: "صاحب المنزل", path: "يصدّره PDF", at: "report.html", input: "", result: "ملف PDF", covers: [3], walk: [["pdf", "report.html"]] },
        ],
        out: [{ path: "أرقام حقيقية", why: "ما أعطيتنا قياسات، فكتبنا أنها أمثلة" }],
        style: { mood: "رسمي وواضح", colors: ["أسود على أبيض"], font: "Tahoma", space: "واسعة", corners: "", icons: "", motion: "", why: "يُطبع" },
      },
    },
    goals: [file("claude", "التقرير", "report.html", [1, 2, 3], "الأجزاء كاملة")],
    // asked for a cover, he is given its place: nobody here can draw it
    files: (f, again, t) => ({ "report.html": /صورة الغلاف/.test(t) ? PAPER.replace("</h1>", '</h1><img src="cover.png" alt="غلاف التقرير" width="320" height="160">') : PAPER })[f],
    proof: { 1: ["report.html", "استهلاك المياه في المنزل"], 2: ["report.html", "ابدأ بالاستحمام"], 3: ["report.html", "@media print"] },
  },
};
export const drive = (t) => {
  if (!t.includes("سلّمكم صاحب المشروع هذا العمل كاملاً")) return null;
  const w = Object.values(WORKS).find((w) => w.is.test(t));
  if (!w) return null;
  const reply = (x) => ({ reply: typeof x === "string" ? x : J(x) });
  if (t.includes("استخرج المتطلبات")) {
    // asked the first time, one thing its kind needs is forgotten
    const h = w.spec.handover, less = w === WORKS.app && !t.includes("قائمتك السابقة ينقصها");
    return reply({ ...w.spec, agreed: [], disputes: [], handover: less ? { ...h, list: h.list.map((l) => ({ ...l, fails: "", walk: l.walk.filter((m) => m[0] !== "reopen" && m[0] !== "not") })) } : h });
  }
  if (t.includes("أنت قائد هذا الطلب")) return reply({ summary: "تستلم العمل مجرّباً، مع ما تركناه وسببه.", goals: w.goals, answers: ["claude", "chatgpt", "gemini"].map((to) => ({ to, text: "أخذت به." })) });
  if (t.includes("دورك الآن هذا الهدف")) {
    const f = (t.match(/الناتج: الملف (\S+)/) ?? [])[1], body = w.files(f, t.includes("هذا الوقت محجوز") && /إصلاح ما فشل/.test(t), t);
    if (body) return reply(`<<<FILE ${f}>>>\n${body}\n<<<END>>>\nكتبته كما اتفقنا.`);
  }
  const has = (id) => !(w === WORKS.app && id === 4 && !t.includes("### contact.html") && !t.includes("contact.html (") && !/contact\.html موجود/.test(t));
  const proof = (id) => (has(id) ? { id, ok: true, file: w.proof[id][0], quote: w.proof[id][1], note: "موجود في الملف", try: "" } : { id, ok: false, file: "", quote: "", note: "الصفحة ما انكتبت، تنتظر قرارك", try: "" });
  const second = t.match(/أعد JSON فقط، بعنصر لكل متطلب من: (.+)/);
  if (t.includes("أنت مدقق الجودة المستقل") && second) return reply({ coverage: [...second[1].matchAll(/R(\d+)/g)].map((x) => proof(+x[1])) });
  if (t.includes("قارن النواتج")) {
    const coverage = Object.keys(w.proof).map((id) => proof(+id));
    return reply({ complete: coverage.every((c) => c.ok), summary: "اكتمل المطلوب كما في القائمة، وما لم يكتمل مذكور عندك.", coverage, broken: [], missing: [], remember: [], lessons: [], skill: null });
  }
  return null;
};
