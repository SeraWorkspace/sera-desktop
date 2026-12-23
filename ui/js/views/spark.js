import { h } from "../core/dom.js";
import { engine } from "../engine/engine.js";
import { glyph } from "./glyph.js";

const STILL = "svg *{animation:none!important;transition:none!important}";
const BLEED =
    "html,body{margin:0!important;padding:0!important;height:100%;overflow:hidden;background:transparent!important}" +
    "[id^=spp]{display:block!important;width:100%!important;height:100%!important;box-shadow:none!important;" +
    "border-radius:0!important;background:transparent!important}body>div,svg{width:100%!important;height:100%!important}svg>rect:first-of-type:not([data-idx]){fill:transparent}";
const INKED = ".sp-xt,.sp-yt,.sp-cb text,svg>text:not([class])";
const SCRIPT = /<script\b[\s\S]*?<\/script>/gi;
const FIT = /<svg([^>]*?)\swidth="[\d.]+"\sheight="[\d.]+"/;
const ROOT = document.documentElement;

export const token = (name) => getComputedStyle(ROOT).getPropertyValue(name).trim();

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

export class Matrix {
    constructor(names, matrix, label) {
        this.element = glyph(
            "matrix",
            {
                rows: names,
                cols: names,
                values: matrix.flat().map((r) => (r === null ? null : Math.round(r * 100) / 100)),
                strength: true,
                format: (r) => (Math.abs(r) < 0.005 ? 0 : r).toFixed(2),
            },
            { label, className: "mini-chart heatmap" },
        );
        this.element.style.maxWidth = `${names.length * 40}px`;
    }
}

export class Meter {
    constructor(labels, used, label) {
        this.label = label;
        this.update({ labels, used });
    }

    update({ labels, used }) {
        this.element = glyph(
            "meter",
            {
                labels,
                values: used,
                limits: used.map(() => 100),
                shown: used.map((share) => `${share} %`),
            },
            { label: this.label, className: "spark meter" },
        );
        return this.element;
    }
}

export function ranked(rows, label, { color = "--chart-mark", pick = null } = {}) {
    const chart = glyph(
        "ranking",
        {
            labels: rows.map(([name]) => String(name)),
            values: rows.map(([, value]) => value),
            shown: rows.map(([, , shown]) => shown),
        },
        { label, tone: color, className: "spark ranking" },
    );
    chart.style.gridRow = `1 / span ${rows.length}`;
    return h(
        pick ? "div.ranked.pickable" : "div.ranked",
        {},
        chart,
        rows.flatMap(([name, , shown]) => [
            h("span.label", { title: name, translate: "no", onclick: pick && (() => pick(name)) }, name),
            h("span.n", {}, shown),
        ]),
    );
}

export function histogram(counts, { focus = false, labels = counts.map((_, i) => `#${i + 1}`) } = {}) {
    return glyph(
        "histogram",
        { labels, values: counts, shown: counts },
        { label: "Distribution", tone: focus ? "--chart-focus" : "--chart-mark", className: "spark" },
    );
}
