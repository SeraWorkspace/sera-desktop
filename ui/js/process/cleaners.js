import { h, icon } from "../core/dom.js";
import { count } from "../core/format.js";
import { Registry } from "../core/registry.js";

const LOCALES = {
    auto: "Detect for each value",
    en: "English: 1,234.56",
    fr: "French: 1 234,56",
    de: "German: 1.234,56",
    ch: "Swiss: 1'234.56",
};

const FORMATS = [
    ["auto", "Detect"],
    ["%d/%m/%Y", "31/01/2025"],
    ["%m/%d/%Y", "01/31/2025"],
    ["%Y-%m-%d", "2025-01-31"],
    ["%d.%m.%Y", "31.01.2025"],
    ["%d-%m-%Y", "31-01-2025"],
    ["%d %b %Y", "31 Jan 2025"],
    ["%Y%m%d", "20250131"],
];

const CASES = [
    ["", "Keep the case"],
    ["lower", "lower case"],
    ["upper", "UPPER CASE"],
    ["title", "Title Case"],
];

const MODES = [
    ["delimiter", "A delimiter"],
    ["pattern", "A pattern with a group per part"],
];

const METHODS = [
    ["iqr", "Beyond the quartiles by a factor of the spread (IQR)"],
    ["percentile", "Below or above two percentiles"],
];

const NOTES = {
    parse_numbers: [
        "Amounts written as text, with a currency, spaces,",
        "a percent sign or brackets for negatives.",
    ].join(" "),
    parse_dates: "Dates written in a format of their own, detected or given.",
    split: "One new column per part, on a delimiter or a pattern.",
    cluster: "Spellings that only differ by case, accents, spaces or word order, merged into one.",
    map_values: "Write another value for each one, by hand or from a lookup table.",
    normalize_text: "Spaces, accents, Unicode forms and case made consistent.",
    replace_pattern: "Every match of a regular expression replaced.",
    fill_down: "Empty cells take the value above, as in merged cells of a report.",
    fill_up: "Empty cells take the value below.",
    cap_outliers: "Values beyond the bounds brought back to them.",
    remove_outliers: "Rows whose value is beyond the bounds removed.",
    unpivot: "Picked columns turned into rows of a name and a value, for wide monthly exports.",
};

function field(label, control) {
    return h("label.field", {}, h("span", {}, label), control);
}

function input({ value, label, onchange, numeric = false, ...props }) {
    return h("input", {
        value: value ?? "",
        spellcheck: false,
        "aria-label": label,
        type: numeric ? "number" : "text",
        ...props,
        oninput: (e) => onchange(numeric ? Number(e.target.value) : e.target.value),
    });
}

function select({ value, options, label, onchange }) {
    const option = ([id, text]) => h("option", { value: id, selected: id === value }, text);
    const choices = options.map(option);

    return h(
        "select",
        {
            "aria-label": label,
            onchange: (e) => onchange(e.target.value),
        },
        choices,
    );
}

function chip({ name, on, onclick }) {
    return h(
        "button.chip",
        {
            type: "button",
            className: `chip${on ? " on" : ""}`,
            "aria-pressed": String(on),
            onclick,
        },
        name,
    );
}

export class Operation {
    constructor(id, title, { fit = "text", operator = id } = {}) {
        this.id = id;
        this.title = title;
        this.fit = fit;
        this.note = NOTES[id];
        this.operator = operator;
    }

    fits(kind) {
        if (this.fit === "any" || this.fit === "table") return true;

        return (this.fit === "numeric") === (kind === "numeric");
    }

    start(suggested) {
        return { ...suggested };
    }

    render() {
        return [];
    }

    options(state) {
        return state;
    }

    targets() {
        return [];
    }

    step(state, column) {
        return {
            action: "clean",
            enabled: true,
            column,
            operator: this.operator,
            value: JSON.stringify(this.options(state)),
            targets: this.targets(state),
            rows: [],
        };
    }
}

