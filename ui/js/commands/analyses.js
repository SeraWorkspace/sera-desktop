import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";
import { actions } from "./actions.js";

const WATCH = 2000;

const KINDS = { any: null, number: "numeric", date: "date" };

const failed = (error) => toasts.show(String(error?.message ?? error), "error");

const fits = (role, column) => !KINDS[role.fit] || KINDS[role.fit] === column.kind;

class Link {
    constructor({ source, state, request, output }) {
        this.source = source;
        this.state = state;
        this.request = request;
        this.output = output;
    }

    stale(datasets) {
        const source = datasets.find((d) => d.id === this.source);
        const output = datasets.find((d) => d.id === this.output);

        return Boolean(source && output && source.state !== this.state);
    }
}

class Analyses {
    dialog = null;
    templates = [];
    links = [];
    #lost = new Set();
    #following = false;
    #watching = false;

    attach(dialog) {
        this.dialog = dialog;

        store.on("datasets", () => this.follow());
        setInterval(() => this.watch(), WATCH);
    }

    sources() {
        const linked = new Set(this.links.map((link) => link.source));

        return store.datasets.filter((d) => linked.has(d.id) && d.scripts === 0);
    }

    lose(dataset, error) {
        if (this.#lost.has(dataset.id)) return;

        this.#lost.add(dataset.id);

        const cause = String(error?.message ?? error);

        toasts.show(`${dataset.name} cannot be read again, its analyses keep their last result: ${cause}`, "error");
    }

    async reread(dataset) {
        try {
            const state = await call("datasets.reload", { id: dataset.id });

            this.#lost.delete(dataset.id);

            return state;
        } catch (error) {
            this.lose(dataset, error);

            return { changed: false };
        }
    }

    async watch() {
        if (this.#watching || !this.links.length) return;

        this.#watching = true;

        try {
            for (const dataset of this.sources()) {
                const state = await this.reread(dataset);

                if (!state.changed) continue;

                const swap = (d) => (d.id === dataset.id ? state.dataset : d);

                store.set({ datasets: store.datasets.map(swap) });
            }
        } finally {
            this.#watching = false;
        }
    }

    async load() {
        this.templates = await call("analyses.templates");

        return this.templates;
    }

    columns(role) {
        return store.schema.filter((column) => fits(role, column)).map((column) => column.name);
    }

    guess(template) {
        const taken = new Set();

        const pick = (role) => {
            const name = this.columns(role).find((column) => !taken.has(column));

            if (!role.optional && name) taken.add(name);

            return [role.id, role.optional ? "" : (name ?? "")];
        };

        return Object.fromEntries(template.roles.map(pick));
    }

    context(id) {
        return {
            id,
            templates: this.templates,
            columns: (role) => this.columns(role),
            guess: (template) => this.guess(template),
            preview: (request) => call("analyses.run", { id, ...request }),
        };
    }

    async open(start = null) {
        if (store.active === null || !this.dialog) return;

        const id = store.active;

        await this.load();

        const request = await this.dialog.ask(this.context(id), start);

        if (!request) return;

        await this.save(id, request);
    }

    async save(id, request) {
        const made = await call("analyses.save", { id, ...request });
        const source = store.datasets.find((d) => d.id === id);
        const title = this.templates.find((t) => t.id === request.template)?.title ?? request.template;

        this.links = this.links.filter((link) => link.output !== made.dataset.id);

        this.links.push(
            new Link({
                source: id,
                state: source?.state,
                request,
                output: made.dataset.id,
            }),
        );

        await actions.refresh();
        await actions.activate(made.dataset.id);

        store.set({ mode: "table" });
        toasts.show(`${title} · ${made.dataset.rows.toLocaleString()} rows`);

        return made;
    }

    async follow() {
        if (this.#following) return;

        const stale = this.links.filter((link) => link.stale(store.datasets));

        if (!stale.length) return;

        this.#following = true;

        try {
            for (const link of stale) {
                link.state = store.datasets.find((d) => d.id === link.source)?.state;

                await call("analyses.save", { id: link.source, ...link.request }).catch(failed);
            }

            await actions.refresh();
            stale.some((link) => link.output === store.active) && (await actions.reload());
        } finally {
            this.#following = false;
        }
    }
}

export const analyses = new Analyses();
