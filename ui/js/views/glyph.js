import { h } from "../core/dom.js";
import { Registry } from "../core/registry.js";
import { engine } from "../engine/engine.js";
import { View } from "./view.js";

const ROOT = document.documentElement;
const STEP = 16;
const KEPT = 600;
const PICKED = "[data-idx]";
const SVG = /<svg\b[\s\S]*<\/svg>/;
const STYLES = /<style\b[^>]*>[\s\S]*?<\/style>/g;
const STRIPPED = /<(script|title|desc)\b[\s\S]*?<\/\1>/gi;
const OPENING = /<svg\b[^>]*>/;
const SIZING = /\s(width|height|viewBox|preserveAspectRatio)="[^"]*"/g;
const PLOT = /\sdata-sp="([-\d.]+),([-\d.]+),([-\d.]+),([-\d.]+)"/;
const RECT = /<rect\b[^>]*\bdata-idx="[^"]*"[^>]*>/g;
const LINE = /<line\b[^>]*>/g;
const BARE =
    "svg{display:block;width:100%;height:100%;overflow:hidden}" +
    "svg *{animation:none!important;transition:none!important}" +
    "svg>rect:first-of-type:not([data-idx]){fill:transparent!important}" +
    "polyline,path,line{vector-effect:non-scaling-stroke}" +
    "text{font-family:var(--mono)!important;font-weight:500!important}" +
    "[data-idx]{pointer-events:auto!important}[data-idx]:hover{filter:none!important;transform:none!important}";
const POINTER = `${PICKED}{pointer-events:auto!important;cursor:pointer}${PICKED}:hover{opacity:.8}`;
const QUIET = [
    ["no_axes", {}],
    ["no_grid", {}],
    ["no_title", {}],
    ["no_legend", {}],
    ["transparent_bg", {}],
    ["no_hover", {}],
];

const attribute = (tag, name) => Number(tag.match(new RegExp(`\\s${name}="([-\\d.]+)"`))?.[1]);
const bucket = (size) => Math.max(STEP, Math.ceil(size / STEP) * STEP);

function hash(text) {
    let value = 2166136261;
    for (let i = 0; i < text.length; i++) value = Math.imul(value ^ text.charCodeAt(i), 16777619);
    return (value >>> 0).toString(36);
}

function union(boxes) {
    const real = boxes.filter(([, , w, h]) => Number.isFinite(w) && Number.isFinite(h));
    if (!real.length) return null;
    const left = Math.min(...real.map(([x]) => x));
    const top = Math.min(...real.map(([, y]) => y));
    const right = Math.max(...real.map(([x, , w]) => x + w));
    const bottom = Math.max(...real.map(([, y, , h]) => y + h));
    return [left, top, right - left, bottom - top];
}

function rects(svg) {
    return (svg.match(RECT) ?? []).map((tag) => {
        const [x, y, w, h] = ["x", "y", "width", "height"].map((name) => attribute(tag, name));
        return [Math.min(x, x + w), Math.min(y, y + h), Math.abs(w), Math.abs(h)];
    });
}

function lines(svg) {
    return (svg.match(LINE) ?? []).map((tag) => {
        const [x1, y1, x2, y2] = ["x1", "y1", "x2", "y2"].map((name) => attribute(tag, name));
        return [Math.min(x1, x2), Math.min(y1, y2), Math.abs(x2 - x1), Math.abs(y2 - y1)];
    });
}

class Tones {
    #probe = null;

    rgb(name) {
        this.#probe ??= document.body.appendChild(h("span", { hidden: true, "aria-hidden": "true" }));
        this.#probe.style.color = `var(${name})`;
        const [r, g, b] = getComputedStyle(this.#probe)
            .color.match(/\d+(\.\d+)?/g)
            .map(Number);
        return Math.max(1, (Math.round(r) << 16) | (Math.round(g) << 8) | Math.round(b));
    }

    mix(from, to, share) {
        return [16, 8, 0].reduce((color, shift) => {
            const a = (from >> shift) & 255;
            const b = (to >> shift) & 255;
            return color | (Math.round(a + (b - a) * share) << shift);
        }, 0);
    }

    read(names) {
        return Object.fromEntries(names.map((name) => [name, this.rgb(name)]));
    }
}

const tones = new Tones();

export class GlyphKind {
    constructor(id, family, { aspect = "none", tones: names = ["--chart-mark"] } = {}) {
        this.id = id;
        this.family = family;
        this.aspect = aspect;
        this.tones = names;
    }