class Numbers extends Operation {
    render(state, change) {
        const format = select({
            value: state.locale ?? "auto",
            options: Object.entries(LOCALES),
            label: "Number format",
            onchange: (locale) => change({ locale }),
        });

        return field("Number format", format);
    }
}

class Dates extends Operation {
    render(state, change) {
        const format = state.format ?? "auto";
        const known = FORMATS.some(([id]) => id === format);

        const preset = select({
            value: known ? format : "custom",
            options: [...FORMATS, ["custom", "Another format…"]],
            label: "Date format",
            onchange: (next) => change({ format: next === "custom" ? "%d/%m/%y" : next }),
        });

        const custom = input({
            value: format,
            label: "Custom date format",
            onchange: (next) => change({ format: next }, false),
        });

        const hint = "Format, with %d %m %Y %y %b %H %M %S";

        return [field("Date format", preset), !known && field(hint, custom)];
    }
}

class Split extends Operation {
    start(suggested) {
        return {
            mode: "delimiter",
            separator: suggested.separator ?? ",",
            parts: suggested.parts ?? 2,
            names: [],
        };
    }

    cut(state, change) {
        if (state.mode === "pattern") {
            const pattern = input({
                value: state.pattern,
                label: "Pattern",
                onchange: (next) => change({ pattern: next }, false),
            });

            return field("Pattern", pattern);
        }

        const separator = input({
            value: state.separator,
            label: "Delimiter",
            onchange: (next) => change({ separator: next }, false),
        });

        return field("Delimiter", separator);
    }

    names(state, change, context) {
        const names = Array.from({ length: state.parts }, (_, n) => state.names[n] ?? "");

        const rename = (n, next) => {
            const all = [...names];
            all[n] = next;
            change({ names: all }, false);
        };

        const inputs = names.map((name, n) =>
            input({
                value: name,
                label: `Name of part ${n + 1}`,
                placeholder: `${context.column}_${n + 1}`,
                onchange: (next) => rename(n, next),
            }),
        );

        return h("div.clean-names", {}, inputs);
    }

    render(state, change, context) {
        const mode = select({
            value: state.mode,
            options: MODES,
            label: "Split on",
            onchange: (next) => change({ mode: next }),
        });

        const parts = input({
            value: state.parts,
            label: "Parts",
            numeric: true,
            min: 1,
            max: 20,
            onchange: (next) => change({ parts: Math.max(1, Math.min(20, next || 1)) }),
        });

        return [
            field("Split on", mode),
            this.cut(state, change),
            field("Parts", parts),
            this.names(state, change, context),
        ];
    }

    options(state) {
        return {
            mode: state.mode,
            separator: state.separator,
            pattern: state.pattern ?? "",
            parts: state.parts,
            names: state.names.slice(0, state.parts),
        };
    }
}

class Pattern extends Operation {
    render(state, change) {
        const pattern = input({
            value: state.pattern,
            label: "Pattern",
            placeholder: "\\s*-\\s*\\d+",
            onchange: (next) => change({ pattern: next }, false),
        });

        const replacement = input({
            value: state.with,
            label: "Replace with",
            onchange: (next) => change({ with: next }, false),
        });

        const hint = "Replace with, $1 for the first group";

        return [field("Pattern", pattern), field(hint, replacement)];
    }
}

class Text extends Operation {
    start() {
        return { accents: false, spaces: true, unicode: false, case: "" };
    }

    box(state, change, key, label) {
        const checkbox = h("input", {
            type: "checkbox",
            checked: state[key],
            onchange: (e) => change({ [key]: e.target.checked }),
        });

        return h("label.check", {}, checkbox, label);
    }

    render(state, change) {
        const boxes = h(
            "div.clean-checks",
            {},
            this.box(state, change, "spaces", "Trim and collapse spaces"),
            this.box(state, change, "accents", "Remove accents"),
            this.box(state, change, "unicode", "Unify Unicode forms"),
        );

        const letters = select({
            value: state.case,
            options: CASES,
            label: "Case",
            onchange: (next) => change({ case: next }),
        });

        return [boxes, field("Case", letters)];
    }

