import { call, dialog } from "../core/ipc.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { board, COLUMNS } from "./board.js";
import { nest, Pen, sheets, xml } from "../engine/sheets.js";
import { caption, kindOf } from "../engine/tiles.js";
import { toasts } from "../views/toast.js";

const PAGE = { width: 1123, height: 794 };
const MARGIN = 36;
const HEAD = 58;
const FOOT = 34;
const ROW = 52;
const GAP = 10;
const CAPTION = 28;
const WIDE = 1200;
const SVG = "http://www.w3.org/2000/svg";

const TOKENS = {
    bg: "--bg",
    surface: "--surface",
    fg: "--fg",
    fg2: "--fg-2",
    fg3: "--fg-3",
    line: "--line",
    ok: "--ok",
    bad: "--bad",
    accent: "--accent",
    font: "--font",
    mono: "--mono",
};

const STAMP = new Intl.DateTimeFormat("en-GB", { dateStyle: "medium", timeStyle: "short" });

const look = () => {
    const style = getComputedStyle(document.documentElement);
    const read = ([key, name]) => [key, style.getPropertyValue(name).trim()];

    return Object.fromEntries(Object.entries(TOKENS).map(read));
};

const STYLE = (look) => ({
    ":root": {
        "color-scheme": "light dark",
    },
    body: {
        margin: "0",
        background: look.bg,
        color: look.fg,
        "font-family": look.font,
    },
    main: {
        width: `${WIDE}px`,
        margin: "0 auto",
        padding: `${MARGIN}px 0`,
    },
    header: {
        display: "flex",
        "justify-content": "space-between",
        "align-items": "baseline",
        "margin-bottom": "16px",
    },
    h1: {
        margin: "0",
        "font-size": "24px",
        "font-weight": "650",
    },
    ".filters": {
        color: look.fg2,
        "font-size": "13px",
    },
    ".grid": {
        display: "grid",
        "grid-template-columns": `repeat(${COLUMNS}, 1fr)`,
        "grid-auto-rows": `${ROW - GAP}px`,
        gap: `${GAP}px`,
    },
    figure: {
        margin: "0",
        display: "flex",
        "flex-direction": "column",
        background: look.surface,
        border: `1px solid ${look.line}`,
        "border-radius": "10px",
        overflow: "hidden",
    },
    figcaption: {
        height: `${CAPTION}px`,
        "line-height": `${CAPTION}px`,
        padding: "0 14px",
        "font-size": "12px",
        "font-weight": "600",
        color: look.fg2,
    },
    iframe: {
        flex: "1",
        width: "100%",
        border: "0",
    },
    footer: {
        display: "flex",
        "justify-content": "space-between",
        "margin-top": "20px",
        "padding-top": "10px",
        "border-top": `1px solid ${look.line}`,
        "font-size": "12px",
        color: look.fg3,
    },
});

const css = (rules) =>
    Object.entries(rules)
        .map(([selector, declarations]) => {
            const line = ([name, value]) => `  ${name}: ${value};`;
            const lines = Object.entries(declarations).map(line);

            return [`${selector} {`, ...lines, "}"].join("\n");
        })
        .join("\n\n");

class Sheet {
    constructor(top, tiles) {
        this.top = top;
        this.tiles = tiles;
    }
}

class Layout {
    constructor({ width, height }) {
        this.width = width;
        this.height = height;
        this.inner = width - MARGIN * 2;
        this.column = (this.inner + GAP) / COLUMNS;
        this.fit = Math.max(2, Math.floor((height - MARGIN * 2 - HEAD - FOOT + GAP) / ROW));
    }

    sheets(tiles) {
        const sorted = [...tiles].sort((a, b) => a.y - b.y || a.x - b.x);
        const found = [];

        for (const tile of sorted) {
            const last = found.at(-1);
            const bottom = tile.y + Math.min(tile.h, this.fit);

            if (last && bottom <= last.top + this.fit) {
                last.tiles.push(tile);
            } else {
                found.push(new Sheet(tile.y, [tile]));
            }
        }

        return found;
    }

    box(tile, top) {
        const left = Math.round(MARGIN + tile.x * this.column);
        const right = Math.round(MARGIN + (tile.x + tile.w) * this.column - GAP);

        return {
            x: left,
            y: MARGIN + HEAD + (tile.y - top) * ROW,
            width: right - left,
            height: Math.min(tile.h, this.fit) * ROW - GAP,
        };
    }
}

class Facts {
    constructor({ filters, freshness, exported }) {
        this.filters = filters;
        this.freshness = freshness;
        this.exported = exported;
    }

