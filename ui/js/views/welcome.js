import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { commands } from "../commands/registry.js";
import { actions } from "../commands/actions.js";
import { View } from "./view.js";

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
                h("h1", {}, "Sera Desktop"),
                h(
                    "p.lede",
                    {},
                    "Open a data file or a spreadsheet to inspect its columns and chart it with the SeraPlot engine.",
                ),
                h(
                    "div.start",
                    {},
                    h(
                        "button.action",
                        { onclick: () => actions.open() },
                        icon("folder"),
                        h("span", {}, "Open file…"),
                        h("kbd", {}, commands.keys("file.open")),
                    ),
                    h(
                        "button.action",
                        { onclick: () => actions.openUrl() },
                        icon("link"),
                        h("span", {}, "Open from URL…"),
                        h("kbd", {}, commands.keys("file.open-url")),
                    ),
                    h(
                        "button.action",
                        { onclick: () => actions.connect() },
                        icon("grid"),
                        h("span", {}, "Connect to a database…"),
                    ),
                    h(
                        "button.action",
                        { onclick: () => commands.run("view.palette") },
                        icon("search"),
                        h("span", {}, "Show all commands"),
                        h("kbd", {}, commands.keys("view.palette")),
                    ),
                ),
                h(
                    "p.hint",
                    {},
                    `You can also drop files onto the window or paste a table copied from a spreadsheet with Ctrl+V. Reads ${extensions.map((e) => `.${e}`).join(", ")}.`,
                ),
                h("h2", {}, "Samples"),
                h(
                    "ul.sample-list",
                    {},
                    (store.samples ?? []).map((sample) =>
                        h(
                            "li",
                            {},
                            h(
                                "button",
                                { onclick: () => actions.sample(sample.id) },
                                h("strong", {}, sample.title),
                                h("span", {}, sample.summary),
                            ),
                        ),
                    ),
                ),
            ),
        );
    }
}
