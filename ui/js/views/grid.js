import { call } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { decimals, fixed, KINDS } from "../core/format.js";
import { store } from "../core/store.js";
import { columns } from "../commands/columns.js";
import { finder } from "../commands/find.js";
import { processes } from "../commands/processes.js";
import { FindBar } from "./find.js";
import { View } from "./view.js";

const ROW = 30;
const PAGE = 256;
const OVERSCAN = 12;
const INDEX = 72;

export class Grid extends View {
    #pages = new Map();
    #places = [];
    #frame = 0;
    #dataset = null;

    constructor(root) {
        super(root, ["schema", "column", "revision"]);
        this.findbar = new FindBar(h("div.findbar", { role: "search" })).mount();
        store.on("find", () => this.found());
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
        return `${INDEX}px ${store.schema.map((c) => `${KINDS[c.kind]?.width ?? 140}px`).join(" ")}`;
    }

    page(index) {
        if (!this.#pages.has(index)) {
            const id = store.active;
            this.#pages.set(
                index,
                call("table.rows", { id, start: index * PAGE, count: PAGE }).then((page) => {
                    this.#pages.set(index, page);
                    this.measure(page);
                    if (id === store.active) this.schedule();
                    return page;
                }),
            );
        }
        return this.#pages.get(index);
    }

    measure(page) {
        page.rows.forEach((values) =>
            values.forEach((value, i) => {
                typeof value === "number" && (this.#places[i] = Math.max(this.#places[i] ?? 0, decimals(value)));
            }),
        );
    }

    row(index) {
        const page = this.page(Math.floor(index / PAGE));
        return page instanceof Promise ? null : { values: page.rows[index % PAGE], origin: page.origin[index % PAGE] };
    }

    schedule() {
        cancelAnimationFrame(this.#frame);
        this.#frame = requestAnimationFrame(() => this.paint());
    }

    mark(value, i) {
        const { open, query } = store.find;
        const needle = query.trim().toLowerCase();
        const text = typeof value === "number" ? fixed(value, this.#places[i] ?? 0) : value;
        if (!open || !needle) return text;
        if (typeof value === "number") return Number(needle) === value ? h("mark", {}, text) : text;
        const at = text.toLowerCase().indexOf(needle);
        return at < 0
            ? text
            : [text.slice(0, at), h("mark", {}, text.slice(at, at + needle.length)), text.slice(at + needle.length)];
    }

    cell(value, kind, i) {
        if (value === null) return h("span.cell.null", {}, "∅");
        return h(`span.cell.${kind}`, {}, this.mark(value, i));
    }

    found() {
        const row = finder.row;
        if (row !== null) {
            const top = row * ROW;
            const { scrollTop, clientHeight } = this.scroller;
            if (top < scrollTop + ROW || top > scrollTop + clientHeight - 2 * ROW) {
                this.scroller.scrollTop = Math.max(0, top - clientHeight / 2);
            }
        }
        this.schedule();
    }

    paint() {
        const { scrollTop, clientHeight } = this.scroller;
        const first = Math.max(0, Math.floor(scrollTop / ROW) - OVERSCAN);
        const last = Math.min(this.total, Math.ceil((scrollTop + clientHeight) / ROW) + OVERSCAN);
        const template = this.template();
        const rows = [];
        for (let index = first; index < last; index++) {
            const row = this.row(index);
            rows.push(
                h(
                    "div.grid-row",
                    {
                        className: `grid-row${finder.row === index ? " found" : ""}`,
                        style: { gridTemplateColumns: template, transform: `translateY(${index * ROW}px)` },
                    },
                    row
                        ? h(
                              "button.cell.index",
                              { title: `Hide row ${row.origin + 1}`, onclick: () => processes.hideRow(row.origin) },
                              String(row.origin + 1),
                          )
                        : h("span.cell.index"),
                    store.schema.map((column, i) =>
                        row ? this.cell(row.values[i], column.kind, i) : h("span.cell.loading"),
                    ),
                ),
            );
        }
        this.body.replaceChildren(...rows);
    }

    sorter(column) {
        const direction = processes.sorting(column.name);
        const next = direction === null ? "Sort ascending" : direction === "asc" ? "Sort descending" : "Stop sorting";
        return h(
            "span.sort",
            {
                role: "button",
                className: `sort${direction ? " on" : ""}`,
                title: `${next} by ${column.name}`,
                "aria-label": `${next} by ${column.name}`,
                onclick: (event) => {
                    event.stopPropagation();
                    processes.sortBy(column.name);
                },
            },
            direction === "desc" ? "↓" : direction === "asc" ? "↑" : "↕",
        );
    }

    render() {
        const version = `${store.active}:${store.revision}`;
        if (this.#dataset !== version) {
            this.#dataset?.split(":")[0] === String(store.active) || (this.scroller.scrollTop = 0);
            this.#dataset = version;
            this.#pages.clear();
            this.#places = [];
        }
        this.sizer.style.height = `${(this.total + 1) * ROW}px`;
        this.sizer.style.width = `${INDEX + store.schema.reduce((w, c) => w + (KINDS[c.kind]?.width ?? 140), 0)}px`;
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
                        oncontextmenu: (event) => columns.open(event, column),
                    },
                    h(
                        "span.kind",
                        {
                            role: "button",
                            title: column.kind === "categorical" ? "Treat as number" : "Treat as text",
                            "aria-label": `Change the type of ${column.name}`,
                            onclick: (event) => {
                                event.stopPropagation();
                                processes.setKind(
                                    column.name,
                                    column.kind === "categorical" ? "numeric" : "categorical",
                                );
                            },
                        },
                        KINDS[column.kind]?.glyph ?? "?",
                    ),
                    h("span.label", {}, column.name),
                    this.sorter(column),
                    h(
                        "span.hide",
                        {
                            role: "button",
                            title: `Hide ${column.name}`,
                            "aria-label": `Hide column ${column.name}`,
                            onclick: (event) => {
                                event.stopPropagation();
                                processes.hideColumn(column.name);
                            },
                        },
                        icon("eye-off"),
                    ),
                ),
            ),
        );
        this.root.contains(this.scroller) || this.fill(this.findbar.root, this.scroller);
        this.schedule();
    }
}
