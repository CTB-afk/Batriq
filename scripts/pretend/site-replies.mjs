// What the invented websites answer: the cafe members, a picture among the tasks, and one reply that first comes in the wrong form.
import { reply } from "./cafe.mjs";
let kept = null; const act = () => () => {};
export async function site(text, who) {
  if (text.startsWith("Overall request")) return { reply: "هذي الصورة.", draw: true };
  if (text.includes("لم يقبله التطبيق")) return { reply: kept };
  const got = await reply(text, { id: who, full: false, act });
  if (text.includes("أنت قائد هذا الطلب")) { const p = JSON.parse(got); p.goals.push({ member: "gemini", title: "صورة الواجهة", type: "image", covers: [], level: "full", why: "يرسم", check: ["الصورة واضحة"] }); return { reply: JSON.stringify(p) }; }
  if (text.includes("دورك الآن هذا الهدف") && text.includes("الناتج: الملف index.html")) return { reply: `<<<FILE index.html>>>\n<!DOCTYPE html><html lang="ar" dir="rtl"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>مقهى النخلة</title><link rel="stylesheet" href="style.css"></head><body><h1>مقهى النخلة</h1><button onclick="document.getElementById('l').textContent=MENU.join()">اعرض القائمة</button><p id="l"></p><p>للحجز: 0500000000</p><script src="menu.js"></script></body></html>\n<<<END>>>` };
  if (text.includes("دورك الآن هذا الهدف") && text.includes("الناتج: الملف design/reviews/choice.md")) return { reply: "<<<FILE design/reviews/choice.md>>>\nالفائز: option-2\nأوضح للقراءة على الجوال، ونأخذ ترتيب القائمة من الأول.\n<<<END>>>" };
  if (text.includes("دورك الآن هذا الهدف") && text.includes("الناتج: الملف design/design-system.json")) return { reply: `<<<FILE design/design-system.json>>>\n${JSON.stringify({ colors: { main: "#143d32" }, fonts: ["system-ui"], spacing: [8, 16], radius: 8 })}\n<<<END>>>` };
  if (text.includes("استخرج المتطلبات") && !kept) { kept = got; return { reply: "تمام، المتطلبات واضحة عندي." }; }
  return { reply: got };
}
