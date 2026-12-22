import { h, icon } from "../core/dom.js";
import { count } from "../core/format.js";
import { store } from "../core/store.js";
import { actions } from "../commands/actions.js";
import { View } from "./view.js";

export class Sidebar extends View {
    constructor(root) {
        super(root, ["datasets", "active"]);
    }

    item(dataset) {
        return h(
            "li",
            { className: dataset.id === store.active ? "on" : "" },
            h(
                "button.entry",
                { onclick: () => actions.activate(dataset.id), title: dataset.path },
                h("span.name", { translate: "no" }, dataset.name),
                h(
                    "span.meta",
                    {},
                    `${count(dataset.rows)} × ${dataset.columns}`,
                    dataset.scripts > 0 &&
                        h("span.filtered", { title: `${dataset.scripts} active scripts` }, icon("code")),
                    dataset.processes > 0 &&
                        h("span.filtered", { title: `${dataset.processes} active processes` }, icon("filter")),
                ),
            ),
            h(
                "button.close",
                { title: "Close", "aria-label": `Close ${dataset.name}`, onclick: () => actions.close(dataset.id) },
                icon("x"),
            ),
        );
    }

    render() {
        this.fill(
            store.datasets.length
                ? h(
                      "ul.datasets",
                      {},
                      store.datasets.map((d) => this.item(d)),
                  )
                : h("p.empty", {}, "No dataset open."),
            h("button.link", { onclick: () => actions.open() }, icon("plus"), "Open file…"),
        );
    }
}
