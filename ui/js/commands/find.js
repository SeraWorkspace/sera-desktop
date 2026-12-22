import { call } from "../core/ipc.js";
import { store } from "../core/store.js";

const DEBOUNCE = 140;
const CLOSED = { open: false, query: "", count: 0, rows: [], at: -1 };

class Finder {
    #timer = 0;
    #ticket = 0;

    constructor() {
        store.on("revision", () => store.find.open && this.search(store.find.query));
        store.on("active", () => store.find.open && this.search(store.find.query));
    }

    patch(next) {
        store.set({ find: { ...store.find, ...next } });
    }

    open() {
        store.set({ mode: "table" });
        this.patch({ open: true });
        requestAnimationFrame(() => document.querySelector(".findbar input")?.select());
    }

    close() {
        store.set({ find: { ...CLOSED } });
    }

    type(query) {
        this.patch({ query });
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.search(query), DEBOUNCE);
    }

    async search(query) {
        const ticket = ++this.#ticket;
        if (!query.trim() || store.active === null) {
            this.patch({ count: 0, rows: [], at: -1 });
            return;
        }
        const found = await call("table.search", { id: store.active, query });
        if (ticket !== this.#ticket) return;
        this.patch({ count: found.count, rows: found.rows, at: found.rows.length ? 0 : -1 });
    }

    show(rows, at = 0) {
        store.set({ mode: "table" });
        this.patch({ query: "", count: rows.length, rows, at });
    }

    step(direction) {
        const { rows, at } = store.find;
        if (!rows.length) return;
        this.patch({ at: (at + direction + rows.length) % rows.length });
    }

    get row() {
        return store.find.rows[store.find.at] ?? null;
    }
}

export const finder = new Finder();
