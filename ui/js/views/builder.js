import { h, icon } from "../core/dom.js";
import { KINDS } from "../core/format.js";
import { store } from "../core/store.js";
import { draggable } from "../layout/sortable.js";
import { aggregates } from "../engine/aggregate.js";
import { families } from "../engine/families.js";
import { grains } from "../engine/grains.js";
import { words } from "../engine/methods.js";
import { commands } from "../commands/registry.js";
import { reducers } from "../engine/reducers.js";
import { methodPanel } from "./methods.js";
import { paramPanel } from "./params.js";
import { picker, wanted } from "./picker.js";
import { Shelf } from "./shelf.js";
import { Glyph } from "./spark.js";

const GLYPH = new Map([
    ["category", "bars"],
    ["series", "pulse"],
    ["points", "scatter"],
    ["distribution", "bars"],
]);

const DEPTH = new Map([["3d", "cube"]]);

const TYPES = new Shelf("types", "Type");

const COLUMN = "column";

const named = (axis) => words(axis.replace(/_?\d+d$/i, ""));

function glyph(family) {
    return DEPTH.get(family.kind) ?? GLYPH.get(family.shaper) ?? "chart";
}

function chip(column) {
    const node = h(
        "span.column-chip",
        {
            title: `Drag ${column.name} onto a parameter`,
            "aria-label": `${column.name}, ${KINDS[column.kind]?.label}`,
        },
        h("span.kind", {}, KINDS[column.kind]?.glyph ?? "?"),
        h("span.label", { translate: "no" }, column.name),
    );
    draggable(node, COLUMN, column.name, node, "copy");
    return node;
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

const MONTHS = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

function dated() {
    const dates = new Set(store.schema.filter((column) => column.kind === "date").map((column) => column.name));
    return Object.values(store.chart.bindings ?? {}).some((name) => dates.has(name));
}

function calendar() {
    const grain = store.chart.grain ?? "";
    return [
        select("Grain", grain, [["", "Each date"], ...grains.all().map((g) => [g.id, g.title])], (grain) =>
            store.setChart({ grain }),
        ),
        grain === "fiscal" &&
            select(
                "Fiscal year starts",
                String(store.chart.fiscal ?? 1),
                MONTHS.map((month, i) => [String(i + 1), month]),
                (fiscal) => store.setChart({ fiscal: Number(fiscal) }),
            ),
        grain &&
            select(
                "Empty periods",
                store.chart.empty ?? "gap",
                [
                    ["gap", "Leave out"],
                    ["zero", "Show as zero"],
                ],
                (empty) => store.setChart({ empty }),
            ),
    ];
}

function familyCard(family) {
    const suggested = store.suggestions.some((s) => s.family === family.id);
    const enabled = family.usable(store.schema);
    return h(
        "button.family",
        {
            className: `family${store.chart.family === family.id ? " on" : ""}${suggested ? " suggested" : ""}`,
            disabled: !enabled,
            title: enabled ? family.title : "This dataset has no columns of the kind this chart needs",
            onclick: () => choose(family.id, wanted(family)?.key),
        },
        h("span.family-mark", {}, icon(glyph(family)), new Glyph(family.id, family.title).element),
        h("span", {}, family.title),
        suggested && h("small", {}, "fits"),
    );
}

export function choose(id, key) {
    const family = families.get(id);
    const suggestion = store.suggestions.find((s) => s.family === id && (!key || s.variant === key));
    store.setChart({
        family: id,
        bindings: { ...(suggestion?.bindings ?? {}) },
        variant: "",
        window: [0, 1],
        params: {},
        example: !suggestion,
        ...(family ? { [family.selector]: key ?? suggestion?.variant ?? "" } : {}),
    });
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

function axes(family) {
    return family.axes
        .filter((axis) => axis.keys.length > 1)
        .map((axis) =>
            select(
                named(axis.name),
                family.pick(axis, store.chart),
                axis.keys.map((key) => [key, words(key)]),
                (value) => store.setChart({ [axis.name]: value }),
            ),
        );
}

export function builder() {
    const family = families.get(store.chart.family);
    const shaping = store.shaping ?? {};
    return [
        TYPES.render(...picker(store.families, familyCard)),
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
                shaping.aggregated &&
                    select(
                        "Aggregate",
                        store.chart.aggregate,
                        aggregates.all().map((a) => [a.id, a.title]),
                        (aggregate) => store.setChart({ aggregate }),
                    ),
                shaping.aggregated && dated() && calendar(),
                shaping.zoomable && detail(),
                axes(family),
            ),
        ...(family ? paramPanel(family) : []),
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
