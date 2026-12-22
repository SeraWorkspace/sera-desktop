import { h, icon } from "../core/dom.js";
import { KINDS } from "../core/format.js";
import { store } from "../core/store.js";
import { accepting } from "../layout/sortable.js";
import { catalog } from "../engine/catalog.js";
import { families } from "../engine/families.js";

const COLUMN = "column";
const PREVIEW = 60;

const params = () => store.chart.params ?? {};
const bindings = () => store.chart.bindings ?? {};
const kindOf = (name) => store.schema.find((c) => c.name === name)?.kind;
const short = (text) => (text.length > PREVIEW ? `${text.slice(0, PREVIEW - 1)}…` : text);

function keys(setting) {
    return Object.keys(bindings()).filter((key) => key === setting.name || key.startsWith(`${setting.name}#`));
}

function bound(setting) {
    return keys(setting)
        .map((key) => bindings()[key])
        .filter(Boolean);
}

function bind(setting, columns) {
    const next = Object.fromEntries(Object.entries(bindings()).filter(([key]) => !keys(setting).includes(key)));
    columns.forEach((column, index) => {
        next[setting.param.multiple ? `${setting.name}#${index}` : setting.name] = column;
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

function missing(family, setting) {
    if (!family.requires(setting) || bound(setting).length) return false;
    return !String(current(setting) ?? "").length;
}

function input(setting) {
    const param = setting.param;
    const value = current(setting);
    if (setting.options.length)
        return h(
            "select",
            { "aria-label": setting.title, onchange: (e) => assign(setting, e.target.value) },
            h("option", { value: "" }, "Default"),
            setting.options.map(([key, text]) => h("option", { value: key, selected: key === value }, text)),
        );
    const checkbox = param.input === "checkbox";
    return h("input", {
        type: param.input,
        step: param.input === "number" ? "any" : undefined,
        value: checkbox ? undefined : param.show(value),
        checked: checkbox ? Boolean(value) : undefined,
        placeholder: setting.example === undefined ? "" : short(String(param.show(setting.example))),
        "aria-label": setting.title,
        [checkbox ? "onchange" : "oninput"]: (e) => {
            checkbox && e.target.blur();
            assign(setting, checkbox ? e.target.checked : e.target.value);
        },
    });
}

function source(setting) {
    const columns = bound(setting);
    const compatible = store.schema.filter((c) => setting.param.kinds.includes(c.kind));
    const unbound = store.chart.example && setting.example !== undefined ? "Example values" : "Values below";
    const choices = setting.param.multiple
        ? [["", columns.length ? `Add a column (${columns.length} bound)` : unbound], ...compatible]
        : [["", unbound], ...compatible];
    const select = h(
        "select",
        {
            "aria-label": `${setting.title} column`,
            onchange: (e) =>
                setting.param.multiple
                    ? e.target.value && bind(setting, [...columns, e.target.value])
                    : bind(setting, e.target.value ? [e.target.value] : []),
        },
        choices.map((choice) =>
            Array.isArray(choice)
                ? h("option", { value: choice[0] }, choice[1])
                : h(
                      "option",
                      { value: choice.name, selected: !setting.param.multiple && columns.includes(choice.name) },
                      choice.name,
                  ),
        ),
    );
    const well = h("div.param-source.well", {}, select);
    well.dataset.hint = `${setting.title} needs a ${setting.param.kinds.map((k) => KINDS[k]?.label ?? k).join(" or ")} column`;
    accepting(
        well,
        COLUMN,
        (name) => setting.param.kinds.includes(kindOf(name)),
        (name) => bind(setting, setting.param.multiple ? [...columns, name] : [name]),
    );
    return [
        well,
        setting.param.multiple &&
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

function field(family, setting, added) {
    const checkbox = setting.param.input === "checkbox" && !setting.options.length;
    const linked = family.binds(setting);
    const columns = linked ? bound(setting) : [];
    const required = family.requires(setting);
    const states = [checkbox && "flag", required && "required", missing(family, setting) && "missing"];
    return h(
        "div.field.param",
        { className: ["field", "param", ...states].filter(Boolean).join(" "), dataset: { param: setting.name } },
        h(
            "span.param-name",
            { title: `${setting.name} · ${setting.param.type}` },
            setting.title,
            required && h("em", {}, "required"),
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
        linked && source(setting),
        columns.length === 0 && input(setting),
    );
}

function adder(shown) {
    const names = new Set(shown.map((setting) => setting.name));
    const options = catalog.vocabulary().filter((setting) => !names.has(setting.name));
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
                onclick: () => store.setChart({ bindings: family.fit(store.schema, store.chart), example: false }),
            },
            icon("link"),
            "Bind my columns",
        ),
    );
}

export function paramPanel() {
    const family = families.get(store.chart.family);
    const variant = family?.variant(store.chart);
    if (!variant) return [];
    const own = variant.settings.filter((setting) => !family.supplies(setting.name));
    const names = new Set(own.map((setting) => setting.name));
    const added = Object.keys(params())
        .filter((name) => !names.has(name))
        .map((name) => variant.setting(name));
    const shown = [...own.filter((s) => s.required), ...own.filter((s) => !s.required)];
    return [
        h("div.section-title", {}, "Parameters"),
        family.exemplary && toggles(family),
        h(
            "div.fields.params",
            {},
            shown.map((setting) => field(family, setting, false)),
            added.map((setting) => field(family, setting, true)),
        ),
        adder([...shown, ...added]),
    ];
}
