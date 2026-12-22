import { call } from "../core/ipc.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { catalog } from "./catalog.js";
import { engine } from "./engine.js";
import { decorate } from "./methods.js";
import { Theme } from "./themes.js";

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

const unpivot = ({ labels, series, series_names: names }, [label, value]) => ({
    [label]: names.flatMap(() => labels),
    group: names.flatMap((name) => labels.map(() => name)),
    [value]: series.flat(),
});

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

const pivoted = (kwargs) => Array.isArray(kwargs.series) && Array.isArray(kwargs.series_names);

export class Family {
    constructor({ id, title, roles, shaper }, entry = {}) {
        const { kind = "2d", variants = [], default: variant, axes = {}, selector = "variant" } = entry;
        this.id = id;
        this.title = title;
        this.roles = roles;
        this.shaper = shaper;
        this.kind = kind;
        this.entry = entry;
        this.selector = selector;
        this.variants = variants.map((v) => v.key);
        this.axes = Object.entries(axes).map(([name, axis]) => new Axis(name, axis));
        this.variants.length && this.axes.unshift(new Axis(selector, { keys: this.variants, default: variant }));
    }

    variant(chart) {
        const axis = this.axes.find((a) => a.name === this.selector);
        return axis && this.entry.variant ? this.entry.variant(axis.pick(chart)) : null;
    }

    supplies(name) {
        return this.roles.some((role) => role.name === name);
    }

    binds() {
        return false;
    }

    get exemplary() {
        return false;
    }

    start() {
        return {};
    }

    requires() {
        return false;
    }

    check() {
        return null;
    }

    explain(chart, kwargs) {
        const missing = (this.variant(chart)?.required ?? []).filter((name) => !String(kwargs[name] ?? "").length);
        return missing.length
            ? new Error(`${this.title} needs ${missing.join(", ")}: bind a column or enter a value in the inspector`)
            : null;
    }

    get aggregated() {
        return false;
    }

    get zoomable() {
        return false;
    }

    get groupings() {
        return [];
    }

    grouped(data, options) {
        return data.series && !this.groupings.includes(options.variant) ? { variant: this.groupings[0] } : {};
    }

    detail() {
        return {};
    }

    get spatial() {
        return this.kind === "3d";
    }

    settings(chart) {
        return Object.fromEntries(
            Object.entries(chart.params ?? {}).filter(([, value]) => value !== null && value !== undefined),
        );
    }

    chosen(axis, chart) {
        const key = axis.pick(chart);
        return axis.name === this.selector && this.entry.variant ? this.entry.variant(key).value : key;
    }

    options(chart) {
        return {
            ...this.settings(chart),
            ...Object.fromEntries(
                this.axes
                    .map((axis) => [axis.name, this.chosen(axis, chart)])
                    .filter(([, value]) => value && value !== "none"),
            ),
        };
    }

    columns(kwargs) {
        return Object.fromEntries(
            this.roles.filter((role) => Array.isArray(kwargs[role.name])).map((role) => [role.name, kwargs[role.name]]),
        );
    }

    restore({ kwargs, methods }) {
        const columns = this.columns(kwargs);
        if (!Object.keys(columns).length) throw new Error(`the code holds no data for a ${this.title} chart`);
        const options = this.axes
            .filter((axis) => axis.keys.includes(kwargs[axis.name]))
            .map((axis) => [axis.name, kwargs[axis.name]]);
        return {
            columns,
            chart: {
                family: this.id,
                title: kwargs.title ?? "",
                bindings: Object.fromEntries(Object.keys(columns).map((name) => [name, name])),
                aggregate: "sum",
                window: [0, 1],
                variant: "",
                ...Object.fromEntries(options),
                methods: methods.map((call) => ({ ...call, enabled: true })),
            },
        };
    }

    async kwargs(dataset, chart) {
        const data = await call("charts.shape", {
            id: dataset,
            shaper: this.shaper,
            bindings: Object.fromEntries(Object.entries(chart.bindings).filter(([, column]) => column)),
            aggregate: chart.aggregate,
            ...this.detail(chart),
            ...(chart.where?.length ? { where: chart.where } : {}),
        });
        const options = this.options(chart);
        return { title: chart.title, ...data, ...options, ...this.grouped(data, options) };
    }
}

export class CategoryFamily extends Family {
    get aggregated() {
        return true;
    }

    get groupings() {
        return ["grouped", "stacked", "relative"];
    }

    columns(kwargs) {
        return pivoted(kwargs) ? unpivot(kwargs, ["labels", "values"]) : super.columns(kwargs);
    }
}

export class SeriesFamily extends Family {
    get aggregated() {
        return true;
    }

    get zoomable() {
        return true;
    }

    get groupings() {
        return ["multi", "connected_scatter", "dashed", "filled", "gapped", "neon", "sparkline"];
    }

    grouped(data, options) {
        const grouped = super.grouped(data, options);
        return data.series ? { ...grouped, x_labels: data.labels } : grouped;
    }

    detail(chart) {
        return { reduce: chart.reduce ?? "lttb", window: chart.window ?? [0, 1] };
    }

    columns(kwargs) {
        if (pivoted(kwargs)) return unpivot(kwargs, ["x", "y"]);
        return Array.isArray(kwargs.labels) && Array.isArray(kwargs.values)
            ? { x: kwargs.labels, y: kwargs.values }
            : {};
    }
}

export class PointFamily extends Family {
    columns(kwargs) {
        const color = kwargs.categories ?? kwargs.color_values;
        return { ...super.columns(kwargs), ...(Array.isArray(color) ? { color } : {}) };
    }
}