    options(state) {
        const picked = ["unicode", "accents", "spaces"].filter((key) => state[key]);

        return { options: [...picked, state.case].filter(Boolean).join(" ") };
    }
}

class Mapping extends Operation {
    start(suggested) {
        return {
            values: suggested.values ?? [],
            pairs: {},
            source: "",
            key: "",
            value: "",
            columns: [],
        };
    }

    async use(state, change, context) {
        const { pairs } = await context.lookup(Number(state.source), state.key, state.value);
        const entry = ([from, to]) => [String(from), to === null ? "" : String(to)];
        const known = new Map(pairs.map(entry));
        const mapped = { ...state.pairs };

        state.values.forEach(([value]) => known.has(value) && (mapped[value] = known.get(value)));
        change({ pairs: mapped });
    }

    lookup(state, change, context) {
        const others = context.datasets();
        if (!others.length) return null;

        const picked = async (source) => {
            const columns = source ? await context.columns(Number(source)) : [];
            change({ source, columns });
        };

        const table = select({
            value: state.source,
            options: [["", "Lookup table…"], ...others.map((d) => [String(d.id), d.name])],
            label: "Lookup table",
            onchange: picked,
        });

        const columns = state.columns.map((c) => [c, c]);

        const key = select({
            value: state.key,
            options: [["", "Match on…"], ...columns],
            label: "Lookup key",
            onchange: (next) => change({ key: next }),
        });

        const value = select({
            value: state.value,
            options: [["", "Write…"], ...columns],
            label: "Lookup value",
            onchange: (next) => change({ value: next }),
        });

        const use = h(
            "button.tool",
            {
                type: "button",
                disabled: !(state.source && state.key && state.value),
                onclick: () => this.use(state, change, context),
            },
            "Use the table",
        );

        return h("div.clean-lookup", {}, table, columns.length > 0 && [key, value], use);
    }

    pair(state, change, [value, times]) {
        const write = input({
            value: state.pairs[value],
            label: `Write instead of ${value}`,
            placeholder: value,
            onchange: (next) => change({ pairs: { ...state.pairs, [value]: next } }, false),
        });

        return h(
            "div.clean-pair",
            { role: "listitem" },
            h("span.clean-value", { title: value }, value),
            h("span.clean-count", {}, count(times)),
            write,
        );
    }

    render(state, change, context) {
        const pairs = state.values.map((entry) => this.pair(state, change, entry));

        return [
            this.lookup(state, change, context),
            h("div.clean-pairs", { role: "list", "aria-label": "Values" }, pairs),
        ];
    }

    options(state) {
        const pairs = Object.entries(state.pairs).filter(([from, to]) => to !== "" && to !== from);

        return { pairs };
    }
}

class Clusters extends Operation {
    start(suggested) {
        const clusters = (suggested.clusters ?? []).map((cluster) => ({ ...cluster, merge: true }));

        return { clusters };
    }

    member([value, times]) {
        return h("span.clean-member", {}, h("code", {}, value), h("small", {}, count(times)));
    }

    cluster(state, change, cluster, at) {
        const set = (patch) => {
            const clusters = state.clusters.map((c, i) => (i === at ? { ...c, ...patch } : c));
            change({ clusters }, !("choice" in patch));
        };

        const merge = h("input", {
            type: "checkbox",
            checked: cluster.merge,
            "aria-label": `Merge ${cluster.choice}`,
            onchange: (e) => set({ merge: e.target.checked }),
        });

        const spelling = input({
            value: cluster.choice,
            label: `Spelling for ${cluster.key}`,
            onchange: (choice) => set({ choice }),
        });

        return h(
            "div.clean-cluster",
            { role: "listitem" },
            merge,
            h(
                "div.clean-members",
                {},
                cluster.members.map((member) => this.member(member)),
            ),
            icon("arrow-right"),
            spelling,
        );
    }

