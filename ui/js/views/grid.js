import { call } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { decimals, fixed, KINDS } from "../core/format.js";
import { store } from "../core/store.js";
import { columns } from "../commands/columns.js";
import { finder } from "../commands/find.js";
import { looks } from "../commands/looks.js";
import { painting } from "../engine/painting.js";
import { processes } from "../commands/processes.js";
import { Range, selection } from "../commands/selection.js";
import { FindBar } from "./find.js";
import { View } from "./view.js";

const ROW = 30;
const PAGE = 256;
const OVERSCAN = 12;
const INDEX = 72;

const SCROLLS = new Map([
    ["ArrowDown", (grid) => ROW],
    ["ArrowUp", (grid) => -ROW],
    ["PageDown", (grid) => grid.scroller.clientHeight - ROW],
    ["PageUp", (grid) => ROW - grid.scroller.clientHeight],
    ["Home", (grid) => -grid.scroller.scrollHeight],
    ["End", (grid) => grid.scroller.scrollHeight],
]);

export class Grid extends View {
    #pages = new Map();
    #places = [];
    #frame = 0;
    #dataset = null;
    #dragging = false;

    constructor(root) {
        super(root, ["schema", "column", "revision"]);
        this.findbar = new FindBar(h("div.findbar", { role: "search" })).mount();
        store.on("find", () => this.found());
        this.scroller = h("div.grid-scroll", {
            role: "grid",
            tabindex: "0",
            onscroll: () => this.schedule(),
            onkeydown: (event) => this.key(event),
        });
        this.sizer = h("div.grid-sizer", { role: "rowgroup" });
        this.head = h("div.grid-head", { role: "row", "aria-rowindex": "1" });
        this.body = h("div.grid-body", {
            translate: "no",
            onmousedown: (event) => this.press(event),
            onmouseover: (event) => this.#dragging && this.extend(event),
        });
        window.addEventListener("mouseup", () => (this.#dragging = false));
        store.on("selection", () => this.schedule());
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
            const pages = this.#pages;
            pages.set(
                index,
                call("table.rows", { id, start: index * PAGE, count: PAGE }).then((page) => {
                    pages.set(index, page);
                    if (pages !== this.#pages) return page;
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
        const values = page instanceof Promise ? undefined : page.rows[index % PAGE];
        return values
            ? {
                  values,
                  origin: page.origin[index % PAGE],
                  paints: (i) => page.paints?.[i]?.[index % PAGE],
              }
            : null;
    }

    schedule() {
        cancelAnimationFrame(this.#frame);
        this.#frame = requestAnimationFrame(() => this.paint());
    }

    mark(value, i) {
        const { open, query } = store.find;
        const needle = query.trim().toLowerCase();
        const look = looks.of(store.schema[i]?.name);
        const text = look ? look.render(value) : typeof value === "number" ? fixed(value, this.#places[i] ?? 0) : value;
        if (!open || !needle) return text;
        if (typeof value === "number") return Number(needle) === value ? h("mark", {}, text) : text;
        const at = text.toLowerCase().indexOf(needle);
        return at < 0
            ? text
            : [text.slice(0, at), h("mark", {}, text.slice(at, at + needle.length)), text.slice(at + needle.length)];
    }

    cell(value, kind, i, index, paint = []) {
        const picked = selection.range?.has(index, i) ?? false;
        const look = painting.look(paint);
        const attributes = {
            role: "gridcell",
            "data-column": String(i),
            "aria-selected": String(picked),
            className: `cell ${value === null ? "null" : kind}${picked ? " selected" : ""}${look.className}`,
            style: look.style,
        };
        if (value === null) return h("span.cell", { ...attributes, "aria-label": "empty" }, "∅");
        return h("span.cell", attributes, this.mark(value, i));
    }

    spot(event) {
        const cell = event.target.closest?.(".cell[data-column]");
        const row = cell?.closest(".grid-row");
        return cell && row ? [Number(row.getAttribute("aria-rowindex")) - 2, Number(cell.dataset.column)] : null;
    }

    press(event) {
        const spot = event.button === 0 && this.spot(event);
        if (!spot) return;
        event.preventDefault();
        this.scroller.focus({ preventScroll: true });
        this.#dragging = true;
        selection.pick(event.shiftKey && selection.range ? selection.range.to(spot) : new Range(spot));
    }

    extend(event) {
        const spot = this.spot(event);
        spot && selection.range && selection.pick(selection.range.to(spot));
    }

    key(event) {
        const mod = event.ctrlKey || event.metaKey;
        if (event.target === this.scroller && mod && !event.shiftKey && !event.altKey) {
            const run = { c: () => selection.copy(), a: () => selection.all() }[event.key.toLowerCase()];
            if (run) {
                event.preventDefault();
                event.stopPropagation();
                run();
                return;
            }
        }
        if (event.target === this.scroller && event.key === "Escape" && selection.range) {
            selection.clear();
            return;
        }
        const by = event.target === this.scroller && SCROLLS.get(event.key)?.(this);
        if (!by) return;
        event.preventDefault();
        this.scroller.scrollTop += by;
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
                        role: "row",
                        "aria-rowindex": String(index + 2),
                        style: { gridTemplateColumns: template, transform: `translateY(${index * ROW}px)` },
                    },
                    row
                        ? h(
                              "button.cell.index",
                              {
                                  role: "rowheader",
                                  title: `Hide row ${row.origin + 1}`,
                                  "aria-label": `Row ${row.origin + 1}, hide it`,
                                  onclick: () => processes.hideRow(row.origin),
                              },
                              String(row.origin + 1),
                          )
                        : h("span.cell.index", { role: "rowheader" }),
                    store.schema.map((column, i) =>
                        row ? this.cell(row.values[i], column.kind, i, index, row.paints(i)) : h("span.cell.loading"),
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
            selection.clear();
            this.#pages = new Map();
            this.#places = [];
        }
        this.sizer.style.height = `${(this.total + 1) * ROW}px`;
        this.sizer.style.width = `${INDEX + store.schema.reduce((w, c) => w + (KINDS[c.kind]?.width ?? 140), 0)}px`;
        this.head.style.gridTemplateColumns = this.template();
        this.scroller.setAttribute("aria-label", `${store.dataset?.name ?? "Table"}, ${this.total} rows`);
        this.scroller.setAttribute("aria-rowcount", String(this.total + 1));
        this.scroller.setAttribute("aria-colcount", String(store.schema.length + 1));
        this.head.replaceChildren(
            h("span.cell.index", { role: "columnheader" }, "#"),
            ...store.schema.map((column) =>
                h(
                    "button.cell.header",
                    {
                        role: "columnheader",
                        "aria-label": `${column.name}, ${column.kind}`,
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
                    h("span.label", { translate: "no" }, column.name),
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
