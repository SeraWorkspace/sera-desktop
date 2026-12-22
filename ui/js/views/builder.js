import { h, icon } from "../core/dom.js";
import { KINDS } from "../core/format.js";
import { store } from "../core/store.js";
import { accepting, draggable } from "../layout/sortable.js";
import { aggregates } from "../engine/aggregate.js";
import { families } from "../engine/families.js";
import { commands } from "../commands/registry.js";
import { reducers } from "../engine/reducers.js";
import { methodPanel } from "./methods.js";
import { paramPanel } from "./params.js";
import { picker } from "./picker.js";
import { Glyph } from "./spark.js";

const GLYPH = new Map([
    ["category", "bars"],
    ["series", "pulse"],
    ["points", "scatter"],
    ["distribution", "bars"],
]);

const AXIS = new Map([["orientation3d", "Orientation"]]);

const words = (key) => key.replace(/_/g, " ").replace(/^\w/, (c) => c.toUpperCase());

function glyph(family) {
    if (families.get(family.id)?.spatial) return "cube";
    return family.id.startsWith("pie") ? "pie" : (GLYPH.get(family.shaper) ?? "chart");
}

function candidates(role) {
    return store.schema.filter((c) => role.kinds.includes(c.kind));
}

function usable(family) {
    return family.roles.filter((r) => r.required).every((r) => candidates(r).length > 0);
}

const COLUMN = "column";

function kindOf(name) {
    return store.schema.find((c) => c.name === name)?.kind;
}

function chip(column) {
    const node = h(
        "span.column-chip",
        { title: `Drag ${column.name} onto a role`, "aria-label": `${column.name}, ${KINDS[column.kind]?.label}` },
        h("span.kind", {}, KINDS[column.kind]?.glyph ?? "?"),
        h("span.label", {}, column.name),
    );
    draggable(node, COLUMN, column.name, node, "copy");
    return node;
}

function well(role, field) {
    const needs = role.kinds.map((kind) => KINDS[kind]?.label ?? kind).join(" or ");
    field.classList.add("well");
    field.dataset.hint = `${role.name} needs a ${needs} column`;
    accepting(
        field,
        COLUMN,
        (name) => role.kinds.includes(kindOf(name)),
        (name) => store.setChart({ bindings: { ...store.chart.bindings, [role.name]: name } }),
    );
    return field;
}

function select(label, value, options, onchange) {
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

function familyCard(family) {
    const suggested = store.suggestions.some((s) => s.family === family.id);
    const enabled = usable(family);
    return h(
        "button.family",
        {
            className: `family${store.chart.family === family.id ? " on" : ""}${suggested ? " suggested" : ""}`,
            disabled: !enabled,
            title: enabled ? family.title : "This dataset has no columns of the kind this chart needs",
            onclick: () => choose(family.id),
        },
        h("span.family-mark", {}, icon(glyph(family)), new Glyph(family.id, family.title).element),
        h("span", {}, family.title),
        suggested && h("small", {}, "fits"),
    );
}

export function choose(id) {
    const suggestion = store.suggestions.find((s) => s.family === id);
    const family = store.families.find((f) => f.id === id);
    const bindings = suggestion
        ? { ...suggestion.bindings }
        : Object.fromEntries(
              family.roles.map((role) => [role.name, role.required ? (candidates(role)[0]?.name ?? "") : ""]),
          );
    store.setChart({
        family: id,
        bindings,
        variant: "",
        window: [0, 1],
        params: {},
        example: false,
        ...families.get(id)?.start(),
    });
}

function roles(family) {
    return family.roles.map((role) =>
        well(
            role,
            select(
                `${role.name}${role.required ? "" : " (optional)"}`,
                store.chart.bindings[role.name] ?? "",
                [...(role.required ? [] : [["", "None"]]), ...candidates(role).map((c) => [c.name, c.name])],
                (name) => store.setChart({ bindings: { ...store.chart.bindings, [role.name]: name } }),
            ),
        ),
    );
}

function bound(label, index) {
    const window = store.chart.window ?? [0, 1];
    const percent = Math.round(window[index] * 100);
    return h(
        "label.field",
        {},
        h("span", {}, `${label} · ${percent}%`),
        h("input", {
            type: "range",
            min: 0,
            max: 100,
            value: percent,
            "aria-label": `Zoom ${label.toLowerCase()} percent of the x axis`,
            onchange: (e) => {
                const next = [...window];
                next[index] = Number(e.target.value) / 100;
                store.setChart({ window: [Math.min(...next), Math.max(...next)] });
            },
        }),
    );
}

function detail() {
    return [
        select(
            "Detail",
            store.chart.reduce ?? "lttb",
            reducers.all().map((r) => [r.id, r.title]),
            (reduce) => store.setChart({ reduce }),
        ),
        bound("From", 0),
        bound("To", 1),
    ];
}

export function builder() {
    const family = store.families.find((f) => f.id === store.chart.family);
    const engine = family && families.get(family.id);
    return [
        h("div.section-title", {}, "Type"),
        ...picker(store.families, familyCard),
        family && h("div.section-title", {}, "Data"),
        family && h("div.column-chips", { role: "list", "aria-label": "Columns" }, store.schema.map(chip)),
        family &&
            h(
                "div.fields",
                {},
                h(
                    "label.field",
                    {},
                    h("span", {}, "Title"),
                    h("input", {
                        value: store.chart.title,
                        placeholder: store.dataset?.name.replace(/\.\w+$/, "") ?? "",
                        oninput: (e) => store.setChart({ title: e.target.value }),
                    }),
                ),
                roles(family),
                engine?.aggregated &&
                    select(
                        "Aggregate",
                        store.chart.aggregate,
                        aggregates.all().map((a) => [a.id, a.title]),
                        (aggregate) => store.setChart({ aggregate }),
                    ),
                engine?.zoomable && detail(),
                engine?.axes
                    .filter((axis) => axis.keys.length > 1)
                    .map((axis) =>
                        select(
                            AXIS.get(axis.name) ?? words(axis.name),
                            axis.pick(store.chart),
                            axis.keys.map((key) => [key, words(key)]),
                            (value) => store.setChart({ [axis.name]: value }),
                        ),
                    ),
            ),
        ...(family ? paramPanel() : []),
        family && h("div.section-title", {}, "Style"),
        family &&
            h(
                "button.link",
                { onclick: () => commands.run("chart.theme-studio") },
                icon("contrast"),
                Object.keys(store.chart.style ?? {}).length ? "Edit the chart theme…" : "Open the theme studio…",
            ),
        ...(family ? methodPanel() : []),
    ];
}
