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

function field(label, control) {
    return h("label.field", {}, h("span", {}, label), control);
}

function input(value, onchange, props = {}) {
    return h("input", {
        value: value ?? "",
        spellcheck: false,
        ...props,
        oninput: (e) => onchange(props.type === "number" ? Number(e.target.value) : e.target.value),
    });
}

function select(value, options, onchange, label) {
    return h(
        "select",
        { "aria-label": label, onchange: (e) => onchange(e.target.value) },
        options.map(([id, text]) => h("option", { value: id, selected: id === value }, text)),
    );
}

class Operation {
    constructor(id, title, fit, note, operator = id) {
        this.id = id;
        this.title = title;
        this.fit = fit;
        this.note = note;
        this.operator = operator;
    }

    fits(kind) {
        return this.fit === "any" || this.fit === "table" || (this.fit === "numeric") === (kind === "numeric");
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
        return field(
            "Number format",
            select(state.locale ?? "auto", Object.entries(LOCALES), (locale) => change({ locale }), "Number format"),
        );
    }
}

class Dates extends Operation {
    render(state, change) {
        const known = FORMATS.some(([id]) => id === state.format);
        const format = state.format ?? "auto";
        return [
            field(
                "Date format",
                select(
                    known ? format : "custom",
                    [...FORMATS, ["custom", "Another format…"]],
                    (next) => change({ format: next === "custom" ? "%d/%m/%y" : next }),
                    "Date format",
                ),
            ),
            !known &&
                field(
                    "Format, with %d %m %Y %y %b %H %M %S",
                    input(format, (next) => change({ format: next }, false), { "aria-label": "Custom date format" }),
                ),
        ];
    }
}

class Split extends Operation {
    start(suggested) {
        return { mode: "delimiter", separator: suggested.separator ?? ",", parts: suggested.parts ?? 2, names: [] };
    }

    render(state, change, context) {
        const names = Array.from({ length: state.parts }, (_, n) => state.names[n] ?? "");
        return [
            field(
                "Split on",
                select(
                    state.mode,
                    [
                        ["delimiter", "A delimiter"],
                        ["pattern", "A pattern with a group per part"],
                    ],
                    (mode) => change({ mode }),
                    "Split on",
                ),
            ),
            state.mode === "pattern"
                ? field(
                      "Pattern",
                      input(state.pattern, (pattern) => change({ pattern }, false), { "aria-label": "Pattern" }),
                  )
                : field(
                      "Delimiter",
                      input(state.separator, (separator) => change({ separator }, false), {
                          "aria-label": "Delimiter",
                      }),
                  ),
            field(
                "Parts",
                input(state.parts, (parts) => change({ parts: Math.max(1, Math.min(20, parts || 1)) }), {
                    type: "number",
                    min: 1,
                    max: 20,
                    "aria-label": "Parts",
                }),
            ),
            h(
                "div.clean-names",
                {},
                names.map((name, n) =>
                    input(
                        name,
                        (next) => {
                            const all = [...names];
                            all[n] = next;
                            change({ names: all }, false);
                        },
                        { placeholder: `${context.column}_${n + 1}`, "aria-label": `Name of part ${n + 1}` },
                    ),
                ),
            ),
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
        return [
            field(
                "Pattern",
                input(state.pattern, (pattern) => change({ pattern }, false), {
                    "aria-label": "Pattern",
                    placeholder: "\\s*-\\s*\\d+",
                }),
            ),
            field(
                "Replace with, $1 for the first group",
                input(state.with, (next) => change({ with: next }, false), { "aria-label": "Replace with" }),
            ),
        ];
    }
}

class Text extends Operation {
    start() {
        return { accents: false, spaces: true, unicode: false, case: "" };
    }

    render(state, change) {
        const box = (key, label) =>
            h(
                "label.check",
                {},
                h("input", {
                    type: "checkbox",
                    checked: state[key],
                    onchange: (e) => change({ [key]: e.target.checked }),
                }),
                label,
            );
        return [
            h(
                "div.clean-checks",
                {},
                box("spaces", "Trim and collapse spaces"),
                box("accents", "Remove accents"),
                box("unicode", "Unify Unicode forms"),
            ),
            field(
                "Case",
                select(state.case, CASES, (next) => change({ case: next }), "Case"),
            ),
        ];
    }

