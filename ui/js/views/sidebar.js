import { h, icon } from "../core/dom.js";
import { count } from "../core/format.js";
import { store } from "../core/store.js";
import { actions } from "../commands/actions.js";
import { contracts } from "../commands/contracts.js";
import { View } from "./view.js";

export class Sidebar extends View {
    constructor(root) {
        super(root, ["datasets", "active"]);
        contracts.on("change", () => this.render());
    }

    dot(dataset) {
        if (!contracts.status.has(dataset.id)) return null;

        const passes = contracts.status.get(dataset.id);
        const title = passes ? "The contract passes" : "The contract fails";

        return h(`span.contract-dot.${passes ? "ok" : "bad"}`, { title });
    }

    item(dataset) {
        return h(
            "li",
            { className: [dataset.id === store.active && "on", dataset.producer && "live"].filter(Boolean).join(" ") },
            h(
                "button.entry",
                { onclick: () => actions.activate(dataset.id), title: dataset.path },
                h("span.name", { translate: "no" }, dataset.name),
                h(
                    "span.meta",
                    {},
                    `${count(dataset.rows)} × ${dataset.columns}`,
                    this.dot(dataset),
                    dataset.scripts > 0 &&
                        h("span.filtered", { title: `${dataset.scripts} active scripts` }, icon("code")),
                    dataset.processes > 0 &&
                        h("span.filtered", { title: `${dataset.processes} active processes` }, icon("filter")),
                    dataset.producer &&
                        h(
                            "span.producer",
                            { title: `Live data frame ${dataset.producer.name} held by ${dataset.producer.notebook}` },
                            icon("code"),
                            dataset.producer.notebook,
                        ),
                ),
            ),
            h(
                "button.send",
                {
                    title: "Send to a notebook",
                    "aria-label": `Send ${dataset.name} to a notebook`,
                    onclick: () => actions.sender.open(dataset.id),
                },
                icon("arrow-right"),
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
