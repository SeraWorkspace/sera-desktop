import { store } from "../core/store.js";
import { preferences } from "../layout/preferences.js";

const KEY = "recent";
const LIMIT = 8;

export class RecentFile {
    constructor({ path, rows = 0, columns = 0, at = Date.now() }) {
        this.path = path;
        this.name = path.split(/[\\/]/).pop();
        this.rows = rows;
        this.columns = columns;
        this.at = at;
    }

    get folder() {
        return this.path.slice(0, -this.name.length - 1);
    }

    toJSON() {
        return { path: this.path, rows: this.rows, columns: this.columns, at: this.at };
    }
}

class Recent {
    #open = new Set();

    start() {
        this.#open = new Set(store.datasets.map((d) => d.path));
        store.on("datasets", () => this.note(store.datasets));
    }

    list() {
        return preferences.get(KEY, []).map((entry) => new RecentFile(entry));
    }

    note(datasets) {
        const fresh = datasets.filter((d) => d.path && !this.#open.has(d.path)).reverse();
        this.#open = new Set(datasets.map((d) => d.path));
        if (!fresh.length) return;
        const added = [...new Map(fresh.map((d) => [d.path, new RecentFile(d)])).values()];
        const kept = this.list().filter((entry) => !added.some((a) => a.path === entry.path));
        this.save([...added, ...kept]);
    }

    forget(path) {
        this.save(this.list().filter((entry) => entry.path !== path));
    }

    save(entries) {
        preferences.set(KEY, entries.slice(0, LIMIT));
        store.emit("recent");
    }
}

export const recent = new Recent();