    options(state) {
        const picked = ["unicode", "accents", "spaces"].filter((key) => state[key]);
        return { options: [...picked, state.case].filter(Boolean).join(" ") };
    }
}

class Mapping extends Operation {
    start(suggested) {
        return { values: suggested.values ?? [], pairs: {}, source: "", key: "", value: "", columns: [] };
    }

    async use(state, change, context) {
        const { pairs } = await context.lookup(Number(state.source), state.key, state.value);
        const mapped = { ...state.pairs };
        const known = new Map(pairs.map(([from, to]) => [String(from), to === null ? "" : String(to)]));
        state.values.forEach(([value]) => known.has(value) && (mapped[value] = known.get(value)));
        change({ pairs: mapped });
    }

    render(state, change, context) {
        const others = context.datasets();
        const lookup = others.length > 0 && [
            h(
                "div.clean-lookup",
                {},
                select(
                    state.source,
                    [["", "Lookup table…"], ...others.map((d) => [String(d.id), d.name])],
                    async (source) => change({ source, columns: source ? await context.columns(Number(source)) : [] }),
                    "Lookup table",
                ),
                state.columns.length > 0 &&
                    select(
                        state.key,
                        [["", "Match on…"], ...state.columns.map((c) => [c, c])],
                        (key) => change({ key }),
                        "Lookup key",
                    ),
                state.columns.length > 0 &&
                    select(
                        state.value,
                        [["", "Write…"], ...state.columns.map((c) => [c, c])],
                        (value) => change({ value }),
                        "Lookup value",
                    ),
                h(
                    "button.tool",
                    {
                        type: "button",
                        disabled: !(state.source && state.key && state.value),
                        onclick: () => this.use(state, change, context),
                    },
                    "Use the table",
                ),
            ),
        ];
        return [
            lookup,
            h(
                "div.clean-pairs",
                { role: "list", "aria-label": "Values" },
                state.values.map(([value, times]) =>
                    h(
                        "div.clean-pair",
                        { role: "listitem" },
                        h("span.clean-value", { title: value }, value),
                        h("span.clean-count", {}, count(times)),
                        input(
                            state.pairs[value],
                            (next) => change({ pairs: { ...state.pairs, [value]: next } }, false),
                            { "aria-label": `Write instead of ${value}`, placeholder: value },
                        ),
                    ),
                ),
            ),
        ];
    }

    options(state) {
        return {
            pairs: Object.entries(state.pairs).filter(([from, to]) => to !== "" && to !== from),
        };
    }
}

class Clusters extends Operation {
    start(suggested) {
        return {
            clusters: (suggested.clusters ?? []).map((cluster) => ({ ...cluster, merge: true })),
        };
    }

    render(state, change) {
        if (!state.clusters.length) return h("p.empty", {}, "No similar spellings in this column.");
        const set = (at, patch) =>
            change(
                { clusters: state.clusters.map((c, i) => (i === at ? { ...c, ...patch } : c)) },
                !("choice" in patch),
            );
        return h(
            "div.clean-clusters",
            { role: "list", "aria-label": "Clusters" },
            state.clusters.map((cluster, at) =>
                h(
                    "div.clean-cluster",
                    { role: "listitem" },
                    h("input", {
                        type: "checkbox",
                        checked: cluster.merge,
                        "aria-label": `Merge ${cluster.choice}`,
                        onchange: (e) => set(at, { merge: e.target.checked }),
                    }),
                    h(
                        "div.clean-members",
                        {},
                        cluster.members.map(([value, times]) =>
                            h("span.clean-member", {}, h("code", {}, value), h("small", {}, count(times))),
                        ),
                    ),
                    icon("arrow-right"),
                    input(cluster.choice, (choice) => set(at, { choice }), {
                        "aria-label": `Spelling for ${cluster.key}`,
                    }),
                ),
            ),
        );
    }

    options(state) {
        return {
            pairs: state.clusters
                .filter((cluster) => cluster.merge)
                .flatMap((cluster) =>
                    cluster.members
                        .filter(([value]) => value !== cluster.choice)
                        .map(([value]) => [value, cluster.choice]),
                ),
        };
    }
}

class Outliers extends Operation {
    start(suggested) {
        return { method: "iqr", factor: 1.5, low: 1, high: 99, bounds: suggested.bounds };
    }

