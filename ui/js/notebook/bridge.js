import { call } from "../core/ipc.js";
import { count } from "../core/format.js";
import { store } from "../core/store.js";
import { actions } from "../commands/actions.js";
import { notebooks } from "../commands/notebooks.js";
import { toasts } from "../views/toast.js";
import { dependents } from "./graph.js";
import { TABLE } from "./table.js";

const lines = (text) => text.split(/(?<=\n)/);
const blank = (cell) => cell?.cell_type === "code" && !notebooks.source(cell).trim();
const LIBRARIES = new Map([
    ["pandas", "pandas"],
    ["polars", "Polars"],
]);

export const bound = (cell) => cell?.metadata?.sera?.bind ?? null;

export const variableFor = (dataset) => {
    const stem = (dataset?.name ?? "")
        .split(" › ")
        .pop()
        .replace(/\.[^.]+$/, "")
        .toLowerCase()
        .replace(/[^a-z0-9_]+/g, "_")
        .replace(/^_+|_+$/g, "");
    return /^[a-z_]/.test(stem) && stem.length <= 24 ? stem : "df";
};

export const libraryTitle = (id) => LIBRARIES.get(id) ?? "pandas";

export function describe(bind) {
    const shape = bind.rows === undefined ? "" : `${count(bind.rows)} × ${bind.columns}`;
    const shown = bind.raw
        ? "raw file"
        : bind.steps
          ? `${bind.steps} app step${bind.steps === 1 ? "" : "s"}`
          : "as shown";
    return [bind.dataset, shape, shown, libraryTitle(bind.library)].filter(Boolean).join(" · ");
}

class Bridge {
    #publishing = Promise.resolve();

    constructor() {
        notebooks.loader = this;
    }

    owns(cell) {
        return Boolean(bound(cell));
    }

    get links() {
        return notebooks.cells.flatMap((cell, index) => (bound(cell) ? [[bound(cell), index]] : []));
    }

    async locate(bind) {
        const { id } = await call("notebooks.locate", { source: bind.source, section: bind.section ?? null });
        if (id !== null) return id;
        const opened = await call("datasets.open", { path: bind.source, section: bind.section ?? undefined });
        if (opened.sections) throw new Error(`Open ${bind.dataset} in the app first, it has several sheets or tables`);
        await actions.refresh();
        return opened.id;
    }

    warm(library) {
        const notebook = store.notebook;
        notebook &&
            call("notebooks.warm", { path: notebook.path, library })
                .then(({ kernel }) => store.notebook?.path === notebook.path && notebooks.kernel(kernel))
                .catch(() => null);
    }

    slot(cells) {
        const last = cells.reduce((found, cell, index) => (bound(cell) ? index : found), -1);
        return last < 0 && blank(cells[0]) ? 0 : last + 1;
    }

    async send({ id, name, library, raw }) {
        store.notebook || (await notebooks.create());
        if (!store.notebook) return null;
        const dataset = store.datasets.find((d) => d.id === id);
        if (!dataset) throw new Error("Open the dataset first");
        const { code, steps } = await call("notebooks.rebuild", { id, name, library, raw });
        const bind = {
            variable: name,
            source: dataset.path,
            section: dataset.section ?? null,
            dataset: dataset.name,
            library,
            raw,
            steps: raw ? 0 : steps,
        };
        const cells = [...notebooks.cells];
        const existing = cells.findIndex((cell) => bound(cell)?.variable === name);
        const fresh = {
            cell_type: "code",
            execution_count: null,
            metadata: { sera: { bind } },
            outputs: [],
            source: lines(code),
        };
        const at = existing >= 0 ? existing : this.slot(cells);
        existing >= 0 || blank(cells[at]) ? (cells[at] = fresh) : cells.splice(at, 0, fresh);
        notebooks.publish(cells, { cell: at, picked: [], mode: "notebook" });
        return this.run(at, true, id);
    }

    output(sent) {
        const text = `${sent.name} ← ${sent.dataset.name} · ${count(sent.rows)} rows × ${sent.columns} columns`;
        const data = { "text/plain": text, ...(sent.table ? { [TABLE]: sent.table } : {}) };
        return { output_type: "display_data", data, metadata: {} };
    }

    patch(index, sera, change = {}) {
        const cells = [...notebooks.cells];
        const cell = cells[index];
        cells[index] = { ...cell, ...change, metadata: { ...cell.metadata, sera } };
        notebooks.publish(cells);
        return cells;
    }

    async run(index, follow = true, id = null, chain = notebooks.rerun) {
        const cell = notebooks.cells[index];
        const bind = bound(cell);
        const path = store.notebook.path;
        store.set({ running: [...store.running, index] });
        try {
            const dataset = id ?? (await this.locate(bind));
            const sent = await call("notebooks.send", {
                path,
                id: dataset,
                name: bind.variable,
                library: bind.library ?? "",
                raw: Boolean(bind.raw),
            });
            if (store.notebook?.path !== path) return false;
            notebooks.kernel(sent.kernel);
            const steps = bind.raw ? 0 : sent.dataset.processes + sent.dataset.scripts;
            const sera = {
                bind: {
                    ...bind,
                    library: sent.library,
                    state: sent.state,
                    rows: sent.rows,
                    columns: sent.columns,
                    dataset: sent.dataset.name,
                    steps,
                },
                ok: true,
                elapsed: sent.elapsed,
                reads: [],
                writes: [bind.variable],
            };
            const cells = this.patch(index, sera, { outputs: [this.output(sent)], execution_count: null });
            notebooks.inspect().catch((error) => toasts.error(error));
            const next = follow && chain ? dependents(cells, index, [bind.variable]) : [];
            return next.length ? notebooks.runAll(next) : true;
        } catch (error) {
            toasts.error(error);
            const current = notebooks.cells[index];
            current && this.patch(index, { ...current.metadata.sera, ok: false });
            return false;
        } finally {
            store.set({ running: store.running.filter((i) => i !== index) });
        }
    }

    unlink(index) {
        const cell = notebooks.cells[index];
        const sera = { ...cell.metadata.sera };
        delete sera.bind;
        this.patch(index, sera);
        toasts.show("The cell is plain code again: it reads the file itself");
    }

    ran(writes) {
        const notebook = store.notebook;
        if (!notebook || !writes?.length) return;
        this.#publishing = this.#publishing.then(() => this.publish(notebook.path, writes)).catch(() => null);
    }

    async publish(path, names) {
        const { datasets, retired } = await call("notebooks.publish", { path, names });
        if (!datasets.length && !retired.length) return;
        const active = store.active;
        await actions.refresh();
        retired.includes(active) && (await actions.activate(store.datasets.at(-1)?.id ?? null));
        datasets.some((d) => d.id === active) && (await actions.reload());
    }

    async reveal(name) {
        const { datasets } = await call("notebooks.publish", { path: store.notebook.path, names: [name] });
        await actions.refresh();
        const made = datasets.find((d) => d.name === name);
        if (!made) throw new Error(`${name} is not a data frame`);
        await actions.activate(made.id);
        store.set({ mode: "table" });
    }

    async reset(path) {
        const { retired } = await call("notebooks.retire", { path });
        retired.length && (await actions.refresh());
        retired.includes(store.active) && (await actions.activate(store.datasets.at(-1)?.id ?? null));
    }
}

export const bridge = new Bridge();

export const reveal = (name) => bridge.reveal(name);
