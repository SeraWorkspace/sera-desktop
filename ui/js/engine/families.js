import { call } from "../core/ipc.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { engine } from "./engine.js";

export class Family {
    constructor(id, builder, shaper, { themed = false } = {}) {
        this.id = id;
        this.builder = builder;
        this.shaper = shaper;
        this.themed = themed;
    }

    get aggregated() {
        return false;
    }

    async kwargs(dataset, chart) {
        const data = await call("charts.shape", {
            id: dataset,
            shaper: this.shaper,
            bindings: Object.fromEntries(Object.entries(chart.bindings).filter(([, column]) => column)),
            aggregate: chart.aggregate,
        });
        return {
            title: chart.title,
            ...data,
            ...(this.themed && chart.theme ? { theme: chart.theme } : {}),
        };
    }
}

export async function draw(width, height) {
    const family = families.get(store.chart.family);
    if (!family || store.active === null) throw new Error("pick a chart first");
    const chart = { ...store.chart, title: store.chart.title || store.dataset.name.replace(/\.\w+$/, "") };
    const kwargs = { ...(await family.kwargs(store.active, chart)), width, height };
    return engine.render(family.builder, kwargs);
}

export class CategoryFamily extends Family {
    constructor(id, builder, options) {
        super(id, builder, "category", options);
    }

    get aggregated() {
        return true;
    }
}

export class SeriesFamily extends Family {
    constructor(id, builder, options) {
        super(id, builder, "series", options);
    }

    get aggregated() {
        return true;
    }
}

export class PointFamily extends Family {
    constructor(id, builder, options) {
        super(id, builder, "points", options);
    }
}

export class DistributionFamily extends Family {
    constructor(id, builder, options) {
        super(id, builder, "distribution", options);
    }
}

export const families = new Registry();

families.register(new CategoryFamily("bar", "buildBarChart"));
families.register(new CategoryFamily("pie", "buildPieChart"));
families.register(new CategoryFamily("bar_3d", "buildBar3dChart", { themed: true }));
families.register(new SeriesFamily("line", "buildLineChart"));
families.register(new PointFamily("scatter", "buildScatterChart"));
families.register(new PointFamily("scatter_3d", "buildScatter3dChart", { themed: true }));
families.register(new DistributionFamily("histogram", "buildHistogram"));

export const THEMES = ["deluxe", "prism", "aurora", "glow"];
