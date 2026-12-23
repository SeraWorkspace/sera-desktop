import { h, icon } from "../core/dom.js";
import { bytes, count } from "../core/format.js";
import { SIZE } from "./graph.js";

const SVG = "http://www.w3.org/2000/svg";
const ZOOM = { min: 0.15, max: 2.5, step: 1.2, wheel: 0.0015 };
const MOVED = 4;
const READABLE = 0.55;
const BEND = 36;
const PEEK = 280;
const PEEKED = 5;
const NUDGE = 40;
const MINI = { width: 180, height: 110 };
const DRAGGING = "flow-dragging";
const FAMILIES = [
    ["frame", /DataFrame|LazyFrame|Table/],
    ["series", /Series|Expr/],
    ["array", /ndarray|Tensor|Array/],
    ["group", /GroupBy|Rolling|Resampler|Window/],
];
const ARROWS = new Map([
    ["ArrowLeft", { axis: "x", sign: -1 }],
    ["ArrowRight", { axis: "x", sign: 1 }],
    ["ArrowUp", { axis: "y", sign: -1 }],
    ["ArrowDown", { axis: "y", sign: 1 }],
]);

export const seconds = (value) =>
    value >= 1
        ? `${value.toFixed(2)} s`
        : value >= 0.001
          ? `${(value * 1000).toFixed(1)} ms`
          : `${Math.round(value * 1e6)} µs`;

export const family = (type) => FAMILIES.find(([, pattern]) => pattern.test(type ?? ""))?.[0] ?? "other";

const svg = (tag, attributes = {}) => {
    const node = document.createElementNS(SVG, tag);
    Object.entries(attributes).forEach(([key, value]) => node.setAttribute(key, value));
    return node;
};

const route = (from, to, across) => {
    if (across) {
        if (to.y > from.y) {
            const bend = Math.max(BEND, (to.y - from.y) / 2);
            return `M ${from.x} ${from.y} C ${from.x} ${from.y + bend}, ${to.x} ${to.y - bend}, ${to.x} ${to.y}`;
        }
        const middle = (from.x + to.x) / 2;
        return `M ${from.x} ${from.y} C ${from.x} ${from.y + BEND}, ${middle} ${from.y + BEND}, ${middle} ${(from.y + to.y) / 2} S ${to.x} ${to.y - BEND}, ${to.x} ${to.y}`;
    }
    if (to.x > from.x) {
        const bend = Math.max(BEND, (to.x - from.x) / 2);
        return `M ${from.x} ${from.y} C ${from.x + bend} ${from.y}, ${to.x - bend} ${to.y}, ${to.x} ${to.y}`;
    }
    const middle = (from.y + to.y) / 2;
    return `M ${from.x} ${from.y} C ${from.x + BEND} ${from.y}, ${from.x + BEND} ${middle}, ${(from.x + to.x) / 2} ${middle} S ${to.x - BEND} ${to.y}, ${to.x} ${to.y}`;
};

export const facts = (node) => {
    const table = node.table;
    const shape = table
        ? `${count(table.rows)} × ${table.columns.length}`
        : node.output?.groups
          ? `${count(node.output.groups)} groups`
          : null;
    return [
        node.cached ? "reused" : node.elapsed !== undefined && node.calls ? seconds(node.elapsed) : null,
        node.peak ? bytes(node.peak) : null,
        shape,
    ]
        .filter(Boolean)
        .join(" · ");
};

export class Board {
    #graph = null;
    #layout = null;
    #look = {};
    #view = { k: 1, x: 0, y: 0 };
    #cards = new Map();
    #nodes = new Map();
    #press = null;
    #selected = new Set();
    #frame = 0;
    #peek = 0;
    #most = { time: 0, memory: 0 };

