import { dialog } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { bytes, count } from "../core/format.js";
import { Registry } from "../core/registry.js";
import { actions } from "../commands/actions.js";
import { logs } from "../commands/logs.js";
import { notebooks } from "../commands/notebooks.js";
import { engine } from "../engine/engine.js";
import { render } from "../notebook/outputs.js";
import { toasts } from "./toast.js";

const DELAY = 250;
const HEIGHT = 260;
const GUTTER = 64;
const POINTS = 160;
const FILTERS = [
    { name: "JSON lines", extensions: ["jsonl"] },
    { name: "CSV", extensions: ["csv"] },
];

const clock = (at) => new Date(at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
const millis = (value) =>
    value === null || value === undefined
        ? ""
        : value >= 1000
          ? `${(value / 1000).toFixed(2)} s`
          : `${value.toFixed(1)} ms`;
const plural = (n, word) => `${count(n)} ${word}${n === 1 ? "" : "s"}`;
const signed = (value) => (value ? `${value < 0 ? "−" : "+"}${bytes(Math.abs(value))}` : "");
const flow = (into, out) =>
    into === undefined && out === undefined
        ? ""
        : `${into === undefined ? "·" : count(into)} → ${out === undefined ? "·" : count(out)}`;
const ratio = (hits, misses) => (hits + misses ? `${((hits / (hits + misses)) * 100).toFixed(0)} %` : "—");
const median = (values) => {
    const sorted = [...values].sort((a, b) => a - b);
    return sorted.length ? sorted[Math.floor(sorted.length / 2)] : null;
};

const UNITS = new Map([
    ["ms", millis],
    ["bytes", (value) => (value < 0 ? signed(value) : bytes(value))],
]);
const shown = (unit, value) => (UNITS.get(unit) ?? count)(value);

const COLUMNS = [
    ["", (e) => h("span.logs-level", { dataset: { level: e.level }, title: e.level }), "dot"],
    ["Time", (e) => clock(e.start), "mono"],
    ["Source", (e) => e.source, "source"],
    ["Action", (e) => e.action, "mono"],
    ["Detail", (e) => e.error ?? e.detail, "wide"],
    ["Duration", (e) => millis(e.metrics.duration_ms), "number"],
    ["CPU", (e) => millis(e.metrics.cpu_ms), "number"],
    ["Peak memory", (e) => (e.metrics.memory_peak ? bytes(e.metrics.memory_peak) : ""), "number"],
    ["Rows", (e) => flow(e.metrics.rows_in, e.metrics.rows_out), "number"],
    [
        "Cache",
        (e) =>
            e.metrics.cache_hits || e.metrics.cache_misses
                ? `${e.metrics.cache_hits ?? 0}/${e.metrics.cache_misses ?? 0}`
                : "",
        "number",
    ],
];

const JUMPS = new Map([
    [
        "notebook",
        async (link) => {
            await notebooks.open(link.notebook);
            Number.isInteger(link.cell) && notebooks.select(link.cell);
        },
    ],
    ["scripts", () => actions.reveal("scripts")],
    ["processes", () => actions.reveal("processes")],
]);

const jumpable = (entry) => Object.keys(entry.link ?? {}).find((key) => JUMPS.has(key));

class Lens {
    constructor(id, title, family, series, empty = "Nothing measured yet. Open data or run something.") {
        this.id = id;
        this.title = title;
        this.family = family;
        this.series = series;
        this.empty = empty;
    }

    async chart(measured, width) {
        const series = this.series(measured);
        if (!series?.labels.length) return null;
        const html = await engine.render(this.family, { ...series, width, height: HEIGHT });
        return render({ output_type: "display_data", data: { "text/html": html } });
    }
}

export const lenses = new Registry();
lenses.register(
    new Lens("duration", "Duration", "line", (m) => ({
        title: "Duration of each step (ms)",
        labels: m.timeline.slice(-POINTS).map((t) => clock(t.at)),
        values: m.timeline.slice(-POINTS).map((t) => Number(t.duration.toFixed(2))),
    })),
);
lenses.register(
    new Lens("memory", "Memory", "area", (m) => {
        const points = m.timeline.filter((t) => t.memory > 0).slice(-POINTS);
        return {
            title: "Peak process memory per step (MiB)",
            labels: points.map((t) => clock(t.at)),
            values: points.map((t) => Number((t.memory / (1 << 20)).toFixed(1))),
        };
    }),
);
lenses.register(
    new Lens("slowest", "Slowest steps", "bar", (m) => ({
        title: "Slowest steps (ms)",
        variant: "horizontal",
        labels: m.slowest.map((s) => (s.detail ? `${s.action} · ${s.detail}` : s.action)),
        values: m.slowest.map((s) => Number(s.duration.toFixed(2))),
    })),
);
lenses.register(
    new Lens(
        "errors",
        "Error rate",
        "area",
        (m) =>
            m.failed > 0 && {
                title: "Failed steps over time (%)",
                labels: m.errors.map((e) => clock(e.at)),
                values: m.errors.map((e) => Number((e.rate * 100).toFixed(1))),
            },
        "No step has failed.",
    ),
);
lenses.register(
    new Lens(
        "cache",
        "Cache",
        "bar",
        (m) =>
            m.cache.hits + m.cache.misses > 0 && {
                title: `Cache lookups · ${ratio(m.cache.hits, m.cache.misses)} served from the cache`,
                variant: "horizontal",
                labels: ["Hits", "Misses"],
                values: [m.cache.hits, m.cache.misses],
            },
        "No cache lookup in these steps.",
    ),
);
lenses.register(
    new Lens("sources", "By source", "bar", (m) => ({
        title: "Time spent per source (ms)",
        variant: "horizontal",
        labels: m.sources.map((s) => `${s.source} (${s.count})`),
        values: m.sources.map((s) => Number(s.duration.toFixed(1))),
    })),
);

const FACTS = [
    ["Steps", (m) => count(m.count)],
    ["Failed", (m) => count(m.failed)],
    ["Median duration", (m) => millis(median(m.timeline.map((t) => t.duration)))],
    ["Total time", (m) => millis(m.sources.reduce((sum, s) => sum + s.duration, 0))],
    ["Cache hit ratio", (m) => ratio(m.cache.hits, m.cache.misses)],
];

const option = (value, text, picked) => h("option", { value, selected: value === picked }, text);

export class LogsDialog {
    #found = { entries: [], total: 0, sources: [], levels: [], metrics: [] };
    #measured = null;
    #tab = "entries";
    #lens = "duration";
    #run = null;
    #open = new Set();
    #timer = 0;
    #token = 0;

    constructor(root) {
        this.root = root;
        this.text = h("input.logs-search", {
            type: "search",
            placeholder: "Filter by action, detail or error",
            "aria-label": "Filter logs",
            oninput: () => this.schedule(),
        });
        this.level = h("select", { "aria-label": "Lowest level shown", onchange: () => this.load() });
        this.source = h("select", { "aria-label": "Source", onchange: () => this.load() });
        this.grouped = h("input", { type: "checkbox", onchange: () => this.paint() });
        this.following = h("input", { type: "checkbox", checked: true });
        this.chip = h("button.logs-run", { type: "button", hidden: true, onclick: () => this.pick(null) });
        this.recording = h("select", { "aria-label": "Lowest level recorded", onchange: () => this.record() });
        this.facts = h("dl.logs-facts");
        this.tabs = h("div.segmented.logs-tabs", { role: "tablist", "aria-label": "Logs view" });
        this.lensbar = h("div.segmented.logs-lenses", { role: "tablist", "aria-label": "Metric" });
        this.stage = h("div.logs-stage");
        this.file = h("p.logs-file");
        this.dialog = h(
            "div.dialog.logs",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Logs and run metrics",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Logs and run metrics"),
            this.facts,
            h(
                "div.logs-filters",
                {},
                this.text,
                this.level,
                this.source,
                this.chip,
                h("label.logs-toggle", {}, this.grouped, "Group by run"),
                h("label.logs-toggle", {}, this.following, "Follow live"),
            ),
            h("div.logs-bar", {}, this.tabs, this.lensbar),
            this.stage,
            h(
                "div.dialog-actions",
                {},
                this.file,
                h("label.logs-record", {}, "Record from", this.recording),
                h("button.tool", { type: "button", onclick: () => this.clear() }, "Clear"),
                h("button.tool", { type: "button", onclick: () => this.export() }, icon("download"), "Export…"),
                h("button.tool.primary", { type: "button", onclick: () => this.close() }, "Close"),
            ),
        );
        this.root.append(this.dialog);
        logs.follow(() => this.root.hidden || !this.following.checked || this.schedule()).catch(() => {});
    }

    filter() {
        return {
            text: this.text.value,
            level: this.level.value,
            source: this.source.value,
            ...(this.#run === null ? {} : { run: this.#run }),
        };
    }

    async open() {
        this.root.hidden = false;
        await this.load();
        this.text.focus();
    }

    close() {
        this.root.hidden = true;
        this.stage.replaceChildren();
    }

    schedule() {
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.load(), DELAY);
    }

    async load() {
        try {
            [this.#found, this.#measured] = await Promise.all([logs.list(this.filter()), logs.metrics(this.filter())]);
        } catch (error) {
            return toasts.error(error);
        }
        this.controls();
        this.paint();
    }

    controls() {
        const { levels, sources, file } = this.#found;
        const level = this.level.value;
        const source = this.source.value;
        this.level.replaceChildren(...levels.map((name) => option(name, `${name} and up`, level || "trace")));
        this.source.replaceChildren(
            option("", "All sources", source),
            ...sources.map((name) => option(name, name, source)),
        );
        this.recording.childElementCount ||
            this.recording.replaceChildren(...levels.map((name) => option(name, name, "debug")));
        this.chip.hidden = this.#run === null;
        this.chip.replaceChildren(`Run #${this.#run}`, icon("x"));
        this.file.textContent = file ? `Saved to ${file}` : "";
        this.file.title = file ?? "";
        const measured = this.#measured;
        this.facts.replaceChildren(
            ...FACTS.flatMap(([term, value]) => [h("dt", {}, term), h("dd", {}, value(measured))]),
        );
    }

    paint() {
        this.tabs.replaceChildren(
            ...[
                ["entries", `Entries · ${count(this.#found.total)}`],
                ["metrics", "Metrics"],
            ].map(([id, title]) =>
                h(
                    "button",
                    {
                        type: "button",
                        role: "tab",
                        "aria-selected": String(id === this.#tab),
                        className: id === this.#tab ? "on" : "",
                        onclick: () => this.show(id),
                    },
                    title,
                ),
            ),
        );
        this.lensbar.hidden = this.#tab !== "metrics";
        return this.#tab === "metrics" ? this.chart(this.#lens) : this.entries();
    }

    show(tab) {
        this.#tab = tab;
        this.paint();
    }

    pick(run) {
        this.#run = run;
        this.load();
    }

    record() {
        logs.level(this.recording.value)
            .then(() => toasts.show(`Recording ${this.recording.value} and up`))
            .catch((error) => toasts.error(error));
    }

    row(entry) {
        const open = this.#open.has(entry.id);
        const target = jumpable(entry);
        return [
            h(
                "tr",
                {
                    className: [open && "open", entry.error && "failed"].filter(Boolean).join(" "),
                    tabIndex: 0,
                    onclick: () => this.toggle(entry.id),
                    onkeydown: (e) => e.key === "Enter" && this.toggle(entry.id),
                },
                ...COLUMNS.map(([, cell, kind]) => h("td", { className: kind }, cell(entry))),
                h(
                    "td.jump",
                    {},
                    target &&
                        h(
                            "button.logs-go",
                            {
                                type: "button",
                                title: `Go to the ${target}`,
                                "aria-label": `Go to the ${target}`,
                                onclick: (e) => {
                                    e.stopPropagation();
                                    this.jump(entry, target);
                                },
                            },
                            icon("arrow-right"),
                        ),
                ),
            ),
            open && h("tr.logs-more", {}, h("td", { colSpan: COLUMNS.length + 1 }, this.more(entry))),
        ];
    }

    more(entry) {
        const known = new Map(this.#found.metrics.map((m) => [m.key, m]));
        return h(
            "div.logs-detail",
            {},
            entry.error && h("p.logs-error", {}, entry.error),
            entry.stack.length > 0 && h("p.logs-stack", {}, entry.stack.join(" › ")),
            h(
                "dl.logs-metrics",
                {},
                ...Object.entries(entry.metrics).flatMap(([key, value]) => [
                    h("dt", {}, known.get(key)?.title ?? key),
                    h("dd", {}, shown(known.get(key)?.unit, value)),
                ]),
            ),
            h(
                "p.logs-ids",
                {},
                h(
                    "button.link",
                    {
                        type: "button",
                        onclick: () => this.pick(entry.run),
                    },
                    `Only run #${entry.run}`,
                ),
                ` · step #${entry.id}${entry.parent ? ` inside #${entry.parent}` : ""}`,
                entry.detail && ` · ${entry.detail}`,
            ),
        );
    }

    toggle(id) {
        this.#open.has(id) ? this.#open.delete(id) : this.#open.add(id);
        this.entries();
    }

    async jump(entry, target) {
        try {
            await JUMPS.get(target)(entry.link);
            this.close();
        } catch (error) {
            toasts.error(error);
        }
    }

    runs(entries) {
        const groups = new Map();
        entries.forEach((entry) => groups.set(entry.run, [...(groups.get(entry.run) ?? []), entry]));
        return [...groups].reverse().flatMap(([run, steps]) => {
            const failed = steps.filter((step) => step.error).length;
            const root = steps.find((step) => step.id === run) ?? steps.at(-1);
            return [
                h(
                    "tr.logs-group",
                    { onclick: () => this.pick(run) },
                    h(
                        "td",
                        { colSpan: COLUMNS.length + 1 },
                        h("span.logs-level", { dataset: { level: failed ? "error" : "info" } }),
                        h("strong", {}, `Run #${run}`),
                        h("span", {}, `${root.source} · ${root.action}`),
                        h("span", {}, plural(steps.length, "step")),
                        h("span", {}, millis(root.metrics.duration_ms)),
                        failed > 0 && h("span.bad", {}, plural(failed, "failure")),
                    ),
                ),
                ...[...steps].reverse().flatMap((step) => this.row(step)),
            ];
        });
    }

    entries() {
        const { entries } = this.#found;
        if (!entries.length) {
            return this.stage.replaceChildren(h("p.logs-empty", {}, "Nothing logged with these filters yet."));
        }
        const body = this.grouped.checked
            ? this.runs(entries)
            : [...entries].reverse().flatMap((entry) => this.row(entry));
        this.stage.replaceChildren(
            h(
                "table.logs-table",
                {},
                h(
                    "thead",
                    {},
                    h("tr", {}, ...COLUMNS.map(([title, , kind]) => h("th", { className: kind }, title)), h("th")),
                ),
                h("tbody", {}, ...body),
            ),
        );
    }

    async chart(id) {
        this.#lens = id;
        const token = ++this.#token;
        this.lensbar.replaceChildren(
            ...lenses.all().map((lens) =>
                h(
                    "button",
                    {
                        type: "button",
                        role: "tab",
                        "aria-selected": String(lens.id === id),
                        className: lens.id === id ? "on" : "",
                        onclick: () => this.chart(lens.id),
                    },
                    lens.title,
                ),
            ),
        );
        const lens = lenses.get(id);
        const drawn = await lens
            .chart(this.#measured, Math.max(520, this.stage.clientWidth - GUTTER))
            .catch((error) => h("p.logs-empty", {}, String(error?.message ?? error)));
        if (token !== this.#token) return;
        this.stage.replaceChildren(drawn ? h("div.logs-chart", {}, drawn) : h("p.logs-empty", {}, lens.empty));
    }

    async export() {
        const path = await dialog().save({ defaultPath: "runs.jsonl", filters: FILTERS });
        if (!path) return;
        const saved = await logs.export(path, this.filter()).catch((error) => toasts.error(error));
        saved && toasts.show(`Logs exported · ${plural(saved.entries, "entry")}`);
    }

    async clear() {
        await logs.clear().catch((error) => toasts.error(error));
        this.#open.clear();
        await this.load();
    }
}
