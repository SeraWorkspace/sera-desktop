import { h } from "../core/dom.js";
import { bytes, count } from "../core/format.js";
import { store } from "../core/store.js";
import { View } from "./view.js";

const ENGINE = { loading: "Engine loading", ready: "SeraPlot engine ready", missing: "Engine missing" };

export class StatusBar extends View {
    constructor(root) {
        super(root, ["active", "datasets", "info", "engine", "usage"]);
    }

    render() {
        const dataset = store.dataset;
        const info = store.info;
        this.fill(
            dataset && h("span", {}, `${count(dataset.rows)} rows × ${dataset.columns} columns`),
            dataset && h("span", {}, `${bytes(dataset.bytes)} in memory`),
            h("div.spacer"),
            info &&
                h(
                    "span.pill",
                    { title: `Available: ${info.kernels.join(", ")}` },
                    `${info.kernel.toUpperCase()} kernel`,
                ),
            h(`span.pill.${store.engine}`, {}, h("i.dot"), ENGINE[store.engine]),
            info && h("span.dim", {}, `v${info.version}`),
        );
    }
}
