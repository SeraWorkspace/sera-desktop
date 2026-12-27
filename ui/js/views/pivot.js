import { h, icon, keeping } from "../core/dom.js";
import { count, KINDS } from "../core/format.js";
import { store } from "../core/store.js";
import { pivots } from "../commands/pivot.js";
import { zones } from "../pivot/zones.js";
import { menu, MenuEntry } from "./menu.js";
import { View } from "./view.js";

const HEAT = [6, 46];
const SHARES = new Set(["row", "column", "total"]);
const DATA = "text/sera-pivot";
const decimal = new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 });
const percent = new Intl.NumberFormat(undefined, { style: "percent", maximumFractionDigits: 1 });

function formatted(value, show) {
    if (value === null || value === undefined) return "";

    return SHARES.has(show) ? percent.format(value) : decimal.format(value);
}

function columnLabel(column, depth) {
    if (depth < column.labels.length) return column.labels[depth];

    return depth === column.level ? "Total" : "";
}

function rowLabel(row, depth) {
    if (depth < row.level) return row.labels[depth];
    if (depth !== row.level) return "";

    return row.level ? "Total" : "Grand total";
}

function repeated(rows, at, depth) {
    const row = rows[at];
    const previous = rows[at - 1];

    const inner = depth < row.level - 1;
    const same = previous?.labels[depth] === row.labels[depth];

    return Boolean(previous) && inner && same;
}

class Heat {
    constructor(result) {
        this.width = result.values.length;
        this.ranges = result.values.map(() => [Infinity, -Infinity]);

        result.cells.forEach((line, r) => {
            if (result.rows[r].total) return;

            line.forEach((value, at) => this.include(result, value, at));
        });
    }

    include(result, value, at) {
        const column = result.columns[Math.floor(at / this.width)];
        if (value === null || column.total) return;

        const range = this.ranges[at % this.width];
        range[0] = Math.min(range[0], value);
        range[1] = Math.max(range[1], value);
    }

    style(value, index) {
        const [low, high] = this.ranges[index];
        if (value === null || !(high > low)) return null;

        const share = (value - low) / (high - low);
        const strength = Math.round(HEAT[0] + share * (HEAT[1] - HEAT[0]));

        return `background: color-mix(in srgb, var(--accent) ${strength}%, transparent)`;
    }
}

class Picker {
    constructor(anchor, entry, values, done) {
        this.kept = new Set(entry.values);
        this.all = values.length;
        this.done = done;

        const list = h(
            "div.pivot-pop-list",
            {},
            values.map((value) => this.box(value)),
        );
        const actions = h("div.pivot-pop-actions", {}, this.apply());

        const label = `Values of ${entry.column}`;
        this.root = h("div.pivot-pop", { role: "dialog", "aria-label": label }, list, actions);

        const { left, bottom } = anchor.getBoundingClientRect();
        Object.assign(this.root.style, { left: `${left}px`, top: `${bottom + 4}px` });

        document.body.append(this.root);
        this.root.querySelector("input")?.focus();
    }

    box([value, times]) {
        const toggle = (e) => (e.target.checked ? this.kept.add(value) : this.kept.delete(value));

        const box = h("input", {
            type: "checkbox",
            checked: !this.kept.size || this.kept.has(value),
            onchange: toggle,
        });

        return h("label.check", {}, box, h("span", {}, value), h("small", {}, count(times)));
    }

    apply() {
        const close = () => {
            this.root.remove();
            this.done(this.kept.size === this.all ? [] : [...this.kept]);
        };

        return h("button.tool.primary", { type: "button", onclick: close }, "Apply");
    }
}

class Layout {
    constructor(spec, schema, side, main) {
        this.spec = spec;
        this.schema = schema;
        this.main = main;
        this.root = h("div.pivot-layout", {}, side, main);
    }

    fits(spec, schema) {
        return this.root.isConnected && this.spec === spec && this.schema === schema;
    }

