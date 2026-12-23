import { h, icon } from "../core/dom.js";
import { KINDS } from "../core/format.js";
import { store } from "../core/store.js";
import { draggable } from "../layout/sortable.js";
import { aggregates } from "../engine/aggregate.js";
import { families } from "../engine/families.js";
import { calculations } from "../engine/calculations.js";
import { grains } from "../engine/grains.js";
import { words } from "../engine/methods.js";
import { commands } from "../commands/registry.js";
import { Preview } from "../engine/previews.js";
import { reducers } from "../engine/reducers.js";
import { art, gallery } from "./gallery.js";
import { methodPanel } from "./methods.js";
import { paramPanel } from "./params.js";
import { picker, wanted } from "./picker.js";
import { Shelf } from "./shelf.js";

const GLYPH = new Map([
    ["category", "bars"],
    ["series", "pulse"],
    ["points", "scatter"],
    ["distribution", "bars"],
]);

const DEPTH = new Map([["3d", "cube"]]);

const TYPES = new Shelf("types", "Type");

const VARIANTS = new Shelf("variants", "Variants", { height: 240 });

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

function measure() {
    const { aggregate, percent } = aggregates.resolve(store.chart.aggregate);
    const numeric = store.schema.filter((column) => column.kind === "numeric");
    return [
        select(
            "Aggregate",
            aggregate?.quantile ? aggregate.id : store.chart.aggregate,
            aggregates.all().map((a) => [a.id, a.title]),
            (id) => store.setChart({ aggregate: aggregates.get(id)?.quantile ? "p95" : id }),
        ),
        aggregate?.quantile &&
            h(
                "label.field",
                {},
                h("span", {}, "Percentile"),
                h("input", {
                    type: "number",
                    min: 0,
                    max: 100,
                    step: "any",
                    value: percent ?? 95,
                    onchange: (e) => {
                        const value = Math.min(100, Math.max(0, Number(e.target.value) || 0));
                        store.setChart({ aggregate: `p${value}` });
                    },
                }),
            ),
        aggregate?.weighted &&
            select(
                "Weight",
                store.chart.weight ?? "",
                [["", "Equal weights"], ...numeric.map((column) => [column.name, column.name])],
                (weight) => store.setChart({ weight }),
            ),
    ];
}

function calculation() {
    const chosen = calculations.get(store.chart.calculation ?? "");
    return [
        select(
            "Calculation",
            chosen?.id ?? "",
            [["", "None"], ...calculations.all().map((c) => [c.id, c.title])],
            (id) =>
                store.setChart({
                    calculation: id,
                    ...(calculations.get(id)?.spanned ? { span: store.chart.span ?? 3 } : {}),
                }),
        ),
        chosen?.spanned &&
            h(
                "label.field",
                {},
                h("span", {}, "Periods in the window"),
                h("input", {
                    type: "number",
                    min: 1,
                    value: store.chart.span ?? 3,
                    onchange: (e) => store.setChart({ span: Math.max(1, Math.round(Number(e.target.value) || 1)) }),
                }),
            ),
    ];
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

const current = (family) => family.variant(store.chart.family === family.id ? store.chart : {});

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
        family.variants.length ? art(new Preview(family, current(family)), glyph(family)) : icon(glyph(family)),
        h("span", {}, family.title),
        suggested && h("small", {}, "fits"),
    );
}

function variantCard(family, variant) {
    const chosen = family.variant(store.chart).key === variant.key;
    const suggested = store.suggestions.some((s) => s.family === family.id && s.variant === variant.key);
    const preview = new Preview(family, variant);
    return h(
        "button.variant",
        {
            className: `variant${chosen ? " on" : ""}${suggested ? " suggested" : ""}`,
            title: `${family.title} · ${preview.title}`,
            "aria-pressed": String(chosen),
            dataset: {
                variant: variant.key,
                terms: [family.id, family.title, ...variant.names].join(" ").replace(/_/g, " ").toLowerCase(),
            },
            onclick: () => store.setChart({ [family.selector]: variant.key }),
        },
        art(preview, glyph(family)),
        h("span", {}, preview.title),
        suggested && h("small", {}, "fits"),
    );
}

function variants(family, cards) {
    return cards.length > 1 && VARIANTS.render(gallery("variants", cards, `${family.title} variants`));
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
        .filter((axis) => axis.keys.length > 1 && axis.name !== family.selector)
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
    const shown = family ? family.variants.map((variant) => variantCard(family, variant)) : [];
    return [
        TYPES.render(...picker(store.families, familyCard, shown)),
        family && variants(family, shown),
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
                shaping.aggregated && measure(),
                shaping.aggregated && dated() && calendar(),
                shaping.aggregated && calculation(),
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
