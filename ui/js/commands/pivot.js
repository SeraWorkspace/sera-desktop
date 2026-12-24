import { call, dialog } from "../core/ipc.js";
import { store } from "../core/store.js";
import { actions } from "./actions.js";
import { toasts } from "../views/toast.js";

const SAVE = 400;

const blank = () => ({ rows: [], columns: [], values: [], filters: [], totals: true });

function suggested(schema) {
    const text = schema.find((c) => c.kind === "categorical");
    const number = schema.find((c) => c.kind === "numeric");
    const spec = blank();

    if (text) spec.rows.push({ column: text.name, grain: "" });
    if (number) spec.values.push({ column: number.name, aggregate: "sum", show: "" });

    return spec;
}

class Pivots {
    catalog = null;
    #saving = 0;
    #asked = 0;

    start() {
        store.on("active", () => this.load());
        store.on("revision", () => store.mode === "pivot" && this.run());
        store.on("mode", () => store.mode === "pivot" && this.run());
    }

    async catalogue() {
        this.catalog ??= await call("pivot.catalog");

        return this.catalog;
    }

    async load() {
        const id = store.active;
        if (id === null) return store.set({ pivot: { spec: blank(), result: null } });

        const [{ spec }, schema] = await Promise.all([
            call("pivot.get", { id }).catch(() => ({ spec: null })),
            call("table.schema", { id }).catch(() => []),
        ]);

        if (id !== store.active) return;

        store.set({ pivot: { spec: spec ?? suggested(schema), result: null } });
        store.mode === "pivot" && this.run();
    }

    change(spec) {
        store.set({ pivot: { ...store.pivot, spec } });

        clearTimeout(this.#saving);
        this.#saving = setTimeout(() => this.save(spec), SAVE);

        return this.run();
    }

    save(spec) {
        const id = store.active;

        return id === null ? null : call("pivot.set", { id, spec }).catch(() => null);
    }

    async run() {
        const id = store.active;
        const spec = store.pivot.spec;
        if (id === null || !spec.values.length) return store.set({ pivot: { spec, result: null } });

        const asked = ++this.#asked;
        const result = await call("pivot.compute", { id, spec }).catch((error) => ({
            fault: String(error?.message ?? error),
        }));

        if (asked !== this.#asked || id !== store.active) return;

        store.set({ pivot: { spec, result } });
    }

    async drill(row, column) {
        const labels = [...row.labels, ...column.labels];
        const args = {
            id: store.active,
            spec: store.pivot.spec,
            row: row.codes,
            column: column.codes,
            labels,
        };
        const { dataset, rows } = await call("pivot.drill", args);

        await actions.refresh();
        await actions.activate(dataset.id);
        store.set({ mode: "table" });
        toasts.show(`${rows.toLocaleString()} rows in ${dataset.name}`);
    }

    chart() {
        const { spec } = store.pivot;
        const [row] = spec.rows;
        const [column] = spec.columns;
        const [value] = spec.values;
        if (!row || !value) return;

        const dated = store.schema.find((c) => c.name === row.column)?.kind === "date";

        store.setChart({
            family: dated ? "line" : "bar",
            bindings: dated
                ? { x: row.column, y: value.column, group: column?.column ?? "" }
                : { labels: row.column, values: value.column, group: column?.column ?? "" },
            aggregate: value.aggregate,
            grain: row.grain || "",
            variant: "",
            params: {},
            example: false,
        });

        store.set({ mode: "chart" });
    }

    async code() {
        const { code } = await call("pivot.code", { spec: store.pivot.spec });

        await navigator.clipboard.writeText(code);
        toasts.show("pandas code copied");
    }

    async export() {
        const name = store.dataset?.name?.replace(/\.[^.]+$/, "") ?? "pivot";
        const path = await dialog().save({
            defaultPath: `${name} pivot.xlsx`,
            filters: [{ name: "Excel workbook", extensions: ["xlsx"] }],
        });

        if (!path) return;

        await call("pivot.export", { id: store.active, spec: store.pivot.spec, path });
        toasts.show(`Saved ${path.split(/[\\/]/).pop()}`);
    }

    async values(column) {
        const { values } = await call("pivot.values", { id: store.active, column });

        return values;
    }
}

export const pivots = new Pivots();