    constructor(handlers) {
        this.handlers = handlers;
        this.frames = h("div.flow-frames");
        this.wires = svg("svg", { class: "flow-wires" });
        this.cards = h("div.flow-cards");
        this.stage = h("div.flow-stage", {}, this.frames, this.wires, this.cards);
        this.lens = h("div.flow-lens");
        this.dots = h("div.flow-mini-dots");
        this.band = h("div.flow-box", { hidden: true });
        this.peeker = h("div.flow-peek", { hidden: true, role: "tooltip" });
        this.mini = h(
            "div.flow-mini",
            { onpointerdown: (e) => this.jump(e), title: "Overview, click to move there" },
            this.dots,
            this.lens,
        );
        this.root = h(
            "div.flow-board",
            {
                tabIndex: 0,
                "aria-label": "Pipeline graph, arrows move between blocks, Enter shows the code",
                onwheel: (e) => this.wheel(e),
                onpointerdown: (e) => this.press(e),
                onpointermove: (e) => this.move(e),
                onpointerup: (e) => this.release(e),
                onpointercancel: (e) => this.release(e),
                onpointerleave: () => this.unpeek(),
                ondblclick: (e) => this.open(e),
                oncontextmenu: (e) => this.menu(e),
                onkeydown: (e) => this.key(e),
            },
            this.stage,
            this.band,
            this.peeker,
            this.mini,
        );
        this.wires.addEventListener("pointerover", (e) => this.hover(e));
        this.wires.addEventListener("pointerout", () => this.unpeek());
    }

    set minimap(shown) {
        this.mini.hidden = !shown;
    }

    get selected() {
        return [...this.#selected];
    }

    select(ids) {
        this.#selected = new Set(ids.filter((id) => this.#nodes.has(id)));
        this.#cards.forEach((card, id) => card.classList.toggle("selected", this.#selected.has(id)));
    }

    measure(graph) {
        this.#most = {
            time: Math.max(0, ...graph.nodes.map((n) => n.elapsed ?? 0)),
            memory: Math.max(0, ...graph.nodes.map((n) => n.peak ?? 0)),
        };
    }

    draw(graph, layout, look) {
        this.#graph = graph;
        this.#layout = layout;
        this.#look = look;
        this.#nodes = new Map(graph.nodes.map((node) => [node.id, node]));
        this.#cards.clear();
        this.measure(graph);
        Object.assign(this.root.dataset, { color: look.color, direction: look.direction });
        this.frames.replaceChildren(...layout.frames.map((frame) => this.frame(frame)));
        this.cards.replaceChildren(...graph.nodes.map((node) => this.card(node)));
        this.select(this.selected);
        this.wire();
        this.overview();
        this.apply();
    }

