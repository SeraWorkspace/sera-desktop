import { h, icon } from "../core/dom.js";
import { bytes, count } from "../core/format.js";
import { store } from "../core/store.js";
import { actions } from "../commands/actions.js";
import { View } from "./view.js";

export class Sidebar extends View {
    constructor(root) {
        super(root, ["datasets", "active", "usage"]);
    }

    item(dataset) {
        return h(
            "li",
            { className: dataset.id === store.active ? "on" : "" },
            h(
                "button.entry",
                { onclick: () => actions.activate(dataset.id), title: dataset.path },
                icon("table"),
                h("span.name", {}, dataset.name),
                h("span.meta", {}, `${count(dataset.rows)} × ${dataset.columns}`),
            ),
            h(
                "button.close",
                { title: "Close", "aria-label": `Close ${dataset.name}`, onclick: () => actions.close(dataset.id) },
                icon("x"),
            ),
        );
    }

    meter() {
        const usage = store.usage;
        if (!usage) return null;
        const ratio = Math.min(1, usage.used / usage.budget);
        return h(
            "div.meter",
            {},
            h(
                "div.meter-label",
                {},
                h("span", {}, "Cache"),
                h("span", {}, `${bytes(usage.used)} / ${bytes(usage.budget)}`),
            ),
            h("div.meter-track", {}, h("div.meter-fill", { style: { width: `${(ratio * 100).toFixed(1)}%` } })),
            h(
                "div.meter-label.dim",
                {},
                h("span", {}, `${usage.entries} cached`),
                h("span", {}, `${usage.hits} hits · ${usage.misses} misses`),
            ),
        );
    }

    render() {
        this.fill(
            h("div.section-title", {}, "Datasets"),
            store.datasets.length
                ? h(
                      "ul.datasets",
                      {},
                      store.datasets.map((d) => this.item(d)),
                  )
                : h("p.empty", {}, "Nothing open yet. Drop a file anywhere."),
            h("button.add", { onclick: () => actions.open() }, icon("plus"), "Open a file"),
            h("div.grow"),
            this.meter(),
        );
    }
}
