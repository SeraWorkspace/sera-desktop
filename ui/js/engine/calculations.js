import { call } from "../core/ipc.js";
import { Registry } from "../core/registry.js";

export class Calculation {
    constructor({ id, title, reach = "each" }) {
        this.id = id;
        this.title = title;
        this.reach = reach;
    }

    get spanned() {
        return this.reach === "window";
    }

    get dated() {
        return this.reach === "year";
    }
}

class Calculations extends Registry {
    async load() {
        return this.replace((await call("charts.calculations")).map((spec) => new Calculation(spec)));
    }
}

export const calculations = new Calculations();