    update(graph, look) {
        this.#graph = graph;
        this.#look = look;
        this.#nodes = new Map(graph.nodes.map((node) => [node.id, node]));
        this.measure(graph);
        Object.assign(this.root.dataset, { color: look.color, direction: look.direction });
        graph.nodes.forEach((node) => {
            const old = this.#cards.get(node.id);
            if (!old) return;
            const card = this.card(node);
            card.classList.toggle("selected", this.#selected.has(node.id));
            old.replaceWith(card);
        });
        this.wire();
        this.overview();
    }

    across() {
        return this.#look.direction === "TB";
    }

    frame(frame) {
        const collapsed = (this.#look.collapsed ?? []).includes(frame.key);
        const members = this.#graph.nodes.filter((node) =>
            frame.band ? node.band === frame.key : node.group === frame.key,
        );
        const title = h("span.flow-frame-title", { title: "Double-click to rename" }, frame.title);
        title.addEventListener("dblclick", (e) => {
            e.stopPropagation();
            this.rename(frame, title);
        });
        return h(
            "div.flow-frame",
            {
                className: `flow-frame ${frame.band ? "band" : "function"}`,
                style: {
                    left: `${frame.x}px`,
                    top: `${frame.y}px`,
                    width: `${frame.width}px`,
                    height: `${frame.height}px`,
                },
                dataset: { frame: frame.key },
            },
            h(
                "header.flow-frame-head",
                {},
                frame.key !== "inputs" &&
                    h(
                        "button.flow-fold",
                        {
                            type: "button",
                            title: collapsed ? "Expand" : "Collapse into one block",
                            "aria-expanded": String(!collapsed),
                            onclick: () => this.handlers.fold(frame.key),
                        },
                        icon(collapsed ? "chevron-right" : "chevron"),
                    ),
                title,
                h("em", {}, `${members.length}`),
            ),
        );
    }

    rename(frame, title) {
        const input = h("input.flow-frame-name", {
            value: title.textContent,
            "aria-label": "Group name",
            onkeydown: (e) => {
                if (e.key === "Enter") input.blur();
                if (e.key === "Escape") {
                    input.value = frame.title;
                    input.blur();
                }
                e.stopPropagation();
            },
            onpointerdown: (e) => e.stopPropagation(),
            onblur: () => this.handlers.rename(frame.key, input.value.trim()),
        });
        title.replaceWith(input);
        input.select();
    }

    type(id) {
        return this.#nodes.get(id)?.output?.type ?? this.#graph.byId.get(id)?.output?.type;
    }

    state(node) {
        const look = this.#look;
        if (look.paused === node.id) return "paused";
        if (look.running === node.id) return "running";
        if (node.error) return "failed";
        if (!this.#graph.live || node.calls === undefined) return node.source && this.#graph.live ? "done" : "pending";
        return node.cached ? "cached" : "done";
    }

    heat(node) {
        const mode = this.#look.color;
        const most = this.#most;
        if (mode === "time")
            return most.time > 0 ? Math.log1p((node.elapsed ?? 0) * 1e4) / Math.log1p(most.time * 1e4) : 0;
        if (mode === "memory") return most.memory > 0 ? (node.peak ?? 0) / most.memory : 0;
        if (mode === "anomaly") {
            const flags = this.#graph.flags.get(node.id) ?? [];
            return node.error ? 1 : Math.min(1, flags.filter((f) => f.probe !== "memory").length * 0.45);
        }
        return 0;
    }

    card(node) {
        const kind = this.#graph.kind(node);
        const into = this.#graph.into.get(node.id) ?? [];
        const flags = (this.#graph.flags.get(node.id) ?? []).filter((flag) => flag.probe !== "memory");
        const breaking = this.#look.breaks?.has(node.id);
        const state = this.state(node);
        const picked = node.id === this.#look.picked;
        const card = h(
            "div.flow-node",
            {
                className: `flow-node ${state} kind-${kind.id}${picked ? " picked" : ""}${breaking ? " breaking" : ""}`,
                dataset: { node: node.id },
                title: [node.code ?? node.label, ...flags.map((flag) => `⚠ ${flag.text}`)].filter(Boolean).join("\n"),
                style: { "--heat": this.heat(node).toFixed(3) },
            },
            ...into.map((edge, index) =>
                h("i.flow-port", {
                    className: `flow-port in ${family(this.type(edge.from))}`,
                    style: this.slot(index, into.length),
                }),
            ),
            h(
                "header.flow-node-head",
                {},
                node.role !== "source" &&
                    node.role !== "group" &&
                    h("button.flow-break", {
                        type: "button",
                        title: breaking ? "Remove the pause (F9)" : "Pause the run before this operation (F9)",
                        "aria-pressed": String(Boolean(breaking)),
                        onclick: (e) => {
                            e.stopPropagation();
                            this.handlers.breakpoint(node.id);
                        },
                    }),
                h("span.flow-kind", {}, icon(kind.icon)),
                h("span.flow-kind-label", {}, node.role === "group" ? `${node.members.length} operations` : kind.label),
                node.calls > 1 &&
                    h("span.flow-calls", { title: `Called ${node.calls} times` }, `×${count(node.calls)}`),
                this.#look.notes?.[node.id] && h("span.flow-mark", { title: this.#look.notes[node.id] }, icon("note")),
                flags.length > 0 && h("span.flow-flag", {}, icon("alert")),
            ),
            h("strong.flow-node-label", {}, this.#look.labels?.[node.id] || node.label || node.id),
            h(
                "footer.flow-node-foot",
                {},
                state === "running" ? "running…" : state === "paused" ? "paused before" : facts(node),
            ),
            node.output && h("i.flow-port", { className: `flow-port out ${family(node.output.type)}` }),
        );
        const at = this.#layout.positions.get(node.id);
        Object.assign(card.style, {
            left: `${at.x}px`,
            top: `${at.y}px`,
            width: `${SIZE.width}px`,
            height: `${SIZE.height}px`,
        });
        this.#cards.set(node.id, card);
        return card;
    }

    slot(index, total) {
        const share = `${(((index + 1) / (total + 1)) * 100).toFixed(1)}%`;
        return this.across() ? { left: share, top: "0" } : { top: share, left: "0" };
    }

    anchor(id, side, index = 0, total = 1) {
        const at = this.#layout.positions.get(id);
        if (!at) return null;
        const share = (index + 1) / (total + 1);
        if (this.across())
            return side === "out"
                ? { x: at.x + SIZE.width / 2, y: at.y + SIZE.height }
                : { x: at.x + SIZE.width * share, y: at.y };
        return side === "out"
            ? { x: at.x + SIZE.width, y: at.y + SIZE.height / 2 }
            : { x: at.x, y: at.y + SIZE.height * share };
    }

    wire() {
        const graph = this.#graph;
        const look = this.#look;
        const lineage = look.picked ? graph.upstream(look.picked) : null;
        const bounds = this.#layout.bounds;
        this.wires.setAttribute("width", Math.max(1, bounds.x + bounds.width));
        this.wires.setAttribute("height", Math.max(1, bounds.y + bounds.height));
        this.wires.replaceChildren(
            ...graph.edges.flatMap((edge, at) => {
                const into = graph.into.get(edge.to) ?? [];
                const from = this.anchor(edge.from, "out");
                const to = this.anchor(edge.to, "in", into.indexOf(edge), into.length);
                if (!from || !to) return [];
                const d = route(from, to, this.across());
                const live = look.running === edge.to || look.paused === edge.to;
                const reached = graph.live && this.#nodes.get(edge.to)?.calls !== undefined;
                const traced =
                    lineage &&
                    (edge.to === look.picked || lineage.has(edge.to)) &&
                    (lineage.has(edge.from) || edge.from === look.picked);
                const classes = [
                    "flow-wire",
                    family(this.type(edge.from)),
                    live && "live",
                    reached && "reached",
                    edge.via && "via",
                    traced && "traced",
                    lineage && !traced && "faded",
                ];
                const path = svg("path", { d, class: classes.filter(Boolean).join(" ") });
                const hit = svg("path", { d, class: "flow-hit", "data-edge": at });
                if (!live) return [path, hit];
                const pulse = svg("circle", { r: 4, class: "flow-pulse" });
                pulse.append(svg("animateMotion", { dur: "0.9s", repeatCount: "indefinite", path: d }));
                return [path, hit, pulse];
            }),
        );
    }

    overview() {
        const bounds = this.#layout.bounds;
        const scale = Math.min(
            MINI.width / Math.max(1, bounds.x + bounds.width),
            MINI.height / Math.max(1, bounds.y + bounds.height),
        );
        this.mini.style.width = `${Math.max(24, Math.ceil((bounds.x + bounds.width) * scale))}px`;
        this.mini.style.height = `${Math.max(24, Math.ceil((bounds.y + bounds.height) * scale))}px`;
        this.dots.replaceChildren(
            ...this.#graph.nodes.map((node) => {
                const at = this.#layout.positions.get(node.id);
                return h("i", {
                    className: `flow-mini-dot ${this.state(node)}`,
                    style: {
                        left: `${at.x * scale}px`,
                        top: `${at.y * scale}px`,
                        width: `${Math.max(2, SIZE.width * scale)}px`,
                        height: `${Math.max(2, SIZE.height * scale)}px`,
                    },
                });
            }),
        );
        this.miniscale = scale;
    }

    apply() {
        cancelAnimationFrame(this.#frame);
        this.#frame = requestAnimationFrame(() => {
            const { k, x, y } = this.#view;
            this.stage.style.transform = `translate(${x}px, ${y}px) scale(${k})`;
            this.root.style.setProperty("--zoom", k);
            const scale = this.miniscale ?? 0;
            Object.assign(this.lens.style, {
                left: `${(-x / k) * scale}px`,
                top: `${(-y / k) * scale}px`,
                width: `${(this.root.clientWidth / k) * scale}px`,
                height: `${(this.root.clientHeight / k) * scale}px`,
            });
            this.handlers.zoomed?.(k);
        });
    }

    fit() {
        if (!this.#layout) return;
        const bounds = this.#layout.bounds;
        const width = this.root.clientWidth || 800;
        const height = this.root.clientHeight || 500;
        const k = Math.min(1, Math.max(READABLE, Math.min(width / (bounds.width + 40), height / (bounds.height + 40))));
        const left = bounds.width * k > width ? 12 : (width - bounds.width * k) / 2;
        this.#view = {
            k,
            x: left - bounds.x * k,
            y: Math.max(8, (height - bounds.height * k) / 2) - bounds.y * k,
        };
        this.apply();
    }

    whole() {
        if (!this.#layout) return;
        const bounds = this.#layout.bounds;
        const width = this.root.clientWidth || 800;
        const height = this.root.clientHeight || 500;
        const k = Math.max(ZOOM.min, Math.min(1, width / (bounds.width + 40), height / (bounds.height + 40)));
        this.#view = {
            k,
            x: (width - bounds.width * k) / 2 - bounds.x * k,
            y: (height - bounds.height * k) / 2 - bounds.y * k,
        };
        this.apply();
    }

    zoom(factor, cx = this.root.clientWidth / 2, cy = this.root.clientHeight / 2) {
        const { k, x, y } = this.#view;
        const next = Math.min(ZOOM.max, Math.max(ZOOM.min, k * factor));
        this.#view = { k: next, x: cx - ((cx - x) * next) / k, y: cy - ((cy - y) * next) / k };
        this.apply();
    }

    zoomIn() {
        this.zoom(ZOOM.step);
    }

    zoomOut() {
        this.zoom(1 / ZOOM.step);
    }

    center(id) {
        const at = this.#layout?.positions.get(id);
        if (!at) return;
        const { k } = this.#view;
        this.#view = {
            k,
            x: this.root.clientWidth / 2 - (at.x + SIZE.width / 2) * k,
            y: this.root.clientHeight / 2 - (at.y + SIZE.height / 2) * k,
        };
        this.apply();
    }

