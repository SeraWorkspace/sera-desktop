import { Registry } from "../core/registry.js";
import { Capture } from "./capture.js";
import { draw } from "./families.js";
import { number, tiles } from "./tiles.js";

const EXPORTING = { exporting: true };
const LINE = 18;
const CHAR = 0.55;

export const xml = (text) =>
    String(text ?? "")
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
        .replace(/"/g, "&quot;");

export function text({ x, y, size = 13, weight = 400, fill, anchor = "start", family }, content) {
    const attributes = [
        `x="${x}"`,
        `y="${y}"`,
        `font-size="${size}"`,
        `font-weight="${weight}"`,
        `fill="${fill}"`,
        `text-anchor="${anchor}"`,
        `font-family="${xml(family)}"`,
    ];

    return `<text ${attributes.join(" ")}>${xml(content)}</text>`;
}

export class Pen {
    constructor(look) {
        this.look = look;
    }

    write(x, y, content, style = {}) {
        const { size = 13, weight = 400, tone = "fg", anchor = "start", mono = false } = style;
        const family = mono ? this.look.mono : this.look.font;

        return text({ x, y, size, weight, anchor, family, fill: this.look[tone] }, content);
    }
}

function viewBox(root, width, height) {
    const given = root.match(/viewBox="([^"]+)"/)?.[1];
    if (given) return given;

    const sized = (name, fallback) => {
        const found = root.match(new RegExp(`\\s${name}="([\\d.]+)`));
        return Number(found?.[1]) || fallback;
    };

    return `0 0 ${sized("width", width)} ${sized("height", height)}`;
}

export function nest(drawing, { x, y, width, height }) {
    const start = drawing.indexOf("<svg");
    const open = drawing.indexOf(">", start);
    const close = drawing.lastIndexOf("</svg>");
    if (start < 0 || open < 0 || close < 0) return "";

    const box = viewBox(drawing.slice(start, open), width, height);
    const inner = drawing.slice(open + 1, close);
    const place = `x="${x}" y="${y}" width="${width}" height="${height}"`;

    return `<svg ${place} viewBox="${box}">${inner}</svg>`;
}

const pairs = (tag) => {
    const numbers = (tag.match(/\bpoints="([^"]+)"/)?.[1] ?? "")
        .trim()
        .split(/[\s,]+/)
        .map(Number);

    const found = [];

    for (let at = 0; at + 1 < numbers.length; at += 2) {
        const [x, y] = [numbers[at], numbers[at + 1]];
        if (Number.isFinite(x) && Number.isFinite(y)) found.push([x, y]);
    }

    return found;
};

export function trace(drawing, { x, y, width, height }, stroke) {
    const lines = [...drawing.matchAll(/<polyline\b[^>]*>/g)].map(([tag]) => pairs(tag));
    const all = lines.flat();
    if (!all.length) return "";

    const xs = all.map(([px]) => px);
    const ys = all.map(([, py]) => py);
    const [left, right] = [Math.min(...xs), Math.max(...xs)];
    const [top, bottom] = [Math.min(...ys), Math.max(...ys)];
    const pad = 6;

    const scale = (px, py) => {
        const sx = x + pad + ((px - left) / (right - left || 1)) * (width - pad * 2);
        const sy = y + pad + ((py - top) / (bottom - top || 1)) * (height - pad * 2);
        return `${sx.toFixed(1)},${sy.toFixed(1)}`;
    };

    const paint = `fill="none" stroke="${stroke}" stroke-width="1.6" stroke-linejoin="round"`;

    return lines
        .filter((line) => line.length > 1)
        .map((line) => line.map(([px, py]) => scale(px, py)).join(" "))
        .map((points) => `<polyline points="${points}" ${paint}/>`)
        .join("");
}

const HEADINGS = new Map([
    ["#", { size: 18, weight: 650 }],
    ["##", { size: 15, weight: 650 }],
    ["###", { size: 13, weight: 650 }],
]);

const BODY = { size: 13, weight: 400 };

function wrapped(paragraph, width, size) {
    const most = Math.max(8, Math.floor(width / (size * CHAR)));
    const lines = [];
    let line = "";

    for (const word of paragraph.split(/\s+/).filter(Boolean)) {
        const next = line ? `${line} ${word}` : word;

        if (next.length > most && line) {
            lines.push(line);
            line = word;
        } else {
            line = next;
        }
    }

    lines.push(line);

    return lines;
}

