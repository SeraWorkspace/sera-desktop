import { h } from "../core/dom.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { format, parse } from "./rows.js";

export class Form {
    constructor(id) {
        this.id = id;
    }

    blank() {
        return {};
    }

    summary() {
        return "";
    }

    editor() {
        return [];
    }
}

function commit(event, patch) {
    event.target.blur();
    return patch;
}

function choice(label, value, options, onchange) {
    return h(
        "label.field",
        {},
        h("span", {}, label),
        h(
            "select",
            { onchange: (e) => onchange(e.target.value) },
            options.map(([id, text]) => h("option", { value: id, selected: id === value }, text)),
        ),
    );
}

export class ConditionForm extends Form {
    operator(id) {
        return store.processCatalog.operators.find((o) => o.id === id);
    }

    blank() {
        const column = store.column ?? store.sourceColumns[0] ?? "";
        return { column, operator: "eq", value: "" };
    }

    summary(process) {
        const operator = this.operator(process.operator);
        if (process.operator === "period") {
            const window = store.windows[store.processes.indexOf(process)];
            return [process.column, operator?.label, window ?? process.value].filter(Boolean).join(" ");
        }
        return [process.column, operator?.label ?? process.operator, operator?.value ? `“${process.value ?? ""}”` : ""]
            .filter(Boolean)
            .join(" ");
    }

    reading(value = "") {
        const [id, count] = value.split(/\s+/);
        return { id: id || "last_days", count: Number(count) || 7 };
    }

    writing(id, count) {
        return store.processCatalog.periods?.find((p) => p.id === id)?.counted ? `${id} ${count}` : id;
    }

    period(process, change) {
        const periods = store.processCatalog.periods ?? [];
        const { id, count } = this.reading(process.value);
        return [
            choice(
                "Period",
                id,
                periods.map((p) => [p.id, p.title.replace("N ", "")]),
                (next) => change({ value: this.writing(next, count) }),
            ),
            periods.find((p) => p.id === id)?.counted &&
                h(
                    "label.field",
                    {},
                    h("span", {}, "How many"),
                    h("input", {
                        type: "number",
                        min: 1,
                        value: count,
                        onchange: (e) =>
                            change(commit(e, { value: this.writing(id, Math.max(1, Number(e.target.value) || 1)) })),
                    }),
                ),
        ];
    }

    editor(process, change) {
        const operator = this.operator(process.operator);
        return [
            choice(
                "Column",
                process.column,
                store.sourceColumns.map((c) => [c, c]),
                (column) => change({ column }),
            ),
            choice(
                "Operator",
                process.operator,
                store.processCatalog.operators.map((o) => [o.id, o.label]),
                (id) => change({ operator: id, ...(id === "period" ? { value: "last_days 7" } : {}) }),
            ),
            process.operator === "period" && this.period(process, change),
            operator?.value &&
                process.operator !== "period" &&
                h(
                    "label.field",
                    {},
                    h("span", {}, process.operator === "in" ? "Values, comma separated" : "Value"),
                    h("input", { value: process.value, onchange: (e) => change(commit(e, { value: e.target.value })) }),
                ),
        ];
    }
}

export class ColumnsForm extends Form {
    blank() {
        return { targets: store.column ? [store.column] : [] };
    }

    summary(process) {
        return process.targets.length ? process.targets.join(", ") : "no column yet";
    }

    editor(process, change) {
        const toggle = (name) =>
            change({
                targets: process.targets.includes(name)
                    ? process.targets.filter((t) => t !== name)
                    : store.sourceColumns.filter((c) => c === name || process.targets.includes(c)),
            });
        return h(
            "div.chips",
            { role: "group", "aria-label": "Columns" },
            store.sourceColumns.map((name) =>
                h(
                    "button.chip",
                    {
                        className: `chip${process.targets.includes(name) ? " on" : ""}`,
                        "aria-pressed": String(process.targets.includes(name)),
                        onclick: () => toggle(name),
                    },
                    name,
                ),
            ),
        );
    }
}

export class RowsForm extends Form {
    blank() {
        return { rows: [] };
    }

