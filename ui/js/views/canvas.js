import { h, icon } from "../core/dom.js";
import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { kinds } from "../canvas/kinds.js";
import { space } from "../commands/canvas.js";
import { draw } from "../engine/families.js";
import { View } from "./view.js";

const NS = "http://www.w3.org/2000/svg";
const HEAD = 30;
const FAR = 0.45;
const PITCH = 24;
const MARGIN = { drawn: 0.5, plain: 0.1 };
const ZOOM = [0.08, 2.5];
const SIZE = { w: 240, h: 150 };
const FRAME_STYLE = "<style>html,body{margin:0;padding:0!important;height:100%;overflow:hidden}</style>";

const phase = (offset, pitch) => (((offset % pitch) + pitch) % pitch) - pitch;
const clamp = (k) => Math.min(ZOOM[1], Math.max(ZOOM[0], k));

export class CanvasView extends View {
    #mounted = new Map();
    #drawn = new Map();
    #shapes = new Map();
    #placed = new Map();
    #wired = [];
    #scale = 0;
    #press = null;
    #frame = 0;

    constructor(root, actions) {
        super(root, ["canvas", "brand", "engine"]);
        this.actions = actions;
        this.wires = document.createElementNS(NS, "svg");
        this.wires.classList.add("canvas-wires");
        this.layer = h("div.canvas-cards");
        this.grid = h("div.canvas-grid", { "aria-hidden": "true" });
        this.stage = h("div.canvas-stage", {}, this.wires, this.layer);
        this.zoom = h("output.canvas-zoom", { "aria-live": "polite" });
        this.hint = h(
            "p.canvas-hint",
            { hidden: true },
            "Open a dataset: its steps, charts and notebook cells appear here, linked by where their data comes from. Double-click the background to add a note.",
        );
        this.bar = h(
            "div.canvas-bar",
            { role: "toolbar", "aria-label": "Canvas" },
            this.tool("note", "Add a note", () => this.addNote()),
            this.tool("grid", "Arrange by lineage", () => space.arrange()),
            this.tool("zoom-out", "Zoom out", () => this.zoomBy(1 / 1.25)),
            this.zoom,
            this.tool("zoom-in", "Zoom in", () => this.zoomBy(1.25)),
            this.tool("reset", "Fit everything", () => this.fit()),
        );
        this.board = h(
            "div.canvas-board",
            {
                tabIndex: 0,
                "aria-label": "Canvas, drag to pan, wheel to zoom, arrow keys move the view",
                onpointerdown: (e) => this.press(e),
                onpointermove: (e) => this.drag(e),
                onpointerup: () => this.release(),
                onpointercancel: () => this.release(),
                onwheel: (e) => this.wheel(e),
                ondblclick: (e) => this.open(e),
                onkeydown: (e) => this.key(e),
            },
            this.grid,
            this.stage,
            this.hint,
            this.bar,
        );
        new ResizeObserver(() => this.root.hidden || this.schedule()).observe(this.root);
        document.addEventListener("canvas-note", () => this.addNote());
        call("canvas.shapes").then(
            (list) => this.shapes(list),
            () => {},
        );
    }

    tool(glyph, title, onclick) {
        return h("button.canvas-tool", { type: "button", title, "aria-label": title, onclick }, icon(glyph));
    }

    get view() {
        return store.canvas?.view ?? space.view;
    }

    size(card) {
        const shape = this.#shapes.get(card.kind) ?? SIZE;
        return { w: card.w ?? shape.w, h: card.h ?? shape.h };
    }

    shapes(list) {
        this.#shapes = new Map(list.map((shape) => [shape.id, shape]));
        this.#placed.clear();
        this.#wired = [];
        this.schedule();
    }

