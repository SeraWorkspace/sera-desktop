import { h } from "../core/dom.js";
import { bytes, count, number } from "../core/format.js";
import { store } from "../core/store.js";
import { histogram } from "./spark.js";

function stat(label, value) {
    return h("div.stat", {}, h("span", {}, label), h("strong", {}, value));
}

function categories(column) {
    const peak = Math.max(1, ...column.top.map(([, n]) => n));
    return h(
        "ol.top",
        {},
        column.top.map(([label, n]) =>
            h(
                "li",
                {},
                h("span.bar", { style: { width: `${(n / peak) * 100}%` } }),
                h("span.label", {}, label),
                h("span.n", {}, count(n)),
            ),
        ),
    );
}

function card(column) {
    const selected = store.column === column.name;
    const s = column.stats;
    return h(
        "article.profile",
        {
            className: `profile ${column.kind}${selected ? " on" : ""}`,
            tabIndex: 0,
            dataset: { column: column.name },
            onclick: () => store.set({ column: column.name }),
        },
        h(
            "header",
            {},
            h("strong", {}, column.name),
            h("span.kind", {}, column.kind === "numeric" ? "number" : column.kind === "categorical" ? "text" : "empty"),
        ),
        column.histogram && histogram(column.histogram),
        column.top.length > 0 && categories(column),
        h(
            "div.stats",
            {},
            s && stat("min", number(s.min)),
            s && stat("mean", number(s.mean)),
            s && stat("max", number(s.max)),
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
