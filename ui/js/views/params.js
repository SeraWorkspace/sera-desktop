import { call } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { KINDS } from "../core/format.js";
import { store } from "../core/store.js";
import { accepting } from "../layout/sortable.js";
import { catalog } from "../engine/catalog.js";
import { input } from "./inputs.js";
import { toasts } from "./toast.js";

const COLUMN = "column";
const PREVIEW = 60;
const SEPARATOR = "#";

const params = () => store.chart.params ?? {};
const bindings = () => store.chart.bindings ?? {};
const kindOf = (name) => store.schema.find((c) => c.name === name)?.kind;
const short = (text) => (text.length > PREVIEW ? `${text.slice(0, PREVIEW - 1)}…` : text);

function keys(setting) {
    return Object.keys(bindings()).filter(
        (key) => key === setting.name || key.startsWith(`${setting.name}${SEPARATOR}`),
    );
}

function bound(setting) {
    return keys(setting)
        .map((key) => bindings()[key])
        .filter(Boolean);
}

function bind(setting, columns) {
    const next = Object.fromEntries(Object.entries(bindings()).filter(([key]) => !keys(setting).includes(key)));
    columns.forEach((column, index) => {
        next[setting.multiple ? `${setting.name}${SEPARATOR}${index}` : setting.name] = column;
    });
    store.setChart({ bindings: next });
}

function current(setting) {
    const own = params();
    if (setting.name in own) return own[setting.name] ?? undefined;
    return store.chart.example ? setting.example : undefined;
}

function assign(setting, raw) {
    store.setChart({
        params: { ...params(), [setting.name]: setting.param.empty(raw) ? null : setting.param.parse(raw) },
    });
}

function missing(setting) {
    if (!setting.required || bound(setting).length) return false;
    return !String(current(setting) ?? "").length;
}

function editor(setting) {
    const value = current(setting);
    if (setting.options.length)
        return h(
            "select",
            { "aria-label": setting.title, onchange: (e) => assign(setting, e.target.value) },
            h("option", { value: "" }, "Default"),
            setting.options.map(([key, text]) => h("option", { value: key, selected: key === value }, text)),
        );
    return input(setting.param, value, {
        label: setting.title,
        placeholder: setting.example === undefined ? "" : short(String(setting.param.show(setting.example))),
        hints: setting.hints,
        onchange: (raw) => assign(setting, raw),
    });
}

function source(setting) {
    const columns = bound(setting);
    const compatible = store.schema.filter((c) => setting.accepts(c.kind));
    const unbound = store.chart.example && setting.example !== undefined ? "Example values" : "Values below";
    const choices = setting.multiple
        ? [["", columns.length ? `Add a column (${columns.length} bound)` : unbound], ...compatible]
        : [["", unbound], ...compatible];
    const select = h(
        "select",
        {
            "aria-label": `${setting.title} column`,
            onchange: (e) =>
                setting.multiple
                    ? e.target.value && bind(setting, [...columns, e.target.value])
                    : bind(setting, e.target.value ? [e.target.value] : []),
        },
        choices.map((choice) =>
            Array.isArray(choice)
                ? h("option", { value: choice[0] }, choice[1])
                : h(
                      "option",
                      { value: choice.name, selected: !setting.multiple && columns.includes(choice.name) },
                      choice.name,
                  ),
        ),
    );
    const well = h("div.param-source.well", {}, select);
    well.dataset.hint = `${setting.title} needs a ${setting.kinds.map((k) => KINDS[k]?.label ?? k).join(" or ")} column`;
    accepting(
        well,
        COLUMN,
        (name) => setting.accepts(kindOf(name)),
        (name) => bind(setting, setting.multiple ? [...columns, name] : [name]),
    );
    return [
        well,
        setting.multiple &&
            columns.length > 0 &&
            h(
                "div.param-columns",
                {},
                columns.map((column) =>
                    h(
                        "button.param-column",
                        {
                            title: `Unbind ${column}`,
                            onclick: () =>
                                bind(
                                    setting,
                                    columns.filter((c) => c !== column),
                                ),
                        },
                        column,
                        icon("x"),
                    ),
                ),
            ),
    ];
}

