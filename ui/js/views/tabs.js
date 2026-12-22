import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { commands } from "../commands/registry.js";
import { tabs } from "../commands/tabs.js";
import { draggable, droppable } from "../layout/sortable.js";
import { View } from "./view.js";

const GLYPH = { table: "table", chart: "chart" };
const MIDDLE = 1;

export class TabStrip extends View {
    constructor(root) {
        super(root, ["tabs", "tab", "datasets", "keymap"]);
        this.list = h("div.tab-list", { role: "tablist", "aria-label": "Open tabs" });
        droppable(this.list, "tab", ".tab", "x", (key, at) => tabs.move(Number(key), at));
        this.add = h("button.tab-add", { type: "button", onclick: () => commands.run("view.tab-new") }, icon("plus"));
    }

    label(tab) {
        const name = store.datasets.find((d) => d.id === tab.dataset)?.name ?? "";
        const chart = tab.mode === "chart" && tab.chart?.family ? tab.chart.title || tab.chart.family : "";
        return { name, text: chart ? `${chart} · ${name}` : name };
    }

    tab(tab) {
        const { name, text } = this.label(tab);
        const on = tab.key === store.tab;
        const node = h(
            "div.tab",
            {
                className: `tab${on ? " on" : ""}`,
                role: "tab",
                "aria-selected": String(on),
                title: text,
                dataset: { tab: tab.key },
                onclick: () => tabs.select(tab.key),
                onauxclick: (e) => e.button === MIDDLE && tabs.close(tab.key),
            },
            icon(GLYPH[tab.mode]),
            h("span.tab-name", { translate: "no" }, text || name),
            h(
                "button.tab-close",
                {
                    type: "button",
                    title: on ? commands.hint("view.tab-close") : "Close tab",
                    "aria-label": `Close ${text}`,
                    onclick: (e) => {
                        e.stopPropagation();
                        tabs.close(tab.key);
                    },
                },
                icon("x"),
            ),
        );
        draggable(node, "tab", String(tab.key));
        return node;
    }

    render() {
        this.root.hidden = store.tabs.length === 0;
        this.add.title = commands.hint("view.tab-new");
        this.list.replaceChildren(...store.tabs.map((t) => this.tab(t)));
        this.root.childElementCount || this.fill(this.list, this.add);
        this.list.querySelector(".tab.on")?.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
}
