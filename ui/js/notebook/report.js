import { Registry } from "../core/registry.js";
import { escape, markdown } from "../core/markdown.js";
import { Capture } from "../engine/capture.js";
import { grammars } from "../engine/syntax.js";
import { chart } from "./charts.js";
import { MONO, SANS, Sheet, tag } from "./sheet.js";
import { TABLE } from "./table.js";

const ANSI = /\x1b\[[0-9;]*[A-Za-z]/g;
const LIGHT = ':root[data-theme="light"]';
const ROWS = 25;
const COLUMNS = 8;
const CHART = { width: 960, height: 560 };

const text = (value) => [value ?? ""].flat().join("");
const clean = (value) => text(value).replace(ANSI, "").replace(/\n$/, "");
const base64 = (value) => {
    const bytes = new TextEncoder().encode(value);
    let binary = "";
    for (let at = 0; at < bytes.length; at += 0x8000) binary += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
    return btoa(binary);
};
const shown = (value) => (value === null || value === undefined ? "" : String(value));

export const CHOICES = new Map([
    [
        "code",
        [
            ["all", "Code and output"],
            ["output", "Output only"],
            ["code", "Code only"],
            ["hidden", "Hidden"],
        ],
    ],
    [
        "markdown",
        [
            ["all", "Shown"],
            ["hidden", "Hidden"],
        ],
    ],
]);

const SHOWS = new Map([
    ["all", [true, true]],
    ["output", [false, true]],
    ["code", [true, false]],
    ["hidden", [false, false]],
]);

const COLORS = [
    ["fg", "--fg"],
    ["muted", "--fg-2"],
    ["faint", "--fg-3"],
    ["line", "--line"],
    ["code", "--code-bg"],
    ["bad", "--bad"],
    ["warn", "--warn"],
    ["keyword", "--code-keyword"],
    ["string", "--code-string"],
    ["number", "--code-number"],
    ["comment", "--code-comment"],
    ["call", "--code-call"],
    ["builtin", "--code-builtin"],
    ["decorator", "--code-decorator"],
];

export function palette() {
    const rule = [...document.styleSheets]
        .flatMap((sheet) => {
            try {
                return [...sheet.cssRules];
            } catch {
                return [];
            }
        })
        .find((rule) => rule.selectorText === LIGHT);
    return Object.fromEntries(
        COLORS.map(([key, name]) => [key, rule?.style.getPropertyValue(name).trim() || "#1d1d1f"]),
    );
}

export function choice(cell, settings) {
    return cell.metadata?.sera?.report ?? (cell.cell_type === "code" && !settings.code ? "output" : "all");
}

const RICH = [
    [TABLE, (value) => ({ kind: "table", columns: value.columns ?? [], rows: value.rows ?? [], total: value.total })],
    ["image/png", (value) => ({ kind: "image", src: `data:image/png;base64,${text(value).trim()}` })],
    ["image/jpeg", (value) => ({ kind: "image", src: `data:image/jpeg;base64,${text(value).trim()}` })],
    ["image/svg+xml", (value) => ({ kind: "image", src: `data:image/svg+xml;base64,${base64(text(value))}` })],
    [
        "text/html",
        (value, output) => ({
            kind: "html",
            html: text(value),
            chart: Boolean(chart(output)),
            plain: clean(output.data["text/plain"]),
        }),
    ],
    ["text/markdown", (value) => ({ kind: "markdown", html: markdown(text(value)) })],
    ["text/plain", (value) => ({ kind: "text", text: clean(value), tone: "result" })],
];

const rich = (output) => {
    const found = RICH.find(([mime]) => mime in (output.data ?? {}));
    return found ? [found[1](output.data[found[0]], output)] : [];
};

const OUTPUTS = new Map([
    ["stream", (output) => [{ kind: "text", text: clean(output.text), tone: output.name }]],
    ["display_data", rich],
    ["execute_result", rich],
    [
        "error",
        (output) => [
            {
                kind: "text",
                text: clean(
                    output.traceback?.length ? output.traceback.join("\n") : `${output.ename}: ${output.evalue}`,
                ),
                tone: "error",
            },
        ],
    ],
]);

export function blocks(cells, settings, title = "") {
    const found = cells.flatMap((cell) => {
        const [code, output] = SHOWS.get(choice(cell, settings)) ?? SHOWS.get("all");
        const source = text(cell.source);
        if (cell.cell_type !== "code")
            return code && source.trim() ? [{ kind: "markdown", html: markdown(source) }] : [];
        return [
            ...(code && source.trim() ? [{ kind: "code", code: source, count: cell.execution_count }] : []),
            ...(output ? (cell.outputs ?? []).flatMap((out) => OUTPUTS.get(out.output_type)?.(out) ?? []) : []),
        ];
    });
    const lead = `<h1>${escape(title)}</h1>`;
    const [head] = found;
    if (head?.kind === "markdown" && head.html.startsWith(lead)) head.html = head.html.slice(lead.length).trim();
    return found.filter((block) => block.kind !== "markdown" || block.html);
}

const lines = (code) =>
    grammars
        .get("python")
        .tokens(code)
        .reduce(
            (rows, [kind, piece]) => {
                piece.split("\n").forEach((part, at) => {
                    at && rows.push([]);
                    part && rows.at(-1).push([kind, part]);
                });
                return rows;
            },
            [[]],
        );

const cut = (row, columns) => {
    const rows = [[]];
    let used = 0;
    row.forEach(([kind, piece]) => {
        let rest = piece;
        while (rest) {
            if (used === columns) {
                rows.push([]);
                used = 0;
            }
            const part = rest.slice(0, columns - used);
            rows.at(-1).push([kind, part]);
            used += part.length;
            rest = rest.slice(part.length);
        }
    });
    return rows;
};

const decoded = (src) =>
    new Promise((resolve, reject) => {
        const image = new Image();
        image.onload = () => resolve({ width: image.naturalWidth || 600, height: image.naturalHeight || 400 });
        image.onerror = () => reject(new Error("an image could not be read"));
        image.src = src;
    });

const PROSE = new Map([
    ["H1", { size: 19, weight: 700, before: 12, after: 6 }],
    ["H2", { size: 15, weight: 700, before: 10, after: 4 }],
    ["H3", { size: 12.5, weight: 700, before: 8, after: 3 }],
    ["H4", { size: 11, weight: 700, before: 6, after: 2 }],
    ["H5", { size: 10.5, weight: 700, before: 6, after: 2 }],
    ["H6", { size: 10.5, weight: 700, before: 6, after: 2 }],
    ["P", { size: 10.5, before: 2, after: 6 }],
    ["BLOCKQUOTE", { size: 10.5, style: "italic", tone: "muted", indent: 12, before: 2, after: 6 }],
]);

const LISTED = new Map([
    ["UL", () => "•"],
    ["OL", (at) => `${at + 1}.`],
]);

class Part {
    constructor(id) {
        this.id = id;
    }

    html() {
        return "";
    }

    async place() {}
}

class MarkdownPart extends Part {
    html(block) {
        return `<section class="prose">${block.html}</section>`;
    }

    async place(block, sheet) {
        const body = new DOMParser().parseFromString(block.html, "text/html").body;
        [...body.children].forEach((node) => this.node(node, sheet));
    }

    node(node, sheet) {
        const prose = PROSE.get(node.tagName);
        if (prose) {
            sheet.gap(prose.before);
            sheet.write(node.textContent.trim(), { ...prose, color: sheet.colors[prose.tone ?? "fg"] });
            return sheet.gap(prose.after);
        }
        const marker = LISTED.get(node.tagName);
        if (marker) {
            [...node.children].forEach((item, at) =>
                sheet.write(`${marker(at)}  ${item.textContent.trim()}`, { indent: 10 }),
            );
            return sheet.gap(6);
        }
        if (node.tagName === "HR") return sheet.rule();
        if (node.tagName === "PRE") return parts.get("text").place({ text: node.textContent, tone: "result" }, sheet);
    }
}

class CodePart extends Part {
    html(block) {
        const area = document.createElement("div");
        area.append(grammars.get("python").paint(block.code));
        return `<div class="cell"><span class="count">[${block.count ?? " "}]</span><pre class="code">${area.innerHTML}</pre></div>`;
    }

    async place(block, sheet) {
        const size = 8.5;
        const font = sheet.font(size, 400, MONO);
        const columns = Math.max(20, Math.floor((sheet.width - 16) / sheet.measure("M", font)));
        const rows = lines(block.code.replace(/\s+$/, "")).flatMap((row) => cut(row, columns));
        const colors = sheet.colors;
        sheet.gap(4);
        sheet.band(rows, {
            size,
            fill: colors.code,
            draw: (row, y) =>
                tag(
                    "text",
                    {
                        x: sheet.left + 8,
                        y,
                        "font-family": MONO,
                        "font-size": size,
                        fill: colors.fg,
                        "xml:space": "preserve",
                    },
                    row
                        .map(([kind, piece]) =>
                            kind && colors[kind] ? tag("tspan", { fill: colors[kind] }, escape(piece)) : escape(piece),
                        )
                        .join(""),
                ),
        });
        sheet.gap(6);
    }
}

const TONES = new Map([
    ["stderr", "warn"],
    ["error", "bad"],
]);

class TextPart extends Part {
    html(block) {
        return `<pre class="out ${escape(block.tone ?? "")}">${escape(block.text)}</pre>`;
    }

    async place(block, sheet) {
        if (!block.text.trim()) return;
        const size = 8.5;
        const font = sheet.font(size, 400, MONO);
        const columns = Math.max(20, Math.floor((sheet.width - 16) / sheet.measure("M", font)));
        const rows = block.text
            .split("\n")
            .flatMap((line) => cut([[null, line]], columns).map((row) => row[0]?.[1] ?? ""));
        const colors = sheet.colors;
        const tone = TONES.get(block.tone);
        sheet.band(rows, {
            size,
            fill: "#ffffff",
            edge: tone && colors[tone],
            draw: (row, y) =>
                tag(
                    "text",
                    {
                        x: sheet.left + 8,
                        y,
                        "font-family": MONO,
                        "font-size": size,
                        fill: tone ? colors[tone] : colors.fg,
                        "xml:space": "preserve",
                    },
                    escape(row),
                ),
        });
        sheet.gap(6);
    }
}

class ImagePart extends Part {
    html(block) {
        return `<figure><img src="${escape(block.src)}" alt=""></figure>`;
    }

    async place(block, sheet) {
        const { width, height } = await decoded(block.src);
        sheet.picture(block.src, width, height);
        sheet.gap(8);
    }
}

class HtmlPart extends Part {
    html(block) {
        const kind = block.chart ? "chart" : "html";
        return `<iframe class="${kind}" sandbox="allow-scripts" title="Output" srcdoc="${escape(FRAME + block.html)}"></iframe>`;
    }

    async place(block, sheet) {
        if (block.chart) {
            try {
                const svg = await new Capture(block.html, {
                    ...CHART,
                    scale: 2,
                    format: "pdf",
                    background: "#ffffff",
                }).run();
                sheet.picture(`data:image/svg+xml;base64,${base64(svg)}`, CHART.width, CHART.height);
                return sheet.gap(8);
            } catch {
                return parts.get("text").place({ text: block.plain || "Chart", tone: "result" }, sheet);
            }
        }
        const plain = block.plain || new DOMParser().parseFromString(block.html, "text/html").body.textContent;
        return parts.get("text").place({ text: plain, tone: "result" }, sheet);
    }
}

class TablePart extends Part {
    html(block) {
        const head = block.columns.map((column) => `<th>${escape(shown(column))}</th>`).join("");
        const body = block.rows
            .slice(0, ROWS * 4)
            .map((row) => `<tr>${row.map((cell) => `<td>${escape(shown(cell))}</td>`).join("")}</tr>`)
            .join("");
        return `<div class="table"><table><thead><tr>${head}</tr></thead><tbody>${body}</tbody></table><p class="note">${this.note(block, ROWS * 4)}</p></div>`;
    }

    note(block, kept) {
        const total = block.total ?? block.rows.length;
        const rows = Math.min(kept, block.rows.length);
        return `${rows === total ? total : `${rows} of ${total}`} rows × ${block.columns.length} columns`;
    }

    async place(block, sheet) {
        const columns = block.columns.slice(0, COLUMNS);
        const width = sheet.width / Math.max(1, columns.length);
        const size = 8.5;
        const height = size * 1.9;
        const colors = sheet.colors;
        const row = (cells, weight, fill) => {
            sheet.room(height);
            const font = sheet.font(size, weight);
            cells.forEach((cell, at) =>
                sheet.items.push(
                    tag(
                        "text",
                        {
                            x: sheet.left + at * width + 4,
                            y: sheet.y + size * 1.3,
                            "font-family": SANS,
                            "font-size": size,
                            "font-weight": weight,
                            fill,
                        },
                        escape(sheet.clip(shown(cell), font, width - 8)),
                    ),
                ),
            );
            sheet.y += height;
            sheet.items.push(
                tag("line", {
                    x1: sheet.left,
                    x2: sheet.left + sheet.width,
                    y1: sheet.y,
                    y2: sheet.y,
                    stroke: colors.line,
                    "stroke-width": 0.6,
                }),
            );
        };
        sheet.gap(4);
        row(columns, 700, colors.muted);
        block.rows.slice(0, ROWS).forEach((cells) => row(cells.slice(0, COLUMNS), 400, colors.fg));
        sheet.write(this.note(block, ROWS), { size: 8, color: colors.faint });
        sheet.gap(6);
    }
}

export const parts = new Registry();
[
    new MarkdownPart("markdown"),
    new CodePart("code"),
    new TextPart("text"),
    new ImagePart("image"),
    new HtmlPart("html"),
    new TablePart("table"),
].forEach((part) => parts.register(part));

const FRAME =
    "<style>html,body{margin:0;background:#fff}</style><script>addEventListener('load',()=>new ResizeObserver(()=>parent.postMessage({seraHeight:document.body.scrollHeight},'*')).observe(document.body))</script>";

const SIZING =
    "<script>addEventListener('message',(e)=>{const f=[...document.querySelectorAll('iframe')].find((f)=>f.contentWindow===e.source);const h=Number(e.data&&e.data.seraHeight);f&&h>0&&(f.style.height=Math.min(h+4,2400)+'px')})</script>";

function style(c) {
    return [
        `:root{color-scheme:light}`,
        `body{margin:0;background:#f6f6f4;color:${c.fg};font:15px/1.6 system-ui,-apple-system,"Segoe UI",Arial,sans-serif}`,
        `main{max-width:880px;margin:0 auto;padding:48px 40px 64px;background:#fff;min-height:100vh;box-sizing:border-box}`,
        `header{margin-bottom:28px;padding-bottom:16px;border-bottom:1px solid ${c.line}}`,
        `header h1{margin:0 0 4px;font-size:28px;line-height:1.2}`,
        `header p{margin:0;color:${c.muted};font-size:13px}`,
        `.prose h1,.prose h2,.prose h3{line-height:1.25;margin:1.4em 0 .5em}`,
        `.prose code{font:13px ui-monospace,Consolas,monospace;background:${c.code};padding:1px 4px;border-radius:3px}`,
        `.prose blockquote{margin:0;padding:8px 14px;border-radius:6px;background:${c.code};color:${c.muted}}`,
        `.cell{position:relative;margin:16px 0 8px}`,
        `.count{position:absolute;right:100%;margin-right:10px;top:10px;color:${c.faint};font:12px ui-monospace,Consolas,monospace}`,
        `pre{margin:0;overflow:auto;font:13px/1.5 ui-monospace,Consolas,"Courier New",monospace;white-space:pre}`,
        `pre.code{padding:10px 12px;background:${c.code};border:1px solid ${c.line};border-radius:6px}`,
        `pre.out{margin:8px 0;padding:4px 12px;white-space:pre-wrap}`,
        `pre.out.stderr,pre.out.error{padding:8px 12px;border-radius:6px}`,
        `pre.out.stderr{color:${c.warn};background:color-mix(in srgb,${c.warn} 8%,#fff)}`,
        `pre.out.error{color:${c.bad};background:color-mix(in srgb,${c.bad} 8%,#fff)}`,
        `figure{margin:12px 0;text-align:center}figure img{max-width:100%}`,
        `iframe{display:block;width:100%;height:460px;margin:12px 0;border:0}`,
        `iframe.html{height:200px}`,
        `.table{margin:12px 0;overflow:auto}table{border-collapse:collapse;font-size:13px;font-variant-numeric:tabular-nums}`,
        `th,td{padding:5px 12px;border-bottom:1px solid ${c.line};text-align:right;white-space:nowrap}th{color:${c.muted}}`,
        `th:first-child,td:first-child{text-align:left}`,
        `.note{margin:6px 0 0;color:${c.faint};font-size:12px}`,
        ...COLORS.slice(7).map(([kind]) => `.tok-${kind}{color:${c[kind]}}`),
        `.tok-comment{font-style:italic}`,
        `@media print{body{background:#fff}main{padding:0;max-width:none}iframe,figure,.cell,.table{break-inside:avoid}}`,
    ].join("\n");
}

export function webpage(title, subtitle, pieces) {
    const c = palette();
    const body = pieces.map((block) => parts.get(block.kind)?.html(block) ?? "").join("\n");
    return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escape(title)}</title>
<style>${style(c)}</style>
</head>
<body>
<main>
<header><h1>${escape(title)}</h1><p>${escape(subtitle)}</p></header>
${body}
</main>
${SIZING}
</body>
</html>
`;
}

export async function sheets(title, subtitle, pieces) {
    const sheet = new Sheet(title, palette());
    sheet.write(title, { size: 22, weight: 700, lead: 1.25 });
    sheet.write(subtitle, { size: 9.5, color: sheet.colors.muted });
    sheet.gap(4);
    sheet.rule();
    sheet.gap(8);
    for (const block of pieces) await parts.get(block.kind)?.place(block, sheet);
    return sheet.pages();
}
