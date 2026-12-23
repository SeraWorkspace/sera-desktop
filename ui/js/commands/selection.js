import { call } from "../core/ipc.js";
import { count } from "../core/format.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";

export class Range {
    constructor(anchor, focus = anchor) {
        this.anchor = anchor;
        this.focus = focus;
    }

    get rows() {
        return [Math.min(this.anchor[0], this.focus[0]), Math.max(this.anchor[0], this.focus[0]) + 1];
    }

    get columns() {
        return [Math.min(this.anchor[1], this.focus[1]), Math.max(this.anchor[1], this.focus[1]) + 1];
    }

    get size() {
        return (this.rows[1] - this.rows[0]) * (this.columns[1] - this.columns[0]);
    }

    has(row, column) {
        const [top, bottom] = this.rows;
        const [left, right] = this.columns;
        return row >= top && row < bottom && column >= left && column < right;
    }

    to(focus) {
        return new Range(this.anchor, focus);
    }
}

class Selection {
    #asked = 0;

    get range() {
        return store.selection ?? null;
    }

    pick(range) {
        store.set({ selection: range });
        this.tally(range);
    }

    async tally(range) {
        const asked = ++this.#asked;
        if (!range || range.size < 2 || store.active === null) return store.set({ tally: null });
        await new Promise((done) => setTimeout(done, 60));
        if (asked !== this.#asked) return;
        const tally = await call("table.summary", { id: store.active, rows: range.rows, columns: range.columns }).catch(
            () => null,
        );
        asked === this.#asked && store.set({ tally });
    }

    all() {
        const rows = store.dataset?.rows ?? 0;
        rows && store.schema.length && this.pick(new Range([0, 0], [rows - 1, store.schema.length - 1]));
    }

    clear() {
        this.range && this.pick(null);
    }

    async copy() {
        const range = this.range;
        if (!range || store.active === null) return;
        const copied = await call("table.copy", { id: store.active, rows: range.rows, columns: range.columns });
        const item = {
            "text/plain": new Blob([copied.tsv], { type: "text/plain" }),
            "text/html": new Blob([copied.html], { type: "text/html" }),
        };
        await (globalThis.ClipboardItem
            ? navigator.clipboard.write([new ClipboardItem(item)])
            : navigator.clipboard.writeText(copied.tsv));
        const columns = range.columns[1] - range.columns[0];
        toasts.show(`Copied ${count(copied.rows)} rows × ${columns} columns with their headers`);
    }
}

export const selection = new Selection();
