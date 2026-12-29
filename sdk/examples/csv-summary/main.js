// Reads quotes and commas inside of them, and both kinds of digits.
function rows(text) {
  const out = [];
  let row = [], cell = "", quoted = false;
  const mark = (text.split("\n", 1)[0].match(/;/g) ?? []).length > (text.split("\n", 1)[0].match(/,/g) ?? []).length ? ";" : ",";
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quoted) {
      if (c === '"' && text[i + 1] === '"') { cell += '"'; i++; }
      else if (c === '"') quoted = false;
      else cell += c;
    } else if (c === '"') quoted = true;
    else if (c === mark) { row.push(cell); cell = ""; }
    else if (c === "\n") { row.push(cell); out.push(row); row = []; cell = ""; }
    else if (c !== "\r") cell += c;
  }
  if (cell || row.length) { row.push(cell); out.push(row); }
  return out.filter(r => r.some(x => x.trim()));
}
const number = s => {
  const t = s.trim().replace(/[٠-٩]/g, d => "٠١٢٣٤٥٦٧٨٩".indexOf(d)).replace(/٫/g, ".").replace(/[,٬\s]/g, "");
  return t !== "" && Number.isFinite(Number(t)) ? Number(t) : null;
};
const round = n => Math.round(n * 1e6) / 1e6;

batriq.tool("summary", async (args, host) => {
  const [head, ...body] = rows((await host.read(args.file)).replace(/^\ufeff/, ""));
  if (!head) throw new Error("the table is empty");
  const columns = head.map((name, i) => {
    const cells = body.map(r => r[i] ?? "").filter(x => x.trim());
    const l = cells.map(number);
    if (!l.length || l.includes(null)) return { name, filled: cells.length, different: new Set(cells).size };
    const total = l.reduce((a, b) => a + b, 0);
    return { name, filled: l.length, total: round(total), average: round(total / l.length), least: l.reduce((a, b) => Math.min(a, b)), most: l.reduce((a, b) => Math.max(a, b)) };
  });
  return { file: args.file, rows: body.length, columns };
});

batriq.tool("tables", async (args, host) => {
  const l = (await host.list()).filter(f => /\.csv$/i.test(f));
  return l.length ? l.join("\n") : "no CSV files";
});