    summary(process) {
        return process.rows.length ? `rows ${format(process.rows)}` : "no row yet";
    }

    editor(process, change) {
        return h(
            "label.field",
            {},
            h("span", {}, "Rows, e.g. 1-10, 15"),
            h("input", {
                value: format(process.rows),
                onchange: (e) => change(commit(e, { rows: parse(e.target.value) })),
            }),
        );
    }
}

const KINDS = [
    ["numeric", "number"],
    ["categorical", "text"],
    ["date", "date"],
];

export class KindForm extends Form {
    blank() {
        return { column: store.column ?? store.sourceColumns[0] ?? "", value: "categorical" };
    }

    summary(process) {
        return `${process.column} as ${KINDS.find(([id]) => id === process.value)?.[1] ?? process.value}`;
    }

    editor(process, change) {
        return [
            choice(
                "Column",
                process.column,
                store.sourceColumns.map((c) => [c, c]),
                (column) => change({ column }),
            ),
            choice("Type", process.value, KINDS, (value) => change({ value })),
        ];
    }
}

const DIRECTIONS = [
    ["asc", "ascending"],
    ["desc", "descending"],
];

export class SortForm extends Form {
    blank() {
        return { column: store.column ?? store.sourceColumns[0] ?? "", value: "asc" };
    }

    summary(process) {
        return `${process.column} ${process.value === "desc" ? "↓ descending" : "↑ ascending"}`;
    }

    editor(process, change) {
        return [
            choice(
                "Column",
                process.column,
                store.sourceColumns.map((c) => [c, c]),
                (column) => change({ column }),
            ),
            choice("Direction", process.value, DIRECTIONS, (value) => change({ value })),
        ];
    }
}

export class CalculateForm extends Form {
    calculation(id) {
        return store.processCatalog.calculations?.find((c) => c.id === id);
    }

    kinds() {
        return new Map(store.schema.map((column) => [column.name, column.kind]));
    }

    numeric() {
        const kinds = this.kinds();
        return store.sourceColumns.filter((name) => (kinds.get(name) ?? "numeric") === "numeric");
    }

    dates() {
        const kinds = this.kinds();
        return store.sourceColumns.filter((name) => ["date", "numeric"].includes(kinds.get(name)));
    }

    blank() {
        const numeric = this.numeric();
        const dated = this.dates().find((name) => this.kinds().get(name) === "date") ?? "";
        const column = numeric.includes(store.column) ? store.column : (numeric[0] ?? "");
        return { column, operator: "running_total", value: "", targets: [dated] };
    }

    summary(process) {
        const calculation = this.calculation(process.operator);
        const [order = "", ...partition] = process.targets ?? [];
        return [
            calculation?.title ?? process.operator,
            calculation?.reach === "window" ? `${process.value || 1}` : "",
            "of",
            process.column,
            order && `by ${order}`,
            partition.length ? `per ${partition.join(", ")}` : "",
        ]
            .filter(Boolean)
            .join(" ");
    }

    editor(process, change) {
        const calculation = this.calculation(process.operator);
        const [order = "", ...partition] = process.targets ?? [];
        const targets = (next, by) => change({ targets: [next, ...by] });
        const toggle = (name) =>
            targets(
                order,
                partition.includes(name)
                    ? partition.filter((p) => p !== name)
                    : store.sourceColumns.filter((c) => c === name || partition.includes(c)),
            );
        return [
            choice(
                "Calculation",
                process.operator,
                (store.processCatalog.calculations ?? []).map((c) => [c.id, c.title]),
                (operator) => change({ operator, value: this.calculation(operator)?.reach === "window" ? "7" : "" }),
            ),
            choice(
                "Column",
                process.column,
                this.numeric().map((c) => [c, c]),
                (column) => change({ column }),
            ),
            calculation?.reach === "window" &&
                h(
                    "label.field",
                    {},
                    h("span", {}, "Rows in the window"),
                    h("input", {
                        type: "number",
                        min: 1,
                        value: process.value || 1,
                        onchange: (e) => change(commit(e, { value: String(Math.max(1, Number(e.target.value) || 1)) })),
                    }),
                ),
            choice("Order by", order, [["", "Row order"], ...this.dates().map((c) => [c, c])], (next) =>
                targets(next, partition),
            ),
            h(
                "div.field",
                {},
                h("span", {}, "Per"),
                h(
                    "div.chips",
                    { role: "group", "aria-label": "Per" },
                    store.sourceColumns
                        .filter((name) => name !== process.column && name !== order)
                        .map((name) =>
                            h(
                                "button.chip",
                                {
                                    className: `chip${partition.includes(name) ? " on" : ""}`,
                                    "aria-pressed": String(partition.includes(name)),
                                    onclick: () => toggle(name),
                                },
                                name,
                            ),
                        ),
                ),
            ),
        ];
    }
}