    render(state, change) {
        if (!state.clusters.length) return h("p.empty", {}, "No similar spellings in this column.");

        const rows = state.clusters.map((cluster, at) => this.cluster(state, change, cluster, at));

        return h("div.clean-clusters", { role: "list", "aria-label": "Clusters" }, rows);
    }

    options(state) {
        const merged = state.clusters.filter((cluster) => cluster.merge);

        const respelled = (cluster) => {
            const others = cluster.members.filter(([value]) => value !== cluster.choice);
            return others.map(([value]) => [value, cluster.choice]);
        };

        const pairs = merged.flatMap(respelled);

        return { pairs };
    }
}

class Outliers extends Operation {
    start(suggested) {
        return {
            method: "iqr",
            factor: 1.5,
            low: 1,
            high: 99,
            bounds: suggested.bounds,
        };
    }

    limits(state, change) {
        if (state.method === "iqr") {
            const factor = input({
                value: state.factor,
                label: "Factor",
                numeric: true,
                step: 0.5,
                min: 0,
                onchange: (next) => change({ factor: next }, false),
            });

            return field("Factor", factor);
        }

        const percentile = (key, label) =>
            field(
                label,
                input({
                    value: state[key],
                    label,
                    numeric: true,
                    min: 0,
                    max: 100,
                    onchange: (next) => change({ [key]: next }, false),
                }),
            );

        const low = percentile("low", "Low percentile");
        const high = percentile("high", "High percentile");

        return h("div.clean-range", {}, low, high);
    }

    render(state, change) {
        const method = select({
            value: state.method,
            options: METHODS,
            label: "Outliers are",
            onchange: (next) => change({ method: next }),
        });

        return [field("Outliers are", method), this.limits(state, change)];
    }

    options(state) {
        if (state.method === "iqr") return { method: "iqr", factor: state.factor };

        return { method: "percentile", low: state.low, high: state.high };
    }
}

class Unpivot extends Operation {
    start(suggested) {
        return {
            picked: suggested.columns ?? [],
            name: "variable",
            value: "value",
        };
    }

    render(state, change, context) {
        const toggle = (name) => {
            const picked = state.picked.includes(name)
                ? state.picked.filter((p) => p !== name)
                : context.names.filter((n) => n === name || state.picked.includes(n));

            change({ picked });
        };

        const chips = context.names.map((name) =>
            chip({
                name,
                on: state.picked.includes(name),
                onclick: () => toggle(name),
            }),
        );

        const names = input({
            value: state.name,
            label: "Name column",
            onchange: (next) => change({ name: next }, false),
        });

        const values = input({
            value: state.value,
            label: "Value column",
            onchange: (next) => change({ value: next }, false),
        });

        return [
            h("div.chips", { role: "group", "aria-label": "Columns to turn into rows" }, chips),
            h("div.clean-range", {}, field("Name column", names), field("Value column", values)),
        ];
    }

    options(state) {
        return { name: state.name, value: state.value };
    }

    targets(state) {
        return state.picked;
    }
}

export const operations = new Registry();

[
    new Numbers("parse_numbers", "Parse numbers"),
    new Dates("parse_dates", "Parse dates"),
    new Split("split", "Split into columns"),
    new Clusters("cluster", "Cluster similar values", { operator: "map_values" }),
    new Mapping("map_values", "Map values", { fit: "any" }),
    new Text("normalize_text", "Normalize text"),
    new Pattern("replace_pattern", "Replace with a pattern"),
    new Operation("fill_down", "Fill down", { fit: "any" }),
    new Operation("fill_up", "Fill up", { fit: "any" }),
    new Outliers("cap_outliers", "Cap outliers", { fit: "numeric" }),
    new Outliers("remove_outliers", "Remove outliers", { fit: "numeric" }),
    new Unpivot("unpivot", "Unpivot columns", { fit: "table" }),
].forEach((operation) => operations.register(operation));
