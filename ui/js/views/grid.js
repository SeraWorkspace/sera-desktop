import { call } from "../core/ipc.js";
import { h } from "../core/dom.js";
import { number } from "../core/format.js";
import { store } from "../core/store.js";
import { View } from "./view.js";

const ROW = 30;
const PAGE = 256;
const OVERSCAN = 12;
const INDEX = 72;
const WIDTH = { numeric: 140, categorical: 180, empty: 120 };

export class Grid extends View {
    #pages = new Map();
    #frame = 0;
    #dataset = null;

    constructor(root) {
        super(root, ["schema", "column"]);
        this.scroller = h("div.grid-scroll", { onscroll: () => this.schedule() });
        this.sizer = h("div.grid-sizer");
        this.head = h("div.grid-head");
        this.body = h("div.grid-body");
        this.sizer.append(this.head, this.body);
        this.scroller.append(this.sizer);
        new ResizeObserver(() => this.schedule()).observe(this.scroller);
    }

    get total() {
        return store.dataset?.rows ?? 0;
    }

    template() {
        return `${INDEX}px ${store.schema.map((c) => `${WIDTH[c.kind] ?? 140}px`).join(" ")}`;
    }

    page(index) {
        if (!this.#pages.has(index)) {
            const id = store.active;
            this.#pages.set(
                index,
                call("table.rows", { id, start: index * PAGE, count: PAGE }).then((page) => {
                    this.#pages.set(index, page.rows);
                    if (id === store.active) this.schedule();
                    return page.rows;
                }),
            );
        }
        return this.#pages.get(index);
    }

    row(index) {
        const page = this.page(Math.floor(index / PAGE));
        return Array.isArray(page) ? page[index % PAGE] : null;
    }

    schedule() {
        cancelAnimationFrame(this.#frame);
        this.#frame = requestAnimationFrame(() => this.paint());
    }

    cell(value, kind) {
        if (value === null) return h("span.cell.null", {}, "∅");
        return h(`span.cell.${kind}`, {}, typeof value === "number" ? number(value) : value);
    }

    paint() {
        const { scrollTop, clientHeight } = this.scroller;
        const first = Math.max(0, Math.floor(scrollTop / ROW) - OVERSCAN);
        const last = Math.min(this.total, Math.ceil((scrollTop + clientHeight) / ROW) + OVERSCAN);
        const template = this.template();
        const rows = [];
        for (let index = first; index < last; index++) {
            const values = this.row(index);
            rows.push(
                h(
                    "div.grid-row",
                    { style: { gridTemplateColumns: template, transform: `translateY(${index * ROW}px)` } },
                    h("span.cell.index", {}, String(index + 1)),
                    store.schema.map((column, i) =>
                        values ? this.cell(values[i], column.kind) : h("span.cell.loading"),
                    ),
                ),
            );
        }
        this.body.replaceChildren(...rows);
    }

    render() {
        if (this.#dataset !== store.active) {
            this.#dataset = store.active;
            this.#pages.clear();
            this.scroller.scrollTop = 0;
        }
        this.sizer.style.height = `${(this.total + 1) * ROW}px`;
        this.sizer.style.width = `${INDEX + store.schema.reduce((w, c) => w + (WIDTH[c.kind] ?? 140), 0)}px`;
        this.head.style.gridTemplateColumns = this.template();
        this.head.replaceChildren(
            h("span.cell.index", {}, "#"),
            ...store.schema.map((column) =>
                h(
                    "button.cell.header",
                    {
                        className: `cell header ${column.kind}${store.column === column.name ? " on" : ""}`,
                        title: `${column.name} · ${column.kind}`,
                        onclick: () => store.set({ column: column.name }),
                    },
                    h("span.kind", {}, column.kind === "numeric" ? "#" : column.kind === "categorical" ? "Aa" : "∅"),
                    h("span.label", {}, column.name),
                ),
            ),
        );
        this.root.contains(this.scroller) || this.fill(this.scroller);
        this.schedule();
    }
}
