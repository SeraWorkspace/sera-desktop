import { h } from "../core/dom.js";
import { bytes, count, KINDS, number } from "../core/format.js";
import { store } from "../core/store.js";
import { columns } from "../commands/columns.js";
import { glyph } from "./glyph.js";

function stat(label, value) {
    return h("div.stat", {}, h("span", {}, label), h("strong", {}, value));
}

function bins(column) {
    const n = column.histogram.length;
    const s = column.stats;
    if (!s || column.dates) return column.histogram.map((_, i) => `#${i + 1}`);
    const step = (s.max - s.min) / n;
    return column.histogram.map((_, i) => `${number(s.min + i * step)} – ${number(s.min + (i + 1) * step)}`);
}

function distribution(column, selected) {
    const counts = column.histogram;
    return glyph(
        "histogram",
        { labels: bins(column), values: counts, shown: counts.map(count) },
        { label: `Distribution of ${column.name}`, tone: selected ? "--chart-focus" : "--chart-mark" },
    );
}

function categories(column) {
    const labels = column.top.map(([label]) => label);
    const values = column.top.map(([, n]) => n);
    return h(
        "div.top",
        {},
        glyph(
            "ranking",
            { labels, values, shown: values.map(count) },
            { label: `Most frequent values of ${column.name}` },
        ),
        h(
            "ol",
            {},
            column.top.map(([label, n]) =>
                h("li", {}, h("span.label", { translate: "no" }, label), h("span.n", {}, count(n))),
            ),
        ),
    );
}

export function card(column) {
    const selected = store.column === column.name;
    const s = column.stats;
    return h(
        "article.profile",
        {
            className: `profile ${column.kind}${selected ? " on" : ""}`,
            tabIndex: 0,
            dataset: { column: column.name },
            onclick: () => store.set({ column: column.name }),
            oncontextmenu: (event) => columns.open(event, column),
        },
        h(
            "header",
            {},
            h("strong", { translate: "no" }, column.name),
            h("span.kind", {}, KINDS[column.kind]?.label ?? column.kind),
        ),
        column.histogram && distribution(column, selected),
        column.top.length > 0 && categories(column),
        h(
            "div.stats",
            {},
            column.dates && stat("from", column.dates.min),
            column.dates && stat("to", column.dates.max),
            s && !column.dates && stat("min", number(s.min)),
            s && !column.dates && stat("mean", number(s.mean)),
            s && !column.dates && stat("max", number(s.max)),
            column.distinct !== null && stat("distinct", count(column.distinct)),
            stat(
                "nulls",
                column.nulls ? `${count(column.nulls)} · ${((column.nulls / column.rows) * 100).toFixed(1)}%` : "none",
            ),
            stat("memory", bytes(column.bytes)),
        ),
    );
}

export function profiles() {
    const cards = store.schema.map(card);
    requestAnimationFrame(() =>
        cards.find((c) => c.classList.contains("on"))?.scrollIntoView({ block: "nearest", behavior: "smooth" }),
    );
    return [h("div.section-title", {}, `${store.schema.length} columns`), h("div.profiles", {}, cards)];
}
