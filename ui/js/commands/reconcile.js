import { call, dialog } from "../core/ipc.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";
import { actions } from "./actions.js";

const EXCEL = [{ name: "Excel workbook", extensions: ["xlsx"] }];

const stem = (name) => name.replace(/\.\w+$/, "");

class Reconciliation {
    #dialog = null;

    attach(view) {
        this.#dialog = view;
    }

    ready() {
        return store.datasets.length > 1;
    }

    open() {
        const left = store.active;
        const right = store.datasets.find((dataset) => dataset.id !== left)?.id;

        return this.#dialog?.open(left, right);
    }

    suggest(sides) {
        return call("reconcile.suggest", sides);
    }

    run(sides, plan) {
        return call("reconcile.run", { ...sides, plan });
    }

    async export(sides, plan) {
        const name = store.datasets.find((dataset) => dataset.id === sides.left)?.name ?? "sources";
        const path = await dialog().save({
            defaultPath: `${stem(name)} reconciliation.xlsx`,
            filters: EXCEL,
        });

        if (!path) return null;

        const written = await call("reconcile.export", { ...sides, plan, path });

        toasts.show(`Exported ${written.name}`);

        return written;
    }

    async save(sides, plan) {
        const made = await call("reconcile.save", { ...sides, plan });

        await actions.refresh();
        await actions.activate(made.dataset.id);

        store.set({ mode: "table" });
        toasts.show(`${made.name} · ${made.dataset.rows.toLocaleString()} rows`);

        return made;
    }
}

export const reconciliation = new Reconciliation();
