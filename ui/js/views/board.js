import { h, icon } from "../core/dom.js";
import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { board, COLUMNS } from "../commands/board.js";
import { link, linkings } from "../commands/link.js";
import { reports } from "../commands/report.js";
import { caption, kindOf, tiles } from "../engine/tiles.js";
import { movable } from "../layout/sortable.js";
import { toasts } from "./toast.js";
import { View } from "./view.js";

const NUDGES = [
    ["ArrowLeft", { x: -1 }, { w: -1 }],
    ["ArrowRight", { x: 1 }, { w: 1 }],
    ["ArrowUp", { y: -1 }, { h: -1 }],
    ["ArrowDown", { y: 1 }, { h: 1 }],
];

const ROW = 52;
const GAP = 10;
const HEAD = 30;
const FRAME_STYLE = "<style>html,body{margin:0;padding:0!important;height:100%;overflow:hidden}</style>";

export class BoardView extends View {
    #cells = new Map();
    #columns = new Map();
    #values = new Map();

    constructor(root) {
        super(root, ["board", "brand", "engine", "link", "boardFilter", "boardRound"]);
        this.canvas = h("div.board-canvas");
        this.filters = h("div.board-filters", { role: "group", "aria-label": "Dashboard filters" });
        this.guides = h("div.board-guides");
        this.hint = h(
            "p.empty.board-hint",
            {},
            "Pin charts with Chart › Pin chart to the dashboard, or add a KPI, a text or a table tile, then drag a title bar to move a tile and its corner to resize it.",
        );
        this.bar = h("div.board-bar");
        this.canvas.append(this.guides);
        addEventListener("message", ({ source, data }) => {
            if (data?.sera !== "pick") return;
            const key = [...this.#cells.entries()].find(([, cell]) => cell.frame.contentWindow === source)?.[0];
            const tile = store.board.find((t) => t.key === key);
            tile && link.pick(tile, data.label);
        });
        new ResizeObserver(() => this.root.hidden || this.render()).observe(this.root);
    }

    get column() {
        return (this.canvas.clientWidth + GAP) / COLUMNS;
    }

    box({ x, y, w, h: rows }) {
        const column = this.column;
        return { left: x * column, top: y * ROW, width: w * column - GAP, height: rows * ROW - GAP };
    }

    title(tile) {
        return caption(tile);
    }

    render() {
        this.root.contains(this.canvas) || this.fill(this.bar, this.filters, this.hint, this.canvas);
        this.toolbar();
        this.learn();
        this.filterBar();
        const keys = new Set(store.board.map((tile) => tile.key));
        [...this.#cells.entries()]
            .filter(([key]) => !keys.has(key))
            .forEach(([key, cell]) => {
                cell.node.remove();
                this.#cells.delete(key);
            });
        store.board.forEach((tile) => {
            const cell = this.#cells.get(tile.key) ?? this.cell(tile);
            cell.label.textContent = this.title(tile);
            cell.head.setAttribute(
                "aria-label",
                `${this.title(tile)}: arrow keys move it, Shift and arrow keys resize it`,
            );
            this.position(cell.node, tile);
            this.paint(cell, tile);
        });
        const bottom = Math.max(0, ...store.board.map((tile) => tile.y + tile.h));
        this.canvas.style.height = `${(bottom + 2) * ROW}px`;
        this.hint.hidden = store.board.length > 0;
    }

    toolbar() {
        const pick = store.link.pick;
        this.bar.replaceChildren(
            h(
                "div.board-add",
                { role: "group", "aria-label": "Add to the dashboard" },
                tiles
                    .all()
                    .filter((kind) => kind.editable)
                    .map((kind) =>
                        h(
                            "button.tool",
                            { type: "button", onclick: () => board.create(kind.id), title: `Add a ${kind.title} tile` },
                            icon("plus"),
                            kind.title,
                        ),
                    ),
                h(
                    "button.tool",
                    { type: "button", onclick: () => this.refresh(), title: "Read every source again and redraw" },
                    icon("reset"),
                    "Refresh all",
                ),
                h(
                    "button.tool",
                    {
                        type: "button",
                        onclick: () => reports.export(),
                        title: "Save the dashboard as a PDF, a PNG or an interactive HTML page",
                        disabled: store.board.length === 0,
                    },
                    icon("download"),
                    "Export…",
                ),
            ),
            h("span", {}, "Linked selection"),
            h(
                "div.segmented",
                { role: "tablist", "aria-label": "Linked selection" },
                linkings.all().map((mode) =>
                    h(
                        "button",
                        {
                            role: "tab",
                            "aria-selected": String(store.link.mode === mode.id),
                            className: store.link.mode === mode.id ? "on" : "",
                            onclick: () => link.use(mode.id),
                        },
                        mode.title,
                    ),
                ),
            ),
            store.link.mode === "off"
                ? h("small", {}, "Pick Highlight or Filter, then click a bar, a slice or a point.")
                : pick
                  ? h(
                        "button.chip",
                        { onclick: () => link.clear(), title: "Clear the selection" },
                        `${pick.column} = ${pick.value}`,
                        icon("x"),
                    )
                  : h("small", {}, "Click a bar, a slice or a point to link the charts of the same dataset."),
        );
        this.bar.hidden = store.board.length === 0 && store.datasets.length === 0;
    }

    async refresh() {
        const changed = await board.refresh();
        const lost = board.lost.length;
        const current = changed.length
            ? `${changed.length} source${changed.length === 1 ? "" : "s"} changed on disk`
            : "Every tile is up to date";

        this.status = lost
            ? `${lost} source${lost === 1 ? "" : "s"} could not be read, their tiles keep the last data`
            : current;

        lost && toasts.show(`These sources could not be refreshed: ${board.lost.join(", ")}`, "error");
        this.filterBar();
    }

    learn() {
        const used = new Set(store.board.filter((tile) => !tile.pin).map((tile) => tile.dataset));
        [...used]
            .filter((id) => !this.#columns.has(id))
            .forEach((id) => {
                this.#columns.set(id, null);
                call("table.schema", { id })
                    .then((schema) => {
                        this.#columns.set(id, schema);
                        this.render();
                    })
                    .catch(() => this.#columns.delete(id));
            });
    }

    names(dataset) {
        return new Set((this.#columns.get(dataset) ?? []).map((c) => c.name));
    }

    choices() {
        const seen = new Map();
        [...this.#columns.entries()]
            .filter(([, schema]) => schema)
            .forEach(([id, schema]) =>
                schema.filter((c) => c.kind === "categorical").forEach((c) => seen.has(c.name) || seen.set(c.name, id)),
            );
        return seen;
    }

    async values(column, dataset) {
        const key = `${dataset}:${column}`;
        if (!this.#values.has(key)) {
            const found = await call("charts.shape", {
                id: dataset,
                shaper: "category",
                bindings: { labels: column },
                aggregate: "count",
            }).catch(() => ({ labels: [] }));
            this.#values.set(
                key,
                found.labels.filter((label) => label !== "Other"),
            );
        }
        return this.#values.get(key);
    }

    filterBar() {
        const choices = this.choices();
        const active = new Map(store.boardFilter.map((f) => [f.column, f.values]));
        const adder = h(
            "select",
            {
                "aria-label": "Filter every tile by",
                onchange: async (e) => {
                    const column = e.target.value;
                    if (!column) return;
                    const values = await this.values(column, choices.get(column));
                    board.filter(column, values.slice(0, 1));
                },
            },
            h("option", { value: "" }, "Filter every tile by…"),
            [...choices.keys()].filter((name) => !active.has(name)).map((name) => h("option", { value: name }, name)),
        );
        const groups = store.boardFilter.map(({ column, values }) => {
            const picker = h("select", {
                multiple: true,
                "aria-label": `Values of ${column}`,
                onchange: (e) =>
                    board.filter(
                        column,
                        [...e.target.selectedOptions].map((o) => o.value),
                    ),
            });
            this.values(column, choices.get(column) ?? store.active).then((all) =>
                picker.replaceChildren(
                    ...all.map((value) => h("option", { value, selected: values.includes(value) }, value)),
                ),
            );
            return h(
                "div.board-filter",
                {},
                h("span.board-filter-name", {}, column),
                picker,
                h(
                    "button.icon-button",
                    { type: "button", title: `Stop filtering by ${column}`, onclick: () => board.filter(column, []) },
                    icon("x"),
                ),
            );
        });
        this.filters.replaceChildren(
            ...groups,
            ...[
                choices.size > active.size && adder,
                this.status && h("small.board-status", { role: "status" }, this.status),
            ].filter(Boolean),
        );
        this.filters.hidden = store.board.length === 0;
    }

    position(node, tile) {
        Object.entries(this.box(tile)).forEach(([side, value]) => (node.style[side] = `${value}px`));
    }

    cell(tile) {
        const label = h("span.tile-title");
        const editable = kindOf(tile.chart).editable && !tile.pin;
        const frame = h("iframe.tile-frame", { title: "Chart", sandbox: "allow-scripts" });
        const head = h(
            "div.tile-head",
            { onpointerdown: (e) => e.target.closest("button") || this.drag(tile.key, "move", e) },
            label,
            editable &&
                h("button.close", { title: "Edit this tile", onclick: () => board.change(tile.key) }, icon("more")),
            h("button.close", { title: "Remove from the dashboard", onclick: () => board.remove(tile.key) }, icon("x")),
        );
        const grip = h("span.tile-grip", {
            title: "Resize",
            onpointerdown: (e) => this.drag(tile.key, "size", e),
        });
        head.tabIndex = 0;
        movable(head, this.nudges(tile.key), () => this.#cells.get(tile.key)?.head);
        const node = h("div.tile", { dataset: { key: tile.key } }, head, frame, grip);
        const cell = { node, head, frame, label, signature: "", url: null };
        this.#cells.set(tile.key, cell);
        this.canvas.append(node);
        return cell;
    }

    nudges(key) {
        const nudge = (patch) => {
            const tile = store.board.find((t) => t.key === key);
            tile &&
                board.place(
                    key,
                    Object.fromEntries(Object.entries(patch).map(([side, by]) => [side, tile[side] + by])),
                );
        };
        return new Map(
            NUDGES.flatMap(([arrow, move, size]) => [
                [arrow, () => nudge(move)],
                [`Shift+${arrow}`, () => nudge(size)],
            ]),
        );
    }

    async paint(cell, tile) {
        const { width, height } = this.box(tile);
        if (width <= 0) return;
        const size = [Math.round(width), Math.round(height - HEAD)];
        if (tile.pin) return this.show(cell, JSON.stringify([tile.pin.html, size]), tile.pin.html);
        const kind = kindOf(tile.chart);
        const chart = board.narrow(link.chart(tile), this.names(tile.dataset));
        const bridge = tile.chart.tile ? "" : link.bridge;
        const signature = JSON.stringify([
            tile.dataset,
            chart,
            size,
            store.brand,
            store.engine,
            bridge,
            store.boardRound,
        ]);
        if (signature === cell.signature || store.engine !== "ready") return;
        cell.signature = signature;
        try {
            const html = await kind.html(size[0], size[1], chart, tile.dataset);
            if (cell.signature !== signature) return;
            cell.label.textContent = this.title(tile);
            this.load(cell, html + bridge);
        } catch (error) {
            cell.label.textContent = `${this.title(tile)} · ${error?.message ?? error}`;
        }
    }

    show(cell, signature, html) {
        if (signature === cell.signature) return;
        cell.signature = signature;
        this.load(cell, html);
    }

    load(cell, html) {
        const previous = cell.url;
        cell.url = URL.createObjectURL(new Blob([FRAME_STYLE + html], { type: "text/html" }));
        cell.frame.src = cell.url;
        previous && setTimeout(() => URL.revokeObjectURL(previous), 2000);
    }

    drag(key, kind, event) {
        const tile = store.board.find((t) => t.key === key);
        const cell = this.#cells.get(key);
        if (!tile || !cell) return;
        event.preventDefault();
        const target = event.currentTarget;
        target.setPointerCapture(event.pointerId);
        const start = { x: event.clientX, y: event.clientY };
        let placed = tile;
        cell.node.classList.add("moving");
        const move = (e) => {
            const dx = Math.round((e.clientX - start.x) / this.column);
            const dy = Math.round((e.clientY - start.y) / ROW);
            placed =
                kind === "move"
                    ? tile.with({ x: tile.x + dx, y: tile.y + dy })
                    : tile.with({ w: tile.w + dx, h: tile.h + dy });
            this.position(cell.node, placed);
            this.align(placed);
        };
        const up = () => {
            target.removeEventListener("pointermove", move);
            target.removeEventListener("pointerup", up);
            target.removeEventListener("pointercancel", up);
            cell.node.classList.remove("moving");
            this.guides.replaceChildren();
            board.place(key, { x: placed.x, y: placed.y, w: placed.w, h: placed.h });
        };
        target.addEventListener("pointermove", move);
        target.addEventListener("pointerup", up);
        target.addEventListener("pointercancel", up);
    }

    align(placed) {
        const others = store.board.filter((tile) => tile.key !== placed.key);
        const columns = new Set(others.flatMap((t) => [t.x, t.x + t.w]));
        const rows = new Set(others.flatMap((t) => [t.y, t.y + t.h]));
        const vertical = [placed.x, placed.x + placed.w].filter((x) => columns.has(x));
        const horizontal = [placed.y, placed.y + placed.h].filter((y) => rows.has(y));
        this.guides.replaceChildren(
            ...vertical.map((x) => h("div.guide.vertical", { style: { left: `${x * this.column - GAP / 2}px` } })),
            ...horizontal.map((y) => h("div.guide.horizontal", { style: { top: `${y * ROW - GAP / 2}px` } })),
        );
    }
}
