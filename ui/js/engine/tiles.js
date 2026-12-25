import { call } from "../core/ipc.js";
import { escape, markdown } from "../core/markdown.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { draw, families } from "./families.js";

const TOKENS = ["--surface", "--fg", "--fg-2", "--fg-3", "--line", "--ok", "--bad", "--font", "--mono", "--accent"];
const LIMIT = 12;
const STRETCH =
    "<style>html,body{margin:0;height:100%;overflow:hidden;background:transparent}[role=main],[role=main]>div{display:block!important;width:100vw!important;height:100vh!important;border-radius:0!important;box-shadow:none!important;background:transparent!important}svg{display:block;width:100%!important;height:100%!important}svg>:not(polyline){display:none}polyline{vector-effect:non-scaling-stroke}</style>";
const FIT =
    "<script>addEventListener('load',()=>document.querySelectorAll('svg').forEach((svg)=>{const line=svg.querySelector('polyline');if(!line)return;const b=line.getBBox();svg.setAttribute('viewBox',`${b.x} ${b.y - 3} ${b.width} ${b.height + 6}`);svg.setAttribute('preserveAspectRatio','none');}))</script>";
const BIG = new Intl.NumberFormat(undefined, { notation: "compact", maximumFractionDigits: 2 });
const PLAIN = new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 });

export const number = (value) => (Number.isFinite(value) ? (Math.abs(value) >= 1e6 ? BIG : PLAIN).format(value) : "—");

const palette = () =>
    Object.fromEntries(
        TOKENS.map((name) => [name, getComputedStyle(document.documentElement).getPropertyValue(name).trim()]),
    );

const page = (css, body) => {
    const tokens = Object.entries(palette())
        .map(([name, value]) => `${name}:${value}`)
        .join(";");
    return `<!DOCTYPE html><html><head><meta charset="utf-8"><style>:root{${tokens}}html,body{margin:0;height:100%;overflow:hidden;background:var(--surface);color:var(--fg);font-family:var(--font)}${css}</style></head><body>${body}</body></html>`;
};

