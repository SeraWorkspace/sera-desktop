import { h, icon, keeping } from "../core/dom.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { commands } from "../commands/registry.js";
import { layout } from "../layout/layout.js";
import { draggable, droppable, movable } from "../layout/sortable.js";
import { View } from "./view.js";

class Tool {
    constructor(id, render) {
        this.id = id;
        this.render = render;
    }
}

const button = (id, label, glyph) =>
    h(
        "button.tool",
        {
            title: commands.hint(id),
            "aria-label": commands.get(id)?.title ?? label,
            disabled: !commands.get(id)?.enabled(),
            onclick: () => commands.run(id),
        },
        icon(glyph),
        label && h("span", {}, label),
    );

const always = () => true;
const data = () => store.active !== null;
const notebook = () => store.notebook !== null;

const MODES = [
    ["table", "Data", always, data, "view.data"],
    ["chart", "Chart", always, data, "view.chart"],
    ["pivot", "Pivot", always, data, "view.pivot"],
    ["board", "Dashboard", always, data, "view.board"],
    ["insights", "Insights", always, data, "view.insights"],
    ["models", "Models", always, data, "view.models"],
    ["canvas", "Canvas", always, data, "view.canvas"],
    ["notebook", "Notebook", notebook, notebook, ""],
];

const modes = () =>
    h(
        "div.segmented",
        { role: "tablist" },
        MODES.filter(([, , shown]) => shown()).map(([mode, label, , enabled, command]) =>
            h(
                "button",
                {
                    role: "tab",
                    title: commands.hint(command) || label,
                    "aria-selected": String(store.mode === mode),
                    className: store.mode === mode ? "on" : "",
                    disabled: !enabled(),
                    onclick: () => store.set({ mode }),
                },
                label,
            ),
        ),
    );

const search = () =>
    h(
        "button.search",
        { onclick: () => commands.run("view.palette") },
        icon("search"),
        h("span", {}, "Commands"),
        h("kbd", {}, commands.keys("view.palette")),
    );

export const tools = new Registry();

tools.register(new Tool("open", () => button("file.open", "Open", "folder")));
tools.register(new Tool("modes", modes));
tools.register(new Tool("spacer", () => h("span.spacer-mark")));
tools.register(new Tool("search", search));
tools.register(new Tool("copy", () => button("chart.copy", "", "copy")));
tools.register(new Tool("present", () => button("view.present", "Present", "play")));
tools.register(new Tool("export", () => button("file.export", "Export", "download")));
tools.register(new Tool("theme", () => button("view.theme", "", "contrast")));

export class Toolbar extends View {
    constructor(root) {
        super(root, ["active", "mode", "rendered", "keymap", "notebook"]);
        this.brand = h("div.brand", {}, h("img", { src: "assets/icon.png", alt: "" }), h("span", {}, "Sera Desktop"));
        this.strip = h("div.tools");
        droppable(this.strip, "tool", ".tool-slot", "x", (id, at) => layout.reorder(id, at));
        layout.on("toolbar", () => this.render());
    }

    slot(tool) {
        const node = h(
            `div.tool-slot.${tool.id}`,
            { dataset: { tool: tool.id }, title: "Drag to rearrange" },
            tool.render(),
        );
        draggable(node, "tool", tool.id);
        const shift = (by) => layout.reorder(tool.id, Math.max(0, layout.state.toolbar.indexOf(tool.id) + by));
        movable(
            node,
            new Map([
                ["Alt+ArrowLeft", () => shift(-1)],
                ["Alt+ArrowRight", () => shift(1)],
            ]),
            () => this.strip.querySelector(`[data-tool="${tool.id}"] button, [data-tool="${tool.id}"] [role=tab]`),
        );
        return node;
    }

    render() {
        keeping(this.strip, () =>
            this.strip.replaceChildren(...layout.state.toolbar.map((id) => this.slot(tools.get(id)))),
        );
        this.root.childElementCount || this.fill(this.brand, this.strip);
    }
}
