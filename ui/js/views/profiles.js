import { h } from "../core/dom.js";
import { bytes, count, KINDS, number } from "../core/format.js";
import { store } from "../core/store.js";
import { columns } from "../commands/columns.js";
import { looks } from "../commands/looks.js";
import { lookPanel } from "./looks.js";
import { histogram, ranked } from "./spark.js";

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

function categories(column) {
    return ranked(
        column.top.map(([label, n]) => [label, n, count(n)]),
        `Most frequent values of ${column.name}`,
        { color: store.column === column.name ? "--chart-focus" : "--chart-mark" },
    );
}

export function card(column) {
    const selected = store.column === column.name;
    const s = column.stats;
    const look = looks.of(column.name);
    const shown = (value) => (look ? look.render(value) : number(value));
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
        column.histogram && histogram(column.histogram, { focus: selected, labels: bins(column) }),
        column.top.length > 0 && categories(column),
        h(
            "div.stats",
            {},
            column.dates && stat("from", look && s ? look.render(s.min) : column.dates.min),
            column.dates && stat("to", look && s ? look.render(s.max) : column.dates.max),
            s && !column.dates && stat("min", shown(s.min)),
            s && !column.dates && stat("mean", shown(s.mean)),
            s && !column.dates && stat("max", shown(s.max)),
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
    store.styles.length || looks.styles().catch(() => {});
    return [...lookPanel(), h("div.section-title", {}, `${store.schema.length} columns`), h("div.profiles", {}, cards)];
}
