import { h, icon } from "../core/dom.js";
import { bytes, count } from "../core/format.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { notebooks } from "../commands/notebooks.js";
import { engine } from "../engine/engine.js";
import { render } from "../notebook/outputs.js";
import { toasts } from "./toast.js";

const MB = 1 << 20;
const KB = 1 << 10;
const GUTTER = 64;
const HEIGHT = 240;
const SHOWN = 24;

const scaled = (unit) => (value) => Number(((value ?? 0) / unit).toFixed(2));
const megabytes = scaled(MB);
const kilobytes = scaled(KB);
const signed = (value) =>
    value === null || value === undefined ? "" : `${value < 0 ? "−" : "+"}${bytes(Math.abs(value))}`;
const stamp = (step) => `[${step.count ?? " "}]`;
const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;
const seconds = (elapsed) => `${((elapsed ?? 0) * 1000).toFixed(0)} ms`;

const LEAKS = new Map([
    [
        "cell",
        (leak) => [
            [h("code", {}, leak.cell || "Empty cell"), " grows memory every time it runs"],
            `${signed(leak.grown)} kept over ${plural(leak.runs - 1, "re-run")}, last at ${stamp(leak)}`,
        ],
    ],
    [
        "type",
        (leak) => [
            [h("code", {}, leak.subject), " objects pile up"],
            `${count(leak.grown)} more stay alive after ${plural(leak.runs - 1, "re-run")} of ${leak.cell}`,
        ],
    ],
    [
        "object",
        (leak) => [
            [h("code", {}, leak.subject), " keeps growing"],
            `${bytes(leak.from)} → ${bytes(leak.to)} over its last ${plural(leak.runs, "change")}`,
        ],
    ],
]);

const table = (columns, rows) =>
    h(
        "table.memory-table",
        {},
        h("thead", {}, h("tr", {}, ...columns.map(([title, , kind = ""]) => h("th", { className: kind }, title)))),
        h(
            "tbody",
            {},
            ...rows.map((row) =>
                h("tr", {}, ...columns.map(([, cell, kind = ""]) => h("td", { className: kind }, cell(row)))),
            ),
        ),
    );

const share = (part, whole) => (whole ? `${((part / whole) * 100).toFixed(1)} %` : "");

class Lens {
    constructor(id, title, family) {
        this.id = id;
        this.title = title;
        this.family = family;
    }

    usable(profile) {
        return this.rows(profile).length > 0;
    }

    rows() {
        return [];
    }

    series() {
        return null;
    }

    empty() {
        return "Run cells to see where the memory goes.";
    }

    async chart(profile, width) {
        const series = this.series(profile);
        if (!series || !series.labels.length) return null;
        const html = await engine.render(this.family, { ...series, width, height: HEIGHT });
        return render({ output_type: "display_data", data: { "text/html": html } });
    }

    table() {
        return null;
    }
}

class TimelineLens extends Lens {
    rows(profile) {
        return profile.steps.filter((step) => step.resident !== null && step.resident !== undefined);
    }

    series(profile) {
        const steps = this.rows(profile);
        return {
            title: "Kernel memory after each run (MiB)",
            labels: steps.map(stamp),
            values: steps.map((step) => megabytes(step.resident)),
        };
    }

    table(profile) {
        const peak = Math.max(...this.rows(profile).map((step) => step.resident));
        return table(
            [
                ["Run", stamp, "mono"],
                ["Cell", (step) => step.label || "Empty cell", "mono wide"],
                ["Kernel memory", (step) => bytes(step.resident), "number"],
                ["Of peak", (step) => share(step.resident, peak), "number"],
            ],
            this.rows(profile).slice(-SHOWN).reverse(),
        );
    }
}

class StepsLens extends Lens {
    rows(profile) {
        return profile.steps.filter((step) => step.delta !== null && step.delta !== undefined);
    }

    series(profile) {
        const steps = this.rows(profile).slice(-SHOWN);
        return {
            title: "Memory change per run (MiB)",
            labels: steps.map(stamp),
            values: steps.map((step) => megabytes(step.delta)),
        };
    }

    table(profile) {
        const rows = [...this.rows(profile)].sort((a, b) => Math.abs(b.delta) - Math.abs(a.delta)).slice(0, SHOWN);
        return table(
            [
                ["Run", stamp, "mono"],
                ["Cell", (step) => step.label || "Empty cell", "mono wide"],
                ["Time", (step) => seconds(step.elapsed), "number"],
                [
                    "Change",
                    (step) => h(`span.memory-delta.${step.delta < 0 ? "down" : "up"}`, {}, signed(step.delta)),
                    "number",
                ],
                ["Kernel memory", (step) => bytes(step.resident), "number"],
            ],
            rows,
        );
    }
}

class ObjectsLens extends Lens {
    rows(profile) {
        return profile.objects.filter((row) => row.size > 0);
    }

    empty() {
        return "No variables yet. Modules, functions and classes are left out.";
    }

    series(profile) {
        const rows = this.rows(profile).slice(0, SHOWN);
        return {
            title: "Variables by size (KiB)",
            labels: rows.map((row) => row.name),
            values: rows.map((row) => kilobytes(row.size)),
        };
    }

