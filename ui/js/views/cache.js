import { h } from "../core/dom.js";
import { bytes } from "../core/format.js";
import { store } from "../core/store.js";
import { View } from "./view.js";

function row(label, value) {
    return h("div.kv", {}, h("span", {}, label), h("strong", {}, value));
}

export class CachePanel extends View {
    constructor(root) {
        super(root, ["usage", "info"]);
    }

    render() {
        const usage = store.usage;
        if (!usage) return;
        const ratio = Math.min(1, usage.used / usage.budget);
        this.fill(
            h("div.meter", {}, h("div.meter-fill", { style: { width: `${(ratio * 100).toFixed(1)}%` } })),
            row("In memory", `${bytes(usage.used)} of ${bytes(usage.budget)}`),
            row("Tables", String(usage.entries)),
            row("Hits / misses", `${usage.hits} / ${usage.misses}`),
            store.info && row("Kernel", store.info.kernel.toUpperCase()),
        );
    }
}
