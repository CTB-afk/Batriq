// Writes THIRD_PARTY_LICENSES.md: everything from others that goes into the app, whose it is, and the text of its licence. node scripts/licences.mjs
import { execFileSync } from "node:child_process"; import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs"; import path from "node:path"; import { fileURLToPath } from "node:url";
const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const m = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"], { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 }));
const pack = new Map(m.packages.map((p) => [p.id, p])), node = new Map(m.resolve.nodes.map((n) => [n.id, n])), own = new Set(m.workspace_members), seen = new Set();
const walk = (id) => { if (seen.has(id)) return; seen.add(id); for (const d of node.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) walk(d.pkg); }; // what is only for building or tests does not go out
[...own].filter((id) => ["batriq-desktop", "batriq-bridge"].includes(pack.get(id).name)).forEach(walk);
const all = [...seen].filter((id) => !own.has(id)).map((id) => pack.get(id)).sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
const texts = new Map(), bare = [];
const add = (t, who) => { const k = t.replace(/\r/g, "").trim(), s = k.replace(/\s+/g, " "); if (!texts.has(s)) texts.set(s, { text: k, who: [] }); texts.get(s).who.push(who); };
for (const p of all) {
  const dir = path.dirname(p.manifest_path), l = readdirSync(dir, { withFileTypes: true }).filter((f) => f.isFile() && /^(licen[sc]e|copying|notice|unlicense|copyright)/i.test(f.name)).map((f) => f.name), sub = path.join(dir, "LICENSES");
  if (existsSync(sub)) l.push(...readdirSync(sub).map((f) => path.join("LICENSES", f)));
  // of two licences to choose from, the first one it offers under MIT is enough; the rest are all given
  const mit = /MIT/.test(p.license ?? "") && /\bOR\b|\//.test(p.license) ? l.filter((f) => /mit/i.test(f)) : [];
  for (const f of mit.length ? mit : l.filter((f) => !/GPL/i.test(f))) add(readFileSync(path.join(dir, f), "utf8"), `${p.name} ${p.version}`);
  if (!l.length) bare.push(p);
}
const fonts = readdirSync(path.join(root, "desktop/ui/fonts")).filter((f) => /ofl|licen/i.test(f)); for (const f of fonts) add(readFileSync(path.join(root, "desktop/ui/fonts", f), "utf8"), "the fonts IBM Plex Sans Arabic and IBM Plex Mono");
const lic = (p) => (/Slint/.test(p.license ?? "") ? "Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0" : (p.license ?? p.license_file).replaceAll("|", "/"));
const out = `# What Batriq is made with

${all.length} libraries of others are part of the app. Made by \`node scripts/licences.mjs\` from what the build really uses.

- **Slint** is used under its Royalty-free licence 2.0, which asks that its name is shown: it is in Settings, under About.
- The skills in \`seed/\` belong to their authors: see \`seed/CREDITS.md\` and \`seed/LICENSES.txt\`.
- Claude, ChatGPT and Gemini are names of their owners. Batriq is not made by them, and does not include their programs.

| Library | Version | Licence | Where from |
|---|---|---|---|
${all.map((p) => `| ${p.name} | ${p.version} | ${lic(p)} | ${p.repository ?? `https://crates.io/crates/${p.name}`} |`).join("\n")}

${bare.length ? `These bring no licence file of their own; the licence they name in their package applies: ${bare.map((p) => `${p.name} (${lic(p)})`).join(", ")}.\n\n` : ""}# The texts

${[...texts.values()].map((t) => `## ${t.who.length > 6 ? `${t.who.slice(0, 6).join(", ")} and ${t.who.length - 6} more` : t.who.join(", ")}\n\n\`\`\`text\n${t.text}\n\`\`\`\n${t.who.length > 6 ? `\nAlso: ${t.who.slice(6).join(", ")}\n` : ""}`).join("\n")}`;
writeFileSync(path.join(root, "THIRD_PARTY_LICENSES.md"), out); console.log(`${all.length} libraries, ${texts.size} texts, ${bare.length} without a file, fonts: ${fonts.join(" ") || "NO LICENCE FILE"}`);
