import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";

class Paints {
    dialog = null;
    catalog = null;

    attach(dialog) {
        this.dialog = dialog;
    }

    adopt(map = {}) {
        store.set({ paints: map });
    }

    of(column) {
        return store.paints[column] ?? [];
    }

    async kinds() {
        this.catalog ??= await call("paints.kinds");
        return this.catalog;
    }

    async load(id) {
        this.adopt(await call("paints.get", { id }));
    }

    async set(column, rules) {
        if (store.active === null) return;
        this.adopt(await call("paints.set", { id: store.active, column, rules }));
        store.set({ revision: store.revision + 1 });
    }

    async edit(column) {
        const rules = await this.dialog?.ask(column.name, this.of(column.name), await this.kinds(), (rules) =>
            this.set(column.name, rules),
        );
        rules && toasts.show(`${column.name}: ${rules.length} rule${rules.length === 1 ? "" : "s"}`);
    }
}

export const paints = new Paints();
