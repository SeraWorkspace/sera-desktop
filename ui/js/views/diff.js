import { call } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { count, number, plural, short } from "../core/format.js";
import { store } from "../core/store.js";
import { engine } from "../engine/engine.js";
import { decorate } from "../engine/methods.js";
import { Theme } from "../engine/themes.js";

const frame = (background) => `<style>html,body{margin:0;height:100%;overflow:hidden;background:${background}}</style>`;
const CHART = { width: 460, height: 190 };
const BINS = 8;
const SHOWN = 6;
const TABS = [
    ["changes", "Changed cells"],
    ["added", "Added rows"],
    ["removed", "Removed rows"],
    ["columns", "Columns"],
    ["spreads", "Distributions"],
];

const CHIPS = [
    ["ok", "added", (r) => r.added.count, (n) => `+${plural(n, "row")}`],
    ["bad", "removed", (r) => r.removed.count, (n) => `−${plural(n, "row")}`],
    ["warn", "changes", (r) => r.changed, (n) => `${plural(n, "row")} changed`],
    ["", "columns", (r) => r.columns.added.length + r.columns.removed.length, (n) => plural(n, "column")],
    ["", "columns", (r) => r.retyped.length, (n) => `${count(n)} retyped`],
    ["warn", "spreads", (r) => r.spreads.filter((s) => s.drifted).length, (n) => `${count(n)} drifted`],
];

const side = (value) => JSON.parse(value);
const day = (ms) => new Date(ms).toISOString().slice(0, 10);
const token = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
const style = () =>
    new Theme({
        values: { palette: [token("--chart-mark"), token("--chart-focus")], background: token("--raised") },
    }).calls();
const share = (counts) => {
    const total = counts.reduce((a, b) => a + b, 0) || 1;
    return counts.map((c) => Number(((c / total) * 100).toFixed(2)));
};

function bins([before, after], date) {
    const all = [...before, ...after];
    const low = Math.min(...all);
    const high = Math.max(...all);
    const width = (high - low) / BINS || 1;
    const fill = (values) => {
        const counts = new Array(BINS).fill(0);
        values.forEach((v) => counts[Math.min(BINS - 1, Math.floor((v - low) / width))]++);
        return share(counts);
    };
    return {
        labels: Array.from({ length: BINS }, (_, at) => (date ? day : short)(low + at * width)),
        series: [fill(before), fill(after)],
    };
}

function tops(spread) {
    const labels = [...new Set([...spread.before.top, ...spread.after.top].map(([label]) => label))];
    const of = (top) => labels.map((label) => Number(((top.find(([l]) => l === label)?.[1] ?? 0) * 100).toFixed(2)));
    return { labels: labels.map((l) => l || "(empty)"), series: [of(spread.before.top), of(spread.after.top)] };
}

export class DiffDialog {
    #report = null;
    #tab = "changes";
    #wanted = [];
    #extra = [];