    refresh(main) {
        this.main.replaceWith(main);
        this.main = main;
    }
}

export class PivotView extends View {
    #heat = true;
    #layout = null;

    constructor(root) {
        super(root, ["pivot", "schema", "active", "mode"]);
    }

    change(spec) {
        pivots.change(spec);
    }

    async picker(anchor, entry, done) {
        const values = await pivots.values(entry.column);

        new Picker(anchor, entry, values, done);
    }

    add(zone, column) {
        this.change(zones.get(zone).add(store.pivot.spec, column));
    }

    dropped(event, target) {
        event.preventDefault();

        const raw = event.dataTransfer.getData(DATA);
        if (!raw) return;

        const { column, from, index } = JSON.parse(raw);
        const spec = from ? zones.get(from).remove(store.pivot.spec, index) : store.pivot.spec;

        this.change(zones.get(target).add(spec, column));
    }

    field(column) {
        const glyph = KINDS[column.kind]?.glyph ?? "";

        const offer = (event) => {
            const entry = (zone) => {
                const run = () => this.add(zone.id, column.name);
                return new MenuEntry(`Add to ${zone.title}`, run);
            };

            menu.below(event.currentTarget, zones.all().map(entry));
        };

        const drag = (event) => {
            const moved = { column: column.name, from: null, index: null };
            event.dataTransfer.setData(DATA, JSON.stringify(moved));
        };

        return h(
            "button.pivot-field",
            {
                type: "button",
                draggable: true,
                title: `Add ${column.name} to the pivot`,
                ondragstart: drag,
                onclick: offer,
            },
            h("span.pivot-glyph", {}, glyph),
            h("span", {}, column.name),
        );
    }

    zone(zone, catalog) {
        const spec = store.pivot.spec;
        const context = { change: (next) => this.change(next), catalog };
        const chips = zone.entries(spec).map((entry, at) => zone.chip(spec, entry, at, context));
        const empty = h("p.pivot-empty", {}, "Drop a field");

        return h(
            "section.pivot-zone",
            {
                dataset: { zone: zone.id },
                "aria-label": zone.title,
                ondragover: (e) => e.preventDefault(),
                ondrop: (e) => this.dropped(e, zone.id),
            },
            h("h3.pivot-zone-title", {}, zone.title),
            h("div.pivot-chips", { role: "list" }, chips.length ? chips : empty),
        );
    }

    side(catalog) {
        const fields = store.schema.map((column) => this.field(column));
        const zoned = zones.all().map((zone) => this.zone(zone, catalog));

        return h(
            "aside.pivot-side",
            { "aria-label": "Pivot fields" },
            h("h3.pivot-zone-title", {}, "Fields"),
            h("div.pivot-fields", {}, fields),
            h("div.pivot-zones", {}, zoned),
        );
    }

    tool(name, label, run, pressed = null) {
        return h(
            "button.tool",
            {
                type: "button",
                "aria-pressed": pressed === null ? null : String(pressed),
                className: `tool${pressed ? " on" : ""}`,
                onclick: run,
            },
            icon(name),
            label,
        );
    }

    status(result) {
        if (!result?.rows) return "";

        const shape = `${count(result.rows.length)} rows × ${count(result.columns.length)} columns`;

        return `${shape} · ${Math.round(result.elapsed)} ms`;
    }

