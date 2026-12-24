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

    context({ id, name, index, start }) {
        const kind = store.schema.find((c) => c.name === name)?.kind ?? "categorical";
        const step = index === null ? null : store.processes[index];
        const names = (schema) => schema.map((c) => c.name);

        return {
            column: name,
            kind,
            start: start ?? step?.operator,
            names: store.sourceColumns,
            datasets: () => store.datasets.filter((d) => d.id !== id),
            suggest: (operation) => {
                const args = { id, column: name, operation, index };
                return call("cleaning.suggest", args);
            },
            preview: (candidate) => call("cleaning.preview", { id, step: candidate, index }),
            lookup: (source, key, value) => call("cleaning.lookup", { id: source, key, value }),
            columns: (source) => call("table.schema", { id: source }).then(names),
        };
    }

    async save(step, index) {
        if (index === null) return processes.apply([...store.processes, step]);

        return processes.update(index, step);
    }

    async open(name = store.column ?? store.sourceColumns[0], index = null, start = null) {
        if (store.active === null || !this.dialog || !name) return;

        const id = store.active;
        const step = await this.dialog.ask(this.context({ id, name, index, start }));
        if (!step) return;

        await this.save(step, index);

        const title = store.cleaners.find((c) => c.id === step.operator)?.title ?? step.operator;
        toasts.show(`${title}: ${name}`);
    }
}

export const cleaning = new Cleaning();
