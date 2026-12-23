import { call } from "../core/ipc.js";
import { Registry } from "../core/registry.js";

export class Grain {
    constructor({ id, title }) {
        this.id = id;
        this.title = title;
    }
}

class Grains extends Registry {
    async load() {
        return this.replace((await call("charts.grains")).map((spec) => new Grain(spec)));
    }
}

export const grains = new Grains();
