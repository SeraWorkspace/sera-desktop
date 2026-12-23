import { h } from "../core/dom.js";
import { bytes } from "../core/format.js";
import { store } from "../core/store.js";
import { commands } from "../commands/registry.js";
import { Meter } from "./spark.js";
import { View } from "./view.js";

function row(label, value) {
    return h("div.kv", {}, h("span", {}, label), h("strong", {}, value));
}

export class CachePanel extends View {
    constructor(root) {
        super(root, ["usage", "info"]);
    }

    meter(shares) {
        const labels = shares.map(([label]) => label);
        const used = shares.map(([, value]) => value);
        this.gauge ??= new Meter(labels, used, "Cache usage in percent of its budget");
        return this.gauge.update({ labels, used });
    }

    render() {
        const usage = store.usage;
        if (!usage) return;
        const percent = (used, budget) => Math.round(Math.min(1, used / budget) * 1000) / 10;
        const disk = usage.disk ? [["Disk", percent(usage.disk.bytes, usage.disk.budget)]] : [];
        const shares = [["Memory", percent(usage.used, usage.budget)], ...disk];
        this.fill(
            this.meter(shares),
            row("In memory", `${bytes(usage.used)} of ${bytes(usage.budget)}`),
            row("Tables", String(usage.entries)),
            row("Hits / misses", `${usage.hits} / ${usage.misses}`),
            usage.steps && row("Script steps", `${usage.steps.entries} · ${bytes(usage.steps.used)}`),
            usage.steps && row("Steps reused", `${usage.steps.hits} of ${usage.steps.hits + usage.steps.misses}`),
            usage.disk && row("On disk", `${bytes(usage.disk.bytes)} of ${bytes(usage.disk.budget)}`),
            usage.disk && row("Saved tables", String(usage.disk.files)),
            usage.disk?.files > 0 &&
                h(
                    "button.link",
                    { type: "button", onclick: () => commands.run("data.cache-clear") },
                    "Clear disk cache",
                ),
            store.info && row("Kernel", store.info.kernel.toUpperCase()),
        );
    }
}
