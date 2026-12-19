import { Bus } from "../core/bus.js";
import { call } from "../core/ipc.js";

const DELAY = 250;

export class Preferences extends Bus {
    #values = {};
    #timers = new Map();

    async load() {
        this.#values = (await call("settings.get")) ?? {};
    }

    get(key, fallback) {
        return this.#values[key] ?? structuredClone(fallback);
    }

    set(key, value) {
        this.#values[key] = value;
        this.emit(key, value);
        clearTimeout(this.#timers.get(key));
        this.#timers.set(
            key,
            setTimeout(() => call("settings.set", { key, value }), DELAY),
        );
    }
}

export const preferences = new Preferences();
