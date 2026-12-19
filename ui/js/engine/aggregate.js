import { Registry } from "../core/registry.js";

export class Aggregate {
    constructor(id, title) {
        this.id = id;
        this.title = title;
    }
}

export const aggregates = new Registry();

aggregates.register(new Aggregate("sum", "Sum"));
aggregates.register(new Aggregate("mean", "Mean"));
aggregates.register(new Aggregate("count", "Count"));
