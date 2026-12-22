const DOCTYPE = /^\s*<!doctype/i;
const CHANNELS = /rgba?\(\s*([\d.]+)[,\s]+([\d.]+)[,\s]+([\d.]+)(?:[,\s/]+([\d.]+%?))?\s*\)/;
const SHAPES = "path, rect, circle, ellipse, polygon";
const BACKDROP = ".sp-bg";
const GROUND = /\.sp-bg\s*\{[^}]*?fill:\s*(#[0-9a-f]{3,8})/gi;
const INKED = /<text\b[^>]*?\sfill="(#[0-9a-f]{3,8})"/gi;
const probe = (svg, { x, y }) => Object.assign(svg.createSVGPoint(), { x, y });
const STILL = "*{animation:none!important;transition:none!important}";

export class Color {
    static hex(text) {
        const digits = text.slice(1);
        const full = digits.length < 6 ? [...digits.slice(0, 3)].map((d) => d + d).join("") : digits.slice(0, 6);
        return new Color(...[0, 2, 4].map((at) => parseInt(full.slice(at, at + 2), 16)));
    }

    static parse(text) {
        const found = CHANNELS.exec(text ?? "");
        if (!found) return null;
        const alpha = found[4] === undefined ? 1 : parseFloat(found[4]) / (found[4].endsWith("%") ? 100 : 1);
        return alpha > 0.5 ? new Color(+found[1], +found[2], +found[3]) : null;
    }

    constructor(red, green, blue) {
        this.channels = [red, green, blue];
    }

    get luminance() {
        const [r, g, b] = this.channels.map((value) => {
            const unit = value / 255;
            return unit <= 0.03928 ? unit / 12.92 : ((unit + 0.055) / 1.055) ** 2.4;
        });
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    }

    get chroma() {
        return (Math.max(...this.channels) - Math.min(...this.channels)) / 255;
    }

    get blank() {
        return this.channels.every((value) => value >= 250);
    }

    get neutral() {
        return this.chroma < 0.12 && !this.blank;
    }

    contrast(other) {
        const [light, dark] = [this.luminance, other.luminance].sort((a, b) => b - a);
        return (light + 0.05) / (dark + 0.05);
    }

    get hex() {
        return `#${this.channels.map((value) => Math.round(value).toString(16).padStart(2, "0")).join("")}`;
    }
}

export class Legibility {
    constructor({ minimum = 1.8, inks = ["#1a202c", "#f8fafc"] } = {}) {
        this.minimum = minimum;
        this.inks = inks.map(Color.hex);
    }

    suspect(html) {
        const ground = [...html.matchAll(GROUND)].pop();
        if (!ground) return false;
        const backdrop = Color.hex(ground[1]);
        return [...html.matchAll(INKED)].some(([, fill]) => {
            const color = Color.hex(fill);
            return color.neutral && color.contrast(backdrop) < this.minimum;
        });
    }

    paint(element) {
        return Color.parse(getComputedStyle(element).fill);
    }

    ink(under) {
        return this.inks.reduce((best, ink) => (ink.contrast(under) > best.contrast(under) ? ink : best));
    }

    centre(text) {
        const box = text.getBBox();
        const matrix = text.getCTM();
        const point = new DOMPoint(box.x + box.width / 2, box.y + box.height / 2);
        return matrix ? point.matrixTransform(matrix) : point;
    }

    haloed(text, ground) {
        const { stroke, strokeWidth } = getComputedStyle(text);
        const halo = Color.parse(stroke);
        return Boolean(halo) && parseFloat(strokeWidth) > 0 && halo.contrast(ground) >= this.minimum;
    }

    covered(svg, text, shapes) {
        const point = this.centre(text);
        return shapes.some((shape) => {
            if (!(text.compareDocumentPosition(shape) & Node.DOCUMENT_POSITION_PRECEDING)) return false;
            const { fill, fillOpacity, opacity } = getComputedStyle(shape);
            const solid = fill.startsWith("url") || Boolean(Color.parse(fill));
            if (!solid || parseFloat(fillOpacity) * parseFloat(opacity) < 0.5) return false;
            const matrix = shape.getCTM();
            return shape.isPointInFill(probe(svg, matrix ? point.matrixTransform(matrix.inverse()) : point));
        });
    }

    fixes(svg) {
        const backdrop = svg.querySelector(BACKDROP);
        const ground = backdrop && this.paint(backdrop);
        if (!ground) return [];
        const texts = [...svg.querySelectorAll("text")];
        const faint = texts
            .map((text, index) => ({ text, index, color: this.paint(text) }))
            .filter(({ color }) => color?.neutral && color.contrast(ground) < this.minimum)
            .filter(({ text }) => !this.haloed(text, ground));
        if (!faint.length) return [];
        const shapes = [...svg.querySelectorAll(SHAPES)].filter((shape) => shape !== backdrop);
        const ink = this.ink(ground).hex;
        return faint.filter(({ text }) => !this.covered(svg, text, shapes)).map(({ index }) => ({ index, fill: ink }));
    }

    measure(document) {
        const host = Object.assign(window.document.createElement("div"), { ariaHidden: "true" });
        host.style.cssText = "position:fixed;left:-100000px;top:0;visibility:hidden;pointer-events:none";
        const root = host.attachShadow({ mode: "open" });
        const svgs = [...document.querySelectorAll("svg")];
        const still = Object.assign(window.document.createElement("style"), { textContent: STILL });
        root.append(...[...document.querySelectorAll("style")].map((style) => style.cloneNode(true)), still);
        const copies = svgs.map((svg) => root.appendChild(svg.cloneNode(true)));
        window.document.body.append(host);
        try {
            return copies.map((copy) => this.fixes(copy));
        } finally {
            host.remove();
        }
    }

    apply(html) {
        if (typeof html !== "string" || !html.includes("<text") || !this.suspect(html)) return html;
        try {
            return this.rewrite(html);
        } catch {
            return html;
        }
    }

    rewrite(html) {
        const whole = DOCTYPE.test(html);
        const document = whole
            ? new DOMParser().parseFromString(html, "text/html")
            : Object.assign(window.document.createElement("template"), { innerHTML: html }).content;
        const plans = this.measure(document);
        if (!plans.some((plan) => plan.length)) return html;
        [...document.querySelectorAll("svg")].forEach((svg, at) => {
            const texts = svg.querySelectorAll("text");
            plans[at].forEach(({ index, fill }) => {
                texts[index].setAttribute("fill", fill);
                texts[index].style.removeProperty("fill");
            });
        });
        if (whole) return `<!DOCTYPE html>${document.documentElement.outerHTML}`;
        const holder = window.document.createElement("div");
        holder.append(document);
        return holder.innerHTML;
    }
}

export const legibility = new Legibility();