    table(profile) {
        const rows = this.rows(profile);
        const total = rows.reduce((sum, row) => sum + row.size, 0);
        return table(
            [
                ["Name", (row) => row.name, "mono"],
                ["Type", (row) => h("span.variable-type", {}, row.type)],
                ["Shape", (row) => row.shape ?? "", "number"],
                ["Size", (row) => bytes(row.size), "number"],
                ["Share", (row) => share(row.size, total), "number"],
            ],
            rows.slice(0, SHOWN * 2),
        );
    }
}

class TypesLens extends Lens {
    rows(profile) {
        return profile.types;
    }

    series(profile) {
        const rows = this.rows(profile).slice(0, 12);
        return {
            title: "Live objects by type",
            labels: rows.map((row) => row.type),
            values: rows.map((row) => row.count),
        };
    }

    table(profile) {
        const last = profile.steps.at(-1)?.types ?? {};
        const top = this.rows(profile)[0]?.count ?? 0;
        return table(
            [
                ["Type", (row) => row.type, "mono wide"],
                ["Live objects", (row) => count(row.count), "number"],
                ["Last run", (row) => (last[row.type] ? `+${count(last[row.type])}` : ""), "number"],
                ["Of top", (row) => share(row.count, top), "number"],
            ],
            this.rows(profile),
        );
    }
}

export const lenses = new Registry();
lenses.register(new TimelineLens("timeline", "Timeline", "area"));
lenses.register(new StepsLens("steps", "By run", "waterfall"));
lenses.register(new ObjectsLens("objects", "By object", "bar"));
lenses.register(new TypesLens("types", "By type", "lollipop"));

const FACTS = [
    ["Kernel now", (profile) => bytes(profile.resident ?? 0)],
    ["Peak", (profile) => bytes(Math.max(profile.resident ?? 0, ...profile.steps.map((step) => step.resident ?? 0)))],
    ["Runs recorded", (profile) => count(profile.steps.length)],
    ["Variables", (profile) => bytes(profile.objects.reduce((sum, row) => sum + (row.size ?? 0), 0))],
];

export class MemoryDialog {
    #profile = null;
    #lens = "timeline";
    #token = 0;

    constructor(root) {
        this.root = root;
        this.intro = h("p.dialog-text");
        this.facts = h("dl.memory-facts");
        this.leaks = h("ul.memory-leaks", { "aria-label": "Possible leaks" });
        this.tabs = h("div.segmented.memory-tabs", { role: "tablist", "aria-label": "Memory view" });
        this.stage = h("div.memory-stage");
        this.dialog = h(
            "div.dialog.memory",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Memory profiler",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Memory profiler"),
            this.intro,
            this.facts,
            this.leaks,
            this.tabs,
            this.stage,
            h(
                "div.dialog-actions",
                {},
                h("button.tool", { type: "button", onclick: () => this.refresh() }, icon("reset"), "Refresh"),
                h("button.tool.primary", { type: "button", onclick: () => this.close() }, "Close"),
            ),
        );
        this.root.append(this.dialog);
    }

    async open() {
        if (!store.notebook) return toasts.show("Open a notebook first");
        this.root.hidden = false;
        await this.refresh();
        this.dialog.querySelector(".dialog-actions .primary").focus();
    }

    close() {
        this.root.hidden = true;
        this.stage.replaceChildren();
    }

    async refresh() {
        try {
            this.#profile = await notebooks.memory();
        } catch (error) {
            return toasts.error(error);
        }
        const profile = this.#profile;
        this.intro.textContent = profile.running
            ? `What ${profile.name} keeps in memory, run by run. Restarting the kernel starts a new record.`
            : `The kernel of ${profile.name} is not running. Run a cell to start recording its memory.`;
        this.facts.replaceChildren(
            ...FACTS.flatMap(([term, value]) => [
                h("dt", {}, term),
                h("dd", {}, profile.running ? value(profile) : "—"),
            ]),
        );
        this.leaks.replaceChildren(...profile.leaks.map((leak) => this.leak(leak)));
        this.leaks.hidden = !profile.leaks.length;
        await this.show(this.#lens);
    }

    leak(found) {
        const [headline, detail] = LEAKS.get(found.detector)?.(found) ?? [[found.detector], ""];
        return h(
            "li.memory-leak",
            { dataset: { detector: found.detector } },
            icon("alert"),
            h("strong", {}, ...headline),
            h("span", {}, detail),
        );
    }

    async show(id) {
        this.#lens = id;
        const token = ++this.#token;
        const profile = this.#profile;
        this.tabs.replaceChildren(
            ...lenses.all().map((lens) =>
                h(
                    "button",
                    {
                        type: "button",
                        role: "tab",
                        "aria-selected": String(lens.id === id),
                        className: lens.id === id ? "on" : "",
                        onclick: () => this.show(lens.id),
                    },
                    lens.title,
                ),
            ),
        );
        const lens = lenses.get(id);
        if (!lens.usable(profile)) return this.stage.replaceChildren(h("p.memory-empty", {}, lens.empty()));
        const drawn = await lens
            .chart(profile, Math.max(480, this.stage.clientWidth - GUTTER))
            .catch((error) => h("p.memory-empty", {}, String(error?.message ?? error)));
        if (token !== this.#token) return;
        this.stage.replaceChildren(
            ...(drawn ? [h("div.memory-chart", {}, drawn)] : []),
            h("div.memory-rows", {}, lens.table(profile)),
        );
    }
}
