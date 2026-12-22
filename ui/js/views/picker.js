import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { catalog } from "../engine/catalog.js";
import { families } from "../engine/families.js";
import { words } from "../engine/methods.js";

const state = { query: "", kind: "" };

const label = (kind) => words(kind).replace(/^(\d)d$/, "$1D");

const tokens = () => state.query.toLowerCase().replace(/_/g, " ").split(/\s+/).filter(Boolean);

function terms(family) {
    return catalog.get(family.id)?.terms ?? `${family.id} ${family.title}`.replace(/_/g, " ").toLowerCase();
}

function matching(family) {
    const query = tokens();
    const entry = catalog.get(family.id);
    return query.length && entry
        ? entry.variants.find((variant) =>
              [variant.key, ...variant.aliases].some((name) => name.split("_").every((word) => query.includes(word))),
          )
        : null;
}

function filter(grid, cards, count) {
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
}

function described(family, node) {
    const engine = families.get(family.id);
    const entry = catalog.get(family.id);
    node.dataset.terms = terms(family);
    node.dataset.name = `${family.id} ${family.title}`.replace(/_/g, " ").toLowerCase();
    node.dataset.kind = engine?.kind ?? "2d";
    entry &&
        !node.disabled &&
        (node.title = `${family.title} · ${entry.variants.length} ${words(entry.selector).toLowerCase()}s`);
    node.addEventListener("click", () => {
        const variant = matching(family);
        variant && engine && store.setChart({ [engine.selector]: variant.key });
    });
    return node;
}

export function picker(list, card) {
    const cards = list.map((family) => described(family, card(family)));
    const grid = h("div.families", {}, cards);
    const count = h("small.catalog-count");
    const kinds = [...new Set(cards.map((node) => node.dataset.kind))];
    const variants = catalog.all().reduce((sum, entry) => sum + entry.variants.length, 0);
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
                        filter(grid, cards, count);
                    },
                },
                text,
            ),
        ),
    );
    const search = h("input", {
        type: "search",
        value: state.query,
        placeholder: variants ? `Search ${list.length} charts, ${variants} variants` : `Search ${list.length} charts`,
        "aria-label": "Search charts and variants",
        oninput: (event) => {
            state.query = event.target.value;
            filter(grid, cards, count);
        },
    });
    filter(grid, cards, count);
    return [h("label.catalog-search", {}, icon("search"), search, count), kinds.length > 1 && tabs, grid];
}
