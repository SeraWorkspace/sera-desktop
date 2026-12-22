import { spawn } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { chromium } from "playwright";

const root = resolve(import.meta.dirname, "..");
const out = resolve(root, "target", "e2e");
const port = Number(process.env.E2E_PORT ?? 4173);
const harness =
    process.env.HARNESS ??
    resolve(root, "target", "debug", "examples", process.platform === "win32" ? "harness.exe" : "harness");
const fixture = resolve(root, "e2e", "fixtures", "sales.csv");
const notebook = resolve(out, "review.ipynb");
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
        "the column menu measures a column",
        async (page) => {
            await page.click(".grid-head .header:has-text('revenue')", { button: "right" });
            await page.click(".context-menu button:has-text('Statistics')");
            await page.waitForSelector("#column .kv:has-text('Median')");
            await page.keyboard.press("Escape");
        },
    ],
    [
        "a bar chart is built",
        async (page) => {
            await page.click("#toolbar [role='tab']:has-text('Chart')");
            await page.click("button.family:has-text('Bar')");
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
        "the variable inspector lists what the kernel holds",
        async (page) => {
            await page.click("#notebook .notebook-head button:has-text('Variables')");
            await page.waitForSelector("#notebook .variables-table td:text-is('totals')", { timeout: 30000 });
            const names = await page.locator("#notebook .variables-table tbody td:first-child").allTextContents();
            if (!names.includes("rows") || names.includes("time")) throw new Error(`unexpected variables ${names}`);
        },
    ],
    [
        "the kernel dialog lists Python installs and installs packages",
        async (page) => {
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
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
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