    bar(result) {
        const spec = store.pivot.spec;
        const totals = () => this.change({ ...spec, totals: !spec.totals });

        const heat = () => {
            this.#heat = !this.#heat;
            this.render();
        };

        return h(
            "div.pivot-bar",
            { role: "toolbar", "aria-label": "Pivot" },
            this.tool("check", "Totals", totals, spec.totals),
            this.tool("contrast", "Heat", heat, this.#heat),
            h("span.spacer"),
            h("span.pivot-status", {}, this.status(result)),
            this.tool("chart", "Chart this pivot", () => pivots.chart()),
            this.tool("code", "Copy pandas", () => pivots.code()),
            this.tool("download", "Excel", () => pivots.export()),
        );
    }

    headLine(result, depth, last) {
        const width = result.values.length;
        const fields = store.pivot.spec.rows.map((f) => f.column);
        const corner = fields.map((name) => h("th.pivot-corner", {}, last ? name : ""));

        const cells = result.columns.map((column) => {
            const className = `pivot-column${column.total ? " total" : ""}`;
            return h("th", { colSpan: width, className }, columnLabel(column, depth));
        });

        return h("tr", {}, corner, cells);
    }

    head(result) {
        const depth = Math.max(1, store.pivot.spec.columns.length);
        const fields = store.pivot.spec.rows;
        const lines = [];

        for (let d = 0; d < depth; d += 1) {
            lines.push(this.headLine(result, d, d === depth - 1));
        }

        if (result.values.length > 1) {
            const corner = fields.map(() => h("th.pivot-corner"));
            const name = (value) => h("th.pivot-value", {}, value);
            const names = result.columns.flatMap(() => result.values.map(name));

            lines.push(h("tr", {}, corner, names));
        }

        return h("thead", {}, lines);
    }

    labels(result, at) {
        const row = result.rows[at];
        const depth = Math.max(store.pivot.spec.rows.length, 1);

        return Array.from({ length: depth }, (_, d) => {
            const dimmed = repeated(result.rows, at, d);
            const className = `pivot-row${dimmed ? " repeated" : ""}`;

            return h("th", { scope: "row", className }, rowLabel(row, d));
        });
    }

    cells(result, at, heat) {
        const row = result.rows[at];
        const width = result.values.length;
        const shows = store.pivot.spec.values.map((v) => v.show ?? "");

        return result.cells[at].map((value, index) => {
            const column = result.columns[Math.floor(index / width)];
            const warm = heat && !row.total && !column.total;

            return h(
                "td.pivot-cell",
                {
                    style: warm ? heat.style(value, index % width) : null,
                    title: "Double-click to open these rows",
                    ondblclick: () => pivots.drill(row, column),
                },
                formatted(value, shows[index % width]),
            );
        });
    }

    body(result, heat) {
        const rows = result.rows.map((row, at) => {
            const className = row.total ? "total" : "";
            return h("tr", { className }, this.labels(result, at), this.cells(result, at, heat));
        });

        return h("tbody", {}, rows);
    }

    table(result) {
        const hint = (text, tone = "") => {
            const className = `pivot-hint ${tone}`;
            return h("p.pivot-hint", { className }, text);
        };

        const empty = "Add a field to Values to start the pivot.";

        if (!store.pivot.spec.values.length) return hint(empty);
        if (!result) return hint("Working out the pivot…");
        if (result.fault) return hint(result.fault, "bad");

        const heat = this.#heat ? new Heat(result) : null;
        const table = h("table.pivot-table", {}, this.head(result), this.body(result, heat));
        const cut = result.truncated && hint("Only the first rows and columns are shown.");

        return h("div.pivot-scroll", {}, table, cut);
    }

    async render() {
        if (store.mode !== "pivot" || store.active === null) return;

        const found = await pivots.catalogue();

        if (!store.pivot.ready) return this.fill(h("p.pivot-hint", {}, "Reading the columns…"));

        const catalog = { ...found, pick: (...args) => this.picker(...args) };
        const result = store.pivot.result;
        const main = h("div.pivot-main", {}, this.bar(result), this.table(result));

        const { spec } = store.pivot;
        const { schema } = store;

        if (this.#layout?.fits(spec, schema)) {
            return keeping(this.root, () => this.#layout.refresh(main));
        }

        this.#layout = new Layout(spec, schema, this.side(catalog), main);
        this.fill(this.#layout.root);
    }
}