const attribute = (html) => html.replace(/&/g, "&amp;").replace(/"/g, "&quot;");

const where = (chart) => (chart.where?.length ? { where: chart.where } : {});

export class Field {
    constructor(name, label, kind, { optional = false, choices = null } = {}) {
        this.name = name;
        this.label = label;
        this.kind = kind;
        this.optional = optional;
        this.choices = choices;
    }
}

export class TileKind {
    constructor(id, title, fields = []) {
        this.id = id;
        this.title = title;
        this.fields = fields;
    }

    get editable() {
        return this.fields.length > 0;
    }

    label(chart) {
        return chart.title || this.title;
    }

    ready() {
        return true;
    }

    html(width, height, chart, dataset) {
        return draw(width, height, chart, dataset);
    }
}

export class KpiTile extends TileKind {
    label(chart) {
        return chart.title || `${chart.aggregate ?? "sum"} of ${chart.values}`;
    }

    ready(chart) {
        return Boolean(chart.values);
    }

    figure(chart, dataset) {
        return call("charts.shape", {
            id: dataset,
            shaper: "figure",
            bindings: { values: chart.values, ...(chart.date ? { x: chart.date } : {}) },
            aggregate: chart.aggregate ?? "sum",
            ...(chart.date ? { grain: chart.grain || "month", fiscal: 1, empty: "gap" } : {}),
            ...where(chart),
        });
    }

    spark(chart) {
        const line = families.get("line");
        return {
            family: "line",
            [line?.selector ?? "variant"]: "sparkline",
            bindings: { x_labels: chart.date, values: chart.values },
            aggregate: chart.aggregate ?? "sum",
            grain: chart.grain || "month",
            title: " ",
            ...where(chart),
        };
    }

    async html(width, height, chart, dataset) {
        const found = await this.figure(chart, dataset);
        const [current] = found.current ?? [];
        const [now, before] = found.periods ?? [];
        const change = found.change?.[0];
        const shown = chart.date ? current : found.value[0];
        const rising = Number.isFinite(change) && change >= 0;
        const delta = Number.isFinite(change)
            ? `<span class="delta ${rising ? "up" : "down"}">${rising ? "▲" : "▼"} ${Math.abs(change * 100).toFixed(1)} %</span> <span class="vs">${escape(String(now ?? ""))} vs ${escape(String(before ?? ""))}</span>`
            : chart.date
              ? `<span class="vs">${escape(String(now ?? ""))}</span>`
              : "";
        const total = chart.date ? `<span class="vs">${number(found.value[0])} in all</span>` : "";
        const room = Math.max(0, Math.round(height * 0.45));
        const spark =
            chart.date && room >= 48 && families.has("line")
                ? `<iframe sandbox="allow-scripts" srcdoc="${attribute(STRETCH + (await draw(width, room, this.spark(chart), dataset)) + FIT)}"></iframe>`
                : "";
        return page(
            ".kpi{display:flex;flex-direction:column;gap:4px;padding:12px 16px 0}.value{font-size:clamp(22px,9vw,40px);font-weight:650;line-height:1.1;font-variant-numeric:tabular-nums}.meta{display:flex;flex-wrap:wrap;gap:8px;align-items:baseline;font-size:12px;color:var(--fg-2)}.delta{font-weight:600}.up{color:var(--ok)}.down{color:var(--bad)}.vs{color:var(--fg-3)}iframe{position:absolute;left:0;right:0;bottom:0;width:100%;border:0;height:" +
                room +
                "px}",
            `<div class="kpi"><span class="value">${number(Number.isFinite(shown) ? shown : null)}</span><div class="meta">${delta}${total}</div></div>${spark}`,
        );
    }
}

export class TableTile extends TileKind {
    label(chart) {
        return chart.title || `${chart.values} by ${chart.labels}`;
    }

    ready(chart) {
        return Boolean(chart.labels && chart.values);
    }

    async rows(chart, dataset) {
        const found = await call("charts.shape", {
            id: dataset,
            shaper: "category",
            bindings: { labels: chart.labels, values: chart.values },
            aggregate: chart.aggregate ?? "sum",
            ...where(chart),
        });

        const rows = found.labels
            .map((label, i) => [label, found.values[i]])
            .sort((a, b) => b[1] - a[1])
            .slice(0, chart.rows || LIMIT);

        const total = found.values.reduce((sum, v) => sum + (Number.isFinite(v) ? v : 0), 0);

        return { rows, total };
    }

    async html(_width, _height, chart, dataset) {
        const { rows, total } = await this.rows(chart, dataset);
        const body = rows
            .map(
                ([label, value]) =>
                    `<tr><td>${escape(String(label))}</td><td class="n">${number(value)}</td><td class="n share">${total ? ((value / total) * 100).toFixed(1) : "—"} %</td></tr>`,
            )
            .join("");
        return page(
            ".wrap{height:100%;overflow:auto}table{width:100%;border-collapse:collapse;font-size:12px}th,td{white-space:nowrap;padding:6px 8px;text-align:left;border-bottom:1px solid var(--line)}th{position:sticky;top:0;background:var(--surface);color:var(--fg-3);font-weight:500;font-size:11px;text-transform:uppercase;letter-spacing:.04em}.n{text-align:right;font-variant-numeric:tabular-nums;font-family:var(--mono)}.share{color:var(--fg-2)}",
            `<div class="wrap"><table><thead><tr><th>${escape(chart.labels)}</th><th class="n">${escape(chart.values)}</th><th class="n">Share</th></tr></thead><tbody>${body}</tbody></table></div>`,
        );
    }
}

export class TextTile extends TileKind {
    label(chart) {
        return chart.title || "Note";
    }

    html(_width, _height, chart) {
        return Promise.resolve(
            page(
                ".note{height:100%;overflow:auto;padding:10px 16px;box-sizing:border-box;font-size:13px;line-height:1.55}h1,h2,h3{margin:.2em 0 .4em;line-height:1.25}h1{font-size:20px}h2{font-size:16px}h3{font-size:14px}p,ul,ol{margin:0 0 .6em}code{font-family:var(--mono)}a{color:var(--accent)}",
                `<div class="note">${markdown(chart.text ?? "")}</div>`,
            ),
        );
    }
}

export const tiles = new Registry();

const AGGREGATES = ["sum", "mean", "median", "min", "max", "count", "distinct"];

tiles.register(new TileKind("chart", "Chart"));
tiles.register(
    new KpiTile("kpi", "KPI", [
        new Field("title", "Title", "text", { optional: true }),
        new Field("values", "Measure", "column"),
        new Field("aggregate", "Aggregate", "choice", { choices: AGGREGATES }),
        new Field("date", "Compare by date", "date", { optional: true }),
        new Field("grain", "Period", "grain", { optional: true }),
    ]),
);
tiles.register(
    new TableTile("table", "Table", [
        new Field("title", "Title", "text", { optional: true }),
        new Field("labels", "Rows", "category"),
        new Field("values", "Measure", "column"),
        new Field("aggregate", "Aggregate", "choice", { choices: AGGREGATES }),
        new Field("rows", "Rows shown", "number", { optional: true }),
    ]),
);
tiles.register(
    new TextTile("text", "Text", [
        new Field("title", "Title", "text", { optional: true }),
        new Field("text", "Text", "markdown"),
    ]),
);

export const kindOf = (chart) => tiles.get(chart?.tile ?? "chart") ?? tiles.get("chart");

export function caption(tile, datasets = store.datasets) {
    if (tile.pin) return tile.pin.title;
    if (tile.chart?.tile) return kindOf(tile.chart).label(tile.chart);

    const family = families.get(tile.chart.family)?.title ?? tile.chart.family;
    const dataset = datasets.find((d) => d.id === tile.dataset)?.name ?? "";

    return tile.chart.title || `${family} · ${dataset}`;
}

export const tileHtml = (width, height, chart, dataset = store.active) =>
    kindOf(chart).html(width, height, chart, dataset);
