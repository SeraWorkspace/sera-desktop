import { Registry } from "../core/registry.js";

export class Reducer {
    constructor(id, title) {
        this.id = id;
        this.title = title;
    }
}

export const reducers = new Registry();

reducers.register(new Reducer("lttb", "Largest triangle"));
reducers.register(new Reducer("minmax", "Min and max per bucket"));
