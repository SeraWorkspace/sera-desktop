import { copyFileSync, existsSync, mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { write } from "./registry.mjs";

const source = resolve(process.argv[2] ?? "../Sera-workspace");
const vendor = resolve("ui", "vendor");
const book = readFileSync(join(source, "book.toml"), "utf8");
const bundle = book.match(/docs\/theme\/wasm\/(seraplot-web\.[\w.-]+\.js)/);

if (!bundle) {
    console.error(`no seraplot-web bundle referenced in ${join(source, "book.toml")}`);
    process.exit(1);
}

const pairs = [
    [join(source, "docs", "theme", "wasm", bundle[1]), join(vendor, "seraplot-web.js")],
    [join(source, "docs", "theme", "wasm", "seraplot_bg.wasm"), join(vendor, "seraplot_bg.wasm")],
];

mkdirSync(vendor, { recursive: true });
for (const [from, to] of pairs) {
    if (!existsSync(from)) {
        console.error(`missing ${from}`);
        process.exit(1);
    }
    copyFileSync(from, to);
    console.log(`${from} -> ${to}`);
}

const dump = await write(vendor, resolve("crates", "core", "src", "chart", "engine.json"));
console.log(`engine registry: SeraPlot ${dump.version}, ${Object.keys(dump.families).length} families`);
