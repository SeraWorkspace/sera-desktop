import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { commands } from "../commands/registry.js";
import { View } from "./view.js";

export class Toolbar extends View {
    constructor(root) {
        super(root, ["active", "mode", "datasets"]);
    }

    button(id, label, glyph, extra = {}) {
        return h(
            "button.tool",
            { title: commands.hint(id), onclick: () => commands.run(id), ...extra },
            icon(glyph),
            label && h("span", {}, label),
        );
    }

    render() {
        const dataset = store.dataset;
        this.fill(
            h(
                "div.brand",
                {},
                h("img", { src: "assets/icon.png", alt: "" }),
                h("strong", {}, "Sera"),
                h("span", {}, "Desktop"),
            ),
            this.button("file.open", "Open", "folder"),
            dataset &&
                h(
                    "div.segmented",
                    { role: "tablist" },
                    ["table", "chart"].map((mode) =>
                        h(
                            "button",
                            {
                                role: "tab",
                                "aria-selected": String(store.mode === mode),
                                className: store.mode === mode ? "on" : "",
                                onclick: () => store.set({ mode }),
                            },
                            icon(mode === "table" ? "grid" : "chart"),
                            mode === "table" ? "Data" : "Chart",
                        ),
                    ),
                ),
            h("div.spacer"),
            h(
                "button.search",
                { onclick: () => commands.run("view.palette") },
                icon("search"),
                h("span", {}, "Search commands"),
                h("kbd", {}, commands.keys("view.palette")),
            ),
            dataset && this.button("file.export", "Export", "download", { className: "tool primary" }),
            this.button("view.theme", "", "contrast"),
        );
    }
}
