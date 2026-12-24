import { Bus } from "../core/bus.js";
import { call } from "../core/ipc.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { methods } from "./methods.js";

const GRID = 8;
const MERGE = 700;
const DEPTH = 100;

function hand(config) {
    const state = { ...config, drag: null, timers: [] };
    const style = document.createElement("style");
    style.textContent =
        "html.sp-craft,html.sp-craft *{user-select:none!important;-webkit-user-select:none!important}html.sp-craft svg *{cursor:pointer}html.sp-craft .sp-craft-movable{cursor:grab}";
    document.head.append(style);
    const svg = () => document.querySelector("svg");
    const tag = () => {
        const cfg = window.__sp_callout__;
        const root = svg();
        if (!cfg || !root) return;
        const note = [...root.children].reverse().find((n) => n.tagName === "g" && n.textContent === cfg.t);
        note?.setAttribute("data-craft", "annotation");
        note?.setAttribute("data-craft-index", String(cfg.i));
    };
    const scale = () => svg()?.getScreenCTM?.()?.a || 1;
    const plot = () => {
        const root = svg();
        const [x = 0, , w = 0] = (root?.getAttribute("data-sp") ?? "").split(",").map(Number);
        const box = root?.getBoundingClientRect();
        const k = scale();
        return box && w ? [box.left + x * k, box.left + (x + w) * k] : box ? [box.left, box.right] : [0, 0];
    };
    const indexOf = (node) => Number(node.getAttribute("data-craft-index") ?? node.getAttribute("data-idx") ?? -1);
    const found = (target) => {
        for (const part of state.parts) {
            const node = target.closest?.(part.selector);
            if (node && svg()?.contains(node)) return { part, node };
        }
        return null;
    };
    const locate = ({ part: id, index }) => {
        const part = state.parts.find((p) => p.id === id);
        if (!part) return null;
        const nodes = [...document.querySelectorAll(part.selector)];
        const area = (n) => {
            const box = n.getBoundingClientRect();
            return box.width * box.height;
        };
        const node = part.indexed
            ? nodes.filter((n) => indexOf(n) === index).sort((a, b) => area(b) - area(a))[0]
            : nodes[0];
        return node ? { part, node } : null;
    };
    const describe = ({ part, node }, follow) => {
        const box = node.getBoundingClientRect();
        const text = node.closest("text") ?? node.querySelector?.("text") ?? node;
        const k = scale();
        parent.postMessage(
            {
                sera: "craft",
                part: part.id,
                index: part.indexed ? indexOf(node) : null,
                label: node.getAttribute("data-lbl") ?? "",
                text: (text.textContent ?? "").trim(),
                color:
                    node.getAttribute("fill") ??
                    node.querySelector?.("rect, path, circle")?.getAttribute("fill") ??
                    text.getAttribute?.("fill") ??
                    "",
                size: Number(text.getAttribute?.("font-size") ?? 0),
                box: [box.left, box.top, box.width, box.height],
                at: [box.left / k, box.width / k],
                within: plot().map((v) => v / k),
                follow,
            },
            "*",
        );
    };
    const apply = () => {
        document.documentElement.classList.toggle("sp-craft", state.on);
        document.querySelectorAll(".sp-craft-movable").forEach((n) => n.classList.remove("sp-craft-movable"));
        state.on &&
            state.parts
                .filter((p) => p.movable)
                .forEach((p) =>
                    document.querySelectorAll(p.selector).forEach((n) => n.classList.add("sp-craft-movable")),
                );
        state.timers.forEach(clearTimeout);
        const picked = state.on && state.selected && locate(state.selected);
        const follow = state.selected && { part: state.selected.part, index: state.selected.index };
        state.timers = picked ? [0, 450, 1100].map((wait) => setTimeout(() => describe(picked, follow), wait)) : [];
        picked || (state.on && follow && parent.postMessage({ sera: "craft-lost", follow }, "*"));
    };
    addEventListener(
        "click",
        (e) => {
            if (!state.on) return;
            e.preventDefault();
            e.stopPropagation();
            if (state.moved) return (state.moved = false);
            const hit = found(e.target);
            hit ? describe(hit) : parent.postMessage({ sera: "craft-lost" }, "*");
        },
        true,
    );
    addEventListener(
        "pointerdown",
        (e) => {
            if (!state.on) return;
            const hit = found(e.target);
            if (!hit?.part.movable) return;
            e.preventDefault();
            e.stopPropagation();
            state.drag = { hit, x: e.clientX, y: e.clientY };
        },
        true,
    );
    addEventListener("pointermove", (e) => {
        if (!state.drag) return;
        const dx = e.clientX - state.drag.x;
        const dy = e.clientY - state.drag.y;
        if (!state.drag.node && Math.hypot(dx, dy) > 3) {
            state.drag.node = true;
            describe(state.drag.hit);
        }
        state.drag.node && parent.postMessage({ sera: "craft-drag", dx, dy }, "*");
    });
    addEventListener("pointerup", (e) => {
        const drag = state.drag;
        state.drag = null;
        if (!drag?.node) return;
        state.moved = true;
        const k = scale();
        parent.postMessage(
            { sera: "craft-drop", dx: (e.clientX - drag.x) / k, dy: (e.clientY - drag.y) / k, shift: e.shiftKey },
            "*",
        );
    });
    addEventListener("keydown", (e) => {
        const mod = e.ctrlKey || e.metaKey;
        if (!state.on || !(/^(Arrow|Escape|Delete|Backspace)/.test(e.key) || (mod && /^[yz]$/i.test(e.key)))) return;
        e.preventDefault();
        parent.postMessage(
            { sera: "craft-key", key: e.key, shift: e.shiftKey, mod: e.ctrlKey || e.metaKey, alt: e.altKey },
            "*",
        );
    });
    addEventListener("message", ({ data }) => {
        if (data?.sera !== "craft-mode") return;
        Object.assign(state, data.config);
        apply();
    });
    const start = () => {
        tag();
        apply();
    };
    document.readyState === "complete" ? setTimeout(start) : addEventListener("load", () => setTimeout(start));
}

