import { store } from "../core/store.js";
import { builder } from "./builder.js";
import { profiles } from "./profiles.js";
import { View } from "./view.js";

export class Inspector extends View {
    constructor(root) {
        super(root, ["schema", "column", "mode", "chart", "suggestions", "families"]);
    }

    render() {
        const focused = this.root.contains(document.activeElement) && document.activeElement.matches("input");
        if (focused && store.mode === "chart") return;
        this.fill(store.mode === "chart" ? builder() : profiles());
    }
}
