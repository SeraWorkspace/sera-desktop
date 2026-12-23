import { h, icon } from "../core/dom.js";
import { commands } from "../commands/registry.js";
import { catalog } from "../engine/catalog.js";
import { words } from "../engine/methods.js";
import { gallery } from "./gallery.js";

const state = { query: "", kind: "" };

const label = (kind) => words(kind).replace(/^(\d)d$/, "$1D");

const tokens = () => state.query.toLowerCase().replace(/_/g, " ").split(/\s+/).filter(Boolean);

export function wanted(family) {
    return family.matching(tokens());
}

function narrow(nodes) {
    const query = tokens();
    nodes.forEach((node) => {
        node.hidden = !query.every((token) => node.dataset.terms.includes(token));
    });
}

function filter(grid, cards, count, variants) {
    const query = tokens();
    const named = (node) => query.every((token) => node.dataset.name.includes(token));
    grid.append(...cards.filter(named), ...cards.filter((node) => !named(node)));
    const shown = cards.filter((node) => {
        node.hidden =
            Boolean(state.kind && node.dataset.kind !== state.kind) ||
            !query.every((token) => node.dataset.terms.includes(token));
        return !node.hidden;
    });
    count.textContent = shown.length === cards.length ? "" : `${shown.length} of ${cards.length}`;
    narrow(variants);
}

function described(family, node) {
    node.dataset.terms = family.terms;
    node.dataset.name = `${family.id} ${family.title}`.replace(/_/g, " ").toLowerCase();
    node.dataset.kind = family.kind;
    node.disabled ||
        (node.title = `${family.title} · ${family.variants.length} ${words(family.selector).toLowerCase()}s`);
    return node;
}

export function picker(list, card, variants = []) {
    const cards = list.map((family) => described(family, card(family)));
    const grid = gallery("types", cards, "Chart types");
    const count = h("small.catalog-count");
    const kinds = [...new Set(cards.map((node) => node.dataset.kind))];
    const tabs = h(
        "div.catalog-kinds",
        { role: "tablist", "aria-label": "Chart kinds" },
        [["", "All"], ...kinds.map((kind) => [kind, label(kind)])].map(([kind, text]) =>
            h(
                "button.catalog-kind",
                {
                    className: `catalog-kind${state.kind === kind ? " on" : ""}`,
                    role: "tab",
                    "aria-selected": String(state.kind === kind),
                    onclick: (event) => {
                        state.kind = kind;
                        tabs.querySelectorAll(".catalog-kind").forEach((tab) => {
                            tab.classList.toggle("on", tab === event.currentTarget);
                            tab.setAttribute("aria-selected", String(tab === event.currentTarget));
                        });
                        filter(grid, cards, count, variants);
                    },
                },
                text,
            ),
        ),
    );
    const search = h("input", {
        type: "search",
        value: state.query,
        placeholder: catalog.count
            ? `Search ${list.length} charts, ${catalog.count} variants`
            : `Search ${list.length} charts`,
        "aria-label": "Search charts and variants",
        oninput: (event) => {
            state.query = event.target.value;
            filter(grid, cards, count, variants);
        },
    });
    filter(grid, cards, count, variants);
    const source = h(
        "button.catalog-source",
        { type: "button", title: "Choose the SeraPlot library", onclick: () => commands.run("chart.library") },
        catalog.title,
    );
    return [
        h("label.catalog-search", {}, icon("search"), search, count),
        catalog.title && source,
        kinds.length > 1 && tabs,
        grid,
    ];
}
