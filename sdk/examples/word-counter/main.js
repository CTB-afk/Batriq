// Everything an add-on can do is in `batriq` and `host`. There is no internet here, no Node, and no file but what `host` hands over.
const count = text => {
  const words = text.match(/[\p{L}\p{N}]+(?:['’ـ-][\p{L}\p{N}]+)*/gu) ?? [];
  const sentences = text.split(/[.!?؟。\n]+/).filter(s => /[\p{L}\p{N}]/u.test(s));
  return { words: words.length, sentences: sentences.length, minutes: Math.max(1, Math.round(words.length / 200)) };
};

batriq.tool("words", async (args, host) => {
  if (typeof args.file !== "string") throw new Error("file is missing");
  return { file: args.file, ...count(await host.read(args.file)) };
});

batriq.tool("report", async (args, host) => {
  if (!Array.isArray(args.files) || typeof args.to !== "string") throw new Error("files and to are missing");
  const rows = [];
  for (const file of args.files.slice(0, 50)) {
    const n = count(await host.read(file));
    rows.push(`| ${file} | ${n.words} | ${n.sentences} | ${n.minutes} |`);
  }
  await host.write(args.to, ["| الملف | الكلمات | الجمل | دقائق القراءة |", "|---|---|---|---|", ...rows, ""].join("\n"));
  return `كُتب التقرير في ${args.to} عن ${rows.length} من الملفات`;
});
