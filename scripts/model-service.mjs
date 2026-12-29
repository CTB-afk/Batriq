// A made-up model service on this computer for trials: it lists models as Ollama and as OpenAI's kin do, and answers as the made-up members.
// node scripts/model-service.mjs <port>. Touching "<port>.off" in the folder it is started in makes it hang up, as a program that was closed does.
import { createServer } from "node:http"; import { existsSync, appendFileSync } from "node:fs"; import { answer } from "./pretend/fake-members.mjs";
const port = +process.argv[2], names = { Claude: "claude", ChatGPT: "chatgpt", Gemini: "gemini" };
createServer(async (q, r) => {
  if (existsSync(`${port}.off`)) return q.socket.destroy();
  let b = ""; for await (const c of q.setEncoding("utf8")) b += c;
  appendFileSync(`${port}.asked`, `${q.method} ${q.url} ${q.headers.authorization ? "key" : "-"}\n`);
  const j = b ? JSON.parse(b) : {}, tell = (x, code = 200) => { r.writeHead(code, { "content-type": "application/json" }); r.end(JSON.stringify(x)); };
  if (q.url === "/api/tags") return tell({ models: [{ name: "qwen-coder:7b" }, { name: "tiny:1b" }, { name: "small-embed:latest" }] });
  // it knows two words for a lion, and that they mean one thing
  if (q.url === "/api/embed") return tell({ embeddings: j.input.map((t) => [["ليث", "أسد"].some((w) => t.includes(w)) ? 3 : 0.2, ...Array(7).fill(0.2)]) });
  if (q.url === "/api/show") return tell({ capabilities: ["completion"], model_info: { "general.architecture": "qwen", "qwen.context_length": 131072 } });
  if (q.url === "/v1/models") return q.headers.authorization === "Bearer made-up" ? tell({ data: [...Array(40)].map((_, i) => ({ id: `lab/model-${i + 1}`, context_length: 65536, pricing: { prompt: "0.0000002", completion: "0.0000008" } })) }) : tell({ error: { message: "no such key" } }, 401);
  const text = j.messages.at(-1).content, t = typeof text === "string" ? text : text.find((x) => x.text).text;
  const who = Object.entries(names).find(([n]) => t.includes(`أنت ${n}`))?.[1] ?? "claude"; let a = await answer(t, who); let say = t.startsWith("أنت أداة إكمال كود") ? "return sum + 1;" : typeof a === "string" ? a : a.reply ?? JSON.stringify(a);
  // it draws nothing, so its plans hold no picture
  try { const p = JSON.parse(say); if (p.goals) { p.goals = p.goals.filter((g) => g.type !== "image"); say = JSON.stringify(p); } } catch {}
  await new Promise((f) => setTimeout(f, 250));
  if (q.url === "/api/chat") { for (let i = 0; i < say.length; i += 400) r.write(`${JSON.stringify({ message: { content: say.slice(i, i + 400) }, done: false })}\n`); return r.end(`${JSON.stringify({ message: { content: "" }, done: true, done_reason: "stop", prompt_eval_count: 1200, eval_count: 300 })}\n`); }
  r.write(`data: ${JSON.stringify({ choices: [{ delta: { content: say }, finish_reason: "stop" }] })}\n\n`); r.write(`data: ${JSON.stringify({ choices: [], usage: { prompt_tokens: 1200, completion_tokens: 300 } })}\n\n`); r.end("data: [DONE]\n\n");
}).listen(port, "127.0.0.1");
