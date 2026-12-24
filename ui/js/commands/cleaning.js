import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { processes } from "./processes.js";
import { toasts } from "../views/toast.js";

class Cleaning {
    dialog = null;
    catalog = null;

    attach(dialog) {
        this.dialog = dialog;
        this.cleaners()
            .then(({ cleaners }) => store.set({ cleaners }))
            .catch(() => null);
    }

    async cleaners() {
        this.catalog ??= await call("cleaning.catalog");
        return this.catalog;
    }

    async open(name = store.column ?? store.sourceColumns[0], index = null, start = null) {
        if (store.active === null || !this.dialog || !name) return;
        const id = store.active;
        const kind = store.schema.find((c) => c.name === name)?.kind ?? "categorical";
        const step = await this.dialog.ask({
            column: name,
            kind,
            start: start ?? (index === null ? null : store.processes[index]?.operator),
            names: store.sourceColumns,
            suggest: (operation) => call("cleaning.suggest", { id, column: name, operation, index }),
            preview: (step) => call("cleaning.preview", { id, step, index }),
            lookup: (source, key, value) => call("cleaning.lookup", { id: source, key, value }),
            datasets: () => store.datasets.filter((d) => d.id !== id),
            columns: (source) => call("table.schema", { id: source }).then((schema) => schema.map((c) => c.name)),
        });
        if (!step) return;
        await (index === null ? processes.apply([...store.processes, step]) : processes.update(index, step));
        const title = store.cleaners.find((c) => c.id === step.operator)?.title ?? step.operator;
        toasts.show(`${title}: ${name}`);
    }
}

export const cleaning = new Cleaning();