    get asOf() {
        const times = this.freshness.map((d) => d.modified).filter(Number.isFinite);
        const newest = times.length ? STAMP.format(new Date(Math.max(...times))) : "unknown";

        return `Data as of ${newest}`;
    }

    get filtered() {
        if (!this.filters.length) return "No filters";

        const named = ({ column, values }) => `${column}: ${values.join(", ")}`;

        return this.filters.map(named).join(" · ");
    }

    get stamped() {
        return `Exported ${STAMP.format(this.exported)}`;
    }
}

export class Report {
    constructor({ tiles = store.board, filters = store.boardFilter, title } = {}) {
        this.tiles = tiles;
        this.filters = filters;
        this.title = title ?? store.project?.name ?? "Dashboard";
        this.look = look();
        this.columns = new Map();
    }

    get datasets() {
        const used = this.tiles.filter((tile) => !tile.pin).map((tile) => tile.dataset);

        return [...new Set(used)];
    }

    async gather() {
        const named = async (id) => {
            const schema = await call("table.schema", { id }).catch((error) => {
                throw new Error(
                    `the columns of a tile cannot be read, refresh the dashboard: ${error?.message ?? error}`,
                );
            });

            this.columns.set(id, new Set(schema.map((column) => column.name)));
        };

        await Promise.all(this.datasets.map(named));

        const fresh = await call("report.freshness", { ids: this.datasets });

        this.facts = new Facts({
            filters: this.filters,
            freshness: fresh.datasets,
            exported: new Date(),
        });

        return this;
    }

    chart(tile) {
        return board.narrow(tile.chart, this.columns.get(tile.dataset) ?? new Set());
    }

    card(box, paint) {
        const place = `x="${box.x}" y="${box.y}" width="${box.width}" height="${box.height}"`;

        return `<rect ${place} rx="10" ${paint}/>`;
    }

    async tile(tile, box) {
        const pen = new Pen(this.look);
        const style = { size: 12, weight: 600, tone: "fg2" };
        const label = pen.write(box.x + 14, box.y + 19, caption(tile), style);

        const area = {
            x: box.x,
            y: box.y + CAPTION,
            width: box.width,
            height: box.height - CAPTION,
        };

        const id = tile.pin ? "pin" : (tile.chart?.tile ?? "chart");
        const subject = tile.pin ?? this.chart(tile);
        const drawing = await sheets.get(id).draw(area, subject, tile.dataset, this.look);

        const fill = this.card(box, `fill="${this.look.surface}"`);
        const outline = this.card(box, `fill="none" stroke="${this.look.line}"`);

        return fill + label + drawing + outline;
    }

    rule(from, to, y) {
        return `<line x1="${from}" x2="${to}" y1="${y}" y2="${y}" stroke="${this.look.line}"/>`;
    }

    frame(layout, body, at, count) {
        const pen = new Pen(this.look);
        const bottom = layout.height - MARGIN;
        const right = layout.width - MARGIN;
        const rule = bottom - 20;
        const { asOf, filtered, stamped } = this.facts;
        const counter = `${at + 1} / ${count}`;

        const parts = [
            `<rect width="${layout.width}" height="${layout.height}" fill="${this.look.bg}"/>`,
            pen.write(MARGIN, MARGIN + 22, this.title, { size: 22, weight: 650 }),
            pen.write(MARGIN, MARGIN + 42, filtered, { size: 12, tone: "fg2" }),
            pen.write(right, MARGIN + 22, counter, { size: 12, tone: "fg3", anchor: "end" }),
            body,
            this.rule(MARGIN, right, rule),
            pen.write(MARGIN, bottom, `${asOf}  ·  ${filtered}`, { size: 11, tone: "fg2" }),
            pen.write(right, bottom, stamped, { size: 11, tone: "fg3", anchor: "end" }),
        ];

        const size = `width="${layout.width}" height="${layout.height}"`;
        const box = `viewBox="0 0 ${layout.width} ${layout.height}"`;

        return `<svg xmlns="${SVG}" ${size} ${box}>${parts.join("")}</svg>`;
    }

    async pages(size = PAGE) {
        const layout = new Layout(size);
        const found = layout.sheets(this.tiles);
        const drawn = [];

        for (const [at, sheet] of found.entries()) {
            const parts = [];

            for (const tile of sheet.tiles) {
                parts.push(await this.tile(tile, layout.box(tile, sheet.top)));
            }

            drawn.push(this.frame(layout, parts.join(""), at, found.length));
        }

        return drawn;
    }

    async source(tile, width, height) {
        if (tile.pin) return tile.pin.html;

        return kindOf(tile.chart).html(width, height, this.chart(tile), tile.dataset);
    }

