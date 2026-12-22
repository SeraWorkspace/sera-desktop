import { appendFileSync, existsSync, readFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";

const root = resolve(process.argv[2] ?? join("target", "criterion"));
const budget = Number(process.argv[3] ?? 0.25);
const read = (path) => JSON.parse(readFileSync(path, "utf8"));
const percent = (ratio) => `${ratio >= 0 ? "+" : ""}${(ratio * 100).toFixed(1)} %`;
const time = (ns) =>
    [
        [1e9, "s"],
        [1e6, "ms"],
        [1e3, "µs"],
    ]
        .map(([scale, unit]) => ns >= scale && `${(ns / scale).toFixed(2)} ${unit}`)
        .find(Boolean) ?? `${ns.toFixed(0)} ns`;

function* measured(folder) {
    for (const entry of readdirSync(folder, { withFileTypes: true }).filter((e) => e.isDirectory())) {
        const path = join(folder, entry.name);
        if (entry.name === "report") continue;
        if (existsSync(join(path, "new", "benchmark.json"))) yield path;
        else yield* measured(path);
    }
}

if (!existsSync(root)) {
    console.error(`no criterion results in ${root}`);
    process.exit(1);
}

const rows = [...measured(root)]
    .map((path) => {
        const id = read(join(path, "new", "benchmark.json")).full_id;
        const now = read(join(path, "new", "estimates.json")).mean.point_estimate;
        const change = join(path, "change", "estimates.json");
        const mean = existsSync(change) ? read(change).mean : null;
        return {
            id,
            now,
            change: mean?.point_estimate ?? null,
            floor: mean?.confidence_interval.lower_bound ?? null,
        };
    })
    .sort((a, b) => a.id.localeCompare(b.id));

const over = rows.filter((row) => row.floor !== null && row.floor > budget);

if (process.argv.includes("--over")) {
    console.log(over.map((row) => `^${row.id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}$`).join("|"));
    process.exit(0);
}
const compared = rows.filter((row) => row.change !== null);
const verdict = (row) => (row.change === null ? "new" : over.includes(row) ? "over budget" : "ok");
const lines = rows.map((row) => [row.id, time(row.now), row.change === null ? "" : percent(row.change), verdict(row)]);
const width = (i) => Math.max(...lines.map((line) => line[i].length));
lines.forEach((line) => console.log(line.map((cell, i) => cell.padEnd(width(i))).join("  ")));
console.log(`${rows.length} benchmarks, ${compared.length} compared, budget ${percent(budget)}, ${over.length} over`);

if (process.env.GITHUB_STEP_SUMMARY) {
    const table = [
        `### Performance budget ${percent(budget)}`,
        "",
        "| Benchmark | Time | Change | |",
        "| --- | ---: | ---: | --- |",
        ...lines.map((line) => `| ${line.join(" | ")} |`),
        "",
    ].join("\n");
    appendFileSync(process.env.GITHUB_STEP_SUMMARY, table);
}

if (over.length) {
    over.forEach((row) =>
        console.error(`${row.id} is ${percent(row.change)} slower, over the ${percent(budget)} budget`),
    );
    process.exit(1);
}