    sketch(width, height) {
        return { width: width + 96, height: height + 96 };
    }

    kwargs(data, size) {
        return { labels: data.labels.map(String), values: data.values, ...size };
    }

    methods(data, colors, tone) {
        return [...QUIET, ["palette", { colors: [colors[tone] ?? colors[this.tones[0]]] }]];
    }

    box(svg) {
        const plot = svg.match(OPENING)?.[0].match(PLOT);
        const box = plot ? plot.slice(1, 5).map(Number) : union(rects(svg));
        return box && box[2] > 0 && box[3] > 0 ? box : null;
    }

    describe(data, index) {
        return `${data.labels[index]}: ${data.shown?.[index] ?? data.values[index]}`;
    }
}

class Columns extends GlyphKind {
    constructor(id) {
        super(id, "bar", { tones: ["--chart-mark", "--chart-focus"] });
    }
}

class Rows extends GlyphKind {
    constructor(id) {
        super(id, "bar", { tones: ["--chart-mark-soft", "--chart-mark"] });
    }

    kwargs(data, size) {
        return { ...super.kwargs(data, size), orientation: "h" };
    }
}

class Meter extends GlyphKind {
    constructor(id) {
        super(id, "bullet", { tones: ["--chart-focus", "--chart-mark-soft"] });
    }

    sketch(width, height) {
        return { width: width + 160, height: Math.max(80, height + 60) };
    }

    kwargs(data, size) {
        return { labels: data.labels, values: data.values, max_vals: data.limits, variant: "minimal", ...size };
    }

    methods(data, colors, tone) {
        const track = `#${colors["--chart-mark-soft"].toString(16).padStart(6, "0")}`;
        return [
            ...super.methods(data, colors, tone),
            [
                "inject_css",
                { css: `line{stroke:${track}!important;stroke-width:40px!important;vector-effect:none!important}` },
            ],
        ];
    }

    box(svg) {
        return union([...rects(svg), ...lines(svg)]);
    }
}

class Matrix extends GlyphKind {
    constructor(id) {
        super(id, "heatmap", { aspect: "xMidYMid meet", tones: ["--chart-focus", "--surface"] });
    }

    sketch(width, height) {
        return { width: width + 124, height: height + 140 };
    }

    kwargs(data, size, colors) {
        const low = colors["--surface"];
        const high = colors["--chart-focus"];
        return {
            labels: data.rows.map(String),
            col_labels: data.cols.map(String),
            values: data.values.map((value) => (data.strength ? Math.abs(value ?? 0) : (value ?? 0))),
            variant: "annotated",
            color_low: low,
            color_mid: tones.mix(low, high, 0.5),
            color_high: high,
            colorbar_position: "bottom",
            ...size,
        };
    }

    methods() {
        return [...QUIET, ["inject_css", { css: "rect[data-idx]{stroke:var(--surface)!important;stroke-width:1px}" }]];
    }

    box(svg) {
        return union(rects(svg));
    }

    describe(data, index) {
        const columns = data.cols.length;
        const value = data.values[index];
        const row = data.rows[Math.floor(index / columns)];
        const column = data.cols[index % columns];
        return `${row} × ${column}: ${value === null ? "n/a" : (data.format ?? String)(value)}`;
    }
}

export const glyphs = new Registry();
glyphs.register(new Columns("histogram"));
glyphs.register(new Rows("ranking"));
glyphs.register(new Meter("meter"));
glyphs.register(new Matrix("matrix"));

class Drawings {
    #drawn = new Map();
    #recent = new Map();

    key(kind, data, tone, size) {
        const colors = tones.read([...new Set([...kind.tones, tone])]);
        const stem = [kind.id, hash(JSON.stringify(data)), tone, Object.values(colors).join(".")].join("|");
        return { stem, full: size ? `${stem}|${size.width}x${size.height}` : null, colors };
    }

    latest(stem) {
        return this.#drawn.get(this.#recent.get(stem));
    }

