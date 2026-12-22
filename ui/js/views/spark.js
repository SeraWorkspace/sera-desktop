import { h } from "../core/dom.js";
import { catalog } from "../engine/catalog.js";
import { engine } from "../engine/engine.js";

const STILL = "svg *{animation:none!important;transition:none!important}";
const BLEED =
    "html,body{margin:0!important;padding:0!important;height:100%;overflow:hidden;background:transparent!important}" +
    "[id^=spp]{display:block!important;width:100%!important;height:100%!important;box-shadow:none!important;" +
    "border-radius:0!important;background:transparent!important}body>div,svg{width:100%!important;height:100%!important}svg>rect:first-of-type:not([data-idx]){fill:transparent}";
const PLOT =
    /<svg([^>]*?)\swidth="[\d.]+"\sheight="[\d.]+"\sviewBox="[^"]*"\sdata-sp="([-\d.]+),([-\d.]+),([-\d.]+),([-\d.]+)"/;
const INKED = ".sp-xt,.sp-yt,.sp-cb text,svg>text:not([class])";
const SCRIPT = /<script\b[\s\S]*?<\/script>/gi;
const HEADROOM = 0.18;
const FIT = /<svg([^>]*?)\swidth="[\d.]+"\sheight="[\d.]+"/;
const SKETCH = { width: 312, height: 132, tall: 300, matrix: 360, glyph: 360 };
const ROOT = document.documentElement;
const TRIMMED = ":not(defs,style,title,desc,script,rect:first-of-type:not([data-idx]))";
const TRIM = 4;
const DEPTH = /_?3d$/;
const FLAT = new Map([["globe", "choropleth"]]);
const TONES = ["--chart-focus", "--chart-mark", "--chart-pos", "--chart-neg"];
const OPENED = /<svg\b[^>]*>/;
const SIZING = /\s(width|height|viewBox|preserveAspectRatio)="[^"]*"/g;
const MARKS = "svg :is(path,circle,ellipse,polygon,polyline,line,image,rect[data-idx])";
const BARE = ":host{display:block;overflow:hidden}foreignObject{display:none!important}";
const WORDS = /<(text|title|desc|h1)\b[\s\S]*?<\/\1>/g;
const UNLINED = "rect[data-idx]{stroke:none!important}";

export const token = (name) => getComputedStyle(ROOT).getPropertyValue(name).trim();
const rgb = (name) => parseInt(token(name).replace("#", ""), 16);

class Painter {
    #charts = new WeakMap();
    #frames = new Set();
    #seen = new IntersectionObserver((entries) => entries.forEach((entry) => this.seen(entry)));
    #sized = new ResizeObserver((entries) => entries.forEach(({ target }) => this.paint(target)));

    constructor() {
        const repaint = () => this.repaint();
        new MutationObserver(repaint).observe(ROOT, { attributes: true, attributeFilter: ["data-theme", "style"] });
        matchMedia("(prefers-color-scheme: dark)").addEventListener("change", repaint);
    }

    watch(chart) {
        this.#charts.set(chart.frame, chart);
        this.#frames.add(new WeakRef(chart.frame));
        this.#seen.observe(chart.frame);
    }

    seen({ target, isIntersecting }) {
        if (!isIntersecting) return;
        this.#seen.unobserve(target);
        target.dataset.seen = "";
        this.#sized.observe(target);
        this.paint(target);
    }

    paint(frame) {
        const chart = this.#charts.get(frame);
        frame.isConnected && "seen" in frame.dataset && chart?.paint().catch(() => frame.classList.add("failed"));
    }

    repaint() {
        this.#frames.forEach((ref) => {
            const frame = ref.deref();
            frame ? this.paint(frame) : this.#frames.delete(ref);
        });
    }
}

const painter = new Painter();

export class MiniChart {
    #painted = "";

    constructor(chart, label, { sandbox = "" } = {}) {
        this.chart = chart;
        this.frame = this.host(label, sandbox);
        painter.watch(this);
    }

    host(label, sandbox) {
        return h(`iframe.mini-chart.${this.chart}`, { sandbox, title: label, tabIndex: -1 });
    }

    show(html) {
        this.frame.srcdoc = html;
    }