    async cell(tile) {
        const column = (WIDE + GAP) / COLUMNS;
        const width = Math.round(tile.w * column - GAP);
        const height = Math.round(tile.h * ROW - GAP - CAPTION);
        const html = await this.source(tile, width, height);

        const columns = `grid-column: ${tile.x + 1} / span ${tile.w}`;
        const rows = `grid-row: ${tile.y + 1} / span ${tile.h}`;
        const place = `${columns}; ${rows}`;

        return [
            `<figure style="${place}">`,
            `<figcaption>${xml(caption(tile))}</figcaption>`,
            `<iframe sandbox="allow-scripts" srcdoc="${xml(html)}"></iframe>`,
            "</figure>",
        ].join("\n");
    }

    async html() {
        const cells = [];

        for (const tile of this.tiles) {
            cells.push(await this.cell(tile));
        }

        const { asOf, filtered, stamped } = this.facts;
        const title = xml(this.title);
        const facts = `<span>${xml(`${asOf} · ${filtered}`)}</span><span>${xml(stamped)}</span>`;

        return [
            "<!DOCTYPE html>",
            `<html lang="en">`,
            "<head>",
            `<meta charset="utf-8">`,
            `<title>${title}</title>`,
            `<style>\n${css(STYLE(this.look))}\n</style>`,
            "</head>",
            "<body>",
            "<main>",
            `<header><h1>${title}</h1><span class="filters">${xml(filtered)}</span></header>`,
            `<section class="grid">\n${cells.join("\n")}\n</section>`,
            `<footer>${facts}</footer>`,
            "</main>",
            "</body>",
            "</html>",
        ].join("\n");
    }
}

const stack = (pages) => {
    const height = pages.length * PAGE.height;
    const placed = pages.map((page, at) => nest(page, { x: 0, y: at * PAGE.height, ...PAGE }));
    const size = `width="${PAGE.width}" height="${height}"`;
    const box = `viewBox="0 0 ${PAGE.width} ${height}"`;

    return `<svg xmlns="${SVG}" ${size} ${box}>${placed.join("")}</svg>`;
};

const raster = async (svg, scale = 2) => {
    const image = new Image();
    image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
    await image.decode();

    const canvas = document.createElement("canvas");
    canvas.width = image.naturalWidth * scale;
    canvas.height = image.naturalHeight * scale;
    canvas.getContext("2d").drawImage(image, 0, 0, canvas.width, canvas.height);

    const url = canvas.toDataURL("image/png");

    return url.slice(url.indexOf(",") + 1);
};

class Format {
    constructor(id, title, extension = id) {
        this.id = id;
        this.title = title;
        this.extension = extension;
    }

    get filter() {
        return { name: this.title, extensions: [this.extension] };
    }
}

class PdfFormat extends Format {
    async write(report, path) {
        return call("report.pdf", { pages: await report.pages(), path });
    }
}

class PngFormat extends Format {
    async write(report, path) {
        const base64 = await raster(stack(await report.pages()));

        return call("export.bytes", { base64, path });
    }
}

class HtmlFormat extends Format {
    async write(report, path) {
        return call("export.text", { text: await report.html(), path });
    }
}

export const formats = new Registry();

[
    new PdfFormat("pdf", "PDF document"),
    new PngFormat("png", "PNG image"),
    new HtmlFormat("html", "Interactive HTML"),
].forEach((format) => formats.register(format));

const extension = (path) => String(path).split(".").pop().toLowerCase();

class Reports {
    format(path) {
        const found = formats.get(extension(path));
        if (!found) throw new Error(`a dashboard is exported as PDF, PNG or HTML, not ${path}`);

        return found;
    }

    async write(path, report = new Report()) {
        if (!report.tiles.length) throw new Error("the dashboard is empty, add a tile before exporting it");

        await report.gather();

        return this.format(path).write(report, path);
    }

    async export() {
        const name = (store.project?.name ?? "dashboard").replace(/\.\w+$/, "");
        const filters = formats.all().map((format) => format.filter);
        const path = await dialog().save({ defaultPath: `${name}.pdf`, filters });
        if (!path) return null;

        try {
            const written = await this.write(path);
            toasts.show(`Exported the dashboard to ${written.path}`);
            return written;
        } catch (error) {
            toasts.show(`Export failed: ${error?.message ?? error}`, "error");
            return null;
        }
    }

    async headless(path, open) {
        const finish = (ok, message) => call("windows.finish", { ok, message: String(message) });

        try {
            await open();
            await board.refresh();

            if (board.lost.length) {
                throw new Error(`these sources could not be refreshed, nothing was exported: ${board.lost.join(", ")}`);
            }

            const written = await this.write(path);
            await finish(true, written.path);
        } catch (error) {
            await finish(false, error?.message ?? error);
        }
    }
}

export const reports = new Reports();
