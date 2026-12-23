import { call } from "../core/ipc.js";
import { Registry } from "../core/registry.js";

const CUSTOM = /^p(\d+(?:\.\d+)?)$/;

export class Aggregate {
    constructor({ id, title, weighted = false, quantile = false }) {
        this.id = id;
        this.title = title;
        this.weighted = weighted;
        this.quantile = quantile;
    }
}

class Aggregates extends Registry {
    async load() {
        return this.replace((await call("charts.aggregates")).map((spec) => new Aggregate(spec)));
    }

    resolve(value = "sum") {
        const custom = !this.has(value) && CUSTOM.exec(value);
        return custom
            ? { aggregate: this.all().find((a) => a.quantile), percent: Number(custom[1]) }
            : { aggregate: this.get(value) ?? this.get("sum"), percent: null };
    }
}

export const aggregates = new Aggregates();

aggregates.register(new Aggregate({ id: "sum", title: "Sum" }));
aggregates.register(new Aggregate({ id: "mean", title: "Mean" }));
aggregates.register(new Aggregate({ id: "count", title: "Count of rows" }));