    constructor(root) {
        this.root = root;
        this.before = h("select", { "aria-label": "Before", onchange: () => this.run() });
        this.after = h("select", { "aria-label": "After", onchange: () => this.run() });
        this.keyLabel = h("span.diff-key-label", {}, "detect a key");
        this.keyMenu = h("div.diff-key-menu", { role: "group", "aria-label": "Key columns" });
        this.key = h(
            "details.diff-key",
            {},
            h("summary.diff-key-field", { "aria-label": "Match rows by" }, this.keyLabel, icon("chevron")),
            this.keyMenu,
        );
        this.summary = h("div.diff-summary");
        this.tabs = h(
            "div.diff-tabs",
            { role: "tablist" },
            TABS.map(([id, title]) =>
                h(
                    "button.chip",
                    { type: "button", role: "tab", dataset: { tab: id }, onclick: () => this.tab(id) },
                    title,
                ),
            ),
        );
        this.body = h("div.diff-body");
        this.dialog = h(
            "div.dialog.diff",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Compare data",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Compare data"),
            h(
                "div.diff-sides",
                {},
                h("label.field", {}, h("span", {}, "before"), this.before),
                h(
                    "button.icon-button",
                    {
                        type: "button",
                        title: "Swap",
                        "aria-label": "Swap before and after",
                        onclick: () => this.swap(),
                    },
                    icon("swap"),
                ),
                h("label.field", {}, h("span", {}, "after"), this.after),
                h("div.field", {}, h("span", {}, "match rows by"), this.key),
            ),
            this.summary,
            this.tabs,
            this.body,
            h("div.dialog-actions", {}, h("button.tool", { type: "button", onclick: () => this.close() }, "Close")),
        );
        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
        this.dialog.addEventListener("mousedown", (e) => this.key.contains(e.target) || (this.key.open = false));
    }

    sides() {
        const versions = store.versions ?? [];
        const active = store.dataset;
        return [
            ...store.datasets.map((d) => [JSON.stringify({ dataset: d.id }), d.name]),
            ...versions.map((v) => [
                JSON.stringify({ dataset: active.id, version: v.id }),
                `${active.name} · ${v.label}`,
            ]),
            ...this.#extra,
        ];
    }

    options(select, wanted) {
        const value = JSON.stringify(wanted);
        select.replaceChildren(
            ...this.sides().map(([v, title]) => h("option", { value: v, selected: v === value }, title)),
        );
    }

    async open(before, after) {
        this.#extra = [before, after].filter((s) => s.moment).map((s) => [JSON.stringify(s), s.label]);
        this.options(this.before, before);
        this.options(this.after, after);
        this.#wanted = [];
        this.key.open = false;
        this.root.hidden = false;
        this.before.focus();
        await this.run();
    }

    close() {
        this.root.hidden = true;
    }

    swap() {
        [this.before.value, this.after.value] = [this.after.value, this.before.value];
        this.run();
    }

    async run() {
        this.summary.replaceChildren(h("span.diff-status", {}, "Comparing…"));
        const [before, after] = [this.before, this.after].map((select) => side(select.value));
        const endpoint = before.moment || after.moment ? "timeline.diff" : "diff.compare";
        const report = await call(endpoint, { before, after, key: this.#wanted }).catch((error) => {
            this.summary.replaceChildren(h("span.diff-status.bad", {}, String(error?.message ?? error)));
            return null;
        });
        if (!report) return;
        this.#report = report;
        this.keys(report);
        this.summarize(report);
        this.tab(this.#tab);
    }

    pick(wanted) {
        this.#wanted = wanted;
        this.run();
    }

    keys(report) {
        const found = report.key.join(" + ");
        this.keyLabel.textContent = this.#wanted.length ? found : found ? `${found} (found)` : "row content";
        this.keyMenu.replaceChildren(
            h(
                "button.diff-key-auto",
                {
                    type: "button",
                    className: `diff-key-auto${this.#wanted.length ? "" : " on"}`,
                    onclick: () => this.pick([]),
                },
                icon("spin"),
                "Detect automatically",
            ),
            ...report.keys.map((name) =>
                h(
                    "label.diff-key-option",
                    {},
                    h("input", {
                        type: "checkbox",
                        checked: report.key.includes(name),
                        onchange: (e) =>
                            this.pick(
                                e.target.checked ? [...report.key, name] : report.key.filter((part) => part !== name),
                            ),
                    }),
                    h("span", {}, name),
                ),
            ),
        );
    }

    summarize(report) {
        this.summary.replaceChildren(
            ...(report.same ? [h("span.diff-same", {}, icon("check"), "Same rows, same columns, same types.")] : []),
            ...CHIPS.map(([tone, tab, measure, label]) => {
                const n = measure(report);
                return h(
                    "button.diff-chip",
                    { type: "button", className: `diff-chip${n ? ` ${tone}` : " none"}`, onclick: () => this.tab(tab) },
                    label(n),
                );
            }),
            h(
                "span.diff-shape",
                {},
                `${count(report.shape.before[0])} × ${report.shape.before[1]} → ${count(report.shape.after[0])} × ${report.shape.after[1]}`,
                report.key.length ? ` · matched by ${report.key.join(" + ")}` : " · matched by row content",
            ),
        );
    }

    tab(id) {
        this.#tab = id;
        [...this.tabs.children].forEach((b) => b.classList.toggle("on", b.dataset.tab === id));
        const report = this.#report;
        if (!report) return;
        const views = {
            changes: () => this.changes(report),
            added: () => this.rows(report.added, "No row was added."),
            removed: () => this.rows(report.removed, "No row was removed."),
            columns: () => this.columns(report),
            spreads: () => this.spreads(report),
        };
        this.body.replaceChildren(...[views[id]()].flat().filter(Boolean));
    }

    table(head, rows) {
        return h(
            "div.diff-table",
            {},
            h(
                "table",
                {},
                h(
                    "thead",
                    {},
                    h(
                        "tr",
                        {},
                        head.map((name) => h("th", {}, name)),
                    ),
                ),
                h("tbody", {}, rows),
            ),
        );
    }

    more(shown, total) {
        return total > shown && h("p.diff-more", {}, `Showing ${count(shown)} of ${count(total)}.`);
    }

    changes(report) {
        if (!report.key.length)
            return h("p.empty", {}, "Without a key, a changed row shows as one removed and one added.");
        if (!report.changes.length) return h("p.empty", {}, "No cell changed.");
        return [
            this.table(
                [...report.key, "column", "before", "after"],
                report.changes.map((c) =>
                    h(
                        "tr",
                        {},
                        c.key.map((part) => h("td.diff-key", {}, part)),
                        h("td", {}, c.column),
                        h("td.diff-before", {}, c.before || "∅"),
                        h("td.diff-after", {}, c.after || "∅"),
                    ),
                ),
            ),
            this.more(report.changes.length, report.cells),
        ];
    }

    rows(found, empty) {
        if (!found.count) return h("p.empty", {}, empty);
        return [
            this.table(
                found.columns,
                found.rows.map((row) =>
                    h(
                        "tr",
                        {},
                        row.map((cell) => h("td", {}, cell)),
                    ),
                ),
            ),
            this.more(found.rows.length, found.count),
        ];
    }

    columns(report) {
        const items = [
            ...report.columns.added.map((name) => h("li.ok", {}, icon("plus"), h("strong", {}, name), " added")),
            ...report.columns.removed.map((name) => h("li.bad", {}, icon("x"), h("strong", {}, name), " removed")),
            ...report.retyped.map((r) =>
                h("li.warn", {}, icon("swap"), h("strong", {}, r.column), ` ${r.before} → ${r.after}`),
            ),
        ];
        return items.length ? h("ul.diff-columns", {}, items) : h("p.empty", {}, "Same columns with the same types.");
    }

    spreads(report) {
        const spreads = [...report.spreads].sort((a, b) => b.drifted - a.drifted || b.shift - a.shift);
        if (!spreads.length) return h("p.empty", {}, "No column in common.");
        const [left, right] = report.names;
        const grid = h("div.diff-spreads");
        spreads.slice(0, SHOWN).forEach((spread) => grid.append(this.spread(spread, left, right)));
        return [grid, this.more(SHOWN, spreads.length)];
    }

    spread(spread, left, right) {
        const figure = h("figure.diff-spread", { className: `diff-spread${spread.drifted ? " drifted" : ""}` });
        const numeric = spread.values[0].length && spread.values[1].length;
        const data = numeric ? bins(spread.values, spread.date) : tops(spread);
        const title = "share of rows (%)";
        figure.append(
            h(
                "figcaption",
                {},
                h("strong", {}, spread.column),
                h("span", {}, numeric ? `shift ${number(spread.shift)} σ` : `${Math.round(spread.shift * 100)}% moved`),
                spread.drifted && h("span.diff-drift", {}, "drifted"),
            ),
        );
        engine
            .render("bar", {
                title,
                labels: data.labels,
                series: data.series,
                series_names: [left, right],
                variant: "grouped",
                ...CHART,
            })
            .then((html) => {
                const chart = h("iframe", { title, sandbox: "allow-scripts" });
                chart.srcdoc = frame(token("--raised")) + decorate(html, style());
                figure.append(chart);
            })
            .catch((error) => figure.append(h("p.empty", {}, String(error?.message ?? error))));
        return figure;
    }
}
