import { call } from "../core/ipc.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { wardrobe } from "./appearance.js";
import { arcs } from "./arcs.js";
import { SUPPLIED, Variant, catalog } from "./catalog.js";
import { engine } from "./engine.js";
import { legibility } from "./legible.js";
import { decorate, methods as known } from "./methods.js";
import { Theme } from "./themes.js";
import { looks } from "../commands/looks.js";

const SEPARATOR = "#";
const GROUP = "group";

export class Axis {
    constructor(name, { keys = [], default: fallback = keys[0] } = {}) {
        this.name = name;
        this.keys = keys;
        this.fallback = fallback;
    }

    pick(chart) {
        const value = chart[this.name];
        return this.keys.includes(value) ? value : this.fallback;
    }
}

const base = (key) => key.split(SEPARATOR)[0];

const present = (value) => value !== null && value !== undefined;

const flat = (value) => Array.isArray(value) && value.length > 0 && value.every((item) => !Array.isArray(item));

const nested = (value) => Array.isArray(value) && value.length > 0 && value.every(flat);

function table(kwargs, skipped) {
    const columns = Object.entries(kwargs)
        .filter(([name]) => !skipped.includes(name))
        .flatMap(([name, value]) =>
            flat(value)
                ? [[name, value]]
                : nested(value)
                  ? value.map((row, at) => [`${name}${SEPARATOR}${at}`, row])
                  : [],
        );
    const sizes = Map.groupBy(columns, ([, value]) => value.length);
    const [, widest = []] = [...sizes].sort(([, a], [, b]) => b.length - a.length)[0] ?? [];
    return Object.fromEntries(widest);
}

const TICKS = { glyph: 6, span: 10, shown: 12, room: 0.8, angle: -35 };
const COMPANIONS = new Map([
    ["zoom", ["no_select"]],
    ["magnify", ["no_select"]],
]);
const TURNS = new Set(["rotate_labels", "axis_label_angle", "x_labels_rotation", "y_labels_rotation"]);

const crowded = ({ labels, width }) => {
    if (!Array.isArray(labels) || !labels.length) return false;
    const widest = labels.reduce((most, label) => Math.max(most, Math.min(String(label).length, TICKS.span)), 0);
    return Math.min(labels.length, TICKS.shown) * widest * TICKS.glyph > width * TICKS.room;
};

export class Family {
    constructor(spec) {
        this.id = spec.id;
        this.title = spec.title;
        this.kind = spec.kind;
        this.shaper = spec.shaper;
        this.selector = spec.selector;
        this.default = spec.default;
        this.lineage = spec.lineage;
        this.variants = spec.variants.map((variant) => new Variant(catalog, variant));
        this.axes = spec.axes.map((axis) => new Axis(axis.name, axis));
        this.variants.length &&
            this.axes.unshift(
                new Axis(this.selector, { keys: this.variants.map((v) => v.key), default: this.default }),
            );
        this.terms = [this.id, this.title, this.kind, ...this.variants.flatMap((variant) => variant.names)]
            .join(" ")
            .replace(/_/g, " ")
            .toLowerCase();
    }

    get spatial() {
        return this.kind === "3d";
    }

    get skipped() {
        return [...SUPPLIED, ...this.axes.map((axis) => axis.name)];
    }

    variant(chart = {}) {
        const key = chart[this.selector];
        return (
            this.variants.find((variant) => variant.names.includes(key)) ??
            this.variants.find((variant) => variant.key === this.default) ??
            this.variants[0]
        );
    }

    matching(words) {
        const own = new Set(`${this.id} ${this.title}`.toLowerCase().split(/[\s_]+/));
        const asked = words.filter((word) => !own.has(word));
        return asked.length
            ? this.variants.find((variant) =>
                  variant.names.some((name) => name.split("_").every((word) => asked.includes(word))),
              )
            : null;
    }

    usable(schema) {
        return (this.variant()?.required ?? [])
            .filter((setting) => setting.data)
            .every((setting) => schema.some((column) => setting.accepts(column.kind)));
    }

    settings(chart) {
        return Object.fromEntries(Object.entries(chart.params ?? {}).filter(([, value]) => present(value)));
    }

    pick(axis, chart) {
        return axis.name === this.selector ? this.variant(chart)?.key : axis.pick(chart);
    }

    options(chart) {
        return Object.fromEntries(
            this.axes
                .map((axis) => [axis.name, this.pick(axis, chart)])
                .filter(([, value]) => value && value !== "none"),
        );
    }

    explain(chart, kwargs) {
        const missing = (this.variant({ ...chart, ...kwargs })?.required ?? [])
            .map((setting) => setting.name)
            .filter((name) => !String(kwargs[name] ?? "").length);
        return missing.length
            ? new Error(`${this.title} needs ${missing.join(", ")}: bind a column or enter a value in the inspector`)
            : null;
    }

    restore({ kwargs, methods }) {
        const columns = table(kwargs, this.skipped);
        if (!Object.keys(columns).length) throw new Error(`the code holds no data for a ${this.title} chart`);
        const consumed = new Set(Object.keys(columns).map(base));
        const chosen = this.variants.find((variant) => variant.names.includes(kwargs[this.selector]));
        const params = Object.fromEntries(
            Object.entries(kwargs).filter(([name]) => !consumed.has(name) && !this.skipped.includes(name)),
        );
        return {
            columns,
            chart: {
                family: this.id,
                title: kwargs.title ?? "",
                bindings: Object.fromEntries(Object.keys(columns).map((name) => [name, name])),
                aggregate: "sum",
                window: [0, 1],
                params,
                example: false,
                ...Object.fromEntries(
                    this.axes
                        .filter((axis) => axis.name !== this.selector && axis.keys.includes(kwargs[axis.name]))
                        .map((axis) => [axis.name, kwargs[axis.name]]),
                ),
                ...(chosen ? { [this.selector]: chosen.key } : {}),
                methods: methods.map((call) => ({ ...call, enabled: true })),
            },
        };
    }

