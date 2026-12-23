import { call, dialog } from "../core/ipc.js";
import { store } from "../core/store.js";
import { dependents } from "../notebook/graph.js";
import { toasts } from "../views/toast.js";

export const EXTENSION = "ipynb";
const SAVE = 700;

const lines = (text) => text.split(/(?<=\n)/);
const joined = (source) => [source ?? ""].flat().join("");

const PACKAGES = new Map([
    ["sklearn", "scikit-learn"],
    ["cv2", "opencv-python"],
    ["PIL", "pillow"],
    ["yaml", "pyyaml"],
    ["bs4", "beautifulsoup4"],
    ["dateutil", "python-dateutil"],
    ["skimage", "scikit-image"],
]);

const MISSING = /No module named '([^'.]+)/;
const MANAGED = /externally-managed-environment/;

const BLANKS = new Map([
    ["code", () => ({ cell_type: "code", execution_count: null, metadata: {}, outputs: [], source: [] })],
    ["markdown", () => ({ cell_type: "markdown", metadata: {}, source: [] })],
]);

class NotebookActions {
    pins = null;
    #timer = 0;
    #queue = Promise.resolve();
    #dirty = new Set();
    #seen = 0;
    loader = null;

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
        this.#dirty.clear();
        this.#seen = 0;
        store.set({
            presence: [],
            notebook: opened,
            cell: 0,
            picked: [],
            running: [],
            queued: [],
            variables: [],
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

    get readonly() {
        return store.live.mode === "guest" && store.live.role !== "editor";
    }

    save() {
        clearTimeout(this.#timer);
        const notebook = store.notebook;
        if (!notebook || this.readonly) return Promise.resolve();
        this.#dirty.clear();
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
        this.#dirty.add(index);
        this.schedule();
    }

    place(text, index) {
        const cells = [...this.cells];
        const at = cells[index] ? index : cells.length;
        cells[at] = { ...(cells[at] ?? BLANKS.get("code")()), source: lines(text) };
        this.publish(cells, { cell: at, picked: [], focus: at });
        return at;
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

    async insert(text, kind = "code") {
        store.notebook || (await this.create());
        if (!store.notebook) return;
        const cells = [...this.cells];
        const at = Math.min(store.cell + 1, cells.length);
        cells.splice(at, 0, { ...BLANKS.get(kind)(), source: lines(text) });
        this.publish(cells, { cell: at, picked: [], focus: at, mode: "notebook" });
        toasts.show(`Added the code to ${store.notebook.name}`);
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

    annotate(patch) {
        const notebook = store.notebook;
        const metadata = notebook.notebook.metadata ?? {};
        const sera = { ...metadata.sera, ...patch };
        store.set({ notebook: { ...notebook, notebook: { ...notebook.notebook, metadata: { ...metadata, sera } } } });
        this.schedule();
        return sera;
    }

    toggleRerun() {
        if (!store.notebook) return;
        const { rerun } = this.annotate({ rerun: !this.rerun });
        toasts.show(rerun ? "Dependent cells re-run automatically" : "Dependent cells no longer re-run");
    }

    get report() {
        return { title: "", code: false, ...store.notebook?.notebook.metadata?.sera?.report };
    }

    configure(patch) {
        return this.annotate({ report: { ...this.report, ...patch } }).report;
    }

    include(index, part) {
        const cells = [...this.cells];
        const cell = cells[index];
        const sera = { ...cell.metadata?.sera, report: part };
        part === null && delete sera.report;
        const metadata = { ...cell.metadata, sera };
        Object.keys(sera).length || delete metadata.sera;
        cells[index] = { ...cell, metadata };
        this.publish(cells);
    }

    async interrupt() {
        const notebook = store.notebook;
        if (!notebook) return;
        const { interrupted } = await call("notebooks.interrupt", { path: notebook.path });
        store.set({ queued: [] });
        toasts.show(interrupted ? "Interrupting the running cell" : "No cell is running");
    }

    missing(output) {
        const module = output.ename === "ModuleNotFoundError" && MISSING.exec(output.evalue ?? "")?.[1];
        return module ? (PACKAGES.get(module) ?? module) : null;
    }

    kernel(kernel) {
        store.set({ notebook: { ...store.notebook, kernel } });
    }

    async choose(interpreter) {
        const { kernel } = await call("notebooks.choose", { path: store.notebook.path, interpreter });
        this.kernel(kernel);
        store.set({ variables: [] });
        toasts.show(`Cells now run with ${kernel.interpreter}`);
        return kernel;
    }

    async install(packages) {
        const names = packages.filter(Boolean);
        toasts.show(`Installing ${names.join(", ")}…`);
        const { installed } = await call("notebooks.install", { path: store.notebook.path, packages: names });
        const failure = MANAGED.test(installed.output)
            ? "This Python is managed by the system and refuses pip installs. Choose a virtual environment in Notebook › Choose Python…, then install there."
            : installed.output.trim().split("\n").slice(-3).join("\n");
        installed.ok ? toasts.show(`Installed ${names.join(", ")}, run the cell again`) : toasts.error(failure);
        return installed;
    }

    async inspect() {
        if (!store.inspecting || !store.notebook) return;
        const { variables } = await call("notebooks.variables", { path: store.notebook.path });
        store.set({ variables });
    }

    toggleVariables() {
        store.set({ inspecting: !store.inspecting });
        return this.inspect();
    }

    async run(index = store.cell, follow = true) {
        const cell = this.cells[index];
        if (!cell) return true;
        if (cell.cell_type !== "code") {
            store.set({ editing: null });
            return true;
        }
        if (this.loader?.owns(cell)) return this.loader.run(index, follow);
        const notebook = store.notebook;
        store.set({ running: [...store.running, index] });
        try {
            const { reply, kernel } = await call("notebooks.run", {
                path: notebook.path,
                code: this.source(cell),
                cell: index,
            });
            const cells = [...store.notebook.notebook.cells];
            const { elapsed, memory, reads, writes, ok } = reply;
            cells[index] = { ...cells[index], outputs: reply.outputs, execution_count: reply.count };
            const sera = { ...cells[index].metadata?.sera, elapsed, memory, reads, writes, ok };
            cells[index].metadata = { ...cells[index].metadata, sera };
            this.kernel(kernel);
            this.publish(cells);
            this.pins?.ran(index);
            await this.remember(index);
            this.inspect().catch((error) => toasts.error(error));
            ok && this.loader?.ran(writes);
            const next = follow && ok && this.rerun ? dependents(cells, index, writes) : [];
            return next.length ? this.runAll(next) : ok;
        } catch (error) {
            toasts.error(error);
            this.kernel({ ...store.notebook.kernel, running: false });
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

    remember(index) {
        const { path, notebook } = store.notebook;
        return call("notebooks.snapshot", { path, cells: notebook.cells, cell: index }).catch(() => null);
    }

    memory() {
        return call("notebooks.memory", { path: store.notebook.path });
    }

    async snapshots() {
        const { snapshots } = await call("notebooks.history", { path: store.notebook.path });
        return snapshots;
    }

    compare(before, after) {
        return call("notebooks.compare", { path: store.notebook.path, before, after });
    }

    async travel(id) {
        await this.flush();
        const back = await call("notebooks.restore", { path: store.notebook.path, id });
        this.kernel(back.kernel);
        this.publish(back.cells, { cell: back.entry.cell, picked: [], queued: [], variables: [] });
        await this.inspect();
        const failed = back.failed.length ? `, ${back.failed.join(", ")} could not be restored` : "";
        toasts.show(`Back to cell [${back.entry.count ?? " "}] with ${back.restored.length} variables${failed}`);
        return back;
    }

    async forget() {
        await call("notebooks.forget", { path: store.notebook.path });
        toasts.show("Run history cleared");
    }

    get shared() {
        return store.sharing.shared.some((entry) => entry.path === store.notebook?.path);
    }

    async groups() {
        store.set({ sharing: await call("notebooks.groups") });
    }

    async share(path = store.notebook?.path, on = !this.shared) {
        if (!path) return toasts.show("Open a notebook first");
        const { groups, detail } = await call("notebooks.share", { path, shared: on });
        store.set({ sharing: groups });
        toasts.show(
            on ? `${detail.split(" · ")[0]} is shared in live sessions` : `${detail.split(" · ")[0]} is private`,
        );
    }

    async remote(entry, me) {
        const presence = (entry?.presence ?? []).filter((person) => person.id !== me);
        JSON.stringify(presence) === JSON.stringify(store.presence) || store.set({ presence });
        if (!entry || entry.seq <= this.#seen) return;
        this.#seen = entry.seq;
        entry.by === me || (await this.pull());
    }

    async pull() {
        const notebook = store.notebook;
        const fresh = await call("notebooks.read", { path: notebook.path });
        if (store.notebook?.path !== notebook.path) return;
        const local = this.cells;
        const cells = fresh.notebook.cells.map((cell, index) =>
            this.#dirty.has(index) && local[index] ? { ...cell, source: local[index].source } : cell,
        );
        store.set({
            notebook: { ...store.notebook, notebook: { ...fresh.notebook, cells } },
            cell: Math.max(0, Math.min(store.cell, cells.length - 1)),
        });
        this.#dirty.size && this.schedule();
    }

    async restart() {
        const notebook = store.notebook;
        await call("notebooks.restart", { path: notebook.path });
        await this.loader?.reset(notebook.path);
        const cells = this.cells.map((cell) => (cell.cell_type === "code" ? { ...cell, execution_count: null } : cell));
        this.kernel({ ...notebook.kernel, running: false });
        store.set({ variables: [] });
        this.publish(cells);
        toasts.show("Kernel restarted, variables are cleared");
    }
}

export const notebooks = new NotebookActions();