function blocks(source) {
    const block = (raw) => {
        const [, marks = "", rest = raw] = raw.match(/^(#{1,3})\s+(.*)$/) ?? [];
        const style = HEADINGS.get(marks) ?? BODY;
        const plain = rest.replace(/^\s*[-+*]\s+/, "• ").replace(/[*_`>]/g, "");

        return { plain, style };
    };

    return String(source ?? "")
        .split(/\n/)
        .map(block);
}

class Sheet {
    constructor(id) {
        this.id = id;
    }

    async draw() {
        return "";
    }
}

class ChartSheet extends Sheet {
    async capture(box, chart, dataset, look) {
        const html = await draw(box.width, box.height, chart, dataset, EXPORTING);

        const capture = new Capture(html, {
            width: box.width,
            height: box.height,
            scale: 2,
            format: "pdf",
            background: look.surface,
        });

        return capture.run();
    }

    async draw(box, chart, dataset, look) {
        return nest(await this.capture(box, chart, dataset, look), box);
    }
}

class KpiSheet extends Sheet {
    delta(found, chart) {
        const change = found.change?.[0];
        if (!Number.isFinite(change)) return null;

        const [now, before] = found.periods ?? [];
        const rising = change >= 0;
        const arrow = rising ? "▲" : "▼";

        return {
            tone: rising ? "ok" : "bad",
            words: `${arrow} ${Math.abs(change * 100).toFixed(1)} %  ${now} vs ${before}`,
        };
    }

    async draw(box, chart, dataset, look) {
        const pen = new Pen(look);
        const kind = tiles.get("kpi");
        const found = await kind.figure(chart, dataset);
        const [current] = found.current ?? [];
        const shown = chart.date ? current : found.value[0];
        const value = number(Number.isFinite(shown) ? shown : null);

        const parts = [pen.write(box.x + 16, box.y + 44, value, { size: 34, weight: 650 })];

        const delta = this.delta(found, chart);

        if (delta) {
            const style = { size: 12, weight: 600, tone: delta.tone };
            parts.push(pen.write(box.x + 16, box.y + 66, delta.words, style));
        }

        const room = Math.round(box.height * 0.42);

        if (chart.date && room >= 40) {
            const top = box.y + box.height - room;
            const spark = { x: box.x + 10, y: top, width: box.width - 20, height: room - 10 };
            const sheet = sheets.get("chart");
            const drawing = await sheet.capture(spark, kind.spark(chart), dataset, look);

            parts.push(trace(drawing, spark, look.accent));
        }

        return parts.join("");
    }
}

class TableSheet extends Sheet {
    async draw(box, chart, dataset, look) {
        const pen = new Pen(look);
        const { rows, total } = await tiles.get("table").rows(chart, dataset);
        const fit = Math.max(1, Math.floor((box.height - 28) / LINE));
        const left = box.x + 16;
        const right = box.x + box.width - 16;
        const middle = box.x + box.width * 0.62;
        const small = { size: 11, tone: "fg3" };

        const head = [
            pen.write(left, box.y + 18, chart.labels, small),
            pen.write(middle, box.y + 18, chart.values, { ...small, anchor: "end" }),
            pen.write(right, box.y + 18, "Share", { ...small, anchor: "end" }),
        ];

        const body = rows.slice(0, fit).flatMap(([label, value], at) => {
            const y = box.y + 40 + at * LINE;
            const share = total ? `${((value / total) * 100).toFixed(1)} %` : "—";

            return [
                pen.write(left, y, label, { size: 12 }),
                pen.write(middle, y, number(value), { size: 12, anchor: "end", mono: true }),
                pen.write(right, y, share, { size: 12, anchor: "end", mono: true, tone: "fg2" }),
            ];
        });

        return [...head, ...body].join("");
    }
}

class TextSheet extends Sheet {
    async draw(box, chart, _dataset, look) {
        const pen = new Pen(look);
        const bottom = box.y + box.height - 10;
        const parts = [];
        let y = box.y + 6;

        for (const { plain, style } of blocks(chart.text)) {
            for (const line of wrapped(plain, box.width - 32, style.size)) {
                y += Math.round(style.size * 1.5);
                if (y > bottom) return parts.join("");

                parts.push(pen.write(box.x + 16, y, line, style));
            }
        }

        return parts.join("");
    }
}

class PinSheet extends Sheet {
    async draw(box, pin, _dataset, look) {
        const capture = new Capture(pin.html, {
            width: box.width,
            height: box.height,
            scale: 2,
            format: "pdf",
            background: look.surface,
        });

        return nest(await capture.run(), box);
    }
}

export const sheets = new Registry();

[
    new ChartSheet("chart"),
    new KpiSheet("kpi"),
    new TableSheet("table"),
    new TextSheet("text"),
    new PinSheet("pin"),
].forEach((sheet) => sheets.register(sheet));
