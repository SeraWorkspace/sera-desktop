import { spawn } from "node:child_process";
import { chromium } from "playwright";
import { rmSync, mkdirSync } from "node:fs";

const [, , exe, cfg, port, rounds, ...uis] = process.argv;
const styles = {
    asis: ":root{}",
    nogrid: ".canvas-board{background-image:none!important}",
};
const picked = (process.env.STYLES ?? "asis").split(",");

const measure = async (ui, at) => {
    const dir = `${cfg}/${at}`;
    rmSync(dir, { recursive: true, force: true });
    mkdirSync(dir, { recursive: true });
    const args = ["--port", port, "--ui", ui, "--shim", "e2e/harness.js", "--config", dir];
    const server = spawn(exe, args, { stdio: "ignore" });
    await new Promise((r) => setTimeout(r, 2500));
    const browser = await chromium.launch({ args: (process.env.FLAGS ?? "").split(" ").filter(Boolean) });
    try {
        const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, locale: "en-US" });
        page.setDefaultTimeout(30000);
        await page.goto(`http://127.0.0.1:${port}/index.html`);
        await page.waitForFunction(() => document.querySelector("#toolbar")?.childElementCount > 0);
        const file = `${process.cwd().replaceAll("\\", "/")}/e2e/fixtures/sales.csv`;
        await page.evaluate((p) => window.harness.answers.open.push(p), file);
        await page.click("#toolbar button:has-text('Open')");
        await page.waitForSelector("text=sales.csv");
        await page.click("#toolbar [role='tab']:has-text('Canvas')");
        await page.waitForSelector(".canvas-card[data-kind=chart]");
        await page.waitForTimeout(2500);
        for (const name of picked) {
            const tag = await page.addStyleTag({ content: styles[name] });
            for (const k of [0.5, 1, 1.8]) {
                const out = await page.evaluate(async (k) => {
                    const { space } = await import("./js/commands/canvas.js");
                    const { store } = await import("./js/core/store.js");
                    const tick = () => new Promise((d) => requestAnimationFrame(d));
                    const spot = (i) => [(i % 20) * 280, 600 + Math.floor(i / 20) * 180, `n${i}`];
                    const notes = Array.from({ length: 300 }, (_, i) => space.note(...spot(i)));
                    space.look({ x: 40, y: -500 * k, k });
                    await tick();
                    await tick();
                    const started = performance.now();
                    for (let step = 0; step < 60; step += 1) {
                        space.look({ ...store.canvas.view, x: store.canvas.view.x - 40 });
                        await tick();
                    }
                    const frame = (performance.now() - started) / 60;
                    const mounted = document.querySelector(".canvas-board").dataset.mounted;
                    notes.forEach((n) => space.remove(n.id));
                    await tick();
                    return [frame.toFixed(1), mounted];
                }, k);
                console.log(`pan ${ui} ${name} k=${k} ${out[0]} ms, ${out[1]} mounted`);
            }
            await tag.evaluate((node) => node.remove());
        }
    } finally {
        await browser.close();
        server.kill();
    }
};

for (let round = 0; round < Number(rounds); round += 1)
    for (const [at, ui] of uis.entries()) await measure(ui, at).catch((error) => console.log(`error ${error.message}`));
