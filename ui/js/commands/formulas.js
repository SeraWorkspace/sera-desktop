import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { processes } from "./processes.js";
import { toasts } from "../views/toast.js";

class Formulas {
    dialog = null;
    catalog = null;

    attach(dialog) {
        this.dialog = dialog;
    }

    async functions() {
        this.catalog ??= await call("formulas.functions");
        return this.catalog;
    }

    fresh() {
        const taken = new Set(store.sourceColumns);
        let n = 1;
        while (taken.has(n === 1 ? "formula" : `formula ${n}`)) n += 1;
        return n === 1 ? "formula" : `formula ${n}`;
    }

    preview(expression, index) {
        return call("formulas.preview", { id: store.active, expression, index });
    }

    async add(seed = "") {
        if (store.active === null || !this.dialog) return;
        const made = await this.dialog.ask(
            { name: this.fresh(), expression: seed, index: null },
            await this.functions(),
            ({ expression }) => this.preview(expression, null),
        );
        if (!made) return;
        await processes.apply([
            ...store.processes,
            { ...processes.blank("formula"), column: made.name, value: made.expression },
        ]);
        toasts.show(`Added ${made.name}`);
    }

    async edit(index) {
        const step = store.processes[index];
        if (!step || !this.dialog) return;
        const made = await this.dialog.ask(
            { name: step.column, expression: step.value, index },
            await this.functions(),
            ({ expression }) => this.preview(expression, index),
        );
        made && (await processes.update(index, { column: made.name, value: made.expression }));
    }
}

export const formulas = new Formulas();