    render(state, change) {
        return [
            field(
                "Outliers are",
                select(
                    state.method,
                    [
                        ["iqr", "Beyond the quartiles by a factor of the spread (IQR)"],
                        ["percentile", "Below or above two percentiles"],
                    ],
                    (method) => change({ method }),
                    "Outliers are",
                ),
            ),
            state.method === "iqr"
                ? field(
                      "Factor",
                      input(state.factor, (factor) => change({ factor }, false), {
                          type: "number",
                          step: 0.5,
                          min: 0,
                          "aria-label": "Factor",
                      }),
                  )
                : h(
                      "div.clean-range",
                      {},
                      field(
                          "Low percentile",
                          input(state.low, (low) => change({ low }, false), { type: "number", min: 0, max: 100 }),
                      ),
                      field(
                          "High percentile",
                          input(state.high, (high) => change({ high }, false), { type: "number", min: 0, max: 100 }),
                      ),
                  ),
        ];
    }

    options(state) {
        return state.method === "iqr"
            ? { method: "iqr", factor: state.factor }
            : { method: "percentile", low: state.low, high: state.high };
    }
}

class Unpivot extends Operation {
    start(suggested) {
        return { columns: suggested.columns ?? [], picked: suggested.columns ?? [], name: "variable", value: "value" };
    }