    async shape(dataset, chart) {
        const variant = this.variant(chart);
        const params = this.settings(chart);
        const known = new Set([...variant.settings.map((setting) => setting.name), ...Object.keys(params)]);
        const grouped = Boolean(chart.bindings?.[GROUP]);
        const bindings = Object.fromEntries(
            Object.entries(chart.bindings ?? {}).filter(([key, column]) => column && (grouped || known.has(base(key)))),
        );
        const shaped = await call("charts.shape", {
            id: dataset,
            family: this.id,
            variant: variant.key,
            bindings,
            aggregate: chart.aggregate ?? "sum",
            ...(chart.weight ? { weight: chart.weight } : {}),
            ...(chart.grain ? { grain: chart.grain, fiscal: chart.fiscal ?? 1, empty: chart.empty ?? "gap" } : {}),
            ...(chart.calculation ? { calculation: chart.calculation, span: chart.span ?? 3 } : {}),
            reduce: chart.reduce ?? "lttb",
            window: chart.window ?? [0, 1],
            ...(chart.where?.length ? { where: chart.where } : {}),
        });
        const data = relabel(shaped.kwargs, bindings);
        const drawn = shaped.variant ? { ...chart, [this.selector]: shaped.variant } : chart;
        const free = ([name]) => !(name in data);
        const example =
            chart.example && !Object.keys(data).length
                ? Object.fromEntries(
                      Object.entries(this.variant(drawn).example).filter(([name]) => !(name in data || name in params)),
                  )
                : {};
        return {
            kwargs: {
                title: chart.title,
                ...data,
                ...example,
                ...Object.fromEntries(Object.entries(params).filter(free)),
                ...this.options(drawn),
            },
            shaping: { shaper: shaped.shaper, aggregated: shaped.aggregated, zoomable: shaped.zoomable },
        };
    }

    async kwargs(dataset, chart) {
        return (await this.shape(dataset, chart)).kwargs;
    }
}

function relabel(data, bindings) {
    return Object.fromEntries(
        Object.entries(data).map(([name, value]) => {
            const look = looks.of(bindings[name]);
            return [name, look?.dated && Array.isArray(value) ? value.map((v) => look.render(v) ?? v) : value];
        }),
    );
}

export const families = new Registry();

export function adopt(wire) {
    return families.replace(wire.families.map((spec) => new Family(spec))).all();
}

export async function discover() {
    return adopt(await catalog.load());
}

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

export async function recipe(width, height, chart = store.chart, dataset = store.active, { exporting = false } = {}) {
    const family = families.get(chart.family);
    if (!family || dataset === null) throw new Error("pick a chart first");
    const name = store.datasets.find((d) => d.id === dataset)?.name ?? "";
    const titled = { ...chart, title: chart.title || name.replace(/\.\w+$/, "") };
    const shaped = await family.shape(dataset, titled);
    const kwargs = { ...shaped.kwargs, width, height };
    const style = [
        ...wardrobe.ambience({ ...(store.brand?.values ?? {}), ...(chart.style ?? {}) }, exporting, family.kind),
        ...new Theme(store.brand ?? {}).calls(),
        ...new Theme({ kind: chart.styleKind, values: chart.style ?? {} }).calls(),
    ];
    const methods = [...style, ...(chart.methods ?? []).filter((call) => call.enabled !== false)].map(
        ({ name, args }) => ({
            name,
            args: args ?? {},
        }),
    );
    family.kind === "2d" &&
        crowded(kwargs) &&
        !methods.some((call) => TURNS.has(call.name)) &&
        methods.push({ name: "rotate_labels", args: { angle: TICKS.angle } });
    [...new Set(methods.flatMap((call) => COMPANIONS.get(call.name) ?? []))]
        .filter((name) => !methods.some((call) => call.name === name))
        .forEach((name) => methods.push({ name, args: {} }));
    const focus = chart.focus === undefined ? -1 : (kwargs.labels ?? []).indexOf(chart.focus);
    focus >= 0 &&
        methods.push(
            { name: "dim_others", args: { keep: [focus], opacity: 0.25 } },
            { name: "highlight", args: { index: focus } },
        );
    chart === store.chart && !same(store.shaping, shaped.shaping) && store.set({ shaping: shaped.shaping });
    return { family: family.id, kwargs, methods };
}

export async function draw(width, height, chart = store.chart, dataset = store.active, options = {}) {
    const { family, kwargs, methods } = await recipe(width, height, chart, dataset, options);
    const drawn = families.get(family);
    const blocked = drawn.explain(chart, kwargs);
    if (blocked) throw blocked;
    const calls = methods.filter((call) => known.has(call.name));
    if (catalog.beyond.applies(calls)) return legibility.apply(arcs.apply(await catalog.draw(family, kwargs, calls)));
    const html = await engine.render(family, kwargs).catch((error) => {
        throw drawn.explain(chart, kwargs) ?? error;
    });
    return legibility.apply(decorate(arcs.apply(html), calls));
}
