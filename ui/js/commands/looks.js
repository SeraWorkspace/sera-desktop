import { call } from "../core/ipc.js";
import { Look } from "../core/look.js";
import { store } from "../core/store.js";

class Looks {
    adopt(map = {}) {
        store.set({ looks: Object.fromEntries(Object.entries(map).map(([name, spec]) => [name, new Look(spec)])) });
    }

    of(column) {
        return store.looks[column] ?? null;
    }

    async styles() {
        store.styles.length || store.set({ styles: await call("formats.styles") });
        return store.styles;
    }

    async load(id) {
        this.adopt(await call("formats.get", { id }));
    }

    async set(column, format) {
        if (store.active === null) return;
        this.adopt(await call("formats.set", { id: store.active, column, format }));
        store.set({ revision: store.revision + 1 });
    }
}

export const looks = new Looks();
