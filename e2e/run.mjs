import { execFileSync, spawn } from "node:child_process";
import {
    copyFileSync,
    existsSync,
    mkdirSync,
    readdirSync,
    readFileSync,
    rmSync,
    statSync,
    writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { dirname, extname, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

const root = resolve(import.meta.dirname, "..");
const out = resolve(root, "target", "e2e");
const port = Number(process.env.E2E_PORT ?? 4173);
const harness =
    process.env.HARNESS ??
    resolve(root, "target", "debug", "examples", process.platform === "win32" ? "harness.exe" : "harness");
const fixture = resolve(root, "e2e", "fixtures", "sales.csv");
const notebook = resolve(out, "review.ipynb");
const REGISTRY = [
    "import json, seraplot as sp",
    "native = getattr(sp, '_chart_variants_json', None)",
    "print(native() if native else json.dumps(sp.chart_variants()))",
].join("; ");
const exports = [
    ["png", 1000],
    ["svg", 500],
    ["pdf", 500],
    ["html", 500],
];

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
copyFileSync(resolve(root, "e2e", "fixtures", "review.ipynb"), notebook);
copyFileSync(fixture, resolve(out, "sales.csv"));
const addon = resolve(out, "config", "plugins", "tuned");
mkdirSync(addon, { recursive: true });
writeFileSync(
    resolve(addon, "plugin.json"),
    JSON.stringify({
        id: "tuned",
        name: "Tuned",
        version: "1.0.0",
        api: "^2",
        capabilities: ["files", "network"],
        settings: [
            { key: "factor", title: "Factor", type: "number", default: 2, min: 1, max: 10 },
            { key: "unit", title: "Unit", type: "enum", options: ["km", "mi"] },
            { key: "accent", title: "Accent", type: "color", default: "#336699" },
        ],
        transforms: [{ function: "scale", title: 'table.scale("column")' }],
        contributes: {
            columnActions: [{ title: "Scale by the factor", transform: "scale", kinds: ["numeric"] }],
            snippets: [{ title: "Peek at the frame", code: "frame.head()" }],
            detectors: [{ title: "Units watch", function: "units" }],
        },
    }),
);
writeFileSync(
    resolve(addon, "main.rhai"),
    [
        'fn scale(name) { this.map(name, |v| v * setting("factor")); }',
        "fn units(table) {",
        '    if !table.columns.contains("units") { return []; }',
        '    let found = #{ statement: "`units` is watched by a plugin", score: 0.99 };',
        '    found.columns = ["units"];',
        "    found.rows = [0, 1];",
        "    [found]",
        "}",
    ].join("\n"),
);
const shared = resolve(out, "shared-plugin");
mkdirSync(shared, { recursive: true });
writeFileSync(
    resolve(shared, "plugin.json"),
    JSON.stringify({
        id: "shared",
        name: "Shared lines",
        version: "1.0.0",
        api: "^2",
        capabilities: ["network"],
        commands: [{ function: "tidy", title: "Tidy shared lines" }],
    }),
);
writeFileSync(resolve(shared, "main.rhai"), 'fn tidy() { this.lower("region"); }\n');

const server = spawn(
    harness,
    ["--port", String(port), "--ui", "ui", "--shim", "e2e/harness.js", "--config", resolve(out, "config")],
    { cwd: root, stdio: "inherit" },
);

const until = async (check, what, timeout = 30000) => {
    const started = Date.now();
    while (Date.now() - started < timeout) {
        if (await check()) return;
        await new Promise((done) => setTimeout(done, 200));
    }
    throw new Error(`timed out waiting for ${what}`);
};

const steps = [
    [
        "the shell starts",
        async (page) => {
            const home = `http://127.0.0.1:${port}/index.html`;
            await until(
                () =>
                    fetch(home).then(
                        (r) => r.ok,
                        () => false,
                    ),
                "the harness to listen",
            );
            await page.goto(home);
            await page.waitForFunction(() => document.querySelector("#toolbar")?.childElementCount > 0);
        },
    ],
    [
        "a file opens from the Open button",
        async (page) => {
            await page.evaluate((path) => window.harness.answers.open.push(path), fixture);
            await page.click("#toolbar button:has-text('Open')");
            await page.waitForSelector("text=sales.csv");
            await until(async () => (await page.locator("#table .grid-row").count()) > 3, "the grid rows");
        },
    ],
    [
        "the inspector draws its charts with SeraPlot",
        async (page) => {
            const drawn = () =>
                page.evaluate(() =>
                    [...document.querySelectorAll("[data-panel=inspector] .glyph")].map((glyph) => ({
                        kind: [...glyph.classList].find((name) => name !== "glyph"),
                        marks: glyph.shadowRoot?.querySelectorAll("svg rect[data-idx]").length ?? 0,
                    })),
                );
            await until(async () => {
                const glyphs = await drawn();
                return (
                    glyphs.some((g) => g.kind === "histogram" && g.marks > 0) &&
                    glyphs.some((g) => g.kind === "ranking" && g.marks > 0)
                );
            }, "SeraPlot histograms and frequent values");
            const handmade = await page.evaluate(
                () =>
                    document.querySelectorAll(
                        "svg.spark, .top .bar, .explore-bars, .explore-cell, .meter-fill, .explore-pairs .swatch",
                    ).length,
            );
            if (handmade) throw new Error(`${handmade} hand-drawn chart elements remain`);
        },
    ],
    [
        "the explorer scans the data and exports it as parquet",
        async (page) => {
            const panel = page.locator("[data-panel=explorer]");
            await until(async () => /duplicate rows/i.test(await panel.innerText()), "the duplicate scan");
            const target = resolve(out, "data.parquet");
            await page.evaluate((path) => window.harness.answers.save.push(path), target);
            await panel.locator(".explore-export").click();
            await until(async () => existsSync(target) && statSync(target).size > 200, "data.parquet");
        },
    ],
    [
        "the data exports as an Excel workbook",
        async (page) => {
            const target = resolve(out, "data.xlsx");
            await page.evaluate((path) => window.harness.answers.save.push(path), target);
            await page.locator("[data-panel=explorer] .explore-export").click();
            await until(
                async () => existsSync(target) && readFileSync(target).subarray(0, 2).toString() === "PK",
                "data.xlsx",
            );
        },
    ],
    [
        "a range of cells is selected and copied for Excel",
        async (page) => {
            const cell = (row, column) =>
                page.locator(`#table .grid-row[aria-rowindex='${row + 2}'] .cell[data-column='${column}']`);
            await cell(0, 0).click();
            await cell(2, 2).click({ modifiers: ["Shift"] });
            await until(async () => (await page.locator("#table .cell.selected").count()) === 9, "nine selected cells");
            const copied = await page.evaluate(async () => {
                const { store } = await import("./js/core/store.js");
                const { call } = await import("./js/core/ipc.js");
                const range = store.selection;
                return call("table.copy", { id: store.active, rows: range.rows, columns: range.columns });
            });
            if (!copied.tsv.startsWith("region\tmonth\trevenue\r\nnorth\tjan\t120")) throw new Error(copied.tsv);
            await until(
                async () =>
                    /Sum\s*400/.test(
                        await page
                            .locator(".status .tally")
                            .innerText()
                            .catch(() => ""),
                    ),
                "the selection sum in the status bar",
            );
            await page.keyboard.press("Escape");
        },
    ],
    [
        "a column format shows revenue as euros in the grid and is saved",
        async (page) => {
            await page.evaluate(async () => {
                const { looks } = await import("./js/commands/looks.js");
                await looks.set("revenue", {
                    style: "currency",
                    currency: "EUR",
                    decimals: 0,
                    grouping: true,
                    locale: "en-US",
                });
            });
            const first = page.locator("#table .grid-row[aria-rowindex='2'] .cell");
            await until(async () => (await first.allInnerTexts()).includes("€120"), "the euro amount");
            const saved = await page.evaluate(async () => {
                const { call } = await import("./js/core/ipc.js");
                const { store } = await import("./js/core/store.js");
                return call("formats.get", { id: store.active });
            });
            if (saved.revenue?.currency !== "EUR") throw new Error(JSON.stringify(saved));
            await page.evaluate(async () => {
                const { looks } = await import("./js/commands/looks.js");
                await looks.set("revenue", null);
            });
        },
    ],
    [
        "a relative period keeps the last 7 days and says which days",
        async (page) => {
            const today = Math.floor(Date.now() / 86400000) * 86400000;
            const rows = Array.from({ length: 60 }, (_, i) => {
                const day = new Date(today - i * 86400000).toISOString().slice(0, 10);
                return `${day},${i}`;
            });
            const path = resolve(out, "recent.csv");
            writeFileSync(path, ["day,sales", ...rows].join("\n"));
            const state = await page.evaluate(async (path) => {
                const { call } = await import("./js/core/ipc.js");
                const opened = await call("datasets.open", { path });
                const step = {
                    action: "keep_where",
                    enabled: true,
                    column: "day",
                    operator: "period",
                    value: "last_days 7",
                };
                const state = await call("processes.set", { id: opened.id, processes: [step] });
                const catalog = await call("processes.catalog");
                await call("datasets.close", { id: opened.id });
                return { rows: state.dataset.rows, window: state.windows[0], periods: catalog.periods.length };
            }, path);
            if (state.rows !== 7) throw new Error(`kept ${state.rows} rows`);
            if (!state.window.startsWith("last 7 days, ")) throw new Error(state.window);
            if (state.periods !== 13) throw new Error(`${state.periods} periods`);
        },
    ],
    [
        "the column menu measures a column",
        async (page) => {
            await page.click(".grid-head .header:has-text('revenue')", { button: "right" });
            await page.click(".context-menu button:has-text('Statistics')");
            await page.waitForSelector("#column .kv:has-text('Median')");
            await page.keyboard.press("Escape");
        },
    ],
    [
        "a plugin's permissions and settings change without a restart",
        async (page) => {
            const listed = () =>
                page.evaluate(() =>
                    import("./js/core/ipc.js")
                        .then((m) => m.call("plugins.list"))
                        .then((list) => list.plugins.find((p) => p.id === "tuned")),
                );
            await page.evaluate(() => import("./js/commands/registry.js").then((m) => m.commands.run("view.plugins")));
            const files = page.locator("#plugins button.plugin-grant:has-text('Read files')");
            await files.waitFor();
            if ((await files.getAttribute("aria-pressed")) !== "false") throw new Error("granted by default");
            await files.click();
            await page.waitForSelector("#plugins button.plugin-grant[aria-pressed=true]:has-text('Read files')");
            await page.fill("#plugins label:has-text('Factor') input", "7");
            await page.selectOption("#plugins label:has-text('Unit') select", "mi");
            await page.click("#plugins button:has-text('Save settings')");
            await until(async () => (await listed())?.settings[0].value === 7, "the saved factor");
            const tuned = await listed();
            const granted = tuned.capabilities.filter((c) => c.granted).map((c) => c.id);
            if (granted.join() !== "files" || tuned.settings[1].value !== "mi")
                throw new Error(`unexpected plugin state ${JSON.stringify(tuned)}`);
            await page.click("#plugins button:text-is('Done')");
        },
    ],
    [
        "a plugin's column action adds its step and its snippet becomes a command",
        async (page) => {
            await page.click(".grid-head .header:has-text('region')", { button: "right" });
            const action = page.locator(".context-menu button:has-text('Scale by the factor')");
            if (!(await action.isDisabled())) throw new Error("the column action offered on a text column");
            await page.keyboard.press("Escape");
            await page.click(".grid-head .header:has-text('revenue')", { button: "right" });
            await page.click(".context-menu button:has-text('Scale by the factor')");
            const scaled = () =>
                page.evaluate(async () => {
                    const { store } = await import("./js/core/store.js");
                    const { call } = await import("./js/core/ipc.js");
                    const saved = await call("scripts.get", { id: store.active });
                    return [store.pipeline, saved.pipeline].map((pipeline) =>
                        (pipeline.steps ?? []).some((step) => step.code.includes('table.scale("revenue")')),
                    );
                });
            await until(async () => (await scaled()).every(Boolean), "the column action step");
            await page.evaluate(() =>
                Promise.all([import("./js/commands/scripts.js"), import("./js/core/store.js")]).then(([m, s]) =>
                    m.scripts.list(s.store.pipeline.steps.filter((step) => !step.code.includes("table.scale"))),
                ),
            );
            await until(async () => !(await scaled()).some(Boolean), "the column action step to leave");
            const snippet = await page.evaluate(() =>
                import("./js/commands/registry.js").then((m) => m.commands.has("plugin.tuned.snippets-0")),
            );
            if (!snippet) throw new Error("the snippet command is missing");
        },
    ],
    [
        "a plugin installs from a folder, asks for its permissions, turns off and uninstalls",
        async (page) => {
            const command = () =>
                page.evaluate(() =>
                    import("./js/commands/registry.js").then((m) => m.commands.has("plugin.shared.tidy")),
                );
            await page.evaluate(() => import("./js/commands/registry.js").then((m) => m.commands.run("view.plugins")));
            await page.evaluate((path) => window.harness.answers.open.push(path), shared);
            await page.click("#plugins button:has-text('Folder…')");
            await page.waitForSelector("#plugins .plugin-ask:has-text('Shared lines asks for a permission')");
            await page.click("#plugins .plugin-ask button:has-text('Allow selected')");
            await page.waitForSelector("#plugins button.plugin-grant[aria-pressed=true]:has-text('Network')");
            await until(command, "the plugin command in the palette");
            await page.click("#plugins .plugin-actions button.plugin-toggle");
            await page.waitForSelector("#plugins .plugin-item.off:has-text('Shared lines')");
            await until(async () => !(await command()), "the command to leave with the plugin");
            await page.click("#plugins .plugin-actions button.plugin-toggle");
            await page.waitForSelector("#plugins .plugin-item.on:has-text('Shared lines')");
            await page.click("#plugins .plugin-actions button:has-text('Uninstall')");
            await page.click("#plugins .plugin-actions button:has-text('Click again to uninstall')");
            await until(
                async () => (await page.locator("#plugins .plugin-item:has-text('Shared lines')").count()) === 0,
                "the plugin to leave the list",
            );
            if (existsSync(resolve(out, "config", "plugins", "shared")))
                throw new Error("the plugin folder is still there");
            await page.click("#plugins button:text-is('Done')");
        },
    ],
    [
        "a plugin installs from the community catalog after its checksum is verified",
        async (page) => {
            const index = resolve(root, "docs", "plugins", "catalog", "index.json");
            await page.evaluate(
                (address) => import("./js/commands/plugins.js").then((m) => m.plugins.point(address)),
                index,
            );
            await page.evaluate(() =>
                import("./js/commands/registry.js").then((m) => m.commands.run("view.plugins-browse")),
            );
            await page.waitForSelector("#plugins .plugin-item.listing:has-text('Pipe tables')");
            await page.fill("#plugins input[type=search]", "lowercase");
            await page.click("#plugins .plugin-item.listing:has-text('Example command')");
            await page.click("#plugins .plugin-actions button:text-is('Install')");
            await page.waitForSelector("#plugins .plugin-item.on:has-text('Example command')");
            await until(
                () =>
                    page.evaluate(() =>
                        import("./js/commands/registry.js").then((m) => m.commands.has("plugin.example-command.tidy")),
                    ),
                "the catalog plugin command",
            );
            await page.click("#plugins .plugin-tabs button:text-is('Browse')");
            await page.waitForSelector("#plugins .plugin-item.listing.installed:has-text('Example command')");
            await page.click("#plugins .plugin-tabs button:text-is('Installed')");
            await page.click("#plugins .plugin-item:has-text('Example command')");
            await page.click("#plugins .plugin-actions button:has-text('Uninstall')");
            await page.click("#plugins .plugin-actions button:has-text('Click again to uninstall')");
            await until(
                async () => (await page.locator("#plugins .plugin-item:has-text('Example command')").count()) === 0,
                "the catalog plugin to leave the list",
            );
            await page.click("#plugins button:text-is('Done')");
        },
    ],
    [
        "a saved version is compared with the filtered data",
        async (page) => {
            await page.evaluate(() => import("./js/commands/versions.js").then((m) => m.versions.save("raw")));
            const drop = { action: "keep_where", enabled: true, column: "region", operator: "ne", value: "west" };
            await page.evaluate((step) => import("./js/commands/processes.js").then((m) => m.processes.apply([step])), {
                ...drop,
                targets: [],
                rows: [],
            });
            await page.evaluate(() => import("./js/commands/versions.js").then((m) => m.versions.compare()));
            await page.waitForSelector("#diff .diff-chip.bad:has-text('row')");
            await page.click("#diff .diff-tabs button[data-tab=removed]");
            await page.waitForSelector("#diff .diff-table td:has-text('west')");
            await page.keyboard.press("Escape");
            await page.evaluate(() => import("./js/commands/processes.js").then((m) => m.processes.apply([])));
        },
    ],
    [
        "a recorded run replays and its steps come back",
        async (page) => {
            const drop = { action: "keep_where", enabled: true, column: "region", operator: "ne", value: "west" };
            await page.evaluate((step) => import("./js/commands/processes.js").then((m) => m.processes.apply([step])), {
                ...drop,
                targets: [],
                rows: [],
            });
            await page.evaluate(() => import("/js/commands/registry.js").then((m) => m.commands.run("data.capture")));
            const panel = page.locator("[data-panel=runs]");
            await panel.locator(".run").first().waitFor();
            await page.evaluate(() => import("./js/commands/processes.js").then((m) => m.processes.apply([])));
            await panel.locator(".run").first().hover();
            await panel.locator(".run button:has-text('Replay')").first().click();
            await panel.locator(".run-verdict.same").waitFor();
            await panel.locator(".run button:has-text('Use steps')").first().click();
            await until(
                () => page.evaluate(() => document.querySelector(".process-counter")?.textContent.includes(" of ")),
                "the steps of the run",
            );
            await page.evaluate(() => import("./js/commands/processes.js").then((m) => m.processes.apply([])));
        },
    ],
    [
        "the processes become pandas code in a notebook",
        async (page) => {
            await page.evaluate(() => import("/js/commands/registry.js").then((m) => m.commands.run("data.code")));
            const panel = page.locator("[data-panel=code]");
            await until(async () => (await panel.innerText()).includes("pd.read_csv"), "the pandas code");
            const target = resolve(out, "filters.ipynb");
            await page.evaluate((path) => window.harness.answers.save.push(path), target);
            await panel.locator("button:has-text('Add to notebook')").click();
            await until(
                () => existsSync(target) && readFileSync(target, "utf8").includes("pd.read_csv"),
                "the notebook cell",
            );
        },
    ],
    [
        "a bar chart is built",
        async (page) => {
            await page.click("#toolbar [role='tab']:has-text('Chart')");
            await page.click("button.family:has(span:text-is('Bar'))");
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
            const frame = page.frameLocator(".chart-frame");
            await frame.locator("svg, canvas").first().waitFor({ timeout: 30000 });
        },
    ],
    ...exports.map(([format, least]) => [
        `the chart exports as ${format}`,
        async (page) => {
            const target = resolve(out, `chart.${format}`);
            await page.evaluate((path) => window.harness.answers.save.push(path), target);
            await page.click("#toolbar button:has-text('Export')");
            await page.selectOption("#export select >> nth=0", format);
            await page.click("#export button[type='submit']");
            await until(async () => existsSync(target) && statSync(target).size > least, `chart.${format}`, 60000);
        },
    ]),
    [
        "the bar chart aggregates with a percentile and a weighted mean",
        async (page) => {
            const chart = () => page.evaluate(() => import("./js/core/store.js").then((m) => m.store.chart));
            const pick = (name, value) =>
                page.evaluate(
                    ([name, value]) => {
                        const label = [...document.querySelectorAll("[data-panel=inspector] label.field")].find(
                            (node) => node.querySelector(":scope > span")?.textContent === name,
                        );
                        const control = label?.querySelector("select, input");
                        if (!control) return false;
                        control.value = value;
                        control.dispatchEvent(new Event("change", { bubbles: true }));
                        return true;
                    },
                    [name, value],
                );
            const settle = async (name, value, check, what) =>
                until(async () => (await pick(name, value)) && check(await chart()), what);
            await settle("Aggregate", "percentile", (c) => c.aggregate === "p95", "the percentile aggregate");
            await settle("Percentile", "80", (c) => c.aggregate === "p80", "the 80th percentile");
            await settle("Aggregate", "wmean", (c) => c.aggregate === "wmean", "the weighted mean");
            await settle("Weight", "revenue", (c) => c.weight === "revenue", "the revenue weight");
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
            await settle("Aggregate", "sum", (c) => c.aggregate === "sum", "the sum");
        },
    ],
    [
        "a pie filtered down to one slice draws a full disc on the dashboard",
        async (page) => {
            await page.evaluate(async () => {
                const { store } = await import("./js/core/store.js");
                const { board } = await import("./js/commands/board.js");
                const { link } = await import("./js/commands/link.js");
                board.pin();
                board.pin(store.active, { ...store.chart, family: "pie" });
                link.use("filter");
                store.set({ mode: "board" });
                link.pick(store.board[0], "north");
            });
            const pie = page.frameLocator(".tile-frame >> nth=1").locator("svg").first();
            let disc = null;
            await until(
                async () => {
                    disc = await pie
                        .evaluate(
                            (svg) => {
                                const slices = svg.querySelectorAll("path[data-idx]");
                                const box = slices[0]?.getBBox() ?? { width: 0, height: 0 };
                                const d = slices[0]?.getAttribute("d");
                                return { count: slices.length, d, width: box.width, height: box.height };
                            },
                            null,
                            { timeout: 5000 },
                        )
                        .catch(() => null);
                    return disc?.count === 1;
                },
                "the filtered pie",
                60000,
            );
            if ((disc.d.match(/A/g) ?? []).length !== 2 || disc.width < 50 || Math.abs(disc.width - disc.height) > 2)
                throw new Error(`the single slice is not a disc: ${JSON.stringify(disc)}`);
            await page.evaluate(async () => {
                const { store } = await import("./js/core/store.js");
                const { board } = await import("./js/commands/board.js");
                const { link } = await import("./js/commands/link.js");
                link.use("off");
                store.board.map((tile) => tile.key).forEach((key) => board.remove(key));
                store.set({ mode: "chart" });
            });
        },
    ],
    [
        "daily sales over two years chart as 24 calendar months",
        async (page) => {
            const start = Date.UTC(2023, 0, 1);
            const rows = Array.from({ length: 731 }, (_, i) => {
                const day = new Date(start + i * 86400000).toISOString().slice(0, 10);
                return `${day},${(i * 37) % 101}`;
            });
            const path = resolve(out, "daily.csv");
            writeFileSync(path, ["day,sales", ...rows].join("\n"));
            const shaped = await page.evaluate(async (path) => {
                const { call } = await import("./js/core/ipc.js");
                const opened = await call("datasets.open", { path });
                const month = await call("charts.shape", {
                    id: opened.id,
                    shaper: "series",
                    bindings: { x: "day", y: "sales" },
                    grain: "month",
                });
                const grains = await call("charts.grains");
                await call("datasets.close", { id: opened.id });
                return { month, grains: grains.map((g) => g.id) };
            }, path);
            if (shaped.month.labels.length !== 24 || shaped.month.labels[0] !== "2023-01")
                throw new Error(JSON.stringify(shaped.month.labels));
            if (shaped.month.values[0] !== 1550) throw new Error(`January summed to ${shaped.month.values[0]}`);
            if (!shaped.grains.includes("fiscal")) throw new Error(shaped.grains.join(", "));
        },
    ],
    [
        "KPI, text and table tiles follow the dashboard filter and Refresh all",
        async (page) => {
            const start = Date.UTC(2024, 0, 1);
            const regions = ["North", "South", "East", "West"];
            const write = (scale) =>
                writeFileSync(
                    path,
                    [
                        "day,region,channel,sales",
                        ...Array.from({ length: 731 }, (_, i) => {
                            const day = new Date(start + i * 86400000).toISOString().slice(0, 10);
                            return regions.flatMap((region, r) =>
                                ["Web", "Store"].map(
                                    (channel, c) => `${day},${region},${channel},${scale * (10 + r + c + (i % 5))}`,
                                ),
                            );
                        }).flat(),
                    ].join("\n"),
                );
            const path = resolve(out, "tiles.csv");
            write(1);
            const expected = (scale) =>
                Array.from({ length: 731 }, (_, i) => 2 * scale * (10 + (i % 5)) + scale).reduce((a, b) => a + b, 0);
            const opened = await page.evaluate(async (path) => {
                const { actions } = await import("./js/commands/actions.js");
                const { store } = await import("./js/core/store.js");
                const before = { mode: store.mode, active: store.active };
                await actions.openPath(path);
                const { board } = await import("./js/commands/board.js");
                board.add("kpi", { values: "sales", aggregate: "sum", date: "day", grain: "month" });
                board.add("text", { text: "# Weekly review\nSales **by region**" });
                board.add("table", { labels: "region", values: "sales", aggregate: "sum" });
                store.set({ mode: "board" });
                return { id: store.active, before };
            }, path);
            await until(
                () => page.evaluate(() => document.querySelectorAll("#board .tile").length === 3),
                "three tiles",
            );
            await page.evaluate(() =>
                import("./js/commands/board.js").then(({ board }) => board.filter("region", ["North"])),
            );
            const figure = (id) =>
                page.evaluate(async (id) => {
                    const { call } = await import("./js/core/ipc.js");
                    const { store } = await import("./js/core/store.js");
                    const { board } = await import("./js/commands/board.js");
                    const tile = store.board.find((t) => t.chart.tile === "kpi");
                    const chart = board.narrow(tile.chart, new Set(["region"]));
                    const found = await call("charts.shape", {
                        id,
                        shaper: "figure",
                        bindings: { values: "sales", x: "day" },
                        grain: "month",
                        where: chart.where,
                    });
                    return found.value[0];
                }, id);
            const north = await figure(opened.id);
            if (north !== expected(1)) throw new Error(`North summed to ${north}, not ${expected(1)}`);
            const tile = (nth) => page.frameLocator(`#board .tile-frame >> nth=${nth}`);
            await until(
                async () => (await tile(2).locator("tbody tr").count().catch(() => -1)) === 1,
                "the table tile to keep North only",
            );
            await tile(0).locator(".kpi .value").waitFor({ timeout: 30000 });
            await tile(1).locator("h1:text('Weekly review')").waitFor({ timeout: 30000 });
            await new Promise((done) => setTimeout(done, 1100));
            write(2);
            const changed = await page.evaluate(() =>
                import("./js/commands/board.js").then(({ board }) => board.refresh()),
            );
            if (changed.length !== 1) throw new Error(`${changed.length} sources changed`);
            const doubled = await figure(opened.id);
            if (doubled !== expected(2)) throw new Error(`after Refresh all North summed to ${doubled}`);
            await page.evaluate(async ({ id, before }) => {
                const { store } = await import("./js/core/store.js");
                const { actions } = await import("./js/commands/actions.js");
                store.set({ board: [], boardFilter: [] });
                await actions.close(id);
                before.active !== null && (await actions.activate(before.active));
                store.set({ mode: before.mode });
            }, opened);
        },
    ],
    [
        "a filtered dashboard exports as PDF, PNG and HTML dated by its data, and its filter is saved",
        async (page) => {
            const start = Date.UTC(2024, 0, 1);
            const regions = ["North", "South", "East", "West"];

            const rows = Array.from({ length: 731 }, (_, i) => {
                const day = new Date(start + i * 86400000).toISOString().slice(0, 10);
                return regions.map((region, r) => `${day},${region},${10 + r + (i % 7)}`);
            }).flat();

            const path = resolve(out, "report-sales.csv");
            writeFileSync(path, ["day,region,sales", ...rows].join("\n"));

            const files = {
                pdf: resolve(out, "report.pdf"),
                png: resolve(out, "report.png"),
                html: resolve(out, "report.html"),
                project: resolve(out, "report.sera"),
            };

            Object.values(files).forEach((file) => rmSync(file, { force: true }));

            const result = await page.evaluate(
                async ({ path, files }) => {
                    const { actions } = await import("./js/commands/actions.js");
                    const { store } = await import("./js/core/store.js");
                    const { call } = await import("./js/core/ipc.js");
                    const { board } = await import("./js/commands/board.js");
                    const { reports, Report } = await import("./js/commands/report.js");

                    const before = { mode: store.mode, active: store.active };
                    await actions.openPath(path);
                    const id = store.active;

                    board.pin(id, {
                        ...store.chart,
                        family: "bar",
                        variant: "basic",
                        bindings: { labels: "region", values: "sales" },
                        aggregate: "sum",
                        theme: "deluxe",
                        title: "Sales by region",
                    });
                    board.add("kpi", { values: "sales", aggregate: "sum", date: "day", grain: "month" });
                    board.add("table", { labels: "region", values: "sales", aggregate: "sum" });
                    board.add("text", { text: "# Morning report\nSales of the **last two years**" });
                    board.filter("region", ["North", "East"]);
                    store.set({ mode: "board" });

                    const pdf = await reports.write(files.pdf);
                    const png = await reports.write(files.png);
                    const html = await reports.write(files.html);
                    const pages = await new Report().gather().then((report) => report.pages());

                    await call("project.save", {
                        path: files.project,
                        active: id,
                        chart: store.chart,
                        board: board.saved(),
                        filters: store.boardFilter,
                    });

                    store.set({ board: [], boardFilter: [] });
                    await actions.close(id);
                    before.active !== null && (await actions.activate(before.active));
                    store.set({ mode: before.mode });

                    return { pdf, png, html, pages };
                },
                { path, files },
            );

            if (result.pdf.pages !== result.pages.length) throw new Error(`${result.pdf.pages} PDF pages`);

            const pdf = readFileSync(files.pdf);
            if (!pdf.subarray(0, 5).toString().startsWith("%PDF")) throw new Error("the PDF is not a PDF");

            const footer = result.pages[0];
            for (const words of ["Data as of", "region: North, East", "Exported", "Sales by region"]) {
                if (!footer.includes(words)) throw new Error(`the PDF page misses "${words}"`);
            }

            const png = readFileSync(files.png);
            if (png.readUInt32BE(16) !== 2246) throw new Error(`the PNG is ${png.readUInt32BE(16)} pixels wide`);

            const html = readFileSync(files.html, "utf8");
            const frames = html.match(/<iframe /g)?.length ?? 0;
            if (frames !== 4) throw new Error(`the HTML page has ${frames} tiles`);
            if (!html.includes("region: North, East")) throw new Error("the HTML page misses the filter");
            if (!/srcdoc="[^"]*sp-tip/.test(html)) throw new Error("the HTML chart has no SeraPlot tooltip");

            const saved = JSON.stringify(JSON.parse(readFileSync(files.project, "utf8")).filters);
            if (saved !== JSON.stringify([{ column: "region", values: ["North", "East"] }])) {
                throw new Error(`the project saved the filter as ${saved}`);
            }
        },
    ],
    [
        "monthly sales compare with last year and a process adds a rolling mean",
        async (page) => {
            const start = Date.UTC(2023, 0, 1);
            const regions = ["North", "South", "East", "West"];
            const channels = ["Web", "Store"];
            const rows = [];
            for (let i = 0; i < 731; i++) {
                const day = new Date(start + i * 86400000).toISOString().slice(0, 10);
                regions.forEach((region, r) =>
                    channels.forEach((channel, c) =>
                        rows.push(`${day},${region},${channel},${(i * 7 + r * 13 + c * 5) % 97}`),
                    ),
                );
            }
            const path = resolve(out, "regional.csv");
            writeFileSync(path, ["day,region,channel,sales", ...rows].join("\n"));
            const result = await page.evaluate(async (path) => {
                const { call } = await import("./js/core/ipc.js");
                const opened = await call("datasets.open", { path });
                const shape = (calculation, extra = {}) =>
                    call("charts.shape", {
                        id: opened.id,
                        shaper: "series",
                        bindings: { x: "day", y: "sales" },
                        grain: "month",
                        calculation,
                        ...extra,
                    });
                const months = await shape("");
                const yoy = await shape("yoy");
                const rolling = await shape("rolling_mean", { span: 3 });
                const state = await call("processes.set", {
                    id: opened.id,
                    processes: [
                        {
                            action: "calculate",
                            enabled: true,
                            column: "sales",
                            operator: "rolling_mean",
                            value: "7",
                            targets: ["day", "region", "channel"],
                        },
                    ],
                });
                const schema = await call("table.schema", { id: opened.id });
                const listed = await call("charts.calculations");
                await call("datasets.close", { id: opened.id });
                return { months, yoy, rolling, faults: state.faults, schema: schema.map((c) => c.name), listed };
            }, path);
            if (result.yoy.labels.length !== 12 || result.yoy.labels[0] !== "2024-01")
                throw new Error(JSON.stringify(result.yoy.labels));
            const expected = result.months.values[12] / result.months.values[0] - 1;
            if (Math.abs(result.yoy.values[0] - expected) > 1e-9)
                throw new Error(`${result.yoy.values[0]} != ${expected}`);
            if (result.rolling.values.length !== 22) throw new Error(`${result.rolling.values.length} rolling months`);
            if (result.faults.length) throw new Error(JSON.stringify(result.faults));
            if (!result.schema.includes("sales_rolling_mean_7")) throw new Error(result.schema.join(", "));
            if (result.listed.length !== 10) throw new Error(`${result.listed.length} calculations`);
        },
    ],
    [
        "conditional formats colour the grid and come back with the file",
        async (page) => {
            const start = Date.UTC(2024, 0, 1);
            const path = resolve(out, "painted.csv");
            writeFileSync(
                path,
                [
                    "day,region,sales",
                    ...Array.from({ length: 731 }, (_, i) => {
                        const day = new Date(start + i * 86400000).toISOString().slice(0, 10);
                        return ["North", "South"].map((region, r) => `${day},${region},${(i * 7 + r * 31) % 101}`);
                    }).flat(),
                ].join("\n"),
            );
            const before = await page.evaluate(() =>
                import("./js/core/store.js").then(({ store }) => ({ mode: store.mode, active: store.active })),
            );
            const id = await page.evaluate(async (path) => {
                const { actions } = await import("./js/commands/actions.js");
                const { store } = await import("./js/core/store.js");
                const { paints } = await import("./js/commands/paints.js");
                await actions.openPath(path);
                store.set({ mode: "table" });
                await paints.set("sales", [{ kind: "bar" }, { kind: "above", value: 90, tone: "ok" }]);
                await paints.set("region", [{ kind: "equals", text: "north", tone: "accent" }]);
                return store.active;
            }, path);
            const look = () =>
                page.evaluate(() => {
                    const cells = [
                        ...document.querySelectorAll("#table .grid-row[aria-rowindex='2'] .cell[data-column]"),
                    ];
                    return cells.map((cell) => [cell.className, cell.style.backgroundImage]);
                });
            await until(
                async () => (await look()).some(([name]) => name.includes("tone-accent")),
                "North to be painted",
            );
            const [, region, sales] = await look();
            if (!region[0].includes("tone-accent")) throw new Error(JSON.stringify(region));
            if (!sales[0].includes("barred") || !sales[1].includes("linear-gradient"))
                throw new Error(JSON.stringify(sales));
            const kept = await page.evaluate(
                async ({ path, id }) => {
                    const { actions } = await import("./js/commands/actions.js");
                    const { call } = await import("./js/core/ipc.js");
                    await actions.close(id);
                    const again = await call("datasets.open", { path });
                    const rules = await call("paints.get", { id: again.id });
                    const page = await call("table.rows", { id: again.id, start: 0, count: 4 });
                    await call("datasets.close", { id: again.id });
                    return { rules, page };
                },
                { path, id },
            );
            if (kept.rules.sales?.length !== 2 || kept.rules.region?.length !== 1)
                throw new Error(JSON.stringify(kept.rules));
            if (!kept.page.paints["1"][0][0].tone) throw new Error(JSON.stringify(kept.page.paints));
            await page.evaluate(async (before) => {
                const { actions } = await import("./js/commands/actions.js");
                const { store } = await import("./js/core/store.js");
                before.active !== null && (await actions.activate(before.active));
                store.set({ mode: before.mode });
            }, before);
        },
    ],
    [
        "a formula column is written with autocomplete, previewed, filtered on and exported as code",
        async (page) => {
            const start = Date.UTC(2024, 0, 1);
            const path = resolve(out, "margins.csv");
            const rows = Array.from({ length: 731 }, (_, i) => {
                const day = new Date(start + i * 86400000).toISOString().slice(0, 10);
                return ["North", "South"].map((region, r) => [
                    day,
                    region,
                    100 + ((i * 13 + r * 7) % 90),
                    40 + (i % 17),
                ]);
            }).flat();
            writeFileSync(path, ["day,region,revenue,cost", ...rows.map((row) => row.join(","))].join("\n"));
            const before = await page.evaluate(() =>
                import("./js/core/store.js").then(({ store }) => ({ mode: store.mode, active: store.active })),
            );
            const id = await page.evaluate(async (path) => {
                const { actions } = await import("./js/commands/actions.js");
                const { store } = await import("./js/core/store.js");
                await actions.openPath(path);
                store.set({ mode: "table" });
                return store.active;
            }, path);
            await page.evaluate(() => import("./js/commands/formulas.js").then(({ formulas }) => void formulas.add()));
            await page.waitForSelector("#formula:not([hidden]) .formula-code");
            await page.fill("#formula .formula-name", "margin");
            await page.fill("#formula .formula-code", "revenue +");
            await page.waitForSelector("#formula .formula-fault:not([hidden])");
            const fault = await page.textContent("#formula .formula-fault p");
            if (!fault.includes("ends too early")) throw new Error(fault);
            if (!(await page.isDisabled("#formula button[type=submit]")))
                throw new Error("a broken formula can be added");
            await page.fill("#formula .formula-code", "");
            await page.click("#formula .formula-code");
            await page.keyboard.type("reve");
            await page.waitForSelector("#formula .formula-suggest:not([hidden]) .formula-match.on:has-text('revenue')");
            await page.keyboard.press("Tab");
            await page.keyboard.type(" - cost");
            if ((await page.inputValue("#formula .formula-code")) !== "revenue - cost")
                throw new Error(await page.inputValue("#formula .formula-code"));
            await page.waitForSelector("#formula .formula-type:text-is('number')");
            const first = await page.textContent("#formula .formula-rows tbody tr:first-child .formula-out");
            if (first !== String(rows[0][2] - rows[0][3])) throw new Error(`previewed ${first}`);
            await page.click("#formula .formula-tab:has-text('SQL')");
            const sql = await page.textContent("#formula .formula-translation");
            if (sql !== '("revenue" - "cost")') throw new Error(sql);
            await page.click("#formula button[type=submit]");
            await page.waitForSelector("#formula", { state: "hidden" });
            await page.waitForSelector(".grid-head .header:has-text('margin')");
            const result = await page.evaluate(async (id) => {
                const { processes } = await import("./js/commands/processes.js");
                const { store } = await import("./js/core/store.js");
                const { call } = await import("./js/core/ipc.js");
                const band = {
                    action: "formula",
                    enabled: true,
                    column: "band",
                    value: 'if(margin > 100, "high", "low")',
                };
                const keep = { action: "keep_where", enabled: true, column: "band", operator: "eq", value: "high" };
                await processes.apply([...store.processes, band, keep]);
                const code = await call("code.processes", { id, dialect: "pandas" });
                return {
                    steps: store.processes.map((p) => p.action),
                    rows: store.dataset.rows,
                    faults: store.faults,
                    code: code.code,
                    columns: store.sourceColumns,
                };
            }, id);
            const high = rows.filter((row) => row[2] - row[3] > 100).length;
            if (result.rows !== high) throw new Error(`${result.rows} rows kept, ${high} expected`);
            if (result.faults.length) throw new Error(JSON.stringify(result.faults));
            if (result.steps.join() !== "formula,formula,keep_where") throw new Error(result.steps.join());
            if (!result.code.includes('df["margin"] = (df["revenue"] - df["cost"])')) throw new Error(result.code);
            if (!result.code.includes('df["band"] = np.where((df["margin"] > 100), "high", "low")'))
                throw new Error(result.code);
            if (!result.columns.includes("band")) throw new Error(result.columns.join());
            await page.evaluate(
                async ({ id, before }) => {
                    const { actions } = await import("./js/commands/actions.js");
                    const { store } = await import("./js/core/store.js");
                    await actions.close(id);
                    before.active !== null && (await actions.activate(before.active));
                    store.set({ mode: before.mode });
                },
                { id, before },
            );
        },
    ],
    [
        "a messy export is cleaned without code and each step says what it changed",
        async (page) => {
            const path = resolve(out, "messy-export.csv");
            const cities = ["Paris", "paris ", "PARIS", "Lyon", "Lyon", "Écully", "ecully", "Paris"];
            const rows = cities.map((city, i) => [
                i % 3 === 0 ? ["North", "South", "East"][i / 3] : "",
                city,
                [`${1000 + i} ${100 + i},5${i} €`, `${12 + i},5 %`, `(${i + 1} 200,00)`][i % 3],
                `${10 + i} Jan 2025`,
                10 + i,
                20 + i,
                30 + i,
            ]);
            writeFileSync(path, ["region;city;amount;day;jan;feb;mar", ...rows.map((row) => row.join(";"))].join("\n"));
            const before = await page.evaluate(() =>
                import("./js/core/store.js").then(({ store }) => ({ mode: store.mode, active: store.active })),
            );
            const id = await page.evaluate(async (path) => {
                const { actions } = await import("./js/commands/actions.js");
                const { store } = await import("./js/core/store.js");
                await actions.openPath(path);
                store.set({ mode: "table" });
                return store.active;
            }, path);
            await page.evaluate(() =>
                import("./js/commands/cleaning.js").then(({ cleaning }) => void cleaning.open("amount")),
            );
            await page.waitForSelector("#clean:not([hidden]) .clean-operation.on:has-text('Parse numbers')");
            await page.waitForSelector("#clean .clean-effect:has-text('8 cells change')");
            await page.selectOption("#clean select[aria-label='Number format']", "fr");
            await page.waitForSelector("#clean .clean-table td.clean-after:text-is('1000100.5')");
            await page.click("#clean button[type=submit]");
            await page.waitForSelector("#clean", { state: "hidden" });
            await page.waitForSelector("[data-panel=processes] .process-effect:has-text('8 cells changed')", {
                state: "attached",
            });
            await page.evaluate(() =>
                import("./js/commands/cleaning.js").then(({ cleaning }) => void cleaning.open("city")),
            );
            await page.click("#clean .clean-operation:has-text('Cluster similar values')");
            await page.waitForSelector("#clean .clean-cluster input[aria-label='Spelling for paris']");
            const members = await page.locator("#clean .clean-cluster:first-child .clean-member").count();
            if (members !== 3) throw new Error(`${members} spellings of Paris`);
            if ((await page.inputValue("#clean .clean-cluster input[aria-label='Spelling for paris']")) !== "Paris")
                throw new Error("Paris is not the chosen spelling");
            await page.waitForSelector("#clean .clean-effect:has-text('cells change')");
            await page.click("#clean button[type=submit]");
            await page.waitForSelector("#clean", { state: "hidden" });
            const steps = () =>
                page.evaluate(() => import("./js/core/store.js").then(({ store }) => store.processes.length));
            await until(async () => (await steps()) === 2, "both cleaning steps");
            const result = await page.evaluate(async (id) => {
                const { processes } = await import("./js/commands/processes.js");
                const { store } = await import("./js/core/store.js");
                const { call } = await import("./js/core/ipc.js");
                const clean = (operator, column, options, targets = []) => ({
                    action: "clean",
                    enabled: true,
                    column,
                    operator,
                    value: JSON.stringify(options),
                    targets,
                    rows: [],
                });
                await processes.apply([
                    ...store.processes,
                    clean("fill_down", "region", {}),
                    clean("parse_dates", "day", { format: "%d %b %Y" }),
                    clean("unpivot", "jan", { name: "month", value: "units" }, ["jan", "feb", "mar"]),
                ]);
                const schema = await call("table.schema", { id });
                const page = await call("table.rows", { id, start: 0, count: 8 });
                const code = await call("code.processes", { id, dialect: "pandas" });
                const effects = store.effects;
                await new Promise((done) => setTimeout(done, 400));
                const panel = [...document.querySelectorAll("[data-panel=processes] .process-effect")].map(
                    (p) => p.textContent,
                );
                await processes.undo();
                return {
                    kinds: Object.fromEntries(schema.map((c) => [c.name, c.kind])),
                    rows: page.rows,
                    total: store.dataset.rows,
                    code: code.code,
                    effects,
                    panel,
                    undone: store.processes.length,
                };
            }, id);
            if (result.kinds.amount !== "numeric" || result.kinds.day !== "date")
                throw new Error(JSON.stringify(result.kinds));
            if (result.rows[1][0] !== "North") throw new Error(`filled ${result.rows[1][0]}`);
            if (result.rows[1][1] !== "Paris" || result.rows[2][1] !== "Paris")
                throw new Error(JSON.stringify(result.rows));
            if (result.rows[2][2] !== -3200) throw new Error(`parsed ${result.rows[2][2]}`);
            if (result.effects.length !== 5 || result.effects[4].rows.join() !== "8,24")
                throw new Error(JSON.stringify(result.effects));
            if (!result.panel.some((text) => text.includes("8 → 24 rows"))) throw new Error(result.panel.join(" | "));
            for (const piece of ["def parse_number(", ".ffill()", ".replace({", "pd.to_datetime(", ".melt("])
                if (!result.code.includes(piece)) throw new Error(`${piece} missing from ${result.code}`);
            if (result.undone !== 2) throw new Error(`${result.undone} steps after undo`);
            await page.evaluate(
                async ({ id, before }) => {
                    const { actions } = await import("./js/commands/actions.js");
                    const { store } = await import("./js/core/store.js");
                    await actions.close(id);
                    before.active !== null && (await actions.activate(before.active));
                    store.set({ mode: before.mode });
                },
                { id, before },
            );
        },
    ],
    [
        "a cleaning step keeps its own suggestion when the previous one answers late",
        async (page) => {
            const path = resolve(out, "late-cleaning.csv");
            const faults = [];
            const late = [];

            writeFileSync(path, ["city,sales", "Paris,1", "paris ,2", "PARIS,3", "Lyon,4"].join("\n"));

            const slow = async (route) => {
                const { endpoint } = route.request().postDataJSON();

                if (endpoint === "cleaning.suggest" && late.length) {
                    late.pop();
                    await new Promise((done) => setTimeout(done, 1500));
                }

                await route.continue();
            };

            const record = (error) => faults.push(error.message);

            const before = await page.evaluate(() =>
                import("./js/core/store.js").then(({ store }) => ({ mode: store.mode, active: store.active })),
            );

            const id = await page.evaluate(async (path) => {
                const { actions } = await import("./js/commands/actions.js");
                const { cleaning } = await import("./js/commands/cleaning.js");
                const { store } = await import("./js/core/store.js");

                await actions.openPath(path);
                store.set({ mode: "table" });
                void cleaning.open("city");

                return store.active;
            }, path);

            await page.waitForSelector("#clean:not([hidden]) .clean-operation.on");

            page.on("pageerror", record);
            await page.route("**/call", slow);

            late.push(true);
            await page.click("#clean .clean-operation:not(.on):not(:has-text('Cluster similar values'))");
            await page.click("#clean .clean-operation:has-text('Cluster similar values')");
            await page.waitForSelector("#clean .clean-cluster");
            await page.waitForTimeout(2000);

            const chosen = await page.textContent("#clean .clean-operation.on");
            const clusters = await page.locator("#clean .clean-cluster").count();

            await page.unroute("**/call", slow);
            page.off("pageerror", record);

            await page.click("#clean button:has-text('Cancel')");
            await page.waitForSelector("#clean", { state: "hidden" });

            await page.evaluate(
                async ({ id, before }) => {
                    const { actions } = await import("./js/commands/actions.js");
                    const { store } = await import("./js/core/store.js");

                    await actions.close(id);
                    before.active !== null && (await actions.activate(before.active));
                    store.set({ mode: before.mode });
                },
                { id, before },
            );

            if (faults.length) throw new Error(faults.join(" | "));
            if (chosen !== "Cluster similar values" || clusters !== 1) throw new Error(`${chosen}, ${clusters} clusters`);
        },
    ],
    [
        "the pivot mode totals regions by year, shows shares, charts and drills into a cell",
        async (page) => {
            const start = Date.UTC(2024, 0, 1);
            const path = resolve(out, "pivot-sales.csv");
            const regions = ["North", "South"];
            const channels = ["Store", "Web"];
            const rows = [];

            for (let i = 0; i < 731; i += 1) {
                const day = new Date(start + i * 86400000).toISOString().slice(0, 10);

                regions.forEach((region, r) =>
                    channels.forEach((channel, c) => {
                        rows.push({ day, region, channel, sales: (i * 7 + r * 13 + c * 5) % 50 });
                    }),
                );
            }

            const lines = rows.map((row) => [row.day, row.region, row.channel, row.sales].join(","));
            writeFileSync(path, ["day,region,channel,sales", ...lines].join("\n"));

            const sum = (keep) => rows.filter(keep).reduce((total, row) => total + row.sales, 0);
            const grand = sum(() => true);
            const north2024 = sum((row) => row.region === "North" && row.day.startsWith("2024"));

            const before = await page.evaluate(() =>
                import("./js/core/store.js").then(({ store }) => ({ mode: store.mode, active: store.active })),
            );

            const id = await page.evaluate(async (path) => {
                const { actions } = await import("./js/commands/actions.js");
                const { store } = await import("./js/core/store.js");

                await actions.openPath(path);
                return store.active;
            }, path);

            await page.click("#toolbar [role=tab]:has-text('Pivot')");
            await page.waitForSelector("#pivot:not([hidden]) .pivot-field:has-text('channel')");

            await page.click("#pivot .pivot-field:has-text('day')");
            await page.click(".context-menu button:has-text('Add to Columns')");
            await page.waitForSelector("#pivot .pivot-zone[data-zone=columns] .pivot-chip:has-text('day')");
            await page.selectOption("#pivot select[aria-label='Group day by']", "year");

            await until(
                () =>
                    page.evaluate(() =>
                        import("./js/core/store.js").then(({ store }) => store.pivot.result?.columns?.length === 3),
                    ),
                "years as columns",
            );

            const shown = await page.evaluate(() => import("./js/core/store.js").then(({ store }) => store.pivot));

            if (shown.spec.rows[0]?.column !== "region") throw new Error(JSON.stringify(shown.spec));

            const cells = shown.result.cells;
            if (cells[0][0] !== north2024) throw new Error(`North 2024 is ${cells[0][0]}, not ${north2024}`);
            if (cells[2][2] !== grand) throw new Error(`the grand total is ${cells[2][2]}, not ${grand}`);

            const grandText = await page.textContent("#pivot tbody tr:last-child td:last-child");
            if (grandText.replace(/[^0-9]/g, "") !== String(grand)) throw new Error(grandText);

            await page.selectOption("#pivot select[aria-label='Show sales as']", "total");
            await page.waitForSelector("#pivot tbody tr:last-child td:last-child:text-is('100%')");

            await page.selectOption("#pivot select[aria-label='Show sales as']", "");
            await page.click("#pivot button:has-text('Chart this pivot')");

            const chart = await page.evaluate(() =>
                import("./js/core/store.js").then(({ store }) => ({ mode: store.mode, chart: store.chart })),
            );

            if (chart.mode !== "chart" || chart.chart.bindings.labels !== "region")
                throw new Error(JSON.stringify(chart));

            const { code } = await page.evaluate(
                (spec) => import("./js/core/ipc.js").then(({ call }) => call("pivot.code", { spec })),
                shown.spec,
            );

            if (!code.includes('index=["region"]') || !code.includes('.dt.to_period("Y")')) throw new Error(code);

            await page.click("#toolbar [role=tab]:has-text('Pivot')");
            await page.waitForSelector("#pivot tbody tr:first-child td.pivot-cell");
            await page.dblclick("#pivot tbody tr:first-child td.pivot-cell >> nth=0");

            const drilled = await until(
                () =>
                    page.evaluate(
                        (id) =>
                            import("./js/core/store.js").then(({ store }) =>
                                store.active !== id && store.mode === "table" ? store.dataset : null,
                            ),
                        id,
                    ),
                "the rows of North in 2024",
            ).then(() => page.evaluate(() => import("./js/core/store.js").then(({ store }) => store.dataset)));

            const expected = rows.filter((row) => row.region === "North" && row.day.startsWith("2024")).length;
            if (drilled.rows !== expected) throw new Error(`${drilled.rows} rows drilled, ${expected} expected`);

            await page.evaluate(
                async ({ id, drilledId, before }) => {
                    const { actions } = await import("./js/commands/actions.js");
                    const { store } = await import("./js/core/store.js");

                    await actions.close(id);
                    await actions.close(drilledId);
                    before.active !== null && (await actions.activate(before.active));
                    store.set({ mode: before.mode });
                },
                { id, drilledId: drilled.id, before },
            );
        },
    ],
    [
        "a pivot keeps what is changed while its saved layout is slow to load",
        async (page) => {
            const path = resolve(out, "pivot-slow.csv");
            const days = ["2024-03-01", "2024-09-01", "2025-03-01"];

            writeFileSync(path, ["day,region,sales", ...days.map((day, at) => `${day},North,${at + 1}`)].join("\n"));

            const slow = async (route) => {
                const { endpoint } = route.request().postDataJSON();

                if (endpoint === "pivot.get") await new Promise((done) => setTimeout(done, 1500));

                await route.continue();
            };

            const before = await page.evaluate(() =>
                import("./js/core/store.js").then(({ store }) => ({ mode: store.mode, active: store.active })),
            );

            await page.route("**/call", slow);

            const id = await page.evaluate(async (path) => {
                const { actions } = await import("./js/commands/actions.js");
                const { store } = await import("./js/core/store.js");

                await actions.openPath(path);
                store.set({ mode: "pivot" });

                return store.active;
            }, path);

            await page.click("#pivot:not([hidden]) .pivot-field:has-text('day')");
            await page.click(".context-menu button:has-text('Add to Columns')");
            await page.selectOption("#pivot select[aria-label='Group day by']", "year");
            await page.waitForTimeout(2000);

            const pivot = await page.evaluate(() =>
                import("./js/core/store.js").then(({ store }) => ({
                    grain: store.pivot.spec.columns[0]?.grain,
                    columns: store.pivot.result?.columns?.length,
                })),
            );

            if (pivot.grain !== "year" || pivot.columns !== 3) throw new Error(JSON.stringify(pivot));

            const kept = await page.evaluate(async () => {
                const { pivots } = await import("./js/commands/pivot.js");
                const { store } = await import("./js/core/store.js");

                const picker = document.querySelector("#pivot select[aria-label='Group day by']");
                const shown = document.querySelector("#pivot .pivot-main");
                const before = store.pivot.result;

                await pivots.run();
                await new Promise((done) => setTimeout(done, 100));

                return {
                    computed: store.pivot.result !== before,
                    drawn: !shown.isConnected,
                    picker: picker.isConnected,
                };
            });

            if (!kept.computed || !kept.drawn || !kept.picker) throw new Error(JSON.stringify(kept));

            await page.unroute("**/call", slow);

            await page.evaluate(
                async ({ id, before }) => {
                    const { actions } = await import("./js/commands/actions.js");
                    const { store } = await import("./js/core/store.js");

                    await actions.close(id);
                    before.active !== null && (await actions.activate(before.active));
                    store.set({ mode: before.mode });
                },
                { id, before },
            );
        },
    ],
    [
        "a chart grouped by a column draws one mark per group and keeps its callout",
        async (page) => {
            const path = resolve(out, "channels.csv");
            const rows = ["north", "south", "west"].flatMap((region, i) => [
                `${region},online,${100 + i * 10}`,
                `${region},store,${60 + i * 5}`,
            ]);
            writeFileSync(path, ["region,channel,revenue", ...rows].join("\n"));
            const drawn = await page.evaluate(async (path) => {
                const { call } = await import("./js/core/ipc.js");
                const { draw } = await import("./js/engine/families.js");
                const opened = await call("datasets.open", { path });
                const callout = { name: "callout", args: { index: 1, text: "Online leads" }, enabled: true };
                const chart = (family, variant, bindings, methods = []) => ({
                    family,
                    variant,
                    bindings,
                    methods,
                    aggregate: "sum",
                    title: "",
                });
                const bars = (html) =>
                    new DOMParser().parseFromString(html, "text/html").querySelectorAll("svg rect[data-idx]").length;
                const grouped = { labels: "region", values: "revenue", group: "channel" };
                const result = {};
                for (const [name, spec] of [
                    ["basic", chart("bar", "basic", grouped)],
                    ["callout", chart("bar", "basic", grouped, [callout])],
                    ["stacked", chart("bar", "stacked", grouped)],
                    ["line", chart("line", "basic", { x_labels: "region", values: "revenue", group: "channel" })],
                    ["area", chart("area", "basic", { x_labels: "region", values: "revenue", group: "channel" })],
                ])
                    result[name] = await draw(600, 400, spec, opened.id).then(
                        (html) => ({ bars: bars(html), named: html.includes("Online leads") }),
                        (error) => ({ error: String(error.message ?? error) }),
                    );
                await call("datasets.close", { id: opened.id });
                return result;
            }, path);
            const failed = Object.entries(drawn).filter(([, outcome]) => outcome.error);
            if (failed.length) throw new Error(JSON.stringify(failed));
            if (drawn.basic.bars !== 6 || drawn.stacked.bars !== 6) throw new Error(JSON.stringify(drawn));
            if (drawn.callout.bars !== 6 || !drawn.callout.named) throw new Error(JSON.stringify(drawn.callout));
        },
    ],
    [
        "daily sales join a region table with a diagnosis and a folder of months appends",
        async (page) => {
            const start = Date.UTC(2023, 0, 1);
            const regions = ["North", "South", "East", "West", "Central"];
            const rows = [];
            for (let i = 0; i < 731; i++) {
                const day = new Date(start + i * 86400000).toISOString().slice(0, 10);
                regions.forEach((region, r) => rows.push(`${day},${region},${(i * 7 + r * 13) % 97}`));
            }
            const sales = resolve(out, "daily-regions.csv");
            writeFileSync(sales, ["day,region,sales", ...rows].join("\n"));
            const managers = resolve(out, "managers.csv");
            writeFileSync(managers, "region,manager\nNorth,Ada\nSouth,Grace\nEast,Linus\nEast,Ken\nIslands,Barbara\n");
            const months = resolve(out, "monthly");
            mkdirSync(months, { recursive: true });
            for (let m = 1; m <= 12; m++)
                writeFileSync(
                    resolve(months, `2025-${String(m).padStart(2, "0")}.csv`),
                    `region,sales\nNorth,${m}\nSouth,${m * 2}\n`,
                );
            const result = await page.evaluate(
                async ([sales, managers, months]) => {
                    const { call } = await import("./js/core/ipc.js");
                    const left = await call("datasets.open", { path: sales });
                    const right = await call("datasets.open", { path: managers });
                    const args = { id: left.id, other: right.id, left: ["region"], right: ["region"], how: "left" };
                    const preview = await call("combine.preview", args);
                    const joined = await call("combine.join", args);
                    const lonely = await call("combine.unmatched", { ...args, side: "right" });
                    const folder = await call("combine.folder", { path: months });
                    const schema = await call("table.schema", { id: folder.dataset.id });
                    for (const id of [left.id, right.id, joined.dataset.id, lonely.dataset.id, folder.dataset.id])
                        await call("datasets.close", { id });
                    return { preview, joined, lonely, folder, schema: schema.map((c) => c.name) };
                },
                [sales, managers, months],
            );
            const { preview, joined, lonely, folder, schema } = result;
            if (preview.rows !== 731 * 6 || preview.unmatchedLeft !== 731 * 2) throw new Error(JSON.stringify(preview));
            if (preview.duplicatedKeys !== 1 || preview.fannedRows !== 731) throw new Error(JSON.stringify(preview));
            if (joined.dataset.rows !== preview.rows) throw new Error(`${joined.dataset.rows} != ${preview.rows}`);
            if (lonely.dataset.rows !== 1) throw new Error(`${lonely.dataset.rows} unmatched managers`);
            if (folder.dataset.rows !== 24 || folder.files.length !== 12) throw new Error(JSON.stringify(folder));
            if (!schema.includes("source_file")) throw new Error(schema.join(", "));
        },
    ],
    [
        "two sources reconcile by key within a tolerance and export their mismatches",
        async (page) => {
            const dialog = ".dialog.reconcile";
            const erp = resolve(out, "erp.csv");
            const warehouse = resolve(out, "warehouse.csv");
            const book = resolve(out, "mismatches.xlsx");

            writeFileSync(erp, "invoice,region,amount\nA1,North,100\nA2,South,20\nA3,South,7\n");
            writeFileSync(warehouse, "invoice,region,total\na1,North,100.004\na2,South,25\na4,West,3\n");
            rmSync(book, { force: true });

            const before = await page.evaluate(
                async (paths) => {
                    const { actions } = await import("./js/commands/actions.js");
                    const { call } = await import("./js/core/ipc.js");
                    const { store } = await import("./js/core/store.js");
                    const kept = store.active;
                    const mode = store.mode;
                    const opened = [];

                    for (const path of paths) opened.push((await call("datasets.open", { path })).id);

                    await actions.refresh();
                    await actions.activate(opened[0]);

                    return { kept, mode, opened };
                },
                [erp, warehouse],
            );
            const [, right] = before.opened;

            await page.evaluate(() => window.harness.emit("menu", "data.reconcile"));
            await page.waitForSelector(`${dialog} .diff-chip`);
            await page.selectOption(`${dialog} select[aria-label='Right source']`, String(right));
            await page.waitForSelector(`${dialog} .diff-chip:has-text('2 keys agree')`);

            await page.click(`${dialog} button:has-text('Add a value')`);
            await page.waitForSelector(`${dialog} .diff-chip:has-text('2 keys differ')`);
            await page.fill(`${dialog} input[aria-label='Tolerance as an amount']`, "0.01");
            await page.waitForSelector(`${dialog} .diff-chip:has-text('1 key agree')`);
            await page.waitForSelector(`${dialog} .reconcile-chart iframe`);
            await page.waitForSelector(`${dialog} .diff-table td:has-text('West')`);

            await page.click(`${dialog} [role=tab]:has-text('Different values')`);
            await page.waitForSelector(`${dialog} .diff-table td:has-text('A2')`);

            await page.evaluate((path) => window.harness.answers.save.push(path), book);
            await page.click(`${dialog} button:has-text('Export to Excel')`);
            await until(() => existsSync(book) && statSync(book).size > 1000, "the workbook");

            await page.click(`${dialog} button:has-text('Open the mismatches')`);
            await page.waitForSelector(dialog, { state: "hidden" });

            const rows = await page.evaluate(async ({ kept, mode, opened }) => {
                const { actions } = await import("./js/commands/actions.js");
                const { call } = await import("./js/core/ipc.js");
                const { store } = await import("./js/core/store.js");
                const made = store.dataset;

                for (const id of [...opened, made.id]) await call("datasets.close", { id });

                await actions.refresh();
                await actions.activate(kept);
                store.set({ mode });

                return made.rows;
            }, before);

            if (rows !== 3) throw new Error(`${rows} mismatches were opened`);
        },
    ],
    [
        "GeoJSON points and polygons draw their own data on themed maps",
        async (page) => {
            const square = (x) => [
                [
                    [x, 35],
                    [x + 10, 35],
                    [x + 10, 45],
                    [x, 45],
                    [x, 35],
                ],
            ];
            const collection = (features) => JSON.stringify({ type: "FeatureCollection", features });
            const zones = resolve(out, "zones.geojson");
            const cities = resolve(out, "cities.geojson");
            writeFileSync(
                zones,
                collection(
                    [1, 2, 3].map((i) => ({
                        type: "Feature",
                        properties: { zone: `Zone ${i}`, score: i * 10 },
                        geometry: { type: "Polygon", coordinates: square(i * 12) },
                    })),
                ),
            );
            writeFileSync(
                cities,
                collection(
                    [
                        ["Paris", 2.35, 48.86, 2.1],
                        ["Tokyo", 139.69, 35.69, 14],
                        ["Lagos", 3.38, 6.52, 15.4],
                    ].map(([name, lon, lat, people]) => ({
                        type: "Feature",
                        properties: { name, country: "XX", people },
                        geometry: { type: "Point", coordinates: [lon, lat] },
                    })),
                ),
            );
            const drawn = await page.evaluate(
                async ([zones, cities]) => {
                    const { call } = await import("./js/core/ipc.js");
                    const { draw, families } = await import("./js/engine/families.js");
                    const chart = (family, bindings, variant = "") => ({
                        family,
                        variant,
                        bindings,
                        methods: [],
                        aggregate: "sum",
                        title: "",
                        example: true,
                    });
                    const shapes = await call("datasets.open", { path: zones });
                    const points = await call("datasets.open", { path: cities });
                    const suggested = (await call("charts.suggest", { id: points.id })).find(
                        (s) => s.family === "bubble_map",
                    );
                    const bubbles = families.get("bubble_map");
                    const results = {
                        polygons: await draw(
                            600,
                            400,
                            chart("choropleth", { labels: "zone", values: "score" }),
                            shapes.id,
                        ),
                        located: await draw(
                            600,
                            400,
                            chart("choropleth", { labels: "name", values: "people" }),
                            points.id,
                        ),
                        bubbles: await draw(
                            600,
                            400,
                            chart("bubble_map", suggested.bindings, suggested.variant),
                            points.id,
                        ),
                        globe: await draw(
                            600,
                            400,
                            chart("choropleth", { labels: "zone", values: "score" }, "orthographic"),
                            shapes.id,
                        ),
                        searched: bubbles.matching(["bubble"])?.key ?? null,
                        named: bubbles.matching(["bubble", "hexbin"])?.key,
                    };
                    await call("datasets.close", { id: shapes.id });
                    await call("datasets.close", { id: points.id });
                    return results;
                },
                [zones, cities],
            );
            const seen = await page.evaluate(
                ([polygons, located, bubbles]) => {
                    const read = (html) => new DOMParser().parseFromString(html, "text/html");
                    const count = (html, selector) => read(html).querySelectorAll(selector).length;
                    return {
                        shapes: count(polygons, ".sp-geo-layer path"),
                        titled: read(polygons).querySelector(".sp-geo-layer path title")?.textContent ?? "",
                        dots: count(located, ".sp-geo-layer circle"),
                        hexes: count(bubbles, "svg polygon[data-idx], svg polygon[data-index]"),
                        demo: bubbles.includes(">AL<") || bubbles.includes(">TX<"),
                        themed: [polygons, located, bubbles].every((html) => html.includes('path[fill="#1a1a2e"]')),
                    };
                },
                [drawn.polygons, drawn.located, drawn.bubbles],
            );
            if (seen.shapes !== 3 || !seen.titled.startsWith("Zone 1")) throw new Error(JSON.stringify(seen));
            if (seen.dots !== 3) throw new Error(`the points layer drew ${seen.dots} points`);
            if (!seen.hexes || seen.demo) throw new Error(`the bubble map drew ${JSON.stringify(seen)}`);
            if (!seen.themed) throw new Error("the map land does not follow the app look");
            const sphere = 'circle[fill="#111633"][stroke="#33406e"]';
            if (!drawn.globe.includes('fill="#111633"') || !drawn.globe.includes(`${sphere}{fill:`))
                throw new Error("the globe's sea does not follow the app look");
            if (drawn.searched !== null || drawn.named !== "hexbin") throw new Error(JSON.stringify(drawn.named));
        },
    ],
    [
        "the chart catalog lists every chart and variant of the SeraPlot library in use",
        async (page) => {
            const served = await page.evaluate(async () => {
                const { catalog } = await import("./js/engine/catalog.js");
                const { families } = await import("./js/engine/families.js");
                await catalog.load(true);
                return {
                    source: catalog.source,
                    title: catalog.title,
                    app: families.all().map((family) => [family.id, family.variants.map((v) => v.key)]),
                    engine: JSON.parse(window.SeraplotWASM.chartVariants()),
                };
            });
            const python = (flags, env) =>
                JSON.parse(
                    execFileSync(served.source.interpreter, [...flags, "-c", REGISTRY], { encoding: "utf8", env }),
                );
            const registry =
                served.source.origin === "device"
                    ? python(["-I"], process.env)
                    : served.source.origin === "release"
                      ? python([], { ...process.env, PYTHONPATH: dirname(served.source.package) })
                      : served.engine;
            const listed = (pairs) => JSON.stringify(pairs.sort(([a], [b]) => a.localeCompare(b)));
            const app = listed(served.app.map(([id, keys]) => [id, keys.join(",")]));
            const library = listed(
                Object.entries(registry).map(([id, entry]) => [id, entry.variants.map((v) => v.key).join(",")]),
            );
            if (app !== library) throw new Error(`${served.title} differs from the app catalog\n${app}\n${library}`);
            const cards = () => page.locator("[data-panel=inspector] button.family").count();
            await until(async () => (await cards()) === served.app.length, "every family in the picker");
            await page.waitForSelector(`.catalog-source:text-is('${served.title}')`);
            await page.waitForSelector(`#status button.engine:has-text('${served.title}')`);
        },
    ],
    [
        "the chart gallery pictures every chart and variant with SeraPlot",
        async (page) => {
            await page.fill(".catalog-search input", "");
            await page.click("button.family:has(span:text-is('Bar'))");
            const counted = () =>
                page.evaluate(async () => {
                    const { families } = await import("./js/engine/families.js");
                    const { store } = await import("./js/core/store.js");
                    const pictured = families.all().filter((family) => family.variants.length).length;
                    const chosen = families.get(store.chart.family);
                    const cards = (name) => document.querySelectorAll(`[data-gallery=${name}] > button`).length;
                    const previews = document.querySelectorAll("[data-gallery=types] .preview").length;
                    return {
                        pictured,
                        previews,
                        types: cards("types"),
                        families: families.all().length,
                        variants: cards("variants"),
                        keys: chosen.variants.map((variant) => variant.key),
                        selector: chosen.selector,
                    };
                });
            const counts = await counted();
            if (counts.types !== counts.families || counts.previews !== counts.pictured)
                throw new Error(`the gallery cards differ from the catalog: ${JSON.stringify(counts)}`);
            if (counts.variants !== counts.keys.length)
                throw new Error(`the variant cards differ from the bar variants: ${JSON.stringify(counts)}`);
            await page.waitForSelector("[data-gallery=types] .preview.drawn img", { timeout: 60000 });
            await page.waitForSelector("[data-gallery=variants] .preview.drawn img", { timeout: 60000 });
            const pictures = await page.evaluate(async () => {
                const drawn = [...document.querySelectorAll("[data-gallery] .preview.drawn img")].slice(0, 4);
                return Promise.all(drawn.map((img) => fetch(img.src).then((answer) => answer.text())));
            });
            if (!pictures.every((svg) => svg.startsWith("<svg") && /<(path|rect|circle|polygon|image)\b/.test(svg)))
                throw new Error("a gallery picture is not a SeraPlot SVG");
            if (pictures.some((svg) => /<text\b/.test(svg) && /<(path|rect|circle)\b/.test(svg)))
                throw new Error("a gallery picture still carries text");
            const unpictured = () =>
                page.evaluate(async () => {
                    const grid = document.querySelector("[data-gallery=types]");
                    for (let top = 0; top <= grid.scrollHeight; top += grid.clientHeight / 2) {
                        grid.scrollTop = top;
                        await new Promise((resolve) => setTimeout(resolve, 50));
                    }
                    return [...grid.querySelectorAll("button .preview")]
                        .filter((node) => !node.querySelector("img"))
                        .map((node) => node.dataset.preview);
                });
            await until(async () => (await unpictured()).length === 0, "a picture on every chart card", 240000).catch(
                async (error) => {
                    throw new Error(`${error.message}: ${(await unpictured()).join(", ")}`);
                },
            );
            const key = counts.keys[1];
            await page.click(`[data-gallery=variants] button[data-variant=${key}]`);
            await page.waitForSelector(`[data-gallery=variants] button.on[data-variant=${key}]`);
            await until(
                async () =>
                    (await page.evaluate(
                        (selector) => import("./js/core/store.js").then(({ store }) => store.chart[selector]),
                        counts.selector,
                    )) === key,
                "the variant card to apply",
            );
            await page.click("[data-shelf=variants] .shelf-head");
            await page.waitForSelector("[data-shelf=variants].closed");
            await page.click("[data-shelf=variants] .shelf-head");
            await page.waitForSelector("[data-shelf=variants]:not(.closed)");
            await page.click(`[data-gallery=variants] button[data-variant=${counts.keys[0]}]`);
        },
    ],
    [
        "the chart types fold, unfold and resize, and remember it",
        async (page) => {
            const head = "[data-shelf=types] .shelf-head";
            const height = () =>
                page.evaluate(
                    () => document.querySelector("[data-shelf=types] .shelf-body").getBoundingClientRect().height,
                );
            const saved = () =>
                page.evaluate(() =>
                    import("./js/layout/preferences.js").then(({ preferences }) => preferences.get("shelf.types", {})),
                );
            await page.click(head);
            await page.waitForSelector("[data-shelf=types].closed .shelf-head[aria-expanded=false]");
            if (await page.locator("[data-shelf=types] button.family").first().isVisible())
                throw new Error("the folded chart types are still shown");
            await page.click(head);
            await page.waitForSelector("[data-shelf=types]:not(.closed) .shelf-head[aria-expanded=true]");
            const start = await height();
            await page.focus("[data-shelf=types] .shelf-grip");
            await page.keyboard.press("ArrowDown");
            await page.keyboard.press("ArrowDown");
            await until(async () => (await height()) === start + 48, "the keyboard to grow the chart types");
            await page.locator("[data-shelf=types] .shelf-grip").scrollIntoViewIfNeeded();
            const grip = await page.locator("[data-shelf=types] .shelf-grip").boundingBox();
            await page.mouse.move(grip.x + grip.width / 2, grip.y + grip.height / 2);
            await page.mouse.down();
            await page.mouse.move(grip.x + grip.width / 2, grip.y + grip.height / 2 - 100, { steps: 5 });
            await page.mouse.up();
            await until(async () => (await height()) === start - 52, "the drag to shrink the chart types");
            const kept = await saved();
            if (kept.open !== true || kept.height !== start - 52)
                throw new Error(`the chart types state was not saved: ${JSON.stringify(kept)}`);
            await page.keyboard.press("End");
            await page.keyboard.press("Home");
            await until(async () => (await saved()).height === 120, "the smallest height");
            await page.dblclick("[data-shelf=types] .shelf-grip");
            await until(async () => (await height()) === 320, "the default height");
        },
    ],
    [
        "a map variant renders and its own parameters are editable",
        async (page) => {
            const source = () => page.evaluate(() => document.querySelector(".chart-frame").src);
            const previous = await source();
            await page.fill(".catalog-search input", "choropleth bivariate");
            await page.click("button.family:visible >> nth=0");
            await page.waitForSelector("[data-param=secondary_values]");
            await until(
                async () => (await source()) !== previous && (await page.locator(".chart-overlay.ready").count()) > 0,
                "the choropleth to render",
                60000,
            );
            const before = await source();
            const chosen = () =>
                page.evaluate(() => import("./js/core/store.js").then(({ store }) => store.chart.params?.map));
            await until(async () => {
                (await chosen()) === "world" || (await page.selectOption("[data-param=map] select", "world"));
                return (await chosen()) === "world";
            }, "the world map to be chosen");
            await until(
                async () => (await page.evaluate(() => document.querySelector(".chart-frame").src)) !== before,
                "the map to render again",
            );
            await page.frameLocator(".chart-frame").locator("svg, canvas").first().waitFor({ timeout: 30000 });
        },
    ],
    [
        "a 3D library chart asks for its required parameters without the example",
        async (page) => {
            await page.fill(".catalog-search input", "arc diagram 3d");
            await page.click("button.family:visible >> nth=0");
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
            await page.uncheck(".param-actions input[type=checkbox]");
            await page.waitForSelector(".chart-overlay.error:has-text('edges_i')", { timeout: 30000 });
            await page.waitForSelector("[data-param=edges_i].missing");
            await page.check(".param-actions input[type=checkbox]");
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
            await page.fill(".catalog-search input", "");
            await page.click("button.family:has(span:text-is('Bar'))");
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
        },
    ],
    [
        "dragging a zoomed chart selects no text",
        async (page) => {
            await page.click(".chart-tool.zoom");
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
            const frame = await (await page.$(".chart-frame")).contentFrame();
            await frame.waitForSelector("svg");
            const box = await page.locator(".chart-frame").boundingBox();
            await page.mouse.move(box.x + box.width * 0.1, box.y + box.height * 0.5);
            await page.mouse.down();
            await page.mouse.move(box.x + box.width * 0.9, box.y + box.height * 0.9, { steps: 12 });
            await page.mouse.up();
            const selected = [
                await page.evaluate(() => String(getSelection())),
                await frame.evaluate(() => String(getSelection())),
            ].join("");
            if (selected) throw new Error(`a zoom drag selected "${selected.slice(0, 40)}"`);
            await page.click(".chart-tool.zoom");
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
        },
    ],
    [
        "charts the bundled engine lacks are drawn by the SeraPlot library in use",
        async (page) => {
            const origin = await page.evaluate(async () => {
                const { catalog, Beyond } = await import("./js/engine/catalog.js");
                if (catalog.source.origin === "engine") return "engine";
                const html = await catalog.draw(
                    "bar",
                    { labels: ["a", "b"], values: [1, 2], width: 320, height: 200 },
                    [{ name: "rotate_labels", args: { angle: 30 } }],
                );
                if (!html.includes("<svg")) throw new Error("the library drew no chart");
                catalog.beyond = new Beyond({ families: ["bar"] }, catalog.beyond.selectors);
                return catalog.source.origin;
            });
            if (origin === "engine") return;
            await page.fill(".catalog-search input", "pie");
            await page.click("button.family:visible >> nth=0");
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
            await page.fill(".catalog-search input", "");
            await page.click("button.family:has(span:text-is('Bar'))");
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
            await page.frameLocator(".chart-frame").locator("svg, canvas").first().waitFor({ timeout: 30000 });
            await page.evaluate(async () => {
                const { catalog } = await import("./js/engine/catalog.js");
                await catalog.load();
            });
        },
    ],
    [
        "chart methods from the library apply in order and reach the code",
        async (page) => {
            const add = async (query, title) => {
                await page.fill(".method-search input", query);
                await page.click(`.method-option:has(.method-name:text-is('${title}'))`);
                await page.waitForSelector(`.methods .method strong:text-is('${title}')`);
                await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
            };
            await page.waitForSelector(".method-filter small:not(:has-text('measuring'))", { timeout: 60000 });
            const frame = () => page.evaluate(() => document.querySelector(".chart-frame").src);
            const plain = await frame();
            await add("highlight", "Highlight");
            await until(async () => (await frame()) !== plain, "the highlighted chart");
            await add("trendline", "Trendline");
            await page.fill(".method-search input", "");
            await page.focus(".methods .method >> nth=1");
            await page.keyboard.press("Alt+ArrowUp");
            await page.waitForSelector(".methods .method >> nth=0 >> strong:text-is('Trendline')");
            await page.click(".chart-tool.code");
            await page.waitForFunction(() => {
                const code = document.querySelector("#code .code-source")?.value ?? "";
                return code.indexOf(".trendline(") > 0 && code.indexOf(".trendline(") < code.indexOf(".highlight(");
            });
            await page.keyboard.press("Escape");
            await page.waitForSelector("#code", { state: "hidden" });
            await page.click(".method-clear");
            await page.waitForSelector(".methods", { state: "detached" });
        },
    ],
    [
        "chart methods left at their defaults draw the documented line and the bar values",
        async (page) => {
            await page.click("button.family:has(span:text-is('Bar'))");
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
            await page.evaluate(async () => {
                const { store } = await import("./js/core/store.js");
                store.setChart({
                    methods: [
                        { name: "hline", enabled: true, args: { value: 100, label: "Target" } },
                        { name: "value_labels", enabled: true, args: {} },
                    ],
                });
            });
            const svg = page.frameLocator(".chart-frame").locator("svg").first();
            let drawn = null;
            await until(
                async () => {
                    drawn = await svg
                        .evaluate(
                            (root) => {
                                const line = root.querySelector("line[stroke-dasharray]");
                                const bars = [...root.querySelectorAll("rect[data-idx][data-v]")];
                                const values = new Set(bars.map((bar) => String(Math.round(Number(bar.dataset.v)))));
                                const labels = [...root.querySelectorAll("text")].filter((text) =>
                                    values.has(text.textContent),
                                );
                                const floor = Math.max(...bars.map((bar) => bar.getBBox().y + bar.getBBox().height));
                                return {
                                    stroke: line?.getAttribute("stroke") ?? null,
                                    bars: bars.length,
                                    labels: labels.length,
                                    grounded: labels.filter((text) => text.getBBox().y > floor).length,
                                };
                            },
                            null,
                            { timeout: 5000 },
                        )
                        .catch(() => null);
                    return drawn?.stroke !== null && drawn?.bars > 0 && drawn.labels >= drawn.bars;
                },
                "the hline and the value labels",
                60000,
            );
            if (!drawn.stroke || drawn.grounded > 0)
                throw new Error(`the defaults did not apply: ${JSON.stringify(drawn)}`);
            await page.evaluate(() =>
                import("./js/core/store.js").then(({ store }) => store.setChart({ methods: [] })),
            );
        },
    ],
    [
        "colors set by a chart method or the theme studio reach the drawn chart",
        async (page) => {
            const painted = (color) =>
                page
                    .frameLocator(".chart-frame")
                    .locator(`svg [fill="${color}" i]`)
                    .first()
                    .waitFor({ state: "attached", timeout: 60000 });
            await page.fill(".method-search input", "palette");
            await page.click(".method-option:has(.method-name:text-is('Palette'))");
            await page.fill(".methods .method:has(strong:text-is('Palette')) input[type='text']", "#ff0000, #00ff00");
            await page.fill(".method-search input", "");
            await painted("#ff0000");
            await page.waitForFunction(() =>
                document.querySelector(".methods .method input[type='text']")?.value.startsWith("#ff0000"),
            );
            await page.click(".method-clear");
            await page.waitForSelector(".methods", { state: "detached" });
            await page.evaluate(() => window.harness.emit("menu", "chart.theme-studio"));
            await page.click("#theme-studio .studio-palette button.tool");
            const swatch = page.locator("#theme-studio .studio-palette input[type='color']").first();
            await swatch.evaluate((input) => {
                input.value = "#00aa55";
                input.dispatchEvent(new Event("input", { bubbles: true }));
            });
            await swatch.focus();
            await page.keyboard.press("Escape");
            await page.waitForSelector("#theme-studio", { state: "hidden" });
            await painted("#00aa55");
            await page.evaluate(async () => {
                const { store } = await import("./js/core/store.js");
                store.setChart({ style: {}, styleKind: "theme", styleName: "" });
            });
        },
    ],
    [
        "the canvas links a dataset to its process and chart, pans and zooms without selecting text and stays fluid with hundreds of cards",
        async (page) => {
            const drop = { action: "keep_where", enabled: true, column: "region", operator: "ne", value: "west" };
            await page.evaluate(
                (step) => import("./js/commands/processes.js").then((m) => m.processes.apply([step])),
                drop,
            );
            await page.click("#toolbar [role='tab']:has-text('Canvas')");
            await page.waitForSelector(".canvas-card[data-kind=dataset]");
            await page.waitForSelector(".canvas-card[data-kind=process]");
            await page.waitForSelector(".canvas-card[data-kind=chart]");
            const linked = await page.evaluate(() => {
                const wires = [...document.querySelectorAll(".canvas-wires path")];
                const from = (kind) => wires.some((path) => path.dataset.from.startsWith(kind));
                const into = (kind) => wires.some((path) => path.dataset.to.startsWith(kind));
                return from("dataset") && into("process") && from("process") && into("chart");
            });
            if (!linked) throw new Error("the canvas does not link the dataset, its process and its chart");
            await page
                .frameLocator(".canvas-card[data-kind=chart] iframe")
                .first()
                .locator("svg")
                .first()
                .waitFor({ timeout: 60000 });
            const view = () => page.evaluate(() => import("./js/core/store.js").then((m) => m.store.canvas.view));
            const before = await view();
            const box = await page.locator(".canvas-board").boundingBox();
            await page.mouse.move(box.x + box.width - 40, box.y + box.height - 120);
            await page.mouse.down();
            await page.mouse.move(box.x + box.width - 240, box.y + box.height - 200, { steps: 10 });
            await page.mouse.up();
            const panned = await view();
            if (panned.x >= before.x) throw new Error("dragging the background did not pan the canvas");
            if (await page.evaluate(() => String(getSelection()))) throw new Error("panning the canvas selected text");
            await page.mouse.wheel(0, -400);
            await until(async () => (await view()).k > panned.k, "the canvas to zoom in");
            const fluid = await page.evaluate(async () => {
                const { space } = await import("./js/commands/canvas.js");
                const { store } = await import("./js/core/store.js");
                const notes = Array.from({ length: 300 }, (_, i) =>
                    space.note((i % 20) * 280, 600 + Math.floor(i / 20) * 180, `n${i}`),
                );
                await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
                const board = document.querySelector(".canvas-board");
                const started = performance.now();
                for (let step = 0; step < 60; step += 1) {
                    space.look({ ...store.canvas.view, x: store.canvas.view.x - 40 });
                    await new Promise((done) => requestAnimationFrame(done));
                }
                const frame = (performance.now() - started) / 60;
                const counts = [Number(board.dataset.cards), Number(board.dataset.mounted)];
                notes.forEach((note) => space.remove(note.id));
                return { frame, counts };
            });
            if (fluid.counts[0] < 300 || fluid.counts[1] >= fluid.counts[0])
                throw new Error(`the canvas mounted ${fluid.counts[1]} of ${fluid.counts[0]} cards`);
            if (fluid.frame > 50) throw new Error(`panning took ${Math.round(fluid.frame)} ms a frame`);
            await page.evaluate(() => import("./js/commands/processes.js").then((m) => m.processes.apply([])));
            await page.click("#toolbar [role='tab']:has-text('Chart')");
        },
    ],
    [
        "craft mode edits the title, a mark and their position as chart methods, with undo and reset",
        async (page) => {
            const calls = () =>
                page.evaluate(async () => {
                    const { store } = await import("./js/core/store.js");
                    return (store.chart.methods ?? []).map((call) => `${call.name}:${JSON.stringify(call.args)}`);
                });
            const holds = (text) => until(async () => (await calls()).some((call) => call.includes(text)), text);
            const frame = page.frameLocator(".chart-frame");
            await page.click(".chart-tool.craft");
            await page.waitForSelector(".craft-panel:not([hidden]) .craft-hint");
            await frame.locator("html.sp-craft .sp-ttl").first().waitFor();
            const picked = page.locator(".craft-head strong:has-text('Title')");
            const pick = async () => {
                await frame.locator(".sp-ttl").first().click();
                return picked.waitFor({ timeout: 2000 }).then(
                    () => true,
                    () => false,
                );
            };
            await until(pick, "the title picked in craft mode");
            await page.fill(".craft-field[data-gesture=color] input[type=text]", "#c2410c");
            await holds('title_color:{"color":"#c2410c"}');
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
            const handle = frame.locator("html.sp-craft .sp-ttl.sp-craft-movable").first();
            const settled = async () => {
                const before = await handle.boundingBox({ timeout: 1000 }).catch(() => null);
                await page.waitForTimeout(250);
                const after = await handle.boundingBox({ timeout: 1000 }).catch(() => null);
                return Boolean(before && after && before.x === after.x && before.y === after.y);
            };
            await until(settled, "the title ready to drag");
            const title = await handle.boundingBox();
            await page.mouse.move(title.x + title.width / 2, title.y + title.height / 2, { steps: 4 });
            await page.waitForTimeout(150);
            await page.mouse.down();
            await page.mouse.move(title.x + title.width / 2 - 120, title.y + title.height / 2, { steps: 10 });
            await page.mouse.up();
            await holds("title_offset");
            const selected = [
                await page.evaluate(() => String(getSelection())),
                await frame.locator("body").evaluate(() => String(getSelection())),
            ].join("");
            if (selected) throw new Error(`a craft drag selected "${selected.slice(0, 40)}"`);
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
            await frame.locator("[data-idx='1']").first().click();
            await page.waitForSelector(".craft-head strong:has-text('Mark')");
            await page.fill(".craft-field[data-gesture=color] input[type=text]", "#0f766e");
            await holds('highlight:{"index":1,"color":"#0f766e"}');
            await page.click(".craft-tool[aria-label='Undo']");
            await until(async () => !(await calls()).some((call) => call.startsWith("highlight")), "the undone mark");
            await page.click(".craft-tool[aria-label='Redo']");
            await holds("highlight");
            await page.click(".craft-tool[aria-label='Reset this element']");
            await until(async () => !(await calls()).some((call) => call.startsWith("highlight")), "the reset mark");
            await page.click(".chart-tool.code");
            await page.waitForFunction(() => {
                const code = document.querySelector("#code .code-source")?.value ?? "";
                return code.includes(".title_color(") && code.includes(".title_offset(");
            });
            await page.keyboard.press("Escape");
            await page.waitForSelector("#code", { state: "hidden" });
            await page.click(".craft-tool[aria-label='Leave craft mode']");
            await page.waitForSelector(".craft-panel", { state: "hidden" });
            await page.click(".method-clear");
            await page.waitForSelector(".methods", { state: "detached" });
        },
    ],
    [
        "the time machine compares moments, restores a checkpoint exactly and branches",
        async (page) => {
            const panel = "[data-panel=timeline]";
            const dialog = ".dialog.moments";
            const machine = (body, arg) => page.evaluate(body, arg);

            const record = () =>
                machine(async () => {
                    const { time } = await import("./js/commands/timeline.js");
                    const done = await time.record();

                    return done?.recorded ?? false;
                });
            const head = () =>
                machine(async () => {
                    const { time } = await import("./js/commands/timeline.js");

                    return time.head;
                });
            const chart = (patch) =>
                machine((wanted) => {
                    return import("./js/core/store.js").then((m) => m.store.setChart(wanted));
                }, patch);

            await record();
            await page.evaluate(() => window.harness.emit("menu", "view.time-machine"));
            await page.waitForSelector(`${panel} .timeline-chart .glyph svg`, { timeout: 60000 });

            const first = (await head()).id;
            const drop = {
                action: "keep_where",
                enabled: true,
                column: "region",
                operator: "ne",
                value: "west",
            };

            await machine((step) => {
                return import("./js/commands/processes.js").then((m) => m.processes.apply([step]));
            }, drop);
            await chart({ family: "line" });
            await until(record, "a new moment");

            const areas = (await head()).changes.map((change) => change.area);

            if (!areas.includes("processes") || !areas.includes("chart")) {
                throw new Error(`the moment lists ${areas.join(", ")}`);
            }

            await machine(async (id) => {
                const { time } = await import("./js/commands/timeline.js");

                await time.checkpoint("before cleanup", time.find(id));
                await time.compare(time.find(id), time.head);
            }, first);

            await page.waitForSelector(`${dialog} .moments-fields td:has-text('family')`);
            await page.click(`${dialog} [role=tab]:has-text('Code')`);
            await page.waitForSelector(`${dialog} .moments-lines .line.added:has-text('west')`);
            await page.click(`${dialog} .dialog-actions button:has-text('Close')`);

            const index = await machine(async (id) => {
                const { time } = await import("./js/commands/timeline.js");

                return time.line.findIndex((moment) => moment.id === id);
            }, first);
            const slider = `${panel} .timeline-scrub`;

            await page.focus(slider);
            await page.keyboard.press("Home");

            for (let step = 0; step < index; step += 1) {
                await page.keyboard.press("ArrowRight");
            }

            await page.waitForSelector(`${panel} .timeline-head strong:has-text('before cleanup')`);
            await page.click(`${panel} .timeline-actions button:has-text('Restore')`);
            await page.waitForSelector(`${panel} .timeline-verdict.exact`, { timeout: 60000 });

            const family = await machine(() => {
                return import("./js/core/store.js").then((m) => m.store.chart.family);
            });

            if (family !== "bar") throw new Error(`the restored chart is a ${family} chart`);

            await chart({ title: "Branched" });

            const branched = async () => {
                await record();

                return machine(() => {
                    const count = ({ store }) => store.timeline?.branches?.length;

                    return import("./js/core/store.js").then(count);
                });
            };

            await until(async () => (await branched()) === 2, "a second branch");
            await page.waitForSelector(`${panel} .timeline-branch select`);

            await machine(async (id) => {
                const { time } = await import("./js/commands/timeline.js");

                await time.restore(time.find(id));
            }, first);
            await page.waitForSelector(`${panel} .timeline-verdict.exact`);

            const stored = () =>
                machine(async () => {
                    const { time } = await import("./js/commands/timeline.js");
                    const listed = await time.load();

                    return { objects: listed.stored.objects, moments: listed.moments.length };
                });
            const passive = () =>
                machine(async () => {
                    const { time, snapshot } = await import("./js/commands/timeline.js");
                    const done = await time.record(snapshot(), false);

                    return done.recorded;
                });

            await page.click(`${panel} .timeline-recording input`);
            await page.waitForSelector(".toast:has-text('Changes are no longer recorded')");
            await chart({ title: "Not recorded" });

            if (await passive()) throw new Error("a change was recorded while recording is off");

            await page.click(`${panel} .timeline-storage button:has-text('Erase…')`);
            await page.click(`${panel} .timeline-erase button:has-text("Erase this project's timeline")`);
            await until(async () => (await stored()).moments === 0, "an empty timeline");

            const left = await stored();

            if (left.objects !== 0) throw new Error(`${left.objects} copies are still stored`);

            await page.click(`${panel} .timeline-recording input`);
            await page.waitForSelector(".toast:has-text('Changes are recorded again')");
            await until(passive, "a moment once recording is back");
        },
    ],
    [
        "the interface switches to French and back",
        async (page) => {
            await page.evaluate(() => window.harness.emit("menu", "view.language-fr"));
            await page.waitForSelector("#toolbar button:has-text('Ouvrir')");
            await page.waitForFunction(() => document.documentElement.lang === "fr");
            await page.evaluate(() =>
                import("./js/commands/scripts.js").then((m) =>
                    m.scripts.list([{ name: "Zones", code: 'table.rename("region", "zone");', enabled: true }]),
                ),
            );
            await page.waitForSelector("[data-panel=scripts] .script-run:has-text('Exécuter')");
            await page.evaluate(() =>
                import("./js/layout/layout.js").then((m) => {
                    m.layout.reveal("code");
                    m.layout.resize("left", m.MIN);
                }),
            );
            await page.waitForSelector("[data-panel=code] .code-tools .tool");
            await page.waitForTimeout(300);
            const clipped = await page.evaluate(() =>
                [
                    ...document.querySelectorAll(
                        "[data-panel=scripts] .process-footer > :is(button, .link), [data-panel=processes] .process-add select, [data-panel=code] .code-tools .tool",
                    ),
                ]
                    .map((element) => {
                        const box = element.getBoundingClientRect();
                        const body = element.closest(".panel-body");
                        const edge =
                            body.getBoundingClientRect().left +
                            body.clientLeft +
                            body.clientWidth -
                            parseFloat(getComputedStyle(body).paddingRight);
                        const text = [...element.childNodes].find((node) => node.nodeType === Node.TEXT_NODE);
                        const range = document.createRange();
                        text && range.selectNodeContents(text);
                        const rects = text ? [...range.getClientRects()] : [];
                        const wrapped = rects.some((r) => r.top - rects[0].top > r.height / 2);
                        const overflow = element.scrollWidth > element.clientWidth + 1;
                        const outside = box.right > edge + 1;
                        const label = element.getAttribute("aria-label") ?? element.textContent.trim();
                        return overflow || outside || wrapped
                            ? `${label} (${element.scrollWidth}/${element.clientWidth}, right ${Math.round(box.right)}/${Math.round(edge)}, ${wrapped ? "wrapped" : "one line"})`
                            : null;
                    })
                    .filter(Boolean),
            );
            await page.evaluate(() =>
                import("./js/layout/layout.js").then((m) => {
                    m.layout.fold("code");
                    m.layout.resize("left", 248);
                }),
            );
            await page.evaluate(() => import("./js/commands/scripts.js").then((m) => m.scripts.list([])));
            if (clipped.length) throw new Error(`clipped in French: ${clipped.join(", ")}`);
            const said = await page.evaluate(() =>
                import("./js/core/i18n.js").then(({ translator }) =>
                    [
                        "Sepal and petal sizes of three species",
                        "Monthly revenue, units and margin by region and channel",
                        "3 of 10",
                        "Sort ascending by revenue",
                    ].map((text) => translator.text(text)),
                ),
            );
            const wanted = [
                "Sepal and petal sizes of three species",
                "Monthly revenue, units and margin by region and channel",
                "3 sur 10",
                "Tri croissant par revenue",
            ];
            if (JSON.stringify(said) !== JSON.stringify(wanted)) throw new Error(`translated ${JSON.stringify(said)}`);
            await page.evaluate(() => window.harness.emit("menu", "view.language-en"));
            await page.waitForSelector("#toolbar button:has-text('Open')");
        },
    ],
    [
        "every command of the native menus has a handler",
        async (page) => {
            const missing = await page.evaluate(() =>
                Promise.all([import("./js/core/ipc.js"), import("./js/commands/registry.js")]).then(
                    async ([ipc, registry]) =>
                        (await ipc.call("app.commands"))
                            .map((entry) => entry.id)
                            .filter((id) => !registry.commands.get(id)),
                ),
            );
            if (missing.length) throw new Error(`no handler for ${missing.join(", ")}`);
        },
    ],
    [
        "the charts and the dashboard are presented full screen",
        async (page) => {
            await page.keyboard.press("ControlOrMeta+Shift+D");
            await page.keyboard.press("F5");
            await page.waitForSelector("#present:not([hidden]) .present-frame", { timeout: 30000 });
            await page.waitForFunction(() => document.querySelector(".present-count")?.textContent === "1 / 2");
            await page.keyboard.press("ArrowRight");
            await page.waitForFunction(() => document.querySelector(".present-count")?.textContent === "2 / 2");
            await page
                .frameLocator(".present-frame >> nth=0")
                .locator("svg, canvas")
                .first()
                .waitFor({ timeout: 30000 });
            await page.keyboard.press("Escape");
            await page.waitForSelector("#present", { state: "hidden" });
        },
    ],
    [
        "publish writes a site with snippets, refreshes it from a URL and writes one HTML file",
        async (page) => {
            const dialog = ".dialog.publish";
            const site = resolve(out, "published");
            const single = resolve(out, "published.html");
            const choose = (label) => page.click(`${dialog} [role=radio]:has-text('${label}')`);
            const measured = () => page.waitForSelector(`${dialog} .publish-total strong`);

            rmSync(site, { recursive: true, force: true });
            rmSync(single, { force: true });

            await page.evaluate(() => window.harness.emit("menu", "file.publish"));
            await page.waitForSelector(`${dialog} .publish-budget .glyph svg`, { timeout: 60000 });

            await choose("Every chart tab");
            await choose("A site folder");
            await measured();

            await page.evaluate((path) => window.harness.answers.open.push(path), site);
            await page.click(`${dialog} .dialog-actions button:has-text('Publish')`);
            await page.waitForSelector(`${dialog} .publish-snippets:not([hidden]) pre`);

            const charts = readdirSync(resolve(site, "charts"));
            const pages = charts.filter((name) => name.endsWith(".html"));
            const wanted = ["index.html", "embed.html", "data.json", "style.css"];

            if (!wanted.every((name) => existsSync(resolve(site, name)))) {
                throw new Error(`the site holds ${readdirSync(site).join(", ")}`);
            }

            if (!pages.length || !charts.some((name) => name.endsWith(".svg"))) {
                throw new Error(`the charts folder holds ${charts.join(", ")}`);
            }

            const chart = readFileSync(resolve(site, "charts", pages[0]), "utf8");

            if (!chart.includes("srcdoc=") || !chart.includes("&lt;svg")) {
                throw new Error("the chart page does not hold the SeraPlot chart");
            }

            const snippets = await page.$$eval(`${dialog} .publish-snippet pre`, (all) => {
                return all.map((pre) => pre.textContent).join("\n");
            });

            for (const part of ['<iframe src="charts/', "](charts/", "IFrame("]) {
                if (!snippets.includes(part)) throw new Error(`no snippet holds ${part}`);
            }

            const taken = resolve(out, "published-taken");
            const conflict = `${dialog} .publish-conflict:not([hidden])`;
            const held = (name) => readFileSync(resolve(taken, name), "utf8");

            rmSync(taken, { recursive: true, force: true });
            mkdirSync(taken);
            writeFileSync(resolve(taken, "index.html"), "mine");
            writeFileSync(resolve(taken, "notes.txt"), "mine");

            await page.evaluate((path) => window.harness.answers.open.push(path), taken);
            await page.click(`${dialog} .dialog-actions button:has-text('Publish')`);
            await page.waitForSelector(`${conflict} .publish-files li:text-is('index.html')`);

            const named = await page.locator(`${conflict} .publish-files li`).count();

            if (named !== 1 || held("index.html") !== "mine" || readdirSync(taken).length !== 2) {
                throw new Error(`${named} files are named and the folder holds ${readdirSync(taken).join(", ")}`);
            }

            await page.screenshot({ path: resolve(out, "publish-conflict.png") });
            await page.click(`${conflict} button:has-text('Replace these files')`);
            await page.waitForSelector(`${dialog} .publish-conflict`, { state: "hidden" });

            if (!held("index.html").includes("charts/")) {
                throw new Error("the confirmed files were not replaced");
            }

            if (held("notes.txt") !== "mine") throw new Error("another file of the folder changed");

            await page.waitForSelector(`${dialog} .publish-snippets:not([hidden]) pre`);
            await page.evaluate((path) => window.harness.answers.open.push(path), taken);
            rmSync(resolve(taken, "style.css"));
            await page.click(`${dialog} .dialog-actions button:has-text('Publish')`);
            await until(() => existsSync(resolve(taken, "style.css")), "the updated site");

            if (await page.locator(conflict).count()) throw new Error("updating a published site asked again");

            const live = resolve(out, "published-live");
            const types = {
                ".html": "text/html",
                ".js": "text/javascript",
                ".wasm": "application/wasm",
                ".json": "application/json",
                ".css": "text/css",
                ".svg": "image/svg+xml",
            };
            const host = createServer((request, response) => {
                const wanted = decodeURIComponent(new URL(request.url, "http://host").pathname);
                const file = resolve(live, `.${wanted}`);

                if (!existsSync(file)) {
                    response.writeHead(404);
                    response.end();

                    return;
                }

                response.writeHead(200, { "content-type": types[extname(file)] ?? "text/plain" });
                response.end(readFileSync(file));
            });

            rmSync(live, { recursive: true, force: true });
            await new Promise((done) => host.listen(0, "127.0.0.1", done));

            const address = `http://127.0.0.1:${host.address().port}`;

            await choose("This chart");
            await choose("Refresh from a URL");
            await page.fill(`${dialog} .publish-url`, `${address}/data.json`);
            const engineRow = `${dialog} .publish-budget .ranked .label:has-text('Engine')`;

            await page.waitForSelector(engineRow);

            await page.evaluate((path) => window.harness.answers.open.push(path), live);
            await page.click(`${dialog} .dialog-actions button:has-text('Publish')`);
            const wasm = resolve(live, "engine", "seraplot_bg.wasm");

            await until(() => existsSync(wasm), "the engine");

            const data = JSON.parse(readFileSync(resolve(live, "data.json"), "utf8"));
            const [slug] = Object.keys(data.charts);

            data.charts[slug].kwargs.title = "Refreshed from the URL";
            writeFileSync(resolve(live, "data.json"), JSON.stringify(data));

            const reader = await page.context().browser().newPage();

            await reader.goto(`${address}/charts/${slug}.html`);
            const refreshed = () => /^\d{4}-/.test(document.body.dataset.refreshed ?? "");

            await reader.waitForFunction(refreshed);
            await reader
                .frameLocator(".frame")
                .locator("svg text:has-text('Refreshed from the URL')")
                .first()
                .waitFor({ timeout: 30000 });

            rmSync(resolve(live, "data.json"));
            await reader.reload();
            await reader.waitForSelector(".stale[title*='404']");
            await reader.close();
            host.close();

            await choose("A snapshot in the pages");

            await choose("This chart");
            await choose("One HTML file");
            await measured();

            await page.evaluate((path) => window.harness.answers.save.push(path), single);
            await page.click(`${dialog} .dialog-actions button:has-text('Publish')`);
            await until(() => existsSync(single), "the published file");

            const offline = await page.context().browser().newPage();

            await offline.goto(pathToFileURL(single).href);
            const drawn = offline.frameLocator(".chart iframe").first().locator("svg").first();

            await drawn.waitFor({ timeout: 30000 });
            await offline.close();

            await page.click(`${dialog} .dialog-actions button:has-text('Close')`);
        },
    ],
    [
        "every control is named and the workspace works from the keyboard",
        async (page) => {
            const unnamed = await page.evaluate(() =>
                [...document.querySelectorAll("button, input, select, textarea, [role=button], [role=tab]")]
                    .filter((el) => el.getClientRects().length)
                    .filter(
                        (el) =>
                            !(
                                el.getAttribute("aria-label") ||
                                el.textContent.trim() ||
                                el.getAttribute("title") ||
                                el.labels?.length ||
                                el.getAttribute("placeholder")
                            ),
                    )
                    .map((el) => el.outerHTML.slice(0, 120)),
            );
            if (unnamed.length) throw new Error(`controls without a name: ${unnamed.join(" | ")}`);
            const inside = (selector) =>
                page.evaluate(
                    (selector) => document.querySelector(selector).contains(document.activeElement),
                    selector,
                );
            await page.locator("#toolbar [role='tab'][aria-selected='true']").focus();
            await page.keyboard.press("F6");
            if (!(await inside("#dock-left"))) throw new Error("F6 did not reach the left panels");
            await page.keyboard.press("Shift+F6");
            if (!(await inside("#toolbar"))) throw new Error("Shift+F6 did not go back to the toolbar");
            await page.locator("#toolbar [role='tab'][aria-selected='true']").focus();
            await page.keyboard.press("ArrowLeft");
            await page.waitForFunction(
                () => document.querySelector("#toolbar [role=tab][aria-selected=true]")?.textContent === "Data",
            );
            await page.keyboard.press("ArrowRight");
            await page.waitForFunction(
                () => document.querySelector("#toolbar [role=tab][aria-selected=true]")?.textContent === "Chart",
            );
            const width = async () => Number(await page.getAttribute("#split-left", "aria-valuenow"));
            const before = await width();
            await page.focus("#split-left");
            await page.keyboard.press("ArrowRight");
            await until(async () => (await width()) === before + 16, "the splitter to widen the panels");
            await page.focus("[data-panel=datasets] button.fold");
            await page.keyboard.press("Alt+ArrowRight");
            await page.waitForSelector("#dock-right [data-panel=datasets]");
            await page.waitForFunction(() =>
                document.activeElement?.matches("#dock-right [data-panel=datasets] button.fold"),
            );
            await page.keyboard.press("Alt+ArrowLeft");
            await page.waitForSelector("#dock-left [data-panel=datasets]");
            await page.keyboard.press("ControlOrMeta+Shift+D");
            await page.click("#toolbar [role='tab']:has-text('Dashboard')");
            const head = page.locator(".tile-head").first();
            await head.focus();
            const left = await head.evaluate((el) => el.parentElement.style.left);
            await page.keyboard.press("ArrowRight");
            await until(
                async () => (await head.evaluate((el) => el.parentElement.style.left)) !== left,
                "the tile to move",
            );
            await page.click("#toolbar [role='tab']:has-text('Chart')");
        },
    ],
    [
        "the chart round-trips through its Python code",
        async (page) => {
            await page.click(".chart-tool.code");
            await page.waitForFunction(() => document.querySelector("#code .code-source")?.value.includes("sp.bar("));
            const code = await page.inputValue("#code .code-source");
            await page.fill("#code .code-source", code.replace(/sp\.bar\("[^"]*"/, 'sp.bar("Round trip"'));
            await page.click("#code button:has-text('Open as chart')");
            await page.frameLocator(".chart-frame").locator("text=Round trip").first().waitFor({ timeout: 60000 });
            const bound = await page.evaluate(() => document.querySelector("#code").hidden);
            if (!bound) throw new Error("the code dialog stayed open");
        },
    ],
    [
        "a library chart round-trips through its Python code",
        async (page) => {
            await page.click("button.family:has(span:text-is('Arc diagram'))");
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
            await page.click(".chart-tool.code");
            await page.waitForFunction(() =>
                document.querySelector("#code .code-source")?.value.includes("sp.arc_diagram("),
            );
            await page.click("#code button:has-text('Open as chart')");
            await page.waitForFunction(async () => {
                const { store } = await import("./js/core/store.js");
                return store.chart.family === "arc_diagram" && store.chart.example === false;
            });
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
            await page.waitForSelector("[data-param=edges_i]");
        },
    ],
    [
        "a Python script opens from disk, runs and is saved again",
        async (page) => {
            const script = resolve(out, "count.py");
            const copy = resolve(out, "copy.py");
            writeFileSync(script, 'print(len(rows), "rows")\n');
            await page.evaluate(() => window.harness.emit("menu", "view.scripts"));
            await page.evaluate((path) => window.harness.answers.open.push(path), script);
            await page.click("[data-panel=scripts] button:has-text('Open file')");
            await page.waitForSelector("#python:not([hidden]) .python-file:text-is('count.py')");
            await page.click("#python .python-run");
            await page.waitForSelector("#python .python-status.ok", { timeout: 60000 });
            const log = await page.textContent("#python .python-log");
            if (!log.includes("rows")) throw new Error(`unexpected output ${log}`);
            await page.evaluate((path) => window.harness.answers.save.push(path), copy);
            await page.click("#python button:has-text('Save as')");
            await until(() => existsSync(copy) && readFileSync(copy, "utf8").includes("len(rows)"), "copy.py");
            await page.click("#python button:has-text('Close')");
        },
    ],
    [
        "a DataFrame left in result comes back from the Python dialog as a dataset",
        async (page) => {
            const before = await page.evaluate(() => import("./js/core/store.js").then((m) => m.store.active));
            await page.evaluate(() => import("./js/commands/actions.js").then((m) => m.actions.python.open()));
            await page.waitForSelector("#python:not([hidden])");
            const first = 'result = df.head(3).copy()\nresult["twice"] = 2\nprint("made")\n';
            await page.fill("#python .python-code", first);
            await page.click("#python .python-run");
            await page.waitForSelector("#python .python-result-name:has-text('result')", { timeout: 60000 });
            const note = await page.textContent("#python .python-result .python-result-note");
            if (!/^3 rows/.test(note)) throw new Error(`result described as ${note}`);
            await page.fill("#python .python-code", "result = df.head(2)\n");
            await page.click("#python .python-run");
            await until(
                async () => /^2 rows/.test(await page.textContent("#python .python-result .python-result-note")),
                "the second result",
            );
            const made = await page.evaluate(() =>
                import("./js/core/store.js").then((m) => m.store.datasets.filter((d) => d.name === "result").length),
            );
            if (made !== 1) throw new Error(`${made} result datasets after two runs`);
            await page.click("#python .python-result-open");
            await page.waitForSelector("[data-panel=datasets] .datasets li.on:has-text('result')");
            const id = await page.evaluate(() => import("./js/core/store.js").then((m) => m.store.active));
            await page.evaluate(
                ([gone, back]) =>
                    import("./js/commands/actions.js").then(async ({ actions }) => {
                        await actions.close(gone);
                        await actions.activate(back);
                    }),
                [id, before],
            );
        },
    ],
    [
        "the pipeline editor indents with Tab without a page error",
        async (page) => {
            const errors = [];
            const caught = (error) => errors.push(error.message);
            page.on("pageerror", caught);
            try {
                await page.evaluate(() => import("/js/commands/registry.js").then((m) => m.commands.run("data.flow")));
                const code = page.locator("#flow:not([hidden]) .flow-code");
                await code.waitFor();
                await code.fill("rows = [1, 2]");
                await code.press("End");
                await code.press("Tab");
                const value = await code.inputValue();
                if (!value.endsWith("    ")) throw new Error(`Tab did not indent: ${JSON.stringify(value)}`);
                if (errors.length) throw new Error(errors.join("; "));
                await page.click("#flow button:has-text('Close')");
                await page.waitForSelector("#flow", { state: "hidden" });
            } finally {
                page.off("pageerror", caught);
            }
        },
    ],
    [
        "a notebook opens and runs every cell",
        async (page) => {
            await page.evaluate((path) => window.harness.answers.open.push(path), notebook);
            await page.click("#toolbar button:has-text('Open')");
            await page.waitForSelector("#notebook .notebook-cell");
            await page.click("#notebook button:has-text('Run all')");
            await page.waitForSelector("#notebook .notebook-cell:nth-child(4) .output-frame", { timeout: 60000 });
            const printed = await page.textContent("#notebook .notebook-cell:nth-child(2) .output-text");
            if (!printed.includes("6 rows")) throw new Error(`unexpected output ${printed}`);
            const result = await page.textContent("#notebook .notebook-cell:nth-child(3) .output-text");
            if (!result.includes("'west': 380")) throw new Error(`unexpected result ${result}`);
        },
    ],
    [
        "a new cell runs with Shift+Enter and the notebook saves itself",
        async (page) => {
            await page.click("#notebook .notebook-add button:has-text('Code')");
            await page.keyboard.type("sum(totals.values())");
            await page.keyboard.press("Shift+Enter");
            await page.waitForSelector("#notebook .notebook-cell:nth-child(5) .output-text");
            await until(() => readFileSync(notebook, "utf8").includes('"text/plain": "815"'), "the autosave");
            const saved = JSON.parse(readFileSync(notebook, "utf8"));
            if (saved.nbformat !== 4 || saved.cells.length < 5) throw new Error("the saved notebook is not complete");
        },
    ],
    [
        "changing a cell re-runs the cells that read its variables",
        async (page) => {
            await rewrite(page, 3, ['totals = {"north": 1}', "totals"].join("\n"));
            await page.waitForFunction(
                () =>
                    document.querySelector("#notebook .notebook-cell:nth-child(5) .output-text")?.textContent.trim() ===
                    "1",
                null,
                { timeout: 30000 },
            );
        },
    ],
    [
        "cells that read changed variables are flagged as stale",
        async (page) => {
            await page.click("#notebook .notebook-rerun input");
            await rewrite(page, 3, ['totals = {"north": 2}', "totals"].join("\n"));
            await page.waitForSelector("#notebook .notebook-cell:nth-child(5) .cell-stale", { timeout: 30000 });
            const flagged = await page.locator("#notebook .notebook-cell.stale").count();
            const facts = await page.textContent("#notebook .notebook-cell:nth-child(3) .cell-facts");
            if (flagged !== 2) throw new Error(`expected 2 stale cells, found ${flagged}`);
            if (!/ms/.test(facts) || !/iB/.test(facts)) throw new Error(`missing run facts: ${facts}`);
        },
    ],
    [
        "a running cell can be interrupted",
        async (page) => {
            await rewrite(page, 6, ["import time", "while True:", "    time.sleep(0.05)"].join("\n"));
            await page.waitForSelector("#notebook .notebook-cell.running", { timeout: 30000 });
            await page.click("#notebook .notebook-head button:has-text('Interrupt')");
            await page.waitForSelector("#notebook .notebook-cell:nth-child(6) .output-text.error", { timeout: 30000 });
            const error = await page.textContent("#notebook .notebook-cell:nth-child(6) .output-text.error");
            if (!error.includes("KeyboardInterrupt")) throw new Error(`unexpected error ${error}`);
        },
    ],
    [
        "a missing module offers to install it",
        async (page) => {
            await page.click("#notebook .notebook-add button:has-text('Code')");
            await rewrite(page, 7, "import sera_missing_module");
            await page.waitForSelector("#notebook .cell-install:has-text('Install sera_missing_module')", {
                timeout: 30000,
            });
        },
    ],
    [
        "a notebook chart opens in the studio and goes back to its cell",
        async (page) => {
            await page.click("#notebook .notebook-add button:has-text('Code')");
            await rewrite(
                page,
                8,
                ["import seraplot as sp", 'sp.pie("Share", labels=["a", "b"], values=[3, 5])'].join("\n"),
            );
            await page.click(
                "#notebook .notebook-cell:nth-child(8) button[aria-label='Edit this chart in the studio']",
            );
            await page.frameLocator(".chart-frame").locator("text=Share").first().waitFor({ timeout: 60000 });
            await page.click(".chart-tool.code");
            await page.click("#code button:has-text('Update cell 8')");
            await page.waitForSelector("#notebook .notebook-cell:nth-child(8)");
            await until(() => readFileSync(notebook, "utf8").includes("chart = ("), "the updated cell");
            const saved = JSON.parse(readFileSync(notebook, "utf8"));
            const source = saved.cells[7].source.join("");
            if (!source.includes('sp.pie("Share", labels=[') || !source.endsWith("chart"))
                throw new Error(`unexpected cell ${source}`);
        },
    ],
    [
        "the variable inspector lists what the kernel holds",
        async (page) => {
            await page.click("#notebook .notebook-head button:has-text('Variables')");
            await page.waitForSelector("#notebook .variables-table td:text-is('totals')", { timeout: 30000 });
            const names = await page.locator("#notebook .variables-table tbody td:first-child").allTextContents();
            if (!names.includes("rows") || names.includes("time")) throw new Error(`unexpected variables ${names}`);
        },
    ],
    [
        "a data frame shows as an interactive table",
        async (page) => {
            await page.click("#notebook .notebook-add button:has-text('Code')");
            await rewrite(
                page,
                8,
                [
                    "import pandas as pd",
                    'frame = pd.DataFrame({"region": [r["region"] for r in rows], "revenue": [int(r["revenue"]) for r in rows]})',
                    "frame",
                ].join("\n"),
            );
            const table = "#notebook .notebook-cell:nth-child(8) .output-table";
            await page.waitForSelector(table, { timeout: 30000 });
            await page.click(`${table} th:has-text('revenue') button`);
            await page.click(`${table} th:has-text('revenue') button`);
            const top = await page.textContent(`${table} tbody tr:first-child td:last-child`);
            if (top.trim() !== "200") throw new Error(`sorting gave ${top} first`);
            await page.fill(`${table} .table-filter`, "west");
            const kept = await page.locator(`${table} tbody tr`).count();
            if (kept !== 2) throw new Error(`the filter kept ${kept} rows`);
        },
    ],
    [
        "a data frame opens in the data grid",
        async (page) => {
            await page.click("#notebook .notebook-variables tr:has(td:text-is('frame')) .variable-open");
            await page.waitForSelector("[data-panel=datasets] .datasets li.live.on:has-text('frame')", {
                timeout: 30000,
            });
            await page.waitForSelector("#table .grid-row:has-text('west')");
            await page.click("#toolbar button:has-text('Notebook')");
            await page.waitForSelector("#notebook .notebook-cell");
        },
    ],
    [
        "charts open in their panel and save without editing the notebook",
        async (page) => {
            await page.click("#notebook .notebook-add button:has-text('Code')");
            await rewrite(
                page,
                9,
                [
                    "class Chart:",
                    "    def _repr_svg_(self):",
                    '        return \'<svg xmlns="http://www.w3.org/2000/svg" width="240" height="80"><rect width="240" height="80" fill="#4f7cff"/></svg>\'',
                    "Chart()",
                ].join("\n"),
            );
            const chart = page.locator("#notebook .notebook-cell:nth-child(9) .output-chart");

            await chart.hover({ timeout: 60000 });
            await chart.locator(".output-open").click({ timeout: 60000 });
            await page.waitForSelector("#figures .figure-item[aria-selected='true']");
            const target = resolve(out, "figure.svg");
            await page.evaluate((path) => window.harness.answers.save.push(path), target);
            await page.click("#figures button:has-text('Save as')");
            await until(() => existsSync(target) && readFileSync(target, "utf8").includes("<rect"), "figure.svg");
        },
    ],
    [
        "the kernel dialog lists Python installs and installs packages",
        async (page) => {
            await page.click("#figures button:has-text('Close')");
            await page.click("#notebook .notebook-kernel");
            await page.waitForSelector("#kernel .kernel-item", { timeout: 60000 });
            await page.fill("#kernel .kernel-packages", "pip");
            await page.click("#kernel button:has-text('Install')");
            await page.waitForFunction(
                () =>
                    /already satisfied|Successfully installed/.test(
                        document.querySelector("#kernel .kernel-output")?.textContent,
                    ),
                null,
                { timeout: 120000 },
            );
        },
    ],
    [
        "the run history compares two runs and goes back to the earlier one",
        async (page) => {
            await page.click("#kernel button:has-text('Close')");
            await page.click("#notebook .notebook-add button:has-text('Code')");
            await rewrite(page, 10, "marker = 1\nmarker");
            await page.waitForSelector("#notebook .notebook-cell:nth-child(10) .output-text:text-is('1')", {
                timeout: 30000,
            });
            await rewrite(page, 10, "marker = 2\nmarker");
            await page.waitForSelector("#notebook .notebook-cell:nth-child(10) .output-text:text-is('2')", {
                timeout: 30000,
            });
            await page.click("#notebook .notebook-head button:has-text('History')");
            await page.waitForSelector("#history .travel-item:nth-child(2)");
            await page.click("#history .travel-item:nth-child(2)");
            await page.waitForSelector("#history .travel-variables td:text-is('marker')");
            const changed = await page.locator("#history .travel-cell").count();
            if (changed !== 1) throw new Error(`${changed} cells differ between the two runs`);
            await page.click("#history button:has-text('Go back here')");
            await page.waitForFunction(
                () =>
                    document.querySelector("#notebook .notebook-cell:nth-child(10) textarea")?.value ===
                    "marker = 1\nmarker",
            );
            await page.click("#notebook .notebook-add button:has-text('Code')");
            await rewrite(page, 11, "marker * 10");
            await page.waitForSelector("#notebook .notebook-cell:nth-child(11) .output-text:text-is('10')", {
                timeout: 30000,
            });
        },
    ],
    [
        "the notebook turns into an HTML and a PDF report",
        async (page) => {
            await page.click("#notebook .notebook-head button:has-text('Report')");
            await page.waitForSelector("#report .report-cell:nth-child(11)");
            await page.selectOption("#report .report-cell:nth-child(2) select", "all");
            await page.selectOption("#report .report-cell:nth-child(3) select", "hidden");
            const html = resolve(out, "review.html");
            await page.evaluate((path) => window.harness.answers.save.push(path), html);
            await page.click("#report button:has-text('Export HTML')");
            await until(() => existsSync(html), "review.html");
            const written = readFileSync(html, "utf8");
            if (
                !written.includes("<h1>Sales review</h1>") ||
                !written.includes("DictReader") ||
                written.includes("'North':")
            )
                throw new Error("the HTML report does not follow the chosen cells");
            const pdf = resolve(out, "review.pdf");
            await page.evaluate((path) => window.harness.answers.save.push(path), pdf);
            await page.click("#report button:has-text('Export PDF')");
            await until(
                () => existsSync(pdf) && readFileSync(pdf).subarray(0, 5).toString() === "%PDF-",
                "review.pdf",
                60000,
            );
            const saved = JSON.parse(readFileSync(notebook, "utf8"));
            if (saved.cells[2].metadata?.sera?.report !== "hidden") throw new Error("the report choices are not saved");
        },
    ],
    [
        "a guest edits a shared notebook in a live session",
        async (page) => {
            await page.click("#report button:has-text('Close')");
            const guestPort = port + 1;
            const guest = spawn(
                harness,
                [
                    "--port",
                    String(guestPort),
                    "--ui",
                    "ui",
                    "--shim",
                    "e2e/harness.js",
                    "--config",
                    resolve(out, "guest"),
                ],
                { cwd: root, stdio: "inherit" },
            );
            const other = await page.context().browser().newPage();

            const slow = async (route) => {
                const { endpoint } = route.request().postDataJSON();

                if (endpoint === "live.poll") await new Promise((done) => setTimeout(done, 800));

                await route.continue();
            };

            try {
                await other.route("**/call", slow);

                const home = `http://127.0.0.1:${guestPort}/index.html`;
                await until(
                    () =>
                        fetch(home).then(
                            (r) => r.ok,
                            () => false,
                        ),
                    "the guest harness",
                );
                await page.click("#notebook .notebook-share");
                await page.waitForSelector("#notebook .notebook-share.shared");
                await page.evaluate(() =>
                    import("./js/commands/live.js").then((m) => m.live.host("Ada", "editor", "local")),
                );
                const code = await page.evaluate(() => import("./js/core/store.js").then((m) => m.store.live.code));
                await other.goto(home);
                await other.waitForFunction(() => document.querySelector("#toolbar")?.childElementCount > 0);
                await other.evaluate(
                    (join) => import("./js/commands/live.js").then((m) => m.live.join(join, "Bob")),
                    code,
                );
                await other.waitForSelector(".live-notebook-name:has-text('review.ipynb')", {
                    state: "attached",
                    timeout: 20000,
                });
                await other.evaluate(() =>
                    Promise.all([import("./js/core/store.js"), import("./js/commands/notebooks.js")]).then(([s, n]) =>
                        n.notebooks.open(s.store.sharing.shared[0].path),
                    ),
                );
                const timeline = await other.evaluate(() =>
                    import("./js/core/store.js").then((m) => m.store.timeline),
                );

                if (timeline !== null) throw new Error("a guest sees a timeline");

                const area = other.locator("#notebook .notebook-cell:nth-child(3) textarea");
                await area.click();
                await area.fill("totals = {'shared': 1}\ntotals");
                await page.waitForSelector("#notebook .cell-person:has-text('Bob')", { timeout: 20000 });
                await page.waitForFunction(
                    () =>
                        document
                            .querySelector("#notebook .notebook-cell:nth-child(3) textarea")
                            ?.value.includes("'shared'"),
                    null,
                    { timeout: 20000 },
                );
                await page.evaluate(() => import("./js/commands/live.js").then((m) => m.live.stop()));
            } finally {
                await other.close();
                guest.kill();
            }
        },
    ],
    [
        "the memory profiler shows each run, the variables and the types",
        async (page) => {
            await page.click("#notebook .notebook-head button:has-text('Memory')");
            await page.waitForSelector("#memory .memory-chart iframe", { timeout: 30000 });
            const runs = Number(await page.textContent("#memory .memory-facts dd:nth-of-type(3)"));
            if (!(runs >= 5)) throw new Error(`${runs} runs are recorded`);
            await page.click("#memory .memory-tabs button:has-text('By object')");
            await page.waitForSelector("#memory .memory-table td:text-is('totals')", { timeout: 30000 });
            await page.click("#memory .memory-tabs button:has-text('By type')");
            await page.waitForSelector("#memory .memory-table td:text-is('dict')", { timeout: 30000 });
            await page.click("#memory button:has-text('Close')");
        },
    ],
    [
        "a recording replays as a live stream into a growing table",
        async (page) => {
            const recording = resolve(out, "recording.csv");
            const rows = Array.from({ length: 40 }, (_, i) => `${i},${(i * 7) % 13}`);
            writeFileSync(recording, ["t,value", ...rows, ""].join("\n"));
            await page.evaluate(() => window.harness.emit("menu", "data.stream"));
            await page.selectOption("#stream .stream-feed", "replay");
            await page.fill("#stream .stream-input >> nth=0", recording);
            await page.click("#stream button[type='submit']");
            await page.waitForSelector("#status .stream");
            await until(
                async () => /Stopped · 41 lines/.test(await page.textContent("#status .stream")),
                "the replay to end",
            );
            await until(
                async () => /^40 rows/.test((await page.textContent("#status span.dim")) ?? ""),
                "the table to hold every row",
            );
        },
    ],
    [
        "a filtered dataset goes to the notebook and its result comes back as a live dataset",
        async (page) => {
            await page.click("[data-panel=datasets] .datasets li:not(.live) .entry:has-text('sales.csv')");
            await page.waitForSelector("[data-panel=datasets] .datasets li.on:has-text('sales.csv')");
            await page.waitForSelector(".grid-head .header:has-text('revenue')");
            const keep = { action: "keep_where", enabled: true, column: "region", operator: "ne", value: "west" };
            await page.evaluate((step) => import("./js/commands/processes.js").then((m) => m.processes.apply([step])), {
                ...keep,
                targets: [],
                rows: [],
            });
            await page.waitForSelector("[data-panel=datasets] .datasets li.on:has-text('4 × 3')");
            await page.hover("[data-panel=datasets] .datasets li.on");
            await page.click("[data-panel=datasets] .datasets li.on .send");
            await page.fill("#send .send-variable", "sales");
            await page.click("#send .send-choice button:has-text('pandas')");
            await page.click("#send button:text-is('Send')");
            const linked = "#notebook .notebook-cell:has(.cell-link)";
            await page.waitForSelector(`${linked} .output-table`, { timeout: 60000 });
            const described = await page.textContent(`${linked} .cell-link-source`);
            if (!/sales\.csv · 4 × 3 · 1 app step · pandas/.test(described)) throw new Error(`linked as ${described}`);
            const count = await page.locator("#notebook .notebook-cell").count();
            await page.click("#notebook .notebook-add button:has-text('Code')");
            await rewrite(page, count + 1, 'best = sales[sales["revenue"] > 100]\nlen(best)');
            await page.waitForSelector(`#notebook .notebook-cell:nth-child(${count + 1}) .output-text:text-is('2')`);
            const live = "[data-panel=datasets] .datasets li.live:has-text('best')";
            await page.waitForSelector(live, { timeout: 30000 });
            if (!(await page.textContent(live)).includes("2 × 3")) throw new Error("best is not 2 rows of 3 columns");
            await until(() => readFileSync(notebook, "utf8").includes('"bind"'), "the binding in the notebook file");
            const saved = JSON.parse(readFileSync(notebook, "utf8"));
            const cell = saved.cells.find((c) => c.metadata?.sera?.bind);
            const source = cell.source.join("");
            if (
                cell.metadata.sera.bind.variable !== "sales" ||
                !source.includes("pd.read_csv") ||
                !source.includes("sales = df")
            )
                throw new Error(`unexpected linked cell ${source}`);
            await page.click(`${live} .entry`);
            await page.click("#toolbar button:text-is('Data')");
            await until(
                async () => (await page.locator("#table .grid-row:has-text('north')").count()) === 2,
                "the live rows in the grid",
            );
        },
    ],
    [
        "the live result becomes a chart whose SeraPlot code is a regenerable notebook cell",
        async (page) => {
            const live = "[data-panel=datasets] .datasets li.live:has-text('best')";
            await page.click(`${live} .entry`);
            await page.click("#toolbar [role='tab']:has-text('Chart')");
            await page.fill(".catalog-search input", "");
            await page.click("button.family:has(span:text-is('Bar'))");
            await page.waitForSelector(".chart-overlay.ready", { state: "attached", timeout: 60000 });
            await page.click("#toolbar button:text-is('Notebook')");
            const count = await page.locator("#notebook .notebook-cell").count();
            await page.click("#notebook .notebook-generate");
            await page.click(".context-menu button:has-text('The chart as SeraPlot code')");
            const cell = "#notebook .notebook-cell:has(.cell-origin):has-text('sp.bar(')";
            await page.waitForSelector(cell);
            if ((await page.locator("#notebook .notebook-cell").count()) !== count + 1)
                throw new Error("no chart cell");
            const origin = await page.textContent(`${cell} .cell-origin`);
            if (!/From best · chart.*SeraPlot on best/.test(origin)) throw new Error(origin);
            await until(
                () => readFileSync(notebook, "utf8").includes('"part": "chart"'),
                "the chart origin in the notebook file",
            );
            const saved = JSON.parse(readFileSync(notebook, "utf8"));
            const generated = saved.cells.find((c) => c.metadata?.sera?.generated?.part === "chart");
            const code = generated.source.join("");
            if (generated.metadata.sera.generated.variable !== "best" || !/sp\.bar\(.*values=\[120, 140\]/.test(code))
                throw new Error(`unexpected chart cell ${code}`);
            await page.click(`${cell} .cell-origin button:has-text('Regenerate')`);
            await page.waitForSelector(".toast:has-text('Already up to date with the app')");
            const index = await page.$eval(cell, (node) => Number(node.dataset.index));
            await page.evaluate((i) => import("./js/commands/notebooks.js").then((m) => m.notebooks.remove(i)), index);
            await page.waitForSelector(cell, { state: "detached" });
        },
    ],
    [
        "a linked cell sees the app change and follows it with its dependents",
        async (page) => {
            await page.click("[data-panel=datasets] .datasets li:not(.live) .entry:has-text('sales.csv')");
            await page.waitForSelector("[data-panel=datasets] .datasets li.on:has-text('sales.csv')", {
                state: "attached",
            });
            const keep = (value) =>
                page.evaluate((step) => import("./js/commands/processes.js").then((m) => m.processes.apply([step])), {
                    action: "keep_where",
                    enabled: true,
                    column: "region",
                    operator: "ne",
                    value,
                    targets: [],
                    rows: [],
                });
            await keep("north");
            await page.click("#toolbar button:text-is('Notebook')");
            const linked = "#notebook .notebook-cell:has(.cell-link)";
            await page.waitForSelector(`${linked} .cell-link-drift:has-text('The app changed: now 4 × 3')`);
            await page.click("#notebook label:has-text('Follow the app') input");
            await page.waitForSelector(`${linked} .cell-link-drift`, { state: "detached", timeout: 30000 });
            await keep("south");
            const live = "[data-panel=datasets] .datasets li.live:has-text('best')";
            await until(async () => (await page.textContent(live)).includes("4 × 3"), "best to follow the new filter");
            const described = await page.textContent(`${linked} .cell-link-source`);
            if (!/4 × 3/.test(described)) throw new Error(`linked as ${described}`);
            if ((await page.locator(`${linked} .cell-link-drift`).count()) !== 0) throw new Error("still drifted");
            await until(
                () => readFileSync(notebook, "utf8").includes('"follow": true'),
                "follow saved in the notebook",
            );
        },
    ],
    [
        "cells become a pipeline step that runs on an app dataset and opens in the visualizer",
        async (page) => {
            await page.click("#notebook label:has-text('Follow the app') input");
            const index = await page.$eval("#notebook .notebook-cell:has-text('best = sales')", (n) =>
                Number(n.dataset.index),
            );
            await page.evaluate((i) => import("./js/commands/notebooks.js").then((m) => m.notebooks.select(i)), index);
            await page.evaluate(() => import("./js/commands/registry.js").then((m) => m.commands.run("notebook.step")));
            await page.waitForSelector("#step:not([hidden])");
            if ((await page.inputValue("#step .step-input")) !== "sales")
                throw new Error("the step does not read sales");
            if ((await page.inputValue("#step .step-output")) !== "best")
                throw new Error("the step does not give best");
            await page.fill("#step .step-name-input", "top_sales");
            await page.click("#step button:text-is('Make the step')");
            const strip = "#notebook .notebook-step[data-step='top_sales']";
            await page.waitForSelector(`${strip}:has-text('cell ${index + 1}')`);
            await page.click("[data-panel=datasets] .datasets li:not(.live) .entry:has-text('sales.csv')");
            await page.evaluate((step) => import("./js/commands/processes.js").then((m) => m.processes.apply([step])), {
                action: "keep_where",
                enabled: true,
                column: "region",
                operator: "ne",
                value: "west",
                targets: [],
                rows: [],
            });
            await page.click("#toolbar button:text-is('Notebook')");
            await page.click(`${strip} button:has-text('Run')`);
            await page.waitForSelector(".toast:has-text('top_sales: 4 rows in, 2 rows out as best')", {
                timeout: 30000,
            });
            const live = "[data-panel=datasets] .datasets li.live:has-text('best')";
            await until(async () => (await page.textContent(live)).includes("2 × 3"), "best from the step");
            if (!(await page.textContent(strip)).includes(`cell ${index + 1}`))
                throw new Error("running the step lost its cell");
            await until(() => readFileSync(notebook, "utf8").includes('"top_sales"'), "the step in the notebook file");
            await page.click(`${strip} button:has-text('Visualize')`);
            await page.waitForSelector("#flow:not([hidden])");
            const code = await page.inputValue("#flow .flow-code");
            if (!code.startsWith("# sales comes from the app\nsales = df") || !code.trimEnd().endsWith("df = best"))
                throw new Error(`unexpected step script ${code}`);
            await page.click("#flow button:text-is('Close')");
        },
    ],
    [
        "the app's filters become a notebook cell that regenerates when they change",
        async (page) => {
            await page.click("[data-panel=datasets] .datasets li:not(.live) .entry:has-text('sales.csv')");
            await page.waitForSelector("[data-panel=datasets] .datasets li.on:has-text('sales.csv')", {
                state: "attached",
            });
            const keep = (value) =>
                page.evaluate((step) => import("./js/commands/processes.js").then((m) => m.processes.apply([step])), {
                    action: "keep_where",
                    enabled: true,
                    column: "region",
                    operator: "ne",
                    value,
                    targets: [],
                    rows: [],
                });
            await keep("west");
            await page.waitForSelector("[data-panel=datasets] .datasets li.on:has-text('4 × 3')", {
                state: "attached",
            });
            await page.click("#toolbar button:text-is('Notebook')");
            const before = await page.locator("#notebook .notebook-cell").count();
            await page.click("#notebook .notebook-generate");
            await page.click(".context-menu button:has-text('Read sales.csv')");
            await page.click("#notebook .notebook-generate");
            await page.click(".context-menu button:has-text('Filters and processes · 1 step')");
            const generated = "#notebook .notebook-cell:has(.cell-origin)";
            await until(async () => (await page.locator(generated).count()) === 2, "two generated cells");
            if ((await page.locator("#notebook .notebook-cell").count()) > before + 2) throw new Error("extra cells");
            const filters = `${generated}:has-text('filters and processes')`;
            const origin = await page.textContent(`${filters} .cell-origin`);
            if (!/From sales\.csv · filters and processes.*pandas on sales/.test(origin)) throw new Error(origin);
            if (!(await page.textContent(filters)).includes('"west"')) throw new Error("the filter is not in the cell");
            await keep("south");
            await page.waitForSelector("[data-panel=datasets] .datasets li.on:has-text('4 × 3')", {
                state: "attached",
            });
            await page.click(`${filters} .cell-origin button:has-text('Regenerate')`);
            await until(async () => (await page.textContent(filters)).includes('"south"'), "the regenerated filter");
            await until(
                () => readFileSync(notebook, "utf8").includes('"generated"'),
                "the origin in the notebook file",
            );
            const saved = JSON.parse(readFileSync(notebook, "utf8"));
            const cells = saved.cells.filter((c) => c.metadata?.sera?.generated);
            const parts = cells.map((c) => c.metadata.sera.generated.part).join(",");
            if (parts !== "read,processes") throw new Error(`generated ${parts}`);
            const source = cells[1].source.join("");
            if (
                !source.includes("keep = pd.Series(True, index=sales.index)") ||
                !source.includes("sales = sales[keep]")
            )
                throw new Error(`unexpected code ${source}`);
            const indexes = await page.$$eval(generated, (nodes) => nodes.map((node) => Number(node.dataset.index)));
            for (const index of indexes)
                await page.evaluate((i) => import("./js/commands/notebooks.js").then((m) => m.notebooks.run(i)), index);
            const count = await page.locator("#notebook .notebook-cell").count();
            await page.click("#notebook .notebook-add button:has-text('Code')");
            await rewrite(page, count + 1, "len(sales)");
            await page.waitForSelector(`#notebook .notebook-cell:nth-child(${count + 1}) .output-text:text-is('4')`, {
                timeout: 30000,
            });
            if ((await page.locator(generated).count()) !== 2) throw new Error("running a cell dropped its origin");
        },
    ],
    [
        "a cell output pinned to the dashboard and the presentation follows each run",
        async (page) => {
            await page.click("#toolbar button:text-is('Notebook')");
            const count = await page.locator("#notebook .notebook-cell").count();
            await page.click("#notebook .notebook-add button:has-text('Code')");
            await rewrite(page, count + 1, "pinned = 21\nprint(pinned * 2)");
            const cell = `#notebook .notebook-cell:nth-child(${count + 1})`;
            await page.waitForSelector(`${cell} .output-text:has-text('42')`);
            const pin = `${cell} button[title='Pin the output to the dashboard']`;
            await page.waitForSelector(pin, { state: "attached" });
            await page.$eval(pin, (button) => button.click());
            await page.waitForSelector(`${cell} button[title='Unpin from the dashboard']`, { state: "attached" });
            await page.click("#toolbar button:text-is('Dashboard')");
            const tile = ".tile:has(.tile-title:text-is('pinned = 21'))";
            const shown = page.frameLocator(`${tile} iframe`).locator("pre");
            await until(async () => (await shown.textContent().catch(() => "")).includes("42"), "the pinned output");
            await page.click("#toolbar button:text-is('Notebook')");
            await rewrite(page, count + 1, "pinned = 21\nprint(pinned * 3)");
            await page.click("#toolbar button:text-is('Dashboard')");
            await until(async () => (await shown.textContent().catch(() => "")).includes("63"), "the refreshed pin");
            await page.evaluate(() => import("./js/commands/registry.js").then((m) => m.commands.run("view.present")));
            await page.waitForSelector(".present-dot[title='pinned = 21']", { state: "attached" });
            await page.keyboard.press("Escape");
        },
    ],
    [
        "the appearance keeps a background GIF across a reload and shares app themes",
        async (page) => {
            const gif = resolve(out, "backdrop.gif");
            const shared = resolve(out, "harbor.json");
            const studio = "div#appearance";
            const more = async (nth) => {
                await page.click(`${studio} .studio-more`);
                await page.click(`.context-menu button >> nth=${nth}`);
            };
            const backdrop = () =>
                page.evaluate(() => getComputedStyle(document.querySelector(".app"), "::before").backgroundImage);
            const settings = resolve(out, "config", "settings.json");
            const kept = (text) =>
                until(
                    () => existsSync(settings) && readFileSync(settings, "utf8").includes(text),
                    `settings with ${text}`,
                );
            const appearance = () =>
                page.evaluate(() => import("/js/commands/registry.js").then((m) => m.commands.run("view.appearance")));
            writeFileSync(gif, Buffer.from("R0lGODlhAQABAIAAAP///wAAACH5BAAAAAAALAAAAAABAAEAAAICRAEAOw==", "base64"));
            await page.evaluate((path) => window.harness.answers.open.push(path), gif);
            await appearance();
            await page.click(`${studio} [data-section=backdrop] .studio-logo .tool`);
            await page.waitForSelector(`${studio} .studio-thumb img`);
            await page.click(`${studio} button[type=submit]`);
            await until(async () => (await backdrop()).startsWith('url("blob:'), "the background picture");
            await kept("picture:");
            await page.reload();
            await page.waitForFunction(() => document.documentElement.hasAttribute("data-backdrop"));
            await until(async () => (await backdrop()).startsWith('url("blob:'), "the picture after a reload");
            await appearance();
            await page.selectOption(`${studio} .studio-library select`, "preset:harbor");
            await page.waitForFunction(() => document.documentElement.dataset.theme === "dark");
            await page.fill(`${studio} .studio-library input`, "Harbor night");
            await page.click(`${studio} .studio-library > button.tool:not(.studio-more)`);
            await page.waitForSelector(`${studio} option[value="app-harbor-night"]`, { state: "attached" });
            await page.evaluate((path) => window.harness.answers.save.push(path), shared);
            await more(3);
            await until(() => existsSync(shared) && readFileSync(shared, "utf8").includes("#5cc0b1"), "harbor.json");
            await more(4);
            await until(
                async () => (await page.locator(`${studio} option[value="app-harbor-night"]`).count()) === 0,
                "the theme removal",
            );
            await page.evaluate((path) => window.harness.answers.open.push(path), shared);
            await more(2);
            await page.waitForSelector(`${studio} option[value="app-harbor-night"]`, { state: "attached" });
            await page.click(`${studio} button[type=submit]`);
            await kept("#5cc0b1");
            await page.reload();
            await page.waitForFunction(() => document.documentElement.dataset.theme === "dark");
            const accent = await page.evaluate(() =>
                getComputedStyle(document.documentElement).getPropertyValue("--accent").trim(),
            );
            if (accent !== "#5cc0b1") throw new Error(`the accent is ${accent} after a reload`);
            const ambience = await page.evaluate(() =>
                import("/js/engine/appearance.js").then(({ wardrobe }) => [
                    wardrobe.ambience({}, false).length,
                    wardrobe.ambience({}, true).length,
                ]),
            );
            if (ambience.join() !== "2,0")
                throw new Error(`charts follow the app as ${ambience} on screen and in exports`);
        },
    ],
    [
        "insights rank planted facts as SeraPlot cards that open, pin and stay dismissed",
        async (page) => {
            const path = resolve(out, "orders.csv");
            const regions = ["north", "south", "east", "west"];
            const start = Date.UTC(2022, 0, 1);

            const order = (i) => {
                const day = new Date(start + Math.floor(i * 1.5) * 86400000);
                const region = regions[i % 4];
                const revenue = 100 + i + (region === "west" ? 600 : 0) + (i % 7) * 3;
                const cost = (revenue * 0.6 + (i % 5)).toFixed(1);
                const units = i === 360 ? 90000 : 10 + (i % 9);

                return [day.toISOString().slice(0, 10), region, revenue, cost, units].join(",");
            };

            const rows = Array.from({ length: 720 }, (_, i) => order(i));

            writeFileSync(path, ["day,region,revenue,cost,units", ...rows].join("\n"));

            await page.evaluate((path) => window.harness.answers.open.push(path), path);
            await page.click("#toolbar button:has-text('Open')");
            await page.waitForSelector("text=orders.csv");
            await page.click("#toolbar [role=tab]:has-text('Insights')");

            const card = (detector) => {
                const selector = `#insights .insight[data-detector=${detector}]`;

                return page.locator(selector).first();
            };

            const drawn = () => {
                const frames = () => {
                    const svg = /<svg[\s\S]*(rect|path|circle)/;
                    const selector = "#insights .insight[data-drawn] iframe";
                    const shown = document.querySelectorAll(selector);

                    return [...shown].some((frame) => svg.test(frame.srcdoc));
                };

                return page.evaluate(frames);
            };

            const fromStore = (read) => page.evaluate(read, "./js/core/store.js");

            const boardSize = () => {
                const read = async (module) => {
                    const { store } = await import(module);

                    return store.board.length;
                };

                return fromStore(read);
            };

            const opened = () => {
                const read = async (module) => {
                    const { store } = await import(module);

                    return `${store.mode}:${store.chart.family}`;
                };

                return fromStore(read);
            };

            const dismissals = async () => {
                const read = async () => {
                    const { call } = await import("./js/core/ipc.js");

                    return call("settings.get");
                };

                const settings = await page.evaluate(read);

                return JSON.stringify(settings["insights.dismissed"] ?? {});
            };

            const detectors = ["correlation", "outlier", "segment", "trend", '"tuned.units"'];

            for (const detector of detectors) {
                await card(detector).waitFor({ timeout: 30000 });
            }

            const plugged = await card('"tuned.units"').innerText();

            if (!/units watch[\s\S]*watched by a plugin/i.test(plugged)) throw new Error(plugged);

            await until(drawn, "a card drawn by SeraPlot");

            const statement = await card("correlation").locator(".insight-statement").innerText();

            if (!/revenue.*cost|cost.*revenue/.test(statement)) throw new Error(statement);

            const before = await boardSize();

            await card("trend").locator(".insight-pin").click();
            await until(async () => (await boardSize()) === before + 1, "the pinned trend");

            const outlier = await card("outlier").getAttribute("data-key");

            const gone = async () => {
                const left = page.locator(`#insights .insight[data-key="${outlier}"]`);

                return (await left.count()) === 0;
            };

            await card("outlier").locator(".insight-dismiss").click();
            await until(gone, "the dismissed card to leave");
            const remembered = async () => (await dismissals()).includes(outlier);

            await until(remembered, "the dismissal in the settings");

            await card("correlation").locator(".insight-open").click();
            const scatter = async () => (await opened()) === "chart:scatter";

            await until(scatter, "the correlation opened as a scatter");
        },
    ],
    [
        "data contracts are suggested, saved beside the data, and point at the rows that break them",
        async (page) => {
            const path = resolve(out, "payments.csv");
            const methods = ["card", "transfer", "cash"];
            const start = Date.UTC(2026, 0, 1);
            const inspector = "[data-panel=inspector]";

            const payment = (i) => {
                const day = new Date(start + i * 86400000).toISOString().slice(0, 10);
                const amount = (20 + (i % 37) * 3.5).toFixed(2);

                return [`P${1000 + i}`, methods[i % 3], amount, day].join(",");
            };

            const rows = Array.from({ length: 240 }, (_, i) => payment(i));

            writeFileSync(path, ["id,method,amount,day", ...rows].join("\n"));

            await page.evaluate((path) => window.harness.answers.open.push(path), path);
            await page.click("#toolbar button:has-text('Open')");
            await page.waitForSelector("text=payments.csv");
            await page.click("#toolbar [role=tab]:has-text('Data')");
            await page.waitForSelector(`${inspector} .contract-status.none`);

            const clauses = page.locator("#contract .contract-clause");
            const suggested = async () => (await clauses.count()) >= 6;

            await page.click(`${inspector} .contract-edit`);
            await page.click("#contract .contract-suggest");
            await until(suggested, "suggested rules");
            await page.click("#contract .contract-save");
            await page.waitForSelector(`${inspector} .contract-status.ok`);

            if (!existsSync(resolve(out, "payments.contract.json"))) {
                throw new Error("no contract beside the data");
            }

            const tighten = async () => {
                const { contracts } = await import("./js/commands/contracts.js");
                const range = { rule: "range", column: "amount", params: { min: 0, max: 100 } };

                return contracts.save({ clauses: [...contracts.contract.clauses, range] });
            };

            await page.evaluate(tighten);
            await page.waitForSelector(`${inspector} .contract-status.bad`);
            await page.waitForSelector(".datasets .contract-dot.bad");
            await page.click(`${inspector} .contract-outcome.bad .contract-rows`);

            const found = async () => {
                const { store } = await import("./js/core/store.js");

                return store.find.rows.length > 0;
            };

            const monitor = () => {
                const frame = document.querySelector("[data-panel=inspector] .contract-monitor");

                return /<svg[\s\S]*(path|polyline)/.test(frame?.srcdoc ?? "");
            };

            const journal = async () => {
                const { call } = await import("./js/core/ipc.js");

                return call("journal.list", {});
            };

            await until(() => page.evaluate(found), "the failing rows in the finder");
            await until(() => page.evaluate(monitor), "the monitor drawn by SeraPlot");

            const entries = await page.evaluate(journal);

            if (!JSON.stringify(entries).includes("contract.failed")) {
                throw new Error("no journal entry");
            }
        },
    ],
    [
        "the model lab trains seeded models on time-ordered folds and draws them with SeraPlot",
        async (page) => {
            const path = resolve(out, "houses.csv");
            const sides = ["east", "west", "north"];
            const start = Date.UTC(2023, 0, 1);

            const house = (i) => {
                const day = new Date(start + i * 86400000).toISOString().slice(0, 10);
                const side = sides[i % 3];
                const area = 40 + ((i * 37) % 160);
                const rooms = 1 + ((i * 13) % 6);
                const price = area * 3 + rooms * 10 + (side === "east" ? 80 : 0) + (i % 5);

                return [day, `h${i}`, side, area, rooms, price].join(",");
            };

            const rows = Array.from({ length: 300 }, (_, i) => house(i));

            writeFileSync(path, ["day,code,side,area,rooms,price", ...rows].join("\n"));

            await page.evaluate((path) => window.harness.answers.open.push(path), path);
            await page.click("#toolbar button:has-text('Open')");
            await page.waitForSelector("text=houses.csv");
            await page.click("#toolbar [role=tab]:has-text('Models')");
            await page.waitForSelector("#models .model-learner");

            await page.selectOption("#models .model-target", "price");

            for (const id of ["forest", "neighbours", "tree"]) {
                await page.click(`#models .model-learner[data-learner=${id}]`);
            }

            const board = () => {
                const rows = document.querySelectorAll("#models .model-board tbody tr");

                return [...rows].map((row) => row.innerText.replace(/\s+\d[\d,\s]* ms\s*$/, ""));
            };

            const train = async () => {
                await page.click("#models .model-train");
                await page.waitForSelector("#models .model-board tbody tr");

                return page.evaluate(board);
            };

            const first = await train();

            if (first.length !== 2) throw new Error(first.join(" | "));

            const best = await page.getAttribute("#models .model-board tr.best", "data-learner");

            if (best !== "linear") throw new Error(`best model ${best}`);

            const split = await page.innerText("#models .model-summary dl");

            if (!/Expanding windows ordered by day/.test(split)) throw new Error(split);

            const left = await page.textContent("#models .model-excluded");

            if (!/code/.test(left)) throw new Error(left);

            const drawn = () => {
                const svg = /<svg[\s\S]*(rect|path|circle)/;
                const frames = document.querySelectorAll("#models .model-card[data-drawn] iframe");
                const panels = [...frames].filter((frame) => svg.test(frame.srcdoc));

                return panels.length;
            };

            await until(async () => (await page.evaluate(drawn)) >= 4, "the model panels drawn");

            const again = await train();

            if (JSON.stringify(again) !== JSON.stringify(first)) {
                throw new Error(`a fixed seed repeats: ${first} / ${again}`);
            }

            const exported = await page.evaluate(async () => {
                const { call } = await import("./js/core/ipc.js");
                const { store } = await import("./js/core/store.js");

                const asked = {
                    id: store.active,
                    target: "price",
                    learner: "linear",
                    seed: 42,
                };

                return (await call("models.python", asked)).code;
            });

            if (!/TimeSeriesSplit\(n_splits=5\)/.test(exported)) throw new Error(exported);
            if (!/from sklearn.linear_model import Ridge/.test(exported)) throw new Error(exported);
        },
    ],
];

async function rewrite(page, nth, code) {
    const area = page.locator(`#notebook .notebook-cell:nth-child(${nth}) textarea`);
    await area.click();
    await page.waitForSelector(`#notebook .notebook-cell.selected:nth-child(${nth})`);
    await area.fill(code);
    await area.press("Control+Enter");
}

let failed = false;
const browser = await chromium.launch();
try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, locale: "en-US" });
    page.on("pageerror", (error) => console.error(`page error: ${error.message}`));
    for (const [name, step] of steps) {
        const started = Date.now();
        try {
            await step(page);
            console.log(`ok   ${name} (${Date.now() - started} ms)`);
        } catch (error) {
            failed = true;
            console.error(`FAIL ${name}: ${error.message}`);
            break;
        } finally {
            await page.screenshot({ path: resolve(out, `${steps.findIndex(([n]) => n === name)}.png`) });
        }
    }
} finally {
    await browser.close();
    server.kill();
}
process.exit(failed ? 1 : 0);
