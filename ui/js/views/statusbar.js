import { h } from "../core/dom.js";
import { bytes, count } from "../core/format.js";
import { store } from "../core/store.js";
import { View } from "./view.js";

const ENGINE = { loading: "Loading engine", ready: "Engine ready", missing: "Engine missing" };

export class StatusBar extends View {
    constructor(root) {
        super(root, ["active", "datasets", "info", "engine", "project", "live"]);
    }

    live() {
        const live = store.live;
        const guests = (live.participants ?? []).length - 1;
        if (live.mode === "host")
            return h("span.live", { title: live.code }, `Hosting · ${guests} guest${guests === 1 ? "" : "s"}`);
        return live.mode === "guest" && h("span.live", { title: live.address }, `In ${live.host}'s session`);
    }

    render() {
        const dataset = store.dataset;
        const info = store.info;
        this.fill(
            store.project && h("span", { title: store.project.path }, store.project.name),
            dataset && h("span", {}, dataset.name),
            dataset &&
                h(
                    "span.dim",
                    {},
                    `${count(dataset.rows)}${dataset.rows === dataset.sourceRows ? "" : ` of ${count(dataset.sourceRows)}`} rows · ${dataset.columns} columns · ${bytes(dataset.bytes)}`,
                ),
            dataset?.processes > 0 &&
                h("span.dim", {}, `${dataset.processes} active process${dataset.processes > 1 ? "es" : ""}`),
            h("div.spacer"),
            this.live(),
            info && h("span.dim", { title: `Available: ${info.kernels.join(", ")}` }, `${info.kernel} kernel`),
            h(`span.engine.${store.engine}`, {}, ENGINE[store.engine]),
            info && h("span.dim", {}, `v${info.version}`),
        );
    }
}
