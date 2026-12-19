import { Registry } from "../core/registry.js";

export class Aggregate {
    constructor(id, title, fold) {
        this.id = id;
        this.title = title;
        this.fold = fold;
    }
}

export const aggregates = new Registry();

aggregates.register(new Aggregate("sum", "Sum", (sum, count) => sum));
aggregates.register(new Aggregate("mean", "Mean", (sum, count) => (count ? sum / count : 0)));
aggregates.register(new Aggregate("count", "Count", (sum, count) => count));

export function group(labels, values, aggregate, limit) {
    const sums = new Float64Array(labels.dictionary.length);
    const counts = new Uint32Array(labels.dictionary.length);
    for (let row = 0; row < labels.rows; row++) {
        if (!labels.valid(row)) continue;
        const code = labels.codes[row];
        counts[code]++;
        if (values && values.valid(row)) sums[code] += values.values[row];
    }
    const fold = aggregates.get(aggregate).fold;
    const ranked = labels.dictionary
        .map((label, code) => [label, fold(sums[code], counts[code]), counts[code]])
        .filter(([, , n]) => n > 0);
    if (ranked.length > limit) {
        ranked.sort((a, b) => b[1] - a[1]);
        const rest = ranked.splice(limit - 1);
        const restSum = rest.reduce((acc, [, v]) => acc + v, 0);
        ranked.push([`Other (${rest.length})`, aggregate === "mean" ? restSum / rest.length : restSum, 0]);
    }
    return { labels: ranked.map(([l]) => l), values: ranked.map(([, v]) => round(v)) };
}

export function round(value) {
    return Math.round(value * 1e4) / 1e4;
}

export function stride(rows, budget) {
    return Math.max(1, Math.ceil(rows / budget));
}