    schedule() {
        cancelAnimationFrame(this.#frame);
        this.#frame = requestAnimationFrame(() => this.paint());
    }

    render() {
        this.root.contains(this.board) || this.fill(this.board);
        this.schedule();
    }

    area(margin) {
        const { x, y, k } = this.view;
        const width = this.board.clientWidth / k;
        const height = this.board.clientHeight / k;

        return {
            left: -x / k - width * margin,
            top: -y / k - height * margin,
            right: -x / k + width * (1 + margin),
            bottom: -y / k + height * (1 + margin),
        };
    }

    visible() {
        const drawn = this.area(MARGIN.drawn);
        const plain = this.area(MARGIN.plain);

        return (store.canvas?.cards ?? []).filter((card) => {
            const { left, top, right, bottom } = kinds.get(card.kind)?.drawn ? drawn : plain;
            const { w, h: tall } = this.size(card);

            return card.x < right && card.x + w > left && card.y < bottom && card.y + tall > top;
        });
    }

    paint() {
        const cards = store.canvas?.cards ?? [];

        this.aim(this.view);
        this.hint.hidden = cards.length > 0;
        const shown = this.visible();
        const ids = new Set(shown.map((card) => card.id));
        [...this.#mounted.entries()]
            .filter(([id]) => !ids.has(id))
            .forEach(([id, node]) => {
                node.remove();
                this.#mounted.delete(id);
                this.#placed.delete(id);
            });
        shown.forEach((card) => this.settle(this.#mounted.get(card.id) ?? this.mount(card), card));
        this.board.dataset.cards = String(cards.length);
        this.board.dataset.mounted = String(this.#mounted.size);
        this.rewire(cards, [...ids].join());
    }

    aim({ x, y, k }) {
        const pitch = Math.max(1, Math.round(PITCH * k));

        this.rescale(k, pitch);
        this.stage.style.transform = `translate(${x}px, ${y}px) scale(${k})`;
        this.grid.style.transform = `translate(${phase(x, pitch)}px, ${phase(y, pitch)}px)`;
    }

    rescale(k, pitch) {
        if (this.#scale === k) return;

        this.#scale = k;
        this.board.classList.toggle("far", k < FAR);
        this.board.style.setProperty("--grid", `${pitch}px`);
        this.board.style.setProperty("--k", String(k));
        this.zoom.value = `${Math.round(k * 100)}%`;
    }

    settle(node, card) {
        if (this.#placed.get(card.id) === card && !kinds.get(card.kind)?.drawn) return;

        this.#placed.set(card.id, card);
        this.place(node, card);
    }

    rewire(cards, shown) {
        const wired = [cards, store.canvas?.links, shown];

        if (wired.every((part, at) => part === this.#wired[at])) return;

        this.#wired = wired;
        this.wire(cards);
    }

    mount(card) {
        const kind = kinds.get(card.kind);
        const node = h(
            "article.canvas-card",
            { dataset: { id: card.id, kind: card.kind }, "aria-label": kind?.title(card) ?? card.id },
            h(
                "header.canvas-head",
                {},
                icon(kind?.glyph ?? "grid"),
                h("span.canvas-title"),
                card.kind === "note" &&
                    h(
                        "button.canvas-remove",
                        {
                            type: "button",
                            title: "Remove the note",
                            "aria-label": "Remove the note",
                            onpointerdown: (e) => e.stopPropagation(),
                            onclick: () => space.remove(card.id),
                        },
                        icon("x"),
                    ),
            ),
            h("div.canvas-body"),
        );
        this.layer.append(node);
        this.#mounted.set(card.id, node);
        node.querySelector(".canvas-body").replaceChildren(
            kind?.drawn
                ? h("iframe.canvas-chart", { title: "Chart", sandbox: "allow-scripts" })
                : this.body(kind, card),
        );
        return node;
    }

    body(kind, card) {
        return kind ? kind.body(card, { write: (id, text) => space.write(id, text) }) : h("div");
    }

    place(node, card) {
        const kind = kinds.get(card.kind);
        const { w, h: tall } = this.size(card);
        Object.assign(node.style, {
            transform: `translate(${card.x}px, ${card.y}px)`,
            width: `${w}px`,
            height: `${tall}px`,
        });
        node.classList.toggle("off", card.enabled === false);
        node.querySelector(".canvas-title").textContent = kind?.title(card) ?? card.id;
        if (kind?.drawn) return this.chart(node, card, w, tall - HEAD);
        const facts = card.kind === "note" ? "" : (kind?.facts(card) ?? []).join("\n");
        if (node.dataset.facts === facts) return;
        node.dataset.facts = facts;
        node.querySelector(".canvas-body").replaceChildren(this.body(kind, card));
    }

    chart(node, card, width, height) {
        if (this.view.k < FAR) return;
        const frame = node.querySelector("iframe");
        const dataset = store.datasets.find((d) => d.id === card.dataset);
        const key = JSON.stringify([card.chart, dataset?.state, dataset?.rows, width, height, store.brand?.id]);
        if (frame.dataset.key === key) return;
        frame.dataset.key = key;
        const cached = this.#drawn.get(card.id);
        if (cached?.key === key) return void (frame.srcdoc = cached.html);
        draw(width, height, card.chart, card.dataset)
            .then((html) => {
                this.#drawn.set(card.id, { key, html });
                frame.dataset.key === key && (frame.srcdoc = FRAME_STYLE + html);
            })
            .catch((error) => {
                frame.dataset.key === key &&
                    (frame.srcdoc = `<p style="font:12px sans-serif;color:#b42318">${error.message}</p>`);
            });
    }

    wire(cards) {
        const at = new Map(cards.map((card) => [card.id, card]));
        const paths = (store.canvas?.links ?? [])
            .map(([from, to]) => [at.get(from), at.get(to)])
            .filter(([a, b]) => a && b && (this.#mounted.has(a.id) || this.#mounted.has(b.id)))
            .map(([a, b]) => {
                const from = { x: a.x + this.size(a).w, y: a.y + this.size(a).h / 2 };
                const to = { x: b.x, y: b.y + this.size(b).h / 2 };
                const bend = Math.max(40, Math.abs(to.x - from.x) / 2);
                const path = document.createElementNS(NS, "path");
                path.setAttribute(
                    "d",
                    `M${from.x},${from.y} C${from.x + bend},${from.y} ${to.x - bend},${to.y} ${to.x},${to.y}`,
                );
                path.dataset.from = a.id;
                path.dataset.to = b.id;
                return path;
            });
        this.wires.replaceChildren(...paths);
    }

    point(e) {
        const box = this.board.getBoundingClientRect();
        const { x, y, k } = this.view;
        return { x: (e.clientX - box.left - x) / k, y: (e.clientY - box.top - y) / k };
    }

    press(e) {
        if (e.button !== 0 || e.target.closest(".canvas-bar, textarea, button")) return;
        const node = e.target.closest(".canvas-card");
        const card = node && store.canvas.cards.find((c) => c.id === node.dataset.id);
        this.#press = card
            ? { id: e.pointerId, card, node, from: { x: e.clientX, y: e.clientY }, at: { x: card.x, y: card.y } }
            : { id: e.pointerId, from: { x: e.clientX, y: e.clientY }, view: { ...this.view } };
        e.preventDefault();
    }

    drag(e) {
        const press = this.#press;
        if (!press) return;
        const dx = e.clientX - press.from.x;
        const dy = e.clientY - press.from.y;
        if (!press.started) {
            if (Math.hypot(dx, dy) < 3) return;
            press.started = true;
            this.board.setPointerCapture(press.id);
            this.board.classList.add("moving");
        }
        if (press.card) {
            const k = this.view.k;
            press.moved = { x: press.at.x + dx / k, y: press.at.y + dy / k };
            press.node.style.transform = `translate(${press.moved.x}px, ${press.moved.y}px)`;
            press.node.classList.add("lifted");
            return;
        }
        space.look({ ...press.view, x: press.view.x + dx, y: press.view.y + dy });
    }

    release() {
        const press = this.#press;
        this.#press = null;
        if (!press?.started) return;
        this.board.classList.remove("moving");
        this.board.hasPointerCapture(press.id) && this.board.releasePointerCapture(press.id);
        if (press.card && press.moved) {
            press.node.classList.remove("lifted");
            space.move(press.card.id, press.moved.x, press.moved.y);
        }
    }

    zoomAt(k, cx, cy) {
        const view = this.view;
        const next = clamp(k);
        const ratio = next / view.k;
        space.look({ x: cx - (cx - view.x) * ratio, y: cy - (cy - view.y) * ratio, k: next });
    }

    zoomBy(factor) {
        this.zoomAt(this.view.k * factor, this.board.clientWidth / 2, this.board.clientHeight / 2);
    }

    wheel(e) {
        e.preventDefault();
        const box = this.board.getBoundingClientRect();
        this.zoomAt(this.view.k * Math.exp(-e.deltaY * 0.0015), e.clientX - box.left, e.clientY - box.top);
    }

    fit() {
        const cards = store.canvas?.cards ?? [];
        if (!cards.length) return space.look({ x: 40, y: 40, k: 1 });
        const left = Math.min(...cards.map((c) => c.x));
        const top = Math.min(...cards.map((c) => c.y));
        const right = Math.max(...cards.map((c) => c.x + this.size(c).w));
        const bottom = Math.max(...cards.map((c) => c.y + this.size(c).h));
        const k = clamp(
            Math.min(
                1,
                (this.board.clientWidth - 80) / (right - left),
                (this.board.clientHeight - 120) / (bottom - top),
            ),
        );
        space.look({
            x: (this.board.clientWidth - (right - left) * k) / 2 - left * k,
            y: (this.board.clientHeight - (bottom - top) * k) / 2 - top * k,
            k,
        });
    }

    addNote(at) {
        const { x, y, k } = this.view;
        const spot = at ?? {
            x: (this.board.clientWidth / 2 - x) / k - SIZE.w / 2,
            y: (this.board.clientHeight / 2 - y) / k - SIZE.h / 2,
        };
        const card = space.note(spot.x, spot.y);
        requestAnimationFrame(() => this.#mounted.get(card.id)?.querySelector("textarea")?.focus());
        return card;
    }

    open(e) {
        if (e.target.closest(".canvas-bar, textarea, button")) return;
        const node = e.target.closest(".canvas-card");
        if (!node) return this.addNote(this.point(e));
        const card = store.canvas.cards.find((c) => c.id === node.dataset.id);
        card && kinds.get(card.kind)?.open(card, this.actions);
    }

    key(e) {
        if (e.target.closest("textarea, input")) return;
        const step = e.shiftKey ? 200 : 60;
        const moves = { ArrowLeft: [step, 0], ArrowRight: [-step, 0], ArrowUp: [0, step], ArrowDown: [0, -step] };
        const zooms = { "+": 1.25, "=": 1.25, "-": 1 / 1.25 };
        if (moves[e.key]) {
            const [dx, dy] = moves[e.key];
            space.look({ ...this.view, x: this.view.x + dx, y: this.view.y + dy });
        } else if (zooms[e.key]) this.zoomBy(zooms[e.key]);
        else if (e.key === "0") this.fit();
        else return;
        e.preventDefault();
    }
}