    get element() {
        return this.frame;
    }

    update(patch) {
        Object.assign(this, patch);
        painter.paint(this.frame);
        return this.frame;
    }

    kwargs() {
        return {};
    }

    methods() {
        return [
            ["no_title", {}],
            ["no_legend", {}],
            ["transparent_bg", {}],
        ];
    }

    css() {
        const scheme = getComputedStyle(ROOT).colorScheme;
        const ink = token("--chart-ink");
        return `${STILL}${BLEED}:root{color-scheme:${scheme}}text{font-family:${token("--font")}!important}${INKED}{fill:${ink}!important}`;
    }

    fit(html) {
        return html.replace(FIT, '<svg$1 width="100%" height="100%"');
    }

    async paint() {
        const width = this.frame.clientWidth;
        const height = this.frame.clientHeight;
        if (!width || !height) return;
        const kwargs = this.kwargs(width, height);
        const methods = [...this.methods(), ["inject_css", { css: this.css() }]];
        const key = JSON.stringify([this.chart, kwargs, methods]);
        if (key === this.#painted) return;
        this.#painted = key;
        this.show(await this.draw(key, kwargs, methods));
    }

    async draw(key, kwargs, methods) {
        const html = methods.reduce(
            (page, [name, args]) => engine.apply(page, name, args),
            await engine.render(this.chart, kwargs),
        );
        return this.fit(html).replace(SCRIPT, "");
    }
}

export class Spark extends MiniChart {
    constructor(chart, label, { color = "--chart-mark", colors = [color] } = {}) {
        super(chart, label);
        this.colors = colors;
        this.frame.classList.add("spark");
    }

    methods() {
        return [...super.methods(), ["no_axes", {}], ["no_hover", {}], ["palette", { colors: this.colors.map(rgb) }]];
    }

    fit(html) {
        return html.replace(PLOT, (_, attributes, ...box) => {
            const [x, y, w, h] = box.slice(0, 4).map(Number);
            const top = h * HEADROOM;
            return `<svg${attributes} width="100%" height="100%" preserveAspectRatio="none" viewBox="${x} ${y - top} ${w} ${h + top}"`;
        });
    }
}

export class Bars extends Spark {
    constructor(labels, values, label, options) {
        super("bar", label, options);
        this.labels = labels.map(String);
        this.values = values;
    }

    kwargs() {
        return { labels: this.labels, values: this.values, width: SKETCH.width, height: SKETCH.height };
    }
}

export class Matrix extends MiniChart {
    constructor(names, matrix, label) {
        super("heatmap", label, { sandbox: "allow-same-origin" });
        this.names = names;
        this.matrix = matrix;
        this.frame.addEventListener("load", () => this.trim());
    }

    css() {
        return `${super.css()}.sp-xt{text-anchor:start}`;
    }

    trim() {
        const svg = this.frame.contentDocument?.querySelector("svg");
        const matrix = svg?.getScreenCTM()?.inverse();
        if (!matrix) return;
        const ink = [...svg.children].filter((child) => child.matches(TRIMMED));
        const corners = ink.flatMap((child) => {
            const box = child.getBoundingClientRect();
            return box.width && box.height
                ? [new DOMPoint(box.left, box.top), new DOMPoint(box.right, box.bottom)].map((point) =>
                      point.matrixTransform(matrix),
                  )
                : [];
        });
        if (!corners.length) return;
        const xs = corners.map((point) => point.x);
        const ys = corners.map((point) => point.y);
        const [x, y] = [Math.min(...xs) - TRIM, Math.min(...ys) - TRIM];
        const [w, h] = [Math.max(...xs) + TRIM - x, Math.max(...ys) + TRIM - y];
        svg.setAttribute("viewBox", `${x} ${y} ${w} ${h}`);
        svg.setAttribute("preserveAspectRatio", "xMidYMid meet");
        this.frame.style.aspectRatio = `${w} / ${h}`;
    }

