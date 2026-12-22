import { h } from "../core/dom.js";
import { bytes } from "../core/format.js";
import { store } from "../core/store.js";
import { commands } from "../commands/registry.js";
import { glyph } from "./glyph.js";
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
        this.fill(
            glyph(
                "meter",
                {
                    labels: ["In memory"],
                    values: [Math.min(usage.used, usage.budget)],
                    limits: [usage.budget],
                    shown: [`${bytes(usage.used)} of ${bytes(usage.budget)}`],
                },
                { label: "Memory used by the cache", className: "meter" },
            ),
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
