import { call } from "../core/ipc.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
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

export class Family {
    constructor({ id, title, roles, shaper }, { kind = "2d", variants = [], default: variant, axes = {} } = {}) {
        this.id = id;
        this.title = title;
        this.roles = roles;
        this.shaper = shaper;
        this.kind = kind;
        this.variants = variants.map((v) => v.key);
        this.axes = Object.entries(axes).map(([name, axis]) => new Axis(name, axis));
        this.variants.length && this.axes.unshift(new Axis("variant", { keys: this.variants, default: variant }));
    }

    get aggregated() {
        return false;
    }

    get zoomable() {
        return false;
    }

    detail() {
        return {};
    }

    get spatial() {
        return this.kind === "3d";
    }

    options(chart) {
        return Object.fromEntries(
            this.axes.map((axis) => [axis.name, axis.pick(chart)]).filter(([, value]) => value && value !== "none"),
        );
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
        return { title: chart.title, ...data, ...this.options(chart) };
    }
}

export class CategoryFamily extends Family {
    get aggregated() {
        return true;
    }
}

export class SeriesFamily extends Family {
    get aggregated() {
        return true;
    }

    get zoomable() {
        return true;
    }

    detail(chart) {
        return { reduce: chart.reduce ?? "lttb", window: chart.window ?? [0, 1] };
    }
}

export class PointFamily extends Family {}

export class DistributionFamily extends Family {}

const SHAPERS = new Map([
    ["category", CategoryFamily],
    ["series", SeriesFamily],
    ["points", PointFamily],
    ["distribution", DistributionFamily],
]);

export const families = new Registry();

export async function discover(specs) {
    const catalog = await engine.catalog();
    specs
        .filter((spec) => !families.has(spec.id))
        .forEach((spec) => families.register(new (SHAPERS.get(spec.shaper) ?? Family)(spec, catalog[spec.id])));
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
    return decorate(await engine.render(family, kwargs), methods);
}
