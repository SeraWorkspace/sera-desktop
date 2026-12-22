import { h } from "../core/dom.js";
import { call } from "../core/ipc.js";
import { count, KINDS } from "../core/format.js";
import { store } from "../core/store.js";
import { finder } from "../commands/find.js";
import { commands } from "../commands/registry.js";
import { layout } from "../layout/layout.js";
import { glyph } from "./glyph.js";
import { toasts } from "./toast.js";
import { View } from "./view.js";

const PANEL = "explorer";
const SHOWN = 12;
const PAIRS = 6;
const MISSING = 6;
const MATRIX = 12;

const percent = (part, whole) => (whole ? `${((part / whole) * 100).toFixed(1)}%` : "0%");
const fixed = (r) => (Math.abs(r) < 0.005 ? 0 : r).toFixed(2);
const signed = (r) => (r > 0 ? `+${fixed(r)}` : fixed(r));

function row(label, value) {
    return h("div.kv", {}, h("span", {}, label), h("strong", {}, value));
}

function heading(text, note) {
    return h("div.explore-heading", {}, h("strong", {}, text), note && h("span", {}, note));
}

function kinds(schema) {
    const tally = schema.reduce((all, c) => ({ ...all, [c.kind]: (all[c.kind] ?? 0) + 1 }), {});
    return h(
        "div.explore-kinds",
        {},
        Object.entries(tally).map(([kind, n]) =>
            h(`span.explore-kind.${kind}`, {}, `${n} ${KINDS[kind]?.label ?? kind}`),
        ),
    );
}

function missing(schema) {
    const gaps = schema
        .filter((c) => c.nulls > 0)
        .sort((a, b) => b.nulls - a.nulls)
        .slice(0, MISSING);
    if (!gaps.length) return h("p.explore-note", {}, "No missing values");
    return h(
        "div.top.explore-missing",
        {},
        glyph(
            "ranking",
            {
                labels: gaps.map((c) => c.name),
                values: gaps.map((c) => c.nulls),
                shown: gaps.map((c) => percent(c.nulls, c.rows)),
            },
            { label: "Missing values per column" },
        ),
        h(
            "ol",
            {},
            gaps.map((c) =>
                h(
                    "li",
                    { title: `${c.name}: ${count(c.nulls)} missing`, onclick: () => store.set({ column: c.name }) },
                    h("span.label", { translate: "no" }, c.name),
                    h("span.n", {}, percent(c.nulls, c.rows)),
                ),
            ),
        ),
    );
}

function pairs(found) {
    return found.names
        .flatMap((a, i) => found.names.slice(i + 1).map((b, k) => [a, b, found.matrix[i][i + 1 + k]]))
        .filter(([, , r]) => r !== null)
        .sort((x, y) => Math.abs(y[2]) - Math.abs(x[2]))
        .slice(0, PAIRS);
}

function matrix(found) {
    const names = found.names;
    const element = glyph(
        "matrix",
        {
            rows: names,
            cols: names,
            values: found.matrix.flat().map((r) => (r === null ? null : Math.round(r * 100) / 100)),
            strength: true,
            format: fixed,
        },
        { label: "Correlation strength between numeric columns", className: "explore-matrix" },
    );
    element.style.maxWidth = `${names.length * 40}px`;
    return element;
}

export class ExplorerPanel extends View {
    #key = "";
    #found = { duplicates: null, correlations: null };

    constructor(root) {
        super(root, ["active", "schema", "revision"]);
        layout.on("docks", () => this.render());
    }

    async load(key) {
        const id = store.active;
        const [duplicates, correlations] = await Promise.all([
            call("table.duplicates", { id }),
            call("table.correlations", { id }),
        ]);
        if (key !== this.#key) return;
        this.#found = { duplicates, correlations };
        this.render();
    }

    refresh() {
        const key = `${store.active}:${store.revision}`;
        if (key === this.#key || layout.folded(PANEL)) return;
        this.#key = key;
        this.#found = { duplicates: null, correlations: null };
        this.load(key).catch((error) => toasts.error(error));
    }

    duplicates() {
        const found = this.#found.duplicates;
        if (!found) return h("p.explore-note", {}, "Looking for duplicate rows…");
        if (!found.rows) return h("p.explore-note", {}, "No duplicate rows");
        return [
            row(
                "Duplicate rows",
                `${count(found.rows)} in ${count(found.groups)} group${found.groups === 1 ? "" : "s"}`,
            ),
            h(
                "div.explore-rows",
                {},
                found.origin.slice(0, SHOWN).map((at, index) =>
                    h(
                        "button.chip",
                        {
                            type: "button",
                            title: "Show in the table",
                            onclick: () => finder.show(found.sample, index),
                        },
                        `#${count(at + 1)}`,
                    ),
                ),
            ),
        ];
    }

    correlations(rows) {
        const found = this.#found.correlations;
        if (!found) return h("p.explore-note", {}, "Measuring correlations…");
        if (found.names.length < 2) return h("p.explore-note", {}, "Needs two numeric columns");
        return [
            found.names.length <= MATRIX && matrix(found),
            h(
                "ol.explore-pairs",
                {},
                pairs(found).map(([a, b, r]) =>
                    h("li", {}, h("span.label", {}, `${a} × ${b}`), h("strong", {}, signed(r))),
                ),
            ),
            found.sampled < rows && h("p.explore-note", {}, `Sampled ${count(found.sampled)} of ${count(rows)} rows`),
        ];
    }

    render() {
        if (store.active === null) {
            this.fill(h("p.empty", {}, "Open a dataset to explore it."));
            return;
        }
        this.refresh();
        const schema = store.schema;
        const rows = schema[0]?.rows ?? 0;
        const nulls = schema.reduce((sum, c) => sum + c.nulls, 0);
        this.fill(
            row("Rows", count(rows)),
            row("Columns", count(schema.length)),
            kinds(schema),
            heading("Missing values", `${count(nulls)} · ${percent(nulls, rows * schema.length)}`),
            missing(schema),
            heading("Duplicates"),
            this.duplicates(),
            heading("Correlations", "strength |r|"),
            this.correlations(rows),
            h(
                "button.tool.explore-export",
                { type: "button", onclick: () => commands.run("data.export") },
                "Export data…",
            ),
        );
    }
}
