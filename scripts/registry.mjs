import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const METHOD = "chart_method";

export async function engine(vendor) {
    const scope = { window: {} };
    new Function("window", "document", readFileSync(resolve(vendor, "seraplot-web.js"), "utf8"))(scope.window);
    const wasm = scope.window.SeraplotWASM;
    await wasm({ module_or_path: readFileSync(resolve(vendor, "seraplot_bg.wasm")) });
    return wasm;
}

export async function registry(vendor) {
    const wasm = await engine(vendor);
    const read = (name, input) => JSON.parse(input === undefined ? wasm[name]() : wasm[name](JSON.stringify(input)));
    const families = read("chartVariants");
    const each = (pick) =>
        Object.fromEntries(
            Object.entries(families).map(([family, entry]) => [
                family,
                Object.fromEntries(entry.variants.map(({ key }) => [key, pick(family, key)])),
            ]),
        );
    return {
        version: wasm.version(),
        families,
        demos: each((family, variant) => wasm.demo(JSON.stringify({ family, variant }))),
        required: each((family, variant) => read("trueRequiredParams", { family, variant }) ?? []),
        docs: read("docs").filter((doc) => doc.category === METHOD),
        methods: read("chartMethods"),
        signatures: {},
        regions: read("mapRegions"),
    };
}

export async function write(vendor, target) {
    const dump = await registry(vendor);
    writeFileSync(target, `${JSON.stringify(dump)}\n`);
    return dump;
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
    const vendor = resolve(process.argv[2] ?? "ui/vendor");
    const target = resolve(process.argv[3] ?? "crates/core/src/chart/engine.json");
    const dump = await write(vendor, target);
    const variants = Object.values(dump.families).reduce((sum, entry) => sum + entry.variants.length, 0);
    console.log(
        `SeraPlot ${dump.version}: ${Object.keys(dump.families).length} families, ${variants} variants -> ${target}`,
    );
}