    kwargs() {
        return {
            labels: this.names,
            col_labels: this.names,
            values: this.matrix.flat().map((r) => (r === null ? 0 : Math.round(r * 100) / 100)),
            variant: "correlation",
            width: SKETCH.matrix,
            height: SKETCH.matrix,
        };
    }
}

class Lying extends Spark {
    fit(html) {
        return html.replace(PLOT, (_, attributes, ...box) => {
            const [x, y, w, h] = box.slice(0, 4).map(Number);
            return `<svg${attributes} width="100%" height="100%" preserveAspectRatio="none" viewBox="${x} ${y} ${w} ${h}"`;
        });
    }
}

export class Ranking extends Lying {
    constructor(labels, values, label, options) {
        super("bar", label, options);
        this.frame.classList.add("ranking");
        this.labels = labels.map(String);
        this.values = values;
    }

    kwargs() {
        return {
            labels: this.labels,
            values: this.values,
            orientation: "h",
            width: SKETCH.width,
            height: SKETCH.tall,
        };
    }
}

export class Meter extends Lying {
    constructor(labels, used, label) {
        super("bar", label, { colors: ["--chart-focus", "--chart-mark-soft"] });
        this.frame.classList.add("meter");
        this.labels = labels;
        this.used = used;
    }

    kwargs() {
        return {
            labels: this.labels,
            series: [this.used, this.used.map((share) => 100 - share)],
            series_names: ["Used", "Free"],
            variant: "stacked",
            orientation: "h",
            width: SKETCH.width,
            height: SKETCH.tall,
        };
    }

    css() {
        return `${super.css()}${UNLINED}`;
    }
}

export class Glyph extends MiniChart {
    static #drawn = new Map();

    constructor(family, label) {
        super(FLAT.get(family) ?? family.replace(DEPTH, ""), label);
    }

    host(label) {
        const node = h("span.glyph", { role: "img", "aria-label": label });
        node.attachShadow({ mode: "open" });
        return node;
    }

    show(html) {
        this.frame.shadowRoot.innerHTML = html;
        this.frame.shadowRoot.querySelector(MARKS) && (this.frame.dataset.painted = "");
    }

    kwargs() {
        const entry = catalog.get(this.chart);
        const demo = entry.variant(entry.default).demo.kwargs;
        return { ...demo, width: SKETCH.glyph, height: (SKETCH.glyph * 3) / 4 };
    }

    methods() {
        return [...super.methods(), ["no_axes", {}], ["no_hover", {}], ["palette", { colors: TONES.map(rgb) }]];
    }

    css() {
        return `${super.css()}${BARE}`;
    }

    fit(html) {
        const tag = html.match(OPENED)?.[0];
        if (!tag) throw new Error(`${this.chart} draws no svg`);
        const read = (name) => tag.match(new RegExp(`\\s${name}="([^"]*)"`))?.[1];
        const plot = (read("data-sp") ?? "").split(",").map(Number);
        const view =
            plot.length === 4 && plot.every(Number.isFinite) && plot[2] > 0 && plot[3] > 0
                ? plot.join(" ")
                : (read("viewBox") ?? `0 0 ${read("width")} ${read("height")}`);
        const sized = tag.replace(SIZING, "").replace("<svg", `<svg width="100%" height="100%" viewBox="${view}"`);
        return html.replace(tag, sized).replace(WORDS, "");
    }

    draw(key, kwargs, methods) {
        Glyph.#drawn.has(key) || Glyph.#drawn.set(key, super.draw(key, kwargs, methods));
        return Glyph.#drawn.get(key);
    }
}

export function ranked(rows, label, { color = "--chart-mark", pick = null } = {}) {
    const chart = new Ranking(
        rows.map(([name]) => name),
        rows.map(([, value]) => value),
        label,
        { color },
    );
    chart.element.style.gridRow = `1 / span ${rows.length}`;
    return h(
        pick ? "div.ranked.pickable" : "div.ranked",
        {},
        chart.element,
        rows.flatMap(([name, , shown]) => [
            h("span.label", { title: name, onclick: pick && (() => pick(name)) }, name),
            h("span.n", {}, shown),
        ]),
    );
}

export function histogram(counts, { focus = false } = {}) {
    const labels = counts.map((_, i) => i + 1);
    return new Bars(labels, counts, "Distribution", { color: focus ? "--chart-focus" : "--chart-mark" }).element;
}
