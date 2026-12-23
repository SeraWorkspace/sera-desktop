import { store } from "../core/store.js";
import { count } from "../core/format.js";
import { notebooks } from "../commands/notebooks.js";
import { toasts } from "../views/toast.js";
import { bridge } from "./bridge.js";

const SETTLE = 300;

export const watched = (bind) =>
    store.datasets.find(
        (dataset) => dataset.path === bind.source && (dataset.section ?? null) === (bind.section ?? null),
    ) ?? null;

const own = (dataset) => Boolean(dataset?.producer) && dataset.producer.path === store.notebook?.path;

export function drift(bind) {
    const dataset = watched(bind);
    if (!dataset || bind.state === undefined || own(dataset)) return null;
    const [state, rows] = bind.raw ? [dataset.fingerprint, dataset.fileRows] : [dataset.state, dataset.rows];
    const moved = state !== bind.state || rows !== bind.rows || (!bind.raw && dataset.columns !== bind.columns);
    return moved ? { dataset, rows, columns: dataset.columns } : null;
}

export const changed = (found) => `The app changed: now ${count(found.rows)} × ${found.columns}`;

class Follower {
    #timer = null;
    #busy = false;

    constructor() {
        store.on("datasets", () => this.check());
        store.on("notebook", () => this.mark());
    }

    get following() {
        return store.notebook?.notebook.metadata?.sera?.follow === true;
    }

    toggle() {
        if (!store.notebook) return;
        const { follow } = notebooks.annotate({ follow: !this.following });
        toasts.show(
            follow
                ? "Linked cells run again when their data changes in the app"
                : "Linked cells wait for Refresh when the app changes",
        );
        follow && this.check();
    }

    mark() {
        const drifted = bridge.links
            .flatMap(([bind, index]) => {
                const found = drift(bind);
                return found ? [`${index}:${found.rows}x${found.columns}`] : [];
            })
            .join(" ");
        drifted === store.drifted || store.set({ drifted });
    }

    check() {
        this.mark();
        if (!this.following) return;
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.follow().catch((error) => toasts.error(error)), SETTLE);
    }

    async follow() {
        if (this.#busy) return this.check();
        const path = store.notebook?.path;
        const stale = bridge.links.filter(([bind]) => drift(bind));
        if (!path || !stale.length) return;
        this.#busy = true;
        try {
            for (const [, index] of stale) {
                if (store.notebook?.path !== path) return;
                await bridge.run(index, true, null, true);
            }
        } finally {
            this.#busy = false;
        }
    }
}

export const follower = new Follower();