    reveal(id) {
        const at = this.#layout?.positions.get(id);
        if (!at) return;
        const { k, x, y } = this.#view;
        const left = at.x * k + x;
        const top = at.y * k + y;
        const inside =
            left >= 0 &&
            top >= 0 &&
            left + SIZE.width * k <= this.root.clientWidth &&
            top + SIZE.height * k <= this.root.clientHeight;
        inside || this.center(id);
    }

    wheel(event) {
        event.preventDefault();
        this.unpeek();
        const box = this.root.getBoundingClientRect();
        if (event.shiftKey) {
            this.#view = { ...this.#view, x: this.#view.x - event.deltaY - event.deltaX };
            return this.apply();
        }
        this.zoom(Math.exp(-event.deltaY * ZOOM.wheel), event.clientX - box.left, event.clientY - box.top);
    }

    jump(event) {
        event.stopPropagation();
        const box = this.mini.getBoundingClientRect();
        const scale = this.miniscale || 1;
        const { k } = this.#view;
        this.#view = {
            k,
            x: this.root.clientWidth / 2 - ((event.clientX - box.left) / scale) * k,
            y: this.root.clientHeight / 2 - ((event.clientY - box.top) / scale) * k,
        };
        this.apply();
    }

    local(event) {
        const box = this.root.getBoundingClientRect();
        return { x: event.clientX - box.left, y: event.clientY - box.top };
    }

    world(point) {
        const { k, x, y } = this.#view;
        return { x: (point.x - x) / k, y: (point.y - y) / k };
    }

    press(event) {
        if (event.button !== 0 || event.target.closest("button, input, .flow-mini")) return;
        this.unpeek();
        const card = event.target.closest(".flow-node");
        const id = card?.dataset.node;
        const boxing = !card && event.shiftKey;
        const group = id && this.#selected.has(id) ? this.selected : id ? [id] : [];
        this.#press = {
            x: event.clientX,
            y: event.clientY,
            id,
            boxing,
            additive: event.shiftKey || event.ctrlKey || event.metaKey,
            start: this.local(event),
            group: new Map(group.map((member) => [member, { ...this.#layout.positions.get(member) }])),
            view: { ...this.#view },
            moved: false,
        };
        this.root.setPointerCapture(event.pointerId);
        document.documentElement.classList.add(DRAGGING);
        this.root.focus({ preventScroll: true });
    }

    move(event) {
        const press = this.#press;
        if (!press) return;
        const dx = event.clientX - press.x;
        const dy = event.clientY - press.y;
        if (!press.moved && Math.hypot(dx, dy) < MOVED) return;
        press.moved = true;
        if (press.boxing) return this.lasso(press, this.local(event));
        this.root.classList.add(press.id ? "moving" : "panning");
        if (!press.id) {
            this.#view = { ...this.#view, x: press.view.x + dx, y: press.view.y + dy };
            return this.apply();
        }
        const { k } = this.#view;
        press.group.forEach((origin, member) => {
            const next = { x: Math.round(origin.x + dx / k), y: Math.round(origin.y + dy / k) };
            this.#layout.positions.set(member, next);
            const card = this.#cards.get(member);
            card && Object.assign(card.style, { left: `${next.x}px`, top: `${next.y}px` });
        });
        cancelAnimationFrame(this.#peek);
        this.#peek = requestAnimationFrame(() => this.wire());
    }

    lasso(press, point) {
        const left = Math.min(press.start.x, point.x);
        const top = Math.min(press.start.y, point.y);
        const width = Math.abs(point.x - press.start.x);
        const height = Math.abs(point.y - press.start.y);
        this.band.hidden = false;
        Object.assign(this.band.style, {
            left: `${left}px`,
            top: `${top}px`,
            width: `${width}px`,
            height: `${height}px`,
        });
        const a = this.world({ x: left, y: top });
        const b = this.world({ x: left + width, y: top + height });
        press.boxed = [...this.#layout.positions.entries()]
            .filter(([id, at]) => this.#nodes.has(id))
            .filter(([, at]) => at.x < b.x && at.x + SIZE.width > a.x && at.y < b.y && at.y + SIZE.height > a.y)
            .map(([id]) => id);
        this.#cards.forEach((card, id) => card.classList.toggle("selected", press.boxed.includes(id)));
    }

    release(event) {
        const press = this.#press;
        this.#press = null;
        document.documentElement.classList.remove(DRAGGING);
        this.root.classList.remove("moving", "panning");
        this.band.hidden = true;
        if (!press) return;
        this.root.hasPointerCapture(event.pointerId) && this.root.releasePointerCapture(event.pointerId);
        if (press.boxing) {
            const boxed = press.boxed ?? [];
            this.select(press.additive ? [...this.#selected, ...boxed] : boxed);
            return boxed.length && this.handlers.pick(boxed[0], false);
        }
        if (press.id && press.moved) {
            const moved = Object.fromEntries([...press.group.keys()].map((id) => [id, this.#layout.positions.get(id)]));
            return this.handlers.moved(moved);
        }
        if (press.moved) return;
        if (!press.id) {
            this.select([]);
            return this.handlers.pick(null);
        }
        if (press.additive) {
            const next = new Set(this.#selected);
            next.has(press.id) ? next.delete(press.id) : next.add(press.id);
            this.select([...next]);
        } else {
            this.select([press.id]);
        }
        this.handlers.pick(press.id);
    }

    open(event) {
        const card = event.target.closest(".flow-node");
        card && this.handlers.open(card.dataset.node);
    }

    menu(event) {
        const card = event.target.closest(".flow-node");
        const edge = event.target.closest(".flow-hit");
        if (card) {
            this.#selected.has(card.dataset.node) || this.select([card.dataset.node]);
            return this.handlers.menu(event, { node: card.dataset.node });
        }
        if (edge) return this.handlers.menu(event, { edge: this.#graph.edges[Number(edge.dataset.edge)] });
        this.handlers.menu(event, {});
    }

    hover(event) {
        const hit = event.target.closest?.(".flow-hit");
        if (!hit) return;
        const edge = this.#graph.edges[Number(hit.dataset.edge)];
        clearTimeout(this.#peek);
        this.#peek = setTimeout(() => this.peek(edge, this.local(event)), PEEK);
    }

    peek(edge, point) {
        const from = this.#nodes.get(edge.from);
        const to = this.#nodes.get(edge.to);
        if (!from || !to || this.#press) return;
        const table = from.table;
        const label = (node) => this.#look.labels?.[node.id] || node.label || node.id;
        this.peeker.replaceChildren(
            h("strong", {}, `${label(from)} → ${label(to)}`),
            h(
                "span",
                {},
                [
                    from.output?.type,
                    table && `${count(table.rows)} rows × ${table.columns.length} columns`,
                    from.output?.value !== undefined && String(from.output.value).slice(0, 60),
                ]
                    .filter(Boolean)
                    .join(" · ") || "not run yet",
            ),
            table?.head?.length > 0 &&
                h(
                    "table",
                    {},
                    h(
                        "thead",
                        {},
                        h(
                            "tr",
                            {},
                            table.columns.slice(0, 6).map((c) => h("th", {}, c.name)),
                        ),
                    ),
                    h(
                        "tbody",
                        {},
                        table.head.slice(0, PEEKED).map((row) =>
                            h(
                                "tr",
                                {},
                                row.slice(0, 6).map((cell) => h("td", {}, cell ?? "NaN")),
                            ),
                        ),
                    ),
                ),
        );
        this.peeker.hidden = false;
        const width = this.root.clientWidth;
        const height = this.peeker.offsetHeight;
        const below = point.y + 14 + height < this.root.clientHeight;
        Object.assign(this.peeker.style, {
            left: `${Math.max(8, Math.min(point.x + 14, width - this.peeker.offsetWidth - 8))}px`,
            top: `${below ? point.y + 14 : Math.max(8, point.y - height - 10)}px`,
        });
    }

    unpeek() {
        clearTimeout(this.#peek);
        this.peeker.hidden = true;
    }

    step(from, arrow) {
        const at = this.#layout.positions.get(from);
        if (!at) return null;
        const graph = this.#graph;
        const along = this.across() ? "y" : "x";
        const forward = arrow.axis === along;
        if (forward) {
            const linked =
                arrow.sign > 0 ? graph.consumers(from) : (graph.into.get(from) ?? []).map((edge) => edge.from);
            if (linked.length) return linked[0];
        }
        const candidates = [...this.#layout.positions.entries()]
            .filter(([id]) => id !== from && this.#nodes.has(id))
            .map(([id, other]) => ({ id, dx: other.x - at.x, dy: other.y - at.y }))
            .filter((other) => Math.sign(other[`d${arrow.axis}`]) === arrow.sign)
            .sort(
                (a, b) =>
                    Math.abs(a[`d${arrow.axis}`]) +
                    2 * Math.abs(a[`d${arrow.axis === "x" ? "y" : "x"}`]) -
                    (Math.abs(b[`d${arrow.axis}`]) + 2 * Math.abs(b[`d${arrow.axis === "x" ? "y" : "x"}`])),
            );
        return candidates[0]?.id ?? null;
    }

    key(event) {
        if (event.target !== this.root) return;
        const picked = this.#look.picked;
        const arrow = ARROWS.get(event.key);
        const mod = event.ctrlKey || event.metaKey;
        if (arrow && mod) {
            event.preventDefault();
            this.#view = {
                ...this.#view,
                [arrow.axis]: this.#view[arrow.axis] - arrow.sign * NUDGE,
            };
            return this.apply();
        }
        if (arrow) {
            event.preventDefault();
            const next = picked ? this.step(picked, arrow) : this.#graph.nodes[0]?.id;
            if (!next) return;
            this.select([next]);
            this.handlers.pick(next);
            return this.reveal(next);
        }
        const keys = {
            "+": () => this.zoomIn(),
            "=": () => this.zoomIn(),
            "-": () => this.zoomOut(),
            0: () => this.fit(),
            1: () => this.whole(),
            Enter: () => picked && this.handlers.open(picked),
            Escape: () => (this.select([]), this.handlers.pick(null)),
            a: () => mod && this.select([...this.#nodes.keys()]),
        };
        if (!keys[event.key]) return;
        if (event.key === "a" && !mod) return;
        if (event.key === "Escape" && !picked && !this.#selected.size) return;
        event.preventDefault();
        event.stopPropagation();
        keys[event.key]();
    }

    export() {
        const layout = this.#layout;
        const graph = this.#graph;
        const style = getComputedStyle(this.root);
        const token = (name) => style.getPropertyValue(name).trim() || "#888";
        const bounds = layout.bounds;
        const escape = (text) => String(text ?? "").replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
        const font = `font-family="${escape(token("--font"))}"`;
        const parts = [
            `<svg xmlns="${SVG}" width="${Math.ceil(bounds.width)}" height="${Math.ceil(bounds.height)}" viewBox="${bounds.x} ${bounds.y} ${bounds.width} ${bounds.height}">`,
            `<rect x="${bounds.x}" y="${bounds.y}" width="${bounds.width}" height="${bounds.height}" fill="${token("--bg")}"/>`,
            ...layout.frames.map(
                (frame) =>
                    `<rect x="${frame.x}" y="${frame.y}" width="${frame.width}" height="${frame.height}" rx="8" fill="${frame.band ? token("--surface") : "none"}" stroke="${token("--line")}"/><text x="${frame.x + 12}" y="${frame.y + 20}" ${font} font-size="12" font-weight="600" fill="${token("--fg-2")}">${escape(frame.title)}</text>`,
            ),
            ...[...this.wires.querySelectorAll("path.flow-wire")].map(
                (path) =>
                    `<path d="${path.getAttribute("d")}" fill="none" stroke="${token("--fg-3")}" stroke-width="1.5"/>`,
            ),
            ...graph.nodes.map((node) => {
                const at = layout.positions.get(node.id);
                const kind = graph.kind(node);
                const stroke = node.error ? token("--bad") : token("--line-strong");
                return [
                    `<rect x="${at.x}" y="${at.y}" width="${SIZE.width}" height="${SIZE.height}" rx="6" fill="${token("--raised")}" stroke="${stroke}"/>`,
                    `<text x="${at.x + 10}" y="${at.y + 18}" ${font} font-size="10" fill="${token("--fg-3")}">${escape(kind.label.toUpperCase())}</text>`,
                    `<text x="${at.x + 10}" y="${at.y + 40}" font-family="${escape(token("--mono"))}" font-size="12" fill="${token("--fg")}">${escape((this.#look.labels?.[node.id] || node.label || node.id).slice(0, 30))}</text>`,
                    `<text x="${at.x + 10}" y="${at.y + 64}" ${font} font-size="11" fill="${token("--fg-2")}">${escape(facts(node))}</text>`,
                ].join("");
            }),
            "</svg>",
        ];
        return parts.join("");
    }
}
