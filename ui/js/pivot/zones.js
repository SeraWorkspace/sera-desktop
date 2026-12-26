import { h, icon } from "../core/dom.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";

const kindOf = (name) => store.schema.find((c) => c.name === name)?.kind ?? "categorical";

function select({ value, options, label, onchange }) {
    const option = ([id, text]) => h("option", { value: id, selected: id === value }, text);

    return h(
        "select",
        {
            "aria-label": label,
            onchange: (e) => onchange(e.target.value),
        },
        options.map(option),
    );
}

export class Zone {
    constructor(id, title, key) {
        this.id = id;
        this.title = title;
        this.key = key;
    }

    entries(spec) {
        return spec[this.key] ?? [];
    }

    blank(column) {
        return { column };
    }

    controls() {
        return [];
    }

    add(spec, column, at = null) {
        const entries = [...this.entries(spec)];
        const entry = this.blank(column);

        at === null ? entries.push(entry) : entries.splice(at, 0, entry);

        return { ...spec, [this.key]: entries };
    }

    remove(spec, index) {
        const entries = this.entries(spec).filter((_, at) => at !== index);

        return { ...spec, [this.key]: entries };
    }

    update(spec, index, patch) {
        const merged = (entry, at) => (at === index ? { ...entry, ...patch } : entry);
        const entries = this.entries(spec).map(merged);

        return { ...spec, [this.key]: entries };
    }

    chip(spec, entry, index, { change, catalog }) {
        const remove = h(
            "button.icon-button",
            {
                type: "button",
                title: `Remove ${entry.column}`,
                "aria-label": `Remove ${entry.column} from ${this.title}`,
                onclick: () => change(this.remove(spec, index)),
            },
            icon("x"),
        );

        const drag = (event) => {
            const moved = JSON.stringify({ column: entry.column, from: this.id, index });
            event.dataTransfer.setData("text/sera-pivot", moved);
        };

        const update = (patch) => change(this.update(spec, index, patch));

        return h(
            "div.pivot-chip",
            {
                draggable: true,
                ondragstart: drag,
                role: "listitem",
            },
            h("span.pivot-chip-name", { title: entry.column }, entry.column),
            this.controls(entry, update, catalog),
            remove,
        );
    }
}

class Axis extends Zone {
    blank(column) {
        return { column, grain: kindOf(column) === "date" ? "month" : "" };
    }

    controls(entry, update, catalog) {
        if (kindOf(entry.column) !== "date") return [];

        const grains = [["", "Each date"], ...catalog.grains.map((g) => [g.id, g.title])];

        return select({
            value: entry.grain ?? "",
            options: grains,
            label: `Group ${entry.column} by`,
            onchange: (grain) => update({ grain }),
        });
    }
}

class Values extends Zone {
    blank(column) {
        return { column, aggregate: kindOf(column) === "numeric" ? "sum" : "count", show: "" };
    }

    controls(entry, update, catalog) {
        const aggregate = select({
            value: entry.aggregate,
            options: catalog.aggregates.map((a) => [a.id, a.title]),
            label: `Aggregate ${entry.column}`,
            onchange: (next) => update({ aggregate: next }),
        });

        const show = select({
            value: entry.show ?? "",
            options: catalog.shows.map((s) => [s.id, s.title]),
            label: `Show ${entry.column} as`,
            onchange: (next) => update({ show: next }),
        });

        return h("div.pivot-chip-controls", {}, aggregate, show);
    }
}

class Filters extends Zone {
    blank(column) {
        return { column, values: [] };
    }

    controls(entry, update, catalog) {
        const summary = entry.values.length ? `${entry.values.length} kept` : "All values";

        return h(
            "button.link.pivot-filter",
            {
                type: "button",
                "aria-label": `Choose the values of ${entry.column}`,
                onclick: (event) => {
                    const chosen = (values) => update({ values });
                    catalog.pick(event.currentTarget, entry, chosen);
                },
            },
            summary,
        );
    }
}

export const zones = new Registry();

[
    new Filters("filters", "Filters", "filters"),
    new Axis("columns", "Columns", "columns"),
    new Axis("rows", "Rows", "rows"),
    new Values("values", "Values", "values"),
].forEach((zone) => zones.register(zone));
