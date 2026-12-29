// What made-up members answer. node scripts/pretend/fake-members.mjs : a question as JSON on each line, an answer on each line.
import { readFileSync } from "node:fs"; import { createInterface } from "node:readline"; import { pathToFileURL } from "node:url";
import { site } from "./site-replies.mjs"; import { drive } from "./drive-members.mjs";
// the second opinion on what its writer alone had checked: the cafe members do not know that question
const second = (t) => { const m = t.match(/أعد JSON فقط، بعنصر لكل متطلب من: (.+)/); if (!m || !t.includes("أنت مدقق الجودة المستقل")) return null; return { reply: JSON.stringify({ coverage: [...m[1].matchAll(/R(\d+)/g)].map((x) => ({ id: +x[1], ok: true, file: "index.html", note: "ظاهر في الصفحة", quote: x[1] === "1" ? "اعرض القائمة" : "للحجز: 0500000000", try: "" })) }) }; };
// asked from the editor: what stands in the shop of dates (scripts/code-sample.py), and changes for it
const edit = (f, ...l) => `<<<EDIT ${f}>>>\n${l.map(([w, a, b]) => `<<<WHY>>> ${w}\n<<<OLD>>>\n${a}\n<<<NEW>>>\n${b}`).join("\n")}\n<<<END>>>`;
const code = (t, who) => {
  if (!t.includes("صاحب المشروع في محرر الكود الآن")) return null;
  t = t.split("--- نهاية المحادثة ---").pop(); // what is asked now, not what was said before
  if (t.includes("رد زملاؤك بعدك")) return { reply: who === "claude" ? "أتفق مع Gemini في src/cart.js:16، وأضيف أن 200 تحتاج اسماً." : "لا جديد" };
  if (t.includes("<<<WAY ")) return { reply: `القيمة price وصلت نصاً، فصار الجمع لصقاً. هذا ظاهر في المخرجات، ومصدرها تخمين مني.\n\n<<<WAY حوّلها عند القراءة>>>\n${edit("src/main.js", ["السعر رقم من أول مكان", "for (const item of items) console.log(item.name, item.price * item.count);", "for (const item of items) console.log(item.name, Number(item.price) * item.count);"])}\n<<<WAY ارفض غير الأرقام>>>\n${edit("src/cart.js", ["توقف واضح بدل نتيجة غلط", "    sum += item.price * item.count;", '    if (typeof item.price !== "number") throw new TypeError("السعر لازم يكون رقماً");\n    sum += item.price * item.count;'])}` };
  if (t.includes("<<<OLD>>>")) return { reply: `أعطيت حد التوصيل المجاني اسماً، وحدّثت الاختبار، وأضفت ملاحظة في ملف جديد.\n\n${edit("src/cart.js", ["تعريف الحد باسمه", "const DELIVERY = 25;", "const DELIVERY = 25;\nexport const FREE_FROM = 200;"], ["الرقم 200 صار باسم", "  const delivery = base > 200 ? 0 : DELIVERY;", "  const delivery = base > FREE_FROM ? 0 : DELIVERY;"])}\n${edit("test/cart.test.js", ["اختبار عند الحد نفسه", 'test("التوصيل مجاني فوق 200", () => assert.equal(total([{ price: 250, count: 1 }]).delivery, 0));', 'test("التوصيل مجاني فوق 200", () => assert.equal(total([{ price: 250, count: 1 }]).delivery, 0));\ntest("عند 200 بالضبط يُحسب التوصيل", () => assert.equal(total([{ price: 200, count: 1 }]).delivery, 25));'])}\n<<<FILE docs/delivery.md>>>\n<<<WHY>>> شرح القاعدة لمن يجي بعدك\n# التوصيل\n\nمجاني فوق 200 ريال، و25 ريالاً لما دونها.\n<<<END>>>` };
  if (t.includes("راجع الكود المرفق")) return { reply: "src/cart.js:16 الحد 200 مكتوب رقماً بلا اسم، فلو تغيّر العرض لازم تدوّر عليه.\n\nsrc/cart.js:18 الناتج فيه كسور من الهللة. قرّبه لخانتين قبل العرض." };
  return { reply: "التوصيل مجاني إذا تجاوز المجموع 200 ريال، وإلا فهو 25 ريالاً. الشرط في src/cart.js:16 والقيمة في src/cart.js:3، ويستدعيها src/main.js:7." };
};
// notes from the studio on the page of studio-sample.py: a green button, the cards over the title, and what the check found
const shop = (t) => {
  if (!/ملاحظات على شكل الصفحة|لتطابق المرجع المرفق|على هذا المخطط الأولي/.test(t)) return null;
  const J = JSON.stringify, css = () => readFileSync(new URL("../studio-sample.py", import.meta.url), "utf8").match(/put\("style.css", """([^]*?)"""/)[1].replace(".buy { background: var(--brown); color: #fff; border: 0; border-radius: 8px; padding: 12px 26px;", ".buy { background: #2e6b4a; color: #fff; border: 0; border-radius: 8px; padding: 18px 40px;").replace("color: #b9a58c", "color: #6f5a43").replace("small { font-size: 10px; }", "small { font-size: 13px; }");
  if (t.includes("استخرج المتطلبات")) return { reply: J({ requirements: [{ text: "الزر أكبر وأخضر", from: "user" }], decisions: [], agreed: [], disputes: [] }) };
  if (t.includes("أنت قائد هذا الطلب")) return { reply: J({ summary: "تعديل الزر كما في الملاحظة", goals: [{ member: "gemini", title: "شكل الزر", type: "file", file: "style.css", covers: [1], level: "light", why: "تنسيق", check: ["الزر أخضر وأكبر"] }] }) };
  if (t.includes("دورك الآن هذا الهدف")) return { reply: `<<<FILE style.css>>>\n${css()}\n<<<END>>>\nكبّرت الزر ولوّنته أخضر.` };
  if (t.includes("قارن النواتج")) return { reply: J({ complete: true, summary: "الزر صار أخضر وأكبر، والباقي كما هو.", coverage: [{ id: 1, ok: true, file: "style.css", quote: "#2e6b4a", note: "لون الزر", try: "افتح الصفحة وشف الزر" }], broken: [], missing: [], remember: [], lessons: [], skill: null }) };
  return null;
};
// asked for something an added tool does: it is asked for, and what comes back (or does not) is told
const tool = (t) => {
  if (!t.includes("<tools>")) return null;
  const last = (w) => t.lastIndexOf(w), count = last("كم كلمة"), note = last("سجّل ملاحظة"), report = last("اكتب تقرير الكلمات");
  if (Math.max(count, note, report) < 0) return null;
  if (t.includes("وهذه نتائجها")) return { reply: t.includes("ما نجحت") ? "ما حصّلت الأداة، فكمّلت بدونها: النص قصير تقريباً." : "وصلتني نتيجة الأداة، وهذا جوابي عليها." };
  const [at, args] = count > note && count > report ? ["word-counter/words", { file: "menu.md" }] : note > report ? [(t.match(/- ([\w-]+)\/add_note/) ?? [])[1] + "/add_note", { text: "سعر السكري 45" }] : ["word-counter/report", { files: ["menu.md"], to: "words.md" }];
  return t.includes(`- ${at}`) ? { reply: `أحتاج أداة.\n<<<TOOL ${at}>>>\n${JSON.stringify(args)}\n<<<END>>>` } : { reply: "الأداة هذي مو متاحة لي الآن، فجاوبت بدونها." };
};
export const answer = async (text, who) => drive(text) ?? tool(text) ?? second(text) ?? code(text, who) ?? shop(text) ?? site(text, who);
if (import.meta.url === pathToFileURL(process.argv[1]).href) for await (const l of createInterface({ input: process.stdin })) {
  const { who, text } = JSON.parse(l); let a = await answer(text, who);
  // --once: a process for each question, which cannot remember that its first list was meant to be refused
  if (process.argv.includes("--once") && text.includes("استخرج المتطلبات")) a = await answer(text, who);
  process.stdout.write(`${JSON.stringify(a)}\n`);
}