export class FormulaForm extends Form {
    blank() {
        return { column: "", value: "" };
    }

    summary(process) {
        return `${process.column || "…"} = ${process.value}`;
    }

    editor(process, change) {
        const index = store.processes.indexOf(process);
        return [
            h(
                "label.field",
                {},
                h("span", {}, "Name"),
                h("input", {
                    value: process.column,
                    spellcheck: false,
                    onchange: (e) => change(commit(e, { column: e.target.value.trim() })),
                }),
            ),
            h(
                "label.field",
                {},
                h("span", {}, "Formula"),
                h("input.formula-inline", {
                    value: process.value,
                    spellcheck: false,
                    onchange: (e) => change(commit(e, { value: e.target.value })),
                }),
            ),
            h(
                "button.link",
                {
                    type: "button",
                    onclick: () => import("../commands/formulas.js").then(({ formulas }) => formulas.edit(index)),
                },
                "Open the formula editor",
            ),
        ];
    }
}

const DETAILS = {
    parse_numbers: (o) => o.locale && o.locale !== "auto" && o.locale,
    parse_dates: (o) => o.format && o.format !== "auto" && o.format,
    split: (o) => (o.mode === "pattern" ? o.pattern : `“${o.separator}”`),
    replace_pattern: (o) => o.pattern,
    normalize_text: (o) => o.options,
    map_values: (o) => `${o.pairs?.length ?? 0} values`,
    cap_outliers: (o) => (o.method === "percentile" ? `${o.low}–${o.high}%` : "IQR"),
    remove_outliers: (o) => (o.method === "percentile" ? `${o.low}–${o.high}%` : "IQR"),
};

const options = (process) => {
    try {
        return JSON.parse(process.value || "{}");
    } catch {
        return {};
    }
};

export class CleanForm extends Form {
    blank() {
        return { column: store.column ?? store.sourceColumns[0] ?? "", operator: "fill_down", value: "{}" };
    }

    summary(process) {
        const title = store.cleaners?.find((c) => c.id === process.operator)?.title ?? process.operator;
        const detail = DETAILS[process.operator]?.(options(process));
        const subject = process.operator === "unpivot" ? process.targets.join(", ") : process.column;
        return [title, subject && `· ${subject}`, detail && `(${detail})`].filter(Boolean).join(" ");
    }

    editor(process) {
        const index = store.processes.indexOf(process);
        const effect = store.effects?.find((e) => e.index === index);
        return [
            effect?.examples?.length > 0 &&
                h(
                    "table.process-examples",
                    {},
                    h(
                        "tbody",
                        {},
                        effect.examples.map(([before, after]) =>
                            h("tr", {}, h("td", {}, before || "∅"), h("td", {}, "→"), h("td", {}, after || "∅")),
                        ),
                    ),
                ),
            h(
                "button.link",
                {
                    type: "button",
                    onclick: () =>
                        import("../commands/cleaning.js").then(({ cleaning }) =>
                            cleaning.open(process.column || store.column, index, process.operator),
                        ),
                },
                "Open the cleaning editor",
            ),
        ];
    }
}

export const forms = new Registry();

forms.register(new ConditionForm("condition"));
forms.register(new ColumnsForm("columns"));
forms.register(new RowsForm("rows"));
forms.register(new KindForm("kind"));
forms.register(new SortForm("sort"));
forms.register(new CalculateForm("calculate"));
forms.register(new FormulaForm("formula"));
forms.register(new CleanForm("clean"));
