import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { board, COLUMNS } from "../commands/board.js";
import { link, linkings } from "../commands/link.js";
import { draw, families } from "../engine/families.js";
import { movable } from "../layout/sortable.js";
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

    constructor(root) {
        super(root, ["board", "brand", "engine", "link"]);
        this.canvas = h("div.board-canvas");
        this.guides = h("div.board-guides");
        this.hint = h(
            "p.empty.board-hint",
            {},
            "Pin charts with Chart › Pin chart to the dashboard, then drag a title bar to move a chart and its corner to resize it.",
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
        if (tile.pin) return tile.pin.title;
        const family = families.get(tile.chart.family)?.title ?? tile.chart.family;
        const dataset = store.datasets.find((d) => d.id === tile.dataset)?.name ?? "";
        return tile.chart.title || `${family} · ${dataset}`;
    }

    render() {
        this.root.contains(this.canvas) || this.fill(this.bar, this.hint, this.canvas);
        this.toolbar();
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
        this.bar.hidden = store.board.length === 0;
    }

    position(node, tile) {
        Object.entries(this.box(tile)).forEach(([side, value]) => (node.style[side] = `${value}px`));
    }

    cell(tile) {
        const label = h("span.tile-title");
        const frame = h("iframe.tile-frame", { title: "Chart", sandbox: "allow-scripts" });
        const head = h(
            "div.tile-head",
            { onpointerdown: (e) => e.target.closest("button") || this.drag(tile.key, "move", e) },
            label,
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
        const chart = link.chart(tile);
        const bridge = link.bridge;
        const signature = JSON.stringify([tile.dataset, chart, size, store.brand, store.engine, bridge]);
        if (signature === cell.signature || store.engine !== "ready") return;
        cell.signature = signature;
        try {
            const html = await draw(size[0], size[1], chart, tile.dataset);
            if (cell.signature !== signature) return;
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