    render(state, change, context) {
        const toggle = (name) =>
            change({
                picked: state.picked.includes(name)
                    ? state.picked.filter((p) => p !== name)
                    : context.names.filter((n) => n === name || state.picked.includes(n)),
            });
        return [
            h(
                "div.chips",
                { role: "group", "aria-label": "Columns to turn into rows" },
                context.names.map((name) =>
                    h(
                        "button.chip",
                        {
                            type: "button",
                            className: `chip${state.picked.includes(name) ? " on" : ""}`,
                            "aria-pressed": String(state.picked.includes(name)),
                            onclick: () => toggle(name),
                        },
                        name,
                    ),
                ),
            ),
            h(
                "div.clean-range",
                {},
                field(
                    "Name column",
                    input(state.name, (name) => change({ name }, false), { "aria-label": "Name column" }),
                ),
                field(
                    "Value column",
                    input(state.value, (value) => change({ value }, false), { "aria-label": "Value column" }),
                ),
            ),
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

operations.register(
    new Numbers(
        "parse_numbers",
        "Parse numbers",
        "text",
        "Amounts written as text, with a currency, spaces, a percent sign or brackets for negatives.",
    ),
);
operations.register(
    new Dates("parse_dates", "Parse dates", "text", "Dates written in a format of their own, detected or given."),
);
operations.register(
    new Split("split", "Split into columns", "text", "One new column per part, on a delimiter or a pattern."),
);
operations.register(
    new Clusters(
        "cluster",
        "Cluster similar values",
        "text",
        "Spellings that only differ by case, accents, spaces or word order, merged into one.",
        "map_values",
    ),
);
operations.register(
    new Mapping("map_values", "Map values", "any", "Write another value for each one, by hand or from a lookup table."),
);
operations.register(
    new Text("normalize_text", "Normalize text", "text", "Spaces, accents, Unicode forms and case made consistent."),
);
operations.register(
    new Pattern("replace_pattern", "Replace with a pattern", "text", "Every match of a regular expression replaced."),
);
operations.register(
    new Operation("fill_down", "Fill down", "any", "Empty cells take the value above, as in merged cells of a report."),
);
operations.register(new Operation("fill_up", "Fill up", "any", "Empty cells take the value below."));
operations.register(
    new Outliers("cap_outliers", "Cap outliers", "numeric", "Values beyond the bounds brought back to them."),
);
operations.register(
    new Outliers("remove_outliers", "Remove outliers", "numeric", "Rows whose value is beyond the bounds removed."),
);
operations.register(
    new Unpivot(
        "unpivot",
        "Unpivot columns",
        "table",
        "Picked columns turned into rows of a name and a value, for wide monthly exports.",
    ),
);

export class CleanDialog {
    #timer = 0;
    #asked = 0;

    constructor(root) {
        this.root = root;
        this.title = h("h2.dialog-title");
        this.list = h("div.clean-operations", {
            role: "tablist",
            "aria-label": "Cleaning steps",
            "aria-orientation": "vertical",
        });
        this.heading = h("h3.clean-heading");
        this.note = h("p.clean-note");
        this.fields = h("div.clean-fields");
        this.effect = h("p.clean-effect", { role: "status" });
        this.examples = h("div.clean-examples");
        this.apply = h("button.tool.primary", { type: "submit" }, "Apply");
        this.cancel = h("button.tool", { type: "button" }, "Cancel");
        this.dialog = h(
            "form.dialog.clean-dialog",
            { role: "dialog", "aria-modal": "true", "aria-label": "Clean a column" },
            this.title,
            h(
                "div.clean-body",
                {},
                this.list,
                h(
                    "section.clean-main",
                    { role: "tabpanel" },
                    this.heading,
                    this.note,
                    this.fields,
                    h("div.clean-preview", {}, this.effect, this.examples),
                ),
            ),
            h("div.dialog-actions", {}, h("span.spacer"), this.cancel, this.apply),
        );
        this.root.append(this.dialog);
    }

    async pick(operation) {
        this.operation = operation;
        const suggested = await this.context.suggest(operation.id).catch(() => ({}));
        this.state = operation.start(suggested);
        this.draw();
        this.refresh();
    }

    change(patch, redraw = true) {
        this.state = { ...this.state, ...patch };
        redraw && this.draw();
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.refresh(), 220);
    }

    draw() {
        const operation = this.operation;
        this.list.replaceChildren(
            ...this.offered.map((op) =>
                h(
                    "button.clean-operation",
                    {
                        type: "button",
                        role: "tab",
                        className: `clean-operation${op === operation ? " on" : ""}`,
                        "aria-selected": String(op === operation),
                        onclick: () => this.pick(op),
                    },
                    op.title,
                ),
            ),
        );
        this.heading.textContent = operation.title;
        this.note.textContent = operation.note;
        this.fields.replaceChildren(
            ...[operation.render(this.state, (p, r) => this.change(p, r), this.context)].flat(3).filter(Boolean),
        );
    }

    async refresh() {
        const asked = ++this.#asked;
        const step = this.operation.step(this.state, this.context.column);
        const result = await this.context.preview(step).catch((error) => ({ fault: String(error?.message ?? error) }));
        if (asked !== this.#asked) return;
        this.result = result;
        this.show(result);
    }

    show(result) {
        if (result.fault) {
            this.effect.className = "clean-effect bad";
            this.effect.replaceChildren(icon("alert"), result.fault);
            this.examples.replaceChildren();
            this.apply.disabled = true;
            return;
        }
        const [before, after] = result.rows;
        this.effect.className = "clean-effect";
        this.effect.textContent =
            before !== after
                ? `${count(before)} → ${count(after)} rows`
                : result.cells === 1
                  ? "1 cell changes"
                  : `${count(result.cells)} cells change`;
        this.apply.disabled = before === after && result.cells === 0;
        this.examples.replaceChildren(
            result.examples.length
                ? h(
                      "table.clean-table",
                      {},
                      h("thead", {}, h("tr", {}, h("th", {}, "Before"), h("th", {}, "After"))),
                      h(
                          "tbody",
                          {},
                          ...result.examples.map(([was, now]) =>
                              h("tr", {}, h("td", {}, was || "∅"), h("td.clean-after", {}, now || "∅")),
                          ),
                      ),
                  )
                : "",
        );
    }

    ask(context) {
        this.context = context;
        const kind = context.kind;
        this.offered = operations.all().filter((op) => op.fits(kind));
        this.title.textContent = `Clean ${context.column}`;
        this.root.hidden = false;
        const first = this.offered.find((op) => op.operator === context.start) ?? this.offered[0];
        this.pick(first);
        return new Promise((resolve) => {
            const finish = (value) => {
                clearTimeout(this.#timer);
                this.root.hidden = true;
                this.dialog.onsubmit = this.cancel.onclick = this.dialog.onkeydown = null;
                resolve(value);
            };
            this.dialog.onsubmit = async (event) => {
                event.preventDefault();
                clearTimeout(this.#timer);
                await this.refresh();
                if (this.apply.disabled) return;
                finish(this.operation.step(this.state, context.column));
            };
            this.cancel.onclick = () => finish(null);
            this.dialog.onkeydown = (event) => {
                if (event.key === "Escape") finish(null);
            };
        });
    }
}
