import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { actions } from "../commands/actions.js";
import { View } from "./view.js";

const GLYPHS = { retail_sales: "bars", flower_measurements: "scatter", server_latency: "pulse" };

export class Welcome extends View {
    constructor(root) {
        super(root, ["samples", "info"]);
    }

    render() {
        const extensions = store.info?.extensions ?? [];
        this.fill(
            h(
                "div.welcome",
                {},
                h("h1", {}, "Open data. Get a chart."),
                h(
                    "p.lede",
                    {},
                    "Sera Desktop reads your file once, keeps it in a columnar cache and hands it to the SeraPlot engine.",
                ),
                h(
                    "button.drop",
                    { onclick: () => actions.open() },
                    icon("upload"),
                    h("strong", {}, "Drop a file here or click to browse"),
                    h("span", {}, extensions.map((e) => `.${e}`).join("  ")),
                ),
                h("div.section-title", {}, "Or start from a sample"),
                h(
                    "div.samples",
                    {},
                    (store.samples ?? []).map((sample) =>
                        h(
                            "button.sample",
                            { onclick: () => actions.sample(sample.id) },
                            h("span.glyph", {}, icon(GLYPHS[sample.id] ?? "table")),
                            h("strong", {}, sample.title),
                            h("span", {}, sample.summary),
                        ),
                    ),
                ),
            ),
        );
    }
}
