import { spawn } from "node:child_process";
import { chromium } from "playwright";
import { rmSync, mkdirSync } from "node:fs";
const [, , exe, ui, cfg, port] = process.argv;
rmSync(cfg, { recursive: true, force: true }); mkdirSync(cfg, { recursive: true });
const server = spawn(exe, ["--port", port, "--ui", ui, "--shim", "e2e/harness.js", "--config", cfg], { stdio: "ignore" });
await new Promise((r) => setTimeout(r, 2500));
const browser = await chromium.launch();
try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, locale: "en-US" });
    page.setDefaultTimeout(15000);
    await page.goto(`http://127.0.0.1:${port}/index.html`);
    await page.waitForFunction(() => document.querySelector("#toolbar")?.childElementCount > 0);
    await page.evaluate((p) => window.harness.answers.open.push(p), process.cwd().replaceAll("\\", "/") + "/e2e/fixtures/sales.csv");
    await page.click("#toolbar button:has-text('Open')");
    await page.waitForSelector("text=sales.csv");
    await page.click("#toolbar [role='tab']:has-text('Canvas')");
    await page.waitForSelector(".canvas-card[data-kind=chart]");
    await page.waitForTimeout(3000);
    await page.addStyleTag({ content: process.env.CSS ?? "" });
    const cdp = await page.context().newCDPSession(page);
    for (const rate of [1]) {
        await cdp.send("Emulation.setCPUThrottlingRate", { rate });
        await cdp.send("Performance.enable");
        const read = async () => Object.fromEntries((await cdp.send("Performance.getMetrics")).metrics.map((m) => [m.name, m.value]));
        await browser.startTracing(page, { path: cfg + "/trace.json", categories: ["devtools.timeline", "blink.user_timing", "cc", "blink"] });
        const a = await read();
        const out = await page.evaluate(async () => {
            const { space } = await import("./js/commands/canvas.js");
            const { store } = await import("./js/core/store.js");
            const notes = Array.from({ length: 300 }, (_, i) => space.note((i % 20) * 280, 600 + Math.floor(i / 20) * 180, `n${i}`));
            space.look({ x: 40, y: -500, k: 0.5 });
            await new Promise((d) => requestAnimationFrame(() => requestAnimationFrame(d)));
            await new Promise((d) => setTimeout(d, 1500));
            performance.mark("go");
            const t = performance.now();
            for (let s = 0; s < 60; s++) { space.look({ ...store.canvas.view, x: store.canvas.view.x - 40 }); await new Promise((d) => requestAnimationFrame(d)); }
            const f = (performance.now() - t) / 60;
            performance.mark("end");
            const m = document.querySelector(".canvas-board").dataset.mounted;
            notes.forEach((n) => space.remove(n.id));
            return [f.toFixed(1), m];
        });
        await browser.stopTracing();
        const b = await read();
        console.log("cpu/" + rate, out.join(" ms a frame, mounted "), ["ScriptDuration", "RecalcStyleDuration", "LayoutDuration", "TaskDuration"].map((k) => `${k} ${((b[k] - a[k]) * 1000).toFixed(0)}`).join(" "));
    }
} finally { await browser.close(); server.kill(); }