export class Part {
    constructor({ id, title, selector, indexed, edits }) {
        this.id = id;
        this.title = title;
        this.selector = selector;
        this.indexed = indexed;
        this.edits = edits;
    }

    get usable() {
        return this.edits.filter((edit) => methods.has(edit.method));
    }

    get movable() {
        return this.usable.some((edit) => edit.gesture === "move");
    }

    param(edit) {
        return methods.get(edit.method)?.params.find((param) => param.name === edit.args[0]) ?? null;
    }

    wire() {
        return { id: this.id, selector: this.selector, indexed: this.indexed, movable: this.movable };
    }
}

export const parts = new Registry();

class Crafter extends Bus {
    #past = [];
    #tab = undefined;
    #future = [];
    #last = { key: "", at: 0 };
    selected = null;
    snap = false;
    drag = null;

    follow() {
        store.on("tab", (key) => {
            key !== this.#tab && this.forget();
            this.#tab = key;
        });
        return this;
    }

    async load() {
        parts.all().length || parts.replace((await call("craft.parts")).map((spec) => new Part(spec)));
        return parts;
    }

    get active() {
        return store.tool === "craft";
    }

    config() {
        return {
            on: this.active,
            parts: parts
                .all()
                .filter((part) => part.usable.length > 0)
                .map((part) => part.wire()),
            selected: this.selected && { part: this.selected.part, index: this.selected.index },
        };
    }

    script() {
        return `<script>(${hand})(${JSON.stringify(this.config())})</script>`;
    }

    send(frame) {
        frame?.contentWindow?.postMessage({ sera: "craft-mode", config: this.config() }, "*");
    }

    get part() {
        return this.selected && parts.get(this.selected.part);
    }

    same(pick) {
        return Boolean(pick && this.selected) && pick.part === this.selected.part && pick.index === this.selected.index;
    }

    report({ follow }, pick) {
        (follow === undefined || this.same(follow)) && this.select(pick);
    }

    select(pick) {
        const same = this.same(pick);
        this.selected = pick;
        this.drag = null;
        this.emit(same ? "box" : "select", this);
    }

    dragging(delta) {
        this.drag = delta;
        this.emit("drag", delta);
    }

    get history() {
        return { undo: this.#past.length > 0, redo: this.#future.length > 0 };
    }

    commit(next, key) {
        const now = Date.now();
        const merged = key && key === this.#last.key && now - this.#last.at < MERGE;
        merged || this.#past.push(store.chart.methods ?? []);
        this.#past.length > DEPTH && this.#past.shift();
        this.#future = [];
        this.#last = { key, at: now };
        store.setChart({ methods: next });
        this.emit("change", this);
    }

    target() {
        return { part: this.selected.part, index: this.selected.index };
    }

    async apply(gesture, value) {
        if (!this.selected) return;
        const next = await call("craft.edit", {
            methods: store.chart.methods ?? [],
            ...this.target(),
            gesture,
            value,
            snap: this.snap ? GRID : 0,
        });
        this.commit(next, gesture === "move" ? "" : `${this.selected.part}:${this.selected.index}:${gesture}`);
    }

    nudge(dx, dy) {
        return this.apply("move", { dx, dy });
    }

    align(side) {
        const { at, within } = this.selected;
        return this.apply("align", { side, at, within });
    }

    call(edit) {
        return (store.chart.methods ?? []).findLast(
            (entry) => entry.name === edit.method && (!this.part.indexed || entry.args?.index === this.selected.index),
        );
    }

    value(edit) {
        return this.call(edit)?.args?.[edit.args[0]];
    }

    touched() {
        return Boolean(
            this.part?.edits.some((edit) => edit.args.some((arg) => this.call(edit)?.args?.[arg] !== undefined)),
        );
    }

    async reset() {
        if (!this.selected) return;
        this.commit(await call("craft.reset", { methods: store.chart.methods ?? [], ...this.target() }), "");
        this.emit("refresh", this);
    }

    key({ key, shift, mod, alt }) {
        const step = shift ? 10 : 1;
        const moves = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
        if (mod && key.toLowerCase() === "z") return shift ? this.redo() : this.undo();
        if (mod && key.toLowerCase() === "y") return this.redo();
        if (alt || mod) return false;
        if (key === "Escape") return this.select(null);
        if (!this.selected) return false;
        if ((key === "Delete" || key === "Backspace") && this.touched()) return this.reset();
        return Boolean(moves[key] && this.part?.movable && this.nudge(...moves[key]));
    }

    travel(from, to) {
        const previous = from.pop();
        if (!previous) return false;
        to.push(store.chart.methods ?? []);
        this.#last = { key: "", at: 0 };
        store.setChart({ methods: previous });
        this.emit("refresh", this);
        return true;
    }

    undo() {
        return this.travel(this.#past, this.#future);
    }

    redo() {
        return this.travel(this.#future, this.#past);
    }

    forget() {
        this.#past = [];
        this.#future = [];
        this.select(null);
    }
}

export const crafter = new Crafter().follow();
