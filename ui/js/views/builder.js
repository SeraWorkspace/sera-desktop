import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { aggregates } from "../engine/aggregate.js";
import { CategoryFamily, families, THEMES } from "../engine/families.js";

const GLYPH = {
    bar: "bars",
    bar_3d: "cube",
    pie: "pie",
    line: "pulse",
    scatter: "scatter",
    scatter_3d: "cube",
    histogram: "bars",
};
const KIND = { numeric: "numeric", categorical: "categorical" };

function candidates(role) {
    return store.schema.filter((c) => c.kind === KIND[role.kind]);
}

function usable(family) {
    return family.roles.filter((r) => r.required).every((r) => candidates(r).length > 0);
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
        icon(GLYPH[family.id] ?? "chart"),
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
    store.setChart({ family: id, bindings });
}

function roles(family) {
    return family.roles.map((role) =>
        select(
            `${role.name}${role.required ? "" : " (optional)"}`,
            store.chart.bindings[role.name] ?? "",
            [...(role.required ? [] : [["", "None"]]), ...candidates(role).map((c) => [c.name, c.name])],
            (name) => store.setChart({ bindings: { ...store.chart.bindings, [role.name]: name } }),
        ),
    );
}

export function builder() {
    const family = store.families.find((f) => f.id === store.chart.family);
    const engine = family && families.get(family.id);
    return [
        h("div.section-title", {}, "Type"),
        h("div.families", {}, store.families.map(familyCard)),
        family && h("div.section-title", {}, "Data"),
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
                engine instanceof CategoryFamily &&
                    store.chart.bindings.values &&
                    select(
                        "Aggregate",
                        store.chart.aggregate,
                        aggregates.all().map((a) => [a.id, a.title]),
                        (aggregate) => store.setChart({ aggregate }),
                    ),
                engine?.themed &&
                    select(
                        "Theme",
                        store.chart.theme,
                        THEMES.map((t) => [t, t[0].toUpperCase() + t.slice(1)]),
                        (theme) => store.setChart({ theme }),
                    ),
            ),
    ];
}