export class DistributionFamily extends Family {}

const order = (key) => Number(key.split("#")[1] ?? 0);

export class LibraryFamily extends Family {
    supplies() {
        return false;
    }

    binds(setting) {
        return setting.data;
    }

    get exemplary() {
        return true;
    }

    start() {
        return { example: true };
    }

    requires(setting) {
        return setting.required;
    }

    check(chart, kwargs) {
        return this.explain(chart, kwargs);
    }

    table(kwargs) {
        const flat = Object.entries(kwargs).filter(
            ([, value]) => Array.isArray(value) && value.length && value.every((item) => !Array.isArray(item)),
        );
        const sizes = Map.groupBy(flat, ([, value]) => value.length);
        const [, widest = []] = [...sizes].sort(([, a], [, b]) => b.length - a.length)[0] ?? [];
        return Object.fromEntries(widest);
    }

    restore({ kwargs, methods }) {
        const columns = this.table(kwargs);
        if (!Object.keys(columns).length) throw new Error(`the code holds no data for a ${this.title} chart`);
        const options = this.axes.filter((axis) => axis.name !== this.selector).map((axis) => axis.name);
        const chosen = this.entry.variants?.find((variant) => variant.value === kwargs[this.selector]);
        const params = Object.fromEntries(
            Object.entries(kwargs).filter(
                ([name]) => !(name in columns) && !options.includes(name) && this.entry.accepts(name),
            ),
        );
        return {
            columns,
            chart: {
                family: this.id,
                title: kwargs.title ?? "",
                bindings: Object.fromEntries(Object.keys(columns).map((name) => [name, name])),
                params,
                example: false,
                ...(chosen ? { [this.selector]: chosen.key } : {}),
                ...Object.fromEntries(
                    this.axes
                        .filter((axis) => options.includes(axis.name) && axis.keys.includes(kwargs[axis.name]))
                        .map((axis) => [axis.name, kwargs[axis.name]]),
                ),
                methods: methods.map((call) => ({ ...call, enabled: true })),
            },
        };
    }

    fit(schema, chart) {
        const taken = new Set();
        const settings = this.variant(chart).settings.filter((setting) => setting.data);
        return Object.fromEntries(
            [...settings.filter((s) => s.required), ...settings.filter((s) => !s.required)].flatMap((setting) => {
                const column = schema.find((c) => setting.param.kinds.includes(c.kind) && !taken.has(c.name));
                column && taken.add(column.name);
                return column ? [[setting.param.multiple ? `${setting.name}#0` : setting.name, column.name]] : [];
            }),
        );
    }

    columns(variant, data) {
        const groups = Map.groupBy(Object.keys(data), (key) => key.split("#")[0]);
        return Object.fromEntries(
            [...groups].map(([name, keys]) => {
                const param = variant.setting(name).param;
                const values = param.multiple
                    ? keys.sort((a, b) => order(a) - order(b)).map((key) => data[key])
                    : data[keys[0]];
                return [name, param.cast(values)];
            }),
        );
    }

    async kwargs(dataset, chart) {
        const variant = this.variant(chart);
        const params = chart.params ?? {};
        const known = new Set([...variant.settings.map((setting) => setting.name), ...Object.keys(params)]);
        const bindings = Object.fromEntries(
            Object.entries(chart.bindings ?? {}).filter(([key, column]) => column && known.has(key.split("#")[0])),
        );
        const data = Object.keys(bindings).length
            ? await call("charts.shape", {
                  id: dataset,
                  shaper: this.shaper,
                  bindings,
                  ...(chart.where?.length ? { where: chart.where } : {}),
              })
            : {};
        const example = chart.example
            ? Object.fromEntries(Object.entries(variant.example).filter(([name]) => !(name in params)))
            : {};
        return { title: chart.title, ...example, ...this.options(chart), ...this.columns(variant, data) };
    }
}

const SHAPERS = new Map([
    ["category", CategoryFamily],
    ["series", SeriesFamily],
    ["points", PointFamily],
    ["distribution", DistributionFamily],
    ["columns", LibraryFamily],
]);

export const families = new Registry();

export async function discover(specs) {
    await catalog.load();
    const known = new Set(specs.map((spec) => spec.id));
    const all = [
        ...specs,
        ...catalog
            .all()
            .filter((entry) => !known.has(entry.id))
            .map((entry) => entry.spec),
    ];
    all.filter((spec) => !families.has(spec.id)).forEach((spec) =>
        families.register(new (SHAPERS.get(spec.shaper) ?? Family)(spec, catalog.get(spec.id))),
    );
    return all;
}

export async function recipe(width, height, chart = store.chart, dataset = store.active) {
    const family = families.get(chart.family);
    if (!family || dataset === null) throw new Error("pick a chart first");
    const name = store.datasets.find((d) => d.id === dataset)?.name ?? "";
    const titled = { ...chart, title: chart.title || name.replace(/\.\w+$/, "") };
    const kwargs = { ...(await family.kwargs(dataset, titled)), width, height };
    const style = [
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
    return { family: family.id, kwargs, methods };
}

export async function draw(width, height, chart = store.chart, dataset = store.active) {
    const { family, kwargs, methods } = await recipe(width, height, chart, dataset);
    const drawn = families.get(family);
    const blocked = drawn.check(chart, kwargs);
    if (blocked) throw blocked;
    const html = await engine.render(family, kwargs).catch((error) => {
        throw drawn.explain(chart, kwargs) ?? error;
    });
    return decorate(html, methods);
}
