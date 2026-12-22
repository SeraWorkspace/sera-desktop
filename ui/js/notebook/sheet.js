import { escape } from "../core/markdown.js";

export const PAGE = { width: 595, height: 842, margin: 48, foot: 26 };
export const SANS = "Arial, Helvetica, 'Liberation Sans', sans-serif";
export const MONO = "'Courier New', 'Liberation Mono', monospace";

const attributes = (values) =>
    Object.entries(values)
        .filter(([, value]) => value !== undefined && value !== null && value !== "")
        .map(([name, value]) => `${name}="${escape(String(value))}"`)
        .join(" ");

export const tag = (name, values, inner = null) =>
    inner === null ? `<${name} ${attributes(values)}/>` : `<${name} ${attributes(values)}>${inner}</${name}>`;

export class Sheet {
    #pages = [];
    #context = document.createElement("canvas").getContext("2d");

    constructor(title, colors) {
        this.title = title;
        this.colors = colors;
        this.open();
    }

    get left() {
        return PAGE.margin;
    }

    get width() {
        return PAGE.width - 2 * PAGE.margin;
    }

    get bottom() {
        return PAGE.height - PAGE.margin - PAGE.foot;
    }

    get height() {
        return this.bottom - PAGE.margin;
    }

    open() {
        this.items = [];
        this.#pages.push(this.items);
        this.y = PAGE.margin;
    }

    get fresh() {
        return this.y === PAGE.margin;
    }

    room(height) {
        this.y + height > this.bottom && !this.fresh && this.open();
    }

    gap(size) {
        this.fresh || (this.y += size);
    }

    measure(text, font) {
        this.#context.font = font;
        return this.#context.measureText(text).width;
    }

    font(size, weight = 400, family = SANS, style = "normal") {
        return `${style} ${weight} ${size}px ${family}`;
    }

    wrap(text, font, width) {
        return text.split("\n").flatMap((paragraph) => {
            const lines = [];
            let line = "";
            paragraph
                .split(/(\s+)/)
                .filter(Boolean)
                .forEach((word) => {
                    const next = line + word;
                    if (!line || this.measure(next, font) <= width) return (line = next);
                    lines.push(line.trimEnd());
                    line = word.trimStart();
                    while (this.measure(line, font) > width && line.length > 1) {
                        const cut = this.fits(line, font, width);
                        lines.push(line.slice(0, cut));
                        line = line.slice(cut);
                    }
                });
            lines.push(line.trimEnd());
            return lines;
        });
    }

    fits(text, font, width) {
        let at = 1;
        while (at < text.length && this.measure(text.slice(0, at + 1), font) <= width) at++;
        return at;
    }

    clip(text, font, width) {
        if (this.measure(text, font) <= width) return text;
        return `${text.slice(0, Math.max(1, this.fits(`${text}…`, font, width) - 1))}…`;
    }

    write(text, { size = 10.5, weight = 400, family = SANS, style = "normal", color, indent = 0, lead = 1.45 } = {}) {
        const font = this.font(size, weight, family, style);
        const height = size * lead;
        this.wrap(text, font, this.width - indent).forEach((line) => {
            this.room(height);
            this.items.push(
                tag(
                    "text",
                    {
                        x: this.left + indent,
                        y: this.y + size,
                        "font-family": family,
                        "font-size": size,
                        "font-weight": weight,
                        "font-style": style,
                        fill: color ?? this.colors.fg,
                        "xml:space": "preserve",
                    },
                    escape(line),
                ),
            );
            this.y += height;
        });
    }

    band(lines, { size = 8.5, lead = 1.5, fill, edge, draw }) {
        const height = size * lead;
        const pad = 6;
        let start = null;
        const close = () => {
            if (!start) return;
            const box = { x: this.left, y: start.y - pad, width: this.width, height: this.y - start.y + 2 * pad };
            const marks = [tag("rect", { ...box, rx: 3, fill, stroke: this.colors.line, "stroke-width": 0.6 })];
            edge && marks.push(tag("rect", { x: box.x, y: box.y, width: 2.5, height: box.height, fill: edge }));
            this.items.splice(start.at, 0, ...marks);
            this.y += pad;
            start = null;
        };
        lines.forEach((line) => {
            if (this.y + height + pad > this.bottom && !this.fresh) {
                close();
                this.open();
            }
            if (!start) {
                this.y += pad;
                start = { at: this.items.length, y: this.y };
            }
            this.items.push(draw(line, this.y + size * 1.05));
            this.y += height;
        });
        close();
    }

    rule(color = this.colors.line) {
        this.room(8);
        this.items.push(
            tag("line", { x1: this.left, x2: this.left + this.width, y1: this.y + 4, y2: this.y + 4, stroke: color }),
        );
        this.y += 8;
    }

    picture(src, width, height) {
        const scale = Math.min(1, this.width / width, this.height / height);
        const [w, h] = [width * scale, height * scale];
        this.room(h);
        this.items.push(
            tag("image", { href: src, x: this.left + (this.width - w) / 2, y: this.y, width: w, height: h }),
        );
        this.y += h;
    }

    pages() {
        const total = this.#pages.length;
        const foot = (at) =>
            tag(
                "text",
                {
                    x: PAGE.width / 2,
                    y: PAGE.height - PAGE.margin / 2,
                    "text-anchor": "middle",
                    "font-family": SANS,
                    "font-size": 8,
                    fill: this.colors.faint,
                },
                escape(`${this.title} · ${at + 1} / ${total}`),
            );
        return this.#pages.map(
            (items, at) =>
                `<svg xmlns="http://www.w3.org/2000/svg" width="${PAGE.width}" height="${PAGE.height}" viewBox="0 0 ${PAGE.width} ${PAGE.height}">${tag("rect", { width: PAGE.width, height: PAGE.height, fill: "#ffffff" })}${items.join("")}${foot(at)}</svg>`,
        );
    }
}