function field(setting, added) {
    const checkbox = setting.param.input === "checkbox" && !setting.options.length;
    const columns = setting.data ? bound(setting) : [];
    const states = [checkbox && "flag", setting.required && "required", missing(setting) && "missing"];
    return h(
        "div.field.param",
        { className: ["field", "param", ...states].filter(Boolean).join(" "), dataset: { param: setting.name } },
        h(
            "span.param-name",
            { title: `${setting.name} · ${setting.param.type}` },
            setting.title,
            setting.required && h("em", {}, "required"),
            added &&
                h(
                    "button.close",
                    {
                        title: "Remove",
                        "aria-label": `Remove ${setting.title}`,
                        onclick: () =>
                            store.setChart({
                                params: Object.fromEntries(
                                    Object.entries(params()).filter(([name]) => name !== setting.name),
                                ),
                            }),
                    },
                    icon("x"),
                ),
        ),
        setting.data && source(setting),
        columns.length === 0 && editor(setting),
    );
}

function adder(shown) {
    const names = new Set(shown.map((setting) => setting.name));
    const options = catalog.words().filter((setting) => !names.has(setting.name));
    return h(
        "div.method-add",
        {},
        icon("plus"),
        h("input", {
            list: "param-list",
            placeholder: `Add a parameter… (${options.length})`,
            "aria-label": "Add a chart parameter",
            onchange: (e) => {
                const name = e.target.value.trim();
                if (!options.some((setting) => setting.name === name)) return;
                e.target.value = "";
                e.target.blur();
                store.setChart({ params: { ...params(), [name]: null } });
            },
        }),
        h(
            "datalist",
            { id: "param-list" },
            options.map((setting) => h("option", { value: setting.name }, setting.param.type)),
        ),
    );
}

async function link(family) {
    const chart = store.chart;
    const found = await call("charts.bind", {
        id: store.active,
        family: family.id,
        variant: family.variant(chart)?.key,
    });
    if (store.chart.family !== family.id) return;
    Object.keys(found.bindings).length
        ? store.setChart({ bindings: found.bindings, example: false })
        : toasts.show(`No column of this table fits ${family.title}`);
}

function toggles(family) {
    return h(
        "div.param-actions",
        {},
        h(
            "label.field.flag",
            {},
            h("span", {}, "Library example values"),
            h("input", {
                type: "checkbox",
                checked: Boolean(store.chart.example),
                onchange: (e) => {
                    e.target.blur();
                    store.setChart({ example: e.target.checked });
                },
            }),
        ),
        h(
            "button.link",
            {
                disabled: store.schema.length === 0,
                onclick: () => link(family).catch((error) => toasts.error(error)),
            },
            icon("link"),
            "Bind my columns",
        ),
        Object.keys(params()).length > 0 &&
            h(
                "button.link",
                { type: "button", onclick: () => store.setChart({ params: {} }) },
                icon("reset"),
                "Reset parameters",
            ),
    );
}

export function paramPanel(family) {
    const variant = family.variant(store.chart);
    if (!variant) return [];
    const own = variant.settings;
    const names = new Set(own.map((setting) => setting.name));
    const added = Object.keys(params())
        .filter((name) => !names.has(name))
        .map((name) => variant.setting(name));
    const shown = [...own.filter((s) => s.required), ...own.filter((s) => !s.required)];
    return [
        h("div.section-title", {}, "Parameters"),
        toggles(family),
        h(
            "div.fields.params",
            {},
            shown.map((setting) => field(setting, false)),
            added.map((setting) => field(setting, true)),
        ),
        adder([...shown, ...added]),
    ];
}
