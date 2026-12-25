import { h } from "../core/dom.js";
import { store } from "../core/store.js";
import { effects } from "../engine/effects.js";
import { contracts } from "../commands/contracts.js";
import { builder } from "./builder.js";
import { contractSection } from "./contract.js";
import { profiles } from "./profiles.js";
import { View } from "./view.js";

export class Inspector extends View {
    constructor(root) {
        super(root, [
            "active",
            "schema",
            "column",
            "mode",
            "chart",
            "suggestions",
            "families",
            "engine",
            "shaping",
            "looks",
            "styles",
        ]);
        effects.on("measured", () => store.mode === "chart" && this.render());
        contracts.on("change", () => store.mode === "chart" || this.render());
    }

    render() {
        const typing = this.root.contains(document.activeElement) && document.activeElement.matches("input");
        if (typing) return;
        if (store.active === null) {
            this.fill(h("p.empty", {}, "Open a dataset to see its columns and build a chart."));
            return;
        }
        this.fill(store.mode === "chart" ? builder() : [...profiles(), contractSection()]);
    }
}
