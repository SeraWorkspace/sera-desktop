import { column } from "../core/ipc.js";
import { Registry } from "../core/registry.js";
import { group, round, stride } from "./aggregate.js";

const CATEGORY_LIMIT = 24;
const SERIES_BUDGET = 1500;
const POINT_BUDGET = 4000;
const SAMPLE_BUDGET = 50000;

export class Family {
    constructor(id, builder, { themed = false } = {}) {
        this.id = id;
        this.builder = builder;
        this.themed = themed;
    }

    async columns(dataset, bindings) {
        const entries = await Promise.all(
            Object.entries(bindings)
                .filter(([, name]) => name)
                .map(async ([role, name]) => [role, await column(dataset, name)]),
        );
        return Object.fromEntries(entries);
    }

    async kwargs(dataset, chart) {
        const data = this.shape(await this.columns(dataset, chart.bindings), chart);
        return {
            title: chart.title,
            ...data,
            ...(this.themed && chart.theme ? { theme: chart.theme } : {}),
        };
    }

    shape() {
        return {};
    }
}

export class CategoryFamily extends Family {
    aggregated = true;

    shape({ labels, values }, chart) {
        return group(labels, values, values ? chart.aggregate : "count", CATEGORY_LIMIT);
    }
}

export class SeriesFamily extends Family {
    shape({ x, y }) {
        const points = [];
        for (let row = 0; row < x.rows; row++) {
            if (x.valid(row) && y.valid(row)) points.push([x.values[row], y.values[row]]);
        }
        points.sort((a, b) => a[0] - b[0]);
        const step = stride(points.length, SERIES_BUDGET);
        const buckets = [];
        for (let i = 0; i < points.length; i += step) {
            const bucket = points.slice(i, i + step);
            const mean = bucket.reduce((acc, [, v]) => acc + v, 0) / bucket.length;
            buckets.push([bucket[0][0], round(mean)]);
        }
        return { labels: buckets.map(([x]) => String(round(x))), values: buckets.map(([, y]) => y) };
    }
}

export class PointFamily extends Family {
    constructor(id, builder, roles, options) {
        super(id, builder, options);
        this.roles = roles;
    }

    shape(columns) {
        const present = this.roles.filter((role) => columns[role]);
        const rows = columns[present[0]].rows;
        const step = stride(rows, POINT_BUDGET);
        const out = Object.fromEntries(present.map((role) => [role, []]));
        for (let row = 0; row < rows; row += step) {
            if (present.every((role) => columns[role].valid(row))) {
                present.forEach((role) => out[role].push(columns[role].values[row]));
            }
        }
        return out;
    }
}

export class DistributionFamily extends Family {
    shape({ values }) {
        const step = stride(values.rows, SAMPLE_BUDGET);
        const out = [];
        for (let row = 0; row < values.rows; row += step) {
            if (values.valid(row)) out.push(values.values[row]);
        }
        return { values: out };
    }
}

export const families = new Registry();

families.register(new CategoryFamily("bar", "buildBarChart"));
families.register(new CategoryFamily("pie", "buildPieChart"));
families.register(new CategoryFamily("bar_3d", "buildBar3dChart", { themed: true }));
families.register(new SeriesFamily("line", "buildLineChart"));
families.register(new PointFamily("scatter", "buildScatterChart", ["x", "y", "size"]));
families.register(new PointFamily("scatter_3d", "buildScatter3dChart", ["x", "y", "z"], { themed: true }));
families.register(new DistributionFamily("histogram", "buildHistogram"));

export const THEMES = ["deluxe", "prism", "aurora", "glow"];
