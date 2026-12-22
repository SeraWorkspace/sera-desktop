import { Bus } from "../core/bus.js";
import { engine } from "./engine.js";
import { methods } from "./methods.js";

const SIZE = { width: 480, height: 300 };
const SLICE = 12;

const QUERY = /querySelectorAll?\(\s*(['"])((?:(?!\1)[\s\S])*)\1\s*\)/g;
const ROOTS = ["svg", "canvas"];

const pause = () => new Promise((resolve) => setTimeout(resolve, 0));

function injected(before, after) {
    let at = 0;
    while (at < before.length && at < after.length && before[at] === after[at]) at++;
    const tail = before.slice(at);
    if (!tail) return after.slice(at);
    return after.length - tail.length >= at && after.endsWith(tail)
        ? after.slice(at, after.length - tail.length)
        : null;
}

function genuine(page, before, after) {
    if (!after || after === before) return false;
    const added = injected(before, after);
    if (added === null) return true;
    return [...added.matchAll(QUERY)]
        .map((match) => match[2])
        .filter((selector) => selector && !ROOTS.includes(selector))
        .every((selector) => {
            try {
                return page.querySelector(selector) !== null;
            } catch {
                return true;
            }
        });
}

class Effects extends Bus {
    #measured = new Map();
    #running = new Map();

    key(family, variant) {
        return `${family.id}\u0000${variant.key}`;
    }

    get(family, variant) {
        return this.#measured.get(this.key(family, variant)) ?? null;
    }

    reset() {
        this.#measured.clear();
        this.#running.clear();
    }

    measure(family, variant) {
        const key = this.key(family, variant);
        if (this.#measured.has(key) || this.#running.has(key)) return;
        const job = this.#run(family, variant)
            .then((found) => {
                this.#running.get(key) === job && this.#measured.set(key, found);
                this.emit("measured", key);
            })
            .catch(() => this.#measured.set(key, new Set()))
            .finally(() => this.#running.delete(key));
        this.#running.set(key, job);
    }

    async #run(family, variant) {
        const html = await engine.render(family.id, {
            ...variant.example,
            [family.selector]: variant.key,
            ...SIZE,
        });
        const page = new DOMParser().parseFromString(html, "text/html");
        const found = new Set();
        const all = methods.all();
        for (let at = 0; at < all.length; at += SLICE) {
            all.slice(at, at + SLICE).forEach((method) => {
                try {
                    genuine(page, html, method.apply(html, method.sample)) && found.add(method.id);
                } catch {
                    return;
                }
            });
            await pause();
        }
        return found;
    }
}

export const effects = new Effects();
