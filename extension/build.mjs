// npm run build : checks and builds the extension into dist/, and the same page functions for the app's own browsers.
import { execFileSync } from "node:child_process";
import { cpSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
const here = path.dirname(fileURLToPath(import.meta.url)), at = (...p) => path.join(here, ...p);
rmSync(at("dist"), { recursive: true, force: true });
execFileSync(process.execPath, [at("node_modules/typescript/bin/tsc")], { cwd: here, stdio: "inherit" });
for (const f of ["manifest.json", "icon.png"]) cpSync(at(f), at("dist", f));
const js = readFileSync(at("dist/driver.js"), "utf8").replace(/^export (?=(async )?(function|const))/gm, "");
const names = [...js.matchAll(/^(?:async )?function (\w+)/gm)].map((m) => m[1]);
writeFileSync(at("../crates/batriq-runtime/src/page/site.js"), `(() => {\n${js.trim()}\nreturn { ${names.join(", ")} };\n})()\n`);
console.log("extension", JSON.parse(readFileSync(at("manifest.json"), "utf8")).version, "with", names.join(" "));
