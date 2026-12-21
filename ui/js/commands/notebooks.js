import { call, dialog } from "../core/ipc.js";
import { store } from "../core/store.js";
import { dependents } from "../notebook/graph.js";
import { toasts } from "../views/toast.js";

export const EXTENSION = "ipynb";
const SAVE = 700;

const lines = (text) => text.split(/(?<=\n)/);
const joined = (source) => [source ?? ""].flat().join("");

const BLANKS = new Map([
    ["code", () => ({ cell_type: "code", execution_count: null, metadata: {}, outputs: [], source: [] })],
    ["markdown", () => ({ cell_type: "markdown", metadata: {}, source: [] })],
]);

class NotebookActions {
    #timer = 0;
    #queue = Promise.resolve();

    is(path) {
        return String(path).toLowerCase().endsWith(`.${EXTENSION}`);
    }

    get cells() {
        return store.notebook?.notebook.cells ?? [];
    }

    source(cell) {
        return joined(cell.source);
    }

    adopt(opened) {
        store.set({
            notebook: opened,
            cell: 0,
            picked: [],
            running: [],
            queued: [],
            mode: "notebook",
        });
    }

    async open(path) {
        await this.flush();
        this.adopt(await call("notebooks.open", { path }));
        toasts.show(`Opened ${store.notebook.name}`);
    }

    async create() {
        const path = await dialog().save({
            defaultPath: "notebook.ipynb",
            filters: [{ name: "Jupyter notebook", extensions: [EXTENSION] }],
        });
        if (!path) return;
        await this.flush();
        this.adopt(await call("notebooks.create", { path }));
    }

    publish(cells, patch = {}) {
        const notebook = store.notebook;
        store.set({ notebook: { ...notebook, notebook: { ...notebook.notebook, cells } }, ...patch });
        this.schedule();
    }

    schedule() {
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.save(), SAVE);
    }

    save() {
        clearTimeout(this.#timer);
        const notebook = store.notebook;
        if (!notebook) return Promise.resolve();
        this.#queue = this.#queue
            .then(() => call("notebooks.save", { path: notebook.path, notebook: notebook.notebook }))
            .catch((error) => toasts.error(error));
        return this.#queue;
    }

    flush() {
        return this.#timer ? this.save() : this.#queue;
    }

    edit(index, text) {
        const cell = this.cells[index];
        if (!cell) return;
        cell.source = lines(text);
        this.schedule();
    }

    select(index, extend = false) {
        const cell = Math.max(0, Math.min(index, this.cells.length - 1));
        const picked = extend ? [...new Set([...store.picked, store.cell, cell])] : [];
        store.set({ cell, picked });
    }

    get chosen() {
        return [...new Set([store.cell, ...store.picked])].sort((a, b) => a - b);
    }

    add(kind, at = store.cell + 1) {
        const cells = [...this.cells];
        cells.splice(at, 0, BLANKS.get(kind)());
        this.publish(cells, { cell: at, picked: [], focus: at, editing: kind === "markdown" ? at : store.editing });
    }

    duplicate(index = store.cell) {
        const cells = [...this.cells];
        cells.splice(index + 1, 0, structuredClone(cells[index]));
        this.publish(cells, { cell: index + 1, picked: [] });
    }

    remove(index = store.cell) {
        const cells = this.cells.filter((_, i) => i !== index);
        this.publish(cells.length ? cells : [BLANKS.get("code")()], {
            cell: Math.min(index, Math.max(cells.length - 1, 0)),
            picked: [],
        });
    }

    move(index = store.cell, by = 1) {
        const target = index + by;
        if (target < 0 || target >= this.cells.length) return;
        const cells = [...this.cells];
        [cells[index], cells[target]] = [cells[target], cells[index]];
        this.publish(cells, { cell: target, picked: [] });
    }

    convert(index, kind) {
        const cells = [...this.cells];
        cells[index] = { ...BLANKS.get(kind)(), source: cells[index].source };
        this.publish(cells);
    }

    get rerun() {
        return store.notebook?.notebook.metadata?.sera?.rerun !== false;
    }

    toggleRerun() {
        const notebook = store.notebook;
        if (!notebook) return;
        const metadata = notebook.notebook.metadata ?? {};
        const sera = { ...metadata.sera, rerun: !this.rerun };
        store.set({ notebook: { ...notebook, notebook: { ...notebook.notebook, metadata: { ...metadata, sera } } } });
        this.schedule();
        toasts.show(sera.rerun ? "Dependent cells re-run automatically" : "Dependent cells no longer re-run");
    }

    async interrupt() {
        const notebook = store.notebook;
        if (!notebook) return;
        const { interrupted } = await call("notebooks.interrupt", { path: notebook.path });
        store.set({ queued: [] });
        toasts.show(interrupted ? "Interrupting the running cell" : "No cell is running");
    }

    async run(index = store.cell, follow = true) {
        const cell = this.cells[index];
        if (!cell) return true;
        if (cell.cell_type !== "code") {
            store.set({ editing: null });
            return true;
        }
        const notebook = store.notebook;
        store.set({ running: [...store.running, index] });
        try {
            const { reply, kernel } = await call("notebooks.run", {
                path: notebook.path,
                code: this.source(cell),
            });
            const cells = [...store.notebook.notebook.cells];
            const { elapsed, memory, reads, writes, ok } = reply;
            cells[index] = { ...cells[index], outputs: reply.outputs, execution_count: reply.count };
            cells[index].metadata = { ...cells[index].metadata, sera: { elapsed, memory, reads, writes, ok } };
            store.set({ notebook: { ...store.notebook, kernel } });
            this.publish(cells);
            const next = follow && ok && this.rerun ? dependents(cells, index, writes) : [];
            return next.length ? this.runAll(next) : ok;
        } catch (error) {
            toasts.error(error);
            store.set({ notebook: { ...store.notebook, kernel: { ...store.notebook.kernel, running: false } } });
            return false;
        } finally {
            store.set({ running: store.running.filter((i) => i !== index) });
        }
    }

    async runAll(indices = this.cells.map((_, i) => i)) {
        try {
            for (const [step, index] of indices.entries()) {
                store.set({ cell: index, queued: indices.slice(step + 1) });
                if (!(await this.run(index, false))) return false;
                if (!store.queued.length && step < indices.length - 1) return false;
            }
            return true;
        } finally {
            store.set({ queued: [] });
        }
    }

    runSelected() {
        return this.runAll(this.chosen);
    }

    async advance() {
        const ok = await this.run();
        store.cell === this.cells.length - 1
            ? this.add("code")
            : store.set({ cell: store.cell + 1, focus: store.cell + 1 });
        return ok;
    }

    async restart() {
        const notebook = store.notebook;
        await call("notebooks.restart", { path: notebook.path });
        const cells = this.cells.map((cell) => (cell.cell_type === "code" ? { ...cell, execution_count: null } : cell));
        store.set({ notebook: { ...store.notebook, kernel: { ...notebook.kernel, running: false } } });
        this.publish(cells);
        toasts.show("Kernel restarted, variables are cleared");
    }
}

export const notebooks = new NotebookActions();