    async draw(kind, data, tone, size) {
        const { stem, full, colors } = this.key(kind, data, tone, size);
        this.#recent.set(stem, full);
        if (!this.#drawn.has(full)) {
            this.#drawn.set(full, this.render(kind, data, tone, size, colors));
            this.#drawn.size > KEPT && this.#drawn.delete(this.#drawn.keys().next().value);
        }
        return this.#drawn.get(full);
    }

    async render(kind, data, tone, size, colors) {
        const sketch = kind.sketch(size.width, size.height);
        const page = kind
            .methods(data, colors, tone)
            .reduce(
                (html, [name, args]) => engine.apply(html, name, args),
                await engine.render(kind.family, kind.kwargs(data, sketch, colors)),
            );
        const svg = page.match(SVG)?.[0].replace(STRIPPED, "");
        const box = svg && kind.box(svg);
        if (!box) throw new Error(`${kind.family} drew nothing to show`);
        const opening = svg
            .match(OPENING)[0]
            .replace(SIZING, "")
            .replace("<svg", `<svg viewBox="${box.join(" ")}" preserveAspectRatio="${kind.aspect}"`);
        return `${(page.match(STYLES) ?? []).join("")}<style>${BARE}</style>${svg.replace(OPENING, opening)}`;
    }
}

const drawings = new Drawings();

class Painter {
    #glyphs = new WeakMap();
    #hosts = new Set();
    #seen = new IntersectionObserver((entries) => entries.forEach((entry) => this.seen(entry)));
    #sized = new ResizeObserver((entries) => entries.forEach(({ target }) => this.paint(target)));

    constructor() {
        const repaint = () => this.repaint();
        new MutationObserver(repaint).observe(ROOT, { attributes: true, attributeFilter: ["data-theme", "style"] });
        matchMedia("(prefers-color-scheme: dark)").addEventListener("change", repaint);
    }

    watch(glyph) {
        this.#glyphs.set(glyph.root, glyph);
        this.#hosts.add(new WeakRef(glyph.root));
        this.#seen.observe(glyph.root);
    }

    seen({ target, isIntersecting }) {
        if (!isIntersecting) return;
        this.#seen.unobserve(target);
        this.#sized.observe(target);
        this.paint(target);
    }

    paint(host) {
        host.isConnected ? this.#glyphs.get(host)?.render() : this.#sized.unobserve(host);
    }

    repaint() {
        this.#hosts.forEach((ref) => {
            const host = ref.deref();
            host?.isConnected ? this.paint(host) : this.#hosts.delete(ref);
        });
    }
}

const painter = new Painter();

export class Glyph extends View {
    #shown = "";

    constructor(kind, data, { label = "", tone = null, pick = null, className = "" } = {}) {
        super(h(`span.glyph.${kind}`, { role: "img", "aria-label": label, className: `glyph ${kind} ${className}` }));
        this.kind = glyphs.get(kind);
        this.data = data;
        this.tone = tone ?? this.kind.tones[0];
        this.pick = pick;
        this.shadow = this.root.attachShadow({ mode: "open" });
        this.shadow.addEventListener("pointerover", (event) => this.hover(event));
        pick && this.shadow.addEventListener("click", (event) => this.choose(event));
        this.show(drawings.latest(drawings.key(this.kind, data, this.tone).stem));
        painter.watch(this);
    }

    get element() {
        return this.root;
    }

    index(event) {
        const mark = event.target.closest?.(PICKED);
        return mark ? Number(mark.dataset.idx) : null;
    }

    hover(event) {
        const index = this.index(event);
        this.root.title = index === null ? "" : this.kind.describe(this.data, index);
    }

    choose(event) {
        const index = this.index(event);
        index === null || (event.stopPropagation(), this.pick(index));
    }

    async show(drawing) {
        if (!drawing) return;
        const html = await drawing.catch(() => null);
        this.root.classList.toggle("failed", !html);
        if (!html || html === this.#shown) return;
        this.#shown = html;
        this.shadow.innerHTML = this.pick ? `${html}<style>${POINTER}</style>` : html;
        this.root.dataset.drawn = "";
    }

    render() {
        const { width, height } = this.root.getBoundingClientRect();
        if (!width || !height) return;
        const size = { width: bucket(width), height: bucket(height) };
        this.show(drawings.draw(this.kind, this.data, this.tone, size));
    }
}

export const glyph = (kind, data, options) => new Glyph(kind, data, options).element;
